//! `spec-dna upgrade` from 0.9.3 (0.10.0, task t29, rule 22 of the change
//! `existing-projects`). The fixtures `tests/fixtures/upgrade/v093*/` are one
//! project in each profile that the real binary 0.9.3 wrote, all with the
//! harness `lean`. `v093-strict/` also has the copies of `.agents/skills/`.
//! `tests/fixtures/upgrade/make.sh v093` records how they were made. A test
//! here runs no old binary.
//!
//! Each test states the whole result of `upgrade`: the pin and the version of
//! each marker, and in `standard` and `strict` the line, the skill description
//! and 2 steps of the skill body. Each other byte of the tree stays.
//!
//! A later release that changes a generated text must change the texts here.

mod common;

use common::*;
use std::collections::{BTreeMap, BTreeSet};

/// The version of the fixtures.
const OLD: &str = "0.9.3";

struct Case {
    fixture: &'static str,
    /// True if the agent text changes: `standard` and `strict` (ADR 0046).
    new_text: bool,
    /// Each file that `upgrade` writes.
    written: &'static [&'static str],
    /// Each file that `upgrade` removes: the agent file of the advisor (ADR 0062).
    removed: &'static [&'static str],
    /// The start of each `note:` line, in the order of the output.
    notes: &'static [&'static str],
}

const TYPOS: &str = "note: the pre-commit hook `typos`";
const GATES: &str = "note: 1 file of test gates and rules matches no glob";
const COPIES: &str = "note: set [harness] agents-skills = true";
/// The last note of a project with a change policy and no table `[system]` (ADR 0063).
const SYSTEM: &str = "note: system model: not set";

const CASES: [Case; 3] = [
    Case {
        fixture: "v093-lite",
        new_text: false,
        written: &[
            ".claude/agents/Explore.md",
            ".claude/agents/model-team.md",
            ".claude/agents/verifier.md",
            ".claude/skills/spec-dna-brainstorm/SKILL.md",
            ".claude/skills/spec-dna-finish/SKILL.md",
            ".claude/skills/spec-dna-write-plan/SKILL.md",
            ".claude/skills/spec-dna/SKILL.md",
            "AGENTS.md",
            "CLAUDE.md",
            "spec-dna.toml",
        ],
        removed: &[],
        notes: &[TYPOS],
    },
    Case {
        fixture: "v093",
        new_text: true,
        written: &[
            ".claude/agents/Explore.md",
            ".claude/agents/acceptor.md",
            ".claude/agents/model-team.md",
            ".claude/agents/verifier.md",
            ".claude/skills/spec-dna-brainstorm/SKILL.md",
            ".claude/skills/spec-dna-clarify/SKILL.md",
            ".claude/skills/spec-dna-finish/SKILL.md",
            ".claude/skills/spec-dna-post-mortem/SKILL.md",
            ".claude/skills/spec-dna-review/SKILL.md",
            ".claude/skills/spec-dna-specify/SKILL.md",
            ".claude/skills/spec-dna-tdd/SKILL.md",
            ".claude/skills/spec-dna-write-plan/SKILL.md",
            ".claude/skills/spec-dna/SKILL.md",
            "AGENTS.md",
            "CLAUDE.md",
            "REVIEW.md",
            "spec-dna.toml",
        ],
        removed: &[],
        notes: &[TYPOS, GATES, COPIES, SYSTEM],
    },
    Case {
        fixture: "v093-strict",
        new_text: true,
        written: &[
            ".agents/skills/spec-dna-brainstorm/SKILL.md",
            ".agents/skills/spec-dna-clarify/SKILL.md",
            ".agents/skills/spec-dna-finish/SKILL.md",
            ".agents/skills/spec-dna-post-mortem/SKILL.md",
            ".agents/skills/spec-dna-review/SKILL.md",
            ".agents/skills/spec-dna-specify/SKILL.md",
            ".agents/skills/spec-dna-tdd/SKILL.md",
            ".agents/skills/spec-dna-write-plan/SKILL.md",
            ".agents/skills/spec-dna/SKILL.md",
            ".claude/agents/Explore.md",
            ".claude/agents/acceptor.md",
            ".claude/agents/model-team.md",
            ".claude/agents/verifier.md",
            ".claude/settings.json",
            ".claude/skills/spec-dna-brainstorm/SKILL.md",
            ".claude/skills/spec-dna-clarify/SKILL.md",
            ".claude/skills/spec-dna-finish/SKILL.md",
            ".claude/skills/spec-dna-post-mortem/SKILL.md",
            ".claude/skills/spec-dna-review/SKILL.md",
            ".claude/skills/spec-dna-specify/SKILL.md",
            ".claude/skills/spec-dna-tdd/SKILL.md",
            ".claude/skills/spec-dna-write-plan/SKILL.md",
            ".claude/skills/spec-dna/SKILL.md",
            "AGENTS.md",
            "CLAUDE.md",
            "REVIEW.md",
            "spec-dna.toml",
        ],
        removed: &[".claude/agents/fallback-advisor.md"],
        notes: &[TYPOS, GATES, SYSTEM],
    },
];

