//! `spec-dna context` and `spec-dna show` serve sections with ids and hashes
//! (ADR 0001, "Document types"; ADR 0005, "Layer graph").
//!
//! These rules always hold:
//!
//! - each served section has its id and hash, and a section that does not fit
//!   is listed with its id, hash and size;
//! - the sections that the conventions name come first;
//! - a `research` document is in a plan only if a target names it;
//! - each rule and top file of the first tier is named in the output, at each
//!   budget, also at `--budget 0` (see "The first tier" below);
//! - the rank is deterministic, and it uses no network, no model and no
//!   stored index.
//!
//! The assembly uses this order:
//!
//! - the sections that the project conventions name for the type of each
//!   entry (`[conventions]`), also from files outside the documents
//! - the summary tier (design 0.8.0, D56): the documents of the roll-up chain
//!   of the request (see below)
//! - the rules (type `rule`) whose `applies-to` matches a scope, or that have
//!   no `applies-to`, and the top files (`product`, `system`, `terms`) whose
//!   `applies-to` matches. A top file with no `applies-to` is not in this
//!   tier. The tier has the order of the layers
//! - the entry documents (or the requested sections)
//! - the sections that cite a given code path by its path or by an identifier
//!   (`cite.rs`), for the first 8 such documents, and then the requirement
//!   sections and the summary of the first 5
//! - the other normative documents whose `applies-to` matches an entry or a
//!   given path
//! - the sections that cite only a directory of a given path, for the first 5
//!   such documents
//! - the `depends-on` targets of the entries and of the first 5 normative
//!   citing documents (depth 1)
//! - accepted decisions linked to these documents, as summaries
//!
//! The summary tier holds the chain of the request: `product` and `system`
//! documents that have `rests-on`, and the summaries of the area of each
//! document of a source layer that the plan serves, with the summaries of its
//! ancestor areas. The source layers are the layer `requirements` or the layers
//! that `rolls-up` names (design 0.8.1, D84): a requirements, interface or rule
//! document counts if it is active and in the plan, a decision if it is
//! accepted, and a research document if a target names it. A document that is
//! only linked does not count. The order is top down:
//! `product`, `system`, then the summaries from the shallow folder to the deep
//! one, with the title section of each document first. The tier, in full text
//! and in stubs together, uses at most a half of the budget. It is filled in
//! its own order: the title section of each document first, from the deepest
//! summary up to `product`, then the other sections in the same order of the
//! documents. The first sections are in full, the next ones are stubs, and the
//! last ones are cut. The output keeps the order from the top down.
//!
//! The packing order and the share of the tier depend on the request:
//!
//! - With a document target or with `--query`, also with a code path, the
//!   tier comes after the sections of the entry and of the citing documents,
//!   and it never takes the room that they need in full (design 0.8.1, D83).
//!   Under a query, the order is the order of the rank
//! - With a code path, no document target and no `--query`, the tier comes
//!   after the best detail section and before all other sections, the first
//!   tier too (design 0.8.1, D101; ADR 0035). It never takes the room of the
//!   best detail section. The goal is that it takes room of the first tier
//!   only up to the room of the title sections. This is a goal, not a
//!   guarantee, because a section is in full or not. The first tier gets its
//!   room before the tier (see "The first tier" below), so no document of it
//!   is absent from the output
//!
//! The map pass caps all stub lines at a half of the budget and lists the
//! stubs of the tier before the stubs of the sections after it, so at a small
//! budget the tier can leave fewer stub lines of those sections. A document of
//! the tier is in no other tier, but a target or a convention can name it. A
//! stale document (SD641 or SD642) has the word `stale` after the tier. A tree
//! with no roll-up document has no tier, and the output is the output of 0.7.1.
//!
//! The tier `change` (ADR 0037) is for a request with a code path, no document
//! target and no `--query`. A started change (an `accepted` intent) names a path
//! if its plan lists the path in `Files` or in the label `Files:` of a task (the
//! match of SD913), or if a valid line of the delta of its spec has an id that
//! resolves to the document at the path. The tier has the spec, the plan and the
//! intent of each such change, by slug, each document in heading order. It packs
//! first, in a half of the budget at most: the stub lines in a half of that cap,
//! then the full text of the listed sections. The other sections pack in the
//! rest of the budget. The tier comes after all other sections in the output. Its
//! documents are in no other tier, and the count of the on-request documents
//! leaves them out. A research document of the folder stays held. `render` prints
//! the note `started change`, and `--json` has the key `changes`.
//!
//! The first tier (ADR 0045, amendment of 2026-12-16; ADR 0053): the rules and
//! top files of step 0. It has a share of the budget that the tier `change`
//! leaves: `1 / RULE_SHARE`. A document that a target names, and a document that
//! the tier `summary` took, are not in it. A section that a convention names
//! keeps its place.
//!
//! - If the full text of the tier fits in the share, it packs with the other
//!   sections, and the output is the output of before the share. If that leaves
//!   a document of the tier with no line, the tier packs again: first, in full.
//!   Its short entries have no read line, and no section matches.
//! - Else each document is a short entry (`ShortDoc`): its id line, its read
//!   line, its line of headings, its title section, and its sections that match
//!   the query. The tier packs first, after the tier `change` and before the
//!   sections of the conventions, in 5 steps (`pack_first_tier`). The id lines
//!   and the read lines are never cut, so `used` can pass the budget. A
//!   document in full in step 2 or in step 5 has no short entry. A document with
//!   a short entry has no other section in the output, except a section that
//!   the request selects: it packs after all other sections, in the room that
//!   is left (`picked`).
//!
//! A section matches when its score in the rank of the request is above 0. A
//! request with no `--query`, or with a query that has no term, has no match. A
//! section that a convention names is not a match. The short entries with
//! sections that match come first, best score first.
//!
//! The other sections pack in the budget that the tier `change` and the first
//! tier leave. `per_request` gives the characters of the tier for `stats
//! --order` and `adopt`, with no request. It counts the read lines.
//!
//! `context --query` with no target and no code path is a search (ADR 0046,
//! `search`). It prints 5 lists of documents (the inactive documents have one of
//! their own). The lines of its first list and their read lines are never cut.
//! When the full text of the first list is over the share of the budget of the
//! search (ADR 0053), each item of the first list has a read line, and a part
//! after the first list has one section of each document of the first list that
//! the list `documents` would hold. Else a search has no section text.
//!
//! The order of the layers is the order of the graph: by level from 0 up, and
//! the order of the configuration inside one level (`Graph::context_order`).
//! It orders the first tier, and the documents that cite, in one citation class.
//! It does not change the order of the tiers.
//!
//! A layer with `context = "on-request"` has its documents in the plan only
//! if a target names them. A `research` document is in the plan under the
//! same rule, in each layer: the plan has it only if a target names it. The
//! assembly counts the documents of these layers that the request reaches, and
//! `render` prints one line with the counts. It lists no file.
//!
//! For a requirements, interface or rule document, the assembly serves the
//! requirement sections first, then the title section, in full. It serves a
//! document without requirements in heading order. It lists the other sections
//! of these documents as stubs with id, hash and size. It lists the other
//! documents that the entries link to in the same way. Thus one `show` call
//! can read each of them. If a section does not fit the character budget, the
//! assembly lists it as a stub too.
//!
//! With `--group <name>`, the plan has no document of another area, and the
//! assembly counts these documents. A document has an area if it is a
//! `requirements` document under `<folder of the layer>/<area>/`, or an
//! `intent` with `areas`. A document with no area is in each group. A target
//! that names a document of another area serves it. `render` prints one line
//! with the count. The `--json` output has no count.
//!
//! A superseded, retired or rejected document that no target names is only
//! listed, with its status and successor. The exception: you set
//! `--include-inactive`.
//!
//! With `--query`, BM25 ranks the planned sections, and every section of the
//! linked documents, against the words of the query (`rank.rs`). The order is:
//!
//! - the sections that a target names
//! - the sections that match, best first
//! - the rest of the plan, in order
//!
//! The assembly serves a listed-only section (`more`, `linked`) in full only
//! if it matches.

use crate::change::{self, Change};
use crate::config::Config;
use crate::hash::hex;
use crate::json::{self, Obj};
use crate::layer::{ContextMode, Rule};
use crate::model::{Corpus, Doc, DocType, LinkRes, Res};
use crate::parse::{Chunk, RefKind};
use crate::rank::Section;
use crate::rollup::{self, Level, Rollup};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Convention,
    Summary,
    Rule,
    Entry,
    Cites,
    Concern,
    Dependency,
    Decision,
    Rest,
    Related,
    /// The intent, the spec and the plan of a started change that names a path
    /// of the request (ADR 0037).
    Change,
}

impl Tier {
    fn name(self) -> &'static str {
        match self {
            Tier::Convention => "convention",
            Tier::Summary => "summary",
            Tier::Rule => "rule",
            Tier::Entry => "entry",
            Tier::Cites => "cites",
            Tier::Concern => "applies",
            Tier::Dependency => "depends",
            Tier::Decision => "decision",
            Tier::Rest => "more",
            Tier::Related => "linked",
            Tier::Change => "change",
        }
    }
}

/// The rule that filled the tier `summary` for a request with a code path
/// (ADR 0035, amendment of 2026-11-29). `Evidence` holds the directory of the
/// tests, or the directories of several paths joined with a comma and a space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SummaryBy {
    AppliesTo,
    Evidence(String),
    Citation,
    Fallback,
    /// No roll-up document is active, so the tier has no section.
    None,
}

impl SummaryBy {
    /// The name in `--json`.
    pub fn name(&self) -> &'static str {
        match self {
            SummaryBy::AppliesTo => "applies-to",
            SummaryBy::Evidence(_) => "evidence",
            SummaryBy::Citation => "citation",
            SummaryBy::Fallback => "fallback",
            SummaryBy::None => "none",
        }
    }

    /// The note line of the text output.
    fn note(&self) -> String {
        match self {
            SummaryBy::Evidence(dir) => format!("<!-- summary: evidence, tests under {dir} -->\n"),
            other => format!("<!-- summary: {} -->\n", other.name()),
        }
    }
}

pub struct Unit {
    pub doc: u32,
    pub chunk: usize,
    pub tier: Tier,
    pub full: bool,
    /// True for a document of the tier `summary` that SD641 or SD642 reports.
    pub stale: bool,
}

/// A section of a convention file (`Corpus::outside`) in an assembly.
pub struct FileUnit {
    pub path: String,
    pub chunk: usize,
    pub full: bool,
}

pub struct Assembly {
    pub entries: Vec<String>,
    /// The code paths of the request.
    pub paths: Vec<String>,
    /// The sections of convention files outside the documents. They come
    /// before the units: first in the packing order, first in the output.
    pub files: Vec<FileUnit>,
    pub units: Vec<Unit>,
    pub omitted: usize,
    pub budget: u32,
    pub used: u32,
    /// The query terms that the ranking used.
    pub query: Option<Vec<String>>,
    /// The number of query terms that the limit removed.
    pub ignored_terms: usize,
    /// The documents that the request reaches and that the plan does not serve,
    /// because their layer has `context = "on-request"`. For each layer, the
    /// name and the number of documents, in the order of `context`.
    pub held: Vec<(String, usize)>,
    /// The name of the group of `--group`, and the number of documents that
    /// the request reaches and that the plan does not serve, because they
    /// are of another area.
    pub other_area: Option<(String, usize)>,
    /// The rule that filled the tier `summary`. `Some` only for a request with
    /// a code path, no document target and no `--query`, in a tree that has a
    /// roll-up document. Each other request has no such line and no such key.
    pub summary_by: Option<SummaryBy>,
    /// The slugs of the started changes that name a path of the request, sorted
    /// (ADR 0037). Empty for each request that has no such change, so it has
    /// no note line and no key.
    pub changes: Vec<String>,
    /// The documents of the first tier that have a short entry (ADR 0045,
    /// amendment of 2026-12-16), in the order of the layers. Empty if the tier is
    /// in full: then the text output has no entry and `--json` has no key.
    pub short: Vec<ShortEntry>,
    /// The elements of the system model that own the code paths of the request
    /// (ADR 0063). The caller sets it after the plan: it is no section and has no
    /// part in the budget. Empty for a tree with no fresh model.
    pub system: Vec<crate::system_context::Entry>,
}

/// The short entry of one document of the first tier, as the output has it.
pub struct ShortEntry {
    pub doc: u32,
    /// The tier of the header of its title section.
    pub tier: Tier,
    /// The headings of its line of headings, or none if the line is not in the
    /// output. They are not cut.
    pub headings: Vec<String>,
    /// The number of the headings of the top level that `headings` does not hold.
    pub more: usize,
    /// The title section, if the output has it.
    pub title: Option<usize>,
    /// True if the entry has the read line (ADR 0053). It has it when the first
    /// tier is over its share.
    pub read: bool,
    /// The sections of the document that match the query and that the share
    /// holds, best first (ADR 0053). They come after the title section.
    pub matched: Vec<usize>,
}

/// What the plan needs to know of the layer of each document. The index of a
/// vector is the index of the document in the corpus.
pub struct Places {
    /// The position of the layer in the order of `context`. A document with
    /// no layer comes last.
    rank: Vec<usize>,
    /// True if the layer has `context = "on-request"`.
    on_request: Vec<bool>,
    /// True if the document is a top file of its layer (`files`).
    top: Vec<bool>,
    /// The name of the layer, for the count line.
    layer: Vec<Option<String>>,
    /// The group of `--group`, and for each document, true if it has areas
    /// and none of them is in the group. All false without a group.
    group: Option<String>,
    other_area: Vec<bool>,
    /// The roll-up data of the tier `summary` (D56). Both vectors are empty
    /// if no document of the tree is a roll-up document.
    ///
    /// For a roll-up document: its level, and true if it is stale.
    roll: Vec<Option<(Level, bool)>>,
    /// For a document of a source layer of the roll-up (the layer
    /// `requirements`, or a layer that `rolls-up` names): the folders of its
    /// area, from the folder of the layer down. The root area has none.
    area: Vec<Option<Vec<String>>>,
}

impl Places {
    pub fn new(c: &Corpus, cfg: &Config) -> Places {
        let g = &cfg.layers;
        let order = g.context_order();
        let mut pos = vec![order.len(); order.len()];
        for (r, &i) in order.iter().enumerate() {
            pos[i] = r;
        }
        let mut p = Places {
            rank: Vec::new(),
            on_request: Vec::new(),
            top: Vec::new(),
            layer: Vec::new(),
            group: None,
            other_area: vec![false; c.docs.len()],
            roll: Vec::new(),
            area: Vec::new(),
        };
        for d in &c.docs {
            let rel = cfg
                .roots
                .get(d.root)
                .map_or(d.path.as_str(), |r| r.rel(&d.path));
            match g.placement(rel, d.ty) {
                Some((i, rule)) => {
                    p.rank.push(pos[i]);
                    p.on_request
                        .push(g.layers()[i].context == ContextMode::OnRequest);
                    p.top.push(rule == Rule::Files);
                    p.layer.push(Some(g.layers()[i].name.clone()));
                }
                None => {
                    p.rank.push(order.len());
                    p.on_request.push(false);
                    p.top.push(false);
                    p.layer.push(None);
                }
            }
        }
        p.add_rollup(c, cfg);
        p
    }

    /// Reads the roll-up of the tree: the level and the stale state of each
    /// roll-up document, and the area of each document of a source layer. A tree
    /// with no roll-up document keeps both vectors empty and pays nothing.
    fn add_rollup(&mut self, c: &Corpus, cfg: &Config) {
        if !c.docs.iter().any(rollup::is_rollup) {
            return;
        }
        let roll = Rollup::build(cfg, c);
        // The source layers of the roll-up (design 0.8.1, D84): the layers
        // that `rolls-up` names, or the layer `requirements`.
        let sources = cfg.layers.rollup_sources();
        for (i, d) in c.docs.iter().enumerate() {
            // A file of the type `summary` in a project with no layer for it
            // has no valid type, so it is no roll-up document: in `lite`, the
            // tier is off unless the project adds the layer.
            let info = if rollup::is_rollup(d) {
                roll.level(d).map(|l| (l, !roll.stale(i as u32).is_empty()))
            } else {
                None
            };
            let layer = crate::check::doc_layer(cfg, d).filter(|l| sources.contains(l));
            // With the key `rolls-up`, a decision reaches its area only when it
            // is accepted (design 0.8.1, D84, item 8), as it is an item of the
            // frontier only then. With no key, the rule of 0.8.0 holds.
            let proposed = cfg.layers.rollup_keyed()
                && d.ty == DocType::Decision
                && d.status_str() != "accepted";
            let area = match layer {
                Some(l) if info.is_none() && !proposed => {
                    let dir = cfg.layers.layers()[l].dir();
                    let rel = cfg
                        .roots
                        .get(d.root)
                        .filter(|r| {
                            r.path.is_empty() || d.path.starts_with(&format!("{}/", r.path))
                        })
                        .map_or(d.path.as_str(), |r| r.rel(&d.path));
                    // A document of the layer outside its folder is in the
                    // root area. The same rule as `rollup::source_area`.
                    let under = dir.and_then(|dir| rel.strip_prefix(dir)?.strip_prefix('/'));
                    let mut parts: Vec<String> =
                        under.unwrap_or("").split('/').map(str::to_string).collect();
                    parts.pop();
                    Some(if under.is_some() { parts } else { Vec::new() })
                }
                _ => None,
            };
            self.roll.push(info);
            self.area.push(area);
        }
    }

    /// Sets the group of `--group`: `areas` are the areas of the group. A
    /// document has an area if it is a `requirements` document under
    /// `<folder of the layer>/<area>/`, or an `intent` with `areas`. A
    /// document that has areas and none in the group is of another area. A
    /// document with no area (a rule, a decision, a top file) is in each group.
    pub fn with_group(mut self, c: &Corpus, cfg: &Config, name: &str, areas: &[String]) -> Places {
        let dir = cfg
            .layers
            .layer_of_type(DocType::Requirements)
            .and_then(|i| cfg.layers.layers()[i].dir())
            .unwrap_or("requirements");
        for (i, d) in c.docs.iter().enumerate() {
            let own: Vec<&str> = match d.ty {
                DocType::Requirements => {
                    d.id.strip_prefix(dir)
                        .and_then(|r| r.strip_prefix('/'))
                        .and_then(|r| r.split_once('/'))
                        .filter(|(a, t)| !a.is_empty() && !t.is_empty())
                        .map(|(a, _)| a)
                        .into_iter()
                        .collect()
                }
                DocType::Intent => d.areas.iter().map(String::as_str).collect(),
                _ => Vec::new(),
            };
            self.other_area[i] =
                !own.is_empty() && !own.iter().any(|a| areas.iter().any(|g| g == a));
        }
        self.group = Some(name.to_string());
        self
    }

    /// True if a document of the tree is a roll-up document: the tree has the
    /// tier `summary`.
    pub fn has_rollup(&self) -> bool {
        !self.roll.is_empty()
    }

    /// The position of the layer of a document in the order of `context`.
    pub fn rank(&self, d: u32) -> usize {
        self.rank[d as usize]
    }

    /// The ranks of all documents, for `cite::citing`.
    pub fn ranks(&self) -> &[usize] {
        &self.rank
    }
}

/// The rule of the first tier for one document: a rule that is not inactive,
/// with no `applies-to` or with an entry that is in scope (`named`), or a top
/// file (`top`) with an entry that is in scope. The `context` key of the layer
/// is not part of the rule.
fn in_first_tier(d: &Doc, top: bool, named: bool) -> bool {
    let rule = d.ty == DocType::Rule && (d.applies_to.is_empty() || named);
    (rule || (top && d.ty.is_normative() && named)) && !d.is_inactive()
}

/// The documents that `context` serves to each target, as its first tier does
/// (ADR 0045, "SD907"), in the order of their layers: each rule in any layer
/// that is not inactive, with no `applies-to` or with the entry `**`, and each
/// top file with the entry `**`. A document of a layer with `context =
/// "on-request"` is not one of them. `places` has no group (`--group`).
pub fn always_served(c: &Corpus, places: &Places) -> Vec<u32> {
    let mut docs: Vec<u32> = c
        .docs
        .iter()
        .enumerate()
        .filter(|&(i, d)| {
            let named = d.applies_to.iter().any(|p| p == "**");
            !places.on_request[i] && in_first_tier(d, places.top[i], named)
        })
        .map(|(i, _)| i as u32)
        .collect();
    docs.sort_by_key(|&d| places.rank(d));
    docs
}

/// A query for the ranking: its terms, and the working tree that spec-dna
/// reads the sections from.
pub struct Query<'a> {
    pub root: &'a Path,
    pub terms: Vec<String>,
    /// The number of terms of the query that the limit `rank::MAX_TERMS`
    /// removed. The output has a note if the number is above 0.
    pub ignored: usize,
    /// The documents that a piece of the query names exactly (`exact_matches`):
    /// the document, and the chunk of the requirement when the piece is a key.
    pub exact: Vec<(u32, Option<usize>)>,
}

/// The most pieces of a query that `exact_matches` reads. A query has 2 to 4
/// words, so a longer one only costs time.
pub const MAX_PIECES: usize = 100;

/// The most documents that exact pieces add to one list of a search, and the
/// most sections that they add to the part of the rules and top files that
/// match. A document that the words list already is not an addition.
const MAX_EXTRA: usize = 5;

/// The documents that the pieces of `raw`, the text of a query, name exactly.
/// A piece is the text between white space, with `"`, `'`, a backtick, `,`, `;`,
/// `:`, `.`, `(`, `)`, `[`, `]`, `<`, `>`, `?` and `!` cut at both ends. A piece is
/// exact when it is the id of a document, or the key of a requirement of a
/// document. The case of a letter counts. A moved document and a generated index
/// have no exact piece. The result is in the order of the pieces and then of the
/// documents. It has one item for an id, with no section, and one item for each
/// key, with the section of the requirement. It reads the first `MAX_PIECES`
/// pieces. It names each document that a piece gives: the lists of a search and
/// the plan of a request cut them, not this function.
pub fn exact_matches(c: &Corpus, raw: &str) -> Vec<(u32, Option<usize>)> {
    const EDGE: &[char] = &[
        '"', '\'', '`', ',', ';', ':', '.', '(', ')', '[', ']', '<', '>', '?', '!',
    ];
    let mut out: Vec<(u32, Option<usize>)> = Vec::new();
    for piece in raw.split_whitespace().take(MAX_PIECES) {
        let piece = piece.trim_matches(EDGE);
        if piece.is_empty() {
            continue;
        }
        for (i, d) in c.docs.iter().enumerate() {
            if d.moved_to.is_some() || d.generated.is_some() {
                continue;
            }
            // The id of a document and a key of the same document can be one
            // piece: each one is an item.
            let items = [
                (d.id == piece).then_some((i as u32, None)),
                d.req(piece)
                    .map(|r| (i as u32, Some(d.parsed.reqs[r].chunk as usize))),
            ];
            for item in items.into_iter().flatten() {
                if !out.contains(&item) {
                    out.push(item);
                }
            }
        }
    }
    out
}

