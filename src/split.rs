//! `spec-dna mv <source>... <dest>` for requirements and sections: a split
//! (ADR 0001, amendment "batch split"). One command moves several
//! requirements, or whole sections, into a new requirements, interface or rule
//! document, or into one that exists. A source is `<doc-id>#<key>` (a requirement)
//! or `<doc-id>#<anchor>` (a section with its subsections). A new destination
//! gets front matter and a title. Links to a moved key or section follow it.
//!
//! Each moved requirement whose id is in the base tree (HEAD) keeps that id as
//! an alias. A key that is new in the change gets no alias, because no
//! reference can use its old id yet.
//!
//! A preservation check runs before any file changes. It compares the
//! requirement text without link destinations, because the move rewrites
//! links. The check has these conditions:
//!
//! - The requirement hashes of all documents are the same multiset.
//! - Every requirement id resolves, to a requirement with the same hash (a new
//!   key at its new id).
//! - The locked text of every accepted decision is the same (a link
//!   destination is not locked text).
//! - No error diagnostic is new. SD641 and SD642 do not count (design 0.8.0,
//!   D54): a move can change what a summary must pin. The move writes no pin,
//!   and `mv` names the summaries whose frontier it changed.
//!
//! If a check fails, `mv` changes no file and exits with code 1.
//!
//! `spec-dna mv <doc> --split` (ADR 0047, "The split") proposes one part for
//! each level 2 section of a document and moves each part with the section
//! move above. It plans and checks every part in memory before it writes a
//! file, so a check that fails on a later part changes no file.

use crate::config::Config;
use crate::diag::{Code, Diag, Severity};
use crate::hash::Hash;
use crate::model::{Corpus, DocType, Res, is_doc_path, join, same_heading};
use crate::mv::{add_req_alias, dedent, line_span, parent, read, relative, write};
use crate::parse::parse;
use crate::parse::{FLAG_BCP14, FLAG_REQUIREMENT, FLAG_STATUS_WORD};
use crate::repo::{Fatal, Repo};
use crate::templates::title_of;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Returns the whole lines of a requirement list item, without the blank
/// lines after it. The range of a list item can end after a blank line. A
/// cut or an insert at that end would join the next paragraph to an item as
/// a lazy continuation line, and change its text.
pub(crate) fn item_span(text: &str, start: usize, end: usize) -> (usize, usize) {
    let (a, mut b) = line_span(text, start, end);
    while b > a + 1 && text[..b].ends_with("\n\n") {
        b -= 1;
    }
    (a, b)
}

/// The counts of the preservation check: requirement hashes compared, ids
/// that resolve and accepted decisions compared.
type Counts = (usize, usize, usize);

/// The result of a split.
pub struct Split {
    pub to: String,
    pub to_path: String,
    pub to_type: DocType,
    pub created: bool,
    /// The old global ids of the moved requirements.
    pub moved: Vec<String>,
    /// The old ids that stay as aliases: the moved ids of the base tree.
    pub aliases: Vec<String>,
    /// The old `<id>#<anchor>` of the moved sections that stay as aliases.
    pub section_aliases: Vec<String>,
    pub sections: usize,
    /// The companion rows that moved with the requirements.
    pub companion_rows: usize,
    /// Each moved section leaves its heading with a one-line pointer.
    pub pointers: usize,
    /// Moved amendment sections of a decision whose text can change its
    /// outcome: candidates for a superseding decision. `mv` never writes one.
    pub supersede_candidates: Vec<String>,
    pub files: Vec<String>,
    /// Requirement hashes compared, ids that resolve, accepted decisions
    /// compared.
    pub preserved: Counts,
    /// The roll-up documents whose pins the move makes stale (D54).
    pub summaries: Vec<String>,
}

/// Options of a split.
#[derive(Default)]
pub struct Opts {
    /// The type of a new destination. Default: the type of its root, or
    /// `research` for the history of a decision, or the type of the source.
    pub ty: Option<DocType>,
    /// The name of the command in a refusal. `None` is `mv`. `history` sets
    /// its own name.
    pub command: Option<&'static str>,
}

enum Part {
    Req { doc: u32, req: usize },
    Section { doc: u32, first: usize, last: usize },
}

impl Part {
    fn doc(&self) -> u32 {
        match *self {
            Part::Req { doc, .. } | Part::Section { doc, .. } => doc,
        }
    }
}

/// A group of companion rows, with the byte ranges of their source lines.
type CompanionCut = (Companion, Vec<(usize, usize)>);

/// A group of companion rows of one source section: they go to the section
/// of the destination that matches the same configured name.
struct Companion {
    name: String,
    heading: String,
    /// The header and separator lines of the source table, or `None` for
    /// list items.
    header: Option<String>,
    columns: usize,
    rows: Vec<String>,
}

/// Moves the requirements and sections that `sources` name to `dest`.
/// `base` is the corpus of the base tree (HEAD), or `None` if there is no
/// commit. Then every moved id gets an alias.
pub fn run(
    repo: &Repo,
    config: &Config,
    c: &Corpus,
    base: Option<&Corpus>,
    sources: &[String],
    dest: &str,
    opts: &Opts,
) -> Result<Split, Fatal> {
    let parts = parse_sources(c, sources)?;
    let how = How {
        opts,
        overlay: &HashMap::new(),
        add_headings: false,
    };
    let planned = plan(repo, config, c, base, parts, dest, &how)?;
    write_all(repo, opts.command.unwrap_or("mv"), &planned.changed)?;
    Ok(planned.split)
}

/// How `plan` moves its parts.
struct How<'a> {
    opts: &'a Opts,
    /// The texts that an earlier plan writes, by path. They come before the
    /// files of the working tree.
    overlay: &'a HashMap<String, String>,
    /// A new destination gets the headings that its type requires.
    add_headings: bool,
}

/// The result of a move that passed the preservation check, not yet written.
struct Planned {
    split: Split,
    /// The new text of each file that the move writes.
    changed: HashMap<String, String>,
    /// The headings that the new destination got.
    headings: Vec<String>,
}

fn write_all(repo: &Repo, command: &str, changed: &HashMap<String, String>) -> Result<(), Fatal> {
    let mut paths: Vec<&String> = changed.keys().collect();
    paths.sort();
    // A link in a path stops the move before the first write.
    crate::mv::refuse_links(repo, command, paths.iter().map(|p| p.as_str()))?;
    for p in paths {
        let at = repo.root.join(p);
        if let Some(dir) = at.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Fatal::Io(e.to_string()))?;
        }
        write(&at, &changed[p])?;
    }
    Ok(())
}

/// True if the document `o` has a link that `check` reads to a section or a
/// key of a file of `sources`.
fn links_into(c: &Corpus, o: &crate::model::Doc, sources: &HashSet<&str>) -> bool {
    o.parsed.refs.iter().any(|r| {
        r.kind != crate::parse::RefKind::Wiki
            && matches!(
                c.resolve_link(&o.path, &r.target),
                crate::model::LinkRes::File(ref p, _, Some(_)) if sources.contains(p.as_str())
            )
    })
}