/// The changes of the line of `standard` and `strict` (ADR 0046 and ADR 0053):
/// the text, with the approval sentence that the new line shortens, and the
/// hash of its marker.
const LINE_EDITS: [(&str, &str); 2] = [
    (
        "If a task edits code or docs, run `spec-dna context <files>` once. Before a commit, run `spec-dna check`. Rules: test first (tdd), cause first (debug), proof before done (verify), review is data (review), isolated work (execute). Detail: `spec-dna skill show <name>`. An agent writes an approval commit only when the owner says so explicitly in the chat.",
        "Start each task or question with 2-3 searches: `spec-dna context --query \"<2-4 words>\"`. Before you answer on the subject of a rule marked `not the text`, run `spec-dna show <id>`. Before an edit: `spec-dna context <files>`. Before a commit: `spec-dna check`. Skills: `spec-dna skill show <name>`. Approval commits only on the owner's word in the chat.",
    ),
    ("h:b9b4ed5ebfbbd534", "h:b38e414be6256b9c"),
];

/// The changes of the adapter skill of `standard` and `strict`: the
/// description and step 1 (ADR 0046), the hash of the marker, and step 8, which
/// now names SD704 as an error. ADR 0046 does not name step 8.
const SKILL_EDITS: [(&str, &str); 4] = [
    (
        "description: Loads and checks the specs for a task. Use it before you change code or docs, and before a commit.\n",
        "description: Finds and checks the specs for a task or a question. Use it at the start of each task, before an edit, and before a commit.\n",
    ),
    (
        "1. If the task changes code or docs, run `spec-dna context <file>...` once. Give all the files that you plan to change (or a document id). Do not run it for a question without edits. The output gives the sections in priority order: rules, the entry, the sections that cite the files, their decisions. Each section has an id.",
        "1. At the start of each task, also for a question, run 2 or 3 searches before a text search: `spec-dna context --query \"<words>\"`. Write 2 to 4 words in each search, not the whole question. Use identifiers from the code and terms in the language of the documents. Read a section with `spec-dna show <id>#<anchor>`. Before an edit, run `spec-dna context <file>...` once. Give all the files that you plan to change (or a document id). The output gives the sections in priority order: rules, the entry, the sections that cite the files, their decisions. Each section has an id. A rule or top file with the line `not the text` is only a short entry. Before you answer or edit on its subject, read it with `spec-dna show <id>`.",
    ),
    (
        "for a size warning (SD701, SD703, SD704). For a size error (SD702), do one of these actions: put your new text into a new document and link it, or move whole sections with one `spec-dna mv <doc-id>#<section>... <to>`. Then the old ids stay as aliases.\n",
        "for a size warning (SD701, SD703 or SD704 as a warning). For the error SD702, do one of these actions: put your new text into a new document and link it, or move whole sections with one `spec-dna mv <doc-id>#<section>... <to>`. Then the old ids stay as aliases. For a new error SD704, the document must fit its hard budget: move whole sections, or run `spec-dna mv <doc-id> --split`.\n",
    ),
    ("h:db6d78d0bad41f9d", "h:a8cb298ab66f2df5"),
];

/// The places of a generated harness file that named the advisor in 0.9.3.
/// 0.11.0 removed them (ADR 0062). The hash of the marker covers the text, so
/// `expected` computes it again.
const ADVISOR_EDITS: [(&str, &str); 4] = [
    (
        "Claude Code reloads `advisorModel`, `fallbackModel`,",
        "Claude Code reloads `fallbackModel`,",
    ),
    (
        "The options `--model`, `--effort` and `--advisor`, and",
        "The options `--model` and `--effort`, and",
    ),
    (
        "`fallbackModel`, `advisorModel`, `permissions.deny`",
        "`fallbackModel`, `permissions.deny`",
    ),
    (
        "Advisor: do not consult the advisor in this task. This rule has priority over each project instruction that tells you to consult the advisor.\n\n",
        "",
    ),
];