pub fn resolve_target(c: &Corpus, t: &str) -> Option<(u32, Option<String>)> {
    if let Some(&i) = c.by_path.get(t.trim_start_matches("./")) {
        return Some((i, None));
    }
    match c.resolve(t) {
        Res::Found(d, frag, true) => Some((d, frag)),
        _ => None,
    }
}

/// The path of the repository that a positional target names, if the target
/// that `resolve_target` did not find, and that is no file, is a code path
/// (0.8.2, rule 3). An agent asks for the context of a file that it will add.
/// The path has the segments `.` and the empty segments taken out.
///
/// The target is a code path when it has a `/` or a file extension, it has no
/// `#` (a section of a document that does not exist is a mistake, not a path),
/// and no document id matches it. An absolute path, and a path with a `..`
/// segment, leave the repository: they are no code path, as in 0.8.1. A bare
/// word, such as `Makefile` or `notes`, is no code path. A name that starts with
/// a dot and has no other dot, such as `.gitignore`, has no extension. An
/// extension has a letter, so `v1.2` has none. A target with no extension whose
/// first folder is the first folder of a document id (the case of a letter does
/// not count), such as a misspelled `adr/0028-roll-up-and-summaires`, is a
/// mistyped id: it stays an error. A target with an extension is a path: a
/// document id has none.
pub fn new_code_path(c: &Corpus, t: &str) -> Option<String> {
    if t.starts_with('/') || t.contains('#') {
        return None;
    }
    let segments: Vec<&str> = t
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    if segments.is_empty() || segments.contains(&"..") {
        return None;
    }
    let path = segments.join("/");
    let has_extension = Path::new(&path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.chars().any(|ch| ch.is_ascii_alphabetic()));
    let mistyped_id = !has_extension && {
        let first = segments[0];
        c.docs.iter().any(|d| {
            d.id.split('/')
                .next()
                .is_some_and(|f| f.eq_ignore_ascii_case(first))
        })
    };
    let is_path = (segments.len() > 1 || has_extension)
        && !mistyped_id
        && c.resolve(t) == Res::Missing
        && c.resolve(&path) == Res::Missing;
    is_path.then_some(path)
}

/// A pointer of `conventions`, resolved: a section of a document, or a
/// section of a convention file outside the documents (`Corpus::outside`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pointer {
    Doc(u32, Option<String>),
    File(String, Option<String>),
}

/// Resolves a pointer of `conventions`: a document id or a path, with an
/// optional `#<anchor>`. The anchor must name a section of the document. A
/// path that names no document can name a convention file.
pub fn resolve_pointer(c: &Corpus, p: &str) -> Option<Pointer> {
    if let Some((d, frag)) = resolve_doc_pointer(c, p) {
        return Some(Pointer::Doc(d, frag));
    }
    resolve_file(c, p).map(|(f, frag)| Pointer::File(f, frag))
}

/// Resolves `<path>[#<anchor>]` to a convention file of the corpus. The
/// anchor must name a section of the file.
pub fn resolve_file(c: &Corpus, p: &str) -> Option<(String, Option<String>)> {
    let (path, frag) = match p.split_once('#') {
        Some((path, frag)) => (path, Some(frag.to_string())),
        None => (p, None),
    };
    let path = path.trim_start_matches("./");
    let parsed = c.outside.get(path)?;
    match &frag {
        Some(f) if !parsed.chunks.iter().any(|ch| &ch.anchor == f) => None,
        _ => Some((path.to_string(), frag)),
    }
}

fn resolve_doc_pointer(c: &Corpus, p: &str) -> Option<(u32, Option<String>)> {
    let (d, frag) = match p.split_once('#') {
        Some((path, frag)) if c.by_path.contains_key(path.trim_start_matches("./")) => (
            c.by_path[path.trim_start_matches("./")],
            Some(frag.to_string()),
        ),
        _ => resolve_target(c, p)?,
    };
    match &frag {
        Some(f)
            if !c.docs[d as usize]
                .parsed
                .chunks
                .iter()
                .any(|ch| &ch.anchor == f) =>
        {
            None
        }
        _ => Some((d, frag)),
    }
}

/// The sections that state the project conventions for documents of a type:
/// each pointer of `conventions` for the type, resolved. `context` omits a
/// pointer that names nothing (`check` reports it as SD106).
pub fn conventions(
    c: &Corpus,
    conventions: &[Vec<String>; DocType::COUNT],
    ty: DocType,
) -> Vec<Pointer> {
    conventions[ty as usize]
        .iter()
        .filter_map(|p| resolve_pointer(c, p))
        .collect()
}

/// The chunks of a section and of the sections below it, or all chunks of the
/// document without an anchor.
fn section_chunks(d: &Doc, frag: Option<&str>) -> Vec<usize> {
    chunk_range(&d.parsed.chunks, frag)
}

fn chunk_range(chunks: &[Chunk], frag: Option<&str>) -> Vec<usize> {
    match frag.and_then(|f| chunks.iter().position(|ch| ch.anchor == f)) {
        Some(s) => std::iter::once(s)
            .chain((s + 1..chunks.len()).take_while(|&j| chunks[j].level > chunks[s].level))
            .collect(),
        None => (0..chunks.len()).collect(),
    }
}

pub fn section_id(d: &Doc, chunk: usize) -> String {
    let a = &d.parsed.chunks[chunk].anchor;
    if a.is_empty() {
        d.id.clone()
    } else {
        format!("{}#{a}", d.id)
    }
}

/// The tier in a header or a list: its name, and the word `stale` after the
/// name of a stale document of the tier `summary`.
fn tier_label(tier: Tier, stale: bool) -> String {
    if stale {
        format!("{} stale", tier.name())
    } else {
        tier.name().to_string()
    }
}

fn header(d: &Doc, chunk: usize, tier: &str) -> String {
    let ch = &d.parsed.chunks[chunk];
    let status = d
        .status
        .as_deref()
        .map(|s| format!("/{s}"))
        .unwrap_or_default();
    format!(
        "<!-- {} h:{} {}{status} {tier} -->\n",
        section_id(d, chunk),
        hex(&ch.hash),
        d.ty.name()
    )
}

fn stub_line(c: &Corpus, d: &Doc, chunk: usize, tier: Tier, stale: bool) -> String {
    let ch = &d.parsed.chunks[chunk];
    let title = if ch.heading.is_empty() {
        d.parsed.title.as_str()
    } else {
        ch.heading.as_str()
    };
    format!(
        "- `{}` h:{} {} chars ({}): {title}{}{}\n",
        section_id(d, chunk),
        hex(&ch.hash),
        ch.chars,
        tier.name(),
        inactive_note(c, d),
        if stale { " [stale]" } else { "" }
    )
}

/// For an inactive document: its status and its successors, for a stub line.
fn inactive_note(c: &Corpus, d: &Doc) -> String {
    if !d.is_inactive() {
        return String::new();
    }
    let next: Vec<String> = successors(c, d)
        .iter()
        .map(|&s| format!("`{}`", c.docs[s as usize].id))
        .collect();
    if next.is_empty() {
        format!(" [{}]", d.status_str())
    } else {
        format!(" [{}; successor: {}]", d.status_str(), next.join(", "))
    }
}

/// Returns the documents whose `supersedes` names `d`.
fn successors(c: &Corpus, d: &Doc) -> Vec<u32> {
    let me = c.by_path.get(&d.path).copied();
    c.docs
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            s.supersedes
                .iter()
                .any(|(t, _)| matches!(c.resolve(t), Res::Found(i, _, _) if Some(i) == me))
        })
        .map(|(i, _)| i as u32)
        .collect()
}

/// The number of citing documents whose citing sections `context` plans, and
/// the number of those whose summary it also plans. `context` only lists the
/// other citing sections. Thus a common identifier or a mention of a large
/// directory cannot fill the budget.
const CITING_DOCS: usize = 8;
const CITING_SUMMARIES: usize = 5;

/// The tier `summary`, in full text and in stubs together, uses at most
/// `budget / SUMMARY_SHARE` characters (D83): a half, 4,000 of the 8,000 of
/// the default. A summary at its soft budget of 3,000 characters fits. The
/// half is a cap. The tier also leaves room for other sections: see
/// `summary_after_best_detail` for a code path with no document target and no
/// query, and `summary_after_entry` for each other request.
const SUMMARY_SHARE: u32 = 2;

/// The tier `change`, in full text and in stubs together, uses at most
/// `budget / CHANGE_SHARE` characters (ADR 0037): a half.
const CHANGE_SHARE: u32 = 2;

/// The share of the rules and top files of the first tier is `1 / RULE_SHARE`
/// of the budget that the tier `change` leaves (ADR 0045, amendment of
/// 2026-12-16). It is the only place that holds the value. Inside the share,
/// the first tier is in full. Above it, each document is a short entry.
const RULE_SHARE: u32 = 2;

/// The most characters of the title of a document in the line of a short
/// entry. A longer title is cut to this length, with `...` after it.
const ENTRY_TITLE_CHARS: usize = 80;

/// The most headings in the line of headings of a short entry, and the most
/// characters of one heading in it.
const ENTRY_HEADINGS: usize = 12;
const ENTRY_HEADING_CHARS: usize = 40;

/// The comment line above the short entries.
const SHORT_NOTE: &str =
    "<!-- rules and top files in short; read the rest with `spec-dna show <id>` -->\n";

/// The read line of a short entry of a first tier over its share (ADR 0053): it
/// follows the id line, and it says that the entry is not the text. It is a
/// part of the line of the document, so it is never cut. With its end of line,
/// it has 46 characters and the characters of the id, for an id that needs no
/// quotes.
///
/// An id with a character other than `A-Za-z0-9._/#:@+-` is in single quotes, so
/// that a POSIX shell gives it to `show` as one argument. A `'` in the id is
/// `'\''`. The code span has 1 backtick more than the longest run of backticks
/// in the id, so that the id cannot end the span.
fn read_line(id: &str) -> String {
    let safe = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._/#:@+-".contains(c));
    let arg = if safe {
        id.to_string()
    } else {
        format!("'{}'", id.replace('\'', "'\\''"))
    };
    let mut run = 0;
    let mut longest = 0;
    for c in id.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let fence = "`".repeat(longest + 1);
    format!("  not the text: read it with {fence}spec-dna show {arg}{fence}\n")
}

/// The comment line of the part of a search that holds the sections of the rules
/// and top files that match the query (ADR 0053).
const MATCH_NOTE: &str = "rules and top files that match the query";

/// `text` cut to `max` characters, with `...` after it if it was longer.
fn cut_to(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((i, _)) => format!("{}...", &text[..i]),
        None => text.to_string(),
    }
}

/// The short entry of one document of the first tier: what the output can say
/// of it when its full text does not fit in the share. The data comes from the
/// corpus alone, so `context`, `stats --order` and `adopt` read the same one.
struct ShortDoc {
    doc: u32,
    /// The tier of its sections: `rule` for a rule, else `applies`.
    tier: Tier,
    /// The line of the document, with its end of line.
    line: String,
    /// All the headings of the top level below the title.
    headings: Vec<String>,
    /// The title section, if it has text below the title.
    title: Option<usize>,
}

/// Reads the text of the document with this index, or `None` if it cannot.
/// `context` and `stats --order` read the working tree. `adopt` reads the text
/// of its plan.
pub type ReadDoc<'a> = &'a dyn Fn(u32) -> Option<String>;

impl ShortDoc {
    /// The short entry of a document, with no title section yet: the lines of
    /// the entry are all that most requests need (see `find_title`).
    fn new(c: &Corpus, d: u32) -> ShortDoc {
        let doc = &c.docs[d as usize];
        ShortDoc {
            doc: d,
            tier: first_tier_of(c, d),
            line: format!(
                "- `{}` {}, {} chars: {}\n",
                doc.id,
                doc.ty.name(),
                doc.parsed.body_chars,
                cut_to(title_of(doc), ENTRY_TITLE_CHARS)
            ),
            headings: top_headings(&doc.parsed.chunks),
            title: None,
        }
    }

    /// Finds the title section of the document. It needs the text of the
    /// document, so a request that has no short entry does not call it.
    fn find_title(&mut self, c: &Corpus, read: ReadDoc) {
        let d = self.doc;
        self.title = title_with_text(&c.docs[d as usize].parsed.chunks, || read(d));
    }

    /// The headings that the line of headings holds, and the number of the
    /// other headings of the top level.
    fn shown(&self) -> (&[String], usize) {
        let n = self.headings.len().min(ENTRY_HEADINGS);
        (&self.headings[..n], self.headings.len() - n)
    }

    /// The line of headings, with its end of line. It is empty if the document
    /// has no heading of the top level below its title.
    fn headings_line(&self) -> String {
        let (shown, more) = self.shown();
        if shown.is_empty() {
            return String::new();
        }
        let mut parts: Vec<String> = shown
            .iter()
            .map(|h| cut_to(h, ENTRY_HEADING_CHARS))
            .collect();
        if more > 0 {
            parts.push(format!("and {more} more"));
        }
        format!("  sections: {}\n", parts.join("; "))
    }

    /// The characters of the title section with its header line.
    fn title_cost(&self, c: &Corpus) -> Option<u32> {
        let doc = &c.docs[self.doc as usize];
        self.title.map(|j| {
            doc.parsed.chunks[j].chars + header(doc, j, self.tier.name()).chars().count() as u32
        })
    }

    /// The sizes of the parts, for a full text of `full` characters.
    fn sizes(&self, c: &Corpus, full: u32) -> EntrySizes {
        let headings = self.headings_line();
        EntrySizes {
            line: self.line.chars().count() as u32,
            read: read_line(&c.docs[self.doc as usize].id).chars().count() as u32,
            headings: (!headings.is_empty()).then(|| headings.chars().count() as u32),
            title: self.title_cost(c),
            full,
            chunkless: c.docs[self.doc as usize].parsed.chunks.is_empty(),
            hits: Vec::new(),
        }
    }
}

/// The headings of the top level of a document below its title: of the
/// sections other than the title section, those with the smallest level
/// number. The text before the first heading has no heading. The order is the
/// order of the document.
fn top_headings(chunks: &[Chunk]) -> Vec<String> {
    let title = chunks.iter().position(|ch| ch.level == 1);
    let others = || {
        chunks
            .iter()
            .enumerate()
            .filter(|(j, ch)| Some(*j) != title && !ch.heading.is_empty())
    };
    let Some(top) = others().map(|(_, ch)| ch.level).min() else {
        return Vec::new();
    };
    others()
        .filter(|(_, ch)| ch.level == top)
        .map(|(_, ch)| ch.heading.clone())
        .collect()
}

/// The title section of a document: its first section of level 1, if it has
/// text below its title. A title with no text below it, or with blank lines
/// only, has none. A section that is only its bare heading is found with the
/// hash of the section, so the text is read only for the other sections. `text`
/// gives the text of the document. If it gives none, the section counts as
/// text.
fn title_with_text(chunks: &[Chunk], text: impl FnOnce() -> Option<String>) -> Option<usize> {
    let j = chunks.iter().position(|ch| ch.level == 1)?;
    let ch = &chunks[j];
    let bare =
        crate::hash::hash_normalized(&format!("{} {}", "#".repeat(ch.level as usize), ch.heading));
    if ch.hash == bare {
        return None;
    }
    let Some(text) = text() else {
        return Some(j);
    };
    let section = range_text(&text, ch);
    let lines: Vec<&str> = section.lines().collect();
    // The title is its heading line. A title with `=` underneath is all the
    // lines up to and including the underline.
    let heading_lines = if lines
        .first()
        .is_some_and(|l| l.trim_start().starts_with('#'))
    {
        1
    } else {
        lines
            .iter()
            .position(|l| !l.trim().is_empty() && l.trim().chars().all(|x| x == '='))
            .map_or(1, |u| u + 1)
    };
    lines[heading_lines.min(lines.len())..]
        .iter()
        .any(|l| is_text_line(l))
        .then_some(j)
}

/// True if a line below a title is text for a reader. A blank line, a line
/// that is only an HTML comment and a rule line (`---`, `***`, `___`) show no
/// text. A comment over more than one line counts as text.
fn is_text_line(line: &str) -> bool {
    let l = line.trim();
    let rule = l.len() >= 3
        && ['-', '*', '_']
            .iter()
            .any(|&m| l.chars().all(|x| x == m || x == ' '));
    let comment = l.starts_with("<!--") && l.ends_with("-->") && l.matches("<!--").count() == 1;
    !(l.is_empty() || rule || comment)
}

/// A section of a document of the first tier that matches the query: its score
/// in the rank of the request is above 0 (ADR 0053).
#[derive(Clone, Debug, PartialEq)]
struct Hit {
    /// The index of the section in the document.
    chunk: usize,
    /// Its score in the rank.
    score: f64,
    /// Its header line and its text, in characters.
    cost: u32,
    /// True for the title section that the short entry would have.
    is_title: bool,
}

/// The sizes of the parts of the short entry of one document, and its full
/// text, in characters.
#[derive(Clone, Debug, PartialEq)]
struct EntrySizes {
    line: u32,
    /// The read line. It is in the entry only when the tier is over its share.
    read: u32,
    headings: Option<u32>,
    title: Option<u32>,
    /// The full text: the characters of its sections as `context` plans them.
    /// A section that can be in full counts its header line and its text. A
    /// section that the plan only lists counts its stub line.
    full: u32,
    /// True for a document with no section. It has no full text to serve, so
    /// its line is its only way into the output.
    chunkless: bool,
    /// The sections that match the query, in the order of the document. A
    /// request with no query has none.
    hits: Vec<Hit>,
}

/// What the first tier gives for one document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    /// The sections of the document, as the plan has them.
    Full,
    /// A short entry, with the parts that the share holds.
    Short { headings: bool, title: bool },
}

/// The result of `pack_first_tier`.
struct FirstTier {
    /// The form of each document, in the order of the input.
    forms: Vec<Form>,
    /// True if the full text of the whole tier fits in the share: the tier then
    /// packs with the other sections, as it did before the share.
    fits: bool,
    /// The characters that the tier uses: its full text, or the characters of
    /// the 5 steps. For a tier that fits, the lines of the documents with no
    /// section come after the full text.
    used: u32,
    /// For each document, the sections of step 2 that its short entry has, as
    /// indexes in `EntrySizes::hits`, best first.
    matched: Vec<Vec<usize>>,
    /// The documents that have a short entry, in the order of the output: first
    /// those with sections of step 2, in the order of step 2, then the others in
    /// the order of the input.
    order: Vec<usize>,
}

/// Packs the first tier in `share` characters (ADR 0045, amendment of
/// 2026-12-16; ADR 0053), as a pure function of the sizes. The tier is in full
/// if its full text fits. Else it has 5 steps. Each of the steps 2 to 5 skips a
/// part that does not fit, and a later part can fit:
///
/// 1. the id line and the read line of each document. They are never cut, so
///    `used` can pass `share`;
/// 2. the documents that match, the best score first, and then in the order of
///    the input. A document whose full text fits in the room of the share is in
///    full, in place of its short entry. Else each of its sections that match
///    is in its short entry, by score and then in the order of the document;
/// 3. the line of headings of each document, in the order of the input;
/// 4. the title section of each document, except a title section that step 2
///    took;
/// 5. the full text of each document that is still a short entry, in place of
///    its short entry. It costs its full text less all the parts of its entry.
///
/// A document with no section is a short entry also when the tier fits. The
/// rule that each document is in the output needs it. Then it has no read line.
fn pack_first_tier(docs: &[EntrySizes], share: u32) -> FirstTier {
    let full: u64 = docs.iter().map(|d| u64::from(d.full)).sum();
    let lines = |only_chunkless: bool| -> u64 {
        docs.iter()
            .filter(|d| d.chunkless || !only_chunkless)
            .map(|d| u64::from(d.line))
            .sum()
    };
    let cap = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
    let none = || vec![Vec::new(); docs.len()];
    if full <= u64::from(share) {
        let forms: Vec<Form> = docs
            .iter()
            .map(|d| {
                if d.chunkless {
                    Form::Short {
                        headings: false,
                        title: false,
                    }
                } else {
                    Form::Full
                }
            })
            .collect();
        let order = (0..docs.len())
            .filter(|&i| forms[i] != Form::Full)
            .collect();
        return FirstTier {
            forms,
            fits: true,
            used: cap(full + lines(true)),
            matched: none(),
            order,
        };
    }
    let share = u64::from(share);
    let n = docs.len();
    let parts = |d: &EntrySizes| u64::from(d.line) + u64::from(d.read);
    let mut used: u64 = docs.iter().map(parts).sum();
    let mut whole = vec![false; n];
    let mut matched: Vec<Vec<usize>> = none();
    // Step 2. The documents that match, the best section first. A tie keeps the
    // order of the input.
    let best = |d: &EntrySizes| d.hits.iter().map(|h| h.score).fold(0.0, f64::max);
    let mut with_hits: Vec<usize> = (0..n).filter(|&i| !docs[i].hits.is_empty()).collect();
    with_hits.sort_by(|&a, &b| best(&docs[b]).total_cmp(&best(&docs[a])).then(a.cmp(&b)));
    for &i in &with_hits {
        let d = &docs[i];
        if !d.chunkless && used - parts(d) + u64::from(d.full) <= share {
            used = used - parts(d) + u64::from(d.full);
            whole[i] = true;
            continue;
        }
        let mut by_score: Vec<usize> = (0..d.hits.len()).collect();
        by_score.sort_by(|&a, &b| {
            d.hits[b]
                .score
                .total_cmp(&d.hits[a].score)
                .then(d.hits[a].chunk.cmp(&d.hits[b].chunk))
        });
        for h in by_score {
            let cost = u64::from(d.hits[h].cost);
            if used + cost <= share {
                used += cost;
                matched[i].push(h);
            }
        }
    }
    // Step 3.
    let mut headings = vec![false; n];
    for (i, d) in docs.iter().enumerate() {
        if let Some(k) = d.headings.map(u64::from)
            && !whole[i]
            && used + k <= share
        {
            used += k;
            headings[i] = true;
        }
    }
    // Step 4.
    let mut titles = vec![false; n];
    for (i, d) in docs.iter().enumerate() {
        let taken = matched[i].iter().any(|&h| d.hits[h].is_title);
        if let Some(k) = d.title.map(u64::from)
            && !whole[i]
            && !taken
            && used + k <= share
        {
            used += k;
            titles[i] = true;
        }
    }
    // Step 5.
    let mut forms = Vec::new();
    for (i, d) in docs.iter().enumerate() {
        if whole[i] {
            forms.push(Form::Full);
            continue;
        }
        let entry = parts(d)
            + d.headings.filter(|_| headings[i]).map_or(0, u64::from)
            + d.title.filter(|_| titles[i]).map_or(0, u64::from)
            + matched[i]
                .iter()
                .map(|&h| u64::from(d.hits[h].cost))
                .sum::<u64>();
        if !d.chunkless && used - entry + u64::from(d.full) <= share {
            used = used - entry + u64::from(d.full);
            matched[i].clear();
            forms.push(Form::Full);
        } else {
            forms.push(Form::Short {
                headings: headings[i],
                title: titles[i],
            });
        }
    }
    let shorts = |i: &usize| forms[*i] != Form::Full;
    let mut order: Vec<usize> = with_hits
        .iter()
        .copied()
        .filter(|&i| !matched[i].is_empty() && shorts(&i))
        .collect();
    let mut placed = vec![false; n];
    for &i in &order {
        placed[i] = true;
    }
    order.extend((0..n).filter(|&i| shorts(&i) && !placed[i]));
    FirstTier {
        forms,
        fits: false,
        used: cap(used),
        matched,
        order,
    }
}