fn plan(
    repo: &Repo,
    config: &Config,
    c: &Corpus,
    base: Option<&Corpus>,
    parts: Vec<Part>,
    dest: &str,
    how: &How,
) -> Result<Planned, Fatal> {
    let opts = how.opts;
    let load = |p: &str| {
        how.overlay
            .get(p)
            .map_or_else(|| read(repo, p), |t| Ok(t.clone()))
    };
    // A document that the move edits: a BOM stops the move.
    let load_edit = |p: &str| {
        let text = load(p)?;
        crate::mv::refuse_bom(p, &text)?;
        Ok::<String, Fatal>(text)
    };
    let first_doc = parts[0].doc();
    let (dest_doc, to_path, to_id, to_type) = destination(repo, config, c, first_doc, dest, opts)?;
    let created = dest_doc.is_none();
    let pointer = to_type == DocType::Research;

    // The history of a decision: only amendment and history sections move,
    // and only into a research document. The locked text stays.
    for p in &parts {
        let d = &c.docs[p.doc() as usize];
        if d.ty != DocType::Decision {
            continue;
        }
        if let Part::Section { first, last, .. } = *p
            && let Some(i) =
                (first..=last).find(|i| !d.amendments.contains(i) && !d.history.contains(i))
        {
            return Err(Fatal::Usage(format!(
                "`{}#{}` is locked text of the decision `{}`; only its amendment and history sections (`amendment-sections`, `history-sections`) can move",
                d.id, d.parsed.chunks[i].anchor, d.id
            )));
        }
        if !pointer {
            return Err(Fatal::Usage(format!(
                "the history of the decision `{}` moves only into a `research` document; `{to_id}` has the type `{}`",
                d.id,
                to_type.name()
            )));
        }
    }

    // The section ranges of each source document, and the requirements that
    // a moved section already contains.
    let mut in_section: HashSet<(u32, usize)> = HashSet::new();
    let mut ranges: HashMap<u32, Vec<(usize, usize)>> = HashMap::new();
    for p in &parts {
        if let Part::Section { doc, first, last } = *p {
            let d = &c.docs[doc as usize];
            ranges.entry(doc).or_default().push((first, last));
            for &r in &d.reqs {
                let ch = d.parsed.reqs[r].chunk as usize;
                if ch >= first && ch <= last {
                    in_section.insert((doc, r));
                }
            }
        }
    }

    // The moved anchors: (source path, key or heading anchor).
    let mut moved_anchors: HashMap<(String, String), String> = HashMap::new();
    // The anchors of the destination, for the anchor that a section gets there.
    let mut seen_anchors: Vec<String> = match dest_doc {
        Some(t) => c.docs[t as usize]
            .parsed
            .chunks
            .iter()
            .map(|ch| ch.anchor.clone())
            .filter(|a| !a.is_empty())
            .collect(),
        // The title of a new document has the anchor of a section with the
        // same words: a link to either one finds the new text.
        None => Vec::new(),
    };
    let mut moved_ids: Vec<String> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    let mut moved_keys: HashMap<u32, HashSet<String>> = HashMap::new();
    let mut section_anchors: Vec<String> = Vec::new();
    let mut section_ids: Vec<String> = Vec::new();
    let mut supersede_candidates: Vec<String> = Vec::new();
    for p in &parts {
        let doc = p.doc();
        let d = &c.docs[doc as usize];
        if Some(doc) == dest_doc {
            return Err(Fatal::Usage(format!("`{}` is already in `{to_id}`", d.id)));
        }
        let reqs: Vec<usize> = match *p {
            Part::Req { req, .. } => vec![req],
            Part::Section { first, last, .. } => {
                for (i, ch) in d.parsed.chunks[first..=last].iter().enumerate() {
                    // A twin of the heading in the old document has no twin
                    // in the new one, so its anchor can change.
                    let there = crate::parse::unique_anchor(
                        &crate::parse::slugify(&ch.heading),
                        &mut seen_anchors,
                    );
                    moved_anchors.insert((d.path.clone(), ch.anchor.clone()), there);
                    section_anchors.push(ch.anchor.clone());
                    let id = format!("{}#{}", d.id, ch.anchor);
                    if d.ty == DocType::Decision
                        && d.amendments.contains(&(first + i))
                        && ch.flags & (FLAG_REQUIREMENT | FLAG_BCP14 | FLAG_STATUS_WORD) != 0
                    {
                        supersede_candidates.push(id.clone());
                    }
                    section_ids.push(id);
                }
                d.reqs
                    .iter()
                    .copied()
                    .filter(|&r| (first..=last).contains(&(d.parsed.reqs[r].chunk as usize)))
                    .collect()
            }
        };
        for r in reqs {
            let key = &d.parsed.reqs[r].key;
            let id = format!("{}#{key}", d.id);
            if moved_ids.contains(&id) {
                continue;
            }
            moved_anchors.insert((d.path.clone(), key.clone()), key.clone());
            moved_ids.push(id);
            keys.push(key.clone());
            moved_keys.entry(doc).or_default().insert(key.clone());
        }
    }
    if !keys.is_empty() && !to_type.has_requirements() {
        return Err(Fatal::Usage(format!(
            "`{to_id}` has the type `{}`; requirements live in a requirements, interface or rule document, so the move would lose {} requirements",
            to_type.name(),
            keys.len()
        )));
    }
    check_names(c, dest_doc, &keys, &section_anchors, &to_id)?;
    // The moved ids that are new in the change: they get no alias.
    let is_new =
        |id: &String| base.is_some_and(|b| !matches!(b.resolve(id), Res::Found(_, Some(_), true)));
    let new_ids: HashSet<String> = moved_ids.iter().filter(|id| is_new(id)).cloned().collect();
    let section_aliases: Vec<String> = section_ids
        .iter()
        .filter(|id| !is_new(id))
        .cloned()
        .collect();
    // Also each name of the key through an alias of the document, such as the
    // id that an earlier move of the document kept.
    let alias = |item: &str, d: &crate::model::Doc, key: &str| {
        let id = format!("{}#{key}", d.id);
        if new_ids.contains(&id) {
            return item.to_string();
        }
        d.aliases
            .iter()
            .map(|a| format!("{a}#{key}"))
            .filter(|a| base.is_some_and(|b| matches!(b.resolve(a), Res::Found(_, Some(_), true))))
            .fold(add_req_alias(item, &id), |item, a| add_req_alias(&item, &a))
    };

    let anchor_there = |file: &str, frag: &str| {
        moved_anchors
            .get(&(file.to_string(), frag.to_string()))
            .cloned()
    };

    // The files that the plan reads from the tree: the source documents, the
    // destination and each document with a link to a moved part. A file that
    // is not valid UTF-8 stops the plan, and the message names each of them.
    // The stop comes where the plan first reads such a file, so each other
    // check of the plan keeps its place.
    let bad: Vec<String> = {
        let from_parts: HashSet<&str> = moved_anchors.keys().map(|m| m.0.as_str()).collect();
        let dest_path = dest_doc.map(|t| c.docs[t as usize].path.as_str());
        let reads = c
            .docs
            .iter()
            .filter(|o| {
                from_parts.contains(o.path.as_str())
                    || Some(o.path.as_str()) == dest_path
                    || links_into(c, o, &from_parts)
            })
            .map(|o| o.path.as_str())
            .filter(|p| !how.overlay.contains_key(*p));
        crate::mv::non_utf8_paths(repo, reads)
    };
    let stop_bad = || crate::mv::not_utf8_all(&bad);
    if parts
        .iter()
        .any(|p| bad.contains(&c.docs[p.doc() as usize].path))
    {
        return Err(stop_bad());
    }

    // Cut the parts out of their source documents. A cut has a replacement:
    // empty, or the pointer of a section that moved into a reference document.
    let mut texts: HashMap<String, String> = HashMap::new();
    let mut cuts: HashMap<u32, Vec<(usize, usize, String)>> = HashMap::new();
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    let mut sections: Vec<String> = Vec::new();
    let mut pointers = 0;
    for p in &parts {
        let doc = p.doc();
        let d = &c.docs[doc as usize];
        if !texts.contains_key(&d.path) {
            texts.insert(d.path.clone(), load_edit(&d.path)?);
        }
        let text = &texts[&d.path];
        match *p {
            Part::Req { req, .. } => {
                if in_section.contains(&(doc, req)) {
                    continue;
                }
                let r = &d.parsed.reqs[req];
                let (a, b) = item_span(text, r.start as usize, r.end as usize);
                let item = alias(&dedent(&text[a..b]), d, &r.key);
                let before = lines_before(text, a);
                let item = map_links_checked_at(&d.path, &item, before, &|l| {
                    retarget_to(l, &d.path, &to_path, &anchor_there, &to_path, c)
                })?;
                let ch = &d.parsed.chunks[r.chunk as usize];
                let heading = if ch.level <= 1 {
                    "Requirements".to_string()
                } else {
                    ch.heading.clone()
                };
                match groups.iter_mut().find(|g| same_heading(&g.0, &heading)) {
                    Some(g) => g.1.push(item),
                    None => groups.push((heading, vec![item])),
                }
                cuts.entry(doc).or_default().push((a, b, String::new()));
            }
            Part::Section { first, last, .. } => {
                let chunks = &d.parsed.chunks;
                let (a, b) = (chunks[first].start as usize, chunks[last].end as usize);
                let mut body = text[a..b].to_string();
                // Alias markers, from the last requirement to the first, so
                // that the offsets stay valid.
                let mut reqs: Vec<usize> = d
                    .reqs
                    .iter()
                    .copied()
                    .filter(|&r| (first..=last).contains(&(d.parsed.reqs[r].chunk as usize)))
                    .collect();
                reqs.sort_by_key(|&r| std::cmp::Reverse(d.parsed.reqs[r].start));
                for r in reqs {
                    let req = &d.parsed.reqs[r];
                    let (x, y) = item_span(text, req.start as usize, req.end as usize);
                    let item = alias(&text[x..y], d, &req.key);
                    body.replace_range(x - a..y - a, &item);
                }
                let body = shift_headings(&body, 2 - i32::from(chunks[first].level));
                let body = map_links_checked_at(&d.path, &body, lines_before(text, a), &|l| {
                    retarget_to(l, &d.path, &to_path, &anchor_there, &to_path, c)
                })?;
                sections.push(body);
                // The heading stays with a one-line pointer. Thus a reader of
                // the old document, and a prose reference to the section,
                // finds the moved text.
                let keep = {
                    pointers += 1;
                    let heading_line = text[a..b].lines().next().unwrap_or("").trim_end();
                    format!(
                        "{heading_line}\n\nThis section moved to [{}]({}#{}).\n\n",
                        title_of(&to_id),
                        relative(parent(&d.path), &to_path),
                        anchor_there(&d.path, &chunks[first].anchor).unwrap_or_default()
                    )
                };
                cuts.entry(doc).or_default().push((a, b, keep));
            }
        }
    }

    // The companion rows of the moved requirements move with them.
    let mut companions: Vec<Companion> = Vec::new();
    for (&doc, moving) in &moved_keys {
        let d = &c.docs[doc as usize];
        if !texts.contains_key(&d.path) {
            texts.insert(d.path.clone(), load_edit(&d.path)?);
        }
        let text = &texts[&d.path];
        let names = &config.roots[d.root].companion_sections[d.ty as usize];
        let skip = ranges.get(&doc).cloned().unwrap_or_default();
        let found = companion_rows(d, text, names, moving, &skip).map_err(Fatal::Refused)?;
        for (group, lines) in found {
            let rows = group
                .rows
                .iter()
                .map(|r| {
                    map_links_checked(&d.path, r, &|l| {
                        retarget_to(l, &d.path, &to_path, &anchor_there, &to_path, c)
                    })
                })
                .collect::<Result<Vec<_>, Fatal>>()?;
            companions.push(Companion { rows, ..group });
            cuts.entry(doc)
                .or_default()
                .extend(lines.into_iter().map(|(a, b)| (a, b, String::new())));
        }
    }
    let companion_count: usize = companions.iter().map(|g| g.rows.len()).sum();

    // The source documents without the moved parts, with their links updated.
    let mut changed: HashMap<String, String> = HashMap::new();
    for (doc, mut ranges) in cuts {
        let d = &c.docs[doc as usize];
        let mut text = texts[&d.path].clone();
        // The check of the links runs on the text as the person has it, so a
        // message names a line that exists there.
        map_links_checked(&d.path, &text, &|l| {
            retarget_to(l, &d.path, &d.path, &anchor_there, &to_path, c)
        })?;
        ranges.sort_by_key(|r| std::cmp::Reverse(r.0));
        for (a, b, keep) in ranges {
            let b = if keep.is_empty() && text[..a].ends_with("\n\n") && text[b..].starts_with('\n')
            {
                b + 1
            } else {
                b
            };
            text.replace_range(a..b, &keep);
        }
        let text = drop_empty_headings(&text, &groups);
        let text = map_links_checked(&d.path, &text, &|l| {
            retarget_to(l, &d.path, &d.path, &anchor_there, &to_path, c)
        })?;
        changed.insert(d.path.clone(), format!("{}\n", text.trim_end()));
    }

    // The destination.
    let dest_root = config
        .root_of(&to_path)
        .unwrap_or(c.docs[first_doc as usize].root);
    let dest_names = &config.roots[dest_root].companion_sections[to_type as usize];
    let mut headings = Vec::new();
    // The text that moves into the destination, for the check of its labels.
    let incoming: Vec<String> = sections
        .iter()
        .cloned()
        .chain(groups.iter().flat_map(|g| g.1.iter().cloned()))
        .collect();
    let new_dest = match dest_doc {
        None => {
            let src = &c.docs[first_doc as usize];
            let root = &config.roots[dest_root];
            let mut fm = String::new();
            let placed = config
                .layers
                .place_type(root.rel(&to_path))
                .or(root.default_type);
            if root.single_type.is_none() && Some(to_type) != placed {
                fm.push_str(&format!("type: {}\n", to_type.name()));
            }
            if to_type.has_status() {
                let status = src
                    .status
                    .as_deref()
                    .filter(|s| to_type.statuses().contains(s))
                    .or(crate::templates::first_status(to_type));
                if let Some(s) = status {
                    fm.push_str(&format!("status: {s}\n"));
                }
            }
            let fm = if fm.is_empty() {
                String::new()
            } else {
                format!("---\n{fm}---\n")
            };
            let mut text = format!("{fm}# {}\n", title_of(&to_id));
            if pointer {
                text.push_str(&format!(
                    "\nThis text was split from [{}]({}). The rest of the text is there.\n",
                    src.parsed.title.replace(['[', ']'], ""),
                    relative(parent(&to_path), &src.path)
                ));
            }
            append(&mut text, &blocks(&groups, &sections));
            let text = insert_companions(&text, dest_names, companions).map_err(Fatal::Refused)?;
            let text = if how.add_headings {
                crate::mv::add_headings(config, dest_root, to_type, text, &mut headings)
            } else {
                text
            };
            if section_aliases.is_empty() {
                text
            } else {
                crate::mv::add_aliases(&text, &section_aliases)
            }
        }
        Some(t) => {
            let d = &c.docs[t as usize];
            if bad.contains(&d.path) {
                return Err(stop_bad());
            }
            let text = load_edit(&d.path)?;
            let text = map_links_checked(&d.path, &text, &|l| {
                retarget_to(l, &d.path, &d.path, &anchor_there, &to_path, c)
            })?;
            let text = insert_into(&text, &parse(&text), groups, &sections);
            let text = insert_companions(&text, dest_names, companions).map_err(Fatal::Refused)?;
            if section_aliases.is_empty() {
                text
            } else {
                crate::mv::add_aliases(&text, &section_aliases)
            }
        }
    };
    changed.insert(to_path.clone(), new_dest);

    // Other documents that link to a moved key or section. Each file of `bad`
    // that is left is such a document.
    if !bad.is_empty() {
        return Err(stop_bad());
    }
    let sources: HashSet<&str> = moved_anchors.keys().map(|m| m.0.as_str()).collect();
    for o in &c.docs {
        if changed.contains_key(&o.path) {
            continue;
        }
        if !links_into(c, o, &sources) {
            continue;
        }
        let t = load(&o.path)?;
        let nt = map_links_checked(&o.path, &t, &|l| {
            retarget_to(l, &o.path, &o.path, &anchor_there, &to_path, c)
        })?;
        if nt != t {
            crate::mv::refuse_bom(&o.path, &t)?;
            changed.insert(o.path.clone(), nt);
        }
    }

    // The line end of a document that the move writes, then the definitions
    // of the references that a part uses (and that stay in another part).
    let source_paths: Vec<String> = {
        let mut v: Vec<String> = parts
            .iter()
            .map(|p| c.docs[p.doc() as usize].path.clone())
            .collect();
        v.dedup();
        v
    };
    restore_references(
        &mut changed,
        &source_paths,
        &|p| load(p).ok(),
        &|label_dest, orig, now| retarget_to(label_dest, orig, now, &anchor_there, &to_path, c),
        (&to_path, &incoming),
    )?;
    // Each line that the move writes has the line end of its document. This
    // runs after the copy of the definitions, so the lines of a copy have it.
    for (path, text) in changed.iter_mut() {
        let was = load(path)
            .ok()
            .filter(|_| c.files.contains(path.as_str()))
            .or_else(|| source_paths.first().and_then(|s| load(s).ok()));
        if let Some(was) = was {
            *text = crate::mv::keep_eol(&was, std::mem::take(text));
        }
    }
    // Each moved section has its anchor in the new document.
    {
        let at = parse(&changed[&to_path]);
        for ((file, was), now) in &moved_anchors {
            let is_key = c
                .docs
                .iter()
                .any(|d| d.path == *file && d.parsed.reqs.iter().any(|r| r.key == *was));
            if !is_key && !at.chunks.iter().any(|ch| ch.anchor == *now) {
                return Err(Fatal::Refused(format!(
                    "the section `{was}` of `{file}` would not have the anchor `{now}` in `{to_path}`, so nothing changed"
                )));
            }
        }
    }

    let (preserved, summaries) = preserve(
        config,
        c,
        &changed,
        created.then_some(to_path.as_str()),
        &to_id,
        &new_ids,
        &section_aliases,
        &|p| load(p).ok(),
    )
    .map_err(|e| {
        Fatal::Refused(format!(
            "the move would not preserve the specifications, so nothing changed: {e}"
        ))
    })?;

    let mut files: Vec<String> = changed.keys().cloned().collect();
    files.sort();
    let aliases = moved_ids
        .iter()
        .filter(|id| !new_ids.contains(*id))
        .cloned()
        .collect();
    let split = Split {
        to: to_id,
        to_path,
        to_type,
        created,
        moved: moved_ids,
        aliases,
        section_aliases,
        sections: sections.len(),
        companion_rows: companion_count,
        pointers,
        supersede_candidates,
        files,
        preserved,
        summaries,
    };
    Ok(Planned {
        split,
        changed,
        headings,
    })
}

/// The number of line ends in `text` before the byte `at`.
fn lines_before(text: &str, at: usize) -> u32 {
    u32::try_from(text[..at].matches('\n').count()).unwrap_or(0)
}

