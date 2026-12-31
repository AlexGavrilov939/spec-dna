//! `spec-dna check` applies the controls of ADR 0001 to one tree. It also
//! checks the transitions between the base tree and the head tree, and it
//! applies the gate against the base.

use crate::change;
use crate::config::{ChangePolicy, Config, Evals, Profile, Setting};
use crate::diag::{Code, Diag, Severity};
use crate::evals;
use crate::evidence::{
    By, Evidence, OWED_REASONS, RunnerSetting, Why, is_owed_reason, needs_evidence,
};
use crate::hash::hex;
use crate::layer::Keep;
use crate::lifecycle::BranchWays;
use crate::lint::Phrases;
use crate::model::{Corpus, Doc, DocType, LinkRes, Res, canonical};
use crate::parse::{FLAG_BCP14, FLAG_REQUIREMENT, FLAG_STATUS_WORD, RefKind, Req};
use crate::renames::{Renames, without_headings};
use crate::repo::Snapshot;
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

pub(crate) fn diag(
    d: &Doc,
    line: u32,
    code: Code,
    target: impl Into<String>,
    message: impl Into<String>,
) -> Diag {
    Diag {
        path: d.path.clone(),
        line,
        code,
        doc: d.id.clone(),
        target: target.into(),
        message: message.into(),
        severity: code.severity(),
    }
}

/// The 2 fixes of SD621 that name a setting of a runner, which removes each
/// weak link of the tag. A line of SD621 ends with its fix, and no other fix
/// ends with one of these texts.
const FIX_TEST_PATH: &str = "make the runner write the path of the test file (jest-junit: `addFileAttribute: \"true\"`; Vitest: the default `classname`)";
const FIX_IMPORT_PATH: &str =
    "make gotestsum write the import path (the default `--junitfile-testcase-classname=full`)";

/// The level of one diagnostic, or `None` when it is off. It is the severity
/// of its code in the profile and the rules of its root (`Config::severity`).
/// One code has 2 levels (ADR 0017, the amendment of 2026-11-27): in `strict`,
/// with no rule for SD621 or for its group, a line of SD621 is an error only
/// where its fix names a setting, and else a warning.
pub fn level(config: &Config, d: &Diag) -> Option<Severity> {
    let root = config.root_of(&d.path);
    if d.code == Code::CaseBoundByName
        && config.setting(d.code, root) == Setting::Default(Profile::Strict)
    {
        let fixable = [FIX_TEST_PATH, FIX_IMPORT_PATH]
            .iter()
            .any(|fix| d.message.ends_with(fix));
        return Some(if fixable {
            Severity::Error
        } else {
            Severity::Warning
        });
    }
    config.severity(d.code, root)
}

/// Sets the severity of each diagnostic (`level`), and removes the diagnostics
/// that are off.
pub fn apply_severity(config: &Config, diags: Vec<Diag>) -> Vec<Diag> {
    diags
        .into_iter()
        .filter_map(|mut d| {
            d.severity = level(config, &d)?;
            Some(d)
        })
        .collect()
}

/// Returns every diagnostic of one tree, with the severities of the
/// configuration.
pub fn diagnose(config: &Config, c: &Corpus) -> Vec<Diag> {
    diagnose_against(config, c, None)
}

/// Like `diagnose`. `base` is the tree that the gate compares with. The
/// lifecycle checks of one tree use it to find a delta line that the head
/// already applies (`lifecycle::tree_checks`).
pub fn diagnose_against(config: &Config, c: &Corpus, base: Option<&Corpus>) -> Vec<Diag> {
    let (ev, mut out) = Evidence::build(c);
    // SD623 reads the binds of the reports, so it runs only with `--reports`.
    if !config.is_off(Code::TagAboveGroup) {
        out.extend(crate::evidence::group_tag_diags(c));
    }
    // SD626 reads the binds too, so it runs only with `--reports`.
    if !config.is_off(Code::TagFileWithoutReport) {
        out.extend(crate::evidence::tag_file_diags(c));
    }
    let layers = doc_layers(config, c);
    let facts = Facts::build(config, c, &ev, &layers);
    let per_doc = crate::repo::par_map(&c.docs, |d| doc_diags(config, c, d, &facts));
    out.extend(per_doc.into_iter().flatten());

    // Duplicate ids and aliases.
    for (name, docs) in &c.lookup {
        if docs.len() > 1 {
            for &i in docs {
                let d = &c.docs[i as usize];
                let others: Vec<&str> = docs
                    .iter()
                    .filter(|&&j| j != i)
                    .map(|&j| c.docs[j as usize].path.as_str())
                    .collect();
                out.push(diag(
                    d,
                    1,
                    Code::DuplicateId,
                    name.clone(),
                    format!("`{name}` also names {}", others.join(", ")),
                ));
            }
        }
    }
    // Supersede cycles.
    let edges: Vec<Vec<u32>> = c
        .docs
        .iter()
        .map(|d| {
            d.supersedes
                .iter()
                .filter_map(|(s, _)| found(c.resolve(s)))
                .collect()
        })
        .collect();
    for (i, d) in c.docs.iter().enumerate() {
        if reaches(&edges, i as u32, i as u32) {
            out.push(diag(
                d,
                1,
                Code::SupersedeCycle,
                "",
                "the `supersedes` chain from this document returns to it",
            ));
        }
    }
    // The pointers of `conventions` must name a document or a section.
    for (t, ptrs) in config.conventions.iter().enumerate() {
        for p in ptrs {
            if crate::context::resolve_pointer(c, p).is_none() {
                let ty = DocType::ALL[t].name();
                out.push(Diag {
                    path: crate::config::FILE_NAME.to_string(),
                    line: 1,
                    code: Code::ConventionUnresolved,
                    doc: crate::config::FILE_NAME.to_string(),
                    target: p.clone(),
                    message: format!(
                        "`conventions.{ty}` points to `{p}`, which names no document, file or section"
                    ),
                    severity: Code::ConventionUnresolved.severity(),
                });
            }
        }
    }
    out.extend(rollup_diags(config, c, base));
    let mut out = apply_severity(config, out);
    // SD612 skips a reference that SD611 or SD901 reports in this run, so it
    // reads the diagnostics after their severity.
    let into_change = links_into_changes(config, c, &out);
    out.extend(apply_severity(config, into_change));
    out.extend(layer_limits(config, c, &layers));
    out.extend(always_layer_empty(config, c));
    out.extend(crate::lifecycle::tree_checks(config, c, base, &layers));
    out.sort();
    out
}

/// The codes of the roll-up (design 0.8.0, D52): SD641 to SD644 for each
/// summary, and each `system` or `product` document with `rests-on`, and SD645
/// against `base`. The tree has the pins, so the gate sees a second stale pin of
/// one document as new: each finding names its pin as its target. The caller
/// applies the severity. A tree with no such document gives nothing.
fn rollup_diags(config: &Config, c: &Corpus, base: Option<&Corpus>) -> Vec<Diag> {
    use crate::rollup::Kind;
    const CODES: [Code; 9] = [
        Code::SummaryNoPin,
        Code::SummaryAppliesToUnmatched,
        Code::SummaryStale,
        Code::SummaryIncomplete,
        Code::PinInvalid,
        Code::SummaryNoArea,
        Code::SummaryRepinned,
        Code::SummaryNoteChanged,
        Code::SummaryRestsOnNothing,
    ];
    if CODES.iter().all(|code| config.is_off(*code)) {
        return Vec::new();
    }
    let roll = crate::rollup::Rollup::build(config, c);
    let keyed = config.layers.rollup_keyed();
    let sources = config
        .layers
        .rollup_sources()
        .into_iter()
        .map(|i| format!("`{}`", config.layers.layers()[i].name))
        .collect::<Vec<_>>()
        .join(", ");
    let sources = if sources.is_empty() {
        "none".to_string()
    } else {
        sources
    };
    let mut out: Vec<Diag> = roll
        .all()
        .into_iter()
        .map(|(i, f)| {
            // The base tells the type of a removed target (design 0.8.1, D84).
            let mut f = f;
            if base.is_some_and(|b| crate::rollup::removed_note_in(config, b, &f)) {
                f.kind = Kind::Note;
                f.message = f
                    .message
                    .replacen("the target was removed", "the note was removed", 1);
            }
            let code = match f.kind {
                Kind::Stale => Code::SummaryStale,
                Kind::Incomplete => Code::SummaryIncomplete,
                Kind::Invalid => Code::PinInvalid,
                Kind::NoArea => Code::SummaryNoArea,
                Kind::Note => Code::SummaryNoteChanged,
                Kind::RestsOnNothing => Code::SummaryRestsOnNothing,
                Kind::NoPin => Code::SummaryNoPin,
            };
            // With the key `rolls-up`, the message ends with the source layers,
            // and the fix of the code names them (design 0.8.1, D84).
            let message = if keyed
                && matches!(
                    code,
                    Code::SummaryIncomplete | Code::PinInvalid | Code::SummaryNoArea
                ) {
                format!("{} {}{})", f.message, crate::diag::ROLLUP_KEY_MARK, sources)
            } else {
                f.message
            };
            diag(&c.docs[i as usize], f.line, code, f.target, message)
        })
        .collect();
    out.extend(applies_to_diags(config, c));
    if let Some(base) = base {
        for i in crate::rollup::repinned(c, base) {
            let d = &c.docs[i as usize];
            let line = d
                .rests_on
                .as_ref()
                .and_then(|p| p.first())
                .map_or(1, |p| p.1);
            let message = if d.rests_on.is_none() && d.ty != DocType::Summary {
                format!(
                    "`{}` lost its field `rests-on` against the base and its text did not: the document is no roll-up document now, and its pins no longer stand for its text; check that this is right",
                    d.id
                )
            } else {
                format!(
                    "the pins of `{}` changed against the base and its text did not: a claim that the text still holds (`spec-dna refresh {0} --holds`); check that it does",
                    d.id
                )
            };
            out.push(diag(d, line, Code::SummaryRepinned, "", message));
        }
    }
    out
}

/// SD648: each entry of `applies-to` of a summary that is no repository path,
/// or that matches no file of the tree (ADR 0035, amendment of 2026-11-29).
/// `context` serves a summary for the paths that its `applies-to` matches, so
/// such an entry has no effect. A plain value is a file or a folder, and a glob
/// matches the whole path (`glob::matches_scope`).
fn applies_to_diags(config: &Config, c: &Corpus) -> Vec<Diag> {
    if config.is_off(Code::SummaryAppliesToUnmatched) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for d in &c.docs {
        if d.ty != DocType::Summary || d.moved_to.is_some() || d.type_failed {
            continue;
        }
        for entry in &d.applies_to {
            let shape = entry.trim();
            let form = crate::glob::path_problem(shape);
            let message = match form {
                Some(why) => format!(
                    "`applies-to` entry `{entry}` of `{}` is no path of the repository: {why}, so `context` never serves this summary for it",
                    d.id
                ),
                None if c.files.iter().any(|f| crate::glob::matches_scope(shape, f)) => continue,
                None => format!(
                    "`applies-to` entry `{entry}` of `{}` matches no file of the tree, so `context` never serves this summary for it",
                    d.id
                ),
            };
            out.push(diag(
                d,
                1,
                Code::SummaryAppliesToUnmatched,
                entry.clone(),
                message,
            ));
        }
    }
    out
}

/// SD926: each item of `[change] approvers` that is the address of an agent or
/// a bot. The command `check` compares the findings of the head with the
/// findings of the base configuration, so an item is new when the base does
/// not list it. The caller applies the severity (`apply_severity`).
pub fn approver_agents(config: &Config) -> Vec<Diag> {
    config
        .change_approvers
        .iter()
        .filter(|a| crate::config::is_agent_address(a))
        .map(|a| Diag {
            path: crate::config::FILE_NAME.to_string(),
            line: config.change_approvers_line,
            code: Code::ApproverAgent,
            doc: crate::config::FILE_NAME.to_string(),
            target: a.clone(),
            message: format!(
                "`[change] approvers` lists `{a}`, the address of an agent or a bot; a commit of this author can come from an agent, so it proves no approval of a person"
            ),
            severity: Code::ApproverAgent.severity(),
        })
        .collect()
}

/// SD612: a reference from a document outside the folder of a change into the
/// folder, that step 0 of `finish` stops on. The references and the exceptions
/// are those of step 0 (`finish::refs_into`). `reported` has the diagnostics of
/// the run after their severity. A reference that SD611 or SD901 reports (the
/// same document, line and target) gives no SD612, so one reference gives
/// one warning. When SD901 is off, SD612 reports the reference.
fn links_into_changes(config: &Config, c: &Corpus, reported: &[Diag]) -> Vec<Diag> {
    let changes = crate::change::collect(c);
    let folders: Vec<&str> = changes
        .iter()
        .filter(|ch| crate::finish::valid_slug(&ch.slug))
        .map(|ch| ch.dir.as_str())
        .collect();
    if folders.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<Diag> = Vec::new();
    for r in crate::finish::refs_into(config, c, &folders) {
        let d = &c.docs[r.doc as usize];
        if let Some(to) = r.to {
            let id = &c.docs[to as usize].id;
            if reported.iter().any(|x| {
                matches!(x.code, Code::DecisionLinksChange | Code::LinkDirection)
                    && x.path == d.path
                    && x.line == r.line
                    && x.target == *id
            }) {
                continue;
            }
        }
        let folder = folders[r.folder];
        let slug = folder.rsplit('/').next().unwrap_or(folder);
        let new = diag(
            d,
            r.line,
            Code::LinkIntoChange,
            r.target.clone(),
            format!(
                "`{}` names the folder `{folder}` of the change `{slug}`, and `finish {slug}` stops on it; name the change as plain text",
                r.target
            ),
        );
        if !out.contains(&new) {
            out.push(new);
        }
    }
    out
}

/// The layer of each document, as `layer list` shows it. A document with no
/// valid type is in no layer (D12).
pub(crate) fn doc_layers(config: &Config, c: &Corpus) -> Vec<Option<usize>> {
    c.docs.iter().map(|d| doc_layer(config, d)).collect()
}

/// The layer of one document (see `doc_layers`).
pub(crate) fn doc_layer(config: &Config, d: &Doc) -> Option<usize> {
    if d.has_layer() {
        config.layers.layer_of(rel_in_root(config, d), d.ty)
    } else {
        None
    }
}

/// The path of a document relative to its root. `config` is the configuration
/// that read the document. A root that moved gives the full path.
fn rel_in_root<'a>(config: &'a Config, d: &'a Doc) -> &'a str {
    config
        .roots
        .get(d.root)
        .filter(|r| d.path.starts_with(&format!("{}/", r.path)) || r.path.is_empty())
        .map_or(d.path.as_str(), |r| r.rel(&d.path))
}

/// SD902: a layer with more documents than `max-docs`, or more body
/// characters than `max-chars`. The documents of all roots count. A stub and a
/// generated index do not count. The diagnostic is on `spec-dna.toml`, as
/// SD106 is, so the rules and the profile of a root do not apply (D20).
fn layer_limits(config: &Config, c: &Corpus, layers: &[Option<usize>]) -> Vec<Diag> {
    let Some(severity) = config.severity(Code::LayerLimit, None) else {
        return Vec::new();
    };
    let graph = config.layers.layers();
    if graph
        .iter()
        .all(|l| l.max_docs.is_none() && l.max_chars.is_none())
    {
        return Vec::new();
    }
    let mut count = vec![(0u64, 0u64); graph.len()];
    for (d, l) in c.docs.iter().zip(layers) {
        if let Some(l) = l
            && d.moved_to.is_none()
            && d.generated.is_none()
        {
            count[*l].0 += 1;
            count[*l].1 += u64::from(d.parsed.body_chars);
        }
    }
    let mut out = Vec::new();
    for (l, &(docs, chars)) in graph.iter().zip(&count) {
        for (key, n, max, what) in [
            ("max-docs", docs, l.max_docs, "documents"),
            ("max-chars", chars, l.max_chars, "body characters"),
        ] {
            if let Some(max) = max
                && n > u64::from(max)
            {
                out.push(Diag {
                    path: crate::config::FILE_NAME.to_string(),
                    line: 1,
                    code: Code::LayerLimit,
                    doc: crate::config::FILE_NAME.to_string(),
                    target: format!("{}:{key}", l.name),
                    message: format!(
                        "layer `{}` has {n} {what}, more than `{key} = {max}`",
                        l.name
                    ),
                    severity,
                });
            }
        }
    }
    out
}

