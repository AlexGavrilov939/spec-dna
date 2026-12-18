//! This module applies the information model of ADR 0001 to one tree. It
//! contains documents with ids, types, statuses and aliases, and it resolves
//! references.

use crate::config::Config;
use crate::diag::Code;
use crate::frontmatter::Value;
use crate::hash::{Hash, nfc};
use crate::parse::ParsedDoc;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DocType {
    Product = 0,
    System = 1,
    Terms = 2,
    Roadmap = 3,
    Questions = 4,
    Rule = 5,
    Requirements = 6,
    Interface = 7,
    Decision = 8,
    Procedure = 9,
    Incident = 10,
    Research = 11,
    Intent = 12,
    Spec = 13,
    Plan = 14,
    Summary = 15,
}

impl DocType {
    /// The number of types. Per-type tables of the configuration have this
    /// length, with the index `DocType as usize`.
    pub const COUNT: usize = 16;

    pub const ALL: [DocType; DocType::COUNT] = [
        DocType::Product,
        DocType::System,
        DocType::Terms,
        DocType::Roadmap,
        DocType::Questions,
        DocType::Rule,
        DocType::Requirements,
        DocType::Interface,
        DocType::Decision,
        DocType::Procedure,
        DocType::Incident,
        DocType::Research,
        DocType::Intent,
        DocType::Spec,
        DocType::Plan,
        DocType::Summary,
    ];

    pub fn name(self) -> &'static str {
        [
            "product",
            "system",
            "terms",
            "roadmap",
            "questions",
            "rule",
            "requirements",
            "interface",
            "decision",
            "procedure",
            "incident",
            "research",
            "intent",
            "spec",
            "plan",
            "summary",
        ][self as usize]
    }

    pub fn from_name(s: &str) -> Option<DocType> {
        DocType::ALL.into_iter().find(|t| t.name() == s)
    }

    /// The names of all types, for messages.
    pub fn names() -> String {
        DocType::ALL.map(DocType::name).join(", ")
    }

    /// The 0.6 type of a 0.5 type name, for hints only. No input accepts an
    /// old name. The table of the names is in `upgrade_old`. A name that 0.6
    /// has too (`spec`, `decision`, `incident`) has no hint: a 0.5 `spec` and
    /// a 0.6 `spec` cannot be told apart by their names.
    pub fn from_old_name(s: &str) -> Option<DocType> {
        crate::upgrade_old::renamed(s)
    }

    /// The text that a message adds to the name of an unknown type: the new
    /// type if the name is a 0.5 type, and the list of types.
    pub fn unknown_hint(s: &str) -> String {
        match DocType::from_old_name(s) {
            Some(t) => format!(
                "`{}` replaces it from 0.6; use one of {}",
                t.name(),
                DocType::names()
            ),
            None => format!("use one of {}", DocType::names()),
        }
    }

    /// The statuses of the type. A type without statuses (for example
    /// incident or research) needs no `status` and accepts any value.
    pub fn statuses(self) -> &'static [&'static str] {
        match self {
            DocType::Rule | DocType::Requirements | DocType::Interface | DocType::Procedure => {
                &["draft", "active", "deprecated", "superseded", "retired"]
            }
            DocType::Decision => &["proposed", "accepted", "superseded", "rejected"],
            DocType::Intent => &["draft", "accepted", "closed"],
            DocType::Spec | DocType::Plan => &["draft", "approved"],
            DocType::Product
            | DocType::System
            | DocType::Terms
            | DocType::Roadmap
            | DocType::Questions
            | DocType::Incident
            | DocType::Research
            | DocType::Summary => &[],
        }
    }

    pub fn has_status(self) -> bool {
        !self.statuses().is_empty()
    }

    pub fn has_requirements(self) -> bool {
        matches!(
            self,
            DocType::Requirements | DocType::Interface | DocType::Rule
        )
    }

    /// True for the 3 types of one change: `intent`, `spec` and `plan`. They
    /// are valid only in the `intent` layer, as `<dir>/<slug>/<type>.md`.
    pub fn is_intent_type(self) -> bool {
        matches!(self, DocType::Intent | DocType::Spec | DocType::Plan)
    }

    /// The part of a message that tells where a type of one change is valid.
    /// The name `spec` also names the 0.5 type that is now `requirements`.
    pub fn intent_only_hint(self) -> String {
        let mut m = format!(
            "type `{0}` is valid only in the `intent` layer, as `<dir>/<slug>/{0}.md`",
            self.name()
        );
        if self == DocType::Spec {
            m.push_str("; the 0.5 type `spec` is the 0.6 type `requirements`");
        }
        m
    }

    /// Normative types: `context` serves them for a matching `applies-to`.
    pub fn is_normative(self) -> bool {
        matches!(
            self,
            DocType::Requirements
                | DocType::Interface
                | DocType::Rule
                | DocType::Procedure
                | DocType::Product
                | DocType::System
                | DocType::Terms
        )
    }

    /// Types that describe the past or give information only. They do not
    /// give drift warnings, and `context` lists them without their text.
    pub fn is_informative(self) -> bool {
        matches!(
            self,
            DocType::Intent
                | DocType::Spec
                | DocType::Plan
                | DocType::Incident
                | DocType::Research
                | DocType::Roadmap
                | DocType::Questions
        )
    }
}

/// The class of a change: the `class` field of an `intent` (design 0.6.0,
/// "Change classes"). A `small-fix` has no intent, so it is not a class of an
/// intent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Class {
    #[default]
    Routine,
    HigherRisk,
}

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Class::Routine => "routine",
            Class::HigherRisk => "higher-risk",
        }
    }

    pub fn from_name(s: &str) -> Option<Class> {
        match s {
            "routine" => Some(Class::Routine),
            "higher-risk" => Some(Class::HigherRisk),
            _ => None,
        }
    }
}

/// A problem that spec-dna finds when it reads the metadata of a document.
#[derive(Clone, Debug)]
pub struct Issue {
    pub code: Code,
    pub line: u32,
    pub target: String,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct Doc {
    pub path: String,
    pub id: String,
    pub root: usize,
    pub ty: DocType,
    pub status: Option<String>,
    pub parsed: Arc<ParsedDoc>,
    /// Aliases from front matter.
    pub aliases: Vec<String>,
    /// Aliases from the root's legacy id patterns.
    pub legacy_aliases: Vec<String>,
    pub supersedes: Vec<(String, u32)>,
    pub depends_on: Vec<(String, u32)>,
    pub applies_to: Vec<String>,
    pub verified_by: Vec<(String, u32)>,
    /// The pins of the front matter field `rests-on` (design 0.8.0, D51), each
    /// with the line of the field. `None` if the field is absent. `Some` with
    /// no pin if the field is there and empty: a `system` or `product` document
    /// is a roll-up document by having the field, with or without pins.
    pub rests_on: Option<Vec<(String, u32)>>,
    pub owner: Option<String>,
    /// The 0.5 type of a document that `upgrade` changed (`note` or
    /// `change`). Only the SD202 exemption reads it.
    pub was_type: Option<String>,
    /// The `class` of an `intent`. A missing value is `routine`. A value that
    /// is not a class gives SD302 and is `routine` too. Any other document
    /// has `routine` and no meaning for it.
    pub class: Class,
    /// True if an `intent` has a valid `class`. An absent, an empty and an
    /// invalid `class` give false (design 0.7.0, section 15). `next` and
    /// `status` then give no class, and `check` still reads `routine`.
    pub class_set: bool,
    /// The `areas` of an `intent`: the names of the areas that the change
    /// touches. Any other document has none.
    pub areas: Vec<String>,
    /// The `from` of an `intent`: the id of the incident that the change
    /// answers, with the line of the field. Any other document has none.
    pub from: Option<(String, u32)>,
    /// The `implements` of an `intent`: the id of the accepted decision, or a
    /// section of it, that holds the contract of the change, with the line of
    /// the field (ADR 0040). An empty value is no field. Any other document has
    /// none.
    pub implements: Option<(String, u32)>,
    pub issues: Vec<Issue>,
    /// The requirement lines that spec-dna does not read, each with its line
    /// number and its first `legacy-keys` token: the data of SD806. One entry
    /// for each line. `stats --order` counts them.
    pub unread: Vec<(u32, String)>,
    /// Indices into `parsed.reqs` of the valid requirements.
    pub reqs: Vec<usize>,
    /// For a decision, the chunks whose heading is one of the required
    /// section headings of the root (the outcome).
    pub outcome: Vec<usize>,
    /// The chunks of the amendment sections: each chunk whose heading matches
    /// an `amendment-sections` name of the root, and the chunks below it.
    pub amendments: Vec<usize>,
    /// The chunks of the history sections (`history-sections` of the root),
    /// with the chunks below them.
    pub history: Vec<usize>,
    /// The chunks of the companion sections (`companion-sections` of the
    /// root), with the chunks below them.
    pub companions: Vec<usize>,
    /// Hash of the chunks outside the amendment, history and live sections,
    /// without link destinations. After a decision is accepted, this text is
    /// frozen (SD405).
    pub frozen_hash: Hash,
    /// Hash of the text in force (design 0.8.1, D84): the chunks outside the
    /// history and live sections, without link destinations. It is the input
    /// of `frozen_hash` plus the amendment sections, so an amendment changes it.
    /// A pin to a whole decision or research document does not match it, but
    /// `pin_force_hash`, which finds the link destinations as 0.9.3 did. Only
    /// the tests read this field now.
    #[cfg_attr(not(test), allow(dead_code))]
    pub force_hash: Hash,
    /// The same chunks as `frozen_hash`, with the hash of each chunk as 0.9.3
    /// found the link destinations (`Chunk.pin`). A pin of a summary, a `system`
    /// document and a `product` document stores it. Only the roll-up pins read
    /// it.
    pub pin_hash: Hash,
    /// The same chunks as `force_hash`, with the hash of each chunk as 0.9.3
    /// found the link destinations. A pin of a decision and of a research
    /// document stores it.
    pub pin_force_hash: Hash,
    /// For a stub that `mv --stub` left at an old path: the id in its
    /// `moved-to` field. A stub has no id of its own and no budget.
    pub moved_to: Option<(String, u32)>,
    /// For an index that `spec-dna index` generated: the hash in its
    /// `generated` field.
    pub generated: Option<String>,
    /// True if the document has no valid type: its `type` is unknown, it
    /// is the type of one change at a wrong place, or it has no type. The
    /// type of the document is then a fallback. SD303 gives the problem, and
    /// the rules of a type (statuses, sections, budgets) do not apply.
    pub type_failed: bool,
    /// True if the document has no type at all. It is in no layer.
    pub untyped: bool,
}

impl Doc {
    /// True if the document can be in a layer. A document with no valid type
    /// is in no layer (D12): `layer list`, SD901 and SD902 use this rule.
    pub fn has_layer(&self) -> bool {
        !(self.type_failed || self.untyped)
    }