/// The reference links of `text` that the reader finds: for each one the
/// label (as the reader gives it, so the reader compares it with a definition
/// with the rules of Markdown: case folding, no outer white space, one space
/// for each run of white space) and the destination, or `None` if no definition
/// gives one. Uses in code are no uses.
fn link_uses(text: &str) -> Vec<(String, Option<String>)> {
    use pulldown_cmark::{Event, LinkType, Parser, Tag};
    let start = crate::frontmatter::split(text).map_or(0, |(_, s)| s);
    let mut found: Vec<(usize, String, Option<String>)> = Vec::new();
    let mut broken: Vec<(usize, String)> = Vec::new();
    {
        let mut callback = |link: pulldown_cmark::BrokenLink<'_>| {
            broken.push((link.span.start, link.reference.to_string()));
            None
        };
        let parser = Parser::new_with_broken_link_callback(
            &text[start..],
            crate::parse::reader_options(),
            Some(&mut callback),
        )
        .into_offset_iter();
        for (ev, range) in parser {
            if let Event::Start(Tag::Link {
                link_type: LinkType::Reference | LinkType::Collapsed | LinkType::Shortcut,
                dest_url,
                id,
                ..
            })
            | Event::Start(Tag::Image {
                link_type: LinkType::Reference | LinkType::Collapsed | LinkType::Shortcut,
                dest_url,
                id,
                ..
            }) = ev
            {
                found.push((range.start, id.to_string(), Some(dest_url.to_string())));
            }
        }
    }
    found.extend(broken.into_iter().map(|(at, l)| (at, l, None)));
    found.sort_by_key(|f| f.0);
    found.into_iter().map(|(_, l, d)| (l, d)).collect()
}

/// The footnote references of `text`: the label, and true if a definition of
/// `text` gives the footnote. The reader reads a reference with no definition
/// as text, so this finds it as the text `[^label]` that no mark of the
/// reader splits.
fn footnote_uses(text: &str) -> Vec<(String, bool)> {
    use pulldown_cmark::{Event, Parser};
    let start = crate::frontmatter::split(text).map_or(0, |(_, s)| s);
    let body = &text[start..];
    let mut out: Vec<(String, bool)> = Vec::new();
    // The runs of text events that touch each other.
    let mut run = String::new();
    let mut end = usize::MAX;
    let flush = |run: &mut String, out: &mut Vec<(String, bool)>| {
        let mut rest = run.as_str();
        while let Some(i) = rest.find("[^") {
            let after = &rest[i + 2..];
            match after.find(']') {
                Some(j) if j > 0 && !after[..j].contains(char::is_whitespace) => {
                    out.push((after[..j].to_string(), false));
                    rest = &after[j + 1..];
                }
                _ => rest = after,
            }
        }
        run.clear();
    };
    for (ev, range) in Parser::new_ext(body, crate::parse::reader_options()).into_offset_iter() {
        match ev {
            Event::Text(t) if range.start == end || run.is_empty() => {
                // An escape is 2 bytes for 1 character: it is no mark.
                if range.len() == t.len() {
                    run.push_str(&t);
                } else {
                    flush(&mut run, &mut out);
                }
                end = range.end;
            }
            Event::Text(t) => {
                flush(&mut run, &mut out);
                if range.len() == t.len() {
                    run.push_str(&t);
                }
                end = range.end;
            }
            Event::FootnoteReference(l) => {
                flush(&mut run, &mut out);
                out.push((l.to_string(), true));
            }
            _ => flush(&mut run, &mut out),
        }
    }
    flush(&mut run, &mut out);
    out
}

/// True if the reader reads `a` and `b` as one label.
fn same_label(a: &str, b: &str) -> bool {
    a == b || {
        let probe = format!("[{a}]: x\n\n[{b}][]\n");
        let mut parser = pulldown_cmark::Parser::new_ext(&probe, crate::parse::reader_options());
        parser.any(|e| {
            matches!(
                e,
                pulldown_cmark::Event::Start(pulldown_cmark::Tag::Link { .. })
            )
        })
    }
}

/// The reference definitions of a text, read once. The reader finds a label
/// with its own rules, so a lookup is the lookup of the reader.
struct Defs<'a> {
    text: &'a str,
    start: usize,
    parser: pulldown_cmark::Parser<'a>,
}

impl<'a> Defs<'a> {
    fn new(text: &'a str) -> Self {
        let start = crate::frontmatter::split(text).map_or(0, |(_, s)| s);
        let mut parser =
            pulldown_cmark::Parser::new_ext(&text[start..], crate::parse::reader_options());
        for _ in parser.by_ref() {}
        Defs {
            text,
            start,
            parser,
        }
    }

    /// The labels of the definitions that win in the text.
    fn labels(&self) -> Vec<String> {
        self.parser
            .reference_definitions()
            .iter()
            .map(|(l, _)| l.to_string())
            .collect()
    }

    /// The definition of `label` that wins (the reader keeps the first one):
    /// its destination and its whole range in the text. The range has the
    /// label, the destination and the title, also over many lines and with the
    /// marks of a container, and no line end at its end.
    fn get(&self, label: &str) -> Option<(String, std::ops::Range<usize>)> {
        self.get_with_title(label).map(|(d, _, r)| (d, r))
    }

    /// `get`, with the title of the definition.
    fn get_with_title(&self, label: &str) -> Option<(String, String, std::ops::Range<usize>)> {
        let def = self.parser.reference_definitions().get(label)?;
        let (a, mut b) = (def.span.start + self.start, def.span.end + self.start);
        while b > a && matches!(self.text.as_bytes()[b - 1], b'\n' | b'\r') {
            b -= 1;
        }
        let title = def
            .title
            .as_ref()
            .map(|t| t.to_string())
            .unwrap_or_default();
        Some((def.dest.to_string(), title, a..b))
    }

    /// Each definition of `label` in the text, in the order of the text: the
    /// destination and the title. The reader keeps the first one, so each one is
    /// taken out of a copy of the text, and the copy is read again.
    fn all(text: &str, label: &str) -> Vec<(String, String)> {
        let mut rest = text.to_string();
        let mut out = Vec::new();
        while out.len() < 50 {
            let found = Defs::new(&rest).get_with_title(label);
            let Some((dest, title, range)) = found else {
                break;
            };
            out.push((dest, title));
            rest.replace_range(range, "");
        }
        out
    }
}

/// The text of a definition as a top-level definition: the marks of a block
/// quote and the indent of a list item go from each line after the first. The
/// copy of a definition goes to the top level of the new text.
fn flat_definition(def: &str) -> String {
    let mut out = String::with_capacity(def.len());
    for (i, line) in def.split_inclusive('\n').enumerate() {
        if i == 0 {
            out.push_str(line);
            continue;
        }
        let mut rest = line.trim_start_matches([' ', '\t']);
        while let Some(r) = rest.strip_prefix('>') {
            rest = r.trim_start_matches([' ', '\t']);
        }
        out.push_str(rest);
    }
    out
}

/// The footnote definitions of a text with their ranges (the whole block with
/// its continuation lines, and no line end at its end), in the order of the text.
fn footnote_defs(text: &str) -> Vec<(String, std::ops::Range<usize>)> {
    use pulldown_cmark::{Event, Parser, Tag};
    let start = crate::frontmatter::split(text).map_or(0, |(_, s)| s);
    let body = &text[start..];
    let mut out = Vec::new();
    for (ev, range) in Parser::new_ext(body, crate::parse::reader_options()).into_offset_iter() {
        if let Event::Start(Tag::FootnoteDefinition(l)) = ev {
            let (a, mut b) = (range.start + start, range.end + start);
            while b > a && matches!(text.as_bytes()[b - 1], b'\n' | b'\r') {
                b -= 1;
            }
            out.push((l.to_string(), a..b));
        }
    }
    out
}

/// The first footnote definition of `label` in `defs`.
fn footnote_def_of<'d>(
    defs: &'d [(String, std::ops::Range<usize>)],
    label: &str,
) -> Option<&'d std::ops::Range<usize>> {
    defs.iter()
        .find(|(l, _)| same_footnote(l, label))
        .map(|d| &d.1)
}

/// True if the reader reads `a` and `b` as one footnote label.
fn same_footnote(a: &str, b: &str) -> bool {
    use pulldown_cmark::{Event, Parser};
    a == b || {
        let probe = format!("[^{a}]: x\n\nu[^{b}]\n");
        Parser::new_ext(&probe, crate::parse::reader_options())
            .any(|e| matches!(e, Event::FootnoteReference(_)))
    }
}

/// The text with its white space as one space: a definition that differs only
/// in its white space is the same definition.
fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text of a footnote definition without its label, white space squeezed:
/// 2 definitions that differ only in the case of the label have the same text.
fn note_body(block: &str) -> String {
    squeeze(block.split_once("]:").map_or(block, |(_, rest)| rest))
}

/// True if two destinations of one definition name the same place: the same
/// text, or the same path (from the folder of `at`) and the same anchor.
fn same_place(a: &str, b: &str, at: &str) -> bool {
    let split = |d: &str| -> (String, String) {
        let (p, f) = d.split_once('#').unwrap_or((d, ""));
        (
            crate::model::join(parent(at), p).unwrap_or_else(|| p.to_string()),
            f.to_string(),
        )
    };
    a == b || split(a) == split(b)
}

/// A label that a written text uses, and that needs its definition.
enum Need {
    Link(String),
    Note(String),
}

/// Writes the edits `(range, text, label)` into `text`, from the last to the
/// first. Two edits that overlap are a refusal that names the label: no edit
/// may write over another.
fn apply_edits(
    path: &str,
    mut text: String,
    mut edits: Vec<(std::ops::Range<usize>, String, String)>,
) -> Result<String, Fatal> {
    edits.sort_by_key(|e| std::cmp::Reverse(e.0.start));
    let mut limit = text.len();
    for (range, new, label) in edits {
        if range.end > limit || range.start > range.end {
            return Err(Fatal::Refused(format!(
                "the move would write 2 definitions over each other in `{path}`: `[{label}]`, so nothing changed. Remove the label that it defines 2 times, then run the command again"
            )));
        }
        text.replace_range(range.clone(), &new);
        limit = range.start;
    }
    Ok(text)
}

