//! `spec-dna mv` moves a document, or requirements and sections (`split.rs`).
//! `mv <doc> --split` is in `split.rs` too.
//! It records the old id as an alias, so that the references to the old id
//! still resolve (ADR 0001, "Identifiers" and "References and requirements").
//!
//! `mv <doc> --type <type>` changes the type of one document (ADR 0048, "The
//! type change"). It writes the type and the headings that the new type
//! requires, and it moves the file when the place of the file gives the old
//! type. A root of one type is such a place: the file moves to another root
//! (`type_place`). It checks the planned tree first: each id, alias and requirement
//! still resolves, the locked text of each accepted decision stays, and the
//! gate of `check` against the tree before has no new error. If a check fails,
//! it changes no file.

use crate::config::Config;
use crate::diag::{Code, Severity};
use crate::frontmatter::{self, Value};
use crate::model::{Corpus, Doc, DocType, Res, is_doc_path};
use crate::repo::{Fatal, Repo, Snapshot};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

pub struct Moved {
    pub kind: &'static str,
    pub from: String,
    pub to: String,
    pub alias: String,
    pub files: Vec<String>,
    /// For a move of requirements or sections: the details of the split.
    pub split: Option<crate::split::Split>,
    /// The path of the stub that `--stub` left at the old path.
    pub stub: Option<String>,
    /// For a move of a whole document: the alias that the move dropped,
    /// because it is the new id.
    pub alias_dropped: Option<String>,
    /// For a type change: the new type.
    pub new_type: Option<String>,
    /// For a move of a whole document: the changes of the `type` and `status`
    /// lines that the new place needs, one text line for each.
    pub changes: Vec<String>,
    /// The roll-up documents whose pins the move makes stale (design 0.8.0,
    /// D54): the summaries of the areas that the move leaves and enters. `mv`
    /// writes no pin: a refresh with no reading would bypass the guard.
    pub summaries: Vec<String>,
}

/// Moves one document, or requirements and sections (`split.rs`). The last
/// argument is the destination.
pub fn run(
    repo: &Repo,
    config: &Config,
    c: &Corpus,
    base: Option<&Corpus>,
    args: &[String],
    opts: &crate::split::Opts,
    stub: bool,
) -> Result<Moved, Fatal> {
    let (sources, to) = args.split_at(args.len() - 1);
    let to = &to[0];
    if let [from] = sources
        && !from.contains('#')
    {
        let (d, _) = crate::context::resolve_target(c, from)
            .ok_or_else(|| Fatal::NotFound(format!("`{from}` names no document")))?;
        return move_document(repo, config, c, d, to, stub);
    }
    if stub {
        return Err(Fatal::Usage(
            "--stub is for the move of a whole document; a split keeps the source file".into(),
        ));
    }
    let s = crate::split::run(repo, config, c, base, sources, to, opts)?;
    let summaries = s.summaries.clone();
    let one = s.moved.len() == 1 && s.sections == 0;
    let (kind, from, to) = if one {
        let key = s.moved[0].rsplit('#').next().unwrap_or("");
        ("requirement", s.moved[0].clone(), format!("{}#{key}", s.to))
    } else {
        ("split", sources.join(", "), s.to.clone())
    };
    Ok(Moved {
        kind,
        from,
        to,
        alias: s.aliases.join(", "),
        files: s.files.clone(),
        split: Some(s),
        stub: None,
        alias_dropped: None,
        changes: Vec::new(),
        summaries,
        new_type: None,
    })
}

fn move_document(
    repo: &Repo,
    config: &Config,
    c: &Corpus,
    d: u32,
    to: &str,
    stub: bool,
) -> Result<Moved, Fatal> {
    let doc = &c.docs[d as usize];
    if doc.moved_to.is_some() {
        return Err(Fatal::Usage(format!(
            "`{}` is a stub; move the document that it points to",
            doc.path
        )));
    }
    let root = &config.roots[doc.root];
    let to_path = if is_doc_path(to) {
        to.trim_start_matches("./").to_string()
    } else if root.path.is_empty() {
        format!("{to}.md")
    } else {
        format!("{}/{to}.md", root.path)
    };
    let new_root = config
        .root_of(&to_path)
        .filter(|r| !config.is_excluded(*r, &to_path))
        .ok_or_else(|| {
            Fatal::Usage(format!(
                "`{to_path}` is not under a document root of spec-dna.toml"
            ))
        })?;
    let new_id = crate::model::root_doc_id(&config.roots[new_root], &to_path);
    if new_id == doc.id {
        return Err(Fatal::Usage(format!(
            "`{to_path}` has the same id `{new_id}`"
        )));
    }
    // An area that differs from a name of `areas` only in case stops the move
    // before any other check. On a file system that ignores case, the folder
    // of the other case is the same folder.
    if let Some((area, name)) = config.area_case_clash(&to_path) {
        return Err(Fatal::Usage(format!(
            "the area `{area}` of `{to_path}` differs from the area `{name}` of `areas` only in case; use `{name}`"
        )));
    }
    let (own_alias, add) = target_aliases(repo, config, c, d, &to_path, new_root, &new_id)?;
    refuse_non_utf8_move(repo, c, doc)?;
    let text = read_to_edit(repo, &doc.path)?;
    let orig = text.clone();
    // Everything that can stop the move runs before the first change.
    let (text, changes) = fit_front_matter(config, doc, new_root, &to_path, text)?;
    let old_dir = parent(&doc.path);
    let (updated, others) = moved_texts(
        repo,
        c,
        doc,
        &to_path,
        &orig,
        &edit_aliases(&text, &add, own_alias.as_deref()),
    )?;
    let updated = keep_eol(&orig, updated);

    // The summaries whose pins the move makes stale: read before the first write.
    let texts: HashMap<String, String> = others
        .iter()
        .cloned()
        .chain([(to_path.clone(), updated.clone())])
        .collect();
    let summaries = crate::split::rollup_after_move(config, c, &doc.path, &to_path, &texts);
    prove_locked(repo, config, c, &doc.path, &to_path, &texts)?;
    let files = write_move(repo, &doc.path, &to_path, &updated, others)?;
    // A stub at the old path, for tools that read a file by its path.
    let stub_path = if stub {
        let title = doc.parsed.title.replace(['[', ']'], "");
        let text = keep_eol(
            &orig,
            format!(
                "---\nmoved-to: {new_id}\n---\n# {title}\n\nThis document moved to [{title}]({}).\n",
                relative(old_dir, &to_path)
            ),
        );
        let at = repo.root.join(&doc.path);
        if let Some(dir) = at.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Fatal::Io(e.to_string()))?;
        }
        write(&at, &text)?;
        Some(doc.path.clone())
    } else {
        None
    };
    // The folders that the move left empty go. The stub keeps its folder.
    if !stub {
        remove_empty_parents(repo, &root.path, &doc.path);
    }
    Ok(Moved {
        kind: "document",
        from: doc.id.clone(),
        to: new_id,
        alias: add.join(", "),
        files,
        split: None,
        stub: stub_path,
        alias_dropped: own_alias,
        changes,
        summaries,
        new_type: None,
    })
}

/// The aliases that the move of the document `d` to `to_path` keeps: the alias
/// of the document that the new id replaces, and the aliases to add. It stops
/// the move when a file or another document holds the new path or id.
pub(crate) fn target_aliases(
    repo: &Repo,
    config: &Config,
    c: &Corpus,
    d: u32,
    to_path: &str,
    new_root: usize,
    new_id: &str,
) -> Result<(Option<String>, Vec<String>), Fatal> {
    let doc = &c.docs[d as usize];
    // The new id can be a front matter alias of the moved document itself.
    // The move then drops that alias. A file at the path, the id of another
    // document, a legacy alias and an ambiguous alias stop the move.
    let canon_new = crate::model::canonical(new_id);
    let file_exists = repo.root.join(to_path).exists();
    let own_alias = c
        .lookup
        .get(&canon_new)
        .filter(|hits| hits.as_slice() == [d])
        .and_then(|_| {
            doc.aliases
                .iter()
                .find(|a| !a.contains('#') && crate::model::canonical(a) == canon_new)
                .cloned()
        })
        .filter(|_| !file_exists);
    if file_exists || (c.lookup.contains_key(&canon_new) && own_alias.is_none()) {
        return Err(Fatal::Usage(format!(
            "`{to_path}` (id `{new_id}`) already exists"
        )));
    }
    // Keep the old id, and the legacy aliases that the new file name would lose.
    let new_slug = new_id.rsplit('/').next().unwrap_or(new_id);
    let regained: Vec<String> = config.roots[new_root]
        .legacy_ids
        .iter()
        .filter_map(|l| l.alias_for(new_slug))
        .collect();
    let mut add = vec![doc.id.clone()];
    add.extend(
        doc.legacy_aliases
            .iter()
            .filter(|a| !regained.contains(a))
            .cloned(),
    );
    Ok((own_alias, add))
}

/// The move of the document at `from` to `to` keeps the locked text of each
/// accepted decision, with its links (SD405, ADR 0048). `texts` has the new
/// text of each file that the move writes, by its new path.
fn prove_locked(
    repo: &Repo,
    config: &Config,
    c: &Corpus,
    from: &str,
    to: &str,
    texts: &HashMap<String, String>,
) -> Result<(), Fatal> {
    let name = |p: &str| {
        if p == from {
            to.to_string()
        } else {
            p.to_string()
        }
    };
    let docs = c
        .docs
        .iter()
        .map(|d| {
            let path = name(&d.path);
            let parsed = match texts.get(&path) {
                Some(t) => Arc::new(crate::parse::parse(t)),
                None => d.parsed.clone(),
            };
            (path, parsed)
        })
        .collect();
    let files = c.files.iter().map(|f| name(f)).collect();
    let after = Corpus::build(config, files, docs);
    let none = Snapshot::empty();
    let on_disk = |p: &str| read(repo, p).ok();
    let planned = |p: &str| texts.get(p).cloned().or_else(|| read(repo, p).ok());
    let found = crate::check::locked_proof(config, (c, &after), (&none, &none), &on_disk, &planned);
    match found.first() {
        Some(d) => Err(Fatal::Refused(format!(
            "the move would change the locked text of the decision `{}` ({}:{}), so nothing changed",
            d.doc, d.path, d.line
        ))),
        None => Ok(()),
    }
}

