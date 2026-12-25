//! The command `spec-dna adopt` (ADR 0045, "The command"). It runs after
//! `init` on a tree that is clean. It reads the committed tree, builds the
//! whole plan in memory, proves it, and then writes. It moves files with
//! `git mv`, stages them, never commits and never deletes a document.
//!
//! The answers are one request. If one change of them cannot be made or does
//! not pass its proof, the run writes nothing and its exit code is 1
//! (ADR 0045).
//!
//! The command has steps, and each step is a function of its own. 0.10.0 has
//! step 1, the binding rules and top files (`binding_rules`), and step 4, the
//! budget debt (`budget_debt`, ADR 0047). The documents change first. A change
//! of `spec-dna.toml` is a run of its own, and it comes in a run with no
//! document change.
//!
//! The candidates of step 1 are also the list that `init` prints (`listed`).

use crate::adapters::VERSION;
use crate::check;
use crate::config::{self, ChangePolicy, Config};
use crate::context::{Places, always_served};
use crate::finish;
use crate::hash::nfc;
use crate::import_docs::corpus_and_bad;
use crate::json::{self, Obj};
use crate::model::{Corpus, Doc, DocType, LinkRes, Res};
use crate::mv::{self, Retyped};
use crate::order;
use crate::parse::RefKind;
use crate::renames::{self, KeptLink};
use crate::repo::{Fatal, Repo, Snapshot};
use crate::split;
use crate::upgrade_docs::{ReadFn, Tree, TreeData};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{BufRead, IsTerminal, Write};
use std::sync::Arc;

/// The files whose text names a candidate (ADR 0045, step 1).
const INSTRUCTIONS: [&str; 2] = ["AGENTS.md", "CLAUDE.md"];

/// The top types: a document of one of them is a file of the layer at the top
/// of the root.
const TOP_TYPES: [DocType; 3] = [DocType::Product, DocType::System, DocType::Terms];

/// The word lists of the candidate signal. The English list always applies,
/// and the list of the primary subtag of `language` applies too. A word is a
/// whole word of the file name or the title. Japanese and Chinese put no space
/// between words, so their words match anywhere in the text. Keep the lists
/// short: they have the examples of ADR 0045 and their near synonyms.
const WORDS: [(&str, &[&str]); 8] = [
    (
        "en",
        &[
            "invariant",
            "invariants",
            "principle",
            "principles",
            "rule",
            "rules",
            "guideline",
            "guidelines",
            "convention",
            "conventions",
            "constitution",
            "glossary",
            "terminology",
            "terms",
            "architecture",
        ],
    ),
    (
        "de",
        &[
            "invarianten",
            "prinzipien",
            "grundsätze",
            "regeln",
            "richtlinien",
            "konventionen",
            "glossar",
            "terminologie",
            "architektur",
        ],
    ),
    (
        "es",
        &[
            "invariantes",
            "principios",
            "reglas",
            "convenciones",
            "glosario",
            "terminología",
            "arquitectura",
        ],
    ),
    ("fr", &["principes", "règles", "glossaire", "terminologie"]),
    (
        "pt",
        &[
            "invariantes",
            "princípios",
            "regras",
            "convenções",
            "glossário",
            "terminologia",
            "arquitetura",
        ],
    ),
    (
        "ru",
        &[
            "инварианты",
            "принципы",
            "правила",
            "соглашения",
            "глоссарий",
            "терминология",
            "архитектура",
        ],
    ),
    (
        "ja",
        &[
            "不変条件",
            "原則",
            "規約",
            "ルール",
            "用語集",
            "アーキテクチャ",
        ],
    ),
    ("zh", &["不变量", "原则", "规则", "规范", "术语", "架构"]),
];

/// What the command line gives to `run`.
pub struct Opts {
    pub dry_run: bool,
    /// `--answers`: a path from the current folder.
    pub answers: Option<String>,
    /// One JSON object on stdout. The run asks no question.
    pub json: bool,
}

/// A document that step 1 can list.
struct Candidate {
    doc: u32,
    /// The instruction files that name it.
    named: Vec<&'static str>,
    /// The word of the word list in its file name or title.
    word: Option<String>,
    offers: Offers,
}

/// The types that a document can get.
#[derive(Default)]
struct Offers {
    /// The types of the list.
    types: Vec<DocType>,
    /// The types that ADR 0048 allows and that this document cannot get now,
    /// with the reason.
    blocked: Vec<(DocType, String)>,
}

impl Candidate {
    fn signals(&self) -> String {
        let mut out = Vec::new();
        if !self.named.is_empty() {
            out.push(format!("named by {}", self.named.join(" and ")));
        }
        if let Some(w) = &self.word {
            out.push(format!("word \"{w}\""));
        }
        out.join("; ")
    }

    fn strength(&self) -> usize {
        usize::from(!self.named.is_empty()) + usize::from(self.word.is_some())
    }
}