/// The characters that one request carries for the first tier of the
/// documents that `context` serves to each target, and the form of them (ADR
/// 0045, amendment of 2026-12-16). `stats --order` and `adopt` print it.
pub struct PerRequest {
    /// The full text if it fits in the share, else the characters of the 5
    /// steps of the short entries, with their read lines.
    pub characters: u32,
    /// The full text of the first tier.
    pub full: u32,
    /// The share of the budget, in characters.
    pub share: u32,
    /// True if 1 or more documents have a short entry.
    pub short: bool,
}

/// The tier of the sections of a document of the first tier: `rule` for a rule,
/// else `applies`.
fn first_tier_of(c: &Corpus, d: u32) -> Tier {
    if c.docs[d as usize].ty == DocType::Rule {
        Tier::Rule
    } else {
        Tier::Concern
    }
}

/// The full text of one document of the first tier, in characters, for a request
/// with no query: the sections of the document as step 0 of `assemble` plans
/// them.
fn first_tier_full(c: &Corpus, d: u32, tier: Tier) -> u32 {
    let mut plan: Vec<(u32, usize, Tier)> = Vec::new();
    let mut rest: Vec<(u32, usize)> = Vec::new();
    let mut seen: HashSet<(u32, usize)> = HashSet::new();
    let mut add = |plan: &mut Vec<(u32, usize, Tier)>, d: u32, ch: usize, t: Tier| {
        if seen.insert((d, ch)) {
            plan.push((d, ch, t));
        }
    };
    normative_units(c, d, tier, &mut plan, &mut rest, &mut add);
    for (d, j) in rest {
        add(&mut plan, d, j, Tier::Rest);
    }
    plan.iter()
        .map(|&(d, j, tier)| {
            let (full, stub) = unit_costs(c, d, j, tier, false);
            unit_need(full, stub, !matches!(tier, Tier::Rest | Tier::Related))
        })
        .sum()
}

/// The first tier of a request with no query and no tier `change`, at the
/// budget `budget` (`context.budget`), for the documents that `always_served`
/// gives. It runs no request: it plans the sections of each document as step 0
/// of `assemble` does. A tier over its share has a read line in each short
/// entry (ADR 0053), and the characters count it.
pub fn per_request(c: &Corpus, places: &Places, budget: u32, read: ReadDoc) -> PerRequest {
    let docs = always_served(c, places);
    let mut shorts: Vec<ShortDoc> = docs.iter().map(|&d| ShortDoc::new(c, d)).collect();
    let fulls: Vec<u32> = shorts
        .iter()
        .map(|short| first_tier_full(c, short.doc, short.tier))
        .collect();
    let share = budget / RULE_SHARE;
    let full = fulls.iter().fold(0u32, |a, &b| a.saturating_add(b));
    // The text of the documents is only for the title sections of the short
    // entries.
    if full > share {
        for short in &mut shorts {
            short.find_title(c, read);
        }
    }
    let sizes: Vec<EntrySizes> = shorts
        .iter()
        .zip(&fulls)
        .map(|(short, &full)| short.sizes(c, full))
        .collect();
    let packed = pack_first_tier(&sizes, share);
    PerRequest {
        characters: packed.used,
        full,
        share,
        short: packed.forms.iter().any(|f| matches!(f, Form::Short { .. })),
    }
}

/// The characters of a section of the first tier in the full text of its
/// document: its full cost if it can be in full, else its stub line.
fn unit_need(full: u32, stub: u32, eligible: bool) -> u32 {
    if eligible { full.max(stub) } else { stub }
}

/// The full cost and the stub cost of a section of the plan, in characters.
fn unit_costs(c: &Corpus, d: u32, ch: usize, tier: Tier, stale: bool) -> (u32, u32) {
    let doc = &c.docs[d as usize];
    let full = doc.parsed.chunks[ch].chars
        + header(doc, ch, &tier_label(tier, stale)).chars().count() as u32;
    (
        full,
        stub_line(c, doc, ch, tier, stale).chars().count() as u32,
    )
}

/// Packs the tier `change` (ADR 0037) before the other sections. The sections
/// are the spec, the plan and the intent of each change in `named`, in this
/// order, in heading order, and the changes by slug. The cap is a half of the
/// budget. The stub lines come first, while they use at most a half of the cap.
/// Then the listed sections come in full, in the same order, while the cap has
/// room. In each step, the first section that does not fit stops the step.
///
/// It returns the units, the characters that they use, and the number of
/// sections with no line.
fn pack_change_tier(c: &Corpus, named: &[Change], budget: u32) -> (Vec<Unit>, u32, usize) {
    let cap = budget / CHANGE_SHARE;
    let sections: Vec<(u32, usize)> = named
        .iter()
        .flat_map(|ch| [&ch.spec, &ch.plan, &ch.intent])
        .flatten()
        .flat_map(|a| (0..c.docs[a.doc as usize].parsed.chunks.len()).map(move |j| (a.doc, j)))
        .collect();
    let costs: Vec<(u32, u32)> = sections
        .iter()
        .map(|&(d, j)| {
            let doc = &c.docs[d as usize];
            let full = doc.parsed.chunks[j].chars
                + header(doc, j, Tier::Change.name()).chars().count() as u32;
            let stub = stub_line(c, doc, j, Tier::Change, false).chars().count() as u32;
            (full, stub)
        })
        .collect();
    let mut used = 0u32;
    let mut listed = 0;
    for &(_, stub) in &costs {
        if used + stub > cap / 2 {
            break;
        }
        used += stub;
        listed += 1;
    }
    let mut fulls = 0;
    for &(full, stub) in &costs[..listed] {
        let extra = full.saturating_sub(stub);
        if used + extra > cap {
            break;
        }
        used += extra;
        fulls += 1;
    }
    let units = sections[..listed]
        .iter()
        .enumerate()
        .map(|(k, &(doc, chunk))| Unit {
            doc,
            chunk,
            tier: Tier::Change,
            full: k < fulls,
            stale: false,
        })
        .collect();
    (units, used, sections.len() - listed)
}

/// Plans and packs the sections for the targets and the code paths. `cited`
/// contains the sections that cite the paths, best first (`cite::citing`).
#[allow(clippy::too_many_arguments)]
pub fn assemble(
    c: &Corpus,
    targets: &[(u32, Option<String>)],
    paths: &[String],
    cited: &[(u32, u8, Vec<usize>)],
    budget: u32,
    query: Option<&Query>,
    include_inactive: bool,
    conventions: &[Vec<String>; DocType::COUNT],
    places: &Places,
    read: ReadDoc,
) -> Assembly {
    let run = |second: Option<Second>| {
        assemble_with(
            c,
            targets,
            paths,
            cited,
            budget,
            query,
            include_inactive,
            conventions,
            places,
            read,
            second,
        )
    };
    let (first, probe) = run(None);
    // A section that the request selects in a short entry of the first tier
    // (`picked`) can stay a stub line, because it packs after all other text
    // of the first tier. It is the text that the request needs, so it comes
    // before the rest of the first tier: a second run takes the missing
    // characters out of the share of the first tier, and it gives the other
    // sections the room that they had. The second run is the result only if it
    // adds full sections and changes nothing else that the first run packed.
    if probe.gap == 0 {
        return first;
    }
    let attempt = |reserve: u32| -> Option<(Assembly, usize)> {
        let (second, again) = run(Some(Second {
            reserve,
            room: probe.room,
        }));
        let gained = probe
            .needy
            .iter()
            .filter(|x| again.fulls.contains(x))
            .count();
        let ok = gained > 0
            && probe.fulls.iter().all(|x| again.fulls.contains(x))
            && probe
                .kept
                .iter()
                .all(|x| again.kept.contains(x) || again.fulls.contains(x))
            && probe
                .stubs
                .iter()
                .all(|x| again.stubs.contains(x) || again.kept.contains(x))
            && again
                .dropped
                .iter()
                .zip(&probe.dropped)
                .all(|(a, b)| !a || *b)
            && again.main == probe.main
            && (second.used <= budget || second.used <= first.used);
        ok.then_some((second, gained))
    };
    // The most that the first tier can give is its whole share. Then the
    // least reserve that gives as many sections in full: the first tier keeps
    // the rest of its text.
    let top = budget / RULE_SHARE;
    let Some((mut best, most)) = attempt(top) else {
        return first;
    };
    let (mut low, mut high) = (0u32, top);
    while low + 1 < high {
        let mid = low + (high - low) / 2;
        match attempt(mid) {
            Some((second, n)) if n >= most => {
                best = second;
                high = mid;
            }
            _ => low = mid,
        }
    }
    best
}

/// What the second run of `assemble` needs to know about the first run.
struct Probe {
    /// The characters that the sections of `picked` need to be in full, with
    /// the room that their stub lines have.
    gap: u32,
    /// The room that the packing of the other sections had.
    room: u32,
    /// The sections of `picked` that are in full, as (document, section).
    fulls: Vec<(u32, usize)>,
    /// The sections of `picked` that could be in full and are not.
    needy: Vec<(u32, usize)>,
    /// The sections of `picked` that have a stub line.
    stubs: Vec<(u32, usize)>,
    /// The sections of `picked` that the first tier serves in full in a way
    /// other than a stub line that grew: in the text of a whole document, as
    /// the title section, or as a section that matches the query.
    kept: Vec<(u32, usize)>,
    /// The documents of the first tier whose entry has no line at all.
    dropped: Vec<bool>,
    /// The packing of the other sections of the plan: which are listed and which
    /// are in full, and the same for the convention files.
    main: (Vec<bool>, Vec<bool>, Vec<bool>, Vec<bool>),
}

/// The second run of `assemble`: `reserve` characters taken out of the share of
/// the first tier, and the room of the packing of the other sections.
struct Second {
    reserve: u32,
    room: u32,
}