/// The texts that the move of `doc` to `to_path` writes: the new text of the
/// document from `text`, and the text of each other document whose relative
/// link to it changes.
fn moved_texts(
    repo: &Repo,
    c: &Corpus,
    doc: &Doc,
    to_path: &str,
    orig: &str,
    text: &str,
) -> Result<(String, Vec<(String, String)>), Fatal> {
    let old_dir = parent(&doc.path);
    let one: HashMap<String, String> = HashMap::from([(doc.path.clone(), to_path.to_string())]);
    // The text as the person has it gives the line of a link that stops the
    // move: `text` has the lines that the command added.
    rewrite_links_checked(&doc.path, orig, old_dir, parent(to_path), &one, c)?;
    let updated = rewrite_links_checked(&doc.path, text, old_dir, parent(to_path), &one, c)?;
    // Relative links from other documents to the moved file.
    let mut others = Vec::new();
    // Each document with a link that is not valid UTF-8 is named, not only the
    // first one that the loop reads.
    refuse_non_utf8(repo, linking_here(c, &doc.path).map(|o| o.path.as_str()))?;
    for o in linking_here(c, &doc.path) {
        let t = read(repo, &o.path)?;
        let dir = parent(&o.path);
        let nt = rewrite_links_checked(&o.path, &t, dir, dir, &one, c)?;
        if nt != t {
            refuse_bom(&o.path, &t)?;
            others.push((o.path.clone(), nt));
        }
    }
    Ok((updated, others))
}

/// The other documents with a link to the file at `path`. A move of the file
/// reads each of them.
fn linking_here<'a>(c: &'a Corpus, path: &'a str) -> impl Iterator<Item = &'a Doc> {
    c.docs.iter().filter(move |o| {
        o.path != path
            && o.parsed.refs.iter().any(|r| {
                r.kind != crate::parse::RefKind::Wiki
                    && matches!(c.resolve_link(&o.path, &r.target), crate::model::LinkRes::File(ref p, _, _) if p == path)
            })
    })
}

/// The stop before a move of the document `doc` reads it as text: if the
/// document is not valid UTF-8, the stop names it and each other file that
/// the move reads and that is not valid UTF-8. These files are the documents
/// with a link to `doc`. The check reads bytes only and changes nothing.
/// A linking document that is not valid UTF-8 and a document that is valid
/// stop later, at its read, so each other check of the move keeps its place.
pub(crate) fn refuse_non_utf8_move(repo: &Repo, c: &Corpus, doc: &Doc) -> Result<(), Fatal> {
    let bad = non_utf8_paths(
        repo,
        std::iter::once(doc.path.as_str())
            .chain(linking_here(c, &doc.path).map(|o| o.path.as_str())),
    );
    if bad.contains(&doc.path) {
        return Err(not_utf8_all(&bad));
    }
    Ok(())
}

/// Stops a move that would write or move through a symbolic link, or write a
/// path outside the repository. It reads only the metadata of each path, and it
/// runs before the first change, so a refusal changes no file and no index.
pub(crate) fn refuse_links<'a>(
    repo: &Repo,
    command: &str,
    paths: impl IntoIterator<Item = &'a str>,
) -> Result<(), Fatal> {
    refuse_links_then(repo, command, paths, "so nothing changed")
}

/// Like [`refuse_links`], but `then` is the end of the refusal. A command that
/// runs a program before the check uses `then` to say what the command did and
/// kept.
pub(crate) fn refuse_links_then<'a>(
    repo: &Repo,
    command: &str,
    paths: impl IntoIterator<Item = &'a str>,
    then: &str,
) -> Result<(), Fatal> {
    for p in paths {
        if let Some(m) = crate::finish::path_problem(&repo.root, p) {
            let cut = m.split("; `finish`").next().unwrap_or(&m).to_string();
            return Err(Fatal::Refused(format!(
                "{cut}; {}, {then}",
                refusal_note(command, p, &m)
            )));
        }
    }
    Ok(())
}

/// The part of a refusal that says what `command` does not do. It names the
/// cause that `path_problem` found, so the note is true for each cause.
pub(crate) fn refusal_note(command: &str, path: &str, problem: &str) -> String {
    let parts: Vec<&str> = path.split('/').collect();
    if parts.contains(&"..") {
        format!("{command} does not write a path that leaves the repository")
    } else if parts.contains(&"") {
        format!("{command} does not write a path that has an empty part")
    } else if parts.contains(&".") {
        format!("{command} does not write a path that has a `.` part")
    } else if problem.contains("symbolic link") {
        format!("{command} does not write or move through a link")
    } else if problem.contains("is outside the repository") {
        format!("{command} does not write a path that is outside the repository")
    } else {
        format!("{command} writes nothing to a path that it cannot read")
    }
}

/// Writes the move of one document from `from` to `to`, which can be the same
/// path, and the texts of the other documents. Returns the changed paths.
fn write_move(
    repo: &Repo,
    from: &str,
    to: &str,
    updated: &str,
    others: Vec<(String, String)>,
) -> Result<Vec<String>, Fatal> {
    refuse_links(
        repo,
        "mv",
        [from, to]
            .into_iter()
            .chain(others.iter().map(|(p, _)| p.as_str())),
    )?;
    let dest = repo.root.join(to);
    let mut files = vec![from.to_string()];
    if from != to {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Fatal::Io(e.to_string()))?;
        }
        if repo.git.is_tracked(from) {
            repo.git.mv(from, to).map_err(Fatal::Io)?;
        } else {
            std::fs::rename(repo.root.join(from), &dest).map_err(|e| Fatal::Io(e.to_string()))?;
        }
        files.push(to.to_string());
    }
    write(&dest, updated)?;
    for (p, t) in others {
        write(&repo.root.join(&p), &t)?;
        files.push(p);
    }
    Ok(files)
}

/// `mv <doc> --type <type>`: changes the type of one document (ADR 0048, "The
/// type change"). The module comment gives the checks.
pub fn set_type(
    repo: &Repo,
    config: &Config,
    c: &Corpus,
    name: &str,
    ty: DocType,
) -> Result<Moved, Fatal> {
    let (d, _) = crate::context::resolve_target(c, name)
        .ok_or_else(|| Fatal::NotFound(format!("`{name}` names no document")))?;
    let doc = &c.docs[d as usize];
    if doc.moved_to.is_some() || doc.generated.is_some() {
        return Err(Fatal::Usage(format!(
            "`{}` is a stub or a generated index; it has no type to change",
            doc.path
        )));
    }
    if doc.ty == ty && !doc.type_failed {
        return Err(Fatal::Usage(format!(
            "`{}` has the type `{}` already",
            doc.id,
            ty.name()
        )));
    }
    let root = &config.roots[doc.root];
    let to_path = type_place(config, c, d, ty).map_err(Fatal::Usage)?;
    let new_root = config.root_of(&to_path).unwrap_or(doc.root);
    let new_id = crate::model::root_doc_id(&config.roots[new_root], &to_path);
    let (own_alias, mut add) = if new_id == doc.id {
        if to_path != doc.path && repo.root.join(&to_path).exists() {
            return Err(Fatal::Usage(format!("`{to_path}` already exists")));
        }
        (None, Vec::new())
    } else {
        target_aliases(repo, config, c, d, &to_path, new_root, &new_id)?
    };
    let mut changes = vec![format!("type: {} -> {}", doc.ty.name(), ty.name())];
    if new_root != doc.root {
        changes.push(format!(
            "root: `{}` -> `{}`",
            shown_root(root),
            shown_root(&config.roots[new_root])
        ));
    }
    drop_ambiguous(c, &mut add, &mut changes);
    refuse_non_utf8_move(repo, c, doc)?;
    let text = read_to_edit(repo, &doc.path)?;
    let orig = text.clone();
    let text = type_lines(config, doc, ty, &to_path, text, &mut changes)?;
    let text = add_headings(config, new_root, ty, text, &mut changes);
    let text = if add.is_empty() {
        text
    } else {
        edit_aliases(&text, &add, own_alias.as_deref())
    };
    let (updated, others) = moved_texts(repo, c, doc, &to_path, &orig, &text)?;
    let updated = keep_eol(&orig, updated);
    let texts: HashMap<String, String> = others
        .iter()
        .cloned()
        .chain([(to_path.clone(), updated.clone())])
        .collect();
    let change = [Retyped {
        d,
        ty,
        to: to_path.clone(),
    }];
    prove_types(config, c, &change, &texts, &|p| read(repo, p).ok()).map_err(|e| {
        Fatal::Refused(format!(
            "the type change would not pass the checks, so nothing changed: {e}"
        ))
    })?;
    let summaries = crate::split::rollup_after_move(config, c, &doc.path, &to_path, &texts);
    let files = write_move(repo, &doc.path, &to_path, &updated, others)?;
    if to_path != doc.path {
        remove_empty_parents(repo, &root.path, &doc.path);
    }
    Ok(Moved {
        kind: "type",
        from: doc.id.clone(),
        to: new_id,
        alias: add.join(", "),
        files,
        split: None,
        stub: None,
        alias_dropped: own_alias,
        changes,
        summaries,
        new_type: Some(ty.name().to_string()),
    })
}

/// A root for a message: `.` for the top folder.
fn shown_root(root: &crate::config::Root) -> &str {
    if root.path.is_empty() {
        "."
    } else {
        &root.path
    }
}

/// Removes each alias that names 2 documents or more before the change. Such a
/// name resolves to no document, and a copy of it would be a new SD201.
pub(crate) fn drop_ambiguous(c: &Corpus, add: &mut Vec<String>, changes: &mut Vec<String>) {
    add.retain(|a| {
        let hits = c.lookup.get(&crate::model::canonical(a));
        let keep = hits.is_none_or(|h| h.len() < 2);
        if !keep {
            changes.push(format!(
                "id `{a}` not kept as an alias: it names more than 1 document"
            ));
        }
        keep
    });
}

/// The path of the top file of a type in a root: the entry of `files` of the
/// layer of the type. `None` if the layer has no such file.
pub(crate) fn top_file(config: &Config, root: usize, ty: DocType) -> Option<String> {
    let layer = &config.layers.layers()[config.layers.layer_of_type(ty)?];
    let file = layer
        .files
        .iter()
        .map(|f| f.trim_start_matches("./"))
        .find(|f| config.layers.place_type(f) == Some(ty))?;
    Some(join_path(&[&config.roots[root].path, file]))
}