/// The committed tree, or the work tree for `init`.
struct State<'a, 't> {
    cfg: &'a Config,
    /// The files of the tree and its reader.
    files: &'t [String],
    read: &'t ReadFn<'t>,
    c: Corpus,
    /// The text of each document, by path.
    texts: HashMap<String, String>,
    /// The instruction files and their texts.
    instructions: Vec<(&'static str, String)>,
    /// The documents that are not valid UTF-8. `run` stops on them: a write
    /// would change each byte that is no UTF-8 into U+FFFD.
    bad: Vec<String>,
}

impl<'a, 't> State<'a, 't> {
    fn read(tree: &Tree<'t>, cfg: &'a Config) -> Result<State<'a, 't>, Fatal> {
        let (mut c, texts, bad) = corpus_and_bad(tree, cfg)?;
        let has = |p: &str| tree.files.iter().any(|f| f == p);
        // The convention files are no documents. The checks read them.
        let outside: Vec<String> = cfg
            .conventions
            .iter()
            .flatten()
            .map(|p| p.split('#').next().unwrap_or(p).trim_start_matches("./"))
            .filter(|p| has(p) && !c.by_path.contains_key(*p))
            .map(str::to_string)
            .collect();
        for (path, bytes) in (tree.read)(&outside)? {
            let text = String::from_utf8_lossy(&bytes);
            c.outside.insert(path, Arc::new(crate::parse::parse(&text)));
        }
        let names: Vec<&'static str> = INSTRUCTIONS.iter().copied().filter(|p| has(p)).collect();
        let paths: Vec<String> = names.iter().map(|p| p.to_string()).collect();
        let blobs = (tree.read)(&paths)?;
        let instructions = names
            .into_iter()
            .filter_map(|n| Some((n, String::from_utf8_lossy(blobs.get(n)?).into_owned())))
            .collect();
        Ok(State {
            cfg,
            files: tree.files,
            read: tree.read,
            c,
            texts,
            instructions,
            bad,
        })
    }
}

/// True if `text` has the repository path `path` as a whole path: no other path
/// holds it. `./` and `@` can stand before it, and the dot of a sentence after
/// it.
fn has_path(text: &str, path: &str) -> bool {
    let part = |ch: char| ch.is_alphanumeric() || matches!(ch, '-' | '_' | '/');
    let text = nfc(text);
    let path = nfc(path);
    text.match_indices(&*path).any(|(at, _)| {
        let head = &text[..at];
        let head = head.strip_suffix("./").unwrap_or(head);
        let before = head.chars().next_back();
        let mut after = text[at + path.len()..].chars();
        let next = after.next();
        !before.is_some_and(|ch| part(ch) || ch == '.')
            && !next.is_some_and(part)
            && !(next == Some('.') && after.next().is_some_and(part))
    })
}

/// True if the instruction file `file` names the document `d` by path or by
/// link.
fn names(c: &Corpus, file: &str, text: &str, d: &Doc) -> bool {
    has_path(text, &d.path)
        || crate::parse::parse(text).refs.iter().any(|r| {
            if r.kind == RefKind::Wiki {
                matches!(c.resolve(&r.target), Res::Found(i, _, true) if c.docs[i as usize].path == d.path)
            } else {
                matches!(c.resolve_link(file, &r.target), LinkRes::File(ref p, _, _) if p == &d.path)
            }
        })
}

/// The first word of the word lists in the file name or the title.
fn word_of(language: &str, d: &Doc) -> Option<String> {
    let file = d.path.rsplit('/').next().unwrap_or(&d.path);
    let stem = file.strip_suffix(".md").unwrap_or(file);
    let text = nfc(&format!("{stem} {}", d.parsed.title)).to_lowercase();
    let tokens: Vec<&str> = text.split(|ch: char| !ch.is_alphanumeric()).collect();
    let primary = language.split('-').next().unwrap_or("").to_lowercase();
    WORDS
        .iter()
        .filter(|(tag, _)| *tag == "en" || *tag == primary)
        .flat_map(|(tag, list)| list.iter().map(move |w| (*tag, *w)))
        .find(|&(tag, w)| {
            if matches!(tag, "ja" | "zh") {
                text.contains(w)
            } else {
                tokens.contains(&w)
            }
        })
        .map(|(_, w)| w.to_string())
}

/// The path of a document after a change to a type, or why it has none. A top
/// type goes to the top file of its root. The other cases are those of `mv
/// --type` (`mv::type_place`).
fn place(cfg: &Config, c: &Corpus, d: u32, ty: DocType) -> Result<String, String> {
    let doc = &c.docs[d as usize];
    let holds = cfg.roots[doc.root]
        .single_type
        .is_none_or(|only| only == ty);
    if TOP_TYPES.contains(&ty) && holds {
        return mv::top_file(cfg, doc.root, ty)
            .ok_or_else(|| format!("the layer of `{}` has no top file", ty.name()));
    }
    mv::type_place(cfg, c, d, ty)
}

fn serves_all(d: &Doc) -> bool {
    d.applies_to.iter().any(|p| p == "**")
}

/// The types that step 1 offers for a document (ADR 0045, step 1; ADR 0048,
/// "The type change").
fn offers(cfg: &Config, c: &Corpus, index: u32) -> Offers {
    let d = &c.docs[index as usize];
    let mut out = Offers::default();
    if d.moved_to.is_some() || d.generated.is_some() || d.is_inactive() || d.ty.is_intent_type() {
        return out;
    }
    let is_top = TOP_TYPES.contains(&d.ty) && !d.type_failed;
    let in_force = check::in_force(cfg, d);
    let list: Vec<DocType> = if in_force {
        match d.ty {
            DocType::Procedure => vec![DocType::Rule, DocType::Requirements, DocType::Interface],
            DocType::Requirements => vec![DocType::Rule, DocType::Interface],
            _ => Vec::new(),
        }
    } else if is_top {
        // A top file that `context` does not serve: `adopt` can give it its
        // `applies-to`. A file with an `applies-to` of its own keeps it.
        match mv::top_file(cfg, d.root, d.ty) {
            Some(top) if top == d.path && !d.applies_to.is_empty() => Vec::new(),
            Some(_) => vec![d.ty],
            None => Vec::new(),
        }
    } else if d.ty == DocType::Rule && !d.type_failed {
        Vec::new()
    } else {
        std::iter::once(DocType::Rule).chain(TOP_TYPES).collect()
    };
    for ty in list {
        let top = TOP_TYPES.contains(&ty);
        if !cfg.allows(ty)
            || cfg.layers.layer_of_type(ty).is_none()
            || (!d.reqs.is_empty() && !ty.has_requirements())
        {
            continue;
        }
        match place(cfg, c, index, ty) {
            Err(why) => {
                out.blocked.push((ty, why));
                continue;
            }
            Ok(to) if top && to != d.path && c.files.contains(&to) => {
                out.blocked
                    .push((ty, format!("the root has the top file `{to}` already")));
                continue;
            }
            Ok(_) => {}
        }
        let (_, hard) = cfg.budgets[ty as usize];
        if !in_force && hard > 0 && d.parsed.body_chars > hard {
            out.blocked.push((
                ty,
                format!(
                    "a document of the type `{}` has a hard budget of {hard} characters, and this one has {}; split it first: move sections with `spec-dna mv {}#<section> <new doc>`, commit, then run `spec-dna adopt` again",
                    ty.name(),
                    d.parsed.body_chars,
                    d.id
                ),
            ));
            continue;
        }
        out.types.push(ty);
    }
    out
}

/// The candidates of step 1: the documents with 1 signal or more that can get
/// a type. The documents with 2 signals come first, then by path.
fn candidates(s: &State) -> Vec<Candidate> {
    let mut out: Vec<Candidate> =
        s.c.docs
            .iter()
            .enumerate()
            .filter(|(_, d)| !INSTRUCTIONS.contains(&d.path.as_str()))
            .filter_map(|(i, d)| {
                let mut found = Candidate {
                    doc: i as u32,
                    named: s
                        .instructions
                        .iter()
                        .filter(|(file, text)| names(&s.c, file, text, d))
                        .map(|(file, _)| *file)
                        .collect(),
                    word: word_of(&s.cfg.language, d),
                    offers: Offers::default(),
                };
                if found.strength() == 0 {
                    return None;
                }
                found.offers = offers(s.cfg, &s.c, i as u32);
                let listed = !found.offers.types.is_empty() || !found.offers.blocked.is_empty();
                listed.then_some(found)
            })
            .collect();
    out.sort_by(|a, b| {
        let path = |x: &Candidate| &s.c.docs[x.doc as usize].path;
        (b.strength(), path(a)).cmp(&(a.strength(), path(b)))
    });
    out
}

// The candidate list of `init`.

/// A candidate as `init` prints it.
pub struct Listed {
    pub path: String,
    pub ty: DocType,
    pub chars: u32,
    pub signals: String,
}

/// The candidates of step 1 in a tree that `init` reads, when the tree has
/// `limit` documents or more. `cfg` is the planned configuration. It reads
/// only.
pub fn listed(tree: &Tree, cfg: &Config, limit: usize) -> Result<Vec<Listed>, Fatal> {
    let s = State::read(tree, cfg)?;
    if documents(&s.c) < limit {
        return Ok(Vec::new());
    }
    Ok(candidates(&s)
        .iter()
        .map(|x| {
            let d = &s.c.docs[x.doc as usize];
            Listed {
                path: d.path.clone(),
                ty: d.ty,
                chars: d.parsed.body_chars,
                signals: x.signals(),
            }
        })
        .collect())
}

/// The number of documents of a tree, as SD902 and SD907 count them.
pub fn documents(c: &Corpus) -> usize {
    c.docs
        .iter()
        .filter(|d| d.moved_to.is_none() && d.generated.is_none())
        .count()
}

// Answers.

/// What the answers ask for.
#[derive(Default)]
struct Answers {
    /// A type for a document, or no change (`None`).
    types: BTreeMap<u32, Option<DocType>>,
    /// The documents in debt to split at their level 2 sections.
    split: BTreeSet<u32>,
    /// Write the budget keys of the debt to `spec-dna.toml`.
    hold: bool,
}

/// Reads the answers file. It is TOML with up to 3 tables. `[types]` and
/// `[split]` name a document by id, alias or path. `[budgets]` has `hold`.
fn read_answers(s: &State, name: &str, text: &str) -> Result<Answers, Fatal> {
    let bad = |m: String| Fatal::Usage(format!("--answers {name}: {m}"));
    let file: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| bad(e.to_string().trim().to_string()))?;
    let known = ["types", "split", "budgets"];
    if let Some(key) = file.keys().find(|k| !known.contains(&k.as_str())) {
        return Err(bad(format!(
            "`{key}` is not a key of the answers file; it has the tables [types], [split] and [budgets]"
        )));
    }
    let table = |key: &str| -> Result<Option<&toml::Table>, Fatal> {
        file.get(key)
            .map(|v| {
                v.as_table()
                    .ok_or_else(|| bad(format!("`{key}` must be a table")))
            })
            .transpose()
    };
    // Each document of a table with its word. A document has 1 name there.
    let documents = |key: &str| -> Result<Vec<(u32, &str, &str)>, Fatal> {
        let mut out: Vec<(u32, &str, &str)> = Vec::new();
        for (doc, value) in table(key)?.into_iter().flatten() {
            let d = named_doc(s, doc).ok_or_else(|| bad(format!("`{doc}` names no document")))?;
            let value = value
                .as_str()
                .ok_or_else(|| bad(format!("the value of `{doc}` must be a string")))?;
            if out.iter().any(|x| x.0 == d) {
                return Err(bad(format!(
                    "the document of `{doc}` is named twice, by 2 names"
                )));
            }
            out.push((d, doc, value));
        }
        Ok(out)
    };
    let mut out = Answers::default();
    for (d, key, value) in documents("types")? {
        let ty = if value == "keep" {
            None
        } else {
            Some(DocType::from_name(value).ok_or_else(|| {
                bad(format!(
                    "`{value}` for `{key}` is no type; write a type or \"keep\""
                ))
            })?)
        };
        out.types.insert(d, ty);
    }
    for (d, key, value) in documents("split")? {
        match value {
            "split" => {
                out.split.insert(d);
            }
            "keep" => {}
            _ => {
                return Err(bad(format!(
                    "`{value}` for `{key}` is not \"split\" or \"keep\""
                )));
            }
        }
    }
    for (key, value) in table("budgets")?.into_iter().flatten() {
        match (key.as_str(), value.as_bool()) {
            ("hold", Some(v)) => out.hold = v,
            _ => {
                return Err(bad(
                    "the table [budgets] has `hold = true` or `hold = false` only".into(),
                ));
            }
        }
    }
    Ok(out)
}