/// SD907: a project of 30 documents or more, the limit of the default graph,
/// with no document that `context` serves to each target (ADR 0045,
/// "SD907"). It counts documents as SD902 does, and the served documents as the
/// first tier of `context` does. The diagnostic is on `spec-dna.toml`, so the
/// rules and the profile of a root do not apply.
fn always_layer_empty(config: &Config, c: &Corpus) -> Option<Diag> {
    let severity = config.severity(Code::AlwaysLayerEmpty, None)?;
    let documents = crate::adopt::documents(c);
    if documents < crate::init::SMALL_LIMIT
        || !crate::context::always_served(c, &crate::context::Places::new(c, config)).is_empty()
    {
        return None;
    }
    Some(Diag {
        path: crate::config::FILE_NAME.to_string(),
        line: 1,
        code: Code::AlwaysLayerEmpty,
        doc: crate::config::FILE_NAME.to_string(),
        target: "always-served".to_string(),
        message: format!(
            "{documents} documents, and `context` serves none of them to each target; `spec-dna adopt --dry-run` lists the candidates"
        ),
        severity,
    })
}

/// The data that a check shares between the documents of one corpus.
struct Facts<'a> {
    ev: &'a Evidence,
    /// The layer of each document (`doc_layers`).
    layers: &'a [Option<usize>],
    /// For SD901: `bad[x * n + y]` is true if a document of layer `x` must not
    /// link a document of layer `y`. Empty if SD901 is off.
    bad: Vec<bool>,
    n_layers: usize,
    /// The names of the layers, for the messages.
    names: Vec<String>,
    /// The history phrases of SD903.
    history: Phrases,
    /// The forbidden synonyms of SD904, with their terms. Empty if the
    /// language is not English or SD904 is off.
    terms: Phrases,
    english: bool,
}

impl<'a> Facts<'a> {
    fn layer_name(&self, i: usize) -> &str {
        &self.names[i]
    }

    fn build(config: &Config, c: &Corpus, ev: &'a Evidence, layers: &'a [Option<usize>]) -> Self {
        let g = &config.layers;
        let n = g.layers().len();
        let mut bad = Vec::new();
        if !config.is_off(Code::LinkDirection) {
            bad = vec![false; n * n];
            for x in 0..n {
                for y in 0..n {
                    bad[x * n + y] = x != y
                        && g.more_stable(x, y)
                        && !g.layers()[y].linked_from.contains(&g.layers()[x].name);
                }
            }
        }
        let english = config.language_is_english();
        let mut terms = Phrases::default();
        if english && !config.is_off(Code::TermForbidden) {
            for d in c.docs.iter().filter(|d| !d.is_inactive()) {
                for row in d.term_rows() {
                    for synonym in &row.forbidden {
                        if !synonym.eq_ignore_ascii_case(&row.term) {
                            terms.add(synonym, &row.term);
                        }
                    }
                }
            }
        }
        Facts {
            ev,
            layers,
            bad,
            n_layers: n,
            names: g.layers().iter().map(|l| l.name.clone()).collect(),
            history: Phrases::history(config.history_terms.as_deref()),
            terms,
            english,
        }
    }
}

fn found(r: Res) -> Option<u32> {
    match r {
        Res::Found(d, _, _) => Some(d),
        _ => None,
    }
}

fn reaches(edges: &[Vec<u32>], from: u32, target: u32) -> bool {
    let mut seen = HashSet::new();
    let mut stack: Vec<u32> = edges[from as usize].clone();
    while let Some(n) = stack.pop() {
        if n == target {
            return true;
        }
        if seen.insert(n) {
            stack.extend(&edges[n as usize]);
        }
    }
    false
}

fn doc_diags(config: &Config, c: &Corpus, d: &Doc, facts: &Facts) -> Vec<Diag> {
    let ev = facts.ev;
    // The documents that this one references, for SD901. A stub and a
    // generated index have no such references.
    let track = !facts.bad.is_empty() && d.moved_to.is_none() && d.generated.is_none();
    let mut hits: Vec<(u32, u32)> = Vec::new();
    let mut out: Vec<Diag> = d
        .issues
        .iter()
        .map(|i| diag(d, i.line, i.code, i.target.clone(), i.message.clone()))
        .collect();
    let p = &d.parsed;
    if let Some(i) = c.by_path.get(&d.path)
        && let Some(stale) = crate::registry::stale(c, *i)
    {
        out.push(diag(d, 1, Code::IndexStale, "", stale));
    }

    // An accepted decision cannot change its locked text (the body outside the
    // amendment, history and live sections). A reference there that no longer
    // resolves gives no SD101 or SD102: the author cannot fix it (a finished
    // intent leaves no document). SD611 already warned. `supersedes` and
    // `depends-on` are in the front matter, which the author can change.
    let editable = editable_chunks(config, d);
    let quiet = |line: u32| {
        editable
            .as_ref()
            .is_some_and(|e| in_locked_text(d, e, line))
    };
    for r in &p.refs {
        match r.kind {
            RefKind::Wiki => {
                if let Some(t) = id_ref(c, d, &r.target, r.line, quiet(r.line), &mut out)
                    && track
                {
                    hits.push((t, r.line));
                }
            }
            RefKind::Link | RefKind::Image => match c.resolve_link(&d.path, &r.target) {
                LinkRes::Missing(_) if quiet(r.line) => {}
                LinkRes::Missing(path) => out.push(diag(
                    d,
                    r.line,
                    Code::UnresolvedLink,
                    r.target.clone(),
                    format!(
                        "link target `{}` is not in the git tree (resolved to `{path}`)",
                        r.target
                    ),
                )),
                LinkRes::File(path, Some(t), Some(frag))
                    if !frag.is_empty() && !c.docs[t as usize].has_anchor(&frag) =>
                {
                    if track && r.kind == RefKind::Link {
                        hits.push((t, r.line));
                    }
                    out.push(diag(
                        d,
                        r.line,
                        Code::AnchorMissing,
                        r.target.clone(),
                        format!("`{path}` has no heading or requirement `{frag}`"),
                    ))
                }
                LinkRes::File(_, Some(t), _) | LinkRes::Dir(Some(t))
                    if track && r.kind == RefKind::Link =>
                {
                    hits.push((t, r.line));
                }
                LinkRes::SelfAnchor(frag) if !d.has_anchor(&frag) => out.push(diag(
                    d,
                    r.line,
                    Code::AnchorMissing,
                    r.target.clone(),
                    format!("this document has no heading or requirement `{frag}`"),
                )),
                _ => {}
            },
        }
    }
    // A stub needs only a `moved-to` that resolves.
    if let Some((t, line)) = &d.moved_to {
        id_ref(c, d, t, *line, false, &mut out);
        return out;
    }
    for (t, line) in d.supersedes.iter() {
        if let Some(t) = id_ref(c, d, t, *line, false, &mut out)
            && track
        {
            hits.push((t, *line));
        }
    }
    for (t, line) in d.depends_on.iter() {
        if let Some(i) = id_ref(c, d, t, *line, false, &mut out)
            && track
        {
            hits.push((i, *line));
        }
        if let Some(i) = found(c.resolve(t)) {
            let target = &c.docs[i as usize];
            match target.status_str() {
                "deprecated" => out.push(diag(
                    d,
                    *line,
                    Code::DependsOnDeprecated,
                    t.clone(),
                    format!("`{t}` is deprecated"),
                )),
                "superseded" | "retired" => out.push(diag(
                    d,
                    *line,
                    Code::DependsOnInactive,
                    t.clone(),
                    format!("`{t}` is {}", target.status_str()),
                )),
                _ => {}
            }
        }
    }
    // The field `from` of an intent names the incident that the change
    // answers. It is a reference, as `depends-on` is.
    if let Some((t, line)) = &d.from
        && let Some(i) = id_ref(c, d, t, *line, false, &mut out)
        && track
    {
        hits.push((i, *line));
    }
    // The field `implements` of an intent names an accepted decision (ADR 0040,
    // rule 11). It is a reference as `from` is.
    if let Some((t, line)) = &d.implements
        && let Some(i) = id_ref(c, d, t, *line, false, &mut out)
        && track
    {
        hits.push((i, *line));
    }
    let exists = |path: &str| {
        let p = crate::cite::strip_location(path).trim_matches('/');
        c.files.contains(p) || c.dirs.contains(p)
    };
    for (path, line) in &d.verified_by {
        if !exists(path) {
            out.push(diag(
                d,
                *line,
                Code::EvidenceMissing,
                path.clone(),
                format!("`verified-by` path `{path}` is not in the git tree"),
            ));
        }
    }
    // Evidence of each requirement: the inline marker must resolve, and an
    // active requirement needs a link to a test (SD608).
    let di = c.by_path.get(&d.path).copied().unwrap_or(0);
    for &ri in &d.reqs {
        let r = &p.reqs[ri];
        for path in &r.verified_by {
            if !exists(path) {
                out.push(diag(
                    d,
                    r.line,
                    Code::EvidenceMissing,
                    path.clone(),
                    format!(
                        "`{}`: `verified-by` path `{path}` is not in the git tree",
                        r.key
                    ),
                ));
            }
        }
        // The marker `proof-owed` (design 0.8.0, D2): SD619 for a reason that
        // is not in the list, and for a debt on a requirement that has
        // evidence.
        if let Some(reason) = r.proof_owed.as_deref() {
            if !is_owed_reason(reason) {
                out.push(diag(
                    d,
                    r.line,
                    Code::ProofOwedInvalid,
                    r.key.clone(),
                    format!(
                        "`{}#{}`: the reason {} of `proof-owed` is not in the list: {}",
                        d.id,
                        r.key,
                        if reason.is_empty() {
                            "(empty)".to_string()
                        } else {
                            format!("`{reason}`")
                        },
                        OWED_REASONS.join(", ")
                    ),
                ));
            } else if needs_evidence(d)
                && let Some(at) = ev.of(di, d, ri).first()
            {
                out.push(diag(
                    d,
                    r.line,
                    Code::ProofOwedInvalid,
                    r.key.clone(),
                    format!(
                        "`{}#{}` has the marker `proof-owed: {reason}` and it has evidence ({at}); remove the marker",
                        d.id, r.key
                    ),
                ));
            }
        }
        // SD618 replaces SD608 only where SD618 is on: a marker must not hide
        // SD608 in a profile or a root that turns the proof debt off.
        if needs_evidence(d)
            && ev.of(di, d, ri).is_empty()
            && config
                .severity(Code::ProofOwed, config.root_of(&d.path))
                .is_some()
            && let Some(reason) = Evidence::owed_reason(d, ri)
        {
            // A debt and no evidence: SD618 replaces SD608 (Q5). A state code.
            out.push(diag(
                d,
                r.line,
                Code::ProofOwed,
                r.key.clone(),
                format!(
                    "`{}#{}` is active, it has no evidence, and its proof is owed (`{reason}`); add a test that covers it, or a `verified-by`, and remove the marker",
                    d.id, r.key
                ),
            ));
        } else if needs_evidence(d) && ev.of(di, d, ri).is_empty() {
            let message = match ev.partial_of(di, ri).first() {
                Some(at) => format!(
                    "`{}#{}` is active, and only a partial `covers:` tag names it ({at}); add a test that covers all of it, or a `verified-by`",
                    d.id, r.key
                ),
                None => format!(
                    "`{}#{}` is active but no test covers it (`covers:` tag or `verified-by`)",
                    d.id, r.key
                ),
            };
            out.push(diag(
                d,
                r.line,
                Code::RequirementUnverified,
                r.key.clone(),
                message,
            ));
        } else if needs_evidence(d)
            && config
                .severity(Code::RequirementFailed, config.root_of(&d.path))
                .is_some()
            && let Some((why, ..)) = ev.failed(di, d, ri)
        {
            // A bound test case failed. SD624 replaces SD616 for the tag where
            // SD624 is on, and with SD624 off the tag keeps SD616. It is no
            // state code: the diff mode reports it where the diff touches the
            // requirement, the test or the tag (`failed_is_touched`).
            out.push(diag(
                d,
                r.line,
                Code::RequirementFailed,
                r.key.clone(),
                format!("`{}#{}` is active, and {why}", d.id, r.key),
            ));
        } else if needs_evidence(d)
            && let Some(why) = ev.unproven(di, d, ri)
        {
            // A tag names the requirement, and the test reports do not prove
            // it. A state code: it is never new (design 0.8.0, D1).
            out.push(diag(
                d,
                r.line,
                Code::RequirementUnproven,
                r.key.clone(),
                format!("`{}#{}` is active, and {why}", d.id, r.key),
            ));
        }
        // SD621: a tag has a weak bind. The bind counts, so this does not depend
        // on the result. A state code.
        if needs_evidence(d) {
            for why in by_name_texts(ev, di, ri) {
                out.push(diag(
                    d,
                    r.line,
                    Code::CaseBoundByName,
                    r.key.clone(),
                    format!("`{}#{}` is active, and {why}", d.id, r.key),
                ));
            }
        }
    }
    // SD625: a `draft` document has no evidence check, so a full `covers:` tag
    // in it proves nothing yet. One warning for each document, on the first
    // tagged requirement. The target is the document, so the fingerprint stays
    // the same when more requirements get a tag.
    let tagged = ev.draft_tagged(di, d);
    if let Some(&first) = tagged.first() {
        let r = &p.reqs[first];
        out.push(diag(
            d,
            r.line,
            Code::DraftEvidenceUnchecked,
            d.id.clone(),
            format!(
                "`{}` is `draft`, and its evidence is not checked while it is `draft`: {} requirement(s) have a full `covers:` tag, the first is `{}#{}`",
                d.id,
                tagged.len(),
                d.id,
                r.key
            ),
        ));
    }
    for t in &p.placeholders {
        out.push(diag(
            d,
            t.line,
            Code::PlaceholderLeft,
            t.text.clone(),
            format!(
                "the template placeholder `{}` is still in the document",
                t.text
            ),
        ));
    }
    if d.ty == DocType::Incident && d.generated.is_none() && !links_knowledge(c, d) {
        out.push(diag(
            d,
            1,
            Code::IncidentUnlinked,
            "",
            "the incident links no requirement, rule, decision or procedure",
        ));
    }
    let locked =
        if d.ty == DocType::Decision && d.status_str() == "accepted" && d.generated.is_none() {
            decision_links_change(config, c, d, &mut out)
        } else {
            Vec::new()
        };
    if track {
        link_direction(c, d, facts, &hits, &locked, &mut out);
    }
    for t in &p.tokens {
        let Some((prefix, _)) = t.text.split_once('-') else {
            continue;
        };
        if c.token_prefixes.iter().any(|x| x == prefix)
            && !c.lookup.contains_key(&canonical(&t.text))
        {
            out.push(diag(
                d,
                t.line,
                Code::TokenUnresolved,
                t.text.clone(),
                format!("`{}` names no document", t.text),
            ));
        }
    }

    // Lifecycle state.
    if d.status_str() == "superseded" {
        let want = successor_status(d.ty);
        if !has_successor(c, d) {
            out.push(diag(
                d,
                1,
                Code::SupersededWithoutSuccessor,
                "",
                if d.ty == DocType::Decision {
                    format!(
                        "no {want} document names `{}` in `supersedes`, also not through a chain of `superseded` decisions",
                        d.id
                    )
                } else {
                    format!("no {want} document names `{}` in `supersedes`", d.id)
                },
            ));
        }
    }

    // `hard_budget` compares a document over the hard budget with the base.
    let (soft, hard) = config.budgets[d.ty as usize];
    if soft > 0
        && !d.is_exempt_from_budgets()
        && p.body_chars > soft
        && (hard == 0 || p.body_chars <= hard)
    {
        out.push(diag(
            d,
            1,
            Code::BudgetSoft,
            "",
            format!(
                "{} characters, over the soft budget of {soft}",
                p.body_chars
            ),
        ));
    }

    history_and_terms(config, d, facts, &mut out);

    // The profile and the rules of the root can turn the lint off. The word
    // lists are English, so another `language` turns the lint off.
    let lint_on = facts.english
        && [
            Code::RequirementKeyword,
            Code::EarsPattern,
            Code::SentenceLength,
            Code::VagueTerm,
            Code::PassiveVoice,
        ]
        .iter()
        .any(|&code| config.severity(code, Some(d.root)).is_some());
    if !lint_on {
        return out;
    }
    for &ri in &d.reqs {
        let r = &p.reqs[ri];
        for (code, sub, msg) in crate::lint::lint(&r.text, config.max_words) {
            let target = if sub.is_empty() {
                r.key.clone()
            } else {
                format!("{}:{sub}", r.key)
            };
            out.push(diag(d, r.line, code, target, format!("`{}`: {msg}", r.key)));
        }
    }
    out
}