    /// The rows of the tables of terms (header `Term` and `Forbidden
    /// synonyms`) of a `terms` document. Another document has none.
    pub fn term_rows(&self) -> &[crate::parse::TermRow] {
        if self.ty == DocType::Terms && !self.type_failed {
            &self.parsed.terms
        } else {
            &[]
        }
    }

    pub fn has_anchor(&self, frag: &str) -> bool {
        self.parsed.chunks.iter().any(|c| c.anchor == frag) || self.req(frag).is_some()
    }

    pub fn req(&self, key: &str) -> Option<usize> {
        self.reqs
            .iter()
            .copied()
            .find(|&i| self.parsed.reqs[i].key == key)
    }

    pub fn status_str(&self) -> &str {
        self.status.as_deref().unwrap_or("")
    }

    pub fn is_inactive(&self) -> bool {
        matches!(
            self.status_str(),
            "superseded" | "retired" | "rejected" | "closed"
        ) || self.moved_to.is_some()
    }

    /// A stub, a generated index, or a document with no valid type: no
    /// budget applies.
    pub fn is_exempt_from_budgets(&self) -> bool {
        self.moved_to.is_some() || self.generated.is_some() || self.type_failed
    }

    /// Returns true if the chunk holds at least one valid requirement.
    pub fn has_req_in(&self, chunk: usize) -> bool {
        self.reqs
            .iter()
            .any(|&r| self.parsed.reqs[r].chunk as usize == chunk)
    }
}

/// A requirement key is a slug: lowercase ASCII letters and digits in
/// hyphen-separated groups.
pub fn is_slug(key: &str) -> bool {
    !key.is_empty()
        && key.split('-').all(|g| {
            !g.is_empty()
                && g.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// Returns the document id for a path under a root (ADR 0001, "Identifiers").
pub fn doc_id(rel: &str) -> String {
    let stem = rel.rsplit_once('.').map_or(rel, |(s, _)| s);
    if let Some((dir, last)) = stem.rsplit_once('/')
        && (last.eq_ignore_ascii_case("readme") || last.eq_ignore_ascii_case("index"))
    {
        return dir.to_string();
    }
    stem.to_string()
}

/// Returns the id of a document under a root. A `README.md` or `index.md`
/// takes the name of its directory. Thus such a file directly in a root takes
/// the name of the root.
pub fn root_doc_id(root: &crate::config::Root, path: &str) -> String {
    let id = bare_doc_id(root, path);
    match &root.namespace {
        Some(ns) if root.rel(path).contains('/') || !is_index_name(&doc_id(root.rel(path))) => {
            format!("{ns}/{id}")
        }
        Some(ns) => ns.clone(),
        None => id,
    }
}

fn is_index_name(id: &str) -> bool {
    !id.contains('/') && (id.eq_ignore_ascii_case("readme") || id.eq_ignore_ascii_case("index"))
}

/// The id of a document without the namespace of a reference root: the id of
/// version 0.2. It stays a fallback name (`Corpus::weak`).
pub fn bare_doc_id(root: &crate::config::Root, path: &str) -> String {
    let rel = root.rel(path);
    let id = doc_id(rel);
    if is_index_name(&id)
        && let Some(name) = root.path.rsplit('/').next().filter(|n| !n.is_empty())
    {
        return name.to_string();
    }
    id
}

pub fn is_doc_path(path: &str) -> bool {
    path.ends_with(".md") || path.ends_with(".markdown")
}

/// Returns the canonical lookup form: NFC, and `PREFIX-0012` becomes `PREFIX-12`.
pub fn canonical(name: &str) -> String {
    let name = nfc(name);
    if let Some((p, n)) = name.rsplit_once('-')
        && !p.is_empty()
        && p.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && p.as_bytes()[0].is_ascii_uppercase()
        && !n.is_empty()
        && n.bytes().all(|b| b.is_ascii_digit())
    {
        let n = n.trim_start_matches('0');
        return format!("{p}-{}", if n.is_empty() { "0" } else { n });
    }
    name.into_owned()
}

#[derive(Debug, PartialEq)]
pub enum Res {
    /// The document, the fragment if any, and whether the fragment exists.
    Found(u32, Option<String>, bool),
    Ambiguous(Vec<u32>),
    Missing,
    CrossRepo(String),
}

#[derive(Debug, PartialEq)]
pub enum LinkRes {
    External,
    /// A tracked file (and the document index if it is one) with a fragment.
    File(String, Option<u32>, Option<String>),
    /// A directory, with the document of its `README.md` or `index.md`.
    Dir(Option<u32>),
    SelfAnchor(String),
    Missing(String),
}

pub struct Corpus {
    pub docs: Vec<Doc>,
    pub lookup: HashMap<String, Vec<u32>>,
    /// The ids without the namespace of a reference root. A name resolves
    /// here only if `lookup` does not have it. These names give no duplicate
    /// id.
    pub weak: HashMap<String, Vec<u32>>,
    /// Section aliases: an `aliases` entry `<old-id>#<anchor>` of the document
    /// that a section moved to.
    pub frag_aliases: HashMap<String, Vec<u32>>,
    pub by_path: HashMap<String, u32>,
    pub files: HashSet<String>,
    pub dirs: HashSet<String>,
    pub req_aliases: HashMap<String, Vec<(u32, usize)>>,
    pub token_prefixes: Vec<String>,
    pub repos: Vec<String>,
    pub self_urls: Vec<String>,
    /// The convention files of the tree (`Config::convention_files`), parsed:
    /// Markdown files that a `conventions` pointer names and that are not
    /// documents. No check, budget, id or rank uses them.
    pub outside: HashMap<String, Arc<ParsedDoc>>,
    /// The `covers:` tags of the test files. `check` and `show` load them
    /// (`evidence::load`). The other commands leave the list empty.
    pub covers: Vec<crate::evidence::Cover>,
}

/// The files of the top folder that a person or a tool can write, and that are
/// documents only with a `type` (rule 11 of the change `carry-fixes`, design
/// 0.9.0, D136).
const TOP_FILES: [&str; 3] = ["AGENTS.md", "CLAUDE.md", "REVIEW.md"];

/// Returns false for `AGENTS.md`, `CLAUDE.md` or `REVIEW.md` of the top folder
/// that has no `type` in its front matter and that no pointer of `[conventions]`
/// names: `init` writes such a file with no front matter, so it is no document.
/// The path rule of `Config::is_excluded` cannot decide this, because it runs
/// before the parse. A pointer keeps the file as a document: it is the one
/// source of the conventions of its type. Every other path gives true.
fn keeps_top_file(config: &Config, path: &str, parsed: &ParsedDoc) -> bool {
    if !TOP_FILES.contains(&path)
        || parsed
            .front_matter
            .as_ref()
            .is_some_and(|fm| fm.get("type").is_some())
    {
        return true;
    }
    let id = config
        .root_of(path)
        .map(|r| canonical(&nfc(&root_doc_id(&config.roots[r], path))));
    config.conventions.iter().flatten().any(|p| {
        let target = p.split('#').next().unwrap_or(p).trim_start_matches("./");
        target == path || id.as_deref() == Some(canonical(target).as_str())
    })
}

impl Corpus {
    /// `files` is every path in the tree. `docs` contains the document paths
    /// with their parsed data, after the filter by roots and excludes.
    pub fn build(
        config: &Config,
        files: Vec<String>,
        docs: Vec<(String, Arc<ParsedDoc>)>,
    ) -> Corpus {
        let mut dirs = HashSet::new();
        for f in &files {
            let mut p = f.as_str();
            while let Some((d, _)) = p.rsplit_once('/') {
                if !dirs.insert(d.to_string()) {
                    break;
                }
                p = d;
            }
        }
        let docs: Vec<Doc> = docs
            .into_iter()
            .filter(|(path, parsed)| keeps_top_file(config, path, parsed))
            .map(|(path, parsed)| make_doc(config, path, parsed))
            .collect();
        let mut lookup: HashMap<String, Vec<u32>> = HashMap::new();
        let mut weak: HashMap<String, Vec<u32>> = HashMap::new();
        let mut frag_aliases: HashMap<String, Vec<u32>> = HashMap::new();
        let mut by_path = HashMap::new();
        let mut req_aliases: HashMap<String, Vec<(u32, usize)>> = HashMap::new();
        for (i, d) in docs.iter().enumerate() {
            let i = i as u32;
            by_path.insert(d.path.clone(), i);
            // A stub has no name: the moved document keeps its old id.
            if d.moved_to.is_some() {
                continue;
            }
            let mut names: Vec<String> = vec![canonical(&d.id)];
            for a in d.aliases.iter().chain(&d.legacy_aliases) {
                if a.contains('#') {
                    frag_aliases.entry(canonical_ref(a)).or_default().push(i);
                } else {
                    names.push(canonical(a));
                }
            }
            names.sort();
            names.dedup();
            for n in names {
                lookup.entry(n).or_default().push(i);
            }
            let root = &config.roots[d.root];
            if root.namespace.is_some() {
                let bare = canonical(&nfc(&bare_doc_id(root, &d.path)));
                weak.entry(bare).or_default().push(i);
            }
            for &r in &d.reqs {
                for a in &d.parsed.reqs[r].aliases {
                    req_aliases
                        .entry(canonical_ref(a))
                        .or_default()
                        .push((i, r));
                }
            }
        }
        Corpus {
            docs,
            lookup,
            weak,
            frag_aliases,
            by_path,
            files: files.into_iter().collect(),
            dirs,
            req_aliases,
            token_prefixes: config.token_prefixes(),
            repos: config.repos.iter().map(|r| r.0.clone()).collect(),
            self_urls: config.self_urls.clone(),
            outside: HashMap::new(),
            covers: Vec::new(),
        }
    }

    /// Resolves an id reference: `id` or `id#fragment`, each with an optional
    /// `@hash`.
    pub fn resolve(&self, target: &str) -> Res {
        let target = strip_hash_suffix(target.trim());
        if let Some((repo, rest)) = target.split_once(':')
            && !repo.is_empty()
            && !repo.contains(['/', '#'])
            && !rest.is_empty()
        {
            return Res::CrossRepo(repo.to_string());
        }
        let (idpart, frag) = match target.split_once('#') {
            Some((a, b)) => (a, Some(b)),
            None => (target, None),
        };
        if let Some(f) = frag
            && let Some(hits) = self
                .req_aliases
                .get(&canonical_ref(&format!("{idpart}#{f}")))
        {
            if hits.len() == 1 {
                let (d, r) = hits[0];
                return Res::Found(
                    d,
                    Some(self.docs[d as usize].parsed.reqs[r].key.clone()),
                    true,
                );
            }
            return Res::Ambiguous(hits.iter().map(|h| h.0).collect());
        }
        let res = self.resolve_name(idpart, frag);
        // A section that moved: the old `<id>#<anchor>` is an alias of the
        // document that holds it now, unless the old document still has it.
        if let Some(f) = frag
            && matches!(res, Res::Missing | Res::Found(_, _, false))
            && let Some(hits) = self
                .frag_aliases
                .get(&canonical_ref(&format!("{idpart}#{f}")))
        {
            return match hits.as_slice() {
                [d] => Res::Found(
                    *d,
                    Some(f.to_string()),
                    self.docs[*d as usize].has_anchor(f),
                ),
                many => Res::Ambiguous(many.to_vec()),
            };
        }
        res
    }

    fn resolve_name(&self, idpart: &str, frag: Option<&str>) -> Res {
        let hits = match self.lookup.get(&canonical(idpart)).map(Vec::as_slice) {
            None | Some([]) => self.weak.get(&canonical(idpart)).map(Vec::as_slice),
            other => other,
        };
        match hits {
            None | Some([]) => Res::Missing,
            Some([d]) => {
                let ok = frag.is_none_or(|f| self.docs[*d as usize].has_anchor(f));
                Res::Found(*d, frag.map(str::to_string), ok)
            }
            Some(many) => {
                // The id of the document itself has priority over the alias of
                // another document. Another check reports the clash as a
                // duplicate id.
                let own: Vec<u32> = many
                    .iter()
                    .copied()
                    .filter(|&d| canonical(&self.docs[d as usize].id) == canonical(idpart))
                    .collect();
                match own.as_slice() {
                    [d] => {
                        let ok = frag.is_none_or(|f| self.docs[*d as usize].has_anchor(f));
                        Res::Found(*d, frag.map(str::to_string), ok)
                    }
                    _ => Res::Ambiguous(many.to_vec()),
                }
            }
        }
    }

    /// Resolves a Markdown link target from the document at `from`.
    pub fn resolve_link(&self, from: &str, target: &str) -> LinkRes {
        let t = target.trim();
        if t.is_empty() {
            return LinkRes::External;
        }
        // A URL under one of `self-urls` is a path from the repository root.
        let (t, absolute) = if t.starts_with("//") || has_scheme(t) {
            match self.self_urls.iter().find_map(|p| strip_url_prefix(p, t)) {
                Some(rest) => (rest, true),
                None => return LinkRes::External,
            }
        } else {
            (t, false)
        };
        let (path_part, frag) = match t.split_once('#') {
            Some((p, f)) => (p, Some(percent_decode(f))),
            None => (t, None),
        };
        let path_part = path_part.split('?').next().unwrap_or("");
        if path_part.is_empty() && !absolute {
            return match frag {
                Some(f) => LinkRes::SelfAnchor(f),
                None => LinkRes::External,
            };
        }
        let decoded = percent_decode(path_part);
        let base = if absolute || decoded.starts_with('/') {
            ""
        } else {
            from.rsplit_once('/').map_or("", |(d, _)| d)
        };
        let Some(joined) = join(base, &decoded) else {
            return LinkRes::Missing(decoded);
        };
        let joined = nfc(&joined).into_owned();
        if self.files.contains(&joined) {
            let doc = self.by_path.get(&joined).copied();
            return LinkRes::File(joined, doc, frag);
        }
        if joined.is_empty() || self.dirs.contains(&joined) {
            let index = ["README.md", "readme.md", "Readme.md", "index.md"]
                .iter()
                .find_map(|n| {
                    let p = if joined.is_empty() {
                        n.to_string()
                    } else {
                        format!("{joined}/{n}")
                    };
                    self.by_path.get(&p).copied()
                });
            return LinkRes::Dir(index);
        }
        if absolute {
            // It can name another branch or commit. Do not check it.
            return LinkRes::External;
        }
        LinkRes::Missing(joined)
    }
}

fn make_doc(config: &Config, path: String, parsed: Arc<ParsedDoc>) -> Doc {
    let root_i = config.root_of(&path).expect("documents are inside a root");
    let root = &config.roots[root_i];
    let id = nfc(&root_doc_id(root, &path)).into_owned();
    let slug = id.rsplit('/').next().unwrap_or(&id).to_string();
    let mut issues = Vec::new();
    if let Some((line, msg)) = &parsed.front_matter_error {
        issues.push(Issue {
            code: Code::FrontMatterSyntax,
            line: *line,
            target: String::new(),
            message: msg.clone(),
        });
    }
    let empty = crate::frontmatter::FrontMatter::default();
    let fm = parsed.front_matter.as_ref().unwrap_or(&empty);

    let list = |key: &str, issues: &mut Vec<Issue>| -> Vec<(String, u32)> {
        match fm.get(key) {
            None => Vec::new(),
            Some((Value::Str(s), l)) => {
                if s.is_empty() {
                    Vec::new()
                } else {
                    vec![(s.clone(), l)]
                }
            }
            Some((Value::List(v), l)) => v.iter().map(|s| (s.clone(), l)).collect(),
            Some((Value::Unsupported(what), l)) => {
                issues.push(Issue {
                    code: Code::FrontMatterField,
                    line: l,
                    target: key.to_string(),
                    message: format!("`{key}` holds {what}; use a string or a list of strings"),
                });
                Vec::new()
            }
        }
    };
    let supersedes = list("supersedes", &mut issues);
    let depends_on = list("depends-on", &mut issues);
    let applies_to = list("applies-to", &mut issues)
        .into_iter()
        .map(|(s, _)| s)
        .collect();
    let verified_by = list("verified-by", &mut issues);
    let rests_on = fm.get("rests-on").map(|_| list("rests-on", &mut issues));
    let aliases: Vec<String> = list("aliases", &mut issues)
        .into_iter()
        .map(|(s, _)| s)
        .collect();
    let scalar = |key: &str, issues: &mut Vec<Issue>| -> Option<(String, u32)> {
        match fm.get(key) {
            None => None,
            Some((Value::Str(s), l)) => Some((s.clone(), l)),
            Some((_, l)) => {
                issues.push(Issue {
                    code: Code::FrontMatterField,
                    line: l,
                    target: key.to_string(),
                    message: format!("`{key}` must be a single string"),
                });
                None
            }
        }
    };
    let owner = scalar("owner", &mut issues).map(|(s, _)| s);
    let fm_type = scalar("type", &mut issues);
    let was_type = scalar("was-type", &mut issues);
    if let Some((v, line)) = &was_type
        && !matches!(v.as_str(), "note" | "change")
    {
        issues.push(Issue {
            code: Code::FrontMatterField,
            line: *line,
            target: "was-type".to_string(),
            message: format!("`was-type` must be `note` or `change`, not `{v}`"),
        });
    }
    let fm_status = scalar("status", &mut issues);
    let moved_to = scalar("moved-to", &mut issues).filter(|(s, _)| !s.is_empty());
    let generated = scalar("generated", &mut issues).and_then(|(s, _)| {
        s.strip_prefix(crate::registry::MARKER)
            .map(|h| h.trim().to_string())
    });
    let rel = root.rel(&path);
    // The type of the place. A type of one change is valid only at its exact
    // place: the other file of such a name gives SD303 below.
    let raw_place = match root.single_type {
        None => config.layers.place_type(rel),
        Some(_) => None,
    };
    let place = raw_place.filter(|&t| !t.is_intent_type() || config.layers.is_intent_place(t, rel));
    if moved_to.is_some() {
        // A stub: no type rules, no status, no requirements, no budget.
        let ty = root
            .single_type
            .or(place)
            .or(root.default_type)
            .unwrap_or(DocType::Research);
        return Doc {
            path,
            id,
            root: root_i,
            ty,
            status: None,
            parsed,
            aliases: Vec::new(),
            legacy_aliases: Vec::new(),
            supersedes: Vec::new(),
            depends_on: Vec::new(),
            applies_to: Vec::new(),
            verified_by: Vec::new(),
            rests_on: None,
            owner,
            was_type: None,
            class: Class::Routine,
            class_set: false,
            areas: Vec::new(),
            from: None,
            implements: None,
            issues,
            unread: Vec::new(),
            reqs: Vec::new(),
            outcome: Vec::new(),
            amendments: Vec::new(),
            history: Vec::new(),
            companions: Vec::new(),
            frozen_hash: Hash::default(),
            force_hash: Hash::default(),
            pin_hash: Hash::default(),
            pin_force_hash: Hash::default(),
            moved_to,
            generated: None,
            type_failed: false,
            untyped: false,
        };
    }

    // The type: in a root of one type, the root. In a mixed root, the front
    // matter, then the place, then `default-type`. At most one SD303 gives
    // the problem.
    let mut wrong_type = false;
    let mut type_failed = false;
    let mut untyped = false;
    let mut want = root.single_type;
    if let Some((t, line)) = fm_type {
        match DocType::from_name(&t) {
            None => {
                wrong_type = true;
                type_failed = true;
                issues.push(Issue {
                    code: Code::TypeInvalid,
                    line,
                    target: t.clone(),
                    message: format!("unknown type `{t}`; {}", DocType::unknown_hint(&t)),
                });
            }
            Some(t2) => match root.single_type {
                Some(st) if st != t2 => {
                    wrong_type = true;
                    issues.push(Issue {
                        code: Code::TypeInvalid,
                        line,
                        target: t.clone(),
                        message: format!(
                            "type `{t}` disagrees with root `{}` of type `{}`",
                            root.path,
                            st.name()
                        ),
                    });
                }
                Some(_) => {}
                None => want = Some(t2),
            },
        }
    }
    if want.is_none() {
        want = raw_place.or(root.default_type);
    }
    let fallback = root
        .single_type
        .or(place)
        .or(root.default_type)
        .unwrap_or(DocType::Research);
    let mut ty = fallback;
    match want {
        Some(w) if !wrong_type => {
            ty = w;
            if !config.allows(w) {
                let names: Vec<&str> = config.types.iter().map(|t| t.name()).collect();
                issues.push(Issue {
                    code: Code::TypeInvalid,
                    line: 1,
                    target: w.name().to_string(),
                    message: format!(
                        "type `{}` is not a type of this project (`types` in spec-dna.toml: {})",
                        w.name(),
                        names.join(", ")
                    ),
                });
            } else if w.is_intent_type() && !config.layers.is_intent_place(w, rel) {
                ty = fallback;
                type_failed = true;
                issues.push(Issue {
                    code: Code::TypeInvalid,
                    line: 1,
                    target: w.name().to_string(),
                    message: w.intent_only_hint().replace(
                        "<dir>",
                        config
                            .layers
                            .layer_of_type(w)
                            .and_then(|i| config.layers.layers()[i].dir())
                            .unwrap_or("intent"),
                    ),
                });
            } else if config.layers.layer_of_type(w).is_none() {
                issues.push(Issue {
                    code: Code::TypeInvalid,
                    line: 1,
                    target: w.name().to_string(),
                    message: if w == DocType::Summary && !config.layers_declared {
                        // A project with no `[layers]` table has no layer for
                        // the type (design 0.8.0, D50). The wording differs
                        // from the one below, so that the fix of SD303 keeps
                        // its text of 0.7.1 for such a project.
                        "the type `summary` has no layer: a project with no `[layers]` table has no layer `summaries`; run `spec-dna layer add summaries` to add one".to_string()
                    } else {
                        format!(
                            "no layer of spec-dna.toml has type `{}`; run `spec-dna {}` to add one",
                            w.name(),
                            // The layer of the summaries has a command with no options.
                            if w == DocType::Summary {
                                "layer add summaries".to_string()
                            } else {
                                format!("layer add <name> --types {}", w.name())
                            }
                        )
                    },
                });
            }
        }
        Some(_) => {}
        None if !wrong_type => {
            type_failed = true;
            untyped = true;
            issues.push(Issue {
                code: Code::TypeInvalid,
                line: 1,
                target: String::new(),
                message: format!(
                    "the document has no type: its front matter has no `type`, its place in root `{}` gives none, and the root has no `default-type`; add `type:`, or move the document into the folder of a layer",
                    root.path
                ),
            });
        }
        None => {}
    }
    let mut class = Class::Routine;
    let mut class_set = false;
    let mut areas: Vec<String> = Vec::new();
    let mut from = None;
    let mut implements = None;
    if ty == DocType::Intent && !type_failed {
        if let Some((v, line)) = scalar("class", &mut issues).filter(|(v, _)| !v.is_empty()) {
            match Class::from_name(&v) {
                Some(c) => {
                    class = c;
                    class_set = true;
                }
                None => {
                    let hint = if v == "small-fix" {
                        "; a small fix has no intent, so delete the intent or use `routine`"
                    } else {
                        ""
                    };
                    issues.push(Issue {
                        code: Code::FrontMatterField,
                        line,
                        target: "class".to_string(),
                        message: format!(
                            "`class` must be `routine` or `higher-risk`, not `{v}`{hint}"
                        ),
                    });
                }
            }
        }
        areas = list("areas", &mut issues)
            .into_iter()
            .map(|(s, _)| s)
            .collect();
        from = scalar("from", &mut issues).filter(|(v, _)| !v.is_empty());
        implements = scalar("implements", &mut issues).filter(|(v, _)| !v.is_empty());
    }
    let status = match fm_status {
        Some((s, line)) => {
            let allowed = |x: &str| type_failed || !ty.has_status() || ty.statuses().contains(&x);
            // If the root maps a legacy word, use the mapped status. The file
            // keeps the legacy word.
            let canon = if allowed(&s) {
                s.clone()
            } else {
                root.status_map
                    .iter()
                    .find(|(from, _)| *from == s)
                    .map_or_else(|| s.clone(), |(_, to)| to.clone())
            };
            if !allowed(&canon) {
                let what = if canon == s {
                    format!("`{s}`")
                } else {
                    format!("`{s}` maps to `{canon}`, which")
                };
                // `draft` is the proposal state of each type but a decision.
                // `proposed` is the proposal state of a decision
                // (docs/types.md). `rejected` and `done` are 0.5 statuses of
                // a change.
                let hint = match canon.as_str() {
                    "proposed" if allowed("draft") => {
                        "; use `draft` for a proposal, or map `proposed` to it with `status-map`"
                    }
                    "rejected" if ty == DocType::Intent => {
                        "; use `closed` for an intent that ended with no result"
                    }
                    "done" if ty == DocType::Intent => {
                        "; `done` ended in 0.6: a finished change is a `research` document"
                    }
                    _ => "",
                };
                issues.push(Issue {
                    code: Code::StatusInvalid,
                    line,
                    target: s.clone(),
                    message: format!(
                        "{what} is not a status of type `{}` ({}){hint}",
                        ty.name(),
                        ty.statuses().join(", ")
                    ),
                });
            }
            Some(canon)
        }
        None if Some(ty) == root.default_type => root.status.clone(),
        None => None,
    };
    if status.is_none() && ty.has_status() && !type_failed {
        issues.push(Issue {
            code: Code::StatusInvalid,
            line: 1,
            target: String::new(),
            message: format!(
                "type `{}` needs a `status` ({})",
                ty.name(),
                ty.statuses().join(", ")
            ),
        });
    }

    let legacy_aliases: Vec<String> = root
        .legacy_ids
        .iter()
        .filter_map(|l| l.alias_for(&slug))
        .collect();

    let mut reqs = Vec::new();
    let mut unread: Vec<(u32, String)> = Vec::new();
    if ty.has_requirements() {
        let mut seen: Vec<&str> = Vec::new();
        for (i, r) in parsed.reqs.iter().enumerate() {
            let legacy = root.legacy_keys.iter().any(|p| p.is_match(&r.key));
            // Without a colon, only a legacy key makes a requirement. Other
            // bold labels are prose, unless a slug key comes with a BCP 14
            // keyword. Then the item is a requirement without its colon, and
            // the check gives SD807.
            if !r.colon && !legacy {
                if is_slug(&r.key) && crate::parse::has_bcp14(&r.text) {
                    issues.push(Issue {
                        code: Code::RequirementColonMissing,
                        line: r.line,
                        target: r.key.clone(),
                        message: format!(
                            "`**{}**` starts a list item with a BCP 14 keyword, but no colon follows the key, so it is not a requirement",
                            r.key
                        ),
                    });
                }
                continue;
            }
            let valid = legacy || is_slug(&r.key);
            if !valid {
                // A key that is a template placeholder gives SD306 only. The
                // author has not chosen the key yet.
                if crate::parse::has_bcp14(&r.text) && !crate::parse::has_placeholder(&r.key) {
                    issues.push(Issue {
                        code: Code::KeyFormat,
                        line: r.line,
                        target: r.key.clone(),
                        message: format!(
                            "requirement key `{}` is not a slug (lowercase letters and digits joined by hyphens) and matches no legacy key pattern",
                            r.key
                        ),
                    });
                }
                continue;
            }
            if seen.contains(&r.key.as_str()) {
                // A repeated legacy key without a colon is a reference, for
                // example in a traceability list. The first item defines it.
                if !r.colon {
                    continue;
                }
                issues.push(Issue {
                    code: Code::KeyDuplicate,
                    line: r.line,
                    target: r.key.clone(),
                    message: format!("requirement key `{}` is used twice in this document", r.key),
                });
                continue;
            }
            seen.push(&r.key);
            reqs.push(i);
        }
        let keys: HashSet<&str> = reqs.iter().map(|&i| parsed.reqs[i].key.as_str()).collect();
        let missed: Vec<&crate::parse::Token> = parsed
            .leads
            .iter()
            .filter(|t| !keys.contains(t.text.as_str()))
            .filter(|t| root.legacy_keys.iter().any(|p| p.is_match(&t.text)))
            .collect();
        if !reqs.is_empty()
            && let Some(first) = missed.first()
        {
            // Some requirements are in a syntax that spec-dna reads, and
            // others are not.
            unread.extend(missed.iter().map(|t| (t.line, t.text.clone())));
            issues.push(Issue {
                code: Code::RequirementsUnrecognized,
                line: first.line,
                target: String::new(),
                message: format!(
                    "{} list items or table rows start with a `legacy-keys` token but are not recognized requirements (first: `{}`)",
                    missed.len(),
                    first.text
                ),
            });
        }
        if reqs.is_empty() {
            let legacy: Vec<&crate::parse::Token> = parsed
                .tokens
                .iter()
                .filter(|t| root.legacy_keys.iter().any(|p| p.is_match(&t.text)))
                .collect();
            unread.extend(legacy.iter().map(|t| (t.line, t.text.clone())));
            if let Some(first) = legacy.first() {
                issues.push(Issue {
                    code: Code::RequirementsUnrecognized,
                    line: first.line,
                    target: String::new(),
                    message: format!(
                        "{} tokens match `legacy-keys` (first: `{}`), but no requirement is recognized; write each one as a list item that starts with its bold key",
                        legacy.len(),
                        first.text
                    ),
                });
            }
        }
    }
    unread.sort_by_key(|u| u.0);
    unread.dedup_by_key(|u| u.0);
    // Each group of required headings needs one matching section (SD305).
    // The chunks that match the first group are the outcome of a decision.
    let mut matched: Vec<usize> = Vec::new();
    // A generated index has no required sections.
    let required: &[Vec<String>] = if generated.is_some() || type_failed {
        &[]
    } else {
        &root.required_sections[ty as usize]
    };
    for (g, group) in required.iter().enumerate() {
        let hits: Vec<usize> = parsed
            .chunks
            .iter()
            .enumerate()
            .filter(|(_, ch)| ch.level > 0 && group.iter().any(|s| same_heading(&ch.heading, s)))
            .map(|(i, _)| i)
            .collect();
        if hits.is_empty() {
            let names: Vec<String> = group.iter().map(|s| format!("`{s}`")).collect();
            issues.push(Issue {
                code: Code::SectionMissing,
                line: 1,
                target: if g == 0 {
                    format!("{}-section", ty.name())
                } else {
                    format!("{}-section-{}", ty.name(), g + 1)
                },
                message: format!(
                    "type `{}` needs a section headed {}",
                    ty.name(),
                    names.join(" or ")
                ),
            });
        }
        if g == 0 {
            matched = hits;
        }
    }
    let outcome = if ty == DocType::Decision {
        matched
    } else {
        Vec::new()
    };
    let amendments = amendment_chunks(&parsed.chunks, &root.amendment_sections[ty as usize]);
    let history = amendment_chunks(&parsed.chunks, &root.history_sections[ty as usize]);
    let companions = amendment_chunks(&parsed.chunks, &root.companion_sections[ty as usize]);
    // The live sections (such as a progress section) record a current
    // state, so their text can change in place.
    let live = amendment_chunks(&parsed.chunks, &root.live_sections[ty as usize]);
    let mut frozen = Vec::new();
    let mut pinned = Vec::new();
    for (i, ch) in parsed.chunks.iter().enumerate() {
        if !amendments.contains(&i) && !history.contains(&i) && !live.contains(&i) {
            frozen.extend_from_slice(&ch.frozen);
            pinned.extend_from_slice(&ch.pin);
        }
    }
    let frozen_hash = crate::hash::hash_bytes(&frozen);
    let pin_hash = crate::hash::hash_bytes(&pinned);
    // The text in force is the same chunks plus the amendment sections: the
    // chunks that are no history and no live section (design 0.8.1, D84).
    let mut in_force = Vec::new();
    let mut pinned_in_force = Vec::new();
    for (i, ch) in parsed.chunks.iter().enumerate() {
        if !history.contains(&i) && !live.contains(&i) {
            in_force.extend_from_slice(&ch.frozen);
            pinned_in_force.extend_from_slice(&ch.pin);
        }
    }
    let force_hash = crate::hash::hash_bytes(&in_force);
    let pin_force_hash = crate::hash::hash_bytes(&pinned_in_force);
    Doc {
        path,
        id,
        root: root_i,
        ty,
        status,
        parsed,
        aliases,
        legacy_aliases,
        supersedes,
        depends_on,
        applies_to,
        verified_by,
        rests_on,
        owner,
        was_type: was_type.map(|(s, _)| s),
        class,
        class_set,
        areas,
        from,
        implements,
        issues,
        unread,
        reqs,
        outcome,
        amendments,
        history,
        companions,
        frozen_hash,
        force_hash,
        pin_hash,
        pin_force_hash,
        moved_to: None,
        generated,
        type_failed,
        untyped,
    }
}

/// Compares headings without case (in any script), and ignores the space at
/// the start and at the end.
pub fn same_heading(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Returns true if a heading is an amendment name. It also returns true if the
/// heading starts with the name and a character that is not a letter or a
/// digit (`Amendment 3: TTL`). The comparison ignores case and a leading
/// section number (`12. Coverage table`, `§4.2 Amendments`).
fn amendment_heading(heading: &str, name: &str) -> bool {
    let h = without_number(heading.trim()).to_lowercase();
    let n = name.trim().to_lowercase();
    match h.strip_prefix(&n) {
        Some(rest) => rest.chars().next().is_none_or(|c| !c.is_alphanumeric()),
        None => false,
    }
}

/// Removes a leading section number and the space after it: `12. `, `4.2 `,
/// `§3 `, `7) `.
fn without_number(heading: &str) -> &str {
    let rest = heading.strip_prefix('§').unwrap_or(heading).trim_start();
    let digits = rest
        .bytes()
        .take_while(|b| b.is_ascii_digit() || *b == b'.')
        .count();
    if digits == 0 || !rest.as_bytes()[0].is_ascii_digit() {
        return heading;
    }
    let after = rest[digits..].strip_prefix(')').unwrap_or(&rest[digits..]);
    match after.strip_prefix([' ', '\t']) {
        Some(r) => r.trim_start(),
        None => heading,
    }
}

/// Returns the chunks of the amendment sections. An amendment section starts
/// at a heading of level 2 or more that matches a name. It continues to the
/// next heading of the same or a higher level.
pub(crate) fn amendment_chunks(chunks: &[crate::parse::Chunk], names: &[String]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut open: Option<u8> = None;
    for (i, ch) in chunks.iter().enumerate() {
        if open.is_some_and(|level| ch.level <= level) {
            open = None;
        }
        if open.is_none()
            && ch.level >= 2
            && names.iter().any(|n| amendment_heading(&ch.heading, n))
        {
            open = Some(ch.level);
        }
        if open.is_some() {
            out.push(i);
        }
    }
    out
}

pub(crate) fn canonical_ref(r: &str) -> String {
    let r = strip_hash_suffix(r);
    match r.split_once('#') {
        Some((d, k)) => format!("{}#{}", canonical(d), nfc(k)),
        None => canonical(r),
    }
}

/// Removes a `@<hex>` at the end (a hash pin that spec-dna reserves for
/// suspect links).
pub fn strip_hash_suffix(s: &str) -> &str {
    if let Some((head, tail)) = s.rsplit_once('@')
        && (4..=64).contains(&tail.len())
        && tail.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return head;
    }
    s
}

/// Returns the rest of `url` after a `self-urls` prefix. In the prefix, `*` is
/// one whole path segment (such as a branch name).
fn strip_url_prefix<'a>(pattern: &str, url: &'a str) -> Option<&'a str> {
    let mut parts = pattern.split('*');
    let mut rest = url.strip_prefix(parts.next()?)?;
    for lit in parts {
        let end = rest.find(['/', '#', '?']).unwrap_or(rest.len());
        if end == 0 {
            return None;
        }
        rest = rest[end..].strip_prefix(lit)?;
    }
    Some(rest)
}

fn has_scheme(s: &str) -> bool {
    match s.find(':') {
        Some(i) if i > 0 => {
            let scheme = &s[..i];
            scheme.as_bytes()[0].is_ascii_alphabetic()
                && scheme
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
        }
        _ => false,
    }
}

fn percent_decode(s: &str) -> String {
    if !s.contains('%') {
        return s.to_string();
    }
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hexval(b[i + 1]), hexval(b[i + 2]))
        {
            out.push(h * 16 + l);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hexval(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|d| d as u8)
}

/// Joins a relative path to a base directory, and resolves `.` and `..`.
/// Returns `None` if the path is outside the repository.
pub fn join(base: &str, rel: &str) -> Option<String> {
    let mut parts: Vec<&str> = if base.is_empty() {
        Vec::new()
    } else {
        base.split('/').collect()
    };
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;

    fn corpus_with(config: &str, files: &[(&str, &str)]) -> Corpus {
        let cfg = Config::parse(config).unwrap();
        let mut all: Vec<String> = files.iter().map(|f| f.0.to_string()).collect();
        all.push("src/main.rs".into());
        let docs = files
            .iter()
            .map(|(p, t)| (p.to_string(), Arc::new(parse(t))))
            .collect();
        Corpus::build(&cfg, all, docs)
    }

    #[test]
    fn a_type_of_0_5_maps_to_its_new_type_for_hints_only() {
        for (old, new) in [
            ("contract", DocType::Interface),
            ("invariant", DocType::Rule),
            ("guide", DocType::Procedure),
            ("runbook", DocType::Procedure),
            ("note", DocType::Research),
            ("reference", DocType::Research),
            ("change", DocType::Intent),
        ] {
            assert_eq!(DocType::from_old_name(old), Some(new), "{old}");
            assert_eq!(DocType::from_name(old), None, "{old}");
        }
        // `spec` is a type of 0.6: it has no hint.
        assert_eq!(DocType::from_old_name("spec"), None);
        assert_eq!(DocType::from_name("spec"), Some(DocType::Spec));
        assert_eq!(DocType::ALL.len(), DocType::COUNT);
        for (i, t) in DocType::ALL.into_iter().enumerate() {
            assert_eq!(t as usize, i, "{}", t.name());
        }
    }

    #[test]
    fn only_a_terms_document_gives_term_rows() {
        let table = "| Term | Meaning | Forbidden synonyms |\n| --- | --- | --- |\n| Valve | A device. | gate; door |\n";
        let c = corpus_with(
            "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\n",
            &[
                ("docs/terms.md", &format!("# Terms\n\n{table}")),
                (
                    "docs/rules/valves.md",
                    &format!("---\ntype: rule\n---\n# Valves\n\n{table}"),
                ),
            ],
        );
        let terms = c.docs.iter().find(|d| d.path == "docs/terms.md").unwrap();
        assert_eq!(terms.ty, DocType::Terms);
        assert_eq!(terms.term_rows().len(), 1);
        assert_eq!(terms.term_rows()[0].term, "Valve");
        assert_eq!(terms.term_rows()[0].forbidden, ["gate", "door"]);
        let rule = c
            .docs
            .iter()
            .find(|d| d.path == "docs/rules/valves.md")
            .unwrap();
        assert_eq!(rule.parsed.terms.len(), 1);
        assert!(rule.term_rows().is_empty());
    }

    #[test]
    fn legacy_statuses_map_per_root() {
        let c = corpus_with(
            "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"active\"\nstatus-map = { released = \"active\", signed-off = \"accepted\" }\n",
            &[
                ("docs/a.md", "---\nstatus: released\n---\n# A\n"),
                ("docs/b.md", "---\nstatus: signed-off\n---\n# B\n"),
                (
                    "docs/d.md",
                    "---\ntype: decision\nstatus: signed-off\n---\n# D\n\n## Decision\n\nX.\n",
                ),
                ("docs/e.md", "---\nstatus: frozen\n---\n# E\n"),
            ],
        );
        let issues = |i: usize| -> Vec<String> {
            c.docs[i].issues.iter().map(|x| x.message.clone()).collect()
        };
        assert_eq!(c.docs[0].status.as_deref(), Some("active"));
        assert!(issues(0).is_empty(), "{:?}", issues(0));
        // `signed-off` maps to `accepted`, which a requirements document does not allow.
        assert_eq!(
            issues(1),
            [
                "`signed-off` maps to `accepted`, which is not a status of type `requirements` (draft, active, deprecated, superseded, retired)"
            ]
        );
        assert_eq!(c.docs[2].status.as_deref(), Some("accepted"));
        assert!(issues(2).is_empty(), "{:?}", issues(2));
        assert_eq!(
            issues(3),
            [
                "`frozen` is not a status of type `requirements` (draft, active, deprecated, superseded, retired)"
            ]
        );
    }

    #[test]
    fn required_sections_per_root() {
        let text = "---\ntype: decision\nstatus: accepted\n---\n# D\n\n## Context\n\nX.\n\n## LÖSUNG\n\nY.\n";
        let c = corpus_with(
            "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\nrequired-sections = { decision = [\"Lösung\"] }\n[[roots]]\npath = \"adr\"\n",
            &[("docs/d.md", text), ("adr/d.md", text)],
        );
        assert_eq!(c.docs[0].outcome, [2]);
        assert!(c.docs[1].outcome.is_empty());
    }

    #[test]
    fn self_urls_resolve_inside_the_repository() {
        let c = corpus_with(
            "spec-dna = \"0.1.0\"\nself-urls = [\"https://example.org/acme/specs/blob/*/\", \"https://example.org/acme/specs/tree/*/\"]\n[[roots]]\npath = \"docs\"\n",
            &[
                ("docs/x/README.md", "# X\n"),
                ("docs/z.md", "# Z\n\n## Part\n"),
            ],
        );
        assert_eq!(
            c.resolve_link(
                "docs/x/README.md",
                "https://example.org/acme/specs/blob/main/docs/z.md#part"
            ),
            LinkRes::File("docs/z.md".into(), Some(1), Some("part".into()))
        );
        assert_eq!(
            c.resolve_link(
                "docs/z.md",
                "https://example.org/acme/specs/tree/v1.2/docs/x/"
            ),
            LinkRes::Dir(Some(0))
        );
        assert_eq!(
            c.resolve_link("docs/z.md", "../docs/x"),
            LinkRes::Dir(Some(0))
        );
        // The file is not at HEAD, but it can be on the named branch. Do not
        // check it.
        assert_eq!(
            c.resolve_link(
                "docs/z.md",
                "https://example.org/acme/specs/blob/old/docs/gone.md"
            ),
            LinkRes::External
        );
        assert_eq!(
            c.resolve_link(
                "docs/z.md",
                "https://example.org/acme/other/blob/main/docs/z.md"
            ),
            LinkRes::External
        );
        assert_eq!(
            strip_url_prefix("https://h/o/r/blob/*/", "https://h/o/r/blob/main/a/b.md"),
            Some("a/b.md")
        );
        assert_eq!(
            strip_url_prefix("https://h/o/r/blob/*/", "https://h/o/r/blob//a.md"),
            None
        );
        assert_eq!(
            strip_url_prefix("https://h/o/r/blob/*/", "https://h/o/r/blob/main"),
            None
        );
    }

    fn corpus(files: &[(&str, &str)]) -> Corpus {
        let cfg = Config::parse(
            "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"active\"\nlegacy-ids = [\"ADR-{n}\"]\nlegacy-keys = [\"R-{n}\"]\n",
        )
        .unwrap();
        let mut all: Vec<String> = files.iter().map(|f| f.0.to_string()).collect();
        all.push("src/main.rs".into());
        let docs = files
            .iter()
            .map(|(p, t)| (p.to_string(), Arc::new(parse(t))))
            .collect();
        Corpus::build(&cfg, all, docs)
    }

    #[test]
    fn ids_from_paths() {
        assert_eq!(doc_id("irrigation/valves.md"), "irrigation/valves");
        assert_eq!(doc_id("irrigation/README.md"), "irrigation");
        assert_eq!(doc_id("README.md"), "README");
        let cfg = Config::parse(
            "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"a/agents\"\n[[roots]]\npath = \".\"\n",
        )
        .unwrap();
        assert_eq!(root_doc_id(&cfg.roots[0], "a/agents/README.md"), "agents");
        assert_eq!(root_doc_id(&cfg.roots[0], "a/agents/x/README.md"), "x");
        assert_eq!(root_doc_id(&cfg.roots[1], "README.md"), "README");
        assert_eq!(canonical("ADR-012"), "ADR-12");
        assert_eq!(canonical("irrigation/valves"), "irrigation/valves");
    }

    #[test]
    fn resolves_ids_aliases_and_fragments() {
        let c = corpus(&[
            (
                "docs/irrigation/valves.md",
                "---\naliases: [irrigation/old]\n---\n# S\n\n## Limits\n\n- **ttl**: The controller SHALL close idle valves. <!-- aliases: irrigation/legacy#shutoff -->\n- **R-7**: The client MUST retry.\n",
            ),
            (
                "docs/decisions/ADR-012-cache.md",
                "---\ntype: decision\nstatus: accepted\n---\n# Cache\n\n## Decision Outcome\n\nX.\n",
            ),
        ]);
        assert_eq!(c.resolve("irrigation/valves"), Res::Found(0, None, true));
        assert_eq!(
            c.resolve("irrigation/old#ttl@3f2a9c1b"),
            Res::Found(0, Some("ttl".into()), true)
        );
        assert_eq!(
            c.resolve("irrigation/valves#limits"),
            Res::Found(0, Some("limits".into()), true)
        );
        assert_eq!(
            c.resolve("irrigation/valves#R-7"),
            Res::Found(0, Some("R-7".into()), true)
        );
        assert_eq!(
            c.resolve("irrigation/valves#nope"),
            Res::Found(0, Some("nope".into()), false)
        );
        assert_eq!(
            c.resolve("irrigation/legacy#shutoff"),
            Res::Found(0, Some("ttl".into()), true)
        );
        assert_eq!(c.resolve("ADR-12"), Res::Found(1, None, true));
        assert_eq!(c.resolve("ADR-0012"), Res::Found(1, None, true));
        assert_eq!(c.resolve("nope/x"), Res::Missing);
        assert_eq!(
            c.resolve("other:irrigation/x"),
            Res::CrossRepo("other".into())
        );
    }

    #[test]
    fn resolves_links() {
        let c = corpus(&[("docs/a/x.md", "# X\n"), ("docs/b.md", "# B\n")]);
        assert_eq!(
            c.resolve_link("docs/a/x.md", "../b.md#b"),
            LinkRes::File("docs/b.md".into(), Some(1), Some("b".into()))
        );
        assert_eq!(
            c.resolve_link("docs/a/x.md", "/src/main.rs"),
            LinkRes::File("src/main.rs".into(), None, None)
        );
        assert_eq!(
            c.resolve_link("docs/a/x.md", "../../src"),
            LinkRes::Dir(None)
        );
        assert_eq!(
            c.resolve_link("docs/a/x.md", "https://x.org/a"),
            LinkRes::External
        );
        assert_eq!(
            c.resolve_link("docs/a/x.md", "mailto:a@b.c"),
            LinkRes::External
        );
        assert_eq!(
            c.resolve_link("docs/a/x.md", "#top"),
            LinkRes::SelfAnchor("top".into())
        );
        assert_eq!(
            c.resolve_link("docs/a/x.md", "y%20z.md"),
            LinkRes::Missing("docs/a/y z.md".into())
        );
        assert_eq!(
            c.resolve_link("docs/a/x.md", "../../../out.md"),
            LinkRes::Missing("../../../out.md".into())
        );
    }

    #[test]
    fn slug_key_without_colon_warns() {
        let c = corpus(&[(
            "docs/a.md",
            "# A\n\n- **member-registration** [1.1]: The desk SHALL check an identity document.\n- **note** this list item is prose.\n- **ok-key**: The system MUST run.\n",
        )]);
        let d = &c.docs[0];
        assert_eq!(d.reqs.len(), 1);
        let w: Vec<&Issue> = d
            .issues
            .iter()
            .filter(|i| i.code == Code::RequirementColonMissing)
            .collect();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].target, "member-registration");
        assert_eq!(w[0].line, 3);
    }