/// The text that a part reads with the references and the footnotes that the
/// source gave it. A reference whose definition stays in another part is a text
/// with no link in the part that uses it, and a label that the new document
/// defines in another way is a link to another place. For each written text
/// this puts right, from the first definition of the source (the one that wins
/// in the reader, so the same one as before the move). It collects all the
/// changes of a text, then it writes them once, so the cost does not grow with
/// the number of labels:
///
/// - a use with no definition gets the definition: the text of the source
///   (the whole definition with its title, as a top-level text) with its
///   destination for the new place, at the end of the text. A footnote gets
///   its whole definition with its continuation lines the same way;
/// - a use whose definition in a source document or in a new document names
///   another place, or has another text, gets the definition of the source in
///   the place of the one that wins there;
/// - a label that the moved text uses or defines, in a document that exists
///   and has the label with another destination or another text, stops the
///   move (exit code 1): it names the label and the 2 files. The same
///   destination or text copies nothing.
///
/// A use that no definition of the source gave stays as it is. If a use cannot
/// be put right, the move stops: no reference may change its place or lose its
/// definition. `to` is the destination and the text that moves into it.
fn restore_references(
    changed: &mut HashMap<String, String>,
    sources: &[String],
    load: &dyn Fn(&str) -> Option<String>,
    retarget: &dyn Fn(&str, &str, &str) -> Option<String>,
    (to, incoming): (&str, &[String]),
) -> Result<(), Fatal> {
    let originals: Vec<(String, String)> = sources
        .iter()
        .filter_map(|p| load(p).map(|t| (p.clone(), t)))
        .collect();
    let mut paths: Vec<String> = changed.keys().cloned().collect();
    paths.sort();
    let stop = |label: &str, path: &str| {
        Fatal::Refused(format!(
            "the move would leave a reference with no definition or with another destination: `[{label}]` in `{path}`, so nothing changed"
        ))
    };
    // A label that a source defines more than once, with other text: the reader
    // keeps the first definition, so a copy or a replacement of a definition
    // would lose the text of the others. If a use needs such a copy, the move
    // stops. A duplicate that no use needs, or with the same text, does not.
    let twice = |label: &str, n: usize, src: &str| {
        Fatal::Refused(format!(
            "the label `[{label}]` is defined {n} times in `{src}`; remove one, then run the command again. Nothing changed"
        ))
    };
    for path in paths {
        let own = load(&path);
        let is_source = sources.contains(&path);
        // A document that only links to the moved text has its link
        // destinations changed (by `rewrite_links`) and nothing else: it keeps
        // each definition that it has, and it gets none.
        if !is_source && path != to {
            continue;
        }
        // The texts that give the definitions that this text must keep.
        let pool: Vec<(String, String)> = if is_source {
            own.iter().map(|t| (path.clone(), t.clone())).collect()
        } else {
            originals.clone()
        };
        let pool_defs: Vec<Defs> = pool.iter().map(|(_, t)| Defs::new(t)).collect();
        let pool_notes: Vec<Vec<(String, std::ops::Range<usize>)>> =
            pool.iter().map(|(_, t)| footnote_defs(t)).collect();
        // The definitions that the reader gives to a use in the source: only
        // a label that the reader resolves is a use that needs its definition.
        let used_defs: Vec<HashSet<usize>> = pool
            .iter()
            .zip(&pool_defs)
            .map(|((_, t), defs)| {
                link_uses(t)
                    .into_iter()
                    .filter(|(_, dest)| dest.is_some())
                    .filter_map(|(l, _)| defs.get(&l).map(|(_, r)| r.start))
                    .collect()
            })
            .collect();
        let used_notes: Vec<HashSet<usize>> = pool
            .iter()
            .zip(&pool_notes)
            .map(|((_, t), notes)| {
                footnote_uses(t)
                    .into_iter()
                    .filter(|(_, resolved)| *resolved)
                    .filter_map(|(l, _)| footnote_def_of(notes, &l).map(|r| r.start))
                    .collect()
            })
            .collect();
        // A document that exists and is no source takes the text that moves.
        let takes = !is_source && own.is_some() && path == to;
        let text = changed[&path].clone();
        // The labels that the moved text uses or defines.
        let moved_links: Vec<String> = if takes {
            incoming
                .iter()
                .flat_map(|t| link_uses(t))
                .map(|(l, _)| l)
                .collect()
        } else {
            Vec::new()
        };
        let moved_notes: Vec<String> = if takes {
            incoming
                .iter()
                .flat_map(|t| {
                    footnote_uses(t)
                        .into_iter()
                        .map(|(l, _)| l)
                        .chain(footnote_defs(t).into_iter().map(|(l, _)| l))
                        .collect::<Vec<_>>()
                })
                .collect()
        } else {
            Vec::new()
        };
        let mut edits: Vec<(std::ops::Range<usize>, String, String)> = Vec::new();
        let mut appends: Vec<String> = Vec::new();
        let mut checks: Vec<(String, Option<String>)> = Vec::new();
        let mut note_checks: Vec<String> = Vec::new();
        let mut done: HashSet<(usize, usize)> = HashSet::new();

        // The labels to put right, as a fixed point: the uses inside a
        // definition that the command copies or replaces are uses too. Each
        // definition of the pool is done once, so the loop ends. It stops with
        // a refusal if it does not.
        let tdefs = Defs::new(&text);
        let tnotes = footnote_defs(&text);
        let own_notes = own.as_deref().map(footnote_defs).unwrap_or_default();
        let mut queue: Vec<Need> = Vec::new();
        for (label, _) in link_uses(&text) {
            if !takes || moved_links.iter().any(|m| same_label(m, &label)) {
                queue.push(Need::Link(label));
            }
        }
        let mut labels: Vec<String> = footnote_uses(&text).into_iter().map(|(l, _)| l).collect();
        labels.extend(moved_notes.iter().cloned());
        for label in labels {
            if !takes || moved_notes.iter().any(|m| same_footnote(m, &label)) {
                queue.push(Need::Note(label));
            }
        }
        let bound = 1000
            + 20 * (pool_notes.iter().map(Vec::len).sum::<usize>()
                + pool_defs.iter().map(|d| d.labels().len()).sum::<usize>());
        let mut steps = 0;
        let mut seen_notes: Vec<String> = Vec::new();
        while let Some(need) = queue.pop() {
            steps += 1;
            if steps > bound {
                return Err(Fatal::Refused(format!(
                    "the definitions that a part uses do not end in `{path}`: a definition uses a label that uses a label again and again, so nothing changed. Remove the cycle, then run the command again"
                )));
            }
            match need {
                Need::Link(label) => {
                    let Some((pi, range)) = pool_defs.iter().enumerate().find_map(|(i, d)| {
                        d.get(&label)
                            .filter(|(_, r)| used_defs[i].contains(&r.start))
                            .map(|(_, r)| (i, r))
                    }) else {
                        continue;
                    };
                    if !done.insert((pi, range.start)) {
                        continue;
                    }
                    let src = &pool[pi].0;
                    let flat = flat_definition(&pool[pi].1[range]);
                    let want = map_links_checked(src, &flat, &|d| retarget(d, src, &path))?;
                    let want_dest = Defs::new(&want).get(&label).map(|(d, _)| d);
                    match tdefs.get(&label) {
                        None => {}
                        Some((have, _))
                            if want_dest
                                .as_deref()
                                .is_some_and(|w| same_place(w, &have, &path)) =>
                        {
                            continue;
                        }
                        Some(_) if takes => {
                            return Err(Fatal::Refused(format!(
                                "the label `[{label}]` has another destination in `{path}` than in `{src}`; the moved text would link to the wrong place, so nothing changed. Rename the label in one of the files, and run the command again"
                            )));
                        }
                        Some(_) => {}
                    }
                    // A copy or a replacement of a label with 2 texts loses one.
                    let all = Defs::all(&pool[pi].1, &label);
                    if all.len() > 1 && all.iter().any(|d| *d != all[0]) {
                        return Err(twice(&label, all.len(), src));
                    }
                    match tdefs.get(&label) {
                        None => appends.push(want.trim_end().to_string()),
                        Some((_, at)) => {
                            edits.push((at, want.trim_end().to_string(), label.clone()));
                        }
                    }
                    checks.push((label, want_dest));
                    queue.extend(link_uses(&want).into_iter().map(|(l, _)| Need::Link(l)));
                    queue.extend(footnote_uses(&want).into_iter().map(|(l, _)| Need::Note(l)));
                }
                Need::Note(label) => {
                    if seen_notes.iter().any(|l| same_footnote(l, &label)) {
                        continue;
                    }
                    seen_notes.push(label.clone());
                    let Some((pi, range)) = pool_notes.iter().enumerate().find_map(|(i, d)| {
                        footnote_def_of(d, &label)
                            .filter(|r| used_notes[i].contains(&r.start))
                            .map(|r| (i, r.clone()))
                    }) else {
                        continue;
                    };
                    let src = &pool[pi].0;
                    let block = &pool[pi].1[range];
                    let want = map_links_checked(src, block, &|d| retarget(d, src, &path))?;
                    if takes
                        && let Some(r) = footnote_def_of(&own_notes, &label)
                        && let Some(own_text) = own.as_deref()
                    {
                        if note_body(&own_text[r.clone()]) == note_body(&want) {
                            // The same text can use a label that the target
                            // defines in another way: follow the uses.
                            queue.extend(link_uses(&want).into_iter().map(|(l, _)| Need::Link(l)));
                            queue.extend(
                                footnote_uses(&want).into_iter().map(|(l, _)| Need::Note(l)),
                            );
                            continue;
                        }
                        return Err(Fatal::Refused(format!(
                            "the footnote `[^{label}]` has another text in `{path}` than in `{src}`; the moved text would give the wrong source, so nothing changed. Rename the footnote in one of the files, and run the command again"
                        )));
                    }
                    if let Some(r) = footnote_def_of(&tnotes, &label)
                        && note_body(&text[r.clone()]) == note_body(&want)
                    {
                        queue.extend(link_uses(&want).into_iter().map(|(l, _)| Need::Link(l)));
                        queue.extend(footnote_uses(&want).into_iter().map(|(l, _)| Need::Note(l)));
                        continue;
                    }
                    let same: Vec<String> = pool_notes[pi]
                        .iter()
                        .filter(|(l, _)| same_footnote(l, &label))
                        .map(|(_, r)| note_body(&pool[pi].1[r.clone()]))
                        .collect();
                    if same.len() > 1 && same.iter().any(|t| *t != same[0]) {
                        return Err(twice(&format!("^{label}"), same.len(), src));
                    }
                    match footnote_def_of(&tnotes, &label) {
                        None => appends.push(want.trim_end().to_string()),
                        Some(r) => edits.push((
                            r.clone(),
                            want.trim_end().to_string(),
                            format!("^{label}"),
                        )),
                    }
                    note_checks.push(label);
                    queue.extend(link_uses(&want).into_iter().map(|(l, _)| Need::Link(l)));
                    queue.extend(footnote_uses(&want).into_iter().map(|(l, _)| Need::Note(l)));
                }
            }
        }

        if edits.is_empty() && appends.is_empty() {
            // Nothing to write; the use that stays open was open in the source.
            continue;
        }
        let mut text = apply_edits(&path, text, edits)?;
        for a in appends {
            text = format!("{}\n\n{a}\n", text.trim_end());
        }
        // The check reads the new text again: each label has the destination
        // of the source, and each footnote has its definition.
        let after = Defs::new(&text);
        for (label, want) in checks {
            let ok = match (after.get(&label), want) {
                (Some((have, _)), Some(w)) => same_place(&w, &have, &path),
                _ => false,
            };
            if !ok {
                return Err(stop(&label, &path));
            }
        }
        let notes = footnote_defs(&text);
        for label in note_checks {
            if footnote_def_of(&notes, &label).is_none() {
                return Err(stop(&format!("^{label}"), &path));
            }
        }
        changed.insert(path, text);
    }
    Ok(())
}

/// One part that `mv <doc> --split` proposes.
pub struct SectionPart {
    /// The old `<id>#<anchor>` of the section.
    pub from: String,
    pub to: String,
    pub to_path: String,
    pub to_type: DocType,
    /// The characters of the new file.
    pub chars: u32,
    /// The hard budget of the type of the new document, or 0.
    pub hard: u32,
    /// The headings that the new document gets.
    pub headings: Vec<String>,
}

/// The plan of `mv <doc> --split`.
pub struct Sections {
    pub doc: String,
    pub parts: Vec<SectionPart>,
    /// The size of the source before and after, and its hard budget.
    pub chars: (u32, u32),
    pub hard: u32,
    /// Requirement hashes compared, ids that resolve, accepted decisions
    /// compared.
    pub preserved: Counts,
    pub companion_rows: usize,
    pub supersede_candidates: Vec<String>,
    pub summaries: Vec<String>,
}

/// The level 2 sections of `d` that can be a part: their heading anchors. A
/// decision gives only its amendment and history sections. A section that
/// `companion-sections` names moves with its requirements, so it is no part. An
/// empty section, or one that holds only the pointer of an earlier move, has
/// nothing to move.
pub(crate) fn movable_sections(config: &Config, d: &crate::model::Doc, text: &str) -> Vec<String> {
    let chunks = &d.parsed.chunks;
    let companions = &config.roots[d.root].companion_sections[d.ty as usize];
    let mut out = Vec::new();
    for (first, ch) in chunks.iter().enumerate() {
        if ch.level != 2 {
            continue;
        }
        let last = subtree(chunks, first);
        if d.ty == DocType::Decision
            && !(first..=last).all(|i| d.amendments.contains(&i) || d.history.contains(&i))
        {
            continue;
        }
        if companions.iter().any(|n| same_heading(&ch.heading, n)) {
            continue;
        }
        let section = &text[ch.start as usize..chunks[last].end as usize];
        let rest = section.split_once('\n').map_or("", |x| x.1).trim();
        if rest.is_empty() || is_pointer(rest) || is_spent(rest) {
            continue;
        }
        out.push(ch.anchor.clone());
    }
    out
}

/// True if the text below a heading is only the pointer that a move of the
/// section leaves.
pub(crate) fn is_pointer(rest: &str) -> bool {
    rest.lines().count() == 1 && rest.starts_with("This section moved to [")
}

/// True if the text below a heading is the pointer that a move of the section
/// leaves, and then only definitions: a split leaves the definitions of the
/// text that stays after the last pointer. Such a section has nothing to move.
fn is_spent(rest: &str) -> bool {
    use pulldown_cmark::{Event, Parser, Tag, TagEnd};
    let Some(first) = rest.lines().next() else {
        return false;
    };
    if !first.starts_with("This section moved to [") {
        return false;
    }
    let mut depth = 0u32;
    for ev in Parser::new_ext(&rest[first.len()..], crate::parse::reader_options()) {
        match ev {
            Event::Start(Tag::FootnoteDefinition(_)) if depth == 0 => depth += 1,
            Event::End(TagEnd::FootnoteDefinition) => depth = depth.saturating_sub(1),
            _ if depth > 0 => {}
            _ => return false,
        }
    }
    true
}

/// The last chunk of the section that starts at the chunk `first`: its
/// subsections belong to it.
pub(crate) fn subtree(chunks: &[crate::parse::Chunk], first: usize) -> usize {
    let level = chunks[first].level;
    (first + 1..chunks.len())
        .take_while(|&j| chunks[j].level > level)
        .last()
        .unwrap_or(first)
}

/// The path of the new document of the section `anchor` of `d`: beside the
/// document, or for a decision in the folder of the layer of `research`. The
/// name is `<file name>-<anchor>`, with a number if a file or a document holds
/// it.
fn part_path(
    repo: &Repo,
    config: &Config,
    c: &Corpus,
    d: &crate::model::Doc,
    anchor: &str,
) -> String {
    let root = &config.roots[d.root];
    let stem = d.path.rsplit('/').next().unwrap_or(&d.path);
    let stem = stem.strip_suffix(".md").unwrap_or(stem);
    let research = (d.ty == DocType::Decision)
        .then(|| {
            let layer = config.layers.layer_of_type(DocType::Research)?;
            config.layers.layers()[layer].dir()
        })
        .flatten();
    let dir = match research {
        Some(dir) if root.path.is_empty() => dir.to_string(),
        Some(dir) => format!("{}/{dir}", root.path),
        None => parent(&d.path).to_string(),
    };
    let name = if anchor.is_empty() { "part" } else { anchor };
    let mut n = 1;
    loop {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!("-{n}")
        };
        let file = format!("{stem}-{name}{suffix}.md");
        let path = if dir.is_empty() {
            file
        } else {
            format!("{dir}/{file}")
        };
        let id = crate::model::root_doc_id(root, &path);
        if !repo.root.join(&path).exists()
            && !c.files.contains(&path)
            && !matches!(c.resolve(&id), Res::Found(..))
        {
            return path;
        }
        n += 1;
    }
}

