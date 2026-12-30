//! The stage of a change and the commands `next` and `status` (design 0.6.0,
//! "Stage derivation"). A change has no stage field. This module derives the
//! stage from the artifacts, their statuses, the diff against the lifecycle base
//! and the evidence of the requirements. One function (`Ctx::derive`) gives the
//! stage, the checklist and the next task. `next` and `status` both print its
//! result, so they cannot disagree.
//!
//! The stage `Maintain` is not the stage of a change: an incident with an open
//! item in `Follow-ups` is a follow-up, and `status` lists it.

use crate::acceptance::{self, Need};
use crate::approval::Branch;
use crate::change::{self, Change, PlanTask, Verb};
use crate::config::{Approval, ChangePolicy, Config};
use crate::diag::Code;
use crate::evidence::{self, Evidence};
use crate::floor;
use crate::git::{Git, PathChange};
use crate::json::{self, Obj};
use crate::lifecycle::{self, Diff, ReqChangeKind};
use crate::model::{Class, Corpus, DocType, Res, canonical};
use crate::parse::ItemSection;
use crate::record::{self, Record};
use crate::repo::{self, Fatal, Repo, Snapshot};
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

/// The names of the skills that a step of the lifecycle uses, in this order.
/// The skills themselves come in 0.7.0. The names are fixed: `next` prints
/// them as data, and a later version writes the skills under these names.
pub const SKILLS: [&str; 9] = [
    "brainstorm",
    "specify",
    "clarify",
    "write-plan",
    "execute",
    "tdd",
    "review",
    "verify",
    "finish",
];

/// A step of the lifecycle that has a skill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The Plan stage: the intent.
    Plan,
    /// The Design stage: the spec.
    Specify,
    /// An open concern or an open question.
    Clarify,
    /// The Build stage with no approved plan.
    WritePlan,
    /// The Build stage with an open task, or with no change of the code yet.
    Execute,
    /// The Test stage: a requirement with no evidence.
    Test,
    /// The first item of the Deploy stage: run the proof of the plan.
    Verify,
    /// The review item of the Deploy stage. For a change that needs an acceptance
    /// record, it is the record item (design 0.8.0, D71 item 2).
    Review,
    /// A closed change, or a change that is ready to apply its delta.
    Finish,
}

/// The skill of each step. A test checks that each skill of `SKILLS` is here
/// once.
pub const STEP_SKILL: [(Step, &str); 9] = [
    (Step::Plan, "brainstorm"),
    (Step::Specify, "specify"),
    (Step::Clarify, "clarify"),
    (Step::WritePlan, "write-plan"),
    (Step::Execute, "execute"),
    (Step::Test, "tdd"),
    (Step::Review, "review"),
    (Step::Verify, "verify"),
    (Step::Finish, "finish"),
];

/// The name of the skill of a step.
pub fn skill(step: Step) -> &'static str {
    let name = STEP_SKILL
        .iter()
        .find(|(s, _)| *s == step)
        .map_or("", |(_, n)| *n);
    debug_assert!(SKILLS.contains(&name), "`{name}` is not a skill name");
    name
}

/// The most items that `next` prints. With the 2 lines before them (the change
/// and the base), the output has at most 12 lines. The note of the roll-up
/// (D54) is one more line after them.
pub const MAX_ITEMS: usize = 10;

/// The stage of a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Closed,
    Plan,
    Design,
    Build,
    Test,
    Deploy,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Closed => "closed",
            Stage::Plan => "plan",
            Stage::Design => "design",
            Stage::Build => "build",
            Stage::Test => "test",
            Stage::Deploy => "deploy",
        }
    }
}

/// One line of the checklist of `next`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub done: bool,
    pub text: String,
    pub skill: &'static str,
    /// True for an open task of a person, and for the line that waits for it
    /// (design 0.8.0, D64). `next` prints `[person]` for it, and `--json` adds
    /// `"person": true`. An agent does not do the item.
    pub person: bool,
}

fn item(done: bool, step: Step, text: impl Into<String>) -> Item {
    Item {
        done,
        text: text.into(),
        skill: skill(step),
        person: false,
    }
}

/// An item that a person does. The skill stays the skill of the step.
fn person_item(step: Step, text: impl Into<String>) -> Item {
    Item {
        person: true,
        ..item(false, step, text)
    }
}

/// The end of the line of an item in `next`: the skill, or `[person]`.
fn item_tail(i: &Item) -> String {
    if i.person {
        "[person]".to_string()
    } else {
        format!("[skill: {}]", i.skill)
    }
}

/// Keeps at most `MAX_ITEMS` items and the last one. It drops the done items
/// first, from the start, and then the open item before the last one.
pub fn limit(mut items: Vec<Item>) -> Vec<Item> {
    while items.len() > MAX_ITEMS {
        let last = items.len() - 1;
        let at = items[..last]
            .iter()
            .position(|i| i.done)
            .unwrap_or(last - 1);
        items.remove(at);
    }
    items
}

/// The progress of the task list of a plan.
#[derive(Clone, Debug, Default)]
pub struct Tasks {
    /// The tasks with `- [x]` and no reason in `Skip:`. A duplicate id does not
    /// count.
    pub done: usize,
    /// The tasks with a reason in `Skip:`: they are not needed, and they are
    /// closed whatever their box.
    pub skipped: usize,
    /// The open tasks whose text names `spec-dna finish <slug>`: `finish`
    /// closes them (design 0.7.1, B1).
    pub finish: usize,
    /// All tasks. A duplicate id does not count.
    pub total: usize,
    pub next: Option<PlanTask>,
}

/// The progress of the tasks of a change, whatever its stage.
pub fn tasks(ch: &Change, head: &Corpus, accept_on: bool) -> Tasks {
    let all: Vec<PlanTask> = ch
        .tasks(head)
        .into_iter()
        .filter(|t| !t.duplicate)
        .collect();
    Tasks {
        done: all.iter().filter(|t| t.is_done()).count(),
        skipped: all.iter().filter(|t| t.skipped()).count(),
        finish: all
            .iter()
            .filter(|t| !t.closed() && t.closes_with_finish_or_accept(&ch.slug, accept_on))
            .count(),
        total: all.len(),
        next: ch.next_open_task_in(head, accept_on),
    }
}

/// The result of the derivation for one change.
#[derive(Clone, Debug)]
pub struct Report {
    pub stage: Stage,
    /// The checklist to the next gate, at most `MAX_ITEMS` items. The last
    /// item is the edit or the command that ends the stage.
    pub items: Vec<Item>,
    /// The open record item of the stage `deploy`. `finish` stops on it, so it
    /// is the next step in place of the last item (change
    /// `status-record-step`). The report keeps it on its own, because the limit
    /// of the checklist can remove it from `items`.
    record: Option<Item>,
    /// The next open task of the plan, in the Build stage.
    pub next_task: Option<PlanTask>,
}

impl Report {
    /// The item that `status` and the field `next` name: the open record item,
    /// else the last item.
    pub fn step(&self) -> Option<&Item> {
        self.record.as_ref().or_else(|| self.items.last())
    }

    /// The text of [`Report::step`]: the next gate.
    pub fn next(&self) -> &str {
        self.step().map_or("", |i| i.text.as_str())
    }
}

/// The trees and the diff that the commands read.
pub struct View {
    pub head: Corpus,
    /// The tree of the lifecycle base, if git names the base.
    pub base: Option<Corpus>,
    pub base_rev: Option<String>,
    /// The diff of the working tree against the base.
    pub diff: Option<Diff>,
    pub notes: Vec<String>,
    /// True with `[change] approval = "branch"`. Then an approval line also
    /// tells an approver to commit the `status` line alone (design 0.7.0, D7).
    pub branch: bool,
    /// The record item of each change that needs an acceptance record, by
    /// slug (design 0.8.0, D3 item 1). A change that needs none has no entry,
    /// so `next` prints no item for it.
    pub accept: HashMap<String, AcceptItem>,
    /// The note of each change whose plan a commit added when `spec-dna.toml`
    /// pinned a version before 0.8.0, by slug (design 0.8.1, D86). Such a change
    /// needs no record while its folder has none. `next` prints the note after
    /// the checklist.
    pub old_plan: HashMap<String, String>,
    /// True if a task that names `spec-dna accept <slug>` closes with `finish`:
    /// the acceptance is on (SD927 is not off, design 0.8.0, D75 item 6).
    pub accept_tasks: bool,
    /// The git of the repository, for the walk of the stage `build` (design
    /// 0.9.0, D132).
    git: Git,
}

/// The record item of a change that needs a record. `next` prints it as the one
/// item `review` (design 0.8.0, D71 item 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcceptItem {
    /// True if the record is valid, fresh and `accepted`.
    pub done: bool,
    pub text: String,
    /// True if the item waits for the owner (design 0.8.0, D74 item 5): 2 records
    /// of the branch say `rejected`, so an agent starts no third run.
    pub person: bool,
    /// Set when the item names a base follow-up (D137): the tie of the paths of its
    /// fix to the commands of the plan. The item of the proof reads it (D140).
    pub tie: Option<change::Tie>,
}

/// Reads the working tree, the lifecycle base and the diff. An unknown `--base`
/// is exit code 3, and a git error is exit code 4. A change process that is off
/// (policy `none`) reads no second tree.
pub fn load(repo: &Repo, cfg: &Config, base: Option<&str>, use_cache: bool) -> Result<View, Fatal> {
    load_view(repo, cfg, At::tree(base), use_cache, Records::All)
}

/// The acceptance records that a command reads.
#[derive(Clone, Copy)]
enum Records<'a> {
    /// None: `classify` needs the trees and the diff only.
    None,
    /// Each change: `status` shows them all.
    All,
    /// One change by its slug: `next` shows no other record, so it pays for no
    /// check of another one.
    Of(&'a str),
}

/// The revisions that a read command takes from its options: `--base`, and
/// `--head` of `classify` (ADR 0040, amendment of 2026-12-07).
#[derive(Clone, Copy, Default)]
pub struct At<'a> {
    pub base: Option<&'a str>,
    /// With a head, the commands read the commit and not the working tree.
    pub head: Option<&'a str>,
}

