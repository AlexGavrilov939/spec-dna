//! Evidence of requirements (docs/config.md, "Evidence"). A requirement has
//! evidence if one of these links it to a test or a verification record:
//!
//! - `verified-by` in the front matter of its document (every requirement of
//!   the document)
//! - an inline `<!-- verified-by: <path> -->` marker in the requirement
//! - a `covers: <doc-id>#<key>` tag in a test file. The tag is plain text, so
//!   it works in a comment of any language.
//!
//! A tag `covers: partial <doc-id>#<key>` records that a test proves a part of
//! a requirement. It is not evidence: [`Evidence::of`] gives full evidence
//! only, and [`Evidence::partial_of`] gives the partial tags.
//!
//! spec-dna checks that the links resolve. It does not run the tests. With
//! `[evidence] reports`, `check --reports` and `finish` also bind a tag to a
//! test case of a stamped report (design 0.8.0, D1), and a tag proves a
//! requirement only when a bound case passed.

use crate::config::Config;
use crate::diag::{Code, Diag};
use crate::model::{Corpus, Doc, Res, canonical};
use crate::repo::{Fatal, Repo};
use crate::report::{Case, Outcome, Reads};
use std::borrow::Cow;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, Hash, RandomState};
use std::rc::Rc;

/// The text that starts a tag in a test file.
pub const TAG: &str = "covers:";

/// One `covers:` tag: the test file, the line and the requirement id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cover {
    pub path: String,
    pub line: u32,
    pub target: String,
    /// True for a tag `covers: partial <id>`. It is not evidence.
    pub partial: bool,
    /// The name after `case:` in the tag, if it has one.
    pub case: Option<String>,
    /// The result of the bind of the tag to a test case of the reports.
    /// `None`: the reports are not read, so the tag counts as in 0.7.1.
    pub proof: Option<Proof>,
    /// The detail of the bind: the test, the reason for no case, and the
    /// strength. `None` when `proof` is `None`.
    pub bind: Option<Bind>,
    /// True if the tag binds no case, and no case of a fresh report names its
    /// file (`bind_covers`). SD626 reads it. It is `false` for a partial tag,
    /// and where the reports are not read.
    pub unreported: bool,
}

/// The result of the bind of a tag to the test cases of the reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Proof {
    /// A bound case passed, and no bound case failed. The data is the bound case
    /// that passed least and its number of passes (the reports in which it
    /// passed). Each bound case counts, and a case counts once for one report.
    Passed(String, usize),
    /// Each bound case was skipped. The name of a case.
    Skipped(String),
    /// A bound case failed, or passed after a rerun. The name of the case.
    Failed(String),
    /// No case of the reports binds to the tag.
    Unbound,
}

/// Why a tag binds no case (design 0.8.1, D82 item 3). A closed list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The tag stands above no test.
    NoTest,
    /// The tag stands above a group.
    Group,
    /// The test under the tag has a template name.
    Template,
    /// No case of the fresh reports names the test, in the file of the tag.
    NoCase,
    /// The test file of the tag is not in the code tree (design 0.8.1, D85).
    OutsideTree,
    /// No report is fresh.
    NoReport,
    /// No case of the fresh reports names the test, and a case has a name that
    /// is too long to read (`is_long`): such a case binds by its whole name only.
    LongName,
}

impl Reason {
    /// The name in `--json` output and in the docs.
    pub fn key(self) -> &'static str {
        match self {
            Reason::NoTest => "no-test",
            Reason::Group => "group",
            Reason::Template => "template",
            Reason::NoCase => "no-case",
            Reason::OutsideTree => "outside-tree",
            Reason::NoReport => "no-report",
            Reason::LongName => "long-name",
        }
    }
}

/// What the tag names: the test under it, or the case that `case:` names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum By {
    #[default]
    Definition,
    Case,
}

impl By {
    pub fn key(self) -> &'static str {
        match self {
            By::Definition => "definition",
            By::Case => "case",
        }
    }
}

/// The detail of the bind of one tag (design 0.8.1, D82). The messages of SD616
/// and SD617 use it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bind {
    /// The name of the test under the tag, or the value of `case:`. `None` for a
    /// tag above no test or above a group.
    pub test: Option<String>,
    pub by: By,
    /// The name of the case that decides the result.
    pub case: Option<String>,
    /// The number of bound cases.
    pub cases: usize,
    /// How the bound cases fit the test file. `None` with no bound case.
    pub fit: Option<Fit>,
    /// True for a shared set: the tag proves only when each case passed.
    pub shared: bool,
    /// True for a weak bind (SD621). `why` gives the cause.
    pub by_name: bool,
    /// The cause of a weak bind. `None` for `case:` and for a bind that is not
    /// weak.
    pub why: Option<Why>,
    /// For a weak bind in which a documented setting of the runner gives each
    /// weak case a full locator: that setting (design 0.8.1, part B, section 4).
    /// `None` where one weak case has no such setting.
    pub setting: Option<RunnerSetting>,
    /// The reason for no bound case. `None` with a bound case.
    pub reason: Option<Reason>,
    /// The line (from 1) of the first line below the tag that is code and no
    /// test: the line of the reason `no-test`.
    pub line: Option<usize>,
    /// For `case:` with no bound case: the names of cases that end with the
    /// value. The fix of a `case:` with a part of a name.
    pub near: Vec<String>,
    /// The rule that decided with a case that is not of the set, for the texts
    /// of SD616 and SD617 only (design 0.8.1, part B, section 8.14, R7). It is
    /// no field of the JSON output.
    pub decided: Option<Decided>,
    /// The head of the group that the tag stands above, for the reason `group`:
    /// the text of the definition line (`group_head`). It is for SD623 only
    /// (design 0.8.2, D106), and no field of the JSON output.
    pub group: Option<String>,
    /// Where the failed cases of a failed proof stand (SD624), and the indices
    /// of the bound cases that passed (SD944).
    pub places: Places,
}

/// Where the failed cases of a failed proof stand, for SD624 (design 0.8.2,
/// `gate-holes`), and the indices of the bound cases that passed, for SD944. It
/// is no part of a bind: 2 binds are equal whatever their places, because the
/// reference binder does not compute them.
#[derive(Clone, Debug, Default)]
pub struct Places {
    /// The `classname` and the `file` of the failed case that the message names:
    /// a case of the file of the tag first.
    pub of_message: Option<(Option<String>, Option<String>)>,
    /// The files that the report gives for the failed cases of the set, and for
    /// the cases of a second name. A change to one of them touches the finding. A
    /// failed case of the same name that the tag does not bind is not in it.
    pub files: Vec<String>,
    /// True if a failed case that is no case of the file of the tag has no `file`
    /// in the report: its place is not known, so the diff mode counts the finding
    /// as touched.
    pub unplaced: bool,
    /// True if each failed case of the set shares its name, in one report, with
    /// a case that did not fail (2 tests with one name, one failed and one passed
    /// or skipped): the report does not tell which test failed, so the finding
    /// stays SD616. The rows of one parameterised test and the subtests of a Go
    /// test have different names, and a name that each case failed is a failure,
    /// also beside a name that has such a twin. The cases of a summary count. A
    /// wildcard tag has no twin.
    pub clash: bool,
    /// The bound cases that passed in at least one report, as indices into the
    /// cases of the reports, not as names: the cases of a summary are one shared
    /// list, so the state of a tag stays small. The proof entry of an acceptance
    /// record counts their different names (SD944).
    pub passed: Passed,
}

/// The bound cases of a tag that passed: the cases of its own set, and the list
/// of each summary that it reads. Two tags that read one summary share its list.
#[derive(Clone, Debug, Default)]
pub struct Passed {
    own: Vec<u32>,
    shared: Vec<std::sync::Arc<[u32]>>,
}

impl Passed {
    /// Adds the indices of the cases to `out`. A shared list that `seen` holds
    /// is not added again.
    pub fn add_to(&self, out: &mut Vec<u32>, seen: &mut HashSet<*const u32>) {
        out.extend_from_slice(&self.own);
        for list in &self.shared {
            if seen.insert(list.as_ptr()) {
                out.extend_from_slice(list);
            }
        }
    }
}

/// The different names of the cases at `at`, sorted by bytes. `cases` are the
/// cases that the tags were bound to.
pub fn names_at(cases: &[Case], mut at: Vec<u32>) -> Vec<String> {
    at.sort_unstable();
    at.dedup();
    let mut names: Vec<String> = at
        .iter()
        .filter_map(|&i| cases.get(i as usize))
        .map(|c| c.name.clone())
        .collect();
    names.sort();
    names.dedup();
    names
}

impl PartialEq for Places {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Places {}

/// The case that decided a proof by a rule beside the set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decided {
    pub by: DecidedBy,
    pub classname: Option<String>,
    pub file: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecidedBy {
    /// A case of a second name of the test failed (section 8.13).
    SecondName,
    /// A weak pass beside a case of the name (section 8.11).
    WeakPass,
}

impl Decided {
    fn of(by: DecidedBy, case: &Case) -> Option<Decided> {
        Some(Decided {
            by,
            classname: case.classname.clone(),
            file: case.file.clone(),
        })
    }
}

/// Why a bind is weak (SD621). When the weak cases of a tag have more than one
/// cause, the first one of this order is the cause of the bind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The scanner cannot build the identity of the test: it cannot read the
    /// groups, the title or the layout of the file.
    NoIdentity,
    /// The identity is not unique: another definition builds it, or its file
    /// field names more than one file of the code tree.
    NotUnique,
    /// No full field ties the case to the test: the report or the project does
    /// not hold the field.
    ByName,
}

impl Why {
    /// The name of the cause in the message of SD621 and in the docs.
    pub fn key(self) -> &'static str {
        match self {
            Why::NoIdentity => "no-identity",
            Why::NotUnique => "not-unique",
            Why::ByName => "by-name",
        }
    }
}

/// A setting of a runner that removes a weak link: with it, the case is an
/// own case or another test. The list is closed (docs/test-report.md, "The
/// settings that give a strong bind").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunnerSetting {
    /// The path of the test file in the report of jest-junit or Vitest, for a
    /// case of the row of the defaults of jest-junit.
    TestPath,
    /// The import path in the report of gotestsum, for a word of Go.
    ImportPath,
}

/// How the bound cases fit the test file of the tag (design 0.8.1, D82 item 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// By the `file` of the case.
    File,
    /// By the `classname` of the case.
    Classname,
    /// By the name only.
    Name,
}

impl Fit {
    pub fn key(self) -> &'static str {
        match self {
            Fit::File => "file",
            Fit::Classname => "classname",
            Fit::Name => "name",
        }
    }
}

impl Bind {
    /// The bind of a tag with no bound case.
    fn unbound(mut self, reason: Reason) -> Bind {
        self.reason = Some(reason);
        self
    }
}

/// The proof state of a requirement, from the best to the worst (design 0.8.0,
/// D2). The order of the variants is the order of the ranking, so `Reliable` is
/// the least value. The record of an acceptance lists the state of each
/// requirement, so the type is public.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProofState {
    /// Passed once, and each bound case that passed has at least
    /// `[evidence] reliable-runs` passes in the reports of the tree.
    Reliable,
    /// A bound case passed in a fresh report, and no bound case failed.
    PassedOnce,
    /// A `verified-by` record: a check by a person.
    Verified,
    /// A full tag that no fresh report proves: no `reports` key, no fresh
    /// report, or a case that failed, was skipped or was not found.
    Tagged,
    /// A proof debt (`proof-owed` with a reason of the list), and no evidence.
    Owed,
    /// No evidence and no debt.
    None,
}

impl ProofState {
    /// The 6 states, best first.
    pub const ALL: [ProofState; 6] = [
        ProofState::Reliable,
        ProofState::PassedOnce,
        ProofState::Verified,
        ProofState::Tagged,
        ProofState::Owed,
        ProofState::None,
    ];

    /// The name of the state, as the docs write it.
    pub fn name(self) -> &'static str {
        match self {
            ProofState::Reliable => "reliable",
            ProofState::PassedOnce => "passed-once",
            ProofState::Verified => "verified",
            ProofState::Tagged => "tagged",
            ProofState::Owed => "owed",
            ProofState::None => "none",
        }
    }

    /// The name of the state as a key of JSON output: a hyphen is `_`.
    pub fn key(self) -> &'static str {
        match self {
            ProofState::PassedOnce => "passed_once",
            other => other.name(),
        }
    }
}

/// The reasons of a proof debt. The list is closed: a person must look
/// (`manual`), CI has no such device, account or data (`environment`), the cause
/// is a third party (`external`), or the test is not written (`pending`).
pub const OWED_REASONS: [&str; 4] = ["manual", "environment", "external", "pending"];

/// What SD620 needs for one change (design 0.8.0, D2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reliable {
    /// `[evidence] reliable-runs`: the passes that each bound case needs.
    pub runs: usize,
    /// True if SD617 is on. Then SD617 reports a requirement that no bound case
    /// proves, and SD620 leaves it. With SD617 off, such a requirement has 0
    /// passes, which is fewer than `runs`, so SD620 reports it.
    pub sd617_on: bool,
}

/// The rule of SD620 for a change of class `class`, or `None` when
/// `[evidence] reliable-for` does not cover the change.
pub fn reliable_for(config: &Config, class: crate::model::Class) -> Option<Reliable> {
    use crate::config::ReliableFor;
    let runs = config.evidence_reliable_runs as usize;
    let covered = match config.evidence_reliable_for {
        ReliableFor::All => true,
        ReliableFor::HigherRisk => class == crate::model::Class::HigherRisk,
        ReliableFor::None => false,
    };
    covered.then(|| Reliable {
        runs,
        sd617_on: !config.is_off(Code::ChangeUnproven),
    })
}

/// True if a code of the proof levels and the proof debt (SD618 to SD620) is
/// on. In `lite`, each is off, so `status` and `stats` show no proof line and
/// read no report (design 0.8.0, profiles).
pub fn proof_codes_on(config: &Config) -> bool {
    Code::PROOF_CODES.iter().any(|c| !config.is_off(*c))
}

/// True if a code of the group `proof` or of the group `reports` is on. The
/// count of covered requirements in draft documents shows only then (design
/// 0.9.0, D129), so `lite` shows none.
pub fn draft_count_on(config: &Config) -> bool {
    proof_codes_on(config) || report_codes_on(config)
}

/// True if a code of the group `reports` other than SD944 is on. SD944 alone
/// makes no command read the reports, so it changes no output of 0.10.4 that
/// has no record of the new form. SD620 (group `proof`) also makes them read
/// the reports (`accept::reports_on`).
pub fn report_codes_on(config: &Config) -> bool {
    Code::REPORT_CODES
        .iter()
        .filter(|c| **c != Code::ProofDrifted)
        .any(|c| !config.is_off(*c))
}

/// True if `reason` is one of `OWED_REASONS`, with this spelling.
pub fn is_owed_reason(reason: &str) -> bool {
    OWED_REASONS.contains(&reason)
}

/// The proof state from the facts of one requirement. `verified`: it has a
/// `verified-by` record. `tagged`: it has a full tag. `owed`: it has a debt with
/// a valid reason. `proofs`: the result of the bind of each full tag (empty when
/// the reports are not read). `runs`: `[evidence] reliable-runs`.
///
/// A tag that a bound case proves ranks above `verified-by`. A case that failed
/// in a report makes each tag of the requirement unproven, as for SD616.
pub fn state_of(
    verified: bool,
    tagged: bool,
    owed: bool,
    proofs: &[Proof],
    runs: usize,
) -> ProofState {
    let failed = proofs.iter().any(|p| matches!(p, Proof::Failed(_)));
    let passes: Vec<usize> = proofs
        .iter()
        .filter_map(|p| match p {
            Proof::Passed(_, n) => Some(*n),
            _ => None,
        })
        .collect();
    if !failed && !passes.is_empty() {
        return if passes.iter().all(|n| *n >= runs) {
            ProofState::Reliable
        } else {
            ProofState::PassedOnce
        };
    }
    if verified {
        ProofState::Verified
    } else if tagged {
        ProofState::Tagged
    } else if owed {
        ProofState::Owed
    } else {
        ProofState::None
    }
}

/// The characters that a tag word can have around its text.
fn trim_word(word: &str) -> &str {
    word.trim_matches(|c: char| matches!(c, '`' | '"' | '\'' | '[' | ']' | '(' | ')' | ';' | '.'))
}

/// One tag of a line: a requirement id, the flag of a partial tag, and the
/// name after `case:`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub id: String,
    pub partial: bool,
    pub case: Option<String>,
}

/// Returns the requirement ids of the `covers:` tags of one line, each with
/// the flag of a partial tag. See `tags_with_case`.
pub fn tags(line: &str) -> Vec<(String, bool)> {
    tags_with_case(line)
        .into_iter()
        .map(|t| (t.id, t.partial))
        .collect()
}

/// Returns the `covers:` tags of one line. A tag starts at `covers:` after a
/// character that is not part of a word. The ids follow it, separated by spaces
/// or commas, each as `<doc-id>#<key>`. The first word that is not such an id
/// ends the tag, for example `*/` or `-->`. The word `partial`, in any ASCII
/// case, is the exception when it is the first word: it makes each id of the
/// tag partial, with or without one colon after it. After an id, the word
/// `partial` ends the tag as any other word.
///
/// The word `case:<name>` or `case:"<name with spaces>"` after the ids names
/// the test case of the tag (design 0.8.0, D1). It ends the tag, as any other
/// word does, so a binary of 0.7.1 reads the same ids. It applies to each id of
/// the tag. One tag takes one `case:`: a second one before the next `covers:`
/// of the line makes the name not valid.
///
/// The name can end with `*`: a wildcard for the cases whose name starts with
/// the text before it. The parser keeps the `*` in the name, and the binders
/// read it (`wildcard`).
pub fn tags_with_case(line: &str) -> Vec<Tag> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(pos) = rest.find(TAG) {
        let before = rest[..pos].chars().next_back();
        let after = &rest[pos + TAG.len()..];
        rest = after;
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-') {
            continue;
        }
        let mut partial = false;
        let mut first = true;
        let mut found: Vec<(String, bool)> = Vec::new();
        let mut case = None;
        let sep = |c: char| c.is_whitespace() || c == ',';
        let mut i = 0;
        while i < after.len() {
            let tail = &after[i..];
            let skip = tail.len() - tail.trim_start_matches(sep).len();
            i += skip;
            let tail = &after[i..];
            if tail.is_empty() {
                break;
            }
            // The name of a case ends the tag. The test comes before the test
            // of an id, because a name can have a `#`.
            if let Some(value) = tail.strip_prefix("case:") {
                if !found.is_empty() {
                    case = case_name(value);
                }
                break;
            }
            let end = tail.find(sep).unwrap_or(tail.len());
            let word = &tail[..end];
            i += end;
            let id = trim_word(word);
            // One colon after the word is part of the form: `partial: <id>`.
            if first
                && id
                    .strip_suffix(':')
                    .unwrap_or(id)
                    .eq_ignore_ascii_case("partial")
            {
                partial = true;
                first = false;
                continue;
            }
            first = false;
            match id.split_once('#') {
                Some((d, k)) if !d.is_empty() && !k.is_empty() && !k.contains('#') => {
                    found.push((id.to_string(), partial))
                }
                _ => break,
            }
        }
        for (id, partial) in found {
            out.push(Tag {
                id,
                partial,
                case: case.clone(),
            });
        }
    }
    out
}

/// True if the text after the name of a `case:` has another word `case:`
/// before the next tag of the line.
fn second_case(after: &str) -> bool {
    let next_tag = after.match_indices(TAG).find(|(at, _)| {
        !after[..*at].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '-')
    });
    after[..next_tag.map_or(after.len(), |(at, _)| at)]
        .split_whitespace()
        .any(|word| word.starts_with("case:"))
}

/// The name after `case:`: a word, or a text in double quotes. A name that is not
/// valid gives the empty name `Some("")`: no name or a space after the colon, a
/// quote that is not closed, an empty quoted name, a `"` inside the name or in
/// the rest of the line, and a second `case:` of the tag. That tag binds no
/// case, and it never falls back to the test under it.
fn case_name(value: &str) -> Option<String> {
    // No name, or a space after the colon: not valid.
    if value.is_empty() || value.starts_with(char::is_whitespace) {
        return Some(String::new());
    }
    let name = match value.strip_prefix('"') {
        Some(quoted) => {
            let Some((name, after)) = quoted.split_once('"') else {
                return Some(String::new());
            };
            // The name ends at the quote that closes it. Another `"` in the rest
            // of the line, or a letter after the quote, shows a broken name.
            let broken = after
                .chars()
                .next()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
                || after.contains('"');
            if broken || name.is_empty() || second_case(after) {
                return Some(String::new());
            }
            name.to_string()
        }
        None => {
            let (word, after) = value.split_once(char::is_whitespace).unwrap_or((value, ""));
            if second_case(after) {
                return Some(String::new());
            }
            word.trim_end_matches([',', ';']).to_string()
        }
    };
    (!name.is_empty()).then_some(name)
}

/// The text before the `*` of a wildcard `case:` value: a value that ends with
/// `*` and has 1 or more characters before it. It binds each case whose name
/// starts with that text. Any other value, also `*` alone, is a whole name.
fn wildcard(value: &str) -> Option<&str> {
    value.strip_suffix('*').filter(|prefix| !prefix.is_empty())
}

/// Finds the `covers:` tags in the test files of a tree. Without `rev`, it
/// reads the working tree (with `untracked`, also the untracked files that git
/// does not ignore). With `rev`, it reads that commit.
pub fn load(
    repo: &Repo,
    config: &Config,
    rev: Option<&str>,
    untracked: bool,
) -> Result<Vec<Cover>, Fatal> {
    if config.evidence_tests.is_empty() {
        return Ok(Vec::new());
    }
    let lines = repo
        .git
        .grep_lines(TAG, rev, untracked, &config.evidence_tests)
        .map_err(Fatal::Io)?;
    // A file below `[evals] dir` is a fixture or an eval, never a test of the
    // project: the fixtures of the pack hold test files with `covers:` tags.
    let evals_prefix = config.evals.as_ref().map(|e| format!("{}/", e.dir));
    let mut out = Vec::new();
    for (path, line, text) in lines {
        if !config.is_test_file(&path) || evals_prefix.as_ref().is_some_and(|p| path.starts_with(p))
        {
            continue;
        }
        for t in tags_with_case(&text) {
            out.push(Cover {
                path: path.clone(),
                line,
                target: t.id,
                partial: t.partial,
                case: t.case,
                proof: None,
                bind: None,
                unreported: false,
            });
        }
    }
    Ok(out)
}

/// The most lines that the scan below a tag reads (design 0.8.1, D82 item 1).
const SCAN_LINES: usize = 50;

/// The most lines above a tag that the search for the start of its `/* ... */`
/// comment reads.
const COMMENT_LINES: usize = 20;

/// The width of the indent of a line: a space is 1, a tab is 4.
fn indent(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

/// True for a line that is a comment in a common language: `//`, `/*`, `*`,
/// `<!--`, `--`, or `#` that does not start an attribute (`#[` or `#![`).
fn is_comment(trimmed: &str) -> bool {
    // A file can start with a byte order mark, which is no text of the line.
    let trimmed = trimmed.trim_start_matches('\u{feff}');
    trimmed.starts_with("//")
        || trimmed.starts_with("/*")
        || trimmed.starts_with('*')
        || trimmed.starts_with("<!--")
        || trimmed.starts_with("--")
        || (trimmed.starts_with('#') && !trimmed.starts_with("#[") && !trimmed.starts_with("#!["))
}

/// The index of the line that opens the `/* ... */` comment of the tag at
/// `lines[tag]`, if the tag line is in such a comment: the tag line, when it
/// starts with `/*`, or the nearest line above it that starts with `/*`, when
/// the lines between start with `*`.
fn comment_open(lines: &[&str], tag: usize) -> Option<usize> {
    let t = lines[tag].trim().trim_start_matches('\u{feff}');
    if t.starts_with("/*") {
        return Some(tag);
    }
    if !t.starts_with('*') {
        return None;
    }
    for k in (tag.saturating_sub(COMMENT_LINES)..tag).rev() {
        let above = lines[k].trim();
        if above.starts_with("/*") {
            return Some(k);
        }
        if !above.starts_with('*') {
            return None;
        }
    }
    None
}

/// The test that a tag stands above, or the reason why it stands above none
/// (design 0.8.1, D82 items 1 to 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Under {
    /// A test, with the name that a case must name.
    Test(TestName),
    /// A test with a template name: one literal gives many names. The data is
    /// the literal, or empty when the line has none.
    Template(String),
    /// A group (`describe`, `class`, `mod`): it binds no test of its own.
    Group,
    /// No test. The data is the line (from 1) of the first line that is code
    /// and no test, or `None` when no code line follows the tag.
    NoTest(Option<usize>),
}

/// The name of a test, and the form that decides how a case names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestName {
    pub name: String,
    /// True for the form call (`it('<literal>', ...)`): the case name ends with
    /// the literal. Else the name is one segment of the head of the case name.
    pub call: bool,
    /// True for a Kotlin name in backticks (`` fun `closes on timeout`() ``). It
    /// has the form call, and the case can add the parameters of the method:
    /// `closes on timeout()` and `closes on timeout(int) [1] 3`.
    pub bt: bool,
    /// The type of the receiver of a Go method (`func (s *ValveSuite) TestX()`).
    /// Only the method of a suite is a test, and the case is `<Test function>/
    /// <method>`, where the function runs the suite (`suite.Run`).
    pub recv: Option<String>,
}

/// The first byte index after the leading identifier of `s`: letters, digits,
/// `_` and `$`.
fn ident_end(s: &str) -> usize {
    s.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .unwrap_or(s.len())
}

/// The position after the bracket that closes the one at byte `off` of
/// `lines[line]`, as (line, byte). The count ignores the text in quotes. It
/// reads the lines before `end` only.
fn close_of(lines: &[&str], line: usize, off: usize, end: usize) -> Option<(usize, usize)> {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut start = off;
    for (l, text) in lines.iter().enumerate().take(end).skip(line) {
        let mut chars = text[start..].char_indices();
        while let Some((i, c)) = chars.next() {
            if let Some(q) = quote {
                if c == '\\' {
                    chars.next();
                } else if c == q {
                    quote = None;
                }
                continue;
            }
            match c {
                '"' | '\'' | '`' => quote = Some(c),
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Some((l, start + i + c.len_utf8()));
                    }
                }
                _ => {}
            }
        }
        // A quote does not go on in the next line.
        quote = None;
        start = 0;
    }
    None
}

/// The end of the item (a decorator, an annotation or an attribute) that starts
/// at byte `off` of `lines[line]`, as (line, byte). The item is `@<name>` with
/// an optional group `(...)`, `#[...]`, `#![...]` or `[...]`. It goes on in the
/// next lines while one of its brackets stays open.
fn skip_item(lines: &[&str], line: usize, off: usize, end: usize) -> Option<(usize, usize)> {
    let text = lines[line];
    let off = off + (text[off..].len() - text[off..].trim_start().len());
    let s = &text[off..];
    if let Some(r) = s.strip_prefix('@') {
        let n = r
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.' | ':')))
            .unwrap_or(r.len());
        if n == 0 {
            return None;
        }
        let after = off + 1 + n;
        if text[after..].starts_with('(') {
            return close_of(lines, line, after, end);
        }
        return Some((line, after));
    }
    let open = if s.starts_with("#![") {
        off + 2
    } else if s.starts_with("#[") {
        off + 1
    } else if s.starts_with('[') {
        off
    } else {
        return None;
    };
    close_of(lines, line, open, end)
}

/// The first line below `from` that holds text after the items of its start.
struct Def<'a> {
    /// The index of the line that holds the text.
    line: usize,
    /// The index of the first line that is code. Its indent is the indent of the
    /// definition.
    first: usize,
    /// The text of the definition line, after the items. For a call head that
    /// ends with `(`, it goes on with the next code line (`join_head`).
    text: Cow<'a, str>,
    /// The index of the last line that the text holds: `line`, or the line of
    /// the title of a call head over 2 lines.
    last: usize,
    /// True when an item came before the text.
    annotated: bool,
}

/// The words that open a call with a title or a group: the call forms of
/// `classify` and the groups of `group_title`.
const CALL_WORDS: &[&str] = &[
    "it",
    "test",
    "specify",
    "example",
    "scenario",
    "describe",
    "context",
    "suite",
    "it_behaves_like",
    "it_should_behave_like",
];

/// True for a call head with no title on its line: a call word, its suffixes
/// (`.only`, `.each(rows)`), and a `(` at the end of the line.
fn is_call_head(text: &str) -> bool {
    // The `(` of `.each(`, `.runIf(` and `.skipIf(` opens a table or a condition,
    // not the title.
    if !text.ends_with('(')
        || [".each(", ".runIf(", ".skipIf("]
            .iter()
            .any(|s| text.ends_with(s))
    {
        return false;
    }
    let body = strip_modifiers(text);
    let body = body.strip_prefix("RSpec.").unwrap_or(body);
    CALL_WORDS.contains(&&body[..ident_end(body)])
}

/// The index of the first line at or after `from` that is code: not blank and
/// no comment. It reads the lines before `end` only.
fn next_code(lines: &[&str], from: usize, end: usize) -> Option<usize> {
    (from..end.min(lines.len())).find(|&k| {
        let t = lines[k].trim();
        !t.is_empty() && !is_comment(t)
    })
}

/// A call head that ends with `(` goes on with the next code line, which holds
/// the title: `it(` then `'closes', () => {` read as `it('closes', () => {`.
/// The text and the index of its last line.
fn join_head<'a>(
    lines: &[&'a str],
    line: usize,
    text: &'a str,
    end: usize,
) -> (Cow<'a, str>, usize) {
    if is_call_head(text)
        && let Some(next) = next_code(lines, line + 1, end)
    {
        return (Cow::Owned(format!("{text}{}", lines[next].trim())), next);
    }
    (Cow::Borrowed(text), line)
}

/// The definition line at or after `lines[from]`: the first line that is not
/// blank, not a comment, and not only items (design 0.8.1, D82 item 1). It reads
/// at most 50 lines. `annotated` says that an item came before `from`.
fn definition<'a>(lines: &[&'a str], from: usize, mut annotated: bool) -> Option<Def<'a>> {
    let end = (from + SCAN_LINES).min(lines.len());
    let mut first = None;
    let mut i = from;
    while i < end {
        let t = lines[i].trim();
        if t.is_empty() || is_comment(t) {
            i += 1;
            continue;
        }
        let first = *first.get_or_insert(i);
        let (mut line, mut off) = (i, 0);
        while let Some((l, o)) = skip_item(lines, line, off, end) {
            annotated = true;
            (line, off) = (l, o);
        }
        let text = lines[line][off..].trim();
        if text.is_empty() {
            i = line + 1;
            continue;
        }
        let (text, last) = join_head(lines, line, text, end);
        return Some(Def {
            line,
            first,
            text,
            last,
            annotated,
        });
    }
    None
}

/// The words that can stand before the keyword of a definition.
const MODIFIERS: &[&str] = &[
    "pub",
    "public",
    "private",
    "protected",
    "internal",
    "static",
    "final",
    "abstract",
    "sealed",
    "open",
    "partial",
    "export",
    "default",
    "async",
    "const",
    "unsafe",
    "override",
    "virtual",
    "extern",
    "data",
    "inner",
    "suspend",
    "readonly",
];

/// The text without its leading modifiers.
fn strip_modifiers(text: &str) -> &str {
    let mut s = text.trim_start();
    loop {
        let n = ident_end(s);
        if n == 0 || !MODIFIERS.contains(&&s[..n]) {
            return s;
        }
        let rest = &s[n..];
        if &s[..n] == "pub" && rest.starts_with('(') {
            match rest.find(')') {
                Some(c) => s = rest[c + 1..].trim_start(),
                None => return s,
            }
        } else if rest.starts_with(char::is_whitespace) {
            s = rest.trim_start();
        } else {
            return s;
        }
    }
}

/// A literal in `'`, `"` or a backtick at the start of `s`: its text.
fn literal(s: &str) -> Option<&str> {
    let q = s.chars().next().filter(|c| matches!(c, '"' | '\'' | '`'))?;
    let body = &s[1..];
    let mut chars = body.char_indices();
    while let Some((i, c)) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if c == q {
            return Some(&body[..i]);
        }
    }
    None
}

/// The form call: `it`, `test`, `specify`, `example` or `scenario`, with the
/// suffixes `.only`, `.skip`, `.todo`, `.concurrent`, `.failing`, `.fails` and
/// `.sequential`, and `.runIf(<cond>)` and `.skipIf(<cond>)`, then `(` or a
/// space, then a literal. `rest` starts after the word.
fn call_form(rest: &str) -> Option<Under> {
    let mut s = rest;
    let mut each = false;
    while let Some(r) = s.strip_prefix('.') {
        let n = ident_end(r);
        s = &r[n..];
        match &r[..n] {
            "only" | "skip" | "todo" | "concurrent" | "failing" | "fails" | "sequential" => {}
            // The condition comes before the literal of the title.
            "runIf" | "skipIf" => {
                if !s.starts_with('(') {
                    return None;
                }
                let one = [s];
                let (_, end) = close_of(&one, 0, 0, 1)?;
                s = &s[end..];
            }
            "each" => each = true,
            _ => return None,
        }
    }
    if each {
        // The table comes first: `(rows)` or a template literal. The name is in
        // the next group.
        let table_end = s.strip_prefix('(').and_then(|_| {
            let one = [s];
            close_of(&one, 0, 0, 1).map(|(_, o)| o)
        });
        let after = match table_end {
            Some(o) => &s[o..],
            None => s,
        };
        let name = after
            .trim_start()
            .strip_prefix('(')
            .map(str::trim_start)
            .and_then(literal)
            .unwrap_or("");
        return Some(Under::Template(name.to_string()));
    }
    let s = match s.strip_prefix('(') {
        Some(r) => r,
        None if s.starts_with(char::is_whitespace) => s,
        None => return None,
    };
    let name = literal(s.trim_start())?;
    if name.trim().is_empty() {
        return None;
    }
    if name.contains(['%', '$']) || name.contains("#{") {
        return Some(Under::Template(name.to_string()));
    }
    Some(Under::Test(TestName {
        name: name.to_string(),
        call: true,
        bt: false,
        recv: None,
    }))
}

/// The form method: a word and `(`, where an annotation or an attribute came
/// before, or where the line has `void`, `fun`, `function` or `def` before the
/// word. In Kotlin, `fun`, a text in backticks and `(` name the test by its text.
/// The text can have spaces, so the test has the form call: the case name ends
/// with the text, and the report can add `()`.
fn method_form(body: &str, annotated: bool) -> Option<Under> {
    if let Some(r) = body.strip_prefix("fun ")
        && let Some(q) = r.trim_start().strip_prefix('`')
    {
        let (name, after) = q.split_once('`')?;
        return (after.starts_with('(') && !name.is_empty()).then(|| {
            Under::Test(TestName {
                name: name.to_string(),
                call: true,
                bt: true,
                recv: None,
            })
        });
    }
    let head = body[..body.find('(')?].trim_end();
    let name_len = head.len()
        - head
            .trim_end_matches(|c: char| c.is_alphanumeric() || c == '_' || c == '$')
            .len();
    if name_len == 0 {
        return None;
    }
    let (before, name) = head.split_at(head.len() - name_len);
    let tokens: Vec<&str> = before.split_whitespace().collect();
    let marker = tokens
        .iter()
        .any(|t| matches!(*t, "void" | "fun" | "function" | "def"));
    (marker || (annotated && !tokens.is_empty())).then(|| {
        Under::Test(TestName {
            name: name.to_string(),
            call: false,
            bt: false,
            recv: None,
        })
    })
}

/// The test of a definition line, as the first form of the closed list that
/// matches (design 0.8.1, D82 items 2 and 3). `None`: the line is no test and
/// no group.
fn classify(text: &str, annotated: bool) -> Option<Under> {
    let body = strip_modifiers(text);
    let n = ident_end(body);
    let (word, rest) = body.split_at(n);
    // `RSpec.describe`, and `test.describe` of Playwright, open a group.
    if body.starts_with("RSpec.describe") || body.starts_with("test.describe") {
        return Some(Under::Group);
    }
    if matches!(word, "describe" | "context" | "suite") && rest.starts_with(['(', ' ', '.']) {
        return Some(Under::Group);
    }
    if matches!(
        word,
        "class" | "object" | "mod" | "impl" | "module" | "namespace"
    ) && rest.starts_with(' ')
    {
        return Some(Under::Group);
    }
    // A shared example of RSpec gives the cases `<group> behaves like <name> ...`.
    if matches!(word, "it_behaves_like" | "it_should_behave_like")
        && let Some(lit) = literal(
            rest.trim_start()
                .strip_prefix('(')
                .map_or(rest.trim_start(), str::trim_start),
        )
    {
        return Some(Under::Template(format!("behaves like {lit}%s")));
    }
    let named = |name: &str, recv: Option<String>| {
        (!name.is_empty()).then(|| {
            Under::Test(TestName {
                name: name.to_string(),
                call: false,
                bt: false,
                recv,
            })
        })
    };
    match word {
        "def" if rest.starts_with(' ') => {
            let r = rest.trim_start();
            let m = ident_end(r);
            let next = r[m..].chars().next();
            if matches!(next, None | Some('(' | ' ')) {
                return named(&r[..m], None);
            }
        }
        "fn" if rest.starts_with(' ') => {
            let r = rest.trim_start();
            let m = ident_end(r);
            if r[m..].starts_with(['(', '<']) {
                return named(&r[..m], None);
            }
        }
        "func" if rest.starts_with(' ') => {
            let mut r = rest.trim_start();
            let mut recv = None;
            if r.starts_with('(') {
                let one = [r];
                let (_, o) = close_of(&one, 0, 0, 1)?;
                // The type is the last word of `(s *ValveSuite)`, without `*` and
                // type arguments.
                let ty = r[1..o - 1].split_whitespace().last().unwrap_or("");
                let ty = ty.trim_start_matches('*');
                let ty = ty.split('[').next().unwrap_or("");
                recv = Some(ty.to_string()).filter(|t| !t.is_empty());
                r = r[o..].trim_start();
            }
            let m = ident_end(r);
            if r[m..].starts_with(['(', '[']) {
                return named(&r[..m], recv);
            }
        }
        "it" | "test" | "specify" | "example" | "scenario" => {
            if let Some(u) = call_form(rest) {
                return Some(u);
            }
        }
        _ => {}
    }
    method_form(body, annotated)
}

/// The text of a line before the tag, without the opening of a comment.
fn before_tag(prefix: &str) -> &str {
    let mut s = prefix.trim_end();
    loop {
        let cut = ["<!--", "/*", "//", "--", "#", "*"]
            .iter()
            .find_map(|c| s.strip_suffix(c));
        match cut {
            Some(r) => s = r.trim_end(),
            None => return s,
        }
    }
}

/// What a tag stands above (design 0.8.1, D82 items 1 to 3): the test on its
/// own line, before `covers:`, or else the first definition line below it. A
/// definition line with less indent than the tag ends the scope of the tag, so
/// a tag in the body of a test stands above no test.
pub fn under_tag(lines: &[&str], tag: usize) -> Under {
    under_tag_line(lines, tag).under
}

/// What the scan below a tag found: with the index of the definition line, the
/// first line of its items and its text after the items.
struct Scan<'a> {
    under: Under,
    line: usize,
    first: usize,
    /// The text of the definition: also the title line of a call head over 2
    /// lines.
    text: Cow<'a, str>,
}

impl Scan<'_> {
    fn none(tag: usize) -> Scan<'static> {
        Scan {
            under: Under::NoTest(None),
            line: tag,
            first: tag,
            text: Cow::Borrowed(""),
        }
    }
}

/// Like `under_tag`. It also gives the definition line.
fn under_tag_line<'a>(lines: &[&'a str], tag: usize) -> Scan<'a> {
    let tag_indent =
        comment_open(lines, tag).map_or_else(|| indent(lines[tag]), |k| indent(lines[k]));
    let mut annotated = false;
    // The text before `covers:` is a definition only when the line does not
    // start with a comment: `/// covers:` and `// This test covers:` are
    // comments, and the scan goes on below them.
    if let Some(pos) = lines[tag]
        .find(TAG)
        .filter(|&pos| !is_comment(lines[tag][..pos].trim()))
    {
        let line: &'a str = lines[tag];
        let before: &'a str = before_tag(&line[..pos]).trim_start_matches('\u{feff}');
        let (mut off, mut any) = (0, false);
        while let Some((_, o)) = skip_item(&[before], 0, off, 1) {
            (off, any) = (o, true);
        }
        annotated = any;
        let text = before[off..].trim();
        if !text.is_empty() {
            let under = classify(text, annotated).unwrap_or(Under::NoTest(Some(tag + 1)));
            return Scan {
                under,
                line: tag,
                first: tag,
                text: Cow::Borrowed(text),
            };
        }
    }
    let Some(d) = definition(lines, tag + 1, annotated) else {
        return Scan::none(tag);
    };
    let below = Under::NoTest(Some(d.line + 1));
    let under = if indent(lines[d.first]) < tag_indent {
        below
    } else {
        classify(&d.text, d.annotated).unwrap_or(below)
    };
    Scan {
        under,
        line: d.line,
        first: d.first,
        text: d.text,
    }
}

/// The kind of a group that holds a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GroupKind {
    /// `describe`, `context` or `suite`.
    Describe,
    /// `class` or `object`.
    Class,
    /// `mod` of Rust.
    Module,
    /// `module` or `namespace`.
    Namespace,
}

/// One group around a definition.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Title {
    kind: GroupKind,
    text: String,
    /// A bare constant of Ruby (`describe Valve do`).
    constant: bool,
    /// A `partial` class of C#.
    partial: bool,
}

/// True for a literal that a runner writes as the source does: no escape and no
/// interpolation. `quoted` starts at the quote.
fn is_plain(quoted: &str, text: &str) -> bool {
    !text.contains('\\')
        && !(quoted.starts_with('`') && text.contains("${"))
        && !(quoted.starts_with('"') && text.contains("#{"))
}

/// True if the text after a literal does not add to the title: no `+`, and no
/// second title.
fn ends_title(after: &str) -> bool {
    let a = after.trim_start();
    if let Some(rest) = a.strip_prefix(',') {
        return !rest.trim_start().starts_with(['"', '\'']);
    }
    a.is_empty()
        || a.starts_with([')', '{', '#'])
        || a == "do"
        || a.starts_with("do ")
        || a.starts_with("//")
}

/// True if the literal of a call is the whole title of the test, as the runner
/// writes it. `text` is the definition line.
fn plain_call(text: &str, name: &str) -> bool {
    let quoted = text
        .match_indices(name)
        .find(|(i, _)| text[..*i].ends_with(['"', '\'', '`']));
    quoted.is_some_and(|(i, _)| {
        let from = &text[i - 1..];
        literal(from) == Some(name) && is_plain(from, name) && ends_title(&from[name.len() + 2..])
    })
}

/// The group that a line opens: `None` for a line that is no group, and
/// `Some(None)` for a group with a title that the scanner cannot read.
fn group_title(line: &str) -> Option<Option<Title>> {
    // `#[cfg(test)] mod tests {`: the items come first.
    let one = [line];
    let mut off = 0;
    while let Some((_, o)) = skip_item(&one, 0, off, 1) {
        off = o;
    }
    let after_items = line[off..].trim_start();
    let body = strip_modifiers(after_items);
    let partial = after_items[..after_items.len() - body.len()]
        .split_whitespace()
        .any(|w| w == "partial");
    let body = body.strip_prefix("RSpec.").unwrap_or(body);
    let body = match body.strip_prefix("test.") {
        // Playwright: `test.describe('Valves', ...)`.
        Some(r) if r.starts_with("describe") => r,
        _ => body,
    };
    let n = ident_end(body);
    let (word, rest) = body.split_at(n);
    let title = |kind, text: &str, constant| Title {
        kind,
        text: text.to_string(),
        constant,
        partial,
    };
    let kind = match word {
        "class" | "object" => Some(GroupKind::Class),
        "mod" => Some(GroupKind::Module),
        "module" | "namespace" => Some(GroupKind::Namespace),
        "impl" => return rest.starts_with([' ', '<']).then_some(None),
        "describe" | "context" | "suite" => None,
        _ => return None,
    };
    if let Some(kind) = kind {
        let r = rest.strip_prefix(' ')?.trim_start();
        let end = r
            .find(|c: char| {
                !(c.is_alphanumeric()
                    || c == '_'
                    || c == '$'
                    || (kind == GroupKind::Namespace && matches!(c, '.' | '\\' | ':')))
            })
            .unwrap_or(r.len());
        return Some((end > 0).then(|| title(kind, &r[..end], false)));
    }
    if !(rest.is_empty() || rest.starts_with(['(', ' ', '.'])) {
        return None;
    }
    let mut s = rest;
    while let Some(r) = s.strip_prefix('.') {
        let m = ident_end(r);
        if !matches!(
            &r[..m],
            "only"
                | "skip"
                | "todo"
                | "concurrent"
                | "sequential"
                | "shuffle"
                | "serial"
                | "parallel"
                | "fixme"
        ) {
            // `describe.each` and its relatives make many titles.
            return Some(None);
        }
        s = &r[m..];
    }
    let s = s.trim_start();
    let s = s.strip_prefix('(').unwrap_or(s).trim_start();
    if let Some(text) = literal(s) {
        let whole = is_plain(s, text) && ends_title(&s[text.len() + 2..]);
        return Some(whole.then(|| title(GroupKind::Describe, text, false)));
    }
    // A bare constant of Ruby: `describe Valve do`.
    let m = ident_end(s);
    let after = s[m..].trim_start();
    let bare = s.starts_with(char::is_uppercase)
        && (after == "do"
            || after.starts_with("do ")
            || after.starts_with(')')
            || after
                .strip_prefix(',')
                .is_some_and(|a| !a.trim_start().starts_with(['"', '\''])));
    Some(bare.then(|| title(GroupKind::Describe, &s[..m], true)))
}

/// The group of a template that a line opens, with its literal as its title:
/// `describe.each(rows)('%s', ...)`, or a `describe` whose literal has a
/// placeholder of its language. `None` for another line, and for a table on
/// more than one line.
fn template_group(line: &str) -> Option<Title> {
    let body = strip_modifiers(line);
    let body = body.strip_prefix("RSpec.").unwrap_or(body);
    let body = body.strip_prefix("test.").unwrap_or(body);
    let n = ident_end(body);
    let (word, rest) = body.split_at(n);
    if !matches!(word, "describe" | "context" | "suite") {
        return None;
    }
    let text = if rest.contains(".each(") {
        table_title(&[line], 0)?
    } else {
        let after = rest.trim_start();
        let quoted = after.strip_prefix('(').unwrap_or(after).trim_start();
        let text = literal(quoted)?;
        let interpolated = !text.contains('\\')
            && (quoted.starts_with('`') && text.contains("${")
                || quoted.starts_with('"') && text.contains("#{"));
        if !interpolated || !ends_title(&quoted[text.len() + 2..]) {
            return None;
        }
        text.to_string()
    };
    Some(Title {
        kind: GroupKind::Describe,
        text,
        constant: false,
        partial: false,
    })
}

/// The groups that hold the definition at `lines[def]`, the outermost first.
/// `None` when the scanner cannot read them: a line with less indent is no
/// group or has a title that is not a literal or a bare constant, or a group at
/// the indent of the definition stays open above it (no indent).
fn ancestors(lines: &[&str], def: usize) -> Option<Vec<Title>> {
    ancestors_by(lines, def, group_title)
}

/// `ancestors` of the twin check: the group of a template reads as a group whose
/// title is its literal, with each placeholder as any text (design 0.8.1, part
/// B, section 8.12). With it, true when such a group is in the chain.
fn twin_ancestors(lines: &[&str], def: usize) -> Option<(Vec<Title>, bool)> {
    let templates = Cell::new(false);
    let chain = ancestors_by(lines, def, |line| match group_title(line) {
        Some(None) => {
            let group = template_group(line);
            templates.set(templates.get() || group.is_some());
            Some(group)
        }
        other => other,
    })?;
    Some((chain, templates.get()))
}

/// The head of a group over more than 1 line, for the line `lines[k]` that
/// stands below it with the indent `ind`: the nearest code line above that has
/// less indent and ends with `(`, joined with its next code line. With the index
/// of the head. `None` when no such line stands above.
fn group_head_above(lines: &[&str], k: usize, ind: usize) -> Option<(String, usize)> {
    let head = (0..k).rev().find(|&j| {
        let t = lines[j].trim();
        !t.is_empty() && !is_comment(t) && indent(lines[j]) < ind
    })?;
    let text = lines[head].trim();
    if !is_call_head(text) {
        return None;
    }
    let next = next_code(lines, head + 1, k + 1)?;
    Some((format!("{text}{}", lines[next].trim()), head))
}

/// `ancestors`, with `group` for the group that a line opens.
fn ancestors_by(
    lines: &[&str],
    def: usize,
    group: impl Fn(&str) -> Option<Option<Title>>,
) -> Option<Vec<Title>> {
    #[cfg(test)]
    calls::count(calls::ANCESTORS);
    let mut want = indent(lines[def]);
    let mut out = Vec::new();
    // The closers at the indent `want` that wait for their opener.
    let mut closed = 0usize;
    // A line `{` at the indent `want`: the line above it opens the block.
    let mut brace = false;
    // The lines from here on are the arguments of a group head over more than
    // 1 line, which the walk has read already.
    let mut until = def;
    for k in (0..def).rev() {
        if k >= until {
            continue;
        }
        let t = lines[k].trim().trim_start_matches('\u{feff}');
        if t.is_empty() || is_comment(t) {
            continue;
        }
        let ind = indent(lines[k]);
        if ind > want {
            continue;
        }
        if t == "{" {
            brace |= ind == want;
            continue;
        }
        // The end of a head on more than one line: `):`.
        if t.starts_with(')') {
            continue;
        }
        if ind < want {
            match group(t) {
                Some(title) => {
                    out.push(title?);
                    want = ind;
                }
                // The line is no group: it can be the title of a group head over
                // more than 1 line, like `'Valves', () => {` below `describe(`.
                None => {
                    let (head, at) = group_head_above(lines, k, ind)?;
                    out.push(group(&head)??);
                    want = indent(lines[at]);
                    until = at;
                }
            }
            closed = 0;
            brace = false;
            continue;
        }
        let closes = t.starts_with('}') || t == "end" || t.starts_with("end ");
        let opens = std::mem::take(&mut brace) || t.ends_with('{') || t.ends_with(" do");
        if closes && !opens {
            closed += 1;
        } else if opens && !closes {
            if closed > 0 {
                closed -= 1;
            } else if group_title(t).is_some() {
                return None;
            }
        }
    }
    out.reverse();
    Some(out)
}

/// The count of the calls of the scan and of the classification, for the guard
/// of the work of a bind.
#[cfg(test)]
mod calls {
    use std::cell::Cell;
    thread_local! {
        static COUNTS: Cell<[usize; 11]> = const { Cell::new([0; 11]) };
    }
    pub const TESTS_OF: usize = 0;
    pub const ANCESTORS: usize = 1;
    pub const JUDGE: usize = 2;
    /// The files of tests that a bind looks for.
    pub const FIND: usize = 3;
    /// The cases that a bind checks beside a weak pass (section 8.11).
    pub const BESIDE: usize = 4;
    /// The test files whose class and import lines a run reads (section 8.13).
    pub const HEADER_FILES: usize = 5;
    /// The bytes of the headers and imports that the read parses.
    pub const HEADER_BYTES: usize = 6;
    /// The cases that the lookup of the second names reads (R5).
    pub const SECOND_CASES: usize = 7;
    /// The imports and their names that the table keeps.
    pub const IMPORTS_KEPT: usize = 8;
    /// The bytes that the read of the class lines and the imports scans.
    pub const SCANNED: usize = 9;
    /// The texts that the table keeps.
    pub const TEXTS: usize = 10;
    pub fn count(of: usize) {
        add(of, 1);
    }
    pub fn add(of: usize, more: usize) {
        COUNTS.with(|c| {
            let mut n = c.get();
            n[of] += more;
            c.set(n);
        });
    }
    pub fn reset() {
        COUNTS.with(|c| c.set([0; 11]));
    }
    pub fn get() -> [usize; 11] {
        COUNTS.with(Cell::get)
    }
    thread_local! {
        static TABLE_BOUND: Cell<Option<usize>> = const { Cell::new(None) };
    }
    /// The bound of the table of the second names in the tests of this thread,
    /// in place of 1,000,000.
    pub fn set_table_bound(bound: Option<usize>) {
        TABLE_BOUND.with(|c| c.set(bound));
    }
    #[allow(dead_code)]
    pub fn table_bound() -> Option<usize> {
        TABLE_BOUND.with(Cell::get)
    }
    thread_local! {
        static SET_ALONE: Cell<bool> = const { Cell::new(false) };
    }
    /// With `true`, a bind of this thread gives the proof of the set alone,
    /// with no rule of section 8.11. A failed case that wrongly leaves the set
    /// of a weak pass shows only then.
    pub fn set_alone(on: bool) {
        SET_ALONE.with(|c| c.set(on));
    }
    pub fn is_set_alone() -> bool {
        SET_ALONE.with(Cell::get)
    }
}

/// One definition of a test file.
struct Found {
    line: usize,
    /// The first line of the items of the definition.
    first: usize,
    form: Form,
    /// False for a title of a call that is not the whole literal.
    plain: bool,
    test: TestName,
}

/// The literal of the title of a `.each` call whose table starts on the line
/// `def` and ends on a later one: `])('closes %s', ...)`, with the literal also
/// on the next line.
fn table_title(lines: &[&str], def: usize) -> Option<String> {
    let at = lines[def].find(".each(")? + ".each".len();
    let end = (def + SCAN_LINES).min(lines.len());
    let (line, off) = close_of(lines, def, at, end)?;
    let mut rest = lines[line][off..]
        .trim_start()
        .strip_prefix('(')?
        .trim_start();
    if rest.is_empty() {
        rest = lines.get(line + 1)?.trim_start();
    }
    literal(rest).map(str::to_string)
}

/// The definitions of a file, and its templates with a placeholder: the line and
/// the literal. It reads the file once. A template with a literal and no
/// placeholder (`it.each(rows)('closes')`) gives a name.
fn tests_of(lines: &[&str]) -> (Vec<Found>, Vec<(usize, String)>) {
    #[cfg(test)]
    calls::count(calls::TESTS_OF);
    let mut out = Vec::new();
    let mut templates = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim();
        if t.is_empty() || is_comment(t) {
            i += 1;
            continue;
        }
        let Some(d) = definition(lines, i, false) else {
            i += SCAN_LINES;
            continue;
        };
        let test = match classify(&d.text, d.annotated) {
            Some(Under::Test(t)) => Some(t),
            Some(Under::Template(name)) if name.contains(['%', '$']) || name.contains("#{") => {
                templates.push((d.line, name));
                None
            }
            // A table on more than one line: its title is a template of the
            // file, also with no placeholder.
            Some(Under::Template(name)) if name.is_empty() => {
                templates.extend(table_title(lines, d.line).map(|title| (d.line, title)));
                None
            }
            Some(Under::Template(name)) => Some(TestName {
                name,
                call: true,
                bt: false,
                recv: None,
            }),
            _ => None,
        };
        if let Some(test) = test {
            out.push(Found {
                line: d.line,
                first: d.first,
                form: form_of(&test, &d.text),
                plain: !test.call || test.bt || plain_call(&d.text, &test.name),
                test,
            });
        }
        i = d.last + 1;
    }
    (out, templates)
}

/// The names that the tests of a test file give, for the bind of a wildcard. It
/// is built once for each file.
struct AllNames {
    /// The whole names of the literal tests: the name of each definition and,
    /// for a call, its full titles with the titles of its groups. Each name has
    /// the lines of the definitions that give it.
    names: HashMap<String, Vec<usize>>,
    /// The full titles of the templates with a placeholder (`closes slowly %s`,
    /// also with the titles of its groups), each with the line of its template.
    templates: Vec<(usize, String)>,
    /// A case name to at most 2 lines of tests or templates that claim it, read
    /// once for each name: a tag asks for each case of its prefix.
    claimed: RefCell<HashMap<String, Vec<usize>>>,
}

impl AllNames {
    /// At most 2 distinct lines of the tests or templates of the file that claim
    /// the case `case`: its whole name is the name of the test, or it is a row of
    /// the test. A row has the name of its test before a row tail
    /// (`test_closes_slowly[1]`, `testClosesSlowly(int)`), or before a `/`
    /// (`TestOpensSlowly/a`), or a template of the test makes its title
    /// (`closes slowly 1`).
    fn claimed_by(&self, case: &str) -> Vec<usize> {
        if let Some(known) = self.claimed.borrow().get(case) {
            return known.clone();
        }
        let name = without_project(case);
        let subtest = name.split('/').next().unwrap_or(name);
        let mut lines: Vec<usize> = Vec::new();
        let add = |lines: &mut Vec<usize>, line: usize| {
            if lines.len() < 2 && !lines.contains(&line) {
                lines.push(line);
            }
        };
        for key in [name, head_of(name), subtest, head_of(subtest)] {
            for line in self.names.get(key).into_iter().flatten() {
                add(&mut lines, *line);
            }
        }
        for (line, t) in &self.templates {
            if lines.len() >= 2 {
                break;
            }
            if template_makes(t, name) {
                add(&mut lines, *line);
            }
        }
        self.claimed
            .borrow_mut()
            .insert(case.to_string(), lines.clone());
        lines
    }
}

fn all_names(lines: &[&str], tests: &[Found], templates: &[(usize, String)]) -> AllNames {
    let mut names: HashMap<String, Vec<usize>> = HashMap::new();
    for f in tests {
        names.entry(f.test.name.clone()).or_default().push(f.line);
        if f.test.call
            && let Some(chain) = ancestors(lines, f.line)
        {
            for title in full_titles(&chain, &f.test.name) {
                names.entry(title).or_default().push(f.line);
            }
        }
    }
    let mut out = Vec::new();
    for (line, literal) in templates {
        let chain = ancestors(lines, *line).unwrap_or_default();
        out.extend(full_titles(&chain, literal).map(|t| (*line, t)));
        out.push((*line, literal.clone()));
    }
    AllNames {
        names,
        templates: out,
        claimed: RefCell::new(HashMap::new()),
    }
}

/// What the other tests of a test file claim, for the bind of a wildcard: the
/// test under the tag is no other test.
struct Others<'a> {
    all: &'a AllNames,
    /// The line of the test, or of the template, under the tag.
    own: Option<usize>,
}

impl Others<'_> {
    /// True if a case of a wildcard belongs to another test of the file (see
    /// `AllNames::claimed_by`).
    fn claims(&self, case: &str) -> bool {
        self.all
            .claimed_by(case)
            .iter()
            .any(|l| Some(*l) != self.own)
    }
}

/// The other tests of the file of a tag, for the bind of a wildcard, or `None`
/// where no test or template stands under the tag. Then the tag names its cases
/// by the text alone, and no test of the file is another test.
fn other_names<'a>(lines: &[&str], all: &'a AllNames, tag: usize) -> Option<Others<'a>> {
    let own = (tag < lines.len())
        .then(|| under_tag_line(lines, tag))
        .filter(|scan| matches!(scan.under, Under::Test(_) | Under::Template(_)))
        .map(|scan| scan.line)?;
    Some(Others {
        all,
        own: Some(own),
    })
}

/// True if the literal of a template can give `title`, when each placeholder
/// reads as any text: `%s`, `$name`, `${...}` and `#{...}`.
fn template_makes(literal: &str, title: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '.' || c == '#';
    let mut parts = Vec::new();
    let (mut from, mut i) = (0, 0);
    while i < literal.len() {
        let rest = &literal[i..];
        let mut chars = rest.chars();
        let first = chars.next().unwrap_or(' ');
        let next = chars.next();
        let placeholder = match (first, next) {
            ('$' | '#', Some('{')) => {
                let one = [&rest[1..]];
                Some(close_of(&one, 0, 0, 1).map_or(rest.len(), |(_, end)| end + 1))
            }
            ('%', Some(c)) => Some(1 + c.len_utf8()),
            ('$', Some(c)) if word(c) => {
                Some(1 + rest[1..].find(|c| !word(c)).unwrap_or(rest.len() - 1))
            }
            _ => None,
        };
        match placeholder {
            Some(n) => {
                parts.push(&literal[from..i]);
                i += n;
                from = i;
            }
            None => i += first.len_utf8(),
        }
    }
    parts.push(&literal[from..]);
    let [head, middle @ .., tail] = parts.as_slice() else {
        return literal == title;
    };
    let Some(mut left) = title.strip_prefix(head).and_then(|t| t.strip_suffix(tail)) else {
        return false;
    };
    middle.iter().all(|part| {
        left.find(part)
            .map(|at| left = &left[at + part.len()..])
            .is_some()
    })
}

/// A line, to the groups around it (`ancestors`).
type Chains = RefCell<HashMap<usize, Option<Rc<[Title]>>>>;

/// `twin_ancestors` of a line.
type TwinChain = Option<(Rc<[Title]>, bool)>;

/// A line, to its chain of the twin check.
type TwinChains = RefCell<HashMap<usize, TwinChain>>;

/// What a bind reads of one test file. It is built once for all tags of the
/// file.
struct Facts {
    tests: Vec<Found>,
    /// A name of a test, with and without a `[<project>] ` prefix, to the
    /// definitions of `tests` that have it.
    by_name: HashMap<String, Vec<usize>>,
    templates: Vec<(usize, String)>,
    /// The lines `include_examples` and `include_context` of RSpec.
    includes: Vec<usize>,
    /// The names of the `mod` blocks.
    modules: HashSet<String>,
    /// A display name, to the lines of the methods that have it.
    displays: HashMap<String, Vec<usize>>,
    /// The chain of each line that a bind asked for.
    chains: Chains,
    /// The chain of the twin check of each line that a bind asked for.
    twin_chains: TwinChains,
    /// The names of the tests, for the wildcards of the file: built by the first
    /// wildcard.
    names: OnceCell<AllNames>,
}

impl Facts {
    fn of(lines: &[&str]) -> Facts {
        let (tests, templates) = tests_of(lines);
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        let mut displays: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, f) in tests.iter().enumerate() {
            let name = f.test.name.as_str();
            by_name.entry(name.to_string()).or_default().push(i);
            if without_project(name) != name {
                let short = without_project(name).to_string();
                by_name.entry(short).or_default().push(i);
            }
            if f.form == Form::Method
                && let Some(Some(display)) = display_name(lines, f.first, f.line)
            {
                displays.entry(display).or_default().push(f.line);
            }
        }
        let mut includes = Vec::new();
        let mut modules = HashSet::new();
        for (i, line) in lines.iter().enumerate() {
            let t = line.trim_start();
            let include = ["include_examples", "include_context"]
                .iter()
                .any(|w| t.strip_prefix(w).is_some_and(|r| r.starts_with([' ', '('])));
            if include {
                includes.push(i);
            }
            if t.contains("mod ")
                && !is_comment(t)
                && let Some(Some(group)) = group_title(t)
                && group.kind == GroupKind::Module
            {
                modules.insert(group.text);
            }
        }
        Facts {
            tests,
            by_name,
            templates,
            includes,
            modules,
            displays,
            chains: RefCell::new(HashMap::new()),
            twin_chains: RefCell::new(HashMap::new()),
            names: OnceCell::new(),
        }
    }

    /// The names of the tests of the file, built once.
    fn all_names(&self, lines: &[&str]) -> &AllNames {
        self.names
            .get_or_init(|| all_names(lines, &self.tests, &self.templates))
    }

    /// `twin_ancestors` of a line, once for each line.
    fn twin_chain(&self, lines: &[&str], line: usize) -> TwinChain {
        self.twin_chains
            .borrow_mut()
            .entry(line)
            .or_insert_with(|| {
                twin_ancestors(lines, line).map(|(chain, templates)| (Rc::from(chain), templates))
            })
            .clone()
    }

    /// `ancestors` of a line, once for each line.
    fn chain(&self, lines: &[&str], line: usize) -> Option<Rc<[Title]>> {
        self.chains
            .borrow_mut()
            .entry(line)
            .or_insert_with(|| ancestors(lines, line).map(Rc::from))
            .clone()
    }

    /// The definitions with this name, also behind a project prefix.
    fn named<'f>(&'f self, name: &str) -> impl Iterator<Item = &'f Found> {
        self.by_name
            .get(name)
            .into_iter()
            .flatten()
            .map(|i| &self.tests[*i])
    }
}

/// A language where a test can run again under another name (design 0.8.1,
/// part B, section 8.13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lang {
    Python,
    /// Java, Kotlin and C#: the files of the class index.
    Jvm,
    Php,
}

fn lang_of(path: &str) -> Option<Lang> {
    if path.ends_with(".py") {
        Some(Lang::Python)
    } else if is_indexed(path) {
        Some(Lang::Jvm)
    } else {
        path.ends_with(".php").then_some(Lang::Php)
    }
}

/// The most lines and bytes of a class header (design 0.8.1, part B, section
/// 8.14, R6.4). A header with no end within them names each class as a base.
const HEADER_LINES: usize = 64;
const HEADER_BYTES: usize = 16_384;
/// The most lines and bytes of a statement of Python, and of the parameters of a
/// method. An import with no end within them is no import (R6.1).
const IMPORT_LINES: usize = 200;
const IMPORT_BYTES: usize = 65_536;
/// The most groups around a class line that the read keeps.
const NESTED_CLASSES: usize = 32;
/// The most class lines, and the most names of imports, definitions and
/// bindings, that the table of 1 language holds (R6.3).
const TABLE_BOUND: usize = 1_000_000;

/// The bound of the table. The tests set a lower one.
fn table_bound() -> usize {
    #[cfg(test)]
    if let Some(bound) = calls::table_bound() {
        return bound;
    }
    TABLE_BOUND
}

/// A line that declares a class with a base.
struct ClassLine {
    /// The classes around it, then its own name.
    chain: Vec<String>,
    /// The package of Java or Kotlin, or the namespace of C#.
    package: Option<String>,
    /// The last part of the name of each base.
    bases: Vec<String>,
    /// True for a header with no end within its bound: its bases name each
    /// class.
    each_base: bool,
    /// The names that the body of the class defines, each with the types of the
    /// parameters of a method of Java, Kotlin or C#. `None` where the language
    /// has no overloads.
    defines: Vec<(String, Option<String>)>,
}

/// One name of a line `from <module> import <names>` of Python at the module
/// level, with no later binding of the name at the top level (R2). `*` is a
/// name.
struct ImportLine {
    module: String,
    name: String,
    /// The place of the import among the statements of the module level.
    order: usize,
}

/// What the table reads of one test file.
#[derive(Default)]
struct FileFacts {
    classes: Vec<ClassLine>,
    imports: Vec<ImportLine>,
    /// For a file with `import *`: each name that a statement of the top level
    /// of the module binds, with the place of the last one.
    bindings: HashMap<String, usize>,
}

/// The lines of a file, and for a language with braces, true for each line that
/// starts inside a string that no rule skips.
type CodeLines<'t> = (Vec<Cow<'t, str>>, Vec<bool>);

/// The lines with no text that cannot hold code (R4): a block string of Python,
/// a text block of Java or Kotlin, and a `/* */` comment of Java, Kotlin, C# or
/// PHP. A block that does not close skips nothing. It keeps the indent of each
/// line. A line inside another string reads as code: it can give a class line or
/// an import, so a false fail is possible. It gives no definition and no
/// binding, which would take a second name away.
fn without_blocks<'t>(lang: Lang, path: &str, lines: &[&'t str]) -> CodeLines<'t> {
    let out = match lang {
        Lang::Python => without_python_blocks(lines).map(|out| (out, Vec::new())),
        Lang::Jvm | Lang::Php => without_brace_blocks(lang, path, lines),
    };
    out.unwrap_or_else(|| {
        let all = lines.iter().map(|l| Cow::Borrowed(*l)).collect();
        (all, Vec::new())
    })
}

/// The place of the quotes of a line that opens a block of Python: a triple
/// quote at the start of a statement, also after `<name> =`, `(`, `return` or a
/// prefix of a string.
fn block_quote(line: &str) -> Option<(usize, &'static str)> {
    let at = line.find(['"', '\''])?;
    let quote = ["\"\"\"", "'''"]
        .into_iter()
        .find(|q| line[at..].starts_with(q))?;
    let before = &line[..at];
    if before.contains('#') {
        return None;
    }
    let prefix = before.len().checked_sub(
        before
            .chars()
            .rev()
            .take_while(|c| "rRbBuUfF".contains(*c))
            .count(),
    )?;
    let before = before[..prefix].trim();
    let name = |s: &str| {
        let s = s.split(':').next().unwrap_or("").trim();
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
    };
    let assigned = before
        .strip_suffix('=')
        .is_some_and(|target| name(target.trim()));
    let opens = before.is_empty() || before == "return" || before.ends_with('(') || assigned;
    opens.then_some((at, quote))
}

fn without_python_blocks<'t>(lines: &[&'t str]) -> Option<Vec<Cow<'t, str>>> {
    let mut out = Vec::with_capacity(lines.len());
    let mut open: Option<&str> = None;
    for &line in lines {
        #[cfg(test)]
        calls::add(calls::SCANNED, line.len());
        if let Some(quote) = open {
            if line.contains(quote) {
                open = None;
            }
            out.push(Cow::Borrowed(""));
            continue;
        }
        match block_quote(line) {
            Some((at, quote)) if !line[at + 3..].contains(quote) => {
                open = Some(quote);
                // The statement before the quotes stays, such as a binding.
                out.push(Cow::Owned(format!("{}''", &line[..at])));
            }
            _ => out.push(Cow::Borrowed(line)),
        }
    }
    open.is_none().then_some(out)
}

/// Where the scan of a line of Java, Kotlin, C# or PHP is.
enum Inside {
    Code,
    /// A `/* */` comment: its lines are skipped.
    Comment,
    /// A text block of Java or Kotlin: its lines are skipped.
    TextBlock,
    /// A string over more lines that no rule skips: a `/*` in it opens no
    /// comment. Its end: 3 quotes, a quote of C# verbatim, or a quote of PHP.
    Raw,
    Verbatim,
    Quoted(u8),
    /// A heredoc of PHP, with its label.
    Heredoc(String),
}

fn without_brace_blocks<'t>(lang: Lang, path: &str, lines: &[&'t str]) -> Option<CodeLines<'t>> {
    let lower = path.to_ascii_lowercase();
    let (java, kotlin) = (lower.ends_with(".java"), lower.ends_with(".kt"));
    let csharp = lower.ends_with(".cs");
    let mut inside = Inside::Code;
    let mut out = Vec::with_capacity(lines.len());
    let mut in_strings = Vec::with_capacity(lines.len());
    for &line in lines {
        #[cfg(test)]
        calls::add(calls::SCANNED, line.len());
        in_strings.push(matches!(
            inside,
            Inside::Raw | Inside::Verbatim | Inside::Quoted(_) | Inside::Heredoc(_)
        ));
        let bytes = line.as_bytes();
        // The parts of the line that hold no code.
        let mut skipped: Vec<(usize, usize)> = Vec::new();
        let mut from = 0;
        let mut i = 0;
        let end_of_quote = |at: usize, quote: u8| {
            let mut k = at;
            while k < bytes.len() {
                if bytes[k] == b'\\' {
                    k += 2;
                } else if bytes[k] == quote {
                    return Some(k + 1);
                } else {
                    k += 1;
                }
            }
            None
        };
        while i < bytes.len() {
            let rest = &bytes[i..];
            match &inside {
                Inside::Comment => match find_bytes(rest, b"*/") {
                    Some(at) => {
                        i += at + 2;
                        skipped.push((from, i));
                        inside = Inside::Code;
                    }
                    None => i = bytes.len(),
                },
                Inside::TextBlock | Inside::Raw => match find_bytes(rest, b"\"\"\"") {
                    Some(at) => {
                        i += at + 3;
                        if matches!(inside, Inside::TextBlock) {
                            skipped.push((from, i));
                        }
                        inside = Inside::Code;
                    }
                    None => i = bytes.len(),
                },
                Inside::Verbatim => {
                    if rest.starts_with(b"\"\"") {
                        i += 2;
                    } else {
                        if rest[0] == b'"' {
                            inside = Inside::Code;
                        }
                        i += 1;
                    }
                }
                Inside::Quoted(quote) => match end_of_quote(i, *quote) {
                    Some(end) => {
                        i = end;
                        inside = Inside::Code;
                    }
                    None => i = bytes.len(),
                },
                Inside::Heredoc(label) => {
                    let at = line.trim_start();
                    let closes = at
                        .strip_prefix(label.as_str())
                        .is_some_and(|after| ident_end(after) == 0);
                    if closes {
                        i = line.len() - at.len() + label.len();
                        inside = Inside::Code;
                    } else {
                        i = bytes.len();
                    }
                }
                Inside::Code => {
                    if rest.starts_with(b"//")
                        || lang == Lang::Php && rest[0] == b'#' && !rest.starts_with(b"#[")
                    {
                        break;
                    }
                    if rest.starts_with(b"/*") {
                        inside = Inside::Comment;
                        from = i;
                        i += 2;
                    } else if rest.starts_with(b"\"\"\"") && (java || kotlin || csharp) {
                        let at_the_end = line[i + 3..].trim().is_empty();
                        if at_the_end && (java || kotlin) {
                            inside = Inside::TextBlock;
                            from = i + 3;
                        } else {
                            inside = Inside::Raw;
                        }
                        i += 3;
                    } else if csharp && (rest.starts_with(b"@\"") || rest.starts_with(b"$@\"")) {
                        inside = Inside::Verbatim;
                        i += if rest[0] == b'$' { 3 } else { 2 };
                    } else if lang == Lang::Php && rest.starts_with(b"<<<") {
                        let after = line[i + 3..].trim_start().trim_start_matches(['"', '\'']);
                        let label = &after[..ident_end(after)];
                        if !label.is_empty() {
                            inside = Inside::Heredoc(label.to_string());
                        }
                        i = bytes.len();
                    } else if rest[0] == b'"' || rest[0] == b'\'' {
                        match end_of_quote(i + 1, rest[0]) {
                            Some(end) => i = end,
                            None => {
                                if lang == Lang::Php {
                                    inside = Inside::Quoted(rest[0]);
                                }
                                i = bytes.len();
                            }
                        }
                    } else {
                        i += 1;
                    }
                }
            }
        }
        if matches!(inside, Inside::Comment | Inside::TextBlock) {
            skipped.push((from, line.len()));
        }
        if skipped.is_empty() {
            out.push(Cow::Borrowed(line));
        } else {
            let mut next = 0;
            let blank = line.char_indices().map(|(at, c)| {
                while skipped.get(next).is_some_and(|&(_, end)| at >= end) {
                    next += 1;
                }
                let hidden = skipped.get(next).is_some_and(|&(start, _)| at >= start);
                if hidden && c != '\t' { ' ' } else { c }
            });
            out.push(Cow::Owned(blank.collect::<String>().trim_end().to_string()));
        }
    }
    (!matches!(inside, Inside::Comment | Inside::TextBlock)).then_some((out, in_strings))
}

fn find_bytes(text: &[u8], what: &[u8]) -> Option<usize> {
    text.windows(what.len()).position(|w| w == what)
}

/// The words that can stand before `class` or before the name of a method.
const DECLARATION_WORDS: [&str; 33] = [
    "public",
    "private",
    "protected",
    "internal",
    "abstract",
    "final",
    "sealed",
    "static",
    "open",
    "data",
    "inner",
    "partial",
    "export",
    "annotation",
    "value",
    "enum",
    "strictfp",
    "readonly",
    "unsafe",
    "override",
    "new",
    "virtual",
    "async",
    "extern",
    "suspend",
    "inline",
    "operator",
    "infix",
    "tailrec",
    "external",
    "synchronized",
    "native",
    "default",
];

/// A line after its annotations, attributes and declaration words. `None` when
/// an annotation does not close on the line.
fn after_prefixes(line: &str) -> Option<&str> {
    let skip = |s: &str, open: char, close: char| {
        let mut depth = 0usize;
        for (i, c) in s.char_indices() {
            if c == open {
                depth += 1;
            } else if c == close {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i + c.len_utf8());
                }
            }
        }
        None
    };
    let mut s = line;
    for _ in 0..16 {
        if let Some(after) = s.strip_prefix('@') {
            let end = after
                .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.' || c == ':'))
                .unwrap_or(after.len());
            s = &after[end..];
            if s.starts_with('(') {
                s = &s[skip(s, '(', ')')?..];
            }
        } else if s.starts_with('[') || s.starts_with("#[") {
            s = &s[skip(s, '[', ']')?..];
        } else {
            let (word, after) = s.split_at(ident_end(s));
            if !DECLARATION_WORDS.contains(&word) || !after.starts_with(char::is_whitespace) {
                return Some(s);
            }
            s = after;
        }
        s = s.trim_start();
    }
    None
}

/// The text after the word `class` of a line that declares a class: the line
/// starts with it, after annotations, attributes and modifiers.
fn class_start(line: &str) -> Option<&str> {
    let after = after_prefixes(line)?.strip_prefix("class")?;
    after
        .starts_with(char::is_whitespace)
        .then(|| after.trim_start())
}

/// The head of a class line after its name: up to the `:` of Python, or to the
/// `{` of the other languages, also over more lines while a bracket stays open
/// or the head goes on. With the head, its last line, and false when it has no
/// end within its bound.
fn header(lang: Lang, lines: &[Cow<str>], at: usize, first: &str) -> (String, usize, bool) {
    let mut out = String::new();
    let mut depth = 0usize;
    let mut quote = None;
    let goes_on = ["extends", "implements", "where"];
    let end = lines.len().min(at + HEADER_LINES);
    let mut last = at;
    let mut ended = false;
    'lines: for k in at..end {
        let text: &str = if k == at { first } else { &lines[k] };
        last = k;
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if out.len() >= HEADER_BYTES {
                break 'lines;
            }
            if let Some(q) = quote {
                if c == '\\' {
                    chars.next();
                } else if c == q {
                    quote = None;
                }
                continue;
            }
            match c {
                '"' | '\'' => quote = Some(c),
                '#' if lang == Lang::Python => break,
                '/' if lang != Lang::Python && chars.peek() == Some(&'/') => break,
                '<' | '>' if lang == Lang::Python => {}
                '(' | '[' | '<' => depth += 1,
                ')' | ']' | '>' | '}' => depth = depth.saturating_sub(1),
                '{' if lang != Lang::Python && depth == 0 => {
                    ended = true;
                    break 'lines;
                }
                '{' => depth += 1,
                ':' if lang == Lang::Python && depth == 0 => {
                    ended = true;
                    break 'lines;
                }
                ';' if depth == 0 => {
                    ended = true;
                    break 'lines;
                }
                _ => {}
            }
            out.push(c);
        }
        if depth == 0 {
            let here = out.trim_end();
            let open = here.ends_with([':', ',']) || goes_on.iter().any(|w| here.ends_with(w));
            let next = lines.get(k + 1).map_or("", |l| l.trim_start());
            let next =
                next.starts_with([':', ',', '{']) || goes_on.iter().any(|w| next.starts_with(w));
            if lang == Lang::Python || !(open || next) {
                ended = true;
                break;
            }
        }
        out.push(' ');
    }
    #[cfg(test)]
    calls::add(calls::HEADER_BYTES, out.len());
    (out, last, ended)
}

/// The byte offsets of a text outside each bracket, with their characters. A
/// text of Python has no pair of angle brackets: its `<` and `>` compare.
fn outside(text: &str, angles: bool) -> impl Iterator<Item = (usize, char)> {
    let mut depth = 0usize;
    text.char_indices().filter(move |&(_, c)| match c {
        '<' | '>' if !angles => depth == 0,
        '(' | '[' | '<' | '{' => {
            depth += 1;
            depth == 1
        }
        ')' | ']' | '>' | '}' => {
            depth = depth.saturating_sub(1);
            false
        }
        _ => depth == 0,
    })
}

/// The bytes of a text of Java, Kotlin, C# or PHP outside each bracket.
fn outside_brackets(text: &str) -> impl Iterator<Item = (usize, char)> {
    outside(text, true)
}

/// The parts of a text at each `mark` outside brackets.
fn split_outside(text: &str, mark: char, angles: bool) -> Vec<&str> {
    let mut from = 0;
    let mut out = Vec::new();
    for (at, c) in outside(text, angles) {
        if c == mark {
            out.push(&text[from..at]);
            from = at + c.len_utf8();
        }
    }
    out.push(&text[from..]);
    out
}

/// The first place of a word outside each bracket.
fn word_outside(text: &str, word: &str) -> Option<usize> {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    outside_brackets(text).map(|(i, _)| i).find(|&i| {
        text[i..].starts_with(word)
            && !text[..i].chars().next_back().is_some_and(ident)
            && !text[i + word.len()..].starts_with(ident)
    })
}

/// The names of the bases of a head: the arguments of the class of Python, the
/// class after `extends` of Java and PHP, and the list after `:` of Kotlin and
/// C#.
fn bases_of(lang: Lang, path: &str, head: &str) -> Vec<String> {
    let list = match lang {
        Lang::Python => {
            let mut after = head.trim_start();
            // The type parameters of Python 3.12.
            if after.starts_with('[') {
                let close = outside(after, false).nth(1).map(|(i, _)| i);
                after = close.map_or("", |i| &after[i..]).trim_start();
            }
            let Some(inner) = after.strip_prefix('(') else {
                return Vec::new();
            };
            &inner[..closing(inner).unwrap_or(inner.len())]
        }
        Lang::Jvm if !path.to_ascii_lowercase().ends_with(".java") => {
            let colon = outside_brackets(head).find(|(_, c)| *c == ':');
            let Some((at, _)) = colon else {
                return Vec::new();
            };
            let after = &head[at + 1..];
            &after[..word_outside(after, "where").unwrap_or(after.len())]
        }
        Lang::Jvm | Lang::Php => {
            let Some(at) = word_outside(head, "extends") else {
                return Vec::new();
            };
            let after = &head[at + "extends".len()..];
            let end = ["implements", "permits"]
                .iter()
                .filter_map(|w| word_outside(after, w))
                .min();
            &after[..end.unwrap_or(after.len())]
        }
    };
    let mut out = Vec::new();
    for item in split_outside(list, ',', lang != Lang::Python) {
        let item = item.trim();
        // A keyword argument of Python (`metaclass=M`) is no base.
        let end = item.find(['<', '(', '[', ' ', '{']).unwrap_or(item.len());
        if lang == Lang::Python && item.contains('=') {
            continue;
        }
        let name = item[..end].rsplit(['.', '\\', ':']).next().unwrap_or("");
        if !name.is_empty() && ident_end(name) == name.len() {
            out.push(name.to_string());
        }
    }
    out
}

/// The place of the `)` that closes a text after its `(`.
fn closing(inner: &str) -> Option<usize> {
    let mut depth = 1usize;
    inner.char_indices().find_map(|(i, c)| {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        (depth == 0).then_some(i)
    })
}

/// A method that a line of the body of a class declares: its name, and the text
/// in the brackets of its parameters.
fn method_line<S: AsRef<str>>(
    lang: Lang,
    path: &str,
    lines: &[S],
    at: usize,
) -> Option<(String, String)> {
    let line = lines.get(at)?.as_ref().trim_start();
    let s = after_prefixes(line)?;
    let lower = path.to_ascii_lowercase();
    let (name, open) = if lang == Lang::Php {
        let after = s.strip_prefix("function")?;
        let after = after.trim_start().trim_start_matches('&').trim_start();
        let name = &after[..ident_end(after)];
        let rest = after[name.len()..].trim_start();
        rest.starts_with('(').then_some((name, rest))?
    } else if lower.ends_with(".kt") {
        let mut after = s.strip_prefix("fun")?;
        if !after.starts_with([' ', '<']) {
            return None;
        }
        after = after.trim_start();
        if after.starts_with('<') {
            let close = outside_brackets(after).nth(1).map(|(i, _)| i)?;
            after = after[close..].trim_start();
        }
        let (name, rest) = match after.strip_prefix('`') {
            Some(quoted) => quoted.split_once('`')?,
            None => after.split_at(ident_end(after)),
        };
        let rest = rest.trim_start();
        rest.starts_with('(').then_some((name, rest))?
    } else {
        let (open, _) = outside_brackets(s).find(|(_, c)| *c == '(')?;
        let head = s[..open].trim_end();
        // The type parameters of a method of C#.
        let head = match head.strip_suffix('>') {
            Some(inner) if lower.ends_with(".cs") => {
                &inner[..inner.rfind('<').unwrap_or(inner.len())]
            }
            _ => head,
        };
        let ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
        let start = head
            .char_indices()
            .rev()
            .take_while(|&(_, c)| ident(c))
            .last()
            .map(|(i, _)| i)?;
        let before = head[..start].trim_end();
        // A method has a type before its name. An assignment and a call of the
        // name are no method.
        let a_type = before.ends_with(|c: char| ident(c) || ">]?.".contains(c));
        let first = &before[..ident_end(before)];
        let a_call = ["return", "throw", "else", "await", "yield", "new"].contains(&first)
            || before.ends_with(" new")
            || before.ends_with('.')
            || before.contains('=');
        (a_type && !a_call).then_some((&head[start..], &s[open..]))?
    };
    if name.is_empty() {
        return None;
    }
    // The parameters can go over more lines.
    let mut text = open[1..].to_string();
    let mut k = at + 1;
    while closing(&text).is_none() {
        if k >= lines.len() || k > at + HEADER_LINES || text.len() > HEADER_BYTES {
            return None;
        }
        text.push(' ');
        text.push_str(lines[k].as_ref());
        k += 1;
    }
    text.truncate(closing(&text)?);
    Some((name.to_string(), text))
}

/// The type and the name of each parameter of a method of Java, Kotlin or C#,
/// with no annotation, modifier or default value. `None` where a parameter is
/// not read.
fn parameters(path: &str, inner: &str) -> Option<Vec<(String, String)>> {
    let kotlin = path.to_ascii_lowercase().ends_with(".kt");
    let mut out = Vec::new();
    for item in split_outside(inner, ',', true) {
        let item = split_outside(item, '=', true)
            .first()
            .copied()
            .unwrap_or("");
        let mut item = after_prefixes(item.trim())?;
        loop {
            let (word, rest) = item.split_at(ident_end(item));
            let modifier = ["final", "ref", "out", "in", "params", "this", "scoped"];
            let kotlin_modifier = ["noinline", "crossinline"];
            let skip =
                modifier.contains(&word) && !kotlin || kotlin && kotlin_modifier.contains(&word);
            if !skip || !rest.starts_with(' ') {
                break;
            }
            item = rest.trim_start();
        }
        if item.is_empty() {
            continue;
        }
        let squeeze = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        if kotlin {
            let (many, item) = match item.strip_prefix("vararg ") {
                Some(rest) => ("vararg ", rest),
                None => ("", item),
            };
            let (name, kind) = item.split_once(':')?;
            out.push((format!("{many}{}", squeeze(kind)), name.trim().to_string()));
        } else {
            let (item, array) = match item.strip_suffix("[]") {
                Some(rest) if !rest.ends_with(char::is_whitespace) && rest.contains(' ') => {
                    (rest, "[]")
                }
                _ => (item, ""),
            };
            let at = item.rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == '@'))?;
            let (kind, name) = item.split_at(at + 1);
            let kind = squeeze(kind);
            if kind.is_empty() || name.is_empty() {
                return None;
            }
            out.push((format!("{kind}{array}"), name.to_string()));
        }
    }
    Some(out)
}

/// The types of the parameters of a method, as 1 text: 2 methods with the same
/// text override each other (R1.2).
fn types_of(parameters: &[(String, String)]) -> String {
    let types: Vec<&str> = parameters.iter().map(|p| p.0.as_str()).collect();
    types.join(",")
}

/// A type with no type argument and no package, as JUnit writes it in a name.
fn simple_type(kind: &str) -> String {
    let mut depth = 0usize;
    let bare: String = kind
        .chars()
        .filter(|&c| {
            match c {
                '<' => depth += 1,
                '>' => {
                    depth = depth.saturating_sub(1);
                    return false;
                }
                _ => {}
            }
            depth == 0 && c != '?' && !c.is_whitespace()
        })
        .collect();
    let bare = bare.trim_start_matches("vararg").replace("...", "[]");
    bare.rsplit('.').next().unwrap_or("").to_string()
}

/// True if the tail of a case of a class with only an overload of the test is
/// the tail of the tagged method (R1.4): with no parameter, a name with no `(`
/// or with `()`; else the types of JUnit, or the names that xUnit writes. A
/// tail that the bind cannot compare counts, so no failed run is lost.
fn has_the_parameter_tail(path: &str, tagged: &[(String, String)], rest: &str) -> bool {
    let tail = rest
        .strip_prefix('(')
        .map(|r| &r[..closing(r).unwrap_or(r.len())]);
    if tagged.is_empty() {
        return tail.is_none_or(|t| t.trim().is_empty());
    }
    let Some(tail) = tail else {
        return true;
    };
    let items: Vec<&str> = split_outside(tail, ',', true)
        .into_iter()
        .map(str::trim)
        .collect();
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".cs") {
        let names: Option<Vec<&str>> = items
            .iter()
            .map(|i| i.split_once(':').map(|(name, _)| name.trim()))
            .collect();
        return names.is_none_or(|names| names.iter().eq(tagged.iter().map(|p| &p.1)));
    }
    let kotlin = lower.ends_with(".kt");
    // The JVM type of a Kotlin type with `?` or of a function type can differ
    // from its name.
    if kotlin
        && tagged
            .iter()
            .any(|p| p.0.contains(['?', '(']) || p.0.contains("->"))
    {
        return true;
    }
    items.len() == tagged.len()
        && items.iter().zip(tagged).all(|(item, p)| {
            let (item, want) = (simple_type(item), simple_type(&p.0));
            item == want || kotlin && item.eq_ignore_ascii_case(&want)
        })
}

/// The names that a statement of Python binds: a `def`, a `class`, an
/// assignment, a `del` or an import.
fn bound_names(statement: &str) -> Vec<String> {
    let s = statement.trim();
    let one = |text: &str| {
        let name = &text.trim_start()[..ident_end(text.trim_start())];
        (!name.is_empty()).then(|| name.to_string())
    };
    if let Some(after) = s
        .strip_prefix("async def ")
        .or_else(|| s.strip_prefix("def "))
    {
        return one(after).into_iter().collect();
    }
    if let Some(after) = s.strip_prefix("class ") {
        return one(after).into_iter().collect();
    }
    let whole = |text: &str| {
        let text = text.trim();
        (!text.is_empty() && ident_end(text) == text.len()).then(|| text.to_string())
    };
    if let Some(after) = s.strip_prefix("del ") {
        return after.split(',').filter_map(whole).collect();
    }
    let imported = s
        .strip_prefix("from ")
        .and_then(|after| after.split_once("import"))
        .map(|(_, names)| (names, false))
        .or_else(|| s.strip_prefix("import ").map(|names| (names, true)));
    if let Some((names, module)) = imported {
        let names = names.trim().trim_start_matches('(').trim_end_matches(')');
        return names
            .split(',')
            .filter_map(|item| {
                let words: Vec<&str> = item.split_whitespace().collect();
                match words.as_slice() {
                    [_, "as", alias] => whole(alias),
                    [name] if module => whole(name.split('.').next().unwrap_or("")),
                    [name] => whole(name),
                    _ => None,
                }
            })
            .collect();
    }
    // The targets of each `=` outside brackets that is no part of `==`, `<=`,
    // `+=`, `:=` and the like.
    let bytes = s.as_bytes();
    let mut targets = Vec::new();
    let mut from = 0;
    for (at, c) in outside(s, false) {
        let before = at.checked_sub(1).map_or(b' ', |i| bytes[i]);
        if c == '=' && !b"=!<>+-*/%&|^:@".contains(&before) && bytes.get(at + 1) != Some(&b'=') {
            targets.push(&s[from..at]);
            from = at + 1;
        }
    }
    let lambda = |t: &str| {
        let mut words = t.split(|c: char| !(c.is_alphanumeric() || c == '_'));
        words.any(|w| w == "lambda")
    };
    targets
        .into_iter()
        // After `lambda`, an `=` gives a default of a parameter.
        .take_while(|t| !lambda(t))
        .map(|t| split_outside(t, ':', false).first().copied().unwrap_or(""))
        .flat_map(|t| split_outside(t, ',', false))
        .filter_map(|t| {
            let t = t.trim().trim_start_matches(['*', '(', '[']);
            whole(t.trim_end_matches([')', ']']))
        })
        .collect()
}

/// The module and the names of a statement `from <module> import <names>`. A
/// name with `as` is an alias, and it is not in the names.
fn import_statement(statement: &str) -> Option<(String, Vec<String>)> {
    let after = statement.trim().strip_prefix("from ")?.trim_start();
    let end = after
        .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
        .unwrap_or(after.len());
    let (module, after) = after.split_at(end);
    let after = after.trim_start().strip_prefix("import")?;
    if !after.starts_with([' ', '(', '*']) {
        return None;
    }
    let names = after
        .trim()
        .trim_start_matches('(')
        .trim_end_matches([')', ' ']);
    let names = names
        .split(',')
        .map(str::trim)
        .filter(|n| *n == "*" || !n.is_empty() && ident_end(n) == n.len())
        .map(str::to_string)
        .collect();
    Some((module.to_string(), names))
}

/// A line of Python with each string as `''` and with no comment. It counts the
/// brackets outside strings. A triple quote that opens no block leaves its
/// lines as code, and their brackets do not count.
fn python_line(line: &str, depth: &mut usize, triple: &mut Option<&'static str>) -> (String, bool) {
    let mut out = String::new();
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        if let Some(quote) = *triple {
            if let Some(after) = rest.strip_prefix(quote) {
                *triple = None;
                rest = after;
            } else {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
            continue;
        }
        if c == '#' {
            break;
        }
        if c == '"' || c == '\'' {
            let long = ["\"\"\"", "'''"].into_iter().find(|q| rest.starts_with(q));
            out.push_str("''");
            if let Some(quote) = long {
                match rest[3..].find(quote) {
                    Some(at) => rest = &rest[3 + at + 3..],
                    None => {
                        *triple = Some(quote);
                        rest = &rest[3..];
                    }
                }
                continue;
            }
            let mut chars = rest[1..].char_indices();
            let mut end = rest.len();
            while let Some((i, d)) = chars.next() {
                if d == '\\' {
                    chars.next();
                } else if d == c {
                    end = 1 + i + 1;
                    break;
                }
            }
            rest = &rest[end..];
            continue;
        }
        match c {
            '(' | '[' | '{' => *depth += 1,
            ')' | ']' | '}' => *depth = depth.saturating_sub(1),
            _ => {}
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    match out.trim_end().strip_suffix('\\') {
        Some(head) => (head.to_string(), true),
        None => (out, false),
    }
}

/// A block of a `def` or a `class` of Python around a statement.
struct Block {
    indent: usize,
    class: bool,
    /// The class line of the table, for a class with a base.
    line: Option<usize>,
    /// The indent of the first line of the body.
    body: Option<usize>,
}

/// A statement after each condition, loop or `try` on its line, which stays at
/// its level (R2.1), and true when it stood after one. `None` for a head with
/// nothing after it.
fn after_conditions(statement: &str) -> Option<(&str, bool)> {
    let mut s = statement.trim();
    let mut under = false;
    loop {
        let word = &s[..ident_end(s)];
        let compound = [
            "if", "elif", "else", "try", "except", "finally", "with", "for", "while",
        ]
        .contains(&word)
            || word == "async" && !s.starts_with("async def ");
        if !compound {
            break;
        }
        let (at, _) = outside(s, false).find(|(_, c)| *c == ':')?;
        s = s[at + 1..].trim();
        under = true;
    }
    (!s.is_empty()).then_some((s, under))
}

/// The statements of a file of Python, for the definitions in a class (R1) and
/// the imports and bindings of the module level (R2).
#[derive(Default)]
struct Statements {
    blocks: Vec<Block>,
    /// True after a statement with no end within its bound: the scan then
    /// reads no definition and no binding, so no second name goes. It still
    /// reads the imports.
    lost: bool,
    order: usize,
    bindings: HashMap<String, usize>,
    imports: Vec<ImportLine>,
}

impl Statements {
    /// The names of a `from` import of the module level.
    fn import(&mut self, statement: &str) {
        if let Some((module, names)) = import_statement(statement) {
            let order = self.order;
            self.imports
                .extend(names.into_iter().map(|name| ImportLine {
                    module: module.clone(),
                    name,
                    order,
                }));
        }
    }

    /// A statement that starts inside a string which opens no block: its lines
    /// read as code, so it can give an import. It gives no definition and no
    /// binding, and it opens and closes no block.
    fn read_in_string(&mut self, statement: &str) {
        if let Some((s, _)) = after_conditions(statement)
            && self.blocks.is_empty()
        {
            self.order += 1;
            self.import(s);
        }
    }

    /// 1 statement, or a part of a line with `;`. `class` is the class line of
    /// the table that starts at its line. `top_level` is true for a line at the
    /// left margin that no condition, loop, `try` or `with` starts.
    fn read(
        &mut self,
        statement: &str,
        indent: usize,
        class: Option<usize>,
        top_level: bool,
        defines: &mut [ClassLine],
    ) {
        let Some((s, under_a_condition)) = after_conditions(statement) else {
            return;
        };
        let function = s.starts_with("def ") || s.starts_with("async def ");
        let a_class = s.starts_with("class ");
        let names = bound_names(s);
        // A binding after a condition on its line is no definition: it can
        // fail to run, so the second name stays.
        if !self.lost
            && !under_a_condition
            && let Some(block) = self.blocks.last_mut()
            && block.class
            && *block.body.get_or_insert(indent) == indent
            && let Some(line) = block.line
        {
            let found = names.iter().map(|n| (n.clone(), None));
            defines[line].defines.extend(found);
        }
        if self.blocks.is_empty() {
            self.order += 1;
            // A binding in a block can fail to run, so it takes no second name
            // away (R2.2).
            if !self.lost && top_level {
                for name in &names {
                    self.bindings.insert(name.clone(), self.order);
                }
            }
            // Also after a statement with no end: an import only adds a second
            // name.
            self.import(s);
        }
        if function || a_class {
            self.blocks.push(Block {
                indent,
                class: a_class,
                line: class.filter(|_| a_class),
                body: None,
            });
            // The body can start on the line of the head.
            if let Some((at, _)) = outside(s, false).find(|(_, c)| *c == ':') {
                let rest = s[at + 1..].trim();
                if !rest.is_empty() {
                    self.read(rest, indent + 1, None, false, defines);
                }
            }
        }
    }
}

/// A group around a class line of a language with braces, by the indent.
struct Around {
    indent: usize,
    namespace: bool,
    name: String,
    /// The class line of the table, for a class with a base.
    line: Option<usize>,
    /// The last line of its head, and the indent of the first line of its body.
    head_end: usize,
    body: Option<usize>,
}

/// The class lines and the import lines of a test file. It reads the file once,
/// and each header, statement and parameter list in a bounded count of lines
/// and bytes. The groups around a class come from the indent, as the rest of the
/// scan reads them.
fn header_lines(lang: Lang, path: &str, raw: &[&str]) -> FileFacts {
    let (lines, in_strings) = without_blocks(lang, path, raw);
    let mut classes: Vec<ClassLine> = Vec::new();
    let package = match lang {
        Lang::Jvm => {
            let code: Vec<&str> = lines.iter().map(AsRef::as_ref).collect();
            package_line(&code)
        }
        Lang::Python | Lang::Php => None,
    };
    let mut around: Vec<Around> = Vec::new();
    let mut python = Statements::default();
    // A statement of Python that goes on, its indent, its lines, the class line
    // that starts it, and true when it starts inside a string.
    let mut pending: Option<(String, usize, usize, Option<usize>, bool)> = None;
    let mut depth = 0usize;
    let mut triple = None;
    for i in 0..lines.len() {
        let line: &str = &lines[i];
        let t = line.trim_start().trim_start_matches('\u{feff}');
        let skip = t.is_empty() || is_comment(t);
        if skip && (lang != Lang::Python || pending.is_none()) {
            continue;
        }
        let ind = indent(line);
        // A line that goes on with the head above it closes no group.
        let goes_on = t.starts_with(['{', '}', ')', ':', ',', '('])
            || ["extends ", "implements ", "where "]
                .iter()
                .any(|w| t.starts_with(w));
        if !goes_on {
            while around.last().is_some_and(|g| g.indent >= ind) {
                around.pop();
            }
        }
        // A method in the body of a class (R1).
        if lang != Lang::Python
            && !goes_on
            && !in_strings.get(i).is_some_and(|&inside| inside)
            && let Some(group) = around.last_mut()
            && !group.namespace
            && i > group.head_end
            && *group.body.get_or_insert(ind) == ind
            && let Some(at) = group.line
            && let Some((name, inner)) = method_line(lang, path, &lines, i)
        {
            let types = (lang == Lang::Jvm)
                .then(|| parameters(path, &inner).map(|p| types_of(&p)))
                .flatten();
            // A method of Java whose parameters are not read removes no second
            // name.
            if lang == Lang::Php || types.is_some() {
                classes[at].defines.push((name, types));
            }
        }
        let name = |text: &str| text[..ident_end(text)].to_string();
        if lang == Lang::Jvm
            && let Some(after) = t.strip_prefix("namespace ")
            && !after.trim_end().ends_with(';')
        {
            let end = after
                .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
                .unwrap_or(after.len());
            if end > 0 && around.len() < NESTED_CLASSES {
                around.push(Around {
                    indent: ind,
                    namespace: true,
                    name: after[..end].to_string(),
                    line: None,
                    head_end: i,
                    body: None,
                });
            }
            continue;
        }
        // The class line comes first: each line reads as code, also one that
        // the statements read as a part of another.
        let mut stored = None;
        if let Some(after) = class_start(t)
            && !name(after).is_empty()
        {
            let own = name(after);
            let (head, head_end, ended) = header(lang, &lines, i, &after[own.len()..]);
            let bases = bases_of(lang, path, &head);
            let of = |namespace: bool| {
                let of = around.iter().filter(move |g| g.namespace == namespace);
                of.map(|g| g.name.clone()).collect::<Vec<_>>()
            };
            let namespaces = of(true);
            let mut chain = of(false);
            chain.push(own.clone());
            // A class with no base is no subclass: it is not in the table.
            if !bases.is_empty() || !ended {
                stored = Some(classes.len());
                classes.push(ClassLine {
                    chain,
                    package: if namespaces.is_empty() {
                        package.clone()
                    } else {
                        Some(namespaces.join("."))
                    },
                    bases,
                    each_base: !ended,
                    defines: Vec::new(),
                });
            }
            if around.len() < NESTED_CLASSES {
                around.push(Around {
                    indent: ind,
                    namespace: false,
                    name: own,
                    line: stored,
                    head_end,
                    body: None,
                });
            }
        }
        if lang != Lang::Python {
            continue;
        }
        #[cfg(test)]
        calls::add(calls::SCANNED, line.len());
        let in_string = triple.is_some();
        let (code, more) = python_line(line, &mut depth, &mut triple);
        let (text, _, count, ..) =
            pending.get_or_insert((String::new(), ind, 0, stored, in_string));
        text.push_str(&code);
        text.push(' ');
        *count += 1;
        let too_long = *count >= IMPORT_LINES || text.len() >= IMPORT_BYTES;
        if depth == 0 && !more {
            if let Some((text, indent, _, class, in_string)) = pending.take()
                && !text.trim().is_empty()
            {
                if in_string {
                    for part in split_outside(&text, ';', false) {
                        python.read_in_string(part);
                    }
                    continue;
                }
                while python.blocks.last().is_some_and(|b| b.indent >= indent) {
                    python.blocks.pop();
                }
                // Each part of a line with `;` stands in the block that the
                // start of the line opens.
                let top_level = indent == 0 && after_conditions(&text).is_some_and(|(_, u)| !u);
                for part in split_outside(&text, ';', false) {
                    python.read(part, indent, class, top_level, &mut classes);
                }
            }
        } else if too_long {
            pending = None;
            depth = 0;
            python.lost = true;
        }
    }
    let Statements {
        bindings, imports, ..
    } = python;
    let mut out = FileFacts {
        classes,
        ..FileFacts::default()
    };
    // An import counts only when no later line binds its name (R2.2). The
    // names of `*` are known only for a tag, so its file keeps its bindings.
    out.imports = imports
        .into_iter()
        .filter(|i| i.name == "*" || bindings.get(&i.name).is_none_or(|&last| last <= i.order))
        .collect();
    if out.imports.iter().any(|i| i.name == "*") {
        out.bindings = bindings;
    }
    out
}

/// The texts of the table, each kept once (R6.2).
#[derive(Default)]
struct Texts {
    ids: HashMap<Rc<str>, u32>,
    list: Vec<Rc<str>>,
}

impl Texts {
    fn intern(&mut self, text: &str) -> u32 {
        if let Some(&id) = self.ids.get(text) {
            return id;
        }
        #[cfg(test)]
        calls::count(calls::TEXTS);
        let id = self.list.len() as u32;
        let text: Rc<str> = Rc::from(text);
        self.list.push(text.clone());
        self.ids.insert(text, id);
        id
    }

    fn get(&self, id: u32) -> &str {
        &self.list[id as usize]
    }
}

/// A class line of the table.
struct ClassEntry {
    /// The place of its file in the files of the table.
    file: u32,
    /// Its class chain, joined by `.`.
    chain: u32,
    package: Option<u32>,
    defines: Box<[(u32, Option<u32>)]>,
}

/// A name of an import of the table.
struct Imported {
    file: u32,
    module: u32,
    name: u32,
    order: usize,
}

/// The cases of 1 name of a test that did not pass, by their `classname` and
/// by each end of it at a `.`.
#[derive(Default)]
struct HeadCases {
    full: HashMap<String, Vec<u32>>,
    ends: HashMap<String, Vec<u32>>,
    all: Vec<u32>,
}

/// The class lines and the import lines of the test files of a language, read
/// once in a run. It keeps no other text of a file.
#[derive(Default)]
struct SecondTable<'a> {
    texts: Texts,
    files: Vec<&'a str>,
    classes: Vec<ClassEntry>,
    /// The name of a base, to the class lines that name it.
    derived: HashMap<u32, Vec<u32>>,
    /// The class lines whose bases name each class.
    each_base: Vec<u32>,
    /// The last part of the module of an import, to the imports.
    imports: HashMap<u32, Vec<Imported>>,
    /// A file with `import *`, to the bindings of its module level.
    bindings: HashMap<u32, HashMap<u32, usize>>,
    /// The count of the names of imports, definitions and bindings.
    names: usize,
    /// True when the read stopped at a bound (R6.3).
    full: bool,
}

impl<'a> SecondTable<'a> {
    /// Adds a file. It stops at a bound, and the table is then full.
    fn add(&mut self, path: &'a str, facts: FileFacts) {
        let bound = table_bound();
        let file = self.files.len() as u32;
        self.files.push(path);
        for class in facts.classes {
            if self.classes.len() >= bound || self.names + class.defines.len() > bound {
                self.full = true;
                return;
            }
            self.names += class.defines.len();
            let at = self.classes.len() as u32;
            for base in &class.bases {
                let base = self.texts.intern(base);
                self.derived.entry(base).or_default().push(at);
            }
            if class.each_base {
                self.each_base.push(at);
            }
            let chain = self.texts.intern(&class.chain.join("."));
            let package = class.package.map(|p| self.texts.intern(&p));
            let defines = class
                .defines
                .iter()
                .map(|(name, types)| {
                    let types = types.as_ref().map(|t| self.texts.intern(t));
                    (self.texts.intern(name), types)
                })
                .collect();
            self.classes.push(ClassEntry {
                file,
                chain,
                package,
                defines,
            });
        }
        let more = facts.imports.len() + facts.bindings.len();
        if self.names + more > bound {
            self.full = true;
            return;
        }
        self.names += more;
        for import in facts.imports {
            let last = import.module.rsplit('.').next().unwrap_or("");
            if last.is_empty() {
                continue;
            }
            #[cfg(test)]
            calls::count(calls::IMPORTS_KEPT);
            let last = self.texts.intern(last);
            let entry = Imported {
                file,
                module: self.texts.intern(&import.module),
                name: self.texts.intern(&import.name),
                order: import.order,
            };
            self.imports.entry(last).or_default().push(entry);
        }
        if !facts.bindings.is_empty() {
            let bound = facts
                .bindings
                .iter()
                .map(|(name, &order)| (self.texts.intern(name), order))
                .collect();
            self.bindings.insert(file, bound);
        }
    }
}

/// True if the module of an import in the file `from` is the module of the tag
/// file. A relative module, read from the folder of `from`, names the tag file.
/// An absolute one names the file beside `from` when `exists` has it (R3), else
/// its dotted path relates to that of the tag file.
fn imports_the_file(module: &str, from: &str, tag: &str, exists: &dyn Fn(&str) -> bool) -> bool {
    let dots = module.len() - module.trim_start_matches('.').len();
    let mut folder = folder_of(from);
    let file_of = |folder: &str, rest: &str| {
        let rest = rest.replace('.', "/");
        if folder.is_empty() {
            format!("{rest}.py")
        } else {
            format!("{folder}/{rest}.py")
        }
    };
    if dots == 0 {
        let beside = file_of(folder, module);
        return if exists(&beside) {
            beside == tag
        } else {
            relates(module, &dotted(tag))
        };
    }
    for _ in 1..dots.min(NESTED_CLASSES) {
        folder = folder_of(folder);
    }
    file_of(folder, &module[dots..]) == tag
}

/// The second names of a test: the full names under which it runs again. Each
/// holds true when only an overload of the test stands there (R1.4).
#[derive(Default)]
struct SecondNames<'a> {
    /// The `classname` of each second name of pytest, Java, Kotlin or C#.
    classnames: HashMap<String, bool>,
    /// Each end of a second name of pytest at a `.`, with the whole name: a
    /// `classname` relates to a name when it is one of them, or when one of its
    /// own ends is a whole name.
    ends: HashMap<String, bool>,
    /// The file of a subclass of PHP, with its class chain.
    php: Vec<(&'a str, String)>,
    /// The files that hold a class of a second name or an import of the module
    /// of the test (SD624 places a failed case of a second name with no `file`
    /// in one of them).
    files: Vec<&'a str>,
    /// True when the table is full: a failed case of the name under another
    /// `classname` then counts too (R6.3).
    full: bool,
}

impl<'a> SecondNames<'a> {
    fn is_empty(&self) -> bool {
        self.classnames.is_empty() && self.php.is_empty() && !self.full
    }

    fn add(&mut self, full: String, overload: bool) {
        let flag = self.classnames.entry(full).or_insert(overload);
        *flag &= overload;
    }

    /// The `classname` of a case, and for PHPUnit its `file`, against the
    /// second names: `Some(true)` when only an overload stands there.
    fn holds(&self, lang: Lang, case: &Case) -> Option<bool> {
        let cn = case.classname.as_deref()?;
        match lang {
            Lang::Python => {
                let own = self.ends.get(cn).copied();
                let after = cn
                    .match_indices('.')
                    .take(NESTED_CLASSES)
                    .filter_map(|(i, _)| self.classnames.get(&cn[i + 1..]).copied());
                own.into_iter().chain(after).reduce(|a, b| a && b)
            }
            Lang::Jvm => self.classnames.get(&cn.replace(['$', '+'], ".")).copied(),
            Lang::Php => {
                let cn = cn.replace('\\', ".");
                let file = report_path(case.file.as_deref()?);
                let found = self
                    .php
                    .iter()
                    .any(|(of, chain)| same_file(&file, of) && ends_in_segments(&cn, chain));
                found.then_some(false)
            }
        }
    }
}

/// The rest of the name of a case after the name of a test, when the rest is a
/// row tail. A tag of C# also reads the class or the full class name before the
/// name, as xUnit writes it, with `+` for a nested class.
fn row_tail(lang: Lang, path: &str, test: &str, case: &Case) -> Option<String> {
    let fits = |name: &str| {
        name.strip_prefix(test)
            .filter(|rest| {
                rest.is_empty()
                    || match lang {
                        Lang::Python => rest.starts_with('['),
                        Lang::Jvm => {
                            rest.starts_with(['(', '['])
                                || rest.starts_with(" [")
                                || tail_at(rest, 0)
                        }
                        Lang::Php => rest.starts_with(" with data set") || tail_at(rest, 0),
                    }
            })
            .map(str::to_string)
    };
    if let Some(rest) = fits(&case.name) {
        return Some(rest);
    }
    if !path.to_ascii_lowercase().ends_with(".cs") {
        return None;
    }
    let cn = case.classname.as_deref()?.replace('+', ".");
    let class = cn.rsplit('.').next().unwrap_or("");
    let name = case.name.replace('+', ".");
    // The name can start with the class, with the full class name, or with the
    // classes around a nested class.
    let around = cn.match_indices('.').map(|(i, _)| &cn[i + 1..]);
    [cn.as_str(), class]
        .into_iter()
        .chain(around)
        .find_map(|of| fits(name.strip_prefix(of)?.strip_prefix('.')?))
}

/// The letters and digits of a text: a separator of jest-junit with no letter
/// and no digit does not change them.
fn letters_and_digits(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// The most bytes of a separator of jest-junit that the bind reads.
const SEPARATOR_BYTES: usize = 64;

/// The dotted path of a file: the path without its extension, with `.` for `/`.
fn dotted(path: &str) -> String {
    let stem = match path.rsplit_once('.') {
        Some((s, ext)) if !ext.contains('/') && !s.is_empty() && !s.ends_with('/') => s,
        _ => path,
    };
    stem.replace('/', ".")
}

/// True if `dotted_path` ends with `key` in whole segments.
fn ends_in_segments(dotted_path: &str, key: &str) -> bool {
    dotted_path == key
        || dotted_path
            .strip_suffix(key)
            .is_some_and(|p| p.ends_with('.'))
}

/// True if 2 dotted names are equal or one ends the other at a `.`: runners
/// write them from their own root.
fn relates(a: &str, b: &str) -> bool {
    ends_in_segments(a, b) || ends_in_segments(b, a)
}

/// True if a file path of a case names the test file of a tag. `case_file` has
/// forward slashes and no leading `./`. A runner that starts in a subfolder
/// writes a shorter path, so the tag path can also end with `/` and the path of
/// the case.
pub(crate) fn same_file(case_file: &str, path: &str) -> bool {
    let ends = |long: &str, short: &str| {
        long.strip_suffix(short)
            .is_some_and(|rest| rest.ends_with('/'))
    };
    case_file == path || ends(case_file, path) || ends(path, case_file)
}

/// A path of a report with forward slashes and no leading `./`.
pub(crate) fn report_path(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches("./").to_string()
}

/// The file of a failed case as a path of the code tree, for the filter of SD624.
/// It reads the path as the binder does (`report_path`), takes out the `.` and
/// `..` segments, and makes an absolute path the longest path of `tree` that it
/// ends with. A path that names no file of the tree stays as it is.
pub fn case_file(file: &str, tree: &[String]) -> String {
    let path = report_path(file);
    let absolute = path.starts_with('/') || path.as_bytes().get(1) == Some(&b':');
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            _ => parts.push(seg),
        }
    }
    let clean = parts.join("/");
    if !absolute {
        return clean;
    }
    tree.iter()
        .filter(|t| clean.ends_with(&format!("/{t}")) || clean == **t)
        .max_by_key(|t| t.len())
        .cloned()
        .unwrap_or(path)
}

/// The separators of the segments of a case name. A space inside a name is no
/// separator: `Closes when cold` is one segment.
const SEPS: [&str; 6] = [" > ", " \u{203a} ", "::", "/", ".", "#"];

/// True if `text` has `lit` as a whole segment: at the start or after a
/// separator, and at the end or before a separator.
fn has_whole(text: &str, lit: &str) -> bool {
    !lit.is_empty()
        && text.match_indices(lit).any(|(i, _)| {
            let j = i + lit.len();
            (i == 0 || SEPS.iter().any(|s| text[..i].ends_with(s)))
                && (j == text.len() || SEPS.iter().any(|s| text[j..].starts_with(s)))
        })
}

/// The case name, and the parts of it before each `(` and ` [`: a report adds
/// the parameters of a method after its name (`closes()`, `closes(int) [1] 3`).
fn tail_variants(case: &str) -> Vec<&str> {
    let mut out = vec![case];
    for (i, c) in case.char_indices() {
        if i > 0 && (c == '(' || case[i..].starts_with(" [")) {
            out.push(case[..i].trim_end());
        }
    }
    out
}

/// The head of a case name for an identifier: the part before the parameters
/// that start right after the name (`test_x[1-2]`, `test1(String) [1] a`) and
/// before ` with data set` (PHPUnit). A `(` after a space is part of a display
/// name.
fn cut_head(case: &str) -> &str {
    let mut cut = case.find(" with data set").unwrap_or(case.len());
    for (i, c) in case.char_indices() {
        if i < cut && (c == '(' || c == '[') && i > 0 && !case[..i].ends_with(char::is_whitespace) {
            cut = i;
            break;
        }
    }
    &case[..cut]
}

/// True if the name of the case can name the test (design 0.8.1, D82 item 4).
/// It is wide on purpose: each case that it accepts is read, and the identity of
/// the test then decides what the case is.
///
/// - A Go method of a suite: `<Test function>/<method>`, and more segments for a
///   subtest.
/// - A name in a literal (the form call): the name is a whole segment, or it is
///   the end of the case name after a space, unless the case name has a segment
///   of ` > `. A Kotlin name in backticks has the parameters after it.
/// - An identifier: it is a whole segment of the name before its parameters.
fn name_match(case: &str, test: &TestName) -> bool {
    if test.recv.is_some() {
        // A case of one segment names no method.
        return case.split('/').nth(1) == Some(test.name.as_str());
    }
    if !test.call {
        return has_whole(cut_head(case), &test.name);
    }
    let lit = test.name.as_str();
    let variants = if test.bt {
        tail_variants(case)
    } else {
        vec![case]
    };
    let space = |v: &str| {
        v.strip_suffix(lit).is_some_and(|prefix| {
            prefix.ends_with(' ') && !prefix.contains(" > ") && !prefix.contains(" \u{203a} ")
        })
    };
    variants.iter().any(|v| has_whole(v, lit) || space(v))
}

/// The types that a line `suite.Run(t, ...)` runs: `new(<Type>)` and
/// `&<Type>{...}`.
fn suite_types(call: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (open, close) in [("new(", ')'), ("&", '{')] {
        for (at, _) in call.match_indices(open) {
            let rest = &call[at + open.len()..];
            let n = ident_end(rest);
            if n > 0 && rest[n..].starts_with(close) {
                out.push(rest[..n].to_string());
            }
        }
    }
    out
}

/// The functions of the test files of a Go package that run suites, and the
/// methods of the types.
#[derive(Default)]
struct Suites {
    /// A test function, and a type that it runs.
    runs: Vec<(String, String)>,
    /// A type, and a method of it.
    methods: HashSet<(String, String)>,
}

impl Suites {
    /// Adds the lines of one file. A function `func TestX(t *testing.T)` runs a
    /// type when its lines have `suite.Run(t, new(<Type>))` or `suite.Run(t,
    /// &<Type>{...})`.
    fn read(&mut self, text: &str) {
        let mut current: Option<&str> = None;
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("func ") {
                if rest.starts_with('(') {
                    // A method: `func (s *Suite) TestX(`.
                    current = None;
                    if let Some(close) = rest.find(')') {
                        let recv = rest[1..close].split_whitespace().last().unwrap_or("");
                        let recv = recv.trim_start_matches('*');
                        let after = rest[close + 1..].trim_start();
                        let name = &after[..ident_end(after)];
                        if !recv.is_empty() && !name.is_empty() {
                            self.methods.insert((recv.to_string(), name.to_string()));
                        }
                    }
                } else {
                    let name = &rest[..ident_end(rest)];
                    current = (name.starts_with("Test") && rest[name.len()..].starts_with('('))
                        .then_some(name);
                }
            }
            if let Some(func) = current
                && let Some(at) = line.find("suite.Run(")
            {
                for t in suite_types(&line[at..]) {
                    self.runs.push((func.to_string(), t));
                }
            }
        }
    }

    /// The functions that run the Go suite of the type `ty` and that can name
    /// its method `method`. The result leaves out a function that also runs
    /// another type with a method of the same name: the cases of both methods
    /// have one name, so they bind to neither. The result is empty when no
    /// function runs the type, and then the method binds no case.
    fn funcs(&self, ty: &str, method: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (func, t) in &self.runs {
            let clash = self.runs.iter().any(|(g, other)| {
                g == func
                    && other != ty
                    && self.methods.contains(&(other.clone(), method.to_string()))
            });
            if t == ty && !clash && !out.contains(func) {
                out.push(func.clone());
            }
        }
        out
    }
}

/// What a bind reads of the `_test.go` files of one folder. They are read once.
#[derive(Default)]
struct GoFolder {
    suites: Suites,
    /// A receiver and a name of a `func`, to the files that define it.
    funcs: HashMap<(Option<String>, String), HashSet<String>>,
}

/// The path of the folder of a file, or an empty text for a file in the root.
fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(f, _)| f)
}

/// The ends of a path at each `/`, the longest first: `a/b/c`, `b/c`, `c`.
fn path_ends(path: &str) -> impl Iterator<Item = &str> {
    std::iter::once(path).chain(path.match_indices('/').map(|(i, _)| &path[i + 1..]))
}

/// The ends of a dotted name at each `.`, the longest first.
fn dotted_ends(name: &str) -> impl Iterator<Item = &str> {
    std::iter::once(name).chain(name.match_indices('.').map(|(i, _)| &name[i + 1..]))
}

/// The family of a test file for the count of its dotted path: the extension,
/// and one family for the languages of the JVM.
fn family(path: &str) -> &str {
    match path.rsplit_once('.').map_or("", |(_, e)| e) {
        "java" | "kt" | "kts" | "scala" | "groovy" => "jvm",
        other => other,
    }
}

/// The part of a Rust crate that a file belongs to, as its path tells.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    /// An integration test binary: `tests/<name>.rs` or `tests/<name>/`.
    Test(String),
    /// `src/lib.rs`.
    Lib,
    /// `src/main.rs`.
    Main,
    /// A binary of `src/bin/`.
    Bin(String),
    /// Another file of `src/`: a module of the library or of a binary.
    Module,
}

/// A Rust test file: the folder of its crate, its part and its module path.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Target {
    root: String,
    part: Part,
    module: Vec<String>,
    /// For a module of `src/`, the root file that declares it. `None` when the
    /// roots do not tell: both declare it, or no root file is there.
    declared: Option<Root>,
}

/// A root file of a crate: `src/lib.rs` or `src/main.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Root {
    Lib,
    Main,
}

/// Where a root file has the line `mod <name>;`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ModLine {
    Absent,
    /// Only with an indent, for example in a macro or in a block `mod`.
    Indented,
    /// With no indent.
    Top,
}

/// Where the root file declares the module with the line `mod <name>;`.
fn declares_module(text: &str, name: &str) -> ModLine {
    let mut out = ModLine::Absent;
    for line in text.lines().filter(|line| line.contains(name)) {
        let mut off = 0;
        while let Some((_, end)) = skip_item(&[line], 0, off, 1) {
            off = end;
        }
        let declares = strip_modifiers(&line[off..])
            .strip_prefix("mod ")
            .and_then(|r| r.trim_start().strip_prefix(name))
            .is_some_and(|r| r.trim_start().starts_with(';'));
        if !declares {
            continue;
        }
        if indent(line) == 0 {
            return ModLine::Top;
        }
        out = ModLine::Indented;
    }
    out
}

impl Target {
    /// 2 files with one key can write the same cases.
    fn key(&self) -> String {
        match &self.part {
            Part::Test(name) => format!("test {name}"),
            Part::Lib => "lib".to_string(),
            Part::Main => "main".to_string(),
            Part::Bin(name) => format!("bin {name} {}", self.module.join("::")),
            Part::Module => format!("module {}", self.module.join("::")),
        }
    }
}

/// The target of a Rust file. `None` for a layout that the path does not tell:
/// a file outside `src/` and `tests/`, a path with both, or a file in a folder
/// of `tests/` with no `main.rs` in the path list.
fn rust_target(path: &str, files: &HashSet<&str>) -> Option<Target> {
    let stem_path = path.strip_suffix(".rs")?;
    let segs: Vec<&str> = stem_path.split('/').collect();
    let dirs = &segs[..segs.len() - 1];
    let has = |name: &str| dirs.contains(&name);
    let anchor = match (has("src"), has("tests")) {
        (true, false) => "src",
        (false, true) => "tests",
        _ => return None,
    };
    let at = dirs.iter().rposition(|s| *s == anchor)?;
    let root = segs[..at].join("/");
    let rest = &segs[at + 1..];
    let module = |from: &[&str], drop: &[&str]| -> Vec<String> {
        let mut m: Vec<String> = from.iter().map(|s| s.to_string()).collect();
        if m.last().is_some_and(|l| drop.contains(&l.as_str())) {
            m.pop();
        }
        m
    };
    let (part, module) = if anchor == "tests" {
        match rest {
            [stem] => (Part::Test(stem.to_string()), Vec::new()),
            [dir, tail @ ..] => {
                let main = if root.is_empty() {
                    format!("tests/{dir}/main.rs")
                } else {
                    format!("{root}/tests/{dir}/main.rs")
                };
                if !files.contains(main.as_str()) {
                    return None;
                }
                (Part::Test(dir.to_string()), module(tail, &["main", "mod"]))
            }
            [] => return None,
        }
    } else {
        match rest {
            ["lib"] => (Part::Lib, Vec::new()),
            ["main"] => (Part::Main, Vec::new()),
            ["bin", name] => (Part::Bin(name.to_string()), Vec::new()),
            ["bin", name, tail @ ..] => {
                (Part::Bin(name.to_string()), module(tail, &["main", "mod"]))
            }
            _ => (Part::Module, module(rest, &["mod"])),
        }
    };
    Some(Target {
        root,
        part,
        module,
        declared: None,
    })
}

/// The number of files of one family whose dotted path ends with a name, and
/// the number whose whole dotted path is the name.
struct Dotted<'t> {
    family: &'t str,
    ends: usize,
    whole: usize,
}

/// The extension of a file that the class index reads, in lower case: `java`,
/// `kt` or `cs`. A path can write it in any letter case.
fn indexed_extension(path: &str) -> Option<&'static str> {
    let (_, written) = path.rsplit_once('.')?;
    ["java", "kt", "cs"]
        .into_iter()
        .find(|e| e.eq_ignore_ascii_case(written))
}

/// True for a file that the class index reads, and for a tag file that asks it.
fn is_indexed(path: &str) -> bool {
    indexed_extension(path).is_some()
}

/// The name of a Java or C# record, from the text of the line after the word
/// `record`: white space, the name, and then `(`, `<`, `{`, `:`, `;` or the end
/// of the line. A use of `record` as an identifier has no such text.
fn record_name(rest: &str) -> Option<&str> {
    let spaced = rest.trim_start();
    if spaced.len() == rest.len() {
        return None;
    }
    // C# can write a name as `@name`.
    let name = spaced.strip_prefix('@').unwrap_or(spaced);
    let (name, after) = name.split_at(ident_end(name));
    let after = after.trim_start();
    let ends = after.is_empty() || after.starts_with(['(', '<', '{', ':', ';']);
    (!name.is_empty() && ends).then_some(name)
}

/// A line of a JVM or .NET file without the text of its comments and strings.
/// It reads one line at a time, so no comment and no string can hide a later
/// line. A later line of a comment or of a string thus reads as code, which
/// counts more declarations, never less. A quote or `/*` with no end on the
/// line follows the same rule: a quote hides nothing, and `/*` hides the rest
/// of its line only.
fn code_of(line: &str, csharp: bool) -> String {
    let mut s = line.trim_start_matches('\u{feff}').trim_start();
    if s.starts_with('*') {
        // The inner line of a `/* ... */` comment.
        let Some((_, after)) = s.split_once("*/") else {
            return String::new();
        };
        s = after;
    } else if csharp && s.starts_with('#') {
        return String::new();
    }
    let mut out = String::with_capacity(s.len());
    while let Some(c) = s.chars().next() {
        let mut next = &s[c.len_utf8()..];
        match c {
            '/' if next.starts_with('/') => break,
            '/' if next.starts_with('*') => {
                let Some((_, after)) = next[1..].split_once("*/") else {
                    break;
                };
                next = after;
                out.push(' ');
            }
            '"' | '\'' => {
                // A C# verbatim string has no escape, and `""` is a quote.
                let verbatim = csharp && out.trim_end_matches('$').ends_with('@');
                let quotes = s.len() - s.trim_start_matches(c).len();
                if c == '"' && quotes >= 3 {
                    let body = &s[quotes..];
                    next = body
                        .split_once(&s[..quotes])
                        .map_or(body, |(_, after)| after);
                } else if let Some(end) = string_end(next, c, verbatim) {
                    next = &next[end..];
                }
                out.push('"');
            }
            '`' => match next.split_once('`') {
                // A Kotlin name in backticks: `package a.`in``.
                Some((name, after)) if ident_end(name) == name.len() => {
                    out.push_str(name);
                    next = after;
                }
                Some((_, after)) => {
                    next = after;
                    out.push('"');
                }
                None => out.push(' '),
            },
            _ => out.push(c),
        }
        s = next;
    }
    out
}

/// The byte after the quote that ends a string, from the byte after the quote
/// that starts it.
fn string_end(s: &str, quote: char, verbatim: bool) -> Option<usize> {
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '\\' && !verbatim {
            chars.next();
        } else if c == quote {
            if verbatim && chars.next_if(|(_, n)| *n == quote).is_some() {
                continue;
            }
            return Some(i + 1);
        }
    }
    None
}

/// What a JVM or .NET file declares, as the class index reads it.
#[derive(Default)]
struct Declared {
    /// The names of the `package` line of a JVM file, or of the `namespace`
    /// lines of a .NET file, in their order.
    namespaces: Vec<String>,
    /// The name of each `class` and `interface`, of each `object` of Kotlin, of
    /// each `enum` of Java and C#, of each `struct` of C# and of each bare
    /// `record` of Java and C#, with true when no namespace comes before it.
    classes: Vec<(String, bool)>,
}

impl Declared {
    fn read(path: &str, text: &str) -> Declared {
        // A UTF-16 file reads with a NUL beside each ASCII letter.
        let plain;
        let text = if text.contains('\0') {
            plain = text.replace('\0', "");
            plain.as_str()
        } else {
            text
        };
        let extension = indexed_extension(path);
        let csharp = extension == Some("cs");
        // `record` is a plain word of Kotlin.
        let records = matches!(extension, Some("java" | "cs"));
        let keyword = if csharp { "namespace" } else { "package" };
        // `object` of C# is the name of a type, not of a declaration. `enum` of
        // Kotlin is a modifier of `class`, and it has no `struct`.
        let kinds: &[&str] = match extension {
            Some("cs") => &["class", "interface", "struct", "enum"],
            Some("java") => &["class", "object", "interface", "enum"],
            _ => &["class", "object", "interface"],
        };
        let mut out = Declared::default();
        // The keyword that waits for its name: true for a namespace. A class
        // name can come on a later line.
        let mut wants: Option<bool> = None;
        for line in text.lines() {
            wants = wants.filter(|namespace| !namespace);
            if wants.is_none()
                && !line.contains(keyword)
                && !kinds.iter().any(|w| line.contains(w))
                && !(records && line.contains("record"))
            {
                continue;
            }
            let code = code_of(line, csharp);
            let mut s = code.as_str();
            let mut before = ' ';
            loop {
                let t = s.trim_start();
                if t.len() < s.len() {
                    before = ' ';
                }
                s = t;
                let Some(c) = s.chars().next() else {
                    break;
                };
                if let Some(namespace) = wants.take() {
                    // C# can write a name as `@name`.
                    let r = s.strip_prefix('@').unwrap_or(s);
                    let n = r
                        .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$' | '.')))
                        .unwrap_or(r.len());
                    if n > 0 {
                        let name = &r[..n];
                        if namespace {
                            // Only the name of the namespace can end its line.
                            // An extra namespace takes a file out of the default
                            // one, so prose with the word must not count.
                            let rest = r[n..].trim_start();
                            let ends = rest.is_empty() || rest.starts_with(['{', ';']);
                            if ends && !name.starts_with('.') && !name.ends_with('.') {
                                out.namespaces.push(name.to_string());
                            }
                        } else {
                            let name = name.split('.').next().unwrap_or(name);
                            out.classes
                                .push((name.to_string(), out.namespaces.is_empty()));
                        }
                        s = &r[n..];
                        before = ' ';
                        continue;
                    }
                }
                let n = ident_end(s);
                if n == 0 {
                    before = c;
                    s = &s[c.len_utf8()..];
                    continue;
                }
                let word = &s[..n];
                if word == keyword {
                    wants = Some(true);
                } else if kinds.contains(&word) && !matches!(before, '.' | ':') {
                    // `Valve.class` and `Valve::class` declare nothing.
                    wants = Some(false);
                } else if records && word == "record" && !matches!(before, '.' | ':') {
                    // It only adds a name. The next word is read as before, so
                    // `record class` keeps its class.
                    if let Some(name) = record_name(&s[n..]) {
                        out.classes
                            .push((name.to_string(), out.namespaces.is_empty()));
                    }
                }
                before = 'a';
                s = &s[n..];
            }
        }
        out
    }
}

/// True if the namespace lines of a file can give the namespace `package`: one
/// line is it, or lines in their order join to it, as nested blocks do.
fn gives_namespace(lines: &[String], package: &str) -> bool {
    // The places of `package` where the name of a later line can start.
    let mut starts = vec![0];
    for line in lines {
        if line == package {
            return true;
        }
        let mut more = Vec::new();
        for &from in &starts {
            let Some(rest) = package[from..].strip_prefix(line.as_str()) else {
                continue;
            };
            if rest.is_empty() {
                return true;
            }
            let to = from + line.len() + 1;
            if rest.starts_with('.') && !starts.contains(&to) {
                more.push(to);
            }
        }
        starts.extend(more);
    }
    false
}

/// A file of the class index that declares a class.
struct Source<'t> {
    path: &'t str,
    namespaces: Vec<String>,
}

/// The class index of step 5 (design 0.8.1, D82): the classes that the JVM and
/// .NET files of the code tree declare. It keeps no text and no name of a class:
/// the sources can declare millions of classes.
#[derive(Default)]
struct ClassIndex<'t> {
    hasher: RandomState,
    files: Vec<Source<'t>>,
    /// The hash of a class name, a file that declares it, and true when no
    /// namespace comes before the declaration, in the order of these 3. 2 names
    /// can share a hash: a file then counts for both, which gives a weak bind
    /// and no silent one.
    classes: Vec<(u64, u32, bool)>,
}

impl<'t> ClassIndex<'t> {
    fn new(paths: &[&'t str], read: &dyn Fn(&str) -> Option<String>) -> ClassIndex<'t> {
        let mut out = ClassIndex::default();
        for &path in paths {
            let Some(text) = read(path) else {
                continue;
            };
            let declared = Declared::read(path, &text);
            if declared.classes.is_empty() {
                continue;
            }
            let at = out.files.len() as u32;
            for (name, global) in declared.classes {
                out.classes.push((out.hasher.hash_one(&*name), at, global));
            }
            out.files.push(Source {
                path,
                namespaces: declared.namespaces,
            });
        }
        out.classes.sort_unstable();
        out.classes.dedup();
        out
    }

    /// The files that declare the class `class` in the namespace `package`,
    /// which is empty for the default one.
    fn declaring<'s>(
        &'s self,
        package: &'s str,
        class: &str,
    ) -> impl Iterator<Item = &'t str> + 's {
        let name = self.hasher.hash_one(class);
        let from = self.classes.partition_point(|c| c.0 < name);
        self.classes[from..]
            .iter()
            .take_while(move |c| c.0 == name)
            .filter(move |&&(_, at, global)| {
                let file = &self.files[at as usize];
                if package.is_empty() {
                    global || file.namespaces.is_empty()
                } else {
                    gives_namespace(&file.namespaces, package)
                }
            })
            .map(|c| self.files[c.1 as usize].path)
    }

    /// True if a file other than `tag` declares the class `class` in the
    /// namespace `package`, which is empty for the default one. The count is
    /// not 2 or more, so that a tag file that the reader cannot read hides no
    /// twin.
    fn elsewhere(&self, tag: &str, package: &str, class: &str) -> bool {
        let name = self.hasher.hash_one(class);
        let from = self.classes.partition_point(|c| c.0 < name);
        self.classes[from..]
            .iter()
            .take_while(|c| c.0 == name)
            .any(|&(_, at, global)| {
                let file = &self.files[at as usize];
                file.path != tag
                    && if package.is_empty() {
                        global || file.namespaces.is_empty()
                    } else {
                        gives_namespace(&file.namespaces, package)
                    }
            })
    }
}

/// What the files of the code tree name, with the test files that git does not
/// track: their paths, the ends of their paths and of their dotted paths, the
/// folders of Go and the targets of Rust. Each count is the number of the files,
/// for the rule that an identity must be unique.
struct Names<'t> {
    whole: HashSet<&'t str>,
    ends: HashMap<&'t str, usize>,
    /// An end of a dotted path, to its counts for each family.
    dotted: HashMap<String, Vec<Dotted<'t>>>,
    /// (family) to the number of files.
    families: HashMap<&'t str, usize>,
    go_folders: Vec<&'t str>,
    /// The number of `go.mod` files: each one is the root of a Go module.
    modules: usize,
    /// A folder, to its `_test.go` files.
    go_tests: HashMap<&'t str, Vec<&'t str>>,
    /// The key of a Rust target to the folders of the crates that have it.
    rust: HashMap<String, HashSet<String>>,
    /// The files that the class index reads, in the order of the path list.
    sources: Vec<&'t str>,
    /// Each file, in the order of the path list.
    files: Vec<&'t str>,
    /// Built for the first locator that needs the files that it names.
    naming: OnceCell<Naming<'t>>,
}

/// What the cases of the reports name (`Binder::named_places`).
#[derive(Default)]
pub struct Named<'a> {
    files: HashSet<&'a str>,
    /// The `classname` of a case with no `file`: it can be the stem or the base
    /// name of a test file, or the name of the folder of a Go package.
    words: HashSet<&'a str>,
}

impl Named<'_> {
    /// True if a case names the file `path`: by its path or its locator, or by a
    /// `classname` that is the stem or the base name of the file or the name of
    /// its folder.
    pub fn names(&self, path: &str) -> bool {
        let name = base_name(path);
        let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
        self.files.contains(path)
            || [stem, name, base_name(folder_of(path))]
                .iter()
                .any(|w| self.words.contains(w))
    }
}

/// The files of the code tree by the names that a locator can give them.
#[derive(Default)]
struct Naming<'t> {
    /// An end of a path at a `/`, to its files.
    ends: HashMap<&'t str, Vec<&'t str>>,
    /// An end of a dotted path at a `.`, and the whole dotted path, to the files.
    dotted_ends: HashMap<String, Vec<&'t str>>,
    dotted_whole: HashMap<String, Vec<&'t str>>,
    /// A stem as a binary id writes it (`binary_stem`), to its files.
    stems: HashMap<&'t str, Vec<&'t str>>,
    /// The Rust files of a binary of `tests/` or of `src/bin/`, by its name, and
    /// the files that another binary can have: `src/main.rs` and the modules.
    test_targets: HashMap<String, Vec<&'t str>>,
    bin_targets: HashMap<String, Vec<&'t str>>,
    bin_roots: Vec<&'t str>,
}

impl<'t> Names<'t> {
    fn naming(&self) -> &Naming<'t> {
        self.naming.get_or_init(|| {
            let mut out = Naming::default();
            for &f in &self.files {
                for end in path_ends(f) {
                    out.ends.entry(end).or_default().push(f);
                }
                let whole = dotted(f);
                for end in dotted_ends(&whole) {
                    out.dotted_ends.entry(end.to_string()).or_default().push(f);
                }
                out.dotted_whole.entry(whole).or_default().push(f);
                out.stems.entry(binary_stem(f)).or_default().push(f);
                match rust_target(f, &self.whole).map(|t| t.part) {
                    Some(Part::Test(name)) => out.test_targets.entry(name).or_default().push(f),
                    Some(Part::Bin(name)) => out.bin_targets.entry(name).or_default().push(f),
                    Some(Part::Main | Part::Module) => out.bin_roots.push(f),
                    Some(Part::Lib) | None => {}
                }
            }
            out
        })
    }

    /// The files that a path of a report names, by the path rule (`same_file`).
    fn files_of_path(&self, path: &str) -> Vec<&'t str> {
        let naming = self.naming();
        let shorter = path_ends(path)
            .skip(1)
            .filter_map(|end| self.whole.get(end).copied());
        naming
            .ends
            .get(path)
            .into_iter()
            .flatten()
            .copied()
            .chain(shorter)
            .collect()
    }

    /// The files whose dotted path ends with `name`, or whose whole dotted path
    /// ends it: the files that a dotted name relates to.
    fn files_of_dotted<'s>(&'s self, name: &'s str) -> impl Iterator<Item = &'t str> + 's {
        let naming = self.naming();
        let whole = dotted_ends(name)
            .skip(1)
            .filter_map(|end| naming.dotted_whole.get(end))
            .flatten();
        naming
            .dotted_ends
            .get(name)
            .into_iter()
            .flatten()
            .chain(whole)
            .copied()
    }
}

/// The stem of a file as the binary id of nextest writes it: the name of the
/// folder when the stem is `main`.
fn binary_stem(path: &str) -> &str {
    let (folder, file) = path.rsplit_once('/').unwrap_or(("", path));
    match file.rsplit_once('.').map_or(file, |(stem, _)| stem) {
        "main" => base_name(folder),
        stem => stem,
    }
}

/// The part of a path after its last `/`.
fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// True if a `classname` ends with the extension of a script. A spec file in
/// the root of the runner has no `/`: the extension shows that it is a path.
fn is_script(classname: &str) -> bool {
    classname.rsplit_once('.').is_some_and(|(_, e)| {
        matches!(
            e,
            "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "mts" | "cts" | "vue" | "svelte"
        )
    })
}

impl<'t> Names<'t> {
    fn new(paths: &'t [String]) -> Names<'t> {
        let mut n = Names {
            whole: paths.iter().map(String::as_str).collect(),
            ends: HashMap::new(),
            dotted: HashMap::new(),
            families: HashMap::new(),
            go_folders: Vec::new(),
            modules: 0,
            go_tests: HashMap::new(),
            rust: HashMap::new(),
            sources: Vec::new(),
            files: Vec::new(),
            naming: OnceCell::new(),
        };
        let mut go = HashSet::new();
        n.files = paths.iter().map(String::as_str).collect();
        for f in n.files.clone() {
            if is_indexed(f) {
                n.sources.push(f);
            }
            for end in path_ends(f) {
                *n.ends.entry(end).or_default() += 1;
            }
            let fam = family(f);
            *n.families.entry(fam).or_default() += 1;
            let d = dotted(f);
            for end in dotted_ends(&d) {
                let counts = n.dotted.entry(end.to_string()).or_default();
                let at = counts.iter().position(|c| c.family == fam);
                let at = at.unwrap_or_else(|| {
                    counts.push(Dotted {
                        family: fam,
                        ends: 0,
                        whole: 0,
                    });
                    counts.len() - 1
                });
                counts[at].ends += 1;
                counts[at].whole += usize::from(end.len() == d.len());
            }
            let folder = folder_of(f);
            if fam == "go" && go.insert(folder) {
                n.go_folders.push(folder);
            }
            n.modules += usize::from(base_name(f) == "go.mod");
            if f.ends_with("_test.go") {
                n.go_tests.entry(folder).or_default().push(f);
            }
            if let Some(t) = rust_target(f, &n.whole) {
                n.rust.entry(t.key()).or_default().insert(t.root);
            }
        }
        n
    }

    /// The number of files that the path of a case names.
    fn files_named(&self, case_file: &str) -> usize {
        let shorter = path_ends(case_file)
            .skip(1)
            .filter(|e| self.whole.contains(e))
            .count();
        self.ends.get(case_file).copied().unwrap_or(0) + shorter
    }

    /// The counts of a dotted name for the family of `path`.
    fn counts(&self, path: &str, name: &str) -> Option<&Dotted<'t>> {
        let fam = family(path);
        self.dotted.get(name)?.iter().find(|c| c.family == fam)
    }

    /// The number of files of a family whose dotted path ends with `name`.
    fn dotted_ending(&self, path: &str, name: &str) -> usize {
        self.counts(path, name).map_or(0, |c| c.ends)
    }

    /// The number of files of a family whose dotted path relates to `name`. An
    /// empty name relates to each file of the family.
    fn dotted_named(&self, path: &str, name: &str) -> usize {
        if name.is_empty() {
            return self.families.get(family(path)).copied().unwrap_or(0);
        }
        let shorter: usize = dotted_ends(name)
            .skip(1)
            .map(|e| self.counts(path, e).map_or(0, |c| c.whole))
            .sum();
        self.dotted_ending(path, name) + shorter
    }
}

/// What the `classname` of a case says of the file or the suite of the case
/// (design 0.8.1, part B, section 1). A `file` is the locator of a case that has
/// one, and `Identity::file_field` reads it first.
#[derive(Debug, PartialEq, Eq)]
enum Locator<'c> {
    /// A path of a file, with forward slashes.
    Path(String),
    /// The last part of a binary id of nextest (`package::stem`).
    Binary(&'c str),
    /// A folder path: a Go import path, or a folder of gotestsum `relative`.
    Folder(String),
    /// A dotted name of 2 or more segments, with `.` for `$`, `+` and `\`.
    Dotted(String),
    /// A word, or `.`: a name below a root that the report does not give.
    Word,
    /// A `classname` with a space, or equal to the name: no locator.
    Title,
}

/// True for a `classname` that is a title by its shape: equal to the name of
/// the case, or with a space.
fn is_title(classname: &str, name: &str) -> bool {
    classname == name || classname.contains(char::is_whitespace)
}

fn locator<'c>(classname: &'c str, name: &str) -> Locator<'c> {
    if is_title(classname, name) {
        return Locator::Title;
    }
    if let Some((_, rest)) = classname.rsplit_once("::") {
        return Locator::Binary(base_name(rest));
    }
    let slashed = report_path(classname);
    if is_script(&slashed) || classname.contains('/') && base_name(&slashed).contains('.') {
        return Locator::Path(slashed);
    }
    if classname.contains('/') {
        return Locator::Folder(slashed);
    }
    let dotted = classname.replace(['$', '+', '\\'], ".");
    if dotted == "." || !dotted.contains('.') {
        return Locator::Word;
    }
    Locator::Dotted(dotted)
}

/// The most bytes and separators of a name that has all its keys.
const LONG_BYTES: usize = 256;
const LONG_SEPS: usize = 32;

/// True for a case name that is too long to read by its segments: more than 256
/// bytes, or more than 32 separators (`SEPS`, `(` and `[`).
fn is_long(name: &str) -> bool {
    name.len() > LONG_BYTES
        || SEPS.iter().map(|s| name.matches(s).count()).sum::<usize>()
            + name.matches(['(', '[']).count()
            > LONG_SEPS
}

/// True if a row tail of a runner can start at byte `i` of a name: `[`, a `(`
/// that does not follow a space, ` [` or ` with data set`.
fn tail_at(name: &str, i: usize) -> bool {
    let rest = &name[i..];
    rest.starts_with('[')
        || (rest.starts_with('(') && !name[..i].ends_with(char::is_whitespace))
        || rest.starts_with(" [")
        || rest.starts_with(" with data set")
}

/// A name without a leading `[<project>] ` of Playwright.
fn without_project(name: &str) -> &str {
    if name.starts_with('[') {
        name.split_once("] ").map_or(name, |(_, rest)| rest)
    } else {
        name
    }
}

/// The head of a name: the part before the first place where a row tail starts.
fn head_of(name: &str) -> &str {
    name.char_indices()
        .skip(1)
        .find(|(i, _)| tail_at(name, *i))
        .map_or(name, |(i, _)| name[..i].trim_end())
}

/// The part of a text after its last space.
fn last_word(text: &str) -> &str {
    text.rsplit(' ').next().unwrap_or(text)
}

/// The part of a name after its last separator of segments.
fn last_segment(name: &str) -> &str {
    SEPS.iter()
        .filter_map(|s| name.rfind(s).map(|i| i + s.len()))
        .max()
        .map_or(name, |i| &name[i..])
}

/// The whole segments of a text, between the separators `SEPS`.
fn segments(text: &str) -> Vec<&str> {
    let mut cuts: Vec<(usize, usize)> = SEPS
        .iter()
        .flat_map(|s| text.match_indices(s).map(|(i, _)| (i, i + s.len())))
        .collect();
    cuts.sort_unstable();
    let mut out = Vec::new();
    let mut from = 0;
    for (a, b) in cuts {
        if a >= from {
            out.push(&text[from..a]);
            from = b;
        }
    }
    out.push(&text[from..]);
    out
}

/// The keys of a case name for the index, each a part of the name:
///
/// - the whole name, and the name without a `[<project>] ` prefix;
/// - the prefixes before the first 32 places where a row tail, a `::` or a `/`
///   starts (in the first 256 bytes);
/// - for a head that is not too long, each whole segment of the head;
/// - the last word of the name. A title ends a name after a space only when
///   both have one last word. When parameters in `(` or `[` follow the head, the
///   last word of the head too, for a Kotlin name in backticks.
///
/// A name has at most 67 keys, and one more with a project prefix.
fn case_keys(name: &str) -> Vec<&str> {
    let (mut keys, segments) = key_parts(name);
    keys.extend(segments);
    keys.sort_unstable();
    keys
}

/// The keys of `case_keys` in 2 parts, with no key in both: the keys of the head
/// map (the whole name, also without a project prefix, and the prefixes), and
/// the keys of the segment map (the segments of the head and the last words).
fn key_parts(name: &str) -> (Vec<&str>, Vec<&str>) {
    let base = without_project(name);
    let mut keys = vec![name, base];
    let mut prefixes = 0;
    let mut head = base.len();
    let mut last = "";
    for (i, _) in base.char_indices().skip(1) {
        let tail = tail_at(base, i);
        if tail && head == base.len() {
            head = i;
        }
        let rest = &base[i..];
        if i <= LONG_BYTES
            && prefixes < LONG_SEPS
            && (tail || rest.starts_with('/') || rest.starts_with("::"))
        {
            let prefix = base[..i].trim_end();
            if prefix != last {
                keys.push(prefix);
                prefixes += 1;
                last = prefix;
            }
        }
        if (i > LONG_BYTES || prefixes >= LONG_SEPS) && head < base.len() {
            break;
        }
    }
    let parameters = base[head..].trim_start().starts_with(['(', '[']);
    let head = base[..head].trim_end();
    let mut parts = Vec::new();
    if !is_long(head) {
        parts.extend(segments(head));
    }
    parts.push(last_word(base));
    if parameters {
        parts.push(last_word(head));
    }
    for list in [&mut keys, &mut parts] {
        list.retain(|k| !k.is_empty());
        list.sort_unstable();
        list.dedup();
    }
    parts.retain(|k| keys.binary_search(k).is_err());
    (keys, parts)
}

/// The keys of a name that is too long to read. They serve the reason
/// `long-name` only: the first and the last segments of its head, and its last
/// words.
fn long_keys(name: &str) -> Vec<&str> {
    let base = without_project(name);
    let head = head_of(base);
    let all = segments(head);
    let ends = LONG_SEPS + 1;
    let mut keys: Vec<&str> = all
        .iter()
        .take(ends)
        .chain(all.iter().rev().take(ends))
        .copied()
        .collect();
    keys.extend([last_word(base), last_word(head)]);
    keys.retain(|k| !k.is_empty());
    keys.sort_unstable();
    keys.dedup();
    keys
}

/// The cases of one key. Most keys have one case, so an entry of the index is
/// small: a list of more cases is in a table of its own.
#[derive(Clone, Copy)]
enum Posting {
    One(u32),
    Many(u32),
}

/// The index of the keys of the case names. A key is held as its hash: a report
/// can have millions of keys. Two keys can share a hash, so a lookup only finds
/// the cases to read, and each reader checks the name of the case.
#[derive(Default)]
struct Index {
    hasher: RandomState,
    keys: HashMap<u64, Posting>,
    lists: Vec<Vec<u32>>,
}

impl Index {
    fn add<K: Hash + ?Sized>(&mut self, key: &K, case: u32) {
        match self.keys.entry(self.hasher.hash_one(key)) {
            Entry::Vacant(slot) => {
                slot.insert(Posting::One(case));
            }
            Entry::Occupied(mut slot) => match *slot.get() {
                Posting::One(first) => {
                    slot.insert(Posting::Many(self.lists.len() as u32));
                    self.lists.push(vec![first, case]);
                }
                Posting::Many(list) => self.lists[list as usize].push(case),
            },
        }
    }

    fn get<K: Hash + ?Sized>(&self, key: &K) -> &[u32] {
        match self.keys.get(&self.hasher.hash_one(key)) {
            None => &[],
            Some(Posting::One(case)) => std::slice::from_ref(case),
            Some(Posting::Many(list)) => &self.lists[*list as usize],
        }
    }

    /// The pairs of a key and a case.
    #[cfg(test)]
    fn entries(&self) -> usize {
        let ones = self.keys.values().filter(|p| matches!(p, Posting::One(_)));
        ones.count() + self.lists.iter().map(Vec::len).sum::<usize>()
    }
}

/// Adds a case to the class of its shape, under the keys of its name. With a
/// `base`, each key has that base name.
fn add_to_classes<'a>(classes: &mut Vec<Class<'a>>, i: u32, c: &'a Case, base: Option<&'a str>) {
    let name = c.name.as_str();
    let shape = shape_of(c);
    let at = classes.iter().position(|class| class.shape == shape);
    let at = at.unwrap_or_else(|| {
        classes.push(Class {
            shape,
            first: i,
            heads: Index::default(),
            segments: Index::default(),
            bases: HashSet::new(),
        });
        classes.len() - 1
    });
    let class = &mut classes[at];
    class.bases.extend(base);
    let (mut heads, segments) = key_parts(name);
    // The head of the name is a key also beyond the first prefixes.
    let head = head_of(without_project(name));
    if !heads.contains(&head) && !segments.contains(&head) {
        heads.push(head);
    }
    for (keys, is_head) in [(heads, true), (segments, false)] {
        for key in keys {
            class.add(key, base, is_head, i);
        }
    }
}

/// The cases that did not pass, by what makes one count beside a weak pass
/// (`counts_beside`).
#[derive(Default)]
struct Unpassed<'a> {
    /// By their shape and the keys of their names, with no base name.
    classes: Vec<Class<'a>>,
    /// The base name of a `file`, to the cases with such a `file`.
    of_file: HashMap<&'a str, Vec<u32>>,
    /// A file of the code tree, to the cases with no `file` whose `classname`
    /// rule 1 reads as a name of it.
    named: HashMap<&'a str, Vec<u32>>,
    /// The `classname` of a case, alone and followed by a space and the name,
    /// to the case.
    titled: Index,
    /// The letters and digits of the name of a case, to the case.
    squeezed: Index,
}

/// The facts of a case that its row reads (`row_of`), and whether the locator
/// of its `classname` is a path: 2 cases of one shape have one row for each form
/// of a tag.
fn shape_of(case: &Case) -> u16 {
    let file = u16::from(case.file.is_some()) << 1;
    let Some(cn) = case.classname.as_deref() else {
        return file;
    };
    let binary = cn.contains("::");
    let facts = [
        true,
        false,
        cn == case.name,
        binary,
        !binary && cn.contains(['/', '\\']),
        !binary && is_script(cn),
        ext_path(cn),
        cn.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'),
        matches!(locator(cn, &case.name), Locator::Path(_)),
        matches!(locator(cn, &case.name), Locator::Title),
    ];
    facts
        .iter()
        .enumerate()
        .fold(file, |out, (bit, on)| out | u16::from(*on) << bit)
}

/// True if a `classname` is a path of a file for `row_of`: the extension of a
/// script, or a `/` or `\` and a `.` in the last segment.
fn ext_path(classname: &str) -> bool {
    if classname.contains("::") {
        return false;
    }
    is_script(classname) || classname.contains(['/', '\\']) && last_of_path(classname).contains('.')
}

/// The base name of a path of a report, with `/` or `\`.
fn last_of_path(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The base name of the `file` of a case: a case with a `file` of another base
/// name is another test.
fn file_base(case: &Case) -> Option<&str> {
    case.file.as_deref().map(last_of_path)
}

/// The cases of one shape (`shape_of`), by the keys of their names. A case is in
/// one class, so the 2 maps hold no more entries than one map of all keys. In a
/// class of cases with a `file`, each key has the base name of the file.
struct Class<'a> {
    shape: u16,
    /// One case of the class: its row is the row of each case of the class.
    first: u32,
    heads: Index,
    segments: Index,
    /// The base names of the files of the class. Empty for a class with none.
    bases: HashSet<&'a str>,
}

impl Class<'_> {
    fn add(&mut self, key: &str, base: Option<&str>, head: bool, case: u32) {
        let map = if head {
            &mut self.heads
        } else {
            &mut self.segments
        };
        match base {
            Some(base) => map.add(&(base, key), case),
            None => map.add(key, case),
        }
    }

    /// The cases that have `key` as a head.
    fn head(&self, key: &str, base: Option<&str>) -> &[u32] {
        match base {
            Some(base) => self.heads.get(&(base, key)),
            None => self.heads.get(key),
        }
    }

    /// The cases that have `key` as a head or as a segment.
    fn wide<'s>(&'s self, key: &str, base: Option<&str>) -> impl Iterator<Item = u32> + 's {
        let segments = match base {
            Some(base) => self.segments.get(&(base, key)),
            None => self.segments.get(key),
        };
        self.head(key, base).iter().chain(segments).copied()
    }

    /// True if the judgment of each case of the class does not depend on the
    /// tag file, for a tag whose row `row` has no full name: no case has a
    /// locator, and the row reads no field of the tag file.
    fn summed(&self, row: Row, first: &Case) -> bool {
        self.bases.is_empty()
            && matches!(row, Row::Lines | Row::Unlisted | Row::JestDefaults)
            && first
                .classname
                .as_deref()
                .is_none_or(|cn| matches!(locator(cn, &first.name), Locator::Title))
    }
}

/// What the judgment of a case with no locator depends on, for a class whose
/// row has no full name: the name of the test, the form, the flags of a call and
/// of a name in backticks, the receiver with its suite functions, and the class.
/// It does not depend on the tag file.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Signature {
    name: String,
    form: Form,
    call: bool,
    bt: bool,
    recv: Option<String>,
    funcs: Vec<String>,
    class: usize,
}

/// The cases of one class that each tag of one signature reads, judged once.
/// Each of them is a weak link, and its cause comes from the identity of the
/// tag (`Identity::cause_of_summary`).
struct Summary<'a> {
    /// The judged cases, in the order of the reports.
    covered: Vec<u32>,
    /// The totals of the judged cases.
    worst: Worst<'a>,
    /// The cases that the signature reads and does not judge: a case with a
    /// project prefix, and a case that does not name the test by the signature
    /// alone. Each tag judges them.
    rest: Vec<u32>,
    /// The failed cases and their twins, for a tag whose proof failed. It is
    /// built once for all the tags of the signature, and only when one of them
    /// fails: the tags must not read each case of the summary again.
    twins: OnceCell<SummaryTwins<'a>>,
    /// The judged cases that passed, built once for all the tags (SD944).
    passed: OnceCell<std::sync::Arc<[u32]>>,
}

impl Summary<'_> {
    /// The indices of the judged cases that passed. Each tag shares the list.
    fn passed(&self, cases: &[Case]) -> std::sync::Arc<[u32]> {
        self.passed
            .get_or_init(|| {
                let list: Vec<u32> = self
                    .covered
                    .iter()
                    .copied()
                    .filter(|&i| cases[i as usize].outcome == Outcome::Pass)
                    .collect();
                list.into()
            })
            .clone()
    }
}

/// The failed cases of a summary, and the cases that did not fail, by name and
/// report.
struct SummaryTwins<'a> {
    /// True if a case of the summary failed.
    any_failed: bool,
    /// The failed cases that have no twin in the summary itself.
    lone: Vec<u32>,
    /// The cases that did not fail, for the name and the report of a case.
    by_key: HashMap<(&'a str, &'a str), Vec<u32>>,
}

/// The name and the report of a case: the key of its twins.
fn key_of(c: &Case) -> (&str, &str) {
    (c.name.as_str(), c.report.as_str())
}

/// True if the report does not tell the 2 cases apart: a `classname` or a
/// `file` that differs, where both are known, tells them apart.
fn same_place(a: &Case, b: &Case) -> bool {
    let same = |a: &Option<String>, b: &Option<String>| a.is_none() || b.is_none() || a == b;
    same(&a.classname, &b.classname) && same(&a.file, &b.file)
}

/// The form of a definition (design 0.8.1, D82 item 2). With the shape of a
/// case, it gives the row of the identity rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Form {
    Def,
    Fn,
    Func,
    Call,
    /// The form method, and a Kotlin name in backticks.
    Method,
}

fn form_of(test: &TestName, text: &str) -> Form {
    if test.bt {
        return Form::Method;
    }
    if test.call {
        return Form::Call;
    }
    let body = strip_modifiers(text);
    match &body[..ident_end(body)] {
        "def" => Form::Def,
        "fn" => Form::Fn,
        "func" => Form::Func,
        _ => Form::Method,
    }
}

/// A row of the identity rule (docs/test-report.md): the form of the
/// definition and the shape of the case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Row {
    /// A case with no `classname`: the line format.
    Lines,
    /// A pair that no row lists: it has no full field.
    Unlisted,
    PytestXunit2,
    PytestXunit1,
    Nextest,
    Go,
    /// JUnit and xUnit.
    Jvm,
    Phpunit,
    /// jest-junit with `addFileAttribute`, and RSpec.
    FileTitles,
    /// Vitest and Playwright.
    PathTitles,
    JestDefaults,
}

impl Row {
    /// Each row, in the order of its number.
    const ALL: [Row; 11] = [
        Row::Lines,
        Row::Unlisted,
        Row::PytestXunit2,
        Row::PytestXunit1,
        Row::Nextest,
        Row::Go,
        Row::Jvm,
        Row::Phpunit,
        Row::FileTitles,
        Row::PathTitles,
        Row::JestDefaults,
    ];
}

fn row_of(form: Form, case: &Case) -> Row {
    let Some(cn) = case.classname.as_deref() else {
        return Row::Lines;
    };
    if case.file.is_some() {
        return match form {
            Form::Def => Row::PytestXunit1,
            Form::Method => Row::Phpunit,
            Form::Call => Row::FileTitles,
            Form::Fn | Form::Func => Row::Unlisted,
        };
    }
    // jest-junit writes its title as the `classname`, also with a `/` in it.
    if form == Form::Call && cn == case.name {
        return Row::JestDefaults;
    }
    let binary = cn.contains("::");
    let path = !binary && cn.contains(['/', '\\']);
    let script = !binary && is_script(cn);
    let extension = script || path && cn.rsplit(['/', '\\']).next().unwrap_or(cn).contains('.');
    // The name of a Cargo package has no dot and no space.
    let package = cn
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    match form {
        Form::Fn if binary || package => Row::Nextest,
        Form::Func if !binary => Row::Go,
        Form::Def if !binary && !path => Row::PytestXunit2,
        Form::Method if !binary && !path => Row::Jvm,
        Form::Call if extension => Row::PathTitles,
        Form::Call if !binary && !path => Row::JestDefaults,
        _ => Row::Unlisted,
    }
}

/// True if `path` is a test file in the language of the runner of a row whose
/// field can differ: only such a file has the identity that the row reads. Each
/// other row has no such field.
fn of_the_runner(row: Row, path: &str) -> bool {
    match row {
        Row::PytestXunit2 | Row::PytestXunit1 => path.ends_with(".py"),
        Row::Nextest => path.ends_with(".rs"),
        Row::Go => path.ends_with(".go"),
        Row::Jvm => is_indexed(path),
        _ => true,
    }
}

/// One field of a case against the identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Same,
    /// The report and the identity both hold the field in full, and they
    /// differ: the case is another test.
    Differs,
    /// One of them does not hold the field in full.
    Unread,
}

impl Field {
    fn of(same: bool) -> Field {
        if same { Field::Same } else { Field::Differs }
    }

    fn and(self, other: Field) -> Field {
        match (self, other) {
            (Field::Differs, _) | (_, Field::Differs) => Field::Differs,
            (Field::Unread, _) | (_, Field::Unread) => Field::Unread,
            _ => Field::Same,
        }
    }
}

/// The `package` or `namespace` of the test of a JVM or .NET file.
#[derive(Debug, PartialEq, Eq)]
enum Package {
    Line(String),
    Absent,
    /// A `namespace` block that the indent does not show.
    Unread,
}

/// The line `package x.y`, or a file-scoped `namespace x.y;`.
fn package_line(lines: &[&str]) -> Option<String> {
    lines.iter().find_map(|l| {
        let t = l.trim();
        let rest = t.strip_prefix("package ").or_else(|| {
            t.strip_prefix("namespace ")
                .filter(|r| r.trim_end().ends_with(';'))
        })?;
        let name = rest.split([';', ' ', '{']).next().unwrap_or("");
        (!name.is_empty()).then(|| name.replace('\\', "."))
    })
}

fn package_of(lines: &[&str], chain: Option<&[Title]>) -> Package {
    let blocks: Vec<&str> = chain
        .unwrap_or_default()
        .iter()
        .filter(|t| t.kind == GroupKind::Namespace)
        .map(|t| t.text.as_str())
        .collect();
    if !blocks.is_empty() {
        return Package::Line(blocks.join("."));
    }
    if let Some(p) = package_line(lines) {
        return Package::Line(p);
    }
    if lines.iter().any(|l| l.trim().starts_with("namespace ")) {
        return Package::Unread;
    }
    Package::Absent
}

/// The `DisplayName` of the items of a definition: `None` when it has none, and
/// `Some(None)` when its value is no literal.
fn display_name(lines: &[&str], first: usize, line: usize) -> Option<Option<String>> {
    let mut from = first;
    while from > 0 {
        let above = lines[from - 1].trim();
        if above.starts_with('@') || above.starts_with('[') || is_comment(above) {
            from -= 1;
        } else {
            break;
        }
    }
    lines.get(from..=line)?.iter().find_map(|l| {
        let (_, rest) = l.split_once("DisplayName")?;
        let value = rest
            .trim_start()
            .trim_start_matches(['(', '='])
            .trim_start();
        Some(literal(value).map(str::to_string))
    })
}

/// A Go module: the folder of its `go.mod` and its module path.
#[derive(Clone, Debug, PartialEq, Eq)]
struct GoModule {
    dir: String,
    path: String,
}

impl GoModule {
    /// The folder of a package below the module, empty for its root.
    fn relative<'f>(&self, folder: &'f str) -> &'f str {
        if self.dir.is_empty() {
            folder
        } else {
            folder
                .strip_prefix(&self.dir)
                .map_or(folder, |r| r.trim_start_matches('/'))
        }
    }

    fn import(&self, folder: &str) -> String {
        match self.relative(folder) {
            "" => self.path.clone(),
            rel => format!("{}/{rel}", self.path),
        }
    }
}

/// True if a word reads as the folder of a package of a module: the folder
/// below the module root (gotestsum `relative`, with `.` for the root), or the
/// last segment of the import path (gotestsum `short`), for the root too.
fn go_word_names(word: &str, folder: &str, module: &GoModule) -> bool {
    let rel = module.relative(folder);
    let import = module.import(folder);
    word == import
        || (!rel.is_empty() && word == rel)
        || (rel.is_empty() && word == ".")
        || import.rsplit('/').next() == Some(word)
}

/// The `classname` of a Go case against the folder of the tag. With a `go.mod`,
/// it is the import path, the folder below the module (gotestsum `relative`)
/// or, for a word, a reading of `go_word_names`. With none, the folder must end
/// it, and a word that is the last segment of the folder is not read in full.
fn go_field(classname: &str, folder: &str, module: Option<&GoModule>) -> Field {
    let short = |of: &str| {
        !classname.contains('/') && of.contains('/') && of.rsplit('/').next() == Some(classname)
    };
    let ends = |long: &str, end: &str| long.strip_suffix(end).is_some_and(|r| r.ends_with('/'));
    match module {
        Some(m) if !classname.contains('/') => Field::of(go_word_names(classname, folder, m)),
        Some(m) => Field::of(classname == m.import(folder) || classname == m.relative(folder)),
        None if folder.is_empty() => Field::Unread,
        None if classname == folder || ends(classname, folder) => Field::Same,
        None if short(folder) || ends(folder, classname) => Field::Unread,
        None => Field::Differs,
    }
}

/// A nextest binary id: the package, and the part of the crate.
fn binary_id(classname: &str) -> (&str, Option<Part>) {
    let Some((package, rest)) = classname.split_once("::") else {
        return (classname, Some(Part::Lib));
    };
    let part = if let Some(name) = rest.strip_prefix("bin/") {
        Some(Part::Bin(name.to_string()))
    } else {
        let name = rest.strip_prefix("test/").unwrap_or(rest);
        // Another kind (`bench/`, `example/`) is no test binary of a test file.
        (!name.contains('/')).then(|| Part::Test(name.to_string()))
    };
    (package, part)
}

/// The kind of a binary id against the target of a Rust file. `package` is the
/// name in the `Cargo.toml` of the file.
fn part_field(target: &Target, id: Option<&Part>, package: Option<&str>) -> Field {
    match (&target.part, id) {
        (Part::Test(a), Some(Part::Test(b))) => Field::of(a == b),
        (Part::Lib, Some(Part::Lib)) => Field::Same,
        (Part::Bin(a), Some(Part::Bin(b))) => Field::of(a == b),
        // The name of the binary of `src/main.rs` is the package, unless
        // `Cargo.toml` gives it another name.
        (Part::Main, Some(Part::Bin(b))) => {
            if package == Some(b.as_str()) {
                Field::Same
            } else {
                Field::Unread
            }
        }
        // A module belongs to the target of the root file that declares it.
        (Part::Module, Some(Part::Lib)) => match target.declared {
            Some(Root::Lib) => Field::Same,
            Some(Root::Main) => Field::Differs,
            None => Field::Unread,
        },
        (Part::Module, Some(Part::Bin(b))) => match target.declared {
            Some(Root::Main) if package == Some(b.as_str()) => Field::Same,
            Some(Root::Lib) => Field::Differs,
            _ => Field::Unread,
        },
        _ => Field::Differs,
    }
}

/// The identity that the scanner builds from the definition under a tag.
struct Identity<'p> {
    path: &'p str,
    test: TestName,
    form: Form,
    /// The groups around the definition. `None`: the scanner cannot read them.
    chain: Option<Rc<[Title]>>,
    /// False for a title of a call that is not the whole literal.
    plain: bool,
    /// The functions that run the Go suite of the method.
    funcs: Vec<String>,
    package: Package,
    display: Option<Option<String>>,
    target: Option<Target>,
    cargo: Option<String>,
    go: Option<GoModule>,
    /// The names that a case of the test has in each row (`build_heads`), by the
    /// number of the row, and the names to look up: a tag can have thousands of
    /// cases to read, so each one is built once.
    heads: [Vec<String>; Row::ALL.len()],
    lookups: Vec<String>,
    /// The title readings of the test of a call (`title_readings`).
    titles: HashSet<String>,
    /// The `classname` of pytest: the dotted path and the classes.
    pytest: Option<String>,
    /// What the other definitions build.
    twins: Twins,
    /// The types and names of the parameters of a tagged method of Java,
    /// Kotlin or C#. `None` where they are not read.
    parameters: Option<Vec<(String, String)>>,
}

/// The identities that other definitions of the project build too (design
/// 0.8.1, D82). It is built once for a tag, so that a case is compared with no
/// definition.
#[derive(Default)]
struct Twins {
    /// Another definition builds the identity of the tag.
    all: bool,
    /// The names of cases that another definition builds.
    names: HashSet<String>,
    /// For `fn`: the paths of the tests in a `mod` with the name of the test. A
    /// row of the test can have such a path.
    below: HashSet<String>,
}

impl Twins {
    /// True if another definition builds the name of the case.
    fn builds(&self, case: &str, name: &str) -> bool {
        self.all
            || self.names.contains(name)
            || self.names.contains(case)
            || !self.below.is_empty()
                && case
                    .match_indices("::")
                    .map(|(i, _)| i)
                    .chain([case.len()])
                    .any(|i| self.below.contains(&case[..i]))
    }
}

/// The case that names the test, as the rule judges it.
struct Judged<'a> {
    case: &'a Case,
    /// The name of the case without a project prefix: with the `classname` and
    /// the `file`, the identity of the case.
    name: &'a str,
    /// For an own case, the field that ties it to the tag.
    own: Option<Fit>,
    /// For a weak case, the cause.
    why: Option<Why>,
    /// For a weak case that a documented setting of its runner removes: that
    /// setting.
    setting: Option<RunnerSetting>,
    /// True when the runner writes the same case more than once in one report
    /// (the projects of Playwright).
    repeats: bool,
}

impl<'a> Judged<'a> {
    fn new(case: &'a Case, name: &'a str, result: Result<Fit, Why>) -> Judged<'a> {
        Judged {
            case,
            name,
            own: result.ok(),
            why: result.err(),
            setting: None,
            repeats: false,
        }
    }

    fn key(&self) -> (&'a str, Option<&'a str>, Option<&'a str>) {
        (
            self.name,
            self.case.classname.as_deref(),
            self.case.file.as_deref(),
        )
    }
}

/// What `case:` reads of the tag file.
struct TagFile<'p> {
    path: &'p str,
    classes: HashSet<String>,
    package: Option<String>,
}

/// The titles and the name of a test, joined with `sep`.
fn joined(chain: &[Title], name: &str, sep: &str) -> String {
    let mut out = String::new();
    for t in chain {
        out.push_str(&t.text);
        out.push_str(sep);
    }
    out.push_str(name);
    out
}

/// The 3 full titles of a test of the form call: with a space as RSpec and
/// jest-junit join them, with ` > ` (Vitest) and with ` \u{203a} `
/// (Playwright). RSpec writes no space between a group of a bare constant and a
/// group below it whose title starts with `#`, `.` or `::`.
fn full_titles(chain: &[Title], name: &str) -> [String; 3] {
    let mut space = String::new();
    for (i, t) in chain.iter().enumerate() {
        let no_space = i > 0
            && chain[i - 1].constant
            && (t.text.starts_with(['#', '.']) || t.text.starts_with("::"));
        if i > 0 && !no_space {
            space.push(' ');
        }
        space.push_str(&t.text);
    }
    if !chain.is_empty() {
        space.push(' ');
    }
    space.push_str(name);
    [
        space,
        joined(chain, name, " > "),
        joined(chain, name, " \u{203a} "),
    ]
}

/// The names that a runner writes for a test of a call: the 3 full titles,
/// and for a test outside a group the title after one space, as jest-junit
/// joins an empty `classname` and the title.
fn call_names(chain: &[Title], name: &str) -> Vec<String> {
    let mut out = full_titles(chain, name).to_vec();
    if chain.is_empty() {
        out.push(format!(" {name}"));
    }
    out
}

/// The names that jest-junit writes for a test of a call: `call_names`, and
/// the groups joined with ` > ` or ` \u{203a} ` with 1 space before the title,
/// as it writes them with that `ancestorSeparator`.
fn jest_names(chain: &[Title], name: &str) -> Vec<String> {
    let mut out = call_names(chain, name);
    if let Some((last, above)) = chain.split_last()
        && !above.is_empty()
    {
        for sep in [" > ", " \u{203a} "] {
            out.push(format!("{} {name}", joined(above, &last.text, sep)));
        }
    }
    out
}

impl Identity<'_> {
    /// The titles of a test of a call in 2 or more groups, each read in full.
    fn groups_of_a_call(&self) -> Option<&[Title]> {
        self.groups().filter(|chain| {
            self.form == Form::Call
                && self.plain
                && chain.len() >= 2
                && chain.iter().all(|t| !t.partial)
        })
    }

    /// The letters and digits of each name that `has_another_separator` takes.
    fn separator_key(&self) -> Option<String> {
        let chain = self.groups_of_a_call()?;
        let mut out = chain.iter().map(|t| t.text.as_str()).collect::<String>();
        out.push_str(&self.test.name);
        Some(letters_and_digits(&out))
    }

    /// True if a name is the titles of the groups joined by 1 separator, then 1
    /// space and the title of the test, as jest-junit writes it with that
    /// `ancestorSeparator` (section 8.13). The separator is the text between
    /// the first 2 titles: not empty, with no letter and no digit.
    fn has_another_separator(&self, name: &str) -> bool {
        let Some([first, second, ..]) = self.groups_of_a_call() else {
            return false;
        };
        let chain = self.groups_of_a_call().unwrap_or_default();
        let Some(rest) = name.strip_prefix(first.text.as_str()) else {
            return false;
        };
        let titles: Vec<&str> = chain.iter().map(|t| t.text.as_str()).collect();
        let ends = rest.char_indices().skip(1);
        for (end, _) in ends.take_while(|(i, _)| *i <= SEPARATOR_BYTES) {
            let separator = &rest[..end];
            if separator.chars().any(char::is_alphanumeric) {
                break;
            }
            if rest[end..].starts_with(second.text.as_str()) {
                let want = format!("{} {}", titles.join(separator), self.test.name);
                if name == want {
                    return true;
                }
            }
        }
        false
    }

    /// True if the `classname` of a case, alone or followed by one space and the
    /// name of the case, is a full title of the test of a call: a built head of
    /// the row of the defaults of jest-junit. With a title template, jest-junit
    /// writes the name without the titles of the groups.
    fn is_full_title_of(&self, case: &Case) -> bool {
        self.form == Form::Call
            && case.classname.as_deref().is_some_and(|cn| {
                self.heads(Row::JestDefaults).iter().any(|title| {
                    title.strip_prefix(cn).is_some_and(|rest| {
                        rest.is_empty() || rest.strip_prefix(' ') == Some(case.name.as_str())
                    })
                })
            })
    }

    /// The groups, when each of them is of a kind that the form allows.
    fn groups(&self) -> Option<&[Title]> {
        let chain = self.chain.as_deref()?;
        let fits = match self.form {
            Form::Def => chain.iter().all(|t| t.kind == GroupKind::Class),
            Form::Fn => chain.iter().all(|t| t.kind == GroupKind::Module),
            Form::Func => chain.is_empty(),
            Form::Call => chain.iter().all(|t| t.kind == GroupKind::Describe),
            // A method has a class.
            Form::Method => {
                chain.iter().any(|t| t.kind == GroupKind::Class)
                    && chain
                        .iter()
                        .all(|t| matches!(t.kind, GroupKind::Class | GroupKind::Namespace))
            }
        };
        fits.then_some(chain)
    }

    /// The classes of the chain, joined with `.`.
    fn classes(&self) -> Option<String> {
        let names: Vec<&str> = self
            .groups()?
            .iter()
            .filter(|t| t.kind == GroupKind::Class)
            .map(|t| t.text.as_str())
            .collect();
        Some(names.join("."))
    }

    /// The module path of a Rust test: the file, the `mod` blocks and the `fn`.
    fn module_path(&self) -> Option<String> {
        let mut path = self.target.as_ref()?.module.clone();
        path.extend(self.groups()?.iter().map(|t| t.text.clone()));
        path.push(self.test.name.clone());
        Some(path.join("::"))
    }

    /// The cause of a weak link of a row with no full field: the line format,
    /// or a pair that no row lists.
    fn cause_with_no_field(&self) -> Why {
        if self.groups().is_some() && self.plain && self.display.is_none() {
            Why::ByName
        } else {
            Why::NoIdentity
        }
    }

    /// The cause of the cases of a summary in this row, from the identity of the
    /// tag. The row of the defaults of jest-junit has a summary only where it
    /// has no built name, so the identity is not built there.
    fn cause_of_summary(&self, row: Row) -> Why {
        match row {
            Row::Lines | Row::Unlisted => self.cause_with_no_field(),
            _ => Why::NoIdentity,
        }
    }

    /// True when the scanner builds the whole identity.
    fn built(&self, row: Row) -> bool {
        self.groups().is_some()
            && self.plain
            && self.display.is_none()
            && match row {
                Row::Nextest => self.target.is_some(),
                Row::Jvm => self.package != Package::Unread,
                _ => true,
            }
    }

    /// The names that a case of the test has in this row, before its row tail.
    /// Empty when the scanner cannot build the name.
    fn heads(&self, row: Row) -> &[String] {
        &self.heads[row as usize]
    }

    fn build_heads(&self, row: Row) -> Vec<String> {
        // A runner of another language writes another name, so the row builds
        // no full name for the tag.
        if !of_the_runner(row, self.path) {
            return Vec::new();
        }
        let name = &self.test.name;
        match row {
            Row::PytestXunit2 | Row::PytestXunit1 => vec![name.clone()],
            Row::Go if self.test.recv.is_some() => {
                self.funcs.iter().map(|f| format!("{f}/{name}")).collect()
            }
            Row::Go => vec![name.clone()],
            Row::Phpunit if self.display.is_none() => vec![name.clone()],
            Row::Jvm if self.display.is_none() => {
                // xUnit writes `M`, `C.M` or `N.C.M` (`MethodFormat`).
                let Some(classes) = self.classes() else {
                    return Vec::new();
                };
                let mut out = vec![name.clone(), format!("{classes}.{name}")];
                if let Package::Line(p) = &self.package {
                    out.push(format!("{p}.{classes}.{name}"));
                }
                out
            }
            Row::Nextest => self.module_path().into_iter().collect(),
            Row::PathTitles if self.plain => self
                .groups()
                .map_or_else(Vec::new, |chain| call_names(chain, name)),
            Row::FileTitles | Row::JestDefaults if self.plain => self
                .groups()
                .map_or_else(Vec::new, |chain| jest_names(chain, name)),
            _ => Vec::new(),
        }
    }

    /// The names to look up in the index, for each row of the form. A case of
    /// the line format has one of them.
    fn build_lookups(&self) -> Vec<String> {
        let name = &self.test.name;
        let mut out = vec![name.clone()];
        match self.form {
            Form::Def => {}
            Form::Fn => out.extend(self.module_path()),
            Form::Func => out.extend(self.build_heads(Row::Go)),
            Form::Method => {
                out.extend(self.build_heads(Row::Jvm));
                out.extend(self.display.clone().flatten());
            }
            Form::Call => {
                if let Some(chain) = self.groups() {
                    out.extend(call_names(chain, name));
                }
            }
        }
        out
    }

    /// The identity part of the name of a case that has the name of the test in
    /// this row: the name without a project prefix. `None` when it differs.
    fn hit<'c>(&self, row: Row, case: &'c str) -> Option<&'c str> {
        let heads = self.heads(row);
        let tail = |rest: &str| match row {
            Row::PytestXunit2 | Row::PytestXunit1 => rest.starts_with('['),
            Row::Nextest => rest.starts_with("::"),
            Row::Go => rest.starts_with('/'),
            Row::Jvm | Row::Phpunit => {
                rest.starts_with(['(', '[']) || rest.starts_with(" [") || tail_at(rest, 0)
            }
            _ => false,
        };
        let fits = |name: &str, head: &String| {
            name.strip_prefix(head.as_str())
                .is_some_and(|rest| rest.is_empty() || tail(rest))
        };
        if heads.iter().any(|h| fits(case, h)) {
            return Some(case);
        }
        // Playwright can put `[<project>] ` before the title.
        let short = without_project(case);
        (matches!(row, Row::FileTitles | Row::PathTitles)
            && short != case
            && heads.iter().any(|h| {
                short == h
                    && (h.contains(" \u{203a} ") || self.groups().is_some_and(<[_]>::is_empty))
            }))
        .then_some(short)
    }

    /// True if the signature alone says that a case with no project prefix can
    /// name the test: `names` also gives true, whatever the groups are.
    fn named_by_signature(&self, case: &str) -> bool {
        self.of_the_suite(case) && name_match(case, &self.test)
    }

    /// False for a case of a function that does not run the Go suite of the
    /// method.
    fn of_the_suite(&self, case: &str) -> bool {
        self.test.recv.is_none() || {
            let first = case.split('/').next().unwrap_or("");
            self.funcs.iter().any(|f| f == first)
        }
    }

    /// True if the name of a case of the row `row` can name the test: only such
    /// a case is read.
    fn names(&self, row: Row, case: &str) -> bool {
        // Only a case of a function that runs the suite.
        if !self.of_the_suite(case) {
            return false;
        }
        name_match(case, &self.test)
            || self.lookups.iter().any(|l| l == without_project(case))
            // A name with the separator of jest-junit is a built head of its
            // rows only.
            || self.form == Form::Call
                && matches!(row, Row::FileTitles | Row::JestDefaults)
                && self.hit(row, case).is_some()
            || [
                Row::PytestXunit2,
                Row::Nextest,
                Row::Go,
                Row::Jvm,
                Row::PathTitles,
            ]
            .iter()
            .any(|row| row_form(*row) == self.form && self.hit(*row, case).is_some())
    }

    /// The `classname` of a case against the one of pytest.
    fn pytest_classname(&self, classname: &str) -> Field {
        match &self.pytest {
            Some(want) => Field::of(relates(classname, want)),
            None => Field::Unread,
        }
    }

    /// The field that names the test file: the `file`, or the whole
    /// `classname`.
    fn file_field(&self, row: Row, case: &Case) -> Field {
        let file = case.file.as_deref().map(report_path);
        // A case with the `file` of another file is another test in each row.
        if file.as_deref().is_some_and(|f| !same_file(f, self.path)) {
            return Field::Differs;
        }
        // The other fields of a row decide only for a tag file of the language
        // of its runner.
        if !of_the_runner(row, self.path) {
            return Field::Unread;
        }
        let cn = case.classname.as_deref().unwrap_or("");
        match row {
            Row::Lines | Row::Unlisted => Field::Unread,
            Row::FileTitles | Row::JestDefaults => Field::Same,
            Row::PytestXunit1 | Row::PytestXunit2 => self.pytest_classname(cn),
            Row::Nextest => {
                let Some(target) = &self.target else {
                    return Field::Unread;
                };
                let (package, part) = binary_id(cn);
                let part = part_field(target, part.as_ref(), self.cargo.as_deref());
                let package = match &self.cargo {
                    Some(name) => Field::of(name == package),
                    // With no `Cargo.toml`, a binary of `tests/` is unique by
                    // its key, and the library is not.
                    None if matches!(target.part, Part::Test(_)) => Field::Same,
                    None => Field::Unread,
                };
                part.and(package)
            }
            Row::Go => go_field(cn, folder_of(self.path), self.go.as_ref()),
            Row::Jvm => {
                let Some(classes) = self.classes() else {
                    return Field::Unread;
                };
                // `$` of the JVM and `+` of .NET join a nested class.
                let cn = cn.replace(['$', '+'], ".");
                match &self.package {
                    Package::Line(p) if cn == format!("{p}.{classes}") => Field::Same,
                    // A newer Surefire writes the outer class for a nested one.
                    Package::Line(p) if self.nested() && cn == self.outer(p) => Field::Unread,
                    Package::Line(_) => Field::Differs,
                    Package::Absent
                        if ends_in_segments(&cn, &classes)
                            && ends_in_segments(&dotted(self.path), &cn) =>
                    {
                        Field::Same
                    }
                    Package::Absent | Package::Unread => Field::Unread,
                }
            }
            Row::Phpunit => {
                let Some(classes) = self.classes() else {
                    return Field::Unread;
                };
                Field::of(ends_in_segments(&cn.replace('\\', "."), &classes))
            }
            Row::PathTitles => Field::of(same_file(&report_path(cn), self.path)),
        }
    }

    /// The title readings of the test of a call (rule 4): the chain of groups
    /// with each of the 3 joins, the first title of the chain, the title of the
    /// test, and the full title. A runner can write each of them as the
    /// `classname` with a template, so such a `classname` is a title and no
    /// locator. It is empty for another form, and where the scanner cannot read
    /// the groups.
    fn title_readings(&self) -> HashSet<String> {
        let Some(chain) = self.groups().filter(|_| self.form == Form::Call) else {
            return HashSet::new();
        };
        let name = self.test.name.as_str();
        let mut out: HashSet<String> = call_names(chain, name).into_iter().collect();
        out.insert(name.to_string());
        if let Some((last, above)) = chain.split_last() {
            out.insert(chain[0].text.clone());
            // The space join of RSpec joins the groups as `full_titles` does.
            let [spaced, ..] = full_titles(chain, "");
            out.extend(spaced.strip_suffix(' ').map(str::to_string));
            out.insert(joined(above, &last.text, " > "));
            out.insert(joined(above, &last.text, " \u{203a} "));
        }
        out
    }

    /// The row of a case and its field that names the test file. A script path
    /// as a `classname` can be a title, such as `describe('format.js')`. So
    /// where the row of Vitest and Playwright reads it as the path of another
    /// file, the case has the row of the defaults of jest-junit, and only rule 1
    /// can leave it out. A `file` stays decisive.
    fn row_and_file(&self, case: &Case) -> (Row, Field) {
        let row = row_of(self.form, case);
        let field = self.file_field(row, case);
        if row == Row::PathTitles && field == Field::Differs && case.file.is_none() {
            let row = Row::JestDefaults;
            return (row, self.file_field(row, case));
        }
        (row, field)
    }

    /// True for a test of a class inside a class.
    fn nested(&self) -> bool {
        self.groups()
            .is_some_and(|c| c.iter().filter(|t| t.kind == GroupKind::Class).count() > 1)
    }

    /// The package with the outermost class.
    fn outer(&self, package: &str) -> String {
        let top = self
            .groups()
            .and_then(|c| c.iter().find(|t| t.kind == GroupKind::Class))
            .map_or("", |t| t.text.as_str());
        format!("{package}.{top}")
    }

    /// What the other definitions build. Only a definition that can build a name
    /// of the test gets its chain. `tagged` is the line of the definition of the
    /// tag, and `folder` holds the `_test.go` files of a Go test.
    fn build_twins(
        &self,
        facts: &Facts,
        lines: &[&str],
        tagged: usize,
        folder: Option<&GoFolder>,
    ) -> Twins {
        let mut twins = Twins::default();
        let name = self.test.name.as_str();
        let titles = |c: &[Title]| c.iter().map(|t| t.text.clone()).collect::<Vec<_>>();
        let mine = self.groups().map(titles);
        let theirs = |line: usize| facts.chain(lines, line).map(|c| titles(&c));
        if self.form == Form::Call {
            let Some(mine) = &mine else {
                return twins;
            };
            let heads = self.groups().map(|c| jest_names(c, name));
            let heads = heads.iter().flatten();
            let own = self.groups().map(|c| jest_names(c, name));
            let own = own.unwrap_or_default();
            // A title can end a full title only after a space.
            let mut ends: HashSet<&str> = heads
                .clone()
                .flat_map(|h| {
                    let after = h.match_indices(' ').map(|(i, _)| &h[i + 1..]);
                    std::iter::once(h.as_str()).chain(after)
                })
                .collect();
            ends.insert(name);
            for t in ends {
                for o in facts.named(t).filter(|o| o.line != tagged && o.test.call) {
                    let literal = o.test.name.as_str();
                    match facts.twin_chain(lines, o.line) {
                        // A group that the scanner cannot read can build it.
                        None => twins.all |= literal == name,
                        // Below the group of a template, each full title is a
                        // pattern.
                        Some((chain, true)) => {
                            let can =
                                |full: &String| own.iter().any(|title| template_makes(full, title));
                            twins.all |= jest_names(&chain, literal).iter().any(can);
                        }
                        Some((chain, false)) => twins.names.extend(
                            jest_names(&chain, literal)
                                .into_iter()
                                .filter(|f| heads.clone().any(|h| h == without_project(f))),
                        ),
                    }
                }
            }
            // A template that can give a full title of the test, in any group,
            // and examples of another file in a group of the chain.
            twins.all |= facts
                .templates
                .iter()
                .filter(|(line, _)| *line != tagged)
                .any(|(line, literal)| match facts.twin_chain(lines, *line) {
                    // A chain that the scanner cannot read can be the chain of
                    // the test.
                    None => template_makes(literal, name),
                    Some((chain, _)) => jest_names(&chain, literal)
                        .iter()
                        .any(|full| own.iter().any(|title| template_makes(full, title))),
                });
            twins.all |= facts
                .includes
                .iter()
                .any(|line| theirs(*line).is_none_or(|c| mine.starts_with(&c)));
            return twins;
        }
        // A display name replaces the name of the method in some runners.
        if self.form == Form::Method {
            twins.names.extend(
                facts
                    .displays
                    .iter()
                    .filter(|(_, at)| at.iter().any(|line| *line != tagged))
                    .map(|(display, _)| display.clone()),
            );
        }
        let alike =
            |o: &&Found| o.line != tagged && o.form == self.form && o.test.recv == self.test.recv;
        let same = |o: &&Found| alike(o) && o.test.name == name;
        twins.all |= facts.named(name).filter(same).any(|o| {
            let (Some(mine), Some(theirs)) = (&mine, theirs(o.line)) else {
                return true;
            };
            // A newer Surefire writes the outer class for a nested one.
            mine == &theirs || (self.form == Form::Method && theirs.starts_with(mine))
        });
        // The cases of a `mod` with the name of the test look as its rows.
        if self.form == Form::Fn
            && facts.modules.contains(name)
            && let (Some(path), Some(target)) = (self.module_path(), &self.target)
        {
            let below = format!("{path}::");
            for o in facts.tests.iter().filter(alike) {
                let Some(chain) = theirs(o.line) else {
                    continue;
                };
                let mut other = target.module.clone();
                other.extend(chain);
                other.push(o.test.name.clone());
                let other = other.join("::");
                if other.starts_with(&below) {
                    twins.below.insert(other);
                }
            }
        }
        // Build constraints: one `TestX` in 2 files of a package.
        if let Some(folder) = folder {
            let key = (self.test.recv.clone(), name.to_string());
            twins.all |= folder
                .funcs
                .get(&key)
                .is_some_and(|files| files.iter().any(|f| f != self.path));
        }
        twins
    }
}

/// The form of the definitions that a row with a row tail or a project prefix
/// reads.
fn row_form(row: Row) -> Form {
    match row {
        Row::Nextest => Form::Fn,
        Row::Go => Form::Func,
        Row::Jvm | Row::Phpunit => Form::Method,
        Row::PathTitles | Row::FileTitles | Row::JestDefaults => Form::Call,
        Row::PytestXunit1 | Row::PytestXunit2 | Row::Lines | Row::Unlisted => Form::Def,
    }
}

/// The keys that find the cases of a test name: the name, its last segment,
/// its last word, and the last word of its head.
fn name_keys(name: &str) -> Vec<&str> {
    let mut keys = vec![
        name,
        last_segment(name),
        last_word(name),
        last_word(head_of(name)),
    ];
    keys.sort_unstable();
    keys.dedup();
    keys
}

/// The index of the cases of the reports, for the bind of many tags. It holds,
/// once for all tags, the cases by the keys of their names, what the test files
/// name, and each manifest that a bind read. The cost of a bind is then the cost
/// of its test, and not the number of cases times the number of test files.
pub struct Binder<'a> {
    cases: &'a [Case],
    /// The cases by their shape, and by the keys of their names (`key_parts`).
    classes_of_shape: Vec<Class<'a>>,
    /// A key of a name that is too long to read (`long_keys`), for the reason
    /// `long-name` only.
    long: Index,
    names: Names<'a>,
    /// The class index, built for the first JVM or .NET tag that needs it.
    classes: OnceCell<ClassIndex<'a>>,
    /// A manifest or a root file of a crate, to its text: each is read once.
    manifests: RefCell<HashMap<String, Option<Rc<str>>>>,
    /// The folder of a `Cargo.toml`, to its package: each is parsed once.
    packages: RefCell<HashMap<String, Option<String>>>,
    /// A `classname`, to the files that it names.
    named_by_classname: RefCell<HashMap<String, Rc<Vec<&'a str>>>>,
    /// A test file, to the tests of it that spec-dna can read.
    definitions: RefCell<HashMap<&'a str, Rc<Definitions<'a>>>>,
    /// The cases that did not pass. A tag with a weak pass reads them, and a
    /// tag of a test that can run again under another name. The first such tag
    /// builds this.
    unpassed: OnceCell<Unpassed<'a>>,
    /// The paths of the code tree, and the test files that git does not track.
    paths: &'a [String],
    /// The test files of the code tree. `None`: each path of `paths`.
    tests: Option<&'a HashSet<String>>,
    /// The class lines and the import lines of each language, in the order of
    /// `Lang`.
    second_tables: [OnceCell<SecondTable<'a>>; 3],
    /// The tag file, and the class chain, the name and the types of the
    /// parameters of its test, to its second names. R1 reads the definitions
    /// of the name, so the name is a part of the key.
    second_names: RefCell<HashMap<[String; 4], Rc<SecondNames<'a>>>>,
    /// A name of a test, to the cases that did not pass with it, by their
    /// `classname` (R5).
    second_heads: RefCell<HashMap<String, Rc<HeadCases>>>,
    /// A word, to the one place that its readings name.
    places_of_word: RefCell<HashMap<String, Option<Place<'a>>>>,
    /// A case, to the file of its test.
    found: RefCell<HashMap<u32, Option<&'a str>>>,
    /// A class, a base name and a head, to the cases of the head by the files
    /// of their tests.
    heads_by_file: RefCell<HashMap<HeadOf, Rc<ByTestFile<'a>>>>,
    /// A folder of Go test files, to its module.
    go_module_by_folder: RefCell<HashMap<String, Option<GoModule>>>,
    /// The summaries of the signatures that a bind asked for.
    summaries: RefCell<HashMap<Signature, Rc<Summary<'a>>>>,
    /// A `classname` of Go, to the number of folders that it names.
    go_counts: RefCell<HashMap<(String, bool), usize>>,
    /// A test file, to what its tags read of it.
    files: RefCell<HashMap<String, Rc<Facts>>>,
    /// A folder, to what a Go tag reads of its `_test.go` files.
    go_folders: RefCell<HashMap<String, Rc<GoFolder>>>,
}

/// The cases of a head by the file of their test.
#[derive(Default)]
struct ByTestFile<'a> {
    /// A file, or `None` for no one file, to the cases whose test is there.
    files: HashMap<Option<&'a str>, Vec<u32>>,
    /// A folder of Go or a module of pytest, to the cases whose `classname` is
    /// a word that names it. A word names no file for rule 1.
    places: HashMap<Place<'a>, Vec<u32>>,
    /// A word, to the modules of pytest in `places` that it names.
    modules_of_word: HashMap<&'a str, Place<'a>>,
}

/// What a word names (rule 2): a folder of Go, or a module of pytest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Place<'a> {
    Folder(&'a str),
    Module(&'a str),
}

/// A head of the head map: the class, the base name and the head.
type HeadOf = (usize, Option<String>, String);

/// The tests of one file that spec-dna can read, and the places of the tests
/// by each name that they build.
#[derive(Default)]
struct Definitions<'a> {
    tests: Vec<Identity<'a>>,
    by_head: HashMap<String, Vec<usize>>,
}

/// Reads a file of the working tree, by its path from the root of the
/// repository.
type Read<'r> = &'r dyn Fn(&str) -> Option<String>;

/// A row with the `file` and the `classname` of a case: the fields that say if
/// the file field names more than one file. The answer is kept for one tag.
type Clashes<'a> = HashMap<(Row, Option<&'a str>, Option<&'a str>), bool>;

impl<'a> Binder<'a> {
    /// `paths` are the files of the code tree, and the test files that git does
    /// not track.
    pub fn new(cases: &'a [Case], paths: &'a [String]) -> Binder<'a> {
        let mut classes: Vec<Class<'a>> = Vec::new();
        let mut long = Index::default();
        for (i, c) in cases.iter().enumerate() {
            let i = i as u32;
            let name = c.name.as_str();
            if is_long(name) {
                for k in long_keys(name) {
                    long.add(k, i);
                }
            }
            add_to_classes(&mut classes, i, c, file_base(c));
        }
        Binder {
            cases,
            classes_of_shape: classes,
            long,
            names: Names::new(paths),
            classes: OnceCell::new(),
            manifests: RefCell::new(HashMap::new()),
            packages: RefCell::new(HashMap::new()),
            named_by_classname: RefCell::new(HashMap::new()),
            definitions: RefCell::new(HashMap::new()),
            unpassed: OnceCell::new(),
            paths,
            tests: None,
            second_tables: Default::default(),
            second_names: RefCell::new(HashMap::new()),
            second_heads: RefCell::new(HashMap::new()),
            places_of_word: RefCell::new(HashMap::new()),
            found: RefCell::new(HashMap::new()),
            heads_by_file: RefCell::new(HashMap::new()),
            go_module_by_folder: RefCell::new(HashMap::new()),
            summaries: RefCell::new(HashMap::new()),
            go_counts: RefCell::new(HashMap::new()),
            files: RefCell::new(HashMap::new()),
            go_folders: RefCell::new(HashMap::new()),
        }
    }

    /// Reads the class lines and the import lines from these test files only:
    /// the test files of the code tree.
    pub fn with_test_files(mut self, tests: &'a HashSet<String>) -> Binder<'a> {
        self.tests = Some(tests);
        self
    }

    /// The cases that have `key` as a head or as a segment, in the order of
    /// the reports.
    fn lookup(&self, key: &str) -> Vec<u32> {
        let mut out = Vec::new();
        for class in &self.classes_of_shape {
            if class.bases.is_empty() {
                out.extend(class.wide(key, None));
            }
            for base in &class.bases {
                out.extend(class.wide(key, Some(base)));
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The pairs of a key and a case in the maps.
    #[cfg(test)]
    fn entries(&self) -> usize {
        self.classes_of_shape
            .iter()
            .map(|c| c.heads.entries() + c.segments.entries())
            .sum()
    }

    /// What the tags of a test file read of it, built for the first tag.
    fn facts(&self, path: &str, lines: &[&str]) -> Rc<Facts> {
        self.files
            .borrow_mut()
            .entry(path.to_string())
            .or_insert_with(|| Rc::new(Facts::of(lines)))
            .clone()
    }

    /// The `_test.go` files of the folder of a Go test file, with that file.
    /// `lines` are its lines.
    fn go_folder(&self, path: &str, lines: &[&str], read: Read) -> Rc<GoFolder> {
        let folder = folder_of(path);
        if let Some(known) = self.go_folders.borrow().get(folder) {
            return known.clone();
        }
        let mut out = GoFolder::default();
        let others = self.names.go_tests.get(folder).into_iter().flatten();
        let texts = others
            .filter(|f| **f != path)
            .filter_map(|f| Some((f.to_string(), read(f)?)))
            .chain([(path.to_string(), lines.join("\n"))]);
        for (file, text) in texts {
            out.suites.read(&text);
            let lines: Vec<&str> = text.lines().collect();
            for f in tests_of(&lines).0 {
                if f.form == Form::Func {
                    let key = (f.test.recv, f.test.name);
                    out.funcs.entry(key).or_default().insert(file.clone());
                }
            }
        }
        let out = Rc::new(out);
        self.go_folders
            .borrow_mut()
            .insert(folder.to_string(), out.clone());
        out
    }

    /// The text of a file that a bind reads beside the tag file, read once.
    fn text(&self, path: &str, read: Read) -> Option<Rc<str>> {
        self.manifests
            .borrow_mut()
            .entry(path.to_string())
            .or_insert_with(|| read(path).map(Rc::from))
            .clone()
    }

    /// The target of a Rust file (`rust_target`). For a module of `src/`, the
    /// root files tell its target: the only one of the crate, or the one of 2
    /// that declares the module with no indent, when the other one does not
    /// declare it at any indent.
    fn target(&self, path: &str, read: Read) -> Option<Target> {
        let mut target = rust_target(path, &self.names.whole)?;
        if target.part == Part::Module {
            let src = match target.root.as_str() {
                "" => "src".to_string(),
                root => format!("{root}/src"),
            };
            let lib = self.text(&format!("{src}/lib.rs"), read);
            let main = self.text(&format!("{src}/main.rs"), read);
            target.declared = match (lib, main) {
                (Some(_), None) => Some(Root::Lib),
                (None, Some(_)) => Some(Root::Main),
                (Some(lib), Some(main)) => target.module.first().and_then(|first| {
                    match (declares_module(&lib, first), declares_module(&main, first)) {
                        (ModLine::Top, ModLine::Absent) => Some(Root::Lib),
                        (ModLine::Absent, ModLine::Top) => Some(Root::Main),
                        _ => None,
                    }
                }),
                (None, None) => None,
            };
        }
        Some(target)
    }

    /// The nearest file of the name `file` at or above the folder of `path`: its
    /// folder and its text.
    fn nearest(&self, path: &str, file: &str, read: Read) -> Option<(String, Rc<str>)> {
        let mut dir = folder_of(path);
        loop {
            let at = if dir.is_empty() {
                file.to_string()
            } else {
                format!("{dir}/{file}")
            };
            if let Some(text) = self.text(&at, read) {
                return Some((dir.to_string(), text));
            }
            if dir.is_empty() {
                return None;
            }
            dir = folder_of(dir);
        }
    }

    /// `[package] name` of the nearest `Cargo.toml`.
    fn cargo_package(&self, path: &str, read: Read) -> Option<String> {
        let (dir, text) = self.nearest(path, "Cargo.toml", read)?;
        self.packages
            .borrow_mut()
            .entry(dir)
            .or_insert_with(|| {
                let table: toml::Table = text.parse().ok()?;
                let name = table.get("package")?.get("name")?.as_str()?;
                Some(name.to_string())
            })
            .clone()
    }

    /// The `module` line of the nearest `go.mod`.
    fn go_module(&self, path: &str, read: Read) -> Option<GoModule> {
        let (dir, text) = self.nearest(path, "go.mod", read)?;
        let module = text.lines().find_map(|l| {
            let rest = l.trim().strip_prefix("module ")?;
            let rest = rest.split("//").next().unwrap_or("").trim();
            Some(rest.trim_matches('"').to_string())
        })?;
        (!module.is_empty()).then_some(GoModule { dir, path: module })
    }

    /// The number of folders of Go test files that a `classname` can name.
    fn go_folders_named(&self, classname: &str, with_module: bool, read: Read) -> usize {
        if classname == "." && with_module {
            return self.names.modules;
        }
        let key = (classname.to_string(), with_module);
        if let Some(n) = self.go_counts.borrow().get(&key) {
            return *n;
        }
        let n = self
            .names
            .go_folders
            .iter()
            .filter(|folder| {
                let module = if with_module {
                    let path = if folder.is_empty() {
                        "x.go".to_string()
                    } else {
                        format!("{folder}/x.go")
                    };
                    self.go_module(&path, read)
                } else {
                    None
                };
                match &module {
                    Some(m) if !classname.contains('/') => go_word_names(classname, folder, m),
                    // An import path names one folder. A shorter `classname`
                    // can also be the short form of another folder.
                    Some(m) if classname == m.import(folder) => true,
                    Some(m) => {
                        let rel = m.relative(folder);
                        !classname.starts_with(&m.path)
                            && (rel == classname || rel.rsplit('/').next() == Some(classname))
                    }
                    None => go_field(classname, folder, None) != Field::Differs,
                }
            })
            .count();
        self.go_counts.borrow_mut().insert(key, n);
        n
    }

    /// The number of crates whose Rust target can write the binary id of the
    /// tag.
    fn crates_named(&self, target: &Target, package: Option<&str>, read: Read) -> usize {
        let Some(roots) = self.names.rust.get(&target.key()) else {
            return 0;
        };
        let Some(package) = package else {
            return roots.len();
        };
        roots
            .iter()
            .filter(|root| {
                let path = if root.is_empty() {
                    "x.rs".to_string()
                } else {
                    format!("{root}/x.rs")
                };
                self.cargo_package(&path, read).as_deref() == Some(package)
            })
            .count()
    }

    fn classes(&self, read: Read) -> &ClassIndex<'a> {
        self.classes
            .get_or_init(|| ClassIndex::new(&self.names.sources, read))
    }

    /// True if another file of the code tree declares the full class name of a
    /// JVM or .NET test, whatever its folders or its file name are.
    fn declared_elsewhere(&self, id: &Identity, case: &Case, read: Read) -> bool {
        let Some(chain) = id.classes().filter(|c| !c.is_empty()) else {
            return false;
        };
        let top = chain.split('.').next().unwrap_or(&chain);
        let index = self.classes(read);
        if let Package::Line(p) = &id.package {
            return index.elsewhere(id.path, p, top);
        }
        // With no `package` line, the namespace is the default one, or the one
        // that the `classname` gives.
        let cn = case.classname.as_deref().unwrap_or("");
        let cn = cn.replace(['$', '+'], ".");
        index.elsewhere(id.path, "", top)
            || cn
                .strip_suffix(&chain)
                .and_then(|r| r.strip_suffix('.'))
                .is_some_and(|p| index.elsewhere(id.path, p, top))
    }

    /// The same for a case that `case:` names. The last part of its `classname`
    /// is a class, and so is each part before it that the tag file declares.
    /// `own` are the classes of the tag file.
    fn classname_elsewhere(
        &self,
        path: &str,
        own: &HashSet<String>,
        classname: &str,
        read: Read,
    ) -> bool {
        let cn = classname.replace(['$', '+'], ".");
        let index = self.classes(read);
        let mut end = cn.len();
        loop {
            let start = cn[..end].rfind('.').map_or(0, |i| i + 1);
            let class = &cn[start..end];
            if end < cn.len() && !own.contains(class) {
                return false;
            }
            if index.elsewhere(path, &cn[..start.saturating_sub(1)], class) {
                return true;
            }
            if start == 0 {
                return false;
            }
            end = start - 1;
        }
    }

    /// True if the field that names the test file names more than one file of
    /// the path list, or if another file declares the class of a JVM or .NET
    /// test.
    fn ambiguous(&self, id: &Identity, row: Row, case: &Case, read: Read) -> bool {
        if is_indexed(id.path) && self.declared_elsewhere(id, case, read) {
            return true;
        }
        let file = case.file.as_deref().map(report_path);
        let cn = case.classname.as_deref().unwrap_or("");
        let n = match row {
            Row::PytestXunit1 | Row::Phpunit | Row::FileTitles => {
                file.map_or(0, |f| self.names.files_named(&f))
            }
            Row::PathTitles => self.names.files_named(&report_path(cn)),
            Row::PytestXunit2 => {
                // The part of the `classname` that names the module.
                let classes = id.classes().unwrap_or_default();
                let stem = if classes.is_empty() {
                    cn
                } else {
                    cn.strip_suffix(&classes)
                        .map_or("", |s| s.trim_end_matches('.'))
                };
                self.names.dotted_named(id.path, stem)
            }
            Row::Nextest => id
                .target
                .as_ref()
                .map_or(0, |t| self.crates_named(t, id.cargo.as_deref(), read)),
            Row::Go => self.go_folders_named(cn, id.go.is_some(), read),
            Row::Jvm => {
                let classes = id.classes().unwrap_or_default();
                let top = classes.split('.').next().unwrap_or("");
                // The full class name counts, never the stem of the file.
                match &id.package {
                    Package::Line(p) => self.names.dotted_ending(id.path, &format!("{p}.{top}")),
                    _ => self
                        .names
                        .dotted_named(id.path, &cn.replace(['$', '+'], ".")),
                }
            }
            Row::Lines | Row::Unlisted | Row::JestDefaults => 0,
        };
        n > 1
    }

    /// The files of the code tree that the `classname` of a case names, when it
    /// is a full locator, read once for each `classname`. A path names files by
    /// the path rule. A dotted name names files by their dotted paths, by a
    /// module of pytest before its classes and by the class index. A binary id
    /// names files by its stem and by the Rust targets that can write it. A
    /// folder path names the `_test.go` files of each folder that it can read as.
    /// A word, `.` and a title name no file.
    fn named_files(&self, case: &Case, read: Read) -> Rc<Vec<&'a str>> {
        let Some(cn) = case.classname.as_deref() else {
            return Rc::default();
        };
        let locator = locator(cn, &case.name);
        if matches!(locator, Locator::Word | Locator::Title) {
            return Rc::default();
        }
        if let Some(known) = self.named_by_classname.borrow().get(cn) {
            return known.clone();
        }
        let naming = self.names.naming();
        let mut out: Vec<&'a str> = Vec::new();
        match &locator {
            Locator::Path(path) => out = self.names.files_of_path(path),
            Locator::Dotted(name) => {
                out.extend(self.names.files_of_dotted(name));
                // A class of pytest follows its module.
                for (at, _) in name.match_indices('.') {
                    let module = &name[..at];
                    out.extend(
                        self.names
                            .files_of_dotted(module)
                            .filter(|f| f.ends_with(".py")),
                    );
                }
                let index = self.classes(read);
                let starts = std::iter::once(0).chain(name.match_indices('.').map(|(i, _)| i + 1));
                for start in starts {
                    let class = name[start..].split('.').next().unwrap_or_default();
                    out.extend(index.declaring(&name[..start.saturating_sub(1)], class));
                }
            }
            Locator::Binary(stem) => {
                out.extend(naming.stems.get(stem).into_iter().flatten());
                let (package, part) = binary_id(cn);
                let targets: Vec<&&str> = match &part {
                    Some(Part::Test(name)) => naming
                        .test_targets
                        .get(name)
                        .into_iter()
                        .flatten()
                        .collect(),
                    Some(Part::Bin(name)) => naming
                        .bin_targets
                        .get(name)
                        .into_iter()
                        .flatten()
                        .chain(&naming.bin_roots)
                        .collect(),
                    _ => Vec::new(),
                };
                for &file in targets {
                    let Some(target) = self.target(file, read) else {
                        continue;
                    };
                    let cargo = self.cargo_package(file, read);
                    if cargo.as_deref().is_none_or(|c| c == package)
                        && part_field(&target, part.as_ref(), cargo.as_deref()) != Field::Differs
                    {
                        out.push(file);
                    }
                }
            }
            Locator::Folder(path) => {
                for (folder, files) in &self.names.go_tests {
                    let module = self.go_module_of(folder, read);
                    if go_field(path, folder, module.as_ref()) != Field::Differs {
                        out.extend(files);
                    }
                }
            }
            Locator::Word | Locator::Title => {}
        }
        out.sort_unstable();
        out.dedup();
        let out = Rc::new(out);
        self.named_by_classname
            .borrow_mut()
            .insert(cn.to_string(), out.clone());
        out
    }

    /// What the cases of the reports name, for SD626: the files that a `file` or a
    /// full locator of a case names (each of them, when a case has both), and the
    /// `classname` of each case, which can be the stem or the base name of a file
    /// or the name of its folder.
    pub fn named_places(&self, read: Read) -> Named<'a> {
        let mut out = Named::default();
        let cases: &'a [Case] = self.cases;
        for case in cases {
            if let Some(file) = &case.file {
                out.files
                    .extend(self.names.files_of_path(&report_path(file)));
            }
            // A `classname` names its files also when the case has a `file`: the
            // file can be a built file (`dist/x.js`) of a source file.
            if let Some(cn) = case.classname.as_deref() {
                out.words.insert(cn);
                out.files
                    .extend(self.named_files(case, read).iter().copied());
            }
        }
        out
    }

    /// The Go module of the test files of a folder, found once.
    fn go_module_of(&self, folder: &str, read: Read) -> Option<GoModule> {
        if let Some(known) = self.go_module_by_folder.borrow().get(folder) {
            return known.clone();
        }
        let file = if folder.is_empty() {
            "x.go".to_string()
        } else {
            format!("{folder}/x.go")
        };
        let out = self.go_module(&file, read);
        self.go_module_by_folder
            .borrow_mut()
            .insert(folder.to_string(), out.clone());
        out
    }

    /// The tests of a file that spec-dna can read, each read once: a test whose
    /// groups and title it reads in full. A file with no text has none.
    fn tests_in(&self, file: &'a str, read: Read) -> Rc<Definitions<'a>> {
        if let Some(known) = self.definitions.borrow().get(file) {
            return known.clone();
        }
        let mut out = Definitions::default();
        let text = self.text(file, read);
        if let Some(text) = &text {
            let lines: Vec<&str> = text.lines().collect();
            let facts = self.facts(file, &lines);
            for found in &facts.tests {
                let id = self.built_identity(
                    file,
                    &lines,
                    (found.line, found.first),
                    (found.form, found.plain),
                    found.test.clone(),
                    read,
                );
                let readable = id.plain
                    && id.display.is_none()
                    && id
                        .groups()
                        .is_some_and(|chain| chain.iter().all(|t| !t.partial));
                if !readable {
                    continue;
                }
                let at = out.tests.len();
                for head in id.heads.iter().flatten() {
                    let of_head = out.by_head.entry(head.clone()).or_default();
                    if of_head.last() != Some(&at) {
                        of_head.push(at);
                    }
                }
                out.tests.push(id);
            }
        }
        let out = Rc::new(out);
        self.definitions.borrow_mut().insert(file, out.clone());
        out
    }

    /// True if a readable test of a file builds the head of a case, in the row
    /// of the case for the form of that test.
    fn builds(&self, file: &'a str, case: &Case, read: Read) -> bool {
        let tests = self.tests_in(file, read);
        let name = case.name.as_str();
        // The heads that the name can have: the whole name, and its parts before
        // a row tail.
        let tails = name.char_indices().skip(1).filter(|&(i, _)| {
            let rest = &name[i..];
            tail_at(name, i) || rest.starts_with(['(', '/']) || rest.starts_with("::")
        });
        let heads = [name, without_project(name)]
            .into_iter()
            .chain(tails.flat_map(|(i, _)| [&name[..i], name[..i].trim_end()]));
        let mut found = heads.filter_map(|head| tests.by_head.get(head)).flatten();
        found.any(|&at| {
            let id = &tests.tests[at];
            id.hit(row_of(id.form, case), name).is_some()
        })
    }

    /// The file of the test of a case (design 0.8.1, part B, section 8). It does
    /// not depend on a tag. With a `file`, it is the one file that the path
    /// names. Else the `classname` is a full locator that names 1 file, and a
    /// test of that file builds the head of the case. A folder path names a
    /// package of Go: 1 folder, and 1 of its test files has such a test. It is
    /// `None` in each other case.
    fn test_file(&self, case: &Case, read: Read) -> Option<&'a str> {
        #[cfg(test)]
        calls::count(calls::FIND);
        if let Some(file) = &case.file {
            let named = self.names.files_of_path(&report_path(file));
            return match named[..] {
                [one] => Some(one),
                _ => None,
            };
        }
        let named = self.named_files(case, read);
        let first = *named.first()?;
        let package = case
            .classname
            .as_deref()
            .is_some_and(|cn| matches!(locator(cn, &case.name), Locator::Folder(_)));
        if !package {
            return (named.len() == 1 && self.builds(first, case, read)).then_some(first);
        }
        let folder = folder_of(first);
        if named.iter().any(|f| folder_of(f) != folder) {
            return None;
        }
        let mut defining = named.iter().filter(|f| self.builds(f, case, read));
        let one = defining.next()?;
        defining.next().is_none().then_some(*one)
    }

    /// `test_file` of the case at `at`, found once in a run.
    fn test_file_at(&self, at: u32, read: Read) -> Option<&'a str> {
        if let Some(known) = self.found.borrow().get(&at) {
            return *known;
        }
        let case: &'a Case = &self.cases[at as usize];
        let out = self.test_file(case, read);
        self.found.borrow_mut().insert(at, out);
        out
    }

    /// Rule 1, verdict (c): true when spec-dna finds the test of a case with no
    /// `file` in another file, and its `classname` does not name the tag file. A
    /// `classname` that is a title reading of the test of the tag never leaves
    /// the case out.
    #[cfg(test)]
    fn leaves_by_locator(&self, id: &Identity, case: &Case, read: Read) -> bool {
        self.leaves(id, case, read, || self.test_file(case, read))
    }

    /// `leaves_by_locator`, with `file` for the file of the test of the case.
    fn leaves(
        &self,
        id: &Identity,
        case: &Case,
        read: Read,
        file: impl FnOnce() -> Option<&'a str>,
    ) -> bool {
        case.file.is_none()
            && case
                .classname
                .as_deref()
                .is_some_and(|cn| !id.titles.contains(cn))
            && file().is_some_and(|file| {
                file != id.path && !self.named_files(case, read).contains(&id.path)
            })
    }

    /// The folder of Go or the module of pytest that the word of a case names,
    /// where a readable test there builds the head of the case (design 0.8.1,
    /// part B, section 8.12, finding 5). `None` for more than 1 place, or none.
    fn place_of_word(&self, case: &Case, read: Read) -> Option<Place<'a>> {
        let word = case.classname.as_deref()?;
        if case.file.is_some() || !matches!(locator(word, &case.name), Locator::Word) {
            return None;
        }
        let known = self.places_of_word.borrow().get(word).copied();
        let place = match known {
            Some(known) => known?,
            None => {
                let named = self.read_place(word, read);
                let mut known = self.places_of_word.borrow_mut();
                known.insert(word.to_string(), named);
                named?
            }
        };
        let builds = match place {
            Place::Module(file) => self.builds(file, case, read),
            Place::Folder(folder) => {
                let files = self.names.go_tests.get(folder).into_iter().flatten();
                files.copied().any(|file| self.builds(file, case, read))
            }
        };
        builds.then_some(place)
    }

    /// The one place that the readings of a word name: a folder with tests of
    /// Go (`go_field`), or the module of pytest with the word as its stem.
    fn read_place(&self, word: &str, read: Read) -> Option<Place<'a>> {
        let names: &Names<'a> = &self.names;
        let folders = names.go_tests.keys().copied().filter(|folder| {
            let module = self.go_module_of(folder, read);
            go_field(word, folder, module.as_ref()) != Field::Differs
        });
        let module = format!("{word}.py");
        let modules = names.naming().stems.get(word).into_iter().flatten();
        let modules = modules.copied().filter(|f| last_of_path(f) == module);
        let mut named = folders.map(Place::Folder).chain(modules.map(Place::Module));
        let first = named.next()?;
        named.next().is_none().then_some(first)
    }

    /// The word cases of a head that the tag of `id` can keep. `judge` drops
    /// each case of another place, because its field differs: for a tag of Go
    /// in a test file, a word that names 1 other folder, and for a tag of
    /// pytest, a word that is not the last part of its module and class chain.
    /// Each other tag reads the cases of each place.
    fn read_places<'s>(
        &self,
        id: &Identity,
        row: Row,
        grouped: &'s ByTestFile<'a>,
        out: &mut Vec<u32>,
    ) {
        if grouped.places.is_empty() {
            return;
        }
        let names: &Names<'a> = &self.names;
        let of_the_language = of_the_runner(row, id.path);
        let folder = names
            .go_tests
            .get_key_value(folder_of(id.path))
            .filter(|(_, files)| files.contains(&id.path));
        let mut places = Vec::new();
        match (row, folder, &id.pytest) {
            (Row::Go, Some((folder, _)), _) if of_the_language => {
                places.push(Place::Folder(folder));
            }
            (Row::PytestXunit2, _, Some(want)) if of_the_language => {
                let own = names.whole.get(id.path).copied();
                places.extend(own.map(Place::Module));
                let last = want.rsplit('.').next().unwrap_or(want);
                places.extend(grouped.modules_of_word.get(last).copied());
            }
            _ => out.extend(grouped.places.values().flatten()),
        }
        for place in places {
            out.extend(grouped.places.get(&place).into_iter().flatten());
        }
    }

    /// The cases of a head of a class, by the file of the test of each one,
    /// found when a tag first reads the head.
    fn by_test_file(
        &self,
        class: usize,
        base: Option<&str>,
        head: &str,
        read: Read,
    ) -> Rc<ByTestFile<'a>> {
        let key = (class, base.map(str::to_string), head.to_string());
        if let Some(known) = self.heads_by_file.borrow().get(&key) {
            return known.clone();
        }
        let mut out = ByTestFile::default();
        let cases: &'a [Case] = self.cases;
        for &at in self.classes_of_shape[class].head(head, base) {
            let file = self.test_file_at(at, read);
            let case = &cases[at as usize];
            let place = match file {
                Some(_) => None,
                None => self.place_of_word(case, read),
            };
            let Some(place) = place else {
                out.files.entry(file).or_default().push(at);
                continue;
            };
            if let (Place::Module(_), Some(word)) = (place, case.classname.as_deref()) {
                out.modules_of_word.insert(word, place);
            }
            out.places.entry(place).or_default().push(at);
        }
        let out = Rc::new(out);
        self.heads_by_file.borrow_mut().insert(key, out.clone());
        out
    }

    /// The test files whose cases the tag of `id` reads, beside the cases whose
    /// test spec-dna finds in no file: its own file and, for a Go test file, the
    /// test files of its folder, because a folder path names them too.
    fn files_of_a_tag(&self, id: &Identity) -> Vec<&'a str> {
        let names = &self.names;
        let own = names.whole.get(id.path).copied();
        let package = names
            .go_tests
            .get(folder_of(id.path))
            .filter(|files| files.contains(&id.path));
        let mut out: Vec<&'a str> = own
            .into_iter()
            .chain(package.into_iter().flatten().copied())
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The setting that removes a weak link of the test of a tag (design 0.8.1,
    /// part B, section 4): the case is weak only by its locator, the identity of
    /// the test is built and unique, and with the setting the case has a full
    /// locator.
    fn setting_of(
        &self,
        id: &Identity,
        row: Row,
        case: &Case,
        name: &str,
        why: Why,
        read: Read,
    ) -> Option<RunnerSetting> {
        // Another definition builds the test: no setting tells them apart.
        let twin = || {
            id.groups().is_some_and(|c| c.iter().any(|t| t.partial))
                || id.twins.builds(&case.name, name)
        };
        match (row, why) {
            // The cause `by-name` says that the identity is built. Only a title
            // or a title reading is a `classname` that jest-junit or a template
            // of Vitest writes in this row.
            (Row::JestDefaults, Why::ByName)
                if !twin()
                    && case
                        .classname
                        .as_deref()
                        .is_some_and(|cn| is_title(cn, &case.name) || id.titles.contains(cn)) =>
            {
                Some(RunnerSetting::TestPath)
            }
            (Row::Go, Why::NotUnique) if !twin() => {
                self.import_path_setting(id.path, case, id.go.as_ref(), read)
            }
            _ => None,
        }
    }

    /// The import path in place of a word of Go, when the import path of the
    /// package of the tag file names one folder.
    fn import_path_setting(
        &self,
        path: &str,
        case: &Case,
        module: Option<&GoModule>,
        read: Read,
    ) -> Option<RunnerSetting> {
        let word = case
            .classname
            .as_deref()
            .is_some_and(|cn| !cn.contains('/'));
        let import = module?.import(folder_of(path));
        (word && self.go_folders_named(&import, true, read) <= 1)
            .then_some(RunnerSetting::ImportPath)
    }

    /// The same for a case that `case:` names, which has no identity of a
    /// test and so no title reading: a case of the row of the defaults of
    /// jest-junit in a file of a script, whose `classname` is a title, or a word
    /// of Go that 2 folders share.
    fn setting_of_case(
        &self,
        path: &str,
        case: &Case,
        why: Why,
        read: Read,
    ) -> Option<RunnerSetting> {
        if why == Why::NotUnique && path.ends_with(".go") {
            let module = self.go_module(path, read);
            return self.import_path_setting(path, case, module.as_ref(), read);
        }
        let defaults = why == Why::ByName
            && is_script(path)
            && case.file.is_none()
            && row_of(Form::Call, case) == Row::JestDefaults
            && case
                .classname
                .as_deref()
                .is_some_and(|cn| is_title(cn, &case.name));
        defaults.then_some(RunnerSetting::TestPath)
    }

    /// What case `i` is for the identity of the tag: `None` for another test.
    fn judge(
        &self,
        i: usize,
        id: &Identity,
        clashes: &mut Clashes<'a>,
        read: Read,
    ) -> Option<Judged<'a>> {
        #[cfg(test)]
        calls::count(calls::JUDGE);
        let case: &'a Case = &self.cases[i];
        // The file field comes first: it is cheap, and it leaves out most cases
        // of a name that many files have.
        let (row, file) = id.row_and_file(case);
        if file == Field::Differs || !id.names(row, &case.name) {
            return None;
        }
        // Rule 1: a case whose test spec-dna finds in another file is another
        // test, in each row.
        if self.leaves(id, case, read, || self.test_file_at(i as u32, read)) {
            return None;
        }
        let hit = id.hit(row, &case.name);
        let full_name = !id.heads(row).is_empty();
        if full_name && hit.is_none() && !matches!(row, Row::Lines | Row::Unlisted) {
            return None;
        }
        let name = hit.unwrap_or_else(|| {
            let short = without_project(&case.name);
            if id.form == Form::Call && id.lookups.iter().any(|l| l == short) {
                short
            } else {
                &case.name
            }
        });
        let result = if matches!(row, Row::Lines | Row::Unlisted) {
            Err(id.cause_with_no_field())
        } else if !id.built(row) {
            Err(Why::NoIdentity)
        } else if file == Field::Unread || !full_name || row == Row::JestDefaults {
            Err(Why::ByName)
        } else if id.groups().is_some_and(|c| c.iter().any(|t| t.partial))
            || id.twins.builds(&case.name, name)
            || *clashes
                .entry((row, case.file.as_deref(), case.classname.as_deref()))
                .or_insert_with(|| self.ambiguous(id, row, case, read))
        {
            Err(Why::NotUnique)
        } else {
            Ok(match row {
                Row::PytestXunit1 | Row::Phpunit | Row::FileTitles => Fit::File,
                _ => Fit::Classname,
            })
        };
        let mut judged = Judged::new(case, name, result);
        judged.setting = judged
            .why
            .and_then(|why| self.setting_of(id, row, case, name, why, read));
        // Playwright runs one test once for each of its projects. Its title
        // shows the row: the join with ` \u{203a} `, or the prefix of a project.
        judged.repeats = row == Row::PathTitles
            && (name.contains(" \u{203a} ") || name.len() != case.name.len());
        Some(judged)
    }

    /// The tie of a case that `case:` names to the tag file: the field that
    /// ties it, or why it is weak.
    fn tie(&self, file: &TagFile, case: &Case, read: Read) -> Result<Fit, Why> {
        let path = file.path;
        let unique = |n: usize, fit: Fit| {
            if n > 1 { Err(Why::NotUnique) } else { Ok(fit) }
        };
        if let Some(of_case) = &case.file {
            return unique(self.names.files_named(&report_path(of_case)), Fit::File);
        }
        let Some(cn) = case.classname.as_deref().filter(|cn| *cn != case.name) else {
            return Err(Why::ByName);
        };
        if path.ends_with(".rs") {
            let target = self.target(path, read).ok_or(Why::ByName)?;
            let cargo = self.cargo_package(path, read);
            let (package, part) = binary_id(cn);
            let named = match &cargo {
                Some(name) => name == package,
                None => matches!(target.part, Part::Test(_)),
            };
            if !named || part_field(&target, part.as_ref(), cargo.as_deref()) != Field::Same {
                return Err(Why::ByName);
            }
            return unique(
                self.crates_named(&target, cargo.as_deref(), read),
                Fit::Classname,
            );
        }
        if path.ends_with(".go") {
            let module = self.go_module(path, read);
            if go_field(cn, folder_of(path), module.as_ref()) != Field::Same {
                return Err(Why::ByName);
            }
            return unique(
                self.go_folders_named(cn, module.is_some(), read),
                Fit::Classname,
            );
        }
        if cn.contains("::") {
            return Err(Why::ByName);
        }
        if cn.contains('/') {
            let cn = report_path(cn);
            return if same_file(&cn, path) {
                unique(self.names.files_named(&cn), Fit::Classname)
            } else {
                Err(Why::ByName)
            };
        }
        let cn = cn.replace(['$', '+', '\\'], ".");
        let own = dotted(path);
        if ends_in_segments(&own, &cn) {
            return unique(self.names.dotted_named(path, &cn), Fit::Classname);
        }
        // The classes after the module or the package must be classes of the
        // tag file.
        let mut stem = cn.as_str();
        let mut top = None;
        while let Some((head, last)) = stem.rsplit_once('.') {
            if !file.classes.contains(last) {
                break;
            }
            (stem, top) = (head, Some(last));
        }
        let Some(top) = top else {
            return Err(Why::ByName);
        };
        if ends_in_segments(&own, stem) {
            unique(self.names.dotted_named(path, stem), Fit::Classname)
        } else if file.package.as_deref() == Some(stem) {
            unique(
                self.names.dotted_named(path, &format!("{stem}.{top}")),
                Fit::Classname,
            )
        } else {
            Err(Why::ByName)
        }
    }

    /// The cases that `case:` names: the cases with this whole name. A case
    /// with the `file` of another file is another test. Each other case is in
    /// the set, and it is own only when a full field ties it to the tag file.
    fn named(
        &self,
        path: &str,
        lines: &[&str],
        tag: usize,
        value: &str,
        read: Read,
    ) -> Vec<Judged<'a>> {
        let file = TagFile {
            path,
            classes: lines
                .iter()
                .filter_map(|l| group_title(l.trim()).flatten())
                .filter(|t| t.kind == GroupKind::Class)
                .map(|t| t.text)
                .collect(),
            package: package_line(lines),
        };
        let own_classes: HashSet<String> = if is_indexed(path) {
            Declared::read(path, &lines.join("\n"))
                .classes
                .into_iter()
                .map(|(name, _)| name)
                .collect()
        } else {
            HashSet::new()
        };
        // A `classname` to the answer of the class index, read once for each.
        let mut declared: HashMap<&str, bool> = HashMap::new();
        let mut tie = |c: &'a Case| {
            let fit = self.tie(&file, c, read)?;
            let twin = is_indexed(path)
                && c.file.is_none()
                && c.classname.as_deref().is_some_and(|cn| {
                    *declared
                        .entry(cn)
                        .or_insert_with(|| self.classname_elsewhere(path, &own_classes, cn, read))
                });
            if twin { Err(Why::NotUnique) } else { Ok(fit) }
        };
        // A wildcard has no key in the index, so it reads each case in the order
        // of the reports. A name is an exact key.
        let by_name: Vec<&Case> = match wildcard(value) {
            Some(prefix) => self
                .cases
                .iter()
                .filter(|c| c.name.starts_with(prefix))
                .collect(),
            None => self
                .lookup(value)
                .iter()
                .map(|i| &self.cases[*i as usize])
                .filter(|c| c.name == value)
                .collect(),
        };
        let mut out: Vec<Judged> = by_name
            .into_iter()
            .filter(|c| {
                c.file
                    .as_deref()
                    .is_none_or(|f| same_file(&report_path(f), path))
            })
            .map(|c| {
                let mut judged = Judged::new(c, &c.name, tie(c));
                judged.setting = judged
                    .why
                    .and_then(|why| self.setting_of_case(path, c, why, read));
                // The projects of Playwright run one test more than once.
                judged.repeats =
                    judged.own.is_some() && c.file.is_none() && c.name.contains(" \u{203a} ");
                judged
            })
            .collect();
        // A name does not tell 2 own cases of 2 identities apart. The names of a
        // wildcard are told apart by the name: the cases of one name only.
        let mut own: HashMap<&str, HashSet<_>> = HashMap::new();
        for j in out.iter().filter(|j| j.own.is_some()) {
            own.entry(j.name).or_default().insert(j.key());
        }
        for j in out.iter_mut().filter(|j| j.own.is_some()) {
            if own.get(j.name).is_some_and(|keys| keys.len() > 1) {
                j.own = None;
                j.why = Some(Why::NotUnique);
            }
        }
        // A wildcard can bind the case of another test of the tag file: a case
        // with the whole name of another literal test is weak.
        if wildcard(value).is_some() && out.iter().any(|j| j.own.is_some()) {
            let facts = self.facts(path, lines);
            let others = other_names(lines, facts.all_names(lines), tag);
            for j in out.iter_mut().filter(|j| j.own.is_some()) {
                if others.as_ref().is_some_and(|o| o.claims(j.name)) {
                    j.own = None;
                    j.why = Some(Why::NotUnique);
                    j.setting = self.setting_of_case(path, j.case, Why::NotUnique, read);
                }
            }
        }
        out
    }

    /// The class lines and the import lines of the test files of a language,
    /// read once, the first time a tag needs them. At a bound the read stops,
    /// and the table is full.
    fn second_table(&self, lang: Lang, read: Read) -> &SecondTable<'a> {
        self.second_tables[lang as usize].get_or_init(|| {
            let paths: &'a [String] = self.paths;
            let mut out = SecondTable::default();
            let of_the_language = paths
                .iter()
                .filter(|p| lang_of(p) == Some(lang) && self.tests.is_none_or(|t| t.contains(*p)));
            for path in of_the_language {
                if out.full {
                    break;
                }
                // Not `text`: the read keeps no text of a file.
                let Some(text) = read(path) else {
                    continue;
                };
                #[cfg(test)]
                calls::count(calls::HEADER_FILES);
                let lines: Vec<&str> = text.lines().collect();
                out.add(path, header_lines(lang, path, &lines));
            }
            out
        })
    }

    /// The second names of the test of `id` (design 0.8.1, part B, sections
    /// 8.13 and 8.14). A class that defines the test is no second name, and no
    /// class below it is one through it (R1).
    fn second_names(&self, id: &Identity, lang: Lang, read: Read) -> Rc<SecondNames<'a>> {
        let chain: Vec<&str> = id
            .groups()
            .unwrap_or_default()
            .iter()
            .filter(|t| t.kind == GroupKind::Class)
            .map(|t| t.text.as_str())
            .collect();
        let of_chain = chain.join(".");
        let test = id.test.name.as_str();
        let types = id.parameters.as_deref().map(types_of);
        let key = [
            id.path.to_string(),
            of_chain.clone(),
            test.to_string(),
            types.clone().unwrap_or_else(|| "?".to_string()),
        ];
        if let Some(known) = self.second_names.borrow().get(&key) {
            return known.clone();
        }
        let mut out = SecondNames::default();
        if id.groups().is_some() && (lang == Lang::Python || !chain.is_empty()) {
            let table = self.second_table(lang, read);
            out.full = table.full;
            let texts = &table.texts;
            // The classes of the test, and true where only an overload of the
            // test stands: a case then counts by its tail.
            let mut classes: HashMap<&str, bool> = HashMap::new();
            let mut next: Vec<(&str, bool)> = Vec::new();
            if let Some(&own) = chain.last() {
                classes.insert(own, false);
                next.push((own, false));
            }
            // A class line to the best flag that reached it, so a cycle ends.
            let mut seen: HashMap<u32, bool> = HashMap::new();
            let mut wanted: Vec<(String, bool)> = Vec::new();
            let mut starts: Vec<(u32, bool)> =
                table.each_base.iter().map(|&at| (at, false)).collect();
            loop {
                for (at, inherited) in starts.drain(..) {
                    let class = &table.classes[at as usize];
                    let file = table.files[class.file as usize];
                    let class_chain = texts.get(class.chain);
                    if file == id.path && class_chain == of_chain {
                        continue;
                    }
                    let mut defined = class
                        .defines
                        .iter()
                        .filter(|(name, _)| texts.get(*name) == test)
                        .peekable();
                    let overload = if defined.peek().is_none() {
                        false
                    } else if lang != Lang::Jvm {
                        continue;
                    } else if let Some(tagged) = &types {
                        if defined.any(|(_, t)| t.is_some_and(|t| texts.get(t) == tagged)) {
                            continue;
                        }
                        true
                    } else {
                        // The types of the tagged method are not read, so the
                        // class stays a second name.
                        false
                    };
                    let flag = inherited || overload;
                    if seen.get(&at).is_some_and(|&before| !before || flag) {
                        continue;
                    }
                    seen.insert(at, flag);
                    out.files.push(file);
                    match lang {
                        Lang::Python => {
                            wanted.push((format!("{}.{class_chain}", dotted(file)), flag));
                        }
                        Lang::Jvm => wanted.push((
                            match class.package {
                                Some(package) => {
                                    format!("{}.{class_chain}", texts.get(package))
                                }
                                None => class_chain.to_string(),
                            },
                            flag,
                        )),
                        Lang::Php => out.php.push((file, class_chain.to_string())),
                    }
                    let own_name = class_chain.rsplit('.').next().unwrap_or(class_chain);
                    if classes.get(own_name).is_none_or(|&before| before && !flag) {
                        classes.insert(own_name, flag);
                        next.push((own_name, flag));
                    }
                }
                let Some((base, flag)) = next.pop() else {
                    break;
                };
                if let Some(base) = texts.ids.get(base) {
                    let derived = table.derived.get(base).into_iter().flatten();
                    starts.extend(derived.map(|&at| (at, flag)));
                }
            }
            if lang == Lang::Python {
                let stem = base_name(id.path).trim_end_matches(".py");
                let imports = texts.ids.get(stem).and_then(|stem| table.imports.get(stem));
                for import in imports.into_iter().flatten() {
                    let file = table.files[import.file as usize];
                    let exists = |path: &str| self.names.whole.contains(path);
                    let module = texts.get(import.module);
                    if file == id.path || !imports_the_file(module, file, id.path, &exists) {
                        continue;
                    }
                    out.files.push(file);
                    // A later binding of the module level replaces a name of
                    // `*` (R2.2).
                    let rebound = |name: &str| {
                        let bound = table.bindings.get(&import.file);
                        bound
                            .zip(texts.ids.get(name))
                            .and_then(|(bound, name)| bound.get(name))
                            .is_some_and(|&last| last > import.order)
                    };
                    let module = dotted(file);
                    let name = texts.get(import.name);
                    if chain.is_empty() {
                        if name == test || name == "*" && !rebound(test) {
                            wanted.push((module, false));
                        }
                    } else if name == "*" {
                        for (class, &flag) in &classes {
                            if !rebound(class) {
                                wanted.push((format!("{module}.{class}"), flag));
                            }
                        }
                        if !rebound(chain[0]) {
                            wanted.push((format!("{module}.{of_chain}"), false));
                        }
                    } else if let Some(&flag) = classes.get(name) {
                        wanted.push((format!("{module}.{name}"), flag));
                    }
                }
            }
            for (full, flag) in wanted {
                if lang == Lang::Python {
                    let ends = full.match_indices('.').map(|(i, _)| &full[i + 1..]);
                    for end in std::iter::once(full.as_str()).chain(ends) {
                        let known = out.ends.entry(end.to_string()).or_insert(flag);
                        *known &= flag;
                    }
                }
                out.add(full, flag);
            }
        }
        let out = Rc::new(out);
        self.second_names.borrow_mut().insert(key, out.clone());
        out
    }

    /// True if a case is a case of one of these second names: the name of the
    /// test with a row tail, the `classname`, and where only an overload
    /// stands, the tail of the parameters of the tagged method.
    fn of_these_names(&self, id: &Identity, names: &SecondNames, lang: Lang, case: &Case) -> bool {
        let Some(tail) = row_tail(lang, id.path, &id.test.name, case) else {
            return false;
        };
        names.holds(lang, case).is_some_and(|overload| {
            !overload
                || id
                    .parameters
                    .as_deref()
                    .is_none_or(|tagged| has_the_parameter_tail(id.path, tagged, &tail))
        })
    }

    /// True if a case is a case of a second name of the test of `id`.
    fn is_second_name(&self, id: &Identity, case: &Case, read: Read) -> bool {
        lang_of(id.path).is_some_and(|lang| {
            row_tail(lang, id.path, &id.test.name, case).is_some()
                && self.of_these_names(id, &self.second_names(id, lang, read), lang, case)
        })
    }

    /// The cases that did not pass with the name `test`, keyed once for each
    /// name by their `classname` and by each end of it at a `.` (R5).
    fn head_cases(&self, test: &str, read: Read) -> Rc<HeadCases> {
        if let Some(known) = self.second_heads.borrow().get(test) {
            return known.clone();
        }
        let classes = &self.unpassed(read).classes;
        let mut all: Vec<u32> = classes
            .iter()
            .flat_map(|class| [class.heads.get(test), class.segments.get(test)])
            .flatten()
            .copied()
            .collect();
        all.sort_unstable();
        all.dedup();
        let mut out = HeadCases::default();
        for &i in &all {
            #[cfg(test)]
            calls::count(calls::SECOND_CASES);
            let Some(cn) = self.cases[i as usize].classname.as_deref() else {
                continue;
            };
            let cn = cn.replace(['$', '+', '\\'], ".");
            for (at, _) in cn.match_indices('.').take(NESTED_CLASSES) {
                out.ends
                    .entry(cn[at + 1..].to_string())
                    .or_default()
                    .push(i);
            }
            out.full.entry(cn).or_default().push(i);
        }
        out.all = all;
        let out = Rc::new(out);
        self.second_heads
            .borrow_mut()
            .insert(test.to_string(), out.clone());
        out
    }

    /// The first failed case of a second name of the test of `id` (section
    /// 8.13, item 6). The second names come first: with none, the tag reads no
    /// case. Else it looks up each second name among the cases of the name of
    /// its test (R5).
    fn second_failed(&self, id: &Identity, read: Read) -> Option<&'a Case> {
        self.second_failed_cases(id, read, false).into_iter().next()
    }

    /// The failed cases of a second name of the test of `id`: the first one, or
    /// with `all` each one (SD624 needs the file of each).
    fn second_failed_cases(&self, id: &Identity, read: Read, all: bool) -> Vec<&'a Case> {
        let Some(lang) = lang_of(id.path) else {
            return Vec::new();
        };
        if matches!(id.form, Form::Call | Form::Fn | Form::Func) {
            return Vec::new();
        }
        let names = self.second_names(id, lang, read);
        if names.is_empty() {
            return Vec::new();
        }
        let cases: &'a [Case] = self.cases;
        let of_head = self.head_cases(&id.test.name, read);
        let mut found: Vec<u32> = Vec::new();
        let mut look = |map: &HashMap<String, Vec<u32>>, key: &str| {
            found.extend(map.get(key).into_iter().flatten());
        };
        for full in names.classnames.keys() {
            look(&of_head.full, full);
            if lang == Lang::Python {
                look(&of_head.ends, full);
            }
        }
        if lang == Lang::Python {
            for end in names.ends.keys() {
                look(&of_head.full, end);
            }
        }
        for (_, chain) in &names.php {
            look(&of_head.full, chain);
            look(&of_head.ends, chain);
        }
        if names.full {
            found.extend(&of_head.all);
        }
        found.sort_unstable();
        found.dedup();
        let mut out = Vec::new();
        for case in found.into_iter().map(|i| &cases[i as usize]) {
            if case.outcome == Outcome::Fail
                && (self.of_these_names(id, &names, lang, case)
                    // A full table: each case of the name under another
                    // `classname` than that of the test counts (R6.3).
                    || names.full
                        && row_tail(lang, id.path, &id.test.name, case).is_some()
                        && id.row_and_file(case).1 != Field::Same)
            {
                out.push(case);
                if !all {
                    break;
                }
            }
        }
        out
    }

    /// The cases that did not pass, read once.
    fn unpassed(&self, read: Read) -> &Unpassed<'a> {
        self.unpassed.get_or_init(|| {
            let cases: &'a [Case] = self.cases;
            let mut out = Unpassed::default();
            for (i, c) in cases.iter().enumerate() {
                if c.outcome == Outcome::Pass {
                    continue;
                }
                let i = i as u32;
                add_to_classes(&mut out.classes, i, c, None);
                out.squeezed.add(letters_and_digits(&c.name).as_str(), i);
                if let Some(cn) = c.classname.as_deref() {
                    out.titled.add(cn, i);
                    out.titled.add(format!("{cn} {}", c.name).as_str(), i);
                }
                match file_base(c) {
                    Some(base) => out.of_file.entry(base).or_default().push(i),
                    None => {
                        for &file in self.named_files(c, read).iter() {
                            out.named.entry(file).or_default().push(i);
                        }
                    }
                }
            }
            out
        })
    }

    /// The lists of the cases that can count for the test of `id` beside a weak
    /// pass, each in the order of the reports. A case counts only when its head
    /// is a built head, when its `file` or its locator names the tag file, when
    /// its `classname` gives the full title of the test, or when its row is one
    /// where the name form is enough. `counts_beside` decides each case.
    fn lists_beside<'s>(&'s self, id: &'s Identity, read: Read) -> Vec<&'s [u32]> {
        let unpassed = self.unpassed(read);
        let mut heads: Vec<&str> = id.heads.iter().flatten().map(String::as_str).collect();
        heads.sort_unstable();
        heads.dedup();
        let name = id.test.name.as_str();
        let mut wide = vec![name, last_segment(name)];
        if id.test.call {
            wide.extend(name_keys(name));
        }
        wide.extend(id.lookups.iter().map(String::as_str));
        wide.extend(&heads);
        let mut out = Vec::new();
        for class in &unpassed.classes {
            let row = row_of(id.form, &self.cases[class.first as usize]);
            // A script title of a call takes the row of the defaults of
            // jest-junit (`row_and_file`).
            let other = (row == Row::PathTitles).then_some(Row::JestDefaults);
            let name_form = [Some(row), other]
                .into_iter()
                .flatten()
                .any(|row| matches!(row, Row::Lines | Row::Unlisted) || id.heads(row).is_empty());
            let keys = if name_form { &wide } else { &heads };
            for &key in keys {
                out.push(class.heads.get(key));
                if name_form {
                    out.push(class.segments.get(key));
                }
            }
        }
        let tag_file = [
            unpassed.of_file.get(base_name(id.path)),
            unpassed.named.get(id.path),
        ];
        out.extend(tag_file.into_iter().flatten().map(Vec::as_slice));
        if id.form == Form::Call {
            let full_titles = id.heads(Row::JestDefaults).iter();
            out.extend(full_titles.map(|title| unpassed.titled.get(title.as_str())));
        }
        if let Some(key) = id.separator_key() {
            out.push(unpassed.squeezed.get(key.as_str()));
        }
        out
    }

    /// The lists of the cases with the name of a `case:` that did not pass.
    fn lists_of_value<'s>(&'s self, value: &str, read: Read) -> Vec<&'s [u32]> {
        let classes = &self.unpassed(read).classes;
        classes
            .iter()
            .flat_map(|class| [class.heads.get(value), class.segments.get(value)])
            .collect()
    }

    /// The case that decides beside a weak pass (design 0.8.1, part B, section
    /// 8.11): the first failed case of the `lists` that counts, else the first
    /// skipped one, also one that left the set.
    fn beside(&self, lists: Vec<&[u32]>, counts: impl Fn(&Case) -> bool) -> Option<&'a Case> {
        let cases: &'a [Case] = self.cases;
        let (mut failed, mut skipped) = (u32::MAX, u32::MAX);
        for list in lists {
            for &i in list {
                if i >= failed {
                    break;
                }
                let case = &cases[i as usize];
                // A skipped case after the first one decides nothing.
                if case.outcome == Outcome::Skip && i >= skipped || !counts(case) {
                    continue;
                }
                if case.outcome == Outcome::Fail {
                    failed = i;
                    break;
                }
                skipped = i;
            }
        }
        let first = [failed, skipped].into_iter().find(|&i| i != u32::MAX);
        first.map(|i| &cases[i as usize])
    }

    /// True if a case counts for the test of `id` beside a weak pass (section
    /// 8.11): its name has a name form of the test, and its head is a built head
    /// of the test in the row of the case. The name form is enough where the row
    /// reads no field or holds no full name, where the `file` or the locator of
    /// the case names the tag file, and where its `classname` gives the full
    /// title of the test.
    fn counts_beside(&self, id: &Identity, case: &Case, read: Read) -> bool {
        #[cfg(test)]
        calls::count(calls::BESIDE);
        if id.has_another_separator(&case.name) {
            return true;
        }
        let (row, _) = id.row_and_file(case);
        if !id.names(row, &case.name) {
            return false;
        }
        matches!(row, Row::Lines | Row::Unlisted)
            || id.heads(row).is_empty()
            || id.hit(row, &case.name).is_some()
            || id.is_full_title_of(case)
            || match &case.file {
                Some(file) => same_file(&report_path(file), id.path),
                None => self.named_files(case, read).contains(&id.path),
            }
    }

    /// The cases that the tag of `id` reads, in the order of the reports. Each
    /// other case is another test by its name or its `file`. `Identity::names`
    /// and `judge` decide on each one.
    ///
    /// For a class whose row has a full name, the tag reads the head map with
    /// each built head: a case with no such head is another test. For each other
    /// class, it reads both maps (`read_wide`). In a class of cases with a
    /// `file`, it reads the base name of its file only. Where the judgment of a
    /// class does not depend on the tag file (`Class::summed`), the tag adds the
    /// summary of its signature, with the cause of its identity, and judges the
    /// other cases only. With no `summed`, it judges each case that it reads.
    fn candidates(
        &self,
        id: &Identity,
        summed: bool,
        read: Read,
    ) -> (Vec<usize>, Vec<(Rc<Summary<'a>>, Why)>) {
        let mut out: Vec<u32> = Vec::new();
        let mut summaries = Vec::new();
        // Rule 1 never leaves out a case whose `classname` is a title reading, so
        // a tag with a title reading that reads as a full locator reads each
        // case of its heads.
        let own_files = id
            .titles
            .iter()
            .all(|t| matches!(locator(t, ""), Locator::Word | Locator::Title))
            .then(|| self.files_of_a_tag(id));
        for (at, class) in self.classes_of_shape.iter().enumerate() {
            let first = &self.cases[class.first as usize];
            let row = row_of(id.form, first);
            let bases: Vec<Option<&str>> = if class.bases.is_empty() {
                vec![None]
            } else {
                vec![Some(base_name(id.path))]
            };
            // A title that is a path takes the row of the defaults of
            // jest-junit (`row_and_file`), so a shape of the row of Vitest also
            // reads the heads of that row.
            let mut heads: Vec<&String> = id.heads(row).iter().collect();
            if row == Row::PathTitles {
                let more = id.heads(Row::JestDefaults);
                heads.extend(more.iter().filter(|h| !id.heads(row).contains(h)));
            }
            if summed && heads.is_empty() && class.summed(row, first) {
                let summary = self.summary(id, at, read);
                out.extend_from_slice(&summary.rest);
                // A name to look up can find a case that the signature does not
                // read, such as a full title of this tag.
                let name = id.test.name.as_str();
                for key in &id.lookups {
                    if key == name || key == last_segment(name) {
                        continue;
                    }
                    out.extend(
                        class
                            .wide(key, None)
                            .filter(|i| summary.covered.binary_search(i).is_err()),
                    );
                }
                if summary.worst.cases > 0 {
                    summaries.push((summary, id.cause_of_summary(row)));
                }
                continue;
            }
            for base in bases {
                if heads.is_empty() {
                    self.read_wide(class, base, &id.test, &id.lookups, &mut out);
                    continue;
                }
                for &head in &heads {
                    let cases = class.head(head, base);
                    // A case whose test is in another file leaves each tag by
                    // its `file` or by rule 1, so the tag does not read it.
                    let Some(own) = own_files.as_ref().filter(|_| cases.len() > 1) else {
                        out.extend_from_slice(cases);
                        continue;
                    };
                    let by_file = self.by_test_file(at, base, head, read);
                    let files = std::iter::once(None).chain(own.iter().copied().map(Some));
                    for file in files {
                        out.extend(by_file.files.get(&file).into_iter().flatten());
                    }
                    self.read_places(id, row, &by_file, &mut out);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        (out.into_iter().map(|i| i as usize).collect(), summaries)
    }

    /// The summary of a class for the signature of the test of `id`, built for
    /// the first tag of the signature.
    fn summary(&self, id: &Identity, class: usize, read: Read) -> Rc<Summary<'a>> {
        let signature = Signature {
            name: id.test.name.clone(),
            form: id.form,
            call: id.test.call,
            bt: id.test.bt,
            recv: id.test.recv.clone(),
            funcs: id.funcs.clone(),
            class,
        };
        if let Some(known) = self.summaries.borrow().get(&signature) {
            return known.clone();
        }
        let mut found = Vec::new();
        self.read_wide(
            &self.classes_of_shape[class],
            None,
            &id.test,
            &[],
            &mut found,
        );
        found.sort_unstable();
        found.dedup();
        let mut covered = Vec::new();
        let mut rest = Vec::new();
        let mut clashes = Clashes::new();
        for i in found {
            let name = self.cases[i as usize].name.as_str();
            if without_project(name) != name || !id.named_by_signature(name) {
                rest.push(i);
            } else if self.judge(i as usize, id, &mut clashes, read).is_some() {
                covered.push(i);
            }
        }
        // The cases of one identity side by side, in the order of the reports:
        // one `classname` and one name, because no case has a `file`.
        let mut same = covered.clone();
        let key = |i: u32| {
            let case: &'a Case = &self.cases[i as usize];
            (case.name.as_str(), case.classname.as_deref())
        };
        same.sort_unstable_by(|a, b| key(*a).cmp(&key(*b)).then(a.cmp(b)));
        let mut worst = Worst::default();
        for runs in same.chunk_by(|a, b| key(*a) == key(*b)) {
            let cases: Vec<Run<'a>> = runs
                .iter()
                .map(|i| (&self.cases[*i as usize], false, false))
                .collect();
            worst.add(Worst::identity(runs[0], &cases));
        }
        let out = Rc::new(Summary {
            covered,
            worst,
            rest,
            twins: OnceCell::new(),
            passed: OnceCell::new(),
        });
        self.summaries.borrow_mut().insert(signature, out.clone());
        out
    }

    /// The failed cases of a summary and their twins, built on the first call.
    fn twins_of<'s>(&self, summary: &'s Summary<'a>) -> &'s SummaryTwins<'a> {
        summary.twins.get_or_init(|| {
            let cases: &'a [Case] = self.cases;
            let key = |i: u32| {
                let c = &cases[i as usize];
                (c.name.as_str(), c.report.as_str())
            };
            let mut out = SummaryTwins {
                any_failed: false,
                lone: Vec::new(),
                by_key: HashMap::new(),
            };
            let mut failed = Vec::new();
            for &i in &summary.covered {
                if cases[i as usize].outcome == Outcome::Fail {
                    failed.push(i);
                } else {
                    out.by_key.entry(key(i)).or_default().push(i);
                }
            }
            out.any_failed = !failed.is_empty();
            out.lone = failed
                .into_iter()
                .filter(|&i| {
                    !out.by_key.get(&key(i)).is_some_and(|twins| {
                        twins
                            .iter()
                            .any(|&t| same_place(&cases[i as usize], &cases[t as usize]))
                    })
                })
                .collect();
            out
        })
    }

    /// True if a case of a summary has the identity of a judged case: then the
    /// totals do not add up, and the tag judges its whole set.
    fn in_a_summary(&self, set: &[(u32, Judged)], summaries: &[(Rc<Summary>, Why)]) -> bool {
        if summaries.is_empty() {
            return false;
        }
        set.iter().any(|(_, j)| {
            j.case.file.is_none()
                && self.lookup(j.name).iter().any(|i| {
                    let case = &self.cases[*i as usize];
                    case.name == j.name
                        && case.classname == j.case.classname
                        && summaries
                            .iter()
                            .any(|(s, _)| s.covered.binary_search(i).is_ok())
                })
        })
    }

    /// The cases of a class that can name a test, for a row with no full name:
    /// the cases with its name, its last segment or a name to look up and, for a
    /// title, the bucket of its last word with the cases that end with it, as a
    /// whole or before the parameters of a name in backticks.
    fn read_wide(
        &self,
        class: &Class,
        base: Option<&str>,
        test: &TestName,
        lookups: &[String],
        out: &mut Vec<u32>,
    ) {
        let name = test.name.as_str();
        let whole = [name, last_segment(name)];
        let ends = |case: u32| {
            let case = &self.cases[case as usize].name;
            case.ends_with(name) || test.bt && tail_variants(case).iter().any(|v| v.ends_with(name))
        };
        for key in whole.into_iter().chain(lookups.iter().map(String::as_str)) {
            out.extend(class.wide(key, base));
        }
        if test.call {
            for key in name_keys(name).into_iter().filter(|k| !whole.contains(k)) {
                out.extend(class.wide(key, base).filter(|i| ends(*i)));
            }
        }
    }

    /// The wide read of each class and each base name, with no name to look up.
    #[cfg(test)]
    fn named_by(&self, test: &TestName) -> Vec<usize> {
        let mut out = Vec::new();
        for class in &self.classes_of_shape {
            let bases: Vec<Option<&str>> = if class.bases.is_empty() {
                vec![None]
            } else {
                class.bases.iter().copied().map(Some).collect()
            };
            for base in bases {
                self.read_wide(class, base, test, &[], &mut out);
            }
        }
        out.sort_unstable();
        out.dedup();
        out.into_iter().map(|i| i as usize).collect()
    }

    /// The identity of the test that `scan` found under a tag.
    fn identity<'p>(
        &self,
        path: &'p str,
        lines: &'p [&'p str],
        scan: &Scan<'p>,
        test: TestName,
        read: Read,
    ) -> Identity<'p> {
        let form = form_of(&test, &scan.text);
        let plain = !test.call || test.bt || plain_call(&scan.text, &test.name);
        let facts = self.facts(path, lines);
        let mut identity = self.built_identity(
            path,
            lines,
            (scan.line, scan.first),
            (form, plain),
            test,
            read,
        );
        let folder = (form == Form::Func).then(|| self.go_folder(path, lines, read));
        identity.twins = identity.build_twins(&facts, lines, scan.line, folder.as_deref());
        if lang_of(path) == Some(Lang::Jvm) {
            identity.parameters = method_line(Lang::Jvm, path, lines, scan.line)
                .filter(|(name, _)| *name == identity.test.name)
                .and_then(|(_, inner)| parameters(path, &inner));
        }
        identity
    }

    /// The identity of a definition of the file `path`, with no twins. `at` is
    /// the line of the definition and the first line of its items, and `shape` is
    /// its form and true for a plain title.
    fn built_identity<'p>(
        &self,
        path: &'p str,
        lines: &[&str],
        at: (usize, usize),
        shape: (Form, bool),
        test: TestName,
        read: Read,
    ) -> Identity<'p> {
        let ((line, first), (form, plain)) = (at, shape);
        let facts = self.facts(path, lines);
        let chain = facts.chain(lines, line);
        let method = form == Form::Method;
        let package = if method {
            package_of(lines, chain.as_deref())
        } else {
            Package::Absent
        };
        let display = if method {
            display_name(lines, first, line)
        } else {
            None
        };
        let folder = (form == Form::Func).then(|| self.go_folder(path, lines, read));
        // The function that runs a suite is in the test files of the folder.
        let funcs = test
            .recv
            .as_ref()
            .zip(folder.as_deref())
            .map(|(ty, folder)| folder.suites.funcs(ty, &test.name))
            .unwrap_or_default();
        let rust = form == Form::Fn && path.ends_with(".rs");
        let target = rust.then(|| self.target(path, read)).flatten();
        let cargo = rust.then(|| self.cargo_package(path, read)).flatten();
        let go = (form == Form::Func && path.ends_with(".go"))
            .then(|| self.go_module(path, read))
            .flatten();
        let mut identity = Identity {
            parameters: None,
            path,
            pytest: None,
            plain,
            form,
            chain,
            funcs,
            package,
            display,
            target,
            cargo,
            go,
            heads: Default::default(),
            lookups: Vec::new(),
            titles: HashSet::new(),
            twins: Twins::default(),
            test,
        };
        identity.pytest = identity.classes().map(|classes| {
            let module = dotted(path);
            if classes.is_empty() {
                module
            } else {
                format!("{module}.{classes}")
            }
        });
        identity.heads = Row::ALL.map(|row| identity.build_heads(row));
        identity.lookups = identity.build_lookups();
        identity.titles = identity.title_readings();
        identity
    }

    /// Binds one tag to the cases of the reports. `lines` are the lines of the
    /// test file, and `tag` is the index of the line of the tag. With `case`,
    /// the tag binds to the cases that have this name. Else it binds to the test
    /// under it (design 0.8.1, D82). It also gives the bind: the test, the fit,
    /// the strength and the reason for no case. It reads no other file.
    #[cfg(test)]
    pub fn bind(
        &self,
        path: &str,
        lines: &[&str],
        tag: usize,
        case: Option<&str>,
    ) -> (Proof, Bind) {
        self.bind_with(path, lines, tag, case, &|_| None)
    }

    /// Like `bind`. `read` gives the text of another file that the bind reads:
    /// a manifest, a root file of a crate, or a `_test.go` file of the folder.
    ///
    /// The rule: a case that names the test is another test only when its
    /// `file` names another file, when a field differs that the report and the
    /// built identity both hold in full, or when spec-dna finds its test in
    /// another file (`leaves_by_locator`). It is an own case when each field is
    /// equal and the identity is unique. Each other case stays in the set as a
    /// weak link. No case leaves the set because another case fits better.
    pub fn bind_with(
        &self,
        path: &str,
        lines: &[&str],
        tag: usize,
        case: Option<&str>,
        read: &dyn Fn(&str) -> Option<String>,
    ) -> (Proof, Bind) {
        let mut bind = Bind::default();
        let mut ident: Option<Identity> = None;
        let mut summaries: Vec<(Rc<Summary>, Why)> = Vec::new();
        let set: Vec<(u32, Judged)> = match case {
            Some("") => {
                // A broken `case:` binds no case, and not the test under the tag.
                bind.by = By::Case;
                return (Proof::Unbound, bind.unbound(Reason::NoCase));
            }
            Some(name) => {
                bind.by = By::Case;
                bind.test = Some(name.to_string());
                let set = self.named(path, lines, tag, name, read);
                if set.is_empty() && wildcard(name).is_none() {
                    bind.near = self.near(name);
                }
                // The set is in the order of the reports.
                (0..).zip(set).collect()
            }
            None => {
                let scan = if tag < lines.len() {
                    under_tag_line(lines, tag)
                } else {
                    Scan::none(tag)
                };
                match scan.under.clone() {
                    Under::NoTest(line) => {
                        bind.line = line;
                        return (Proof::Unbound, bind.unbound(Reason::NoTest));
                    }
                    Under::Group => {
                        bind.group = Some(group_head(&scan.text));
                        return (Proof::Unbound, bind.unbound(Reason::Group));
                    }
                    Under::Template(name) => {
                        bind.test = (!name.is_empty()).then_some(name);
                        return (Proof::Unbound, bind.unbound(Reason::Template));
                    }
                    Under::Test(test) => {
                        bind.test = Some(test.name.clone());
                        let id = self.identity(path, lines, &scan, test, read);
                        let mut clashes = Clashes::new();
                        let mut judge = |(cases, found): (Vec<usize>, Vec<_>)| {
                            let set: Vec<(u32, Judged)> = cases
                                .into_iter()
                                .filter_map(|i| {
                                    let judged = self.judge(i, &id, &mut clashes, read)?;
                                    Some((i as u32, judged))
                                })
                                .collect();
                            (set, found)
                        };
                        let (mut set, found) = judge(self.candidates(&id, true, read));
                        summaries = found;
                        if self.in_a_summary(&set, &summaries) {
                            (set, summaries) = judge(self.candidates(&id, false, read));
                        }
                        ident = Some(id);
                        set
                    }
                }
            }
        };
        if set.is_empty() && summaries.is_empty() {
            // A case with a long name has not each key of its name.
            let long = ident.as_ref().is_some_and(|id| {
                name_keys(&id.test.name).iter().any(|key| {
                    self.long.get(key).iter().any(|&i| {
                        let c = &self.cases[i as usize];
                        c.name.contains(id.test.name.as_str())
                            && id.row_and_file(c).1 != Field::Differs
                    })
                })
            });
            let reason = if long {
                Reason::LongName
            } else {
                Reason::NoCase
            };
            return (Proof::Unbound, bind.unbound(reason));
        }
        let mut worst = worst_of(&set);
        for (summary, _) in &summaries {
            worst.add(summary.worst);
        }
        bind.cases = worst.cases;
        bind.places.passed = Passed {
            own: set
                .iter()
                .map(|(_, j)| j.case)
                .filter(|c| c.outcome == Outcome::Pass)
                .map(|c| self.index_of(c))
                .collect(),
            shared: summaries
                .iter()
                .map(|(s, _)| s.passed(self.cases))
                .collect(),
        };
        let owned = |fit: Fit| set.iter().any(|(_, j)| j.own == Some(fit));
        bind.fit = Some(if owned(Fit::File) {
            Fit::File
        } else if owned(Fit::Classname) {
            Fit::Classname
        } else {
            Fit::Name
        });
        // The worst cause of the weak links: SD621 names it.
        bind.why = [Why::NoIdentity, Why::NotUnique, Why::ByName]
            .into_iter()
            .find(|why| {
                set.iter().any(|(_, j)| j.why == Some(*why))
                    || summaries.iter().any(|(_, cause)| cause == why)
            });
        bind.by_name = bind.why.is_some();
        // No case of a summary has a setting: each of them is in the line
        // format, in a pair that no row lists, or of an identity not built.
        bind.setting =
            common_setting(&mut set.iter().map(|(_, j)| j)).filter(|_| summaries.is_empty());
        let (mut proof, mut shared) = worst.decide();
        // A weak pass does not stand beside a failed or skipped case of the name
        // (section 8.11). The count of the cases, the fit and the cause of SD621
        // stay those of the set.
        #[cfg(test)]
        let set_alone = calls::is_set_alone();
        #[cfg(not(test))]
        let set_alone = false;
        let weak = !set_alone && set.iter().all(|(_, j)| j.own.is_none());
        // A failed run of the test under a second name fails the tag, also
        // beside a passed case of its own (section 8.13). It is no case of the
        // set.
        let second = ident
            .as_ref()
            .filter(|_| !set_alone)
            .and_then(|id| self.second_failed(id, read));
        if let Some(other) = second {
            proof = Proof::Failed(other.name.clone());
            shared = true;
            bind.decided = Decided::of(DecidedBy::SecondName, other);
        } else if weak && matches!(proof, Proof::Passed(..)) {
            let other = match &ident {
                Some(id) => {
                    // A skipped case of a second name changes nothing (section
                    // 8.13, item 6).
                    let counts = |c: &Case| {
                        self.counts_beside(id, c, read)
                            && !(c.outcome == Outcome::Skip && self.is_second_name(id, c, read))
                    };
                    self.beside(self.lists_beside(id, read), counts)
                }
                // With `case:`, each case of the name counts, in any file.
                None => case.and_then(|value| match wildcard(value) {
                    // A wildcard has no key in the lists: read each case.
                    Some(prefix) => {
                        // As the lists do, it holds the cases that did not pass.
                        let all: Vec<u32> = (0..self.cases.len() as u32)
                            .filter(|&i| {
                                let c = &self.cases[i as usize];
                                c.outcome != Outcome::Pass && c.name.starts_with(prefix)
                            })
                            .collect();
                        self.beside(vec![&all[..]], |c| c.name.starts_with(prefix))
                    }
                    None => self.beside(self.lists_of_value(value, read), |c| c.name == value),
                }),
            };
            if let Some(other) = other {
                proof = match other.outcome {
                    Outcome::Fail => Proof::Failed(other.name.clone()),
                    _ => Proof::Skipped(other.name.clone()),
                };
                shared = true;
                bind.decided = Decided::of(DecidedBy::WeakPass, other);
            }
        }
        // The rows of one parameterised test that a wildcard names are no tests
        // that share their cases: the text of a failed row names the case.
        bind.shared =
            shared && !(bind.decided.is_none() && case.is_some_and(|v| wildcard(v).is_some()));
        // The places of the failed cases, for SD624: the cases of the set that
        // failed, and the cases of a second name that a rule beside the set
        // decided. The set holds the cases that the tag binds, so a failed case of
        // the same name that another test runs is not here. A case of the file of
        // the tag comes first for the message.
        if matches!(proof, Proof::Failed(_)) {
            let failed: Vec<&Case> = set
                .iter()
                .map(|(_, j)| j.case)
                .filter(|c| c.outcome == Outcome::Fail)
                .collect();
            let first = failed
                .iter()
                .find(|c| c.file.as_deref() == Some(path))
                .or(failed.first());
            if bind.decided.is_none() {
                bind.places.of_message = first.map(|c| (c.classname.clone(), c.file.clone()));
            }
            // A failed case of the set is a case of the test under the tag: the
            // file of the tag places it, or its `file` where the report has one. A
            // case that a rule beside the set decided, or a failed case of a second
            // name, can stand in another file: its `file` places it, and with none
            // its place is not known.
            let mut files: Vec<String> = failed.iter().filter_map(|c| c.file.clone()).collect();
            let mut unplaced = false;
            // The twin of a failed case is a case of the same name, in the same
            // report, that did not fail, and that the report does not tell from
            // it: a `classname` or a `file` that differs tells it (the same row of
            // 2 classes), and a case with none is no proof of a difference. The
            // runs of one test that the runner repeats (the projects of
            // Playwright) are one test, not 2 tests with one name. The cases of
            // the summaries are cases of the set: the report gives them no
            // `classname` or `file`. The finding stays SD616 only where each failed
            // case has a twin: a name that failed with no twin is a failure, also
            // beside a name that has a twin. A wildcard tag binds each case whose
            // name starts with its text, so it has no twin.
            let wildcard_tag =
                bind.decided.is_none() && case.is_some_and(|v| wildcard(v).is_some());
            bind.places.clash = !wildcard_tag && {
                let mut not_failed: HashMap<(&str, &str), Vec<(&Case, bool)>> = HashMap::new();
                for (_, j) in set.iter().filter(|(_, j)| j.case.outcome != Outcome::Fail) {
                    not_failed
                        .entry(key_of(j.case))
                        .or_default()
                        .push((j.case, j.repeats && j.own.is_some()));
                }
                let twins: Vec<&SummaryTwins> =
                    summaries.iter().map(|(s, _)| self.twins_of(s)).collect();
                let has_twin = |c: &Case, repeat: bool| {
                    not_failed.get(&key_of(c)).is_some_and(|ts| {
                        ts.iter()
                            .any(|&(t, t_repeat)| same_place(c, t) && !(repeat && t_repeat))
                    }) || twins.iter().any(|t| {
                        t.by_key.get(&key_of(c)).is_some_and(|ts| {
                            ts.iter().any(|&i| same_place(c, &self.cases[i as usize]))
                        })
                    })
                };
                let set_failed = || {
                    set.iter()
                        .filter(|(_, j)| j.case.outcome == Outcome::Fail)
                        .map(|(_, j)| (j.case, j.repeats && j.own.is_some()))
                };
                // Each failed case of a summary that has no twin in it stands
                // beside the cases of the set and of the other summaries.
                let lone = || {
                    twins
                        .iter()
                        .flat_map(|t| t.lone.iter().map(|&i| &self.cases[i as usize]))
                };
                (set_failed().next().is_some() || twins.iter().any(|t| t.any_failed))
                    && set_failed().all(|(c, repeat)| has_twin(c, repeat))
                    && lone().all(|c| has_twin(c, false))
            };
            if let Some(d) = &bind.decided {
                // The files that can hold a failed case of a second name with no
                // `file`: the files of the subclasses and of the imports. With a
                // full table, or none, the place is not known.
                let second_files: Option<Vec<String>> = ident
                    .as_ref()
                    .and_then(|id| lang_of(id.path).map(|lang| self.second_names(id, lang, read)))
                    .filter(|names| !names.full && !names.files.is_empty())
                    .map(|names| names.files.iter().map(|f| f.to_string()).collect());
                let mut place = |file: &Option<String>, second: bool| match file {
                    Some(f) => files.push(f.clone()),
                    None => match &second_files {
                        Some(found) if second => files.extend(found.iter().cloned()),
                        _ => unplaced = true,
                    },
                };
                place(&d.file, matches!(d.by, DecidedBy::SecondName));
                if matches!(d.by, DecidedBy::SecondName)
                    && let Some(id) = &ident
                {
                    for c in self.second_failed_cases(id, read, true) {
                        place(&c.file, true);
                    }
                }
            }
            files.sort();
            files.dedup();
            bind.places.files = files;
            bind.places.unplaced = unplaced;
        }
        bind.case = match &proof {
            Proof::Passed(n, _) | Proof::Skipped(n) | Proof::Failed(n) => Some(n.clone()),
            Proof::Unbound => None,
        };
        (proof, bind)
    }

    /// The place of a case of `self.cases` in the list.
    fn index_of(&self, case: &Case) -> u32 {
        let at = (case as *const Case as usize).wrapping_sub(self.cases.as_ptr() as usize)
            / std::mem::size_of::<Case>();
        debug_assert!(at < self.cases.len(), "the case is no case of the reports");
        at as u32
    }

    /// The names of the cases that have `value` as a key: the cases that a
    /// `case:` with a part of a name meant. At most 3.
    fn near(&self, value: &str) -> Vec<String> {
        // A value of more than one word can end a name after a space.
        let ends = |name: &str| {
            let head = head_of(without_project(name));
            !head.contains(" > ")
                && !head.contains(" \u{203a} ")
                && head.strip_suffix(value).is_some_and(|p| p.ends_with(' '))
        };
        let (of_value, of_word) = (self.lookup(value), self.lookup(last_word(value)));
        let mut names: Vec<&String> = of_value
            .iter()
            .chain(&of_word)
            .map(|i| &self.cases[*i as usize].name)
            .filter(|name| name.contains(value) && (ends(name) || case_keys(name).contains(&value)))
            .collect();
        names.sort();
        names.dedup();
        names.into_iter().take(3).cloned().collect()
    }
}

/// One case of an identity: the case, true for an own case, and true when its
/// runner writes one test more than once in a report.
type Run<'a> = (&'a Case, bool, bool);

/// What the worst of a set needs: the totals of its identities. The totals of
/// 2 sets with no identity in both add up to the totals of their union.
#[derive(Clone, Copy, Default)]
struct Worst<'a> {
    cases: usize,
    identities: usize,
    /// One result for each identity, or for each of its repeats.
    results: usize,
    /// With one identity: each of its runs is in a report of its own.
    once_each: bool,
    /// The first failed, skipped and passed result, in the order of the first
    /// case of each identity: that case, and the name of the result.
    failed: Option<(u32, &'a str)>,
    skipped: Option<(u32, &'a str)>,
    passed: Option<(u32, &'a str)>,
    /// The identity that passed least: its passes (the reports in which it
    /// passed), and its name. The name decides a tie.
    least: Option<(usize, &'a str)>,
}

impl<'a> Worst<'a> {
    /// The totals of one identity. `first` is its first case, and `runs` are its
    /// cases in the order of the reports. A case that is own and comes more than
    /// once, once in each report or once for each project of Playwright, is one
    /// test that ran again: it passed when a run passed and none failed. Each
    /// other repeat is a case of its own.
    fn identity(first: u32, runs: &[Run<'a>]) -> Worst<'a> {
        let reports: HashSet<&str> = runs.iter().map(|r| r.0.report.as_str()).collect();
        let once_each = reports.len() == runs.len();
        let one = runs.iter().all(|r| r.1) && (once_each || runs.iter().all(|r| r.2));
        let results: Vec<&'a Case> = if one {
            [Outcome::Fail, Outcome::Pass, Outcome::Skip]
                .into_iter()
                .find_map(|o| runs.iter().find(|r| r.0.outcome == o))
                .map(|r| r.0)
                .into_iter()
                .collect()
        } else {
            runs.iter().map(|r| r.0).collect()
        };
        let at = |o: Outcome| {
            results
                .iter()
                .find(|c| c.outcome == o)
                .map(|c| (first, c.name.as_str()))
        };
        let passes: HashSet<&str> = runs
            .iter()
            .filter(|r| r.0.outcome == Outcome::Pass)
            .map(|r| r.0.report.as_str())
            .collect();
        let passed_run = runs.iter().find(|r| r.0.outcome == Outcome::Pass);
        Worst {
            cases: runs.len(),
            identities: 1,
            results: results.len(),
            once_each,
            failed: at(Outcome::Fail),
            skipped: at(Outcome::Skip),
            passed: at(Outcome::Pass),
            least: passed_run.map(|r| (passes.len(), r.0.name.as_str())),
        }
    }

    fn add(&mut self, other: Worst<'a>) {
        if self.identities == 0 {
            self.once_each = other.once_each;
        }
        self.cases += other.cases;
        self.identities += other.identities;
        self.results += other.results;
        let first = |a: Option<(u32, &'a str)>, b: Option<(u32, &'a str)>| match (a, b) {
            (Some(a), Some(b)) => Some(if b.0 < a.0 { b } else { a }),
            (a, b) => a.or(b),
        };
        self.failed = first(self.failed, other.failed);
        self.skipped = first(self.skipped, other.skipped);
        self.passed = first(self.passed, other.passed);
        self.least = match (self.least, other.least) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
    }

    /// The proof of the set, and true when the worst of more than one identity
    /// decided. The worst case decides: a failed case, a skipped case, a passed
    /// case.
    fn decide(&self) -> (Proof, bool) {
        // 2 reports can each hold the case once: that is one case, also when it
        // is weak.
        let alone = self.identities == 1 && self.once_each;
        let shared = self.results > 1 && !alone;
        let proof = if let Some((_, n)) = self.failed {
            Proof::Failed(n.to_string())
        } else if let Some((_, n)) = self.skipped {
            Proof::Skipped(n.to_string())
        } else if let Some((_, n)) = self.passed {
            let (runs, name) = self.least.unwrap_or((0, n));
            Proof::Passed(name.to_string(), runs)
        } else {
            Proof::Unbound
        };
        (proof, shared)
    }
}

/// The setting of the first weak case of a set, where each weak case has one.
fn common_setting<'s>(set: &mut dyn Iterator<Item = &'s Judged<'s>>) -> Option<RunnerSetting> {
    let weak: Vec<_> = set.filter(|j| j.why.is_some()).collect();
    let first = weak.first()?.setting;
    first.filter(|_| weak.iter().all(|j| j.setting.is_some()))
}

/// The totals of the judged cases of a tag, each with its place in the reports.
fn worst_of<'a>(set: &[(u32, Judged<'a>)]) -> Worst<'a> {
    let mut at = HashMap::new();
    let mut order: Vec<(u32, Vec<Run<'a>>)> = Vec::new();
    for (i, j) in set {
        let k = *at.entry(j.key()).or_insert_with(|| {
            order.push((*i, Vec::new()));
            order.len() - 1
        });
        order[k].1.push((j.case, j.own.is_some(), j.repeats));
    }
    let mut out = Worst::default();
    for (first, runs) in &order {
        out.add(Worst::identity(*first, runs));
    }
    out
}

/// Sets the result of the bind on each full tag of `covers`. It reads the test
/// files from the working tree. When no report is fresh, each full tag gets
/// `Unbound`. The report problems (SD613 to SD615) say why. A setting that
/// turns them off or makes them a warning must not turn the requirement into a
/// proven one.
pub fn bind_covers(root: &std::path::Path, covers: &mut [Cover], reads: &Reads) {
    if reads.fresh == 0 {
        for cv in covers.iter_mut().filter(|c| !c.partial) {
            cv.proof = Some(Proof::Unbound);
            cv.bind = Some(Bind {
                by: if cv.case.is_some() {
                    By::Case
                } else {
                    By::Definition
                },
                test: cv.case.clone().filter(|c| !c.is_empty()),
                ..Bind::default().unbound(Reason::NoReport)
            });
        }
        return;
    }
    let binder = Binder::new(&reads.cases, &reads.paths).with_test_files(&reads.in_tree);
    let mut texts: HashMap<String, Option<String>> = HashMap::new();
    // What the cases name: read once, for the first tag that binds no case.
    let mut named: Option<Named> = None;
    for cv in covers.iter_mut().filter(|c| !c.partial) {
        // The stamp covers the code tree only (design 0.8.1, D85).
        if !reads.in_tree.contains(&cv.path) {
            cv.proof = Some(Proof::Unbound);
            cv.bind = Some(Bind {
                by: if cv.case.is_some() {
                    By::Case
                } else {
                    By::Definition
                },
                test: cv.case.clone().filter(|c| !c.is_empty()),
                ..Bind::default().unbound(Reason::OutsideTree)
            });
            continue;
        }
        let text = texts.entry(cv.path.clone()).or_insert_with(|| {
            std::fs::read(root.join(&cv.path))
                .ok()
                .map(|b| String::from_utf8_lossy(&b).into_owned())
        });
        let lines: Vec<&str> = text
            .as_deref()
            .map(|t| t.lines().collect())
            .unwrap_or_default();
        let read = |p: &str| {
            std::fs::read(root.join(p))
                .ok()
                .map(|b| String::from_utf8_lossy(&b).into_owned())
        };
        let (proof, bind) = binder.bind_with(
            &cv.path,
            &lines,
            (cv.line as usize).saturating_sub(1),
            cv.case.as_deref(),
            &read,
        );
        cv.unreported = proof == Proof::Unbound
            && !named
                .get_or_insert_with(|| binder.named_places(&read))
                .names(&cv.path);
        cv.proof = Some(proof);
        cv.bind = Some(bind);
    }
}

/// The bind of a tag when no report is read: the test under the tag, or the
/// reason why it has none (design 0.8.1, D82 items 1 to 3). `show` gives it.
pub fn scan_bind(lines: &[&str], tag: usize, case: Option<&str>) -> Bind {
    let mut bind = Bind::default();
    if let Some(name) = case {
        bind.by = By::Case;
        if name.is_empty() {
            bind.reason = Some(Reason::NoCase);
        } else {
            bind.test = Some(name.to_string());
        }
        return bind;
    }
    let under = if tag < lines.len() {
        under_tag(lines, tag)
    } else {
        Under::NoTest(None)
    };
    match under {
        Under::Test(t) => bind.test = Some(t.name),
        Under::Template(name) => {
            bind.test = (!name.is_empty()).then_some(name);
            bind.reason = Some(Reason::Template);
        }
        Under::Group => bind.reason = Some(Reason::Group),
        Under::NoTest(line) => {
            bind.line = line;
            bind.reason = Some(Reason::NoTest);
        }
    }
    bind
}

/// The result of a bind in `--json` output: `not-read` when no report is read.
fn result_key(proof: Option<&Proof>) -> &'static str {
    match proof {
        None => "not-read",
        Some(Proof::Passed(..)) => "passed",
        Some(Proof::Failed(_)) => "failed",
        Some(Proof::Skipped(_)) => "skipped",
        Some(Proof::Unbound) => "unbound",
    }
}

/// The bracket of a tag in the evidence line of `show` (design 0.8.1, D82,
/// "Formats"). Without a report (`proof` is `None`) it gives the test under the
/// tag, or its reason. With a report it gives the result and the case, or the
/// reason why the tag binds no case.
pub fn bracket(bind: &Bind, proof: Option<&Proof>) -> String {
    let name = |n: &str| {
        if bind.by_name {
            format!("{n}, by name")
        } else {
            n.to_string()
        }
    };
    match (proof, bind.reason) {
        (None, Some(r)) => format!("[no test: {}]", r.key()),
        (None, None) => format!("[test {}]", bind.test.as_deref().unwrap_or("")),
        (Some(_), Some(r)) => format!("[unbound: {}]", r.key()),
        (Some(Proof::Passed(n, _)), None) => format!("[passed {}]", name(n)),
        (Some(Proof::Failed(n)), None) => format!("[failed {}]", name(n)),
        (Some(Proof::Skipped(n)), None) => format!("[skipped {}]", name(n)),
        (Some(Proof::Unbound), None) => "[unbound: no-case]".to_string(),
    }
}

/// The object of one tag in the field `binds` of `show --json` and of
/// `check --reports --json` (design 0.8.1, D82, "Formats"). `lead` holds the
/// fields that come first.
pub fn bind_object(
    lead: crate::json::Obj,
    tag: &str,
    bind: &Bind,
    proof: Option<&Proof>,
) -> String {
    lead.str("tag", tag)
        .opt_str("test", bind.test.as_deref())
        .str("by", bind.by.key())
        .opt_str("case", bind.case.as_deref())
        .num("cases", bind.cases)
        .opt_str("fit", bind.fit.map(Fit::key))
        .bool("shared", bind.shared)
        .str("result", result_key(proof))
        .opt_str("reason", bind.reason.map(Reason::key))
        .end()
}

/// The text of the reason why a tag binds no case (design 0.8.1, D82, "Formats").
/// `at` is `<path>:<line>` of the tag.
/// The text of a proof that a rule beside the set decided (R7): it names the
/// `classname`, and the `file` where the report has one, of the case.
fn decided_text(at: &str, test: &str, case: &str, decided: &Decided, what: &str) -> String {
    let file = decided
        .file
        .as_ref()
        .map_or_else(String::new, |f| format!(" in {f}"));
    let classname = decided.classname.as_deref();
    match decided.by {
        DecidedBy::SecondName => format!(
            "the test `{test}` of the tag at {at} runs again as `{}`{file} (a subclass or an import), and that case `{case}` failed",
            classname.unwrap_or("")
        ),
        DecidedBy::WeakPass => {
            let of = classname.map_or_else(String::new, |cn| format!(" of `{cn}`"));
            format!(
                "the tag at {at} has no passed case of its own test `{test}`, and the case `{case}`{of}{file} with the name of the test {what}"
            )
        }
    }
}

/// The head of a group, for SD623: the definition line of the group, without
/// the opening of its body (`{`, `:`, `do`, `=>`, `()`) and, for a call, without
/// the arguments after the first one, so that `describe('Valves', () => {`
/// gives `describe('Valves'`. At most 80 characters. A backtick becomes an
/// apostrophe, so that the head stays inside a code span of the message.
fn group_head(text: &str) -> String {
    let mut head = text.trim();
    // A call (`describe(...)`, `describe.each(...)(...)`) ends at the comma that
    // follows its first argument. A definition with no call has no such comma.
    if head
        .split_whitespace()
        .next()
        .is_some_and(|w| w.contains('('))
        && let Some(at) = first_argument_end(head)
    {
        head = head[..at].trim_end();
    }
    loop {
        let before = head;
        for tail in [" do", "{", ":", "=>", "()", " function", " async", ","] {
            if let Some(rest) = head.strip_suffix(tail) {
                head = rest.trim_end();
            }
        }
        if head == before {
            break;
        }
    }
    head.chars()
        .take(80)
        .map(|c| if c == '`' { '\'' } else { c })
        .collect()
}

/// The byte index of the first comma that stands directly inside one bracket
/// and outside a string literal, or `None`.
fn first_argument_end(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' | '`' => quote = Some(c),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 1 => return Some(i),
            _ => {}
        }
    }
    None
}

/// SD623 (design 0.8.2, D106, #152): each full `covers:` tag of `c` that stands
/// above a group and binds no test case, also when its requirement has other
/// proof. The tag must name a requirement of the tree: a tag that names none
/// has SD105. Only the head tree has a bind, and only when the reports are read
/// (`bind_covers`), so the diagnostic is always new against the base. The caller
/// applies the severity.
pub fn group_tag_diags(c: &Corpus) -> Vec<Diag> {
    c.covers
        .iter()
        .filter(|cv| {
            !cv.partial
                && cv
                    .bind
                    .as_ref()
                    .is_some_and(|b| b.reason == Some(Reason::Group))
        })
        .filter(|cv| {
            matches!(
                c.resolve(&cv.target),
                Res::Found(d, Some(key), true) if c.docs[d as usize].req(&key).is_some()
            )
        })
        .map(|cv| {
            let head = cv.bind.as_ref().and_then(|b| b.group.as_deref());
            Diag {
                path: cv.path.clone(),
                line: cv.line,
                code: Code::TagAboveGroup,
                doc: cv.path.clone(),
                target: cv.target.clone(),
                message: format!(
                    "the tag stands above the group `{}` and binds no test case; put the tag above each test of the group, or add one tag with case:\"<name>\" for each case of a test that a loop declares",
                    head.unwrap_or_default()
                ),
                severity: Code::TagAboveGroup.severity(),
            }
        })
        .collect()
}

/// SD626 (0.10.4): each test file whose full `covers:` tags all bind no case, and
/// that no case of a fresh report names (`Cover::unreported`). One diagnostic for
/// each file, on the line of its first tag that names a requirement that the
/// reports check: an active requirement of the tree with no `verified-by`. The
/// message lists the ids of these requirements. A file that a report names, and
/// where no case binds to a tag, has SD616 or SD617, so it has no SD626. Only the
/// head tree has a bind, and only when the reports are read (`bind_covers`). The
/// caller applies the severity and the gate.
pub fn tag_file_diags(c: &Corpus) -> Vec<Diag> {
    let mut order: Vec<&str> = Vec::new();
    let mut by_file: HashMap<&str, Vec<&Cover>> = HashMap::new();
    for cv in c.covers.iter().filter(|cv| !cv.partial) {
        by_file
            .entry(cv.path.as_str())
            .or_insert_with(|| {
                order.push(cv.path.as_str());
                Vec::new()
            })
            .push(cv);
    }
    let mut out = Vec::new();
    for path in order {
        let tags = &by_file[path];
        if !tags.iter().all(|cv| cv.unreported) {
            continue;
        }
        let mut ids: Vec<String> = Vec::new();
        let mut line = u32::MAX;
        for cv in tags {
            let Res::Found(d, Some(key), true) = c.resolve(&cv.target) else {
                continue;
            };
            let doc = &c.docs[d as usize];
            let Some(r) = doc.req(&key) else { continue };
            if !needs_evidence(doc)
                || !doc.verified_by.is_empty()
                || !doc.parsed.reqs[r].verified_by.is_empty()
            {
                continue;
            }
            ids.push(format!("{}#{key}", doc.id));
            line = line.min(cv.line);
        }
        ids.sort();
        ids.dedup();
        if ids.is_empty() {
            continue;
        }
        let list: Vec<String> = ids.iter().map(|i| format!("`{i}`")).collect();
        out.push(Diag {
            path: path.to_string(),
            line,
            code: Code::TagFileWithoutReport,
            doc: path.to_string(),
            target: ids.join(", "),
            message: format!(
                "no case of a fresh report names the test file, so the tags of {} bind no case; make the tests of the file write a report that `[evidence] reports` matches, or add `<!-- verified-by: <path> -->` for a check by a person",
                list.join(", ")
            ),
            severity: Code::TagFileWithoutReport.severity(),
        });
    }
    out
}

/// The first failed bound case of the proofs of a requirement: its place in
/// the list, and the name of the case.
fn failed_of(proofs: &[(String, Proof)]) -> Option<(usize, &String)> {
    proofs.iter().enumerate().find_map(|(i, p)| match &p.1 {
        Proof::Failed(n) => Some((i, n)),
        _ => None,
    })
}

/// The text of a failed or skipped case. A shared set names its tests, and a
/// case that a rule beside the set decided names its `classname` and its file.
/// `plain` is the text of any other case, and `what` says what happened to it.
fn case_text(
    proofs: &[(String, Proof)],
    binds: Option<&Vec<Bind>>,
    i: usize,
    n: &str,
    plain: String,
    what: &str,
) -> String {
    let bind = binds.and_then(|b| b.get(i));
    if let Some((b, d)) = bind.and_then(|b| Some((b, b.decided.as_ref()?))) {
        return decided_text(&proofs[i].0, b.test.as_deref().unwrap_or(n), n, d, what);
    }
    match bind.filter(|b| b.shared) {
        Some(b) => {
            let at = &proofs[i].0;
            let path = at.rsplit_once(':').map_or(at.as_str(), |x| x.0);
            let name = b.test.as_deref().unwrap_or(n);
            format!(
                "the tests of the name `{name}` in {path} share their cases, and the case `{n}` {what}"
            )
        }
        None => plain,
    }
}

fn unbound_text(at: &str, bind: &Bind) -> String {
    let name = bind.test.as_deref().unwrap_or("");
    match bind.reason {
        Some(Reason::NoTest) => {
            let place = match bind.line {
                Some(n) => format!("line {n} is not a test"),
                None => "no code line follows it".to_string(),
            };
            format!(
                "the tag at {at} stands above no test ({place}); put the tag on the line above the test, or add `case:\"<name>\"`"
            )
        }
        Some(Reason::Group) => format!(
            "the tag at {at} stands above a group, not a test; put the tag above each test of the group, or add `case:\"<name>\"`"
        ),
        Some(Reason::Template) => format!(
            "the test under the tag at {at} has a template name; add `case:\"<name>\"` with one name of the report, or `case:\"<text>*\"` for all the names that start with the text"
        ),
        Some(Reason::NoCase) if bind.by == By::Case && bind.test.is_none() => format!(
            "the `case:` of the tag at {at} is not valid: write one `case:\"<name>\"` in the tag, with the whole name of a case between 2 double quotes and no `\"` inside the name"
        ),
        Some(Reason::NoCase) if bind.by == By::Case && wildcard(name).is_some() => format!(
            "no case of the test file of the tag at {at} has a name that starts with the text before the `*` of `{name}` in a fresh report; a `*` at the end of `case:` binds the cases of the test file whose name starts with the text before it"
        ),
        Some(Reason::NoCase) if bind.by == By::Case => {
            let near = if bind.near.is_empty() {
                String::new()
            } else {
                format!(
                    ", and the report has {}",
                    bind.near
                        .iter()
                        .map(|n| format!("`{n}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            format!(
                "no case of a fresh report has the name `{name}`, the `case:` of the tag at {at}; `case:` needs the whole name of a case{near}"
            )
        }
        Some(Reason::NoCase) => format!(
            "no case of a fresh report names the test `{name}` of the tag at {at} in that file; check the name, or add `case:\"<name>\"`"
        ),
        Some(Reason::LongName) => format!(
            "no case of a fresh report names the test `{name}` of the tag at {at}, and a case of the reports has a name that is too long to read (more than 256 characters, or more than 32 separators); spec-dna binds such a case only by its whole name, so add `case:\"<name>\"`"
        ),
        Some(Reason::OutsideTree) => format!(
            "the tag at {at} is in a file that is not in the code tree (git does not track it, or `[evidence] tree-exclude` matches it), so the stamp does not cover it; `git add` the file, then run the tests and `spec-dna evidence stamp` again"
        ),
        _ => format!(
            "no case of a fresh report binds to the tag at {at}: a missing, stale or unreadable report has no case (SD613 to SD615), or the tag is not above its test; put the tag above the test, or add `case:<name>` to the tag"
        ),
    }
}

/// The evidence of the requirements of a tree.
#[derive(Default)]
pub struct Evidence {
    /// For each (document, index into `parsed.reqs`), the `covers:` tags as
    /// `<path>:<line>`.
    pub covers: HashMap<(u32, usize), Vec<String>>,
    /// The partial tags, as `<path>:<line>`, in the same form. They are not
    /// evidence.
    pub partial: HashMap<(u32, usize), Vec<String>>,
    /// For each requirement, the full tags with a result of the bind, as
    /// (`<path>:<line>`, result). Empty when the reports are not read.
    pub proofs: HashMap<(u32, usize), Vec<(String, Proof)>>,
    /// The detail of each bind of `proofs`, in the same order.
    pub binds: HashMap<(u32, usize), Vec<Bind>>,
    /// For each slug of an `accepted` change, the count of the tags, full and
    /// partial, that SD105 skips because a delta line of the change adds the
    /// requirement (design 0.9.0, D130).
    pub skipped: std::collections::BTreeMap<String, usize>,
}

impl Evidence {
    /// Resolves the `covers:` tags of a tree. Returns the evidence and a
    /// diagnostic (SD105) for each tag that names no requirement. A tag that
    /// names the requirement of an `ADD` line of an `accepted` change is not
    /// reported: `finish` writes the requirement later.
    pub fn build(c: &Corpus) -> (Evidence, Vec<Diag>) {
        let mut ev = Evidence::default();
        let mut diags = Vec::new();
        // Read the changes only for the first tag that names no requirement.
        let mut pending: Option<Vec<(String, HashSet<String>)>> = None;
        for cv in &c.covers {
            let problem = match c.resolve(&cv.target) {
                Res::Found(d, Some(key), true) => match c.docs[d as usize].req(&key) {
                    Some(r) => {
                        let map = if cv.partial {
                            &mut ev.partial
                        } else {
                            &mut ev.covers
                        };
                        let at = format!("{}:{}", cv.path, cv.line);
                        if let (false, Some(p)) = (cv.partial, &cv.proof) {
                            ev.proofs
                                .entry((d, r))
                                .or_default()
                                .push((at.clone(), p.clone()));
                            ev.binds
                                .entry((d, r))
                                .or_default()
                                .push(cv.bind.clone().unwrap_or_default());
                        }
                        map.entry((d, r)).or_default().push(at);
                        continue;
                    }
                    None => format!(
                        "`{}` names a section of `{}`, not a requirement",
                        cv.target, c.docs[d as usize].id
                    ),
                },
                Res::Found(d, _, _) => format!(
                    "`{}` has no requirement `{}`",
                    c.docs[d as usize].id,
                    cv.target.split_once('#').map_or("", |x| x.1)
                ),
                Res::Ambiguous(v) => format!("`{}` names {} documents", cv.target, v.len()),
                Res::Missing | Res::CrossRepo(_) => {
                    format!("`{}` names no document", cv.target)
                }
            };
            let pending = pending.get_or_insert_with(|| {
                crate::change::pending_adds_by_change(c)
                    .into_iter()
                    .map(|(slug, targets)| {
                        (slug, targets.iter().map(|t| same_target(c, t)).collect())
                    })
                    .collect()
            });
            let target = same_target(c, &cv.target);
            if let Some((slug, _)) = pending.iter().find(|(_, t)| t.contains(&target)) {
                *ev.skipped.entry(slug.clone()).or_default() += 1;
                continue;
            }
            diags.push(Diag {
                path: cv.path.clone(),
                line: cv.line,
                code: Code::CoversUnresolved,
                doc: cv.path.clone(),
                target: cv.target.clone(),
                message: format!("`covers:` tag: {problem}"),
                severity: Code::CoversUnresolved.severity(),
            });
        }
        (ev, diags)
    }

    /// Returns the evidence of one requirement (an index into `parsed.reqs` of
    /// document `di`). The evidence is the paths of `verified-by` (front
    /// matter and the inline marker), and the full `covers:` tags as
    /// `<path>:<line>`. A partial tag is not evidence.
    pub fn of(&self, di: u32, d: &Doc, r: usize) -> Vec<String> {
        let mut out: Vec<String> = d.verified_by.iter().map(|v| v.0.clone()).collect();
        out.extend(d.parsed.reqs[r].verified_by.iter().cloned());
        if let Some(v) = self.covers.get(&(di, r)) {
            out.extend(v.iter().cloned());
        }
        out
    }

    /// The reason why the test reports do not prove a requirement, or `None`.
    /// It is `None` in these cases:
    ///
    /// - The reports are not read.
    /// - The requirement has no full tag with a result.
    /// - The requirement has a `verified-by` (a check by a person, which the
    ///   report does not apply to).
    /// - A bound case passed and no bound case failed.
    ///
    /// The text names the case, so a reviewer can see the bind.
    pub fn unproven(&self, di: u32, d: &Doc, r: usize) -> Option<String> {
        let proofs = self.proofs.get(&(di, r))?;
        if !d.verified_by.is_empty() || !d.parsed.reqs[r].verified_by.is_empty() {
            return None;
        }
        let binds = self.binds.get(&(di, r));
        if let Some((i, n)) = failed_of(proofs) {
            let plain = format!("the bound case `{n}` failed in the report");
            return Some(case_text(proofs, binds, i, n, plain, "failed"));
        }
        if proofs.iter().any(|p| matches!(p.1, Proof::Passed(..))) {
            return None;
        }
        if let Some((i, n)) = proofs.iter().enumerate().find_map(|(i, p)| match &p.1 {
            Proof::Skipped(n) => Some((i, n)),
            _ => None,
        }) {
            let plain = format!(
                "the bound case `{n}` was skipped in the report, and a skipped case is no pass"
            );
            return Some(case_text(proofs, binds, i, n, plain, "was skipped"));
        }
        let at = &proofs[0].0;
        let bind = binds.and_then(|b| b.first()).cloned().unwrap_or_default();
        Some(unbound_text(at, &bind))
    }

    /// The failed case of a requirement, for SD624: the text of the first failed
    /// tag, the files of the tags that failed, and the files of their failed
    /// cases where the report has one (the form of a path of a report). `None`
    /// in the cases
    /// where `unproven`
    /// names no failed case: the reports are not read, the requirement has a
    /// `verified-by`, or no bound case failed. A requirement with a failed case
    /// and a passed case is failed too, as for SD616.
    pub fn failed(
        &self,
        di: u32,
        d: &Doc,
        r: usize,
    ) -> Option<(String, Vec<String>, Vec<String>, bool)> {
        let proofs = self.proofs.get(&(di, r))?;
        if !d.verified_by.is_empty() || !d.parsed.reqs[r].verified_by.is_empty() {
            return None;
        }
        let binds = self.binds.get(&(di, r));
        // A tag whose failed cases each share their name, in one report, with a
        // case that did not fail stays SD616: the report does not tell which test
        // failed. A case that a rule beside the set decided (a second name) is a
        // failed case.
        let (i, n) = proofs.iter().enumerate().find_map(|(i, p)| match &p.1 {
            Proof::Failed(n)
                if !binds
                    .and_then(|b| b.get(i))
                    .is_some_and(|b| b.places.clash && b.decided.is_none()) =>
            {
                Some((i, n))
            }
            _ => None,
        })?;
        // The place of a case: its `classname` and its file, where the report has
        // them. A case of a second name or a weak pass has them in `decided`.
        let place_of = |i: usize| -> (Option<String>, Option<String>) {
            match binds.and_then(|b| b.get(i)) {
                Some(Bind {
                    decided: Some(dec), ..
                }) => (dec.classname.clone(), dec.file.clone()),
                Some(Bind {
                    places:
                        Places {
                            of_message: Some((c, f)),
                            ..
                        },
                    ..
                }) => (c.clone(), f.clone()),
                _ => (None, None),
            }
        };
        let at = &proofs[i].0;
        let (class, file) = place_of(i);
        let place = match (&class, &file) {
            (Some(c), Some(f)) => format!(" (`{c}`, in {f})"),
            (Some(c), None) => format!(" (`{c}`)"),
            (None, Some(f)) => format!(" (in {f})"),
            (None, None) => String::new(),
        };
        let plain = format!("the bound case `{n}`{place} failed in the report");
        // A failed case of the set is a failed case, also where the set holds more
        // than one test: only a case that a rule beside the set decided has its
        // own text.
        let text = if binds
            .and_then(|b| b.get(i))
            .is_some_and(|b| b.decided.is_some())
        {
            case_text(proofs, binds, i, n, plain, "failed")
        } else {
            plain
        };
        // Some texts name the tag already.
        let text = if text.contains(at.as_str()) {
            text
        } else {
            format!("{text}; the tag is at {at}")
        };
        // The files of each failed tag, not of the first one only: a change to any
        // of them touches the finding.
        let (mut tags, mut cases): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        let mut unplaced = false;
        for (j, (at, proof)) in proofs.iter().enumerate() {
            if matches!(proof, Proof::Failed(_)) {
                unplaced |= binds
                    .and_then(|b| b.get(j))
                    .is_some_and(|b| b.places.unplaced);
                tags.push(at.rsplit_once(':').map_or(at.as_str(), |x| x.0).to_string());
                cases.extend(
                    binds
                        .and_then(|b| b.get(j))
                        .into_iter()
                        .flat_map(|b| b.places.files.clone()),
                );
            }
        }
        Some((text, tags, cases, unplaced))
    }

    /// The reason of the debt of requirement `r`, if the marker `proof-owed` has
    /// a reason of `OWED_REASONS`.
    pub fn owed_reason(d: &Doc, r: usize) -> Option<&str> {
        d.parsed.reqs[r]
            .proof_owed
            .as_deref()
            .filter(|x| is_owed_reason(x))
    }

    /// The proof state of requirement `r` of document `di`. `runs` is
    /// `[evidence] reliable-runs`. With no report read, a full tag is `Tagged`.
    pub fn state(&self, di: u32, d: &Doc, r: usize, runs: usize) -> ProofState {
        let verified = !d.verified_by.is_empty() || !d.parsed.reqs[r].verified_by.is_empty();
        let proofs: Vec<Proof> = self
            .proofs
            .get(&(di, r))
            .map(|v| v.iter().map(|p| p.1.clone()).collect())
            .unwrap_or_default();
        state_of(
            verified,
            self.covers.contains_key(&(di, r)),
            Evidence::owed_reason(d, r).is_some(),
            &proofs,
            runs,
        )
    }

    /// The reason why requirement `r` is below `reliable` (SD620), or `None`.
    /// It is `Some` in 2 cases. In the first case the state is `PassedOnce`: the
    /// text names the bound case with the fewest passes. In the second case the
    /// requirement has a `verified-by` record and a full tag with a bound case
    /// that failed or was skipped: the record does not replace the passes of a
    /// tag. A requirement with a `verified-by` record and no tag, or a tag that
    /// binds to no case, is not below `reliable`. A requirement with no pass and
    /// no `verified-by` is SD617 or SD916.
    pub fn not_reliable(&self, di: u32, d: &Doc, r: usize, runs: usize) -> Option<String> {
        let proofs = self.proofs.get(&(di, r))?;
        match self.state(di, d, r, runs) {
            ProofState::PassedOnce => {
                let (name, n) = proofs
                    .iter()
                    .filter_map(|p| match &p.1 {
                        Proof::Passed(name, n) => Some((name, *n)),
                        _ => None,
                    })
                    .min_by_key(|(_, n)| *n)?;
                Some(format!(
                    "the bound case `{name}` passed {} in the reports of this code tree, and `reliable-runs` is {runs}; run the tests {runs} times, write one report for each run, then run `spec-dna evidence stamp`",
                    if n == 1 {
                        "1 time".to_string()
                    } else {
                        format!("{n} times")
                    }
                ))
            }
            ProofState::Verified => {
                let (name, what) = proofs.iter().find_map(|p| match &p.1 {
                    Proof::Failed(n) => Some((n, "failed")),
                    Proof::Skipped(n) => Some((n, "was skipped")),
                    _ => None,
                })?;
                Some(format!(
                    "the bound case `{name}` {what} in the reports of this code tree, so it has fewer passes than `reliable-runs` ({runs}); a `verified-by` record does not replace the passes of a tag"
                ))
            }
            _ => None,
        }
    }

    /// The count of the requirements of `draft` documents that a full
    /// `covers:` tag names (design 0.9.0, D129). A requirement with 2 tags
    /// counts once, and a partial tag does not count. It reads the tags, not
    /// the reports.
    pub fn draft_covered(&self, c: &Corpus) -> usize {
        self.covers
            .keys()
            .filter(|(di, _)| {
                let d = &c.docs[*di as usize];
                d.ty.has_requirements() && d.status_str() == "draft"
            })
            .count()
    }

    /// The requirements of the document `di` that a full `covers:` tag names,
    /// in the order of the document, when the document is `draft` and has
    /// requirements. It is empty for each other document. A partial tag does
    /// not count. SD625 reads it.
    pub fn draft_tagged(&self, di: u32, d: &Doc) -> Vec<usize> {
        if !is_draft_requirements(d) {
            return Vec::new();
        }
        d.reqs
            .iter()
            .copied()
            .filter(|ri| self.covers.contains_key(&(di, *ri)))
            .collect()
    }

    /// The `draft` documents with requirements that a full tag names, as
    /// (id, count of tagged requirements), in the order of the documents. The
    /// counts add up to `draft_covered`.
    pub fn draft_documents(&self, c: &Corpus) -> Vec<(String, usize)> {
        c.docs
            .iter()
            .enumerate()
            .filter_map(|(di, d)| {
                let n = self.draft_tagged(di as u32, d).len();
                (n > 0).then(|| (d.id.clone(), n))
            })
            .collect()
    }

    /// The notes of the tags that SD105 skips (design 0.9.0, D130): the slug,
    /// the count and the text with no prefix `note:`, in the order of the slugs.
    pub fn skipped_notes(&self) -> Vec<(String, usize, String)> {
        self.skipped
            .iter()
            .map(|(slug, n)| {
                let text = format!(
                    "{n} `covers:` tag(s) name requirements that the change `{slug}` adds; `spec-dna finish {slug}` creates them"
                );
                (slug.clone(), *n, text)
            })
            .collect()
    }

    /// The partial `covers:` tags of one requirement, as `<path>:<line>`, in
    /// the order of the tags.
    pub fn partial_of(&self, di: u32, r: usize) -> &[String] {
        self.partial.get(&(di, r)).map_or(&[], Vec::as_slice)
    }
}

/// The count of the requirements of each proof state, and of the debts of each
/// reason, for `status` and `stats`. It counts the requirements of the active
/// documents.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProofCounts {
    /// One count for each state of `ProofState::ALL`.
    pub states: [usize; 6],
    /// One count for each reason of `OWED_REASONS`, for the state `Owed`.
    pub reasons: [usize; 4],
    /// The requirements of any document that have a marker `proof-owed`, with
    /// any reason. A project with none uses no proof debt.
    pub marked: usize,
}

impl ProofCounts {
    /// Counts the requirements of `c`. `ev` is `Evidence::build(c).0`.
    pub fn of(c: &Corpus, ev: &Evidence, runs: usize) -> ProofCounts {
        let mut out = ProofCounts::default();
        for (di, d) in c.docs.iter().enumerate() {
            out.marked += d
                .reqs
                .iter()
                .filter(|&&ri| d.parsed.reqs[ri].proof_owed.is_some())
                .count();
            if !needs_evidence(d) {
                continue;
            }
            for &ri in &d.reqs {
                let state = ev.state(di as u32, d, ri, runs);
                out.states[state as usize] += 1;
                if state == ProofState::Owed
                    && let Some(i) = Evidence::owed_reason(d, ri)
                        .and_then(|x| OWED_REASONS.iter().position(|r| *r == x))
                {
                    out.reasons[i] += 1;
                }
            }
        }
        out
    }

    pub fn count(&self, s: ProofState) -> usize {
        self.states[s as usize]
    }

    pub fn owed(&self) -> usize {
        self.count(ProofState::Owed)
    }

    /// The line of `status`: `proof: 3 owed (manual 1, environment 2)`. `None`
    /// when no requirement is owed.
    pub fn owed_line(&self) -> Option<String> {
        if self.owed() == 0 {
            return None;
        }
        let parts: Vec<String> = OWED_REASONS
            .iter()
            .zip(self.reasons)
            .filter(|(_, n)| *n > 0)
            .map(|(r, n)| format!("{r} {n}"))
            .collect();
        Some(format!(
            "proof: {} owed ({})",
            self.owed(),
            parts.join(", ")
        ))
    }

    /// The object `proof` of `status --json`: `owed` and `by_reason`, with one
    /// count for each reason of the list.
    pub fn owed_json(&self) -> String {
        let mut by = crate::json::Obj::new();
        for (r, n) in OWED_REASONS.iter().zip(self.reasons) {
            by = by.num(r, n);
        }
        crate::json::Obj::new()
            .num("owed", self.owed())
            .raw("by_reason", &by.end())
            .end()
    }

    /// The object `proof` of `stats --json`: one count for each state.
    pub fn states_json(&self) -> String {
        let mut o = crate::json::Obj::new();
        for s in ProofState::ALL {
            o = o.num(s.key(), self.count(s));
        }
        o.end()
    }
}

/// A requirement id in a form that two spellings of one document share: the
/// id of the document that the name resolves to, or the canonical name.
fn same_target(c: &Corpus, target: &str) -> String {
    let Some((id, key)) = target.split_once('#') else {
        return canonical(target);
    };
    match c.resolve(id) {
        Res::Found(d, None, _) => format!("{}#{key}", c.docs[d as usize].id),
        _ => format!("{}#{key}", canonical(id)),
    }
}

/// Returns true if a requirement needs evidence: it is a requirement of an
/// active document.
pub fn needs_evidence(d: &Doc) -> bool {
    d.ty.has_requirements() && d.status_str() == "active"
}

/// Returns true for a document with requirements that is `draft`. The gate of
/// the evidence skips it (SD625).
pub fn is_draft_requirements(d: &Doc) -> bool {
    d.ty.has_requirements() && d.status_str() == "draft"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_of_a_group_ends_before_the_opening_of_its_body() {
        for (text, head) in [
            ("describe('Valves', () => {", "describe('Valves'"),
            ("describe('Valves', function() {", "describe('Valves'"),
            ("describe('Valves', async () => {", "describe('Valves'"),
            ("context \"valves\" do", "context \"valves\""),
            (
                "class TestValves(unittest.TestCase):",
                "class TestValves(unittest.TestCase)",
            ),
            ("public class ValveTest {", "public class ValveTest"),
            ("mod tests {", "mod tests"),
            // The head has no callback and no table of the cases.
            ("describe('Valves', (done) => {", "describe('Valves'"),
            (
                "describe.each([1, 2])('each %s', (n) => {",
                "describe.each([1, 2])('each %s'",
            ),
            ("describe(Valve, () => {", "describe(Valve"),
            ("describe('a, b', function () {", "describe('a, b'"),
            ("class Pair(Left, Right):", "class Pair(Left, Right)"),
            // A backtick of the title would break the code span of the message.
            ("describe(`Seals`, (done) => {", "describe('Seals'"),
            // A name that ends with the letters of a keyword stays whole.
            ("class Todo {", "class Todo"),
            ("class Todo", "class Todo"),
        ] {
            assert_eq!(group_head(text), head, "{text}");
        }
        assert_eq!(group_head(&"a".repeat(200)).len(), 80);
    }

    /// The ids of the tags of a line, each with `~` if the tag is partial.
    fn ids(line: &str) -> Vec<String> {
        tags(line)
            .into_iter()
            .map(|(t, p)| if p { format!("~{t}") } else { t })
            .collect()
    }

    #[test]
    fn tags_reads_partial_with_one_trailing_colon() {
        assert_eq!(ids("# covers: partial: a#b"), ["~a#b"]);
        assert_eq!(ids("# covers: Partial: a#b, c#d"), ["~a#b", "~c#d"]);
        // One colon only, and only on the first word.
        assert!(ids("# covers: partial:: a#b").is_empty());
        assert_eq!(ids("# covers: a#b partial: c#d"), ["a#b"]);
    }

    #[test]
    fn tags_reads_the_word_partial_first_only() {
        assert_eq!(ids("# covers: a#b"), ["a#b"]);
        assert_eq!(ids("# covers: partial a#b"), ["~a#b"]);
        assert_eq!(ids("# covers: PARTIAL a#b"), ["~a#b"]);
        // The word applies to each id of the tag.
        assert_eq!(ids("# covers: partial a#b, c#d"), ["~a#b", "~c#d"]);
        // The trim of punctuation is the one of an id.
        assert_eq!(ids("# covers: (partial) a#b"), ["~a#b"]);
        // After an id, the word ends the tag.
        assert_eq!(ids("# covers: a#b partial c#d"), ["a#b"]);
        assert_eq!(ids("# covers: a#b partial"), ["a#b"]);
        // Each tag of a line has its own flag.
        assert_eq!(ids("# covers: a#b # covers: partial c#d"), ["a#b", "~c#d"]);
        // The word alone names no id.
        assert!(ids("# covers: partial").is_empty());
        assert!(ids("# covers: partial text a#b").is_empty());
    }

    fn case(name: &str, classname: Option<&str>, file: Option<&str>, outcome: Outcome) -> Case {
        Case {
            name: name.to_string(),
            classname: classname.map(str::to_string),
            file: file.map(str::to_string),
            outcome,
            report: "r.xml".to_string(),
        }
    }

    fn proof(
        path: &str,
        text: &str,
        case_name: Option<&str>,
        cases: &[Case],
        files: &[&str],
    ) -> Proof {
        let lines: Vec<&str> = text.lines().collect();
        let tag = lines.iter().position(|l| l.contains("covers:")).unwrap();
        let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
        Binder::new(cases, &files)
            .bind(path, &lines, tag, case_name)
            .0
    }

    #[test]
    fn tags_with_case_reads_the_name_after_the_ids() {
        let t = |l: &str| tags_with_case(l);
        let one = t("# covers: a#b case:test_x");
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].case.as_deref(), Some("test_x"));
        let q = t("// covers: a#b, c#d case:\"closes on timeout\" */");
        assert_eq!(q.len(), 2);
        assert!(
            q.iter()
                .all(|x| x.case.as_deref() == Some("closes on timeout"))
        );
        // A name can have a `#`: it is not an id.
        let h = t("# covers: a#b case:ValveTest#flushesFirst");
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].case.as_deref(), Some("ValveTest#flushesFirst"));
        // No name, a quote that is not closed, and `case:` before an id.
        // No name, a space after the colon, and a quote that stops before the
        // end of the word are not valid: the name is empty.
        assert_eq!(t("# covers: a#b case:")[0].case.as_deref(), Some(""));
        assert_eq!(t("# covers: a#b case: \"x\"")[0].case.as_deref(), Some(""));
        assert_eq!(
            t("# covers: a#b case:\"a\"-b\"")[0].case.as_deref(),
            Some("")
        );
        assert_eq!(
            t("# covers: a#b case:\"a\" b\"")[0].case.as_deref(),
            Some("")
        );
        assert_eq!(t("# covers: a#b case:\"\"")[0].case.as_deref(), Some(""));
        // A quote that is not closed, or a `"` inside the name, is no name: the
        // tag gets the empty name, which binds no case. It never falls back to
        // the test under the tag.
        assert_eq!(t("# covers: a#b case:\"open")[0].case.as_deref(), Some(""));
        assert_eq!(
            t("# covers: a#b case:\"say \"hi\" now\"")[0]
                .case
                .as_deref(),
            Some("")
        );
        assert_eq!(
            t("# covers: a#b case:\"fine\" */")[0].case.as_deref(),
            Some("fine")
        );
        assert_eq!(
            t("// covers: a#b case:\"fine\", c#d")[0].case.as_deref(),
            Some("fine")
        );
        assert!(t("# covers: case:x a#b").is_empty());
        // The ids of a tag with a name are the ids of 0.7.1.
        assert_eq!(ids("# covers: a#b case:x"), ["a#b"]);
        // A partial tag can have a name too.
        assert!(t("# covers: partial a#b case:x")[0].partial);
    }

    /// Guard: the parser keeps a `*` at the end of the name. The binders read
    /// the wildcard, so the tag and the JSON have no new field.
    #[test]
    fn tags_with_case_keeps_the_star_of_a_wildcard_in_the_name() {
        let t = |l: &str| tags_with_case(l)[0].case.clone();
        assert_eq!(t("# covers: a#b case:closes*").as_deref(), Some("closes*"));
        assert_eq!(
            t("# covers: a#b case:\"closes*\"").as_deref(),
            Some("closes*")
        );
        assert_eq!(
            t("// covers: a#b case:\"closes on *\" */").as_deref(),
            Some("closes on *")
        );
        assert_eq!(
            t("/* covers: a#b case:closes* */").as_deref(),
            Some("closes*")
        );
        assert_eq!(t("# covers: a#b case:*").as_deref(), Some("*"));
        assert_eq!(t("# covers: a#b case:\"*\"").as_deref(), Some("*"));
        // One tag takes one `case:`, also with a wildcard.
        assert_eq!(
            t("# covers: a#b case:closes* case:opens*").as_deref(),
            Some("")
        );
    }

    /// The setting of a weak bind, for the level of SD621 in `strict` (design
    /// 0.8.1, part B, section 4).
    #[test]
    fn a_bind_names_its_setting_only_where_a_setting_fixes_each_weak_case() {
        use RunnerSetting::{ImportPath, TestPath};
        const JS: &str = "// covers: a#b\nit('closes', () => {\n});\n";
        const TWIN: &str =
            "// covers: a#b\nit('closes', () => {\n});\n\nit('closes', () => {\n});\n";
        const GO: &str = "package valves\n\n// covers: a#b\nfunc TestClose(t *testing.T) {\n}\n";
        const PY: &str = "# covers: a#b\ndef test_closes():\n    pass\n";
        const BY_CASE: &str = "// covers: a#b case:\"closes\"\n";
        let jest = || case("closes", Some("closes"), None, Outcome::Pass);
        let of = |path: &str, text: &str, cases: &[Case], files: &[&str], modules: &[&str]| {
            let lines: Vec<&str> = text.lines().collect();
            let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
            let read = |p: &str| {
                let folder = p.strip_suffix("go.mod")?.trim_end_matches('/');
                modules
                    .iter()
                    .filter_map(|m| m.split_once('='))
                    .find(|(dir, _)| *dir == folder)
                    .map(|(_, path)| format!("module {path}\n"))
            };
            let tag = lines.iter().position(|l| l.contains("covers:")).unwrap();
            let value = tags_with_case(lines[tag])[0].case.clone();
            let binder = Binder::new(cases, &files);
            let (_, bind) = binder.bind_with(path, &lines, tag, value.as_deref(), &read);
            (bind.why, bind.setting)
        };
        // The 2 fixable rows: the defaults of jest-junit, and a word of Go.
        assert_eq!(
            of("t/v.test.js", JS, &[jest()], &["t/v.test.js"], &[]),
            (Some(Why::ByName), Some(TestPath))
        );
        let dot = case("TestClose", Some("."), None, Outcome::Pass);
        let two = ["go.mod", "solo/go.mod", "v_test.go", "solo/s_test.go"];
        let modules = ["=example.test/app", "solo=solo"];
        assert_eq!(
            of("v_test.go", GO, std::slice::from_ref(&dot), &two, &modules),
            (Some(Why::NotUnique), Some(ImportPath))
        );
        let short = case("TestClose", Some("entry"), None, Outcome::Pass);
        let folders = ["go.mod", "a/entry/x_test.go", "b/entry/y_test.go"];
        assert_eq!(
            of(
                "a/entry/x_test.go",
                GO,
                &[short],
                &folders,
                &["=example.test/app"]
            ),
            (Some(Why::NotUnique), Some(ImportPath))
        );
        // The same with `case:`.
        assert_eq!(
            of("t/v.test.js", BY_CASE, &[jest()], &["t/v.test.js"], &[]),
            (Some(Why::ByName), Some(TestPath))
        );
        assert_eq!(
            of(
                "v_test.go",
                "// covers: a#b case:TestClose\n",
                std::slice::from_ref(&dot),
                &two,
                &modules
            ),
            (Some(Why::NotUnique), Some(ImportPath))
        );
        // No setting: the line format, a pair that no row lists, pytest.
        let line = case("closes", None, None, Outcome::Pass);
        assert_eq!(
            of("t/v.test.js", JS, &[line], &["t/v.test.js"], &[]),
            (Some(Why::ByName), None)
        );
        let unlisted = case("closes", Some("a::b"), None, Outcome::Pass);
        assert_eq!(
            of("t/b.test.js", JS, &[unlisted], &["t/b.test.js"], &[]).1,
            None
        );
        let py = case("test_closes", Some("test_v"), None, Outcome::Pass);
        let modules_of_py = ["a/test_v.py", "b/test_v.py"];
        assert_eq!(
            of("a/test_v.py", PY, &[py], &modules_of_py, &[]),
            (Some(Why::NotUnique), None)
        );
        // The row of the defaults of jest-junit is fixable only where the
        // `classname` is a title or a title reading of the test. A word can
        // also be a module of pytest, which no setting of jest-junit changes.
        const GROUP: &str =
            "describe('Valves', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\n";
        let title = case("Valves closes", Some("Valves"), None, Outcome::Pass);
        assert_eq!(
            of("t/v.test.js", GROUP, &[title], &["t/v.test.js"], &[]),
            (Some(Why::ByName), Some(TestPath))
        );
        let module = case("Valves closes", Some("test_v"), None, Outcome::Pass);
        assert_eq!(
            of("t/v.test.js", GROUP, &[module], &["t/v.test.js"], &[]),
            (Some(Why::ByName), None)
        );
        let named = case("closes", Some("test_v"), None, Outcome::Pass);
        assert_eq!(
            of("t/v.test.js", BY_CASE, &[named], &["t/v.test.js"], &[]),
            (Some(Why::ByName), None)
        );
        // A twin: the identity of the test is not unique.
        assert_eq!(
            of("t/v.test.js", TWIN, &[jest()], &["t/v.test.js"], &[]),
            (Some(Why::ByName), None)
        );
        // A word of Go that 2 files of one import path share: the full path
        // does not tell them apart either. And Go with no `go.mod`.
        let copies = ["go.mod", "copy/go.mod", "v_test.go", "copy/v_test.go"];
        let same = ["=example.test/app", "copy=example.test/app"];
        assert_eq!(
            of("v_test.go", GO, std::slice::from_ref(&dot), &copies, &same),
            (Some(Why::NotUnique), None)
        );
        let plain = case("TestClose", Some("valves"), None, Outcome::Pass);
        assert_eq!(
            of(
                "a/valves/x_test.go",
                GO,
                &[plain],
                &["a/valves/x_test.go"],
                &[]
            ),
            (Some(Why::ByName), None)
        );
        // One weak case with no setting in the set: no setting for the bind.
        let mixed = [jest(), case("closes", None, None, Outcome::Pass)];
        assert_eq!(
            of("t/v.test.js", JS, &mixed, &["t/v.test.js"], &[]),
            (Some(Why::ByName), None)
        );
    }

    /// Note 3: a second `case:` of one tag is not lost in silence.
    #[test]
    fn a_second_case_of_a_tag_makes_the_case_not_valid() {
        let cases = |l: &str| {
            let of = |t: Tag| t.case.unwrap_or_default();
            tags_with_case(l).into_iter().map(of).collect::<Vec<_>>()
        };
        assert_eq!(cases("# covers: a#b case:test_x case:test_y"), [""]);
        assert_eq!(
            cases("# covers: a#b, c#d case:test_x, case:test_y"),
            ["", ""]
        );
        // Guard: the quoted form with a second `case:` stays not valid.
        assert_eq!(cases("# covers: a#b case:\"a\" case:\"c\""), [""]);
        // Guard: 2 tags of one line, with one `case:` each, bind both.
        assert_eq!(
            cases("# covers: a#b case:test_x covers: c#d case:test_y"),
            ["test_x", "test_y"]
        );
        // Guard: the text `case:` inside a quoted name is a part of the name.
        assert_eq!(cases("# covers: a#b case:\"a case: b\""), ["a case: b"]);
    }

    #[test]
    fn a_tag_above_a_pytest_test_binds_to_its_case() {
        let text =
            "# covers: requirements/valves#close\ndef test_closes_on_timeout():\n    assert True\n";
        for (outcome, want) in [
            (
                Outcome::Skip,
                Proof::Skipped("test_closes_on_timeout".into()),
            ),
            (
                Outcome::Pass,
                Proof::Passed("test_closes_on_timeout".into(), 1),
            ),
            (
                Outcome::Fail,
                Proof::Failed("test_closes_on_timeout".into()),
            ),
        ] {
            let cases = [case(
                "test_closes_on_timeout",
                Some("tests.test_valves"),
                None,
                outcome,
            )];
            assert_eq!(
                proof(
                    "tests/test_valves.py",
                    text,
                    None,
                    &cases,
                    &["tests/test_valves.py"]
                ),
                want
            );
        }
    }

    #[test]
    fn a_rust_attribute_line_is_code_and_a_nextest_case_binds() {
        // The `mod tests` is in the fixture now: the module path is a full field.
        let text = "mod tests {\n    // covers: requirements/valves#close\n    #[test]\n    fn closes() {\n        assert!(true);\n    }\n}\n";
        // The shape of a unit test of a library (E6): the `classname` is the
        // crate, and the name has the module path.
        let cases = [case(
            "valves::tests::closes",
            Some("app"),
            None,
            Outcome::Pass,
        )];
        assert_eq!(
            proof("src/valves.rs", text, None, &cases, &[]),
            Proof::Passed("valves::tests::closes".into(), 1)
        );
        // The module path is the one of the file: another module binds nothing.
        let cases = [case(
            "pumps::tests::closes",
            Some("app"),
            None,
            Outcome::Pass,
        )];
        assert_eq!(
            proof("src/valves.rs", text, None, &cases, &[]),
            Proof::Unbound
        );
    }

    #[test]
    fn a_jest_string_literal_binds() {
        // The `describe` is in the fixture now: the name of jest-junit is a full
        // field, the titles and the title.
        let text = "describe('Valves', () => {\n  // covers: requirements/valves#close\n  it('closes on timeout', () => {\n    expect(1).toBe(1);\n  });\n});\n";
        let cases = [case(
            "Valves closes on timeout",
            Some("Valves closes on timeout"),
            None,
            Outcome::Pass,
        )];
        assert_eq!(
            proof(
                "tests/valves.test.js",
                text,
                None,
                &cases,
                &["tests/valves.test.js"]
            ),
            Proof::Passed("Valves closes on timeout".into(), 1)
        );
    }

    #[test]
    fn a_go_test_binds_to_its_case_and_its_subtests() {
        let text = "// covers: requirements/valves#close\nfunc TestTimeout(t *testing.T) {\n\tt.Run(\"no_reply\", func(t *testing.T) {})\n}\n";
        let cases = [
            case(
                "TestTimeout",
                Some("example.com/valves"),
                None,
                Outcome::Pass,
            ),
            case(
                "TestTimeout/no_reply",
                Some("example.com/valves"),
                None,
                Outcome::Fail,
            ),
        ];
        assert_eq!(
            proof(
                "valves/sensor_test.go",
                text,
                None,
                &cases,
                &["valves/sensor_test.go"]
            ),
            Proof::Failed("TestTimeout/no_reply".into())
        );
    }

    #[test]
    fn a_java_case_binds_by_the_classname_path() {
        let text = "    // covers: requirements/valves#flush\n    @Test\n    void flushesFirst() {\n        assertTrue(true);\n    }\n}\n";
        let cases = [case(
            "flushesFirst",
            Some("com.example.ValveTest"),
            None,
            Outcome::Pass,
        )];
        let file = "src/test/java/com/example/ValveTest.java";
        assert_eq!(
            proof(file, text, None, &cases, &[file]),
            Proof::Passed("flushesFirst".into(), 1)
        );
    }

    #[test]
    fn a_case_name_binds_by_the_tag_name() {
        // The block has no test, so only `case:` binds.
        let text = "# covers: requirements/valves#close\nVALUE = 1\n";
        let cases = [case(
            "test_closes",
            None,
            Some("tests/test_v.py"),
            Outcome::Pass,
        )];
        assert_eq!(
            proof("tests/test_v.py", text, None, &cases, &[]),
            Proof::Unbound
        );
        assert_eq!(
            proof("tests/test_v.py", text, Some("test_closes"), &cases, &[]),
            Proof::Passed("test_closes".into(), 1)
        );
        let cases = [case("closes on timeout", None, None, Outcome::Skip)];
        assert_eq!(
            proof("t/x.js", text, Some("closes on timeout"), &cases, &[]),
            Proof::Skipped("closes on timeout".into())
        );
    }

    #[test]
    fn the_block_of_a_function_that_is_no_test_does_not_reach_the_next_test() {
        let text = "# covers: requirements/valves#close\ndef check_timeout():\n    assert True\n\ndef test_next():\n    assert True\n";
        let cases = [case(
            "test_next",
            Some("tests.test_valves"),
            None,
            Outcome::Pass,
        )];
        assert_eq!(
            proof(
                "tests/test_valves.py",
                text,
                None,
                &cases,
                &["tests/test_valves.py"]
            ),
            Proof::Unbound
        );
    }

    #[test]
    fn a_tag_in_the_body_of_a_test_does_not_bind_to_the_next_test() {
        let text = "@pytest.mark.skip\ndef test_a():\n    # covers: requirements/valves#close\n    assert True\n\ndef test_b():\n    assert True\n";
        let cases = [case(
            "test_b",
            Some("tests.test_valves"),
            None,
            Outcome::Pass,
        )];
        assert_eq!(
            proof(
                "tests/test_valves.py",
                text,
                None,
                &cases,
                &["tests/test_valves.py"]
            ),
            Proof::Unbound
        );
    }

    #[test]
    fn the_block_ends_at_the_next_tag_and_after_20_lines() {
        let text = "# covers: a#b\nx = 1\n# covers: c#d\ndef test_next():\n    pass\n";
        let cases = [case("test_next", None, None, Outcome::Pass)];
        assert_eq!(
            proof("t/test_x.py", text, None, &cases, &[]),
            Proof::Unbound
        );
        let mut far = String::from("# covers: a#b\ndef helper():\n");
        for _ in 0..25 {
            far.push_str("    pass\n");
        }
        far.push_str("    test_next()\n");
        assert_eq!(
            proof("t/test_x.py", &far, None, &cases, &[]),
            Proof::Unbound
        );
    }

    #[test]
    fn stacked_tags_bind_to_the_same_test() {
        let text = "# covers: a#b\n# covers: c#d\ndef test_x():\n    pass\n";
        let cases = [case("test_x", None, None, Outcome::Pass)];
        assert_eq!(
            proof("t/test_x.py", text, None, &cases, &[]),
            Proof::Passed("test_x".into(), 1)
        );
    }

    #[test]
    fn a_case_with_a_classname_binds_only_the_file_that_the_classname_names() {
        let text = "# covers: requirements/valves#close\ndef test_init():\n    pass\n";
        let cases = [
            case("test_init", Some("tests.test_a"), None, Outcome::Skip),
            case("test_init", Some("tests.test_b"), None, Outcome::Pass),
        ];
        let files = ["tests/test_a.py", "tests/test_b.py"];
        assert_eq!(
            proof("tests/test_a.py", text, None, &cases, &files),
            Proof::Skipped("test_init".into())
        );
        assert_eq!(
            proof("tests/test_b.py", text, None, &cases, &files),
            Proof::Passed("test_init".into(), 1)
        );
    }

    /// The bind of the first tag of `text` in the file `path`, to the cases.
    fn bind_of(
        path: &str,
        text: &str,
        case_name: Option<&str>,
        cases: &[Case],
        files: &[&str],
    ) -> (Proof, Bind) {
        let lines: Vec<&str> = text.lines().collect();
        let tag = lines.iter().position(|l| l.contains("covers:")).unwrap();
        let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
        Binder::new(cases, &files).bind(path, &lines, tag, case_name)
    }

    // The fit by name only went: the `classname` of pytest is a full field, so a
    // case with another one is another test.
    #[test]
    fn a_classname_that_names_another_module_is_another_test() {
        let text = "# covers: requirements/valves#close\ndef test_init():\n    pass\n";
        let cases = [case(
            "test_init",
            Some("unrelated.name"),
            None,
            Outcome::Pass,
        )];
        let (proof, bind) = bind_of("tests/test_a.py", text, None, &cases, &["tests/test_a.py"]);
        assert_eq!(proof, Proof::Unbound);
        assert_eq!(bind.reason, Some(Reason::NoCase));
    }

    /// The table of the file rule (design 0.8.1, D82 item 6): the test file of
    /// the tag, the other test files, the `classname` and the `file` of the
    /// case, and how the case fits.
    #[test]
    fn the_file_rule_fits_the_case_of_each_runner_to_its_test_file() {
        let py = "# covers: a#b\ndef test_x():\n    pass\n";
        let rs = "// covers: a#b\n#[test]\nfn test_x() {\n}\n";
        let go = "// covers: a#b\nfunc TestX(t *testing.T) {\n}\n";
        let java = "package com.example;\n\nclass ValveTest {\n    // covers: a#b\n    @Test\n    void testX() {\n    }\n}\n";
        let nested = "package com.example;\n\nclass ValveTest {\n    class Inner {\n        // covers: a#b\n        @Test\n        void testX() {\n        }\n    }\n}\n";
        let dotnet = "public class ValveTest {\n    // covers: a#b\n    [Fact] public void testX() {\n    }\n}\n";
        let py_class = "class TestA:\n    # covers: a#b\n    def test_x(self):\n        pass\n";
        let js = "describe('V', () => {\n  // covers: a#b\n  it('x', () => {\n  });\n});\n";
        type Row<'a> = (
            &'a str,
            &'a str,
            &'a [&'a str],
            &'a str,
            Option<&'a str>,
            Option<&'a str>,
            Option<Fit>,
        );
        // (tag file, text, all test files, name, classname, file, the fit)
        let rows: Vec<Row> = vec![
            // pytest: the dotted path, with a class after the module.
            (
                "tests/test_a.py",
                py,
                &["tests/test_a.py", "tests/test_b.py"],
                "test_x",
                Some("tests.test_a"),
                None,
                Some(Fit::Classname),
            ),
            (
                "tests/test_a.py",
                py,
                &["tests/test_a.py", "tests/test_b.py"],
                "test_x",
                Some("tests.test_b"),
                None,
                None,
            ),
            (
                "tests/test_a.py",
                py,
                &["tests/test_a.py"],
                "test_x",
                Some("tests.test_a.TestA"),
                None,
                // Changed: the class chain is a full field.
                None,
            ),
            (
                "tests/test_a.py",
                py_class,
                &["tests/test_a.py"],
                "test_x",
                Some("tests.test_a.TestA"),
                None,
                Some(Fit::Classname),
            ),
            // pytest xunit1 and PHPUnit: the file.
            (
                "tests/test_a.py",
                py,
                &["tests/test_a.py"],
                "test_x",
                Some("tests.test_a"),
                Some("tests/test_a.py"),
                Some(Fit::File),
            ),
            (
                "tests/test_a.py",
                py,
                &["tests/test_a.py", "tests/test_b.py"],
                "test_x",
                None,
                Some("/work/app/tests/test_b.py"),
                None,
            ),
            // cargo-nextest: the binary id, and a `main` file in a folder.
            (
                "tests/valves.rs",
                rs,
                &["tests/valves.rs", "tests/pumps.rs"],
                "test_x",
                Some("app::valves"),
                None,
                Some(Fit::Classname),
            ),
            (
                "tests/valves.rs",
                rs,
                &["tests/valves.rs", "tests/pumps.rs"],
                "test_x",
                Some("app::pumps"),
                None,
                None,
            ),
            (
                "tests/valves/main.rs",
                rs,
                &["tests/valves/main.rs"],
                "test_x",
                Some("app::test/valves"),
                None,
                Some(Fit::Classname),
            ),
            // Vitest: the path of the file.
            (
                "tests/valves.test.ts",
                js,
                &["tests/valves.test.ts", "tests/pumps.test.ts"],
                "V > x",
                Some("tests/valves.test.ts"),
                None,
                Some(Fit::Classname),
            ),
            (
                "tests/valves.test.ts",
                js,
                &["tests/valves.test.ts", "tests/pumps.test.ts"],
                "V > x",
                Some("tests/pumps.test.ts"),
                None,
                None,
            ),
            // Go: the longest folder that ends the package path.
            (
                "valves/sensor_test.go",
                go,
                &["valves/sensor_test.go", "pumps/sensor_test.go"],
                "TestX",
                Some("example.org/app/valves"),
                None,
                Some(Fit::Classname),
            ),
            (
                "valves/sensor_test.go",
                go,
                &["valves/sensor_test.go", "app/valves/sensor_test.go"],
                "TestX",
                Some("example.org/app/valves"),
                None,
                // Changed: with no `go.mod`, 2 folders end the `classname`, and
                // the longest one no longer wins.
                Some(Fit::Name),
            ),
            (
                "app/valves/sensor_test.go",
                go,
                &["valves/sensor_test.go", "app/valves/sensor_test.go"],
                "TestX",
                Some("example.org/app/valves"),
                None,
                Some(Fit::Name),
            ),
            // gotestsum, the short form: one segment ends the folder.
            (
                "valves/sensor_test.go",
                go,
                &["valves/sensor_test.go", "pumps/sensor_test.go"],
                "TestX",
                Some("valves"),
                None,
                Some(Fit::Classname),
            ),
            // The package path of a Go module with no folder of a test file.
            (
                "valves/sensor_test.go",
                go,
                &["valves/sensor_test.go"],
                "TestX",
                Some("example.org/app"),
                None,
                // Changed: the folder of the tag does not end the import path.
                None,
            ),
            // Java and Kotlin: the class with its package, and an inner class.
            (
                "src/test/java/com/example/ValveTest.java",
                java,
                &["src/test/java/com/example/ValveTest.java"],
                "testX",
                Some("com.example.ValveTest"),
                None,
                Some(Fit::Classname),
            ),
            (
                "src/test/java/com/example/ValveTest.java",
                java,
                &["src/test/java/com/example/ValveTest.java"],
                "testX",
                Some("com.example.ValveTest$Inner"),
                None,
                // Changed: the nested class is a full field.
                None,
            ),
            (
                "src/test/java/com/example/ValveTest.java",
                nested,
                &["src/test/java/com/example/ValveTest.java"],
                "testX",
                Some("com.example.ValveTest$Inner"),
                None,
                Some(Fit::Classname),
            ),
            // .NET with a namespace that the folders do not follow.
            (
                "tests/ValveTest.cs",
                dotnet,
                &["tests/ValveTest.cs"],
                "testX",
                Some("Valves.Tests.ValveTest"),
                None,
                Some(Fit::Name),
            ),
            // jest-junit with its defaults: the classname is the title.
            (
                "tests/valves.test.js",
                js,
                &["tests/valves.test.js"],
                "V x",
                Some("V x"),
                None,
                Some(Fit::Name),
            ),
            // The line format: no file and no classname.
            (
                "tests/test_a.py",
                py,
                &["tests/test_a.py"],
                "test_x",
                None,
                None,
                Some(Fit::Name),
            ),
        ];
        // The other test file of Vitest defines the test of the tag: rule 1
        // leaves its case out only where it can read the definition.
        let read = |p: &str| {
            (p == "tests/pumps.test.ts")
                .then(|| "describe('V', () => {\n  it('x', () => {\n  });\n});\n".to_string())
        };
        for (path, text, files, name, classname, file, want) in rows {
            let cases = [case(name, classname, file, Outcome::Pass)];
            let lines: Vec<&str> = text.lines().collect();
            let tag = lines.iter().position(|l| l.contains("covers:")).unwrap();
            let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
            let (proof, bind) =
                Binder::new(&cases, &files).bind_with(path, &lines, tag, None, &read);
            assert_eq!(bind.fit, want, "{path} / {classname:?} / {file:?}");
            assert_eq!(
                proof != Proof::Unbound,
                want.is_some(),
                "{path} / {classname:?} / {file:?}"
            );
            assert_eq!(bind.by_name, want == Some(Fit::Name), "{classname:?}");
        }
    }

    // The drop of the cases that fit by name only went: such a case is a weak
    // link, and it takes part in the worst case.
    #[test]
    fn a_case_that_fits_the_file_does_not_hide_a_case_with_no_full_field() {
        let text = "# covers: a#b\ndef test_init():\n    pass\n";
        let cases = [
            case("test_init", Some("tests.test_a"), None, Outcome::Skip),
            case("test_init", None, None, Outcome::Pass),
        ];
        let (proof, bind) = bind_of("tests/test_a.py", text, None, &cases, &["tests/test_a.py"]);
        assert_eq!(proof, Proof::Skipped("test_init".into()));
        assert_eq!(bind.fit, Some(Fit::Classname));
        assert_eq!(bind.cases, 2);
        assert_eq!(bind.why, Some(Why::ByName));
    }

    // The shared set of 2 tests of one name went: the class chain is a full
    // field, so the case of the other class is another test.
    #[test]
    fn a_test_of_the_same_name_in_another_class_is_another_test() {
        let text = "class A:\n    # covers: a#b\n    def test_init(self):\n        pass\n\nclass B:\n    def test_init(self):\n        pass\n";
        let two = |a, b| {
            [
                case("test_init", Some("tests.test_a.A"), None, a),
                case("test_init", Some("tests.test_a.B"), None, b),
            ]
        };
        let files = ["tests/test_a.py"];
        for (own, other, want) in [
            (
                Outcome::Skip,
                Outcome::Pass,
                Proof::Skipped("test_init".into()),
            ),
            (
                Outcome::Pass,
                Outcome::Fail,
                Proof::Passed("test_init".into(), 1),
            ),
            (
                Outcome::Fail,
                Outcome::Pass,
                Proof::Failed("test_init".into()),
            ),
        ] {
            let (proof, bind) = bind_of("tests/test_a.py", text, None, &two(own, other), &files);
            assert_eq!(proof, want);
            assert!(!bind.shared && !bind.by_name && bind.cases == 1, "{bind:?}");
        }
        // The module-level test is neither of the 2 tests of a class.
        let one = "# covers: a#b\ndef test_init():\n    pass\n";
        let (proof, bind) = bind_of(
            "tests/test_a.py",
            one,
            None,
            &two(Outcome::Pass, Outcome::Pass),
            &files,
        );
        assert_eq!(proof, Proof::Unbound);
        assert_eq!(bind.reason, Some(Reason::NoCase));
    }

    // The tag is below a `describe` now: for a top-level `it`, `V closes` is
    // another test, and so is `W closes`.
    #[test]
    fn the_cases_of_jest_junit_with_its_defaults_are_weak_and_another_title_is_another_test() {
        let text = "describe('V', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\n";
        let files = ["tests/v.test.js"];
        let run = |name: &str, report: &str, outcome| Case {
            report: report.to_string(),
            ..case(name, Some(name), None, outcome)
        };
        // One case in 3 reports: one case.
        let cases = [
            run("V closes", "a", Outcome::Pass),
            run("V closes", "b", Outcome::Pass),
            run("V closes", "c", Outcome::Pass),
        ];
        let (proof, bind) = bind_of("tests/v.test.js", text, None, &cases, &files);
        assert_eq!(proof, Proof::Passed("V closes".into(), 3));
        assert!(bind.by_name && !bind.shared);
        // The same case twice in one report: 2 cases that share their name.
        let cases = [
            run("V closes", "a", Outcome::Skip),
            run("V closes", "a", Outcome::Pass),
        ];
        let (proof, bind) = bind_of("tests/v.test.js", text, None, &cases, &files);
        assert_eq!(proof, Proof::Skipped("V closes".into()));
        assert!(bind.shared);
        // Another title is another test.
        let cases = [
            run("V closes", "a", Outcome::Pass),
            run("W closes", "a", Outcome::Skip),
        ];
        let (proof, bind) = bind_of("tests/v.test.js", text, None, &cases, &files);
        assert_eq!(proof, Proof::Passed("V closes".into(), 1));
        assert!(bind.by_name && bind.cases == 1);
    }

    #[test]
    fn case_is_exact_and_a_unique_name_is_an_exact_bind() {
        let text = "# covers: a#b case:closes\nVALUE = 1\n";
        let cases = [case("V closes", None, None, Outcome::Pass)];
        let (proof, bind) = bind_of("t/test_a.py", text, Some("closes"), &cases, &[]);
        assert_eq!(proof, Proof::Unbound);
        assert_eq!(bind.reason, Some(Reason::NoCase));
        assert_eq!(bind.near, ["V closes"]);
        let (proof, bind) = bind_of("t/test_a.py", text, Some("V closes"), &cases, &[]);
        assert_eq!(proof, Proof::Passed("V closes".into(), 1));
        assert_eq!(bind.by, By::Case);
        assert_eq!(bind.fit, Some(Fit::Name));
        // Changed: one case of the name with no full field is weak too, because
        // the case of the tag can be absent.
        assert!(bind.by_name && !bind.shared);
        // 2 cases of the name in 2 files: a bind by name, and a shared set.
        let cases = [
            case("V closes", Some("V closes"), None, Outcome::Pass),
            case("V closes", Some("V closes"), None, Outcome::Skip),
        ];
        let (proof, bind) = bind_of("t/test_a.py", text, Some("V closes"), &cases, &[]);
        assert_eq!(proof, Proof::Skipped("V closes".into()));
        assert!(bind.by_name && bind.shared);
        // A case with a `classname` of another test file stays as a weak link.
        // Changed: the case of the file no longer hides it.
        let cases = [
            case("T", Some("tests.test_b"), None, Outcome::Pass),
            case("T", Some("tests.test_a"), None, Outcome::Skip),
        ];
        let files = ["tests/test_a.py", "tests/test_b.py"];
        let (proof, bind) = bind_of("tests/test_a.py", text, Some("T"), &cases, &files);
        assert_eq!(proof, Proof::Skipped("T".into()));
        assert_eq!(bind.fit, Some(Fit::Classname));
        assert!(bind.by_name && bind.cases == 2);
        // A case with a file binds only when the file is the file of the tag.
        let cases = [case("T", None, Some("tests/test_b.py"), Outcome::Pass)];
        let (proof, _) = bind_of("tests/test_a.py", text, Some("T"), &cases, &files);
        assert_eq!(proof, Proof::Unbound);
    }

    #[test]
    fn a_case_with_a_file_binds_only_a_tag_of_that_file() {
        let text = "# covers: requirements/valves#close\ndef test_init():\n    pass\n";
        let cases = [
            case(
                "test_init",
                None,
                Some("/work/tests/test_a.py"),
                Outcome::Skip,
            ),
            case("test_init", None, Some("tests/test_b.py"), Outcome::Pass),
        ];
        assert_eq!(
            proof("tests/test_a.py", text, None, &cases, &[]),
            Proof::Skipped("test_init".into())
        );
    }

    /// The table of the name forms (design 0.8.1, D82 item 4). Each row is the
    /// text of a test, the name of a case and the result: true when the case
    /// names the test under the tag.
    #[test]
    fn the_name_forms_table_names_each_test_and_not_its_neighbor() {
        let def = |n: &str| format!("# covers: a#b\ndef {n}():\n    pass\n");
        let func = |n: &str| format!("// covers: a#b\nfunc {n}(t *testing.T) {{\n}}\n");
        let rust = |n: &str| format!("// covers: a#b\n#[test]\nfn {n}() {{\n}}\n");
        let java = |n: &str| format!("// covers: a#b\n@Test\nvoid {n}() {{\n}}\n");
        let call = |n: &str| format!("// covers: a#b\nit('{n}', () => {{\n}});\n");
        let kotlin = |n: &str| format!("// covers: a#b\n@Test fun `{n}`() {{\n}}\n");
        let method = |n: &str| {
            format!(
                "func TestValveSuite(t *testing.T) {{\n\tsuite.Run(t, new(ValveSuite))\n}}\n\n// covers: a#b\nfunc (s *ValveSuite) {n}() {{\n}}\n"
            )
        };
        // No suite function runs the type: the method binds no case.
        let lone = |n: &str| format!("// covers: a#b\nfunc (s *ValveSuite) {n}() {{\n}}\n");
        let rows: Vec<(String, &str, bool)> = vec![
            // A Kotlin name with spaces, with and without the `()` of the report.
            (kotlin("closes on timeout"), "closes on timeout()", true),
            (kotlin("closes on timeout"), "closes on timeout", true),
            (
                kotlin("closes on timeout"),
                "ValveTest closes on timeout()",
                true,
            ),
            (kotlin("closes on timeout"), "closes on timeouts()", false),
            // A Go method of a suite: the case is `<Test function>/<method>`.
            (method("TestCloses"), "TestValveSuite/TestCloses", true),
            (
                method("TestCloses"),
                "TestValveSuite/TestCloses/case_1",
                true,
            ),
            // The suite function must be the one that runs the type.
            (method("TestCloses"), "TestBSuite/TestCloses", false),
            (method("TestCloses"), "ValveSuite/TestCloses", false),
            (method("TestCloses"), "TestCloses", false),
            (lone("TestCloses"), "TestValveSuite/TestCloses", false),
            // A parameterized case of a Kotlin name in backticks.
            (kotlin("closes"), "closes(int) [1] 3", true),
            (
                kotlin("closes on timeout"),
                "closes on timeout(int) [1] 3",
                true,
            ),
            (kotlin("closes"), "closed(int) [1] 3", false),
            // The `()` of a report is no part of a JavaScript name.
            (call("flushes"), "Valves > flushes", true),
            (call("flushes"), "Valves > flushes (slow)", false),
            (call("flushes"), "Valves > flushes()", false),
            (method("TestCloses"), "TestValveSuite/TestOther", false),
            (method("TestCloses"), "TestValveSuite", false),
            (method("TestCloses"), "TestValveSuite/TestClosesLate", false),
            // Parameters, subtests, module paths, data sets and class paths.
            (def("test_closes"), "test_closes[1-2]", true),
            (def("test_closes"), "test_closes", true),
            (rust("closes"), "tests::closes", true),
            (rust("closes"), "closes::case_1", true),
            (func("TestTimeout"), "TestTimeout/no_reply", true),
            (java("test1"), "test1(String) [1] a", true),
            (java("testOne"), "testOne with data set #0", true),
            (java("ClosesOnTimeout"), "ValveTest.ClosesOnTimeout", true),
            // A name that only starts or ends like the test is not the test.
            (def("test_x"), "test_x_slow", false),
            (def("test_x"), "slow_test_x", false),
            (rust("closes"), "tests::closes_late", false),
            (rust("closes"), "Valves closes", false),
            // The form call: the literal, after a space, `>` or `\u{203a}`.
            (call("closes on timeout"), "closes on timeout", true),
            (call("closes on timeout"), "Valves closes on timeout", true),
            (
                call("closes on timeout"),
                "Valves > closes on timeout",
                true,
            ),
            (
                call("closes on timeout"),
                "Valves \u{203a} closes on timeout",
                true,
            ),
            (call("closes"), "Valves not closes", true),
            (call("closes on timeout"), "closes on timeouts", false),
            (call("closes on timeout"), "recloseson timeout", false),
        ];
        for (text, name, bound) in rows {
            let cases = [case(name, None, None, Outcome::Pass)];
            let got = proof("tests/x_test.src", &text, None, &cases, &[]);
            let want = if bound {
                Proof::Passed(name.to_string(), 1)
            } else {
                Proof::Unbound
            };
            assert_eq!(got, want, "{text:?} / {name}");
        }
    }

    fn test_name(name: &str, call: bool) -> TestName {
        TestName {
            name: name.to_string(),
            call,
            bt: false,
            recv: None,
        }
    }

    /// What the first tag of a text stands above.
    fn under(text: &str) -> Under {
        let lines: Vec<&str> = text.lines().collect();
        let tag = lines.iter().position(|l| l.contains("covers:")).unwrap();
        under_tag(&lines, tag)
    }

    #[test]
    fn the_scan_reads_the_test_under_a_tag_in_each_form() {
        let def = |n: &str| Under::Test(test_name(n, false));
        let call = |n: &str| Under::Test(test_name(n, true));
        let rows: Vec<(&str, Under)> = vec![
            // The form def.
            ("# covers: a#b\ndef test_x():\n    pass\n", def("test_x")),
            ("# covers: a#b\nasync def test_x(a):\n", def("test_x")),
            // A multi-line decorator, and 2 decorators.
            (
                "# covers: a#b\n@pytest.mark.parametrize(\n    \"a, b\",\n    [(1, 2)],\n)\n@pytest.mark.slow\ndef test_x(a, b):\n",
                def("test_x"),
            ),
            // The form fn, with attributes and modifiers.
            (
                "// covers: a#b\n#[test]\n#[should_panic(expected = \"x\")]\npub(crate) async fn closes() {\n",
                def("closes"),
            ),
            // The form func, with a receiver.
            (
                "// covers: a#b\nfunc TestTimeout(t *testing.T) {\n",
                def("TestTimeout"),
            ),
            (
                "// covers: a#b\nfunc (s *Suite) TestTimeout() {\n",
                Under::Test(TestName {
                    name: "TestTimeout".into(),
                    call: false,
                    bt: false,
                    recv: Some("Suite".into()),
                }),
            ),
            // The form call, with its suffixes.
            ("// covers: a#b\nit('closes', () => {\n", call("closes")),
            (
                "// covers: a#b\ntest.only(\"closes on timeout\", async () => {\n",
                call("closes on timeout"),
            ),
            ("# covers: a#b\nit \"closes\" do\n", call("closes")),
            (
                "// covers: a#b\nit.skip(`closes`, () => {\n",
                call("closes"),
            ),
            // The form method.
            (
                "// covers: a#b\n@Test\n@DisplayName(\"closes\")\nvoid flushesFirst() {\n",
                def("flushesFirst"),
            ),
            ("// covers: a#b\n@Test fun closes() {\n", def("closes")),
            (
                "// covers: a#b\n@Test fun `closes on timeout`() {\n",
                Under::Test(TestName {
                    name: "closes on timeout".into(),
                    call: true,
                    bt: true,
                    recv: None,
                }),
            ),
            (
                "// covers: a#b\n[Fact] public void ClosesOnTimeout()\n",
                def("ClosesOnTimeout"),
            ),
            (
                "// covers: a#b\n[Theory]\n[InlineData(1)]\npublic async Task Closes(int a)\n",
                def("Closes"),
            ),
            (
                "// covers: a#b\npublic function testClosesOnTimeout()\n",
                def("testClosesOnTimeout"),
            ),
            // A definition on the line of the tag, before the text.
            ("def test_x():  # covers: a#b\n    pass\n", def("test_x")),
            ("@Test fun closes() { // covers: a#b\n}\n", def("closes")),
            // A doc comment, and a comment with words before the tag, are no
            // definition: the scan goes on below.
            ("/// covers: a#b\n#[test]\nfn closes() {\n", def("closes")),
            ("// This test covers: a#b\ndef test_x():\n", def("test_x")),
            ("/* The test covers: a#b */\n@Test\nvoid x() {\n", def("x")),
            ("# a note, covers: a#b\ndef test_x():\n", def("test_x")),
            // A comment or blank lines between the tag and the test.
            (
                "# covers: a#b\n# more text\n\n# covers: c#d\ndef test_x():\n",
                def("test_x"),
            ),
            (
                "/**\n * covers: a#b\n */\n@Test\nvoid closes() {\n",
                def("closes"),
            ),
            // A byte order mark before the tag of line 1.
            ("\u{feff}// covers: a#b\ndef test_x():\n", def("test_x")),
            ("\u{feff}# covers: a#b\ndef test_x():\n", def("test_x")),
            ("\u{feff}/* covers: a#b */\n@Test\nvoid x() {\n", def("x")),
            // A group.
            ("// covers: a#b\ndescribe('Valves', () => {\n", Under::Group),
            ("# covers: a#b\nclass TestValves:\n", Under::Group),
            ("// covers: a#b\nmod tests {\n", Under::Group),
            ("// covers: a#b\npublic class ValveTest {\n", Under::Group),
            ("# covers: a#b\ncontext \"valves\" do\n", Under::Group),
            // A template.
            (
                "// covers: a#b\nit.each(rows)('closes %s', (r) => {\n",
                Under::Template("closes %s".into()),
            ),
            (
                "// covers: a#b\ntest.each`\n",
                Under::Template(String::new()),
            ),
            (
                "// covers: a#b\nit('closes ${name}', () => {\n",
                Under::Template("closes ${name}".into()),
            ),
            (
                "# covers: a#b\nit \"closes #{name}\" do\n",
                Under::Template("closes #{name}".into()),
            ),
            // No test.
            (
                "// covers: a#b\nimport { describe, it } from 'vitest'\n",
                Under::NoTest(Some(2)),
            ),
            ("# covers: a#b\nx = 1\n", Under::NoTest(Some(2))),
            ("# covers: a#b\n", Under::NoTest(None)),
            (
                "def test_a():\n    # covers: a#b\n    assert True\n\ndef test_b():\n",
                Under::NoTest(Some(3)),
            ),
            // The body of a test, then a test with less indent.
            (
                "def test_a():\n    # covers: a#b\n\ndef test_b():\n",
                Under::NoTest(Some(4)),
            ),
            ("# covers: a#b\n@Test\n", Under::NoTest(None)),
        ];
        for (text, want) in rows {
            assert_eq!(under(text), want, "{text:?}");
        }
    }

    /// Rule 1 of the change `bind-fixes`: a call head that ends with `(` has its
    /// title on the next code line. Each row gives the head on 1 line and on 2
    /// lines: the scan reads the same test from both.
    #[test]
    fn the_scan_reads_a_call_head_over_2_lines() {
        let call = |n: &str| Under::Test(test_name(n, true));
        let rows: Vec<(&str, &str, Under)> = vec![
            (
                "// covers: a#b\nit('closes', () => {\n",
                "// covers: a#b\nit(\n  'closes', () => {\n",
                call("closes"),
            ),
            (
                "// covers: a#b\ntest(\"closes on timeout\", async () => {\n",
                "// covers: a#b\ntest(\n  \"closes on timeout\",\n  async () => {\n",
                call("closes on timeout"),
            ),
            (
                "// covers: a#b\nspecify('closes', () => {\n",
                "// covers: a#b\nspecify(\n  'closes',\n  () => {\n",
                call("closes"),
            ),
            (
                "// covers: a#b\nit.only('closes', () => {\n",
                "// covers: a#b\nit.only(\n  'closes',\n  () => {\n",
                call("closes"),
            ),
            (
                "// covers: a#b\ntest.skip(`closes`, () => {\n",
                "// covers: a#b\ntest.skip(\n  `closes`,\n  () => {\n",
                call("closes"),
            ),
            (
                "// covers: a#b\nit.concurrent('closes', async () => {\n",
                "// covers: a#b\nit.concurrent(\n  'closes',\n  async () => {\n",
                call("closes"),
            ),
            (
                "// covers: a#b\nit.runIf(ok)('closes', () => {\n",
                "// covers: a#b\nit.runIf(ok)(\n  'closes',\n  () => {\n",
                call("closes"),
            ),
            // Ruby, and a modifier before the call.
            (
                "# covers: a#b\nit(\"closes\") do\n",
                "# covers: a#b\nit(\n  \"closes\"\n) do\n",
                call("closes"),
            ),
            (
                "# covers: a#b\nscenario('closes') do\n",
                "# covers: a#b\nscenario(\n  'closes'\n) do\n",
                call("closes"),
            ),
            // A blank line or a comment between the head and the title.
            (
                "// covers: a#b\nit('closes', () => {\n",
                "// covers: a#b\nit(\n\n  // the title\n  'closes',\n  () => {\n",
                call("closes"),
            ),
            // A template: the table, then the title on the next line.
            (
                "// covers: a#b\nit.each(rows)('closes %s', (r) => {\n",
                "// covers: a#b\nit.each(rows)(\n  'closes %s',\n  (r) => {\n",
                Under::Template("closes %s".into()),
            ),
            (
                "// covers: a#b\nit('closes ${name}', () => {\n",
                "// covers: a#b\nit(\n  'closes ${name}',\n  () => {\n",
                Under::Template("closes ${name}".into()),
            ),
            // A table over more than 1 line: the title is a template of the file.
            (
                "// covers: a#b\nit.each(\n  [[1], [2]],\n)(\n  'closes %s',\n  (r) => {\n",
                "// covers: a#b\nit.each(\n  [[1], [2]],\n)(\n  'closes %s',\n  (r) => {\n",
                Under::Template(String::new()),
            ),
            // A group head: a tag above it binds no test.
            (
                "// covers: a#b\ndescribe('Valves', () => {\n",
                "// covers: a#b\ndescribe(\n  'Valves',\n  () => {\n",
                Under::Group,
            ),
            (
                "// covers: a#b\ntest.describe('Valves', () => {\n",
                "// covers: a#b\ntest.describe(\n  'Valves',\n  () => {\n",
                Under::Group,
            ),
            // A title that is no literal is no test, on 1 line and on 2 lines.
            (
                "// covers: a#b\nit(title, () => {\n",
                "// covers: a#b\nit(\n  title,\n  () => {\n",
                Under::NoTest(Some(2)),
            ),
            // The head at the end of the file has no title.
            (
                "// covers: a#b\nit(\n",
                "// covers: a#b\nit(\n",
                Under::NoTest(Some(2)),
            ),
            // A method head over 2 lines is the same method (guard).
            (
                "// covers: a#b\n@Test\nvoid closes(int a) {\n",
                "// covers: a#b\n@Test\nvoid closes(\n    int a) {\n",
                def_of("closes"),
            ),
        ];
        for (one, two, want) in rows {
            assert_eq!(under(one), want, "1 line: {one:?}");
            assert_eq!(under(two), want, "2 lines: {two:?}");
        }
    }

    fn def_of(name: &str) -> Under {
        Under::Test(test_name(name, false))
    }

    #[test]
    fn the_scan_reads_at_most_50_lines() {
        let far = format!("# covers: a#b\n{}def test_x():\n", "# text\n".repeat(60));
        assert_eq!(under(&far), Under::NoTest(None));
        let near = format!("# covers: a#b\n{}def test_x():\n", "# text\n".repeat(40));
        assert_eq!(under(&near), Under::Test(test_name("test_x", false)));
    }

    #[test]
    fn the_tests_of_a_file_are_the_definition_lines() {
        let text = "import it\n\ndescribe('Valves', () => {\n  it('closes', () => {\n    expect(1);\n  });\n\n  it('never closes', () => {\n  });\n});\n";
        let lines: Vec<&str> = text.lines().collect();
        let names: Vec<TestName> = tests_of(&lines).0.into_iter().map(|f| f.test).collect();
        assert_eq!(
            names,
            [test_name("closes", true), test_name("never closes", true)]
        );
    }

    // The strength of a name match went: the identity decides what a case is,
    // and `name_match` only says which cases to read.
    #[test]
    fn the_name_of_a_test_is_a_whole_segment_of_the_name_of_the_case() {
        let call = test_name("closes", true);
        let def = test_name("closes", false);
        // The form call: the whole name, a whole segment after a separator, or
        // the end after a space.
        for name in [
            "closes",
            "Valves > closes",
            "Valves \u{203a} closes",
            "Valves > closes > more",
            "Valves closes",
        ] {
            assert!(name_match(name, &call), "{name}");
        }
        // A name that has a segment of ` > ` never matches by its last word.
        for name in [
            "Valves > fast closes",
            "Valves reopens",
            "Valves closes now",
            "closes (slow)",
            "closes()",
        ] {
            assert!(!name_match(name, &call), "{name}");
        }
        // An identifier: a whole segment before its parameters. A space is no
        // separator, and a tail starts right after the name.
        for name in [
            "closes",
            "tests::closes",
            "closes::case_1",
            "closes[1-2]",
            "closes/no_reply",
            "closes(int) [1] a",
            "closes with data set #0",
        ] {
            assert!(name_match(name, &def), "{name}");
        }
        assert!(!name_match("Valves closes", &def));
        assert!(!name_match("closes_late", &def));
        let upper = test_name("Closes", false);
        assert!(!name_match("Closes when cold", &upper));
        assert!(!name_match("Closes (cold)", &upper));
        // A Kotlin name in backticks is whole, and the parameters follow it.
        let kt = TestName {
            bt: true,
            ..test_name("stops (fast)", true)
        };
        for name in ["stops (fast)", "stops (fast)()", "stops (fast)(int) [1] 3"] {
            assert!(name_match(name, &kt), "{name}");
        }
        assert!(!name_match("stops()", &kt));
    }

    #[test]
    fn the_index_finds_each_case_that_the_matcher_accepts() {
        // The index is only a filter: a key that is missing gives a silent
        // `no-case`. Each pair that `name_match` accepts must come out of it.
        let pairs: Vec<(TestName, &str)> = vec![
            (test_name("closes", true), "closes"),
            (test_name("closes", true), "Valves > closes"),
            (test_name("closes", true), "Valves \u{203a} closes > more"),
            (test_name("closes", true), "Valves closes"),
            (
                test_name("handles v1.2 input", true),
                "A > handles v1.2 input",
            ),
            (test_name("closes", false), "tests::closes"),
            (test_name("closes", false), "closes::case_1"),
            (test_name("closes", false), "closes[1-2]"),
            (test_name("closes", false), "closes(int) [1] a"),
            (test_name("closes", false), "closes with data set #0"),
            (test_name("closes", false), "Suite/closes"),
            (test_name("closes", false), "ValveTest.closes"),
            (test_name("closes", false), "ValveTest#closes"),
            (
                TestName {
                    bt: true,
                    ..test_name("stops (fast)", true)
                },
                "stops (fast)(int) [1] 3",
            ),
            (
                TestName {
                    bt: true,
                    ..test_name("closes on timeout", true)
                },
                "ValveTest closes on timeout()",
            ),
            (
                TestName {
                    recv: Some("Suite".into()),
                    ..test_name("TestCloses", false)
                },
                "TestSuite/TestCloses/sub",
            ),
        ];
        for (test, name) in pairs {
            assert!(name_match(name, &test), "{name} / {}", test.name);
            let cases = [case(name, None, None, Outcome::Pass)];
            let binder = Binder::new(&cases, &[]);
            assert_eq!(binder.named_by(&test), [0], "{name} / {}", test.name);
        }
    }

    #[test]
    fn a_long_case_name_has_few_keys() {
        // 8,000 dots, and 1,200 times `(a.`: the keys of such a name grew with
        // the square of its separators (73 s and 65 s before the cap).
        let text = "# covers: a#b\ndef test_closes():\n    pass\n";
        let names = [
            format!("test_closes{}", ".".repeat(8_000)),
            format!("test_closes{}", "(a.".repeat(1_200)),
        ];
        for name in names {
            assert!(is_long(&name));
            let cases = [case(&name, Some("tests.test_a"), None, Outcome::Pass)];
            // The maps of the names hold at most 67 keys of a name, and the map
            // of the long names holds the first and the last 33 segments of its
            // head, and 2 last words.
            let binder = Binder::new(&cases, &[]);
            let (keys, long) = (binder.entries(), binder.long.entries());
            assert!(keys <= 67 && long <= 68, "{keys} keys and {long} long keys");
            let (proof, bind) =
                bind_of("tests/test_a.py", text, None, &cases, &["tests/test_a.py"]);
            assert_eq!(proof, Proof::Unbound);
            assert_eq!(bind.reason, Some(Reason::LongName));
            // The whole name still binds by `case:`.
            let (proof, _) = bind_of(
                "tests/test_a.py",
                &format!("# covers: a#b case:\"{name}\"\n"),
                Some(&name),
                &cases,
                &["tests/test_a.py"],
            );
            assert_eq!(proof, Proof::Passed(name.clone(), 1));
        }
        // A long case of another test, or of another file, is no reason: the
        // tag has no case, and the reason stays `no-case`.
        let other = [case(
            &format!("test_other{}", ".".repeat(8_000)),
            Some("tests.test_a"),
            None,
            Outcome::Pass,
        )];
        let (_, bind) = bind_of("tests/test_a.py", text, None, &other, &["tests/test_a.py"]);
        assert_eq!(bind.reason, Some(Reason::NoCase));
        let elsewhere = [case(
            &format!("test_closes{}", ".".repeat(8_000)),
            Some("tests.test_b"),
            None,
            Outcome::Pass,
        )];
        let files = ["tests/test_a.py", "tests/test_b.py"];
        let (_, bind) = bind_of("tests/test_a.py", text, None, &elsewhere, &files);
        assert_eq!(bind.reason, Some(Reason::NoCase));
        // A name of an ordinary test is no long name.
        assert!(!is_long("tests.test_a.TestA.test_closes[1-2]"));
    }

    #[test]
    fn no_case_that_fits_a_test_hides_another_case_of_it() {
        // The tag is on `closes`. The case of the test `never closes` ends with
        // the same word, and it fails: it is a case of the set, and the worst
        // case decides.
        let js = "describe('Valves', () => {\n  // covers: requirements/valves#flush\n  it('closes', () => {\n  });\n\n  it('never closes', () => {\n  });\n});\n";
        let cases = [
            case("Valves closes", None, None, Outcome::Pass),
            case("Valves never closes", None, None, Outcome::Fail),
        ];
        assert_eq!(
            proof("tests/valves.test.js", js, None, &cases, &[]),
            Proof::Failed("Valves never closes".into())
        );
        // With the name of the test in the whole name, the one case proves.
        let cases = [case("Valves closes", None, None, Outcome::Pass)];
        assert_eq!(
            proof("tests/valves.test.js", js, None, &cases, &[]),
            Proof::Passed("Valves closes".into(), 1)
        );
        // A name with a segment of ` > ` is no match for the end of a name.
        let tests = [test_name("closes", true)];
        assert!(!name_match("Valves > never closes", &tests[0]));
    }

    #[test]
    fn a_tag_in_a_doc_comment_binds_to_the_test_below_it() {
        let java = "    /**\n     * covers: requirements/valves#flush\n     */\n    @Test\n    void flushesFirst() {\n        assertTrue(true);\n    }\n";
        let cases = [case(
            "flushesFirst",
            Some("com.example.ValveTest"),
            None,
            Outcome::Fail,
        )];
        let file = "src/test/java/com/example/ValveTest.java";
        assert_eq!(
            proof(file, java, None, &cases, &[file]),
            Proof::Failed("flushesFirst".into())
        );
        let js = "describe('valves', () => {\n  /**\n   * covers: requirements/valves#flush\n   */\n  it('closes on timeout', () => {\n    expect(1).toBe(1);\n  });\n});\n";
        let cases = [case("valves closes on timeout", None, None, Outcome::Skip)];
        assert_eq!(
            proof("tests/valves.test.js", js, None, &cases, &[]),
            Proof::Skipped("valves closes on timeout".into())
        );
        // A block comment in the body of a test is not a doc comment: the tag
        // does not bind to the next test.
        let body_js = "it('a', () => {\n  /* covers: requirements/valves#flush */\n});\nit('b', () => {\n  expect(1);\n});\n";
        let cases = [case("b", None, None, Outcome::Pass)];
        assert_eq!(
            proof("tests/valves.test.js", body_js, None, &cases, &[]),
            Proof::Unbound
        );
        let body_multi = "it('a', () => {\n  /*\n   * covers: requirements/valves#flush\n   */\n});\nit('b', () => {\n  expect(1);\n});\n";
        assert_eq!(
            proof("tests/valves.test.js", body_multi, None, &cases, &[]),
            Proof::Unbound
        );
        let body_java = "    @Test\n    void a() {\n        /* covers: requirements/valves#flush */\n    }\n\n    @Test\n    void b() {\n        assertTrue(true);\n    }\n";
        let cases = [case(
            "b",
            Some("com.example.ValveTest"),
            None,
            Outcome::Pass,
        )];
        let file = "src/test/java/com/example/ValveTest.java";
        assert_eq!(
            proof(file, body_java, None, &cases, &[file]),
            Proof::Unbound
        );
        // A line comment of a body, with a comment line below it, still ends
        // at the test that has less indent.
        let body = "def test_a():\n    # covers: requirements/valves#flush\n    # more text\ndef test_b():\n    pass\n";
        let cases = [case("test_b", None, None, Outcome::Pass)];
        assert_eq!(
            proof("tests/test_x.py", body, None, &cases, &[]),
            Proof::Unbound
        );
    }

    #[test]
    fn the_literal_of_the_test_binds_and_a_keyword_of_the_line_does_not() {
        let text = "// covers: requirements/valves#flush\nit('closes on timeout', () => {\n  expect(1).toBe(1);\n});\n";
        let cases = [
            case("Widget renders it", None, None, Outcome::Pass),
            case("closes on timeout", None, None, Outcome::Fail),
        ];
        assert_eq!(
            proof("tests/valves.test.js", text, None, &cases, &[]),
            Proof::Failed("closes on timeout".into())
        );
        // The word `it` is the keyword of the test, not its name.
        let cases = [case("Widget renders it", None, None, Outcome::Pass)];
        assert_eq!(
            proof("tests/valves.test.js", text, None, &cases, &[]),
            Proof::Unbound
        );
        // The name of the function binds, and `func` does not.
        let go = "// covers: requirements/valves#flush\nfunc TestTimeout(t *testing.T) {\n}\n";
        let cases = [
            case("func", None, None, Outcome::Pass),
            case("TestTimeout", None, None, Outcome::Fail),
        ];
        assert_eq!(
            proof("a/x_test.go", go, None, &cases, &[]),
            Proof::Failed("TestTimeout".into())
        );
    }

    #[test]
    fn a_runner_in_a_subfolder_writes_a_shorter_path() {
        let text = "# covers: requirements/valves#flush\ndef test_init():\n    pass\n";
        let cases = [
            case("test_init", None, Some("tests/test_a.py"), Outcome::Skip),
            case("test_init", None, Some("tests/test_b.py"), Outcome::Pass),
        ];
        assert_eq!(
            proof("service/tests/test_a.py", text, None, &cases, &[]),
            Proof::Skipped("test_init".into())
        );
        // The shorter path ends at a `/`, not inside a name.
        assert_eq!(
            proof("service/xtests/test_a.py", text, None, &cases, &[]),
            Proof::Unbound
        );
    }

    /// A temporary folder with `n` pytest files, each with one tag above a
    /// test, and the cases of a pytest report for them.
    fn scale(n: usize) -> (std::path::PathBuf, Vec<Cover>, Reads) {
        let dir = std::env::temp_dir().join(format!("spec-dna-bind-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("tests")).unwrap();
        let mut covers = Vec::new();
        let mut cases = Vec::new();
        let mut files = Vec::new();
        for i in 0..n {
            let path = format!("tests/test_f{i}.py");
            let text = format!(
                "# covers: requirements/valves#r{i}\ndef test_a{i}():\n    pass\n\ndef test_b{i}():\n    pass\n"
            );
            std::fs::write(dir.join(&path), text).unwrap();
            covers.push(Cover {
                path: path.clone(),
                line: 1,
                target: format!("requirements/valves#r{i}"),
                partial: false,
                case: None,
                proof: None,
                bind: None,
                unreported: false,
            });
            for name in ["a", "b"] {
                cases.push(case(
                    &format!("test_{name}{i}"),
                    Some(&format!("tests.test_f{i}")),
                    None,
                    Outcome::Pass,
                ));
            }
            files.push(path);
        }
        let reads = Reads {
            cases,
            fresh: 1,
            in_tree: files.iter().cloned().collect(),
            paths: files,
            ..Reads::default()
        };
        (dir, covers, reads)
    }

    #[test]
    fn a_tag_in_a_file_outside_the_code_tree_binds_no_case() {
        let (dir, mut covers, mut reads) = scale(2);
        reads.in_tree.remove("tests/test_f1.py");
        bind_covers(&dir, &mut covers, &reads);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(covers[0].proof, Some(Proof::Passed("test_a0".into(), 1)));
        assert_eq!(covers[1].proof, Some(Proof::Unbound));
        let bind = covers[1].bind.clone().unwrap();
        assert_eq!(bind.reason, Some(Reason::OutsideTree));
        assert_eq!(bind.cases, 0);
    }

    #[test]
    fn the_bind_of_many_tags_does_not_scan_each_case_against_each_file() {
        // The cost of a naive bind is tags x cases x files: for 300 files it
        // is more than 10 s in a debug build. The index makes it a few ms.
        let (dir, mut covers, reads) = scale(300);
        calls::reset();
        bind_covers(&dir, &mut covers, &reads);
        let judged = calls::get()[calls::JUDGE];
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            covers
                .iter()
                .enumerate()
                .all(|(i, c)| c.proof == Some(Proof::Passed(format!("test_a{i}"), 1))),
            "each tag binds to the first test below it"
        );
        assert!((300..=600).contains(&judged), "judged {judged}");
    }

    /// Run it with `cargo test --release -- --ignored bind_of_5000`.
    #[test]
    #[ignore]
    fn bind_of_5000_files_and_10000_cases_takes_seconds() {
        let (dir, mut covers, reads) = scale(5000);
        let start = std::time::Instant::now();
        bind_covers(&dir, &mut covers, &reads);
        let took = start.elapsed();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            covers
                .iter()
                .all(|c| matches!(c.proof, Some(Proof::Passed(..))))
        );
        assert!(took.as_secs_f64() < 10.0, "the bind took {took:?}");
    }

    #[test]
    fn with_no_fresh_report_each_full_tag_is_unbound_and_a_partial_tag_is_not() {
        let mk = |partial| Cover {
            path: "tests/none.py".into(),
            line: 1,
            target: "a#b".into(),
            partial,
            case: None,
            proof: None,
            bind: None,
            unreported: false,
        };
        let mut covers = [mk(false), mk(true)];
        bind_covers(
            std::path::Path::new("/nonexistent"),
            &mut covers,
            &Reads::default(),
        );
        assert_eq!(covers[0].proof, Some(Proof::Unbound));
        assert_eq!(covers[1].proof, None);
    }

    fn run_case(name: &str, report: &str, outcome: Outcome) -> Case {
        Case {
            name: name.to_string(),
            classname: Some("tests.test_valves".to_string()),
            file: None,
            outcome,
            report: report.to_string(),
        }
    }

    const PY: &str = "# covers: requirements/valves#close\ndef test_x():\n    assert True\n";

    fn runs(cases: &[Case]) -> Proof {
        proof(
            "tests/test_valves.py",
            PY,
            None,
            cases,
            &["tests/test_valves.py"],
        )
    }

    #[test]
    fn the_passes_of_a_case_are_the_reports_in_which_it_passed() {
        let one = |r: &str| run_case("test_x", r, Outcome::Pass);
        assert_eq!(
            runs(&[one("a.xml"), one("b.xml"), one("c.xml")]),
            Proof::Passed("test_x".into(), 3)
        );
        // The same case twice in one report is one pass.
        assert_eq!(
            runs(&[one("a.xml"), one("a.xml")]),
            Proof::Passed("test_x".into(), 1)
        );
        // A skip in a report is not a pass and not a fail.
        assert_eq!(
            runs(&[
                one("a.xml"),
                run_case("test_x", "b.xml", Outcome::Skip),
                one("c.xml")
            ]),
            Proof::Passed("test_x".into(), 2)
        );
        // Each bound case counts: the case with the fewest passes decides.
        let param = |n: &str, r: &str| run_case(&format!("test_x[{n}]"), r, Outcome::Pass);
        assert_eq!(
            runs(&[
                param("1", "a.xml"),
                param("1", "b.xml"),
                param("1", "c.xml"),
                param("2", "a.xml"),
                param("2", "b.xml"),
            ]),
            Proof::Passed("test_x[2]".into(), 2)
        );
        // A fail in one report of three is a fail.
        assert_eq!(
            runs(&[
                one("a.xml"),
                one("b.xml"),
                run_case("test_x", "c.xml", Outcome::Fail)
            ]),
            Proof::Failed("test_x".into())
        );
    }

    #[test]
    fn the_state_is_the_best_state_that_the_facts_give() {
        use ProofState::*;
        let passed = |n| vec![Proof::Passed("t".into(), n)];
        // (verified, tagged, owed, proofs, runs) -> state
        let rows: Vec<(bool, bool, bool, Vec<Proof>, usize, ProofState)> = vec![
            (false, true, false, passed(3), 3, Reliable),
            (false, true, false, passed(5), 3, Reliable),
            (false, true, false, passed(2), 3, PassedOnce),
            (false, true, false, passed(1), 2, PassedOnce),
            // A passed tag is above `verified-by`.
            (true, true, false, passed(2), 3, PassedOnce),
            (true, true, false, passed(3), 3, Reliable),
            // 2 tags: each passed tag must have the passes.
            (
                false,
                true,
                false,
                vec![Proof::Passed("a".into(), 3), Proof::Passed("b".into(), 2)],
                3,
                PassedOnce,
            ),
            // A fail leaves the tag as `tagged`, or `verified` with a record.
            (
                false,
                true,
                false,
                vec![Proof::Passed("a".into(), 3), Proof::Failed("b".into())],
                3,
                Tagged,
            ),
            (
                true,
                true,
                false,
                vec![Proof::Failed("a".into())],
                3,
                Verified,
            ),
            (
                false,
                true,
                false,
                vec![Proof::Skipped("a".into())],
                3,
                Tagged,
            ),
            (false, true, false, vec![Proof::Unbound], 3, Tagged),
            // No report is read: a tag is a claim.
            (false, true, false, vec![], 3, Tagged),
            (true, false, false, vec![], 3, Verified),
            (true, false, true, vec![], 3, Verified),
            // A debt is a state only with no evidence.
            (false, false, true, vec![], 3, Owed),
            (false, true, true, vec![], 3, Tagged),
            (false, false, false, vec![], 3, None),
        ];
        for (verified, tagged, owed, proofs, n, want) in rows {
            assert_eq!(
                state_of(verified, tagged, owed, &proofs, n),
                want,
                "{verified} {tagged} {owed} {proofs:?} {n}"
            );
        }
        // Best first, with the names of the design.
        let names: Vec<&str> = ProofState::ALL.iter().map(|s| s.name()).collect();
        assert_eq!(
            names,
            [
                "reliable",
                "passed-once",
                "verified",
                "tagged",
                "owed",
                "none"
            ]
        );
        assert!(ProofState::ALL.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn a_reason_is_valid_only_when_it_is_in_the_closed_list() {
        assert_eq!(
            OWED_REASONS,
            ["manual", "environment", "external", "pending"]
        );
        for ok in OWED_REASONS {
            assert!(is_owed_reason(ok));
        }
        for bad in ["", "later", "Manual", "manual environment", "manual,"] {
            assert!(!is_owed_reason(bad), "{bad:?}");
        }
    }
}

/// The matrix of the bind rule: each runner, each result of the case of the
/// tag, and each neighbor that has the same head or last segment. The names of
/// the reports are written out here, as the runners write them. They are not
/// built by the code under test.
#[cfg(test)]
mod matrix {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Own {
        Passed,
        Failed,
        Skipped,
        Absent,
    }

    /// A report case: the name, the `classname` and the `file`.
    type Shape = (&'static str, Option<&'static str>, Option<&'static str>);

    /// A neighbor: its label, its case, and the other test file that holds it
    /// (`None` for a test of the tag file).
    struct Near {
        label: &'static str,
        case: Shape,
        file: Option<&'static str>,
    }

    struct Runner {
        label: &'static str,
        path: &'static str,
        /// The tag file. It holds the test under the tag and the tests of the
        /// neighbors of the same file.
        text: &'static str,
        own: Shape,
        /// 2 rows of the same test, as the runner writes them.
        rows: Option<[&'static str; 2]>,
        near: Vec<Near>,
        manifests: &'static [(&'static str, &'static str)],
        /// The counter-constraint (A3): the bind is silent, and no neighbor is
        /// in the set.
        silent: bool,
    }

    const CARGO: &[(&str, &str)] = &[("Cargo.toml", "[package]\nname = \"app\"\n")];
    const GO_MOD: &[(&str, &str)] = &[("go.mod", "module example.org/app\n")];
    const CARGO_LIB: &[(&str, &str)] = &[
        ("Cargo.toml", "[package]\nname = \"app\"\n"),
        ("src/lib.rs", "mod valves;\nmod pumps;\n"),
    ];

    /// A case of Vitest that names the test, with its own file in full.
    fn vitest(name: &'static str) -> Near {
        near(
            "other-runner-vitest",
            (name, Some("web/pumps.test.ts"), None),
            Some("web/pumps.test.ts"),
        )
    }

    /// A case of pytest that names the test, with a dotted `classname`.
    fn pytest(name: &'static str) -> Near {
        near(
            "other-runner-pytest",
            (name, Some("tools.test_pumps"), None),
            Some("tools/test_pumps.py"),
        )
    }

    fn near(label: &'static str, case: Shape, file: Option<&'static str>) -> Near {
        Near { label, case, file }
    }

    fn runners() -> Vec<Runner> {
        let nextest_int = |label, manifests| Runner {
            label,
            path: "tests/valves.rs",
            text: "// covers: a#b\n#[test]\nfn closes() {\n}\n\nmod cold {\n    #[test]\n    fn closes() {\n    }\n}\n",
            own: ("closes", Some("app::valves"), None),
            rows: Some(["closes::case_1", "closes::case_2"]),
            near: vec![
                near(
                    "same-file",
                    ("cold::closes", Some("app::valves"), None),
                    None,
                ),
                near(
                    "other-file",
                    ("closes", Some("app::pumps"), None),
                    Some("tests/pumps.rs"),
                ),
                near(
                    "src-vs-tests",
                    ("valves::tests::closes", Some("app"), None),
                    Some("src/valves.rs"),
                ),
                vitest("Valves > closes"),
            ],
            manifests,
            silent: true,
        };
        let go = |label, manifests| Runner {
            label,
            path: "valves/sensor_test.go",
            text: "package valves\n\n// covers: a#b\nfunc TestClose(t *testing.T) {\n}\n\nfunc TestTable(t *testing.T) {\n\tt.Run(\"TestClose\", func(t *testing.T) {\n\t})\n}\n",
            own: ("TestClose", Some("example.org/app/valves"), None),
            rows: Some(["TestClose/row_1", "TestClose/row_2"]),
            near: vec![
                near(
                    "same-file",
                    ("TestTable/TestClose", Some("example.org/app/valves"), None),
                    None,
                ),
                near(
                    "other-file",
                    ("TestClose", Some("example.org/app/pumps"), None),
                    Some("pumps/sensor_test.go"),
                ),
            ],
            manifests,
            silent: true,
        };
        vec![
            Runner {
                label: "pytest-xunit2",
                path: "tests/test_valves.py",
                text: "class TestValves:\n    # covers: a#b\n    def test_closes(self):\n        pass\n\nclass TestPumps:\n    def test_closes(self):\n        pass\n\ndef test_closes():\n    pass\n",
                own: ("test_closes", Some("tests.test_valves.TestValves"), None),
                rows: Some(["test_closes[1]", "test_closes[2]"]),
                near: vec![
                    near(
                        "same-file",
                        ("test_closes", Some("tests.test_valves.TestPumps"), None),
                        None,
                    ),
                    near(
                        "module-level",
                        ("test_closes", Some("tests.test_valves"), None),
                        None,
                    ),
                    near(
                        "other-file",
                        ("test_closes", Some("tests.test_pumps.TestValves"), None),
                        Some("tests/test_pumps.py"),
                    ),
                    vitest("Valves > test_closes"),
                ],
                manifests: &[],
                silent: true,
            },
            Runner {
                label: "pytest-xunit1",
                path: "tests/test_valves.py",
                text: "class TestValves:\n    # covers: a#b\n    def test_closes(self):\n        pass\n\nclass TestPumps:\n    def test_closes(self):\n        pass\n",
                own: (
                    "test_closes",
                    Some("tests.test_valves.TestValves"),
                    Some("tests/test_valves.py"),
                ),
                rows: Some(["test_closes[1]", "test_closes[2]"]),
                near: vec![
                    near(
                        "same-file",
                        (
                            "test_closes",
                            Some("tests.test_valves.TestPumps"),
                            Some("tests/test_valves.py"),
                        ),
                        None,
                    ),
                    near(
                        "other-file",
                        (
                            "test_closes",
                            Some("tests.test_pumps.TestValves"),
                            Some("tests/test_pumps.py"),
                        ),
                        Some("tests/test_pumps.py"),
                    ),
                ],
                manifests: &[],
                silent: true,
            },
            nextest_int("nextest-integration", CARGO),
            nextest_int("nextest-integration-no-manifest", &[]),
            Runner {
                label: "nextest-unit",
                path: "src/valves.rs",
                text: "#[cfg(test)]\nmod tests {\n    // covers: a#b\n    #[test]\n    fn closes() {\n    }\n}\n\nmod hot {\n    #[test]\n    fn closes() {\n    }\n}\n",
                own: ("valves::tests::closes", Some("app"), None),
                rows: Some([
                    "valves::tests::closes::case_1",
                    "valves::tests::closes::case_2",
                ]),
                near: vec![
                    near(
                        "same-file",
                        ("valves::hot::closes", Some("app"), None),
                        None,
                    ),
                    near(
                        "other-file",
                        ("pumps::tests::closes", Some("app"), None),
                        Some("src/pumps.rs"),
                    ),
                    near(
                        "tests-vs-src",
                        ("closes", Some("app::valves"), None),
                        Some("tests/valves.rs"),
                    ),
                ],
                manifests: CARGO_LIB,
                silent: true,
            },
            go("go", GO_MOD),
            go("go-no-manifest", &[]),
            Runner {
                label: "go-testify",
                path: "valves/suite_test.go",
                text: "package valves\n\nfunc TestValveSuite(t *testing.T) {\n\tsuite.Run(t, new(ValveSuite))\n}\n\nfunc TestPumpSuite(t *testing.T) {\n\tsuite.Run(t, new(PumpSuite))\n}\n\n// covers: a#b\nfunc (s *ValveSuite) TestCloses() {\n}\n\nfunc (s *PumpSuite) TestCloses() {\n}\n",
                own: (
                    "TestValveSuite/TestCloses",
                    Some("example.org/app/valves"),
                    None,
                ),
                rows: Some([
                    "TestValveSuite/TestCloses/row_1",
                    "TestValveSuite/TestCloses/row_2",
                ]),
                near: vec![
                    near(
                        "same-file",
                        (
                            "TestPumpSuite/TestCloses",
                            Some("example.org/app/valves"),
                            None,
                        ),
                        None,
                    ),
                    near(
                        "other-file",
                        (
                            "TestValveSuite/TestCloses",
                            Some("example.org/app/pumps"),
                            None,
                        ),
                        Some("pumps/suite_test.go"),
                    ),
                ],
                manifests: GO_MOD,
                silent: true,
            },
            Runner {
                label: "junit-java",
                path: "src/test/java/com/example/ValveTest.java",
                text: "package com.example;\n\nclass ValveTest {\n    // covers: a#b\n    @Test\n    void closes() {\n    }\n}\n\nclass SpareTest {\n    @Test\n    void closes() {\n    }\n}\n",
                own: ("closes", Some("com.example.ValveTest"), None),
                rows: Some(["closes(int)[1]", "closes(int)[2]"]),
                near: vec![
                    near(
                        "same-file",
                        ("closes", Some("com.example.SpareTest"), None),
                        None,
                    ),
                    near(
                        "other-file",
                        ("closes", Some("com.example.PumpTest"), None),
                        Some("src/test/java/com/example/PumpTest.java"),
                    ),
                    near(
                        "other-package",
                        ("closes", Some("com.other.ValveTest"), None),
                        Some("src/test/java/com/other/ValveTest.java"),
                    ),
                    vitest("Valves > closes"),
                ],
                manifests: &[],
                silent: true,
            },
            Runner {
                label: "junit-kotlin",
                path: "src/test/kotlin/com/example/ValveTest.kt",
                text: "package com.example\n\nclass ValveTest {\n    // covers: a#b\n    @Test fun `closes on timeout`() {\n    }\n}\n\nclass SpareTest {\n    @Test fun `closes on timeout`() {\n    }\n}\n",
                own: ("closes on timeout()", Some("com.example.ValveTest"), None),
                rows: Some(["closes on timeout(int)[1]", "closes on timeout(int)[2]"]),
                near: vec![
                    near(
                        "same-file",
                        ("closes on timeout()", Some("com.example.SpareTest"), None),
                        None,
                    ),
                    near(
                        "other-file",
                        ("closes on timeout()", Some("com.example.PumpTest"), None),
                        Some("src/test/kotlin/com/example/PumpTest.kt"),
                    ),
                ],
                manifests: &[],
                silent: true,
            },
            Runner {
                label: "xunit",
                path: "tests/ValveTest.cs",
                text: "namespace Valves.Tests;\n\npublic class ValveTest\n{\n    // covers: a#b\n    [Fact]\n    public void Closes()\n    {\n    }\n}\n\npublic class SpareTest\n{\n    [Fact]\n    public void Closes()\n    {\n    }\n}\n",
                own: ("Closes", Some("Valves.Tests.ValveTest"), None),
                rows: Some(["Closes(n: 1)", "Closes(n: 2)"]),
                near: vec![
                    near(
                        "same-file",
                        ("Closes", Some("Valves.Tests.SpareTest"), None),
                        None,
                    ),
                    near(
                        "other-file",
                        ("Closes", Some("Valves.Tests.PumpTest"), None),
                        Some("tests/PumpTest.cs"),
                    ),
                ],
                manifests: &[],
                silent: false,
            },
            Runner {
                label: "phpunit",
                path: "tests/ValveTest.php",
                text: "<?php\nnamespace Tests;\n\nclass ValveTest extends TestCase\n{\n    // covers: a#b\n    public function testCloses()\n    {\n    }\n}\n\nclass SpareTest extends TestCase\n{\n    public function testCloses()\n    {\n    }\n}\n",
                own: (
                    "testCloses",
                    Some("Tests.ValveTest"),
                    Some("/work/app/tests/ValveTest.php"),
                ),
                rows: Some(["testCloses with data set #0", "testCloses with data set #1"]),
                near: vec![
                    near(
                        "same-file",
                        (
                            "testCloses",
                            Some("Tests.SpareTest"),
                            Some("/work/app/tests/ValveTest.php"),
                        ),
                        None,
                    ),
                    near(
                        "other-file",
                        (
                            "testCloses",
                            Some("Tests.PumpTest"),
                            Some("/work/app/tests/PumpTest.php"),
                        ),
                        Some("tests/PumpTest.php"),
                    ),
                ],
                manifests: &[],
                silent: false,
            },
            Runner {
                label: "rspec",
                path: "spec/valve_spec.rb",
                text: "describe Valve do\n  # covers: a#b\n  it 'closes' do\n  end\nend\n\ndescribe Pump do\n  it 'closes' do\n  end\n\n  it 'never closes' do\n  end\nend\n",
                own: (
                    "Valve closes",
                    Some("spec.valve_spec"),
                    Some("./spec/valve_spec.rb"),
                ),
                rows: None,
                near: vec![
                    near(
                        "same-file",
                        (
                            "Pump closes",
                            Some("spec.valve_spec"),
                            Some("./spec/valve_spec.rb"),
                        ),
                        None,
                    ),
                    near(
                        "same-end",
                        (
                            "Pump never closes",
                            Some("spec.valve_spec"),
                            Some("./spec/valve_spec.rb"),
                        ),
                        None,
                    ),
                    near(
                        "other-file",
                        (
                            "Valve closes",
                            Some("spec.pump_spec"),
                            Some("./spec/pump_spec.rb"),
                        ),
                        Some("spec/pump_spec.rb"),
                    ),
                ],
                manifests: &[],
                silent: true,
            },
            Runner {
                label: "vitest",
                path: "tests/valves.test.ts",
                text: "describe('Valves', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\n\ndescribe('Pumps', () => {\n  it('closes', () => {\n  });\n  it('never closes', () => {\n  });\n});\n",
                own: ("Valves > closes", Some("tests/valves.test.ts"), None),
                rows: None,
                near: vec![
                    near(
                        "same-file",
                        ("Pumps > closes", Some("tests/valves.test.ts"), None),
                        None,
                    ),
                    near(
                        "same-end",
                        ("Pumps > never closes", Some("tests/valves.test.ts"), None),
                        None,
                    ),
                    near(
                        "other-file",
                        ("Valves > closes", Some("tests/pumps.test.ts"), None),
                        Some("tests/pumps.test.ts"),
                    ),
                    pytest("Valves closes"),
                ],
                manifests: &[],
                silent: true,
            },
            Runner {
                label: "vitest-2-lines",
                path: "tests/valves.test.ts",
                text: "describe('Valves', () => {\n  // covers: a#b\n  it(\n    'closes',\n    () => {\n    },\n  );\n});\n\ndescribe('Pumps', () => {\n  it('closes', () => {\n  });\n  it('never closes', () => {\n  });\n});\n",
                own: ("Valves > closes", Some("tests/valves.test.ts"), None),
                rows: None,
                near: vec![
                    near(
                        "same-file",
                        ("Pumps > closes", Some("tests/valves.test.ts"), None),
                        None,
                    ),
                    near(
                        "same-end",
                        ("Pumps > never closes", Some("tests/valves.test.ts"), None),
                        None,
                    ),
                    near(
                        "other-file",
                        ("Valves > closes", Some("tests/pumps.test.ts"), None),
                        Some("tests/pumps.test.ts"),
                    ),
                    pytest("Valves closes"),
                ],
                manifests: &[],
                silent: true,
            },
            Runner {
                label: "playwright",
                path: "e2e/valves.spec.ts",
                text: "test.describe('Valves', () => {\n  // covers: a#b\n  test('closes', async () => {\n  });\n});\n\ntest.describe('Pumps', () => {\n  test('closes', async () => {\n  });\n});\n",
                own: ("Valves \u{203a} closes", Some("valves.spec.ts"), None),
                rows: None,
                near: vec![
                    near(
                        "same-file",
                        ("Pumps \u{203a} closes", Some("valves.spec.ts"), None),
                        None,
                    ),
                    near(
                        "other-file",
                        ("Valves \u{203a} closes", Some("pumps.spec.ts"), None),
                        Some("e2e/pumps.spec.ts"),
                    ),
                ],
                manifests: &[],
                silent: true,
            },
            Runner {
                label: "jest-file",
                path: "tests/valves.test.js",
                text: "describe('Valves', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\n\ndescribe('Pumps', () => {\n  it('closes', () => {\n  });\n});\n",
                own: (
                    "Valves closes",
                    Some("Valves closes"),
                    Some("tests/valves.test.js"),
                ),
                rows: None,
                near: vec![
                    near(
                        "same-file",
                        (
                            "Pumps closes",
                            Some("Pumps closes"),
                            Some("tests/valves.test.js"),
                        ),
                        None,
                    ),
                    near(
                        "other-file",
                        (
                            "Valves closes",
                            Some("Valves closes"),
                            Some("tests/pumps.test.js"),
                        ),
                        Some("tests/pumps.test.js"),
                    ),
                ],
                manifests: &[],
                silent: false,
            },
            Runner {
                label: "jest-defaults",
                path: "tests/valves.test.js",
                text: "describe('Valves', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\n\ndescribe('Pumps', () => {\n  it('closes', () => {\n  });\n});\n",
                own: ("Valves closes", Some("Valves closes"), None),
                rows: None,
                near: vec![
                    near(
                        "other-title",
                        ("Pumps closes", Some("Pumps closes"), None),
                        None,
                    ),
                    near(
                        "same-title",
                        ("Valves closes", Some("Valves closes"), None),
                        Some("tests/pumps.test.js"),
                    ),
                ],
                manifests: &[],
                silent: false,
            },
            Runner {
                label: "lines",
                path: "tests/test_valves.py",
                text: "# covers: a#b\ndef test_closes():\n    pass\n",
                own: ("test_closes", None, None),
                rows: None,
                near: vec![near(
                    "other-file",
                    ("test_closes", None, None),
                    Some("tests/test_pumps.py"),
                )],
                manifests: &[],
                silent: false,
            },
            // A file of the same relative path in a second project: the report
            // cannot tell them apart.
            Runner {
                label: "vitest-monorepo-twin",
                path: "tests/valves.test.ts",
                text: "describe('Valves', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\n",
                own: ("Valves > closes", Some("tests/valves.test.ts"), None),
                rows: None,
                near: vec![near(
                    "suffix-twin",
                    ("Valves > closes", Some("pkg/tests/valves.test.ts"), None),
                    Some("pkg/tests/valves.test.ts"),
                )],
                manifests: &[],
                silent: false,
            },
        ]
    }

    /// The texts of the other test files of the neighbors. Rule 1 leaves a case
    /// of such a file out only where a definition of it builds the case.
    const NEIGHBOR_TEXTS: &[(&str, &str)] = &[
        (
            "web/pumps.test.ts",
            "describe('Valves', () => {\n  it('closes', () => {\n  });\n  it('test_closes', () => {\n  });\n});\n",
        ),
        (
            "tests/pumps.test.ts",
            "describe('Valves', () => {\n  it('closes', () => {\n  });\n});\n",
        ),
        (
            "e2e/pumps.spec.ts",
            "test.describe('Valves', () => {\n  test('closes', async () => {\n  });\n});\n",
        ),
    ];

    /// A neighbor that no definition of its file can build stays a weak link
    /// (the amendment of ADR 0034 of 2026-11-28): the `def` of pytest in
    /// `tools/test_pumps.py` cannot have the name `Valves closes`, which has a
    /// space.
    fn no_definition_builds(runner: &str, neighbor: &str) -> bool {
        matches!(runner, "vitest" | "vitest-2-lines") && neighbor == "other-runner-pytest"
    }

    fn case_of(shape: Shape, name: &str, outcome: Outcome) -> Case {
        Case {
            name: name.to_string(),
            classname: shape.1.map(str::to_string),
            file: shape.2.map(str::to_string),
            outcome,
            report: "r.xml".to_string(),
        }
    }

    /// The one call of the code under test.
    fn run(
        path: &str,
        text: &str,
        case_name: Option<&str>,
        cases: &[Case],
        files: &[&str],
        manifests: &[(&str, &str)],
    ) -> (Proof, Bind) {
        let lines: Vec<&str> = text.lines().collect();
        let tag = lines.iter().position(|l| l.contains("covers:")).unwrap();
        let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
        let read = |p: &str| {
            manifests
                .iter()
                .find(|(m, _)| *m == p)
                .map(|(_, t)| t.to_string())
        };
        // ADAPTER
        let binder = Binder::new(cases, &files);
        let got = binder.bind_with(path, &lines, tag, case_name, &read);
        let reference = super::reference::Reference::new(&binder);
        let want = reference.bind_with(path, &lines, tag, case_name, &read);
        assert_eq!(got, want, "the same result: {path} {cases:?}");
        got
    }

    fn word(proof: &Proof, bind: &Bind) -> String {
        let p = match proof {
            Proof::Passed(..) => "passed",
            Proof::Failed(_) => "failed",
            Proof::Skipped(_) => "skipped",
            Proof::Unbound => "unbound",
        };
        assert_eq!(bind.by_name, bind.why.is_some(), "{bind:?}");
        match bind.why {
            Some(why) => format!("{p}+{}", why.key()),
            None => p.to_string(),
        }
    }

    #[test]
    fn no_cell_of_the_matrix_gives_a_silent_false_proof_or_hides_a_fail() {
        grid();
    }

    /// The grid with the proof of each set alone, as
    /// `the_set_alone_gives_the_result_of_each_cell_older_than_8_11` says why.
    #[test]
    fn no_set_of_the_matrix_loses_the_case_of_its_failed_test() {
        calls::set_alone(true);
        grid();
        calls::set_alone(false);
    }

    fn grid() {
        let mut binds = 0;
        let mut red: Vec<String> = Vec::new();
        for r in runners() {
            let rows: &[bool] = if r.rows.is_some() {
                &[false, true]
            } else {
                &[false]
            };
            for &rowed in rows {
                for own in [Own::Passed, Own::Failed, Own::Skipped, Own::Absent] {
                    let mut neighbors: Vec<(Option<&Near>, Outcome)> = vec![(None, Outcome::Pass)];
                    for n in &r.near {
                        neighbors.push((Some(n), Outcome::Pass));
                        neighbors.push((Some(n), Outcome::Fail));
                    }
                    for (n, result) in neighbors {
                        if own == Own::Absent && (rowed || n.is_none()) {
                            continue;
                        }
                        let outcome = match own {
                            Own::Passed => Some(Outcome::Pass),
                            Own::Failed => Some(Outcome::Fail),
                            Own::Skipped => Some(Outcome::Skip),
                            Own::Absent => None,
                        };
                        let mut cases = Vec::new();
                        if let Some(o) = outcome {
                            match r.rows.filter(|_| rowed) {
                                // The first row passes. The second row has the
                                // result of the cell.
                                Some([a, b]) => {
                                    cases.push(case_of(r.own, a, Outcome::Pass));
                                    cases.push(case_of(r.own, b, o));
                                }
                                None => cases.push(case_of(r.own, r.own.0, o)),
                            }
                        }
                        let mut files = vec![r.path];
                        if let Some(n) = n {
                            cases.push(case_of(n.case, n.case.0, result));
                            files.extend(n.file);
                        }
                        let manifests: Vec<(&str, &str)> =
                            r.manifests.iter().chain(NEIGHBOR_TEXTS).copied().collect();
                        calls::reset();
                        let (proof, bind) = run(r.path, r.text, None, &cases, &files, &manifests);
                        let judged = calls::get()[calls::JUDGE];
                        assert!(judged <= 4, "{}: judged {judged} of {cases:?}", r.label);
                        binds += 1;
                        // A6: the step of the other file never removes an own
                        // case.
                        if outcome.is_some() {
                            let mine = &cases[..cases.len() - usize::from(n.is_some())];
                            let (_, alone) = run(r.path, r.text, None, mine, &files, &manifests);
                            if alone.cases != mine.len() {
                                let label = n.map_or("none", |n| n.label);
                                red.push(format!("A6 {} near={label}", r.label));
                            }
                        }
                        let id = format!(
                            "{}{} own={own:?} near={}/{result:?} -> {}",
                            r.label,
                            if rowed { " rows" } else { "" },
                            n.map_or("none", |n| n.label),
                            word(&proof, &bind),
                        );
                        let passed = matches!(proof, Proof::Passed(..));
                        // A1: a silent pass needs a passed case of the tag.
                        if passed && !bind.by_name && own != Own::Passed {
                            red.push(format!("A1 {id}"));
                        }
                        // A2: a failed or skipped case of the tag never passes.
                        if matches!(own, Own::Failed | Own::Skipped) && passed {
                            red.push(format!("A2 {id}"));
                        }
                        // A3: the counter-constraint. A neighbor that no
                        // definition builds is a weak link.
                        let silent =
                            r.silent && !n.is_some_and(|n| no_definition_builds(r.label, n.label));
                        if silent && own == Own::Passed && !(passed && !bind.by_name) {
                            red.push(format!("A3 {id}"));
                        }
                        if silent
                            && own == Own::Absent
                            && !(proof == Proof::Unbound
                                && bind.reason == Some(Reason::NoCase)
                                && !bind.by_name)
                        {
                            red.push(format!("A3 {id}"));
                        }
                        // A4: jest-junit with its defaults.
                        if r.label == "jest-defaults" && own == Own::Passed {
                            let same = n.is_some_and(|n| n.label == "same-title");
                            let ok = if same && result == Outcome::Fail {
                                matches!(proof, Proof::Failed(_))
                            } else {
                                passed
                            } && bind.why == Some(Why::ByName);
                            if !ok {
                                red.push(format!("A4 {id}"));
                            }
                        }
                    }
                }
            }
        }
        assert!(
            red.is_empty(),
            "{} red of {binds} binds\n{}",
            red.len(),
            red.join("\n")
        );
        assert!(binds >= 450, "{binds}");
    }

    /// A named cell: the tag file, the cases, the other test files, the
    /// manifests, the value of `case:`, and the result that the rule gives.
    struct Named {
        id: &'static str,
        path: &'static str,
        text: &'static str,
        case: Option<&'static str>,
        cases: Vec<Case>,
        files: &'static [&'static str],
        manifests: &'static [(&'static str, &'static str)],
        want: &'static str,
    }

    /// The case in another report.
    fn second(mut case: Case) -> Case {
        case.report = "r2.xml".to_string();
        case
    }

    fn c(name: &str, classname: Option<&str>, file: Option<&str>, outcome: Outcome) -> Case {
        Case {
            name: name.to_string(),
            classname: classname.map(str::to_string),
            file: file.map(str::to_string),
            outcome,
            report: "r.xml".to_string(),
        }
    }

    fn named_cells() -> Vec<Named> {
        use Outcome::{Fail, Pass, Skip};
        const RS: &str = "#[cfg(test)]\nmod tests {\n    // covers: a#b\n    #[test]\n    fn closes() {\n    }\n}\n";
        const RS_B: &str = "// covers: a#b\n#[test]\nfn closes() {\n}\n";
        const HOT: &str = "mod hot {\n    // covers: a#b\n    #[test]\n    fn closes() {\n    }\n}\n\nmod cold {\n    #[test]\n    fn closes() {\n    }\n}\n";
        const CLI: &str = "// covers: a#b\n#[test]\nfn runs() {\n}\n";
        const TWO_CRATES: &[(&str, &str)] = &[
            ("crates/a/Cargo.toml", "[package]\nname = \"a-cli\"\n"),
            ("crates/b/Cargo.toml", "[package]\nname = \"b-cli\"\n"),
            ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
        ];
        const CRATE_FILES: &[&str] = &["crates/a/tests/cli.rs", "crates/b/tests/cli.rs"];
        const GO_FILES: &[&str] = &["server/serve_test.go", "cmd/server/serve_test.go"];
        const GO: &str = "package server\n\n// covers: a#b\nfunc TestServe(t *testing.T) {\n}\n";
        const PY_CLASS: &str = "# covers: a#b\ndef test_closes():\n    pass\n\nclass TestPumps:\n    def test_closes(self):\n        pass\n";
        const NESTED: &str = "package com.example;\n\nclass ValveTest {\n    // covers: a#b\n    @Test\n    void closes() {\n    }\n\n    @Nested\n    class Nested {\n        @Test\n        void closes() {\n        }\n    }\n}\n";
        const OVERLOAD: &str = "package com.example;\n\nclass ValveTest {\n    // covers: a#b\n    @Test\n    void closes() {\n    }\n\n    @ParameterizedTest\n    void closes(int n) {\n    }\n}\n";
        const VT: &str = "describe('Valves', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\ndescribe('Pumps', () => {\n  it('closes', () => {\n  });\n});\n";
        const PW: &str = "test.describe('Valves', () => {\n  // covers: a#b\n  test('closes', async () => {\n  });\n});\n";
        const XU: &str = "namespace Valves.Tests;\n\npublic class ValveTest\n{\n    // covers: a#b\n    [Fact]\n    public void Closes()\n    {\n    }\n\n    [Fact(DisplayName = \"Closes when cold\")]\n    public void Other()\n    {\n    }\n}\n";
        const TWINS: &str = "describe Valve do\n  describe '#open' do\n    # covers: a#b\n    it 'works' do\n    end\n  end\n\n  describe '#shut' do\n    it 'works' do\n    end\n  end\nend\n";
        const KT: &str = "package com.example\n\nclass ValveTest {\n    // covers: a#b\n    @ParameterizedTest\n    fun `closes on timeout`(n: Int) {\n    }\n}\n";
        const PY: &str = "# covers: a#b\ndef test_closes():\n    pass\n";
        const EACH: &str = "describe('Valves', () => {\n  // covers: a#b\n  it.skip('closes', () => {\n  });\n\n  it.each(['a', 'b'])('closes', (x) => {\n  });\n});\n";
        const PW_EACH: &str = "// covers: a#b\ntest.skip('closes', async () => {\n});\n\ntest.each(['a', 'b'])('closes', async () => {\n});\n";
        const RS_STRINGS: &str = "describe 'Valve' do\n  describe '#open' do\n    # covers: a#b\n    it 'works' do\n    end\n  end\nend\n";
        const RS_COLONS: &str = "describe Valve do\n  describe '::open' do\n    # covers: a#b\n    it 'works' do\n    end\n  end\nend\n";
        const RS_EXAMPLE: &str =
            "describe Valve do\n  # covers: a#b\n  it '#opens' do\n  end\nend\n";
        const IN_NESTED: &str = "package com.example;\n\nclass ValveTest {\n    @Nested\n    class Nested {\n        // covers: a#b\n        @Test\n        void closes() {\n        }\n    }\n}\n";
        const KT_PLAIN: &str = "package com.example\n\nclass ValveTest {\n    // covers: a#b\n    @Test fun `closes on timeout`() {\n    }\n}\n";
        const XU_TAGGED: &str = "namespace Valves.Tests;\n\npublic class ValveTest\n{\n    // covers: a#b\n    [Fact(DisplayName = \"closes when cold\")]\n    public void Closes()\n    {\n    }\n}\n";
        const HYPHEN: &[(&str, &str)] = &[("Cargo.toml", "[package]\nname = \"my-crate\"\n")];
        const SPEC: Option<&str> = Some("./spec/valve_spec.rb");
        let rspec = |id, text, name: &str, want| Named {
            id,
            path: "spec/valve_spec.rb",
            text,
            case: None,
            cases: vec![c(name, Some("spec.valve_spec"), SPEC, Pass)],
            files: &["spec/valve_spec.rb"],
            manifests: &[],
            want,
        };
        let nested = |id, classname: &str, want| Named {
            id,
            path: "src/test/java/com/example/ValveTest.java",
            text: IN_NESTED,
            case: None,
            cases: vec![c("closes", Some(classname), None, Pass)],
            files: &["src/test/java/com/example/ValveTest.java"],
            manifests: &[],
            want,
        };
        let mut more = vec![
            rspec(
                "RSpec: 2 string titles keep the space",
                RS_STRINGS,
                "Valve #open works",
                "passed",
            ),
            rspec(
                "RSpec: a constant and `::` have no space",
                RS_COLONS,
                "Valve::open works",
                "passed",
            ),
            rspec(
                "RSpec: an example keeps the space",
                RS_EXAMPLE,
                "Valve #opens",
                "passed",
            ),
            nested(
                "a tag in a nested class: the shape of Surefire 3.2.5",
                "com.example.ValveTest$Nested",
                "passed",
            ),
            nested(
                "a tag in a nested class: a newer Surefire writes the outer class",
                "com.example.ValveTest",
                "passed+by-name",
            ),
            Named {
                id: "a template with the literal of the test: a skipped run is not hidden",
                path: "tests/v.test.ts",
                text: EACH,
                case: None,
                cases: vec![
                    c("Valves > closes", Some("tests/v.test.ts"), None, Skip),
                    c("Valves > closes", Some("tests/v.test.ts"), None, Pass),
                    c("Valves > closes", Some("tests/v.test.ts"), None, Pass),
                ],
                files: &["tests/v.test.ts"],
                manifests: &[],
                want: "skipped+not-unique",
            },
            Named {
                id: "a template twin in the shape of Playwright: a skipped run is not hidden",
                path: "e2e/v.spec.ts",
                text: PW_EACH,
                case: None,
                cases: vec![
                    c("closes", Some("v.spec.ts"), None, Skip),
                    c("closes", Some("v.spec.ts"), None, Pass),
                ],
                files: &["e2e/v.spec.ts"],
                manifests: &[],
                want: "skipped+not-unique",
            },
            Named {
                id: "a top-level test beside a table: a repeat in one report is no run",
                path: "tests/v.test.ts",
                text: "// covers: a#b\nit.skip('closes', () => {\n});\n\nit.each(['closes'])('%s', () => {\n});\n",
                case: None,
                cases: vec![
                    c("closes", Some("tests/v.test.ts"), None, Skip),
                    c("closes", Some("tests/v.test.ts"), None, Pass),
                ],
                files: &["tests/v.test.ts"],
                manifests: &[],
                want: "skipped+not-unique",
            },
            Named {
                id: "a Kotlin name in backticks with no parentheses in the report",
                path: "src/test/kotlin/com/example/ValveTest.kt",
                text: KT_PLAIN,
                case: None,
                cases: vec![c(
                    "closes on timeout",
                    Some("com.example.ValveTest"),
                    None,
                    Pass,
                )],
                files: &["src/test/kotlin/com/example/ValveTest.kt"],
                manifests: &[],
                want: "passed",
            },
            Named {
                id: "xUnit: a tagged test with a DisplayName is weak",
                path: "tests/ValveTest.cs",
                text: XU_TAGGED,
                case: None,
                cases: vec![c(
                    "closes when cold",
                    Some("Valves.Tests.ValveTest"),
                    None,
                    Pass,
                )],
                files: &["tests/ValveTest.cs"],
                manifests: &[],
                want: "passed+no-identity",
            },
            Named {
                id: "a group with a path constant is unreadable",
                path: "spec/valve_spec.rb",
                text: "describe Valves::Valve do\n  # covers: a#b\n  it 'closes' do\n  end\nend\n",
                case: None,
                cases: vec![c(
                    "Valves::Valve closes",
                    Some("spec.valve_spec"),
                    SPEC,
                    Pass,
                )],
                files: &["spec/valve_spec.rb"],
                manifests: &[],
                want: "passed+no-identity",
            },
            Named {
                id: "a file with no indent is unreadable",
                path: "tests/v.test.ts",
                text: "describe('Valves', () => {\n// covers: a#b\nit('closes', () => {\n});\n});\n",
                case: None,
                cases: vec![c("Valves > closes", Some("tests/v.test.ts"), None, Pass)],
                files: &["tests/v.test.ts"],
                manifests: &[],
                want: "passed+no-identity",
            },
            Named {
                id: "a unit test of Rust with no Cargo.toml",
                path: "src/valves.rs",
                text: RS,
                case: None,
                cases: vec![c("valves::tests::closes", Some("app"), None, Pass)],
                files: &["src/valves.rs"],
                manifests: &[],
                want: "passed+by-name",
            },
            Named {
                id: "nextest keeps the hyphen of the package name",
                path: "tests/valves.rs",
                text: RS_B,
                case: None,
                cases: vec![c("closes", Some("my-crate::valves"), None, Pass)],
                files: &["tests/valves.rs"],
                manifests: HYPHEN,
                want: "passed",
            },
            Named {
                id: "one binary in 2 files and no Cargo.toml is one binary",
                path: "tests/it/valves.rs",
                text: RS_B,
                case: None,
                cases: vec![c("valves::closes", Some("mycrate::it"), None, Pass)],
                files: &["tests/it/main.rs", "tests/it/valves.rs"],
                manifests: &[],
                want: "passed",
            },
        ];
        more.extend(vec![
            Named {
                id: "B1 the failed unit case is not hidden by an integration binary",
                path: "src/valves.rs",
                text: RS,
                case: None,
                cases: vec![
                    c("valves::tests::closes", Some("app"), None, Fail),
                    c("closes", Some("app::valves"), None, Pass),
                ],
                files: &["src/valves.rs", "tests/valves.rs"],
                manifests: CARGO_LIB,
                want: "failed",
            },
            Named {
                id: "B2 b::closes against a::closes",
                path: "src/b.rs",
                text: RS_B,
                case: None,
                cases: vec![c("a::closes", Some("app"), None, Pass)],
                files: &["src/a.rs", "src/b.rs"],
                manifests: CARGO,
                want: "unbound",
            },
            Named {
                id: "B2 hot::closes against cold::closes",
                path: "src/lib.rs",
                text: HOT,
                case: None,
                cases: vec![c("cold::closes", Some("app"), None, Pass)],
                files: &["src/lib.rs"],
                manifests: CARGO,
                want: "unbound",
            },
            Named {
                id: "B2 crate a against crate b",
                path: "crates/a/tests/cli.rs",
                text: CLI,
                case: None,
                cases: vec![c("runs", Some("b-cli::cli"), None, Pass)],
                files: CRATE_FILES,
                manifests: TWO_CRATES,
                want: "unbound",
            },
            Named {
                id: "B2 crate a against crate b, no Cargo.toml",
                path: "crates/a/tests/cli.rs",
                text: CLI,
                case: None,
                cases: vec![c("runs", Some("b-cli::cli"), None, Pass)],
                files: CRATE_FILES,
                manifests: &[],
                want: "passed+not-unique",
            },
            Named {
                id: "A3 workspace: tests/cli.rs in 2 crates, silent",
                path: "crates/a/tests/cli.rs",
                text: CLI,
                case: None,
                cases: vec![
                    c("runs", Some("a-cli::cli"), None, Pass),
                    c("runs", Some("b-cli::cli"), None, Fail),
                ],
                files: CRATE_FILES,
                manifests: TWO_CRATES,
                want: "passed",
            },
            Named {
                id: "A3 Go: server/ beside cmd/server/, the tag in server/",
                path: "server/serve_test.go",
                text: GO,
                case: None,
                cases: vec![
                    c("TestServe", Some("example.org/app/server"), None, Pass),
                    c("TestServe", Some("example.org/app/cmd/server"), None, Fail),
                ],
                files: GO_FILES,
                manifests: GO_MOD,
                want: "passed",
            },
            Named {
                id: "A3 Go: server/ beside cmd/server/, the tag in cmd/server/",
                path: "cmd/server/serve_test.go",
                text: GO,
                case: None,
                cases: vec![
                    c("TestServe", Some("example.org/app/server"), None, Fail),
                    c("TestServe", Some("example.org/app/cmd/server"), None, Pass),
                ],
                files: GO_FILES,
                manifests: GO_MOD,
                want: "passed",
            },
            Named {
                id: "B3 the pytest class",
                path: "tests/test_a.py",
                text: PY_CLASS,
                case: None,
                cases: vec![c("test_closes", Some("tests.test_a.TestPumps"), None, Pass)],
                files: &["tests/test_a.py"],
                manifests: &[],
                want: "unbound",
            },
            Named {
                id: "B3 the JUnit nested class",
                path: "src/test/java/com/example/ValveTest.java",
                text: NESTED,
                case: None,
                cases: vec![c("closes", Some("com.example.ValveTest$Nested"), None, Pass)],
                files: &["src/test/java/com/example/ValveTest.java"],
                manifests: &[],
                want: "unbound",
            },
            Named {
                id: "a nested class with the method name: a newer Surefire writes the outer class",
                path: "src/test/java/com/example/ValveTest.java",
                text: NESTED,
                case: None,
                cases: vec![c("closes", Some("com.example.ValveTest"), None, Pass)],
                files: &["src/test/java/com/example/ValveTest.java"],
                manifests: &[],
                want: "passed+not-unique",
            },
            Named {
                id: "B3 an overload is weak",
                path: "src/test/java/com/example/ValveTest.java",
                text: OVERLOAD,
                case: None,
                cases: vec![c("closes", Some("com.example.ValveTest"), None, Pass)],
                files: &["src/test/java/com/example/ValveTest.java"],
                manifests: &[],
                want: "passed+not-unique",
            },
            Named {
                id: "B3 the Vitest title chain",
                path: "tests/v.test.ts",
                text: VT,
                case: None,
                cases: vec![c("Pumps > closes", Some("tests/v.test.ts"), None, Pass)],
                files: &["tests/v.test.ts"],
                manifests: &[],
                want: "unbound",
            },
            Named {
                id: "B3 the Playwright title chain",
                path: "e2e/v.spec.ts",
                text: PW,
                case: None,
                cases: vec![c("Pumps \u{203a} closes", Some("v.spec.ts"), None, Pass)],
                files: &["e2e/v.spec.ts"],
                manifests: &[],
                want: "unbound",
            },
            Named {
                id: "B3 the xUnit display name of another test",
                path: "tests/ValveTest.cs",
                text: XU,
                case: None,
                cases: vec![c("Closes when cold", Some("Valves.Tests.ValveTest"), None, Pass)],
                files: &["tests/ValveTest.cs"],
                manifests: &[],
                want: "unbound",
            },
            Named {
                id: "M1 2 RSpec examples with 2 full titles",
                path: "spec/valve_spec.rb",
                text: TWINS,
                case: None,
                cases: vec![
                    c("Valve#open works", Some("spec.valve_spec"), Some("./spec/valve_spec.rb"), Pass),
                    c("Valve#shut works", Some("spec.valve_spec"), Some("./spec/valve_spec.rb"), Fail),
                ],
                files: &["spec/valve_spec.rb"],
                manifests: &[],
                want: "passed",
            },
            Named {
                id: "M2 the rows of a Kotlin name in backticks",
                path: "src/test/kotlin/com/example/ValveTest.kt",
                text: KT,
                case: None,
                cases: vec![
                    c("closes on timeout(int)[1]", Some("com.example.ValveTest"), None, Pass),
                    c("closes on timeout(int)[2]", Some("com.example.ValveTest"), None, Pass),
                ],
                files: &["src/test/kotlin/com/example/ValveTest.kt"],
                manifests: &[],
                want: "passed",
            },
            Named {
                id: "Playwright: one test in 2 projects",
                path: "e2e/v.spec.ts",
                text: PW,
                case: None,
                cases: vec![
                    c("Valves \u{203a} closes", Some("v.spec.ts"), None, Pass),
                    c("Valves \u{203a} closes", Some("v.spec.ts"), None, Skip),
                ],
                files: &["e2e/v.spec.ts"],
                manifests: &[],
                want: "passed",
            },
            Named {
                id: "Playwright: one test in 2 projects, with the project in the name",
                path: "e2e/v.spec.ts",
                text: PW,
                case: None,
                cases: vec![
                    c("[chromium] Valves \u{203a} closes", Some("v.spec.ts"), None, Pass),
                    c("[webkit] Valves \u{203a} closes", Some("v.spec.ts"), None, Skip),
                ],
                files: &["e2e/v.spec.ts"],
                manifests: &[],
                want: "passed",
            },
            Named {
                id: "a pytest row [2] was skipped",
                path: "tests/test_a.py",
                text: PY,
                case: None,
                cases: vec![
                    c("test_closes[1]", Some("tests.test_a"), None, Pass),
                    c("test_closes[2]", Some("tests.test_a"), None, Skip),
                ],
                files: &["tests/test_a.py"],
                manifests: &[],
                want: "skipped",
            },
            Named {
                id: "a long pytest row that failed is not dropped",
                path: "tests/test_a.py",
                text: PY,
                case: None,
                cases: vec![
                    c("test_closes[1]", Some("tests.test_a"), None, Pass),
                    c(
                        "test_closes[a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a]",
                        Some("tests.test_a"),
                        None,
                        Fail,
                    ),
                ],
                files: &["tests/test_a.py"],
                manifests: &[],
                want: "failed",
            },
            Named {
                id: "A5 case: with one case of another file that passed",
                path: "tests/test_a.py",
                text: "# covers: a#b case:test_closes\nVALUE = 1\n",
                case: Some("test_closes"),
                cases: vec![c("test_closes", Some("tests.test_b"), None, Pass)],
                files: &["tests/test_a.py", "tests/test_b.py"],
                manifests: &[],
                want: "passed+by-name",
            },
            Named {
                id: "A5 case: with jest-junit defaults and one case",
                path: "tests/v.test.js",
                text: "// covers: a#b case:\"Valves closes\"\n",
                case: Some("Valves closes"),
                cases: vec![c("Valves closes", Some("Valves closes"), None, Pass)],
                files: &["tests/v.test.js"],
                manifests: &[],
                want: "passed+by-name",
            },
            Named {
                id: "case: with the classname of the tag file is silent",
                path: "tests/test_a.py",
                text: "# covers: a#b case:test_closes\nVALUE = 1\n",
                case: Some("test_closes"),
                cases: vec![c("test_closes", Some("tests.test_a"), None, Pass)],
                files: &["tests/test_a.py", "tests/test_b.py"],
                manifests: &[],
                want: "passed",
            },
        ]);
        more.extend(trigger_cells());
        more.extend(crate_cells());
        more.extend(namespace_cells());
        more.extend(identity_cells());
        more.extend(invariant_cells());
        more.extend(no_passed_own_cells());
        more.extend(checker_cells());
        more.extend(second_name_cells());
        more.extend(second_name_form_cells());
        more.extend(second_check_cells());
        more
    }

    /// The cells of section 8.12 of the design of part B: the separator of
    /// jest-junit (finding 1) and the twin of a template group (i6b).
    fn checker_cells() -> Vec<Named> {
        use Outcome::{Fail, Pass};
        const JS: &str = "tests/valves.test.js";
        const OTHER: &str = "tests/pumps.test.js";
        const NESTED: &str = "describe('Valves', () => {\n  describe('timeout', () => {\n    // covers: a#b\n    it('closes', () => {\n    });\n  });\n});\n";
        const SCRIPT: &str = "describe('format.js', () => {\n  describe('timeout', () => {\n    // covers: a#b\n    it('closes', () => {\n    });\n  });\n});\n";
        const TITLED: &str = "describe('Valves', () => {\n  describe('timeout', () => {\n    // covers: a#b\n    it('closes', () => {\n    });\n  });\n});\ndescribe('Valves > timeout', () => {\n  it('closes', () => {\n  });\n});\n";
        const I6B: &str = "describe('Valves', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\ndescribe('Pumps', () => {\n  describe.each(['Valves'])('%s', () => {\n    it('closes', () => {\n    });\n  });\n});\n";
        const TOP_EACH: &str = "describe('Valves', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\ndescribe.each(['Valves'])('%s', () => {\n  it('closes', () => {\n  });\n});\n";
        // With `ancestorSeparator`, jest-junit joins the groups with it, and
        // it puts 1 space before the title.
        let sep = |file, o| {
            c(
                "Valves > timeout closes",
                Some("Valves > timeout closes"),
                file,
                o,
            )
        };
        let line = || second(c("Valves timeout closes", None, None, Pass));
        let nested = |id, cases, want| Named {
            files: &["tests/valves.test.js", "tests/pumps.test.js"],
            ..cell(id, JS, NESTED, cases, want)
        };
        let named = |name, o| c(name, Some(name), Some(JS), o);
        vec![
            // Finding 5, 2 paths of the read of a word that must keep a case
            // of another place: a tag of another language than the row, and a
            // class of the tag with the name of another module.
            Named {
                files: &["tests/v.test.js", "go.mod", "w1/v_test.go"],
                manifests: &[
                    ("go.mod", "module example.org/app\n"),
                    (
                        "w1/v_test.go",
                        "package v\n\nfunc TestCloses(t *testing.T) {\n}\n",
                    ),
                ],
                ..cell(
                    "8.12: a tag of another row reads the cases of a Go word",
                    "tests/v.test.js",
                    "// covers: a#b\ntest('TestCloses', () => {\n});\n",
                    vec![
                        c("TestCloses", Some("w1"), None, Fail),
                        second(c("TestCloses", Some("w1"), None, Fail)),
                        second(c(" TestCloses", Some(" TestCloses"), None, Pass)),
                    ],
                    "failed+by-name",
                )
            },
            Named {
                files: &["tests/test_valves.py", "py/TestGate.py"],
                manifests: &[("py/TestGate.py", "def test_closes():\n    pass\n")],
                ..cell(
                    "8.12: a class of the tag with the name of another module reads its word",
                    "tests/test_valves.py",
                    "class TestGate:\n    # covers: a#b\n    def test_closes(self):\n        pass\n",
                    vec![
                        c("test_closes", Some("TestGate"), None, Fail),
                        second(c("test_closes", Some("TestGate"), None, Fail)),
                        second(c("test_closes", None, None, Pass)),
                    ],
                    "failed+not-unique",
                )
            },
            nested(
                "8.12 sep2: a failed case with the separator `>`",
                vec![sep(None, Fail), line()],
                "failed+by-name",
            ),
            nested(
                "8.12 sep4: sep2 with the `file` of the tag file",
                vec![sep(Some(JS), Fail), line()],
                "failed+by-name",
            ),
            nested(
                "8.12 sep6: sep2, and the name passed with the `file` of another file",
                vec![sep(None, Fail), line(), second(sep(Some(OTHER), Pass))],
                "failed+by-name",
            ),
            nested(
                "8.12 sep8: the own case with the `file` and the separator `>`",
                vec![sep(Some(JS), Pass)],
                "passed",
            ),
            nested(
                "8.12 sep2 with the separator of 1 angle quote",
                vec![
                    c(
                        "Valves \u{203a} timeout closes",
                        Some("Valves \u{203a} timeout closes"),
                        None,
                        Fail,
                    ),
                    line(),
                ],
                "failed+by-name",
            ),
            cell(
                "8.12: another definition builds the name with the separator",
                JS,
                TITLED,
                vec![sep(Some(JS), Pass)],
                "passed+not-unique",
            ),
            cell(
                "8.12: a script title of the first group with the separator",
                JS,
                SCRIPT,
                vec![
                    c("format.js > timeout closes", Some("format.js"), None, Fail),
                    second(c("format.js timeout closes", None, None, Pass)),
                ],
                "failed+by-name",
            ),
            nested(
                "8.12 guard: the line format has no row of jest-junit",
                vec![c("Valves > timeout closes", None, None, Pass)],
                "unbound",
            ),
            cell(
                "8.12 i6b: a template group below another group is no twin",
                JS,
                I6B,
                vec![
                    named("Valves closes", Pass),
                    named("Pumps Valves closes", Fail),
                ],
                "passed",
            ),
            cell(
                "8.12 guard: a template group at the top can give the full title",
                JS,
                TOP_EACH,
                vec![named("Valves closes", Pass)],
                "passed+not-unique",
            ),
        ]
    }

    const PY_VALVE: &str =
        "class TestValve:\n    # covers: a#b\n    def test_closes(self):\n        pass\n";
    const PY_FAST: &str =
        "from tests.test_valves import TestValve\n\n\nclass TestFastValve(TestValve):\n    pass\n";
    const PY_FUNCTION: &str = "# covers: a#b\ndef test_closes():\n    pass\n";
    const JAVA_VALVE: &str = "package com.example;\n\nclass ValveTest {\n    // covers: a#b\n    @Test\n    void closes() {\n    }\n}\n";
    const JAVA_FAST: &str = "package com.example;\n\nclass FastValveTest extends ValveTest {\n}\n";
    const TWO_GROUPS: &str = "describe('Valves', () => {\n  describe('timeout', () => {\n    // covers: a#b\n    it('closes', () => {\n    });\n  });\n});\n";

    /// A case of the test `name` with the `classname` `cn`.
    fn of(cn: &str, name: &str, outcome: Outcome) -> Case {
        c(name, Some(cn), None, outcome)
    }

    /// The cells of section 8.13 of the design of part B: the second names of
    /// a test that runs again (Q7) and another separator of jest-junit (Q8).
    fn second_name_cells() -> Vec<Named> {
        use Outcome::{Fail, Pass, Skip};
        const PY: &str = "tests/test_valves.py";
        const PY_SAME: &str = "class TestValve:\n    # covers: a#b\n    def test_closes(self):\n        pass\n\n\nclass TestFastValve(TestValve):\n    pass\n";
        const PY_FASTER: &str = "from tests.test_fast import TestFastValve\n\n\nclass TestFasterValve(TestFastValve):\n    pass\n";
        const JAVA: &str = "src/test/java/com/example/ValveTest.java";
        const KT: &str = "src/test/kotlin/com/example/ValveTest.kt";
        const KT_VALVE: &str = "package com.example\n\nopen class ValveTest {\n    // covers: a#b\n    @Test\n    fun closes() {\n    }\n}\n";
        const KT_FAST: &str = "package com.example\n\nclass FastValveTest : ValveTest()\n";
        const CS: &str = "tests/ValveTest.cs";
        const CS_VALVE: &str = "namespace Valves.Tests\n{\n    public class ValveTest\n    {\n        // covers: a#b\n        [Fact]\n        public void Closes()\n        {\n        }\n    }\n}\n";
        const CS_FAST: &str = "namespace Valves.Tests\n{\n    public class FastValveTest : ValveTest\n    {\n    }\n}\n";
        const PHP: &str = "tests/ValveTest.php";
        const PHP_VALVE: &str = "<?php\n\nclass ValveTest extends TestCase\n{\n    // covers: a#b\n    public function testCloses(): void\n    {\n    }\n}\n";
        const PHP_FAST: &str = "<?php\n\nfinal class FastValveTest extends ValveTest\n{\n}\n";
        let own = |cn: &str| of(cn, "test_closes", Pass);
        let fails = |cn: &str| of(cn, "test_closes", Fail);
        type Texts = &'static [(&'static str, &'static str)];
        type Files = &'static [&'static str];
        // A tag with the other test files and their texts.
        fn two(
            id: &'static str,
            path: &'static str,
            text: &'static str,
            files: Files,
            manifests: Texts,
            cases: Vec<Case>,
            want: &'static str,
        ) -> Named {
            Named {
                files,
                manifests,
                ..cell(id, path, text, cases, want)
            }
        }
        // A tag in `tests/test_valves.py`.
        let py = |id, text, files, texts, cases, want| two(id, PY, text, files, texts, cases, want);
        let of_the_class = |cn: &str, name: &str, o| of(cn, name, o);
        let php = |class: &str, o| {
            c(
                "testCloses",
                Some(class),
                Some(&format!("/app/tests/{class}.php")),
                o,
            )
        };
        let sep = |name: &str, o| c(name, Some(name), None, o);
        let sep_pass = || second(c("Valves timeout closes", None, None, Pass));
        vec![
            py(
                "8.13 py-sub: a subclass in the file of the test failed",
                PY_SAME,
                &[PY],
                &[(PY, PY_SAME)],
                vec![
                    own("tests.test_valves.TestValve"),
                    fails("tests.test_valves.TestFastValve"),
                ],
                "failed",
            ),
            py(
                "8.13 py-sub-file: a subclass in another file failed",
                PY_VALVE,
                &[PY, "tests/test_fast.py"],
                &[("tests/test_fast.py", PY_FAST)],
                vec![
                    own("tests.test_valves.TestValve"),
                    fails("tests.test_fast.TestFastValve"),
                ],
                "failed",
            ),
            py(
                "8.13 py-sub-2: a subclass of a subclass failed",
                PY_VALVE,
                &[PY, "tests/test_fast.py", "tests/test_faster.py"],
                &[
                    ("tests/test_fast.py", PY_FAST),
                    ("tests/test_faster.py", PY_FASTER),
                ],
                vec![
                    own("tests.test_valves.TestValve"),
                    fails("tests.test_faster.TestFasterValve"),
                ],
                "failed",
            ),
            py(
                "8.13 py-import: a module that imports the test failed",
                PY_FUNCTION,
                &[PY, "tests/test_again.py"],
                &[(
                    "tests/test_again.py",
                    "from tests.test_valves import (\n    other,\n    test_closes,\n)\n",
                )],
                vec![own("tests.test_valves"), fails("tests.test_again")],
                "failed",
            ),
            py(
                "8.13 py-import-star: a relative import of each name failed",
                PY_FUNCTION,
                &[PY, "tests/test_again.py"],
                &[("tests/test_again.py", "from .test_valves import *\n")],
                vec![own("tests.test_valves"), fails("tests.test_again")],
                "failed",
            ),
            two(
                "8.13 java-sub: a Java subclass failed",
                JAVA,
                JAVA_VALVE,
                &[JAVA, "src/test/java/com/example/FastValveTest.java"],
                &[("src/test/java/com/example/FastValveTest.java", JAVA_FAST)],
                vec![
                    of_the_class("com.example.ValveTest", "closes", Pass),
                    of_the_class("com.example.FastValveTest", "closes", Fail),
                ],
                "failed",
            ),
            two(
                "8.13 kotlin-sub: a Kotlin subclass failed",
                KT,
                KT_VALVE,
                &[KT, "src/test/kotlin/com/example/FastValveTest.kt"],
                &[("src/test/kotlin/com/example/FastValveTest.kt", KT_FAST)],
                vec![
                    of_the_class("com.example.ValveTest", "closes", Pass),
                    of_the_class("com.example.FastValveTest", "closes", Fail),
                ],
                "failed",
            ),
            two(
                "8.13 cs-sub: a C# subclass failed",
                CS,
                CS_VALVE,
                &[CS, "tests/FastValveTest.cs"],
                &[("tests/FastValveTest.cs", CS_FAST)],
                vec![
                    of_the_class("Valves.Tests.ValveTest", "Closes", Pass),
                    of_the_class("Valves.Tests.FastValveTest", "Closes", Fail),
                ],
                "failed",
            ),
            two(
                "8.13 php-sub: a PHP subclass failed",
                PHP,
                PHP_VALVE,
                &[PHP, "tests/FastValveTest.php"],
                &[("tests/FastValveTest.php", PHP_FAST)],
                vec![php("ValveTest", Pass), php("FastValveTest", Fail)],
                "failed",
            ),
            // The cost: a class of the same name in another module counts too.
            py(
                "8.13 cost: a subclass of another class of the name counts",
                PY_VALVE,
                &[PY, "other/test_pumps.py"],
                &[(
                    "other/test_pumps.py",
                    "class TestValve:\n    pass\n\n\nclass TestFastValve(TestValve):\n    pass\n",
                )],
                vec![
                    own("tests.test_valves.TestValve"),
                    fails("other.test_pumps.TestFastValve"),
                ],
                "failed",
            ),
            two(
                "8.13 guard: a passed case of a subclass proves no abstract base",
                JAVA,
                JAVA_VALVE,
                &[JAVA, "src/test/java/com/example/FastValveTest.java"],
                &[("src/test/java/com/example/FastValveTest.java", JAVA_FAST)],
                vec![of_the_class("com.example.FastValveTest", "closes", Pass)],
                "unbound",
            ),
            py(
                "8.13 guard: a skipped case of a second name beside a passed own case",
                PY_SAME,
                &[PY],
                &[(PY, PY_SAME)],
                vec![
                    own("tests.test_valves.TestValve"),
                    of("tests.test_valves.TestFastValve", "test_closes", Skip),
                ],
                "passed",
            ),
            // Item 6: a skipped case of a second name changes nothing, also for
            // a tag with weak links only, so the skip of section 8.11 does not
            // read it.
            py(
                "8.13 guard: a skipped case of a second name beside a weak pass",
                PY_SAME,
                &[PY],
                &[(PY, PY_SAME)],
                vec![
                    of("tests.test_valves.TestFastValve", "test_closes", Skip),
                    second(c("test_closes", None, None, Pass)),
                ],
                "passed+by-name",
            ),
            py(
                "8.13 guard: an alias of a base is a limit",
                PY_VALVE,
                &[PY, "tests/test_fast.py"],
                &[(
                    "tests/test_fast.py",
                    "from tests.test_valves import TestValve as V\n\n\nclass TestFastValve(V):\n    pass\n",
                )],
                vec![
                    own("tests.test_valves.TestValve"),
                    fails("tests.test_fast.TestFastValve"),
                ],
                "passed",
            ),
            two(
                "8.13 sep-colons: a failed case with another separator",
                "tests/valves.test.js",
                TWO_GROUPS,
                &["tests/valves.test.js"],
                &[],
                vec![sep("Valves :: timeout closes", Fail), sep_pass()],
                "failed+by-name",
            ),
            two(
                "8.13 sep-colons with a passed own case beside it",
                "tests/valves.test.js",
                TWO_GROUPS,
                &["tests/valves.test.js"],
                &[],
                vec![
                    sep("Valves :: timeout closes", Fail),
                    c(
                        "Valves timeout closes",
                        Some("Valves timeout closes"),
                        Some("tests/valves.test.js"),
                        Pass,
                    ),
                ],
                "passed",
            ),
            two(
                "8.13 guard: a separator with a letter does not count",
                "tests/valves.test.js",
                TWO_GROUPS,
                &["tests/valves.test.js"],
                &[],
                vec![sep("Valves and timeout closes", Fail), sep_pass()],
                "passed+by-name",
            ),
        ]
    }

    /// A tag file and 1 other test file, each with its text: the cells of the
    /// forms of the class lines and the import lines.
    #[allow(clippy::too_many_arguments)]
    fn second_file(
        id: &'static str,
        files: &'static [&'static str; 2],
        texts: &'static [(&'static str, &'static str); 2],
        cases: Vec<Case>,
        want: &'static str,
    ) -> Named {
        Named {
            files,
            manifests: texts,
            ..cell(id, files[0], texts[0].1, cases, want)
        }
    }

    /// The forms of the class lines of section 8.13 (items 2 and 5): each
    /// subclass makes a second name, so its failed case fails the tag.
    fn second_name_form_cells() -> Vec<Named> {
        use Outcome::{Fail, Pass};
        macro_rules! form {
            ($id:expr, $tag:expr, $tag_text:expr, $other:expr, $other_text:expr, $own:expr, $failed:expr) => {{
                const FILES: &[&str; 2] = &[$tag, $other];
                const TEXTS: &[(&str, &str); 2] = &[($tag, $tag_text), ($other, $other_text)];
                second_file($id, FILES, TEXTS, vec![$own, $failed], "failed")
            }};
        }
        macro_rules! python {
            ($id:expr, $other_text:expr, $name:expr) => {
                form!(
                    $id,
                    "tests/test_valves.py",
                    "class TestValve:\n    # covers: a#b\n    def test_closes(self):\n        pass\n",
                    "tests/test_fast.py",
                    $other_text,
                    of("tests.test_valves.TestValve", "test_closes", Pass),
                    of("tests.test_fast.TestFastValve", $name, Fail)
                )
            };
        }
        macro_rules! java {
            ($id:expr, $other_text:expr, $name:expr) => {
                form!(
                    $id,
                    "src/test/java/com/example/ValveTest.java",
                    "package com.example;\n\nclass ValveTest<T> {\n    // covers: a#b\n    @Test\n    void closes() {\n    }\n}\n",
                    "src/test/java/com/example/FastValveTest.java",
                    $other_text,
                    of("com.example.ValveTest", "closes", Pass),
                    of("com.example.FastValveTest", $name, Fail)
                )
            };
        }
        macro_rules! csharp {
            ($id:expr, $name:expr) => {
                form!(
                    $id,
                    "tests/ValveTest.cs",
                    "namespace Valves.Tests;\n\npublic class ValveTest\n{\n    // covers: a#b\n    [Fact]\n    public void Closes()\n    {\n    }\n}\n",
                    "tests/FastValveTest.cs",
                    "namespace Valves.Tests;\n\npublic class FastValveTest : ValveTest, IDisposable\n    where T : class\n{\n}\n",
                    of("Valves.Tests.ValveTest", "Closes", Pass),
                    of("Valves.Tests.FastValveTest", $name, Fail)
                )
            };
        }
        vec![
            python!(
                "8.13 form: a Python header over 3 lines, a dotted base second in the list",
                "from tests import test_valves\n\n\nclass TestFastValve(\n    OtherBase,\n    test_valves.TestValve,\n):\n    pass\n",
                "test_closes"
            ),
            python!(
                "8.13 form: a generic base and a keyword argument",
                "from tests import test_valves\n\n\nclass TestFastValve(test_valves.TestValve[int], metaclass=Meta):\n    pass\n",
                "test_closes"
            ),
            python!(
                "8.13 form: a row tail of pytest",
                "from tests.test_valves import TestValve\n\n\nclass TestFastValve(TestValve):\n    pass\n",
                "test_closes[1]"
            ),
            python!(
                "8.13 form: a decorated class with a comment after its head",
                "from tests.test_valves import TestValve\n\n\n@mark\nclass TestFastValve(TestValve):  # slow\n    pass\n",
                "test_closes"
            ),
            java!(
                "8.13 form: Java generics with extends and implements",
                "package com.example;\n\nclass FastValveTest<T> extends ValveTest<T> implements Closeable {\n}\n",
                "closes"
            ),
            java!(
                "8.13 form: extends on the next line, an annotation on the class line",
                "package com.example;\n\n@Nested public final class FastValveTest\n        extends com.example.ValveTest\n{\n}\n",
                "closes"
            ),
            java!(
                "8.13 form: a row tail of JUnit",
                "package com.example;\n\nclass FastValveTest extends ValveTest {\n}\n",
                "closes(int)[1]"
            ),
            form!(
                "8.13 form: a Kotlin primary constructor, the base second in the list",
                "src/test/kotlin/com/example/ValveTest.kt",
                "package com.example\n\nopen class ValveTest(x: Int) {\n    // covers: a#b\n    @Test\n    fun closes() {\n    }\n}\n",
                "src/test/kotlin/com/example/FastValveTest.kt",
                "package com.example\n\nclass FastValveTest(x: Int) : Closeable, ValveTest(x)\n",
                of("com.example.ValveTest", "closes", Pass),
                of("com.example.FastValveTest", "closes", Fail)
            ),
            csharp!(
                "8.13 form: the class before the name of xUnit",
                "FastValveTest.Closes"
            ),
            csharp!(
                "8.13 form: the full class before the name of xUnit",
                "Valves.Tests.FastValveTest.Closes"
            ),
            csharp!("8.13 form: a row tail of xUnit", "Closes(seconds: 3)"),
            form!(
                "8.13 form: a namespaced base of PHP and a data set",
                "tests/ValveTest.php",
                "<?php\n\nclass ValveTest extends TestCase\n{\n    // covers: a#b\n    public function testCloses(): void\n    {\n    }\n}\n",
                "tests/FastValveTest.php",
                "<?php\n\nfinal class FastValveTest extends \\App\\Tests\\ValveTest implements Slow\n{\n}\n",
                c(
                    "testCloses",
                    Some("ValveTest"),
                    Some("tests/ValveTest.php"),
                    Pass
                ),
                c(
                    "testCloses with data set #0",
                    Some("FastValveTest"),
                    Some("tests/FastValveTest.php"),
                    Fail
                )
            ),
        ]
    }

    /// The tag file and the other test files, each with its text, the tag file
    /// first.
    fn with_files(
        id: &'static str,
        files: &'static [&'static str],
        texts: &'static [(&'static str, &'static str)],
        cases: Vec<Case>,
        want: &'static str,
    ) -> Named {
        Named {
            files,
            manifests: texts,
            ..cell(id, files[0], texts[0].1, cases, want)
        }
    }

    macro_rules! of_files {
        ($id:expr, [$(($path:expr, $text:expr)),+], [$($case:expr),+], $want:expr) => {{
            const FILES: &[&str] = &[$($path),+];
            const TEXTS: &[(&str, &str)] = &[$(($path, $text)),+];
            with_files($id, FILES, TEXTS, vec![$($case),+], $want)
        }};
    }

    const V_PY: &str = "tests/test_valves.py";
    const V_CLASS: &str =
        "class TestValve:\n    # covers: a#b\n    def test_closes(self):\n        pass\n";
    const V_FUNCTION: &str = "# covers: a#b\ndef test_closes():\n    pass\n";
    const AGAIN: &str = "tests/test_again.py";
    const V_JAVA: &str = "src/test/java/com/example/ValveTest.java";
    const J_TAG: &str = "package com.example;\n\nclass ValveTest {\n    // covers: a#b\n    @Test\n    void closes() {\n    }\n}\n";
    const J_FAST: &str = "src/test/java/com/example/FastValveTest.java";
    const V_KT: &str = "src/test/kotlin/com/example/ValveTest.kt";
    const KT_TAG: &str = "package com.example\n\nopen class ValveTest {\n    // covers: a#b\n    @Test\n    open fun closes() {\n    }\n}\n";
    const KT_FAST: &str = "src/test/kotlin/com/example/FastValveTest.kt";

    fn py_own() -> Case {
        of("tests.test_valves.TestValve", "test_closes", Outcome::Pass)
    }
    fn py_fast() -> Case {
        of(
            "tests.test_valves.TestFastValve",
            "test_closes",
            Outcome::Fail,
        )
    }
    fn fn_own() -> Case {
        of("tests.test_valves", "test_closes", Outcome::Pass)
    }
    fn fn_again() -> Case {
        of("tests.test_again", "test_closes", Outcome::Fail)
    }
    fn j_own() -> Case {
        of("com.example.ValveTest", "closes", Outcome::Pass)
    }
    fn j_fast(name: &str) -> Case {
        of("com.example.FastValveTest", name, Outcome::Fail)
    }

    /// A subclass of the tag file, with its body, below the class of the tag.
    macro_rules! below_the_tag {
        ($id:expr, $body:expr, $want:expr) => {
            of_files!(
                $id,
                [(
                    V_PY,
                    concat!(
                        "class TestValve:\n    # covers: a#b\n    def test_closes(self):\n        pass\n\n\n",
                        "class TestFastValve(TestValve):\n",
                        $body
                    )
                )],
                [py_own(), py_fast()],
                $want
            )
        };
    }

    /// A tag above a pytest function, and a module that imports it.
    macro_rules! imported {
        ($id:expr, $again:expr, $want:expr) => {
            of_files!(
                $id,
                [(V_PY, V_FUNCTION), (AGAIN, $again)],
                [fn_own(), fn_again()],
                $want
            )
        };
    }

    /// A tag above a Java method, and the subclass in a file of its own.
    macro_rules! java_sub {
        ($id:expr, $sub:expr, $name:expr, $want:expr) => {
            of_files!(
                $id,
                [(V_JAVA, J_TAG), (J_FAST, $sub)],
                [j_own(), j_fast($name)],
                $want
            )
        };
    }

    /// The cells of section 8.14 of the design, with its guards. R1 and R2
    /// remove second names, so each guard of them keeps one that must stay.
    fn second_check_cells() -> Vec<Named> {
        use Outcome::{Fail, Pass};
        vec![
            // R1: a class that defines the test runs its own test.
            below_the_tag!(
                "8.14 o1: a subclass overrides the test",
                "    def test_closes(self):\n        assert False\n",
                "passed"
            ),
            below_the_tag!(
                "8.14 o2: a decorated override",
                "    @pytest.mark.slow\n    def test_closes(self):\n        assert False\n",
                "passed"
            ),
            below_the_tag!(
                "8.14 o3: an async override",
                "    async def test_closes(self):\n        assert False\n",
                "passed"
            ),
            below_the_tag!(
                "8.14 R1: a binding of the name in the body",
                "    test_closes = None\n",
                "passed"
            ),
            of_files!(
                "8.14 o4: a class below a class that overrides the test",
                [(
                    V_PY,
                    "class TestValve:\n    # covers: a#b\n    def test_closes(self):\n        pass\n\n\nclass TestMid(TestValve):\n    def test_closes(self):\n        pass\n\n\nclass TestLeaf(TestMid):\n    pass\n"
                )],
                [
                    py_own(),
                    of("tests.test_valves.TestLeaf", "test_closes", Fail)
                ],
                "passed"
            ),
            java_sub!(
                "8.14 o5: a Java override",
                "package com.example;\n\nclass FastValveTest extends ValveTest {\n    @Override\n    void closes() {\n    }\n}\n",
                "closes",
                "passed"
            ),
            java_sub!(
                "8.14 o6: a Java override with no annotation",
                "package com.example;\n\nclass FastValveTest extends ValveTest {\n    public void closes() {\n    }\n}\n",
                "closes",
                "passed"
            ),
            java_sub!(
                "8.14 o7: a Java overload, and only its case failed",
                "package com.example;\n\nclass FastValveTest extends ValveTest {\n    @ParameterizedTest\n    void closes(int x) {\n    }\n}\n",
                "closes(int)[1]",
                "passed"
            ),
            of_files!(
                "8.14 o8: a Kotlin override",
                [
                    (V_KT, KT_TAG),
                    (
                        KT_FAST,
                        "package com.example\n\nclass FastValveTest : ValveTest() {\n    override fun closes() {\n    }\n}\n"
                    )
                ],
                [j_own(), j_fast("closes")],
                "passed"
            ),
            of_files!(
                "8.14 o9: a PHP override",
                [
                    (
                        "tests/ValveTest.php",
                        "<?php\n\nclass ValveTest extends TestCase\n{\n    // covers: a#b\n    public function testClosesOnTimeout(): void\n    {\n    }\n}\n"
                    ),
                    (
                        "tests/FastValveTest.php",
                        "<?php\n\nclass FastValveTest extends ValveTest\n{\n    public function testClosesOnTimeout(): void\n    {\n    }\n}\n"
                    )
                ],
                [
                    c(
                        "testClosesOnTimeout",
                        Some("ValveTest"),
                        Some("tests/ValveTest.php"),
                        Pass
                    ),
                    c(
                        "testClosesOnTimeout",
                        Some("FastValveTest"),
                        Some("tests/FastValveTest.php"),
                        Fail
                    )
                ],
                "passed"
            ),
            // R2: the module level and the last binding of an import.
            imported!(
                "8.14 i1: a later definition replaces the imported test",
                "from tests.test_valves import *\n\n\ndef test_closes():\n    assert False\n",
                "passed"
            ),
            imported!(
                "8.14 i2: an import in a function",
                "def helper():\n    from tests.test_valves import test_closes\n\n\ndef test_closes():\n    assert False\n",
                "passed"
            ),
            imported!(
                "8.14 i2: an import in a function on 1 line",
                "def helper(): from tests.test_valves import test_closes\n\n\ndef test_closes():\n    assert False\n",
                "passed"
            ),
            // R3: an absolute import names the file beside it first.
            of_files!(
                "8.14 i3: an import of the module beside the file",
                [
                    (V_PY, V_FUNCTION),
                    (
                        "tests/other/test_valves.py",
                        "def test_closes():\n    pass\n"
                    ),
                    (
                        "tests/other/test_x.py",
                        "from test_valves import test_closes\n"
                    )
                ],
                [fn_own(), of("tests.other.test_x", "test_closes", Fail)],
                "passed"
            ),
            // R4: no class line in a string or a comment.
            of_files!(
                "8.14 i4: a class line in a string of Python",
                [(
                    V_PY,
                    "class TestValve:\n    # covers: a#b\n    def test_closes(self):\n        pass\n\n\nEXAMPLE = '''\nclass TestFastValve(TestValve):\n    pass\n'''\n"
                )],
                [py_own(), py_fast()],
                "passed"
            ),
            of_files!(
                "8.14 i5: a class line in a text block of Java",
                [(
                    V_JAVA,
                    "package com.example;\n\nclass ValveTest {\n    // covers: a#b\n    @Test\n    void closes() {\n    }\n\n    static final String EXAMPLE = \"\"\"\nclass FastValveTest extends ValveTest {}\n\"\"\";\n}\n"
                )],
                [j_own(), j_fast("closes")],
                "passed"
            ),
            java_sub!(
                "8.14 i5: a class line in a comment with no star",
                "package com.example;\n\n/*\nclass FastValveTest extends ValveTest {\n}\n*/\n",
                "closes",
                "passed"
            ),
            // R2.3: a line that goes on, and 2 statements on 1 line.
            imported!(
                "8.14 m1: an import over 2 lines with a backslash",
                "from tests.test_valves \\\nimport test_closes\n",
                "failed"
            ),
            imported!(
                "8.14 m2: a statement before the import on its line",
                "import os; from tests.test_valves import test_closes\n",
                "failed"
            ),
            imported!(
                "8.14 m2: a statement after the import on its line",
                "from tests.test_valves import test_closes; import os\n",
                "failed"
            ),
            of_files!(
                "8.14 m3: C# writes a nested subclass with `+` in the name",
                [
                    (
                        "tests/ValveTest.cs",
                        "namespace Valves.Tests;\n\npublic class ValveTest\n{\n    // covers: a#b\n    [Fact]\n    public void Closes()\n    {\n    }\n}\n"
                    ),
                    (
                        "tests/Outer.cs",
                        "namespace Valves.Tests;\n\npublic class Outer\n{\n    public class FastValveTest : ValveTest\n    {\n    }\n}\n"
                    )
                ],
                [
                    of("Valves.Tests.ValveTest", "Closes", Pass),
                    of(
                        "Valves.Tests.Outer+FastValveTest",
                        "Outer+FastValveTest.Closes",
                        Fail
                    )
                ],
                "failed"
            ),
            // R6.4: a long header.
            of_files!(
                "8.14 b1: a Kotlin header of 30 lines before its base",
                [
                    (V_KT, KT_TAG),
                    (
                        KT_FAST,
                        concat!(
                            "package com.example\n\nclass FastValveTest(\n",
                            "    val a: Int,\n    val b: Int,\n    val c: Int,\n    val d: Int,\n    val e: Int,\n    val f: Int,\n    val g: Int,\n    val h: Int,\n    val i: Int,\n    val j: Int,\n    val k: Int,\n    val l: Int,\n    val m: Int,\n    val n: Int,\n    val o: Int,\n    val p: Int,\n    val q: Int,\n    val r: Int,\n    val s: Int,\n    val t: Int,\n    val u: Int,\n    val v: Int,\n    val w: Int,\n    val x: Int,\n    val y: Int,\n    val z: Int,\n    val aa: Int,\n    val bb: Int,\n",
                            ") : ValveTest()\n"
                        )
                    )
                ],
                [j_own(), j_fast("closes")],
                "failed"
            ),
            // The guards of R1: only a definition in the body of the class
            // removes its second name.
            below_the_tag!(
                "8.14 guard: a def in a docstring of the subclass",
                "    \"\"\"\n    def test_closes(self):\n    \"\"\"\n",
                "failed"
            ),
            // In a file of its own: a `def` in the tag file makes the tag weak,
            // and then the rule of 8.11 hides a second name that wrongly goes.
            of_files!(
                "8.14 guard: a def nested in a method of the subclass",
                [
                    (V_PY, V_CLASS),
                    (
                        "tests/test_fast.py",
                        "from tests.test_valves import TestValve\n\n\nclass TestFastValve(TestValve):\n    def helper(self):\n        def test_closes():\n            pass\n"
                    )
                ],
                [
                    py_own(),
                    of("tests.test_fast.TestFastValve", "test_closes", Fail)
                ],
                "failed"
            ),
            below_the_tag!(
                "8.14 guard: a def with a longer name",
                "    def test_closes_fast(self):\n        pass\n",
                "failed"
            ),
            below_the_tag!(
                "8.14 guard: a keyword argument over 2 lines is no binding",
                "    cases = dict(\n    test_closes=1,\n    )\n",
                "failed"
            ),
            of_files!(
                "8.14 guard: a class with a second base that defines the test",
                [(
                    V_PY,
                    "class TestValve:\n    # covers: a#b\n    def test_closes(self):\n        pass\n\n\nclass TestMid(TestValve):\n    def test_closes(self):\n        pass\n\n\nclass TestBoth(TestMid, TestValve):\n    pass\n"
                )],
                [
                    py_own(),
                    of("tests.test_valves.TestBoth", "test_closes", Fail)
                ],
                "failed"
            ),
            java_sub!(
                "8.14 guard: the inherited test of an overload failed",
                "package com.example;\n\nclass FastValveTest extends ValveTest {\n    @ParameterizedTest\n    void closes(int x) {\n    }\n}\n",
                "closes",
                "failed"
            ),
            java_sub!(
                "8.14 guard: a name with empty brackets has no parameter",
                "package com.example;\n\nclass FastValveTest extends ValveTest {\n    @ParameterizedTest\n    void closes(int x) {\n    }\n}\n",
                "closes()",
                "failed"
            ),
            java_sub!(
                "8.14 guard: a method of another name",
                "package com.example;\n\nclass FastValveTest extends ValveTest {\n    void closesFast() {\n    }\n}\n",
                "closes",
                "failed"
            ),
            java_sub!(
                "8.14 guard: a call of the name in a field is no method",
                "package com.example;\n\nclass FastValveTest extends ValveTest {\n    int x = closes();\n}\n",
                "closes",
                "failed"
            ),
            // The 2 ends of the lookup of R5: a `classname` that is longer
            // than the second name, and one that is shorter, as pytest writes
            // them from another rootdir.
            of_files!(
                "8.14 R5: a classname with more folders than the second name",
                [
                    (V_PY, V_CLASS),
                    (
                        "tests/test_fast.py",
                        "from tests.test_valves import TestValve\n\n\nclass TestFastValve(TestValve):\n    pass\n"
                    )
                ],
                [
                    py_own(),
                    of("app.tests.test_fast.TestFastValve", "test_closes", Fail)
                ],
                "failed"
            ),
            of_files!(
                "8.14 R5: a classname with fewer folders than the second name",
                [
                    (V_PY, V_CLASS),
                    (
                        "tests/test_fast.py",
                        "from tests.test_valves import TestValve\n\n\nclass TestFastValve(TestValve):\n    pass\n"
                    )
                ],
                [py_own(), of("test_fast.TestFastValve", "test_closes", Fail)],
                "failed"
            ),
            // In a file of its own: a `def` in the tag file makes the tag weak,
            // and then the rule of 8.11 hides a second name that wrongly goes.
            of_files!(
                "8.14 guard: a def under a condition in the body of the subclass",
                [
                    (V_PY, V_CLASS),
                    (
                        "tests/test_fast.py",
                        "from tests.test_valves import TestValve\n\n\nclass TestFastValve(TestValve):\n    value = 1\n    if value:\n        def test_closes(self):\n            pass\n"
                    )
                ],
                [
                    py_own(),
                    of("tests.test_fast.TestFastValve", "test_closes", Fail)
                ],
                "failed"
            ),
            java_sub!(
                "8.14 guard: a method of an anonymous class in the subclass",
                "package com.example;\n\nclass FastValveTest extends ValveTest {\n    Runnable run = new Runnable() {\n        public void closes() {\n        }\n    };\n}\n",
                "closes",
                "failed"
            ),
            of_files!(
                "8.14 R1.4: a name with no tail cannot be compared with the types",
                [
                    (
                        V_JAVA,
                        "package com.example;\n\nclass ValveTest {\n    // covers: a#b\n    @ParameterizedTest\n    void closes(int x) {\n    }\n}\n"
                    ),
                    (
                        J_FAST,
                        "package com.example;\n\nclass FastValveTest extends ValveTest {\n    @ParameterizedTest\n    void closes(String s) {\n    }\n}\n"
                    )
                ],
                [
                    of("com.example.ValveTest", "closes(int)[1]", Pass),
                    j_fast("closes [1] value")
                ],
                "failed"
            ),
            // Where the scan reads a line as code that holds none, or a line
            // binds a name only under a condition, no second name goes.
            of_files!(
                "8.14 guard: a def in a string of Python that opens no block",
                [
                    (V_PY, V_CLASS),
                    (
                        "tests/test_fast.py",
                        "from tests.test_valves import TestValve\n\n\nclass TestFastValve(TestValve):\n    value = 1 + \"\"\"\n    def test_closes(self):\n    \"\"\"\n"
                    )
                ],
                [
                    py_own(),
                    of("tests.test_fast.TestFastValve", "test_closes", Fail)
                ],
                "failed"
            ),
            of_files!(
                "8.14 guard: a binding after a condition on its line in the subclass",
                [
                    (V_PY, V_CLASS),
                    (
                        "tests/test_fast.py",
                        "from tests.test_valves import TestValve\n\n\nclass TestFastValve(TestValve):\n    value = 1\n    if value: test_closes = None\n"
                    )
                ],
                [
                    py_own(),
                    of("tests.test_fast.TestFastValve", "test_closes", Fail)
                ],
                "failed"
            ),
            imported!(
                "8.14 guard: a binding in a string of Python that opens no block",
                "from tests.test_valves import test_closes\nvalue = 1 + \"\"\"\ntest_closes = 1\n\"\"\"\n",
                "failed"
            ),
            of_files!(
                "8.14 guard: a method in a raw string of C#",
                [
                    (
                        "tests/ValveTest.cs",
                        "namespace Valves.Tests;\n\npublic class ValveTest\n{\n    // covers: a#b\n    [Fact]\n    public void Closes()\n    {\n    }\n}\n"
                    ),
                    (
                        "tests/FastValveTest.cs",
                        "namespace Valves.Tests;\n\npublic class FastValveTest : ValveTest\n{\n    const string Code = \"\"\"\n    public void Closes()\n    \"\"\";\n}\n"
                    )
                ],
                [
                    of("Valves.Tests.ValveTest", "Closes", Pass),
                    of("Valves.Tests.FastValveTest", "Closes", Fail)
                ],
                "failed"
            ),
            of_files!(
                "8.14 guard: a method in a heredoc of PHP",
                [
                    (
                        "tests/ValveTest.php",
                        "<?php\n\nclass ValveTest extends TestCase\n{\n    // covers: a#b\n    public function testCloses(): void\n    {\n    }\n}\n"
                    ),
                    (
                        "tests/FastValveTest.php",
                        "<?php\n\nclass FastValveTest extends ValveTest\n{\n    private $code = <<<EOT\n    public function testCloses(): void\n    EOT;\n}\n"
                    )
                ],
                [
                    c(
                        "testCloses",
                        Some("ValveTest"),
                        Some("tests/ValveTest.php"),
                        Pass
                    ),
                    c(
                        "testCloses",
                        Some("FastValveTest"),
                        Some("tests/FastValveTest.php"),
                        Fail
                    )
                ],
                "failed"
            ),
            of_files!(
                "8.14 guard: a method in a raw string of Kotlin that opens within a line",
                [
                    (V_KT, KT_TAG),
                    (
                        KT_FAST,
                        "package com.example\n\nclass FastValveTest : ValveTest() {\n    val code = \"\"\"x\n    fun closes()\n    \"\"\"\n}\n"
                    )
                ],
                [j_own(), j_fast("closes")],
                "failed"
            ),
            // R2.2: a later binding takes an import away only as a statement of
            // the top level of the module. A binding in a block can fail to run,
            // so the second name stays.
            imported!(
                "8.14 block: a binding under an if",
                "from tests.test_valves import test_closes\nif SKIP:\n    test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: a binding after an if on its line",
                "from tests.test_valves import test_closes\nif SKIP: test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: a second statement after an if on its line",
                "from tests.test_valves import test_closes\nif SKIP: pass; test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: a def under an if",
                "from tests.test_valves import test_closes\nif SKIP:\n    def test_closes():\n        pass\n",
                "failed"
            ),
            imported!(
                "8.14 block: the else of the if that holds the import",
                "if FAST:\n    from tests.test_valves import test_closes\nelse:\n    test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: a binding after an else on its line",
                "from tests.test_valves import test_closes\nif SKIP:\n    pass\nelse: test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: a binding under a for",
                "from tests.test_valves import test_closes\nfor item in SKIPPED:\n    test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: a binding under a while",
                "from tests.test_valves import test_closes\nwhile SKIP:\n    test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: a binding under a with",
                "from tests.test_valves import test_closes\nwith guard():\n    test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: a binding under a match",
                "from tests.test_valves import test_closes\nmatch MODE:\n    case 1:\n        test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: a default of a lambda",
                "from tests.test_valves import test_closes\ncheck = lambda value, test_closes=None: value\n",
                "failed"
            ),
            imported!(
                "8.14 block: a star import, and a binding under an if",
                "from tests.test_valves import *\nif SKIP:\n    test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: a later line in the try block",
                "try:\n    from tests.test_valves import test_closes\n    test_closes = None\nexcept ImportError:\n    pass\n",
                "failed"
            ),
            imported!(
                "8.14 block: a binding in the else block of a try",
                "try:\n    from tests.test_valves import test_closes\nexcept ImportError:\n    pass\nelse:\n    test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: a binding in the finally block",
                "try:\n    from tests.test_valves import test_closes\nexcept ImportError:\n    pass\nfinally:\n    test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: the except block of a try that does not hold the import",
                "from tests.test_valves import test_closes\ntry:\n    import pumps\nexcept ImportError:\n    test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: the except block of a second try",
                "try:\n    from tests.test_valves import test_closes\nexcept ImportError:\n    pass\ntry:\n    import pumps\nexcept ImportError:\n    test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block: a star import, and the except block of a second try",
                "try:\n    from tests.test_valves import *\nexcept ImportError:\n    pass\ntry:\n    import pumps\nexcept ImportError:\n    test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 try: a binding in the except block of the import",
                "try:\n    from tests.test_valves import test_closes\nexcept ImportError:\n    test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 try: the try and its except each on 1 line",
                "try: from tests.test_valves import test_closes\nexcept ImportError: test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 try: a def in the except block of the import",
                "try:\n    from tests.test_valves import test_closes\nexcept ImportError:\n    def test_closes():\n        pass\n",
                "failed"
            ),
            imported!(
                "8.14 try: a star import, and a binding in its except block",
                "try:\n    from tests.test_valves import *\nexcept ImportError:\n    test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 try: a binding deeper in the except block of an outer try",
                "try:\n    try:\n        from tests.test_valves import test_closes\n    except ValueError:\n        pass\nexcept ImportError:\n    if True:\n        test_closes = None\n",
                "failed"
            ),
            imported!(
                "8.14 block guard: a later line at the top level",
                "from tests.test_valves import test_closes\ntest_closes = None\n",
                "passed"
            ),
            imported!(
                "8.14 block guard: a later def at the top level",
                "from tests.test_valves import test_closes\n\n\ndef test_closes():\n    assert False\n",
                "passed"
            ),
            imported!(
                "8.14 block guard: a second statement on a line of the top level",
                "from tests.test_valves import test_closes\ncount = 0; test_closes = None\n",
                "passed"
            ),
            imported!(
                "8.14 block guard: a lambda that is bound to the name",
                "from tests.test_valves import test_closes\ntest_closes = lambda: None\n",
                "passed"
            ),
            imported!(
                "8.14 block guard: a line of the top level after a block",
                "from tests.test_valves import test_closes\nif SKIP:\n    pass\ntest_closes = None\n",
                "passed"
            ),
            imported!(
                "8.14 block guard: a star import, and a later line at the top level",
                "from tests.test_valves import *\ntest_closes = None\n",
                "passed"
            ),
            imported!(
                "8.14 try guard: a later line after the whole try",
                "try:\n    from tests.test_valves import test_closes\nexcept ImportError:\n    pass\ntest_closes = None\n",
                "passed"
            ),
            imported!(
                "8.14 try guard: a later def after the whole try",
                "try:\n    from tests.test_valves import test_closes\nexcept ImportError:\n    pass\n\n\ndef test_closes():\n    assert False\n",
                "passed"
            ),
            // The guards of R2.
            imported!(
                "8.14 guard: a definition before the import",
                "def test_closes():\n    pass\n\n\nfrom tests.test_valves import *\n",
                "failed"
            ),
            imported!(
                "8.14 guard: a binding of the name in a function",
                "from tests.test_valves import test_closes\n\n\ndef helper():\n    test_closes = 1\n",
                "failed"
            ),
            imported!(
                "8.14 guard: a binding of a longer name",
                "from tests.test_valves import test_closes\ntest_closes_x = 1\n",
                "failed"
            ),
            imported!(
                "8.14 guard: a keyword argument after the import",
                "from tests.test_valves import test_closes\nsetup(\ntest_closes=1,\n)\n",
                "failed"
            ),
            imported!(
                "8.14 guard: an import under a condition",
                "import sys\nif sys:\n    from tests.test_valves import test_closes\n",
                "failed"
            ),
            imported!(
                "8.14 guard: an import after a condition on its line",
                "if True: from tests.test_valves import test_closes\n",
                "failed"
            ),
            imported!(
                "8.14 guard: a later star import of another module",
                "from tests.test_valves import test_closes\nfrom tests.pumps import *\n",
                "failed"
            ),
            // The guards of R3 and R4.
            of_files!(
                "8.14 guard: an import with no module beside the file",
                [
                    (V_PY, V_FUNCTION),
                    (
                        "tests/other/test_x.py",
                        "from test_valves import test_closes\n"
                    )
                ],
                [fn_own(), of("tests.other.test_x", "test_closes", Fail)],
                "failed"
            ),
            of_files!(
                "8.14 guard: a string on 1 line above a class",
                [(
                    V_PY,
                    "class TestValve:\n    # covers: a#b\n    def test_closes(self):\n        pass\n\n\n\"\"\"One line.\"\"\"\n\n\nclass TestOther(TestValve):\n    \"\"\"Two.\"\"\"\n"
                )],
                [
                    py_own(),
                    of("tests.test_valves.TestOther", "test_closes", Fail)
                ],
                "failed"
            ),
            of_files!(
                "8.14 guard: a Java string that holds the start of a comment",
                [
                    (V_JAVA, J_TAG),
                    (
                        J_FAST,
                        "package com.example;\n\nclass Paths {\n    String all = \"src/*\";\n}\n\nclass FastValveTest extends ValveTest {\n}\n/* end */\n"
                    )
                ],
                [j_own(), j_fast("closes")],
                "failed"
            ),
            of_files!(
                "8.14 guard: a block that does not close skips no line",
                [(
                    V_PY,
                    "class TestValve:\n    # covers: a#b\n    def test_closes(self):\n        pass\n\n\nEXAMPLE = '''\nclass TestFastValve(TestValve):\n    pass\n"
                )],
                [py_own(), py_fast()],
                "failed"
            ),
            of_files!(
                "8.14 guard: a triple quote inside an expression opens no block",
                [(
                    V_PY,
                    "class TestValve:\n    # covers: a#b\n    def test_closes(self):\n        pass\n\n\nEXAMPLE = 1 + '''\nclass TestFastValve(TestValve):\n    pass\n'''\n"
                )],
                [py_own(), py_fast()],
                "failed"
            ),
            // R1.4 with a tagged method that has parameters.
            of_files!(
                "8.14 R1.4: the tail of other types is the overload",
                [
                    (
                        V_JAVA,
                        "package com.example;\n\nclass ValveTest {\n    // covers: a#b\n    @ParameterizedTest\n    void closes(int x) {\n    }\n}\n"
                    ),
                    (
                        J_FAST,
                        "package com.example;\n\nclass FastValveTest extends ValveTest {\n    @ParameterizedTest\n    void closes(String s) {\n    }\n}\n"
                    )
                ],
                [
                    of("com.example.ValveTest", "closes(int)[1]", Pass),
                    j_fast("closes(String)[1]")
                ],
                "passed"
            ),
            of_files!(
                "8.14 R1.4: the tail of the tagged types is the inherited test",
                [
                    (
                        V_JAVA,
                        "package com.example;\n\nclass ValveTest {\n    // covers: a#b\n    @ParameterizedTest\n    void closes(final java.util.List<String> all, int x) {\n    }\n}\n"
                    ),
                    (
                        J_FAST,
                        "package com.example;\n\nclass FastValveTest extends ValveTest {\n    @ParameterizedTest\n    void closes(String s) {\n    }\n}\n"
                    )
                ],
                [
                    of("com.example.ValveTest", "closes(List, int)[1]", Pass),
                    j_fast("closes(List, int)[2]")
                ],
                "failed"
            ),
        ]
    }

    /// R6.3: a table at its bound is full. A failed case of the name under
    /// another class then fails the tag, and with no such case the tag passes.
    /// The bound of the tests is lower than 1,000,000, for both binders.
    #[test]
    fn a_full_table_never_gives_a_silent_pass() {
        use Outcome::{Fail, Pass};
        const OTHERS: &str = "class A(X):\n    pass\n\n\nclass B(X):\n    pass\n\n\nclass C(X):\n    pass\n\n\nclass D(X):\n    pass\n";
        let texts: &[(&str, &str)] = &[(V_PY, V_CLASS), ("tests/test_a.py", OTHERS)];
        let files = [V_PY, "tests/test_a.py"];
        calls::set_table_bound(Some(2));
        let other = of("tests.test_far.TestFar", "test_closes", Fail);
        let (full, bind) = run(V_PY, V_CLASS, None, &[py_own(), other], &files, texts);
        let skipped_other = of("tests.test_far.TestFar", "test_opens", Fail);
        let (quiet, _) = run(
            V_PY,
            V_CLASS,
            None,
            &[py_own(), skipped_other],
            &files,
            texts,
        );
        let own_fails = of("tests.test_valves.TestValve", "test_closes", Fail);
        let (own, own_bind) = run(V_PY, V_CLASS, None, &[own_fails], &files, texts);
        calls::set_table_bound(None);
        assert_eq!(full, Proof::Failed("test_closes".to_string()), "{bind:?}");
        assert!(bind.shared, "{bind:?}");
        assert!(matches!(quiet, Proof::Passed(..)), "{quiet:?}");
        assert!(
            matches!(own, Proof::Failed(_)) && !own_bind.shared,
            "{own_bind:?}"
        );
        let _ = Pass;
    }

    /// A statement with no end within its bound is not read, and it must not
    /// hide an import after it: an import only adds a second name.
    #[test]
    fn a_long_statement_hides_no_import_after_it() {
        let lines = format!("DATA = [\n{}]\n{FROM_AGAIN}", "    1,\n".repeat(250));
        let bytes = format!("DATA = [\n    {}\n]\n{FROM_AGAIN}", "1, ".repeat(30_000));
        let mut red = Vec::new();
        for (what, again) in [("250 lines", lines), ("90,000 bytes", bytes)] {
            let texts: &[(&str, &str)] = &[(V_PY, V_FUNCTION), (AGAIN, &again)];
            let cases = [fn_own(), fn_again()];
            let (proof, _) = run(V_PY, V_FUNCTION, None, &cases, &[V_PY, AGAIN], texts);
            if !matches!(proof, Proof::Failed(_)) {
                red.push(format!("after a statement of {what}: {proof:?}"));
            }
        }
        assert!(red.is_empty(), "{}", red.join("\n"));
    }

    const FROM_AGAIN: &str = "from tests.test_valves import test_closes\n";

    /// R6.4: a header with no end within its bound names each class, and R1
    /// still removes it where it defines the test.
    #[test]
    fn a_header_past_its_bound_names_each_class() {
        use Outcome::{Fail, Pass};
        let long = |body: &str| {
            format!(
                "package com.example\n\nclass FastValveTest(\n{}) : Other(){body}\n",
                "    val a: Int,\n".repeat(80)
            )
        };
        for (body, failed) in [
            ("", true),
            (" {\n    override fun closes() {\n    }\n}", false),
        ] {
            let sub = long(body);
            let texts: &[(&str, &str)] = &[(V_KT, KT_TAG), (KT_FAST, &sub)];
            let cases = [j_own(), j_fast("closes")];
            let (proof, _) = run(V_KT, KT_TAG, None, &cases, &[V_KT, KT_FAST], texts);
            assert_eq!(
                matches!(proof, Proof::Failed(_)),
                failed,
                "{body}: {proof:?}"
            );
        }
        let _ = (Fail, Pass);
    }

    /// A failed case of a second name makes the proof failed and the set
    /// shared; it is no case of the set.
    #[test]
    fn a_failed_case_of_a_second_name_is_shared_and_outside_the_set() {
        for n in second_name_cells()
            .into_iter()
            .filter(|n| n.want == "failed")
        {
            let (proof, bind) = run(n.path, n.text, None, &n.cases, n.files, n.manifests);
            assert!(
                matches!(proof, Proof::Failed(_)) && bind.shared && bind.cases == 1,
                "{}: {proof:?} {bind:?}",
                n.id
            );
        }
    }

    #[test]
    fn the_own_case_with_a_separator_of_jest_junit_ties_by_its_file() {
        let cell = checker_cells()
            .into_iter()
            .find(|n| n.id.starts_with("8.12 sep8"))
            .unwrap();
        let (_, bind) = run(cell.path, cell.text, None, &cell.cases, &[cell.path], &[]);
        assert_eq!(bind.fit, Some(Fit::File), "{bind:?}");
    }

    /// The cells of section 8.11 of the design of part B (Q6): where the set of
    /// a tag gives passed and has no passed own case, a failed or skipped case
    /// that names its test decides, also one that left the set. The guards keep
    /// their result.
    fn no_passed_own_cells() -> Vec<Named> {
        use Outcome::{Fail, Pass, Skip};
        const TS: &str = "tests/valves.test.ts";
        const VALVES: &str =
            "describe('Valves', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\n";
        const SAME: &str = "describe('Valves', () => {\n  it('closes', () => {\n  });\n});\n";
        const PUMP: &str = "describe('Pump', () => {\n  it('closes', () => {\n  });\n});\n";
        const GATE: &str = "// covers: a#b\n#[test]\nfn closes() {\n}\n";
        let defaults = |o| c("Valves closes", Some("Valves closes"), None, o);
        let templated = |o| c("Valves closes", Some("Valves.spec.js"), None, o);
        let weak = |id, cases, want| cell(id, TS, VALVES, cases, want);
        // `e2e/Valves.spec.js` defines the same test as the tag file.
        let s1 = |id, cases, want| Named {
            files: &["tests/valves.test.ts", "e2e/Valves.spec.js"],
            manifests: &[("e2e/Valves.spec.js", SAME)],
            ..weak(id, cases, want)
        };
        vec![
            s1(
                "8.11 S1: a template names another file that defines the test",
                vec![templated(Fail), second(defaults(Pass))],
                "failed+by-name",
            ),
            s1(
                "8.11 S1: the case of the template is skipped",
                vec![templated(Skip), second(defaults(Pass))],
                "skipped+by-name",
            ),
            weak(
                "8.11 S3: a title template drops the titles of the groups",
                vec![
                    c("closes", Some("Valves"), Some(TS), Fail),
                    second(defaults(Pass)),
                ],
                "failed+by-name",
            ),
            weak(
                "8.11 S3b: both templates leave the titles of the groups out of the name",
                vec![
                    c("closes", Some("Valves"), None, Fail),
                    second(defaults(Pass)),
                ],
                "failed+by-name",
            ),
            // `titleTemplate: "{filename} {title}"`: the name is no built head
            // of any row, so only the list by the `classname` finds the case.
            weak(
                "8.11: a title template writes a text before the title",
                vec![
                    c("valves.test.ts closes", Some("Valves closes"), None, Fail),
                    second(defaults(Pass)),
                ],
                "failed+by-name",
            ),
            Named {
                files: &["rust/tests/gate.rs"],
                manifests: &[("rust/Cargo.toml", "[package]\nname = \"gate-core\"\n")],
                ..cell(
                    "8.11 S4: a runner of Rust writes `_` for the `-` of the package",
                    "rust/tests/gate.rs",
                    GATE,
                    vec![
                        c("closes", Some("gate_core::gate"), None, Fail),
                        second(c("closes", None, None, Pass)),
                    ],
                    "failed+by-name",
                )
            },
            Named {
                case: Some("Valves closes"),
                text: "// covers: a#b case:\"Valves closes\"\n",
                ..s1(
                    "8.11: `case:` counts a failed case with the `file` of another file",
                    vec![
                        c(
                            "Valves closes",
                            Some("Valves closes"),
                            Some("e2e/Valves.spec.js"),
                            Fail,
                        ),
                        second(defaults(Pass)),
                    ],
                    "failed+by-name",
                )
            },
            s1(
                "8.11 guard: a passed own case keeps its result",
                vec![
                    c("Valves closes", Some("Valves closes"), Some(TS), Pass),
                    second(templated(Fail)),
                ],
                "passed",
            ),
            weak(
                "8.11 guard: a weak pass with no failed case of the name",
                vec![
                    defaults(Pass),
                    second(c("closes", Some("Valves closes"), None, Pass)),
                ],
                "passed+by-name",
            ),
            Named {
                files: &["tests/valves.test.ts", "e2e/pumps.spec.js"],
                manifests: &[("e2e/pumps.spec.js", PUMP)],
                ..weak(
                    "8.11 guard: a failed case of another full name does not count",
                    vec![
                        defaults(Pass),
                        second(c("Pump closes", Some("e2e/pumps.spec.js"), None, Fail)),
                    ],
                    "passed+by-name",
                )
            },
            weak(
                "8.11 guard: the full title of another test as a `classname` does not count",
                vec![
                    defaults(Pass),
                    second(c("closes", Some("Pumps closes"), None, Fail)),
                ],
                "passed+by-name",
            ),
            weak(
                "8.11 guard: a tag with no case keeps no case",
                vec![c("Valves opens", Some("Valves opens"), None, Fail)],
                "unbound",
            ),
        ]
    }

    /// S3 of section 8.10 with the one setting `titleTemplate: "{title}"`:
    /// jest-junit keeps its default `classname` `Valves closes`, and it writes
    /// no `file`. The `name` of the case is no built head, so the case leaves
    /// the set. Its `classname` is the full title of the test, so it counts
    /// beside the weak pass.
    #[test]
    fn a_title_template_alone_does_not_hide_the_failed_case() {
        use Outcome::{Fail, Pass};
        let cases = [
            c("closes", Some("Valves closes"), None, Fail),
            second(c("Valves closes", Some("Valves closes"), None, Pass)),
        ];
        let (proof, bind) = run(
            "tests/valves.test.ts",
            "describe('Valves', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\n",
            None,
            &cases,
            &["tests/valves.test.ts"],
            &[],
        );
        assert_eq!(proof, Proof::Failed("closes".to_string()));
        assert!(bind.shared && bind.by_name && bind.cases == 1, "{bind:?}");
    }

    /// The cells of section 8 of the design of part B. In each shape of the
    /// invariant, the case of the tagged test failed in one report, and a case
    /// of the same name passed in a second report. The control cells keep a
    /// case of another file out of the set.
    fn invariant_cells() -> Vec<Named> {
        use Outcome::{Fail, Pass};
        const FLAT: &str =
            "describe('format.js', () => {\n// covers: a#b\nit('formats', () => {\n});\n});\n";
        const EACH: &str = "describe.each([1])('lane %s', () => {\n  describe('format.js', () => {\n    // covers: a#b\n    it('formats', () => {\n    });\n  });\n});\n";
        const SWIFT: &str = "final class ValveTests: XCTestCase {\n    // covers: a#b\n    func testCloses() {\n    }\n}\n";
        const SCALA: &str =
            "class ValveSpec {\n  // covers: a#b\n  @Test def closes(): Unit = {\n  }\n}\n";
        let shape = |id, path, text, own: Case, namesake: Case, want| {
            cell(id, path, text, vec![own, second(namesake)], want)
        };
        const VALVES: &str =
            "describe('Valves', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\n";
        const MINITEST: &str = "module Valves\n  class ValveTest < Minitest::Test\n    # covers: a#b\n    def test_closes\n      assert true\n    end\n  end\nend\n";
        // A template of jest-junit writes a `classname` of any shape.
        let template = |id, classname| {
            shape(
                id,
                "tests/valves.test.js",
                VALVES,
                c("Valves closes", Some(classname), None, Fail),
                c("Valves closes", Some("Valves closes"), None, Pass),
                "failed+by-name",
            )
        };
        const TWO_GO: &[&str] = &[
            "tests/v.test.js",
            "go.mod",
            "pumps/a_test.go",
            "pumps/b_test.go",
        ];
        // A package of Go is 1 folder: a folder path names all its test files.
        let go_package = |id, other: &'static str, want| Named {
            files: TWO_GO,
            manifests: if other.is_empty() {
                &[
                    ("go.mod", "module example.org/app\n"),
                    (
                        "pumps/a_test.go",
                        "package pumps\n\nfunc TestCloses(t *testing.T) {\n}\n",
                    ),
                    ("pumps/b_test.go", "package pumps\n"),
                ]
            } else {
                &[
                    ("go.mod", "module example.org/app\n"),
                    (
                        "pumps/a_test.go",
                        "//go:build linux\n\npackage pumps\n\nfunc TestCloses(t *testing.T) {\n}\n",
                    ),
                    (
                        "pumps/b_test.go",
                        "//go:build !linux\n\npackage pumps\n\nfunc TestCloses(t *testing.T) {\n}\n",
                    ),
                ]
            },
            ..cell(
                id,
                "tests/v.test.js",
                "// covers: a#b\ntest('TestCloses', () => {\n});\n",
                vec![
                    c(
                        " TestCloses",
                        Some(" TestCloses"),
                        Some("tests/v.test.js"),
                        Pass,
                    ),
                    c("TestCloses", Some("example.org/app/pumps"), None, Fail),
                ],
                want,
            )
        };
        vec![
            template("8.1: a template of a classname with a dot", "Valves.closes"),
            template(
                "8.1: a template of a classname with 2 colons",
                "Valves::closes",
            ),
            template(
                "8.1: a template of a classname with a slash",
                "Valves/closes",
            ),
            template(
                "8.1: a template of the file path and the title",
                "tests/valves.test.js/closes",
            ),
            Named {
                files: &["tests/valves.test.js", "src/Valves.js"],
                manifests: &[("src/Valves.js", "x\n")],
                ..template(
                    "8.1: a template that writes a file of the tree",
                    "Valves.js",
                )
            },
            shape(
                "8.1: a class of minitest in a module",
                "test/valve_test.rb",
                MINITEST,
                c("test_closes", Some("Valves::ValveTest"), None, Fail),
                c("test_closes", None, None, Pass),
                "failed+no-identity",
            ),
            go_package(
                "8.2.1: a case of a Go package with 1 file that defines the test",
                "",
                "passed",
            ),
            go_package(
                "8.2.1: a case of a Go package with 2 files that define the test",
                "2",
                "failed+by-name",
            ),
            Named {
                files: &["tests/format.test.js", "src/format.js"],
                ..shape(
                    "8.1: a script title in a file with no indent",
                    "tests/format.test.js",
                    FLAT,
                    c("format.js formats", Some("format.js"), None, Fail),
                    c("format.js formats", Some("format.js formats"), None, Pass),
                    "failed+no-identity",
                )
            },
            Named {
                files: &["tests/format.test.js", "src/format.js"],
                ..shape(
                    "8.1: a script title in a group of describe.each",
                    "tests/format.test.js",
                    EACH,
                    c("lane 1 format.js formats", Some("format.js"), None, Fail),
                    c("lane 1 format.js formats", None, None, Pass),
                    "failed+no-identity",
                )
            },
            shape(
                "8.1: a func of Swift in a class",
                "Tests/AppTests/ValveTests.swift",
                SWIFT,
                c("testCloses", Some("AppTests.ValveTests"), None, Fail),
                c("testCloses", None, None, Pass),
                "failed+no-identity",
            ),
            shape(
                "8.1: a def of Scala with no folder of its package",
                "src/test/scala/ValveSpec.scala",
                SCALA,
                c("closes", Some("com.example.ValveSpec"), None, Fail),
                c("closes", None, None, Pass),
                "failed+by-name",
            ),
            // A row of another language builds no name for the tag. The row
            // of pytest would build `closes` and leave out the case of this
            // name.
            shape(
                "8.2.2: a row of another language builds no name for the tag",
                "src/test/scala/ValveSpec.scala",
                SCALA,
                c(
                    "ValveSpec.closes",
                    Some("com.example.ValveSpec"),
                    None,
                    Fail,
                ),
                c("closes", None, None, Pass),
                "failed+by-name",
            ),
            // A title reading never leaves the set, also where another file
            // defines its test. The read of the head must not skip that file.
            Named {
                files: &["tests/format.test.ts", "src/format.js"],
                manifests: &[(
                    "src/format.js",
                    "describe('format.js', () => {\n  it('formats', () => {\n  });\n});\n",
                )],
                ..shape(
                    "8.2.3: a title reading whose test another file defines",
                    "tests/format.test.ts",
                    "describe('format.js', () => {\n  // covers: a#b\n  it('formats', () => {\n  });\n});\n",
                    c("format.js > formats", Some("format.js"), None, Fail),
                    c("format.js > formats", Some("format.js"), None, Pass),
                    "failed+by-name",
                )
            },
            // The 3 control cells: a case of another file that defines the
            // test never fails the tag.
            Named {
                files: &["tests/valves.rs", "src/test/kotlin/ValveV1Test.kt"],
                manifests: &[
                    ("Cargo.toml", "[package]\nname = \"app\"\n"),
                    (
                        "src/test/kotlin/ValveV1Test.kt",
                        "package com.example\n\nclass ValveV1Test {\n    @Test fun closesv1() {\n    }\n}\n",
                    ),
                ],
                ..cell(
                    "8.7 control: a Kotlin case of a class of the code tree",
                    "tests/valves.rs",
                    "// covers: a#b\n#[test]\nfn closesv1() {\n}\n",
                    vec![
                        c("closesv1", Some("app::valves"), None, Pass),
                        c("closesv1", Some("com.example.ValveV1Test"), None, Fail),
                    ],
                    "passed",
                )
            },
            Named {
                files: &["tests/valves.rs", "py/test_gate.py"],
                manifests: &[
                    ("Cargo.toml", "[package]\nname = \"app\"\n"),
                    (
                        "py/test_gate.py",
                        "def test_closes_on_timeout():\n    pass\n",
                    ),
                ],
                ..cell(
                    "8.7 control: a pytest case of a module that defines the test",
                    "tests/valves.rs",
                    "// covers: a#b\n#[test]\nfn test_closes_on_timeout() {\n}\n",
                    vec![
                        c("test_closes_on_timeout", Some("app::valves"), None, Pass),
                        c("test_closes_on_timeout", Some("py.test_gate"), None, Fail),
                    ],
                    "passed",
                )
            },
            Named {
                files: &["tests/entry.test.ts", "tests/exit.test.ts"],
                manifests: &[(
                    "tests/exit.test.ts",
                    "describe('Gate', () => {\n  it('closes on timeout', () => {\n  });\n});\n",
                )],
                ..cell(
                    "8.7 control: a Vitest case of another file that defines the full title",
                    "tests/entry.test.ts",
                    "describe('Gate', () => {\n  // covers: a#b\n  it('closes on timeout', () => {\n  });\n});\n",
                    vec![
                        c(
                            "Gate > closes on timeout",
                            Some("tests/entry.test.ts"),
                            None,
                            Pass,
                        ),
                        c(
                            "Gate > closes on timeout",
                            Some("tests/exit.test.ts"),
                            None,
                            Fail,
                        ),
                    ],
                    "passed",
                )
            },
        ]
    }

    /// The cells of the identity of a case: its locator and its head (design
    /// 0.8.1, part B, section 1).
    fn identity_cells() -> Vec<Named> {
        use Outcome::{Fail, Pass};
        const JS: &str = "tests/valves.test.js";
        const TOP: &str = "// covers: a#b\ntest('alarms', () => {\n});\n";
        const JOIN: &str =
            "describe('Valves', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\n";
        const FORMAT: &str = "describe('format.js', () => {\n  // covers: a#b\n  it('formats', () => {\n  });\n});\n";
        const DOTTED: &str = "describe('Valves.open', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n});\n";
        const GO_ROOT: &str =
            "package gatesolo\n\n// covers: a#b\nfunc TestAlarms(t *testing.T) {\n}\n";
        const PY: &str = "# covers: a#b\ndef test_closes():\n    pass\n";
        vec![
            Named {
                files: &["tests/button.test.tsx", "src/Button.tsx"],
                ..cell(
                    "identity B2: a classname of one word does not hide the failed case",
                    "tests/button.test.tsx",
                    "describe('Button', () => {\n  // covers: a#b\n  it('renders', () => {\n  });\n});\n",
                    vec![
                        c("Button renders", Some("Button"), None, Fail),
                        c("Button renders", Some("Button renders"), None, Pass),
                    ],
                    "failed+by-name",
                )
            },
            Named {
                files: &["tests/valves.rs", "src/test/kotlin/ValveV1Test.kt"],
                manifests: &[
                    ("Cargo.toml", "[package]\nname = \"app\"\n"),
                    (
                        "src/test/kotlin/ValveV1Test.kt",
                        "package com.example\n\nclass ValveV1Test {\n    @Test fun closesv1() {\n    }\n}\n",
                    ),
                ],
                ..cell(
                    "identity B3: a failed namesake of another language fails no test",
                    "tests/valves.rs",
                    "// covers: a#b\n#[test]\nfn closesv1() {\n}\n",
                    vec![
                        c("closesv1", Some("app::valves"), None, Pass),
                        c("closesv1", Some("com.example.ValveV1Test"), None, Fail),
                    ],
                    "passed",
                )
            },
            Named {
                files: &["go.mod", "solo/go.mod", "root_test.go", "solo/solo_test.go"],
                manifests: &[
                    ("go.mod", "module example.org/app\n"),
                    ("solo/go.mod", "module gatesolo\n"),
                ],
                ..cell(
                    "identity E2c: the dot is the root of each module",
                    "solo/solo_test.go",
                    GO_ROOT,
                    vec![c("TestAlarms", Some("."), None, Pass)],
                    "passed+not-unique",
                )
            },
            Named {
                files: &["go.mod", "root_test.go", "tools/gatectl/other_test.go"],
                manifests: &[("go.mod", "module example.test/gatectl\n")],
                ..cell(
                    "identity: the short name of the root package can name a folder too",
                    "root_test.go",
                    GO_ROOT,
                    vec![c("TestAlarms", Some("gatectl"), None, Pass)],
                    "passed+not-unique",
                )
            },
            Named {
                files: &["go.mod", "a/entry/x_test.go", "b/entry/y_test.go"],
                manifests: &[("go.mod", "module example.test/gatectl\n")],
                ..cell(
                    "identity: a short word of 2 folders is not unique",
                    "a/entry/x_test.go",
                    GO_ROOT,
                    vec![c("TestAlarms", Some("entry"), None, Pass)],
                    "passed+not-unique",
                )
            },
            cell(
                "identity: jest-junit writes a space before a test outside a group",
                JS,
                TOP,
                vec![c(" alarms", Some(" alarms"), None, Fail)],
                "failed+by-name",
            ),
            cell(
                "identity: the same name with the file of jest-junit",
                JS,
                TOP,
                vec![c(" alarms", Some(" alarms"), Some(JS), Fail)],
                "failed",
            ),
            cell(
                "identity: jest-junit joins the titles with an angle",
                JS,
                JOIN,
                vec![c("Valves > closes", Some("Valves > closes"), None, Fail)],
                "failed+by-name",
            ),
            cell(
                "identity: jest-junit joins the titles with a single angle quote",
                JS,
                JOIN,
                vec![c(
                    "Valves \u{203a} closes",
                    Some("Valves \u{203a} closes"),
                    None,
                    Fail,
                )],
                "failed+by-name",
            ),
            cell(
                "identity: a dotted classname that is the title of a group",
                "tests/valves.test.ts",
                DOTTED,
                vec![c("Valves.open > closes", Some("Valves.open"), None, Fail)],
                "failed+by-name",
            ),
            cell(
                "note 1: a template in a nested group can give the full title",
                JS,
                "describe('Valves', () => {\n  // covers: a#b\n  it.skip('cold opens', () => {\n  });\n\n  describe('cold', () => {\n    it.each(['opens'])('%s', () => {\n    });\n  });\n});\n",
                vec![c(
                    "Valves cold opens",
                    Some("Valves cold opens"),
                    Some(JS),
                    Pass,
                )],
                "passed+not-unique",
            ),
            cell(
                "note 1: a template in another group cannot give the full title",
                JS,
                "describe('Valves', () => {\n  // covers: a#b\n  it.skip('cold opens', () => {\n  });\n\n  describe('hot', () => {\n    it.each(['opens'])('%s', () => {\n    });\n  });\n});\n",
                vec![c(
                    "Valves cold opens",
                    Some("Valves cold opens"),
                    Some(JS),
                    Pass,
                )],
                "passed",
            ),
            // A title that reads as the path of a script is a title too: the
            // path of the row of Vitest does not leave it out.
            cell(
                "identity: a classname that is a title reads as no script",
                "tests/format.test.ts",
                FORMAT,
                vec![
                    c("format.js > formats", Some("format.js"), None, Fail),
                    c("format.js formats", Some("format.js formats"), None, Pass),
                ],
                "failed+by-name",
            ),
            cell(
                "identity: a title of a script alone binds its failed case",
                "tests/format.test.ts",
                FORMAT,
                vec![c("format.js > formats", Some("format.js"), None, Fail)],
                "failed+by-name",
            ),
            cell(
                "identity: a classname that is a title reads as no path",
                "tests/api.test.ts",
                "describe('v1.0/users.get', () => {\n  // covers: a#b\n  it('gets', () => {\n  });\n});\n",
                vec![
                    c("v1.0/users.get > gets", Some("v1.0/users.get"), None, Fail),
                    c(
                        "v1.0/users.get gets",
                        Some("v1.0/users.get gets"),
                        None,
                        Pass,
                    ),
                ],
                "failed+by-name",
            ),
            // The guard: a `file` of another file stays decisive.
            cell(
                "identity: the file of another file leaves out a title reading",
                "tests/format.test.ts",
                FORMAT,
                vec![c(
                    "format.js > formats",
                    Some("format.js"),
                    Some("tests/other.test.ts"),
                    Fail,
                )],
                "unbound",
            ),
            // A title of a group can read as a full locator of any kind.
            cell(
                "identity: a classname that is a title reads as no folder",
                "tests/button.test.ts",
                "describe('components/Button', () => {\n  // covers: a#b\n  it('renders', () => {\n  });\n});\n",
                vec![
                    c(
                        "components/Button > renders",
                        Some("components/Button"),
                        None,
                        Fail,
                    ),
                    c(
                        "components/Button renders",
                        Some("components/Button renders"),
                        None,
                        Pass,
                    ),
                ],
                "failed+by-name",
            ),
            cell(
                "identity: a classname that is a title reads as no binary id",
                "tests/valves.test.ts",
                "describe('Valve::open', () => {\n  // covers: a#b\n  it('opens', () => {\n  });\n});\n",
                vec![
                    c("Valve::open > opens", Some("Valve::open"), None, Fail),
                    c("Valve::open opens", Some("Valve::open opens"), None, Pass),
                ],
                "failed+by-name",
            ),
            // The title of the test and the full title are title readings too.
            cell(
                "identity: 2 top-level tests of one title are no unique case",
                JS,
                "// covers: a#b\ntest('alarms', () => {\n});\n\ntest('alarms', () => {\n});\n",
                vec![c(" alarms", Some(" alarms"), Some(JS), Pass)],
                "passed+not-unique",
            ),
            Named {
                files: &["a/tests/test_valves.py", "b/tests/test_valves.py"],
                ..cell(
                    "identity: one pytest stem in 2 rootdirs is not unique",
                    "a/tests/test_valves.py",
                    PY,
                    vec![c("test_closes", Some("test_valves"), None, Pass)],
                    "passed+not-unique",
                )
            },
            // The `classname` can be the title of a group that the scanner
            // cannot read, so it does not hold the tag side of the reading.
            cell(
                "identity A6: a call with unreadable groups keeps a dotted title",
                "tests/fs.test.js",
                "describe('fs.readFile', () => {\n// covers: a#b\nit('reads', () => {\n});\n});\n",
                vec![
                    c("fs.readFile reads", Some("fs.readFile"), None, Fail),
                    c("fs.readFile reads", Some("fs.readFile reads"), None, Pass),
                ],
                "failed+no-identity",
            ),
            // A6 of part A: rule 1 never makes the own case another test.
            cell(
                "identity A6: a Go root package with no go.mod keeps its import path",
                "sensor_test.go",
                "package valves\n\n// covers: a#b\nfunc TestClose(t *testing.T) {\n}\n",
                vec![c("TestClose", Some("example.org/app"), None, Fail)],
                "failed+by-name",
            ),
            cell(
                "identity A6: a .NET tag with an unreadable namespace keeps its case",
                "tests/ValveTest.cs",
                "namespace Plant.Cold\n{\npublic class ValveTest\n{\n    // covers: a#b\n    [Fact]\n    public void Closes()\n    {\n    }\n}\n}\n",
                vec![c("Closes", Some("Plant.Cold.ValveTest"), None, Fail)],
                "failed+no-identity",
            ),
            cell(
                "identity A6: a JVM tag with an unreadable chain keeps its case",
                "src/test/java/com/example/ValveTest.java",
                "package com.example;\n\nclass ValveTest {\n// covers: a#b\n@Test\nvoid closes() {\n}\n}\n",
                vec![c("closes", Some("com.example.ValveTest"), None, Fail)],
                "failed+no-identity",
            ),
        ]
    }

    /// One cell with the text of a test file and its cases. With no list of
    /// files, the tag file is the one file.
    fn cell(
        id: &'static str,
        path: &'static str,
        text: &'static str,
        cases: Vec<Case>,
        want: &'static str,
    ) -> Named {
        Named {
            id,
            path,
            text,
            case: None,
            cases,
            files: &[],
            manifests: &[],
            want,
        }
    }

    /// The triggers of step 5: another definition can build the identity.
    fn trigger_cells() -> Vec<Named> {
        use Outcome::{Fail, Pass, Skip};
        const JS: &str = "tests/v.test.js";
        const RUNIF: &str = "// covers: a#b\ntest.skip('closes', () => {\n});\n\ntest.runIf(true)('closes', () => {\n});\n";
        const SKIPIF: &str = "// covers: a#b\ntest.skip('closes', () => {\n});\n\ntest.skipIf(false)('closes', () => {\n});\n";
        const FAILS: &str = "// covers: a#b\ntest.skip('closes', () => {\n});\n\ntest.fails('closes', () => {\n});\n";
        const SEQ: &str = "// covers: a#b\ntest.skip('closes', () => {\n});\n\ntest.sequential('closes', () => {\n});\n";
        const TPL: &str = "describe('Valves', () => {\n  // covers: a#b\n  it('closes on timeout', () => {\n  });\n  it(`closes on ${event}`, () => {\n  });\n});\n";
        const TPL_EACH: &str = "describe('Valves', () => {\n  // covers: a#b\n  it('closes 2', () => {\n  });\n  it.each(rows)('closes %i', () => {\n  });\n});\n";
        const TPL_OTHER: &str = "describe('Valves', () => {\n  // covers: a#b\n  it('closes', () => {\n  });\n  it(`opens ${event}`, () => {\n  });\n});\ndescribe('Pumps', () => {\n  it(`${event}`, () => {\n  });\n});\n";
        let jest = |name: &str, o| c(name, Some(name), Some(JS), o);
        let twice = |id, text| {
            cell(
                id,
                JS,
                text,
                vec![jest("closes", Skip), jest("closes", Pass)],
                "skipped+not-unique",
            )
        };
        let mut out = vec![
            twice("skip beside runIf, jest-junit with file", RUNIF),
            twice("skip beside skipIf", SKIPIF),
            twice("skip beside fails", FAILS),
            twice("skip beside sequential", SEQ),
            cell(
                "skip beside runIf in 2 reports",
                JS,
                RUNIF,
                vec![jest("closes", Skip), second(jest("closes", Pass))],
                "skipped+not-unique",
            ),
        ];
        const TOP: &str = "// covers: a#b\nit('closes', () => {\n});\n";
        out.push(cell(
            "a test with no group 2 times in one report of jest-junit is 2 cases",
            JS,
            TOP,
            vec![jest("closes", Pass), jest("closes", Skip)],
            "skipped",
        ));
        out.push(cell(
            "a test with no group 2 times in one report of Vitest is 2 cases",
            "tests/v.test.ts",
            TOP,
            vec![
                c("closes", Some("tests/v.test.ts"), None, Pass),
                c("closes", Some("tests/v.test.ts"), None, Skip),
            ],
            "skipped",
        ));
        const PREFIXED: &str = "// covers: a#b\ntest('closes', async () => {\n});\n\ntest('[smoke] closes', async () => {\n});\n";
        out.push(cell(
            "a title that looks like a project of Playwright is a twin",
            "e2e/v.spec.ts",
            PREFIXED,
            vec![
                c("closes", Some("v.spec.ts"), None, Pass),
                c("[smoke] closes", Some("v.spec.ts"), None, Skip),
            ],
            "skipped+not-unique",
        ));
        // The chain has no indent, so it is unreadable, and another file has the
        // dotted name of the namespace.
        out.push(Named {
            files: &["tests/ValveTest.cs", "Plant/Cold.cs"],
            ..cell(
                "step 2 keeps the case of a .NET test with an unreadable chain",
                "tests/ValveTest.cs",
                "namespace Plant.Cold;\npublic class ValveTest {\n// covers: a#b\n[Fact]\npublic void Closes() {\n}\n}\n",
                vec![c("Closes", Some("Plant.Cold.ValveTest"), None, Fail)],
                "failed+no-identity",
            )
        });
        let vt = |name: &str, o| c(name, Some("tests/v.test.ts"), None, o);
        out.push(cell(
            "a template literal makes the title, in another report",
            "tests/v.test.ts",
            TPL,
            vec![
                vt("Valves > closes on timeout", Skip),
                second(vt("Valves > closes on timeout", Pass)),
            ],
            "skipped+not-unique",
        ));
        out.push(cell(
            "a table with a placeholder makes the title, in another report",
            "tests/v.test.ts",
            TPL_EACH,
            vec![
                vt("Valves > closes 2", Skip),
                second(vt("Valves > closes 2", Pass)),
            ],
            "skipped+not-unique",
        ));
        for (id, text) in [
            (
                "a table on more than one line makes the title",
                "describe('Valves', () => {\n  // covers: a#b\n  it('closes 2', () => {\n  });\n  it.each([\n    [2],\n  ])('closes %i', () => {\n  });\n});\n",
            ),
            (
                "the title of a table can start on the next line",
                "describe('Valves', () => {\n  // covers: a#b\n  it('closes 2', () => {\n  });\n  it.each([\n    [2],\n  ])(\n    'closes %i',\n    () => {},\n  );\n});\n",
            ),
        ] {
            out.push(cell(
                id,
                "tests/v.test.ts",
                text,
                vec![
                    vt("Valves > closes 2", Skip),
                    second(vt("Valves > closes 2", Pass)),
                ],
                "skipped+not-unique",
            ));
        }
        out.push(cell(
            "a template that cannot make the title, or of another chain, is silent",
            "tests/v.test.ts",
            TPL_OTHER,
            vec![vt("Valves > closes", Pass)],
            "passed",
        ));
        const GO: &str = "//go:build linux\n\npackage valves\n\n// covers: a#b\nfunc TestClose(t *testing.T) {\n}\n";
        out.push(Named {
            files: &["valves/linux_test.go", "valves/other_test.go"],
            manifests: &[
                ("go.mod", "module example.org/app\n"),
                (
                    "valves/other_test.go",
                    "//go:build !linux\n\npackage valves\n\nfunc TestClose(t *testing.T) {\n}\n",
                ),
            ],
            ..cell(
                "Go build tags: one TestX in 2 files of the folder",
                "valves/linux_test.go",
                GO,
                vec![c("TestClose", Some("example.org/app/valves"), None, Pass)],
                "passed+not-unique",
            )
        });
        let rb = |name: &str, o| {
            c(
                name,
                Some("spec.valve_spec"),
                Some("./spec/valve_spec.rb"),
                o,
            )
        };
        for (id, text, name, want) in [
            (
                "include_examples in the group of the test",
                "describe Valve do\n  include_examples 'a valve'\n\n  # covers: a#b\n  it 'closes' do\n  end\nend\n",
                "Valve closes",
                "passed+not-unique",
            ),
            (
                "include_context in a group of the chain",
                "describe Valve do\n  include_context 'cold'\n\n  describe '#shut' do\n    # covers: a#b\n    it 'closes' do\n    end\n  end\nend\n",
                "Valve#shut closes",
                "passed+not-unique",
            ),
            (
                "include_examples in another group is silent",
                "describe Valve do\n  # covers: a#b\n  it 'closes' do\n  end\n\n  describe '#open' do\n    include_examples 'a valve'\n  end\nend\n",
                "Valve closes",
                "passed",
            ),
        ] {
            out.push(cell(
                id,
                "spec/valve_spec.rb",
                text,
                vec![rb(name, Pass)],
                want,
            ));
        }
        out.push(Named {
            files: &["src/test/java/ValveTest.java", "web/pumps.test.ts"],
            manifests: &[(
                "web/pumps.test.ts",
                "describe('Valves', () => {\n  it('closes', () => {\n  });\n});\n",
            )],
            ..cell(
                "a failed case of Vitest is another test for a JVM file with no package",
                "src/test/java/ValveTest.java",
                "class ValveTest {\n    // covers: a#b\n    @Test\n    void closes() {\n    }\n}\n",
                vec![
                    c("closes", Some("ValveTest"), None, Pass),
                    c("Valves > closes", Some("web/pumps.test.ts"), None, Fail),
                ],
                "passed",
            )
        });
        out
    }

    /// The crate kinds of a Rust unit test.
    fn crate_cells() -> Vec<Named> {
        use Outcome::{Fail, Pass};
        const RS: &str = "#[cfg(test)]\nmod tests {\n    // covers: a#b\n    #[test]\n    fn closes() {\n    }\n}\n";
        const PKG: (&str, &str) = ("Cargo.toml", "[package]\nname = \"pump-app\"\n");
        const LIB: (&str, &str) = ("src/lib.rs", "pub mod valves;\n");
        const LIB_OTHER: (&str, &str) = ("src/lib.rs", "pub mod pumps;\n");
        const MAIN: (&str, &str) = ("src/main.rs", "#[cfg(unix)]\nmod valves;\nfn main() {}\n");
        const MAIN_OTHER: (&str, &str) = ("src/main.rs", "mod cli;\nfn main() {}\n");
        const LIB_NESTED: (&str, &str) = (
            "src/lib.rs",
            "cfg_if::cfg_if! {\n    if #[cfg(unix)] {\n        pub mod valves;\n    }\n}\n",
        );
        const MAIN_NESTED: (&str, &str) = (
            "src/main.rs",
            "cfg_if::cfg_if! {\n    if #[cfg(unix)] {\n        mod valves;\n    }\n}\nfn main() {}\n",
        );
        let unit = |classname: &str, o| c("valves::tests::closes", Some(classname), None, o);
        let lib = |o| unit("pump-app", o);
        let bin = |o| unit("pump-app::bin/pump-app", o);
        let of = |id, manifests, cases, want| Named {
            manifests,
            ..cell(id, "src/valves.rs", RS, cases, want)
        };
        vec![
            of("A3 a library only", &[PKG, LIB], vec![lib(Pass)], "passed"),
            of("A3 a binary only", &[PKG, MAIN], vec![bin(Pass)], "passed"),
            of(
                "a binary only has no library case",
                &[PKG, MAIN],
                vec![lib(Pass)],
                "unbound",
            ),
            of(
                "both roots, the library declares the module",
                &[PKG, LIB, MAIN_OTHER],
                vec![lib(Pass), bin(Fail)],
                "passed",
            ),
            of(
                "both roots, the binary declares the module",
                &[PKG, LIB_OTHER, MAIN],
                vec![bin(Pass), lib(Fail)],
                "passed",
            ),
            of(
                "both roots declare the module: the library case",
                &[PKG, LIB, MAIN],
                vec![lib(Pass)],
                "passed+by-name",
            ),
            of(
                "both roots declare the module: a failed binary case stays",
                &[PKG, LIB, MAIN],
                vec![lib(Pass), bin(Fail)],
                "failed+by-name",
            ),
            of(
                "the library declares at an indent: a failed library case stays",
                &[PKG, LIB_NESTED, MAIN],
                vec![lib(Fail), bin(Pass)],
                "failed+by-name",
            ),
            of(
                "the binary declares at an indent: a failed binary case stays",
                &[PKG, LIB, MAIN_NESTED],
                vec![lib(Pass), bin(Fail)],
                "failed+by-name",
            ),
            of(
                "a line at an indent alone does not tie the module to the library",
                &[PKG, LIB_NESTED, MAIN_OTHER],
                vec![lib(Pass)],
                "passed+by-name",
            ),
            of(
                "a line at an indent alone does not tie the module to the binary",
                &[PKG, LIB_OTHER, MAIN_NESTED],
                vec![bin(Pass)],
                "passed+by-name",
            ),
            of(
                "both roots declare the module at an indent",
                &[PKG, LIB_NESTED, MAIN_NESTED],
                vec![lib(Pass), bin(Fail)],
                "failed+by-name",
            ),
        ]
    }

    /// 2 classes of one name in 2 namespaces are 2 identities.
    fn namespace_cells() -> Vec<Named> {
        use Outcome::{Fail, Pass};
        const CS: &str = "namespace Plant.Cold;\n\npublic class ValveTest\n{\n    // covers: a#b\n    [Fact]\n    public void Closes()\n    {\n    }\n}\n";
        const JAVA: &str = "package com.cold;\n\nclass ValveTest {\n    // covers: a#b\n    @Test\n    void closes() {\n    }\n}\n";
        const CS_FILES: &[&str] = &["cold/ValveTest.cs", "hot/ValveTest.cs"];
        const JAVA_FILES: &[&str] = &[
            "src/test/java/com/cold/ValveTest.java",
            "src/test/java/com/hot/ValveTest.java",
        ];
        const MODULES: &[&str] = &[
            "a/src/test/java/com/cold/ValveTest.java",
            "b/src/test/java/com/cold/ValveTest.java",
        ];
        let net = |ns: &str, o| c("Closes", Some(&format!("{ns}.ValveTest")), None, o);
        let jvm = |ns: &str, o| c("closes", Some(&format!("{ns}.ValveTest")), None, o);
        let of = |id, text, files: &'static [&'static str], cases, want| Named {
            files,
            ..cell(id, files[0], text, cases, want)
        };
        vec![
            of(
                "A3 .NET: one class name in 2 namespaces, silent",
                CS,
                CS_FILES,
                vec![net("Plant.Cold", Pass), net("Plant.Hot", Fail)],
                "passed",
            ),
            of(
                ".NET: only the case of the other namespace",
                CS,
                CS_FILES,
                vec![net("Plant.Hot", Pass)],
                "unbound",
            ),
            of(
                "A3 JVM: one class name in 2 packages, silent",
                JAVA,
                JAVA_FILES,
                vec![jvm("com.cold", Pass), jvm("com.hot", Fail)],
                "passed",
            ),
            of(
                "one full class name in 2 modules is weak",
                JAVA,
                MODULES,
                vec![jvm("com.cold", Pass)],
                "passed+not-unique",
            ),
        ]
    }

    /// A file of the code tree with its text.
    type Source = (&'static str, &'static str);

    /// A cell of the class index: the tag file, the other files of the code
    /// tree, and the `classname` and the name of the test under the tag.
    struct Indexed {
        id: &'static str,
        tag: Source,
        others: Vec<Source>,
        classname: &'static str,
        name: &'static str,
        /// True when another file declares the full class name.
        weak: bool,
    }

    fn indexed_cells() -> Vec<Indexed> {
        // .NET: the folders of no file show the namespace.
        const CS: Source = (
            "unit/ValveTest.cs",
            "namespace Plant.Cold;\n\npublic class ValveTest\n{\n    // covers: a#b\n    [Fact]\n    public void Closes()\n    {\n    }\n}\n",
        );
        const CS_NESTED: Source = (
            "unit/OuterTest.cs",
            "namespace Plant.Cold;\n\npublic class Outer\n{\n    public class Inner\n    {\n        // covers: a#b\n        [Fact]\n        public void Closes()\n        {\n        }\n    }\n}\n",
        );
        const CS_ABC: Source = (
            "unit/CTest.cs",
            "namespace A.B;\n\npublic class C\n{\n    // covers: a#b\n    [Fact]\n    public void Closes()\n    {\n    }\n}\n",
        );
        const CS_SHOWN: Source = (
            "a/Plant/Cold/ValveTest.cs",
            "namespace Plant.Cold;\n\npublic class ValveTest\n{\n    // covers: a#b\n    [Fact]\n    public void Closes()\n    {\n    }\n}\n",
        );
        const JAVA: Source = (
            "a/ValveTest.java",
            "package com.cold;\n\nclass ValveTest {\n    // covers: a#b\n    @Test\n    void closes() {\n    }\n}\n",
        );
        const JAVA_SHOWN: Source = (
            "a/src/test/java/com/cold/ValveTest.java",
            "package com.cold;\n\nclass ValveTest {\n    // covers: a#b\n    @Test\n    void closes() {\n    }\n}\n",
        );
        const KT: Source = (
            "a/ValveTest.kt",
            "package com.cold\n\nclass ValveTest {\n    // covers: a#b\n    @Test\n    fun closes() {\n    }\n}\n",
        );
        const JAVA_NESTED: Source = (
            "a/Outer.java",
            "package com.cold;\n\nclass Outer {\n    @Nested\n    class Inner {\n        // covers: a#b\n        @Test\n        void closes() {\n        }\n    }\n}\n",
        );
        const JAVA_INNER: Source = (
            "a/Inner.java",
            "package com.cold;\n\nclass Inner {\n    // covers: a#b\n    @Test\n    void closes() {\n    }\n}\n",
        );
        const JAVA_DEFAULT: Source = (
            "a/ValveTest.java",
            "class ValveTest {\n    // covers: a#b\n    @Test\n    void closes() {\n    }\n}\n",
        );
        const TWIN_CS: &str = "namespace Plant.Cold;\n\npublic class ValveTest\n{\n}\n";
        const TWIN_JAVA: &str = "package com.cold;\n\nclass ValveTest {\n}\n";
        fn cell(
            weak: bool,
            id: &'static str,
            tag: Source,
            classname: &'static str,
            name: &'static str,
            others: Vec<Source>,
        ) -> Indexed {
            Indexed {
                id,
                tag,
                others,
                classname,
                name,
                weak,
            }
        }
        let net = |weak, id, path, text| {
            cell(
                weak,
                id,
                CS,
                "Plant.Cold.ValveTest",
                "Closes",
                vec![(path, text)],
            )
        };
        let jvm = |weak, id, path, text| {
            cell(
                weak,
                id,
                JAVA,
                "com.cold.ValveTest",
                "closes",
                vec![(path, text)],
            )
        };
        let abc = |id, text| {
            cell(
                true,
                id,
                CS_ABC,
                "A.B.C",
                "Closes",
                vec![("other/Specs.cs", text)],
            )
        };
        vec![
            net(
                true,
                ".NET: one namespace in 2 files, folders that do not show it",
                "other/ValveTest.cs",
                TWIN_CS,
            ),
            cell(
                true,
                ".NET: one namespace in 2 files, folders that show it",
                CS_SHOWN,
                "Plant.Cold.ValveTest",
                "Closes",
                vec![("b/Plant/Cold/ValveTest.cs", TWIN_CS)],
            ),
            net(
                true,
                ".NET: the file name of the twin differs from the class",
                "other/Specs.cs",
                TWIN_CS,
            ),
            net(
                true,
                ".NET: the twin is outside the test files",
                "src/Production.cs",
                TWIN_CS,
            ),
            net(
                true,
                ".NET: a namespace block",
                "other/Specs.cs",
                "namespace Plant.Cold\n{\n    public class ValveTest\n    {\n    }\n}\n",
            ),
            abc(
                ".NET: nested namespace blocks on one line",
                "namespace A { namespace B {\n    public class C { }\n} }\n",
            ),
            abc(
                ".NET: nested namespace blocks with an indent",
                "namespace A\n{\n    namespace B\n    {\n        public class C\n        {\n        }\n    }\n}\n",
            ),
            abc(
                ".NET: nested namespace blocks with no indent",
                "namespace A {\nnamespace B {\npublic class C {\n}\n}\n}\n",
            ),
            abc(
                ".NET: the whole twin on one line",
                "namespace A { namespace B { public class C { } } }\n",
            ),
            net(
                true,
                ".NET: a file-scoped namespace after a byte order mark",
                "other/Specs.cs",
                "\u{feff}namespace Plant.Cold;\npublic class ValveTest { }\n",
            ),
            net(
                true,
                ".NET: a twin file in UTF-16, as it reads",
                "other/Specs.cs",
                "\u{fffd}\u{fffd}n\0a\0m\0e\0s\0p\0a\0c\0e\0 \0P\0l\0a\0n\0t\0.\0C\0o\0l\0d\0;\0\n\0c\0l\0a\0s\0s\0 \0V\0a\0l\0v\0e\0T\0e\0s\0t\0 \0{\0 \0}\0\n\0",
            ),
            net(
                true,
                ".NET: a second namespace of a file with 2",
                "other/Specs.cs",
                "namespace Plant.Hot\n{\n    public class Pump { }\n}\nnamespace Plant.Cold\n{\n    public class ValveTest { }\n}\n",
            ),
            net(
                true,
                ".NET: a twin `record class`",
                "other/Specs.cs",
                "namespace Plant.Cold;\n\npublic record class ValveTest;\n",
            ),
            net(
                true,
                ".NET: a twin `partial class`",
                "other/Specs.cs",
                "namespace Plant.Cold;\n\npublic partial class ValveTest { }\n",
            ),
            net(
                true,
                ".NET: a twin bare `record` with parameters",
                "other/Specs.cs",
                "namespace Plant.Cold;\n\npublic record ValveTest(int Id);\n",
            ),
            net(
                true,
                ".NET: a twin bare `record` with its body on the next line",
                "other/Specs.cs",
                "namespace Plant.Cold;\n\npublic record ValveTest\n{\n}\n",
            ),
            net(
                true,
                ".NET: a twin generic bare `record` with a base",
                "other/Specs.cs",
                "namespace Plant.Cold;\n\n[Tag] public sealed record ValveTest<T> : Base;\n",
            ),
            net(
                true,
                ".NET: a twin `record struct`",
                "other/Specs.cs",
                "namespace Plant.Cold;\n\npublic record struct ValveTest(int Id);\n",
            ),
            net(
                true,
                ".NET: a twin `struct`",
                "other/Specs.cs",
                "namespace Plant.Cold;\n\npublic struct ValveTest\n{\n}\n",
            ),
            net(
                true,
                ".NET: a twin `readonly struct`",
                "other/Specs.cs",
                "namespace Plant.Cold;\n\ninternal readonly struct ValveTest : IEquatable<ValveTest>;\n",
            ),
            net(
                true,
                ".NET: a twin `ref struct`",
                "other/Specs.cs",
                "namespace Plant.Cold;\n\nref struct ValveTest { }\n",
            ),
            net(
                true,
                ".NET: a twin `enum`",
                "other/Specs.cs",
                "namespace Plant.Cold;\n\npublic enum ValveTest\n{\n    Open,\n}\n",
            ),
            net(
                false,
                ".NET: a constraint `struct` declares nothing",
                "other/Uses.cs",
                "namespace Plant.Cold;\n\npublic class Uses<T> where T : struct\n{\n    public ValveTest Last;\n}\n",
            ),
            jvm(
                true,
                "JVM: a twin Java `enum`",
                "b/Specs.java",
                "package com.cold;\n\npublic enum ValveTest {\n    OPEN\n}\n",
            ),
            jvm(
                false,
                "JVM: `enum` of a Kotlin file is a plain word",
                "b/Uses.kt",
                "package com.cold\n\nval enum ValveTest = 1\n",
            ),
            jvm(
                true,
                "JVM: a twin Java `record`",
                "b/Specs.java",
                "package com.cold;\n\nrecord ValveTest(int id) {}\n",
            ),
            jvm(
                true,
                "JVM: a twin generic Java `record`",
                "b/Specs.java",
                "package com.cold;\n\npublic record ValveTest<T>(T id) {\n}\n",
            ),
            net(
                true,
                ".NET: a twin file with the extension .CS",
                "other/A14.CS",
                TWIN_CS,
            ),
            jvm(
                true,
                "JVM: a twin file with the extension .JAVA",
                "other/A14.JAVA",
                TWIN_JAVA,
            ),
            jvm(
                true,
                "JVM: a twin file with the extension .Kt",
                "other/A14.Kt",
                "package com.cold\n\nclass ValveTest {\n}\n",
            ),
            cell(
                true,
                ".NET: a tag file with the extension .Cs",
                ("unit/ValveTest.Cs", CS.1),
                "Plant.Cold.ValveTest",
                "Closes",
                vec![("other/Specs.cs", TWIN_CS)],
            ),
            cell(
                true,
                "JVM: a tag file with the extension .JAVA",
                ("a/ValveTest.JAVA", JAVA.1),
                "com.cold.ValveTest",
                "closes",
                vec![("b/Specs.java", TWIN_JAVA)],
            ),
            net(
                true,
                ".NET: attributes and modifiers on the line of the class",
                "other/Specs.cs",
                "namespace Plant.Cold;\n\n[Collection(\"db\")] [Trait(\"a\", \"b\")] public sealed class ValveTest : Base<int>\n{\n}\n",
            ),
            cell(
                true,
                ".NET: a twin nested class chain",
                CS_NESTED,
                "Plant.Cold.Outer+Inner",
                "Closes",
                vec![(
                    "other/Specs.cs",
                    "namespace Plant.Cold;\n\npublic class Outer\n{\n    public class Inner\n    {\n    }\n}\n",
                )],
            ),
            jvm(
                true,
                "JVM: one full class name in 2 modules, folders that do not show the package",
                "b/ValveTest.java",
                TWIN_JAVA,
            ),
            cell(
                true,
                "JVM: one full class name in 2 modules, folders that show the package",
                JAVA_SHOWN,
                "com.cold.ValveTest",
                "closes",
                vec![("b/src/test/java/com/cold/ValveTest.java", TWIN_JAVA)],
            ),
            jvm(
                true,
                "JVM: a Kotlin twin in Specs.kt",
                "b/Specs.kt",
                "package com.cold\n\nclass ValveTest {\n}\n",
            ),
            cell(
                true,
                "JVM: a Kotlin tag and a Java twin",
                KT,
                "com.cold.ValveTest",
                "closes",
                vec![("b/Other.java", TWIN_JAVA)],
            ),
            jvm(
                true,
                "JVM: a twin `data class`",
                "b/Specs.kt",
                "package com.cold\n\ndata class ValveTest(val id: Int)\n",
            ),
            jvm(
                true,
                "JVM: a twin `object`",
                "b/Specs.kt",
                "package com.cold\n\nobject ValveTest {\n}\n",
            ),
            jvm(
                true,
                "JVM: a twin `interface`",
                "b/Specs.kt",
                "package com.cold\n\ninterface ValveTest\n",
            ),
            jvm(
                true,
                "JVM: a .kt file with 2 classes",
                "b/Specs.kt",
                "package com.cold\n\nclass PumpTest {\n}\n\nclass ValveTest {\n}\n",
            ),
            jvm(
                true,
                "JVM: Java annotations and modifiers on the line of the class",
                "b/Specs.java",
                "package com.cold;\n\n@ExtendWith(Ext.class) @Tag(\"db\") public final class ValveTest {\n}\n",
            ),
            jvm(
                true,
                "JVM: an annotation between the modifiers",
                "b/Specs.java",
                "package com.cold;\n\npublic @Tag(\"db\") final class ValveTest {\n}\n",
            ),
            jvm(
                true,
                "JVM: Kotlin annotations and modifiers on the line of the class",
                "b/Specs.kt",
                "package com.cold\n\n@Tag(\"db\") internal open class ValveTest : Base() {\n}\n",
            ),
            jvm(
                true,
                "JVM: a block comment before the class on its line",
                "b/Specs.java",
                "package com.cold;\n\n/* made */ class ValveTest {\n}\n",
            ),
            jvm(
                true,
                "JVM: the name on the line below the keyword",
                "b/Specs.java",
                "package com.cold;\n\npublic class\n    ValveTest {\n}\n",
            ),
            cell(
                true,
                "JVM: a twin nested class chain",
                JAVA_NESTED,
                "com.cold.Outer$Inner",
                "closes",
                vec![(
                    "b/Specs.kt",
                    "package com.cold\n\nclass Outer {\n    inner class Inner {\n    }\n}\n",
                )],
            ),
            cell(
                true,
                "JVM: the default package in 2 modules",
                JAVA_DEFAULT,
                "ValveTest",
                "closes",
                vec![("b/Specs.kt", "class ValveTest {\n}\n")],
            ),
            cell(
                true,
                "JVM: no package line, a twin with the package of the classname",
                JAVA_DEFAULT,
                "a.ValveTest",
                "closes",
                vec![("b/Specs.kt", "package a\n\nclass ValveTest {\n}\n")],
            ),
            cell(
                true,
                "JVM: the default package, a twin below prose with the word package",
                JAVA_DEFAULT,
                "ValveTest",
                "closes",
                vec![(
                    "b/Specs.java",
                    "/*\n  This package holds the valves.\n*/\nclass ValveTest {\n}\n",
                )],
            ),
            // The silent cells.
            cell(
                false,
                ".NET: a single file",
                CS,
                "Plant.Cold.ValveTest",
                "Closes",
                vec![],
            ),
            net(
                false,
                ".NET: one class name in 2 namespaces",
                "other/ValveTest.cs",
                "namespace Plant.Hot;\n\npublic class ValveTest\n{\n}\n",
            ),
            cell(
                false,
                "JVM: a single file",
                JAVA,
                "com.cold.ValveTest",
                "closes",
                vec![],
            ),
            jvm(
                false,
                "JVM: one class name in 2 packages",
                "b/ValveTest.java",
                "package com.hot;\n\nclass ValveTest {\n}\n",
            ),
            cell(
                false,
                "JVM: the default package and a named package",
                JAVA_DEFAULT,
                "ValveTest",
                "closes",
                vec![("b/Specs.kt", "package com.hot\n\nclass ValveTest {\n}\n")],
            ),
            cell(
                false,
                "JVM: 2 outer classes with one name of a nested class",
                JAVA_NESTED,
                "com.cold.Outer$Inner",
                "closes",
                vec![(
                    "b/Specs.kt",
                    "package com.cold\n\nclass Other {\n    inner class Inner\n}\n",
                )],
            ),
            jvm(
                false,
                "JVM: uses of the class in a second file",
                "b/Uses.kt",
                "package com.cold\n\nimport com.cold.ValveTest\n\nval a = ValveTest()\nval k = ValveTest::class\nval n = k.simpleName\n",
            ),
            jvm(
                false,
                "JVM: the class name in line comments",
                "b/Notes.java",
                "package com.cold;\n\n// class ValveTest is in module a\nclass Notes {} // class ValveTest\n",
            ),
            jvm(
                false,
                "JVM: the class name in a block comment with stars",
                "b/Notes.java",
                "package com.cold;\n\n/**\n * class ValveTest is in module a\n */\nclass Notes { /* class ValveTest */ }\n",
            ),
            jvm(
                false,
                "JVM: the class name in a string",
                "b/Notes.java",
                "package com.cold;\n\nclass Notes {\n    String a = \"class ValveTest {\";\n    String b = \"\\\" class ValveTest\";\n    char c = '\"';\n    Class<?> d = ValveTest.class;\n}\n",
            ),
            net(
                false,
                ".NET: the class name in comments and strings",
                "other/Notes.cs",
                "namespace Plant.Cold;\n\n// class ValveTest\n/// <summary>class ValveTest</summary>\npublic class Notes\n{\n    string a = \"class ValveTest\";\n    string b = @\"C:\\\" + \"class ValveTest\";\n    string c = $@\"say \"\"class ValveTest\"\"\";\n}\n",
            ),
            // `record` as an identifier declares nothing: in the tag file and in
            // a second file of its namespace.
            cell(
                false,
                "JVM: Java uses `record` as an identifier",
                (
                    "a/ValveTest.java",
                    "package com.cold;\n\nclass ValveTest {\n    Record record;\n\n    void record(Record record) {\n        record = record.next();\n        record.close();\n    }\n\n    // covers: a#b\n    @Test\n    void closes() {\n        var record = new ValveTest();\n        record(record);\n    }\n}\n",
                ),
                "com.cold.ValveTest",
                "closes",
                vec![(
                    "b/Uses.java",
                    "package com.cold;\n\nclass Uses {\n    private ValveTest record;\n\n    ValveTest record() {\n        return record;\n    }\n\n    void record (ValveTest record, Record other) {\n        record = new ValveTest();\n        record.closes();\n        record(record, ValveTest.class);\n        if (record instanceof ValveTest) {\n            other = (Record) record;\n        }\n        for (ValveTest record : all) {\n        }\n    }\n}\n",
                )],
            ),
            cell(
                false,
                "JVM: Kotlin uses `record` as an identifier",
                (
                    "a/ValveTest.kt",
                    "package com.cold\n\nclass ValveTest {\n    var record = Record()\n\n    fun record(record: Record) {\n        record.close()\n    }\n\n    // covers: a#b\n    @Test\n    fun closes() {\n        val record = ValveTest()\n        record(record)\n    }\n}\n",
                ),
                "com.cold.ValveTest",
                "closes",
                vec![(
                    "b/Uses.kt",
                    "package com.cold\n\nfun record(record: ValveTest): ValveTest {\n    record.x = 1\n    record = ValveTest()\n    record ValveTest()\n    val k = record\n    return record\n}\n",
                )],
            ),
            cell(
                false,
                ".NET: C# uses `record` as an identifier",
                (
                    "unit/ValveTest.cs",
                    "namespace Plant.Cold;\n\npublic class ValveTest\n{\n    Record record;\n\n    void record(Record record)\n    {\n        record.Close();\n    }\n\n    // covers: a#b\n    [Fact]\n    public void Closes()\n    {\n        var record = new ValveTest();\n        record(record);\n    }\n}\n",
                ),
                "Plant.Cold.ValveTest",
                "Closes",
                vec![(
                    "other/Uses.cs",
                    "namespace Plant.Cold;\n\npublic class Uses\n{\n    private ValveTest record;\n\n    public ValveTest record() => record;\n\n    void Use(Record record, ValveTest[] items)\n    {\n        var record = new ValveTest();\n        record = new ValveTest();\n        record.Close();\n        record?.Close();\n        record (record, typeof(ValveTest));\n        if (record is ValveTest) { }\n        var a = record as ValveTest;\n        var b = record switch { _ => 1 };\n        var c = record with { };\n        foreach (var record in items) { }\n        return record;\n    }\n}\n",
                )],
            ),
            // What the line reader counts although it is no declaration: each of
            // these gives a weak bind, never a silent one.
            jvm(
                true,
                "OVER JVM: a block comment line with no star",
                "b/Notes.java",
                "package com.cold;\n\n/*\nclass ValveTest\n*/\nclass Notes {}\n",
            ),
            jvm(
                true,
                "OVER JVM: a line of a text block",
                "b/Notes.java",
                "package com.cold;\n\nclass Notes {\n    String a = \"\"\"\n        class ValveTest {}\n        \"\"\";\n}\n",
            ),
            cell(
                true,
                "OVER JVM: a nested class with the name of a top class",
                JAVA_INNER,
                "com.cold.Inner",
                "closes",
                vec![(
                    "b/Specs.kt",
                    "package com.cold\n\nclass Outer {\n    class Inner\n}\n",
                )],
            ),
        ]
    }

    /// The class index of step 5. For each cell: the tagged test is skipped and
    /// a case passed in another report; the report holds only the passed case;
    /// and `case:` names that case.
    #[test]
    fn the_class_index_finds_each_other_file_that_declares_the_class() {
        use Outcome::{Pass, Skip};
        let mut red = Vec::new();
        for n in indexed_cells() {
            let mut sources = vec![n.tag];
            sources.extend(n.others);
            let files: Vec<&str> = sources.iter().map(|s| s.0).collect();
            let skip = c(n.name, Some(n.classname), None, Skip);
            let pass = c(n.name, Some(n.classname), None, Pass);
            let two = [skip, second(pass.clone())];
            let one = [pass];
            let want = if n.weak {
                [
                    "skipped+not-unique",
                    "passed+not-unique",
                    "passed+not-unique",
                ]
            } else {
                ["passed"; 3]
            };
            let forms = [
                ("skip and pass", &two[..], None),
                ("one case", &one[..], None),
                ("case:", &one[..], Some(n.name)),
            ];
            for ((form, cases, case), want) in forms.into_iter().zip(want) {
                let (proof, bind) = run(n.tag.0, n.tag.1, case, cases, &files, &sources);
                let got = word(&proof, &bind);
                if got != want {
                    red.push(format!("{} [{form}]: want {want}, got {got}", n.id));
                }
            }
        }
        assert!(red.is_empty(), "{} red\n{}", red.len(), red.join("\n"));
    }

    /// The same identity 2 times: in one report only the projects of
    /// Playwright are runs. In 2 reports, a unique identity ran again.
    #[test]
    fn the_same_identity_two_times_is_a_run_only_where_the_runner_repeats_a_test() {
        use Outcome::{Pass, Skip};
        let mut red = Vec::new();
        for r in runners() {
            let skip = case_of(r.own, r.own.0, Skip);
            let pass = case_of(r.own, r.own.0, Pass);
            let (proof, bind) = run(
                r.path,
                r.text,
                None,
                &[pass.clone(), skip.clone()],
                &[r.path],
                r.manifests,
            );
            if matches!(proof, Proof::Passed(..)) != (r.label == "playwright") {
                red.push(format!(
                    "one report: {} -> {}",
                    r.label,
                    word(&proof, &bind)
                ));
            }
            let (proof, bind) = run(
                r.path,
                r.text,
                None,
                &[skip, second(pass)],
                &[r.path],
                r.manifests,
            );
            if r.silent && !(matches!(proof, Proof::Passed(..)) && !bind.by_name) {
                red.push(format!("2 reports: {} -> {}", r.label, word(&proof, &bind)));
            }
        }
        assert!(red.is_empty(), "{} red\n{}", red.len(), red.join("\n"));
    }

    #[test]
    fn each_named_cell_of_the_rule_has_its_result() {
        red_cells(named_cells(), "");
    }

    /// The rule of section 8.11 reads a failed case of the name beside a weak
    /// pass, also one that left the set. So it hides a case that wrongly leaves
    /// such a set. Each cell that is older than that rule thus has its result
    /// from the set alone too.
    #[test]
    fn the_set_alone_gives_the_result_of_each_cell_older_than_8_11() {
        let later: HashSet<&str> = no_passed_own_cells()
            .iter()
            .chain(&second_name_cells())
            .chain(&second_name_form_cells())
            .chain(&second_check_cells())
            .map(|n| n.id)
            .collect();
        let older: Vec<Named> = named_cells()
            .into_iter()
            .filter(|n| !later.contains(n.id))
            .collect();
        calls::set_alone(true);
        red_cells(older, "the set alone: ");
        calls::set_alone(false);
    }

    fn red_cells(cells: Vec<Named>, at: &str) {
        let mut red = Vec::new();
        for n in cells {
            let only = [n.path];
            let files = if n.files.is_empty() {
                &only[..]
            } else {
                n.files
            };
            let (proof, bind) = run(n.path, n.text, n.case, &n.cases, files, n.manifests);
            let got = word(&proof, &bind);
            if got != n.want {
                red.push(format!("{at}{}: want {}, got {got}", n.id, n.want));
            }
        }
        assert!(red.is_empty(), "{} red\n{}", red.len(), red.join("\n"));
    }
}

/// The deterministic guard of the cost of the index (docs/test-report.md).
#[cfg(test)]
mod index_cost {
    use super::*;

    #[test]
    fn a_name_has_at_most_67_keys() {
        // 256 bytes and 32 separators in each shape, with many spaces.
        for sep in [" > ", "::", "/", ".", "#", "(", "[", " \u{203a} "] {
            for word in ["a ", "ab c d ", "a"] {
                let mut name = String::new();
                for i in 0..32 {
                    name.push_str(&format!("{i}{word}x{sep}"));
                }
                while name.len() < 256 {
                    name.push_str(" y");
                }
                let mut end = 256;
                while !name.is_char_boundary(end) {
                    end -= 1;
                }
                name.truncate(end);
                let keys = case_keys(&name).len();
                assert!(keys <= 67, "{keys} keys: {name:?}");
            }
        }
        // Many spaces: no end after a space is a key, only the last word.
        let words: String = (0..120).map(|i| format!("w{i} ")).collect();
        let keys = case_keys(words.trim_end());
        assert!(keys.len() <= 3, "{} keys", keys.len());
    }

    /// The guard of the work of a bind (the load L1, scaled): the file is read
    /// once for all tags, only the definitions with the name of the test get a
    /// chain, and each case of the union is classified once.
    #[test]
    fn the_work_of_a_tag_does_not_grow_with_the_rows_times_the_definitions() {
        let mut text = String::from("# covers: a#b\n");
        for i in 0..100 {
            text.push_str(&format!("def test_closes_{i}():\n    pass\n\n"));
        }
        let lines: Vec<&str> = text.lines().collect();
        let cases: Vec<Case> = (0..10_000)
            .map(|i| Case {
                name: format!("test_closes_0[{i}]"),
                classname: Some("tests.test_a".to_string()),
                file: None,
                outcome: Outcome::Pass,
                report: "r.xml".to_string(),
            })
            .collect();
        let files = ["tests/test_a.py".to_string()];
        let binder = Binder::new(&cases, &files);
        calls::reset();
        for _ in 0..2 {
            let (proof, bind) = binder.bind(&files[0], &lines, 0, None);
            assert!(matches!(proof, Proof::Passed(..)) && !bind.by_name);
            assert_eq!(bind.cases, 10_000);
        }
        let [tests_of, ancestors, judged, ..] = calls::get();
        assert_eq!(tests_of, 1, "tests_of for one file and 2 tags");
        assert!(ancestors <= 1, "ancestors ran {ancestors} times");
        assert!(judged <= 20_000, "judged {judged}");
    }

    /// The passed cases of a summary are one list for all the tags (SD944): the
    /// state of a tag must not grow with the cases, or the cost of the bind
    /// grows with the tags times the cases (the load L10 of `bench/tool/bind.py`).
    #[test]
    fn the_passed_cases_of_a_summary_are_one_list_for_all_the_tags() {
        let tags = 40;
        let pass = |name: String| Case {
            name,
            classname: None,
            file: None,
            outcome: Outcome::Pass,
            report: "r.txt".to_string(),
        };
        let mut cases: Vec<Case> = (0..3_000).map(|i| pass(format!("W{i} renders"))).collect();
        cases.extend((0..tags).map(|j| pass(format!("T{j} renders"))));
        let files: Vec<String> = (0..tags).map(|j| format!("tests/t{j}.test.ts")).collect();
        let binder = Binder::new(&cases, &files);
        let (mut at, mut seen, mut own) = (Vec::new(), HashSet::new(), 0);
        for (j, file) in files.iter().enumerate() {
            let text = format!(
                "describe('T{j}', () => {{\n  // covers: a#b\n  it('renders', () => {{\n  }});\n}});\n"
            );
            let lines: Vec<&str> = text.lines().collect();
            let (proof, bind) = binder.bind(file, &lines, 1, None);
            assert!(matches!(proof, Proof::Passed(..)), "{proof:?}");
            own += bind.places.passed.own.len();
            bind.places.passed.add_to(&mut at, &mut seen);
        }
        assert!(own <= 2 * tags, "the tags keep {own} cases of their own");
        assert!(at.len() <= 3_000 + 2 * tags, "{} indices", at.len());
        let names = names_at(&cases, at);
        assert_eq!(names.len(), 3_000 + tags);
    }

    #[test]
    fn the_index_of_10000_typical_names_has_at_most_6_keys_for_each_case() {
        let names: Vec<Case> = (0..10_000)
            .map(|i| {
                let name = match i % 6 {
                    0 => format!("test_closes_{i}[1-2]"),
                    1 => format!("valves::tests::closes_{i}"),
                    2 => format!("TestClose{i}/no_reply"),
                    3 => format!("Valves closes on timeout {i}"),
                    4 => format!("Valves > closes on timeout {i}"),
                    _ => format!("closes{i}(int)[1]"),
                };
                Case {
                    name,
                    classname: Some("tests.test_valves".to_string()),
                    file: None,
                    outcome: Outcome::Pass,
                    report: "r.xml".to_string(),
                }
            })
            .collect();
        let binder = Binder::new(&names, &[]);
        let entries = binder.entries();
        assert!(entries <= 6 * names.len(), "{entries}");
    }

    /// The bucket of a last word is no part of the union: only a case that ends
    /// with the title is.
    #[test]
    fn a_case_that_shares_only_the_last_word_is_not_classified() {
        let text = "// covers: a#b\nit('valve closes', () => {\n});\n";
        let lines: Vec<&str> = text.lines().collect();
        let cases: Vec<Case> = (0..100)
            .map(|i| Case {
                name: format!("Suite {i} pump closes"),
                classname: None,
                file: None,
                outcome: Outcome::Pass,
                report: "r.xml".to_string(),
            })
            .collect();
        let binder = Binder::new(&cases, &[]);
        calls::reset();
        let (proof, _) = binder.bind("t/v.test.js", &lines, 0, None);
        assert_eq!(proof, Proof::Unbound);
        assert_eq!(calls::get()[calls::JUDGE], 0);
    }

    /// The binds of each tag of a load, checked against the reference binder.
    fn same_on(binder: &Binder, tags: &[(String, String)], read: &dyn Fn(&str) -> Option<String>) {
        let reference = super::reference::Reference::new(binder);
        for (path, text) in tags {
            let lines: Vec<&str> = text.lines().collect();
            for (tag, line) in lines.iter().enumerate() {
                for covers in tags_with_case(line) {
                    let case = covers.case.as_deref();
                    let got = binder.bind_with(path, &lines, tag, case, read);
                    let want = reference.bind_with(path, &lines, tag, case, read);
                    assert_eq!(got, want, "{path}:{}", tag + 1);
                }
            }
        }
    }

    #[test]
    fn the_binder_gives_the_result_of_the_reference_on_each_real_report() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/runners");
        fn walk(at: &std::path::Path, rel: &str, out: &mut Vec<(String, String)>) {
            for entry in std::fs::read_dir(at).unwrap() {
                let entry = entry.unwrap();
                let name = entry.file_name().into_string().unwrap();
                if entry.file_type().unwrap().is_dir() {
                    walk(&entry.path(), &format!("{rel}{name}/"), out);
                } else {
                    let real = name.strip_suffix(".fixture").unwrap_or(&name);
                    let text = std::fs::read_to_string(entry.path()).unwrap();
                    out.push((format!("{rel}{real}"), text));
                }
            }
        }
        let mut reports = 0;
        for folder in ["go", "jest", "namesake", "nextest", "pytest", "vitest"] {
            let mut sources = Vec::new();
            walk(&root.join(folder).join("project"), "", &mut sources);
            sources.sort();
            let paths: Vec<String> = sources.iter().map(|s| s.0.clone()).collect();
            let read = |p: &str| sources.iter().find(|s| s.0 == p).map(|s| s.1.clone());
            let tags: Vec<(String, String)> = sources
                .iter()
                .filter(|s| s.1.contains("covers:"))
                .cloned()
                .collect();
            let mut all = Vec::new();
            for entry in std::fs::read_dir(root.join(folder).join("reports")).unwrap() {
                let file = entry.unwrap().path();
                let (_, mut cases) = crate::report::parse(&std::fs::read(&file).unwrap()).unwrap();
                for c in &mut cases {
                    c.report = file.display().to_string();
                }
                reports += 1;
                same_on(&Binder::new(&cases, &paths), &tags, &read);
                all.extend(cases);
            }
            // The reports of a folder together: more cases, and more reports.
            same_on(&Binder::new(&all, &paths), &tags, &read);
        }
        assert_eq!(reports, 24);
    }

    #[test]
    fn the_binder_gives_the_result_of_the_reference_on_the_loads() {
        use super::loads;
        let own = [
            Some(Outcome::Pass),
            Some(Outcome::Fail),
            Some(Outcome::Skip),
            None,
        ];
        for load in loads::ALL {
            for mixed in [false, true] {
                let built = loads::build(load, 60_000, &own, mixed);
                same_on(
                    &Binder::new(&built.cases, &built.paths),
                    &built.tags,
                    &|p| built.read(p),
                );
            }
        }
    }

    /// A small generator of numbers, the same on each run.
    struct Dice(u64);

    impl Dice {
        fn below(&mut self, n: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (self.0 >> 33) as usize % n
        }

        fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str {
            of[self.below(of.len())]
        }
    }

    /// Reports of odd names and of each shape of a `classname`, against tags of
    /// 6 forms: the same result as the reference. It reaches what the loads do
    /// not: a project prefix, a name that only a full title names, 2 cases of
    /// one identity on both sides of a summary, and each locator.
    #[test]
    fn the_binder_gives_the_result_of_the_reference_on_odd_reports() {
        let tags: Vec<(String, String)> = [
            ("t/a.test.js", "// covers: a#b\ntest('renders', () => {\n});\n"),
            ("t/b.test.js", "describe('Tab', () => {\n  // covers: a#b\n  it('renders', () => {\n  });\n});\n"),
            ("t/c.test.js", "describe('a > b', () => {\n  // covers: a#b\n  it('renders', () => {\n  });\n});\n"),
            ("t/d.test.js", "describe('Tab', () => {\n// covers: a#b\nit('renders', () => {\n});\n});\n"),
            ("t/e.test.js", "// covers: a#b\ntest('[smoke] renders', () => {\n});\n"),
            ("t/f.test.ts", "describe('format.js', () => {\n  // covers: a#b\n  it('renders', () => {\n  });\n});\n"),
            ("t/test_g.py", "# covers: a#b\ndef renders():\n    pass\n"),
            ("src/test/java/T.java", "class T {\n    // covers: a#b\n    @Test\n    void renders() {\n    }\n}\n"),
            ("tests/h.rs", "// covers: a#b\n#[test]\nfn renders() {\n}\n"),
            ("t/i_test.go", "// covers: a#b\nfunc TestTab(t *testing.T) {\n}\n"),
            ("t/j.test.js", "// covers: a#b case:renders\n"),
            // The wildcard of `case:`.
            ("t/k.test.js", "// covers: a#b case:renders*\n"),
            ("t/l.test.js", "// covers: a#b case:\"Tab*\"\n"),
            ("t/m.test.js", "// covers: a#b case:\"T.*\"\n"),
            ("t/n.test.js", "// covers: a#b case:\"[smoke]*\"\n"),
            ("t/o.test.js", "// covers: a#b case:*\n"),
            // A wildcard above a template, with another test of the file below.
            (
                "t/q.test.js",
                "describe('Tab', () => {\n  // covers: a#b case:\"Tab renders*\"\n  it.each([1])('renders %s', () => {\n  });\n\n  it('renders slowly', () => {\n  });\n});\n",
            ),
            // A call head over 2 lines.
            (
                "t/p.test.js",
                "describe('Tab', () => {\n  // covers: a#b\n  it(\n    'renders',\n    () => {\n    },\n  );\n});\n",
            ),
            (
                "pumps/z_test.go",
                "func helper() {\n\t// covers: a#b\n\tfunc TestTab(t *testing.T) {\n\t}\n}\n",
            ),
            // Only a name to look up finds the case of a display name.
            ("tests/K.cs", "class T {\n    // covers: a#b\n    [Fact(DisplayName = \"tab shows\")]\n    public void renders()\n    {\n    }\n}\n"),
        ]
        .iter()
        .map(|(p, t)| (p.to_string(), t.to_string()))
        .collect();
        // Other files that define tests of these names. The tag `t/d.test.js`
        // has an unreadable chain, and `t/w/a.test.js` defines its title.
        let others = [
            (
                "t/w/a.test.js",
                "describe('Tab', () => {\n  it('renders', () => {\n  });\n});\ntest('renders', () => {\n});\n",
            ),
            (
                "src/format.js",
                "describe('format.js', () => {\n  it('renders', () => {\n  });\n});\n",
            ),
            ("t/test_w.py", "def renders():\n    pass\n"),
            ("other/w.rs", "x\n"),
            ("tests/w.rs", "#[test]\nfn renders() {\n}\n"),
            ("pumps/x_test.go", "func TestTab(t *testing.T) {\n}\n"),
            ("pumps/y_test.go", "package pumps\n"),
            ("go.mod", "module example.org/t\n"),
            (
                "w/src/test/java/p/W.java",
                "package p;\n\nclass W {\n    @Test\n    void renders() {\n    }\n}\n",
            ),
        ];
        let paths: Vec<String> = tags
            .iter()
            .map(|t| t.0.clone())
            .chain(others.iter().map(|o| o.0.to_string()))
            .collect();
        let read = |p: &str| {
            let tag = tags.iter().find(|t| t.0 == p).map(|t| t.1.clone());
            tag.or_else(|| others.iter().find(|o| o.0 == p).map(|o| o.1.to_string()))
        };
        let names = [
            "renders",
            " renders",
            "Tab renders",
            "Tab renders slowly",
            "Tab > renders",
            "a > b renders",
            "a > b > renders",
            "x > renders",
            "x renders",
            "[smoke] renders",
            "[web] Tab renders",
            "x[1] > renders",
            "renders(web)",
            "T.renders [1]",
            "T.renders",
            "renders[1]",
            "t::renders",
            "TestTab",
            "TestTab/renders",
            "format.js > renders",
            "format.js renders",
            "x \u{203a} renders",
            "tab shows",
        ];
        let classnames = [
            "",
            "=",
            "Tab",
            "t.test_g",
            "x y",
            "t/w/a.test.js",
            "t/f.test.ts",
            "format.js",
            "app::h",
            "app",
            "example.org/t",
            "example.org/t/pumps",
            "t.test_w",
            "app::w",
            "p.W",
            "t/w/a",
            "t/test_w.py",
            "a > b",
            "T",
            "[smoke] renders",
        ];
        let files = ["", "", "", "t/a.test.js", "t/w/a.test.js"];
        let mut dice = Dice(1);
        for round in 0..600 {
            let mut few: Vec<String> = (0..3).map(|_| dice.pick(&names).to_string()).collect();
            // A name with a project prefix can have the identity of the name
            // without it: a case of a summary and a judged case of one identity.
            let bare = dice.below(2) == 0;
            if bare {
                few[1] = format!("[smoke] {}", few[0]);
                few[2] = few[0].clone();
            }
            let cases: Vec<Case> = (0..1 + dice.below(9))
                .map(|_| {
                    let name = few[dice.below(3)].as_str();
                    let picked = dice.pick(&classnames);
                    // Half of these rounds have no `classname`.
                    let picked = if bare && round % 4 < 2 { "" } else { picked };
                    let classname = match picked {
                        "" => None,
                        "=" => Some(name.to_string()),
                        cn => Some(cn.to_string()),
                    };
                    let file = Some(dice.pick(&files))
                        .filter(|f| !f.is_empty() && !(bare && round % 4 < 2));
                    Case {
                        name: name.to_string(),
                        classname,
                        file: file.map(str::to_string),
                        outcome: match dice.below(4) {
                            0 => Outcome::Fail,
                            1 => Outcome::Skip,
                            _ => Outcome::Pass,
                        },
                        report: format!("r{}.xml", dice.below(3)),
                    }
                })
                .collect();
            let binder = Binder::new(&cases, &paths);
            let reference = super::reference::Reference::new(&binder);
            // Each tag 2 times, so that the second bind reads the summaries.
            for (path, text) in tags.iter().chain(&tags) {
                let lines: Vec<&str> = text.lines().collect();
                let tag = lines.iter().position(|l| l.contains("covers:")).unwrap();
                let case = tags_with_case(lines[tag])[0].case.clone();
                let got = binder.bind_with(path, &lines, tag, case.as_deref(), &read);
                let want = reference.bind_with(path, &lines, tag, case.as_deref(), &read);
                assert_eq!(got, want, "round {round} {path}: {cases:#?}");
            }
        }
    }

    #[test]
    fn the_binder_gives_the_result_of_the_reference_on_the_loads_of_one_name() {
        use super::loads;
        let own = [
            Some(Outcome::Pass),
            Some(Outcome::Fail),
            Some(Outcome::Skip),
            None,
        ];
        for kind in loads::NAMESAKES {
            for mixed in [false, true] {
                let built = loads::namesakes(kind, 2_000, &own, mixed);
                let binder = Binder::new(&built.cases, &built.paths);
                same_on(&binder, &built.tags, &|p| built.read(p));
            }
        }
    }

    /// The judgments and the finds of the binds of 200 tags of one name, with
    /// 60,000 cases of that name in 1,000 other files.
    fn judged_and_found(kind: super::loads::Namesake) -> (usize, usize) {
        let own = [Some(Outcome::Pass); 200];
        let built = super::loads::namesakes(kind, 60_000, &own, true);
        let binder = Binder::new(&built.cases, &built.paths);
        calls::reset();
        for (path, text) in &built.tags {
            let lines: Vec<&str> = text.lines().collect();
            let tag = lines.iter().position(|l| l.contains("covers:")).unwrap();
            let (proof, bind) = binder.bind_with(path, &lines, tag, None, &|p| built.read(p));
            assert!(
                matches!(proof, Proof::Passed(..)) && !bind.by_name,
                "{kind:?} {path}: {proof:?} {bind:?}"
            );
        }
        let counts = calls::get();
        (counts[calls::JUDGE], counts[calls::FIND])
    }

    fn at_most_2_judgments_for_each_tag(kind: super::loads::Namesake) {
        let (judged, found) = judged_and_found(kind);
        assert!(
            judged <= 2 * 200 && found <= 60_000 + 200,
            "judged {judged}, found {found}"
        );
    }

    #[test]
    fn the_work_of_pytest_namesakes_does_not_grow_with_other_files() {
        at_most_2_judgments_for_each_tag(super::loads::Namesake::Pytest);
    }

    #[test]
    fn the_work_of_go_namesakes_does_not_grow_with_other_files() {
        at_most_2_judgments_for_each_tag(super::loads::Namesake::Go);
    }

    #[test]
    fn the_work_of_nextest_namesakes_does_not_grow_with_other_files() {
        at_most_2_judgments_for_each_tag(super::loads::Namesake::Nextest);
    }

    #[test]
    fn the_work_of_junit_namesakes_does_not_grow_with_other_files() {
        at_most_2_judgments_for_each_tag(super::loads::Namesake::Junit);
    }

    #[test]
    fn the_work_of_one_full_title_in_many_files_does_not_grow_with_them() {
        at_most_2_judgments_for_each_tag(super::loads::Namesake::Vitest);
    }

    /// gotestsum `short` writes 1 word as the `classname`.
    #[test]
    fn the_work_of_go_words_does_not_grow_with_the_other_folders() {
        at_most_2_judgments_for_each_tag(super::loads::Namesake::GoWord);
    }

    /// pytest with a rootdir below writes the module as 1 word.
    #[test]
    fn the_work_of_pytest_words_does_not_grow_with_the_other_modules() {
        at_most_2_judgments_for_each_tag(super::loads::Namesake::PytestWord);
    }

    /// A read of the class lines and the import lines (section 8.13) reads
    /// each test file once in a run, and adds no judgment.
    fn judged_and_read_once(kind: super::loads::Namesake) {
        let (judged, found) = judged_and_found(kind);
        let read = calls::get()[calls::HEADER_FILES];
        assert!(
            judged <= 2 * 200 && found <= 60_000 + 200 && read == 1_200,
            "judged {judged}, found {found}, read {read} files"
        );
    }

    #[test]
    fn the_read_of_second_names_of_pytest_functions_reads_each_file_once() {
        judged_and_read_once(super::loads::Namesake::Pytest);
    }

    #[test]
    fn the_read_of_second_names_of_pytest_classes_reads_each_file_once() {
        judged_and_read_once(super::loads::Namesake::PytestClass);
    }

    /// A hostile test file must not make the read of the class lines slow or
    /// make it panic, and a cycle of base classes ends. The read parses each
    /// header and import in a bounded count of lines and bytes.
    #[test]
    fn hostile_class_lines_are_read_with_bounded_work_and_cycles_end() {
        let long = format!("class A({}", "Bäse, ".repeat(300_000));
        let mut many = String::new();
        for i in 1..20_000 {
            many.push_str(&format!("class C{i}(C{}):\n    pass\n", i - 1));
        }
        many.push_str("class C0(C19999):\n    pass\nclass Self_(Self_):\n    pass\n");
        let mut deep = String::new();
        for i in 0..2_000 {
            deep.push_str(&format!("{}class D{i}(D{i}, C0):\n", " ".repeat(i)));
        }
        let open = "class E(\n".repeat(20_000);
        let import = format!(
            "from tests.test_valves import (\n{}",
            "    é,\n".repeat(100_000)
        );
        let tag = "class C0:\n    # covers: a#b\n    def test_closes(self):\n        pass\n";
        let files = [
            ("tests/test_valves.py", tag.to_string()),
            ("tests/long.py", long),
            ("tests/many.py", many),
            ("tests/deep.py", deep),
            ("tests/open.py", open),
            ("tests/import.py", import),
        ];
        let total: usize = files.iter().map(|f| f.1.len()).sum();
        let paths: Vec<String> = files.iter().map(|f| f.0.to_string()).collect();
        let case = |classname: &str, outcome| Case {
            name: "test_closes".to_string(),
            classname: Some(classname.to_string()),
            file: None,
            outcome,
            report: "r.xml".to_string(),
        };
        let cases = [
            case("tests.test_valves.C0", Outcome::Pass),
            case("tests.many.C19999", Outcome::Fail),
        ];
        let read = |p: &str| {
            let found = files.iter().find(|f| f.0 == p);
            found.map(|f| f.1.clone())
        };
        let binder = Binder::new(&cases, &paths);
        calls::reset();
        let lines: Vec<&str> = tag.lines().collect();
        let (proof, _) = binder.bind_with("tests/test_valves.py", &lines, 1, None, &read);
        assert_eq!(proof, Proof::Failed("test_closes".to_string()));
        let parsed = calls::get()[calls::HEADER_BYTES];
        assert!(
            parsed > 0 && parsed <= 25 * total,
            "parsed {parsed} bytes of {total}"
        );
    }

    /// Finding 4 of section 8.14: with no subclass anywhere, the lookup of the
    /// second names reads no case, also where 20,000 failed cases have the name.
    #[test]
    fn a_tag_with_no_second_name_reads_no_case_of_its_name() {
        use super::loads;
        let own = [Some(Outcome::Pass); 200];
        let mut built = loads::namesakes(loads::Namesake::PytestClass, 20_000, &own, false);
        for case in built.cases.iter_mut().take(20_000) {
            case.outcome = Outcome::Fail;
        }
        let binder = Binder::new(&built.cases, &built.paths);
        calls::reset();
        for (path, text) in &built.tags {
            let lines: Vec<&str> = text.lines().collect();
            let tag = lines.iter().position(|l| l.contains("covers:")).unwrap();
            let (proof, _) = binder.bind_with(path, &lines, tag, None, &|p| built.read(p));
            assert!(matches!(proof, Proof::Passed(..)), "{path}: {proof:?}");
        }
        let read = calls::get()[calls::SECOND_CASES];
        assert_eq!(read, 0, "cases read for second names");
    }

    /// The tag of a pytest function, with 1 failed case, bound against these
    /// test files.
    fn bound_with(files: &[(String, String)]) -> Proof {
        let tag = "# covers: a#b\ndef test_closes():\n    pass\n";
        let mut paths = vec!["tests/test_valves.py".to_string()];
        paths.extend(files.iter().map(|f| f.0.clone()));
        let case = |classname: &str, outcome| Case {
            name: "test_closes".to_string(),
            classname: Some(classname.to_string()),
            file: None,
            outcome,
            report: "r.xml".to_string(),
        };
        let cases = [
            case("tests.test_valves", Outcome::Pass),
            case("tests.test_far", Outcome::Fail),
        ];
        let read = |p: &str| {
            if p == "tests/test_valves.py" {
                return Some(tag.to_string());
            }
            files.iter().find(|f| f.0 == p).map(|f| f.1.clone())
        };
        let binder = Binder::new(&cases, &paths);
        calls::reset();
        let lines: Vec<&str> = tag.lines().collect();
        binder
            .bind_with("tests/test_valves.py", &lines, 0, None, &read)
            .0
    }

    /// Finding 5: an import with no end is no import, so the table keeps none
    /// of its names, and the read scans each byte a bounded count of times.
    #[test]
    fn an_import_with_no_end_keeps_no_name() {
        let mut names = "from tests.test_valves import (\n".to_string();
        for i in 0..100_000 {
            names.push_str(&format!("    name_{i},\n"));
        }
        let opens = "from tests.test_valves import (\n".repeat(65_000);
        let total = names.len() + opens.len();
        bound_with(&[
            ("tests/names.py".to_string(), names),
            ("tests/opens.py".to_string(), opens),
        ]);
        let counts = calls::get();
        assert_eq!(counts[calls::IMPORTS_KEPT], 0, "imports and names kept");
        assert!(
            counts[calls::SCANNED] <= 4 * total,
            "scanned {} bytes of {total}",
            counts[calls::SCANNED]
        );
    }

    /// Findings 7 and R6.2: the table keeps each text once, also from 5,000
    /// files of 400 lines.
    #[test]
    fn the_table_keeps_each_text_once() {
        let mut body = "from tests.base import TestBase\n".to_string();
        for k in 0..100 {
            body.push_str(&format!(
                "class TestSub{k}(TestBase):\n    def test_a(self):\n        pass\n\n"
            ));
        }
        let files: Vec<(String, String)> = (0..5_000)
            .map(|i| (format!("tests/test_f{i}.py"), body.clone()))
            .collect();
        bound_with(&files);
        let texts = calls::get()[calls::TEXTS];
        assert!((100..=120).contains(&texts), "texts kept: {texts}");
    }

    /// A word that 2 folders share names no one folder, so each tag of the name
    /// reads its cases.
    #[test]
    fn a_word_of_2_folders_stays_in_the_read_of_each_tag() {
        use super::loads;
        let own = [Some(Outcome::Pass); 20];
        let mut built = loads::namesakes(loads::Namesake::GoWord, 0, &own, false);
        for folder in ["a/shared", "b/shared"] {
            let path = format!("{folder}/v_test.go");
            built.paths.push(path.clone());
            built.texts.insert(
                path,
                "package v\n\nfunc TestRenders(t *testing.T) {\n}\n".to_string(),
            );
        }
        for _ in 0..100 {
            built.cases.push(Case {
                name: "TestRenders".to_string(),
                classname: Some("shared".to_string()),
                file: None,
                outcome: Outcome::Pass,
                report: "r.xml".to_string(),
            });
        }
        let binder = Binder::new(&built.cases, &built.paths);
        calls::reset();
        for (path, text) in &built.tags {
            let lines: Vec<&str> = text.lines().collect();
            let tag = lines.iter().position(|l| l.contains("covers:")).unwrap();
            binder.bind_with(path, &lines, tag, None, &|p| built.read(p));
        }
        let judged = calls::get()[calls::JUDGE];
        assert!(judged >= 20 * 100, "judged {judged}");
    }

    /// A weak tag reads the failed and skipped cases that can count beside its
    /// pass (section 8.11), not each one that shares a word of its name. The
    /// load is L9 with mixed results: 200 tags of the defaults of jest-junit,
    /// each with a passed case of its own, and about 1,300 other cases of the
    /// last word `renders` that failed or were skipped.
    #[test]
    fn the_work_beside_a_weak_pass_does_not_grow_with_the_cases_of_other_names() {
        use super::loads;
        let own = [Some(Outcome::Pass); 200];
        let built = loads::build(loads::Load::Jest, 60_000, &own, true);
        let binder = Binder::new(&built.cases, &built.paths);
        calls::reset();
        for (path, text) in &built.tags {
            let lines: Vec<&str> = text.lines().collect();
            let tag = lines.iter().position(|l| l.contains("covers:")).unwrap();
            let (proof, bind) = binder.bind_with(path, &lines, tag, None, &|p| built.read(p));
            assert!(
                matches!(proof, Proof::Passed(..)) && bind.by_name,
                "{path}: {proof:?} {bind:?}"
            );
        }
        let checked = calls::get()[calls::BESIDE];
        assert!(checked <= 2 * 200, "checked {checked}");
    }

    /// The list of another separator (section 8.13) reads the cases with the
    /// letters and digits of a full title only, not each one that ends with the
    /// last word. The load is L9 with mixed results, in 2 groups.
    #[test]
    fn the_work_beside_a_weak_pass_in_2_groups_does_not_grow_with_other_names() {
        use super::loads;
        let own = [Some(Outcome::Pass); 200];
        let mut built = loads::build(loads::Load::Jest, 60_000, &own, true);
        for case in &mut built.cases {
            case.name = case.name.replace(" renders", " deep renders");
            case.classname = Some(case.name.clone());
        }
        for (j, (_, text)) in built.tags.iter_mut().enumerate() {
            *text = format!(
                "describe('T{j}', () => {{\n  describe('deep', () => {{\n    // covers: a#b\n    it('renders', () => {{\n    }});\n  }});\n}});\n"
            );
        }
        let binder = Binder::new(&built.cases, &built.paths);
        calls::reset();
        for (path, text) in &built.tags {
            let lines: Vec<&str> = text.lines().collect();
            let tag = lines.iter().position(|l| l.contains("covers:")).unwrap();
            let (proof, bind) = binder.bind_with(path, &lines, tag, None, &|p| built.read(p));
            assert!(
                matches!(proof, Proof::Passed(..)) && bind.by_name,
                "{path}: {proof:?} {bind:?}\n{text}"
            );
        }
        let checked = calls::get()[calls::BESIDE];
        assert!(checked <= 2 * 200, "checked {checked}");
    }

    /// The judgments of the binds of 200 tags of a load with 60,000 cases.
    fn judged(load: super::loads::Load) -> usize {
        let own = [Some(Outcome::Pass); 200];
        let built = super::loads::build(load, 60_000, &own, true);
        let binder = Binder::new(&built.cases, &built.paths);
        calls::reset();
        for (path, text) in &built.tags {
            let lines: Vec<&str> = text.lines().collect();
            let (proof, _) = binder.bind(path, &lines, 1, None);
            assert_ne!(proof, Proof::Unbound, "{path}");
        }
        calls::get()[calls::JUDGE]
    }

    #[test]
    fn the_judgments_of_l8_do_not_grow_with_the_cases_of_other_files() {
        let judged = judged(super::loads::Load::Vitest);
        assert!(judged <= 2 * 200, "judged {judged}");
    }

    #[test]
    fn the_judgments_of_l9_do_not_grow_with_the_cases_of_other_names() {
        let judged = judged(super::loads::Load::Jest);
        assert!(judged <= 2 * 200, "judged {judged}");
    }

    #[test]
    fn the_judgments_of_l10_are_one_for_each_case_and_2_for_each_tag() {
        let judged = judged(super::loads::Load::Lines);
        assert!(judged <= 60_000 + 2 * 200, "judged {judged}");
    }

    /// A test name with more words than a case keeps ends of finds its case.
    #[test]
    fn a_test_with_more_than_32_words_still_finds_a_longer_case() {
        let lit = format!("{}closes", "very ".repeat(40));
        let text = format!("// covers: a#b\nit('{lit}', () => {{\n}});\n");
        let lines: Vec<&str> = text.lines().collect();
        let cases = [Case {
            name: format!("Valves {lit}"),
            classname: None,
            file: None,
            outcome: Outcome::Fail,
            report: "r.xml".to_string(),
        }];
        let (proof, _) = Binder::new(&cases, &[]).bind("t/v.test.js", &lines, 0, None);
        assert_eq!(proof, Proof::Failed(cases[0].name.clone()));
    }
}

/// The reference binder of the test of the same result (design 0.8.1, part B,
/// section 2). It is a frozen copy of the read of 475d8a8 with the rule of the
/// identity of a case: it reads each case of the wide union, by an index of its
/// own, and it judges each one with no cache between 2 tags. The binder must give
/// the same `Proof` and `Bind`. The identity of a tag is not a part of the read,
/// so both use one code for it.
#[cfg(test)]
mod reference {
    use super::*;

    pub struct Reference<'r, 'a> {
        binder: &'r Binder<'a>,
        /// A key of a name (`case_keys`), to the cases that have it.
        wide: Index,
    }

    impl<'a> std::ops::Deref for Reference<'_, 'a> {
        type Target = Binder<'a>;

        fn deref(&self) -> &Binder<'a> {
            self.binder
        }
    }

    impl<'r, 'a> Reference<'r, 'a> {
        pub fn new(binder: &'r Binder<'a>) -> Reference<'r, 'a> {
            let mut wide = Index::default();
            for (i, c) in binder.cases.iter().enumerate() {
                for k in case_keys(&c.name) {
                    wide.add(k, i as u32);
                }
            }
            Reference { binder, wide }
        }

        fn lookup(&self, key: &str) -> &[u32] {
            self.wide.get(key)
        }

        /// The second names of sections 8.13 and 8.14, from their text: each
        /// test file is read again for each case, and the closure repeats until
        /// no class changes. Only the parse of a file is shared. It gives true
        /// when the case is a case of a second name of the test of `id`, and
        /// with `full`, also for a full table (R6.3).
        fn second_name(&self, id: &Identity, c: &Case, read: Read, full_counts: bool) -> bool {
            let Some(lang) = lang_of(id.path) else {
                return false;
            };
            let test = id.test.name.as_str();
            let Some(tail) = row_tail(lang, id.path, test, c) else {
                return false;
            };
            let Some(groups) = id.groups() else {
                return false;
            };
            let chain: Vec<String> = groups
                .iter()
                .filter(|t| t.kind == GroupKind::Class)
                .map(|t| t.text.clone())
                .collect();
            if chain.is_empty() && lang != Lang::Python {
                return false;
            }
            // R6.3: the read stops at a bound.
            let bound = table_bound();
            let (mut class_count, mut names_count, mut full) = (0, 0, false);
            let mut files = Vec::new();
            for path in self.paths {
                let of_the_tree = self.tests.is_none_or(|t| t.contains(path));
                if full || lang_of(path) != Some(lang) || !of_the_tree {
                    continue;
                }
                let Some(text) = read(path) else {
                    continue;
                };
                let lines: Vec<&str> = text.lines().collect();
                let mut facts = header_lines(lang, path, &lines);
                let mut kept = 0;
                for class in &facts.classes {
                    if class_count >= bound || names_count + class.defines.len() > bound {
                        full = true;
                        break;
                    }
                    class_count += 1;
                    names_count += class.defines.len();
                    kept += 1;
                }
                facts.classes.truncate(kept);
                let more = facts.imports.len() + facts.bindings.len();
                if full || names_count + more > bound {
                    full = true;
                    facts.imports.clear();
                    facts.bindings.clear();
                } else {
                    names_count += more;
                }
                files.push((path.as_str(), facts));
            }
            let types = id.parameters.as_deref().map(types_of);
            let of_chain = chain.join(".");
            // The classes of the test, with true where only an overload stands.
            let mut set: HashMap<String, bool> = HashMap::new();
            set.extend(chain.last().map(|c| (c.clone(), false)));
            let mut taken: HashMap<(usize, usize), bool> = HashMap::new();
            loop {
                let mut changed = false;
                for (f, (file, facts)) in files.iter().enumerate() {
                    for (k, class) in facts.classes.iter().enumerate() {
                        if *file == id.path && class.chain == chain {
                            continue;
                        }
                        let from_bases = class.bases.iter().filter_map(|b| set.get(b).copied());
                        let each = class.each_base.then_some(false);
                        let Some(inherited) = from_bases.chain(each).reduce(|a, b| a && b) else {
                            continue;
                        };
                        let defined: Vec<&Option<String>> = class
                            .defines
                            .iter()
                            .filter(|(name, _)| name == test)
                            .map(|(_, types)| types)
                            .collect();
                        let overload = if defined.is_empty() {
                            false
                        } else if lang != Lang::Jvm {
                            continue;
                        } else {
                            match &types {
                                Some(tagged)
                                    if defined.iter().any(|t| t.as_ref() == Some(tagged)) =>
                                {
                                    continue;
                                }
                                Some(_) => true,
                                None => false,
                            }
                        };
                        let flag = inherited || overload;
                        let now = taken.get(&(f, k)).map_or(flag, |&before| before && flag);
                        if taken.insert((f, k), now) != Some(now) {
                            changed = true;
                        }
                        if let Some(own) = class.chain.last() {
                            let known = set.get(own).map_or(now, |&before| before && now);
                            if set.insert(own.clone(), known) != Some(known) {
                                changed = true;
                            }
                        }
                    }
                }
                if !changed {
                    break;
                }
            }
            // Each second name: its full name, its file, and the overload flag.
            let mut names: Vec<(String, &str, bool)> = Vec::new();
            for (&(f, k), &flag) in &taken {
                let (file, facts) = &files[f];
                let class = &facts.classes[k];
                let of_class = class.chain.join(".");
                let full = match (lang, &class.package) {
                    (Lang::Python, _) => format!("{}.{of_class}", dotted(file)),
                    (Lang::Jvm, Some(package)) => format!("{package}.{of_class}"),
                    _ => of_class,
                };
                names.push((full, file, flag));
            }
            for (file, facts) in files.iter().filter(|_| lang == Lang::Python) {
                for import in &facts.imports {
                    // R3: the module beside the importing file comes first.
                    let beside = |path: &str| self.paths.iter().any(|p| p == path);
                    if *file == id.path || !imports_the_file(&import.module, file, id.path, &beside)
                    {
                        continue;
                    }
                    let module = dotted(file);
                    let rebound =
                        |name: &str| facts.bindings.get(name).is_some_and(|&l| l > import.order);
                    let name = import.name.as_str();
                    if chain.is_empty() {
                        if name == test || name == "*" && !rebound(test) {
                            names.push((module, file, false));
                        }
                    } else if name == "*" {
                        for (class, &flag) in &set {
                            if !rebound(class) {
                                names.push((format!("{module}.{class}"), file, flag));
                            }
                        }
                        if !rebound(&chain[0]) {
                            names.push((format!("{module}.{of_chain}"), file, false));
                        }
                    } else if let Some(&flag) = set.get(name) {
                        names.push((format!("{module}.{name}"), file, flag));
                    }
                }
            }
            let cn = c.classname.as_deref().unwrap_or("");
            // The flag of each second name that the case fits: a name with no
            // overload flag decides.
            let fits = names
                .iter()
                .filter(|(full, file, _)| match lang {
                    Lang::Python => relates(cn, full),
                    Lang::Jvm => cn.replace(['$', '+'], ".") == *full,
                    Lang::Php => {
                        c.file
                            .as_deref()
                            .is_some_and(|f| same_file(&report_path(f), file))
                            && ends_in_segments(&cn.replace('\\', "."), full)
                    }
                })
                .map(|(_, _, overload)| *overload)
                .reduce(|a, b| a && b);
            let counted = fits.is_some_and(|overload| {
                !overload
                    || id
                        .parameters
                        .as_deref()
                        .is_none_or(|tagged| has_the_parameter_tail(id.path, tagged, &tail))
            });
            counted || full && full_counts && id.row_and_file(c).1 != Field::Same
        }

        /// What case `i` is for the identity of the tag: `None` for another test.
        fn judge(
            &self,
            i: usize,
            id: &Identity,
            clashes: &mut Clashes<'a>,
            read: Read,
        ) -> Option<Judged<'a>> {
            let case: &'a Case = &self.cases[i];
            // The file field comes first: it is cheap, and it leaves out most cases
            // of a name that many files have.
            let (row, file) = id.row_and_file(case);
            if file == Field::Differs || !id.names(row, &case.name) {
                return None;
            }
            if self.leaves_by_locator(id, case, read) {
                return None;
            }
            let hit = id.hit(row, &case.name);
            let full_name = !id.heads(row).is_empty();
            if full_name && hit.is_none() && !matches!(row, Row::Lines | Row::Unlisted) {
                return None;
            }
            let name = hit.unwrap_or_else(|| {
                let short = without_project(&case.name);
                if id.form == Form::Call && id.lookups.iter().any(|l| l == short) {
                    short
                } else {
                    &case.name
                }
            });
            let result = if matches!(row, Row::Lines | Row::Unlisted) {
                let built = id.groups().is_some() && id.plain && id.display.is_none();
                Err(if built { Why::ByName } else { Why::NoIdentity })
            } else if !id.built(row) {
                Err(Why::NoIdentity)
            } else if file == Field::Unread || !full_name || row == Row::JestDefaults {
                Err(Why::ByName)
            } else if id.groups().is_some_and(|c| c.iter().any(|t| t.partial))
                || id.twins.builds(&case.name, name)
                || *clashes
                    .entry((row, case.file.as_deref(), case.classname.as_deref()))
                    .or_insert_with(|| self.ambiguous(id, row, case, read))
            {
                Err(Why::NotUnique)
            } else {
                Ok(match row {
                    Row::PytestXunit1 | Row::Phpunit | Row::FileTitles => Fit::File,
                    _ => Fit::Classname,
                })
            };
            let mut judged = Judged::new(case, name, result);
            judged.setting = judged
                .why
                .and_then(|why| self.setting_of(id, row, case, name, why, read));
            // Playwright runs one test once for each of its projects. Its title
            // shows the row: the join with ` \u{203a} `, or the prefix of a project.
            judged.repeats = row == Row::PathTitles
                && (name.contains(" \u{203a} ") || name.len() != case.name.len());
            Some(judged)
        }

        /// The cases that `case:` names: the cases with this whole name. A case
        /// with the `file` of another file is another test. Each other case is in
        /// the set, and it is own only when a full field ties it to the tag file.
        fn named(
            &self,
            path: &str,
            lines: &[&str],
            tag: usize,
            value: &str,
            read: Read,
        ) -> Vec<Judged<'a>> {
            let file = TagFile {
                path,
                classes: lines
                    .iter()
                    .filter_map(|l| group_title(l.trim()).flatten())
                    .filter(|t| t.kind == GroupKind::Class)
                    .map(|t| t.text)
                    .collect(),
                package: package_line(lines),
            };
            let own_classes: HashSet<String> = if is_indexed(path) {
                Declared::read(path, &lines.join("\n"))
                    .classes
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect()
            } else {
                HashSet::new()
            };
            // A `classname` to the answer of the class index, read once for each.
            let mut declared: HashMap<&str, bool> = HashMap::new();
            let mut tie = |c: &'a Case| {
                let fit = self.tie(&file, c, read)?;
                let twin = is_indexed(path)
                    && c.file.is_none()
                    && c.classname.as_deref().is_some_and(|cn| {
                        *declared.entry(cn).or_insert_with(|| {
                            self.classname_elsewhere(path, &own_classes, cn, read)
                        })
                    });
                if twin { Err(Why::NotUnique) } else { Ok(fit) }
            };
            // The reference reads each case for a wildcard: no index has a prefix.
            let by_name: Vec<&Case> = match wildcard(value) {
                Some(prefix) => self
                    .binder
                    .cases
                    .iter()
                    .filter(|c| c.name.starts_with(prefix))
                    .collect(),
                None => self
                    .lookup(value)
                    .iter()
                    .map(|i| &self.binder.cases[*i as usize])
                    .filter(|c| c.name == value)
                    .collect(),
            };
            let mut out: Vec<Judged> = by_name
                .into_iter()
                .filter(|c| {
                    c.file
                        .as_deref()
                        .is_none_or(|f| same_file(&report_path(f), path))
                })
                .map(|c| {
                    let mut judged = Judged::new(c, &c.name, tie(c));
                    judged.setting = judged
                        .why
                        .and_then(|why| self.setting_of_case(path, c, why, read));
                    // The projects of Playwright run one test more than once.
                    judged.repeats =
                        judged.own.is_some() && c.file.is_none() && c.name.contains(" \u{203a} ");
                    judged
                })
                .collect();
            // The name does not tell 2 own cases of 2 identities apart: for each
            // name of the set.
            let keys_of = |name: &str| -> HashSet<_> {
                out.iter()
                    .filter(|j| j.own.is_some() && j.name == name)
                    .map(Judged::key)
                    .collect()
            };
            let clash: Vec<bool> = out.iter().map(|j| keys_of(j.name).len() > 1).collect();
            for (j, clash) in out.iter_mut().zip(clash) {
                if j.own.is_some() && clash {
                    j.own = None;
                    j.why = Some(Why::NotUnique);
                }
            }
            // A wildcard can bind the case of another test of the tag file.
            if wildcard(value).is_some() {
                let (tests, templates) = tests_of(lines);
                let all = all_names(lines, &tests, &templates);
                let others = other_names(lines, &all, tag);
                for j in out.iter_mut().filter(|j| j.own.is_some()) {
                    if others.as_ref().is_some_and(|o| o.claims(j.name)) {
                        j.own = None;
                        j.why = Some(Why::NotUnique);
                        j.setting = self
                            .binder
                            .setting_of_case(path, j.case, Why::NotUnique, read);
                    }
                }
            }
            out
        }

        /// The cases that can name the test: the cases with its name or its last
        /// segment as a key and, for a title, the cases of the bucket of its last
        /// word that end with it, as a whole or before the parameters of a name in
        /// backticks. The index is wide, and `Identity::names` decides.
        fn named_by(&self, test: &TestName) -> Vec<usize> {
            let name = test.name.as_str();
            let whole = [name, last_segment(name)];
            let ends = |case: &str| {
                case.ends_with(name)
                    || test.bt && tail_variants(case).iter().any(|v| v.ends_with(name))
            };
            let last_words = name_keys(name)
                .into_iter()
                .filter(|key| test.call && !whole.contains(key))
                .flat_map(|key| self.lookup(key))
                .filter(|i| ends(&self.cases[**i as usize].name));
            let mut out: Vec<usize> = whole
                .iter()
                .flat_map(|key| self.lookup(key))
                .chain(last_words)
                .map(|i| *i as usize)
                .collect();
            out.sort_unstable();
            out.dedup();
            out
        }

        /// Like `bind`. `read` gives the text of another file that the bind reads:
        /// a manifest, a root file of a crate, or a `_test.go` file of the folder.
        ///
        /// The rule: a case that names the test is another test only when a field
        /// that the report and the built identity both hold in full differs. It is
        /// an own case when each field is equal and the identity is unique. Each
        /// other case stays in the set as a weak link. No case leaves the set
        /// because another case fits better.
        pub fn bind_with(
            &self,
            path: &str,
            lines: &[&str],
            tag: usize,
            case: Option<&str>,
            read: &dyn Fn(&str) -> Option<String>,
        ) -> (Proof, Bind) {
            let mut bind = Bind::default();
            let mut ident: Option<Identity> = None;
            let set: Vec<Judged> = match case {
                Some("") => {
                    // A broken `case:` binds no case, and not the test under the tag.
                    bind.by = By::Case;
                    return (Proof::Unbound, bind.unbound(Reason::NoCase));
                }
                Some(name) => {
                    bind.by = By::Case;
                    bind.test = Some(name.to_string());
                    let set = self.named(path, lines, tag, name, read);
                    if set.is_empty() && wildcard(name).is_none() {
                        bind.near = self.near(name);
                    }
                    set
                }
                None => {
                    let scan = if tag < lines.len() {
                        under_tag_line(lines, tag)
                    } else {
                        Scan::none(tag)
                    };
                    match scan.under.clone() {
                        Under::NoTest(line) => {
                            bind.line = line;
                            return (Proof::Unbound, bind.unbound(Reason::NoTest));
                        }
                        Under::Group => {
                            bind.group = Some(group_head(&scan.text));
                            return (Proof::Unbound, bind.unbound(Reason::Group));
                        }
                        Under::Template(name) => {
                            bind.test = (!name.is_empty()).then_some(name);
                            return (Proof::Unbound, bind.unbound(Reason::Template));
                        }
                        Under::Test(test) => {
                            bind.test = Some(test.name.clone());
                            let id = self.identity(path, lines, &scan, test, read);
                            let mut cand = self.named_by(&id.test);
                            for key in &id.lookups {
                                cand.extend(self.lookup(key).iter().map(|i| *i as usize));
                            }
                            cand.sort_unstable();
                            cand.dedup();
                            let mut clashes = Clashes::new();
                            let set = cand
                                .into_iter()
                                .filter_map(|i| self.judge(i, &id, &mut clashes, read))
                                .collect();
                            ident = Some(id);
                            set
                        }
                    }
                }
            };
            if set.is_empty() {
                // A case with a long name has not each key of its name.
                let long = ident.as_ref().is_some_and(|id| {
                    name_keys(&id.test.name).iter().any(|key| {
                        self.long.get(key).iter().any(|&i| {
                            let c = &self.cases[i as usize];
                            c.name.contains(id.test.name.as_str())
                                && id.row_and_file(c).1 != Field::Differs
                        })
                    })
                });
                let reason = if long {
                    Reason::LongName
                } else {
                    Reason::NoCase
                };
                return (Proof::Unbound, bind.unbound(reason));
            }
            bind.cases = set.len();
            let owned = |fit: Fit| set.iter().any(|j| j.own == Some(fit));
            bind.fit = Some(if owned(Fit::File) {
                Fit::File
            } else if owned(Fit::Classname) {
                Fit::Classname
            } else {
                Fit::Name
            });
            // The worst cause of the weak links: SD621 names it.
            bind.why = [Why::NoIdentity, Why::NotUnique, Why::ByName]
                .into_iter()
                .find(|why| set.iter().any(|j| j.why == Some(*why)));
            bind.by_name = bind.why.is_some();
            bind.setting = common_setting(&mut set.iter());
            let (mut proof, mut shared) = decide(&set);
            // Section 8.13, item 6: after `decide`, and before 8.11.
            let second = ident
                .as_ref()
                .filter(|id| !calls::is_set_alone() && lang_of(id.path).is_some())
                .filter(|id| !matches!(id.form, Form::Call | Form::Fn | Form::Func))
                .and_then(|id| {
                    self.cases
                        .iter()
                        .find(|c| c.outcome == Outcome::Fail && self.second_name(id, c, read, true))
                });
            // Section 8.11 of the design, items 1 to 3.
            let weak = !calls::is_set_alone() && !set.iter().any(|j| j.own.is_some());
            // R7: the mark of the rule that decided.
            if let Some(c) = second {
                (proof, shared) = (Proof::Failed(c.name.clone()), true);
                bind.decided = Decided::of(DecidedBy::SecondName, c);
            } else if weak && matches!(proof, Proof::Passed(..)) {
                let counted = |c: &Case| match &ident {
                    None => case.is_some_and(|value| match wildcard(value) {
                        Some(prefix) => c.name.starts_with(prefix),
                        None => c.name == value,
                    }),
                    Some(id) => {
                        let (row, _) = id.row_and_file(c);
                        let names_the_file = match c.file.as_deref() {
                            Some(file) => same_file(&report_path(file), id.path),
                            None => self.named_files(c, read).contains(&id.path),
                        };
                        let full_title = id.form == Form::Call
                            && c.classname.as_deref().is_some_and(|cn| {
                                let joined = format!("{cn} {}", c.name);
                                let heads = id.heads(Row::JestDefaults);
                                heads.iter().any(|h| h == cn || *h == joined)
                            });
                        let titles: Vec<&str> = id
                            .groups()
                            .filter(|_| id.form == Form::Call && id.plain)
                            .filter(|chain| chain.iter().all(|t| !t.partial))
                            .map(|chain| chain.iter().map(|t| t.text.as_str()).collect())
                            .unwrap_or_default();
                        let separator = titles.len() >= 2
                            && c.name.strip_prefix(titles[0]).is_some_and(|rest| {
                                rest.char_indices().skip(1).any(|(end, _)| {
                                    let s = &rest[..end];
                                    s.len() <= SEPARATOR_BYTES
                                        && !s.chars().any(char::is_alphanumeric)
                                        && c.name == format!("{} {}", titles.join(s), id.test.name)
                                })
                            });
                        // A skipped case of a second name changes nothing.
                        let skips =
                            c.outcome == Outcome::Skip && self.second_name(id, c, read, false);
                        let names = id.names(row, &c.name)
                            && (id.hit(row, &c.name).is_some()
                                || full_title
                                || row == Row::Lines
                                || row == Row::Unlisted
                                || id.heads(row).is_empty()
                                || names_the_file);
                        (separator || names) && !skips
                    }
                };
                let first = |outcome: Outcome| {
                    let mut all = self.cases.iter();
                    all.find(|c| c.outcome == outcome && counted(c))
                };
                if let Some(c) = first(Outcome::Fail) {
                    (proof, shared) = (Proof::Failed(c.name.clone()), true);
                    bind.decided = Decided::of(DecidedBy::WeakPass, c);
                } else if let Some(c) = first(Outcome::Skip) {
                    (proof, shared) = (Proof::Skipped(c.name.clone()), true);
                    bind.decided = Decided::of(DecidedBy::WeakPass, c);
                }
            }
            // The rows of one parameterised test that a wildcard names are no
            // tests that share their cases.
            bind.shared =
                shared && !(bind.decided.is_none() && case.is_some_and(|v| wildcard(v).is_some()));
            bind.case = match &proof {
                Proof::Passed(n, _) | Proof::Skipped(n) | Proof::Failed(n) => Some(n.clone()),
                Proof::Unbound => None,
            };
            (proof, bind)
        }

        /// The names of the cases that have `value` as a key: the cases that a
        /// `case:` with a part of a name meant. At most 3.
        fn near(&self, value: &str) -> Vec<String> {
            // A value of more than one word can end a name after a space.
            let ends = |name: &str| {
                let head = head_of(without_project(name));
                !head.contains(" > ")
                    && !head.contains(" \u{203a} ")
                    && head.strip_suffix(value).is_some_and(|p| p.ends_with(' '))
            };
            let mut names: Vec<&String> = self
                .lookup(value)
                .iter()
                .chain(self.lookup(last_word(value)))
                .map(|i| &self.cases[*i as usize].name)
                .filter(|name| {
                    name.contains(value) && (ends(name) || case_keys(name).contains(&value))
                })
                .collect();
            names.sort();
            names.dedup();
            names.into_iter().take(3).cloned().collect()
        }
    }

    /// The proof of the set, and true when the worst of more than one identity
    /// decided. A case that is own and comes more than once, once in each report or
    /// once for each project of Playwright, is one test that ran again: it passed
    /// when a run passed and none failed. Each other repeat is a case of its own.
    /// The worst case then decides: a failed case, a skipped case, a passed case.
    fn decide(set: &[Judged]) -> (Proof, bool) {
        let mut order: Vec<Vec<&Judged>> = Vec::new();
        let mut at = HashMap::new();
        for j in set {
            let k = *at.entry(j.key()).or_insert_with(|| {
                order.push(Vec::new());
                order.len() - 1
            });
            order[k].push(j);
        }
        // One result for each identity, or for each of its repeats.
        let mut results: Vec<(Outcome, &str)> = Vec::new();
        for runs in &order {
            let reports: HashSet<&str> = runs.iter().map(|j| j.case.report.as_str()).collect();
            let one = runs.iter().all(|j| j.own.is_some())
                && (reports.len() == runs.len() || runs.iter().all(|j| j.repeats));
            if one {
                let run = [Outcome::Fail, Outcome::Pass, Outcome::Skip]
                    .into_iter()
                    .find_map(|o| runs.iter().find(|j| j.case.outcome == o));
                results.extend(run.map(|j| (j.case.outcome, j.case.name.as_str())));
            } else {
                results.extend(runs.iter().map(|j| (j.case.outcome, j.case.name.as_str())));
            }
        }
        // 2 reports can each hold the case once: that is one case, also when it is
        // weak.
        let alone = order.len() == 1
            && order[0]
                .iter()
                .map(|j| j.case.report.as_str())
                .collect::<HashSet<_>>()
                .len()
                == order[0].len();
        let shared = results.len() > 1 && !alone;
        let first = |o: Outcome| results.iter().find(|r| r.0 == o).map(|r| r.1.to_string());
        let proof = if let Some(n) = first(Outcome::Fail) {
            Proof::Failed(n)
        } else if let Some(n) = first(Outcome::Skip) {
            Proof::Skipped(n)
        } else if let Some(n) = first(Outcome::Pass) {
            let (name, runs) = least_passes(set).unwrap_or((n, 0));
            Proof::Passed(name, runs)
        } else {
            Proof::Unbound
        };
        (proof, shared)
    }

    /// The identity of the set that passed least, with its passes: the reports in
    /// which it passed (D2). An identity that never passed does not count. `None`
    /// when no case passed.
    fn least_passes(set: &[Judged]) -> Option<(String, usize)> {
        let mut passes: HashMap<_, (&str, HashSet<&str>)> = HashMap::new();
        for j in set.iter().filter(|j| j.case.outcome == Outcome::Pass) {
            passes
                .entry(j.key())
                .or_insert_with(|| (j.case.name.as_str(), HashSet::new()))
                .1
                .insert(j.case.report.as_str());
        }
        // The least count first, and the name decides a tie, so the result does
        // not depend on the order of a hash map.
        passes
            .into_values()
            .map(|(name, reports)| (reports.len(), name))
            .min()
            .map(|(n, name)| (name.to_string(), n))
    }
}

/// The loads L8, L9 and L10 of the design of part B (section 2): many tags above
/// tests of one title, and many cases of that title in other files. Each tag is
/// in a file of its own, and its own case is in the report, as in the loads of
/// `bench/tool/bind.py`. All names are made up.
#[cfg(test)]
mod loads {
    use super::*;

    #[derive(Clone, Copy, Debug)]
    pub enum Load {
        /// L8: Vitest. The `classname` is the path of one of 1,000 other files.
        Vitest,
        /// L9: the defaults of jest-junit. The `classname` equals the name.
        Jest,
        /// L10: the line format, with the path `-`.
        Lines,
    }

    pub const ALL: [Load; 3] = [Load::Vitest, Load::Jest, Load::Lines];

    pub struct Built {
        pub cases: Vec<Case>,
        pub paths: Vec<String>,
        /// The test file of each tag: its path and its text.
        pub tags: Vec<(String, String)>,
        /// The text of each other file that a bind can read.
        pub texts: HashMap<String, String>,
    }

    impl Built {
        pub fn read(&self, path: &str) -> Option<String> {
            let tag = self.tags.iter().find(|t| t.0 == path);
            tag.map(|t| t.1.clone())
                .or_else(|| self.texts.get(path).cloned())
        }
    }

    /// `cases` cases of other files, and one tag for each of `own`, with the
    /// result of its own case, or `None` for a report with none. With `mixed`,
    /// some other cases fail, are skipped or come in a second report.
    pub fn build(load: Load, cases: usize, own: &[Option<Outcome>], mixed: bool) -> Built {
        let (extension, sep) = match load {
            Load::Vitest => ("ts", " > "),
            Load::Jest | Load::Lines => ("js", " "),
        };
        let case = |name: String, file: String, outcome, report: &str| {
            let classname = match load {
                Load::Vitest => Some(file),
                Load::Jest => Some(name.clone()),
                Load::Lines => None,
            };
            Case {
                name,
                classname,
                file: None,
                outcome,
                report: report.to_string(),
            }
        };
        let mut out = Built {
            cases: Vec::new(),
            paths: (0..1000)
                .map(|k| format!("tests/w{k}.test.{extension}"))
                .collect(),
            tags: Vec::new(),
            texts: HashMap::new(),
        };
        for path in &out.paths {
            let text = "describe('W', () => {\n  it('renders', () => {\n  });\n});\n";
            out.texts.insert(path.clone(), text.to_string());
        }
        for i in 0..cases {
            let outcome = match i {
                _ if !mixed => Outcome::Pass,
                _ if i % 997 == 500 => Outcome::Fail,
                _ if i % 991 == 400 => Outcome::Skip,
                _ => Outcome::Pass,
            };
            // Some names come twice, and some of them in a second report.
            let twice = mixed && i % 13 == 0;
            let n = if twice { i / 26 } else { i };
            let report = if twice && i % 26 == 0 {
                "r2.xml"
            } else {
                "r.xml"
            };
            out.cases.push(case(
                format!("W{n}{sep}renders"),
                format!("tests/w{}.test.{extension}", n % 1000),
                outcome,
                report,
            ));
        }
        for (j, outcome) in own.iter().enumerate() {
            let path = format!("tests/t{j}.test.{extension}");
            let text = format!(
                "describe('T{j}', () => {{\n  // covers: a#b\n  it('renders', () => {{\n  }});\n}});\n"
            );
            if let Some(outcome) = outcome {
                let name = format!("T{j}{sep}renders");
                out.cases.push(case(name, path.clone(), *outcome, "r.xml"));
            }
            out.paths.push(path.clone());
            out.tags.push((path, text));
        }
        out
    }

    /// The loads of section 8.4 of the design: tests of one name, where the
    /// `classname` tells 2 tests apart, or the path does, in 1,000 other files
    /// whose texts define the test.
    #[derive(Clone, Copy, Debug)]
    pub enum Namesake {
        Pytest,
        Go,
        Nextest,
        Junit,
        /// Vitest tests with one full title in many files.
        Vitest,
        /// Go tests whose `classname` is the word of their folder.
        GoWord,
        /// pytest modules whose `classname` is the word of the module.
        PytestWord,
        /// pytest tests of one name in classes with no subclass.
        PytestClass,
    }

    pub const NAMESAKES: [Namesake; 8] = [
        Namesake::Pytest,
        Namesake::Go,
        Namesake::Nextest,
        Namesake::Junit,
        Namesake::Vitest,
        Namesake::GoWord,
        Namesake::PytestWord,
        Namesake::PytestClass,
    ];

    /// The test file number `n` of a kind (`t` for a tag, `w` for another
    /// file): its path, its text with the line `tag` before the test, and the
    /// name and the `classname` of the case of its test.
    fn namesake_file(kind: Namesake, group: &str, n: usize, tag: &str) -> [String; 4] {
        let (path, text, name, classname) = match kind {
            Namesake::Pytest => (
                format!("tests/test_{group}{n}.py"),
                format!("{tag}def test_renders():\n    pass\n"),
                "test_renders",
                format!("tests.test_{group}{n}"),
            ),
            Namesake::Go => (
                format!("{group}{n}/v_test.go"),
                format!("package v\n\n{tag}func TestRenders(t *testing.T) {{\n}}\n"),
                "TestRenders",
                format!("example.org/app/{group}{n}"),
            ),
            Namesake::Nextest => (
                format!("tests/{group}{n}.rs"),
                format!("{tag}#[test]\nfn renders() {{\n}}\n"),
                "renders",
                format!("app::{group}{n}"),
            ),
            Namesake::Junit => {
                let class = format!("{}{n}Test", group.to_uppercase());
                (
                    format!("src/test/java/com/example/{class}.java"),
                    format!(
                        "package com.example;\n\nclass {class} {{\n    {tag}    @Test\n    void renders() {{\n    }}\n}}\n"
                    ),
                    "renders",
                    format!("com.example.{class}"),
                )
            }
            Namesake::Vitest => {
                let path = format!("tests/{group}{n}.test.ts");
                (
                    path.clone(),
                    format!(
                        "describe('Gate', () => {{\n  {tag}  it('renders', () => {{\n  }});\n}});\n"
                    ),
                    "Gate > renders",
                    path,
                )
            }
            Namesake::GoWord => (
                format!("{group}{n}/v_test.go"),
                format!("package v\n\n{tag}func TestRenders(t *testing.T) {{\n}}\n"),
                "TestRenders",
                format!("{group}{n}"),
            ),
            Namesake::PytestClass => {
                let class = format!("TestRenders{}{n}", group.to_uppercase());
                (
                    format!("tests/test_{group}{n}.py"),
                    format!("class {class}:\n    {tag}    def test_renders(self):\n        pass\n"),
                    "test_renders",
                    format!("tests.test_{group}{n}.{class}"),
                )
            }
            Namesake::PytestWord => (
                format!("tests/test_{group}{n}.py"),
                format!("{tag}def test_renders():\n    pass\n"),
                "test_renders",
                format!("test_{group}{n}"),
            ),
        };
        [path, text, name.to_string(), classname]
    }

    /// `cases` cases of tests of one name in 1,000 other files, and one tag for
    /// each of `own`, with the result of its own case, or `None` for a report
    /// with none. With `mixed`, some other cases fail or are skipped.
    pub fn namesakes(kind: Namesake, cases: usize, own: &[Option<Outcome>], mixed: bool) -> Built {
        let mut out = Built {
            cases: Vec::new(),
            paths: Vec::new(),
            tags: Vec::new(),
            texts: HashMap::new(),
        };
        let manifest = match kind {
            Namesake::Go | Namesake::GoWord => Some(("go.mod", "module example.org/app\n")),
            Namesake::Nextest => Some(("Cargo.toml", "[package]\nname = \"app\"\n")),
            _ => None,
        };
        if let Some((path, text)) = manifest {
            out.paths.push(path.to_string());
            out.texts.insert(path.to_string(), text.to_string());
        }
        let others: Vec<[String; 4]> = (0..1000).map(|k| namesake_file(kind, "w", k, "")).collect();
        for [path, text, _, _] in &others {
            out.paths.push(path.clone());
            out.texts.insert(path.clone(), text.clone());
        }
        let case = |name: &str, classname: &str, outcome| Case {
            name: name.to_string(),
            classname: Some(classname.to_string()),
            file: None,
            outcome,
            report: "r.xml".to_string(),
        };
        for i in 0..cases {
            let [_, _, name, classname] = &others[i % 1000];
            let outcome = match i {
                _ if !mixed => Outcome::Pass,
                _ if i % 97 == 50 => Outcome::Fail,
                _ if i % 91 == 40 => Outcome::Skip,
                _ => Outcome::Pass,
            };
            out.cases.push(case(name, classname, outcome));
        }
        let tag = match kind {
            Namesake::Pytest | Namesake::PytestWord | Namesake::PytestClass => "# covers: a#b\n",
            _ => "// covers: a#b\n",
        };
        for (j, outcome) in own.iter().enumerate() {
            let [path, text, name, classname] = namesake_file(kind, "t", j, tag);
            if let Some(outcome) = outcome {
                out.cases.push(case(&name, &classname, *outcome));
            }
            out.paths.push(path.clone());
            out.tags.push((path, text));
        }
        out
    }
}

#[cfg(test)]
mod case_file_tests {
    use super::case_file;

    #[test]
    fn a_case_file_loses_its_dot_segments_and_an_absolute_root() {
        let tree = vec!["tests/test_fast.py".to_string(), "test_fast.py".to_string()];
        assert_eq!(
            case_file("tests/../tests/test_fast.py", &tree),
            "tests/test_fast.py"
        );
        assert_eq!(
            case_file("./tests/./test_fast.py", &tree),
            "tests/test_fast.py"
        );
        assert_eq!(
            case_file("tests\\test_fast.py", &tree),
            "tests/test_fast.py"
        );
        // The longest path of the tree that the absolute path ends with.
        assert_eq!(
            case_file("/ci/work/tests/test_fast.py", &tree),
            "tests/test_fast.py"
        );
        // A path that names no file of the tree stays as it is.
        assert_eq!(case_file("/ci/work/other.py", &tree), "/ci/work/other.py");
        assert_eq!(case_file("../up.py", &tree), "../up.py");
    }
}