/// `mv <doc> --split` (ADR 0047, "The split"): one part for each level 2
/// section of the document. It plans and checks every part before it writes,
/// and with `dry_run` it writes nothing.
pub fn run_sections(
    repo: &Repo,
    config: &Config,
    c: &Corpus,
    base: Option<&Corpus>,
    name: &str,
    dry_run: bool,
) -> Result<Sections, Fatal> {
    let (out, changed, _) = plan_sections(repo, config, c, base, name, HashMap::new())?;
    if dry_run {
        // The preview refuses what the write refuses.
        let paths = changed.keys().map(String::as_str);
        crate::mv::refuse_links(repo, "mv", paths)?;
    } else {
        write_all(repo, "mv", &changed)?;
    }
    Ok(out)
}

/// The plan of `run_sections` in memory, with no write. `overlay` has the
/// texts that an earlier plan of the same run writes, by path, and `c` is the
/// tree after that plan. It returns the parts, all the texts to write and the
/// planned tree. `adopt` takes 1 plan after the other this way.
pub(crate) fn plan_sections(
    repo: &Repo,
    config: &Config,
    c: &Corpus,
    base: Option<&Corpus>,
    name: &str,
    mut overlay: HashMap<String, String>,
) -> Result<(Sections, HashMap<String, String>, Corpus), Fatal> {
    let (d, _) = crate::context::resolve_target(c, name)
        .ok_or_else(|| Fatal::NotFound(format!("`{name}` names no document")))?;
    let doc = &c.docs[d as usize];
    if doc.moved_to.is_some() || doc.generated.is_some() {
        return Err(Fatal::Usage(format!(
            "`{}` is a stub or a generated index; name the document itself",
            doc.path
        )));
    }
    // The files that the parts read from the tree: the document, and each
    // document with a link to one of its sections. The check names each file
    // that is not valid UTF-8. A stop for the document itself comes before the
    // first read. A stop for a linking document comes after the checks of the
    // document, where the parts read it first.
    let bad: Vec<String> = {
        let source: HashSet<&str> = HashSet::from([doc.path.as_str()]);
        let reads = c
            .docs
            .iter()
            .filter(|o| o.path == doc.path || links_into(c, o, &source))
            .map(|o| o.path.as_str())
            .filter(|p| !overlay.contains_key(*p));
        crate::mv::non_utf8_paths(repo, reads)
    };
    if bad.contains(&doc.path) {
        return Err(crate::mv::not_utf8_all(&bad));
    }
    let anchors = movable_sections(
        config,
        doc,
        &match overlay.get(&doc.path) {
            Some(t) => t.clone(),
            None => read(repo, &doc.path)?,
        },
    );
    if anchors.is_empty() {
        let which = if doc.ty == DocType::Decision {
            "amendment or history "
        } else {
            ""
        };
        return Err(Fatal::Refused(format!(
            "`{}` has no level 2 {which}section that can move, so nothing changed",
            doc.id
        )));
    }
    // A link that `check` reads and that no command can write, and that names
    // a section of a part, would stop a later plan at a text that the person
    // cannot open (an earlier part). It stops here, with the line of the source.
    {
        let text = match overlay.get(&doc.path) {
            Some(t) => t.clone(),
            None => read(repo, &doc.path)?,
        };
        let names: HashSet<&str> = doc
            .parsed
            .chunks
            .iter()
            .filter(|ch| ch.level >= 2)
            .map(|ch| ch.anchor.as_str())
            .collect();
        let path = doc.path.as_str();
        let in_part = |file: &str, frag: &str| {
            (file == path && names.contains(frag)).then(|| frag.to_string())
        };
        map_links_checked(path, &text, &|l| {
            retarget_to(l, path, path, &in_part, "part-target.md", c)
        })?;
    }
    if !bad.is_empty() {
        return Err(crate::mv::not_utf8_all(&bad));
    }
    let mut now: Option<Corpus> = None;
    let mut out = Sections {
        doc: doc.id.clone(),
        parts: Vec::new(),
        chars: (doc.parsed.body_chars, doc.parsed.body_chars),
        hard: config.budgets[doc.ty as usize].1,
        preserved: (0, 0, 0),
        companion_rows: 0,
        supersede_candidates: Vec::new(),
        summaries: Vec::new(),
    };
    // All section ids of the plan, and those of the last part.
    let mut section_ids = (0, 0);
    let opts = Opts::default();
    for anchor in anchors {
        let cur = now.as_ref().unwrap_or(c);
        let lost = || Fatal::Refused(format!("`{}#{anchor}` is lost in the plan", out.doc));
        let at = *cur.by_path.get(&doc.path).ok_or_else(lost)?;
        let source = &cur.docs[at as usize];
        let chunks = &source.parsed.chunks;
        let first = chunks
            .iter()
            .position(|ch| ch.level == 2 && ch.anchor == anchor)
            .ok_or_else(lost)?;
        let last = subtree(chunks, first);
        let chars = chunks[first..=last].iter().map(|ch| ch.chars).sum();
        let part = Part::Section {
            doc: at,
            first,
            last,
        };
        let path = part_path(repo, config, cur, source, &anchor);
        let how = How {
            opts: &opts,
            overlay: &overlay,
            add_headings: true,
        };
        let planned = plan(repo, config, cur, base, vec![part], &path, &how)?;
        let s = planned.split;
        section_ids = (
            section_ids.0 + s.section_aliases.len(),
            s.section_aliases.len(),
        );
        out.preserved = s.preserved;
        out.companion_rows += s.companion_rows;
        out.supersede_candidates.extend(s.supersede_candidates);
        out.parts.push(SectionPart {
            from: format!("{}#{anchor}", out.doc),
            hard: config.budgets[s.to_type as usize].1,
            to: s.to,
            to_path: s.to_path,
            to_type: s.to_type,
            chars,
            headings: planned.headings,
        });
        let created: Vec<String> = out
            .parts
            .last()
            .map(|p| p.to_path.clone())
            .into_iter()
            .collect();
        let mut next = rebuilt(config, cur, &planned.changed, &created);
        next.outside = cur.outside.clone();
        now = Some(next);
        overlay.extend(planned.changed);
    }
    // The count of the last part has the section ids of that part only.
    out.preserved.1 = out.preserved.1 - section_ids.1 + section_ids.0;
    let after = now.ok_or_else(|| Fatal::Refused(format!("`{}` has no part", out.doc)))?;
    if let Some(&at) = after.by_path.get(&doc.path) {
        out.chars.1 = after.docs[at as usize].parsed.body_chars;
    }
    // The size of each new file after the whole plan, not of its section in the
    // source: a later part can change an earlier file, such as a link, and the
    // new file has its own front matter, headings and pointer lines.
    for part in &mut out.parts {
        if let Some(&at) = after.by_path.get(&part.to_path) {
            part.chars = after.docs[at as usize].parsed.body_chars;
        }
    }
    out.summaries = rollup_effect(config, c, &after);
    Ok((out, overlay, after))
}

/// The first cell of a table row, or the lead of a list item: the text that
/// names the requirement keys of the row.
fn key_cell(line: &str) -> &str {
    let t = line.trim_start();
    if let Some(rest) = t.strip_prefix('|') {
        return rest.split('|').next().unwrap_or("");
    }
    let rest = t
        .strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .or_else(|| t.strip_prefix("+ "))
        .unwrap_or(t);
    let end = rest
        .find(": ")
        .or_else(|| rest.find(" - "))
        .unwrap_or(rest.len());
    &rest[..end]
}

/// The keys of `all` that a key cell names as whole tokens. Link
/// destinations do not count.
fn cell_keys(cell: &str, all: &HashSet<&str>) -> Vec<String> {
    let text = crate::parse::strip_link_destinations(cell);
    let mut out: Vec<String> = text
        .split(|ch: char| !(ch.is_alphanumeric() || ch == '-' || ch == '_' || ch == '.'))
        .map(|t| t.trim_matches('.'))
        .filter(|t| all.contains(t))
        .map(str::to_string)
        .collect();
    out.dedup();
    out
}

fn is_table_line(line: &str) -> bool {
    line.trim_start().starts_with('|')
}

fn is_separator(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('|') && t.contains('-') && t.chars().all(|ch| matches!(ch, '|' | '-' | ':' | ' '))
}

fn columns(line: &str) -> usize {
    let t = line.trim().trim_start_matches('|').trim_end_matches('|');
    t.split('|').count()
}

fn is_item_start(line: &str) -> bool {
    let indent = line.len() - line.trim_start().len();
    let t = line.trim_start();
    indent < 4
        && (t.starts_with("- ")
            || t.starts_with("* ")
            || t.starts_with("+ ")
            || t.split_once(['.', ')']).is_some_and(|(n, r)| {
                !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && r.starts_with(' ')
            }))
}

/// Finds the rows of the companion sections of a document that name a
/// requirement key that moves. Returns each group of rows with the byte ranges
/// of their lines. Does not accept a row that names a key that moves and a key
/// that stays. Companion sections inside a moved section (`skip`, chunk
/// ranges) move with that section.
fn companion_rows(
    d: &crate::model::Doc,
    text: &str,
    names: &[String],
    moving: &HashSet<String>,
    skip: &[(usize, usize)],
) -> Result<Vec<CompanionCut>, String> {
    let all: HashSet<&str> = d
        .reqs
        .iter()
        .map(|&r| d.parsed.reqs[r].key.as_str())
        .collect();
    let mut out = Vec::new();
    for &ci in &d.companions {
        if skip.iter().any(|&(a, b)| (a..=b).contains(&ci)) {
            continue;
        }
        let ch = &d.parsed.chunks[ci];
        let name = names
            .iter()
            .find(|n| {
                crate::model::same_heading(&ch.heading, n)
                    || ch.heading.to_lowercase().contains(&n.to_lowercase())
            })
            .cloned()
            .unwrap_or_else(|| ch.heading.clone());
        let (start, end) = (ch.start as usize, ch.end as usize);
        // The lines of the section body, with their byte offsets.
        let mut lines: Vec<(usize, &str)> = Vec::new();
        let mut at = start;
        for l in text[start..end].split_inclusive('\n') {
            lines.push((at, l));
            at += l.len();
        }
        let mut group = Companion {
            name,
            heading: ch.heading.clone(),
            header: None,
            columns: 0,
            rows: Vec::new(),
        };
        let mut cut: Vec<(usize, usize)> = Vec::new();
        let mut i = 1; // line 0 is the heading
        while i < lines.len() {
            let (off, line) = lines[i];
            if is_table_line(line) {
                // A table: the header, the separator, then the rows.
                let header_at = i;
                let mut j = i;
                while j < lines.len() && is_table_line(lines[j].1) {
                    j += 1;
                }
                let has_sep = header_at + 1 < j && is_separator(lines[header_at + 1].1);
                let first_row = if has_sep { header_at + 2 } else { header_at };
                for (roff, row) in &lines[first_row..j] {
                    let named = cell_keys(key_cell(row), &all);
                    if named.iter().any(|k| moving.contains(k)) {
                        let stays: Vec<&String> =
                            named.iter().filter(|k| !moving.contains(*k)).collect();
                        if !stays.is_empty() {
                            return Err(refusal(d, &group.heading, row, &named, moving));
                        }
                        if has_sep && group.header.is_none() {
                            group.header =
                                Some(format!("{}{}", lines[header_at].1, lines[header_at + 1].1));
                            group.columns = columns(lines[header_at].1);
                        }
                        group.rows.push(row.to_string());
                        cut.push((*roff, roff + row.len()));
                    }
                }
                i = j;
                continue;
            }
            if is_item_start(line) {
                let mut j = i + 1;
                while j < lines.len()
                    && !is_item_start(lines[j].1)
                    && !lines[j].1.trim().is_empty()
                    && lines[j].1.starts_with([' ', '\t'])
                {
                    j += 1;
                }
                let named = cell_keys(key_cell(line), &all);
                if named.iter().any(|k| moving.contains(k)) {
                    if named.iter().any(|k| !moving.contains(k)) {
                        return Err(refusal(d, &group.heading, line, &named, moving));
                    }
                    let item_end = lines[j - 1].0 + lines[j - 1].1.len();
                    group.rows.push(text[off..item_end].to_string());
                    cut.push((off, item_end));
                }
                i = j;
                continue;
            }
            i += 1;
        }
        if !group.rows.is_empty() {
            out.push((group, cut));
        }
    }
    Ok(out)
}