impl<'a> At<'a> {
    fn tree(base: Option<&'a str>) -> At<'a> {
        At { base, head: None }
    }
}

/// The message of a `--head` that is no commit. It follows the message of
/// `--base`.
fn head_missing(rev: &str) -> Fatal {
    Fatal::Config(format!(
        "head `{rev}` is not a commit here; fetch it first (a depth-1 fetch of the commit is enough)"
    ))
}

/// [`load`], with the acceptance records of `records`. With a head commit, `repo.git` must read
/// that commit ([`Git::at_commit`]): the head tree is its tree, and the base is the
/// merge base of `--base` and the commit, with no later merge base.
fn load_view(
    repo: &Repo,
    cfg: &Config,
    at: At,
    use_cache: bool,
    records: Records,
) -> Result<View, Fatal> {
    let base = at.base;
    let base_rev = match at.head {
        Some(head) => lifecycle::head_base(cfg, &repo.git, base, head).map_err(Fatal::Config)?,
        None => lifecycle::change_base(cfg, &repo.git, base).map_err(Fatal::Config)?,
    };
    let head_snap = match at.head {
        Some(head) => Snapshot::at(repo, head)?,
        None => Snapshot::worktree(repo, &repo::root_paths(cfg), true)?,
    };
    let base_snap = base_rev
        .as_deref()
        .map(|r| Snapshot::at(repo, r))
        .transpose()?;
    let mut snaps: Vec<&Snapshot> = vec![&head_snap];
    snaps.extend(base_snap.as_ref());
    let mut loaded = repo::load(repo, cfg, &snaps, use_cache, false)?;
    let base_corpus = if base_snap.is_some() {
        Some(loaded.corpora.remove(1))
    } else {
        None
    };
    let mut head = loaded.corpora.remove(0);
    head.covers = match at.head {
        Some(rev) => evidence::load(repo, cfg, Some(rev), false)?,
        None => evidence::load(repo, cfg, None, true)?,
    };
    let diff = base_rev
        .as_deref()
        .map(|r| Diff::read(&repo.git, r, true))
        .transpose()
        .map_err(Fatal::Io)?;
    let mut notes = Vec::new();
    if base_rev.is_none() {
        notes.push(lifecycle::no_base_note(cfg, &repo.git, base));
    }
    // A later merge base with `origin/HEAD` replaces an older `--base`: `check`
    // prints a note, and so do these commands (rule 11).
    // With a head commit, the base is the merge base of `--base` and the commit,
    // and no later merge base replaces it.
    if at.head.is_none() {
        notes.extend(lifecycle::raised_note(&repo.git, base, base_rev.as_deref()));
    }
    let (accept, old_plan, accept_tasks) = if !matches!(records, Records::None) {
        let only = match records {
            Records::Of(slug) => Some(slug),
            _ => None,
        };
        let (accept, old_plan) = accept_items(
            repo,
            cfg,
            &head,
            base_corpus.as_ref(),
            base_rev.as_deref(),
            diff.as_ref(),
            only,
        )?;
        let on = acceptance::need_on(cfg, &repo.git, base_rev.as_deref()).map_err(Fatal::Io)?;
        (accept, old_plan, on)
    } else {
        (HashMap::new(), HashMap::new(), false)
    };
    Ok(View {
        head,
        base: base_corpus,
        base_rev,
        diff,
        notes,
        branch: cfg.change_approval == Approval::Branch,
        accept,
        old_plan,
        accept_tasks,
        git: repo.git.clone(),
    })
}

/// The record item of each change that needs a record, and the note of each change
/// whose plan is old, both by slug.
type AcceptMaps = (HashMap<String, AcceptItem>, HashMap<String, String>);

/// The item `accept` of each open change that has an approved plan and needs a
/// record, by the rule of `acceptance::need_for_change`. The map is empty with
/// the acceptance off (the profile `lite`), or with no base. A plan of a version
/// before 0.8.0 has no item while its folder has no record, and it has the note
/// of the second map (design 0.8.1, D86).
fn accept_items(
    repo: &Repo,
    cfg: &Config,
    head: &Corpus,
    base: Option<&Corpus>,
    base_rev: Option<&str>,
    diff: Option<&Diff>,
    only: Option<&str>,
) -> Result<AcceptMaps, Fatal> {
    let mut out = HashMap::new();
    let mut notes = HashMap::new();
    // The configuration of the need (D70 item 6): the head and the base tree.
    let nc = match base_rev {
        Some(r) => acceptance::need_config(cfg, &repo.git, r).map_err(Fatal::Io)?,
        None => acceptance::need_config_of_head(cfg),
    };
    for ch in change::collect(head) {
        if only.is_some_and(|slug| slug != ch.slug) {
            continue;
        }
        let approved = ch.plan.as_ref().is_some_and(|p| p.status == "approved");
        if !approved || ch.intent_status() != "accepted" {
            continue;
        }
        let decision =
            acceptance::need_for_change(repo, cfg, &nc, &ch, head, base, base_rev, diff)?;
        if let Some(acceptance::Decision {
            need: Need::No(Some(note)),
            ..
        }) = &decision
        {
            notes.insert(ch.slug.clone(), note.clone());
        }
        if let (Some(d), Some(base_rev), Some(base)) = (&decision, base_rev, base)
            && matches!(d.need, Need::Yes { .. })
        {
            out.insert(
                ch.slug.clone(),
                accept_item(
                    repo,
                    cfg,
                    &nc,
                    (&ch, d.class, &d.roles),
                    (head, base),
                    base_rev,
                    diff,
                )?,
            );
        }
    }
    Ok((out, notes))
}

/// The item `accept` of one change that needs a record. The record is done when
/// the checks of `finish` step 5.2 pass for it (`acceptance.rs`). They pass when
/// the record is valid, its briefs are right, it is fresh and `accepted`, no 2
/// entries are of the same acceptor, and it has the entries that the change
/// needs. A code edit after the
/// acceptance makes it stale, and the item is open again (design 0.8.0, D3 item
/// 9). An open item names the first problem.
fn accept_item(
    repo: &Repo,
    head_cfg: &Config,
    nc: &acceptance::NeedConfig,
    (ch, class, roles): (&Change, Class, &[String]),
    (head, base): (&Corpus, &Corpus),
    base_rev: &str,
    diff: Option<&Diff>,
) -> Result<AcceptItem, Fatal> {
    let item = accept_item_of_record(repo, head_cfg, nc, (ch, class, roles), head, base_rev, diff)?;
    if item.done {
        return Ok(item);
    }
    // The stop rule (D74 item 5): the count after the last approval of the plan can
    // be 2 or more while the record of the head is not valid, fresh and accepted.
    // Then the item is the item of a person, and an agent starts no third run.
    let path = format!("{}/{}", ch.dir, record::FILE_NAME);
    let committed = repo
        .git
        .read_at(&[("HEAD".to_string(), path)])
        .map_err(Fatal::Io)?
        .into_iter()
        .next()
        .flatten();
    let state = committed.as_deref().map(|b| acceptance::state_of(Some(b)));
    let sf = acceptance::stop_facts(
        head_cfg,
        nc,
        &repo.git,
        base_rev,
        &ch.dir,
        state,
        (base, head),
    )
    .map_err(Fatal::Io)?;
    if sf.since.len() >= 2 {
        return Ok(AcceptItem {
            done: false,
            person: true,
            text: acceptance::wait_text(&ch.slug, &sf.since, sf.branch),
            tie: None,
        });
    }
    Ok(item)
}

/// The prompt of the acceptor (design 0.8.0, D75 item 1): the command with the
/// absolute root of the repository, as one shell word in single quotes (a `'` in
/// the root becomes `'\''`). The acceptor runs it as its first call, so the builder
/// writes about 80 bytes and no word of the brief. With `follow_up`, it is the
/// command of the follow-up (D73 item 10).
pub(crate) fn prompt_line(root: &std::path::Path, slug: &str, follow_up: bool) -> String {
    let root = root.to_string_lossy().replace('\'', "'\\''");
    let form = if follow_up { " --follow-up" } else { "" };
    format!("cd '{root}' && spec-dna accept {slug}{form} --brief")
}

/// `text` as one shell word in single quotes. A `'` in `text` becomes `'\''`.
fn shell_word(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The paths of a refusal, each in backticks, with a comma between them.
fn quote_paths(paths: &[String]) -> String {
    paths
        .iter()
        .map(|p| format!("`{p}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Who runs the prompt: the agent `acceptor` where the harness writes it, else any
/// agent that did not build the change (D71 item 4).
pub(crate) fn acceptor_phrase(cfg: &Config) -> &'static str {
    if cfg
        .harness
        .as_ref()
        .is_some_and(|h| h.on(crate::harness::Role::Acceptor))
    {
        "one agent `acceptor`"
    } else {
        "one agent that did not build the change"
    }
}

/// The first words of an item of `next` for a finding of
/// [`acceptance::section_stop`]: the file of the change and the finding.
fn invalid_item(slug: &str, d: &crate::diag::Diag) -> String {
    let which = if d.path.ends_with("/spec.md") {
        "spec"
    } else {
        "plan"
    };
    format!(
        "the {which} of the change `{slug}` has an item that is not valid ({} at {}:{}: {})",
        d.code.code(),
        d.path,
        d.line,
        d.message
    )
}

/// The item `accept` for the record of the change, with no stop rule.
fn accept_item_of_record(
    repo: &Repo,
    head_cfg: &Config,
    nc: &acceptance::NeedConfig,
    (ch, class, roles): (&Change, Class, &[String]),
    head: &Corpus,
    base_rev: &str,
    diff: Option<&Diff>,
) -> Result<AcceptItem, Fatal> {
    let slug = &ch.slug;
    let path = format!("{}/{}", ch.dir, record::FILE_NAME);
    let open = |text: String| AcceptItem {
        done: false,
        text,
        person: false,
        tie: None,
    };
    // The head reads the paths; the codes follow the configuration of the need.
    let cfg = nc.gate();
    let on = |c: Code| !cfg.is_off(c);
    // `finish` reads the record of `HEAD`, and its step 0 refuses an uncommitted
    // record. The item is done only for a committed record.
    // One command reads the record of `HEAD` and of the index.
    let mut stored = repo
        .git
        .read_at(&[
            ("HEAD".to_string(), path.clone()),
            (String::new(), path.clone()),
        ])
        .map_err(Fatal::Io)?
        .into_iter();
    let committed = stored
        .next()
        .flatten()
        .map(|b| String::from_utf8_lossy(&b).into_owned());
    let in_index = stored.next().flatten().is_some();
    // A link or a file over the limit is not read: it is no record.
    let on_disk = match crate::git::read_limited(&repo.root.join(&path), acceptance::READ_LIMIT) {
        crate::git::Limited::Bytes(b) => Some(String::from_utf8_lossy(&b).into_owned()),
        crate::git::Limited::Absent => None,
        other => {
            return Ok(open(format!(
                "{}. Then commit the record alone, and run `spec-dna finish {slug}`",
                acceptance::unreadable_message(&path, &other)
            )));
        }
    };
    let tracked = committed.is_some();
    // A record that `HEAD` has and that the working tree or the index deleted
    // (change `finish-merged-work`, rule 11). A file on disk with another text
    // keeps the items of an edit.
    if let Some(c) = &committed
        && on_disk
            .as_ref()
            .is_none_or(|d| !in_index && record::to_lf(c.as_bytes()) == record::to_lf(d.as_bytes()))
    {
        return Ok(open(format!(
            "the record `{path}` is deleted: commit the deletion, then start {} with the prompt `{}`",
            acceptor_phrase(head_cfg),
            prompt_line(&repo.root, slug, false)
        )));
    }
    let text = match (committed, on_disk) {
        (None, None) => {
            // `accept` refuses while the work has an edit that `HEAD` does not have
            // (D80 item 4), so the prompt line would end with exit code 1.
            let intent_dirs = lifecycle::intent_dirs(head_cfg);
            let is_code = |p: &str| crate::tree::is_code_path(head_cfg, p, &intent_dirs);
            let scope = crate::accept::scope_of(head_cfg, ch, head);
            let edited = crate::accept::refused_paths(repo, &ch.dir, &scope, &is_code)?;
            if !edited.is_empty() {
                return Ok(open(format!(
                    "the work has an edit that `HEAD` does not have: {}: commit the work, then run `spec-dna next` again",
                    quote_paths(&edited)
                )));
            }
            // The acceptor edits neither the spec nor the plan, so an item that is
            // not valid goes to the builder first (D88).
            let sections = acceptance::sections_of(cfg, &repo.git, Some(base_rev), ch, head)
                .map_err(Fatal::Io)?;
            if let Some(d) = acceptance::section_stop(cfg, &sections) {
                return Ok(open(format!(
                    "{}; the builder fixes it and commits, and then starts the acceptor",
                    invalid_item(slug, d)
                )));
            }
            return Ok(open(format!(
                "start {} with the prompt `{}`, and add no word; it writes and commits the record",
                acceptor_phrase(head_cfg),
                prompt_line(&repo.root, slug, false)
            )));
        }
        // CRLF and LF are one record (ADR 0019).
        (Some(c), Some(d)) if record::to_lf(c.as_bytes()) == record::to_lf(d.as_bytes()) => c,
        (_, on_disk) => {
            // The commit of a record that a rule refuses fails, so the item
            // names the problem before it asks for the commit.
            if let Some(text) = on_disk {
                let sections = acceptance::sections_of(cfg, &repo.git, Some(base_rev), ch, head)
                    .map_err(Fatal::Io)?;
                if let Some(d) = acceptance::section_stop(cfg, &sections) {
                    let item = invalid_item(slug, d);
                    let word = shell_word(&path);
                    // A record of `HEAD` can hold the acknowledgement of a
                    // person, so this item does not ask to delete it. A record
                    // that `HEAD` does not have can be in the index after a
                    // refused commit, and the next commit would take that copy.
                    return Ok(open(if tracked {
                        format!(
                            "{item}; restore the committed record with `git restore --staged --worktree -- {word}`; the builder fixes the item and commits; then run `spec-dna next {slug}` again"
                        )
                    } else {
                        format!(
                            "{item}; delete the uncommitted record `{path}`, and take it out of the index with `git rm --cached --force --ignore-unmatch -- {word}`; the builder fixes the item and commits, and then starts the acceptor"
                        )
                    }));
                }
                if on(Code::AcceptanceInvalid) {
                    let (_, problems) = acceptance::read_record(
                        head_cfg,
                        &String::from_utf8_lossy(&record::to_lf(text.as_bytes())),
                        slug,
                        acceptance::plan_facts(ch, head),
                        acceptance::Place::Folder,
                    );
                    if let Some(first) = problems.first() {
                        return Ok(open(format!(
                            "the record `{path}` has an edit that `HEAD` does not have, and it is not valid (SD928: {first}); fix the record, then commit it alone"
                        )));
                    }
                }
            }
            return Ok(open(format!(
                "the record `{path}` has an edit that `HEAD` does not have: commit the record alone, then run `spec-dna finish {slug}`"
            )));
        }
    };
    let (rec, mut problems): (Option<Record>, Vec<String>) = acceptance::read_record(
        head_cfg,
        &text,
        slug,
        acceptance::plan_facts(ch, head),
        acceptance::Place::Folder,
    );
    // The checks of `finish` step 5.2, by the one function that `finish` uses:
    // a check that is off stops neither of them.
    // The reasons go on to the check for a follow-up, which would read them again.
    let (stale, stale_why) = match &rec {
        Some(r) if on(Code::AcceptanceStale) => {
            let plan = acceptance::PlanScope::of(ch, head);
            acceptance::stale_with(head_cfg, &repo.git, r, diff, &plan, Some(base_rev), false)
                .map_err(Fatal::Io)?
        }
        _ => (None, Vec::new()),
    };
    if on(Code::AcceptanceInvalid)
        && let Some(r) = &rec
    {
        problems.extend(
            acceptance::brief_problems(head_cfg, &repo.git, base_rev, &ch.dir, r)
                .map_err(Fatal::Io)?,
        );
    }
    let first = problems.first().cloned().unwrap_or_default();
    let sections =
        acceptance::sections_of(cfg, &repo.git, Some(base_rev), ch, head).map_err(Fatal::Io)?;
    let ack = match &rec {
        Some(r) if on(Code::RecordCommitInvalid) || on(Code::AckMissing) => acceptance::ack_facts(
            head_cfg,
            nc,
            &repo.git,
            base_rev,
            (&ch.dir, &ch.slug),
            (&r.acknowledged_by, r.deviations.len()),
        )
        .map_err(Fatal::Io)?,
        _ => acceptance::AckFacts::default(),
    };
    let Some((code, messages)) = acceptance::first_stop(
        cfg,
        (class, nc.higher_risk_acceptors, roles),
        rec.as_ref(),
        problems,
        stale,
        &sections,
        (None, &ack),
    ) else {
        // With each check on, the record is valid, fresh and accepted. With a check
        // off, the text says only that the checks that are on passed.
        let all_on = [
            Code::AcceptanceInvalid,
            Code::AcceptanceStale,
            Code::AcceptanceRejected,
            Code::SelfAccepted,
            Code::RecordCommitInvalid,
            Code::AcceptorMissing,
            Code::AckMissing,
            Code::RecordIncomplete,
            Code::DeviationInvalid,
            Code::DeviationUnresolved,
        ]
        .into_iter()
        .all(on);
        return Ok(AcceptItem {
            done: true,
            person: false,
            text: if all_on && rec.is_some() {
                format!("the record `{path}` is valid, fresh and accepted")
            } else {
                format!("the record `{path}` passes the checks that are on")
            },
            tie: None,
        });
    };
    // The tie of a base follow-up that the record item names (D140).
    let mut tie: Option<change::Tie> = None;
    let item = open(match code {
        Code::AcceptanceInvalid if rec.is_none() => {
            format!("the record `{path}` does not read ({first}); the acceptor fixes it")
        }
        Code::AcceptanceInvalid => {
            format!("the record `{path}` is not valid ({first}); the acceptor fixes it")
        }
        Code::AcceptanceStale => {
            let message = messages.first().map_or("", String::as_str);
            let cause = acceptance::stale_cause(message);
            let who = acceptor_phrase(head_cfg);
            let intent_dirs = lifecycle::intent_dirs(head_cfg);
            let is_code = |p: &str| crate::tree::is_code_path(head_cfg, p, &intent_dirs);
            let scope = crate::accept::scope_of(head_cfg, ch, head);
            // `accept` refuses while the work has an edit that `HEAD` does not have,
            // so each form of the item asks for the commit first (D80 item 4).
            let edited = crate::accept::refused_paths(repo, &ch.dir, &scope, &is_code)?;
            // A cause of the base is the cause of a base follow-up (D137): an
            // uncommitted edit is one more clause (change `finish-merged-work`,
            // rule 7).
            let of_the_base = acceptance::of_the_base(message);
            let base_changed = acceptance::base_cause(message).is_some();
            let clause = if of_the_base && !edited.is_empty() {
                format!(
                    "; first commit {}: `accept` refuses an uncommitted edit",
                    quote_paths(&edited)
                )
            } else {
                String::new()
            };
            let plan_scope = acceptance::PlanScope::of(ch, head);
            let changed: Vec<String> = diff
                .map(|d| d.files.iter().map(|f| f.0.clone()).collect())
                .unwrap_or_default();
            let check = || {
                crate::accept::follow_up_check(&crate::accept::FollowCtx {
                    repo,
                    cfg: head_cfg,
                    slug,
                    folder: &ch.dir,
                    base_rev: Some(base_rev),
                    scope: &scope,
                    changed: &changed,
                    is_code: &is_code,
                    diff,
                    plan: &plan_scope,
                    // The reasons are known only when the check of SD929 ran.
                    known_stale: rec
                        .as_ref()
                        .filter(|_| on(Code::AcceptanceStale))
                        .map(|r| (r, &stale_why[..])),
                    known_edited: Some(&edited),
                })
            };
            // A fix of a note after the record needs no full run (D73 item 10). The
            // item names the follow-up only when `accept --follow-up` does not refuse.
            // A cause of the base names a base follow-up only, and never a note
            // follow-up.
            let follow = if of_the_base && !edited.is_empty() {
                crate::accept::FollowCheck::Refused(String::new())
            } else if of_the_base && base_changed {
                match check()? {
                    crate::accept::FollowCheck::Callable => {
                        crate::accept::FollowCheck::Refused(String::new())
                    }
                    other => other,
                }
            } else if of_the_base {
                crate::accept::FollowCheck::Refused(String::new())
            } else if !edited.is_empty() {
                crate::accept::FollowCheck::Uncommitted(edited)
            } else if cause == "the code changed after the acceptance" {
                check()?
            } else {
                crate::accept::FollowCheck::Refused(String::new())
            };
            match follow {
                crate::accept::FollowCheck::Callable => format!(
                    "the record is stale after a fix of an open note: start {who} with the prompt `{}`, and add no word; it writes and commits the follow-up",
                    prompt_line(&repo.root, slug, true)
                ),
                crate::accept::FollowCheck::Base(t) => {
                    tie = Some(t);
                    format!(
                        "the record `{path}` is stale, because {cause}: start {who} with the prompt `{}`, and add no word; it checks the diff of the base and commits a base follow-up",
                        prompt_line(&repo.root, slug, true)
                    )
                }
                crate::accept::FollowCheck::Uncommitted(paths) => format!(
                    "the record `{path}` is stale, because {cause}; the work has an edit that `HEAD` does not have: {}: commit the work, then run `spec-dna next` again",
                    quote_paths(&paths)
                ),
                crate::accept::FollowCheck::Refused(why) => {
                    // The cause of the refusal is the first part of its message.
                    let no_base = match why.split("; ").next() {
                        Some(first) if base_changed && !first.is_empty() => {
                            format!("; no base follow-up: {first}")
                        }
                        _ => String::new(),
                    };
                    let both = acceptance::both_changed_cause(message)
                        .map(|b| format!("; {b}"))
                        .unwrap_or_default();
                    format!(
                        "the record `{path}` is stale, because {cause}{both}: delete it, commit, and start {who} with the prompt `{}` again{clause}{no_base}",
                        prompt_line(&repo.root, slug, false)
                    )
                }
            }
        }
        Code::AcceptanceRejected => format!(
            "the record `{path}` says `rejected`: fix each finding in the code, delete the record, commit, and accept again"
        ),
        Code::SelfAccepted => format!(
            "the record `{path}` is not accepted ({}); run `spec-dna accept {slug}` again with another agent",
            messages.first().map_or("", String::as_str)
        ),
        _ => messages.into_iter().next().unwrap_or_default(),
    });
    // The acknowledgement is the act of an approver (design 0.8.0, D3 item 10): the
    // agent does not run `approve`, so the item is an item of a person.
    Ok(AcceptItem {
        person: matches!(code, Code::AckMissing | Code::RecordCommitInvalid),
        tie,
        ..item
    })
}

/// The evidence of the requirements that the change adds or changes.
struct Proof {
    /// The number of such requirements.
    total: usize,
    /// The targets `<id>#<key>` that have no full evidence.
    missing: Vec<String>,
    /// The targets of `missing` that a partial `covers:` tag names, each with
    /// the first tag as `<path>:<line>`.
    partial: Vec<(String, String)>,
}

pub struct Ctx<'a> {
    view: &'a View,
    /// The changes of the working tree.
    pub changes: Vec<Change>,
    evidence: OnceCell<Evidence>,
}

impl<'a> Ctx<'a> {
    pub fn new(view: &'a View) -> Ctx<'a> {
        Ctx {
            view,
            changes: change::collect(&view.head),
            evidence: OnceCell::new(),
        }
    }

    /// True if a file of `Files` differs from the base. `None` if the base is
    /// unknown, so that the diff is unknown. A file of the folder of the change
    /// does not count. A file that differs only in the version of a marker does
    /// not count (design 0.9.2, D142; see `marker_edit_only`).
    fn files_changed(&self, ch: &Change) -> Option<bool> {
        let diff = self.view.diff.as_ref()?;
        let files = ch.files(&self.view.head);
        let work: Vec<&(String, PathChange)> = diff
            .files
            .iter()
            .filter(|(p, _)| acceptance::is_work_path(&ch.dir, &files, p))
            .collect();
        // An added or a deleted file is work. So is each file with a text that
        // git or the size limit does not give.
        if work.iter().any(|(_, c)| *c != PathChange::Modified) {
            return Some(true);
        }
        Some(!work.is_empty() && !self.marker_edit_only(work.iter().map(|(p, _)| p.as_str())))
    }

    /// Rule M (design 0.9.2, D142): true if the text of each path at the base
    /// and in the tree now differs only in the version of a marker. Both texts
    /// are UTF-8 and have the same number of lines. Each pair of lines is equal,
    /// or `floor::without_version` gives the same text for both. A path that
    /// cannot be read, or a git error, gives false: it is work.
    fn marker_edit_only<'p>(&self, paths: impl Iterator<Item = &'p str>) -> bool {
        // A text of more than this size is no file of a marker edit.
        const LIMIT: usize = 1 << 20;
        let Some(base) = self.view.base_rev.as_deref() else {
            return false;
        };
        let paths: Vec<&str> = paths.collect();
        let mut now = Vec::new();
        for p in &paths {
            match self.view.git.head_file_limited(p, LIMIT) {
                Ok(Some(b)) => now.push(b),
                _ => return false,
            }
        }
        // A marker edit changes a line that holds a marker, so a text with no such
        // line is work. This test reads no git data.
        let has_marker = |b: &Vec<u8>| {
            std::str::from_utf8(b).is_ok_and(|t| {
                t.split('\n')
                    .any(|l| floor::without_version(l.trim_end_matches('\r'), true).is_some())
            })
        };
        if !now.iter().all(has_marker) {
            return false;
        }
        let specs: Vec<(String, String)> = paths
            .iter()
            .map(|p| (base.to_string(), p.to_string()))
            .collect();
        let Ok(then) = self.view.git.read_at(&specs) else {
            return false;
        };
        // A change of the mode (also of a link) is work, with or without a marker.
        let owned: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
        let (Ok(before), Ok(after)) = (
            self.view.git.tree_entries_at(base, &owned),
            self.view.git.tree_entries_at("HEAD", &owned),
        ) else {
            return false;
        };
        let modes = |v: &[(String, String, Vec<u8>)]| -> Vec<(Vec<u8>, String)> {
            let mut m: Vec<_> = v
                .iter()
                .map(|(mode, _, p)| (p.clone(), mode.clone()))
                .collect();
            m.sort();
            m
        };
        if modes(&before) != modes(&after) {
            return false;
        }
        then.iter().zip(&now).all(|(old, new)| {
            let (Some(Ok(old)), Ok(new)) = (
                old.as_deref().map(std::str::from_utf8),
                std::str::from_utf8(new),
            ) else {
                return false;
            };
            let (old, new): (Vec<&str>, Vec<&str>) =
                (old.split('\n').collect(), new.split('\n').collect());
            // The same text gives no marker edit: a change of the mode is work.
            old != new
                && old.len() == new.len()
                && old.iter().zip(&new).all(|(a, b)| {
                    // A carriage return at the end of a line is not part of the marker.
                    let (ta, tb) = (a.trim_end_matches('\r'), b.trim_end_matches('\r'));
                    a == b
                        || floor::without_version(ta, true)
                            .is_some_and(|x| floor::without_version(tb, true) == Some(x))
                })
        })
    }

    /// The merge of the work of a change whose files the base has already
    /// (design 0.9.0, D132; change `finish-merged-work`, rules 2 and 9): the
    /// newest commit of the first-parent line of the base, from the commit that
    /// added `plan.md`, whose diff against its first parent changes a file of
    /// `Files` and a file of the folder of the change. `None` if no such commit
    /// exists, if the base has no plan, in a shallow clone, and on a git error.
    fn merged_in(&self, ch: &Change) -> Option<String> {
        let files = ch.files(&self.view.head);
        let plan = &self.view.head.docs[ch.plan.as_ref()?.doc as usize].path;
        let base = self.view.base_rev.as_deref()?;
        let anchor = self.view.git.plan_anchor(Some(base), plan).ok()??;
        acceptance::merge_of_work(&self.view.git, &anchor, base, &ch.dir, &files).ok()?
    }

    /// The same rule as the check of the evidence in `finish`: a delta gives the
    /// requirements (an `ADD` or `CHANGE` line). With no delta line, the
    /// requirements are those whose hash differs from the base. If another change
    /// has a changed file in the diff, only the documents of `Files` count.
    fn proof(&self, ch: &Change) -> Proof {
        let head = &self.view.head;
        let lines = ch.delta(head);
        let mut targets: Vec<(String, String)> = Vec::new();
        if !lines.is_empty() {
            for l in &lines {
                if let Ok(d) = &l.parsed
                    && d.verb != Verb::Remove
                {
                    targets.push((d.id.clone(), d.key.clone()));
                }
            }
        } else if let (Some(base), Some(diff)) = (&self.view.base, &self.view.diff) {
            let files = ch.files(head);
            let others = self
                .changes
                .iter()
                .filter(|c| c.dir != ch.dir)
                .any(|c| diff.under(&c.dir).next().is_some());
            for r in lifecycle::requirement_changes(base, head, lifecycle::requirement_doc) {
                if r.kind != ReqChangeKind::Removed
                    && (!others || change::in_scope(&files, &r.path))
                {
                    targets.push((r.doc, r.key));
                }
            }
        }
        let mut missing = Vec::new();
        let mut partial = Vec::new();
        for (id, key) in &targets {
            let (full, part) = self.evidence_of(id, key);
            if full {
                continue;
            }
            let target = format!("{id}#{key}");
            if let Some(at) = part {
                partial.push((target.clone(), at));
            }
            missing.push(target);
        }
        Proof {
            total: targets.len(),
            missing,
            partial,
        }
    }

    /// The number of requirements that the change adds or changes, that have a
    /// partial `covers:` tag, and that have no full evidence. It counts at each
    /// stage.
    pub fn partial(&self, ch: &Change) -> usize {
        self.proof(ch).partial.len()
    }

    /// The evidence of a requirement: true if it has full evidence (a full
    /// `covers:` tag, a `verified-by` marker, or the `verified-by` of its
    /// document), and the first partial `covers:` tag as `<path>:<line>`. A
    /// requirement that the tree does not have yet (an `ADD` line) has full
    /// evidence if a full `covers:` tag names it.
    fn evidence_of(&self, id: &str, key: &str) -> (bool, Option<String>) {
        let head = &self.view.head;
        let ev = self.evidence.get_or_init(|| Evidence::build(head).0);
        if let Res::Found(d, None, _) = head.resolve(id) {
            let doc = &head.docs[d as usize];
            if let Some(r) = doc.req(key) {
                return (
                    !ev.of(d, doc, r).is_empty(),
                    ev.partial_of(d, r).first().cloned(),
                );
            }
        }
        let want = same_target(head, &format!("{id}#{key}"));
        let mut tags = head
            .covers
            .iter()
            .filter(|c| same_target(head, &c.target) == want);
        let full = tags.clone().any(|c| !c.partial);
        let part = tags
            .find(|c| c.partial)
            .map(|c| format!("{}:{}", c.path, c.line));
        (full, part)
    }

    /// The items for the open concerns (SD919) and the open questions (SD922)
    /// of the spec. A change with no spec has none.
    fn clarify_items(head: &Corpus, ch: &Change) -> Vec<Item> {
        let Some(a) = &ch.spec else {
            return Vec::new();
        };
        let dir = &ch.dir;
        let concerns = change::open_concerns(&head.docs[a.doc as usize]).len();
        let questions = ch.open_questions(head).len();
        let mut out = Vec::new();
        if concerns > 0 {
            out.push(item(
                false,
                Step::Clarify,
                format!("resolve {concerns} open concern(s) in `{dir}/spec.md` (SD919)"),
            ));
        }
        if questions > 0 {
            out.push(item(
                false,
                Step::Clarify,
                format!("resolve {questions} open question(s) in `{dir}/spec.md` (SD922)"),
            ));
        }
        out
    }

    /// The end of a line that asks for an approval. With the branch rule, an
    /// approver commits the `status` line alone, so that the commit counts
    /// (design 0.7.0, D7 and D11).
    fn alone(&self) -> &'static str {
        if self.view.branch {
            ": an approver commits the `status` line alone"
        } else {
            ""
        }
    }

    /// Derives the stage of a change and its checklist. The stage is the first
    /// row of the table of the design that matches.
    pub fn derive(&self, ch: &Change) -> Report {
        let head = &self.view.head;
        let slug = &ch.slug;
        let dir = &ch.dir;
        let intent = ch.intent_status();
        let spec = ch.spec.as_ref().map_or("", |a| a.status.as_str());
        let plan = ch.plan.as_ref().map_or("", |a| a.status.as_str());
        let higher = ch.class == Class::HigherRisk;
        let report = |stage, items: Vec<Item>, next_task| Report {
            stage,
            items: limit(items),
            record: None,
            next_task,
        };
        if intent == "closed" {
            return report(
                Stage::Closed,
                vec![
                    item(
                        true,
                        Step::Plan,
                        "the intent is closed: the change does not proceed",
                    ),
                    item(
                        false,
                        Step::Finish,
                        format!("run `spec-dna finish {slug}` to delete the folder `{dir}`"),
                    ),
                ],
                None,
            );
        }
        let alone = self.alone();
        if intent != "accepted" {
            let mut items = Self::clarify_items(head, ch);
            items.push(if ch.intent.is_none() {
                item(
                    false,
                    Step::Plan,
                    format!(
                        "write `{dir}/intent.md` with `spec-dna new intent {slug}`, then set `status: accepted` in it{alone}"
                    ),
                )
            } else if ch.class_unset {
                // The class comes first: an approval commit changes the
                // `status` line alone.
                item(
                    false,
                    Step::Plan,
                    format!(
                        "write `class: routine` or `class: higher-risk` in the front matter of {dir}/intent.md and commit it, then set `status: accepted`{alone}"
                    ),
                )
            } else {
                item(
                    false,
                    Step::Plan,
                    format!("set `status: accepted` in {dir}/intent.md{alone}"),
                )
            });
            return report(Stage::Plan, items, None);
        }
        let intent_done = item(true, Step::Plan, "the intent is accepted");
        // The class decides the next artifact, so an accepted intent with no
        // class stays at the stage `plan`.
        if ch.class_unset {
            return report(
                Stage::Plan,
                vec![
                    intent_done,
                    item(
                        false,
                        Step::Plan,
                        format!(
                            "write `class: routine` or `class: higher-risk` in the front matter of {dir}/intent.md; until then `check` reads the change as `routine`"
                        ),
                    ),
                ],
                None,
            );
        }
        if higher && spec != "approved" {
            let mut items = vec![intent_done];
            if ch.spec.is_none() {
                items.push(item(
                    false,
                    Step::Specify,
                    format!("write `{dir}/spec.md` with `spec-dna new spec {slug}`"),
                ));
            } else {
                let lines = ch.delta(head).len();
                if lines == 0 {
                    items.push(item(
                        false,
                        Step::Specify,
                        "write the lines of the `Delta` section (ADD, CHANGE or REMOVE)",
                    ));
                } else {
                    items.push(item(
                        true,
                        Step::Specify,
                        format!("the `Delta` section has {lines} line(s)"),
                    ));
                }
            }
            items.extend(Self::clarify_items(head, ch));
            // A line to approve a file that does not exist would be false.
            if ch.spec.is_some() {
                items.push(item(
                    false,
                    Step::Specify,
                    format!("set `status: approved` in {dir}/spec.md{alone}"),
                ));
            }
            return report(Stage::Design, items, None);
        }
        let mut done = vec![intent_done];
        if higher {
            done.push(item(true, Step::Specify, "the spec is approved"));
        }
        // A routine change with an approved plan that lists no files edits no
        // file. The build step then has no test of the diff. A higher-risk
        // change has a delta, so it keeps the test. For each plan, the build
        // step is done only when no task of `Order` is open (0.7.1).
        let no_files = !higher && plan == "approved" && ch.no_files(head);
        let changed = self.files_changed(ch);
        let all_tasks_closed = {
            let t = tasks(ch, head, self.view.accept_tasks);
            t.done + t.skipped + t.finish == t.total
        };
        // The work can be in the base already (rule 5 of `carry-fixes`): a
        // commit of an earlier pull request holds a file of `Files` and a file
        // of the folder. The walk of git runs for a change that needs it only.
        let merged =
            if plan == "approved" && all_tasks_closed && !no_files && changed == Some(false) {
                self.merged_in(ch)
            } else {
                None
            };
        let build_done =
            all_tasks_closed && (no_files || changed == Some(true) || merged.is_some());
        if plan != "approved" || !build_done {
            let mut items = done;
            let mut next_task = None;
            let approved = plan == "approved";
            if ch.plan.is_none() {
                items.push(item(
                    false,
                    Step::WritePlan,
                    format!(
                        "write `{dir}/plan.md` with `spec-dna new plan {slug}`: `Files`, the task list of `Order`, `Risks` and `Proof`"
                    ),
                ));
            } else if approved {
                items.push(item(true, Step::WritePlan, "the plan is approved"));
                // This line is before the tasks, so that an open task or the
                // edit of the stage stays the last line.
                if no_files {
                    items.push(item(true, Step::Execute, NO_FILES_LINE));
                }
            }
            // A paragraph under `Files` lists no path. A draft plan gets the
            // line first, so that the approval stays the last line.
            if !approved && ch.files_paragraph_only(head) && ch.files(head).is_empty() {
                items.push(item(
                    false,
                    Step::WritePlan,
                    crate::change::FILES_PARAGRAPH_LINE,
                ));
            }
            // The tasks of the plan, also if the plan is a draft.
            let t = tasks(ch, head, self.view.accept_tasks);
            if t.total > 0 {
                let skipped = match t.skipped {
                    0 => String::new(),
                    n => format!(", {n} not needed"),
                };
                let finish = match t.finish {
                    0 => String::new(),
                    n => format!(", {n} for `finish`"),
                };
                items.push(item(
                    t.done + t.skipped + t.finish == t.total,
                    Step::Execute,
                    format!(
                        "tasks of `Order`: {} of {} done{skipped}{finish}",
                        t.done, t.total
                    ),
                ));
            }
            let after_task = items.len() + usize::from(t.next.is_some());
            if let Some(task) = &t.next {
                items.push(if task.by_person() {
                    person_item(Step::Execute, task_line(task))
                } else {
                    item(false, Step::Execute, task_line(task))
                });
                next_task = Some(task.clone());
            }
            if !approved {
                if ch.plan.is_some() {
                    items.push(item(
                        false,
                        Step::WritePlan,
                        format!("set `status: approved` in {dir}/plan.md{alone}"),
                    ));
                }
            } else if !no_files && !(changed == Some(true) && !all_tasks_closed) {
                // A file of `Files` differs and a task is open: the open task
                // is the last line, so this line would be false.
                let files = ch.files(head);
                items.push(item(
                    false,
                    Step::Execute,
                    if files.is_empty() && ch.files_paragraph_only(head) {
                        crate::change::FILES_PARAGRAPH_LINE.to_string()
                    } else if files.is_empty() {
                        match ch.files_not_paths(head).first() {
                            Some(item) => format!(
                                "the items of `Files` in {dir}/plan.md are not paths, so it lists no path (the first is \"{item}\"); write each path or glob in a code span, as `src/valve.py`"
                            ),
                            None => format!(
                                "add the paths of the work to `Files` in {dir}/plan.md: it lists none"
                            ),
                        }
                    } else if changed.is_none() {
                        "change a file of `Files`; the base is unknown, so pass --base <rev>"
                            .to_string()
                    } else {
                        format!(
                            "change a file that `Files` of {dir}/plan.md lists: none differs from the base"
                        )
                    },
                ));
            }
            // Only tasks of a person are open, and no step of an agent is open
            // after the task (for example a file of `Files` to change). Then
            // this line is the last line (design 0.8.0, D64). A step of an
            // agent stays the last line, and so does the approval of a draft
            // plan.
            if approved
                && let Some(task) = next_task.as_ref().filter(|t| t.by_person())
                && only_person_open(ch, head, self.view.accept_tasks)
                && !items[after_task..].iter().any(|i| !i.done && !i.person)
            {
                items.push(person_item(
                    Step::Execute,
                    format!(
                        "wait for a person: task {} is a task of a person; an agent does not tick it",
                        task.id
                    ),
                ));
            }
            return report(Stage::Build, items, next_task);
        }
        let mut items = done;
        items.push(item(true, Step::WritePlan, "the plan is approved"));
        items.push(item(
            true,
            Step::Execute,
            if no_files {
                NO_FILES_LINE.to_string()
            } else if let Some(id) = &merged {
                format!(
                    "the files of `Files` are in the base already (since {})",
                    short(id)
                )
            } else {
                "a file of `Files` differs from the base".to_string()
            },
        ));
        let proof = self.proof(ch);
        if !proof.missing.is_empty() {
            let (m, n, p) = (proof.missing.len(), proof.total, proof.partial.len());
            items.push(item(
                false,
                Step::Test,
                if p == 0 {
                    format!(
                        "{m} of {n} requirement(s) that the change adds or changes have no evidence"
                    )
                } else {
                    format!(
                        "{m} of {n} requirement(s) that the change adds or changes have no full evidence; {p} of them have a partial `covers:` tag only"
                    )
                },
            ));
            for target in proof.missing.iter().take(5) {
                let at = proof.partial.iter().find(|(t, _)| t == target);
                items.push(item(
                    false,
                    Step::Test,
                    match at {
                        Some((_, at)) => format!(
                            "`{target}` has a partial `covers:` tag only ({at}); add a test that covers all of it"
                        ),
                        None => format!("add `covers: {target}` in a test file"),
                    },
                ));
            }
            return report(Stage::Test, items, None);
        }
        items.push(item(
            true,
            Step::Test,
            if proof.total == 0 {
                "the change adds or changes no requirement".to_string()
            } else {
                format!(
                    "each of the {} requirement(s) that the change adds or changes has evidence",
                    proof.total
                )
            },
        ));
        // For merged work the proof is a choice (change `finish-merged-work`,
        // rule 10).
        // While the record item names a base follow-up, the item of the proof names
        // the commands of its tie, or the first path with no tie (D140).
        let tie = self.view.accept.get(slug).and_then(|a| a.tie.as_ref());
        items.push(match &merged {
            Some(id) => item(
                true,
                Step::Verify,
                match tie {
                    Some(t) if t.untied.is_none() && !t.commands.is_empty() => format!(
                        "optional for you: the base follow-up runs {}, the checks that the base commits can affect; the other commands of `Proof` of {dir}/plan.md are optional: the code merged earlier (since {})",
                        tied_commands(&t.commands),
                        short(id)
                    ),
                    _ => format!(
                        "optional: the commands of `Proof` of {dir}/plan.md: the code merged earlier (since {}), and a command can be old or can act on a shared environment; read each command before you run it{}",
                        short(id),
                        tie.and_then(|t| t.untied.as_ref()).map_or(String::new(), |p| format!(
                            "; no task ties `{p}` to a command"
                        ))
                    ),
                },
            ),
            None => item(
                false,
                Step::Verify,
                format!("run the proof of {dir}/plan.md: the commands of its `Proof` section"),
            ),
        });
        // One item `review` (design 0.8.0, D71 item 2). For a change that needs a
        // record, it is the record item: the agent that reviews the change writes
        // the record. For another change, it is the item of 0.7.1.
        let record = self.view.accept.get(slug).map(|a| {
            if a.person {
                person_item(Step::Review, a.text.clone())
            } else {
                item(a.done, Step::Review, a.text.clone())
            }
        });
        // For merged work with no record, the diff of the branch holds no work,
        // so the item is done and names the commit (design 0.9.2, D143).
        items.push(record.clone().unwrap_or_else(|| match &merged {
            Some(id) => item(
                true,
                Step::Review,
                format!(
                    "optional: review the commit {id} that merged the work against {dir}/plan.md (`git show {id}`); the diff of the branch holds no work",
                    id = short(id)
                ),
            ),
            None => item(
                false,
                Step::Review,
                format!("review the diff against {dir}/plan.md"),
            ),
        }));
        items.push(item(
            false,
            Step::Finish,
            format!(
                "run `spec-dna finish {slug} --dry-run`, read the diff, then run `spec-dna finish {slug}` and commit the result in the pull request of the code or in a pull request of its own"
            ),
        ));
        Report {
            record: record.filter(|i| !i.done),
            ..report(Stage::Deploy, items, None)
        }
    }
}

/// True if each open task of the plan is a task of a person. A task that
/// closes with `finish`, a duplicate and a closed task are not open.
fn only_person_open(ch: &Change, head: &Corpus, accept_on: bool) -> bool {
    ch.tasks(head)
        .iter()
        .filter(|t| {
            !t.closed() && !t.duplicate && !t.closes_with_finish_or_accept(&ch.slug, accept_on)
        })
        .all(PlanTask::by_person)
}

/// The commands of a tie, as the part `=== proof ===` of the base follow-up brief
/// writes them (D140): `` `<command>` (task <id>: `<path>`) ``, with a comma between
/// 2 items and "and" before the last.
fn tied_commands(commands: &[change::TiedCommand]) -> String {
    let items: Vec<String> = commands
        .iter()
        .map(|c| format!("`{}` (task {}: `{}`)", c.command, c.task, c.path))
        .collect();
    match items.split_last() {
        Some((last, head)) if !head.is_empty() => format!("{} and {last}", head.join(", ")),
        _ => items.join(", "),
    }
}

/// The step of the files of a routine change with a plan that lists no files.
const NO_FILES_LINE: &str = "the plan lists no files: the change edits no file";

/// The text of a task in one line.
fn task_line(t: &PlanTask) -> String {
    let mut s = format!("task {}: {}", t.id, t.text);
    if !t.files.is_empty() {
        let files: Vec<String> = t.files.iter().map(|f| format!("`{f}`")).collect();
        s.push_str(&format!(". Files: {}", files.join(", ")));
    }
    if let Some(v) = &t.verify {
        s.push_str(&format!(". Verify: {v}"));
    }
    s
}

/// A requirement id in a form that two spellings of one document share.
fn same_target(c: &Corpus, target: &str) -> String {
    let Some((id, key)) = target.split_once('#') else {
        return canonical(target);
    };
    match c.resolve(id) {
        Res::Found(d, None, _) => format!("{}#{key}", c.docs[d as usize].id),
        _ => format!("{}#{key}", canonical(id)),
    }
}

/// The area of a delta target: the first folder under the folder of the layer
/// of `requirements`, if the id has one. `requirements/valves/closing` is in
/// the area `valves`, and `requirements/valves` is in no area.
fn target_area(cfg: &Config, id: &str) -> Option<String> {
    let dir = cfg
        .layers
        .layer_of_type(DocType::Requirements)
        .and_then(|i| cfg.layers.layers()[i].dir())
        .unwrap_or("requirements");
    let rest = id.strip_prefix(dir)?.strip_prefix('/')?;
    let (area, tail) = rest.split_once('/')?;
    (!area.is_empty() && !tail.is_empty()).then(|| area.to_string())
}

/// The areas of a change: the `areas` of its intent, then the areas of the
/// targets of its delta. Each area once.
pub fn change_areas(cfg: &Config, ch: &Change, head: &Corpus) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let from_delta = ch
        .delta(head)
        .into_iter()
        .filter_map(|l| l.parsed.ok())
        .filter_map(|d| target_area(cfg, &d.id));
    for a in ch.areas.iter().cloned().chain(from_delta) {
        if !out.contains(&a) {
            out.push(a);
        }
    }
    out
}

/// An open item of `Follow-ups` of an incident.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowUp {
    pub incident: String,
    pub path: String,
    pub line: u32,
    pub text: String,
}