    #[test]
    fn legacy_keys_need_no_colon() {
        let c = corpus(&[
            (
                "docs/s.md",
                "# S\n\n## Intro\n\n- **Goal** a bold label in prose\n- **Step.** a numbered label in prose\n\n## Rules\n\n- **R-1** The client MUST retry.\n- **R-2:** The server SHALL log.\n- **R-3.** The cache MAY drop entries.\n- **ok-key**: The system MUST run.\n- **other** no colon and not a legacy key\n",
            ),
            (
                "docs/table.md",
                "# T\n\n| Key | Rule |\n| --- | --- |\n| R-1 | The client MUST retry. |\n| R-2 | The server SHALL log. |\n",
            ),
            (
                "docs/notes/n.md",
                "---\ntype: research\n---\n# N\n\nSee R-1 and R-2.\n",
            ),
        ]);
        let s = &c.docs[0];
        let keys: Vec<&str> = s
            .reqs
            .iter()
            .map(|&r| s.parsed.reqs[r].key.as_str())
            .collect();
        assert_eq!(keys, ["R-1", "R-2", "R-3", "ok-key"]);
        // A traceability list repeats legacy keys without a colon: no error.
        let c2 = corpus(&[(
            "docs/t.md",
            "# T\n\n- **R-1** The client MUST retry.\n\n## Tests\n\n- **R-1** covered by test_retry\n- **ok**: The system MUST run.\n- **ok**: The system MUST run again.\n",
        )]);
        let codes: Vec<Code> = c2.docs[0].issues.iter().map(|i| i.code).collect();
        assert_eq!(codes, [Code::KeyDuplicate]);
        assert_eq!(c2.docs[0].reqs.len(), 2);
        assert!(s.issues.is_empty(), "{:?}", s.issues);
        assert!(!s.has_req_in(1) && s.has_req_in(2));
        // A spec with legacy-key tokens and no recognized requirement gets a
        // warning. A research document does not.
        let t: Vec<(Code, u32)> = c.docs[1].issues.iter().map(|i| (i.code, i.line)).collect();
        assert_eq!(t, [(Code::RequirementsUnrecognized, 5)]);
        assert!(c.docs[1].issues[0].message.starts_with("2 tokens match"));
        assert!(c.docs[2].issues.is_empty());
    }