fn refusal(
    d: &crate::model::Doc,
    heading: &str,
    row: &str,
    named: &[String],
    moving: &HashSet<String>,
) -> String {
    let (go, stay): (Vec<&String>, Vec<&String>) = named.iter().partition(|k| moving.contains(*k));
    let shown: String = row.trim().chars().take(60).collect();
    format!(
        "the companion row `{shown}` of the section `{heading}` in `{}` names keys that move ({}) and keys that stay ({}), so it cannot move with them; split the row first, or move all of its requirements",
        d.id,
        go.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "),
        stay.iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Puts companion rows into the destination. They go into its section that
/// matches the same configured name, after the last row of its table (the
/// columns must agree). Otherwise, they go into a new section at the end.
fn insert_companions(
    text: &str,
    names: &[String],
    groups: Vec<Companion>,
) -> Result<String, String> {
    let mut out = text.to_string();
    let mut tail: Vec<Companion> = Vec::new();
    for g in groups {
        let parsed = parse(&out);
        let chunks = crate::model::amendment_chunks(&parsed.chunks, names);
        let section = chunks.iter().copied().find(|&i| {
            let h = parsed.chunks[i].heading.to_lowercase();
            parsed.chunks[i].level >= 2
                && (h.contains(&g.name.to_lowercase())
                    || same_heading(&parsed.chunks[i].heading, &g.heading))
        });
        let Some(s) = section else {
            tail.push(g);
            continue;
        };
        let ch = &parsed.chunks[s];
        let (start, end) = (ch.start as usize, ch.end as usize);
        let body = &out[start..end];
        let mut last_table_end: Option<usize> = None;
        let mut header_cols: Option<usize> = None;
        let mut at = start;
        for l in body.split_inclusive('\n') {
            if is_table_line(l) {
                if header_cols.is_none() {
                    header_cols = Some(columns(l));
                }
                last_table_end = Some(at + l.len());
            }
            at += l.len();
        }
        let block: String = g.rows.concat();
        match (g.header.as_ref(), last_table_end, header_cols) {
            (Some(_), Some(pos), Some(cols)) if cols == g.columns => {
                let fix = if out[..pos].ends_with('\n') { "" } else { "\n" };
                out.insert_str(pos, &format!("{fix}{block}"));
            }
            (Some(_), Some(_), Some(cols)) => {
                return Err(format!(
                    "the companion section `{}` of the destination has a table of {cols} columns, but the moved rows have {}",
                    ch.heading, g.columns
                ));
            }
            (Some(h), _, _) => {
                let pos = out[..end].trim_end().len();
                out.insert_str(pos, &format!("\n\n{h}{}", block.trim_end()));
            }
            (None, _, _) => {
                let pos = out[..end].trim_end().len();
                out.insert_str(pos, &format!("\n\n{}", block.trim_end()));
            }
        }
    }
    for g in tail {
        let block = format!(
            "## {}\n\n{}{}",
            g.heading,
            g.header.as_deref().unwrap_or(""),
            g.rows.concat()
        );
        append(&mut out, &block);
    }
    Ok(format!("{}\n", out.trim_end()))
}

fn parse_sources(c: &Corpus, sources: &[String]) -> Result<Vec<Part>, Fatal> {
    let mut parts = Vec::new();
    for s in sources {
        let (d, frag) = crate::context::resolve_target(c, s)
            .ok_or_else(|| Fatal::NotFound(format!("`{s}` names no requirement or section")))?;
        let doc = &c.docs[d as usize];
        let Some(frag) = frag else {
            return Err(Fatal::Usage(format!(
                "`{s}` is a document; name a requirement or a section as `<doc-id>#<key or anchor>`, or move one document alone"
            )));
        };
        if let Some(r) = doc.req(&frag) {
            parts.push(Part::Req { doc: d, req: r });
            continue;
        }
        let chunks = &doc.parsed.chunks;
        let Some(first) = chunks.iter().position(|ch| ch.anchor == frag) else {
            return Err(Fatal::NotFound(format!(
                "`{}` has no requirement or section `{frag}`",
                doc.id
            )));
        };
        if chunks[first].level <= 1 {
            return Err(Fatal::Usage(format!(
                "`{s}` is the title section; to move the whole document, run `spec-dna mv {} <new-id>`",
                doc.id
            )));
        }
        let level = chunks[first].level;
        let last = (first + 1..chunks.len())
            .take_while(|&j| chunks[j].level > level)
            .last()
            .unwrap_or(first);
        parts.push(Part::Section {
            doc: d,
            first,
            last,
        });
    }
    Ok(parts)
}

/// Returns the destination: a document that exists (of any type), or the path,
/// id and type of a new document. A new document goes into the root of the
/// first source, unless `dest` is a path. Its type is `opts.ty`, or the type
/// of a single-type root, or `research` for the history of a decision, or the
/// type of the source.
fn destination(
    repo: &Repo,
    config: &Config,
    c: &Corpus,
    first_doc: u32,
    dest: &str,
    opts: &Opts,
) -> Result<(Option<u32>, String, String, DocType), Fatal> {
    match crate::context::resolve_target(c, dest) {
        Some((_, Some(_))) => Err(Fatal::Usage(
            "the destination is a document id, without `#`".into(),
        )),
        Some((t, None)) => {
            let d = &c.docs[t as usize];
            if let Some(ty) = opts.ty.filter(|&ty| ty != d.ty) {
                return Err(Fatal::Usage(format!(
                    "`{}` exists with the type `{}`, not `{}`",
                    d.id,
                    d.ty.name(),
                    ty.name()
                )));
            }
            if d.moved_to.is_some() || d.generated.is_some() {
                return Err(Fatal::Usage(format!(
                    "`{}` is a stub or a generated index; name the document itself",
                    d.path
                )));
            }
            Ok((Some(t), d.path.clone(), d.id.clone(), d.ty))
        }
        None => {
            if dest.contains('#') {
                return Err(Fatal::NotFound(format!("`{dest}` names no document")));
            }
            let src = &c.docs[first_doc as usize];
            let root = &config.roots[src.root];
            let path = if is_doc_path(dest) {
                dest.trim_start_matches("./").to_string()
            } else if root.path.is_empty() {
                format!("{dest}.md")
            } else {
                format!("{}/{dest}.md", root.path)
            };
            let r = config
                .root_of(&path)
                .filter(|r| !config.is_excluded(*r, &path))
                .ok_or_else(|| {
                    Fatal::Usage(format!(
                        "`{path}` is not under a document root of spec-dna.toml"
                    ))
                })?;
            if let Some((area, name)) = config.area_case_clash(&path) {
                return Err(Fatal::Usage(format!(
                    "the area `{area}` of `{path}` differs from the area `{name}` of `areas` only in case; use `{name}`"
                )));
            }
            if repo.root.join(&path).exists() {
                return Err(Fatal::Usage(format!(
                    "`{path}` exists, but it is not a document of a root"
                )));
            }
            let id = crate::model::root_doc_id(&config.roots[r], &path);
            let root = &config.roots[r];
            let ty = match (root.single_type, opts.ty) {
                (Some(t), Some(want)) if t != want => {
                    return Err(Fatal::Usage(format!(
                        "root `{}` holds only `{}` documents; put the {} under another root",
                        root.path,
                        t.name(),
                        want.name()
                    )));
                }
                (Some(t), _) => t,
                (None, Some(want)) => want,
                (None, None) if src.ty == DocType::Decision => DocType::Research,
                (None, None) => src.ty,
            };
            if !config.allows(ty) {
                return Err(Fatal::Usage(format!(
                    "type `{}` is not a type of this project (`types` in spec-dna.toml)",
                    ty.name()
                )));
            }
            if config.layers.layer_of_type(ty).is_none() {
                return Err(Fatal::Usage(format!(
                    "no layer of spec-dna.toml has type `{0}`, so the move would give the new document SD303; nothing changed. Run `spec-dna layer add {0} --types {0}`, then run this command again",
                    ty.name()
                )));
            }
            Ok((None, path, id, ty))
        }
    }
}

/// Refuses a move that gives the destination a key or a section anchor
/// twice.
fn check_names(
    c: &Corpus,
    dest: Option<u32>,
    keys: &[String],
    anchors: &[String],
    to_id: &str,
) -> Result<(), Fatal> {
    let mut seen: HashSet<&str> = HashSet::new();
    for k in keys {
        let taken = dest.is_some_and(|t| c.docs[t as usize].req(k).is_some());
        if taken || !seen.insert(k) {
            return Err(Fatal::Usage(format!(
                "`{to_id}` would have the requirement key `{k}` two times"
            )));
        }
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for a in anchors {
        let taken = dest.is_some_and(|t| {
            c.docs[t as usize]
                .parsed
                .chunks
                .iter()
                .any(|ch| ch.anchor == *a)
        });
        if taken || !seen.insert(a) {
            return Err(Fatal::Usage(format!(
                "`{to_id}` would have the section `{a}` two times"
            )));
        }
    }
    Ok(())
}

/// The new text for a destination: one section for each group of
/// requirements, then the moved sections.
fn blocks(groups: &[(String, Vec<String>)], sections: &[String]) -> String {
    let mut parts: Vec<String> = groups
        .iter()
        .map(|(heading, items)| format!("## {heading}\n\n{}", items.concat().trim_end()))
        .collect();
    parts.extend(sections.iter().map(|s| s.trim().to_string()));
    parts.join("\n\n")
}

fn append(text: &mut String, block: &str) {
    if block.trim().is_empty() {
        return;
    }
    let base = text.trim_end().to_string();
    *text = format!("{base}\n\n{}\n", block.trim());
}

/// Puts groups of requirements into an existing destination. A group goes
/// after the last requirement of the section with the same heading, or at
/// the end of that section. The group of title requirements
/// ("Requirements") goes after the last requirement of the document if no
/// section has that heading. Other groups and the moved sections go to the
/// end.
fn insert_into(
    text: &str,
    parsed: &crate::parse::ParsedDoc,
    groups: Vec<(String, Vec<String>)>,
    sections: &[String],
) -> String {
    // (offset, true if the offset is right after a list item).
    let mut inserts: Vec<(usize, bool, String)> = Vec::new();
    let mut tail: Vec<(String, Vec<String>)> = Vec::new();
    let chunks = &parsed.chunks;
    let last_req = |chunk: Option<usize>| {
        parsed
            .reqs
            .iter()
            .filter(|r| r.colon && chunk.is_none_or(|c| r.chunk as usize == c))
            .map(|r| item_span(text, r.start as usize, r.end as usize).1)
            .max()
    };
    for (heading, items) in groups {
        let section = chunks
            .iter()
            .position(|ch| ch.level >= 2 && same_heading(&ch.heading, &heading));
        let at = match section {
            Some(s) => last_req(Some(s))
                .map(|p| (p, true))
                .or_else(|| Some((text[..chunks[s].end as usize].trim_end().len(), false))),
            None if heading == "Requirements" => last_req(None).map(|p| (p, true)),
            None => None,
        };
        match at {
            Some((pos, after_item)) => inserts.push((pos, after_item, items.concat())),
            None => tail.push((heading, items)),
        }
    }
    inserts.sort_by_key(|i| std::cmp::Reverse(i.0));
    let mut out = text.to_string();
    for (pos, after_item, block) in inserts {
        let block = if after_item {
            block
        } else if out[pos..].starts_with('\n') {
            format!("\n\n{}", block.trim_end())
        } else {
            format!("\n\n{block}")
        };
        out.insert_str(pos, &block);
    }
    append(&mut out, &blocks(&tail, sections));
    format!("{}\n", out.trim_end())
}

/// Removes a heading whose section became empty because all its
/// requirements moved.
fn drop_empty_headings(text: &str, groups: &[(String, Vec<String>)]) -> String {
    let parsed = parse(text);
    let chunks = &parsed.chunks;
    let mut out = text.to_string();
    for (i, ch) in chunks.iter().enumerate().rev() {
        let child = chunks.get(i + 1).is_some_and(|n| n.level > ch.level);
        if ch.level < 2 || child || !groups.iter().any(|g| same_heading(&g.0, &ch.heading)) {
            continue;
        }
        let (a, b) = (ch.start as usize, ch.end as usize);
        let body = out[a..b].split_once('\n').map_or("", |x| x.1);
        if body.trim().is_empty() {
            out.replace_range(a..b, "");
        }
    }
    out
}

/// Changes the level of the ATX headings outside code blocks by `delta`.
fn shift_headings(text: &str, delta: i32) -> String {
    if delta == 0 {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut fence: Option<&str> = None;
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        if let Some(f) = fence {
            if t.starts_with(f) {
                fence = None;
            }
            out.push_str(line);
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = Some(&t[..3]);
            out.push_str(line);
            continue;
        }
        let hashes = line.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&hashes) && line[hashes..].starts_with([' ', '\t', '\n']) {
            let level = (hashes as i32 + delta).clamp(1, 6) as usize;
            out.push_str(&"#".repeat(level));
            out.push_str(&line[hashes..]);
        } else {
            out.push_str(line);
        }
    }
    out
}

/// A link that `check` reads and that a command cannot write: the bytes of
/// its destination are not found (`parse::link_dests`).
#[derive(Debug, Clone, PartialEq)]
pub struct Unwritable {
    pub line: u32,
    pub dest: String,
}

/// Applies `f` to the destination of each link, image and reference
/// definition that `check` reads as one (`parse::link_dests`, the one reader
/// of the destinations): inline links and images (`](dest)`, also with a line
/// end before the destination) and definitions (`[label]: dest`, also in a
/// block quote or with the destination on the next line). A text that `check`
/// reads as code, as HTML or as front matter has no link. The text of `f` is
/// the destination as written, with its angle brackets and its escapes. A
/// title after it is no part of it. `f` returns the new destination, or `None`
/// to keep it. A link whose bytes are not found stays as it is.
pub fn map_links(text: &str, f: &dyn Fn(&str) -> Option<String>) -> String {
    match map_links_strict(text, f) {
        Ok(t) => t,
        Err((t, _)) => t,
    }
}

/// `map_links` for a command that writes the text: it stops, and nothing
/// changes, if a link that `check` reads and that the command would change is
/// one whose bytes are not found (`path` is the document, for the message).
pub fn map_links_checked(
    path: &str,
    text: &str,
    f: &dyn Fn(&str) -> Option<String>,
) -> Result<String, Fatal> {
    map_links_checked_at(path, text, 0, f)
}

/// `map_links_checked` for a text that starts after `lines` line ends of the
/// document `path`: the message names the line of the document that a person
/// can open, and no line of the part.
pub fn map_links_checked_at(
    path: &str,
    text: &str,
    lines: u32,
    f: &dyn Fn(&str) -> Option<String>,
) -> Result<String, Fatal> {
    map_links_strict(text, f).map_err(|(_, bad)| unwritable_error(path, &bad, lines))
}

/// The stop for the links that a command cannot write.
fn unwritable_error(path: &str, bad: &[Unwritable], lines: u32) -> Fatal {
    let list: Vec<String> = bad
        .iter()
        .map(|u| format!("{path}:{} `{}`", u.line + lines, u.dest))
        .collect();
    Fatal::Refused(format!(
        "the command cannot write the destination of {}: {}; write each link in a form that it can read (no HTML entity in the destination), so nothing changed",
        if list.len() == 1 {
            "this link"
        } else {
            "these links"
        },
        list.join(", ")
    ))
}

/// `map_links`, and the links that `f` would change and that a command cannot
/// write: the text then has all other changes, and the error has the links.
pub fn map_links_strict(
    text: &str,
    f: &dyn Fn(&str) -> Option<String>,
) -> Result<String, (String, Vec<Unwritable>)> {
    let mut out = String::with_capacity(text.len());
    let mut bad = Vec::new();
    let mut at = 0;
    for d in crate::parse::link_dests(text) {
        if !d.located {
            if f(&d.url).is_some_and(|new| new != d.url) {
                bad.push(Unwritable {
                    line: d.line,
                    dest: d.url,
                });
            }
            continue;
        }
        if d.range.start < at {
            continue;
        }
        let raw = &text[d.range.clone()];
        out.push_str(&text[at..d.range.start]);
        out.push_str(&f(raw).unwrap_or_else(|| raw.to_string()));
        at = d.range.end;
    }
    out.push_str(&text[at..]);
    if bad.is_empty() {
        Ok(out)
    } else {
        Err((out, bad))
    }
}

/// Returns the new destination of a link in text that was in the document
/// at `orig` and is now in the document at `now`. A link to a moved key or
/// section goes to `target`. Returns `None` if the destination stays.
pub(crate) fn retarget(
    dest: &str,
    orig: &str,
    now: &str,
    moved: &HashSet<(String, String)>,
    target: &str,
    c: &Corpus,
) -> Option<String> {
    let same = |file: &str, frag: &str| {
        moved
            .contains(&(file.to_string(), frag.to_string()))
            .then(|| frag.to_string())
    };
    retarget_to(dest, orig, now, &same, target, c)
}

/// `retarget`, where `moved` gives the anchor that a moved key or section has
/// at `target`: the anchor of the section can change there, for the heading of
/// a section that has a twin in its old document.
pub(crate) fn retarget_to(
    dest: &str,
    orig: &str,
    now: &str,
    moved: &dyn Fn(&str, &str) -> Option<String>,
    target: &str,
    c: &Corpus,
) -> Option<String> {
    // A destination in angle brackets and a percent-encoded one are paths too.
    let d = crate::mv::Dest::parse(dest)?;
    let path = d.path.as_str();
    let frag = d.anchor().unwrap_or_default();
    let file = if path.is_empty() {
        orig.to_string()
    } else if let Some(abs) = path.strip_prefix('/') {
        join("", abs)?
    } else {
        join(parent(orig), path)?
    };
    if !path.is_empty() && !c.files.contains(&file) && !c.dirs.contains(&file) {
        return None;
    }
    let new_frag = if frag.is_empty() {
        None
    } else {
        moved(&file, &frag)
    };
    let to_moved = new_frag.is_some();
    let to = if to_moved { target } else { file.as_str() };
    if to == file && orig == now {
        return None;
    }
    // The anchor of a moved section is written as `Renames::dest` writes it.
    let suffix = match &new_frag {
        Some(f) => format!("#{f}"),
        None => d.suffix.to_string(),
    };
    if to == now && !frag.is_empty() {
        return Some(d.render("", &suffix));
    }
    if path.starts_with('/') {
        return Some(d.render(&format!("/{to}"), &suffix));
    }
    Some(d.render(&relative(parent(now), to), &suffix))
}

/// The preservation check. Returns the numbers of compared requirement
/// hashes, resolved ids and accepted decisions. `new_ids` are the moved ids
/// without an alias: each must resolve at its new id in `to_id`.
#[allow(clippy::too_many_arguments)]
fn preserve(
    config: &Config,
    c: &Corpus,
    changed: &HashMap<String, String>,
    created: Option<&str>,
    to_id: &str,
    new_ids: &HashSet<String>,
    section_aliases: &[String],
    load: &dyn Fn(&str) -> Option<String>,
) -> Result<(Counts, Vec<String>), String> {
    let created: Vec<String> = created.map(|p| vec![p.to_string()]).unwrap_or_default();
    let n = rebuilt(config, c, changed, &created);

    let hashes = |k: &Corpus| {
        let mut v: Vec<Hash> = k
            .docs
            .iter()
            .flat_map(|d| d.reqs.iter().map(|&r| d.parsed.reqs[r].frozen))
            .collect();
        v.sort_unstable();
        v
    };
    let (before, after) = (hashes(c), hashes(&n));
    if before != after {
        return Err(hash_changes(c, &n));
    }
    let mut ids = 0;
    for d in &c.docs {
        for &r in &d.reqs {
            let req = &d.parsed.reqs[r];
            let id = format!("{}#{}", d.id, req.key);
            let at = if new_ids.contains(&id) {
                format!("{to_id}#{}", req.key)
            } else {
                id.clone()
            };
            let same = match n.resolve(&at) {
                Res::Found(hit, Some(k), true) => {
                    let hit = &n.docs[hit as usize];
                    hit.req(&k)
                        .is_some_and(|i| hit.parsed.reqs[i].frozen == req.frozen)
                }
                _ => false,
            };
            if !same {
                return Err(format!(
                    "`{id}` would no longer resolve to the same requirement"
                ));
            }
            ids += 1;
        }
    }
    // Every moved section of the base tree resolves at its old id.
    for id in section_aliases {
        if !matches!(n.resolve(id), Res::Found(_, Some(_), true)) {
            return Err(format!(
                "the section `{id}` would no longer resolve (its anchor would change in `{to_id}`)"
            ));
        }
        ids += 1;
    }
    let mut decisions = 0;
    for d in c
        .docs
        .iter()
        .filter(|d| d.ty == DocType::Decision && d.status_str() == "accepted")
    {
        let kept = n
            .by_path
            .get(&d.path)
            .is_some_and(|&i| n.docs[i as usize].frozen_hash == d.frozen_hash);
        if !kept {
            return Err(format!(
                "the locked text of the accepted decision `{}` would change",
                d.id
            ));
        }
        decisions += 1;
    }
    locked_links_stay(config, (c, &n), changed, load)?;
    new_errors(config, c, &n)?;
    Ok(((after.len(), ids, decisions), rollup_effect(config, c, &n)))
}

/// A change keeps the locked text of each accepted decision with its links
/// (SD405, ADR 0048). No file that is no document moves here.
fn locked_links_stay(
    config: &Config,
    trees: (&Corpus, &Corpus),
    changed: &HashMap<String, String>,
    load: &dyn Fn(&str) -> Option<String>,
) -> Result<(), String> {
    let none = crate::repo::Snapshot::empty();
    let planned = |p: &str| changed.get(p).cloned().or_else(|| load(p));
    match crate::check::locked_proof(config, trees, (&none, &none), load, &planned).first() {
        Some(d) => Err(format!(
            "the locked text of the accepted decision `{}` would change ({}:{})",
            d.doc, d.path, d.line
        )),
        None => Ok(()),
    }
}

/// `rollup_effect` of the move of a whole document from `from` to `to`.
/// `texts` has the new text of each file that the move writes, by its new path.
pub(crate) fn rollup_after_move(
    config: &Config,
    c: &Corpus,
    from: &str,
    to: &str,
    texts: &HashMap<String, String>,
) -> Vec<String> {
    if !c.docs.iter().any(crate::rollup::is_rollup) {
        return Vec::new();
    }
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
                Some(t) => Arc::new(parse(t)),
                None => d.parsed.clone(),
            };
            (path, parsed)
        })
        .collect();
    let files = c.files.iter().map(|f| name(f)).collect();
    rollup_effect(config, c, &Corpus::build(config, files, docs))
}