/// The open items of `Follow-ups` (`- [ ]`) of the incidents of a tree (the
/// stage Maintain).
pub fn follow_ups(head: &Corpus) -> Vec<FollowUp> {
    let mut out = Vec::new();
    for d in &head.docs {
        if d.ty != DocType::Incident
            || d.type_failed
            || d.moved_to.is_some()
            || d.generated.is_some()
        {
            continue;
        }
        for i in change::section_items(d, ItemSection::FollowUps) {
            if i.task == Some(false) {
                out.push(FollowUp {
                    incident: d.id.clone(),
                    path: d.path.clone(),
                    line: i.line,
                    text: i.text.split_whitespace().collect::<Vec<_>>().join(" "),
                });
            }
        }
    }
    out
}

/// The skill of an open follow-up of an incident (design 0.7.0, D8). It is
/// not a step of a change, so it is not in `SKILLS`.
const POST_MORTEM: &str = "post-mortem";

const OFF_NOTE: &str = "the change process is off: `[change] policy` is `none`";

/// The short form of a commit.
fn short(rev: &str) -> &str {
    rev.get(..12).unwrap_or(rev)
}

fn task_json(t: &PlanTask) -> String {
    Obj::new()
        .str("id", &t.id)
        .str("text", &t.text)
        .strs("files", &t.files)
        .opt_str("verify", t.verify.as_deref())
        .end()
}