    #[test]
    fn partial_recognition_warns() {
        let c = corpus(&[(
            "docs/s.md",
            "# S\n\n- **R-1** The client MUST retry.\n- R-2 The server SHALL log.\n\n| Key | Rule |\n| --- | --- |\n| R-3 | The cache MAY drop entries. |\n\n## Tests\n\n| R-1 | test_retry |\n| --- | --- |\n| R-1 | test_retry_twice |\n",
        )]);
        let d = &c.docs[0];
        assert_eq!(d.reqs.len(), 1);
        let t: Vec<(Code, u32, &str)> = d
            .issues
            .iter()
            .map(|i| (i.code, i.line, i.message.as_str()))
            .collect();
        // A traceability row of a recognized key does not count.
        assert_eq!(
            t,
            [(
                Code::RequirementsUnrecognized,
                4,
                "2 list items or table rows start with a `legacy-keys` token but are not recognized requirements (first: `R-2`)"
            )]
        );
    }

    #[test]
    fn amendment_sections_per_root() {
        let base = "---\ntype: decision\nstatus: accepted\n---\n# D\n\n## Lösung\n\nUse X.\n\n### Nachtrag 2: scope\n\nAlso Y.\n\n## Nachtrag 1: TTL\n\nThe TTL is 5 min.\n\n#### Detail\n\nZ.\n\n## Folgen\n\nW.\n\n## Nachtragsplan\n\nV.\n";
        let cfg = "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\nrequired-sections = { decision = [\"Lösung\"] }\namendment-sections = { decision = [\"Nachtrag\"] }\n[[roots]]\npath = \"adr\"\n";
        let c = corpus_with(cfg, &[("docs/d.md", base), ("adr/d.md", base)]);
        let d = &c.docs[0];
        let headings: Vec<&str> = d
            .amendments
            .iter()
            .map(|&i| d.parsed.chunks[i].heading.as_str())
            .collect();
        // `Nachtragsplan` starts with the name, but a letter follows it.
        assert_eq!(headings, ["Nachtrag 2: scope", "Nachtrag 1: TTL", "Detail"]);
        // A leading section number does not count.
        assert!(amendment_heading(
            "12. Coverage table (requirement -> test)",
            "Coverage table"
        ));
        assert!(amendment_heading("§4.2 Amendments", "amendments"));
        assert!(amendment_heading("7) Amendments", "Amendments"));
        assert!(!amendment_heading("12.Coverage table", "Coverage table"));
        // The default name is `Amendments`.
        assert!(c.docs[1].amendments.is_empty());
        let frozen = |text: &str| corpus_with(cfg, &[("docs/d.md", text)]).docs[0].frozen_hash;
        // Amendment text can change and grow. The other text is frozen.
        assert_eq!(frozen(base), frozen(&base.replace("5 min", "10 min")));
        assert_eq!(
            frozen(base),
            frozen(&format!("{base}\n## Nachtrag 3\n\nMore.\n"))
        );
        assert_ne!(frozen(base), frozen(&base.replace("W.", "W2.")));
        assert_ne!(frozen(base), frozen(&base.replace("Use X.", "Use X2.")));
    }