/// The assembly of `assemble`. In a second run, the share of the first tier is
/// smaller, and the other sections pack in the room of the first run.
#[allow(clippy::too_many_arguments)]
fn assemble_with(
    c: &Corpus,
    targets: &[(u32, Option<String>)],
    paths: &[String],
    cited: &[(u32, u8, Vec<usize>)],
    budget: u32,
    query: Option<&Query>,
    include_inactive: bool,
    conventions: &[Vec<String>; DocType::COUNT],
    places: &Places,
    read: ReadDoc,
    second: Option<Second>,
) -> (Assembly, Probe) {
    let mut plan: Vec<(u32, usize, Tier)> = Vec::new();
    let mut seen: HashSet<(u32, usize)> = HashSet::new();
    // The started changes that name a path (ADR 0037): only a request with a
    // code path, no document target and no `--query` has them.
    let named = if targets.is_empty() && !paths.is_empty() && query.is_none() {
        named_changes(c, places, paths)
    } else {
        Vec::new()
    };
    let entry_docs: Vec<u32> = {
        let mut v: Vec<u32> = targets.iter().map(|t| t.0).collect();
        v.dedup();
        v
    };
    // Sections that a target names explicitly, and the conventions. Under a
    // query, they come first.
    let mut pinned: HashSet<(u32, usize)> = HashSet::new();
    // The project conventions for the type of each target document come
    // first, of any document type.
    let mut types: Vec<DocType> = Vec::new();
    for &d in &entry_docs {
        let ty = c.docs[d as usize].ty;
        if !types.contains(&ty) {
            types.push(ty);
        }
    }
    // The sections of convention files outside the documents: packed before
    // the plan.
    let mut file_plan: Vec<(String, usize)> = Vec::new();
    for ty in types {
        for p in self::conventions(c, conventions, ty) {
            match p {
                Pointer::Doc(d, frag) => {
                    for j in section_chunks(&c.docs[d as usize], frag.as_deref()) {
                        if seen.insert((d, j)) {
                            plan.push((d, j, Tier::Convention));
                            pinned.insert((d, j));
                        }
                    }
                }
                Pointer::File(f, frag) => {
                    for j in chunk_range(&c.outside[&f].chunks, frag.as_deref()) {
                        if !file_plan.iter().any(|(g, k)| *g == f && *k == j) {
                            file_plan.push((f.clone(), j));
                        }
                    }
                }
            }
        }
    }
    // A research document, and a document of a layer with `context =
    // "on-request"`, are cold material: the plan has them only if a target
    // names them. The assembly counts the others that the request reaches.
    // With `--group`, a document of another area is cold too, and the
    // assembly counts it.
    let held: RefCell<BTreeSet<u32>> = RefCell::new(BTreeSet::new());
    let other: RefCell<BTreeSet<u32>> = RefCell::new(BTreeSet::new());
    // The documents of the tier `change` (ADR 0037) are in no other tier, and
    // the count of the held documents does not have them.
    let tier_docs: HashSet<u32> = named
        .iter()
        .flat_map(|ch| [&ch.intent, &ch.spec, &ch.plan])
        .flatten()
        .map(|a| a.doc)
        .collect();
    let hold = |d: u32| -> bool {
        if tier_docs.contains(&d) {
            return true;
        }
        if entry_docs.contains(&d) {
            return false;
        }
        if c.docs[d as usize].ty == DocType::Research || places.on_request[d as usize] {
            held.borrow_mut().insert(d);
            return true;
        }
        if places.other_area[d as usize] {
            other.borrow_mut().insert(d);
            return true;
        }
        false
    };
    let mut add = |plan: &mut Vec<(u32, usize, Tier)>, d: u32, ch: usize, t: Tier| {
        if !hold(d) && seen.insert((d, ch)) {
            plan.push((d, ch, t));
        }
    };
    // The scopes of the request: the entry documents and the code paths.
    let scopes: Vec<&str> = entry_docs
        .iter()
        .flat_map(|&d| {
            [
                c.docs[d as usize].id.as_str(),
                c.docs[d as usize].path.as_str(),
            ]
        })
        .chain(paths.iter().map(String::as_str))
        .collect();
    let mut rest: Vec<(u32, usize)> = Vec::new();

    // 0. The first tier: rules whose `applies-to` matches a scope, and top
    // files (`product`, `system`, `terms`) whose `applies-to` matches. A rule
    // without `applies-to` applies to the whole project. A top file without
    // `applies-to` does not: the top files stay out of the context of each
    // task. The order of the layers orders the tier.
    let matches_scope = |d: &Doc| {
        d.applies_to
            .iter()
            .any(|p| scopes.iter().any(|s| crate::glob::matches_scope(p, s)))
    };
    let mut first: Vec<u32> = c
        .docs
        .iter()
        .enumerate()
        .filter(|(i, d)| {
            in_first_tier(d, places.top[*i], matches_scope(d))
                && !entry_docs.contains(&(*i as u32))
                && !hold(*i as u32)
        })
        .map(|(i, _)| i as u32)
        .collect();
    first.sort_by_key(|&d| places.rank(d));
    for &d in &first {
        let tier = if c.docs[d as usize].ty == DocType::Rule {
            Tier::Rule
        } else {
            Tier::Concern
        };
        normative_units(c, d, tier, &mut plan, &mut rest, &mut add);
    }
    // The packing order for a code path needs the sections of step 0 (D101).
    let first_tier: HashSet<(u32, usize)> = plan
        .iter()
        .filter(|p| p.2 != Tier::Convention)
        .map(|p| (p.0, p.1))
        .collect();

    // 1. Entries.
    for (d, frag) in targets {
        let doc = &c.docs[*d as usize];
        let chunks = &doc.parsed.chunks;
        match frag {
            Some(f) => {
                let start = chunks
                    .iter()
                    .position(|ch| &ch.anchor == f)
                    .or_else(|| doc.req(f).map(|r| doc.parsed.reqs[r].chunk as usize));
                if let Some(s) = start {
                    add(&mut plan, *d, s, Tier::Entry);
                    pinned.insert((*d, s));
                    let lvl = chunks[s].level;
                    for (j, ch) in chunks.iter().enumerate().skip(s + 1) {
                        if ch.level <= lvl {
                            break;
                        }
                        add(&mut plan, *d, j, Tier::Entry);
                        pinned.insert((*d, j));
                    }
                }
                rest.extend((0..chunks.len()).map(|j| (*d, j)));
            }
            None => normative_units(c, *d, Tier::Entry, &mut plan, &mut rest, &mut add),
        }
    }

    // 2. Sections that cite a code path by its path or by an identifier, then
    // the summary of the best citing documents. The summary has the
    // requirement sections, or the outcome of a decision, and the title. A
    // intent or an incident is only listed (ADR 0001, "Document types").
    let mut scope_docs = entry_docs.clone();
    // The sections that the request selects in the steps below: a section that
    // cites a path, or that a `depends-on` entry names, with the tier of its
    // step. If its document is a short entry, the section packs after all other
    // sections, in the room that is left (below).
    let mut picked: Vec<(u32, usize, Tier)> = Vec::new();
    let listed_only = |d: u32| c.docs[d as usize].ty.is_informative();
    let strong: Vec<&(u32, u8, Vec<usize>)> = cited
        .iter()
        .filter(|x| x.1 < crate::cite::BY_DIR && !entry_docs.contains(&x.0) && !hold(x.0))
        .collect();
    let mut served = 0;
    for (d, _, chunks) in &strong {
        let plan_it = !listed_only(*d) && served < CITING_DOCS;
        served += usize::from(plan_it);
        for &j in chunks {
            if plan_it {
                add(&mut plan, *d, j, Tier::Cites);
                picked.push((*d, j, Tier::Cites));
            } else {
                rest.push((*d, j));
            }
        }
    }
    let mut summaries = 0;
    for (d, _, _) in &strong {
        let doc = &c.docs[*d as usize];
        if listed_only(*d) {
            continue;
        }
        for (j, ch) in doc.parsed.chunks.iter().enumerate() {
            let summary = ch.level <= 1
                || doc.has_req_in(j)
                || doc.outcome.contains(&j)
                || doc.amendments.contains(&j);
            if summary && summaries < CITING_SUMMARIES {
                add(&mut plan, *d, j, Tier::Cites);
                picked.push((*d, j, Tier::Cites));
            } else {
                rest.push((*d, j));
            }
        }
        summaries += 1;
        if doc.ty.is_normative() && !doc.is_inactive() && scope_docs.len() < entry_docs.len() + 5 {
            scope_docs.push(*d);
        }
    }

    // 3. Documents whose `applies-to` matches an entry or a path.
    let mut concerns: Vec<u32> = c
        .docs
        .iter()
        .enumerate()
        .filter(|(i, d)| {
            d.ty.is_normative()
                && !d.is_inactive()
                && !entry_docs.contains(&(*i as u32))
                && !first.contains(&(*i as u32))
                && matches_scope(d)
                && !hold(*i as u32)
        })
        .map(|(i, _)| i as u32)
        .collect();
    concerns.sort_by(|a, b| c.docs[*a as usize].id.cmp(&c.docs[*b as usize].id));
    for d in concerns {
        normative_units(c, d, Tier::Concern, &mut plan, &mut rest, &mut add);
    }

    // Sections that cite only a directory of a given path: a weak citation,
    // so it comes after `applies-to`, without a summary.
    let mut served = 0;
    for (d, class, chunks) in cited {
        if *class != crate::cite::BY_DIR || entry_docs.contains(d) || hold(*d) {
            continue;
        }
        let plan_it = !listed_only(*d) && served < CITING_SUMMARIES;
        served += usize::from(plan_it);
        for &j in chunks {
            if plan_it {
                add(&mut plan, *d, j, Tier::Cites);
                picked.push((*d, j, Tier::Cites));
            } else {
                rest.push((*d, j));
            }
        }
    }

    // 4. Dependencies, depth 1. A superseded, retired or rejected target is
    // only listed, with its status and successor (ADR 0001, "Lifecycle").
    for &e in &scope_docs {
        for (t, _) in &c.docs[e as usize].depends_on {
            if let Res::Found(d, frag, true) = c.resolve(t) {
                if !include_inactive && c.docs[d as usize].is_inactive() {
                    if !c.docs[d as usize].parsed.chunks.is_empty() {
                        add(&mut plan, d, 0, Tier::Dependency);
                    }
                    continue;
                }
                match frag.and_then(|f| {
                    let doc = &c.docs[d as usize];
                    doc.parsed
                        .chunks
                        .iter()
                        .position(|ch| ch.anchor == f)
                        .or_else(|| doc.req(&f).map(|r| doc.parsed.reqs[r].chunk as usize))
                }) {
                    Some(ch) => {
                        add(&mut plan, d, ch, Tier::Dependency);
                        picked.push((d, ch, Tier::Dependency));
                        rest.extend((0..c.docs[d as usize].parsed.chunks.len()).map(|j| (d, j)));
                    }
                    None => normative_units(c, d, Tier::Dependency, &mut plan, &mut rest, &mut add),
                }
            }
        }
    }

    // 5. Accepted decisions linked with an entry or a citing document, in
    // either direction.
    let mut decisions: Vec<u32> = Vec::new();
    for &e in &scope_docs {
        for d in linked_docs(c, e) {
            if is_accepted_decision(&c.docs[d as usize]) {
                decisions.push(d);
            }
        }
    }
    for (i, d) in c.docs.iter().enumerate() {
        if is_accepted_decision(d)
            && linked_docs(c, i as u32)
                .iter()
                .any(|t| scope_docs.contains(t))
        {
            decisions.push(i as u32);
        }
    }
    decisions.sort_by(|a, b| c.docs[*a as usize].id.cmp(&c.docs[*b as usize].id));
    decisions.dedup();
    for d in decisions {
        let chunks = &c.docs[d as usize].parsed.chunks;
        for (j, ch) in chunks.iter().enumerate() {
            // The summary of a decision: its title, its outcome and its
            // amendments, in document order.
            let doc = &c.docs[d as usize];
            let summary = ch.level <= 1 || doc.outcome.contains(&j) || doc.amendments.contains(&j);
            if summary {
                add(&mut plan, d, j, Tier::Decision);
            } else {
                rest.push((d, j));
            }
        }
    }

    // 6. The rest of the documents above.
    for (d, j) in rest {
        add(&mut plan, d, j, Tier::Rest);
    }

    // 6b. The tier `summary` (D56): the chain of the request. It takes its
    // documents out of the other tiers, and goes after the conventions.
    //
    // A request with a code path, no document target and no `--query` fills it
    // by the first of 4 rules that gives a result (`path_chain`). Each other
    // request keeps the chain of the documents of the plan.
    let for_path = targets.is_empty() && !paths.is_empty() && query.is_none();
    let (chain, by) = if for_path && places.has_rollup() {
        let found = path_chain(c, places, paths, &plan, &hold);
        (found.docs, Some((found.by, found.lines)))
    } else {
        (summary_chain(c, places, &entry_docs, &plan, &hold), None)
    };
    let (summary_by, lines) = match by {
        Some((by, lines)) => (Some(by), lines),
        None => (None, Vec::new()),
    };
    let fallback = summary_by == Some(SummaryBy::Fallback);
    let stale_docs: HashSet<u32> = chain
        .iter()
        .copied()
        .filter(|&d| matches!(places.roll[d as usize], Some((_, true))))
        .collect();
    if !chain.is_empty() {
        // The fallback keeps each section that another tier plans, also a title
        // section: a section that cites the path stays in its own tier, and the
        // tier `summary` adds no second unit for it.
        if fallback {
            // A title section that the plan only lists (the tier `more` or
            // `linked`) moves to the tier `summary`: the head would be a stub.
            plan.retain(|p| {
                !(matches!(p.2, Tier::Rest | Tier::Related)
                    && chain.contains(&p.0)
                    && title_first(&c.docs[p.0 as usize]).first() == Some(&p.1))
            });
        } else {
            plan.retain(|p| p.2 == Tier::Convention || !chain.contains(&p.0));
        }
        let at = plan.iter().take_while(|p| p.2 == Tier::Convention).count();
        let mut units: Vec<(u32, usize, Tier)> = Vec::new();
        for &d in &chain {
            // The fallback has the title section of each document only.
            let take = if fallback { 1 } else { usize::MAX };
            for j in title_first(&c.docs[d as usize]).into_iter().take(take) {
                if !plan.iter().any(|p| p.0 == d && p.1 == j) {
                    units.push((d, j, Tier::Summary));
                }
            }
        }
        plan.splice(at..at, units);
    }

    // 7. Other documents that the entries link to, as stubs.
    let mut related = 0;
    for &e in &entry_docs {
        for d in linked_docs(c, e) {
            if related >= 20 {
                break;
            }
            let n = c.docs[d as usize].parsed.chunks.len();
            // A document that the plan only counts takes no place of the 20.
            if n > 0 && !hold(d) && !plan.iter().any(|p| p.0 == d) {
                // Under a query, every section is a candidate. Without a query,
                // only the title is a candidate.
                let take = if query.is_some() { n } else { 1 };
                for j in 0..take {
                    add(&mut plan, d, j, Tier::Related);
                }
                related += 1;
            }
        }
    }

    // The tier `change` packs first, in a half of the budget at most. The other
    // sections pack in the rest of the budget (ADR 0037).
    let total_budget = budget;
    let (tier_units, tier_used, tier_omitted) = pack_change_tier(c, &named, budget);
    let budget = budget - tier_used;

    // The packing order: the order of the plan, or the ranking under a query.
    let terms = query.map(|q| q.terms.clone()).filter(|t| !t.is_empty());
    let (order, mut eligible, scores) = match (query, &terms) {
        (Some(q), Some(terms)) => rank_plan(c, q.root, terms, &plan, &pinned),
        _ => (
            (0..plan.len()).collect(),
            plan.iter()
                .map(|p| !matches!(p.2, Tier::Rest | Tier::Related))
                .collect::<Vec<bool>>(),
            // A request with no query has no score, so no section matches.
            vec![0.0; plan.len()],
        ),
    };
    // An inactive document that no target names is only listed.
    if !include_inactive {
        for (i, &(d, _, _)) in plan.iter().enumerate() {
            if c.docs[d as usize].is_inactive() && !entry_docs.contains(&d) {
                eligible[i] = false;
            }
        }
    }

    // Packing has 2 passes:
    //
    // - First the map. List every planned section as a stub, in priority
    //   order, within half of the budget.
    // - Then the full text, in the same order, with the rest of the budget. A
    //   section in full replaces its stub.
    //
    // Thus one `show` call can read each listed section, for documents of any
    // length.
    let is_stale = |d: u32, tier: Tier| tier == Tier::Summary && stale_docs.contains(&d);
    let mut costs: Vec<(u32, u32)> = plan
        .iter()
        .map(|&(d, ch, tier)| unit_costs(c, d, ch, tier, is_stale(d, tier)))
        .collect();
    // The line of an area summary in the fallback is a stub line only. Its full
    // cost is its stub cost, so the tier counts one line, and it is never in
    // full.
    for (i, p) in plan.iter().enumerate() {
        if p.2 == Tier::Summary && lines.contains(&p.0) {
            costs[i].0 = costs[i].1;
            eligible[i] = false;
        }
    }
    // The convention files come first in both passes.
    let file_costs: Vec<(u32, u32)> = file_plan
        .iter()
        .map(|(f, j)| {
            let ch = &c.outside[f].chunks[*j];
            let full =
                ch.chars + file_header(f, ch, Tier::Convention.name()).chars().count() as u32;
            (full, file_stub_line(f, ch).chars().count() as u32)
        })
        .collect();

    // The first tier: the rules and top files of step 0. A document that the
    // tier `summary` took is not in it: that tier has its sections, and the
    // plan has none of its own. In the fallback, the tier `summary` takes a
    // top file and leaves its sections in the plan, so such a document stays
    // in the first tier. A section that a convention names keeps its place,
    // and a target names its own documents, so neither is in the tier (ADR
    // 0045, amendment of 2026-12-16).
    let chain_set: HashSet<u32> = chain.iter().copied().collect();
    // The sections of the plan of each document, for the documents of the tier.
    let mut plan_of: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, p) in plan.iter().enumerate() {
        plan_of.entry(p.0).or_default().push(i);
    }
    let tier_docs: Vec<u32> = first
        .iter()
        .copied()
        .filter(|d| {
            !chain_set.contains(d)
                || plan_of.get(d).is_some_and(|v| {
                    v.iter()
                        .any(|&i| !matches!(plan[i].2, Tier::Convention | Tier::Summary))
                })
        })
        .collect();
    let slot: HashMap<u32, usize> = tier_docs.iter().enumerate().map(|(k, &d)| (d, k)).collect();
    // The place in `tier_docs` of the document of each section of the first
    // tier, and the sections of each document.
    let doc_of: Vec<Option<usize>> = plan
        .iter()
        .map(|&(d, _, tier)| {
            if matches!(tier, Tier::Convention | Tier::Summary) {
                None
            } else {
                slot.get(&d).copied()
            }
        })
        .collect();
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); tier_docs.len()];
    for (i, k) in doc_of.iter().enumerate() {
        if let Some(k) = k {
            members[*k].push(i);
        }
    }
    let needs: Vec<u32> = members
        .iter()
        .map(|m| {
            m.iter()
                .map(|&i| unit_need(costs[i].0, costs[i].1, eligible[i]))
                .fold(0u32, u32::saturating_add)
        })
        .collect();
    let mut shorts: Vec<ShortDoc> = tier_docs.iter().map(|&d| ShortDoc::new(c, d)).collect();
    let share = (budget / RULE_SHARE).saturating_sub(second.as_ref().map_or(0, |s| s.reserve));
    // The text of the documents is only for the title sections of short
    // entries: a tier that fits reads none.
    let over = needs.iter().fold(0u32, |a, &b| a.saturating_add(b)) > share;
    if over {
        for (short, &d) in shorts.iter_mut().zip(&tier_docs) {
            short.find_title(c, read);
            // A title section that a convention names keeps its place there.
            let named_by_convention = short.title.is_some_and(|j| {
                plan_of[&d]
                    .iter()
                    .any(|&i| plan[i].1 == j && plan[i].2 == Tier::Convention)
            });
            if named_by_convention {
                short.title = None;
            }
        }
    }
    let mut sizes: Vec<EntrySizes> = shorts
        .iter()
        .zip(&needs)
        .map(|(s, &need)| s.sizes(c, need))
        .collect();
    // The sections of each document that match the query (ADR 0053): a section
    // of the plan with a score above 0 in the rank of the request. A section that
    // a convention names is in no list of `members`, so it is no match. A request
    // with no query has no score above 0. A tier that fits has no short entry
    // that a match could change.
    if over {
        for (k, size) in sizes.iter_mut().enumerate() {
            let tier = shorts[k].tier;
            let mut hits: Vec<Hit> = members[k]
                .iter()
                .filter(|&&i| scores[i] > 0.0)
                .map(|&i| Hit {
                    chunk: plan[i].1,
                    score: scores[i],
                    cost: unit_costs(c, plan[i].0, plan[i].1, tier, false).0,
                    is_title: shorts[k].title == Some(plan[i].1),
                })
                .collect();
            hits.sort_by_key(|h| h.chunk);
            size.hits = hits;
        }
    }
    let packed = pack_first_tier(&sizes, share);
    // The read line is in each short entry of a tier over its share.
    let read_cost = |k: usize| if packed.fits { 0 } else { sizes[k].read };

    // The packing of the other sections, with the sections in `skip` out of it,
    // in `room` characters. The tier `summary` is in the plan before the rules
    // and the entry, and it has its place in the output there. Its place in the
    // packing order and its share depend on the request. A request with a code
    // path and no document target has no entry. With no `--query`, it uses D101.
    // Each other request keeps D83, also a query with no term (ADR 0035,
    // amendment of 2026-11-28).
    let pack = |skip: &[bool], room: u32| -> Packing {
        let order: Vec<usize> = order.iter().copied().filter(|&i| !skip[i]).collect();
        let sizes = Sizes {
            costs: &costs,
            eligible: &eligible,
            file_costs: &file_costs,
            budget: room,
        };
        let (order, share) = if for_path && plan.iter().any(|p| p.2 == Tier::Summary) {
            summary_after_best_detail(c, places, &plan, order, &first_tier, &sizes, fallback)
        } else {
            summary_after_entry(c, places, &plan, order, &sizes)
        };
        // The tier `summary` as a whole, in full and in stubs, has `share`
        // characters. It is filled in its fill order (`summary_fill_key`): the
        // first sections are in full, the next ones are stubs, and the last ones
        // are cut. `(fulls, listed)` is the number of sections of each kind. The
        // output keeps the order of the plan.
        let tier: Vec<usize> = order
            .iter()
            .copied()
            .filter(|&i| plan[i].2 == Tier::Summary)
            .collect();
        let (tier_full, tier_listed) =
            tier_share(&tier.iter().map(|&i| costs[i]).collect::<Vec<_>>(), share);
        let tier_pos = |i: usize| tier.iter().position(|&t| t == i);
        let mut tier_stop = false;
        let mut used = 0u32;
        let mut file_listed = vec![false; file_plan.len()];
        let mut listed = vec![false; plan.len()];
        for (i, &(_, stub)) in file_costs.iter().enumerate() {
            if used + stub <= room / 2 {
                used += stub;
                file_listed[i] = true;
            }
        }
        for &i in &order {
            let stub = costs[i].1;
            if let Some(t) = tier_pos(i) {
                // A section of the tier that is not listed stops the tier.
                if tier_stop || t >= tier_listed || used + stub > room / 2 {
                    tier_stop = true;
                    continue;
                }
            }
            if used + stub <= room / 2 {
                used += stub;
                listed[i] = true;
            }
        }
        let mut file_full = vec![false; file_plan.len()];
        for (i, &(f, stub)) in file_costs.iter().enumerate() {
            let extra = if file_listed[i] {
                f.saturating_sub(stub)
            } else {
                f
            };
            if used + extra <= room {
                used += extra;
                file_full[i] = true;
            }
        }
        let mut full = vec![false; plan.len()];
        tier_stop = false;
        for &i in &order {
            if !eligible[i] {
                continue;
            }
            let (f, stub) = costs[i];
            let extra = if listed[i] { f.saturating_sub(stub) } else { f };
            if let Some(t) = tier_pos(i) {
                // A section of the tier that is not in full stops the fulls.
                if tier_stop || t >= tier_full || used + extra > room {
                    tier_stop = true;
                    continue;
                }
            }
            if used + extra <= room {
                used += extra;
                full[i] = true;
            }
        }
        Packing {
            listed,
            full,
            file_listed,
            file_full,
            used,
        }
    };

    // The form of the first tier. A tier that fits packs with the other
    // sections, as before the share. If that leaves a document with no line,
    // the tier packs again, first, in full. A tier over its share is short
    // entries, with the documents that the share holds in full: it packs first
    // too. The rest of the sections pack in the budget that it leaves.
    let mut skip = vec![false; plan.len()];
    let mut forms = packed.forms.clone();
    let mut by_tier = !packed.fits;
    // The room of the packing of the other sections. A second run packs them in
    // the room of the first run, so they come out as the first run packed them.
    let fixed_room = second.as_ref().map(|s| s.room);
    let mut room = fixed_room.unwrap_or(budget);
    let mut packing = pack(&skip, room);
    // A document has a line if one of its sections is listed or in full, or its
    // sections are packed with the first tier.
    let has_line = |k: usize, packing: &Packing, skip: &[bool]| {
        plan_of.get(&tier_docs[k]).is_some_and(|v| {
            v.iter()
                .any(|&i| packing.listed[i] || packing.full[i] || (skip[i] && doc_of[i].is_some()))
        })
    };
    if packed.fits {
        by_tier = (0..tier_docs.len()).any(|k| {
            forms[k] == Form::Full && !members[k].is_empty() && !has_line(k, &packing, &skip)
        });
    }
    // The characters of the first tier that the other sections do not pay.
    let mut first_used = 0u32;
    for (k, form) in forms.iter().enumerate() {
        match *form {
            Form::Full if by_tier => {
                first_used = first_used.saturating_add(needs[k]);
                for &i in &members[k] {
                    skip[i] = true;
                }
            }
            Form::Full => {}
            Form::Short { headings, title } => {
                let s = &sizes[k];
                first_used = first_used
                    .saturating_add(s.line)
                    .saturating_add(read_cost(k))
                    .saturating_add(if headings { s.headings.unwrap_or(0) } else { 0 })
                    .saturating_add(if title { s.title.unwrap_or(0) } else { 0 });
                for &h in &packed.matched[k] {
                    first_used = first_used.saturating_add(s.hits[h].cost);
                }
                for &i in &members[k] {
                    skip[i] = true;
                }
            }
        }
    }
    debug_assert!(packed.fits || first_used == packed.used);
    if first_used > 0 {
        room = fixed_room.unwrap_or(budget.saturating_sub(first_used));
        packing = pack(&skip, room);
    }
    // A document that a convention names as a whole has sections of the tier
    // `convention` only, so it has no section in the first tier. If the
    // conventions leave it no line, it gets its line of the document. This
    // takes room, so the packing can leave another such document with no line:
    // it repeats until each one has a line.
    let mut dropped = vec![false; tier_docs.len()];
    loop {
        let lacking: Vec<usize> = (0..tier_docs.len())
            .filter(|&k| forms[k] == Form::Full && !has_line(k, &packing, &skip))
            .collect();
        if lacking.is_empty() {
            break;
        }
        for k in lacking {
            forms[k] = Form::Short {
                headings: false,
                title: false,
            };
            first_used = first_used
                .saturating_add(sizes[k].line)
                .saturating_add(read_cost(k));
        }
        room = fixed_room.unwrap_or(budget.saturating_sub(first_used));
        packing = pack(&skip, room);
    }
    // A document has its line of the document or a section in the output, not
    // both. The packing with less room can take a section of a document that
    // has its line, and a section that a convention names stays in the output
    // when its document has a short entry. If the line is only the id line,
    // it goes, and its characters go back. The packing stays valid, as it uses
    // less room than before.
    for k in 0..tier_docs.len() {
        let only_id = forms[k]
            == Form::Short {
                headings: false,
                title: false,
            }
            && packed.matched[k].is_empty();
        let section_in_output = plan_of.get(&tier_docs[k]).is_some_and(|v| {
            v.iter()
                .any(|&i| (packing.listed[i] || packing.full[i]) && !skip[i])
        });
        // The read line goes with the id line.
        if only_id && section_in_output {
            dropped[k] = true;
            first_used = first_used.saturating_sub(sizes[k].line + read_cost(k));
        }
    }
    let Packing {
        listed,
        full,
        file_listed,
        file_full,
        used,
    } = packing;
    // The sections that the request selects in a short entry. The packing above
    // leaves them out, as a section of its document, and it did the same in
    // 0.10.0. They pack last, so the other sections keep their room: first a
    // stub line of each one, then the full text in the same order, in the room
    // that is left. A section that the entry serves already, as its title
    // section or as a section that matches the query, is not in the list.
    let mut cand: Vec<(usize, u32, usize, Tier)> = Vec::new();
    let mut picked_seen: HashSet<(u32, usize)> = HashSet::new();
    let mut kept: Vec<(u32, usize)> = Vec::new();
    // The text of a first-tier document that the request asks for, whether the
    // plan limits select it or not: each section that cites a path of the
    // request, each section that a `depends-on` entry names, and each match of
    // the query. The second run must not take its full text away.
    for (k, &d) in tier_docs.iter().enumerate() {
        let mut asked: BTreeSet<usize> = sizes[k].hits.iter().map(|h| h.chunk).collect();
        for x in cited.iter().filter(|x| x.0 == d) {
            asked.extend(x.2.iter().copied());
        }
        asked.extend(picked.iter().filter(|p| p.0 == d).map(|p| p.1));
        for j in asked {
            let held_full = match forms[k] {
                Form::Full => true,
                Form::Short { title, .. } => {
                    (title && shorts[k].title == Some(j))
                        || packed.matched[k]
                            .iter()
                            .any(|&h| sizes[k].hits[h].chunk == j)
                }
            };
            if held_full {
                kept.push((d, j));
            }
        }
    }
    for &(d, j, tier) in &picked {
        if !picked_seen.insert((d, j)) {
            continue;
        }
        let Some(i) = plan.iter().position(|p| p.0 == d && p.1 == j) else {
            continue;
        };
        let first_item = matches!(plan[i].2, Tier::Rule | Tier::Concern);
        let Some(&k) = slot.get(&d) else {
            continue;
        };
        let Form::Short { title, .. } = forms[k] else {
            kept.push((d, j));
            continue;
        };
        let served = (title && shorts[k].title == Some(j))
            || packed.matched[k]
                .iter()
                .any(|&h| sizes[k].hits[h].chunk == j);
        if served {
            kept.push((d, j));
        }
        if (first_item || plan[i].2 == tier) && skip[i] && !served {
            cand.push((i, d, j, tier));
        }
    }
    let mut left = budget.saturating_sub(used).saturating_sub(first_used);
    let left_before = left;
    let cand_costs: Vec<(u32, u32)> = cand
        .iter()
        .map(|&(_, d, j, tier)| unit_costs(c, d, j, tier, is_stale(d, tier)))
        .collect();
    let mut cand_listed = vec![false; cand.len()];
    let mut cand_full = vec![false; cand.len()];
    for (n, &(_, stub)) in cand_costs.iter().enumerate() {
        if stub <= left {
            left -= stub;
            cand_listed[n] = true;
        }
    }
    for (n, &(f, stub)) in cand_costs.iter().enumerate() {
        let extra = f.saturating_sub(stub);
        if cand_listed[n] && eligible[cand[n].0] && extra <= left {
            left -= extra;
            cand_full[n] = true;
        }
    }
    let cand_used = left_before - left;
    let gap = cand_costs
        .iter()
        .enumerate()
        .filter(|&(n, _)| !cand_full[n] && eligible[cand[n].0])
        .map(|(n, &(f, stub))| {
            if cand_listed[n] {
                f.saturating_sub(stub)
            } else {
                f
            }
        })
        .fold(0u32, u32::saturating_add);
    let probe = Probe {
        gap,
        room,
        fulls: cand
            .iter()
            .zip(&cand_full)
            .filter(|&(_, &f)| f)
            .map(|(&(_, d, j, _), _)| (d, j))
            .collect(),
        needy: cand
            .iter()
            .zip(&cand_full)
            .filter(|&(&(i, ..), &f)| !f && eligible[i])
            .map(|(&(_, d, j, _), _)| (d, j))
            .collect(),
        stubs: cand
            .iter()
            .zip(&cand_listed)
            .filter(|&(_, &l)| l)
            .map(|(&(_, d, j, _), _)| (d, j))
            .collect(),
        kept,
        dropped: dropped.clone(),
        main: (
            listed.clone(),
            full.clone(),
            file_listed.clone(),
            file_full.clone(),
        ),
    };
    // The short entries with sections of step 2 come first, in the order of step
    // 2. The other short entries follow in the order of the layers, with a
    // document that the loop above made a short entry.
    let lead: Vec<usize> = packed
        .order
        .iter()
        .copied()
        .filter(|&k| !packed.matched[k].is_empty() && matches!(forms[k], Form::Short { .. }))
        .collect();
    let mut is_lead = vec![false; forms.len()];
    for &k in &lead {
        is_lead[k] = true;
    }
    let short: Vec<ShortEntry> = lead
        .into_iter()
        .chain((0..forms.len()).filter(|&k| !is_lead[k]))
        .filter_map(|k| match forms[k] {
            Form::Short { .. } if dropped[k] => None,
            Form::Short { headings, title } => {
                let s = &shorts[k];
                let shown = if headings {
                    s.shown().0.to_vec()
                } else {
                    Vec::new()
                };
                Some(ShortEntry {
                    doc: s.doc,
                    tier: s.tier,
                    more: s.headings.len() - shown.len(),
                    headings: shown,
                    title: if title { s.title } else { None },
                    read: !packed.fits,
                    matched: packed.matched[k]
                        .iter()
                        .map(|&h| sizes[k].hits[h].chunk)
                        .collect(),
                })
            }
            Form::Full => None,
        })
        .collect();

    let mut units = Vec::new();
    let mut omitted = 0;
    let mut files = Vec::new();
    for (i, (f, ch)) in file_plan.into_iter().enumerate() {
        if file_full[i] || file_listed[i] {
            files.push(FileUnit {
                path: f,
                chunk: ch,
                full: file_full[i],
            });
        } else {
            omitted += 1;
        }
    }
    for (i, &(d, ch, tier)) in plan.iter().enumerate() {
        // A section of a document that has a short entry has no line of its
        // own. A section of a document that the first tier packs in full is in
        // full if it can be, and listed if not.
        let prepaid = skip[i] && doc_of[i].is_some_and(|k| forms[k] == Form::Full);
        if prepaid {
            units.push(Unit {
                doc: d,
                chunk: ch,
                tier,
                full: eligible[i],
                stale: is_stale(d, tier),
            });
        } else if skip[i] {
            continue;
        } else if full[i] || listed[i] {
            units.push(Unit {
                doc: d,
                chunk: ch,
                tier,
                full: full[i],
                stale: is_stale(d, tier),
            });
        } else {
            omitted += 1;
        }
    }
    for (n, &(_, d, j, tier)) in cand.iter().enumerate() {
        if cand_listed[n] {
            units.push(Unit {
                doc: d,
                chunk: j,
                tier,
                full: cand_full[n],
                stale: is_stale(d, tier),
            });
        } else {
            omitted += 1;
        }
    }
    // The tier `change` comes after all other sections in the output.
    units.extend(tier_units);
    let assembly = Assembly {
        entries: entry_docs
            .iter()
            .map(|&d| c.docs[d as usize].id.clone())
            .collect(),
        paths: paths.to_vec(),
        files,
        units,
        omitted: omitted + tier_omitted,
        budget: total_budget,
        used: used
            .saturating_add(tier_used)
            .saturating_add(first_used)
            .saturating_add(cand_used),
        query: terms,
        ignored_terms: query.map_or(0, |q| q.ignored),
        held: count_held(c, places, &held.into_inner()),
        other_area: places.group.clone().map(|g| (g, other.into_inner().len())),
        summary_by,
        changes: named.iter().map(|ch| ch.slug.clone()).collect(),
        short,
        system: Vec::new(),
    };
    (assembly, probe)
}