/// `text` without the advisor places, with the hash of its marker computed again.
fn without_advisor(text: &str) -> String {
    let mut out = text.to_string();
    for (from, to) in ADVISOR_EDITS {
        out = out.replace(from, to);
    }
    if out == text {
        return out;
    }
    let marker = format!("\n<!-- spec-dna harness v{VERSION} h:");
    let (body, tail) = out.split_once(&marker).expect("a harness marker");
    let rest = tail.split_once(" -->").expect("end of the marker").1;
    format!("{body}{marker}{} -->{rest}", marker_hash(body))
}

/// The files whose text has an advisor part in a project that had an advisor.
fn advisor_text(path: &str) -> bool {
    matches!(
        path,
        ".claude/agents/model-team.md" | ".claude/settings.json" | "CLAUDE.md"
    )
}

fn project(case: &Case) -> Repo {
    Repo::from_fixture(case.fixture, &[])
}

fn files(repo: &Repo) -> BTreeMap<String, String> {
    tree_bytes(&repo.dir)
        .into_iter()
        .map(|(path, bytes)| (path, String::from_utf8(bytes).unwrap()))
        .collect()
}

fn status(repo: &Repo) -> String {
    repo.git_out(&["status", "--porcelain", "-uall"])
}

/// The text that `upgrade` must give to the written file `path`.
fn expected(case: &Case, path: &str, old: &str) -> String {
    let mut text = old.replace(OLD, VERSION);
    let edits: &[(&str, &str)] = match path {
        "AGENTS.md" | "CLAUDE.md" if case.new_text => &LINE_EDITS,
        ".claude/skills/spec-dna/SKILL.md" | ".agents/skills/spec-dna/SKILL.md"
            if case.new_text =>
        {
            &SKILL_EDITS
        }
        _ => &[],
    };
    for (from, to) in edits {
        assert_eq!(
            text.matches(from).count(),
            1,
            "{}: {path}: `{from}` is not in the file of {OLD} once",
            case.fixture
        );
        text = text.replace(from, to);
    }
    if path.starts_with(".claude/agents/")
        || path == "REVIEW.md"
        || path.contains("spec-dna-review")
    {
        text = without_advisor(&text);
    }
    text
}

/// The record of `make.sh` for a fixture.
fn record(case: &Case) -> String {
    let path = fixture_dir("recorded").join(format!("{}.txt", case.fixture));
    std::fs::read_to_string(path).unwrap()
}

/// A fixture that a person edits needs a new run of `make.sh`. The record also
/// shows that `check` of 0.9.3 passed with no finding.
#[test]
fn the_fixtures_are_the_bytes_that_0_9_3_wrote() {
    for case in &CASES {
        let record = record(case);
        let head = format!("# case {}, recorded with spec-dna {OLD}", case.fixture);
        assert!(record.starts_with(&head), "{record}");
        assert!(record.contains("\nexit 0\n"), "{record}");
        assert!(!record.contains("\nfinding "), "{record}");
        let want: BTreeSet<String> = record
            .lines()
            .filter_map(|l| l.strip_prefix("file "))
            .map(str::to_string)
            .collect();
        let got: BTreeSet<String> = project(case)
            .git_out(&["ls-files", "-s"])
            .lines()
            .map(|l| {
                let (meta, path) = l.split_once('\t').unwrap();
                format!("{} {path}", meta.split(' ').nth(1).unwrap())
            })
            .collect();
        assert_eq!(got, want, "{}", case.fixture);
    }
}