    #[test]
    fn the_hash_in_force_sees_an_amendment_and_not_a_live_section() {
        let base = "---\ntype: decision\nstatus: accepted\n---\n# D\n\n## Decision\n\nUse X, see [the page](a.md).\n\n## Amendments\n\n### 2026-11-01\n\nThe TTL is 5 min.\n\n## Status\n\n- step 1: open\n\n## History\n\n- 2026-10-01: proposed\n";
        let cfg = "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\nhistory-sections = { decision = [\"History\"] }\nlive-sections = { decision = [\"Status\"] }\n";
        let hashes = |text: &str| {
            let c = corpus_with(cfg, &[("docs/d.md", text)]);
            (c.docs[0].frozen_hash, c.docs[0].force_hash)
        };
        let (frozen, force) = hashes(base);
        // An edit of an amendment, and a new amendment, change the hash in
        // force. They do not change `frozen_hash`.
        let edited = hashes(&base.replace("5 min", "10 min"));
        assert_eq!(edited.0, frozen);
        assert_ne!(edited.1, force);
        let added = hashes(&format!("{base}\n## Amendments 2\n\nMore.\n"));
        assert_ne!(added.1, force);
        // An edit of a live section or of the history changes neither hash.
        let live = hashes(&base.replace("step 1: open", "step 1: done"));
        assert_eq!(live, (frozen, force));
        let hist = hashes(&base.replace("proposed", "accepted"));
        assert_eq!(hist, (frozen, force));
        // A link destination counts in neither hash.
        let link = hashes(&base.replace("a.md", "b.md"));
        assert_eq!(link, (frozen, force));
        // The outcome is in both hashes.
        let outcome = hashes(&base.replace("Use X", "Use Y"));
        assert_ne!(outcome.0, frozen);
        assert_ne!(outcome.1, force);
        // A research document has a hash in force too.
        let note = "# Study\n\nOne writer is enough.\n";
        let a = corpus_with(cfg, &[("docs/n.md", note)]).docs[0].force_hash;
        let b = corpus_with(cfg, &[("docs/n.md", &note.replace("One", "Two"))]).docs[0].force_hash;
        assert_ne!(a, b);
    }