/// The roll-up documents of `after` that a change makes stale (design 0.8.0,
/// D54): each one that has a stale pin or a missing pin (the shared rule
/// `rollup::Finding::is_stale`), or no area any more (the move emptied the
/// folder of its area), that the same document of `before` did not have. A moved document keeps its old id as an alias, so the pins still
/// resolve. A move inside one area changes no result, and a move to another
/// area makes the summary of each area stale. The ids are sorted. A tree with
/// no roll-up document gives none.
pub fn rollup_effect(config: &Config, before: &Corpus, after: &Corpus) -> Vec<String> {
    use crate::rollup::{Kind, Rollup, is_rollup};
    if !after.docs.iter().any(is_rollup) {
        return Vec::new();
    }
    // A move never writes a pin, so SD643 is no effect of it.
    let stale_of = |r: &Rollup, i: u32| -> HashSet<(u8, String)> {
        r.findings(i)
            .into_iter()
            .filter(|f| f.kind != Kind::Invalid)
            .map(|f| (f.kind as u8, f.target))
            .collect()
    };
    let (rb, ra) = (Rollup::build(config, before), Rollup::build(config, after));
    let mut out: Vec<String> = Vec::new();
    for (i, d) in after.docs.iter().enumerate() {
        if !is_rollup(d) {
            continue;
        }
        let now = stale_of(&ra, i as u32);
        if now.is_empty() {
            continue;
        }
        let was = crate::check::head_to_base(before, d)
            .and_then(|b| before.by_path.get(&b.path).copied())
            .map(|b| stale_of(&rb, b))
            .unwrap_or_default();
        if !now.is_subset(&was) {
            out.push(d.id.clone());
        }
    }
    out.sort();
    out
}

/// The corpus after a change: `changed` holds the new texts, and `created`
/// the paths of new documents.
fn rebuilt(
    config: &Config,
    c: &Corpus,
    changed: &HashMap<String, String>,
    created: &[String],
) -> Corpus {
    let mut docs: Vec<(String, Arc<crate::parse::ParsedDoc>)> = c
        .docs
        .iter()
        .map(|d| {
            let parsed = match changed.get(&d.path) {
                Some(t) => Arc::new(parse(t)),
                None => d.parsed.clone(),
            };
            (d.path.clone(), parsed)
        })
        .collect();
    let mut files: Vec<String> = c.files.iter().cloned().collect();
    for p in created {
        docs.push((p.clone(), Arc::new(parse(&changed[p]))));
        files.push(p.clone());
    }
    Corpus::build(config, files, docs)
}

/// Refuses a change that gives a new error diagnostic. Returns the number of
/// new SD602 warnings (links to a section that no longer exists).
pub fn check_no_new_errors(
    config: &Config,
    c: &Corpus,
    changed: &HashMap<String, String>,
    created: &[String],
    load: &dyn Fn(&str) -> Option<String>,
) -> Result<usize, String> {
    let n = rebuilt(config, c, changed, created);
    locked_links_stay(config, (c, &n), changed, load)?;
    new_errors(config, c, &n)?;
    let anchors = |k: &Corpus| {
        crate::check::diagnose(config, k)
            .iter()
            .filter(|d| d.code == Code::AnchorMissing)
            .count()
    };
    Ok(anchors(&n).saturating_sub(anchors(c)))
}

/// Refuses a change that gives a new error diagnostic.
fn new_errors(config: &Config, before: &Corpus, after: &Corpus) -> Result<(), String> {
    match new_error_diags(config, before, after, None).first() {
        Some(d) => Err(format!("a new error {} for `{}`", d.code.code(), d.target)),
        None => Ok(()),
    }
}

/// Each error diagnostic of `after` that `before` does not have, in the order
/// of the diagnostics. It counts by code and target, so a move does not change
/// the key of a diagnostic. `only` limits the check to a list of codes (the
/// proof of `upgrade` checks the groups `references` and `ids`); `None` checks
/// each code, as `mv` and `finish` do.
pub(crate) fn new_error_diags(
    config: &Config,
    before: &Corpus,
    after: &Corpus,
    only: Option<&[Code]>,
) -> Vec<Diag> {
    let errors = |k: &Corpus| -> Vec<Diag> {
        crate::check::diagnose(config, k)
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .filter(|d| only.is_none_or(|codes| codes.contains(&d.code)))
            // A move changes the frontier of the summaries (design 0.8.0, D54):
            // `mv` names them, and `check` reports them after the move.
            .filter(|d| {
                only.is_some() || !matches!(d.code, Code::SummaryStale | Code::SummaryIncomplete)
            })
            .collect()
    };
    let mut seen: HashMap<(Code, String), usize> = HashMap::new();
    for d in errors(before) {
        *seen.entry((d.code, d.target)).or_default() += 1;
    }
    let mut out = Vec::new();
    for d in errors(after) {
        // The first diagnostics of a key use up the count of `before`.
        match seen.get_mut(&(d.code, d.target.clone())) {
            Some(n) if *n > 0 => *n -= 1,
            _ => out.push(d),
        }
    }
    out
}