fn named_doc(s: &State, key: &str) -> Option<u32> {
    if key.contains('#') {
        return None;
    }
    if let Some((d, _)) = crate::context::resolve_target(&s.c, key) {
        return Some(d);
    }
    let path = key.trim_start_matches("./");
    let root = s.cfg.root_of(path)?;
    // The old path of a moved file resolves by the alias of the move. A file
    // of another root with that id as its own id is another document.
    let id = crate::model::root_doc_id(&s.cfg.roots[root], path);
    match s.c.resolve(&id) {
        Res::Found(d, None, true) => {
            let doc = &s.c.docs[d as usize];
            let other = doc.root != root
                && crate::model::canonical(&doc.id) == crate::model::canonical(&id);
            (!other).then_some(d)
        }
        _ => None,
    }
}

// Step 1: binding rules and top files.

/// The change of one document.
struct Change {
    d: u32,
    ty: DocType,
    to: String,
    /// The new text before the links of the whole plan.
    text: String,
    lines: Vec<String>,
}

/// The plan of a step.
#[derive(Default)]
struct Plan {
    changes: Vec<Change>,
    /// The path before and the path after of each file that moves.
    moves: Vec<(String, String)>,
    /// Each text to write, by its path after the moves.
    texts: BTreeMap<String, String>,
    /// The changes of the answers that the run cannot make, with the reason.
    /// With one of them, the run writes nothing.
    failed: Vec<(String, String)>,
    notes: Vec<String>,
    /// The documents that step 4 splits.
    splits: Vec<Parts>,
    /// The links of a locked text that stay.
    kept: Vec<KeptLink>,
    /// The new text of `spec-dna.toml`, in a run of its own.
    held: Option<String>,
}

/// The split of one document.
struct Parts {
    path: String,
    /// The paths of the new documents.
    parts: Vec<String>,
    /// The characters of the document before and after.
    chars: (u32, u32),
    summaries: Vec<String>,
    supersede: Vec<String>,
}

/// The change of one document to a type, with no check of the planned tree.
fn change_of(repo: &Repo, s: &State, d: u32, ty: DocType) -> Result<Change, String> {
    let (cfg, c) = (s.cfg, &s.c);
    let doc = &c.docs[d as usize];
    let said = |e: Fatal| e.message().to_string();
    let top = TOP_TYPES.contains(&ty);
    let to = place(cfg, c, d, ty)?;
    let new_root = cfg.root_of(&to).unwrap_or(doc.root);
    let id = crate::model::root_doc_id(&cfg.roots[new_root], &to);
    let (dropped, mut add) = if id == doc.id {
        if to != doc.path && repo.root.join(&to).exists() {
            return Err(format!("`{to}` already exists"));
        }
        (None, Vec::new())
    } else {
        mv::target_aliases(repo, cfg, c, d, &to, new_root, &id).map_err(said)?
    };
    let retyped = doc.ty != ty || doc.type_failed;
    let mut lines = Vec::new();
    if retyped {
        lines.push(format!("type: {} -> {}", doc.ty.name(), ty.name()));
    }
    mv::drop_ambiguous(c, &mut add, &mut lines);
    let original = s
        .texts
        .get(&doc.path)
        .ok_or_else(|| format!("cannot read {}", doc.path))?;
    // The edits add lines with LF, and a front matter at the start. The text
    // has no BOM and only LF while they run: `Ends::restore` then gives the
    // line ends and the BOM of the file back.
    let (ends, mut text) = Ends::split(original);
    let start = text.clone();
    text = mv::type_lines(cfg, doc, ty, &to, text, &mut lines).map_err(said)?;
    if retyped {
        text = mv::add_headings(
            cfg,
            cfg.root_of(&to).unwrap_or(doc.root),
            ty,
            text,
            &mut lines,
        );
    }
    if top && !serves_all(doc) {
        if let Some(without) = crate::frontmatter::remove_field(&text, "applies-to") {
            text = without;
        }
        text = crate::frontmatter::insert_field(&text, "applies-to", "[\"**\"]", Some("type"));
        lines.push("applies-to: [\"**\"]".to_string());
    }
    if !add.is_empty() {
        text = mv::edit_aliases(&text, &add, dropped.as_deref());
    }
    // The reader of the front matter does not see it after a BOM, so a new
    // front matter at the start of the text would be no front matter.
    if ends.bom && text != start {
        return Err(
            "the file starts with a byte order mark (BOM), so spec-dna reads no front matter in it and adopt cannot edit it; remove the BOM, commit, then run `spec-dna adopt` again"
                .to_string(),
        );
    }
    Ok(Change {
        d,
        ty,
        to,
        text: ends.restore(text),
        lines,
    })
}

/// The BOM and the line end of a file, which the edits of `change_of` keep.
struct Ends {
    bom: bool,
    /// The file has CRLF at each line end and no bare LF.
    crlf: bool,
}

impl Ends {
    /// The ends of `text`, and `text` with no BOM and with LF only. A file
    /// with CRLF and bare LF (mixed ends) stays as it is.
    fn split(text: &str) -> (Ends, String) {
        let (bom, rest) = match text.strip_prefix('\u{feff}') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let crlf =
            rest.contains("\r\n") && rest.matches('\n').count() == rest.matches("\r\n").count();
        let lf = if crlf {
            rest.replace("\r\n", "\n")
        } else {
            rest.to_string()
        };
        (Ends { bom, crlf }, lf)
    }

    fn restore(&self, text: String) -> String {
        let text = if self.crlf {
            text.replace('\n', "\r\n")
        } else {
            text
        };
        if self.bom {
            format!("\u{feff}{text}")
        } else {
            text
        }
    }
}

/// The moves and the texts of a set of changes: each link to a file that moves
/// follows it, also from a document that does not change. A link of a locked
/// text that is no rename stays (ADR 0048).
fn assemble(s: &State, changes: &[&Change]) -> Result<Assembled, Fatal> {
    let c = &s.c;
    let moves: HashMap<String, String> = changes
        .iter()
        .map(|x| (c.docs[x.d as usize].path.clone(), x.to.clone()))
        .filter(|(from, to)| from != to)
        .collect();
    let by_doc: HashMap<u32, &Change> = changes.iter().map(|x| (x.d, *x)).collect();
    let mut texts = BTreeMap::new();
    for (i, d) in c.docs.iter().enumerate() {
        let old_dir = mv::parent(&d.path);
        if let Some(x) = by_doc.get(&(i as u32)) {
            // The text as the person has it gives the line of a link that
            // stops the plan: `x.text` has the lines that adopt added.
            if let Some(original) = s.texts.get(&d.path) {
                mv::rewrite_links_checked(
                    &d.path,
                    original,
                    old_dir,
                    mv::parent(&x.to),
                    &moves,
                    c,
                )?;
            }
            let new = mv::rewrite_links_checked(
                &c.docs[i].path,
                &x.text,
                old_dir,
                mv::parent(&x.to),
                &moves,
                c,
            )?;
            texts.insert(x.to.clone(), new);
            continue;
        }
        let points_here = d.parsed.refs.iter().any(|r| {
            r.kind != RefKind::Wiki
                && matches!(c.resolve_link(&d.path, &r.target), LinkRes::File(ref p, _, _) if moves.contains_key(p))
        });
        if points_here && let Some(text) = s.texts.get(&d.path) {
            let new = mv::rewrite_links_checked(&d.path, text, old_dir, old_dir, &moves, c)?;
            if new != *text {
                // The command writes the file with no BOM, and its reader
                // finds no front matter after a BOM: it does not edit it.
                if text.starts_with('\u{feff}') {
                    return Err(Fatal::Refused(format!(
                        "{}: the file starts with a byte order mark (BOM), so spec-dna reads no front matter in it and adopt cannot edit it; remove the BOM, commit, then run `spec-dna adopt` again",
                        d.path
                    )));
                }
                texts.insert(d.path.clone(), new);
            }
        }
    }
    let ends: Vec<(String, String)> = s
        .files
        .iter()
        .map(|f| (f.clone(), moves.get(f).unwrap_or(f).clone()))
        .collect();
    let kept = renames::keep_in_plan(s.cfg, &s.c, s.read, &ends, &mut texts)?;
    let mut moves: Vec<(String, String)> = moves.into_iter().collect();
    moves.sort();
    Ok(Assembled { moves, texts, kept })
}

