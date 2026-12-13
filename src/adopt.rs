//! The command `spec-dna adopt` (ADR 0045, "The command"). It runs after
//! `init` on a tree that is clean. It reads the committed tree, builds the
//! whole plan in memory, proves it, and then writes. It moves files with
//! `git mv`, stages them, never commits and never deletes a document.
//!
//! The command has steps, and each step is a function of its own. 0.10.0 has
//! step 1, the binding rules and top files (`binding_rules`). Step 4, the
//! budget debt, comes after it.
//!
//! The candidates of step 1 are also the list that `init` prints (`listed`).

use crate::adapters::VERSION;
use crate::check;
use crate::config::{ChangePolicy, Config};
use crate::context::{Places, always_served};
use crate::finish;
use crate::hash::nfc;
use crate::import_docs::corpus_of;
use crate::model::{Corpus, Doc, DocType, LinkRes, Res};
use crate::mv::{self, Retyped};
use crate::order;
use crate::parse::RefKind;
use crate::repo::{Fatal, Repo};
use crate::upgrade_docs::{Tree, TreeData};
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
struct State<'a> {
    cfg: &'a Config,
    c: Corpus,
    /// The text of each document, by path.
    texts: HashMap<String, String>,
    /// The instruction files and their texts.
    instructions: Vec<(&'static str, String)>,
}

impl<'a> State<'a> {
    fn read(tree: &Tree, cfg: &'a Config) -> Result<State<'a>, Fatal> {
        let (mut c, texts) = corpus_of(tree, cfg)?;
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
            c,
            texts,
            instructions,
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

/// The answer for one document: a type, or no change (`None`).
type Answers = BTreeMap<u32, Option<DocType>>;

/// Reads the answers file. It is TOML with one table, `[types]`: each key names
/// a document by id, alias or path, and each value is a type or `keep`.
fn read_answers(s: &State, name: &str, text: &str) -> Result<Answers, Fatal> {
    let bad = |m: String| Fatal::Usage(format!("--answers {name}: {m}"));
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| bad(e.to_string().trim().to_string()))?;
    if let Some(key) = table.keys().find(|k| *k != "types") {
        return Err(bad(format!(
            "`{key}` is not a key of the answers file; it has the table [types]"
        )));
    }
    let mut out = Answers::new();
    let Some(types) = table.get("types") else {
        return Ok(out);
    };
    let types = types
        .as_table()
        .ok_or_else(|| bad("`types` must be a table".into()))?;
    for (key, value) in types {
        let d = named_doc(s, key).ok_or_else(|| bad(format!("`{key}` names no document")))?;
        let value = value
            .as_str()
            .ok_or_else(|| bad(format!("the value of `{key}` must be a string")))?;
        let ty = if value == "keep" {
            None
        } else {
            Some(DocType::from_name(value).ok_or_else(|| {
                bad(format!(
                    "`{value}` for `{key}` is no type; write a type or \"keep\""
                ))
            })?)
        };
        if out.insert(d, ty).is_some() {
            return Err(bad(format!(
                "the document of `{key}` is named twice, by 2 names"
            )));
        }
    }
    Ok(out)
}

/// The document of a key of the answers file: a path, an id or an alias. The
/// path of a document that `adopt` moved resolves by the alias that the move
/// left, so a second run reads the same file.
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
    /// The documents that keep their type, with the reason.
    refused: Vec<(String, String)>,
    notes: Vec<String>,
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
    let mut text = s
        .texts
        .get(&doc.path)
        .cloned()
        .ok_or_else(|| format!("cannot read {}", doc.path))?;
    text = mv::type_lines(cfg, doc, ty, &to, text, &mut lines).map_err(said)?;
    if retyped {
        text = mv::add_headings(cfg, cfg.root_of(&to).unwrap_or(doc.root), ty, text, &mut lines);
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
    Ok(Change {
        d,
        ty,
        to,
        text,
        lines,
    })
}

/// The moves and the texts of a set of changes: each link to a file that moves
/// follows it, also from a document that does not change.
fn assemble(s: &State, changes: &[&Change]) -> (Vec<(String, String)>, BTreeMap<String, String>) {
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
            let new = mv::rewrite_links(&x.text, old_dir, mv::parent(&x.to), &moves, c);
            texts.insert(x.to.clone(), new);
            continue;
        }
        let points_here = d.parsed.refs.iter().any(|r| {
            r.kind != RefKind::Wiki
                && matches!(c.resolve_link(&d.path, &r.target), LinkRes::File(ref p, _, _) if moves.contains_key(p))
        });
        if points_here && let Some(text) = s.texts.get(&d.path) {
            let new = mv::rewrite_links(text, old_dir, old_dir, &moves, c);
            if new != *text {
                texts.insert(d.path.clone(), new);
            }
        }
    }
    let mut moves: Vec<(String, String)> = moves.into_iter().collect();
    moves.sort();
    (moves, texts)
}