/// The status of a document that can supersede a document of the type `ty`.
fn successor_status(ty: DocType) -> &'static str {
    if ty == DocType::Decision {
        "accepted"
    } else {
        "active"
    }
}

/// True if a document names `d` in `supersedes`.
fn names_superseded(c: &Corpus, s: &Doc, d: &Doc) -> bool {
    s.supersedes
        .iter()
        .any(|(t, _)| found(c.resolve(t)) == c.by_path.get(&d.path).copied())
}

/// True if a document supersedes `d` (SD402). A decision also has a successor
/// when a chain of replacements leads to an `accepted` one.
fn has_successor(c: &Corpus, d: &Doc) -> bool {
    let want = successor_status(d.ty);
    c.docs
        .iter()
        .any(|s| s.status_str() == want && names_superseded(c, s, d))
        || d.ty == DocType::Decision && chain_ends(c, d, &|_| true)
}

/// True if a chain of replacements from the decision `d` ends at an `accepted`
/// decision that `last` allows (ADR 0048, "The chain"): each link is a decision
/// with the status `superseded` that names the link before it in `supersedes`.
/// A cycle ends the walk (SD403 reports it).
fn chain_ends(c: &Corpus, d: &Doc, last: &dyn Fn(&Doc) -> bool) -> bool {
    let mut seen: HashSet<&str> = HashSet::from([d.path.as_str()]);
    let mut todo = vec![d];
    while let Some(at) = todo.pop() {
        for s in &c.docs {
            if s.ty != DocType::Decision || !names_superseded(c, s, at) {
                continue;
            }
            match s.status_str() {
                "accepted" if last(s) => return true,
                "superseded" if seen.insert(s.path.as_str()) => todo.push(s),
                _ => {}
            }
        }
    }
    false
}

/// Returns true if a document links a requirement (or a document with
/// requirements), a decision or a procedure.
fn links_knowledge(c: &Corpus, d: &Doc) -> bool {
    let useful = |t: u32| {
        let ty = c.docs[t as usize].ty;
        ty.has_requirements() || matches!(ty, DocType::Decision | DocType::Procedure)
    };
    d.parsed.refs.iter().any(|r| match r.kind {
        RefKind::Wiki => matches!(c.resolve(&r.target), Res::Found(t, _, true) if useful(t)),
        RefKind::Link | RefKind::Image => {
            matches!(c.resolve_link(&d.path, &r.target), LinkRes::File(_, Some(t), _) if useful(t))
        }
    })
}

/// The chunks of an accepted decision that can change in place: the amendment,
/// history and live sections. It returns `None` for any other document: its
/// text is not locked.
pub(crate) fn editable_chunks(config: &Config, d: &Doc) -> Option<Vec<usize>> {
    if d.ty != DocType::Decision || d.status_str() != "accepted" || d.generated.is_some() {
        return None;
    }
    let mut v = crate::model::amendment_chunks(
        &d.parsed.chunks,
        &config.roots[d.root].live_sections[d.ty as usize],
    );
    v.extend(&d.amendments);
    v.extend(&d.history);
    Some(v)
}

/// True if a line of an accepted decision is in none of the `editable` chunks.
/// The line of a reference of the body is in the locked text then (SD405). A
/// line of the front matter has no chunk. SD611 treats it as locked, but SD405
/// does not lock it, so SD101 does not use this function for it.
pub(crate) fn in_locked_text(d: &Doc, editable: &[usize], line: u32) -> bool {
    !d.parsed
        .chunks
        .iter()
        .rposition(|ch| ch.line <= line)
        .is_some_and(|i| editable.contains(&i))
}

/// A reference in the locked text of an accepted decision, with a target that
/// no longer exists. `check` gives no SD101 and no SD102 for it, because the
/// author cannot edit the text. `check --all` names it in an info line, and
/// `check --json` has it in `locked_links`. It is not a diagnostic: it has no
/// code, no severity and no effect on the exit code. An amendment section of
/// the same decision that names the target clears the line (`names_target`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockedLink {
    pub path: String,
    pub line: u32,
    /// The target, as the text writes it.
    pub target: String,
    /// Where the amendment must point.
    pub pointer: String,
    /// The commit that deleted the folder of the change that the pointer names,
    /// or `None` if the history has no such commit.
    pub commit: Option<String>,
}

impl LockedLink {
    /// The info line of `check --all`.
    pub fn line_text(&self) -> String {
        format!(
            "{}:{}: info: the locked text links `{}`, which no longer exists; add an amendment that names `{}` and points to {}",
            self.path, self.line, self.target, self.target, self.pointer
        )
    }
}