struct Assembled {
    moves: Vec<(String, String)>,
    texts: BTreeMap<String, String>,
    kept: Vec<KeptLink>,
}

/// The checks of `mv --type` on the planned tree of a set of changes, and
/// SD405 with the links, whatever its severity.
fn prove(s: &State, changes: &[&Change]) -> Result<Corpus, String> {
    let assembled = assemble(s, changes).map_err(|e| e.message().to_string())?;
    let retyped: Vec<Retyped> = changes
        .iter()
        .map(|x| Retyped {
            d: x.d,
            ty: x.ty,
            to: x.to.clone(),
        })
        .collect();
    let texts: HashMap<String, String> = assembled.texts.into_iter().collect();
    let read = |p: &str| s.texts.get(p).cloned();
    let after = mv::prove_types(s.cfg, &s.c, &retyped, &texts, &read)
        .and_then(|after| locked(s, &after, &texts).map(|()| after));
    after.map_err(|why| {
        let kept: Vec<String> = assembled.kept.iter().map(|k| k.note()).collect();
        if kept.is_empty() {
            why
        } else {
            format!("{why}; {}", kept.join("; "))
        }
    })
}

/// SD405 of the planned tree against the committed tree.
fn locked(s: &State, after: &Corpus, texts: &HashMap<String, String>) -> Result<(), String> {
    let none = Snapshot::empty();
    let before = |p: &str| s.texts.get(p).cloned();
    let planned = |p: &str| texts.get(p).or_else(|| s.texts.get(p)).cloned();
    match check::locked_proof(s.cfg, (&s.c, after), (&none, &none), &before, &planned).first() {
        Some(d) => Err(format!(
            "the locked text of the decision `{}` would change ({}:{})",
            d.doc, d.path, d.line
        )),
        None => Ok(()),
    }
}

/// Step 1 (ADR 0045): the plan of the answers. Each change is proved with the
/// changes that passed before it, and one that fails goes into `plan.failed`.
/// It returns the planned tree of the changes that pass, or `None` with none.
fn binding_rules(
    repo: &Repo,
    s: &State,
    answers: &Answers,
) -> Result<(Plan, Option<Corpus>), Fatal> {
    let c = &s.c;
    let mut plan = Plan::default();
    let mut wanted: Vec<(u32, DocType)> = Vec::new();
    for (&d, &ty) in &answers.types {
        let Some(ty) = ty else {
            continue;
        };
        let doc = &c.docs[d as usize];
        let found = offers(s.cfg, c, d);
        if found.types.contains(&ty) {
            wanted.push((d, ty));
        } else if doc.ty == ty && !doc.type_failed {
            // Nothing to change: a second run reads the same answers.
        } else if let Some((_, why)) = found.blocked.iter().find(|b| b.0 == ty) {
            plan.failed.push((doc.path.clone(), why.clone()));
        } else {
            let allowed: Vec<&str> = found.types.iter().map(|t| t.name()).collect();
            return Err(Fatal::Usage(format!(
                "--answers: `{}` cannot become `{}`; {}",
                doc.id,
                ty.name(),
                if allowed.is_empty() {
                    "it keeps its type".to_string()
                } else {
                    format!("write one of {} or \"keep\"", allowed.join(", "))
                }
            )));
        }
    }
    wanted.sort_by(|a, b| c.docs[a.0 as usize].path.cmp(&c.docs[b.0 as usize].path));
    let mut taken: HashSet<String> = HashSet::new();
    let mut after: Option<Corpus> = None;
    for (d, ty) in wanted {
        let path = c.docs[d as usize].path.clone();
        let change = match change_of(repo, s, d, ty) {
            Ok(x) => x,
            Err(why) => {
                plan.failed.push((path, why));
                continue;
            }
        };
        let new_root = s.cfg.root_of(&change.to).unwrap_or(c.docs[d as usize].root);
        let id = crate::model::root_doc_id(&s.cfg.roots[new_root], &change.to);
        let new_id = crate::model::canonical(&id);
        if taken.contains(&new_id) {
            plan.failed.push((
                path,
                format!("another document of this run takes `{}`", change.to),
            ));
            continue;
        }
        // Each proof holds the changes that passed before, so the run names the
        // document that breaks the set.
        let mut set: Vec<&Change> = plan.changes.iter().collect();
        set.push(&change);
        match prove(s, &set) {
            Ok(corpus) => {
                taken.insert(new_id);
                after = Some(corpus);
                plan.changes.push(change);
            }
            Err(mut why) => {
                let old = &c.docs[d as usize].id;
                if c.lookup
                    .get(&crate::model::canonical(old))
                    .is_some_and(|v| v.len() > 1)
                {
                    why = format!(
                        "{why}; the id `{old}` names 2 documents or more (SD201), so give one of them another id first"
                    );
                }
                plan.failed.push((path, why));
            }
        }
    }
    if after.is_some() {
        let all: Vec<&Change> = plan.changes.iter().collect();
        let assembled = assemble(s, &all)?;
        plan.moves = assembled.moves;
        plan.texts = assembled.texts;
        plan.kept = assembled.kept;
    }
    Ok((plan, after))
}

// Step 4: budget debt.

/// A document over its hard budget, with the level 2 sections that can move.
struct InDebt {
    doc: u32,
    hard: u32,
    sections: usize,
}

fn debt(s: &State) -> Vec<InDebt> {
    let mut out: Vec<InDebt> =
        s.c.docs
            .iter()
            .enumerate()
            .filter_map(|(i, d)| {
                let hard = order::over_hard(s.cfg, d)?;
                let text = s.texts.get(&d.path)?;
                Some(InDebt {
                    doc: i as u32,
                    hard,
                    sections: split::movable_sections(s.cfg, d, text).len(),
                })
            })
            .collect();
    out.sort_by(|a, b| {
        let path = |x: &InDebt| &s.c.docs[x.doc as usize].path;
        path(a).cmp(path(b))
    });
    out
}