/// The result of one packing of the sections of the plan.
struct Packing {
    listed: Vec<bool>,
    full: Vec<bool>,
    file_listed: Vec<bool>,
    file_full: Vec<bool>,
    used: u32,
}

/// The started changes that name a path of the request, by slug (ADR 0037). A
/// started change has an `accepted` intent, as SD912 counts it. It names a path
/// when one of these is true:
///
/// - The path is in the scope of its plan by the match of SD913
///   ([`Change::files`] and [`change::in_scope`]): the items of `Files` and the
///   label `Files:` of each task. `shared-paths` has no effect.
/// - A valid line of the section `Delta` of its spec has an id that resolves
///   to the document at the path.
///
/// With `--group`, a change whose intent has areas, none of them in the group,
/// names no path (`Places::with_group`).
fn named_changes(c: &Corpus, places: &Places, paths: &[String]) -> Vec<Change> {
    let mut found: Vec<Change> = change::collect(c)
        .into_iter()
        .filter(|ch| {
            let Some(intent) = &ch.intent else {
                return false;
            };
            if ch.intent_status() != "accepted" || places.other_area[intent.doc as usize] {
                return false;
            }
            let files = ch.files(c);
            let delta: Vec<&str> = ch
                .delta(c)
                .into_iter()
                .filter_map(|l| l.parsed.ok())
                .filter_map(|d| match c.resolve(&d.id) {
                    Res::Found(i, None, _) => Some(c.docs[i as usize].path.as_str()),
                    _ => None,
                })
                .collect();
            paths
                .iter()
                .any(|p| change::in_scope(&files, p) || delta.contains(&p.as_str()))
        })
        .collect();
    found.sort_by(|a, b| a.slug.cmp(&b.slug).then_with(|| a.dir.cmp(&b.dir)));
    found
}

/// The documents of the tier `summary` for a plan (D56), in the order of the
/// tier: `product` documents, `system` documents, then the summaries from the
/// shallow folder to the deep one, and by id in one depth. The chain is empty
/// if the plan has no active document of a source layer of the roll-up. A document
/// that a target names is an entry, and a document that `hold` holds back is
/// counted there, so neither is in the chain.
fn summary_chain(
    c: &Corpus,
    places: &Places,
    entry_docs: &[u32],
    plan: &[(u32, usize, Tier)],
    hold: &impl Fn(u32) -> bool,
) -> Vec<u32> {
    if places.roll.is_empty() {
        return Vec::new();
    }
    let mut areas: Vec<&Vec<String>> = Vec::new();
    for &(d, _, _) in plan {
        if let Some(a) = &places.area[d as usize]
            && !c.docs[d as usize].is_inactive()
            && !areas.contains(&a)
        {
            areas.push(a);
        }
    }
    if areas.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(usize, usize, &str, u32)> = Vec::new();
    for (i, d) in c.docs.iter().enumerate() {
        let Some((level, _)) = &places.roll[i] else {
            continue;
        };
        let (class, depth) = match level {
            Level::Product => (0, 0),
            Level::System => (1, 0),
            Level::Summary(a) if areas.iter().any(|x| x.starts_with(a)) => (2, a.len()),
            Level::Summary(_) => continue,
        };
        let i = i as u32;
        if !d.is_inactive() && !entry_docs.contains(&i) && !hold(i) {
            found.push((class, depth, d.id.as_str(), i));
        }
    }
    found.sort();
    found.into_iter().map(|f| f.3).collect()
}

/// The package manifest files. The climb of rule 2 stops after the first
/// directory that has one of them (ADR 0035, amendment of 2026-11-29).
const MANIFESTS: [&str; 11] = [
    "package.json",
    "Cargo.toml",
    "go.mod",
    "pyproject.toml",
    "setup.py",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "mix.exs",
    "composer.json",
    "Gemfile",
];

/// The result of `path_chain`: the documents of the tier in the order of the
/// tier, the rule that chose them, and the documents of the fallback that have
/// a stub line and no full text.
struct PathChain {
    docs: Vec<u32>,
    by: SummaryBy,
    lines: Vec<u32>,
}

/// The documents of the tier `summary` for a request with a code path, no
/// document target and no `--query` (ADR 0035, amendment of 2026-11-29). The
/// first of these rules that gives a result fills the tier. A rule gives a
/// result when it chooses at least one area summary.
///
/// 1. `applies-to`: each summary whose `applies-to` matches a path.
/// 2. Evidence: the summaries that rest on the requirements that the
///    `covers:` tags under the nearest directory of a path name.
/// 3. Citation: the chain of the documents of the plan (`summary_chain`).
/// 4. Fallback: the heads of `product` and `system`, and the title section of
///    each area summary as a stub line.
///
/// For rules 1 and 2, the roll-up documents that rest on a chosen document
/// follow it, again and again, up to `product`. The order is the order of the
/// tier: `product`, `system`, then the summaries from the shallow folder to the
/// deep one.
fn path_chain(
    c: &Corpus,
    places: &Places,
    paths: &[String],
    plan: &[(u32, usize, Tier)],
    hold: &impl Fn(u32) -> bool,
) -> PathChain {
    let usable =
        |i: u32| places.roll[i as usize].is_some() && !c.docs[i as usize].is_inactive() && !hold(i);
    let area_summary =
        |i: u32| usable(i) && matches!(places.roll[i as usize], Some((Level::Summary(_), _)));
    let found = |docs: Vec<u32>, by: SummaryBy| PathChain {
        docs: sorted_chain(c, places, docs),
        by,
        lines: Vec::new(),
    };
    let all: Vec<u32> = (0..c.docs.len() as u32).collect();

    // Rule 1.
    let explicit: Vec<u32> = all
        .iter()
        .copied()
        .filter(|&i| {
            area_summary(i)
                && c.docs[i as usize]
                    .applies_to
                    .iter()
                    .filter(|p| crate::glob::path_problem(p).is_none())
                    .any(|p| {
                        paths
                            .iter()
                            .any(|path| crate::glob::matches_scope(p.trim(), path))
                    })
        })
        .collect();
    if !explicit.is_empty() {
        return found(rests_up(c, places, explicit, &usable), SummaryBy::AppliesTo);
    }

    // Rule 2.
    if let Some((dirs, reqs)) = nearest_requirements(c, paths) {
        let items: Vec<(u32, Vec<rollup::Item>)> = all
            .iter()
            .copied()
            .filter(|&i| area_summary(i))
            .map(|i| (i, pinned_items(c, &c.docs[i as usize])))
            .collect();
        let req_docs: HashSet<u32> = reqs.iter().map(|r| r.0).collect();
        let resting: Vec<u32> = items
            .into_iter()
            .filter(|(_, pins)| {
                pins.iter().any(|p| match *p {
                    rollup::Item::Req(d, r) => reqs.contains(&(d, r)),
                    rollup::Item::Doc(d) => req_docs.contains(&d),
                })
            })
            .map(|(i, _)| i)
            .collect();
        if !resting.is_empty() {
            return found(
                rests_up(c, places, resting, &usable),
                SummaryBy::Evidence(dirs),
            );
        }
    }

    // Rule 3.
    let cited = summary_chain(c, places, &[], plan, hold);
    if cited.iter().any(|&i| area_summary(i)) {
        return PathChain {
            docs: cited,
            by: SummaryBy::Citation,
            lines: Vec::new(),
        };
    }

    // Rule 4.
    let mut heads = Vec::new();
    let mut lines = Vec::new();
    for &i in &all {
        if !usable(i) {
            continue;
        }
        match places.roll[i as usize] {
            Some((Level::Summary(_), _)) => lines.push(i),
            _ => heads.push(i),
        }
    }
    let docs = sorted_chain(c, places, heads.into_iter().chain(lines.clone()).collect());
    if docs.is_empty() {
        return PathChain {
            docs,
            by: SummaryBy::None,
            lines,
        };
    }
    PathChain {
        docs,
        by: SummaryBy::Fallback,
        lines,
    }
}

/// The roll-up documents in the order of the tier: `product`, `system`, then
/// the summaries from the shallow folder to the deep one, and by id in one
/// depth.
fn sorted_chain(c: &Corpus, places: &Places, docs: Vec<u32>) -> Vec<u32> {
    let mut keyed: Vec<(usize, usize, &str, u32)> = docs
        .into_iter()
        .filter_map(|i| {
            let (class, depth) = match &places.roll[i as usize] {
                Some((Level::Product, _)) => (0, 0),
                Some((Level::System, _)) => (1, 0),
                Some((Level::Summary(a), _)) => (2, a.len()),
                None => return None,
            };
            Some((class, depth, c.docs[i as usize].id.as_str(), i))
        })
        .collect();
    keyed.sort();
    keyed.into_iter().map(|k| k.3).collect()
}

/// The items that a roll-up document pins: each pin of `rests-on` that
/// resolves to a requirement or to a document.
fn pinned_items(c: &Corpus, d: &Doc) -> Vec<rollup::Item> {
    d.rests_on
        .iter()
        .flatten()
        .filter_map(|(text, _)| rollup::parse_pin(text).ok())
        .filter_map(|pin| match rollup::resolve(c, &pin) {
            rollup::Resolved::Item(item) => Some(item),
            _ => None,
        })
        .collect()
}

/// `seed` and each usable roll-up document that rests, by a resolved pin, on a
/// document that is already in the set. It repeats until no document comes.
fn rests_up(
    c: &Corpus,
    places: &Places,
    seed: Vec<u32>,
    usable: &impl Fn(u32) -> bool,
) -> Vec<u32> {
    let mut set: BTreeSet<u32> = seed.into_iter().collect();
    let pins: Vec<(u32, Vec<u32>)> = (0..c.docs.len() as u32)
        .filter(|&i| places.roll[i as usize].is_some() && usable(i))
        .map(|i| {
            let targets = pinned_items(c, &c.docs[i as usize])
                .into_iter()
                .map(|item| match item {
                    rollup::Item::Doc(d) | rollup::Item::Req(d, _) => d,
                })
                .collect();
            (i, targets)
        })
        .collect();
    loop {
        let new: Vec<u32> = pins
            .iter()
            .filter(|(i, targets)| !set.contains(i) && targets.iter().any(|t| set.contains(t)))
            .map(|(i, _)| *i)
            .collect();
        if new.is_empty() {
            return set.into_iter().collect();
        }
        set.extend(new);
    }
}

/// Adds to `c.files` each package manifest of the working tree that is in a
/// directory above a path and that git does not track yet. The climb of rule 2
/// reads the manifests there, and an agent can ask for the context of a file
/// of a new package before its first commit.
pub fn add_untracked_manifests(c: &mut Corpus, root: &Path, paths: &[String]) {
    for path in paths {
        let mut dir = path.trim_matches('/');
        while let Some((above, _)) = dir.rsplit_once('/') {
            for m in MANIFESTS {
                let file = format!("{above}/{m}");
                if !c.files.contains(&file) && root.join(&file).is_file() {
                    c.files.insert(file);
                }
            }
            dir = above;
        }
    }
}

/// The directories of the climb of rule 2 for a path: its own directory, then
/// each directory above it, never the root of the repository. The climb stops
/// after the first directory that has a package manifest file. A path that is a
/// directory starts at itself.
fn climb(c: &Corpus, path: &str) -> Vec<String> {
    let path = path.trim_matches('/');
    let parent = |p: &str| p.rsplit_once('/').map_or("", |x| x.0).to_string();
    let mut dir = if c.dirs.contains(path) && !c.files.contains(path) {
        path.to_string()
    } else {
        parent(path)
    };
    let mut out = Vec::new();
    while !dir.is_empty() {
        out.push(dir.clone());
        if MANIFESTS
            .iter()
            .any(|m| c.files.contains(&format!("{dir}/{m}")))
        {
            break;
        }
        dir = parent(&dir);
    }
    out
}

/// The requirements that the tags of rule 2 name, and the directories of the
/// tests, for the paths of a request. For each path, the nearest directory is
/// the first one in its climb whose subtree has a test file with a tag that
/// names a requirement. A full tag and a partial tag count. The requirements
/// are those of all such tags under that directory, and the result is the
/// union over the paths. `None`: no path has such a directory. The directories
/// are sorted and joined with a comma and a space.
fn nearest_requirements(c: &Corpus, paths: &[String]) -> Option<(String, HashSet<(u32, usize)>)> {
    let tags: Vec<(&str, (u32, usize))> = c
        .covers
        .iter()
        .filter_map(|cv| {
            let Res::Found(d, Some(key), true) = c.resolve(&cv.target) else {
                return None;
            };
            let r = c.docs[d as usize].req(&key)?;
            Some((cv.path.as_str(), (d, r)))
        })
        .collect();
    if tags.is_empty() {
        return None;
    }
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    let mut reqs: HashSet<(u32, usize)> = HashSet::new();
    for path in paths {
        for dir in climb(c, path) {
            let prefix = format!("{dir}/");
            let here: Vec<(u32, usize)> = tags
                .iter()
                .filter(|(file, _)| file.starts_with(&prefix))
                .map(|t| t.1)
                .collect();
            if !here.is_empty() {
                dirs.insert(dir);
                reqs.extend(here);
                break;
            }
        }
    }
    (!dirs.is_empty()).then(|| (dirs.into_iter().collect::<Vec<_>>().join(", "), reqs))
}

/// What the packing needs to know about the sections: the full cost and the
/// stub cost of each section of the plan and of each convention file, the
/// sections that can be in full, and the budget.
struct Sizes<'a> {
    costs: &'a [(u32, u32)],
    eligible: &'a [bool],
    file_costs: &'a [(u32, u32)],
    budget: u32,
}

/// The packing order and the share of the tier `summary` by D83, for a request
/// with a document target, with a query or with no code path. The sections of
/// the tier move to the place after the last section of the tier `entry` or
/// `cites`. With no such section, they come after the conventions and the
/// rules. The share is at most a half of the budget, and it leaves the room
/// that the sections before the tier need in full. Thus the tier never takes
/// the room of the entry or of a citing section. The sections of the tier have
/// the fill order of `summary_fill_key`, not the order of the output.
fn summary_after_entry(
    c: &Corpus,
    places: &Places,
    plan: &[(u32, usize, Tier)],
    order: Vec<usize>,
    sizes: &Sizes,
) -> (Vec<usize>, u32) {
    let (mut tier, mut rest): (Vec<usize>, Vec<usize>) =
        order.into_iter().partition(|&i| plan[i].2 == Tier::Summary);
    if tier.is_empty() {
        return (rest, 0);
    }
    let after = rest
        .iter()
        .rposition(|&i| matches!(plan[i].2, Tier::Entry | Tier::Cites))
        .or_else(|| {
            rest.iter()
                .rposition(|&i| matches!(plan[i].2, Tier::Convention | Tier::Rule))
        })
        .map_or(0, |at| at + 1);
    let (reserve, _) = room_without_tier(&rest, after, sizes);
    let share = (sizes.budget / SUMMARY_SHARE).min(sizes.budget.saturating_sub(reserve));
    tier.sort_by_cached_key(|&i| summary_fill_key(c, places, plan[i].0, plan[i].1, i, false));
    rest.splice(after..after, tier);
    (rest, share)
}

/// The packing order and the share of the tier `summary` by D101, for a request
/// with a code path, no document target and no query. The order is the best
/// detail section (`best_detail`), the tier in its fill order, and then the
/// other sections in the order of `order`, which is the order of the plan.
/// Such a request has no convention. `first_tier` has the sections of step 0.
///
/// The share is at most a half of the budget, and it never takes the room of
/// the best detail section. In these limits, it is the room that the first tier
/// and the best detail section leave, but never less than `title_floor`. With
/// no best detail section, no section needs the room of one.
fn summary_after_best_detail(
    c: &Corpus,
    places: &Places,
    plan: &[(u32, usize, Tier)],
    order: Vec<usize>,
    first_tier: &HashSet<(u32, usize)>,
    sizes: &Sizes,
    fallback: bool,
) -> (Vec<usize>, u32) {
    let (mut tier, mut others): (Vec<usize>, Vec<usize>) =
        order.into_iter().partition(|&i| plan[i].2 == Tier::Summary);
    tier.sort_by_cached_key(|&i| summary_fill_key(c, places, plan[i].0, plan[i].1, i, fallback));
    let is_first = |i: usize| first_tier.contains(&(plan[i].0, plan[i].1));
    let best = best_detail(&others, is_first, sizes).map(|at| others.remove(at));
    let head = usize::from(best.is_some());

    // The room of the best detail section.
    let with_best: Vec<usize> = best.into_iter().chain(others.iter().copied()).collect();
    let (room_of_best, _) = room_without_tier(&with_best, head, sizes);
    // The room of the best detail section and of the first tier. In the order
    // of the plan, the first tier is at the start of the other sections.
    let n_first = others.iter().take_while(|&&i| is_first(i)).count();
    let (room_of_first, _) = room_without_tier(&with_best, head + n_first, sizes);

    // The title sections come first in the fill order.
    let titles: Vec<(u32, u32)> = tier
        .iter()
        .take_while(|&&i| title_first(&c.docs[plan[i].0 as usize]).first() == Some(&plan[i].1))
        .map(|&i| sizes.costs[i])
        .collect();
    let budget = sizes.budget;
    let share = (budget / SUMMARY_SHARE)
        .min(budget.saturating_sub(room_of_best))
        .min(
            budget
                .saturating_sub(room_of_first)
                .max(title_floor(&titles, budget)),
        );
    let order = best.into_iter().chain(tier).chain(others).collect();
    (order, share)
}

/// The place in `others`, the sections outside the tier in their order, of the
/// best detail section (ADR 0035): the first section after the first tier that
/// `context` can serve in full. "Can" is about the room that is there for it:
///
/// - It is the first such section that the packing with no tier serves in
///   full. In that packing, the first tier takes its room first, and a section
///   that is too large for the rest is skipped.
/// - If that packing serves none, it is the first section that fits when it
///   comes first. The first tier then gives it the room.
///
/// The result fits when it comes first, so the share can keep its room. The
/// request has no query, so a section of the tier `more` or `linked` is never
/// in full. `None`: no section fits.
fn best_detail(others: &[usize], is_first: impl Fn(usize) -> bool, sizes: &Sizes) -> Option<usize> {
    let fits_first = |at: usize| {
        let mut moved = others.to_vec();
        let section = moved.remove(at);
        moved.insert(0, section);
        room_without_tier(&moved, 1, sizes).1[0]
    };
    let (_, full) = room_without_tier(others, others.len(), sizes);
    let details =
        || (0..others.len()).filter(|&at| sizes.eligible[others[at]] && !is_first(others[at]));
    details()
        .filter(|&at| full[at])
        .chain(details())
        .find(|&at| fits_first(at))
}

/// The least share of the tier `summary` for a code path, if the best detail
/// section leaves the room (D101, item 6): the first title section in full and
/// one stub line for each other title section. A first title section over a
/// quarter of the budget counts as a stub line. The result is at most a quarter
/// of the budget. `titles` has the full cost and the stub cost of each title
/// section, in the fill order.
fn title_floor(titles: &[(u32, u32)], budget: u32) -> u32 {
    let quarter = budget / 4;
    let room: u32 = titles
        .iter()
        .enumerate()
        .map(|(k, &(full, stub))| {
            if k == 0 && full <= quarter {
                full
            } else {
                stub
            }
        })
        .sum();
    room.min(quarter)
}

/// The key of the fill order of the tier `summary` for the section `chunk` of
/// the document `d` (D83). The title section of each document comes first,
/// from the deepest summary up: the deep summaries before the shallow ones (by
/// id in one depth), then `system`, then `product`. Then come the other
/// sections, in the same order of the documents, each document in heading
/// order. The last item is the place in the plan, so each key is unique.
fn summary_fill_key(
    c: &Corpus,
    places: &Places,
    d: u32,
    chunk: usize,
    at: usize,
    fallback: bool,
) -> (bool, u8, usize, String, usize, usize) {
    let doc = &c.docs[d as usize];
    let heading = title_first(doc)
        .iter()
        .position(|&j| j == chunk)
        .unwrap_or(usize::MAX);
    // The fallback has the top level first, and then one line for each area
    // summary, by id (ADR 0035, amendment of 2026-11-29).
    let (class, shallow) = match &places.roll[d as usize] {
        Some((Level::Product, _)) if fallback => (0, 0),
        Some((Level::System, _)) if fallback => (1, 0),
        Some((Level::Summary(_), _)) if fallback => (2, 0),
        Some((Level::Summary(a), _)) => (0, usize::MAX - a.len()),
        Some((Level::System, _)) => (1, 0),
        _ => (2, 0),
    };
    (heading != 0, class, shallow, doc.id.clone(), heading, at)
}