/// The names of a place that is gone, as an amendment can write them: the
/// target as written (with no fragment), the id or the path of the place from
/// the root of the documents, and the path from the root of the repository,
/// each with and without `.md`.
fn place_names(target: &str, gone: &str, full: &str) -> Vec<String> {
    let mut names = vec![target.split('#').next().unwrap_or("").to_string()];
    for base in [gone, full] {
        let bare = base.strip_suffix(".md").unwrap_or(base);
        for name in [bare.to_string(), format!("{bare}.md")] {
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// True if a line of the decision is in an amendment section. The sections of
/// history and the live sections are not amendments.
fn in_amendment(d: &Doc, line: u32) -> bool {
    d.parsed
        .chunks
        .iter()
        .rposition(|ch| ch.line <= line)
        .is_some_and(|i| d.amendments.contains(&i))
}

/// True if an amendment section of the decision names the target that is
/// gone. A code span, or a word of prose with a `/`, on a line of the section
/// must equal one of the `names` (a `#` fragment of the token does not
/// count). For a change folder, the slug in a code span also names it.
fn names_target(d: &Doc, names: &[String], slug: Option<&str>) -> bool {
    let bare = |t: &str| t.split('#').next().unwrap_or("").to_string();
    let p = &d.parsed;
    p.code_spans
        .iter()
        .chain(&p.path_words)
        .filter(|t| in_amendment(d, t.line))
        .any(|t| names.contains(&bare(&t.text)))
        || slug.is_some_and(|s| {
            p.code_spans
                .iter()
                .any(|t| in_amendment(d, t.line) && t.text == s)
        })
}

/// The locked links of a tree: each document or link target of the locked
/// text of an accepted decision that is absent. A reference that names a
/// document that exists, with a section that is absent, is not in the list. A
/// target that an amendment of the decision names is not in the list either.
/// `ended` gets the folders of the changes (from the repository root) that the
/// remaining links name, and it gives the change that ended in each folder. The
/// function calls it once, and only if such a link exists.
pub fn locked_links(
    config: &Config,
    c: &Corpus,
    ended: &dyn Fn(&[String]) -> HashMap<String, crate::sdlc::EndedChange>,
) -> Vec<LockedLink> {
    // A link with the folder of its change, if the target was in one.
    let mut found: Vec<(LockedLink, Option<(String, String)>)> = Vec::new();
    for d in &c.docs {
        let Some(editable) = editable_chunks(config, d) else {
            continue;
        };
        let root = config.roots.get(d.root).map_or("", |r| r.path.as_str());
        let from_root = |rel: &str| {
            if root.is_empty() {
                rel.to_string()
            } else {
                format!("{root}/{rel}")
            }
        };
        for r in &d.parsed.refs {
            if !in_locked_text(d, &editable, r.line) {
                continue;
            }
            // The place of the target that is gone, to find its change.
            let (gone, full) = match r.kind {
                RefKind::Wiki => match c.resolve(&r.target) {
                    Res::Missing => {
                        let id = r.target.split('#').next().unwrap_or("").to_string();
                        let full = from_root(&id);
                        (id, full)
                    }
                    _ => continue,
                },
                RefKind::Link | RefKind::Image => match c.resolve_link(&d.path, &r.target) {
                    LinkRes::Missing(path) => {
                        let rel = match config.roots.get(d.root) {
                            Some(root) if !root.path.is_empty() => path
                                .strip_prefix(&format!("{}/", root.path))
                                .unwrap_or(&path)
                                .to_string(),
                            _ => path.clone(),
                        };
                        (rel, path)
                    }
                    _ => continue,
                },
            };
            let change = intent_slug(config, &gone);
            let slug = change.as_ref().map(|(_, s)| s.as_str());
            if names_target(d, &place_names(&r.target, &gone, &full), slug) {
                continue;
            }
            let link = LockedLink {
                path: d.path.clone(),
                line: r.line,
                target: r.target.clone(),
                pointer: match &change {
                    Some((_, slug)) => {
                        format!("the change `{slug}` (`spec-dna log` names its commit)")
                    }
                    None => "the new place of the text, or the reason for its removal".to_string(),
                },
                commit: None,
            };
            let folder = change.map(|(dir, slug)| (from_root(&format!("{dir}/{slug}")), slug));
            found.push((link, folder));
        }
    }
    let mut folders: Vec<String> = found
        .iter()
        .filter_map(|(_, f)| f.as_ref().map(|(folder, _)| folder.clone()))
        .collect();
    folders.sort();
    folders.dedup();
    let ended = if folders.is_empty() {
        HashMap::new()
    } else {
        ended(&folders)
    };
    let mut out: Vec<LockedLink> = Vec::new();
    for (mut link, folder) in found {
        if let Some((folder, slug)) = folder
            && let Some(e) = ended.get(&folder)
        {
            link.pointer = format!(
                "the change `{slug}` ({} in commit {} on {})",
                if e.finished { "finished" } else { "closed" },
                e.commit.get(..12).unwrap_or(&e.commit),
                e.date
            );
            link.commit = Some(e.commit.clone());
        }
        if !out.contains(&link) {
            out.push(link);
        }
    }
    out.sort();
    out
}

/// The folder of the layer `intent` and the name of the change whose folder
/// holds a path, if the path is in such a folder. `rel` is relative to the
/// root, and it has no extension for an id.
fn intent_slug(config: &Config, rel: &str) -> Option<(String, String)> {
    config
        .layers
        .layers()
        .iter()
        .filter(|l| l.types.contains(&DocType::Intent))
        .filter_map(|l| l.dir())
        .find_map(|dir| {
            let rest = rel.strip_prefix(dir)?.strip_prefix('/')?;
            let slug = rest.split('/').next().filter(|s| !s.is_empty())?;
            Some((dir.to_string(), slug.to_string()))
        })
}

/// SD611: an accepted decision links a document of the type `intent` in its
/// locked text, or in `depends-on`. You can delete a finished intent (SD202
/// allows it: its layer is `until-finished`), but you cannot remove the link from
/// the locked text. A link in an amendment, history or live section can change,
/// so SD611 does not report it. SD901 reports it.
/// Returns the intents that it reports. SD901 skips these pairs.
fn decision_links_change(config: &Config, c: &Corpus, d: &Doc, out: &mut Vec<Diag>) -> Vec<u32> {
    let p = &d.parsed;
    let editable = editable_chunks(config, d).unwrap_or_default();
    let editable = |line: u32| !in_locked_text(d, &editable, line);
    let mut seen: Vec<u32> = Vec::new();
    let mut hit = |t: u32, line: u32| {
        let target = &c.docs[t as usize];
        if target.ty == DocType::Intent && !seen.contains(&t) {
            seen.push(t);
            out.push(diag(
                d,
                line,
                Code::DecisionLinksChange,
                target.id.clone(),
                format!(
                    "the accepted decision links the intent `{}`; an intent can be deleted, and the locked text of the decision cannot drop the link",
                    target.id
                ),
            ));
        }
    };
    for r in &p.refs {
        if editable(r.line) {
            continue;
        }
        match r.kind {
            RefKind::Wiki => {
                if let Res::Found(t, _, _) = c.resolve(&r.target) {
                    hit(t, r.line);
                }
            }
            RefKind::Link => {
                if let LinkRes::File(_, Some(t), _) = c.resolve_link(&d.path, &r.target) {
                    hit(t, r.line);
                }
            }
            RefKind::Image => {}
        }
    }
    for (t, line) in &d.depends_on {
        if let Some(i) = found(c.resolve(t)) {
            hit(i, *line);
        }
    }
    seen
}

/// SD901: a document of layer X references a document of layer Y, X is more
/// stable than Y, and Y does not list X in `linked-from`. One diagnostic for
/// each (document, target) pair. `hits` has the resolved references of the
/// document. `locked` has the intents that SD611 reports for it.
fn link_direction(
    c: &Corpus,
    d: &Doc,
    facts: &Facts,
    hits: &[(u32, u32)],
    locked: &[u32],
    out: &mut Vec<Diag>,
) {
    let Some(x) = c
        .by_path
        .get(&d.path)
        .and_then(|&i| facts.layers[i as usize])
    else {
        return;
    };
    let mut seen: Vec<u32> = Vec::new();
    for &(t, line) in hits {
        let target = &c.docs[t as usize];
        let Some(y) = facts.layers[t as usize] else {
            continue;
        };
        if target.moved_to.is_some()
            || seen.contains(&t)
            || locked.contains(&t)
            || !facts.bad[x * facts.n_layers + y]
        {
            continue;
        }
        seen.push(t);
        out.push(diag(
            d,
            line,
            Code::LinkDirection,
            target.id.clone(),
            format!(
                "`{}` (layer `{}`) references `{}` (layer `{}`), a less stable layer that does not list `{}` in `linked-from`",
                d.id,
                facts.layer_name(x),
                target.id,
                facts.layer_name(y),
                facts.layer_name(x),
            ),
        ));
    }
}

/// SD903 and SD904: the history and the forbidden synonyms in the
/// requirements of a `rule`, a `requirements` and an `interface` document.
fn history_and_terms(config: &Config, d: &Doc, facts: &Facts, out: &mut Vec<Diag>) {
    if !matches!(
        d.ty,
        DocType::Rule | DocType::Requirements | DocType::Interface
    ) || d.type_failed
        || d.generated.is_some()
    {
        return;
    }
    let history_on = config
        .severity(Code::HistoryInRequirements, Some(d.root))
        .is_some();
    let terms_on =
        !facts.terms.is_empty() && config.severity(Code::TermForbidden, Some(d.root)).is_some();
    if !history_on && !terms_on {
        return;
    }
    for &ri in &d.reqs {
        let r = &d.parsed.reqs[ri];
        let text = crate::lint::prose(&r.text);
        let ws = if (history_on && !facts.history.is_empty()) || terms_on {
            crate::lint::words(&text)
        } else {
            Vec::new()
        };
        if history_on {
            for m in crate::lint::history(&text, &ws, &facts.history) {
                out.push(diag(
                    d,
                    r.line,
                    Code::HistoryInRequirements,
                    format!("{}:{m}", r.key),
                    format!(
                        "`{}`: the requirement has history (`{m}`); write the current rule only",
                        r.key
                    ),
                ));
            }
        }
        if terms_on {
            for (synonym, term) in facts.terms.find(&ws) {
                out.push(diag(
                    d,
                    r.line,
                    Code::TermForbidden,
                    format!("{}:{}", r.key, synonym.to_lowercase()),
                    format!(
                        "`{}`: `{synonym}` is a forbidden synonym; use the term `{term}`",
                        r.key
                    ),
                ));
            }
        }
    }
}

/// Reports a reference that does not resolve. Returns the document that it
/// names, if it names one. With `quiet`, it does not report a document or a
/// section that is absent (SD101): this is the locked text of a decision.
fn id_ref(
    c: &Corpus,
    d: &Doc,
    target: &str,
    line: u32,
    quiet: bool,
    out: &mut Vec<Diag>,
) -> Option<u32> {
    match c.resolve(target) {
        Res::Found(i, _, true) => return Some(i),
        Res::Found(i, Some(_), false) if quiet => return Some(i),
        Res::Missing if quiet => {}
        Res::Found(i, Some(frag), false) => {
            out.push(diag(
                d,
                line,
                Code::UnresolvedReference,
                target,
                format!(
                    "`{}` has no section or requirement `{frag}`",
                    c.docs[i as usize].id
                ),
            ));
            return Some(i);
        }
        Res::Found(i, ..) => return Some(i),
        Res::Missing => out.push(diag(
            d,
            line,
            Code::UnresolvedReference,
            target,
            format!("`{target}` names no document"),
        )),
        Res::Ambiguous(v) => out.push(diag(
            d,
            line,
            Code::AmbiguousReference,
            target,
            format!("`{target}` names {} documents", v.len()),
        )),
        Res::CrossRepo(repo) => {
            let known = c.repos.contains(&repo);
            let why = if known {
                "has no pinned index yet"
            } else {
                "is not listed under `[repos]` in spec-dna.toml"
            };
            out.push(diag(
                d,
                line,
                Code::CrossRepoUnpinned,
                target,
                format!("`{target}` points into repository `{repo}`, which {why}"),
            ))
        }
    }
    None
}

/// True if SD202 allows the deletion of a base document. The layer of the
/// document in the base tree decides: a layer with `keep = "until-finished"`
/// allows it. In a `forever` layer, only the field `was-type` (`note` or
/// `change`) of a `research` document allows it, because `upgrade` writes the
/// field there only. The status gives no exemption.
fn deletion_allowed(config: &Config, b: &Doc) -> bool {
    if b.ty == DocType::Research && matches!(b.was_type.as_deref(), Some("note" | "change")) {
        return true;
    }
    config
        .layers
        .layer_of(rel_in_root(config, b), b.ty)
        .is_some_and(|i| config.layers.layers()[i].keep == Keep::UntilFinished)
}

/// The files of the 2 trees, for the checks that compare the text of a
/// document (ADR 0048). Each reader gets the paths of one tree, and it returns
/// the texts that it can read.
pub struct Trees<'a> {
    pub base: &'a Snapshot,
    pub head: &'a Snapshot,
    pub base_texts: &'a dyn Fn(&[String]) -> HashMap<String, String>,
    pub head_texts: &'a dyn Fn(&[String]) -> HashMap<String, String>,
}

/// A type change of a document in force that SD205 accepts, with the measure of
/// the budget (ADR 0047, "The comparison").
struct TypeChange {
    /// The path of the document in the base.
    was: String,
    /// The size of the base: the larger one of before and after the renames of
    /// the diff are written into its links.
    base_chars: u32,
    /// The size of the head without the headings that the type change adds.
    head_chars: u32,
}

/// The accepted type changes, by the path of the document in the head.
type TypeChanges = HashMap<String, TypeChange>;

/// True if a document in force can change from the type `from` to the type `to`
/// (ADR 0048, "The type change").
fn type_direction(from: DocType, to: DocType) -> bool {
    matches!(
        (from, to),
        (
            DocType::Procedure,
            DocType::Rule | DocType::Requirements | DocType::Interface
        ) | (DocType::Requirements, DocType::Rule | DocType::Interface)
    )
}

/// The type changes of the diff that SD205 accepts: a direction of the table, a
/// document in force in both trees in a layer that keeps documents forever, with
/// the same status, each requirement of the base with the same key and the same
/// hash without link destinations, and a body text that matches the base by the
/// renames of the diff, apart from the headings that the new type requires.
/// SD205 and the budget check both read this one result. The files are read
/// only for a document that passes each cheap condition.
fn type_changes(
    (base_config, base): (&Config, &Corpus),
    (config, head): (&Config, &Corpus),
    trees: Option<&Trees>,
    linked: &dyn Fn(&str, &str) -> bool,
    renames: &OnceCell<Renames>,
) -> TypeChanges {
    let mut out = TypeChanges::new();
    let Some(trees) = trees else {
        return out;
    };
    let mut found: Vec<(&Doc, &Doc)> = Vec::new();
    for b in &base.docs {
        if !in_force(base_config, b) {
            continue;
        }
        let Some([i]) = head.lookup.get(&canonical(&b.id)).map(Vec::as_slice) else {
            continue;
        };
        let h = &head.docs[*i as usize];
        if !type_direction(b.ty, h.ty)
            || !h.has_layer()
            || !in_force(config, h)
            || h.status_str() != b.status_str()
            || linked(&b.path, &h.path)
        {
            continue;
        }
        let requirements_stay = b.reqs.iter().all(|&ri| {
            let r = &b.parsed.reqs[ri];
            h.req(&r.key)
                .is_some_and(|i| h.parsed.reqs[i].frozen == r.frozen)
        });
        if requirements_stay {
            found.push((b, h));
        }
    }
    if found.is_empty() {
        return out;
    }
    let renames = renames.get_or_init(|| renames_of(base, head, trees));
    let paths = |side: fn(&(&Doc, &Doc)) -> String| found.iter().map(side).collect::<Vec<_>>();
    let base_texts = (trees.base_texts)(&paths(|(b, _)| b.path.clone()));
    let head_texts = (trees.head_texts)(&paths(|(_, h)| h.path.clone()));
    for (b, h) in found {
        let (Some(base_text), Some(head_text)) = (base_texts.get(&b.path), head_texts.get(&h.path))
        else {
            continue;
        };
        // The headings that the new type requires and that the base did not
        // have.
        let added: Vec<Vec<String>> = config.roots[h.root].required_sections[h.ty as usize]
            .iter()
            .filter(|group| {
                !b.parsed.chunks.iter().any(|ch| {
                    ch.level > 0
                        && group
                            .iter()
                            .any(|s| crate::model::same_heading(&ch.heading, s))
                })
            })
            .cloned()
            .collect();
        let stripped = without_headings(head_text, &added);
        let (base_body, head_body) = (body(base_text), body(&stripped));
        if renames
            .difference(base, (&b.path, base_body), (&h.path, head_body))
            .is_some()
        {
            continue;
        }
        let rewritten = renames.rewrite(base, &b.path, &h.path, base_body);
        out.insert(
            h.path.clone(),
            TypeChange {
                was: b.path.clone(),
                base_chars: b
                    .parsed
                    .body_chars
                    .max(rewritten_size(b, base_body, &rewritten)),
                head_chars: h
                    .parsed
                    .body_chars
                    .saturating_sub(chars(head_text) - chars(&stripped)),
            },
        );
    }
    out
}

/// The text after the front matter.
fn body(text: &str) -> &str {
    &text[crate::frontmatter::split(text).map_or(0, |(_, at)| at)..]
}

fn chars(text: &str) -> u32 {
    u32::try_from(text.chars().count()).unwrap_or(u32::MAX)
}

/// The size of the base document `b` with `rewritten` in place of its body
/// `base_body`, in the unit of the budgets.
fn rewritten_size(b: &Doc, base_body: &str, rewritten: &str) -> u32 {
    let grown = i64::from(chars(rewritten)) - i64::from(chars(base_body));
    u32::try_from(i64::from(b.parsed.body_chars) + grown).unwrap_or(0)
}

/// `text` without its amendment sections, and the size of those sections in
/// the unit of the budgets. The white space before an amendment section and at
/// the end of the text counts as part of the sections, so that an added
/// section gives no growth of the other text.
fn split_amendments(text: &str, names: &[String]) -> (String, u32) {
    let parsed = crate::parse::parse(text);
    let amendment = crate::model::amendment_chunks(&parsed.chunks, names);
    let start = parsed
        .chunks
        .first()
        .map_or(text.len(), |ch| ch.start as usize);
    let mut other = text[..start].to_string();
    for (i, ch) in parsed.chunks.iter().enumerate() {
        if amendment.contains(&i) {
            continue;
        }
        let chunk = &text[ch.start as usize..ch.end as usize];
        if i + 1 == parsed.chunks.len() || amendment.contains(&(i + 1)) {
            other.push_str(chunk.trim_end());
        } else {
            other.push_str(chunk);
        }
    }
    let size = parsed
        .body_chars
        .saturating_sub(crate::parse::parse(&other).body_chars);
    (other, size)
}

/// The size of one document against its base (ADR 0047, "The comparison").
struct Measure {
    /// The path of the document in the base.
    was: String,
    /// The size of the base: the larger one of before and after the renames of
    /// the diff are written into its links.
    base: u32,
    /// The size of the head that the comparison counts.
    head: u32,
    /// The change edits the body text. It is set only where the entry of SD704
    /// can make that finding new.
    edited: bool,
}

/// The measures that differ from the plain sizes, by the path of the document
/// in the head.
type Measures = HashMap<String, Measure>;

/// The type of the base document `b` as the configuration of the base reads it.
/// `own` is the base that this configuration reads, if it differs from the one
/// of the head. A change of `spec-dna.toml` alone can change a type. `None`:
/// that configuration reads no document at the path, so the base has no type
/// for it.
fn type_in_base(own: Option<&Corpus>, b: &Doc) -> Option<DocType> {
    match own {
        Some(c) => c.by_path.get(&b.path).map(|&i| c.docs[i as usize].ty),
        None => Some(b.ty),
    }
}

/// The measures of the documents over a budget: the accepted type changes, the
/// links that the renames of the diff rewrite, and the allowance of the
/// amendment sections of an accepted decision. A file is read only for a
/// document that grew and for which a rename or the allowance can count, or
/// that an entry of SD704 can report for an edit.
fn measures(
    config: &Config,
    (base, head): (&Corpus, &Corpus),
    types: &TypeChanges,
    own: Option<&Corpus>,
    trees: Option<&Trees>,
    renames: &OnceCell<Renames>,
) -> Measures {
    let mut out: Measures = types
        .iter()
        .map(|(path, t)| {
            let m = Measure {
                was: t.was.clone(),
                base: t.base_chars,
                head: t.head_chars,
                edited: false,
            };
            (path.clone(), m)
        })
        .collect();
    let Some(trees) = trees else {
        return out;
    };
    let renames = || renames.get_or_init(|| renames_of(base, head, trees));
    let accepted = |d: &Doc| d.ty == DocType::Decision && d.status_str() == "accepted";
    let blob = |s: &Snapshot, p: &str| s.blob_of(p).and_then(|e| e.blob.clone());
    // (base, head, the allowance applies, the test for an edit).
    let mut todo: Vec<(&Doc, &Doc, bool, bool)> = Vec::new();
    for h in &head.docs {
        let (soft, hard) = config.budgets[h.ty as usize];
        let size = h.parsed.body_chars;
        let over_hard = hard > 0 && size > hard;
        if !(over_hard || soft > 0 && size > soft)
            || h.is_exempt_from_budgets()
            || types.contains_key(&h.path)
        {
            continue;
        }
        let Some(b) = head_to_base(base, h).filter(|b| type_in_base(own, b) == Some(h.ty)) else {
            continue;
        };
        let grew = size > b.parsed.body_chars;
        let allowance = config.amendment_growth.is_some() && accepted(b) && accepted(h);
        // The same blob at the same path is no edit.
        let edit = over_hard
            && config.explicit_error(Code::BudgetHardKept, Some(h.root))
            && !(b.path == h.path
                && blob(trees.base, &b.path).is_some_and(|x| Some(x) == blob(trees.head, &h.path)));
        if edit || grew && (allowance || !renames().is_empty()) {
            todo.push((b, h, allowance, edit));
        }
    }
    if todo.is_empty() {
        return out;
    }
    let base_paths: Vec<String> = todo.iter().map(|t| t.0.path.clone()).collect();
    let head_paths: Vec<String> = todo.iter().map(|t| t.1.path.clone()).collect();
    let base_texts = (trees.base_texts)(&base_paths);
    let head_texts = (trees.head_texts)(&head_paths);
    for (b, h, allowance, edit) in todo {
        let (Some(base_text), Some(head_text)) = (base_texts.get(&b.path), head_texts.get(&h.path))
        else {
            continue;
        };
        let base_body = body(base_text);
        let rewritten = renames().rewrite(base, &b.path, &h.path, base_body);
        let after = rewritten_size(b, base_body, &rewritten);
        let mut size = h.parsed.body_chars;
        // The 2 texts that the test for an edit compares.
        let mut compared = (base_text.clone(), head_text.clone());
        if allowance {
            let names = &config.roots[h.root].amendment_sections[DocType::Decision as usize];
            let (head_other, head_amendments) = split_amendments(head_text, names);
            // The size of the base and of its amendment sections come from the
            // same text, so that the growth of a link counts one time.
            let larger = if after > b.parsed.body_chars {
                let front = &base_text[..base_text.len() - base_body.len()];
                format!("{front}{rewritten}")
            } else {
                base_text.clone()
            };
            let grown = i64::from(head_amendments) - i64::from(split_amendments(&larger, names).1);
            let key = i64::from(config.amendment_growth.unwrap_or(0));
            size = size.saturating_sub(u32::try_from(grown.clamp(0, key)).unwrap_or(0));
            if grown <= key {
                compared = (split_amendments(base_text, names).0, head_other);
            }
        }
        let edited = edit
            && renames()
                .difference(
                    base,
                    (&b.path, body(&compared.0)),
                    (&h.path, body(&compared.1)),
                )
                .is_some();
        let m = Measure {
            was: b.path.clone(),
            base: b.parsed.body_chars.max(after),
            head: size,
            edited,
        };
        out.insert(h.path.clone(), m);
    }
    out
}

/// Returns the diagnostics that compare the base tree with the head tree. All
/// of them are new by definition.
pub fn transitions(config: &Config, base: &Corpus, head: &Corpus) -> Vec<Diag> {
    let none = (TypeChanges::new(), Measures::new());
    let types = (&none.0, &none.1);
    let no_files = (None, &OnceCell::new());
    transitions_from(
        config,
        (base, head),
        (config, base),
        types,
        no_files,
        None,
        &|_, _| false,
    )
}

/// Like `transitions`. SD205 finds the documents in force in `force`: the base
/// as the configuration of the base reads it.
fn transitions_from(
    config: &Config,
    (base, head): (&Corpus, &Corpus),
    force: (&Config, &Corpus),
    (types, measures): (&TypeChanges, &Measures),
    (trees, renames): (Option<&Trees>, &OnceCell<Renames>),
    ways: Option<&BranchWays>,
    linked: &dyn Fn(&str, &str) -> bool,
) -> Vec<Diag> {
    let mut out = Vec::new();
    for b in &base.docs {
        // Find the same document in head: by its id, or by an alias that a move kept.
        let h = match head.lookup.get(&canonical(&b.id)).map(Vec::as_slice) {
            Some([i]) => Some(&head.docs[*i as usize]),
            Some(_) => None,
            None => {
                let deletable = deletion_allowed(config, b);
                if !deletable && !head.files.contains(&b.path) {
                    out.push(Diag {
                        path: b.path.clone(),
                        line: 1,
                        code: Code::IdRemoved,
                        severity: Code::IdRemoved.severity(),
                        doc: b.id.clone(),
                        target: b.id.clone(),
                        message: format!(
                            "`{}` was removed without keeping its id as an alias",
                            b.id
                        ),
                    });
                } else if !deletable {
                    out.push(Diag {
                        path: b.path.clone(),
                        line: 1,
                        code: Code::IdRemoved,
                        severity: Code::IdRemoved.severity(),
                        doc: b.id.clone(),
                        target: b.id.clone(),
                        message: format!("`{}` is no longer a document id", b.id),
                    });
                }
                continue;
            }
        };
        let Some(h) = h else { continue };
        if h.ty == b.ty
            && let (Some(from), Some(to)) = (b.status.as_deref(), h.status.as_deref())
            && !transition_ok(b.ty, from, to)
        {
            // A spec or a plan that moves from `approved` to `draft` is the
            // step back of a rework (D91): the message names the steps.
            let rework = matches!(h.ty, DocType::Spec | DocType::Plan)
                && from == "approved"
                && to == "draft";
            let message = if rework {
                format!(
                    "status cannot move from `{from}` to `{to}`; {}",
                    crate::diag::REWORK_MARK
                )
            } else {
                format!("status cannot move from `{from}` to `{to}`")
            };
            out.push(diag(
                h,
                1,
                Code::StatusTransition,
                format!("{from}->{to}"),
                message,
            ));
        }
        let (soft, hard) = config.budgets[h.ty as usize];
        let chars = h.parsed.body_chars;
        // The links that `mv` rewrites, the headings of an accepted type change
        // and the allowed amendment growth are no growth (ADR 0047).
        let (before, grown) = measures
            .get(&h.path)
            .filter(|m| m.was == b.path)
            .map_or((b.parsed.body_chars, chars), |m| (m.base, m.head));
        if soft > 0
            && !h.is_exempt_from_budgets()
            && chars > soft
            && (hard == 0 || chars <= hard)
            && grown > before
        {
            out.push(diag(
                h,
                1,
                Code::BudgetGrew,
                "",
                format!("over budget and grew from {before} to {grown} characters"),
            ));
        }
    }
    out.extend(locked_changes(config, (base, head), trees, renames));
    // Find new amendment text that can change the outcome of a decision.
    for h in head.docs.iter().filter(|d| d.ty == DocType::Decision) {
        let base_hashes: HashSet<[u8; 8]> = match head_to_base(base, h) {
            Some(b) => b
                .amendments
                .iter()
                .map(|&i| b.parsed.chunks[i].hash)
                .collect(),
            None => HashSet::new(),
        };
        for &i in &h.amendments {
            let ch = &h.parsed.chunks[i];
            if !base_hashes.contains(&ch.hash)
                && ch.flags & (FLAG_REQUIREMENT | FLAG_BCP14 | FLAG_STATUS_WORD) != 0
            {
                out.push(diag(
                    h,
                    ch.line,
                    Code::AmendmentOutcome,
                    ch.anchor.clone(),
                    "new amendment text states a requirement, a BCP 14 keyword or a status word",
                ));
            }
        }
    }
    // Before the severities: with SD202 off, a deletion gives no SD205 either.
    let deleted: HashSet<&str> = out
        .iter()
        .filter(|d| d.code == Code::IdRemoved)
        .map(|d| d.path.as_str())
        .collect();
    let ended = in_force_ended(force, base, (config, head), &deleted, types, ways, linked);
    let mut out = apply_severity(config, out);
    // SD205 has its severity already: the stricter one of the 2 roots.
    out.extend(ended);
    out.sort();
    out
}

/// SD405: the locked text of each accepted decision of the base (ADR 0048,
/// "The links of a locked text"). The first comparison reads the hash without
/// link destinations. The second one reads the locked text with its links, and
/// it needs the files of the 2 trees: with no `trees`, only the first one runs.
/// The files are read only for a decision whose locked text is not the same.
fn locked_changes(
    config: &Config,
    (base, head): (&Corpus, &Corpus),
    trees: Option<&Trees>,
    renames: &OnceCell<Renames>,
) -> Vec<Diag> {
    let mut out = Vec::new();
    let mut changed: Vec<(&Doc, &Doc)> = Vec::new();
    for b in &base.docs {
        if b.ty != DocType::Decision || b.status_str() != "accepted" {
            continue;
        }
        for h in locked_holders(base, head, b) {
            if h.ty != DocType::Decision {
                continue;
            }
            if h.frozen_hash != b.frozen_hash {
                out.push(diag(
                    h,
                    1,
                    Code::DecisionFrozen,
                    "",
                    "the text outside the amendment and live sections changed after the decision was accepted",
                ));
            } else if locked_hashes(config, b) != locked_hashes(config, h) {
                changed.push((b, h));
            }
        }
    }
    let Some(trees) = trees.filter(|_| !changed.is_empty()) else {
        return out;
    };
    let renames = renames.get_or_init(|| renames_of(base, head, trees));
    let paths = |side: fn(&(&Doc, &Doc)) -> String| changed.iter().map(side).collect::<Vec<_>>();
    let base_texts = (trees.base_texts)(&paths(|(b, _)| b.path.clone()));
    let head_texts = (trees.head_texts)(&paths(|(_, h)| h.path.clone()));
    for (b, h) in changed {
        // A text that cannot be read cannot be compared, so it does not pass.
        let line = match (base_texts.get(&b.path), head_texts.get(&h.path)) {
            (Some(x), Some(y)) => renames.locked_difference(config, base, (b, x), (h, y)),
            _ => Some(1),
        };
        if let Some(line) = line {
            out.push(diag(
                h,
                line,
                Code::DecisionFrozen,
                "",
                "a link of the locked text changed after the decision was accepted; only the destination that `mv` writes for a rename of this change can differ",
            ));
        }
    }
    out
}

/// The documents of the head that SD405 compares with the decision `b` of the
/// base. It is the one that holds its id. When 2 documents or none hold the id,
/// it is the document at its path, or else each new path that keeps the id as a
/// name. An id that the base has 2 times already gives no new SD201, so it must
/// not take the decision out of the comparison.
fn locked_holders<'a>(base: &Corpus, head: &'a Corpus, b: &Doc) -> Vec<&'a Doc> {
    let named = head
        .lookup
        .get(&canonical(&b.id))
        .map_or(&[][..], Vec::as_slice);
    let doc = |i: &u32| &head.docs[*i as usize];
    if let [i] = named {
        return vec![doc(i)];
    }
    match head.by_path.get(&b.path).map(doc) {
        Some(d) if d.moved_to.is_none() => vec![d],
        _ => named
            .iter()
            .map(doc)
            .filter(|d| !base.by_path.contains_key(&d.path))
            .collect(),
    }
}