/// The checks of `mv --type` on the planned tree of a set of changes.
fn prove(s: &State, changes: &[&Change]) -> Result<Corpus, String> {
    let (_, texts) = assemble(s, changes);
    let retyped: Vec<Retyped> = changes
        .iter()
        .map(|x| Retyped {
            d: x.d,
            ty: x.ty,
            to: x.to.clone(),
        })
        .collect();
    let texts: HashMap<String, String> = texts.into_iter().collect();
    mv::prove_types(s.cfg, &s.c, &retyped, &texts, &|p| s.texts.get(p).cloned())
}

/// Step 1 (ADR 0045): the plan of the answers. Each document is proved alone,
/// and one that fails keeps its type. The changes that pass are proved again as
/// one plan. It returns the planned tree, or `None` with no change.
fn binding_rules(
    repo: &Repo,
    s: &State,
    answers: &Answers,
) -> Result<(Plan, Option<Corpus>), Fatal> {
    let c = &s.c;
    let mut plan = Plan::default();
    let mut wanted: Vec<(u32, DocType)> = Vec::new();
    for (&d, &ty) in answers {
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
            plan.refused.push((doc.path.clone(), why.clone()));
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
                plan.refused.push((path, why));
                continue;
            }
        };
        let new_root = s.cfg.root_of(&change.to).unwrap_or(c.docs[d as usize].root);
        let id = crate::model::root_doc_id(&s.cfg.roots[new_root], &change.to);
        let new_id = crate::model::canonical(&id);
        if taken.contains(&new_id) {
            plan.refused.push((
                path,
                format!("another document of this run takes `{}`", change.to),
            ));
            continue;
        }
        // Each proof holds the changes that the run took before, so one
        // document that breaks the set is the one that stays.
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
                plan.refused.push((path, why));
            }
        }
    }
    let Some(after) = after else {
        return Ok((plan, None));
    };
    let all: Vec<&Change> = plan.changes.iter().collect();
    (plan.moves, plan.texts) = assemble(s, &all);
    plan.notes = notes(s, &plan, &after);
    Ok((plan, Some(after)))
}