#[test]
fn upgrade_changes_the_pin_the_markers_and_the_agent_text_of_the_profile_only() {
    for case in &CASES {
        let name = case.fixture;
        let repo = project(case);
        let before = files(&repo);
        let decision = "docs/decisions/0001-drip-first.md";
        assert!(before[decision].contains("status: accepted"), "{name}");

        let (code, out, err) = repo.run(&["upgrade", "--dry-run"]);
        assert_eq!(code, 0, "{name}: {out}{err}");
        assert_eq!(files(&repo), before, "{name}: a dry run wrote a file");

        let (code, out, err) = repo.run(&["upgrade"]);
        assert_eq!(code, 0, "{name}: {out}{err}");
        assert!(out.contains("proof: ok"), "{name}: {out}");
        assert!(
            out.contains("errors of `check --all` on the new tree: none"),
            "{name}: {out}"
        );

        // The paths that the report and git name are the files of the case.
        let want: BTreeSet<&str> = case.written.iter().copied().collect();
        let report: BTreeSet<&str> = out
            .lines()
            .filter_map(|l| l.strip_prefix("wrote "))
            .collect();
        assert_eq!(report, want, "{name}: {out}");
        let gone: BTreeSet<&str> = case.removed.iter().copied().collect();
        let report: BTreeSet<&str> = out
            .lines()
            .filter_map(|l| l.strip_prefix("removed "))
            .collect();
        assert_eq!(report, gone, "{name}: {out}");
        let changed = status(&repo);
        let in_git: BTreeSet<&str> = changed
            .lines()
            .filter(|l| l.starts_with(" M "))
            .map(|l| &l[3..])
            .collect();
        assert_eq!(in_git, want, "{name}");
        let deleted: BTreeSet<&str> = changed
            .lines()
            .filter(|l| l.starts_with(" D "))
            .map(|l| &l[3..])
            .collect();
        assert_eq!(deleted, gone, "{name}");
        assert_eq!(changed.lines().count(), want.len() + gone.len(), "{name}");

        // Each file of the tree has the expected bytes.
        let after = files(&repo);
        assert_eq!(
            after.keys().collect::<Vec<_>>(),
            before
                .keys()
                .filter(|p| !gone.contains(p.as_str()))
                .collect::<Vec<_>>(),
            "{name}"
        );
        for (path, old) in &before {
            if gone.contains(path.as_str()) {
                continue;
            }
            if !case.removed.is_empty() && advisor_text(path) {
                // The old files name the advisor, and the new ones have another
                // text (ADR 0062). `upgrade_0110.rs` states these texts.
                let new = &after[path];
                assert!(
                    !new.to_lowercase().contains("advisor"),
                    "{name}: {path}\n{new}"
                );
                if path == ".claude/settings.json" {
                    let cut = old
                        .replace("  \"advisorModel\": \"fable\",\n", "")
                        .replace(" --agent=fallback-advisor", "");
                    assert_eq!(new, &cut, "{name}: {path}");
                } else if path.ends_with("model-team.md") {
                    let marker = format!("\n<!-- spec-dna harness v{VERSION} h:");
                    let (body, tail) = new.split_once(&marker).expect("a marker");
                    assert_eq!(tail, format!("{} -->\n", marker_hash(body)), "{name}");
                } else {
                    assert!(
                        new.contains("Model team: opus builds. `verifier` (opus) tests"),
                        "{new}"
                    );
                }
            } else if want.contains(path.as_str()) {
                assert_eq!(after[path], expected(case, path, old), "{name}: {path}");
            } else {
                assert_eq!(&after[path], old, "{name}: {path} changed");
            }
        }
        assert_eq!(after[decision], before[decision], "{name}");

        // No note but these.
        let notes: Vec<&str> = out.lines().filter(|l| l.starts_with("note:")).collect();
        assert_eq!(notes.len(), case.notes.len(), "{name}: {notes:?}");
        for (note, start) in notes.iter().zip(case.notes) {
            assert!(note.starts_with(start), "{name}: {note}");
        }
    }
}

#[test]
fn check_gives_no_new_error_after_the_upgrade() {
    for case in &CASES {
        let name = case.fixture;
        let repo = project(case);
        repo.git(&["switch", "-q", "-c", "up"]);
        let (code, out, err) = repo.run(&["upgrade"]);
        assert_eq!(code, 0, "{name}: {out}{err}");
        repo.commit("upgrade");
        let (code, out, err) = repo.run(&["check", "--base", "main"]);
        assert_eq!(code, 0, "{name}: {out}{err}");
        assert!(
            out.contains("0 new errors and 0 new warnings"),
            "{name}: {out}"
        );
        let (code, out, err) = repo.run(&["check", "--all"]);
        assert_eq!(code, 0, "{name}: {out}{err}");
        assert!(out.contains("0 errors"), "{name}: {out}");
    }
}