/// The renames of the diff (`Renames::read`), with the texts of the head.
fn renames_of(base: &Corpus, head: &Corpus, trees: &Trees) -> Renames {
    let text = |p: &str| (trees.head_texts)(&[p.to_string()]).remove(p);
    Renames::read(base, head, trees.base, trees.head, &text)
}

/// The hashes of the locked sections of a decision, with their links.
fn locked_hashes(config: &Config, d: &Doc) -> Vec<[u8; 8]> {
    let live = crate::model::amendment_chunks(
        &d.parsed.chunks,
        &config.roots[d.root].live_sections[DocType::Decision as usize],
    );
    d.parsed
        .chunks
        .iter()
        .enumerate()
        .filter(|(i, _)| !(live.contains(i) || d.amendments.contains(i) || d.history.contains(i)))
        .map(|(_, ch)| ch.hash)
        .collect()
}

/// The SD405 of a plan in memory: the proof of each command that writes links.
/// `files` tells the renames of the files that are no document
/// (`renames::plan_snapshots`, or 2 empty snapshots). `base_text` and
/// `head_text` read a document of each tree.
pub(crate) fn locked_proof(
    config: &Config,
    trees: (&Corpus, &Corpus),
    files: (&Snapshot, &Snapshot),
    base_text: &dyn Fn(&str) -> Option<String>,
    head_text: &dyn Fn(&str) -> Option<String>,
) -> Vec<Diag> {
    let read =
        |one: &dyn Fn(&str) -> Option<String>, paths: &[String]| -> HashMap<String, String> {
            paths
                .iter()
                .filter_map(|p| Some((p.clone(), one(p)?)))
                .collect()
        };
    let trees_of = Trees {
        base: files.0,
        head: files.1,
        base_texts: &|paths| read(base_text, paths),
        head_texts: &|paths| read(head_text, paths),
    };
    locked_changes(config, trees, Some(&trees_of), &OnceCell::new())
}

/// True if a document is in force in the tree. `config` is the configuration
/// that read the tree.
pub(crate) fn in_force(config: &Config, d: &Doc) -> bool {
    let status = match d.ty {
        DocType::Decision => d.status_str() == "accepted",
        DocType::Rule | DocType::Requirements | DocType::Interface | DocType::Procedure => {
            matches!(d.status_str(), "active" | "deprecated")
        }
        _ => false,
    };
    // The marker of a generated index takes no document out of force. A stub
    // has no status.
    status && doc_layer(config, d).is_some_and(|l| config.layers.layers()[l].keep == Keep::Forever)
}

/// True if SD304, SD401 or SD402 reports the status of the head document `h` as
/// a new finding of this run. `was` is the document of the base that SD401
/// compares `h` with, and `base` is its tree. A defect that the base has
/// already is no new finding, so it does not count.
fn status_reported(
    config: &Config,
    (base, head): (&Corpus, &Corpus),
    was: Option<&Doc>,
    h: &Doc,
) -> bool {
    // A code that a rule sets to a warning or off does not silence SD205.
    let on = |code| config.severity(code, config.root_of(&h.path)) == Some(Severity::Error);
    let invalid =
        |d: &Doc| d.ty.has_status() && !d.type_failed && !d.ty.statuses().contains(&d.status_str());
    let no_successor = |c: &Corpus, d: &Doc| d.status_str() == "superseded" && !has_successor(c, d);
    // `transitions` compares no states for an id that 2 documents hold.
    let held_once = |b: &Doc| {
        head.lookup
            .get(&canonical(&b.id))
            .is_none_or(|v| v.len() == 1)
    };
    let step_back = was
        .filter(|b| b.ty == h.ty && held_once(b))
        .is_some_and(|b| {
            matches!(
                (b.status.as_deref(), h.status.as_deref()),
                (Some(from), Some(to)) if !transition_ok(h.ty, from, to)
            )
        });
    (invalid(h)
        && on(Code::StatusInvalid)
        && !was.is_some_and(|w| invalid(w) && w.status == h.status))
        || (step_back && on(Code::StatusTransition))
        || (no_successor(head, h)
            && on(Code::SupersededWithoutSuccessor)
            && !was.is_some_and(|w| no_successor(base, w)))
}

/// True if a decision that is `accepted`, in a layer that keeps documents
/// forever, names `d` in `supersedes`, or if a chain of `superseded` decisions
/// ends at such a decision (the way of a decision). An intent is no such
/// decision.
fn has_decision_successor(config: &Config, head: &Corpus, d: &Doc) -> bool {
    chain_ends(head, d, &|s| {
        doc_layer(config, s).is_some_and(|l| config.layers.layers()[l].keep == Keep::Forever)
    })
}

/// True if the status of `d` is a way to end a document of its type: a decision
/// gets `superseded` with its successor, and another type gets `retired`, or
/// `superseded` with a successor that is in force.
fn has_way_status(config: &Config, head: &Corpus, d: &Doc) -> bool {
    match (d.ty, d.status_str()) {
        (DocType::Decision, "superseded") => has_decision_successor(config, head, d),
        (DocType::Decision, _) => false,
        (_, "retired") => true,
        (_, "superseded") => head.docs.iter().any(|s| {
            in_force(config, s)
                && s.supersedes
                    .iter()
                    .any(|(t, _)| found(head.resolve(t)) == head.by_path.get(&d.path).copied())
        }),
        _ => false,
    }
}

/// True if `h` still holds the base document `b`: in force, with each of its
/// requirements.
fn still_holds(config: &Config, b: &Doc, h: &Doc) -> bool {
    canonical(&h.id) == canonical(&b.id)
        && h.ty == b.ty
        && h.has_layer()
        && in_force(config, h)
        && b.reqs
            .iter()
            .all(|&ri| h.req(&b.parsed.reqs[ri].key).is_some())
}

/// The requirement that `target` names, as indices of the document and of the
/// requirement.
fn req_at(c: &Corpus, target: &str) -> Option<(u32, usize)> {
    match c.resolve(target) {
        Res::Found(d, Some(key), true) => c.docs[d as usize].req(&key).map(|r| (d, r)),
        _ => None,
    }
}

/// The `REMOVE` lines that are a way: those of the text of the base tree, in an
/// `approved` spec of a change that is not `closed`. The head can close the
/// change. A line that the branch adds is not here: the approved text is the
/// text of the base. With `approval = "branch"`, `BranchWays` adds the lines of
/// an approval commit.
fn remove_lines(base: &Corpus, head: &Corpus) -> Vec<change::Delta> {
    let in_head = change::collect(head);
    let mut out = Vec::new();
    for ch in change::collect(base) {
        if ch.intent_status() == "closed"
            || ch.spec.as_ref().is_none_or(|s| s.status != "approved")
            || in_head
                .iter()
                .any(|h| h.dir == ch.dir && h.intent_status() == "closed")
        {
            continue;
        }
        out.extend(
            ch.delta(base)
                .into_iter()
                .filter_map(|l| l.parsed.ok())
                .filter(|d| d.verb == change::Verb::Remove),
        );
    }
    out
}