/// Plans the split of each wanted document, after the changes of step 1: the
/// split of `mv --split`, 1 document after the other. A document with nothing
/// to split gets a note. A split that cannot be made or proven fails the run.
fn budget_debt(
    repo: &Repo,
    s: &State,
    wanted: &BTreeSet<u32>,
    debt: &[InDebt],
    plan: &mut Plan,
    after: &mut Option<Corpus>,
) -> Result<(), Fatal> {
    let mut paths: Vec<&Doc> = wanted.iter().map(|&d| &s.c.docs[d as usize]).collect();
    paths.sort_by(|a, b| a.path.cmp(&b.path));
    for doc in paths {
        let path = doc.path.clone();
        let in_debt = debt.iter().find(|x| s.c.docs[x.doc as usize].path == path);
        let nothing = match in_debt {
            None => Some("it is not over its hard budget"),
            Some(x) if x.sections == 0 => Some("no level 2 section can move"),
            Some(_) => None,
        };
        if let Some(why) = nothing {
            plan.notes.push(format!("{path}: not split: {why}"));
            continue;
        }
        let changed = plan
            .changes
            .iter()
            .any(|x| s.c.docs[x.d as usize].path == path);
        if changed {
            // Its moved ids would not resolve in the committed tree, so they
            // would get no alias.
            plan.failed.push((
                path,
                "this run changes its type, so it cannot split it too; split it in a later run, after the merge of the type change".into(),
            ));
            continue;
        }
        let now = after.as_ref().unwrap_or(&s.c);
        let overlay: HashMap<String, String> = plan.texts.clone().into_iter().collect();
        let planned = split::plan_sections(repo, s.cfg, now, Some(&s.c), &path, overlay);
        let (sections, texts, next) = match planned {
            Ok(x) => x,
            Err(Fatal::Refused(why) | Fatal::Usage(why)) => {
                plan.failed.push((path, why));
                continue;
            }
            Err(e) => return Err(e),
        };
        // The split compares with the tree before it. The proof of `adopt`
        // compares with the committed tree.
        let moves: HashMap<&str, &str> = plan
            .moves
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        let name = |p: &str| moves.get(p).map_or(p, |to| to).to_string();
        let read = |p: &str| s.texts.get(p).cloned();
        let proof = mv::prove_same(&s.c, &next, &name)
            .and_then(|()| mv::prove_gate(s.cfg, &s.c, &next, &texts, &read))
            .and_then(|()| locked(s, &next, &texts));
        if let Err(why) = proof {
            plan.failed.push((path, why));
            continue;
        }
        plan.texts = texts.into_iter().collect();
        plan.splits.push(Parts {
            path,
            parts: sections.parts.into_iter().map(|p| p.to_path).collect(),
            chars: sections.chars,
            summaries: sections.summaries,
            supersede: sections.supersede_candidates,
        });
        *after = Some(next);
    }
    Ok(())
}

/// True if the configuration does not hold the debt: step 4 writes `growth =
/// 0`, and `amendment-growth` if the project has no value of its own.
fn holds_no_debt(cfg: &Config) -> bool {
    cfg.growth != 0 || cfg.amendment_growth.is_none()
}

/// The allowance of the amendments that step 4 writes (ADR 0047).
const AMENDMENT_GROWTH: u32 = 4000;

/// `text` of `spec-dna.toml` with `growth = 0` in `[budgets]`, and with
/// `amendment-growth` if the table has none. The other lines stay.
fn held_config(text: &str, cfg: &Config) -> Result<String, String> {
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let amendment = cfg.amendment_growth.unwrap_or(AMENDMENT_GROWTH);
    let mut keys = vec!["growth = 0".to_string()];
    if cfg.amendment_growth.is_none() {
        keys.push(format!("amendment-growth = {amendment}"));
    }
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let header = |l: &str| l.split('#').next().unwrap_or("").trim() == "[budgets]";
    match lines.iter().position(|l| header(l)) {
        Some(at) => {
            let end = lines[at + 1..]
                .iter()
                .position(|l| l.trim_start().starts_with('['))
                .map_or(lines.len(), |i| at + 1 + i);
            let growth = lines[at + 1..end]
                .iter()
                .position(|l| l.split('=').next().is_some_and(|k| k.trim() == "growth"))
                .map(|i| at + 1 + i);
            if let Some(i) = growth {
                lines[i] = keys.remove(0);
            }
            for (n, key) in keys.into_iter().enumerate() {
                lines.insert(at + 1 + n, key);
            }
        }
        None => {
            lines.push(String::new());
            lines.push("[budgets]".to_string());
            lines.extend(keys);
        }
    }
    let new = format!("{}{ending}", lines.join(ending));
    match Config::parse(&new) {
        Ok(c) if c.growth == 0 && c.amendment_growth == Some(amendment) => Ok(new),
        _ => Err(format!(
            "adopt cannot edit this form of the budgets; write `growth = 0` and `amendment-growth = {amendment}` under `[budgets]` by hand"
        )),
    }
}

/// The text of a document of the tree after the plan: the text that the plan
/// writes, or else the text that the tree has now.
fn planned_text<'a>(
    s: &'a State,
    plan: &'a Plan,
    c: &'a Corpus,
) -> impl Fn(u32) -> Option<String> + 'a {
    move |d| {
        let path = &c.docs[d as usize].path;
        // The corpus of the tree before the plan has the text of the tree.
        let planned = if std::ptr::eq(c, &s.c) {
            None
        } else {
            plan.texts.get(path)
        };
        planned.or_else(|| s.texts.get(path)).cloned()
    }
}

/// What a person must still look at after the plan.
fn notes(s: &State, plan: &Plan, after: &Corpus) -> Vec<String> {
    let c = &s.c;
    let mut out: Vec<String> = plan.kept.iter().map(KeptLink::note).collect();
    for x in &plan.splits {
        for path in &x.parts {
            let part = after.by_path.get(path).map(|&i| &after.docs[i as usize]);
            if part.is_some_and(|d| order::over_hard(s.cfg, d).is_some()) {
                out.push(format!(
                    "{path} is over its hard budget, so it is budget debt"
                ));
            }
        }
        if !x.supersede.is_empty() {
            out.push(format!(
                "these moved amendments can change the outcome of the decision, so they are candidates for a new decision: {}",
                x.supersede.join(", ")
            ));
        }
    }
    for (file, text) in &s.instructions {
        for (from, to) in &plan.moves {
            if has_path(text, from) {
                out.push(format!(
                    "{file} names {from}, which moves to {to}; edit that line"
                ));
            }
        }
    }
    let served: HashSet<String> = always_served(after, &Places::new(after, s.cfg))
        .into_iter()
        .map(|i| after.docs[i as usize].path.clone())
        .collect();
    for x in &plan.changes {
        let binding = x.ty == DocType::Rule || TOP_TYPES.contains(&x.ty);
        if binding && !served.contains(&x.to) {
            out.push(format!(
                "`context` does not serve {} to each target: look at its `applies-to` and at the `context` key of its layer",
                x.to
            ));
        }
    }
    // A document that becomes a rule can have lines with a `legacy-keys` token
    // that `check` does not read as a requirement: it gives SD806, and `stats
    // --order` counts the lines as unread. One note names each such document.
    for x in &plan.changes {
        let was = &c.docs[x.d as usize];
        let Some(now) = after.by_path.get(&x.to).map(|&i| &after.docs[i as usize]) else {
            continue;
        };
        if now.unread.is_empty() || !was.unread.is_empty() {
            continue;
        }
        let n = now.unread.len();
        let mut lines: Vec<String> = now
            .unread
            .iter()
            .take(5)
            .map(|(line, token)| format!("line {line}: `{token}`"))
            .collect();
        if n > 5 {
            lines.push("...".to_string());
        }
        // With SD806 off in the configuration, `check` gives nothing.
        let gives = s
            .cfg
            .severity(
                crate::diag::Code::RequirementsUnrecognized,
                s.cfg.root_of(&x.to),
            )
            .is_some();
        out.push(format!(
            "{} has {n} {} with a `legacy-keys` token that `check` does not read as a requirement ({}), so {}`stats --order` counts {} as unread; write each requirement as a list item that starts with its bold key",
            x.to,
            if n == 1 { "line" } else { "lines" },
            lines.join(", "),
            if gives { "`check` gives SD806 and " } else { "" },
            if n == 1 { "it" } else { "them" },
        ));
    }
    // Over its share, the first tier is short entries in each request.
    let each = order::each_request(s.cfg, after, &planned_text(s, plan, after));
    // A document with no section is a short entry also under the share: the
    // note is for a full text over the share.
    if each.short && each.full > each.share {
        out.push(format!(
            "the rules and top files for each target have {} characters in full, over the share of {}; each request gets them as short entries, {} characters",
            each.full, each.share, each.characters
        ));
    }
    for x in &plan.changes {
        let (from, to) = (c.docs[x.d as usize].root, s.cfg.root_of(&x.to));
        if let Some(to) = to.filter(|&to| to != from) {
            let (a, b) = (&s.cfg.roots[from], &s.cfg.roots[to]);
            if (a.profile, &a.rules, a.enforce_budgets) != (b.profile, &b.rules, b.enforce_budgets)
            {
                out.push(format!(
                    "{} moves into a root with another `profile`, `rules` or `enforce-budgets`",
                    x.to
                ));
            }
        }
    }
    // A change of type or a split can put requirements there.
    let high_risk = plan
        .changes
        .iter()
        .map(|x| &x.to)
        .chain(plan.splits.iter().flat_map(|x| &x.parts))
        .filter_map(|p| after.by_path.get(p))
        .map(|&i| &after.docs[i as usize])
        .any(|d| matches!(d.ty, DocType::Rule | DocType::Interface) && !d.reqs.is_empty());
    if high_risk && s.cfg.change_policy != ChangePolicy::None {
        out.push(
            "requirements move into a high-risk layer, so SD917 and SD921 can apply to this change (not to a move of a requirements document, which keeps each key); where they are errors, write a `higher-risk` intent before you commit"
                .to_string(),
        );
    }
    let mut stale = BTreeSet::new();
    let texts: HashMap<String, String> = plan
        .texts
        .iter()
        .map(|(p, t)| (p.clone(), t.clone()))
        .collect();
    for (from, to) in &plan.moves {
        stale.extend(crate::split::rollup_after_move(s.cfg, c, from, to, &texts));
    }
    stale.extend(plan.splits.iter().flat_map(|x| x.summaries.iter().cloned()));
    if !stale.is_empty() {
        let list: Vec<String> = stale.into_iter().collect();
        out.push(format!(
            "these summaries have stale pins after the moves; read each one, then run `spec-dna refresh`: {}",
            list.join(", ")
        ));
    }
    out
}