fn join_path(parts: &[&str]) -> String {
    parts
        .iter()
        .copied()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// The path of the document `d` after a change to the type `ty`, or why it has
/// none. A root of another single type cannot hold the new type, so its file
/// moves to another root (`other_root`). In each other root, `new_place` gives
/// the path.
pub(crate) fn type_place(
    config: &Config,
    c: &Corpus,
    d: u32,
    ty: DocType,
) -> Result<String, String> {
    let doc = &c.docs[d as usize];
    match config.roots[doc.root].single_type {
        Some(only) if only != ty => other_root(config, c, d, ty),
        _ => new_place(config, doc, ty).map_err(|e| e.message().to_string()),
    }
}

/// The path in another root for a document of a root of one type. The mixed
/// roots come first, in the order of the configuration, then the roots of the
/// new type. In a mixed root, the file goes to the folder of the layer of the
/// new type, or to the top file of that layer. It keeps its path below the old
/// root. If another document would have the same path, or the file is the
/// README of its root, the folders of the old root come first in that path,
/// without the folders that the 2 roots share.
fn other_root(config: &Config, c: &Corpus, d: u32, ty: DocType) -> Result<String, String> {
    let doc = &c.docs[d as usize];
    let old = &config.roots[doc.root];
    let rel = old.rel(&doc.path);
    let layer = config
        .layers
        .layer_of_type(ty)
        .ok_or_else(|| format!("no layer of spec-dna.toml has the type `{}`", ty.name()))?;
    let layer = &config.layers.layers()[layer];
    let of = |single: Option<DocType>| {
        config
            .roots
            .iter()
            .enumerate()
            .filter(move |(_, r)| r.single_type == single)
            .map(|(i, _)| i)
    };
    let mut why = None;
    for r in of(None).chain(of(Some(ty))) {
        let root = &config.roots[r];
        let to = if matches!(ty, DocType::Product | DocType::System | DocType::Terms) {
            let Some(top) = top_file(config, r, ty) else {
                why.get_or_insert(format!("the layer `{}` has no top file", layer.name));
                continue;
            };
            if c.files.contains(&top) {
                return Err(format!("the root has the top file `{top}` already"));
            }
            top
        } else {
            let dir = match (root.single_type, layer.dir()) {
                (Some(_), _) => "",
                (None, Some(dir)) => dir,
                (None, None) => {
                    why.get_or_insert(format!("the layer `{}` has no folder", layer.name));
                    continue;
                }
            };
            let plain = join_path(&[&root.path, dir, rel]);
            // A README at the top of a root has the name of the root. It does
            // not become the README of the folder of a layer.
            let stem = rel.rsplit_once('.').map_or(rel, |(stem, _)| stem);
            let index = ["readme", "index"]
                .iter()
                .any(|n| stem.eq_ignore_ascii_case(n));
            if index || taken(config, c, d, ty, &plain) {
                let shared = old
                    .path
                    .split('/')
                    .zip(root.path.split('/'))
                    .take_while(|(a, b)| a == b)
                    .count();
                let tail: Vec<&str> = old.path.split('/').skip(shared).collect();
                join_path(&[&root.path, dir, &tail.join("/"), rel])
            } else {
                plain
            }
        };
        match can_hold(config, doc, ty, &to) {
            Ok(()) => return Ok(to),
            Err(e) => {
                why.get_or_insert(e);
            }
        }
    }
    Err(why.unwrap_or_else(|| {
        format!(
            "the project has no root that can hold a document of the type `{}`: add `[[roots]]` with `path = \"<folder>\"` and `type = \"mixed\"` to spec-dna.toml, in a change of its own",
            ty.name()
        )
    }))
}

/// True if a file holds `path`, or another document would move to it: a file
/// of the same name in another root of one type, or a document of a mixed root
/// that the same change of type moves there. The answer reads the tree only,
/// so 2 runs give the same paths.
fn taken(config: &Config, c: &Corpus, d: u32, ty: DocType, path: &str) -> bool {
    let doc = &c.docs[d as usize];
    let rel = config.roots[doc.root].rel(&doc.path);
    c.files.contains(path)
        || c.docs.iter().enumerate().any(|(i, o)| {
            let root = &config.roots[o.root];
            i != d as usize
                && match root.single_type {
                    Some(only) => only != ty && root.rel(&o.path) == rel,
                    None => new_place(config, o, ty).is_ok_and(|p| p == path && p != o.path),
                }
        })
}

/// Checks that the root of `to` can hold the document as `ty`: the path is a
/// document there, and the root reads each requirement key of the document as
/// the old root does.
fn can_hold(config: &Config, doc: &Doc, ty: DocType, to: &str) -> Result<(), String> {
    let r = config
        .root_of(to)
        .filter(|&r| !config.is_excluded(r, to))
        .ok_or_else(|| format!("`{to}` is excluded from the document roots"))?;
    let root = &config.roots[r];
    if root.single_type.is_some_and(|only| only != ty) {
        return Err(format!("`{to}` is in a root of another type"));
    }
    // The rule of a requirement line (`model`): a legacy key, or a slug with
    // its colon.
    for &i in &doc.reqs {
        let req = &doc.parsed.reqs[i];
        let read = root.legacy_keys.iter().any(|p| p.is_match(&req.key))
            || (req.colon && crate::model::is_slug(&req.key));
        if !read {
            return Err(format!(
                "the root `{}` has no `legacy-keys` pattern for the requirement key `{}`; add the pattern of the root `{}` to it",
                shown_root(root),
                req.key,
                shown_root(&config.roots[doc.root])
            ));
        }
    }
    Ok(())
}

/// The path of the file after the type change. A file whose place gives its old
/// type moves to the folder of the layer of the new type, with the same path
/// below the folder. Another file stays.
pub(crate) fn new_place(config: &Config, doc: &Doc, ty: DocType) -> Result<String, Fatal> {
    let root = &config.roots[doc.root];
    let rel = root.rel(&doc.path);
    let layers = &config.layers;
    let place = layers
        .place_type(rel)
        .filter(|&t| !t.is_intent_type() || layers.is_intent_place(t, rel));
    let (old, new) = (layers.layer_of_type(doc.ty), layers.layer_of_type(ty));
    let (Some(old), Some(new)) = (old, new) else {
        return Ok(doc.path.clone());
    };
    if place != Some(doc.ty) || old == new {
        return Ok(doc.path.clone());
    }
    let layer = &layers.layers()[new];
    let Some(dir) = layer.dir() else {
        return Err(Fatal::Usage(format!(
            "the layer `{}` has no folder; move `{}` with `spec-dna mv` first",
            layer.name, doc.path
        )));
    };
    let file = rel.rsplit('/').next().unwrap_or(rel);
    let below = layers.layers()[old]
        .dir()
        .and_then(|d| rel.strip_prefix(d)?.strip_prefix('/'))
        .unwrap_or(file);
    Ok([root.path.as_str(), dir, below]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("/"))
}

/// Writes the `type` and `status` lines of the new type. A `type` line that the
/// file has gets the new type, and a file whose place does not give the new
/// type gets one. The status stays. A status that the new type needs and the
/// file does not write gets a line.
pub(crate) fn type_lines(
    config: &Config,
    doc: &Doc,
    ty: DocType,
    to_path: &str,
    mut text: String,
    changes: &mut Vec<String>,
) -> Result<String, Fatal> {
    // The root after the change: it can differ from the root before.
    let new_root = config.root_of(to_path).unwrap_or(doc.root);
    let root = &config.roots[new_root];
    let hand = |key: &str| {
        Fatal::Usage(format!(
            "cannot edit the `{key}` line of `{}`; edit it by hand",
            doc.path
        ))
    };
    let has = |text: &str, key: &str| frontmatter::remove_field(text, key).is_some();
    if has(&text, "type") {
        text = frontmatter::set_field(&text, "type", ty.name()).ok_or_else(|| hand("type"))?;
    } else if root.single_type != Some(ty)
        && config.layers.place_type(root.rel(to_path)) != Some(ty)
    {
        text = frontmatter::insert_field(&text, "type", ty.name(), None);
    }
    let written = has(&text, "status");
    if !ty.has_status() {
        if written {
            text = frontmatter::remove_field(&text, "status").ok_or_else(|| hand("status"))?;
            changes.push(format!(
                "status removed (the type {} has no status)",
                ty.name()
            ));
        }
        return Ok(text);
    }
    let fits = |s: &str| ty.statuses().contains(&s);
    let now = doc.status.as_deref();
    if now.is_some_and(fits) {
        // A status that the old place or `default-type` gave needs a line.
        let given = root.default_type == Some(ty) && root.status.as_deref() == now;
        let now = now.unwrap_or("");
        if !written && !given {
            text = frontmatter::insert_field(&text, "status", now, Some("type"));
            if new_root != doc.root {
                changes.push(format!("status: {now} written"));
            }
        }
        // A word that the old root mapped, and that the new root reads as
        // another status, becomes the status itself (SD205 compares it).
        let word = doc
            .parsed
            .front_matter
            .as_ref()
            .and_then(|f| f.get("status"));
        if let Some((Value::Str(word), _)) = word {
            let read = if fits(word) {
                word.as_str()
            } else {
                root.status_map
                    .iter()
                    .find(|m| m.0 == *word)
                    .map_or(word.as_str(), |m| m.1.as_str())
            };
            if read != now {
                text =
                    frontmatter::set_field(&text, "status", now).ok_or_else(|| hand("status"))?;
                changes.push(format!("status: {word} -> {now} (the same status)"));
            }
        }
        return Ok(text);
    }
    let first = crate::templates::first_status(ty).unwrap_or("draft");
    text = if written {
        frontmatter::set_field(&text, "status", first).ok_or_else(|| hand("status"))?
    } else {
        frontmatter::insert_field(&text, "status", first, Some("type"))
    };
    changes.push(format!("status: {} -> {first}", now.unwrap_or("none")));
    Ok(text)
}

/// Adds a level 2 heading for each group of required headings of the new type
/// that the document of the root `root` does not have, below the title and
/// before the first text.
pub(crate) fn add_headings(
    config: &Config,
    root: usize,
    ty: DocType,
    text: String,
    changes: &mut Vec<String>,
) -> String {
    let parsed = crate::parse::parse(&text);
    let names: Vec<&String> = config.roots[root].required_sections[ty as usize]
        .iter()
        .filter(|group| {
            !parsed.chunks.iter().any(|ch| {
                ch.level > 0
                    && group
                        .iter()
                        .any(|s| crate::model::same_heading(&ch.heading, s))
            })
        })
        .filter_map(|group| group.first())
        .collect();
    if names.is_empty() {
        return text;
    }
    let body_at = frontmatter::split(&text).map_or(0, |(_, at)| at);
    // The end of the title: the line of an ATX heading, or the underline of
    // a setext heading.
    let mut at = body_at;
    if let Some(title) = parsed.chunks.iter().find(|ch| ch.level == 1) {
        let mut lines = text[title.start as usize..].split_inclusive('\n');
        let first = lines.next().unwrap_or("");
        at = title.start as usize + first.len();
        if !first.trim_start().starts_with('#') {
            for l in lines {
                at += l.len();
                if l.trim_start().starts_with('=') {
                    break;
                }
            }
        }
    }
    // Skip the blank lines, so that the heading keeps the spacing of the text.
    for l in text[at..].split_inclusive('\n') {
        if !l.trim().is_empty() {
            break;
        }
        at += l.len();
    }
    let (head, rest) = text.split_at(at);
    let blank_before = head.ends_with("\n\n") || head.ends_with("\n\r\n") || head.is_empty();
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut add = String::new();
    if !head.is_empty() && !head.ends_with('\n') {
        add.push_str(eol);
    }
    for name in names {
        add.push_str(&format!("## {name}{eol}"));
        if blank_before && !rest.is_empty() {
            add.push_str(eol);
        }
        changes.push(format!("heading added: {name}"));
    }
    // With no text after it, the heading needs the blank line before it.
    if rest.is_empty() && !blank_before {
        add.insert_str(0, eol);
    }
    format!("{head}{add}{rest}")
}

/// One document that gets another type, for `prove_types`.
pub(crate) struct Retyped {
    /// The index of the document in the corpus before the change.
    pub d: u32,
    pub ty: DocType,
    /// The path after the change. It can be the path before it.
    pub to: String,
}

/// The checks of `mv --type` before it writes (ADR 0048, "The command"): the
/// planned tree against the tree before it. `adopt` uses them for all its type
/// changes at once (ADR 0045, "The command"). `texts` has each planned text by
/// its path after the change, and `read` gives a text of the tree before. It
/// returns the planned tree.
pub(crate) fn prove_types(
    config: &Config,
    c: &Corpus,
    changes: &[Retyped],
    texts: &HashMap<String, String>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Result<Corpus, String> {
    let moves: HashMap<&str, &str> = changes
        .iter()
        .map(|x| (c.docs[x.d as usize].path.as_str(), x.to.as_str()))
        .collect();
    let name = |p: &str| moves.get(p).map_or(p, |to| to).to_string();
    let docs = c
        .docs
        .iter()
        .map(|d| {
            let path = name(&d.path);
            let parsed = match texts.get(&path) {
                Some(t) => Arc::new(crate::parse::parse(t)),
                None => d.parsed.clone(),
            };
            (path, parsed)
        })
        .collect();
    let files = c.files.iter().map(|f| name(f)).collect();
    let mut after = Corpus::build(config, files, docs);
    // The convention files are no documents, and the move does not change them.
    after.outside = c.outside.clone();
    for x in changes {
        let to_path = &x.to;
        let at = *after
            .by_path
            .get(to_path)
            .ok_or_else(|| format!("`{to_path}` would be no document"))?;
        let now = &after.docs[at as usize];
        if now.ty != x.ty || now.type_failed {
            return Err(format!(
                "`{to_path}` would not get the type `{}`",
                x.ty.name()
            ));
        }
    }
    prove_same(c, &after, &name)?;
    // Each requirement that the new type adds is a list item of the text.
    for x in changes {
        let items: HashSet<_> = c.docs[x.d as usize]
            .parsed
            .reqs
            .iter()
            .map(|r| r.frozen)
            .collect();
        let now = &after.docs[after.by_path[&x.to] as usize];
        if let Some(r) = now
            .reqs
            .iter()
            .find(|&&r| !items.contains(&now.parsed.reqs[r].frozen))
        {
            return Err(format!(
                "the requirement `{}` would not be a list item of the text",
                now.parsed.reqs[*r].key
            ));
        }
    }
    prove_gate(config, c, &after, texts, read)?;
    Ok(after)
}

/// The preservation checks of a plan of `adopt` or of `mv --type`, from the
/// tree before to the tree after: the locked text of each accepted decision
/// stays, and each id, alias and requirement resolves. `name` gives the new
/// path of an old one.
pub(crate) fn prove_same(
    c: &Corpus,
    after: &Corpus,
    name: &dyn Fn(&str) -> String,
) -> Result<(), String> {
    // The locked text of each accepted decision stays.
    for b in &c.docs {
        if b.ty != DocType::Decision || b.status_str() != "accepted" {
            continue;
        }
        let kept = after.by_path.get(&name(&b.path)).is_some_and(|&i| {
            let h = &after.docs[i as usize];
            h.ty == b.ty && h.status == b.status && h.frozen_hash == b.frozen_hash
        });
        if !kept {
            return Err(format!(
                "`{}` is an accepted decision; it keeps its locked text, so it keeps its type",
                b.id
            ));
        }
    }
    // Each id and alias still resolves, and each requirement to the same
    // requirement.
    for b in &c.docs {
        for n in std::iter::once(&b.id).chain(&b.aliases) {
            let before = matches!(c.resolve(n), Res::Found(_, _, true));
            if before && !matches!(after.resolve(n), Res::Found(_, _, true)) {
                return Err(format!("`{n}` would no longer resolve"));
            }
        }
        for &r in &b.reqs {
            let req = &b.parsed.reqs[r];
            // The id of the requirement, and its names through the aliases of
            // the document.
            for n in std::iter::once(&b.id).chain(&b.aliases) {
                let id = format!("{n}#{}", req.key);
                let holder = match c.resolve(&id) {
                    Res::Found(_, _, true) => match after.resolve(&id) {
                        Res::Found(hit, Some(k), true) => Some((hit, k)),
                        _ => None,
                    },
                    // An id that names 2 documents resolves to no requirement.
                    // Then the document itself must hold it.
                    _ if *n == b.id => after
                        .by_path
                        .get(&name(&b.path))
                        .map(|&i| (i, req.key.clone())),
                    _ => continue,
                };
                let same = holder.is_some_and(|(hit, k)| {
                    let hit = &after.docs[hit as usize];
                    hit.req(&k)
                        .is_some_and(|i| hit.parsed.reqs[i].frozen == req.frozen)
                });
                if !same {
                    return Err(format!(
                        "`{id}` would no longer resolve to the same requirement"
                    ));
                }
            }
        }
    }
    Ok(())
}

/// No error of `check` is new in the planned tree, also SD205, SD405 and the
/// budget. `texts` has the new texts by path, and `read` reads the tree before.
pub(crate) fn prove_gate(
    config: &Config,
    c: &Corpus,
    after: &Corpus,
    texts: &HashMap<String, String>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Result<(), String> {
    let none = Snapshot::empty();
    let read_before = |paths: &[String]| -> HashMap<String, String> {
        paths
            .iter()
            .filter_map(|p| Some((p.clone(), read(p)?)))
            .collect()
    };
    let read_planned = |paths: &[String]| -> HashMap<String, String> {
        paths
            .iter()
            .filter_map(|p| {
                let t = texts.get(p).cloned().or_else(|| read(p))?;
                Some((p.clone(), t))
            })
            .collect()
    };
    let planned = crate::check::HeadFiles {
        linked: &|_, _| false,
        trees: Some(crate::check::Trees {
            base: &none,
            head: &none,
            base_texts: &read_before,
            head_texts: &read_planned,
        }),
    };
    let outcome = crate::check::gate_read(
        config,
        Some(c),
        None,
        after,
        &crate::check::BaseRead::Head,
        None,
        &planned,
    );
    let new = outcome.head.iter().zip(&outcome.new).find(|(d, new)| {
        **new
                && d.severity == Severity::Error
                // A move changes the frontier of the summaries (D54): `mv`
                // names them.
                && !matches!(d.code, Code::SummaryStale | Code::SummaryIncomplete)
    });
    match new {
        Some((d, _)) => Err(format!(
            "a new error {} for `{}`: {}",
            d.code.code(),
            d.doc,
            d.message
        )),
        None => Ok(()),
    }
}

/// Removes each empty parent folder of an old path, from the deepest folder
/// to the highest. A folder with any file stays, an ignored file too. It
/// stops at the root folder of the document, which never goes.
pub(crate) fn remove_empty_parents(repo: &Repo, root_path: &str, old_path: &str) {
    let mut dir = parent(old_path);
    while !dir.is_empty()
        && dir != root_path
        && (root_path.is_empty() || dir.starts_with(&format!("{root_path}/")))
    {
        if std::fs::remove_dir(repo.root.join(dir)).is_err() {
            break;
        }
        dir = parent(dir);
    }
}

/// Fits the `type` and `status` lines of a document to its new place. It
/// applies to a mixed root only: a root of one type gives the type, and
/// nothing changes. Returns the new text and one text line for each change.
fn fit_front_matter(
    config: &Config,
    doc: &crate::model::Doc,
    new_root: usize,
    to_path: &str,
    mut text: String,
) -> Result<(String, Vec<String>), Fatal> {
    use crate::model::DocType;
    let root = &config.roots[new_root];
    if root.single_type.is_some() {
        return Ok((text, Vec::new()));
    }
    let rel = root.rel(to_path);
    // The type of the place, as `make_doc` reads it.
    let place = config
        .layers
        .place_type(rel)
        .filter(|&t| !t.is_intent_type() || config.layers.is_intent_place(t, rel));
    let raw = |text: &str, key: &str| -> Option<String> {
        let (fm, _) = frontmatter::split(text)?;
        match frontmatter::parse(fm, 2).ok()?.get(key)?.0 {
            Value::Str(s) => Some(s.clone()),
            _ => None,
        }
    };
    let has_line = |text: &str, key: &str| frontmatter::remove_field(text, key).is_some();
    let hand = |key: &str| {
        Fatal::Usage(format!(
            "cannot edit the `{key}` line of `{}`; edit it by hand and run `mv` again",
            doc.path
        ))
    };
    let mut changes = Vec::new();
    let Some(t) = place else {
        // The place gives no type. The old type came from the old place
        // unless the front matter or `default-type` of the new root has it.
        if !doc.type_failed && !has_line(&text, "type") && Some(doc.ty) != root.default_type {
            text = frontmatter::insert_field(&text, "type", doc.ty.name(), None);
            changes.push(format!(
                "type: {} written (the new place gives no type)",
                doc.ty.name()
            ));
        }
        return Ok((text, changes));
    };
    if !doc.reqs.is_empty() && !t.has_requirements() {
        return Err(Fatal::Usage(format!(
            "`{to_path}` gives the type `{}`, which holds no requirements; move the {} requirements first with `spec-dna mv {}#<key>... <to>`",
            t.name(),
            doc.reqs.len(),
            doc.id
        )));
    }
    if doc.ty == DocType::Decision
        && t != DocType::Decision
        && doc.status.as_deref() == Some("accepted")
    {
        return Err(Fatal::Usage(format!(
            "`{}` is an accepted decision, and `{to_path}` gives the type `{}`; a decision keeps its locked text, so it keeps its type",
            doc.path,
            t.name()
        )));
    }
    if let Some(s) = frontmatter::remove_field(&text, "type") {
        text = s;
    }
    if t != doc.ty {
        changes.push(format!(
            "type: {} -> {} (the place gives the type)",
            doc.ty.name(),
            t.name()
        ));
    }
    let line = raw(&text, "status");
    if line.is_none() && has_line(&text, "status") && t.has_status() {
        // A `status` line with a list or another form that `mv` cannot read.
        return Err(hand("status"));
    }
    if !t.has_status() {
        if let Some(old) = line {
            text = frontmatter::remove_field(&text, "status").ok_or_else(|| hand("status"))?;
            changes.push(format!(
                "status: {old} removed (the type {} has no status)",
                t.name()
            ));
        }
        return Ok((text, changes));
    }
    // The status that the document has now, with the `status-map` of the new
    // root. With no line, it is the status that the old place gave.
    let fits = |s: &str| {
        t.statuses().contains(&s)
            || root
                .status_map
                .iter()
                .any(|(from, to)| from == s && t.statuses().contains(&to.as_str()))
    };
    let current = line.clone().or_else(|| doc.status.clone());
    match current {
        Some(s) if fits(&s) => {
            // A status that only the old root gave needs a line in the new root.
            let given = Some(t) == root.default_type && root.status.as_deref() == Some(s.as_str());
            if line.is_none() && !given {
                text = frontmatter::insert_field(&text, "status", &s, Some("type"));
            }
        }
        other => {
            let first = crate::templates::first_status(t).unwrap_or("draft");
            let given = Some(t) == root.default_type && other.is_none() && root.status.is_some();
            if !given {
                text = match line {
                    Some(_) => frontmatter::set_field(&text, "status", first)
                        .ok_or_else(|| hand("status"))?,
                    None => frontmatter::insert_field(&text, "status", first, Some("type")),
                };
                changes.push(format!(
                    "status: {} -> {first}",
                    other.as_deref().unwrap_or("none")
                ));
            }
        }
    }
    Ok((text, changes))
}

pub(crate) fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

/// Rewrites relative Markdown link destinations of a document that moves
/// from `old_dir` to `new_dir`, or that links to a moved file. `moves` maps
/// the old path of each moved file, and each moved folder that a link can
/// name, to its new path. One pass reads the tree before any move (`c`), so a
/// batch of moves needs one call for each document. It does not change links
/// that do not resolve, external links or code blocks. It reads the same
/// destinations as `split::map_links` (a destination in angle brackets, with
/// percent-encoding, with a title, in a reference definition or of an image).
pub(crate) fn rewrite_links(
    text: &str,
    old_dir: &str,
    new_dir: &str,
    moves: &HashMap<String, String>,
    c: &Corpus,
) -> String {
    crate::split::map_links(text, &|d| Some(new_dest(d, old_dir, new_dir, moves, c)))
}

/// True if `text` has a line that ends with a bare LF.
fn has_bare_lf(text: &str) -> bool {
    text.match_indices('\n')
        .any(|(i, _)| !text[..i].ends_with('\r'))
}

/// The text `new` that a command wrote from the document `old`, with the line
/// end of `old`. A document whose lines all end with CRLF gets CRLF for each
/// line that the command wrote. A document with a bare LF (LF only, or both) and
/// a lone CR stay as they are, because they have no one line end.
pub(crate) fn keep_eol(old: &str, new: String) -> String {
    if !old.contains("\r\n") || has_bare_lf(old) || !has_bare_lf(&new) {
        return new;
    }
    let mut out = String::with_capacity(new.len() + new.len() / 20);
    for (i, ch) in new.char_indices() {
        if ch == '\n' && !new[..i].ends_with('\r') {
            out.push('\r');
        }
        out.push(ch);
    }
    out
}

/// `rewrite_links` for a command that writes the text of `path`: it stops, and
/// nothing changes, if a link that it would change cannot be written.
pub(crate) fn rewrite_links_checked(
    path: &str,
    text: &str,
    old_dir: &str,
    new_dir: &str,
    moves: &HashMap<String, String>,
    c: &Corpus,
) -> Result<String, Fatal> {
    crate::split::map_links_checked(path, text, &|d| {
        Some(new_dest(d, old_dir, new_dir, moves, c))
    })
}

/// The bytes of a percent-encoded text. `None` if the bytes are no UTF-8.
/// A `%` with no 2 hex digits after it stays as it is.
pub(crate) fn percent_decode(s: &str) -> Option<String> {
    if !s.contains('%') {
        return Some(s.to_string());
    }
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push(h * 16 + l);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

fn hex(c: u8) -> Option<u8> {
    char::from(c).to_digit(16).map(|d| d as u8)
}

/// One link destination, as the text writes it: with or without angle
/// brackets, with or without percent-encoding, and with an anchor or a query.
/// The functions that compare a destination with a path read `path`. The
/// functions that write a destination use `render`, which keeps the style of
/// the text.
pub(crate) struct Dest<'a> {
    angle: bool,
    /// The path, with no escape, no anchor and no query. It is empty for
    /// `#anchor`.
    pub path: String,
    raw: &'a str,
    /// The anchor or the query as written, with its `#` or `?`.
    pub suffix: &'a str,
}

impl<'a> Dest<'a> {
    /// The destination of a link text. `None` if it is no path of the
    /// repository: an empty one, a URL, a mail address, a destination in
    /// angle brackets with no end, or a path that is no UTF-8.
    pub fn parse(dest: &'a str) -> Option<Dest<'a>> {
        let (angle, inner) = match dest.strip_prefix('<') {
            Some(rest) => (true, rest.strip_suffix('>')?),
            None => (false, dest),
        };
        // The reader gives the text without the escapes, and `check` reads
        // this text. So each test and the split below work on the same text.
        let value = unescape(inner);
        if value.is_empty()
            || value.starts_with("//")
            || value.contains("://")
            || value.starts_with("mailto:")
        {
            return None;
        }
        let (raw, suffix) = inner.split_at(split_at_mark(inner));
        Some(Dest {
            angle,
            path: percent_decode(&unescape(raw))?,
            raw,
            suffix,
        })
    }

    /// The anchor, with no `#` and with no escape.
    pub fn anchor(&self) -> Option<String> {
        let value = unescape(self.suffix);
        let a = value.strip_prefix('#')?;
        Some(percent_decode(a).unwrap_or_else(|| a.to_string()))
    }

    /// The destination for `path` and `suffix` (`#anchor`, or empty), in the
    /// style of this one: the angle brackets stay. A text with a valid escape
    /// has escapes in the new path too, in the case of its hex digits, and
    /// `%2F` for a slash if it has it. A new path that needs an escape gets
    /// one also in a text with no escape.
    pub fn render(&self, path: &str, suffix: &str) -> String {
        let escapes = escapes_of(self.raw);
        let plain = |c: char| c.is_ascii_alphanumeric() || "-._~/!$&'*+,;=:@".contains(c);
        let body = if !escapes.is_empty() {
            // The case of the first escape of a letter, and of the escape of
            // a slash.
            let lower = escapes
                .iter()
                .find(|e| e.1.is_ascii_alphabetic())
                .is_some_and(|e| e.1.is_ascii_lowercase());
            let slash = escapes
                .iter()
                .find(|e| e.0 == b'/')
                .map(|e| e.1.is_ascii_lowercase());
            encode(
                path,
                &|c| plain(c) && (c != '/' || slash.is_none()),
                lower,
                slash,
            )
        } else if path.contains(['%', '<', '>', '#', '?', '\n', '\r'])
            || (!self.angle && (path.contains([' ', '\t']) || !balanced(path)))
        {
            // Balanced parentheses are valid in a plain destination
            // (CommonMark), so they stay.
            encode(
                path,
                &|c| (plain(c) || (balanced(path) && (c == '(' || c == ')'))) && !c.is_whitespace(),
                false,
                None,
            )
        } else {
            path.to_string()
        };
        // A text with a backslash escape gets one for each character that
        // needs it in the new path, and for each character that the text
        // escapes (`\/` stays `\/`).
        let body = if self.raw.contains('\\') {
            let kept = escaped_marks(self.raw);
            let mut escaped = String::with_capacity(body.len());
            for ch in body.chars() {
                if matches!(ch, '\\' | '(' | ')' | '<' | '>') || kept.contains(&ch) {
                    escaped.push('\\');
                }
                escaped.push(ch);
            }
            escaped
        } else {
            body
        };
        if self.angle {
            format!("<{body}{suffix}>")
        } else {
            format!("{body}{suffix}")
        }
    }
}

/// The characters that a raw destination escapes with a backslash.
fn escaped_marks(raw: &str) -> Vec<char> {
    let mut out = Vec::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(n) = chars.peek().copied().filter(char::is_ascii_punctuation)
        {
            out.push(n);
            chars.next();
        }
    }
    out
}

/// The byte index of the first `#` or `?` of a raw destination, as the reader
/// sees it: a mark with a backslash before it counts too, and the index is
/// the one of the backslash. It is the length of the text if there is no mark.
fn split_at_mark(raw: &str) -> usize {
    let mut chars = raw.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '\\'
            && let Some(&(_, n)) = chars.peek()
            && n.is_ascii_punctuation()
        {
            if n == '#' || n == '?' {
                return i;
            }
            chars.next();
        } else if c == '#' || c == '?' {
            return i;
        }
    }
    raw.len()
}

/// The text without the backslash escapes of CommonMark: a backslash before an
/// ASCII punctuation mark goes.
fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(n) = chars.peek().copied().filter(char::is_ascii_punctuation)
        {
            out.push(n);
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// True if each `(` of `path` has its `)` and no `)` comes first.
fn balanced(path: &str) -> bool {
    let mut depth = 0u32;
    for ch in path.chars() {
        match ch {
            '(' => depth += 1,
            ')' => match depth.checked_sub(1) {
                Some(d) => depth = d,
                None => return false,
            },
            _ => {}
        }
    }
    depth == 0
}

/// The valid escapes of a text: the byte that each gives, and the first hex
/// digit of it that is a letter (`0` if both are digits).
fn escapes_of(raw: &str) -> Vec<(u8, char)> {
    let b = raw.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 2 < b.len() {
        if b[i] == b'%'
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            let letter = [b[i + 1], b[i + 2]]
                .into_iter()
                .map(char::from)
                .find(char::is_ascii_alphabetic)
                .unwrap_or('0');
            out.push((h * 16 + l, letter));
            i += 3;
        } else {
            i += 1;
        }
    }
    out
}

/// Writes `path` with an escape for each character that `keep` rejects, with
/// lower-case hex digits if `lower`. `slash` says the case of the escape of a
/// slash, if it is escaped.
fn encode(path: &str, keep: &dyn Fn(char) -> bool, lower: bool, slash: Option<bool>) -> String {
    let mut out = String::with_capacity(path.len());
    for ch in path.chars() {
        if keep(ch) {
            out.push(ch);
            continue;
        }
        let lower = if ch == '/' {
            slash.unwrap_or(lower)
        } else {
            lower
        };
        let mut buf = [0; 4];
        for byte in ch.encode_utf8(&mut buf).bytes() {
            if lower {
                out.push_str(&format!("%{byte:02x}"));
            } else {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    out
}

pub(crate) fn new_dest(
    dest: &str,
    old_dir: &str,
    new_dir: &str,
    moves: &HashMap<String, String>,
    c: &Corpus,
) -> String {
    let keep = || dest.to_string();
    let Some(d) = Dest::parse(dest) else {
        return keep();
    };
    if d.path.is_empty() {
        return keep();
    }
    let resolved = if let Some(abs) = d.path.strip_prefix('/') {
        crate::model::join("", abs)
    } else {
        crate::model::join(old_dir, &d.path)
    };
    let Some(resolved) = resolved else {
        return keep();
    };
    let known = |p: &str| c.files.contains(p) || c.dirs.contains(p);
    // The file names of the tree are in NFC (`Corpus::resolve_link`).
    let resolved = if known(&resolved) {
        resolved
    } else {
        crate::hash::nfc(&resolved).into_owned()
    };
    let target = moves.get(&resolved).unwrap_or(&resolved).clone();
    if target == resolved && old_dir == new_dir {
        return keep();
    }
    if !known(&resolved) {
        return keep();
    }
    // A link to a folder keeps its final `/`.
    let slash = if d.path.ends_with('/') && !target.is_empty() {
        "/"
    } else {
        ""
    };
    let path = if d.path.starts_with('/') {
        format!("/{target}{slash}")
    } else {
        format!("{}{slash}", relative(new_dir, &target))
    };
    d.render(&path, d.suffix)
}

/// Returns the relative path from a directory to a repository path.
pub(crate) fn relative(from_dir: &str, to: &str) -> String {
    let a: Vec<&str> = from_dir.split('/').filter(|s| !s.is_empty()).collect();
    let b: Vec<&str> = to.split('/').collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<&str> = vec![".."; a.len() - common];
    parts.extend(&b[common..]);
    parts.join("/")
}

/// Returns the whole lines that cover the byte range.
pub(crate) fn line_span(text: &str, start: usize, end: usize) -> (usize, usize) {
    let a = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let end = end.max(start + 1).min(text.len());
    let b = if text[..end].ends_with('\n') {
        end
    } else {
        text[end..].find('\n').map_or(text.len(), |i| end + i + 1)
    };
    (a, b)
}

pub(crate) fn dedent(item: &str) -> String {
    let indent = item.len() - item.trim_start_matches(' ').len();
    let mut out: String = item
        .lines()
        .map(|l| format!("{}\n", l.get(indent..).unwrap_or(l.trim_start())))
        .collect();
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}

/// Adds an alias to the requirement's inline marker, on its first line.
pub fn add_req_alias(item: &str, alias: &str) -> String {
    if let Some(pos) = item.find("<!-- aliases:") {
        let close = pos + item[pos..].find("-->").unwrap_or(0);
        let list = item[pos + "<!-- aliases:".len()..close].trim();
        let mut all: Vec<&str> = list
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if !all.contains(&alias) {
            all.push(alias);
        }
        return format!(
            "{}<!-- aliases: {} -->{}",
            &item[..pos],
            all.join(", "),
            &item[close + 3..]
        );
    }
    let first_end = item.find('\n').unwrap_or(item.len());
    let (first, rest) = item.split_at(first_end);
    format!("{} <!-- aliases: {alias} -->{rest}", first.trim_end())
}

/// Adds aliases to the front matter. If the front matter does not exist, it
/// creates it.
pub fn add_aliases(text: &str, add: &[String]) -> String {
    edit_aliases(text, add, None)
}

/// Adds aliases to the front matter, and drops the alias `drop` from it. It
/// compares the names in their canonical form, as the lookup does.
pub fn edit_aliases(text: &str, add: &[String], drop: Option<&str>) -> String {
    let Some((fm, body_at)) = frontmatter::split(text) else {
        return format!("---\n{}---\n{text}", alias_block(add));
    };
    let fm_start = text.len() - text[3..].len() + if text[3..].starts_with("\r\n") { 2 } else { 1 };
    let mut existing: Vec<String> = match frontmatter::parse(fm, 2)
        .ok()
        .and_then(|f| f.get("aliases").map(|v| v.0.clone()))
    {
        Some(Value::Str(s)) if !s.is_empty() => vec![s],
        Some(Value::List(l)) => l,
        _ => Vec::new(),
    };
    if let Some(d) = drop {
        let d = crate::model::canonical(d);
        existing.retain(|a| crate::model::canonical(a) != d);
    }
    for a in add {
        if !existing.contains(a) {
            existing.push(a.clone());
        }
    }
    // Remove the old `aliases` entry (its key line and its continuation lines).
    let mut kept = String::new();
    let mut skipping = false;
    let mut inserted = false;
    for line in fm.split_inclusive('\n') {
        let is_key = !line.starts_with([' ', '\t', '-']) && !line.trim().is_empty();
        if skipping && is_key {
            skipping = false;
        }
        if is_key && line.starts_with("aliases:") {
            skipping = true;
            kept.push_str(&alias_block(&existing));
            inserted = true;
            continue;
        }
        if !skipping {
            kept.push_str(line);
        }
    }
    if !inserted {
        if !kept.is_empty() && !kept.ends_with('\n') {
            kept.push('\n');
        }
        kept.push_str(&alias_block(&existing));
    }
    let fm_end = fm_start + fm.len();
    format!(
        "{}{}{}{}",
        &text[..fm_start],
        kept,
        &text[fm_end..body_at],
        &text[body_at..]
    )
}

fn alias_block(aliases: &[String]) -> String {
    let mut s = String::from("aliases:\n");
    for a in aliases {
        let quoted = a.contains(": ")
            || a.contains(" #")
            || a.starts_with(['"', '\'', '[', '{', '&', '*', '!', '-', '#']);
        if quoted {
            s.push_str(&format!(
                "  - \"{}\"\n",
                a.replace('\\', "\\\\").replace('"', "\\\"")
            ));
        } else {
            s.push_str(&format!("  - {a}\n"));
        }
    }
    s
}

pub(crate) fn read(repo: &Repo, path: &str) -> Result<String, Fatal> {
    let bytes = std::fs::read(repo.root.join(path)).map_err(|e| {
        // A link whose target is gone: the file system says only "not found".
        let dangling = e.kind() == std::io::ErrorKind::NotFound
            && std::fs::symlink_metadata(repo.root.join(path)).is_ok_and(|m| m.is_symlink());
        if dangling {
            Fatal::Refused(format!(
                "{path} is a link that points to nothing; the command does not write or move through a link, so nothing changed"
            ))
        } else {
            Fatal::Io(format!("{path}: {e}"))
        }
    })?;
    String::from_utf8(bytes).map_err(|_| not_utf8(path))
}

/// Reads a document that the command edits. A file that starts with a byte
/// order mark (BOM) stops the command: the reader of the front matter does not
/// read a front matter after a BOM, so an edit would put a new front matter
/// before the BOM or leave the old one as body text.
pub(crate) fn read_to_edit(repo: &Repo, path: &str) -> Result<String, Fatal> {
    let text = read(repo, path)?;
    refuse_bom(path, &text)?;
    Ok(text)
}

/// The stop for a text that starts with a BOM (exit code 4, nothing written).
pub(crate) fn refuse_bom(path: &str, text: &str) -> Result<(), Fatal> {
    if text.starts_with('\u{feff}') {
        return Err(Fatal::Io(format!(
            "{path}: the file starts with a byte order mark (BOM), so spec-dna reads no front matter in it and the command cannot edit it; remove the BOM, commit, then run the command again"
        )));
    }
    Ok(())
}

/// The stop for a file that is not valid UTF-8: a text of it would have U+FFFD
/// for each byte that is no UTF-8, and the command would write that text.
pub(crate) fn not_utf8(path: &str) -> Fatal {
    not_utf8_all(&[path.to_string()])
}

/// The stop for files that are not valid UTF-8. It names each path, in the
/// order of `paths`, and not the text of a file.
pub(crate) fn not_utf8_all(paths: &[String]) -> Fatal {
    Fatal::Io(match paths {
        [path] => format!(
            "{path}: the file is not valid UTF-8, so the command cannot read it as text without a change of its bytes; convert it to UTF-8, commit, then run the command again"
        ),
        _ => format!(
            "{} files are not valid UTF-8, so the command cannot read them as text without a change of their bytes: {}; convert them to UTF-8, commit, then run the command again",
            paths.len(),
            paths.join(", ")
        ),
    })
}

/// The paths of `paths` whose bytes are not valid UTF-8, in path order, each
/// one once. A file that the command cannot read is not in the list: the read
/// of the command gives its own error.
pub(crate) fn non_utf8_paths<'a>(
    repo: &Repo,
    paths: impl IntoIterator<Item = &'a str>,
) -> Vec<String> {
    let mut bad: Vec<String> = paths
        .into_iter()
        .filter(|p| {
            std::fs::read(repo.root.join(p)).is_ok_and(|b| std::str::from_utf8(&b).is_err())
        })
        .map(str::to_string)
        .collect();
    bad.sort();
    bad.dedup();
    bad
}

/// Stops the command when a file of `paths` is not valid UTF-8, and names each
/// such file. The check reads bytes only, so it runs before the first change.
pub(crate) fn refuse_non_utf8<'a>(
    repo: &Repo,
    paths: impl IntoIterator<Item = &'a str>,
) -> Result<(), Fatal> {
    match non_utf8_paths(repo, paths) {
        bad if bad.is_empty() => Ok(()),
        bad => Err(not_utf8_all(&bad)),
    }
}

/// Writes `text` to `path` in one step: a temporary file, then a rename. The
/// rename replaces a link at `path` and does not write to its target.
/// A file that is replaced keeps its mode. The call does not check the path:
/// the caller runs [`refuse_links`] first, or calls [`write_checked`].
pub fn write(path: &Path, text: &str) -> Result<(), Fatal> {
    write_file(path, text).map_err(|e| Fatal::Io(format!("{}: {e}", path.display())))
}

/// The steps of [`write`]. It returns the error of the file system without
/// change, so a caller can name the path in its own way.
pub(crate) fn write_file(path: &Path, text: &str) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let tmp = write_temp(dir, text.as_bytes())?;
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && meta.is_file()
    {
        let _ = std::fs::set_permissions(&tmp, meta.permissions());
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Writes `text` to the file `rel` (a path from the root of the repository).
/// The steps are: the link guard of [`refuse_links`], the folders of the path,
/// then [`write`]. A link in the path, or a path that leaves the repository,
/// gives a refusal and the call changes nothing. `command` names the command in
/// the refusal. A command that writes more than one file calls [`refuse_links`]
/// once for all paths before the first write, and then calls [`write`].
pub(crate) fn write_checked(
    repo: &Repo,
    command: &str,
    rel: &str,
    text: &str,
) -> Result<(), Fatal> {
    refuse_links(repo, command, [rel])?;
    let full = repo.root.join(rel);
    if let Some(dir) = full.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Fatal::Io(format!("{rel}: {e}")))?;
    }
    write_file(&full, text).map_err(|e| Fatal::Io(format!("{rel}: {e}")))
}

/// Makes a new file in `dir` that holds `bytes`, and returns its path. The name
/// has the id of the process and a count, and the call makes the file with
/// `create_new`. So the call never writes through a name that exists: a link
/// (also a link that points to nothing) or a file with that name gives the next
/// name, and no write leaves the folder. If the write fails, the call removes
/// the file. The caller renames the file, or removes it.
pub(crate) fn write_temp(dir: &Path, bytes: &[u8]) -> std::io::Result<std::path::PathBuf> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    for _ in 0..1000 {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let tmp = dir.join(format!(".spec-dna-{}-{n}.tmp", std::process::id()));
        let made = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp);
        match made {
            Ok(mut f) => {
                return match f.write_all(bytes) {
                    Ok(()) => Ok(tmp),
                    Err(e) => {
                        drop(f);
                        let _ = std::fs::remove_file(&tmp);
                        Err(e)
                    }
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "cannot find a free name for a temporary file",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_in_front_matter() {
        assert_eq!(
            add_aliases("# T\n", &["a/b".into()]),
            "---\naliases:\n  - a/b\n---\n# T\n"
        );
        assert_eq!(
            add_aliases(
                "---\nstatus: active\naliases: [x]\nowner: me\n---\n# T\n",
                &["a/b".into()]
            ),
            "---\nstatus: active\naliases:\n  - x\n  - a/b\nowner: me\n---\n# T\n"
        );
        assert_eq!(
            add_aliases(
                "---\naliases:\n  - x\n---\n# T\n",
                &["x".into(), "ADR-1".into()]
            ),
            "---\naliases:\n  - x\n  - ADR-1\n---\n# T\n"
        );
        assert_eq!(
            add_aliases("---\nstatus: draft\n---\n", &["a".into()]),
            "---\nstatus: draft\naliases:\n  - a\n---\n"
        );
    }

    #[test]
    fn an_alias_that_is_the_new_id_drops_out() {
        assert_eq!(
            edit_aliases(
                "---\naliases: [a/b, ADR-007]\n---\n# T\n",
                &["x/y".into()],
                Some("a/b")
            ),
            "---\naliases:\n  - ADR-007\n  - x/y\n---\n# T\n"
        );
        assert_eq!(
            edit_aliases(
                "---\naliases:\n  - ADR-007\n---\n# T\n",
                &["x/y".into()],
                Some("ADR-7")
            ),
            "---\naliases:\n  - x/y\n---\n# T\n"
        );
    }

    #[test]
    fn requirement_alias_marker() {
        assert_eq!(
            add_req_alias("- **k**: The x SHALL y.\n", "a/b#k"),
            "- **k**: The x SHALL y. <!-- aliases: a/b#k -->\n"
        );
        assert_eq!(
            add_req_alias(
                "- **k**: The x SHALL y. <!-- aliases: c#k -->\n  more\n",
                "a/b#k"
            ),
            "- **k**: The x SHALL y. <!-- aliases: c#k, a/b#k -->\n  more\n"
        );
    }

    #[test]
    fn relative_paths() {
        assert_eq!(relative("docs/irrigation", "docs/irrigation/x.md"), "x.md");
        assert_eq!(
            relative("docs/irrigation", "docs/harvest/x.md"),
            "../harvest/x.md"
        );
        assert_eq!(relative("", "src/a.rs"), "src/a.rs");
        assert_eq!(relative("docs/a/b", "README.md"), "../../../README.md");
    }

    #[test]
    fn spans_and_dedent() {
        let t = "a\n  - **k**: x\n    - y\nb\n";
        let s = t.find("- **k**").unwrap();
        let e = t.find("b\n").unwrap();
        assert_eq!(line_span(t, s, e - 1), (2, e));
        assert_eq!(dedent("  - **k**: x\n    - y\n"), "- **k**: x\n  - y\n");
    }

    fn corpus(files: &[(&str, &str)]) -> Corpus {
        let cfg = Config::parse(&format!(
            "spec-dna = \"{}\"\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"research\"\n",
            crate::adapters::VERSION
        ))
        .unwrap();
        let docs = files
            .iter()
            .filter(|(p, _)| is_doc_path(p))
            .map(|(p, t)| (p.to_string(), std::sync::Arc::new(crate::parse::parse(t))))
            .collect();
        Corpus::build(
            &cfg,
            files.iter().map(|(p, _)| p.to_string()).collect(),
            docs,
        )
    }

    #[test]
    fn a_batch_rewrite_follows_each_move_in_one_pass() {
        let c = corpus(&[
            ("docs/a/x.md", "# X\n"),
            ("docs/a/y.md", "# Y\n"),
            ("docs/a/img/p.png", ""),
            ("docs/b/z.md", "# Z\n"),
        ]);
        let moves: std::collections::HashMap<String, String> = [
            ("docs/a/x.md", "docs/c/x.md"),
            ("docs/a/y.md", "docs/c/y.md"),
            ("docs/a/img", "docs/c/img"),
            ("docs/a/img/p.png", "docs/c/img/p.png"),
        ]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
        // A document that does not move: only the moved targets change.
        let text = "[x](a/x.md#k) and [y](a/y.md), [z](b/z.md), [dir](a/img/), [self](#top)\n";
        assert_eq!(
            rewrite_links(text, "docs", "docs", &moves, &c),
            "[x](c/x.md#k) and [y](c/y.md), [z](b/z.md), [dir](c/img/), [self](#top)\n"
        );
        // A document that moves with them: the links to the other moved files
        // stay short, and the links to files that stay get a new path.
        let text = "[y](y.md), [z](../b/z.md), [p](img/p.png)\n";
        assert_eq!(
            rewrite_links(text, "docs/a", "docs/c", &moves, &c),
            "[y](y.md), [z](../b/z.md), [p](img/p.png)\n"
        );
        let text = "[z](../b/z.md)\n";
        assert_eq!(
            rewrite_links(text, "docs/a", "docs/d/e", &moves, &c),
            "[z](../../b/z.md)\n"
        );
    }

    #[test]
    fn a_rewrite_reads_angle_brackets_escapes_titles_definitions_and_images() {
        let c = corpus(&[("docs/a/x y.md", "# X\n"), ("docs/a/z.md", "# Z\n")]);
        let moves: std::collections::HashMap<String, String> =
            [("docs/a/x y.md".to_string(), "docs/b/x y.md".to_string())].into();
        let text = [
            "[a](<x y.md#k> \"t\") [b](x%20y.md) [c](x%20y.md 'title') ![d](<x y.md>)",
            "[e](x%2520y.md) [f](<z.md>) [g](z.md#k \"t\") [h](<https://e.org/x y.md>)",
            "",
            "[i]: <x y.md> \"t\"",
            "[j]:   x%20y.md#k",
            "",
            "[k]( <x y.md> )",
            "[m](<x y.md",
            "```",
            "[n](x%20y.md)",
            "```",
            "",
        ]
        .join("\n");
        let want = [
            "[a](<../b/x y.md#k> \"t\") [b](../b/x%20y.md) [c](../b/x%20y.md 'title') ![d](<../b/x y.md>)",
            "[e](x%2520y.md) [f](<z.md>) [g](z.md#k \"t\") [h](<https://e.org/x y.md>)",
            "",
            "[i]: <../b/x y.md> \"t\"",
            "[j]:   ../b/x%20y.md#k",
            "",
            "[k]( <../b/x y.md> )",
            "[m](<x y.md",
            "```",
            "[n](x%20y.md)",
            "```",
            "",
        ]
        .join("\n");
        assert_eq!(rewrite_links(&text, "docs/a", "docs/a", &moves, &c), want);
    }

    /// The forms of a link to `docs/procedures/prime(1).md` (the table of
    /// `tests/link_table.rs`), each as the body of a document at `docs/notes`.
    fn table() -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for line in include_str!("../tests/fixtures/link_forms/table.txt").lines() {
            if let Some(label) = line.strip_prefix("=== ") {
                out.push((label.to_string(), String::new()));
            } else if let Some(last) = out.last_mut() {
                last.1.push_str(line);
                last.1.push('\n');
            }
        }
        out.into_iter()
            .map(|(l, b)| (l, b.replace("\\r", "\r").replace("\\t", "\t")))
            .collect()
    }

    #[test]
    fn a_rewrite_follows_each_form_of_the_table_that_check_reads() {
        // `import` and `upgrade` call `rewrite_links` too: one result for all.
        let c = corpus(&[
            ("docs/procedures/prime(1).md", "# P\n"),
            ("docs/img/a.png", ""),
        ]);
        let moves: std::collections::HashMap<String, String> = [(
            "docs/procedures/prime(1).md".to_string(),
            "docs/procedures/deep/moved.md".to_string(),
        )]
        .into();
        let old = "docs/procedures/prime(1).md";
        let mut wrong = Vec::new();
        for (label, body) in table() {
            let got = rewrite_links(&body, "docs/notes", "docs/notes", &moves, &c);
            let (ok, bad): (Vec<_>, Vec<_>) = crate::parse::link_dests(&got)
                .into_iter()
                .partition(|d| d.located);
            // A link that `check` reads is one that the rewrite wrote or left.
            let to_old = ok.iter().any(|d| {
                Dest::parse(&got[d.range.clone()])
                    .and_then(|x| crate::model::join("docs/notes", &x.path))
                    .is_some_and(|p| p == old)
            });
            if to_old || !bad.is_empty() || got == body {
                wrong.push(format!("{label}: {got:?}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_destination_is_split_on_the_text_that_the_reader_gives() {
        // `\#` and `\?` are a mark for the reader, so they end the path.
        let d = Dest::parse("../a.md\\#steps").unwrap();
        assert_eq!(d.path, "../a.md");
        assert_eq!(d.suffix, "\\#steps");
        assert_eq!(d.anchor().as_deref(), Some("steps"));
        let d = Dest::parse("<../a\\(1\\).md\\?q=1\\#s>").unwrap();
        assert_eq!(d.path, "../a(1).md");
        assert_eq!(d.suffix, "\\?q=1\\#s");
        assert!(d.anchor().is_none());
        // An escaped backslash is no escape of the mark after it.
        let d = Dest::parse("a\\\\#s").unwrap();
        assert_eq!(d.path, "a\\");
        assert_eq!(d.suffix, "#s");
        // A URL with an escape is no path.
        assert!(Dest::parse("https:\\/\\/e.org/a").is_none());
    }

    #[test]
    fn a_rewrite_keeps_an_escaped_mark_and_an_escaped_slash() {
        let c = corpus(&[("docs/a/x.md", "# X\n"), ("docs/a/z.md", "# Z\n")]);
        let moves: std::collections::HashMap<String, String> =
            [("docs/a/x.md".to_string(), "docs/b/y.md".to_string())].into();
        let text = [
            "[a](x.md\\#s) [b](x.md\\?q=1) [c](<x.md\\#s> \"t\")",
            "[d](x.md#s) [e](..\\/a\\/x.md\\#s) [f](z.md)",
            "",
            "[r]: x.md\\#s",
            "",
        ]
        .join("\n");
        let want = text
            .replace("(x.md", "(../b/y.md")
            .replace("(<x.md", "(<../b/y.md")
            .replace("[r]: x.md", "[r]: ../b/y.md")
            .replace("(..\\/a\\/x.md", "(..\\/b\\/y.md");
        assert_eq!(rewrite_links(&text, "docs/a", "docs/a", &moves, &c), want);
    }

    #[test]
    fn a_rewrite_reads_parentheses_fences_and_code_as_check_does() {
        // `import` and `upgrade` call `rewrite_links` too.
        let c = corpus(&[("docs/a/x(1).md", "# X\n"), ("docs/a/z.md", "# Z\n")]);
        let moves: std::collections::HashMap<String, String> =
            [("docs/a/x(1).md".to_string(), "docs/b/y.md".to_string())].into();
        let text = [
            "[a](x(1).md) [b](<x(1).md> \"t\") [c](x%281%29.md#k) [d](z.md) ![e](x(1).md)",
            "",
            "[r]: x(1).md \"t\"",
            "",
            "`[f](x(1).md)` and ``[g](x(1).md)``",
            "````",
            "[h](x(1).md)",
            "```",
            "[i](x(1).md)",
            "````",
            "~~~",
            "[j](x(1).md)",
            "~~~",
            "    [k](x(1).md)",
            "",
            "<div>[l](x(1).md)</div>",
            "",
            "[m](x(1).md)",
            "",
        ]
        .join("\n");
        let want = text
            .replace("[a](x(1).md)", "[a](../b/y.md)")
            .replace("[b](<x(1).md>", "[b](<../b/y.md>")
            .replace("[c](x%281%29.md#k)", "[c](../b/y.md#k)")
            .replace("![e](x(1).md)", "![e](../b/y.md)")
            .replace("[r]: x(1).md", "[r]: ../b/y.md")
            .replace("[m](x(1).md)", "[m](../b/y.md)");
        assert_eq!(rewrite_links(&text, "docs/a", "docs/a", &moves, &c), want);
    }

    #[test]
    fn a_destination_keeps_its_style_when_it_is_written_again() {
        let d = Dest::parse("<../a%2fb%c3%a9.md#top>").unwrap();
        assert_eq!(d.path, "../a/b\u{e9}.md");
        assert_eq!(d.suffix, "#top");
        assert_eq!(d.anchor().as_deref(), Some("top"));
        assert_eq!(
            d.render("../c/d\u{e9}.md", "#top"),
            "<..%2fc%2fd%c3%a9.md#top>"
        );
        // A new path with a space needs an escape in a plain destination, and
        // none in angle brackets.
        assert_eq!(
            Dest::parse("a.md").unwrap().render("b c.md", ""),
            "b%20c.md"
        );
        assert_eq!(
            Dest::parse("<a.md>").unwrap().render("b c.md", ""),
            "<b c.md>"
        );
        // A text that is no path of the repository.
        for no in [
            "",
            "<a.md",
            "https://e.org/a",
            "//e.org/a",
            "mailto:a@b.c",
            "%ff.md",
        ] {
            assert!(Dest::parse(no).is_none(), "{no}");
        }
        assert_eq!(percent_decode("a%2").as_deref(), Some("a%2"));
        assert_eq!(percent_decode("%C3%A9").as_deref(), Some("\u{e9}"));
    }

    /// Makes a folder with a `.git` folder, so that `Repo::discover` finds it,
    /// and a folder outside it. The last value is the base folder of both.
    #[cfg(unix)]
    fn linked_case(name: &str) -> (Repo, std::path::PathBuf, std::path::PathBuf) {
        let base = std::env::temp_dir().join(format!("spec-dna-mvw-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("repo");
        let outside = base.join("outside");
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        (Repo::discover(&root).unwrap(), outside, base)
    }

    #[cfg(unix)]
    #[test]
    fn write_checked_writes_a_new_file_and_its_folders() {
        let (repo, _, base) = linked_case("plain");
        write_checked(&repo, "x", "a/b/c.md", "text\n").unwrap();
        assert_eq!(
            std::fs::read_to_string(repo.root.join("a/b/c.md")).unwrap(),
            "text\n"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn write_checked_refuses_a_link_at_the_file_or_in_a_folder() {
        use std::os::unix::fs::symlink;
        let (repo, outside, base) = linked_case("links");
        let victim = outside.join("victim.txt");
        std::fs::write(&victim, "kept\n").unwrap();
        std::fs::create_dir_all(repo.root.join("d")).unwrap();
        // A link to a file, a link to nothing, and a link to a folder.
        symlink(&victim, repo.root.join("d/file.md")).unwrap();
        symlink(outside.join("none.txt"), repo.root.join("d/none.md")).unwrap();
        symlink(&outside, repo.root.join("d/dir")).unwrap();
        let before = std::fs::metadata(&victim).unwrap().modified().unwrap();
        for rel in [
            "d/file.md",
            "d/none.md",
            "d/dir/new.md",
            "d/dir/deep/new.md",
        ] {
            let err = write_checked(&repo, "x", rel, "text\n").expect_err(rel);
            assert!(
                matches!(&err, Fatal::Refused(m)
                    if m.contains("the symbolic link") && m.ends_with("so nothing changed")),
                "{rel}: {}",
                err.message()
            );
        }
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "kept\n");
        assert_eq!(
            std::fs::metadata(&victim).unwrap().modified().unwrap(),
            before
        );
        let mut names: Vec<_> = std::fs::read_dir(&outside)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["victim.txt"], "a file was made outside");
        // A path that leaves the repository is a refusal too.
        assert!(write_checked(&repo, "x", "../outside/new.md", "t").is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn write_keeps_the_mode_of_the_file_that_it_replaces() {
        use std::os::unix::fs::PermissionsExt;
        let (repo, _, base) = linked_case("mode");
        let at = repo.root.join("run.sh");
        std::fs::write(&at, "old\n").unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o750)).unwrap();
        write(&at, "new\n").unwrap();
        assert_eq!(std::fs::read_to_string(&at).unwrap(), "new\n");
        let mode = std::fs::metadata(&at).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o750);
        let _ = std::fs::remove_dir_all(&base);
    }
}