/// How a document in force ends (SD205).
enum End<'a> {
    Type(DocType),
    NoType,
    /// The file of the head is a symbolic link, and the file of the base is
    /// none.
    Link,
    /// A deletion that the new `spec-dna.toml` reports below an error.
    Deleted,
    Layer(&'a str),
    /// As `Layer`, where spec-dna.toml takes the file of the base out of the
    /// layers that keep documents: no move is the cause.
    NotKept(&'a str),
    Requirements(Vec<&'a Req>),
    Configuration,
    /// A status that is not in force and is not the way of the type.
    Status(&'a str),
}

/// The message of SD205 after the name of the base document: the end, then the
/// way of the type under the policy of the project.
fn ended_message(delta: bool, b: &Doc, end: &End, note: Option<&str>) -> String {
    let delta = delta && !b.reqs.is_empty();
    let way = match b.ty {
        DocType::Decision => {
            "set the status `superseded`, with an `accepted` decision, in a layer that keeps documents forever, that names it in `supersedes`, or that ends a chain of `superseded` decisions from it"
        }
        _ if delta => {
            "take out each requirement with a `REMOVE` line in a spec that is approved before the change, or with `spec-dna mv`, then set the status `retired`, or `superseded` with a successor"
        }
        _ => "set the status `retired`, or `superseded` with a successor",
    };
    match end {
        End::Type(to) => format!(
            "gives it the type `{}`; restore the type `{}`, or write a new document and end this one in its way: {way}",
            to.name(),
            b.ty.name()
        ),
        End::Link => format!(
            "holds it as a symbolic link, and `check` reads no change of its target; restore the file, or first end the document in its way: {way}"
        ),
        End::Deleted => format!(
            "deletes it, and the change of spec-dna.toml sets SD202 below an error; restore the document or spec-dna.toml, or first end it in its way: {way}"
        ),
        End::NoType => format!(
            "gives it no valid type; restore the type `{}`, or write a new document and end this one in its way: {way}",
            b.ty.name()
        ),
        End::Layer(layer) => format!(
            "puts it in the layer `{layer}`, which does not keep documents forever; keep it in a layer with `keep = \"forever\"`, or first end it in its way: {way}"
        ),
        End::NotKept(layer) => format!(
            "does not keep it after the change of spec-dna.toml: its layer `{layer}` does not keep documents forever; restore spec-dna.toml, or first end the document in its way: {way}"
        ),
        End::Configuration => format!(
            "does not hold it after the change of spec-dna.toml; restore spec-dna.toml, or first end the document in its way: {way}"
        ),
        End::Status("") => format!("ends it with no status; {way}"),
        End::Status(status) => {
            format!("ends it with the status `{status}`, which is not its way; {way}")
        }
        End::Requirements(lost) => {
            let keys: Vec<String> = lost.iter().map(|r| format!("`{}`", r.key)).collect();
            let lines: Vec<String> = lost
                .iter()
                .take(3)
                .map(|r| format!("`REMOVE {}#{}@{}`", b.id, r.key, hex(&r.hash)))
                .collect();
            let more = match lost.len().saturating_sub(3) {
                0 => String::new(),
                n => format!(" and {n} more"),
            };
            format!(
                "takes the requirements {} out of force; restore them, or name them in the `Delta` of a spec that is approved before this change (in the base, or by an approval commit), as {}{more}, or move each one with `spec-dna mv {}#<key>`{}",
                keys.join(", "),
                lines.join(", "),
                b.id,
                note.map_or(String::new(), |n| format!("; {n}"))
            )
        }
    }
}

/// SD205: a document in force in the base that the head ends with no way of its
/// type. `base` is the base as `base_config` reads it, and `read` is the base
/// as the head configuration reads it. They differ only where `spec-dna.toml`
/// changed. `deleted` has the paths that SD202 reports.
fn in_force_ended(
    (base_config, base): (&Config, &Corpus),
    read: &Corpus,
    (config, head): (&Config, &Corpus),
    deleted: &HashSet<&str>,
    types: &TypeChanges,
    ways: Option<&BranchWays>,
    linked: &dyn Fn(&str, &str) -> bool,
) -> Vec<Diag> {
    let mut out = Vec::new();
    let removed = std::cell::OnceCell::new();
    // A change of spec-dna.toml does not turn the delta off in the change that
    // takes a requirement out.
    let delta = [base_config, config]
        .iter()
        .any(|c| c.change_policy != ChangePolicy::None);
    for (bi, b) in base.docs.iter().enumerate() {
        if !in_force(base_config, b) {
            continue;
        }
        // The same file, as the head configuration reads it.
        let same = read.by_path.get(&b.path).map(|&i| &read.docs[i as usize]);
        let h = match head.lookup.get(&canonical(&b.id)).map(Vec::as_slice) {
            Some([i]) => Some(&head.docs[*i as usize]),
            Some(many) => {
                let holders: Vec<&Doc> = many.iter().map(|&i| &head.docs[i as usize]).collect();
                let old = base
                    .lookup
                    .get(&canonical(&b.id))
                    .is_some_and(|v| v.len() > 1);
                // A defect of the base, and the file holds the document as
                // before: nothing ends.
                let same_file = holders.iter().find(|d| d.path == b.path);
                if old
                    && same_file
                        .is_some_and(|d| !linked(&b.path, &d.path) && still_holds(config, b, d))
                {
                    continue;
                }
                // SD205 is silent only where SD201 is a new error.
                let fails = holders.iter().all(|d| {
                    config.severity(Code::DuplicateId, config.root_of(&d.path))
                        == Some(Severity::Error)
                });
                if !old && fails {
                    continue;
                }
                // A holder with the id as its own id comes first: the file of
                // the base, then one of the same type in force.
                let own = |d: &&&Doc| canonical(&d.id) == canonical(&b.id);
                let kept = |d: &&&Doc| d.ty == b.ty && in_force(config, d);
                holders
                    .iter()
                    .filter(own)
                    .find(|d| d.path == b.path)
                    .or_else(|| holders.iter().filter(own).find(kept))
                    .or_else(|| holders.iter().find(own))
                    .or_else(|| holders.iter().find(kept))
                    .or_else(|| holders.iter().min_by_key(|d| &d.path))
                    .copied()
            }
            None => None,
        };
        // SD202 reports a deletion. A change that sets SD202 below an error in
        // the same diff does not hide it.
        let sd202 = |c: &Config| c.severity(Code::IdRemoved, c.root_of(&b.path));
        let dropped = h.is_none() && deleted.contains(b.path.as_str());
        let lowered =
            sd202(base_config) == Some(Severity::Error) && sd202(config) != Some(Severity::Error);
        if dropped && !lowered {
            continue;
        }
        let end = match h {
            None if dropped => End::Deleted,
            None => End::Configuration,
            Some(h) if linked(&b.path, &h.path) => End::Link,
            Some(h) if !h.has_layer() => End::NoType,
            Some(h) if h.ty != b.ty => {
                // A type change that the 2 trees show as safe ends nothing.
                if types.get(&h.path).is_some_and(|t| t.was == b.path) {
                    continue;
                }
                End::Type(h.ty)
            }
            Some(h) => {
                let layer = doc_layer(config, h)
                    .map(|l| &config.layers.layers()[l])
                    .filter(|l| l.keep != Keep::Forever);
                // With no delta, a requirement can leave with no line.
                let mut lost = Vec::new();
                if layer.is_none() && delta {
                    for &ri in &b.reqs {
                        let r = &b.parsed.reqs[ri];
                        let name = format!("{}#{}", b.id, r.key);
                        // A name that 2 documents hold as an alias is lost.
                        let now = req_at(head, &name);
                        if let Some((d, hri)) = now {
                            let holder = &head.docs[d as usize];
                            let was = if std::ptr::eq(holder, h) {
                                same
                            } else {
                                head_to_base(read, holder)
                            };
                            // A requirement stays in force in a document in force
                            // of the same type. One that an alias or a move
                            // brings counts only with the text of the base, without the
                            // destinations of its links (`mv` rewrites a relative link).
                            let in_place =
                                std::ptr::eq(holder, h) && holder.parsed.reqs[hri].key == r.key;
                            let kept = if holder.ty == b.ty
                                && in_force(config, holder)
                                && !linked(&b.path, &holder.path)
                            {
                                in_place || holder.parsed.reqs[hri].frozen == r.frozen
                            } else {
                                !in_force(config, holder)
                                    && status_reported(config, (read, head), was, holder)
                            };
                            if kept {
                                continue;
                            }
                        }
                        // A line names the requirement itself, as the base resolves
                        // it. Another requirement that the same name reaches in
                        // the head is no way for this one.
                        // A stale line, with another hash, is no way.
                        let names = |line: &change::Delta| {
                            req_at(base, &line.target()) == Some((bi as u32, ri))
                                && change::hash_matches(r, line.hash.as_deref().unwrap_or(""))
                        };
                        // The walk of the branch runs only for a requirement
                        // that the text of the base does not name.
                        let named = removed
                            .get_or_init(|| remove_lines(base, head))
                            .iter()
                            .any(names)
                            || ways.is_some_and(|w| {
                                w.lines(&[&b.path, &h.path], &r.key).iter().any(names)
                            });
                        if !named {
                            lost.push(r);
                        }
                    }
                }
                if let Some(l) = layer {
                    // The file of the base is in this layer too, at its old
                    // path: no move put the document there.
                    let configured = same
                        .and_then(|d| doc_layer(config, d))
                        .is_some_and(|i| config.layers.layers()[i].name == l.name);
                    if configured {
                        End::NotKept(&l.name)
                    } else {
                        End::Layer(&l.name)
                    }
                } else if !lost.is_empty() {
                    End::Requirements(lost)
                } else if !in_force(config, h) && !status_reported(config, (read, head), same, h) {
                    // Only the configuration: the file of the base is out of
                    // force too, with the same status. A way that the diff
                    // writes stays a way.
                    if same.is_some_and(|d| !in_force(config, d) && d.status == h.status) {
                        End::Configuration
                    } else if has_way_status(config, head, h) {
                        continue;
                    } else {
                        End::Status(h.status_str())
                    }
                } else {
                    continue;
                }
            }
        };
        let (path, doc) = h.map_or((&b.path, &b.id), |h| (&h.path, &h.id));
        // The profile of a root sets the severity. The stricter one counts: the
        // base document under the configuration of the base, and the head
        // document under the configuration of the head. Thus a move or an edit of
        // the configuration does not weaken the gate in the change that ends a
        // document.
        let level = |c: &Config, p: &str| c.severity(Code::InForceEnded, c.root_of(p));
        let Some(severity) = [level(base_config, &b.path), level(config, path)]
            .into_iter()
            .flatten()
            .min()
        else {
            continue;
        };
        out.push(Diag {
            path: path.clone(),
            line: 1,
            code: Code::InForceEnded,
            severity,
            doc: doc.clone(),
            target: b.id.clone(),
            message: format!(
                "`{}` is in force in the base (`{}`, `{}`), and the head {}",
                b.id,
                b.ty.name(),
                b.status_str(),
                ended_message(
                    delta,
                    b,
                    &end,
                    // Why the approval commits of the branch do not count.
                    ways.filter(|_| matches!(end, End::Requirements(_)))
                        .and_then(BranchWays::note)
                        .as_deref()
                )
            ),
        });
    }
    out
}

/// Applies the hard budget against the base (ADR 0001, amendments of
/// 2026-11-08 and 0.3.0).
///
/// A document over the hard budget is an error (SD702) in one of these cases:
///
/// - It is new.
/// - It was under the budget in the base.
/// - It grew by more than `[budgets] growth` characters.
///
/// A document that was over the budget in the base and grew by at most that
/// allowance gives a warning (SD703). Thus a task can add an amendment or a
/// registry row without a split. A document that did not grow gives a warning
/// (SD704). A root with `enforce-budgets = false` gives SD704 in all cases. A
/// stub and a generated index have no budget. Returns each diagnostic with its
/// "new" flag.
///
/// After a change of type, the size of the base counts only when SD205 accepts
/// the change (`types`). Each other change of type compares like a new document
/// (ADR 0047, "A change of type").
///
/// `measures` gives the sizes where they differ from the plain ones (ADR 0047,
/// "The comparison"). With the entry `SD704 = "error"`, an edit of the body of
/// a document in debt gives a new SD704, unless it gives a new error SD702
/// already.
fn hard_budget(
    config: &Config,
    (base, own): (Option<&Corpus>, Option<&Corpus>),
    head: &Corpus,
    types: &TypeChanges,
    measures: &Measures,
) -> Vec<(Diag, bool)> {
    let mut out = Vec::new();
    for h in &head.docs {
        let (_, hard) = config.budgets[h.ty as usize];
        let chars = h.parsed.body_chars;
        if hard == 0 || chars <= hard || h.is_exempt_from_budgets() {
            continue;
        }
        // A file that the configuration of the base reads as no document is
        // no document of the base.
        let was = base
            .and_then(|b| head_to_base(b, h))
            .and_then(|b| Some((b, type_in_base(own, b)?)));
        // A change of type that SD205 does not accept, also from no valid type.
        let retyped = was.filter(|&(_, ty)| !types.contains_key(&h.path) && ty != h.ty);
        // `grown` is the size of the head that the comparison counts.
        let measure = measures.get(&h.path);
        let (before, grown) = match measure {
            Some(m) => (Some(m.base), m.head),
            None => (
                was.filter(|_| retyped.is_none())
                    .map(|(b, _)| b.parsed.body_chars),
                chars,
            ),
        };
        let mut small = false;
        // A document that a split moved out of a document over the hard budget
        // (its section aliases name that base document) brings no new text. A
        // document that the base has is no new part of a split.
        let origin = base
            .filter(|_| was.is_none())
            .and_then(|b| split_origin(config, b, h));
        let (why, new) = match before {
            None if origin.is_some() => (
                format!(
                    "split out of `{}`, which was over the hard budget in the base",
                    origin.as_deref().unwrap_or("")
                ),
                true,
            ),
            None => match retyped {
                Some((_, ty)) => (
                    format!(
                        "the type changed from `{}`, so the document compares like a new one",
                        ty.name()
                    ),
                    true,
                ),
                None => ("a new document".to_string(), true),
            },
            Some(b) if b <= hard && grown > hard => (format!("{b} characters in the base"), true),
            // Only text that the comparison leaves out crossed the budget.
            Some(b) if b <= hard => (
                format!(
                    "{b} characters in the base; only growth that does not count crossed the budget"
                ),
                false,
            ),
            Some(b) if grown > b && grown - b <= config.growth => {
                small = true;
                (
                    format!(
                        "grew by {} characters, at most {} in one change",
                        grown - b,
                        config.growth
                    ),
                    true,
                )
            }
            Some(b) if grown > b => (format!("grew from {b} characters in the base"), true),
            Some(_) => ("no growth against the base".to_string(), false),
        };
        let enforce = config.roots[h.root].enforce_budgets;
        let (mut code, mut why) = if !enforce {
            (
                Code::BudgetHardKept,
                format!("{why}; the root does not enforce budgets"),
            )
        } else if before.is_none() && origin.is_some() {
            (Code::BudgetHardKept, why)
        } else if small {
            (Code::BudgetGrew, why)
        } else if new {
            (Code::BudgetHard, why)
        } else {
            (Code::BudgetHardKept, why)
        };
        let mut new = new;
        if measure.is_some_and(|m| m.edited && m.base > hard)
            && !(code == Code::BudgetHard
                && config.severity(code, Some(h.root)) == Some(Severity::Error))
        {
            code = Code::BudgetHardKept;
            why = "the change edits a document in debt, and `[rules]` sets SD704 = \"error\""
                .to_string();
            new = true;
        }
        out.push((
            diag(
                h,
                1,
                code,
                "",
                format!("{chars} characters, over the hard budget of {hard} ({why})"),
            ),
            new,
        ));
    }
    out
}

/// The size of one area (design 0.8.0, D55).
struct AreaSize {
    /// The folders of the area under the folder of the layer `requirements`.
    /// The root area has none.
    area: Vec<String>,
    /// The sum of the body characters.
    chars: u64,
    /// The root of the first document of the area.
    root: usize,
    /// The summary of the area, if it has one: the finding is on it.
    summary: Option<u32>,
}

/// The folders of a path, without the file name.
fn path_folders(rel: &str) -> Vec<String> {
    let mut parts: Vec<&str> = rel.split('/').collect();
    parts.pop();
    parts.into_iter().map(str::to_string).collect()
}

/// The size of each area that has a document (D55). An area is a folder of any
/// depth under the folder of the layer `requirements`, and that folder is the
/// root area. Its size is the sum of the body characters of the documents of
/// the layer under it that are not inactive. A stub, a generated index and a
/// document with no valid type do not count. For each sub-area that has a
/// summary, the sum counts the summary in place of the documents of the
/// sub-area: only the highest summary of a branch counts. The own summary of
/// an area is no part of its size. The areas come in the order of their
/// folders.
fn area_sizes(config: &Config, c: &Corpus, larger: &HashMap<String, u32>) -> Vec<AreaSize> {
    let Some(layer) = config.layers.layer_of_type(DocType::Requirements) else {
        return Vec::new();
    };
    let dir = config.layers.layers()[layer].dir();
    // A document of the layer that is not under the folder is in the root area.
    let area_of = |d: &Doc| -> Vec<String> {
        let rel = rel_in_root(config, d);
        dir.and_then(|dir| rel.strip_prefix(dir)?.strip_prefix('/'))
            .map_or_else(Vec::new, path_folders)
    };
    // The documents: the area, the characters, the root.
    let mut docs: Vec<(Vec<String>, u64, usize)> = Vec::new();
    // The summaries of an area that has a folder: the document, the area, the
    // characters.
    let mut summaries: Vec<(u32, Vec<String>, u64)> = Vec::new();
    for (i, d) in c.docs.iter().enumerate() {
        if d.is_inactive() || d.is_exempt_from_budgets() {
            continue;
        }
        let chars = u64::from(larger.get(&d.path).copied().unwrap_or(d.parsed.body_chars));
        if d.ty == DocType::Summary {
            if let Some(a) = crate::rollup::summary_area(config, d)
                && crate::rollup::area_exists(config, c, &a)
            {
                summaries.push((i as u32, a, chars));
            }
        } else if doc_layer(config, d) == Some(layer) {
            docs.push((area_of(d), chars, d.root));
        }
    }
    let mut candidates: Vec<&[String]> = docs
        .iter()
        .flat_map(|(a, _, _)| (0..=a.len()).map(|n| &a[..n]))
        .collect();
    candidates.sort();
    candidates.dedup();
    let mut out = Vec::new();
    for area in candidates {
        // The summaries of the sub-areas that stand for their documents: the
        // highest one of each branch.
        let below: Vec<&(u32, Vec<String>, u64)> = summaries
            .iter()
            .filter(|(_, b, _)| b.len() > area.len() && b.starts_with(area))
            .collect();
        let top: Vec<&&(u32, Vec<String>, u64)> = below
            .iter()
            .filter(|(_, b, _)| {
                !below
                    .iter()
                    .any(|(_, x, _)| x.len() < b.len() && b.starts_with(x))
            })
            .collect();
        let mut chars: u64 = top.iter().map(|s| s.2).sum();
        let mut root = None;
        for (a, n, r) in &docs {
            if a.starts_with(area) && !top.iter().any(|s| a.starts_with(&s.1)) {
                chars += n;
                root.get_or_insert(*r);
            }
        }
        let Some(root) = root.or_else(|| top.first().map(|s| c.docs[s.0 as usize].root)) else {
            continue;
        };
        out.push(AreaSize {
            area: area.to_vec(),
            chars,
            root,
            summary: summaries
                .iter()
                .find(|(_, a, _)| a == area)
                .map(|(i, _, _)| *i),
        });
    }
    out
}

/// The budget of an area against the base (design 0.8.0, D55). It mirrors
/// SD701 to SD704, and it counts an area as `area_sizes` does, with the
/// configuration of the head for both trees. An area of the head is the area of
/// the base that has the same folders, so a folder that moved is a new area.
///
/// An area over the hard budget is SD706 in one of these cases: it is new, it
/// was under the budget in the base, or it grew by more than `[budgets]
/// growth` characters. An area over it in the base that grew by at most that
/// allowance is SD707, and it is new. An area that did not grow is SD707, and
/// it is not new. An area over the soft budget and not over the hard budget is
/// SD705, and it is new if it was not over the soft budget in the base. A
/// table with no `[budgets.area]` gives nothing, and a field that is 0 turns
/// its budget off. The finding is on the summary of the area, or on its folder
/// if it has none. The severity is the one of the root of the area. Returns each
/// diagnostic with its "new" flag. The size of a base document is the larger one
/// of before and after the renames of the diff (ADR 0047).
fn area_budget(
    config: &Config,
    base: Option<&Corpus>,
    head: &Corpus,
    trees: Option<&Trees>,
    renames: &OnceCell<Renames>,
) -> Vec<(Diag, bool)> {
    let Some((soft, hard)) = config.area_budget else {
        return Vec::new();
    };
    if soft == 0 && hard == 0 {
        return Vec::new();
    }
    let sizes = |b: &Corpus, larger: &HashMap<String, u32>| -> HashMap<Vec<String>, u64> {
        area_sizes(config, b, larger)
            .into_iter()
            .map(|s| (s.area, s.chars))
            .collect()
    };
    let none = HashMap::new();
    let mut before = base.map(|b| sizes(b, &none)).unwrap_or_default();
    let areas = area_sizes(config, head, &none);
    // A rename of the diff can only make the base larger, so it counts only
    // for an area over a budget that grew.
    let over = |n: u64| soft > 0 && n > u64::from(soft) || hard > 0 && n > u64::from(hard);
    let grew = |s: &AreaSize| over(s.chars) && before.get(&s.area).is_some_and(|&b| s.chars > b);
    if let (Some(base), Some(trees)) = (base, trees)
        && areas.iter().any(grew)
    {
        let larger = larger_sizes(config, (base, head), trees, renames);
        if !larger.is_empty() {
            before = sizes(base, &larger);
        }
    }
    let mut out = Vec::new();
    for s in areas {
        let (soft, hard) = (u64::from(soft), u64::from(hard));
        let before = before.get(&s.area).copied();
        let chars = s.chars;
        let (code, new, text) = if hard > 0 && chars > hard {
            let (code, new, why) = match before {
                None => (Code::AreaBudgetHard, true, "a new area".to_string()),
                Some(b) if b <= hard => (
                    Code::AreaBudgetHard,
                    true,
                    format!("{b} characters in the base"),
                ),
                Some(b) if chars > b && chars - b <= u64::from(config.growth) => (
                    Code::AreaBudgetHardKept,
                    true,
                    format!(
                        "grew by {} characters, at most {} in one change",
                        chars - b,
                        config.growth
                    ),
                ),
                Some(b) if chars > b => (
                    Code::AreaBudgetHard,
                    true,
                    format!("grew from {b} characters in the base"),
                ),
                Some(_) => (
                    Code::AreaBudgetHardKept,
                    false,
                    "no growth against the base".to_string(),
                ),
            };
            (code, new, format!("over the hard budget of {hard} ({why})"))
        } else if soft > 0 && chars > soft {
            (
                Code::AreaBudgetSoft,
                before.is_none_or(|b| b <= soft),
                format!("over the soft budget of {soft}"),
            )
        } else {
            continue;
        };
        let Some(severity) = config.severity(code, Some(s.root)) else {
            continue;
        };
        let target = if s.area.is_empty() {
            ".".to_string()
        } else {
            s.area.join("/")
        };
        let message = format!("area `{target}` has {chars} characters, {text}");
        let (path, doc) = match s.summary {
            Some(i) => {
                let d = &head.docs[i as usize];
                (d.path.clone(), d.id.clone())
            }
            None => {
                let dir = config
                    .layers
                    .layer_of_type(DocType::Requirements)
                    .and_then(|l| config.layers.layers()[l].dir());
                let parts = std::iter::once(config.roots[s.root].path.as_str())
                    .chain(dir)
                    .chain(s.area.iter().map(String::as_str))
                    .filter(|p| !p.is_empty())
                    .collect::<Vec<_>>();
                let folder = if parts.is_empty() {
                    ".".to_string()
                } else {
                    parts.join("/")
                };
                (folder.clone(), folder)
            }
        };
        out.push((
            Diag {
                path,
                line: 1,
                code,
                doc,
                target,
                message,
                severity,
            },
            new,
        ));
    }
    out
}

/// The base documents of the areas whose size is larger after the renames of
/// the diff are written into their links, by their path, with that size.
fn larger_sizes(
    config: &Config,
    (base, head): (&Corpus, &Corpus),
    trees: &Trees,
    renames: &OnceCell<Renames>,
) -> HashMap<String, u32> {
    let renames = renames.get_or_init(|| renames_of(base, head, trees));
    let layer = config.layers.layer_of_type(DocType::Requirements);
    if renames.is_empty() {
        return HashMap::new();
    }
    let docs: Vec<&Doc> = base
        .docs
        .iter()
        .filter(|d| d.ty == DocType::Summary || doc_layer(config, d) == layer)
        .filter(|d| !d.parsed.refs.is_empty())
        .collect();
    let paths: Vec<String> = docs.iter().map(|d| d.path.clone()).collect();
    let texts = (trees.base_texts)(&paths);
    let mut out = HashMap::new();
    for b in docs {
        let Some(text) = texts.get(&b.path) else {
            continue;
        };
        // The path of the document in the head.
        let to = match head.lookup.get(&canonical(&b.id)).map(Vec::as_slice) {
            Some([i]) => head.docs[*i as usize].path.as_str(),
            _ => b.path.as_str(),
        };
        let base_body = body(text);
        let rewritten = renames.rewrite(base, &b.path, to, base_body);
        let after = rewritten_size(b, base_body, &rewritten);
        if after > b.parsed.body_chars {
            out.insert(b.path.clone(), after);
        }
    }
    out
}

/// The base document that the first section alias of `h` names: the source
/// of a split.
fn split_source<'a>(base: &'a Corpus, h: &Doc) -> Option<&'a Doc> {
    h.aliases.iter().find_map(|a| {
        let (id, _) = a.split_once('#')?;
        match base.lookup.get(&canonical(id))?.as_slice() {
            [i] => Some(&base.docs[*i as usize]),
            _ => None,
        }
    })
}

/// The base document over its hard budget that a section alias of `h`
/// names: `h` holds text that a split moved out of it.
fn split_origin(config: &Config, base: &Corpus, h: &Doc) -> Option<String> {
    h.aliases.iter().find_map(|a| {
        let (id, _) = a.split_once('#')?;
        let [i] = base.lookup.get(&canonical(id))?.as_slice() else {
            return None;
        };
        let b = &base.docs[*i as usize];
        let (_, hard) = config.budgets[b.ty as usize];
        (hard > 0 && b.parsed.body_chars > hard).then(|| b.id.clone())
    })
}

/// The root of the document of a diagnostic.
fn c_root(c: &Corpus, d: &Diag) -> usize {
    c.by_path
        .get(&d.path)
        .map_or(0, |&i| c.docs[i as usize].root)
}

pub(crate) fn head_to_base<'a>(base: &'a Corpus, h: &Doc) -> Option<&'a Doc> {
    let names = std::iter::once(&h.id).chain(&h.aliases);
    for n in names {
        if let Some([i]) = base.lookup.get(&canonical(n)).map(Vec::as_slice) {
            return Some(&base.docs[*i as usize]);
        }
    }
    None
}