// The terminal.

/// One line from the terminal, or `None` at the end of the input.
fn ask(
    question: &str,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Option<String>, Fatal> {
    let io = |e: std::io::Error| Fatal::Io(e.to_string());
    write!(out, "{question}: ").map_err(io)?;
    out.flush().map_err(io)?;
    let mut line = String::new();
    let read = input.read_line(&mut line).map_err(io)?;
    Ok((read > 0).then(|| line.trim().to_string()))
}

fn yes(line: Option<String>) -> bool {
    matches!(line.as_deref(), Some("y" | "Y" | "yes"))
}

/// Asks a type for each candidate, then a split for each document in debt that
/// keeps its type. An empty line keeps the document.
fn ask_documents(
    s: &State,
    list: &[Candidate],
    debt: &[InDebt],
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Answers, Fatal> {
    let io = |e: std::io::Error| Fatal::Io(e.to_string());
    let mut answers = Answers::default();
    for x in list.iter().filter(|x| !x.offers.types.is_empty()) {
        let names: Vec<&str> = x.offers.types.iter().map(|t| t.name()).collect();
        let question = format!(
            "Type of {} [{}; Enter = no change]",
            s.c.docs[x.doc as usize].path,
            names.join(", ")
        );
        loop {
            let Some(line) = ask(&question, input, out)? else {
                return Ok(answers);
            };
            if line.is_empty() {
                break;
            }
            if let Some(&ty) = x.offers.types.iter().find(|t| t.name() == line) {
                answers.types.insert(x.doc, Some(ty));
                break;
            }
            writeln!(out, "`{line}` is not in the list.").map_err(io)?;
        }
    }
    for x in debt {
        if x.sections == 0 || answers.types.contains_key(&x.doc) {
            continue;
        }
        let question = format!(
            "Split {} at its {} level 2 section(s)? [y/N]",
            s.c.docs[x.doc as usize].path, x.sections
        );
        if yes(ask(&question, input, out)?) {
            answers.split.insert(x.doc);
        }
    }
    Ok(answers)
}

fn confirmed(input: &mut dyn BufRead, out: &mut dyn Write) -> Result<bool, Fatal> {
    Ok(yes(ask("Write these changes? [y/N]", input, out)?))
}

// The output.

fn list_text(s: &State, list: &[Candidate]) -> String {
    if list.is_empty() {
        return "Binding rules and top files: no candidate\n".to_string();
    }
    let mut out = format!(
        "Binding rules and top files: {} candidate{}\n",
        list.len(),
        if list.len() == 1 { "" } else { "s" }
    );
    for x in list {
        let d = &s.c.docs[x.doc as usize];
        let status = d
            .status
            .as_deref()
            .map_or(String::new(), |v| format!(", {v}"));
        out.push_str(&format!(
            "  {} ({}): {}{status}, {} characters\n    signals: {}\n",
            d.path,
            d.id,
            d.ty.name(),
            d.parsed.body_chars,
            x.signals()
        ));
        let offers: Vec<&str> = x.offers.types.iter().map(|t| t.name()).collect();
        if offers.is_empty() {
            out.push_str("    offers: none\n");
        } else {
            out.push_str(&format!("    offers: {}\n", offers.join(", ")));
        }
        // One line for each reason, with its types.
        let mut reasons: Vec<(&str, Vec<&str>)> = Vec::new();
        for (ty, why) in &x.offers.blocked {
            match reasons.iter_mut().find(|r| r.0 == why.as_str()) {
                Some(r) => r.1.push(ty.name()),
                None => reasons.push((why, vec![ty.name()])),
            }
        }
        for (why, types) in reasons {
            out.push_str(&format!("    not {}: {why}\n", types.join(", ")));
        }
    }
    out
}

fn debt_text(s: &State, debt: &[InDebt]) -> String {
    let mut out = match debt.len() {
        0 => "Budget debt: no document over the hard budget\n".to_string(),
        n => format!(
            "Budget debt: {n} document{} over the hard budget\n",
            if n == 1 { "" } else { "s" }
        ),
    };
    for x in debt {
        let d = &s.c.docs[x.doc as usize];
        out.push_str(&format!(
            "  {} ({}): {} characters, hard budget {}\n",
            d.path, d.id, d.parsed.body_chars, x.hard
        ));
        match x.sections {
            0 => out.push_str("    no split: no level 2 section can move\n"),
            n => out.push_str(&format!("    split: {n} level 2 section(s) can move\n")),
        }
    }
    if holds_no_debt(s.cfg) {
        out.push_str(&format!(
            "spec-dna.toml: `growth = 0` and `amendment-growth = {AMENDMENT_GROWTH}` do not hold the debt yet\n"
        ));
    }
    out
}

fn plan_text(s: &State, plan: &Plan) -> String {
    let mut out = String::new();
    if plan.held.is_some() {
        out.push_str(
            "Changes:\n  spec-dna.toml: the budget keys of the debt\nProof: the file parses, and it has `growth = 0` and an `amendment-growth`.\n",
        );
    }
    if !plan.changes.is_empty() || !plan.splits.is_empty() {
        out.push_str("Changes:\n");
        for x in &plan.changes {
            let from = &s.c.docs[x.d as usize].path;
            let at = if *from == x.to {
                from.clone()
            } else {
                format!("{from} -> {}", x.to)
            };
            out.push_str(&format!("  {at}: {}\n", x.lines.join(", ")));
        }
        for x in &plan.splits {
            out.push_str(&format!(
                "  {}: split, {} -> {} characters; new: {}\n",
                x.path,
                x.chars.0,
                x.chars.1,
                x.parts.join(", ")
            ));
        }
        for path in edited(plan) {
            out.push_str(&format!("  {path}: links to the moved text\n"));
        }
        out.push_str(
            "Proof: each id, alias and requirement still resolves, each accepted decision keeps its locked text, and `check` has no new error.\n",
        );
    }
    for n in &plan.notes {
        out.push_str(&format!("note: {n}\n"));
    }
    out
}

/// The documents that change for their links only.
fn edited(plan: &Plan) -> Vec<&str> {
    let mut changed: HashSet<&str> = plan.changes.iter().map(|x| x.to.as_str()).collect();
    for x in &plan.splits {
        changed.insert(&x.path);
        changed.extend(x.parts.iter().map(String::as_str));
    }
    plan.texts
        .keys()
        .map(String::as_str)
        .filter(|p| *p != config::FILE_NAME && !changed.contains(p))
        .collect()
}

/// The output of a plan that does not pass.
fn failed_text(plan: &Plan) -> String {
    let mut out = "Cannot apply:\n".to_string();
    for (path, why) in &plan.failed {
        out.push_str(&format!("  {path}: {why}\n"));
    }
    out.push_str(if plan.failed.iter().any(|x| x.0 == config::FILE_NAME) {
        "spec-dna adopt: nothing was written; write `hold = false` in the answers, or write the keys by hand\n"
    } else {
        "spec-dna adopt: nothing was written; set each of these documents to \"keep\" in the answers, then run `spec-dna adopt` again\n"
    });
    out
}

/// The object of `--json`: the lists of the run, the plan and `stats --order`
/// before and after it. A plan that does not pass has only `failed`.
#[allow(clippy::too_many_arguments)]
fn json_text(
    s: &State,
    list: &[Candidate],
    debt: &[InDebt],
    plan: &Plan,
    after: &Corpus,
    dry_run: bool,
    written: bool,
) -> String {
    let doc = |i: u32| &s.c.docs[i as usize];
    let candidates = list.iter().map(|x| {
        let d = doc(x.doc);
        let offers: Vec<String> = x.offers.types.iter().map(|t| t.name().into()).collect();
        let named: Vec<String> = x.named.iter().map(|f| (*f).to_string()).collect();
        let blocked = x
            .offers
            .blocked
            .iter()
            .map(|(ty, why)| Obj::new().str("type", ty.name()).str("reason", why).end());
        Obj::new()
            .str("path", &d.path)
            .str("id", &d.id)
            .str("type", d.ty.name())
            .opt_str("status", d.status.as_deref())
            .num("characters", d.parsed.body_chars)
            .strs("named_by", &named)
            .opt_str("word", x.word.as_deref())
            .strs("offers", &offers)
            .raw("blocked", &json::array(blocked))
            .end()
    });
    let debt = debt.iter().map(|x| {
        let d = doc(x.doc);
        Obj::new()
            .str("path", &d.path)
            .str("id", &d.id)
            .str("type", d.ty.name())
            .num("characters", d.parsed.body_chars)
            .num("hard", x.hard)
            .num("sections", x.sections)
            .end()
    });
    let passes = plan.failed.is_empty();
    let changes = plan.changes.iter().filter(|_| passes).map(|x| {
        Obj::new()
            .str("path", &doc(x.d).path)
            .str("to", &x.to)
            .str("type", x.ty.name())
            .strs("lines", &x.lines)
            .end()
    });
    let splits = plan.splits.iter().filter(|_| passes).map(|x| {
        Obj::new()
            .str("path", &x.path)
            .strs("parts", &x.parts)
            .num("before", x.chars.0)
            .num("after", x.chars.1)
            .end()
    });
    let links: Vec<String> = if passes {
        edited(plan).into_iter().map(String::from).collect()
    } else {
        Vec::new()
    };
    let failed = plan
        .failed
        .iter()
        .map(|(path, why)| Obj::new().str("path", path).str("reason", why).end());
    let measure = |c: &Corpus| {
        order::measure(s.cfg, c, &planned_text(s, plan, c))
            .json(false)
            .trim_end()
            .to_string()
    };
    let order = Obj::new()
        .raw("before", &measure(&s.c))
        .raw("after", &measure(if passes { after } else { &s.c }))
        .end();
    Obj::new()
        .str("version", VERSION)
        .bool("dry_run", dry_run)
        .bool("written", written)
        .raw("candidates", &json::array(candidates))
        .raw("debt", &json::array(debt))
        .bool("budgets_held", !holds_no_debt(s.cfg))
        .raw("changes", &json::array(changes))
        .raw("splits", &json::array(splits))
        .bool("config_only", passes && plan.held.is_some())
        .strs("edited", &links)
        .raw("failed", &json::array(failed))
        .strs("notes", &plan.notes)
        .raw("order", &order)
        .end()
}

fn order_text(s: &State, plan: &Plan, c: &Corpus, when: &str) -> String {
    let mut out = format!("stats --order {when}:\n");
    for line in order::measure(s.cfg, c, &planned_text(s, plan, c))
        .text(false)
        .lines()
    {
        out.push_str(&format!("  {line}\n"));
    }
    out
}

// The write.

const RESTORE: &str = "to restore the tree, run `git reset --hard` and `git clean -fd`";

/// Stops the plan for a symbolic link in a path, or a path that git ignores.
fn check_paths(repo: &Repo, s: &State, plan: &Plan) -> Result<(), Fatal> {
    let mut paths: BTreeSet<&str> = plan.texts.keys().map(String::as_str).collect();
    for (from, to) in &plan.moves {
        paths.insert(from);
        paths.insert(to);
    }
    for p in &paths {
        if let Some(m) = finish::path_problem(&repo.root, p) {
            let cut = m.split("; `finish`").next().unwrap_or(&m).to_string();
            return Err(Fatal::Refused(format!(
                "{cut}; {}, so it wrote nothing",
                mv::refusal_note("adopt", p, &m)
            )));
        }
    }
    for p in &paths {
        if !s.c.files.contains(*p) && repo.git.is_ignored(p) {
            return Err(Fatal::Refused(format!(
                "git ignores {p}, so the file cannot be committed; adopt wrote nothing"
            )));
        }
    }
    Ok(())
}

/// Each `git mv`, then each write, then the staging of each path, so that a
/// plain `git commit` holds the whole change. An error is exit code 4.
fn write_all(repo: &Repo, s: &State, plan: &Plan) -> Result<(), Fatal> {
    let fail = |what: String| {
        if what.contains("index.lock") {
            Fatal::Io(format!(
                "{what}; another git process holds the index. Wait until it ends, look at `git status`, then run `spec-dna adopt` again"
            ))
        } else {
            Fatal::Io(format!("{what}; the write stopped half way, {RESTORE}"))
        }
    };
    let folder = |path: &str| -> Result<(), Fatal> {
        match repo.root.join(path).parent() {
            Some(dir) => {
                std::fs::create_dir_all(dir).map_err(|e| fail(format!("{}: {e}", dir.display())))
            }
            None => Ok(()),
        }
    };
    for (from, to) in &plan.moves {
        folder(to)?;
        repo.git.mv(from, to).map_err(fail)?;
    }
    for (path, text) in &plan.texts {
        folder(path)?;
        mv::write(&repo.root.join(path), text).map_err(|e| fail(e.message().to_string()))?;
    }
    for (from, _) in &plan.moves {
        let root = s.cfg.root_of(from).map_or("", |r| &s.cfg.roots[r].path);
        mv::remove_empty_parents(repo, root, from);
    }
    let paths: Vec<String> = plan.texts.keys().cloned().collect();
    repo.git.add_paths(&paths).map_err(fail)
}

/// The stop for the documents that are not valid UTF-8. It names each path
/// and not its text. Nothing is written yet.
fn not_utf8(paths: &[String]) -> Fatal {
    let names: Vec<String> = paths.iter().map(|p| format!("`{p}`")).collect();
    Fatal::Refused(format!(
        "{} not valid UTF-8, and adopt would change each byte of it that is no UTF-8: {}; convert the {} to UTF-8, commit, then run `spec-dna adopt` again. adopt changes nothing",
        if paths.len() == 1 {
            "1 document is"
        } else {
            "some documents are"
        },
        names.join(", "),
        if paths.len() == 1 { "file" } else { "files" },
    ))
}

fn unclean_message(paths: &[String]) -> String {
    let shown: Vec<&str> = paths.iter().take(5).map(String::as_str).collect();
    let more = if paths.len() > shown.len() {
        format!(" and {} more", paths.len() - shown.len())
    } else {
        String::new()
    };
    format!(
        "the working tree is not clean ({} path{}: {}{more}); commit or stash the changes, then run `spec-dna adopt` again. adopt changes nothing",
        paths.len(),
        if paths.len() == 1 { "" } else { "s" },
        shown.join(", ")
    )
}

/// Runs `adopt` in a repository whose configuration has the pin of this
/// binary.
pub fn run(repo: &Repo, cfg: &Config, o: &Opts) -> Result<u8, Fatal> {
    debug_assert_eq!(cfg.pin, VERSION);
    let answers_text = o
        .answers
        .as_ref()
        .map(|p| {
            std::fs::read_to_string(p)
                .map(|t| (p.as_str(), t))
                .map_err(|e| Fatal::Usage(format!("--answers {p}: {e}")))
        })
        .transpose()?;
    let unclean = repo.git.unclean_paths().map_err(Fatal::Io)?;
    if !unclean.is_empty() {
        return Err(Fatal::Refused(unclean_message(&unclean)));
    }
    if repo.head_commit().is_none() {
        return Err(Fatal::Refused(
            "the repository has no commit; commit the project, then run `spec-dna adopt` again"
                .into(),
        ));
    }
    let head_at_start = repo.head_commit();
    let data = TreeData::from_git(&repo.git, "HEAD")?;
    data.with(|tree| {
        let s = State::read(tree, cfg)?;
        if !s.bad.is_empty() {
            return Err(not_utf8(&s.bad));
        }
        let list = candidates(&s);
        let debt = debt(&s);
        let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
        let asks = !o.dry_run && answers_text.is_none();
        let open = list.iter().any(|x| !x.offers.types.is_empty())
            || debt.iter().any(|x| x.sections > 0)
            || holds_no_debt(cfg);
        if asks && open && !terminal {
            return Err(Fatal::Usage(
                "adopt needs --answers <file> without a terminal; `spec-dna adopt --dry-run` lists the candidates".into(),
            ));
        }
        if !o.json {
            print!("{}{}", list_text(&s, &list), debt_text(&s, &debt));
        }
        let mut out = std::io::stdout();
        let mut input = std::io::stdin().lock();
        let mut answers = match &answers_text {
            Some((name, text)) => read_answers(&s, name, text)?,
            None if asks && open => ask_documents(&s, &list, &debt, &mut input, &mut out)?,
            None => Answers::default(),
        };
        let (mut plan, mut after) = binding_rules(repo, &s, &answers)?;
        budget_debt(repo, &s, &answers.split, &debt, &mut plan, &mut after)?;
        // The documents change first. `spec-dna.toml` changes in a run of
        // its own, with no document change.
        let documents = after.is_some();
        if plan.failed.is_empty() && !documents && holds_no_debt(cfg) {
            if asks && open {
                answers.hold = yes(ask(
                    "Write `growth = 0` and `amendment-growth` to spec-dna.toml? [y/N]",
                    &mut input,
                    &mut out,
                )?);
            }
            if answers.hold {
                let path = repo.root.join(config::FILE_NAME);
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| Fatal::Io(format!("{}: {e}", path.display())))?;
                match held_config(&text, cfg) {
                    Ok(new) => {
                        plan.texts.insert(config::FILE_NAME.to_string(), new.clone());
                        plan.held = Some(new);
                        plan.notes.push(
                            "this run changes spec-dna.toml only: put it in a pull request of its own, with no other change (SD503)".into(),
                        );
                    }
                    Err(why) => plan.failed.push((config::FILE_NAME.to_string(), why)),
                }
            }
        }
        if !plan.failed.is_empty() {
            if o.json {
                println!(
                    "{}",
                    json_text(&s, &list, &debt, &plan, &s.c, o.dry_run, false)
                );
            } else {
                print!("{}", failed_text(&plan));
            }
            return Ok(1);
        }
        if documents {
            let found = notes(&s, &plan, after.as_ref().unwrap_or(&s.c));
            plan.notes.extend(found);
            if holds_no_debt(cfg) {
                plan.notes.push(
                    "spec-dna.toml does not hold the budget debt yet: merge these changes first, then run `spec-dna adopt` again with `hold = true` in `[budgets]`; its change is a pull request of its own (SD503)".into(),
                );
            }
        }
        let writes = documents || plan.held.is_some();
        if writes {
            check_paths(repo, &s, &plan)?;
        }
        let now = after.as_ref().unwrap_or(&s.c);
        if !o.json {
            print!("{}", plan_text(&s, &plan));
            print!("{}", order_text(&s, &plan, &s.c, "before"));
            print!("{}", order_text(&s, &plan, now, "after"));
        }
        let report = |written: bool| {
            println!(
                "{}",
                json_text(&s, &list, &debt, &plan, now, o.dry_run, written)
            );
        };
        if o.dry_run {
            if o.json {
                report(false);
                return Ok(0);
            }
            if answers_text.is_none() && open {
                println!(
                    "To choose, write an answers file outside the repository and run `spec-dna adopt --answers <file>`:\n  [types]\n  \"<id or path>\" = \"rule\"   # or another offered type, or \"keep\"\n  [split]\n  \"<id or path>\" = \"split\"  # or \"keep\"\n  [budgets]\n  hold = true"
                );
            }
            println!("spec-dna adopt: dry run, nothing written");
            return Ok(0);
        }
        if !writes {
            if o.json {
                report(false);
            } else {
                println!("spec-dna adopt: nothing to change");
            }
            return Ok(0);
        }
        if asks && !confirmed(&mut input, &mut out)? {
            println!("spec-dna adopt: nothing written");
            return Ok(0);
        }
        // The questions can take a long time, and a person can save an edit
        // meanwhile. The write puts the committed text over the file, so the
        // tree is tested again, and the commit must be the same one.
        if repo.head_commit() != head_at_start {
            return Err(Fatal::Refused(
                "the commit of HEAD changed while adopt waited; adopt changes nothing. Run `spec-dna adopt` again".into(),
            ));
        }
        let unclean = repo.git.unclean_paths().map_err(Fatal::Io)?;
        if !unclean.is_empty() {
            return Err(Fatal::Refused(unclean_message(&unclean)));
        }
        write_all(repo, &s, &plan)?;
        let changed = plan.changes.len() + plan.splits.len();
        if o.json {
            report(true);
        } else if plan.held.is_some() {
            println!(
                "spec-dna adopt: changed spec-dna.toml; merge it in a pull request of its own, then run `spec-dna adopt` again"
            );
        } else {
            println!(
                "spec-dna adopt: changed {changed} document{}; commit the result, then run `spec-dna check --all`",
                if changed == 1 { "" } else { "s" }
            );
        }
        Ok(0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(files: &[(&str, &str)]) -> TreeData {
        TreeData::from_map(
            files
                .iter()
                .map(|(p, t)| (p.to_string(), t.as_bytes().to_vec()))
                .collect(),
        )
    }

    fn config() -> Config {
        Config::parse(&format!(
            "spec-dna = \"{VERSION}\"\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
        ))
        .unwrap()
    }

    #[test]
    fn a_path_is_named_only_as_a_whole_path() {
        let p = "docs/rules.md";
        for text in [
            "Read docs/rules.md.",
            "See `./docs/rules.md` now",
            "@docs/rules.md",
            "[x](docs/rules.md#a)",
            "docs/rules.md",
        ] {
            assert!(has_path(text, p), "{text}");
        }
        for text in [
            "old/docs/rules.md",
            "../docs/rules.md",
            "docs/rules.mdx",
            "docs/rules.md.bak",
            "my-docs/rules.md",
        ] {
            assert!(!has_path(text, p), "{text}");
        }
    }

    #[test]
    fn the_terminal_takes_an_offered_type_or_no_change() {
        let cfg = config();
        let data = tree(&[
            (
                "docs/procedures/coding-rules.md",
                "---\nstatus: active\n---\n# Coding rules\n\n## Steps\n\nRun.\n",
            ),
            (
                "docs/procedures/house-rules.md",
                "---\nstatus: active\n---\n# House rules\n\n## Steps\n\nRun.\n",
            ),
        ]);
        data.with(|tree| {
            let s = State::read(tree, &cfg).unwrap();
            let list = candidates(&s);
            assert_eq!(list.len(), 2);
            let mut input = std::io::Cursor::new("terms\nrule\n\n");
            let mut out = Vec::new();
            let answers = ask_documents(&s, &list, &[], &mut input, &mut out).unwrap();
            assert_eq!(
                answers.types.values().copied().collect::<Vec<_>>(),
                [Some(DocType::Rule)]
            );
            let out = String::from_utf8(out).unwrap();
            assert!(out.contains("`terms` is not in the list."), "{out}");
            // Both documents keep their type, so a split is asked for the one
            // that has a section.
            let debt = [
                InDebt {
                    doc: 0,
                    hard: 1,
                    sections: 2,
                },
                InDebt {
                    doc: 1,
                    hard: 1,
                    sections: 0,
                },
            ];
            let mut input = std::io::Cursor::new("\n\ny\n");
            let mut out = Vec::new();
            let answers = ask_documents(&s, &list, &debt, &mut input, &mut out).unwrap();
            assert_eq!(answers.split.into_iter().collect::<Vec<_>>(), [0]);
            let out = String::from_utf8(out).unwrap();
            assert_eq!(out.matches("Split ").count(), 1, "{out}");
            for (line, want) in [("y\n", true), ("\n", false), ("no\n", false)] {
                let mut input = std::io::Cursor::new(line);
                let got = confirmed(&mut input, &mut Vec::new()).unwrap();
                assert_eq!(got, want, "{line:?}");
            }
        });
    }
}