fn opt_task_json(t: Option<&PlanTask>) -> String {
    t.map_or_else(|| "null".to_string(), task_json)
}

/// The proposal of the changes of `which` (ADR 0040): the one entry that
/// `classify`, `next` and `status` share ([`lifecycle::floors`]).
fn floors_of(
    repo: &Repo,
    cfg: &Config,
    view: &View,
    which: lifecycle::Which,
) -> Result<lifecycle::Floors, Fatal> {
    let base = match (&view.base, &view.base_rev, &view.diff) {
        (Some(b), Some(r), Some(d)) => Some((b, r.as_str(), d)),
        _ => None,
    };
    lifecycle::floors(cfg, &repo.git, &view.head, base, which).map_err(Fatal::Io)
}

/// The lines of a block of `classify`: one line for each row that applies (rule 6
/// of the change `wrapper-and-notes`). The person who reads the block needs each
/// path. The messages of SD917, `next` and `status` keep `MAX_REASONS`.
fn row_lines(rows: &[floor::Row]) -> Vec<String> {
    rows.iter()
        .map(|r| format!("  {}: {}", r.floor().name(), r.text))
        .collect()
}

/// The text of the block of one change of `classify` (rule 15).
fn change_block(f: &lifecycle::ChangeFloor) -> String {
    let mut lines = vec![format!(
        "change {}: class {}, proposal {} (moment {})",
        f.slug,
        f.class.unwrap_or("not set"),
        f.proposal.name(),
        f.moment.name()
    )];
    lines.extend(row_lines(&f.rows));
    if let floor::Implements::Fails(id, cause) = &f.implements {
        lines.push(format!(
            "  implements: `{id}` does not count: {}",
            cause.text()
        ));
    }
    lines.push(match f.lifted() {
        Some(id) => format!("  implements: `{id}` holds the contract of this change"),
        None if f.below => format!("  question: {}", floor::QUESTION),
        None => "  the class is at or above the proposal".to_string(),
    });
    lines.join("\n")
}