#[test]
fn a_second_upgrade_changes_nothing() {
    for case in &CASES {
        let name = case.fixture;
        let repo = project(case);
        let (code, out, err) = repo.run(&["upgrade"]);
        assert_eq!(code, 0, "{name}: {out}{err}");
        repo.commit("upgrade");
        let before = tree_bytes(&repo.dir);
        for args in [&["upgrade"][..], &["upgrade", "--dry-run"], &["init"]] {
            let (code, out, err) = repo.run(args);
            assert_eq!(code, 0, "{name} {args:?}: {out}{err}");
            if args[0] == "upgrade" {
                assert!(out.contains("nothing to change"), "{name} {args:?}: {out}");
            }
            assert_eq!(tree_bytes(&repo.dir), before, "{name} {args:?}: {out}");
        }
        assert_eq!(status(&repo), "", "{name}");
    }
}

/// Rule 22, second sentence (ADR 0036). The script stands for the binary
/// 0.9.3 of the versions folder.
#[cfg(unix)]
#[test]
fn a_tree_pinned_to_0_9_3_runs_the_binary_0_9_3_until_upgrade_moves_the_pin() {
    let case = &CASES[1];
    let repo = project(case);
    let versions = Repo::empty();
    let dir = versions.dir.to_str().unwrap();
    let env = [("SPEC_DNA_VERSIONS", dir)];
    let run = |args: &[&str]| repo.run_env(args, &env, &[]);

    // With no binary of the pin, `check` stops and names its place.
    let place = format!("{OLD}/bin/spec-dna");
    let (code, out, err) = run(&["check"]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(err.contains(&place), "{err}");

    stub_bin(
        &versions.dir.join(OLD).join("bin"),
        "spec-dna",
        "#!/bin/sh\necho \"binary 0.9.3: $*\"\nexit 7\n",
    );
    let (code, out, err) = run(&["check"]);
    assert_eq!(code, 7, "{out}{err}");
    assert_eq!(out, "binary 0.9.3: check\n");
    let line = format!("spec-dna.toml pins {OLD}, and this binary is {VERSION}; it runs ");
    assert!(err.contains(&line), "{err}");
    // `--version` reads no pin, so it always names the binary that you run.
    let (code, out, err) = run(&["--version"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out, format!("spec-dna {VERSION}\n"));

    // `upgrade` runs no other binary. After it, the pin is the new one.
    let (code, out, err) = run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("binary 0.9.3:"), "{out}");
    let (code, out, err) = run(&["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("binary 0.9.3:"), "{out}");
    assert!(!err.contains(&line), "{err}");
}

/// The text of the line of `standard` and `strict` in the commit 72e5c702: the
/// 0.10.0 line before ADR 0053, with its approval sentence.
const LINE_72E5C702: &str = "Start each task or question with 2 or 3 searches of 2 to 4 words each: `spec-dna context --query \"<words>\"`. Before an edit: `spec-dna context <files>`. Before a commit: `spec-dna check`. Skills: tdd, debug, verify, review, execute (`spec-dna skill show <name>`). An agent writes an approval commit only when the owner says so explicitly in the chat.";

/// The 2 sentences that ADR 0053 adds to step 1 of the adapter skill.
const STEP_1_ADDED: &str = " A rule or top file with the line `not the text` is only a short entry. Before you answer or edit on its subject, read it with `spec-dna show <id>`.";

/// The hash of a marker: the first 8 bytes of SHA-256 over the text with each
/// run of white space as one space.
fn marker_hash(text: &str) -> String {
    use sha2::{Digest, Sha256};
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    Sha256::digest(text.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Writes the texts of the commit 72e5c702 over the generated line and the
/// generated skill: the tree of a project that ran a build of 0.10.0 before
/// ADR 0053. The marker of each file keeps the version 0.10.0.
fn write_the_texts_of_72e5c702(repo: &Repo) {
    let marker = format!(
        "<!-- spec-dna v{VERSION} h:{} -->",
        marker_hash(LINE_72E5C702)
    );
    for path in ["AGENTS.md", "CLAUDE.md"] {
        let text = repo.read(path);
        let lines: Vec<String> = text
            .lines()
            .map(|l| {
                if l.starts_with("Start each task or question") {
                    format!("{LINE_72E5C702}{marker}")
                } else {
                    l.to_string()
                }
            })
            .collect();
        assert!(
            text.lines().any(|l| l.starts_with("Start each task")),
            "{path}"
        );
        repo.write(path, &format!("{}\n", lines.join("\n")));
    }
    for path in [
        ".claude/skills/spec-dna/SKILL.md",
        ".agents/skills/spec-dna/SKILL.md",
    ] {
        if !repo.dir.join(path).is_file() {
            continue;
        }
        let text = repo.read(path);
        let begin = text.find("<!-- spec-dna:begin skill ").expect("the block");
        let body_start = begin + text[begin..].find('\n').unwrap() + 1;
        let end = body_start
            + text[body_start..]
                .find("\n<!-- spec-dna:end skill -->")
                .unwrap();
        let body = text[body_start..end].replace(STEP_1_ADDED, "");
        assert_ne!(body, &text[body_start..end], "{path}");
        let header = format!(
            "<!-- spec-dna:begin skill v{VERSION} h:{} -->\n",
            marker_hash(&body)
        );
        repo.write(
            path,
            &format!("{}{header}{body}{}", &text[..begin], &text[end..]),
        );
    }
}

/// `upgrade` and `init` write the line and the skill of ADR 0053 over the
/// texts of the commit 72e5c702, with no SD502 left, and a second run writes
/// nothing.
#[test]
fn the_line_of_72e5c702_is_rewritten_by_upgrade_and_by_init() {
    for case in CASES.iter().filter(|c| c.new_text) {
        for command in ["upgrade", "init"] {
            let name = format!("{} {command}", case.fixture);
            let repo = project(case);
            let (code, out, err) = repo.run(&["upgrade"]);
            assert_eq!(code, 0, "{name}: {out}{err}");
            repo.commit("upgrade");
            let new = tree_bytes(&repo.dir);

            write_the_texts_of_72e5c702(&repo);
            repo.commit("the texts of 72e5c702");
            assert_ne!(tree_bytes(&repo.dir), new, "{name}");
            let (code, out, err) = repo.run(&["check", "--all"]);
            assert_eq!(code, 1, "{name}: {out}{err}");
            assert!(out.contains("SD502"), "{name}: {out}");

            let (code, out, err) = repo.run(&[command]);
            assert_eq!(code, 0, "{name}: {out}{err}");
            assert_eq!(tree_bytes(&repo.dir), new, "{name}: {out}");
            let (code, out, err) = repo.run(&["check", "--all"]);
            assert_eq!(code, 0, "{name}: {out}{err}");
            assert!(!out.contains("SD502"), "{name}: {out}");

            repo.commit("again");
            let (code, out, err) = repo.run(&[command]);
            assert_eq!(code, 0, "{name}: {out}{err}");
            assert_eq!(tree_bytes(&repo.dir), new, "{name}: {out}");
            assert_eq!(status(&repo), "", "{name}");
        }
    }
}

/// The overlay `v093-pins/` (`make.sh v093-pins`): the fixture `v093` with a
/// summary, `system.md`, 5 decisions and 4 research notes, all written and
/// pinned by the real binary 0.9.3. The text of the documents has the link
/// forms that the link reader of `check` finds and the function of 0.9.3 does
/// not: a footnote definition, `](` in a code span and in a code block, a
/// reference definition in a block quote, and an escaped `\[a\](b)`.
fn pins_project() -> Repo {
    Repo::from_fixture("v093", &["v093-pins"])
}

/// The block `rests-on` of each roll-up document: the lines from the key to the
/// end of the front matter.
fn pin_blocks(repo: &Repo) -> Vec<String> {
    ["docs/summaries/tank.md", "docs/system.md"]
        .iter()
        .map(|path| {
            let text = repo.read(path);
            let from = text.find("rests-on:").unwrap();
            let to = from + text[from..].find("\n---\n").unwrap();
            text[from..to].to_string()
        })
        .collect()
}

/// A fixture that a person edits needs a new run of `make.sh`. The record shows
/// that `check` of 0.9.3 passed with no finding on the tree with its pins.
#[test]
fn the_pins_fixture_is_the_bytes_that_0_9_3_wrote() {
    let path = fixture_dir("recorded").join("v093-pins.txt");
    let record = std::fs::read_to_string(path).unwrap();
    let head = format!("# case v093-pins, recorded with spec-dna {OLD}");
    assert!(record.starts_with(&head), "{record}");
    assert!(record.contains("\nexit 0\n"), "{record}");
    assert!(!record.contains("\nfinding "), "{record}");
    let want: BTreeSet<String> = record
        .lines()
        .filter_map(|l| l.strip_prefix("file "))
        .map(str::to_string)
        .collect();
    let got: BTreeSet<String> = pins_project()
        .git_out(&["ls-files", "-s"])
        .lines()
        .map(|l| {
            let (meta, path) = l.split_once('\t').unwrap();
            format!("{} {path}", meta.split(' ').nth(1).unwrap())
        })
        .collect();
    assert_eq!(
        got, want,
        "run tests/fixtures/upgrade/make.sh v093-pins again"
    );
    // The pins are in the files: 9 for the summary, 4 for `system.md`.
    let blocks = pin_blocks(&pins_project());
    assert_eq!(blocks[0].lines().filter(|l| l.contains('@')).count(), 9);
    assert_eq!(blocks[1].lines().filter(|l| l.contains('@')).count(), 4);
}

/// Rule 20 of the change `existing-projects`: a pin that 0.9.3 wrote is true in
/// 0.10.0 when the text does not change. `check` gives no SD641 (a stale pin),
/// no SD645 (a repin) and no SD647 (a changed note), and `refresh` writes the
/// same pins. "0 errors" alone is no proof: SD647 is a warning.
#[test]
fn a_pin_that_0_9_3_wrote_stays_true_after_the_upgrade() {
    let repo = pins_project();
    repo.git(&["switch", "-q", "-c", "up"]);
    let blocks = pin_blocks(&repo);
    let (code, out, err) = repo.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    repo.commit("upgrade");
    assert_eq!(pin_blocks(&repo), blocks, "upgrade changed a pin");

    let (code, out, err) = repo.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    for code in ["SD641", "SD642", "SD643", "SD645", "SD647"] {
        assert!(!out.contains(code), "{code}: {out}");
    }
    assert!(out.contains("0 errors and 0 warnings"), "{out}");

    // A command that writes the pins again gives the same bytes.
    let before = tree_bytes(&repo.dir);
    for args in [
        &["refresh", "summaries/tank", "--holds"][..],
        &["refresh", "system", "--holds"],
        &["refresh", "summaries/tank"],
        &["refresh", "system"],
        &["refresh", "--all"],
    ] {
        let (code, out, err) = repo.run(args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        assert_eq!(pin_blocks(&repo), blocks, "{args:?}: {out}");
        assert_eq!(tree_bytes(&repo.dir), before, "{args:?}: {out}");
    }
    assert_eq!(status(&repo), "", "refresh changed a file");
}

/// A known limit, not a promise. A pin stores the text as 0.9.3 found its link
/// destinations, and 0.9.3 did not remove the destination of a reference
/// definition inside a block quote. `mv` of 0.10.0 rewrites such a definition.
/// So when a file moves that a pinned document links to in this form, the pin
/// of that document is stale, `mv` names the roll-up documents, and `check`
/// gives SD641. 0.9.3 `mv` did not rewrite those links, so this state is new,
/// and no old promise breaks. Do not change this test to make it pass: if the
/// limit is removed, write a new rule first.
#[test]
fn a_move_that_rewrites_a_definition_in_a_block_quote_makes_the_pin_stale() {
    let repo = pins_project();
    repo.git(&["switch", "-q", "-c", "up"]);
    let (code, out, err) = repo.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    repo.commit("upgrade");
    let (code, out, err) = repo.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");

    let quoted = "docs/decisions/tank/0005-quote-ref.md";
    assert!(
        repo.read(quoted)
            .contains("> [drip]: ../0001-drip-first.md")
    );
    let (code, out, err) = repo.run(&[
        "mv",
        "docs/decisions/0001-drip-first.md",
        "docs/decisions/0001-drip-order.md",
    ]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("summaries/tank"), "{out}");
    assert!(
        repo.read(quoted)
            .contains("> [drip]: ../0001-drip-order.md"),
        "mv did not rewrite the definition"
    );

    let (code, out, err) = repo.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}{err}");
    let line = out
        .lines()
        .find(|l| l.contains("SD641") && l.contains("decisions/tank/0005-quote-ref"))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(line.contains("docs/summaries/tank.md"), "{line}");
    // The decision that moved keeps its pin: its own text did not change.
    assert!(
        !out.lines()
            .any(|l| l.contains("SD641") && l.contains("pin `decisions/0001")),
        "{out}"
    );
}