    #[test]
    fn live_sections_are_not_frozen() {
        let base = "---\ntype: decision\nstatus: accepted\n---\n# D\n\n## Decisión\n\nUse X.\n\n## Estado de advance\n\n- step 1: done\n- step 2: open\n\n### Detalles\n\nZ.\n\n## Consecuencias\n\nW.\n\n## Enmiendas\n\nA.\n";
        let cfg = "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\nrequired-sections = { decision = [\"Decisión\"] }\namendment-sections = { decision = [\"Enmiendas\"] }\nlive-sections = { decision = [\"Estado de advance\"] }\n";
        let c = corpus_with(cfg, &[("docs/d.md", base)]);
        let names = &Config::parse(cfg).unwrap().roots[0].live_sections[DocType::Decision as usize];
        let live = amendment_chunks(&c.docs[0].parsed.chunks, names);
        let headings: Vec<&str> = live
            .iter()
            .map(|&i| c.docs[0].parsed.chunks[i].heading.as_str())
            .collect();
        assert_eq!(headings, ["Estado de advance", "Detalles"]);
        let frozen = |text: &str| corpus_with(cfg, &[("docs/d.md", text)]).docs[0].frozen_hash;
        // Live text can change in place and grow.
        assert_eq!(
            frozen(base),
            frozen(&base.replace("step 2: open", "step 2: done (2026-11-13)"))
        );
        assert_eq!(frozen(base), frozen(&base.replace("Z.", "Z.\n\nMore.")));
        // The outcome and the other sections stay frozen.
        assert_ne!(frozen(base), frozen(&base.replace("Use X.", "Use X2.")));
        assert_ne!(frozen(base), frozen(&base.replace("W.", "W2.")));
        // A renamed live heading is frozen text again.
        assert_ne!(
            frozen(base),
            frozen(&base.replace("## Estado de advance", "## Estado"))
        );
    }