fn transition_ok(ty: DocType, from: &str, to: &str) -> bool {
    if from == to {
        return true;
    }
    // A rule, an interface and a procedure have the states of a requirements
    // document (ADR 0001, amendment of 0.2.0).
    let spec_like = matches!(
        ty,
        DocType::Requirements | DocType::Interface | DocType::Procedure | DocType::Rule
    );
    let rank = |s: &str| -> Option<u8> {
        Some(match (ty, s) {
            (_, "draft") if spec_like => 0,
            (_, "active") if spec_like => 1,
            (_, "deprecated") if spec_like => 2,
            (_, "superseded" | "retired") if spec_like => 3,
            (DocType::Decision, "proposed")
            | (DocType::Intent | DocType::Spec | DocType::Plan, "draft") => 0,
            (DocType::Decision | DocType::Intent, "accepted")
            | (DocType::Spec | DocType::Plan, "approved") => 1,
            (DocType::Decision, "superseded" | "rejected") | (DocType::Intent, "closed") => 2,
            _ => return None,
        })
    };
    let terminal = |s: &str| matches!(s, "superseded" | "retired" | "rejected" | "closed");
    if ty == DocType::Decision && from == "accepted" && to == "rejected" {
        return false;
    }
    match (rank(from), rank(to)) {
        (Some(a), Some(b)) => !terminal(from) && b > a,
        _ => true, // another check reports an invalid status
    }
}

/// SD921: the diff changes a requirement of a `forever` layer, and it touches
/// no file under the folder of the `intent` layer. A requirement is a list
/// item of a `rule`, `requirements` or `interface` document. It changed if its
/// key has another `frozen` hash, and it was added or removed if its key has
/// no match on the other side. `Corpus::resolve` applies the aliases, so a move
/// that keeps the hashes gives no diagnostic. The check compares the base with
/// the head only. The base is the lifecycle base (design 0.6.0, "Gates"): a
/// base that is `HEAD` gives a false SD921 when the branch added its intent in
/// an earlier commit. All diagnostics are new. Each diagnostic names one
/// document.
///
/// A document that `exempt` matches gives nothing (D19). `exempt` has the
/// `Files` patterns of the changes whose plan covers the diff
/// (`lifecycle::BaseReport::exempt`).
pub fn truth_changed(
    config: &Config,
    base: (&Corpus, &Snapshot),
    head: (&Corpus, &Snapshot),
    exempt: &[String],
) -> Vec<Diag> {
    if config.is_off(Code::TruthChangedWithoutChange) {
        return Vec::new();
    }
    let (base, base_snap) = base;
    let (head, head_snap) = head;
    if intent_changed(config, base_snap, head_snap) {
        return Vec::new();
    }
    // A requirement that spec-dna reads: of a document of the 3 types in a
    // layer that keeps its documents forever.
    let truth = |d: &Doc| {
        crate::lifecycle::requirement_doc(d)
            && config
                .layers
                .layer_of(rel_in_root(config, d), d.ty)
                .is_some_and(|i| config.layers.layers()[i].keep == Keep::Forever)
            && !crate::change::in_scope(exempt, &d.path)
    };
    let changes = crate::lifecycle::requirement_changes(base, head, truth);
    let list = |keys: &[&str]| {
        let shown: Vec<String> = keys.iter().take(3).map(|k| format!("`{k}`")).collect();
        let more = keys.len().saturating_sub(3);
        let mut s = shown.join(", ");
        if more > 0 {
            s.push_str(&format!(" and {more} more"));
        }
        s
    };
    let out = crate::lifecycle::by_document(&changes)
        .into_iter()
        .map(|(id, list_of)| {
            let of = |kind: crate::lifecycle::ReqChangeKind| -> Vec<&str> {
                list_of
                    .iter()
                    .filter(|c| c.kind == kind)
                    .map(|c| c.key.as_str())
                    .collect()
            };
            let mut parts = Vec::new();
            for (what, kind) in [
                ("changed", crate::lifecycle::ReqChangeKind::Changed),
                ("added", crate::lifecycle::ReqChangeKind::Added),
                ("removed", crate::lifecycle::ReqChangeKind::Removed),
            ] {
                let keys = of(kind);
                if !keys.is_empty() {
                    parts.push(format!("{what} {}", list(&keys)));
                }
            }
            let line = list_of
                .iter()
                .map(|c| c.line)
                .find(|&l| l != 0)
                .unwrap_or(0);
            Diag {
                path: list_of.last().map(|c| c.path.clone()).unwrap_or_default(),
                line: line.max(1),
                code: Code::TruthChangedWithoutChange,
                doc: id.to_string(),
                target: String::new(),
                message: format!(
                    "requirements {}, and no file of the intent folder changed",
                    parts.join("; ")
                ),
                severity: Code::TruthChangedWithoutChange.severity(),
            }
        })
        .collect();
    apply_severity(config, out)
}

/// True if a file under the folder of the `intent` layer is added, deleted or
/// changed. A head file with no blob id (an edit of the working tree) counts as
/// a change. A project with no `intent` layer has no such folder.
fn intent_changed(config: &Config, base: &Snapshot, head: &Snapshot) -> bool {
    let prefixes: Vec<String> = crate::lifecycle::intent_dirs(config)
        .iter()
        .map(|d| format!("{d}/"))
        .collect();
    if prefixes.is_empty() {
        return false;
    }
    let under = |p: &str| prefixes.iter().any(|x| p.starts_with(x.as_str()));
    let before: HashMap<&str, Option<&str>> = base
        .files
        .iter()
        .filter(|e| under(&e.path))
        .map(|e| (e.path.as_str(), e.blob.as_deref()))
        .collect();
    let mut seen = 0usize;
    for e in head.files.iter().filter(|e| under(&e.path)) {
        match before.get(e.path.as_str()) {
            None => return true,
            Some(b) => {
                seen += 1;
                if e.blob.is_none() || e.blob.as_deref() != *b {
                    return true;
                }
            }
        }
    }
    seen != before.len()
}

/// The files of one tree under `[evals] dir`, for SD506.
#[derive(Default)]
pub struct EvalTree {
    /// Each path of the tree under `<dir>/`, from the repository root, sorted.
    pub paths: Vec<String>,
    /// The bytes of each `*.json` file directly in `<dir>`. A file that the
    /// reader could not read is absent. At most `evals::MAX_BYTES + 1` bytes
    /// of a file are enough for the check.
    pub json: Vec<(String, Vec<u8>)>,
    /// The bytes of each result file `skills-<stamp>.json` of `<dir>/results`,
    /// for SD507 and `eval verdict`.
    pub results: Vec<(String, Vec<u8>)>,
}

/// SD506: each eval file of the tree that `evals::parse_eval` rejects, and the
/// absent file `<dir>/check.sh`. It reads no text of `check.sh`, of a fixture
/// or of a file in a subfolder. The diagnostic is on the file, on line 1, with
/// the key of the broken rule as the target. Its `doc` is the path of the file,
/// as for the harness files, so that two files that break the same rule have
/// two fingerprints (design 0.6.0, D94). The severity is the default of the
/// code. The caller applies the rules.
pub fn evals_invalid(evals: &Evals, tree: &EvalTree) -> Vec<Diag> {
    let dir = &evals.dir;
    let under = |path: &str| {
        let prefix = format!("{path}/");
        tree.paths.iter().any(|p| p.starts_with(&prefix))
    };
    let on_file = |path: &str, key: &str, message: String| Diag {
        path: path.to_string(),
        line: 1,
        code: Code::EvalsInvalid,
        doc: path.to_string(),
        target: key.to_string(),
        message,
        severity: Code::EvalsInvalid.severity(),
    };
    let mut out = Vec::new();
    let prefix = format!("{dir}/");
    for (path, bytes) in &tree.json {
        // The same files as `eval run`: `<id>.json` directly in the folder.
        let Some(stem) = path
            .strip_prefix(&prefix)
            .filter(|n| !n.contains('/'))
            .and_then(|n| n.strip_suffix(".json"))
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if let Err(e) = evals::parse_eval(stem, bytes, evals, &under) {
            out.push(on_file(path, &e.key, e.message));
        }
    }
    let check = format!("{dir}/{}", evals::CHECK_FILE);
    if !tree.paths.contains(&check) {
        out.push(on_file(
            &check,
            evals::CHECK_FILE,
            "the check file is absent; `eval run` sources it".to_string(),
        ));
    }
    out
}

/// SD507: each skill of `[harness] skills` that is off by default (ADR 0023).
/// The rule is `verdict::on_by_default` with the 7 skills of D2, the verdict
/// and the constant `DEFAULT_ON_NEEDS_VERDICT_ON`. The verdict of the newest
/// result file of the project that holds the skill comes first, and then the
/// table of the release (`verdict::resolve`). `results` holds the files of
/// `<[evals] dir>/results`. The diagnostic is on the line `line` of
/// `spec-dna.toml`. The severity is the default of the code. The caller
/// applies the rules.
pub fn skill_unproven(
    harness: &crate::harness::Harness,
    results: &[(String, Vec<u8>)],
    line: u32,
) -> Vec<Diag> {
    harness
        .skills
        .iter()
        .filter(|s| {
            let verdict = crate::verdict::resolve(s.key(), results).verdict;
            !crate::verdict::on_by_default(
                s.in_d2(),
                verdict,
                crate::verdict::DEFAULT_ON_NEEDS_VERDICT_ON,
            )
        })
        .map(|s| Diag {
            path: "spec-dna.toml".to_string(),
            line,
            code: Code::SkillUnproven,
            doc: "spec-dna.toml".to_string(),
            target: s.key().to_string(),
            message: format!(
                "the skill `{}` is in [harness] skills, and it is off by default (ADR 0023): neither a result file of the project nor the table of the release gives it the verdict `on`",
                s.key()
            ),
            severity: Code::SkillUnproven.severity(),
        })
        .collect()
}