fn detail_json(o: Obj, d: &floor::Detail) -> Obj {
    match d {
        floor::Detail::LayerDelta { id, layer } => o.str("id", id).str("layer", layer),
        floor::Detail::LayerDiff { id, layer, path } => {
            o.str("id", id).str("layer", layer).str("path", path)
        }
        floor::Detail::Glob { path, glob } => o.str("path", path).str("glob", glob),
        floor::Detail::Size {
            files,
            lines,
            max_files,
            max_lines,
        } => o
            .num("files", files)
            .num("lines", lines)
            .num("max_files", max_files)
            .num("max_lines", max_lines),
        floor::Detail::Owner { path, role } => o.str("path", path).str("role", role),
    }
}

/// The array `rows` of `classify --json` (rule 16): each row that applies.
fn rows_json(rows: &[floor::Row]) -> String {
    json::array(rows.iter().map(|r| {
        detail_json(
            Obj::new()
                .str("row", r.id.name())
                .str("floor", r.floor().name())
                .str("text", &r.text),
            &r.detail,
        )
        .end()
    }))
}

fn change_floor_json(f: &lifecycle::ChangeFloor) -> String {
    Obj::new()
        .str("slug", &f.slug)
        .opt_str("class", f.class)
        .str("proposal", f.proposal.name())
        .str("moment", f.moment.name())
        .bool("below", f.below)
        .opt_str("implements", f.lifted())
        .raw("rows", &rows_json(&f.rows))
        .end()
}