/// The packing of the other sections when the tier `summary` is not there,
/// with only the first `n_before` sections in full. It returns the characters
/// that the packing uses, and for each of the first `n_before` sections of
/// `order` whether it is in full. `order` has the sections that are not in the
/// tier, in the order of the count. The map pass lists the stub lines of the
/// convention files and of all these sections, also of those after the first
/// `n_before`, because the map pass comes before the full text. Then the full
/// pass gives the full text of the convention files and of the first
/// `n_before` sections, as far as it fits in the budget. A share of at most
/// `budget - used` thus never makes the tier push one of these full sections
/// out. The count does not keep the stub lines of the later sections: the real
/// map pass caps all stub lines at half of the budget and lists those of the
/// tier before the later ones.
fn room_without_tier(order: &[usize], n_before: usize, sizes: &Sizes) -> (u32, Vec<bool>) {
    let &Sizes {
        costs,
        eligible,
        file_costs,
        budget,
    } = sizes;
    let mut used = 0u32;
    let mut file_listed = vec![false; file_costs.len()];
    for (k, &(_, stub)) in file_costs.iter().enumerate() {
        if used + stub <= budget / 2 {
            used += stub;
            file_listed[k] = true;
        }
    }
    let mut listed = vec![false; order.len()];
    for (k, &i) in order.iter().enumerate() {
        if used + costs[i].1 <= budget / 2 {
            used += costs[i].1;
            listed[k] = true;
        }
    }
    for (k, &(f, stub)) in file_costs.iter().enumerate() {
        let extra = if file_listed[k] {
            f.saturating_sub(stub)
        } else {
            f
        };
        if used + extra <= budget {
            used += extra;
        }
    }
    let mut full = vec![false; n_before.min(order.len())];
    for (k, &i) in order.iter().enumerate().take(n_before) {
        let (f, stub) = costs[i];
        let extra = if listed[k] { f.saturating_sub(stub) } else { f };
        if eligible[i] && used + extra <= budget {
            used += extra;
            full[k] = true;
        }
    }
    (used, full)
}

/// The share of the tier `summary`: how many of its sections, in the fill
/// order, are in full, and how many are listed (a full section is listed too). `costs` has
/// the full cost and the stub cost of each section. The fulls come first, as
/// many as fit in `share` characters. The stubs after them use the rest of the
/// share. A section that does not fit stops each count.
fn tier_share(costs: &[(u32, u32)], share: u32) -> (usize, usize) {
    let mut left = share;
    let mut full = 0;
    for &(f, _) in costs {
        if f > left {
            break;
        }
        left -= f;
        full += 1;
    }
    let mut listed = full;
    for &(_, stub) in &costs[full..] {
        if stub > left {
            break;
        }
        left -= stub;
        listed += 1;
    }
    (full, listed)
}

/// The sections of a document for the tier `summary`: the title section
/// first (the first section of level 1), then the others in heading order.
fn title_first(d: &Doc) -> Vec<usize> {
    let chunks = &d.parsed.chunks;
    let title = chunks.iter().position(|ch| ch.level == 1).unwrap_or(0);
    let mut out: Vec<usize> = (0..chunks.len()).collect();
    if !out.is_empty() {
        out.remove(title);
        out.insert(0, title);
    }
    out
}

/// Counts the documents that the plan does not serve, for each layer, in the
/// order of the layers. A document with no layer counts under the name of its
/// type.
fn count_held(c: &Corpus, places: &Places, held: &BTreeSet<u32>) -> Vec<(String, usize)> {
    let mut counts: Vec<(usize, String, usize)> = Vec::new();
    for &d in held {
        let name = places.layer[d as usize]
            .clone()
            .unwrap_or_else(|| c.docs[d as usize].ty.name().to_string());
        let rank = places.rank(d);
        match counts.iter_mut().find(|x| x.0 == rank && x.1 == name) {
            Some(x) => x.2 += 1,
            None => counts.push((rank, name, 1)),
        }
    }
    counts.sort();
    counts.into_iter().map(|(_, n, k)| (n, k)).collect()
}

/// Returns the packing order under a query. It also returns the sections that
/// the assembly can serve in full, and the score of each section of the plan.
/// The order is:
///
/// - the sections that a target names
/// - the sections that match, best first
/// - the other sections of the plan, in plan order
///
/// Ties keep the plan order, so the result is deterministic.
fn rank_plan(
    c: &Corpus,
    root: &Path,
    terms: &[String],
    plan: &[(u32, usize, Tier)],
    pinned: &HashSet<(u32, usize)>,
) -> (Vec<usize>, Vec<bool>, Vec<f64>) {
    let mut texts: std::collections::HashMap<u32, String> = std::collections::HashMap::new();
    for &(d, _, _) in plan {
        texts.entry(d).or_insert_with(|| read_doc(c, root, d));
    }
    let sections: Vec<Section> = plan
        .iter()
        .map(|&(d, ch, _)| section_of(&c.docs[d as usize], &texts[&d], ch))
        .collect();
    let scores = crate::rank::bm25(terms, &sections);
    let class = |i: usize| -> u8 {
        let (d, ch, tier) = plan[i];
        if pinned.contains(&(d, ch)) {
            0
        } else if scores[i] > 0.0 {
            1
        } else if matches!(tier, Tier::Rest | Tier::Related) {
            3
        } else {
            2
        }
    };
    let mut order: Vec<usize> = (0..plan.len()).collect();
    order.sort_by(|&a, &b| {
        class(a)
            .cmp(&class(b))
            .then_with(|| {
                if class(a) == 1 {
                    scores[b].total_cmp(&scores[a])
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then(a.cmp(&b))
    });
    let eligible = (0..plan.len()).map(|i| class(i) != 3).collect();
    (order, eligible, scores)
}

/// A section of a document as the rank reads it. `text` is the file of the
/// document. The text before the first heading has the title as its heading.
fn section_of<'a>(d: &'a Doc, text: &'a str, chunk: usize) -> Section<'a> {
    let heading = &d.parsed.chunks[chunk].heading;
    Section {
        title: &d.parsed.title,
        heading: if heading.is_empty() {
            &d.parsed.title
        } else {
            heading
        },
        body: chunk_text(text, d, chunk),
    }
}

/// A reader for `ReadDoc`: the text of a document of the corpus, from the
/// working tree under `root`.
pub fn reader<'a>(c: &'a Corpus, root: &'a Path) -> impl Fn(u32) -> Option<String> + 'a {
    move |d| {
        std::fs::read(root.join(&c.docs[d as usize].path))
            .ok()
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    }
}

fn read_doc(c: &Corpus, root: &Path, d: u32) -> String {
    std::fs::read(root.join(&c.docs[d as usize].path))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

fn is_accepted_decision(d: &Doc) -> bool {
    d.ty == DocType::Decision && d.status_str() == "accepted"
}

/// Plans the sections of a document. For a document with requirements, the
/// sections that hold valid requirements come first, then the title section.
/// The other sections are narrative: they go to `rest`. A document without
/// requirements keeps the heading order.
fn normative_units(
    c: &Corpus,
    d: u32,
    tier: Tier,
    plan: &mut Vec<(u32, usize, Tier)>,
    rest: &mut Vec<(u32, usize)>,
    add: &mut impl FnMut(&mut Vec<(u32, usize, Tier)>, u32, usize, Tier),
) {
    let doc = &c.docs[d as usize];
    let chunks = &doc.parsed.chunks;
    if doc.reqs.is_empty() {
        for j in 0..chunks.len() {
            add(plan, d, j, tier);
        }
        return;
    }
    let (with_reqs, narrative): (Vec<usize>, Vec<usize>) =
        (0..chunks.len()).partition(|&j| doc.has_req_in(j));
    for j in with_reqs {
        add(plan, d, j, tier);
    }
    for j in narrative {
        if chunks[j].level <= 1 {
            add(plan, d, j, tier);
        } else {
            rest.push((d, j));
        }
    }
}

/// Returns the documents that a document references explicitly (links, `[[ ]]`,
/// front matter).
pub fn linked_docs(c: &Corpus, d: u32) -> Vec<u32> {
    let doc = &c.docs[d as usize];
    let mut out = Vec::new();
    for r in &doc.parsed.refs {
        let hit = match r.kind {
            RefKind::Wiki => match c.resolve(&r.target) {
                Res::Found(t, _, _) => Some(t),
                _ => None,
            },
            _ => match c.resolve_link(&doc.path, &r.target) {
                LinkRes::File(_, Some(t), _) | LinkRes::Dir(Some(t)) => Some(t),
                _ => None,
            },
        };
        out.extend(hit);
    }
    for (t, _) in doc.depends_on.iter().chain(&doc.supersedes) {
        if let Res::Found(t, _, _) = c.resolve(t) {
            out.push(t);
        }
    }
    out.retain(|&t| t != d);
    let mut seen = HashSet::new();
    out.retain(|t| seen.insert(*t));
    out
}

pub fn estimate_tokens(text: &str) -> usize {
    text.len().div_ceil(4)
}

fn chunk_text<'a>(text: &'a str, d: &Doc, chunk: usize) -> &'a str {
    range_text(text, &d.parsed.chunks[chunk])
}

fn range_text<'a>(text: &'a str, ch: &Chunk) -> &'a str {
    text.get(ch.start as usize..ch.end as usize)
        .unwrap_or("")
        .trim_end()
}