    #[test]
    fn requirement_keys() {
        let c = corpus(&[(
            "docs/s.md",
            "# S\n\n- **Bad_Key**: The system SHALL work.\n- **Goal**: just a label\n- **ok-key**: The system MUST run.\n- **ok-key**: The system MUST run twice.\n",
        )]);
        let d = &c.docs[0];
        let codes: Vec<Code> = d.issues.iter().map(|i| i.code).collect();
        assert_eq!(codes, vec![Code::KeyFormat, Code::KeyDuplicate]);
        assert_eq!(d.reqs.len(), 1);
    }

    #[test]
    fn the_fields_of_an_intent_class_areas_and_from() {
        let intent = |fm: &str| {
            let text = format!("---\nstatus: draft\n{fm}---\n# I\n\n## Intent\n\nText.\n");
            let c = corpus_with(
                "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\n",
                &[("docs/intent/x/intent.md", &text)],
            );
            let d = &c.docs[0];
            (d.class, d.areas.clone(), d.from.clone(), d.issues.clone())
        };
        // No field: `routine`, no area, no `from`, no problem.
        let (class, areas, from, issues) = intent("");
        assert_eq!((class, areas, from), (Class::Routine, vec![], None));
        assert!(issues.is_empty());
        for (value, want) in [
            ("routine", Class::Routine),
            ("higher-risk", Class::HigherRisk),
            ("\"higher-risk\"", Class::HigherRisk),
        ] {
            let (class, _, _, issues) = intent(&format!("class: {value}\n"));
            assert_eq!(class, want, "{value}");
            assert!(issues.is_empty(), "{value}");
        }
        // An empty value is like no value.
        let (class, _, _, issues) = intent("class:\n");
        assert_eq!(class, Class::Routine);
        assert!(issues.is_empty());
        // A value that is not a class gives SD302. The class is `routine`.
        for value in ["small-fix", "Routine", "high-risk", "[routine]"] {
            let (class, _, _, issues) = intent(&format!("class: {value}\n"));
            assert_eq!(class, Class::Routine, "{value}");
            assert_eq!(issues.len(), 1, "{value}");
            assert_eq!(issues[0].code, Code::FrontMatterField, "{value}");
            assert_eq!(issues[0].line, 3, "{value}");
            assert_eq!(issues[0].target, "class");
        }
        let (_, _, _, issues) = intent("class: small-fix\n");
        assert!(issues[0].message.contains("small fix has no intent"));
        let (_, areas, from, issues) = intent("areas: [valves, sensors]\nfrom: incidents/flood\n");
        assert_eq!(areas, ["valves", "sensors"]);
        assert_eq!(from, Some(("incidents/flood".to_string(), 4)));
        assert!(issues.is_empty());
        let (_, areas, _, _) = intent("areas: valves\n");
        assert_eq!(areas, ["valves"]);
        // `from` is one string. A list is a problem, as `owner` is.
        let (_, _, from, issues) = intent("from: [a, b]\n");
        assert_eq!(from, None);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].target, "from");
    }

    #[test]
    fn the_field_implements_of_an_intent_is_one_string() {
        let intent = |fm: &str| {
            let text = format!("---\nstatus: draft\n{fm}---\n# I\n\n## Intent\n\nText.\n");
            let c = corpus_with(
                "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\n",
                &[("docs/intent/x/intent.md", &text)],
            );
            let d = &c.docs[0];
            (d.implements.clone(), d.issues.clone())
        };
        // No field, and an empty value, are no field.
        for fm in ["", "implements:\n", "implements: \"\"\n"] {
            let (implements, issues) = intent(fm);
            assert_eq!(implements, None, "{fm:?}");
            assert!(issues.is_empty(), "{fm:?}");
        }
        // A document id, and a section of one, with the line of the field.
        let (implements, issues) = intent("class: routine\nimplements: adr/0001-store\n");
        assert_eq!(implements, Some(("adr/0001-store".to_string(), 4)));
        assert!(issues.is_empty());
        let (implements, _) = intent("implements: adr/0001-store#outcome\n");
        assert_eq!(implements, Some(("adr/0001-store#outcome".to_string(), 3)));
        // A value that is not a string gives SD302 and no value.
        for fm in ["implements: [a, b]\n", "implements:\n  - a\n"] {
            let (implements, issues) = intent(fm);
            assert_eq!(implements, None, "{fm:?}");
            assert_eq!(issues.len(), 1, "{fm:?}");
            assert_eq!(issues[0].code, Code::FrontMatterField, "{fm:?}");
            assert_eq!(issues[0].target, "implements", "{fm:?}");
        }
    }

    #[test]
    fn the_fields_of_a_change_mean_nothing_in_other_documents() {
        let doc = |path: &str, fm: &str| {
            let text = format!("---\nstatus: draft\n{fm}---\n# D\n\n## Files\n\n- `a`\n");
            let c = corpus_with(
                "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\n",
                &[(path, &text)],
            );
            let d = &c.docs[0];
            (d.class, d.areas.clone(), d.from.clone(), d.issues.len())
        };
        // A plan, and a document in a root of its own: no SD302, no value.
        for path in ["docs/intent/x/plan.md", "docs/procedures/x.md"] {
            let (class, areas, from, issues) = doc(
                path,
                "class: small-fix\nareas: [a]\nfrom: [a, b]\nimplements: [a, b]\n",
            );
            assert_eq!((class, areas, from), (Class::Routine, vec![], None));
            assert_eq!(issues, 0, "{path}");
        }
        // An intent at a wrong place has no valid type, so it gives no SD302
        // for `class`.
        let (_, _, _, issues) = doc("docs/intent/x.md", "type: intent\nclass: small-fix\n");
        assert_eq!(issues, 1);
    }
}