/// Names each requirement whose text the move would change, with the
/// reason: the changed text, a lost requirement or a new one.
fn hash_changes(before: &Corpus, after: &Corpus) -> String {
    hash_changes_of(before, after, &|d| d.reqs.clone())
}

/// Like `hash_changes`. `reqs_before` gives the requirements of a document of
/// `before`: the proof of `upgrade` reads the 0.5 type of a document, so it can
/// leave out a list item that only the fallback type of a document that
/// failed its type would read as a requirement.
pub(crate) fn hash_changes_of(
    before: &Corpus,
    after: &Corpus,
    reqs_before: &dyn Fn(&crate::model::Doc) -> Vec<usize>,
) -> String {
    type Items<'a> = HashMap<Hash, Vec<(String, &'a str)>>;
    fn items<'a>(k: &'a Corpus, reqs: &dyn Fn(&crate::model::Doc) -> Vec<usize>) -> Items<'a> {
        let mut m: Items = HashMap::new();
        for d in &k.docs {
            for r in reqs(d) {
                let req = &d.parsed.reqs[r];
                m.entry(req.frozen)
                    .or_default()
                    .push((format!("{}#{}", d.id, req.key), req.text.as_str()));
            }
        }
        m
    }
    let (b, a) = (
        items(before, reqs_before),
        items(after, &|d| d.reqs.clone()),
    );
    // The items of `x` that `y` does not have, in a stable order.
    let extra = |x: &Items<'_>, y: &Items<'_>| {
        let mut out: Vec<(String, String)> = Vec::new();
        for (h, list) in x {
            let keep = y.get(h).map_or(0, Vec::len);
            out.extend(
                list.iter()
                    .skip(keep)
                    .map(|(i, t)| (i.clone(), t.to_string())),
            );
        }
        out.sort();
        out
    };
    let (lost, mut gained) = (extra(&b, &a), extra(&a, &b));
    let key = |id: &str| id.rsplit('#').next().unwrap_or(id).to_string();
    let mut reasons = Vec::new();
    for (id, old) in lost {
        match gained.iter().position(|(g, _)| key(g) == key(&id)) {
            Some(i) => {
                let (to, new) = gained.remove(i);
                let (o, n) = excerpt(&old, &new);
                let at = if to == id {
                    String::new()
                } else {
                    format!(" (as `{to}`)")
                };
                reasons.push(format!("`{id}`{at}: the text \"{o}\" would become \"{n}\""));
            }
            None => reasons.push(format!("`{id}`: the requirement would be lost")),
        }
    }
    for (id, _) in gained {
        reasons.push(format!("`{id}`: a new requirement would appear"));
    }
    format!(
        "the text of {} would change: {}",
        if reasons.len() == 1 {
            "1 requirement".to_string()
        } else {
            format!("{} requirements", reasons.len())
        },
        reasons.join("; ")
    )
}

/// The parts of two texts around their first difference.
fn excerpt(a: &str, b: &str) -> (String, String) {
    let (ac, bc): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let p = ac.iter().zip(&bc).take_while(|(x, y)| x == y).count();
    let from = p.saturating_sub(20);
    let cut = |v: &[char]| {
        let to = v.len().min(p + 30);
        let mut s: String = v[from..to].iter().collect();
        if from > 0 {
            s.insert(0, '…');
        }
        if to < v.len() {
            s.push('…');
        }
        s
    };
    (cut(&ac), cut(&bc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_that_overlap_are_a_refusal_and_no_panic() {
        let text = "0123456789".to_string();
        let ok = apply_edits(
            "a.md",
            text.clone(),
            vec![
                (0..2, "A".into(), "a".into()),
                (5..7, "B".into(), "b".into()),
            ],
        )
        .unwrap();
        assert_eq!(ok, "A234B789");
        let e = apply_edits(
            "a.md",
            text.clone(),
            vec![
                (2..6, "A".into(), "a".into()),
                (4..8, "B".into(), "b".into()),
            ],
        )
        .unwrap_err();
        assert!(
            matches!(&e, Fatal::Refused(m) if m.contains("a.md") && m.contains("[a]")),
            "{e:?}"
        );
        let e = apply_edits("a.md", text, vec![(8..20, "X".into(), "x".into())]).unwrap_err();
        assert!(matches!(e, Fatal::Refused(_)));
    }

    #[test]
    fn a_reference_that_loses_its_definition_gets_it_back_or_stops_the_move() {
        let source = "# Long\n\n## A\n\nUse [o][k].\n\n## B\n\nText.\n\n[k]: other.md \"t\"\n";
        let load = |p: &str| (p == "docs/long.md").then(|| source.to_string());
        let same = |d: &str, _: &str, _: &str| Some(format!("../{d}"));
        let src = ["docs/long.md".to_string()];
        let mut changed = HashMap::from([(
            "docs/part.md".to_string(),
            "# Part\n\n## A\n\nUse [o][k].\n".to_string(),
        )]);
        restore_references(&mut changed, &src, &load, &same, ("docs/part.md", &[])).unwrap();
        assert_eq!(
            changed["docs/part.md"],
            "# Part\n\n## A\n\nUse [o][k].\n\n[k]: ../other.md \"t\"\n"
        );
        // A use that the source left open stays open.
        let open = |p: &str| (p == "docs/long.md").then(|| "# L\n\nUse [o][zz].\n".to_string());
        let mut changed = HashMap::from([(
            "docs/part.md".to_string(),
            "# Part\n\nUse [o][zz].\n".to_string(),
        )]);
        restore_references(&mut changed, &src, &open, &same, ("docs/part.md", &[])).unwrap();
        // A label with 2 different definitions in the source stops a copy.
        let two = |p: &str| {
            (p == "docs/long.md")
                .then(|| "# L\n\n[r]: a.md\n\nUse [x][r].\n\n[r]: b.md\n".to_string())
        };
        let mut changed = HashMap::from([(
            "docs/part.md".to_string(),
            "# Part\n\nUse [x][r].\n\n[r]: b.md\n".to_string(),
        )]);
        let id = |d: &str, _: &str, _: &str| Some(d.to_string());
        let e =
            restore_references(&mut changed, &src, &two, &id, ("docs/part.md", &[])).unwrap_err();
        assert!(
            matches!(&e, Fatal::Refused(m) if m.contains("`[r]` is defined 2 times")),
            "{e:?}"
        );
        // With the same text twice, the copy goes on.
        let same = |p: &str| {
            (p == "docs/long.md")
                .then(|| "# L\n\n[r]: a.md\n\nUse [x][r].\n\n[r]: a.md\n".to_string())
        };
        let mut changed = HashMap::from([(
            "docs/part.md".to_string(),
            "# Part\n\nUse [x][r].\n".to_string(),
        )]);
        restore_references(&mut changed, &src, &same, &id, ("docs/part.md", &[])).unwrap();
        assert_eq!(
            changed["docs/part.md"],
            "# Part\n\nUse [x][r].\n\n[r]: a.md\n"
        );
        // A footnote gets its definition with its continuation line.
        let note = |p: &str| {
            (p == "docs/long.md").then(|| "# L\n\nA[^1].\n\n[^1]: Note.\n    More.\n".to_string())
        };
        let mut changed =
            HashMap::from([("docs/part.md".to_string(), "# Part\n\nA[^1].\n".to_string())]);
        restore_references(&mut changed, &src, &note, &id, ("docs/part.md", &[])).unwrap();
        assert_eq!(
            changed["docs/part.md"],
            "# Part\n\nA[^1].\n\n[^1]: Note.\n    More.\n"
        );
        // A document that exists and has the label with another destination
        // stops the move if the moved text uses the label.
        let two_files = |p: &str| match p {
            "docs/long.md" => Some("# L\n\nUse [x][1].\n\n[1]: b.md\n".to_string()),
            "docs/c.md" => Some("# C\n\n[1]: a.md\n".to_string()),
            _ => None,
        };
        let mut changed = HashMap::from([(
            "docs/c.md".to_string(),
            "# C\n\nUse [x][1].\n\n[1]: a.md\n".to_string(),
        )]);
        let moved = ["Use [x][1].".to_string()];
        let e = restore_references(&mut changed, &src, &two_files, &id, ("docs/c.md", &moved))
            .unwrap_err();
        assert!(
            matches!(&e, Fatal::Refused(m) if m.contains("[1]") && m.contains("docs/c.md") && m.contains("docs/long.md")),
            "{e:?}"
        );
    }

    #[test]
    fn a_part_with_300_labels_gets_the_300_definitions_in_one_pass() {
        let n = 300;
        let defs: String = (0..n).map(|i| format!("[l{i}]: f{i}.md\n\n")).collect();
        let uses: String = (0..n).map(|i| format!("Use [x{i}][l{i}].\n\n")).collect();
        let source = format!("# L\n\n## A\n\n{uses}## B\n\n{defs}");
        let load = |p: &str| (p == "docs/long.md").then(|| source.clone());
        let id = |d: &str, _: &str, _: &str| Some(d.to_string());
        let mut changed = HashMap::from([(
            "docs/part.md".to_string(),
            format!("# Part\n\n## A\n\n{uses}"),
        )]);
        let began = std::time::Instant::now();
        restore_references(
            &mut changed,
            &["docs/long.md".to_string()],
            &load,
            &id,
            ("docs/part.md", &[]),
        )
        .unwrap();
        assert!(began.elapsed().as_secs() < 30, "{:?}", began.elapsed());
        let text = &changed["docs/part.md"];
        assert_eq!(text.matches("\n[l").count(), n, "{}", text.len());
        assert!(text.contains("[l299]: f299.md"));
    }

    #[test]
    fn titles_and_heading_levels() {
        assert_eq!(title_of("circulation/member-accounts"), "Member accounts");
        assert_eq!(
            shift_headings("### A\n\n#### B\n```\n### code\n```\n", -1),
            "## A\n\n### B\n```\n### code\n```\n"
        );
    }

    fn corpus(cfg: &Config, files: &[(&str, &str)]) -> Corpus {
        let docs = files
            .iter()
            .map(|(p, t)| (p.to_string(), Arc::new(parse(t))))
            .collect();
        Corpus::build(cfg, files.iter().map(|f| f.0.to_string()).collect(), docs)
    }

    #[test]
    fn a_refusal_names_each_changed_requirement() {
        let cfg = Config::parse(
            "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ntype = \"requirements\"\nstatus = \"active\"\n",
        )
        .unwrap();
        let c = corpus(
            &cfg,
            &[
                (
                    "docs/a.md",
                    "# A\n\n- **dose**: The dosing pump SHALL add 3 percent of [the volume](b.md#volume).\n- **cap**: The dose SHALL NOT exceed 5 liters.\n",
                ),
                (
                    "docs/b.md",
                    "# B\n\n- **volume**: The volume SHALL be the measured flow.\n",
                ),
            ],
        );
        // A rewritten link destination keeps the hash.
        let moved = HashMap::from([(
            "docs/a.md".to_string(),
            "# A\n\n- **dose**: The dosing pump SHALL add 3 percent of [the volume](./b.md#volume).\n- **cap**: The dose SHALL NOT exceed 5 liters.\n".to_string(),
        )]);
        assert!(preserve(&cfg, &c, &moved, None, "c", &HashSet::new(), &[], &|_| None).is_ok());
        // The error names a changed sentence and a lost requirement.
        let broken = HashMap::from([(
            "docs/a.md".to_string(),
            "# A\n\n- **dose**: The dosing pump SHALL add 4 percent of [the volume](b.md#volume).\n"
                .to_string(),
        )]);
        let e = preserve(&cfg, &c, &broken, None, "c", &HashSet::new(), &[], &|_| {
            None
        })
        .unwrap_err();
        assert_eq!(
            e,
            "the text of 2 requirements would change: `a#cap`: the requirement would be lost; `a#dose`: the text \"…sing pump SHALL add 3 percent of [the volume](b.md…\" would become \"…sing pump SHALL add 4 percent of [the volume](b.md…\""
        );
    }

    #[test]
    fn a_refusal_for_a_decision_says_locked() {
        let cfg =
            Config::parse("spec-dna = \"0.1.0\"\n[[roots]]\npath = \"adr\"\ntype = \"decision\"\n")
                .unwrap();
        let c = corpus(
            &cfg,
            &[(
                "adr/a.md",
                "---\nstatus: accepted\n---\n# A\n\n## Decision Outcome\n\nUse X.\n",
            )],
        );
        let edited = HashMap::from([(
            "adr/a.md".to_string(),
            "---\nstatus: accepted\n---\n# A\n\n## Decision Outcome\n\nUse Y.\n".to_string(),
        )]);
        let e = preserve(&cfg, &c, &edited, None, "c", &HashSet::new(), &[], &|_| {
            None
        })
        .unwrap_err();
        assert_eq!(
            e,
            "the locked text of the accepted decision `a` would change"
        );
    }

    #[test]
    fn links_map_outside_code() {
        let t = "See [a](x.md#k) and ![i](i.png).\n```\n[c](x.md)\n```\n[r]: x.md#k\n";
        let out = map_links(t, &|d| {
            d.starts_with("x.md").then(|| d.replace("x.md", "y.md"))
        });
        assert_eq!(
            out,
            "See [a](y.md#k) and ![i](i.png).\n```\n[c](x.md)\n```\n[r]: y.md#k\n"
        );
    }
}