/// `spec-dna classify [<slug>] [--base <rev>] [--head <rev>] [--json]`: the
/// proposal of the class of each change of the diff, or of one change, with its
/// moment and its reasons (ADR 0040, rules 14 to 16). It reads files and git,
/// writes nothing, and never gives exit code 1. With `--head`, it reads the commit
/// and not the working tree and `HEAD`, with the keys of the working tree.
pub fn classify(
    repo: &Repo,
    cfg: &Config,
    slug: Option<&str>,
    at: At,
    json: bool,
    use_cache: bool,
) -> Result<u8, Fatal> {
    if cfg.change_policy == ChangePolicy::None {
        if json {
            println!(
                "{}",
                Obj::new()
                    .str("version", crate::adapters::VERSION)
                    .raw("base", "null")
                    .raw("changes", "[]")
                    .raw("diff", "null")
                    .strs("notes", &[OFF_NOTE.to_string()])
                    .end()
            );
        } else {
            println!("{OFF_NOTE}");
        }
        return Ok(0);
    }
    // A head commit: the reads of git go to that commit (`Git::at_commit`).
    let commit = at
        .head
        .map(|rev| repo.git.commit(rev).ok_or_else(|| head_missing(rev)))
        .transpose()?;
    let head_repo = commit.as_ref().map(|c| Repo {
        git: repo.git.at_commit(c),
        ..repo.clone()
    });
    let repo = head_repo.as_ref().unwrap_or(repo);
    let at = At {
        base: at.base,
        head: commit.as_deref(),
    };
    let view = load_view(repo, cfg, at, use_cache, Records::None)?;
    if let Some(slug) = slug
        && !change::collect(&view.head).iter().any(|c| c.slug == slug)
    {
        let dir = lifecycle::intent_dirs(cfg)
            .first()
            .cloned()
            .unwrap_or_else(|| "<intent folder>".to_string());
        return Err(Fatal::NotFound(format!(
            "no folder `{dir}/{slug}` for the change `{slug}`; a finished change has no proposal"
        )));
    }
    let which = slug.map_or(lifecycle::Which::Diff, lifecycle::Which::Slug);
    let found = floors_of(repo, cfg, &view, which)?;
    if json {
        let diff = found.diff.as_ref().map_or_else(
            || "null".to_string(),
            |d| {
                Obj::new()
                    .str("proposal", d.proposal.name())
                    .str("moment", floor::Moment::Code.name())
                    .raw("rows", &rows_json(&d.rows))
                    .end()
            },
        );
        println!(
            "{}",
            Obj::new()
                .str("version", crate::adapters::VERSION)
                .opt_str("base", view.base_rev.as_deref())
                .raw(
                    "changes",
                    &json::array(found.changes.iter().map(change_floor_json))
                )
                .raw("diff", &diff)
                .strs("notes", &view.notes)
                .end()
        );
        return Ok(0);
    }
    for n in &view.notes {
        println!("note: {n}");
    }
    for f in &found.changes {
        println!("{}", change_block(f));
    }
    if let Some(d) = &found.diff {
        println!("diff: proposal {} (moment code)", d.proposal.name());
        for line in row_lines(&d.rows) {
            println!("{line}");
        }
    }
    if found.changes.is_empty() && found.diff.is_none() {
        println!("no change and no path in the diff");
    }
    Ok(0)
}

/// True where SD917 is on: `lite` and a rule `SD917 = "off"` give no note, no
/// token and no field `proposal` (rules 17 to 19).
fn proposal_on(cfg: &Config) -> bool {
    !cfg.is_off(Code::ClassTooLow)
}

/// True where the proposal of `next` and `status` can show. They print it only
/// for a `routine` change below its proposal, and only a row can raise the
/// proposal. These 2 commands get a row from a high-risk layer, a high-risk
/// path, a watch path or a size limit (`[owners]` gives a row to `classify`
/// with no slug only). With none of them, or with no `routine` change, the
/// floor needs no git call.
fn floor_can_show(cfg: &Config, any_routine: bool) -> bool {
    proposal_on(cfg)
        && any_routine
        && (!cfg.high_risk_layers.is_empty()
            || !cfg.high_risk_paths.is_empty()
            || !cfg.watch_paths.is_empty()
            || cfg.large_change.is_some())
}

/// The most bytes of the line of the note of `next` (rule 17).
const NOTE_MAX: usize = 300;

/// The note of `next` for a change below its proposal (rule 17), or `None`.
fn proposal_note(f: &lifecycle::ChangeFloor) -> Option<String> {
    if !f.below || f.lifted().is_some() {
        return None;
    }
    let head = format!(
        "class `{}` is below the proposal `{}` (moment {}): ",
        f.class.unwrap_or("routine"),
        f.proposal.name(),
        f.moment.name()
    );
    let tail = if f.rows.iter().all(|r| r.id.is_new()) {
        "; raise the class, or name an accepted decision in `implements:`"
    } else {
        "; raise the class"
    };
    let reason = &f.rows.first()?.text;
    // The line is `note: ` and the note. A longer reason ends with `...` at the
    // cut.
    let room = NOTE_MAX.saturating_sub("note: ".len() + head.len() + tail.len());
    let reason = if reason.len() <= room {
        reason.clone()
    } else {
        let mut end = room.saturating_sub(3);
        while !reason.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}...", &reason[..end])
    };
    Some(format!("{head}{reason}{tail}"))
}

/// The field `proposal` of `next --json` and `status --json` (rule 18): `null`
/// when the class is at or above the proposal.
fn proposal_json(f: &lifecycle::ChangeFloor) -> String {
    if !f.below {
        return "null".to_string();
    }
    let reasons: Vec<String> = f
        .rows
        .iter()
        .take(floor::MAX_REASONS)
        .map(|r| r.text.clone())
        .collect();
    Obj::new()
        .opt_str("class", f.class)
        .str("proposal", f.proposal.name())
        .str("moment", f.moment.name())
        .strs("reasons", &reasons)
        .opt_str("implements", f.lifted())
        .end()
}

/// The note of the local tip of the base for the committed record of `ch`, if
/// the change needs a record and SD929 is on. With the tip at the base, it reads
/// no record. Only `next` calls it, so `status` pays nothing.
fn record_tip_note(
    repo: &Repo,
    cfg: &Config,
    view: &View,
    ch: &Change,
    base: Option<&str>,
) -> Result<Option<String>, Fatal> {
    let Some(base_rev) = view.base_rev.as_deref() else {
        return Ok(None);
    };
    if !view.accept.contains_key(&ch.slug) {
        return Ok(None);
    }
    let branch = cfg.change_base.as_deref();
    let Some(tip) =
        lifecycle::base_tip(&repo.git, base, branch, base_rev).filter(|t| t.commit != base_rev)
    else {
        return Ok(None);
    };
    let path = format!("{}/{}", ch.dir, record::FILE_NAME);
    let committed = repo
        .git
        .read_at(&[("HEAD".to_string(), path)])
        .map_err(Fatal::Io)?
        .into_iter()
        .next()
        .flatten();
    let Some(rec) = committed.and_then(|b| Record::parse(&String::from_utf8_lossy(&b)).ok()) else {
        return Ok(None);
    };
    let nc = acceptance::need_config(cfg, &repo.git, base_rev).map_err(Fatal::Io)?;
    if nc.gate().is_off(Code::AcceptanceStale) {
        return Ok(None);
    }
    let plan = acceptance::PlanScope::of(ch, &view.head);
    acceptance::tip_note(&repo.git, &rec, &plan, base_rev, &tip, false).map_err(Fatal::Io)
}

/// `spec-dna next <slug>`: the checklist to the next gate of a change.
pub fn next(
    repo: &Repo,
    cfg: &Config,
    slug: &str,
    base: Option<&str>,
    json: bool,
    use_cache: bool,
) -> Result<u8, Fatal> {
    if cfg.change_policy == ChangePolicy::None {
        if json {
            println!(
                "{}",
                Obj::new()
                    .str("slug", slug)
                    .raw("class", "null")
                    .raw("stage", "null")
                    .raw("base", "null")
                    .raw("items", "[]")
                    .raw("next_task", "null")
                    .raw("next", "null")
                    .strs("notes", &[OFF_NOTE.to_string()])
                    .end()
            );
        } else {
            println!("{OFF_NOTE}");
        }
        return Ok(0);
    }
    let view = load_view(repo, cfg, At::tree(base), use_cache, Records::Of(slug))?;
    let cx = Ctx::new(&view);
    let ch = cx.changes.iter().find(|c| c.slug == slug).ok_or_else(|| {
        Fatal::NotFound(format!(
            "no folder `<intent folder>/{slug}` for the change `{slug}`"
        ))
    })?;
    let r = cx.derive(ch);
    let floor = if floor_can_show(cfg, ch.class == Class::Routine) {
        floors_of(repo, cfg, &view, lifecycle::Which::Slug(slug))?
            .changes
            .into_iter()
            .next()
    } else {
        None
    };
    // The note of the roll-up (design 0.8.0, D54). It comes after the notes of
    // the base, which the text prints as the reason of the missing base.
    let mut notes = view.notes.clone();
    // The note of the local tip of the base (change `finish-merged-work`, rule 8).
    notes.extend(record_tip_note(repo, cfg, &view, ch, base)?);
    // The note of an old plan comes before the note of the roll-up (D86).
    notes.extend(view.old_plan.get(slug).cloned());
    notes.extend(rollup_note(cfg, &view.head, ch, r.stage));
    notes.extend(proof_note(
        repo,
        cfg,
        &view.head,
        view.diff.as_ref(),
        ch,
        r.stage,
    ));
    if json {
        let items = r.items.iter().map(|i| {
            let o = Obj::new()
                .bool("done", i.done)
                .str("text", &i.text)
                .str("skill", i.skill);
            // The field is additive: only an item of a person has it.
            if i.person { o.bool("person", true) } else { o }.end()
        });
        let out = Obj::new()
            .str("slug", &ch.slug)
            .opt_str("class", ch.class_shown())
            .str("stage", r.stage.name())
            .opt_str("base", view.base_rev.as_deref())
            .raw("items", &json::array(items))
            .raw("next_task", &opt_task_json(r.next_task.as_ref()))
            .str("next", r.next());
        // The field is there where SD917 is on, so `lite` keeps its output. It
        // comes before `notes`, which stays the last field.
        let out = if proposal_on(cfg) {
            out.raw(
                "proposal",
                &floor
                    .as_ref()
                    .map_or_else(|| "null".to_string(), proposal_json),
            )
        } else {
            out
        }
        .strs("notes", &notes);
        println!("{}", out.end());
        return Ok(0);
    }
    println!(
        "change {} ({}), stage {}",
        ch.slug,
        ch.class_shown().unwrap_or("class not set"),
        r.stage.name()
    );
    match &view.base_rev {
        Some(b) => println!("base {}", short(b)),
        None => println!(
            "base none: {}",
            view.notes
                .first()
                .map_or(lifecycle::NO_BASE_NOTE, String::as_str)
        ),
    }
    // The note comes after the first 2 lines. It is no item: it never changes
    // the next task and never blocks a stage.
    if let Some(note) = floor.as_ref().and_then(proposal_note) {
        println!("note: {note}");
    }
    for i in &r.items {
        println!(
            "[{}] {} {}",
            if i.done { "x" } else { " " },
            i.text,
            item_tail(i)
        );
    }
    // The notes of the view are the reason of a missing base, which the line
    // `base none` prints, or the note of a replaced base, which is no such reason.
    let printed = if view.base_rev.is_none() {
        view.notes.len()
    } else {
        0
    };
    for note in &notes[printed..] {
        println!("note: {note}");
    }
    Ok(0)
}