fn read_file(root: &Path, path: &str) -> String {
    std::fs::read(root.join(path))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

/// The id of a section of a convention file: `<path>#<anchor>`, or the path
/// for the text before the first heading.
fn file_section_id(path: &str, ch: &Chunk) -> String {
    if ch.anchor.is_empty() {
        path.to_string()
    } else {
        format!("{path}#{}", ch.anchor)
    }
}

fn file_header(path: &str, ch: &Chunk, tier: &str) -> String {
    format!(
        "<!-- {} h:{} file {tier} -->\n",
        file_section_id(path, ch),
        hex(&ch.hash)
    )
}

fn file_stub_line(path: &str, ch: &Chunk) -> String {
    format!(
        "- `{}` h:{} {} chars ({}): {}\n",
        file_section_id(path, ch),
        hex(&ch.hash),
        ch.chars,
        Tier::Convention.name(),
        if ch.heading.is_empty() {
            path
        } else {
            ch.heading.as_str()
        }
    )
}

/// `spec-dna show` for a convention file (`Corpus::outside`): the file, or a
/// section with its subsections. A convention file has no requirements and
/// no evidence.
pub fn show_file(c: &Corpus, root: &Path, path: &str, frag: Option<&str>, as_json: bool) -> String {
    let chunks = &c.outside[path].chunks;
    let text = read_file(root, path);
    let items: Vec<(String, String, u32, String)> = chunk_range(chunks, frag)
        .into_iter()
        .map(|j| {
            let ch = &chunks[j];
            (
                file_section_id(path, ch),
                hex(&ch.hash),
                ch.line,
                range_text(&text, ch).to_string(),
            )
        })
        .collect();
    let kind = if frag.is_some() {
        "section"
    } else {
        "document"
    };
    if as_json {
        let units = items.iter().map(|(id, h, line, t)| {
            Obj::new()
                .str("id", id)
                .str("hash", h)
                .num("line", line)
                .str("text", t)
                .end()
        });
        return format!(
            "{}\n",
            Obj::new()
                .str("doc", path)
                .str("path", path)
                .str("type", "file")
                .str("kind", kind)
                .strs("requirements", &[])
                .raw("evidence", "[]")
                .raw("units", &json::array(units))
                .end()
        );
    }
    let mut out = String::new();
    for (id, h, _, t) in items {
        out.push_str(&format!("<!-- {id} h:{h} file {path} -->\n{t}\n\n"));
    }
    format!("{}\n", out.trim_end())
}

pub fn render(c: &Corpus, root: &Path, a: &Assembly, as_json: bool) -> String {
    let mut texts: std::collections::HashMap<u32, String> = std::collections::HashMap::new();
    for u in a.units.iter().filter(|u| u.full) {
        texts
            .entry(u.doc)
            .or_insert_with(|| read_doc(c, root, u.doc));
    }
    for e in a
        .short
        .iter()
        .filter(|e| e.title.is_some() || !e.matched.is_empty())
    {
        texts
            .entry(e.doc)
            .or_insert_with(|| read_doc(c, root, e.doc));
    }
    let mut file_texts: std::collections::HashMap<&str, String> = std::collections::HashMap::new();
    for u in a.files.iter().filter(|u| u.full) {
        file_texts
            .entry(u.path.as_str())
            .or_insert_with(|| read_file(root, &u.path));
    }
    let full =
        a.units.iter().filter(|u| u.full).count() + a.files.iter().filter(|u| u.full).count();
    let stubs = a.units.len() + a.files.len() - full;
    if as_json {
        let file_units = a.files.iter().map(|u| {
            let ch = &c.outside[&u.path].chunks[u.chunk];
            let mut o = Obj::new()
                .str("id", &file_section_id(&u.path, ch))
                .str("doc", &u.path)
                .str("path", &u.path)
                .str("type", "file")
                .str("anchor", &ch.anchor)
                .str("heading", &ch.heading)
                .num("line", ch.line)
                .str("tier", Tier::Convention.name())
                .str("hash", &hex(&ch.hash))
                .num("chars", ch.chars)
                .str("mode", if u.full { "full" } else { "stub" });
            if u.full {
                o = o.str("text", range_text(&file_texts[u.path.as_str()], ch));
            }
            o.end()
        });
        let units = file_units.chain(a.units.iter().map(|u| {
            let d = &c.docs[u.doc as usize];
            let ch = &d.parsed.chunks[u.chunk];
            let mut o = Obj::new()
                .str("id", &section_id(d, u.chunk))
                .str("doc", &d.id)
                .str("path", &d.path)
                .str("type", d.ty.name())
                .opt_str("status", d.status.as_deref())
                .str("anchor", &ch.anchor)
                .str("heading", &ch.heading)
                .num("line", ch.line)
                .str("tier", u.tier.name())
                .str("hash", &hex(&ch.hash))
                .num("chars", ch.chars)
                .str("mode", if u.full { "full" } else { "stub" });
            if d.is_inactive() {
                let next: Vec<String> = successors(c, d)
                    .iter()
                    .map(|&s| c.docs[s as usize].id.clone())
                    .collect();
                o = o.strs("successors", &next);
            }
            if u.stale {
                o = o.bool("stale", true);
            }
            if u.full {
                o = o.str("text", chunk_text(&texts[&u.doc], d, u.chunk));
            }
            o.end()
        }));
        let mut body = Obj::new()
            .str("version", crate::adapters::VERSION)
            .strs("entries", &a.entries)
            .strs("paths", &a.paths);
        if let Some(q) = &a.query {
            body = body.strs("query", q);
            if a.ignored_terms > 0 {
                body = body.num("ignored_terms", a.ignored_terms);
            }
        }
        let mut body = body
            .num("budget", a.budget)
            .num("used", a.used)
            .num("full", full)
            .num("stubs", stubs)
            .num("omitted", a.omitted);
        if let Some(by) = &a.summary_by {
            body = body.str("summary_by", by.name());
        }
        if !a.changes.is_empty() {
            body = body.strs("changes", &a.changes);
        }
        if !a.system.is_empty() {
            body = body.raw("system", &crate::system_context::json(&a.system));
        }
        if !a.short.is_empty() {
            let entries = a.short.iter().map(|e| {
                let d = &c.docs[e.doc as usize];
                let title = match e.title {
                    Some(j) => {
                        let ch = &d.parsed.chunks[j];
                        Obj::new()
                            .str("id", &section_id(d, j))
                            .str("hash", &hex(&ch.hash))
                            .num("chars", ch.chars)
                            .str("text", chunk_text(&texts[&e.doc], d, j))
                            .end()
                    }
                    None => "null".to_string(),
                };
                let mut o = Obj::new()
                    .str("id", &d.id)
                    .str("type", d.ty.name())
                    .str("title", title_of(d))
                    .num("chars", d.parsed.body_chars)
                    .strs("headings", &e.headings)
                    .num("more", e.more)
                    .raw("title_section", &title);
                // The sections that match the query (ADR 0053). An entry with no
                // such section has no key.
                if !e.matched.is_empty() {
                    let items = e.matched.iter().map(|&j| {
                        let ch = &d.parsed.chunks[j];
                        Obj::new()
                            .str("id", &section_id(d, j))
                            .str("hash", &hex(&ch.hash))
                            .num("chars", ch.chars)
                            .str("text", chunk_text(&texts[&e.doc], d, j))
                            .end()
                    });
                    o = o.raw("matched", &json::array(items));
                }
                o.end()
            });
            body = body.raw("short", &json::array(entries));
        }
        let body = body.raw("units", &json::array(units)).end();
        let tokens = estimate_tokens(&body);
        return format!(
            "{}\n",
            body.replacen('{', &format!("{{\"estimated_tokens\":{tokens},"), 1)
        );
    }
    let mut out = String::new();
    for u in a.files.iter().filter(|u| u.full) {
        let ch = &c.outside[&u.path].chunks[u.chunk];
        out.push_str(&file_header(&u.path, ch, Tier::Convention.name()));
        out.push_str(range_text(&file_texts[u.path.as_str()], ch));
        out.push_str("\n\n");
    }
    // The short entries come after the sections of the conventions, which are
    // first in the plan, and before the other sections.
    let (conventions, others): (Vec<&Unit>, Vec<&Unit>) = a
        .units
        .iter()
        .filter(|u| u.full)
        .partition(|u| u.tier == Tier::Convention);
    let units_text = |out: &mut String, units: &[&Unit]| {
        for u in units {
            let d = &c.docs[u.doc as usize];
            out.push_str(&header(d, u.chunk, &tier_label(u.tier, u.stale)));
            out.push_str(chunk_text(&texts[&u.doc], d, u.chunk));
            out.push_str("\n\n");
        }
    };
    units_text(&mut out, &conventions);
    if !a.short.is_empty() {
        out.push_str(SHORT_NOTE);
        for e in &a.short {
            let d = &c.docs[e.doc as usize];
            let entry = ShortDoc::new(c, e.doc);
            out.push_str(&entry.line);
            if e.read {
                out.push_str(&read_line(&d.id));
            }
            if !e.headings.is_empty() {
                out.push_str(&entry.headings_line());
            }
            match e.title {
                Some(j) => {
                    out.push_str(&header(d, j, e.tier.name()));
                    out.push_str(chunk_text(&texts[&e.doc], d, j));
                    out.push_str("\n\n");
                }
                // A section that matches ends with an empty line too.
                None if e.matched.is_empty() => out.push('\n'),
                None => {}
            }
            for &j in &e.matched {
                out.push_str(&header(d, j, e.tier.name()));
                out.push_str(chunk_text(&texts[&e.doc], d, j));
                out.push_str("\n\n");
            }
        }
    }
    units_text(&mut out, &others);
    if stubs > 0 {
        out.push_str("<!-- not loaded; read one with `spec-dna show <id>` -->\n");
        for u in a.files.iter().filter(|u| !u.full) {
            out.push_str(&file_stub_line(
                &u.path,
                &c.outside[&u.path].chunks[u.chunk],
            ));
        }
        for u in a.units.iter().filter(|u| !u.full) {
            out.push_str(&stub_line(
                c,
                &c.docs[u.doc as usize],
                u.chunk,
                u.tier,
                u.stale,
            ));
        }
    }
    // A group that holds back a document that the request reaches: the
    // group line says why the plan is empty, and "no document cites" is false.
    let group_held = a.other_area.as_ref().is_some_and(|(_, n)| *n > 0);
    // The sections of the tier `change` do not cite or apply to a path.
    let outside_tier = a.units.iter().all(|u| u.tier == Tier::Change);
    if outside_tier
        && a.short.is_empty()
        && a.files.is_empty()
        && !a.paths.is_empty()
        && !group_held
    {
        out.push_str(&format!(
            "<!-- no document cites or applies to {}; to search by words, add --query \"<the task>\" -->\n",
            a.paths.join(", ")
        ));
    }
    if !a.held.is_empty() {
        let parts: Vec<String> = a.held.iter().map(|(n, k)| format!("{n} {k}")).collect();
        out.push_str(&format!(
            "<!-- on-request, not served: {}; name a document as target to serve it -->\n",
            parts.join(", ")
        ));
    }
    if let Some((g, n)) = a.other_area.as_ref().filter(|(_, n)| *n > 0) {
        out.push_str(&format!(
            "<!-- group {g}: {n} {} of another area not served; name a document as target to serve it -->\n",
            if *n == 1 { "document" } else { "documents" }
        ));
    }
    if let Some(by) = &a.summary_by {
        out.push_str(&by.note());
    }
    for e in &a.system {
        out.push_str(&crate::system_context::line(e));
    }
    if !a.changes.is_empty() {
        out.push_str(&format!(
            "<!-- started change: {} -->\n",
            a.changes.join(", ")
        ));
    }
    if a.omitted > 0 {
        out.push_str(&format!(
            "<!-- {} more sections did not fit; raise --budget to list them -->\n",
            a.omitted
        ));
    }
    if a.ignored_terms > 0 {
        out.push_str(&ignored_terms_line(a.ignored_terms));
    }
    let query = a
        .query
        .as_ref()
        .map_or(String::new(), |q| format!(" (query: {})", echo_terms(q)));
    let head = format!(
        "<!-- spec-dna context {}: {}{query}; {full} sections in full, {stubs} listed; {} of {} characters; about {} tokens (estimated) -->\n\n",
        crate::adapters::VERSION,
        a.entries
            .iter()
            .chain(&a.paths)
            .cloned()
            .collect::<Vec<_>>()
            .join(", "),
        a.used,
        a.budget,
        estimate_tokens(&out)
    );
    format!("{head}{}\n", out.trim_end())
}

/// The lists of a search, in the order of the output: the index of
/// `SEARCH_PARTS`.
const PART_ALWAYS: usize = 0;
const PART_SUMMARIES: usize = 1;
const PART_DOCUMENTS: usize = 2;
const PART_INACTIVE: usize = 3;
const PART_COLD: usize = 4;

/// The number of documents that each list of a search holds at most (ADR
/// 0046): summaries, documents, inactive documents, and documents of `research`
/// and of `on-request` layers. For the documents, it is the floor: see
/// `SEARCH_EXTRA`.
const SEARCH_LIMITS: [usize; 5] = [0, 3, 10, 3, 3];

/// The number of documents after the floor that the list `documents` can take
/// in addition, and the part of the score of the last document of the floor
/// that each of them needs. The scores of one query on a large corpus are
/// flat, so a sharp cut at 10 drops documents that the rank cannot tell from
/// the 10th. The list never has more than `SEARCH_LIMITS[PART_DOCUMENTS] +
/// SEARCH_EXTRA` documents.
const SEARCH_EXTRA: usize = 5;
const SEARCH_CLOSE: f64 = 0.90;

/// The comment line of each list of a search, in the order of the output.
const SEARCH_PARTS: [&str; 5] = [
    "rules for each target",
    "summaries",
    "documents",
    "inactive documents",
    "research and on-request documents",
];

/// The key of each list of a search in `--json`. The inactive documents are
/// items of `documents`, after the active ones.
const SEARCH_KEYS: [&str; 4] = ["always", "summaries", "documents", "on_request"];

/// The index in `SEARCH_KEYS` of the key of each part of `SEARCH_PARTS`.
const PART_KEY: [usize; 5] = [0, 1, 2, 2, 3];

/// One document that a search can list.
struct Found {
    /// The list: the index of `SEARCH_PARTS`.
    part: usize,
    doc: u32,
    /// The best section below the title that matches. `None` in the first
    /// list, and when only the title section matches.
    chunk: Option<usize>,
}

/// What `find` gives: the items, the number of documents of another area, the
/// sections of 0.10.0 that match, and the sections of exact keys that follow.
type Found4 = (Vec<Found>, usize, Vec<(u32, usize)>, Vec<(u32, usize)>);

/// The documents of a search (ADR 0046): the rules and top files that
/// `context` serves to each target, then the documents that match, best
/// first, and by id in one score. It also returns the number of documents of
/// another area that match (`--group`). A stub and a generated index are no
/// documents of a search.
///
/// An inactive document (see `is_inactive`) is ranked with the others, but it is
/// listed in a part of its own, after the documents, unless `include_inactive`
/// is set: then it is a document like the others.
///
/// It also returns the sections of the first list that match (ADR 0053): for
/// each document of the first list that the list `documents` would hold, its
/// anchor section, or its title section if only that one matches. The best
/// document comes first, and a tie goes by id. The scores are the scores of
/// the list `documents`, so the ranking costs no second pass.
fn find(c: &Corpus, places: &Places, query: &Query, include_inactive: bool) -> Found4 {
    let always = always_served(c, places);
    let mut out: Vec<Found> = always
        .iter()
        .map(|&doc| Found {
            part: PART_ALWAYS,
            doc,
            chunk: None,
        })
        .collect();
    let docs: Vec<u32> = (0..c.docs.len() as u32)
        .filter(|&i| {
            let d = &c.docs[i as usize];
            d.moved_to.is_none() && d.generated.is_none()
        })
        .collect();
    let texts: Vec<String> = docs.iter().map(|&d| read_doc(c, query.root, d)).collect();
    let mut sections = Vec::new();
    for (&d, text) in docs.iter().zip(&texts) {
        let doc = &c.docs[d as usize];
        sections.extend((0..doc.parsed.chunks.len()).map(|j| section_of(doc, text, j)));
    }
    let scores = crate::rank::bm25(&query.terms, &sections);
    let mut matched: Vec<(f64, &str, u32, Option<usize>)> = Vec::new();
    // The documents of the first list that have a section with a score above 0:
    // their score, id, index and section.
    let mut first_hits: Vec<(f64, &str, u32, usize)> = Vec::new();
    let mut other_area = 0;
    let mut at = 0;
    for &d in &docs {
        let doc = &c.docs[d as usize];
        let n = doc.parsed.chunks.len();
        let of_doc = &scores[at..at + n];
        // The score of a document is the score of its best section. The
        // anchor is that of the best section below the title: `show` of the
        // title section prints the whole document.
        let score = of_doc.iter().copied().fold(0.0, f64::max);
        let title = doc.parsed.chunks.iter().position(|ch| ch.level == 1);
        let mut anchor: Option<usize> = None;
        for (j, &s) in of_doc.iter().enumerate() {
            if Some(j) != title && s > 0.0 && anchor.is_none_or(|b| s > of_doc[b]) {
                anchor = Some(j);
            }
        }
        if score > 0.0 && !always.contains(&d) {
            if places.other_area[d as usize] {
                other_area += 1;
            } else {
                matched.push((score, &doc.id, d, anchor));
            }
        } else if score > 0.0
            && !places.other_area[d as usize]
            && let Some(j) = anchor.or(title)
        {
            first_hits.push((score, &doc.id, d, j));
        }
        at += n;
    }
    matched.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    let part_of = |d: u32| -> usize {
        let doc = &c.docs[d as usize];
        if !include_inactive && doc.is_inactive() {
            PART_INACTIVE
        } else if places.on_request[d as usize] || doc.ty == DocType::Research {
            PART_COLD
        } else if doc.ty == DocType::Summary {
            PART_SUMMARIES
        } else {
            PART_DOCUMENTS
        }
    };
    // The lists of 0.10.0: the exact pieces change none of their items.
    let mut ranked: Vec<Found> = Vec::new();
    let mut taken = [0usize; 5];
    // The score of the last document of the floor of the list `documents`.
    let mut floor_score = 0.0;
    // The scores and ids of the list `documents`, in its order.
    let mut listed: Vec<(f64, &str)> = Vec::new();
    for &(score, id, d, j) in &matched {
        let part = part_of(d);
        let floor = SEARCH_LIMITS[part];
        let room = taken[part] < floor
            || (part == PART_DOCUMENTS
                && taken[part] < floor + SEARCH_EXTRA
                && score >= SEARCH_CLOSE * floor_score);
        if room {
            taken[part] += 1;
            if part == PART_DOCUMENTS {
                listed.push((score, id));
            }
            if part == PART_DOCUMENTS && taken[part] == floor {
                floor_score = score;
            }
            ranked.push(Found {
                part,
                doc: d,
                chunk: j,
            });
        }
    }
    // An exact document of a list comes first in it. The words order the exact
    // documents of one list, and the id breaks a tie. A document that the list
    // has moves to the front. A document that it has not is added to the list,
    // at most `MAX_EXTRA` for each list. A document of the first list or of
    // another area is not added.
    let key_of = |d: u32| query.exact.iter().find_map(|&(e, k)| k.filter(|_| e == d));
    let by_words = |score_of: &dyn Fn(u32) -> f64, docs: &mut Vec<u32>| {
        docs.sort_by(|&a, &b| {
            score_of(b)
                .total_cmp(&score_of(a))
                .then_with(|| c.docs[a as usize].id.cmp(&c.docs[b as usize].id))
        });
    };
    let mut exact_docs: Vec<u32> = Vec::new();
    let mut exact_first: Vec<u32> = Vec::new();
    for &(d, _) in &query.exact {
        if places.other_area[d as usize] {
            continue;
        }
        let list = if always.contains(&d) {
            &mut exact_first
        } else {
            &mut exact_docs
        };
        if !list.contains(&d) {
            list.push(d);
        }
    }
    let list_score = |d: u32| matched.iter().find(|m| m.2 == d).map_or(0.0, |m| m.0);
    by_words(&list_score, &mut exact_docs);
    let mut front: Vec<Found> = Vec::new();
    let mut added = [0usize; 5];
    for d in exact_docs {
        let part = part_of(d);
        if let Some(i) = ranked.iter().position(|f| f.doc == d) {
            let mut f = ranked.remove(i);
            f.chunk = key_of(d).or(f.chunk);
            front.push(f);
        } else if added[part] < MAX_EXTRA {
            added[part] += 1;
            let anchor = matched.iter().find(|m| m.2 == d).and_then(|m| m.3);
            front.push(Found {
                part,
                doc: d,
                chunk: key_of(d).or(anchor),
            });
        }
    }
    front.extend(ranked);
    // A stable sort: each list keeps the order of the rank.
    front.sort_by_key(|f| f.part);
    // An exact document of the first list comes first in it. The item of an exact
    // key names the section of the key.
    let first_score = |d: u32| {
        first_hits
            .iter()
            .filter(|h| h.2 == d)
            .fold(0.0, |m, h| f64::max(m, h.0))
    };
    by_words(&first_score, &mut exact_first);
    if !exact_first.is_empty() {
        out.sort_by_key(|f| {
            exact_first
                .iter()
                .position(|&d| d == f.doc)
                .unwrap_or(usize::MAX)
        });
        for f in &mut out {
            f.chunk = key_of(f.doc);
        }
    }
    let exact_hits: Vec<(f64, &str, u32, usize)> = {
        let mut v: Vec<(f64, &str, u32, usize)> = Vec::new();
        for &d in &exact_first {
            if let Some(j) = key_of(d) {
                v.push((first_score(d), &c.docs[d as usize].id, d, j));
            }
        }
        v.truncate(MAX_EXTRA);
        v
    };
    out.extend(front);
    // A document of the first list is ranked alone with the items of the list
    // `documents`. It takes no place there. It matches when it is one of the
    // first 10 of them, or one of the first 15 with a score of 90% or more of the
    // score of the 10th.
    let floor = SEARCH_LIMITS[PART_DOCUMENTS];
    let mut hits: Vec<(f64, &str, u32, usize)> = first_hits
        .into_iter()
        .filter(|&(score, id, _, _)| {
            let before = listed
                .iter()
                .filter(|&&(s, other)| score.total_cmp(&s).is_lt() || (s == score && other < id))
                .count();
            before < floor
                || (before < floor + SEARCH_EXTRA && score >= SEARCH_CLOSE * listed[floor - 1].0)
        })
        .collect();
    hits.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    let hits: Vec<(u32, usize)> = hits.into_iter().map(|(_, _, d, j)| (d, j)).collect();
    // The section of an exact key follows the sections of 0.10.0. `search` gives
    // it a place only when no line and no section of 0.10.0 loses its room.
    let mut extra: Vec<(u32, usize)> = Vec::new();
    for (_, _, d, j) in exact_hits {
        if !hits.contains(&(d, j)) {
            extra.push((d, j));
        }
    }
    (out, other_area, hits, extra)
}

fn title_of(d: &Doc) -> &str {
    if d.parsed.title.is_empty() {
        &d.id
    } else {
        &d.parsed.title
    }
}

/// The headings of the sections of a document below its title.
fn headings(d: &Doc) -> Vec<String> {
    let chunks = &d.parsed.chunks;
    let title = chunks.iter().position(|ch| ch.level == 1);
    chunks
        .iter()
        .enumerate()
        .filter(|(j, ch)| Some(*j) != title && !ch.heading.is_empty())
        .map(|(_, ch)| ch.heading.clone())
        .collect()
}

/// The result of `fit`: which parts of a search are in the budget.
struct Fit {
    /// True for each document with a line.
    listed: Vec<bool>,
    /// True for each document with a line of headings.
    with_headings: Vec<bool>,
    /// True for each section of the part of the sections that match.
    sections: Vec<bool>,
    /// The number of lines that did not fit.
    dropped: usize,
}

/// Which parts of a search are in the budget (ADR 0046; ADR 0053). It has 3
/// steps:
///
/// 1. For each document, its line, with its read line if it has one. The lines
///    come in the order of the lists. The lines of the first list always fit,
///    also over `room`. Of the other lists, the first line that does not fit
///    ends them. A comment line of a list is paid with its first document.
/// 2. The sections of the rules and top files that match, in their order, each
///    while it fits in the room that is left. A section that does not fit is not
///    there, and a later one can fit. The comment line of the part is paid with
///    its first section. `sections` has the characters of each section, with its
///    header line and its empty line.
/// 3. The lines of headings, with the room that is left.
fn fit(
    found: &[Found],
    lines: &[(String, Option<String>)],
    sections: &[usize],
    room: usize,
) -> Fit {
    let mut used = 0;
    let mut open = [false; SEARCH_PARTS.len()];
    let mut listed = vec![false; found.len()];
    let mut with_headings = vec![false; found.len()];
    let mut dropped = 0;
    for (i, f) in found.iter().enumerate() {
        let comment = if open[f.part] {
            0
        } else {
            comment_line(SEARCH_PARTS[f.part]).chars().count()
        };
        let cost = comment + lines[i].0.chars().count();
        // The lines of the first list are never cut, also over the room (ADR
        // 0046, amendment of 2026-12-16).
        if f.part == PART_ALWAYS || (dropped == 0 && used + cost <= room) {
            used += cost;
            open[f.part] = true;
            listed[i] = true;
        } else {
            dropped += 1;
        }
    }
    let mut paid = false;
    let mut fits = vec![false; sections.len()];
    for (k, &chars) in sections.iter().enumerate() {
        let comment = if paid {
            0
        } else {
            comment_line(MATCH_NOTE).chars().count()
        };
        if used + comment + chars <= room {
            used += comment + chars;
            paid = true;
            fits[k] = true;
        }
    }
    for (i, (_, extra)) in lines.iter().enumerate() {
        let Some(extra) = extra else {
            continue;
        };
        let cost = extra.chars().count();
        if listed[i] && used + cost <= room {
            used += cost;
            with_headings[i] = true;
        } else {
            dropped += 1;
        }
    }
    Fit {
        listed,
        with_headings,
        sections: fits,
        dropped,
    }
}

/// The most characters of one term in the header of a search. The header shows
/// each longer term cut to this length, with `...` after it. With the limits
/// `rank::MAX_TERMS` and `rank::MAX_TERM_CHARS`, the echo of the terms has at
/// most `MAX_TERMS * (ECHO_TERM_CHARS + 3 + 1)` characters, with the spaces.
const ECHO_TERM_CHARS: usize = 40;

/// The terms for the header: separated by a space, each cut to
/// `ECHO_TERM_CHARS` characters. The header is not a list of the terms for the
/// rank: the JSON output has them.
fn echo_terms(terms: &[String]) -> String {
    let cut: Vec<String> = terms
        .iter()
        .map(|t| match t.char_indices().nth(ECHO_TERM_CHARS) {
            Some((i, _)) => format!("{}...", &t[..i]),
            None => t.clone(),
        })
        .collect();
    cut.join(" ")
}

fn comment_line(text: &str) -> String {
    format!("<!-- {text} -->\n")
}

/// The note for the query terms that the limit `rank::MAX_TERMS` removed.
fn ignored_terms_line(n: usize) -> String {
    let (terms, were) = if n == 1 {
        ("term", "was")
    } else {
        ("terms", "were")
    };
    comment_line(&format!(
        "{n} more {terms} of the query {were} not used (limit {})",
        crate::rank::MAX_TERMS
    ))
}

/// The note of a search for a `--query` with no term after the tokenizer: it is
/// empty, it has only spaces, or it has only terms that the rank drops. It is
/// also the value of the `--json` key `note`. A request with a target takes such
/// a query as no query, and it has no note: the digests of
/// `tests/context_layers.rs` pin that output.
const NO_TERMS: &str = "the query has no terms, so nothing was ranked";

fn dropped_line(n: usize) -> String {
    comment_line(&format!(
        "{n} more lines did not fit; raise --budget to see them"
    ))
}

/// `spec-dna context --query` with no target (ADR 0046): 5 lists of
/// documents. The output stays inside `budget`, except its first line, the notes
/// and the lines of the first list with their read lines, which are always
/// there.
///
/// The first list is in short when the full text of its documents is over the
/// share of `budget` (ADR 0053). Each of its items then has the read line of a
/// short entry. A part after the first list then has one section of each of its
/// documents that matches the query. A search has no title section and no other
/// part of a short entry.
pub fn search(
    c: &Corpus,
    places: &Places,
    query: &Query,
    budget: u32,
    include_inactive: bool,
    as_json: bool,
) -> String {
    let (found, other_area, first_hits, extra_hits) = find(c, places, query, include_inactive);
    // An exact piece that names a document of the search: the notes of an empty
    // search do not apply.
    let exact_found = query
        .exact
        .iter()
        .any(|&(d, _)| !places.other_area[d as usize]);
    // The first list is in short when its full text is over the share. A first
    // list that fits keeps the output of before ADR 0053.
    let first: Vec<u32> = found
        .iter()
        .filter(|f| f.part == PART_ALWAYS)
        .map(|f| f.doc)
        .collect();
    let over = first
        .iter()
        .map(|&d| first_tier_full(c, d, first_tier_of(c, d)))
        .fold(0u32, u32::saturating_add)
        > budget / RULE_SHARE;
    // The sections of the part of the rules and top files that match: the
    // header line, the text and an empty line, as `context` serves a section.
    let mut texts: HashMap<u32, String> = HashMap::new();
    let part_sections: Vec<(u32, usize, String)> = if over {
        first_hits
            .iter()
            .chain(&extra_hits)
            .map(|&(d, j)| {
                let doc = &c.docs[d as usize];
                let text = texts.entry(d).or_insert_with(|| read_doc(c, query.root, d));
                let section = format!(
                    "{}{}\n\n",
                    header(doc, j, first_tier_of(c, d).name()),
                    chunk_text(text, doc, j)
                );
                (d, j, section)
            })
            .collect()
    } else {
        Vec::new()
    };
    let section_chars: Vec<usize> = part_sections
        .iter()
        .map(|(_, _, t)| t.chars().count())
        .collect();
    let lines: Vec<(String, Option<String>)> = found
        .iter()
        .map(|f| {
            let d = &c.docs[f.doc as usize];
            let id = match f.chunk {
                Some(j) => section_id(d, j),
                None => d.id.clone(),
            };
            let mut line = format!(
                "- `{id}` {}, {} chars: {}{}\n",
                d.ty.name(),
                d.parsed.body_chars,
                title_of(d),
                inactive_note(c, d)
            );
            if over && f.part == PART_ALWAYS {
                line.push_str(&read_line(&d.id));
            }
            let names = if f.part == PART_ALWAYS {
                headings(d)
            } else {
                Vec::new()
            };
            let extra = (!names.is_empty()).then(|| format!("  sections: {}\n", names.join("; ")));
            (line, extra)
        })
        .collect();

    let terms = echo_terms(&query.terms);
    let head = |used: usize, tokens: usize| {
        format!(
            "<!-- spec-dna context {}: search (query: {terms}); {used} of {budget} characters; about {tokens} tokens (estimated); read with `spec-dna show <id>#<anchor>` -->\n",
            crate::adapters::VERSION
        )
    };
    let mut notes = String::new();
    if query.ignored > 0 {
        notes.push_str(&ignored_terms_line(query.ignored));
    }
    if query.terms.is_empty() && !exact_found {
        notes.push_str(&comment_line(NO_TERMS));
    }
    if found.iter().all(|f| f.part == PART_ALWAYS)
        && other_area == 0
        && part_sections.is_empty()
        && !exact_found
    {
        notes.push_str(&comment_line("no document matches the query"));
    }
    if let Some(g) = places.group.as_ref().filter(|_| other_area > 0) {
        notes.push_str(&comment_line(&format!(
            "group {g}: {other_area} {} of another area not served; name a document as target to serve it",
            if other_area == 1 { "document" } else { "documents" }
        )));
    }
    let max = budget as usize;
    let room = max.saturating_sub(head(max, max).chars().count() + notes.chars().count());
    let fit_with = |n: usize| {
        let mut fitted = fit(&found, &lines, &section_chars[..n], room);
        if fitted.dropped > 0 {
            let room = room.saturating_sub(dropped_line(2 * found.len()).chars().count());
            fitted = fit(&found, &lines, &section_chars[..n], room);
        }
        fitted
    };
    // The sections of 0.10.0 first. A section of an exact key gets a place only
    // when each line, each line of headings and each section of 0.10.0 keeps its
    // room.
    let base = section_chars.len().min(first_hits.len());
    let mut fitted = fit_with(base);
    for n in base + 1..=section_chars.len() {
        let more = fit_with(n);
        if more.listed == fitted.listed
            && more.with_headings == fitted.with_headings
            && more.dropped == fitted.dropped
            && more.sections[..n - 1] == fitted.sections[..]
            && more.sections[n - 1]
        {
            fitted = more;
        } else {
            break;
        }
    }
    let Fit {
        listed,
        with_headings,
        sections: in_part,
        dropped,
    } = fitted;

    // The part of the sections that match comes after the first list.
    let in_budget: Vec<&(u32, usize, String)> = part_sections
        .iter()
        .zip(&in_part)
        .filter_map(|(section, &fits)| fits.then_some(section))
        .collect();
    let part_text = |out: &mut String| {
        if !in_budget.is_empty() {
            out.push_str(&comment_line(MATCH_NOTE));
        }
        for (_, _, text) in &in_budget {
            out.push_str(text);
        }
    };
    let mut body = String::new();
    let mut open = None;
    let mut part_done = false;
    for (i, f) in found.iter().enumerate() {
        if !part_done && f.part != PART_ALWAYS {
            part_done = true;
            part_text(&mut body);
        }
        if !listed[i] {
            continue;
        }
        if open != Some(f.part) {
            open = Some(f.part);
            body.push_str(&comment_line(SEARCH_PARTS[f.part]));
        }
        body.push_str(&lines[i].0);
        if with_headings[i] {
            body.push_str(lines[i].1.as_deref().unwrap_or_default());
        }
    }
    if !part_done {
        part_text(&mut body);
    }
    body.push_str(&notes);
    if dropped > 0 {
        body.push_str(&dropped_line(dropped));
    }
    let used = body.chars().count();

    if !as_json {
        return format!("{}{body}", head(used, estimate_tokens(&body)));
    }
    let mut out = Obj::new()
        .str("version", crate::adapters::VERSION)
        .strs("entries", &[])
        .strs("paths", &[])
        .strs("query", &query.terms);
    if query.terms.is_empty() && !exact_found {
        out = out.str("note", NO_TERMS);
    }
    if query.ignored > 0 {
        out = out.num("ignored_terms", query.ignored);
    }
    out = out.num("budget", budget).num("used", used);
    for (k, key) in SEARCH_KEYS.iter().enumerate() {
        // The key `matched` comes after `always`, and only with a section.
        if k == 1 && !in_budget.is_empty() {
            let items = in_budget.iter().map(|(d, j, _)| {
                let doc = &c.docs[*d as usize];
                let ch = &doc.parsed.chunks[*j];
                Obj::new()
                    .str("id", &section_id(doc, *j))
                    .str("hash", &hex(&ch.hash))
                    .num("chars", ch.chars)
                    .str("text", chunk_text(&texts[d], doc, *j))
                    .end()
            });
            out = out.raw("matched", &json::array(items));
        }
        let items = found
            .iter()
            .enumerate()
            .filter(|(i, f)| listed[*i] && PART_KEY[f.part] == k)
            .map(|(i, f)| {
                let d = &c.docs[f.doc as usize];
                let mut o = Obj::new()
                    .str("id", &d.id)
                    .str("type", d.ty.name())
                    .str("title", title_of(d));
                if k > 0 || f.chunk.is_some() {
                    let anchor = f.chunk.map_or("", |j| d.parsed.chunks[j].anchor.as_str());
                    o = o.str("anchor", anchor);
                }
                o = o.num("chars", d.parsed.body_chars);
                if k == 0 {
                    let names = if with_headings[i] {
                        headings(d)
                    } else {
                        Vec::new()
                    };
                    o = o.strs("headings", &names);
                }
                // An inactive document has its status and its successors, with
                // and without `--include-inactive`.
                if d.is_inactive() {
                    let next: Vec<String> = successors(c, d)
                        .iter()
                        .map(|&s| c.docs[s as usize].id.clone())
                        .collect();
                    o = o.str("status", d.status_str()).strs("successors", &next);
                }
                o.end()
            });
        out = out.raw(key, &json::array(items));
    }
    let out = out.end();
    let tokens = estimate_tokens(&out);
    format!(
        "{}\n",
        out.replacen('{', &format!("{{\"estimated_tokens\":{tokens},"), 1)
    )
}

/// The evidence of a requirement for `show`: its key, its sources, its partial
/// tags, and the bind of each full tag as (`<path>:<line>`, bind, proof).
type ShownEvidence = (String, Vec<String>, Vec<String>, Vec<TagBind>);

/// The bind of one full tag: with no report read, the proof is `None`.
type TagBind = (
    String,
    crate::evidence::Bind,
    Option<crate::evidence::Proof>,
);

/// The binds of the full tags of requirement `r` of document `d`, in the order
/// of the tags. A tag that the reports bound keeps its bind. Else the bind is
/// the scan of its test file: the test under the tag, or the reason why it has
/// none (design 0.8.1, D82). `texts` caches the test files that it read.
fn tag_binds(
    c: &Corpus,
    root: &Path,
    texts: &mut HashMap<String, Option<String>>,
    d: u32,
    r: usize,
) -> Vec<TagBind> {
    let mut out = Vec::new();
    for cv in c.covers.iter().filter(|cv| !cv.partial) {
        let Res::Found(found, Some(key), true) = c.resolve(&cv.target) else {
            continue;
        };
        if found != d || c.docs[d as usize].req(&key) != Some(r) {
            continue;
        }
        let at = format!("{}:{}", cv.path, cv.line);
        match &cv.bind {
            Some(b) => out.push((at, b.clone(), cv.proof.clone())),
            None => {
                let text = texts.entry(cv.path.clone()).or_insert_with(|| {
                    std::fs::read(root.join(&cv.path))
                        .ok()
                        .map(|b| String::from_utf8_lossy(&b).into_owned())
                });
                let lines: Vec<&str> = text
                    .as_deref()
                    .map(|t| t.lines().collect())
                    .unwrap_or_default();
                let tag = (cv.line as usize).saturating_sub(1);
                out.push((
                    at,
                    crate::evidence::scan_bind(&lines, tag, cv.case.as_deref()),
                    None,
                ));
            }
        }
    }
    out
}

/// `spec-dna show` gives a document, a section with its subsections, or one
/// requirement.
pub fn show(c: &Corpus, root: &Path, d: u32, frag: Option<&str>, as_json: bool) -> String {
    let doc = &c.docs[d as usize];
    let text = std::fs::read(root.join(&doc.path))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let chunks = &doc.parsed.chunks;
    let (kind, items): (&str, Vec<(String, String, u32, String)>) = match frag {
        Some(f) if doc.req(f).is_some() && !chunks.iter().any(|ch| ch.anchor == f) => {
            let r = &doc.parsed.reqs[doc.req(f).unwrap()];
            let body = text
                .get(r.start as usize..r.end as usize)
                .unwrap_or("")
                .trim_end()
                .to_string();
            (
                "requirement",
                vec![(format!("{}#{}", doc.id, r.key), hex(&r.hash), r.line, body)],
            )
        }
        _ => {
            let range: Vec<usize> =
                match frag.and_then(|f| chunks.iter().position(|ch| ch.anchor == f)) {
                    Some(s) => {
                        let lvl = chunks[s].level;
                        std::iter::once(s)
                            .chain((s + 1..chunks.len()).take_while(|&j| chunks[j].level > lvl))
                            .collect()
                    }
                    None => (0..chunks.len()).collect(),
                };
            let items = range
                .into_iter()
                .map(|j| {
                    (
                        section_id(doc, j),
                        hex(&chunks[j].hash),
                        chunks[j].line,
                        chunk_text(&text, doc, j).to_string(),
                    )
                })
                .collect();
            (
                if frag.is_some() {
                    "section"
                } else {
                    "document"
                },
                items,
            )
        }
    };
    // The recognized requirements. They show a reader whether spec-dna found
    // each requirement of a legacy syntax.
    let keys: Vec<String> = doc
        .reqs
        .iter()
        .map(|&r| doc.parsed.reqs[r].key.clone())
        .collect();
    // The evidence of the requirement, or of each requirement of the
    // document.
    let (ev, _) = crate::evidence::Evidence::build(c);
    let shown_reqs: Vec<usize> = match kind {
        "requirement" => frag.and_then(|f| doc.req(f)).into_iter().collect(),
        "document" => doc.reqs.clone(),
        _ => Vec::new(),
    };
    // The full evidence, and the partial `covers:` tags apart from it. Each full
    // tag has its bind: the test under it, and with a report, its result.
    let mut texts: HashMap<String, Option<String>> = HashMap::new();
    let evidence: Vec<ShownEvidence> = shown_reqs
        .iter()
        .map(|&r| {
            (
                doc.parsed.reqs[r].key.clone(),
                ev.of(d, doc, r),
                ev.partial_of(d, r).to_vec(),
                tag_binds(c, root, &mut texts, d, r),
            )
        })
        .collect();
    if as_json {
        let units = items.iter().map(|(id, h, line, t)| {
            Obj::new()
                .str("id", id)
                .str("hash", h)
                .num("line", line)
                .str("text", t)
                .end()
        });
        return format!(
            "{}\n",
            Obj::new()
                .str("doc", &doc.id)
                .str("path", &doc.path)
                .str("type", doc.ty.name())
                .opt_str("status", doc.status.as_deref())
                .opt_str("owner", doc.owner.as_deref())
                .str("kind", kind)
                .strs("requirements", &keys)
                .raw(
                    "evidence",
                    &json::array(evidence.iter().map(|(k, v, p, binds)| {
                        Obj::new()
                            .str("key", k)
                            .strs("sources", v)
                            .strs("partial", p)
                            .raw(
                                "binds",
                                &json::array(binds.iter().map(|(at, b, proof)| {
                                    crate::evidence::bind_object(Obj::new(), at, b, proof.as_ref())
                                })),
                            )
                            .end()
                    }),),
                )
                .raw("units", &json::array(units))
                .end()
        );
    }
    let status = doc
        .status
        .as_deref()
        .map(|s| format!("/{s}"))
        .unwrap_or_default();
    let mut out = String::new();
    if kind == "document" && doc.ty.has_requirements() {
        out.push_str(&format!(
            "<!-- {}: {} requirements -->\n",
            doc.id,
            keys.len()
        ));
    }
    for (id, h, _, t) in items {
        out.push_str(&format!(
            "<!-- {id} h:{h} {}{status} {} -->\n{t}\n\n",
            doc.ty.name(),
            doc.path
        ));
    }
    if !evidence.is_empty() {
        out.push_str("<!-- evidence -->\n");
        for (k, v, p, binds) in &evidence {
            // A full tag has the bracket of its bind. A `verified-by` source has none.
            let bracket = |source: &String| match binds.iter().find(|(at, ..)| at == source) {
                Some((_, b, proof)) => {
                    format!("{source} {}", crate::evidence::bracket(b, proof.as_ref()))
                }
                None => source.clone(),
            };
            let mut v = if v.is_empty() {
                "none".to_string()
            } else {
                v.iter().map(bracket).collect::<Vec<_>>().join(", ")
            };
            if !p.is_empty() {
                v.push_str(&format!("; partial: {}", p.join(", ")));
            }
            out.push_str(&format!("- {}#{k}: {v}\n", doc.id));
        }
    }
    format!("{}\n", out.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes(line: u32, headings: Option<u32>, title: Option<u32>, full: u32) -> EntrySizes {
        EntrySizes {
            line,
            headings,
            title,
            full,
            chunkless: false,
            read: 0,
            hits: Vec::new(),
        }
    }

    fn short(headings: bool, title: bool) -> Form {
        Form::Short { headings, title }
    }

    #[test]
    fn a_tier_that_fits_in_the_share_is_in_full() {
        let docs = [
            sizes(50, Some(40), Some(100), 300),
            sizes(50, None, None, 200),
        ];
        let p = pack_first_tier(&docs, 500);
        assert!(p.fits);
        assert_eq!(p.forms, [Form::Full, Form::Full]);
        assert_eq!(p.used, 500);
    }

    #[test]
    fn the_lines_are_never_cut_also_over_the_share() {
        let docs = [
            sizes(50, Some(40), Some(100), 900),
            sizes(60, None, None, 900),
        ];
        let p = pack_first_tier(&docs, 0);
        assert!(!p.fits);
        assert_eq!(p.forms, [short(false, false), short(false, false)]);
        assert_eq!(p.used, 110);
        let p = pack_first_tier(&docs, 100);
        assert_eq!(p.forms, [short(false, false), short(false, false)]);
        assert_eq!(p.used, 110);
    }

    #[test]
    fn a_part_that_does_not_fit_leaves_room_for_a_later_part() {
        // The headings of the first document do not fit, those of the second do.
        let docs = [
            sizes(10, Some(100), None, 900),
            sizes(10, Some(20), None, 900),
        ];
        let p = pack_first_tier(&docs, 60);
        assert_eq!(p.forms, [short(false, false), short(true, false)]);
        assert_eq!(p.used, 40);
    }

    #[test]
    fn the_steps_go_in_order_so_the_titles_wait_for_all_headings() {
        let docs = [
            sizes(10, Some(10), Some(50), 900),
            sizes(10, Some(10), Some(50), 900),
        ];
        // 20 for the lines, 20 for the headings: 20 left, no title fits.
        let p = pack_first_tier(&docs, 40);
        assert_eq!(p.forms, [short(true, false), short(true, false)]);
        assert_eq!(p.used, 40);
    }

    #[test]
    fn a_document_in_full_costs_its_full_text_less_the_parts_of_its_entry() {
        let docs = [
            sizes(10, Some(10), Some(30), 60),
            sizes(10, Some(10), Some(30), 900),
        ];
        // Lines 20, headings 40, titles 100. In full, the first document costs
        // 60 and gives back its parts of 50: the sum is 110. It needs a share of
        // 110.
        let p = pack_first_tier(&docs, 200);
        assert_eq!(p.forms[0], Form::Full);
        assert_eq!(p.forms[1], short(true, true));
        assert_eq!(p.used, 60 + 10 + 10 + 30);
        let p = pack_first_tier(&docs, 109);
        assert_eq!(p.forms[0], short(true, true));
    }

    #[test]
    fn a_document_with_no_section_is_a_line_also_when_the_tier_fits() {
        let mut empty = sizes(30, None, None, 0);
        empty.chunkless = true;
        let docs = [sizes(50, None, None, 100), empty];
        let p = pack_first_tier(&docs, 1000);
        assert!(p.fits);
        assert_eq!(p.forms, [Form::Full, short(false, false)]);
        assert_eq!(p.used, 130);
        // It stays a line over the share too: step 4 gives it no full text.
        let p = pack_first_tier(&docs, 10);
        assert_eq!(p.forms, [short(false, false), short(false, false)]);
    }

    #[test]
    fn the_result_does_not_depend_on_the_share_value_of_the_build() {
        // The function reads the share it gets, never `RULE_SHARE`.
        let docs = [sizes(10, Some(10), Some(30), 500)];
        for share in [2000, 2666, 4000] {
            assert!(pack_first_tier(&docs, share).fits);
        }
        assert!(!pack_first_tier(&docs, 499).fits);
    }

    /// The sizes of a document with a read line of `read` characters and the
    /// sections that match.
    fn matching(mut e: EntrySizes, read: u32, hits: &[(usize, f64, u32, bool)]) -> EntrySizes {
        e.read = read;
        e.hits = hits
            .iter()
            .map(|&(chunk, score, cost, is_title)| Hit {
                chunk,
                score,
                cost,
                is_title,
            })
            .collect();
        e
    }

    #[test]
    fn the_read_line_is_in_step_1_and_never_cut() {
        let docs = [
            matching(sizes(50, Some(40), Some(100), 900), 30, &[]),
            matching(sizes(60, None, None, 900), 30, &[]),
        ];
        let p = pack_first_tier(&docs, 0);
        assert_eq!(p.forms, [short(false, false), short(false, false)]);
        assert_eq!(p.used, 50 + 30 + 60 + 30);
        // A tier that fits has no read line, and its `used` does not count it.
        let p = pack_first_tier(&docs, 5000);
        assert!(p.fits);
        assert_eq!(p.used, 1800);
    }

    #[test]
    fn the_read_line_quotes_only_an_id_that_needs_it() {
        // An id of only `A-Za-z0-9._/#:@+-` keeps the line of before, also the 4
        // shapes that `show` cannot find.
        for id in [
            "rules/a",
            "a:b",
            "-lead",
            "rules/a#b",
            "rules/x@abcdef12",
            "a+b.c_d",
        ] {
            assert_eq!(
                read_line(id),
                format!("  not the text: read it with `spec-dna show {id}`\n")
            );
        }
        assert_eq!(
            read_line("a b"),
            "  not the text: read it with `spec-dna show 'a b'`\n"
        );
        assert_eq!(
            read_line("a`b"),
            "  not the text: read it with ``spec-dna show 'a`b'``\n"
        );
        assert_eq!(
            read_line("a``b`"),
            "  not the text: read it with ```spec-dna show 'a``b`'```\n"
        );
        assert_eq!(
            read_line("a'b"),
            "  not the text: read it with `spec-dna show 'a'\\''b'`\n"
        );
        assert_eq!(
            read_line("é"),
            "  not the text: read it with `spec-dna show 'é'`\n"
        );
        // The empty id is 1 empty argument.
        assert_eq!(
            read_line(""),
            "  not the text: read it with `spec-dna show ''`\n"
        );
    }

    #[test]
    fn a_document_with_no_section_has_no_read_line_inside_the_share() {
        let mut empty = matching(sizes(30, None, None, 0), 20, &[]);
        empty.chunkless = true;
        let docs = [sizes(50, None, None, 100), empty];
        assert_eq!(pack_first_tier(&docs, 1000).used, 130);
        // Over the share it is a short entry like the others, with a read line.
        assert_eq!(pack_first_tier(&docs, 10).used, 50 + 30 + 20);
    }

    #[test]
    fn step_2_puts_the_best_score_first_and_the_others_in_the_order_of_the_input() {
        let docs = [
            matching(sizes(10, None, None, 900), 5, &[]),
            matching(sizes(10, None, None, 900), 5, &[(1, 1.0, 100, false)]),
            matching(sizes(10, None, None, 900), 5, &[]),
            matching(sizes(10, None, None, 900), 5, &[(2, 3.0, 100, false)]),
        ];
        let p = pack_first_tier(&docs, 400);
        assert_eq!(p.order, [3, 1, 0, 2]);
        assert_eq!(p.matched, [vec![], vec![0], vec![], vec![0]]);
        assert_eq!(p.used, 4 * 15 + 200);
    }

    #[test]
    fn step_2_takes_a_small_matching_document_in_full() {
        // The full text of the first document, 80, fits in the room that is
        // left of the share after the lines. It costs its full text less its
        // id line and read line.
        let docs = [
            matching(sizes(10, None, None, 80), 5, &[(0, 2.0, 40, false)]),
            matching(sizes(10, None, None, 900), 5, &[]),
        ];
        let p = pack_first_tier(&docs, 120);
        assert_eq!(p.forms[0], Form::Full);
        assert_eq!(p.matched[0], Vec::<usize>::new());
        assert_eq!(p.order, [1]);
        assert_eq!(p.used, 80 + 15);
    }

    #[test]
    fn step_2_takes_the_sections_by_score_and_skips_one_that_does_not_fit() {
        // The best section of 70 does not fit. A later one of 20 fits, and the
        // order of the sections is the score.
        let docs = [matching(
            sizes(10, Some(5), None, 900),
            5,
            &[
                (1, 1.0, 20, false),
                (2, 9.0, 70, false),
                (3, 2.0, 30, false),
                (4, 2.0, 25, false),
            ],
        )];
        let p = pack_first_tier(&docs, 80);
        // 15 for the entry. The section of 70 has the best score, but 15 + 70 is
        // over 80. The 2 sections with the score 2.0 come in the order of the
        // document: 30 and 25. The section of 20 then does not fit: 70 + 20 is
        // over 80. The line of headings takes the 5 that are left.
        let chunks: Vec<usize> = p.matched[0]
            .iter()
            .map(|&h| docs[0].hits[h].chunk)
            .collect();
        assert_eq!(chunks, [3, 4]);
        assert_eq!(p.used, 15 + 30 + 25 + 5);
    }

    #[test]
    fn step_2_never_passes_the_share_and_a_title_that_it_took_is_not_in_step_4() {
        let docs = [
            matching(
                sizes(10, Some(10), Some(40), 900),
                5,
                &[(0, 5.0, 40, true), (1, 4.0, 40, false)],
            ),
            matching(sizes(10, Some(10), Some(40), 900), 5, &[]),
        ];
        let p = pack_first_tier(&docs, 120);
        // Lines 30, then the title section of the first document (40) and the
        // section after it (40): 110. The headings take 10 more: 120. No title
        // fits for the second document.
        assert_eq!(p.matched[0], [0, 1]);
        assert_eq!(p.forms[0], short(true, false));
        assert_eq!(p.forms[1], short(false, false));
        assert_eq!(p.used, 120);
    }

    #[test]
    fn step_5_costs_the_full_text_less_the_sections_of_step_2() {
        let docs = [matching(
            sizes(10, Some(10), Some(30), 100),
            5,
            &[(0, 1.0, 30, false)],
        )];
        // The full text, 100, is one over the share of 99. The entry has all its
        // parts, and the full text costs 100 less them: 100 again.
        let p = pack_first_tier(&docs, 99);
        assert_eq!(p.forms[0], short(true, true));
        let docs = [
            matching(sizes(10, Some(10), Some(30), 100), 5, &[]),
            matching(sizes(10, None, None, 90), 5, &[(0, 1.0, 30, false)]),
        ];
        // The second document matches, its full text, 90, fits at step 2: 30 +
        // 75 = 105 <= 110.
        let p = pack_first_tier(&docs, 110);
        assert_eq!(p.forms[1], Form::Full);
        assert_eq!(p.order, [0]);
    }

    #[test]
    fn a_tier_that_fits_ignores_the_sections_that_match() {
        let docs = [matching(
            sizes(10, None, None, 50),
            5,
            &[(0, 1.0, 30, false)],
        )];
        let p = pack_first_tier(&docs, 100);
        assert!(p.fits);
        assert_eq!(p.matched, [Vec::<usize>::new()]);
        assert!(p.order.is_empty());
    }

    #[test]
    fn cut_to_counts_characters_and_adds_dots() {
        assert_eq!(cut_to("abc", 3), "abc");
        assert_eq!(cut_to("abcd", 3), "abc...");
        assert_eq!(
            cut_to("\u{e9}\u{e9}\u{e9}\u{e9}", 3),
            "\u{e9}\u{e9}\u{e9}..."
        );
    }

    #[test]
    fn the_headings_are_those_of_the_smallest_level_below_the_title() {
        let text = "intro\n\n# Title\n\ntext\n\n### Deep\n\nx\n\n## One\n\nx\n\n### Two\n\nx\n\n## Three\n\nx\n";
        let chunks = crate::parse::parse(text).chunks;
        assert_eq!(top_headings(&chunks), ["One", "Three"]);
        let text = "# Title\n\ntext\n";
        assert!(top_headings(&crate::parse::parse(text).chunks).is_empty());
        let text = "## Only\n\nx\n\n### Sub\n\nx\n";
        assert_eq!(top_headings(&crate::parse::parse(text).chunks), ["Only"]);
    }

    #[test]
    fn the_title_section_needs_text_below_the_title() {
        let title = |text: &str| {
            let chunks = crate::parse::parse(text).chunks;
            title_with_text(&chunks, || Some(text.to_string()))
        };
        assert_eq!(title("# Title\n\n## One\n\nx\n"), None);
        assert_eq!(title("# Title\n\nA text.\n\n## One\n\nx\n"), Some(0));
        assert_eq!(title("## One\n\nx\n"), None);
        // The markup of a title does not make a text below it.
        for heading in [
            "# Title with `code`",
            "# A [link](https://example.org/a)",
            "# Some **bold** words",
            "# Closing hashes ##",
            "Setext title\n============",
        ] {
            assert_eq!(
                title(&format!("{heading}\n\n## One\n\nx\n")),
                None,
                "{heading}"
            );
            assert_eq!(
                title(&format!("{heading}\n\nText.\n\n## One\n\nx\n")),
                Some(0),
                "{heading}"
            );
        }
        // A title over 2 lines, a comment line and a rule line are no text.
        assert_eq!(title("T one\nT two\n===\n\n## One\n\nx\n"), None);
        assert_eq!(
            title("T one\nT two\n===\n\nText.\n\n## One\n\nx\n"),
            Some(0)
        );
        assert_eq!(title("# T\n\n<!-- x -->\n\n## One\n\nx\n"), None);
        assert_eq!(title("# T\n\n---\n\n## One\n\nx\n"), None);
        assert_eq!(title("# T\n\n<!-- x\ny -->\n\n## One\n\nx\n"), Some(0));
        // With no text of the document, the section counts as text.
        let chunks = crate::parse::parse("# Title `x`\n\n## One\n\nx\n").chunks;
        assert_eq!(title_with_text(&chunks, || None), Some(0));
    }
}