/// What a person must still look at after the plan.
fn notes(s: &State, plan: &Plan, after: &Corpus) -> Vec<String> {
    let c = &s.c;
    let mut out = Vec::new();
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
    let high_risk = plan.changes.iter().any(|x| {
        matches!(x.ty, DocType::Rule | DocType::Interface)
            && after
                .by_path
                .get(&x.to)
                .is_some_and(|&i| !after.docs[i as usize].reqs.is_empty())
    });
    if high_risk && s.cfg.change_policy != ChangePolicy::None {
        out.push(
            "requirements move into a high-risk layer, so SD917 and SD921 apply to this change; where they are errors, write a `higher-risk` intent before you commit"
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

/// Asks a type for each candidate. An empty line keeps the document.
fn ask_types(
    s: &State,
    list: &[Candidate],
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Answers, Fatal> {
    let io = |e: std::io::Error| Fatal::Io(e.to_string());
    let mut answers = Answers::new();
    for x in list.iter().filter(|x| !x.offers.types.is_empty()) {
        let names: Vec<&str> = x.offers.types.iter().map(|t| t.name()).collect();
        loop {
            write!(
                out,
                "Type of {} [{}; Enter = no change]: ",
                s.c.docs[x.doc as usize].path,
                names.join(", ")
            )
            .map_err(io)?;
            out.flush().map_err(io)?;
            let mut line = String::new();
            if input.read_line(&mut line).map_err(io)? == 0 {
                return Ok(answers);
            }
            let line = line.trim();
            if line.is_empty() {
                break;
            }
            if let Some(&ty) = x.offers.types.iter().find(|t| t.name() == line) {
                answers.insert(x.doc, Some(ty));
                break;
            }
            writeln!(out, "`{line}` is not in the list.").map_err(io)?;
        }
    }
    Ok(answers)
}

fn confirmed(input: &mut dyn BufRead, out: &mut dyn Write) -> Result<bool, Fatal> {
    let io = |e: std::io::Error| Fatal::Io(e.to_string());
    write!(out, "Write these changes? [y/N]: ").map_err(io)?;
    out.flush().map_err(io)?;
    let mut line = String::new();
    input.read_line(&mut line).map_err(io)?;
    Ok(matches!(line.trim(), "y" | "Y" | "yes"))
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

fn plan_text(s: &State, plan: &Plan) -> String {
    let mut out = String::new();
    if !plan.changes.is_empty() {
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
        let changed: HashSet<&str> = plan.changes.iter().map(|x| x.to.as_str()).collect();
        for path in plan.texts.keys().filter(|p| !changed.contains(p.as_str())) {
            out.push_str(&format!("  {path}: links to the moved files\n"));
        }
        out.push_str(
            "Proof: each id, alias and requirement still resolves, each accepted decision keeps its locked text, and `check` has no new error.\n",
        );
    }
    if !plan.refused.is_empty() {
        out.push_str("Not changed:\n");
        for (path, why) in &plan.refused {
            out.push_str(&format!("  {path}: {why}\n"));
        }
    }
    for n in &plan.notes {
        out.push_str(&format!("note: {n}\n"));
    }
    out
}

fn order_text(cfg: &Config, c: &Corpus, when: &str) -> String {
    let mut out = format!("stats --order {when}:\n");
    for line in order::measure(cfg, c).text(false).lines() {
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
                "{cut}; adopt does not write or move through a link, so it wrote nothing"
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
    let data = TreeData::from_git(&repo.git, "HEAD")?;
    data.with(|tree| {
        let s = State::read(tree, cfg)?;
        let list = candidates(&s);
        let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
        let asks = !o.dry_run && answers_text.is_none();
        let open = list.iter().any(|x| !x.offers.types.is_empty());
        if asks && open && !terminal {
            return Err(Fatal::Usage(
                "adopt needs --answers <file> without a terminal; `spec-dna adopt --dry-run` lists the candidates".into(),
            ));
        }
        print!("{}", list_text(&s, &list));
        let mut out = std::io::stdout();
        let answers = match &answers_text {
            Some((name, text)) => read_answers(&s, name, text)?,
            None if asks && open => {
                ask_types(&s, &list, &mut std::io::stdin().lock(), &mut out)?
            }
            None => Answers::new(),
        };
        let (plan, after) = binding_rules(repo, &s, &answers)?;
        if after.is_some() {
            check_paths(repo, &s, &plan)?;
        }
        print!("{}", plan_text(&s, &plan));
        print!("{}", order_text(cfg, &s.c, "before"));
        print!(
            "{}",
            order_text(cfg, after.as_ref().unwrap_or(&s.c), "after")
        );
        if o.dry_run {
            if answers_text.is_none() && open {
                println!(
                    "To choose, write an answers file outside the repository and run `spec-dna adopt --answers <file>`:\n  [types]\n  \"<id or path>\" = \"rule\"   # or another offered type, or \"keep\""
                );
            }
            println!("spec-dna adopt: dry run, nothing written");
            return Ok(0);
        }
        if after.is_none() {
            println!("spec-dna adopt: nothing to change");
            return Ok(0);
        }
        if asks && !confirmed(&mut std::io::stdin().lock(), &mut out)? {
            println!("spec-dna adopt: nothing written");
            return Ok(0);
        }
        write_all(repo, &s, &plan)?;
        println!(
            "spec-dna adopt: changed {} document{}; commit the result, then run `spec-dna check --all`",
            plan.changes.len(),
            if plan.changes.len() == 1 { "" } else { "s" }
        );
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
            let answers = ask_types(&s, &list, &mut input, &mut out).unwrap();
            assert_eq!(
                answers.values().copied().collect::<Vec<_>>(),
                [Some(DocType::Rule)]
            );
            let out = String::from_utf8(out).unwrap();
            assert!(out.contains("`terms` is not in the list."), "{out}");
            for (line, want) in [("y\n", true), ("\n", false), ("no\n", false)] {
                let mut input = std::io::Cursor::new(line);
                let got = confirmed(&mut input, &mut Vec::new()).unwrap();
                assert_eq!(got, want, "{line:?}");
            }
        });
    }
}