/// The note for a test file that `Proof` of the plan names and that no item of
/// `Files` matches (design 0.8.1, D93 item 5), in the stages `plan` and `build`.
/// SD913 reports the edit of such a test later, after the approval of the plan,
/// and with `branch` a path that `Files` gets after the approval needs a new
/// approval (SD910, reason 8). A note is not a code: the check reads prose, and
/// its false positives would block nothing useful. Each code span of `Proof`
/// that [`proof_test_path`] reads as a path of a test file, and that matches
/// `[evidence] tests`, counts. With `[evidence] tests = []` no span is a test
/// file, so there is no note.
///
/// The note runs only for a test that the work adds or edits (0.8.2, rule 4): the
/// file is not in the tree of `HEAD`, or the diff against the base has it. An
/// existing test that the branch does not change gives no note, because SD913
/// does not report it. With no base (`diff` is `None`) only the first test
/// applies. A glob in `Proof` is no file: it gives the note only when the diff
/// holds a file that the glob matches.
fn proof_note(
    repo: &Repo,
    cfg: &Config,
    head: &Corpus,
    diff: Option<&Diff>,
    ch: &Change,
    stage: Stage,
) -> Option<String> {
    if !matches!(stage, Stage::Plan | Stage::Build) {
        return None;
    }
    let plan = &head.docs[ch.plan.as_ref()?.doc as usize];
    let text = std::fs::read_to_string(repo.root.join(&plan.path)).ok()?;
    let files = ch.files(head);
    let proof = record::section_text(&text, "Proof");
    let mut outside: Vec<String> = Vec::new();
    for span in code_spans(&proof) {
        if let Some(path) = proof_test_path(&span)
            && cfg.is_test_file(&path)
            && !change::in_scope(&files, &path)
            && !outside.contains(&path)
            && if path.contains(['*', '?', '[']) {
                // A glob is no file. The work adds or edits a test that the
                // glob matches, or there is no note.
                diff.is_some_and(|d| {
                    let glob = std::slice::from_ref(&path);
                    d.files.iter().any(|(f, _)| change::in_scope(glob, f))
                })
            } else {
                !repo.git.exists_in_head(&path) || diff.is_some_and(|d| d.kind(&path).is_some())
            }
        {
            outside.push(path);
        }
    }
    let first = outside.first()?;
    let more = match outside.len() - 1 {
        0 => String::new(),
        n => format!(" (and {n} more)"),
    };
    Some(format!(
        "`Proof` names `{first}`{more}, and no item of `Files` matches it; add it to `Files`, or SD913 reports the edit of the test"
    ))
}

/// The code spans of a text, as CommonMark reads them: a run of `n` backticks
/// opens a span, and the next run of exactly `n` backticks closes it. An open
/// run with no close is plain text. The content is trimmed.
fn code_spans(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let run_at = |i: usize| b[i..].iter().take_while(|c| **c == b'`').count();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'`' {
            i += 1;
            continue;
        }
        let n = run_at(i);
        let start = i + n;
        let mut j = start;
        let mut close = None;
        while j < b.len() {
            if b[j] == b'`' {
                let m = run_at(j);
                if m == n {
                    close = Some(j);
                    break;
                }
                j += m;
            } else {
                j += 1;
            }
        }
        match close {
            Some(c) => {
                out.push(text[start..c].trim().to_string());
                i = c + n;
            }
            None => i = start,
        }
    }
    out
}

/// The extensions of a source file that a test can be.
const TEST_SOURCE_EXTENSIONS: [&str; 17] = [
    "py", "rs", "go", "js", "jsx", "mjs", "cjs", "ts", "tsx", "java", "kt", "cs", "rb", "php",
    "swift", "scala", "sh",
];

/// The folders of test data: a file in one of them is no test file.
const TEST_DATA_FOLDERS: [&str; 5] = [
    "fixtures",
    "fixture",
    "testdata",
    "snapshots",
    "__snapshots__",
];

/// The path of a test file that a code span of `Proof` names, or `None`. The
/// rule for the note of `next` (D93 item 5), with these steps:
///
/// 1. The span has no white space and no `#`, so a command and a `covers:` id
///    are no path.
/// 2. A leading `./`, a suffix `::<name>` (the id of a test in `pytest`) and a
///    suffix `:<line>` or `:<line>:<column>` are removed.
/// 3. A path that ends with `/` is a folder, and it is no file.
/// 4. The file has an extension of source code ([`TEST_SOURCE_EXTENSIONS`]), so
///    `tests/fixtures/data.json` is no test.
/// 5. No folder of the path is a folder of test data ([`TEST_DATA_FOLDERS`]).
/// 6. The name says that it is a test: `test_*.py`, `*_test.go`, `*_spec.rb`,
///    `*.test.ts`, `*.spec.ts`, `*Test.java` or `*Tests.cs`. Else a file with an
///    extension of source code in a folder `tests`, `test`, `__tests__` or
///    `spec` is a test, as `tests/cli.rs`.
///
/// The caller also asks `[evidence] tests`, so a project that sets other globs
/// decides what a test file is for it.
fn proof_test_path(span: &str) -> Option<String> {
    if span.is_empty() || span.contains(char::is_whitespace) || span.contains('#') {
        return None;
    }
    let p = span.strip_prefix("./").unwrap_or(span);
    let p = p.split("::").next().unwrap_or(p);
    let mut p = p;
    // `:<line>` and `:<line>:<column>`.
    while let Some((head, tail)) = p.rsplit_once(':') {
        if !tail.is_empty() && tail.bytes().all(|c| c.is_ascii_digit()) {
            p = head;
        } else {
            break;
        }
    }
    if p.is_empty() || p.ends_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = p.split('/').collect();
    let file = parts.pop()?;
    let (stem, ext) = file.rsplit_once('.')?;
    if !TEST_SOURCE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) {
        return None;
    }
    if parts.iter().any(|d| TEST_DATA_FOLDERS.contains(d)) {
        return None;
    }
    let lower = stem.to_ascii_lowercase();
    let by_name = lower.starts_with("test_")
        || lower.ends_with("_test")
        || lower.ends_with("_tests")
        || lower.ends_with("_spec")
        || lower.ends_with(".test")
        || lower.ends_with(".spec")
        || stem.ends_with("Test")
        || stem.ends_with("Tests");
    let by_folder = parts
        .iter()
        .any(|d| matches!(*d, "tests" | "test" | "__tests__" | "spec"));
    (by_name || by_folder).then(|| p.to_string())
}

/// The note for the roll-up documents that the delta of a change makes due at
/// `finish` (design 0.8.0, D54): the summaries, and the `system` or `product`
/// documents with `rests-on`, whose frontier holds a requirement that a line of
/// the delta names. It is one note for all of them. It has no done state, asks
/// for no edit and changes no stage. A change with no delta, a closed change
/// and a project with no roll-up document have none.
fn rollup_note(cfg: &Config, head: &Corpus, ch: &Change, stage: Stage) -> Option<String> {
    if stage == Stage::Closed {
        return None;
    }
    let targets: Vec<String> = ch
        .delta(head)
        .iter()
        .filter_map(|l| l.parsed.as_ref().ok())
        .map(|d| d.id.clone())
        .collect();
    if targets.is_empty() {
        return None;
    }
    let mut ids: Vec<String> = crate::rollup::Rollup::build(cfg, head)
        .due(&targets)
        .into_iter()
        .map(|i| head.docs[i as usize].id.clone())
        .collect();
    if ids.is_empty() {
        return None;
    }
    ids.sort();
    Some(format!(
        "the delta makes {} due at finish; edit the text of a summary whose meaning changes, and name each other one in `spec-dna finish {} --holds <id>`",
        ids.join(", "),
        ch.slug
    ))
}

/// The source of the approval of each artifact of a change, in the order
/// intent, spec and plan (design 0.7.0, D8): `base`, or `branch <short sha>`.
/// An artifact whose status is not `accepted` or `approved`, an absent
/// artifact and an approval that no gate counts give `None`. It follows the
/// rule of the last approval of SD910: the base tree first, then the approval
/// commit that set the status.
fn sources_of(view: &View, ch: &Change, walk: Option<&Branch>) -> [Option<String>; 3] {
    let base_changes = view.base.as_ref().map(change::collect);
    let base_ch = base_changes
        .as_ref()
        .and_then(|b| b.iter().find(|b| b.dir == ch.dir));
    let one = |a: &Option<change::Artifact>, base: Option<&change::Artifact>| {
        let a = a.as_ref()?;
        if !matches!(a.status.as_str(), "accepted" | "approved") {
            return None;
        }
        if base.is_some_and(|b| b.status == a.status) {
            return Some("base".to_string());
        }
        let w = walk.filter(|w| w.stopped().is_none())?;
        let path = &view.head.docs[a.doc as usize].path;
        match w.last(path, &a.status) {
            Ok(Some(ap)) => Some(format!("branch {}", short(&ap.commit))),
            _ => None,
        }
    };
    [
        one(&ch.intent, base_ch.and_then(|b| b.intent.as_ref())),
        one(&ch.spec, base_ch.and_then(|b| b.spec.as_ref())),
        one(&ch.plan, base_ch.and_then(|b| b.plan.as_ref())),
    ]
}

/// The object `approved_in` of `status --json`.
fn approved_json(s: &[Option<String>; 3]) -> String {
    Obj::new()
        .opt_str("intent", s[0].as_deref())
        .opt_str("spec", s[1].as_deref())
        .opt_str("plan", s[2].as_deref())
        .end()
}