/// SD508: the entry `advisor` of `[harness.roles]` names a model (ADR 0062).
/// Claude Code turns the advisor feature off on 2027-01-05. The diagnostic is
/// on the line `line` of `spec-dna.toml`. The caller applies the rules.
pub fn advisor_configured(harness: &crate::harness::Harness, line: u32) -> Vec<Diag> {
    // The level `none` writes no harness file, so the entry has no effect.
    if harness.level == crate::harness::Level::None {
        return Vec::new();
    }
    let Some(model) = harness.named_advisor() else {
        return Vec::new();
    };
    vec![Diag {
        path: "spec-dna.toml".to_string(),
        line,
        code: Code::AdvisorConfigured,
        doc: "spec-dna.toml".to_string(),
        target: "advisor".to_string(),
        message: format!(
            "`[harness.roles]` names the advisor model `{model}`. Claude Code turns the advisor feature off on 2027-01-05 (https://claude.com/changelog/claude-code-advisor-turns-off-by-default), and spec-dna 0.11.0 writes no advisor file. Run `spec-dna upgrade` to remove the files and the key that 0.10.4 wrote for it, then remove the entry `advisor`. With the entry gone, `upgrade` removes only the model `fable`"
        ),
        severity: Code::AdvisorConfigured.severity(),
    }]
}

/// The texts of SD621 for requirement `ri` of document `di`: one for each full
/// tag whose bound cases fit by their name only (design 0.8.1, D82 item 9). The
/// text names the tag, the test, the case and the fix, which ends it (`level`
/// reads it there). It is empty when the reports are not read.
pub fn by_name_texts(ev: &Evidence, di: u32, ri: usize) -> Vec<String> {
    let (Some(proofs), Some(binds)) = (ev.proofs.get(&(di, ri)), ev.binds.get(&(di, ri))) else {
        return Vec::new();
    };
    proofs
        .iter()
        .zip(binds)
        .filter(|(_, b)| b.by_name && b.cases > 0)
        .map(|((at, _), b)| {
            let case = b.case.as_deref().unwrap_or("");
            let test = b.test.as_deref().unwrap_or(case);
            let why = b.why.unwrap_or(Why::ByName);
            let link = if b.by == By::Case {
                format!("the tag at {at} names the case `{test}`, and the bind is weak")
            } else {
                format!("the tag at {at} binds the case `{case}` to the test `{test}` by a weak link")
            };
            let cause = match why {
                Why::ByName => "no full field of a case ties it to the test: the report or the project does not hold the field",
                Why::NotUnique => "the identity of the test is not unique: another definition can build it too, or its `file` or `classname` names more than one file of the code tree",
                Why::NoIdentity => "spec-dna cannot read the identity of the test from the lines of the test file",
            };
            // Only a layout that the scanner cannot read has `case:` as its fix:
            // `case:` cannot tell 2 equal names apart.
            let fix = match (why, b.setting) {
                // A bind of `not-unique` has no setting of a test path: one tag
                // has one form, and only the form `func` and a `.go` file give a
                // fixable case of this cause.
                (Why::ByName, Some(RunnerSetting::TestPath)) => FIX_TEST_PATH.to_string(),
                (Why::ByName | Why::NotUnique, Some(RunnerSetting::ImportPath)) => {
                    FIX_IMPORT_PATH.to_string()
                }
                (Why::ByName, None) => "no setting of the runner writes that field; keep the `Cargo.toml` or `go.mod` above the test file, or see docs/test-report.md#the-settings-that-give-a-strong-bind".to_string(),
                (Why::NotUnique, _) => "rename one of the tests or files, or set the runner so that its report tells them apart".to_string(),
                (Why::NoIdentity, _) => format!("add `case:\"{case}\"` if the case is the test under the tag"),
            };
            format!("{link} (cause `{key}`): {cause}; {fix}", key = why.key())
        })
        .collect()
}

/// True if `d` is an error that a change of `spec-dna.toml` raised. `own` is the
/// configuration of the base, where the gate reads the base with its own
/// configuration: its severity for the code of `d` is below an error. The base
/// then does not hold `d` as an error, so the change is the cause (ADR 0001, the
/// amendment of 2026-11-30). With `None`, the head configuration read the base,
/// and no severity moves.
pub fn raised_by_config(own: Option<&Config>, d: &Diag) -> bool {
    d.severity == Severity::Error
        && own.is_some_and(|o| o.severity(d.code, o.root_of(&d.path)) != Some(Severity::Error))
}

/// The requirements that `head` adds or changes against `base`, as (path of the
/// document, key). This is the meaning of "the requirement is touched" for SD624:
/// the requirement itself changed, not its document (design 0.8.2, `gate-holes`).
/// A requirement that the change makes eligible for SD624 counts too: its
/// document was no active document in the base, or the base had a `verified-by`
/// for it that the head does not have. Else the change that drops the guard of a
/// failed requirement would pass.
pub fn changed_requirements(base: &Corpus, head: &Corpus) -> HashSet<(String, String)> {
    let mut out: HashSet<(String, String)> =
        crate::lifecycle::requirement_changes(base, head, |_| true)
            .into_iter()
            .filter(|c| c.kind != crate::lifecycle::ReqChangeKind::Removed)
            .map(|c| (c.path, c.key))
            .collect();
    let guarded = |d: &Doc, r: usize| {
        crate::evidence::needs_evidence(d)
            && d.verified_by.is_empty()
            && d.parsed.reqs[r].verified_by.is_empty()
    };
    for h in head
        .docs
        .iter()
        .filter(|h| crate::evidence::needs_evidence(h))
    {
        for &hri in &h.reqs {
            let r = &h.parsed.reqs[hri];
            if !guarded(h, hri) {
                continue;
            }
            // The requirement in the base: by the id of the document, or an old id
            // of it, and the key or an old name of it. A moved requirement is the
            // same requirement.
            let names = std::iter::once(&h.id).chain(&h.aliases);
            let before = names
                .map(|n| format!("{n}#{}", r.key))
                .chain(r.aliases.iter().cloned())
                .find_map(|n| match base.resolve(&n) {
                    Res::Found(bd, Some(key), true) => {
                        let bd = &base.docs[bd as usize];
                        bd.req(&key).map(|bri| (bd, bri))
                    }
                    _ => None,
                });
            if !before.is_some_and(|(bd, bri)| guarded(bd, bri)) {
                out.insert((h.path.clone(), r.key.clone()));
            }
        }
    }
    out
}

/// True if the diff touches what the finding `d` of SD624 depends on: the
/// requirement itself (`changed`: added, or its text changed), the file of a
/// failed tag, or the file of a failed case where the report has one (design
/// 0.8.2, `gate-holes`). `paths` are the paths of the diff, from the repository
/// root. A tag file matches by the whole path. A case file is read as the binder
/// reads it (`evidence::case_file`, `same_file`): `tree` is the code tree. The base
/// has no report, so the gate calls each SD624 new. This is the filter of the
/// diff mode: an unrelated change does not stop on a failed test of another
/// area. A finding that this function cannot place is touched, so it stays new.
pub fn failed_is_touched(
    c: &Corpus,
    ev: &Evidence,
    d: &Diag,
    paths: &[&str],
    tree: &[String],
    changed: &HashSet<(String, String)>,
) -> bool {
    if changed.contains(&(d.path.clone(), d.target.clone())) {
        return true;
    }
    let Some((di, doc)) = c.docs.iter().enumerate().find(|(_, x)| x.path == d.path) else {
        return true;
    };
    let Some(ri) = doc.req(&d.target) else {
        return true;
    };
    ev.failed(di as u32, doc, ri)
        .is_none_or(|(_, tags, cases, unplaced)| {
            unplaced
                || tags.iter().any(|f| paths.contains(&f.as_str()))
                || cases.iter().any(|f| {
                    let f = crate::evidence::case_file(f, tree);
                    paths.iter().any(|t| crate::evidence::same_file(&f, t))
                })
        })
}

/// The errors SD624 of `c` that the diff touches (`failed_is_touched`), against
/// `base`. `finish` stops on them at step 5, as the check of the pull request of
/// `finish` does.
pub fn failed_in_diff(
    config: &Config,
    c: &Corpus,
    base: &Corpus,
    paths: &[&str],
    tree: &[String],
) -> Vec<Diag> {
    let found: Vec<Diag> = diagnose(config, c)
        .into_iter()
        .filter(|d| d.code == Code::RequirementFailed && d.severity == Severity::Error)
        .collect();
    if found.is_empty() {
        return found;
    }
    let (ev, _) = Evidence::build(c);
    let changed = changed_requirements(base, c);
    found
        .into_iter()
        .filter(|d| failed_is_touched(c, &ev, d, paths, tree, &changed))
        .collect()
}

/// The result of the gate against the base.
pub struct Outcome {
    pub head: Vec<Diag>,
    /// One flag for each index into `head`: true if the base does not have
    /// that diagnostic.
    pub new: Vec<bool>,
}

/// How the gate reads the base for the fingerprints of the base diagnostics.
pub enum BaseRead<'a> {
    /// With the configuration of the head. This is the default.
    Head,
    /// With the configuration of the base, and the corpus that its layers build.
    /// `spec-dna.toml` changed and the pin did not (ADR 0001, the amendment of
    /// 2026-11-30), so a finding that only the head configuration causes is new.
    Own(&'a Config, &'a Corpus),
}

/// Gates the head tree against `base`. `lifecycle` is the lifecycle base tree,
/// if there is one. The checks of the delta that need a tree before the change
/// read it, and `base` is their fallback.
pub fn gate(
    config: &Config,
    base: Option<&Corpus>,
    lifecycle: Option<&Corpus>,
    head: &Corpus,
) -> Outcome {
    gate_read(
        config,
        base,
        lifecycle,
        head,
        &BaseRead::Head,
        None,
        &HeadFiles {
            linked: &|_, _| false,
            trees: None,
        },
    )
}

/// What the gate reads from the files of the trees, apart from the corpora.
pub struct HeadFiles<'a> {
    /// True for a document of the base whose file in the head is a new
    /// symbolic link.
    pub linked: &'a dyn Fn(&str, &str) -> bool,
    /// The files for the type change of SD205. With `None`, the gate accepts
    /// no type change.
    pub trees: Option<Trees<'a>>,
}

/// Like `gate`. `read` tells how the base diagnostics read the base.
pub fn gate_read(
    config: &Config,
    base: Option<&Corpus>,
    lifecycle: Option<&Corpus>,
    head: &Corpus,
    read: &BaseRead,
    ways: Option<&BranchWays>,
    files: &HeadFiles,
) -> Outcome {
    let linked = files.linked;
    let mut head_diags = diagnose_against(config, head, lifecycle.or(base));
    // The renames of the diff are read one time, and only if a check needs
    // them. SD205 and the budget check read the same accepted type changes.
    let renames = OnceCell::new();
    let types = base.map_or_else(TypeChanges::new, |base| {
        let force = match read {
            BaseRead::Head => (config, base),
            BaseRead::Own(own, corpus) => (*own, *corpus),
        };
        let trees = files.trees.as_ref();
        type_changes(force, (config, head), trees, linked, &renames)
    });
    let own = match read {
        BaseRead::Head => None,
        BaseRead::Own(_, corpus) => Some(*corpus),
    };
    let measures = base.map_or_else(Measures::new, |base| {
        let trees = files.trees.as_ref();
        measures(config, (base, head), &types, own, trees, &renames)
    });
    let mut budget: Vec<(Diag, bool)> = hard_budget(config, (base, own), head, &types, &measures)
        .into_iter()
        .filter_map(|(mut d, n)| {
            d.severity = config.severity(d.code, Some(c_root(head, &d)))?;
            Some((d, n))
        })
        .collect();
    // The budget of an area has its severity already: its folder is no file.
    budget.extend(area_budget(
        config,
        base,
        head,
        files.trees.as_ref(),
        &renames,
    ));
    let Some(base) = base else {
        let mut new = vec![true; head_diags.len()];
        for (d, n) in budget {
            head_diags.push(d);
            new.push(n);
        }
        return Outcome {
            head: head_diags,
            new,
        };
    };
    let base_diags = match read {
        BaseRead::Head => diagnose(config, base),
        BaseRead::Own(own, corpus) => diagnose(own, corpus),
    };
    let mut base_fp: HashMap<(Code, &str, &str), usize> = HashMap::new();
    // With the configuration of the base, the base error count of each
    // fingerprint. A head error whose fingerprint the base has only as a
    // warning is new: the change of `spec-dna.toml` raised it (ADR 0001, the
    // amendment of 2026-11-30). With the configuration of the head, a severity
    // does not move, so the count is not used.
    let raises = matches!(read, BaseRead::Own(..));
    let mut base_err: HashMap<(Code, &str, &str), usize> = HashMap::new();
    for d in &base_diags {
        *base_fp.entry(d.fingerprint()).or_default() += 1;
        if raises && d.severity == Severity::Error {
            *base_err.entry(d.fingerprint()).or_default() += 1;
        }
    }
    // A moved document keeps its old id as an alias. Compare it under the old
    // id. A document that a split made has the section aliases of its source.
    // Compare it under the id of the source. Then a diagnostic that moved with
    // the text is not new.
    let renamed: HashMap<&str, &str> = head
        .docs
        .iter()
        .filter(|h| !base.lookup.contains_key(&canonical(&h.id)))
        .filter_map(|h| {
            head_to_base(base, h)
                .or_else(|| split_source(base, h))
                .map(|b| (h.id.as_str(), b.id.as_str()))
        })
        .collect();
    let mut new: Vec<bool> = head_diags
        .iter()
        .map(|d| {
            let doc = renamed
                .get(d.doc.as_str())
                .copied()
                .unwrap_or(d.doc.as_str());
            // The target of SD625 is the id of the document, so it moves with
            // the old id.
            let target = if d.code == Code::DraftEvidenceUnchecked && d.target == d.doc {
                doc
            } else {
                d.target.as_str()
            };
            ((d.code, doc, target), d.severity)
        })
        .map(|(fp, severity)| match base_fp.get_mut(&fp) {
            Some(n) if *n > 0 => {
                *n -= 1;
                // A head error needs a base error with the same fingerprint.
                if raises && severity == Severity::Error {
                    match base_err.get_mut(&fp) {
                        Some(e) if *e > 0 => {
                            *e -= 1;
                            false
                        }
                        _ => true,
                    }
                } else {
                    false
                }
            }
            _ => true,
        })
        .collect();
    for (d, n) in budget {
        head_diags.push(d);
        new.push(n);
    }
    let force = match read {
        BaseRead::Head => (config, base),
        BaseRead::Own(own, corpus) => (*own, *corpus),
    };
    let trans = transitions_from(
        config,
        (base, head),
        force,
        (&types, &measures),
        (files.trees.as_ref(), &renames),
        ways,
        linked,
    );
    new.extend(std::iter::repeat_n(true, trans.len()));
    head_diags.extend(trans);
    Outcome {
        head: head_diags,
        new,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transitions_move_forward_only() {
        assert!(transition_ok(DocType::Requirements, "draft", "active"));
        assert!(transition_ok(DocType::Requirements, "active", "retired"));
        assert!(!transition_ok(DocType::Requirements, "active", "draft"));
        assert!(!transition_ok(
            DocType::Requirements,
            "retired",
            "superseded"
        ));
        assert!(transition_ok(DocType::Decision, "proposed", "accepted"));
        assert!(!transition_ok(DocType::Decision, "accepted", "rejected"));
        assert!(!transition_ok(DocType::Decision, "accepted", "proposed"));
        assert!(transition_ok(DocType::Intent, "accepted", "closed"));
        assert!(!transition_ok(DocType::Intent, "closed", "accepted"));
        assert!(transition_ok(DocType::Spec, "draft", "approved"));
        assert!(!transition_ok(DocType::Plan, "approved", "draft"));
        assert!(!transition_ok(DocType::Rule, "active", "draft"));
        assert!(!transition_ok(DocType::Procedure, "retired", "active"));
        assert!(transition_ok(DocType::Procedure, "draft", "active"));
    }
}