/// `spec-dna status [--group <name>]`: each change with its class, stage, next
/// gate and task progress, and the open follow-ups of the incidents. `group` is
/// the list of the areas of a group: a change that has none of them is not
/// listed.
pub fn status(
    repo: &Repo,
    cfg: &Config,
    group: Option<&[String]>,
    base: Option<&str>,
    json: bool,
    use_cache: bool,
) -> Result<u8, Fatal> {
    let max_started = cfg
        .layers
        .layer_of_type(DocType::Intent)
        .and_then(|i| cfg.layers.layers()[i].max_started);
    if cfg.change_policy == ChangePolicy::None {
        if json {
            println!(
                "{}",
                Obj::new()
                    .str("version", crate::adapters::VERSION)
                    .str("policy", cfg.change_policy.name())
                    .raw("base", "null")
                    .num("started", 0)
                    .raw("max_started", "null")
                    .strs("notes", &[OFF_NOTE.to_string()])
                    .raw("changes", "[]")
                    .raw("follow_ups", "[]")
                    .end()
            );
        } else {
            println!("{OFF_NOTE}; no change is listed");
        }
        return Ok(0);
    }
    let view = load(repo, cfg, base, use_cache)?;
    let cx = Ctx::new(&view);
    let stale: HashSet<String> = match &view.base_rev {
        Some(b) => lifecycle::stale_changes(cfg, &repo.git, &view.head, b)
            .map_err(Fatal::Io)?
            .into_iter()
            .map(|s| s.slug)
            .collect(),
        None => HashSet::new(),
    };
    let started = lifecycle::started_count(&view.head);
    let follow = follow_ups(&view.head);
    // The proof debts of the working tree (design 0.8.0, D2). `status` reads no
    // report, so it counts the debts only.
    let tags = Evidence::build(&view.head).0;
    let proof = evidence::ProofCounts::of(&view.head, &tags, cfg.evidence_reliable_runs as usize);
    // The line `drafts:` and its field need a code of the group `proof` or
    // `reports` (design 0.9.0, D129), so `lite` has neither.
    let draft_covered = if evidence::draft_count_on(cfg) {
        tags.draft_covered(&view.head)
    } else {
        0
    };
    // The same count for each document: the evidence of a draft document is not
    // checked (SD625).
    let draft_docs = if draft_covered > 0 {
        tags.draft_documents(&view.head)
    } else {
        Vec::new()
    };
    let walk = match (&view.base, &view.base_rev) {
        (Some(base), Some(rev)) if view.branch => {
            Some(Branch::read(cfg, &repo.git, rev, base, &view.head))
        }
        _ => None,
    };
    let any_routine = cx.changes.iter().any(|c| c.class == Class::Routine);
    let mut floors: HashMap<String, lifecycle::ChangeFloor> = if floor_can_show(cfg, any_routine) {
        floors_of(repo, cfg, &view, lifecycle::Which::All)?
            .changes
            .into_iter()
            .map(|f| (f.slug.clone(), f))
            .collect()
    } else {
        HashMap::new()
    };
    struct Row<'a> {
        ch: &'a Change,
        floor: Option<lifecycle::ChangeFloor>,
        report: Report,
        tasks: Tasks,
        partial: usize,
        areas: Vec<String>,
        stale: bool,
        sources: [Option<String>; 3],
    }
    let rows: Vec<Row> = cx
        .changes
        .iter()
        .filter_map(|ch| {
            let areas = change_areas(cfg, ch, &view.head);
            if let Some(g) = group
                && !areas.iter().any(|a| g.contains(a))
            {
                return None;
            }
            Some(Row {
                ch,
                floor: floors.remove(&ch.slug),
                report: cx.derive(ch),
                tasks: tasks(ch, &view.head, view.accept_tasks),
                partial: cx.partial(ch),
                areas,
                stale: stale.contains(&ch.slug),
                sources: sources_of(&view, ch, walk.as_ref()),
            })
        })
        .collect();
    let state = |a: &Option<crate::change::Artifact>| -> Option<String> {
        a.as_ref().map(|a| a.status.clone())
    };
    if json {
        let changes = rows.iter().map(|r| {
            let title =
                r.ch.intent
                    .as_ref()
                    .map(|a| view.head.docs[a.doc as usize].parsed.title.as_str())
                    .filter(|t| !t.is_empty())
                    .unwrap_or(&r.ch.slug);
            let statuses = Obj::new()
                .opt_str("intent", state(&r.ch.intent).as_deref())
                .opt_str("spec", state(&r.ch.spec).as_deref())
                .opt_str("plan", state(&r.ch.plan).as_deref())
                .end();
            let tasks = Obj::new()
                .num("done", r.tasks.done)
                .num("skipped", r.tasks.skipped)
                .num("finish", r.tasks.finish)
                .num("total", r.tasks.total)
                .raw("next_task", &opt_task_json(r.tasks.next.as_ref()))
                .end();
            let o = Obj::new()
                .str("slug", &r.ch.slug)
                .str("path", &r.ch.dir)
                .str("title", title)
                .opt_str("class", r.ch.class_shown())
                .raw("statuses", &statuses)
                .raw("approved_in", &approved_json(&r.sources))
                .str("stage", r.report.stage.name())
                .str("next", r.report.next())
                .bool("stale", r.stale)
                .strs("areas", &r.areas)
                .raw("tasks", &tasks)
                .num("partial", r.partial);
            // The field is there where SD917 is on (rule 19).
            if proposal_on(cfg) {
                o.raw(
                    "proposal",
                    &r.floor
                        .as_ref()
                        .map_or_else(|| "null".to_string(), proposal_json),
                )
                .end()
            } else {
                o.end()
            }
        });
        let follow_ups = follow.iter().map(|f| {
            Obj::new()
                .str("incident", &f.incident)
                .str("path", &f.path)
                .num("line", f.line)
                .str("text", &f.text)
                .str("skill", POST_MORTEM)
                .end()
        });
        let mut out = Obj::new()
            .str("version", crate::adapters::VERSION)
            .str("policy", cfg.change_policy.name())
            .opt_str("base", view.base_rev.as_deref())
            .num("started", started)
            .raw(
                "max_started",
                &max_started.map_or_else(|| "null".to_string(), |m| m.to_string()),
            )
            .strs("notes", &view.notes)
            .raw("changes", &json::array(changes))
            .raw("follow_ups", &json::array(follow_ups));
        // The object `proof` is there only when a marker exists, so a project
        // that uses no proof debt gets the JSON of 0.7.1.
        if proof.marked > 0 {
            out = out.raw("proof", &proof.owed_json());
        }
        if draft_covered > 0 {
            let docs = draft_docs
                .iter()
                .map(|(id, n)| Obj::new().str("id", id).num("covered", *n).end());
            out = out.raw("draft_documents", &json::array(docs));
            out = out.num("draft_covered", draft_covered);
        }
        println!("{}", out.end());
        return Ok(0);
    }
    println!(
        "policy {}, base {}, {} started{}",
        cfg.change_policy.name(),
        view.base_rev.as_deref().map_or("none", short),
        started,
        max_started.map_or(String::new(), |m| format!(" (max {m})"))
    );
    for n in &view.notes {
        println!("note: {n}");
    }
    if rows.is_empty() {
        println!(
            "no change{}",
            if group.is_some() { " in the group" } else { "" }
        );
    }
    for r in &rows {
        // With the branch rule, a status that an approval gives has its source.
        let st = |a: &Option<crate::change::Artifact>, i: usize| {
            a.as_ref().map_or("-".to_string(), |a| {
                if a.status.is_empty() {
                    "none".to_string()
                } else if view.branch
                    && let Some(src) = &r.sources[i]
                {
                    format!("{} ({src})", a.status)
                } else {
                    a.status.clone()
                }
            })
        };
        // The token shows for a class below its proposal, with no decision that
        // counts (rule 19).
        let token = r
            .floor
            .as_ref()
            .filter(|f| f.below && f.lifted().is_none())
            .map_or(String::new(), |f| {
                format!(" proposal {}", f.proposal.name())
            });
        let mut line = format!(
            "{} {}{token} {} intent {} spec {} plan {}",
            r.ch.slug,
            r.ch.class_shown().unwrap_or("none"),
            r.report.stage.name(),
            st(&r.ch.intent, 0),
            st(&r.ch.spec, 1),
            st(&r.ch.plan, 2)
        );
        if r.tasks.total > 0 {
            line.push_str(&format!(" tasks {}/{}", r.tasks.done, r.tasks.total));
            if r.tasks.skipped > 0 {
                line.push_str(&format!(" skipped {}", r.tasks.skipped));
            }
            if r.tasks.finish > 0 {
                line.push_str(&format!(" finish {}", r.tasks.finish));
            }
            if let Some(t) = &r.tasks.next {
                line.push_str(&format!(" next-task {}", t.id));
                if t.by_person() {
                    line.push_str(" [person]");
                }
            }
        }
        if r.partial > 0 {
            line.push_str(&format!(" partial {}", r.partial));
        }
        if !r.areas.is_empty() {
            line.push_str(&format!(" areas {}", r.areas.join(",")));
        }
        if r.stale {
            line.push_str(" stale");
        }
        println!("{line}");
        let person = r.report.step().is_some_and(|i| i.person);
        println!(
            "  next: {}{}",
            r.report.next(),
            if person { " [person]" } else { "" }
        );
    }
    for f in &follow {
        println!(
            "follow-up {}: {}:{} {} [skill: {POST_MORTEM}]",
            f.incident, f.path, f.line, f.text
        );
    }
    if evidence::proof_codes_on(cfg)
        && let Some(line) = proof.owed_line()
    {
        println!("{line}");
    }
    if draft_covered > 0 {
        println!("drafts: {draft_covered} covered requirement(s) in draft documents");
        for (id, n) in &draft_docs {
            println!(
                "draft document {id}: {n} covered requirement(s); its evidence is not checked while it is `draft`; set `status: active` when they need evidence"
            );
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skill_names_are_fixed() {
        assert_eq!(
            SKILLS,
            [
                "brainstorm",
                "specify",
                "clarify",
                "write-plan",
                "execute",
                "tdd",
                "review",
                "verify",
                "finish"
            ]
        );
    }

    #[test]
    fn each_step_has_one_skill_of_the_list_and_each_skill_has_a_step() {
        for (step, name) in STEP_SKILL {
            assert!(SKILLS.contains(&name), "{step:?}: `{name}`");
            assert_eq!(skill(step), name);
        }
        for name in SKILLS {
            assert_eq!(
                STEP_SKILL.iter().filter(|(_, n)| *n == name).count(),
                1,
                "`{name}`"
            );
        }
        // The mapping of the design: the stage, then the skill.
        let want = [
            (Step::Plan, "brainstorm"),
            (Step::Specify, "specify"),
            (Step::Clarify, "clarify"),
            (Step::WritePlan, "write-plan"),
            (Step::Execute, "execute"),
            (Step::Test, "tdd"),
            (Step::Verify, "verify"),
            (Step::Review, "review"),
            (Step::Finish, "finish"),
        ];
        for (step, name) in want {
            assert_eq!(skill(step), name, "{step:?}");
        }
    }

    #[test]
    fn the_limit_keeps_the_last_item_and_drops_done_items_first() {
        let mk = |n: usize, done: bool| item(done, Step::Test, format!("line {n}"));
        let mut v: Vec<Item> = (0..4).map(|n| mk(n, true)).collect();
        v.extend((4..14).map(|n| mk(n, false)));
        assert_eq!(v.len(), 14);
        let out = limit(v);
        assert_eq!(out.len(), MAX_ITEMS);
        assert_eq!(out.last().unwrap().text, "line 13");
        assert!(out.iter().all(|i| !i.done));
        // Only open items: the item before the last one goes.
        let v: Vec<Item> = (0..12).map(|n| mk(n, false)).collect();
        let out = limit(v);
        assert_eq!(out.len(), MAX_ITEMS);
        assert_eq!(out.last().unwrap().text, "line 11");
        assert_eq!(out[0].text, "line 0");
    }

    #[test]
    fn a_code_span_follows_commonmark_for_runs_of_backticks() {
        assert_eq!(code_spans("Run `a.py` and ``b.py`` now"), ["a.py", "b.py"]);
        assert_eq!(code_spans("`` a`b ``"), ["a`b"]);
        // A run with no close is plain text.
        assert_eq!(code_spans("a ` b"), Vec::<String>::new());
        // The run of 2 has no close, so the single backticks pair after it.
        assert_eq!(code_spans("``a` then `b`"), ["then"]);
    }

    #[test]
    fn the_proof_note_reads_a_test_file_by_its_name_and_removes_the_suffixes() {
        let path = |s: &str| proof_test_path(s);
        for (span, want) in [
            ("tests/test_dose.py", "tests/test_dose.py"),
            ("tests/test_dose.py::test_x", "tests/test_dose.py"),
            ("tests/test_dose.py::Case::test_x", "tests/test_dose.py"),
            ("tests/test_dose.py:12", "tests/test_dose.py"),
            ("tests/test_dose.py:12:3", "tests/test_dose.py"),
            ("./tests/test_dose.py", "tests/test_dose.py"),
            ("pkg/dose_test.go", "pkg/dose_test.go"),
            ("web/dose.test.ts", "web/dose.test.ts"),
            ("src/DoseTest.java", "src/DoseTest.java"),
            ("spec/dose_spec.rb", "spec/dose_spec.rb"),
            ("tests/cli.rs", "tests/cli.rs"),
        ] {
            assert_eq!(path(span).as_deref(), Some(want), "{span}");
        }
        for span in [
            "tests/",
            "tests",
            "tests/fixtures/data.json",
            "tests/data.json",
            "tests/fixtures/helper.py",
            "src/dose.py",
            "requirements/valves#overflow",
            "cargo test",
            "tests/test_dose.py#x",
            "",
        ] {
            assert_eq!(path(span), None, "{span}");
        }
    }
}
