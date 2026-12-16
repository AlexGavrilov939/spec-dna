//! Integration tests of `spec-dna approve <slug> intent|spec|plan` (owner
//! review of 0.7.0, item 2). The command sets the `status` line of one
//! artifact and commits that file alone, so the commit is an approval commit
//! of the branch rule (ADR 0012, D11).
//!
//! Each fixture is a temporary git repository with example addresses only.
//! The command makes a real commit, so each run hides the git configuration
//! of the machine (no signing, no global e-mail) and sets the author.

mod common;

use common::*;

const APPROVER: &str = "approver@example.com";
const AGENT: &str = "agent@example.com";
const STRANGER: &str = "intruder@example.com";

const INTENT: &str = "docs/intent/valve-timeout/intent.md";
const SPEC: &str = "docs/intent/valve-timeout/spec.md";
const PLAN: &str = "docs/intent/valve-timeout/plan.md";
const CODE: &str = "src/valves.py";
const TEST: &str = "tests/test_valves.py";
const REQ: &str = "docs/requirements/valves.md";

const VALVES: &str = "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **overflow**: When a bed overflows, the controller SHALL close the valve of that bed.\n";
const CODE_OLD: &str = "def close_valve(bed):\n    bed.valve_open = False\n";
const CODE_NEW: &str = "def close_valve(bed):\n    bed.valve_open = False\n\n\ndef on_sensor_timeout(bed):\n    close_valve(bed)\n";
const TEST_OLD: &str = "# covers: requirements/valves#overflow\ndef test_overflow():\n    ...\n";
const TEST_NEW: &str = "# covers: requirements/valves#overflow\ndef test_overflow():\n    ...\n\n\n# covers: requirements/valves#sensor-timeout\ndef test_sensor_timeout():\n    ...\n";
const ADD: &str = "- ADD requirements/valves#sensor-timeout: When a sensor gives no value for 60 seconds, the controller SHALL close the valve of its bed.";

fn config(change: &str) -> String {
    format!(
        "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\n{change}\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\n"
    )
}

fn branch_keys(approvers: &[&str]) -> String {
    let list: Vec<String> = approvers.iter().map(|a| format!("\"{a}\"")).collect();
    format!("approval = \"branch\"\napprovers = [{}]\n", list.join(", "))
}

fn intent_with(front: &str) -> String {
    format!(
        "---\n{front}---\n# Valve timeout\n\n## Intent\n\nClose the valve when a sensor times out.\n\n## Why now\n\nA valve stayed open.\n\n## Out of scope\n\n- An alarm.\n"
    )
}

fn intent(status: &str, class: &str) -> String {
    intent_with(&format!("status: {status}\nclass: {class}\n"))
}

fn spec(status: &str) -> String {
    format!(
        "---\nstatus: {status}\n---\n# Valve timeout\n\n## Delta\n\n{ADD}\n\n## Interfaces\n\nNone.\n\n## Decisions\n\nNone.\n\n## Concerns\n\n- [x] A slow sensor. Resolution: 60 seconds.\n\n## Open questions\n\n- [x] Does the valve reopen? Answer: no.\n"
    )
}

fn plan(status: &str) -> String {
    format!(
        "---\nstatus: {status}\n---\n# Valve timeout\n\n## Files\n\n- `{CODE}`\n- `{TEST}`\n\n## Order\n\n- [x] t1: Close the valve. Files: `src/valves.py`. Verify: the test passes.\n\n## Risks\n\n- A slow sensor.\n\n## Proof\n\nThe test covers `requirements/valves#sensor-timeout`.\n"
    )
}

/// The base commit on `main`, `origin/HEAD` on it, and the branch `feature`.
/// The repository keeps no signing and no global configuration.
fn start(change: &str) -> Repo {
    let r = Repo::with_config(&config(change));
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write("src/other.py", "y = 1\n");
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.git(&["config", "commit.gpgsign", "false"]);
    r.git(&["config", "user.name", "Test"]);
    r.git(&["config", "user.email", "test@example.org"]);
    r
}

fn start_branch() -> Repo {
    start(&branch_keys(&[APPROVER]))
}

/// Writes the files and commits them with the author e-mail `who`.
fn step(r: &Repo, who: &str, msg: &str, files: &[(&str, &str)]) {
    for (p, t) in files {
        r.write(p, t);
    }
    r.commit_as(msg, who);
}

/// Runs `spec-dna approve ...` as the person `who`. The environment hides the
/// git configuration of the machine.
fn approve(r: &Repo, who: &str, args: &[&str]) -> (i32, String, String) {
    let mut a = vec!["approve"];
    a.extend_from_slice(args);
    let home = r.dir.to_string_lossy().into_owned();
    r.run_env(
        &a,
        &[
            ("GIT_AUTHOR_EMAIL", who),
            ("GIT_AUTHOR_NAME", "Test"),
            ("GIT_COMMITTER_EMAIL", "committer@example.test"),
            ("GIT_COMMITTER_NAME", "Test"),
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_NOSYSTEM", "1"),
            ("HOME", &home),
        ],
        &["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"],
    )
}

fn head(r: &Repo) -> String {
    r.git_out(&["rev-parse", "HEAD"])
}

/// The paths of the last commit.
fn last_paths(r: &Repo) -> Vec<String> {
    r.git_out(&["show", "--name-only", "--format=", "HEAD"])
        .lines()
        .map(str::to_string)
        .collect()
}

/// A higher-risk change with a draft intent (the agent wrote it).
fn with_draft_intent() -> Repo {
    let r = start_branch();
    step(
        &r,
        AGENT,
        "intent draft",
        &[(INTENT, &intent("draft", "higher-risk"))],
    );
    r
}

#[test]
fn approve_sets_the_status_and_commits_it_alone() {
    let r = with_draft_intent();
    let before = head(&r);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
    let short = &head(&r)[..12];
    assert!(
        out.contains(&format!("approved {INTENT} in {short} (author {APPROVER})")),
        "{out}"
    );
    assert_eq!(r.read(INTENT), intent("accepted", "higher-risk"));
    assert_eq!(last_paths(&r), [INTENT]);
    assert_eq!(
        r.git_out(&["log", "-1", "--format=%s"]),
        "docs: approve the intent of valve-timeout"
    );
    assert_eq!(r.git_out(&["log", "-1", "--format=%ae"]), APPROVER);
    assert_eq!(
        r.git_out(&["rev-list", "--count", &format!("{before}..HEAD")]),
        "1"
    );
    // The commit changes one line.
    assert_eq!(
        r.git_out(&["diff", "--numstat", "HEAD~1", "HEAD"]),
        format!("1\t1\t{INTENT}")
    );
    assert!(r.git_out(&["status", "--porcelain"]).is_empty());
}

#[test]
fn approve_commit_clears_sd910_in_branch_mode() {
    let r = start_branch();
    step(
        &r,
        AGENT,
        "intent draft",
        &[(INTENT, &intent("draft", "higher-risk"))],
    );
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
    step(&r, AGENT, "spec draft", &[(SPEC, &spec("draft"))]);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "spec"]);
    assert_eq!(code, 0, "{out}{err}");
    step(&r, AGENT, "plan draft", &[(PLAN, &plan("draft"))]);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "plan"]);
    assert_eq!(code, 0, "{out}{err}");
    step(&r, AGENT, "code", &[(CODE, CODE_NEW), (TEST, TEST_NEW)]);
    let (code, out, err) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD910"), "{out}");
    // The 3 commits are approval commits of the approver.
    let (_, json, _) = r.run(&["check", "--json"]);
    assert_eq!(
        json.matches(&format!("\"author\":\"{APPROVER}\"")).count(),
        3,
        "{json}"
    );
}

#[test]
fn approve_keeps_other_staged_changes_out_of_the_commit() {
    let r = with_draft_intent();
    r.write("src/other.py", "y = 2\n");
    r.git(&["add", "src/other.py"]);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(last_paths(&r), [INTENT]);
    assert_eq!(
        r.git_out(&["diff", "--cached", "--name-only"]),
        "src/other.py"
    );
}

#[test]
fn approve_keeps_a_crlf_line_end_and_a_quoted_value() {
    let r = start_branch();
    let text = intent_with("status: \"draft\"  # the owner decides\nclass: higher-risk\n")
        .replace('\n', "\r\n");
    r.git(&["config", "core.autocrlf", "false"]);
    step(&r, AGENT, "intent draft", &[(INTENT, &text)]);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
    let want = text.replacen("\"draft\"", "\"accepted\"", 1);
    assert_eq!(r.read(INTENT), want);
    // A single-quoted value keeps its form.
    let r = start_branch();
    let text = intent_with("status: 'draft'\nclass: routine\n");
    step(&r, AGENT, "intent draft", &[(INTENT, &text)]);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read(INTENT), text.replacen("'draft'", "'accepted'", 1));
}

#[test]
fn approve_refuses_a_file_with_uncommitted_edits() {
    let msg = format!(
        "commit the text of `{INTENT}` first; an approval commit changes the `status` line alone"
    );
    // An edit in the working tree.
    let r = with_draft_intent();
    r.write(
        INTENT,
        &format!("{}\nAn extra line.\n", intent("draft", "higher-risk")),
    );
    let before = head(&r);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains(&msg), "{err}");
    assert_eq!(head(&r), before);
    // An edit in the index.
    r.git(&["add", INTENT]);
    r.write(INTENT, &intent("draft", "higher-risk"));
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains(&msg), "{err}");
    assert_eq!(head(&r), before);
    // A file that git does not track.
    let r = start_branch();
    r.write(INTENT, &intent("draft", "higher-risk"));
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains(&msg), "{err}");
}

#[test]
fn approve_refuses_an_author_outside_approvers() {
    let r = with_draft_intent();
    let before = head(&r);
    let (code, out, err) = approve(&r, STRANGER, &["valve-timeout", "intent"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains(&format!(
            "`{STRANGER}` is not in `[change] approvers`, so the commit gives no approval"
        )),
        "{err}"
    );
    assert_eq!(head(&r), before);
    assert_eq!(r.read(INTENT), intent("draft", "higher-risk"));
    // The compare ignores the case.
    let (code, out, err) = approve(&r, "Approver@Example.com", &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
    // With `approval = "base"`, the merge is the approval: no check of the author.
    let r = start("approval = \"base\"\n");
    step(
        &r,
        AGENT,
        "intent draft",
        &[(INTENT, &intent("draft", "higher-risk"))],
    );
    let (code, out, err) = approve(&r, STRANGER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn approve_refuses_a_plan_before_its_spec() {
    // A higher-risk plan needs an approved spec.
    let r = with_draft_intent();
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
    step(
        &r,
        AGENT,
        "spec and plan",
        &[(SPEC, &spec("draft")), (PLAN, &plan("draft"))],
    );
    let before = head(&r);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "plan"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("spec"), "the message names the spec: {err}");
    assert_eq!(head(&r), before);
    // A spec needs an accepted intent.
    let r = with_draft_intent();
    step(&r, AGENT, "spec", &[(SPEC, &spec("draft"))]);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "spec"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("intent"), "{err}");
    // A routine plan needs an accepted intent only.
    let r = start_branch();
    step(
        &r,
        AGENT,
        "routine",
        &[
            (INTENT, &intent("draft", "routine")),
            (PLAN, &plan("draft")),
        ],
    );
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "plan"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("intent"), "{err}");
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "plan"]);
    assert_eq!(code, 0, "a routine plan needs no spec: {out}{err}");
}

#[test]
fn approve_refuses_an_intent_with_no_class() {
    let r = start_branch();
    step(
        &r,
        AGENT,
        "intent draft",
        &[(INTENT, &intent_with("status: draft\n"))],
    );
    let before = head(&r);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("set the class in a commit of its own first"),
        "{err}"
    );
    assert_eq!(head(&r), before);
    // A status that is not `draft` stops too.
    let r = start_branch();
    step(
        &r,
        AGENT,
        "closed",
        &[(INTENT, &intent("closed", "routine"))],
    );
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 1, "{out}{err}");
}

#[test]
fn approve_refuses_an_approved_artifact_and_makes_no_commit() {
    let r = start_branch();
    step(
        &r,
        APPROVER,
        "intent",
        &[(INTENT, &intent("accepted", "higher-risk"))],
    );
    let before = head(&r);
    for json in [false, true] {
        let mut args = vec!["valve-timeout", "intent"];
        if json {
            args.push("--json");
        }
        let (code, out, err) = approve(&r, APPROVER, &args);
        assert_eq!(code, 1, "{out}{err}");
        assert!(out.is_empty(), "{out}");
        for part in [
            "no approval commit was made",
            "already has the status `accepted`",
            "branch `feature`",
            "spec-dna next valve-timeout",
            "SD910",
            "status: draft",
        ] {
            assert!(err.contains(part), "{part}: {err}");
        }
    }
    assert_eq!(head(&r), before, "no commit");
}

#[test]
fn approve_refuses_a_detached_head_before_any_write() {
    let r = with_draft_intent();
    r.git(&["checkout", "-q", "--detach"]);
    let before = head(&r);
    for slug in ["valve-timeout", "no-such-change"] {
        let (code, out, err) = approve(&r, APPROVER, &[slug, "intent"]);
        assert_eq!(code, 1, "{out}{err}");
        assert!(err.contains("HEAD is detached"), "{err}");
        assert!(err.contains("git switch"), "{err}");
    }
    assert_eq!(head(&r), before);
    assert_eq!(r.read(INTENT), intent("draft", "higher-risk"));
}

#[test]
fn approve_names_the_checkout_when_the_change_is_not_there() {
    let r = start_branch();
    for slug in ["no-such-change", "valve-timeout"] {
        let (code, out, err) = approve(&r, APPROVER, &[slug, "intent"]);
        assert_eq!(code, 5, "{out}{err}");
        assert!(err.contains("branch `feature`"), "{err}");
        assert!(err.contains("checkout"), "{err}");
    }
}

#[test]
fn approve_names_the_branch_of_its_commit() {
    let r = with_draft_intent();
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("on branch `feature`"), "{out}");
}

#[test]
fn approve_takes_no_base_for_an_artifact() {
    let r = with_draft_intent();
    let before = head(&r);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent", "--base", "main"]);
    assert_eq!(code, 2, "{out}{err}");
    assert_eq!(head(&r), before);
}

/// Writes the hook `name` of the repository with the body `body`.
#[cfg(unix)]
fn hook(r: &Repo, name: &str, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    let path = r.dir.join(".git/hooks").join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A hook can take the commit away while git ends with success.
#[cfg(unix)]
#[test]
fn approve_names_the_checkout_when_git_made_no_commit() {
    let r = with_draft_intent();
    hook(&r, "post-commit", "git reset -q --soft HEAD~1");
    let before = head(&r);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 1, "{out}{err}");
    let folder = r.dir.file_name().unwrap().to_string_lossy();
    for part in [
        "no approval commit was made",
        "made no commit",
        "branch `feature`",
        folder.as_ref(),
        &format!(
            "spec-dna restored `{INTENT}` in the index and in the working tree to the text of `HEAD`"
        ),
    ] {
        assert!(err.contains(part), "{part}: {err}");
    }
    assert_eq!(head(&r), before);
    // The command restored the index too: `git diff --cached --quiet` exits with 0.
    r.git(&["diff", "--cached", "--quiet"]);
    std::fs::remove_file(r.dir.join(".git/hooks/post-commit")).unwrap();
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[cfg(unix)]
#[test]
fn approve_shows_the_output_of_a_hook() {
    let r = with_draft_intent();
    hook(
        &r,
        "pre-commit",
        "echo QUESTION-OF-THE-HOOK\necho NOTE-OF-THE-HOOK >&2",
    );
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        err.contains(&format!("spec-dna: committing `{INTENT}`")),
        "{err}"
    );
    assert!(err.contains("waits for input"), "{err}");
    assert!(err.contains("QUESTION-OF-THE-HOOK"), "{err}");
    assert!(err.contains("NOTE-OF-THE-HOOK"), "{err}");
    assert!(!out.contains("OF-THE-HOOK"), "{out}");
}

#[cfg(unix)]
#[test]
fn approve_says_why_when_a_hook_fails_with_no_text() {
    let r = with_draft_intent();
    hook(&r, "pre-commit", "exit 1");
    let before = head(&r);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 4, "{out}{err}");
    for part in [
        "no approval commit was made",
        "git commit failed (exit status: 1)",
        "hooks",
    ] {
        assert!(err.contains(part), "{part}: {err}");
    }
    assert!(!err.contains("commit.gpgsign"), "{err}");
    assert_eq!(head(&r), before);
    assert_eq!(r.read(INTENT), intent("draft", "higher-risk"));
    assert!(r.git_out(&["status", "--porcelain"]).is_empty());
}

#[cfg(unix)]
#[test]
fn approve_names_the_signing_when_the_commit_fails_with_signing_on() {
    let r = with_draft_intent();
    r.git(&["config", "commit.gpgsign", "true"]);
    r.git(&["config", "gpg.program", "false"]);
    let before = head(&r);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 4, "{out}{err}");
    assert!(err.contains("commit.gpgsign"), "{err}");
    assert!(err.contains("GPG_TTY"), "{err}");
    assert_eq!(head(&r), before);
}

#[cfg(unix)]
#[test]
fn approve_refuses_a_commit_that_a_hook_changed() {
    let r = with_draft_intent();
    hook(
        &r,
        "pre-commit",
        &format!("echo 'added by the hook' >> {INTENT}\ngit add {INTENT}"),
    );
    let before = head(&r);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.is_empty(), "{out}");
    for part in [
        "gives no approval",
        "a commit hook changed it",
        "git reset --soft HEAD~1",
        "git restore --staged --worktree --source=HEAD",
    ] {
        assert!(err.contains(part), "{part}: {err}");
    }
    assert_ne!(head(&r), before, "the commit stays for the person to read");
}

#[test]
fn approve_starts_again_after_a_run_that_was_ended() {
    // An ended run leaves its edit in the working tree, with no commit.
    let r = with_draft_intent();
    r.write(INTENT, &intent("accepted", "higher-risk"));
    let before = head(&r);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        err.contains("an earlier `approve` that made no commit"),
        "{err}"
    );
    assert_ne!(head(&r), before);
    assert_eq!(last_paths(&r), [INTENT]);
    assert!(r.git_out(&["status", "--porcelain"]).is_empty());
    // Guard: one more edit is no leftover.
    let r = with_draft_intent();
    r.write(
        INTENT,
        &format!("{}\nAn extra line.\n", intent("accepted", "higher-risk")),
    );
    let before = head(&r);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("commit the text of"), "{err}");
    assert_eq!(head(&r), before);
    // Guard: the same edit in the index is no leftover.
    let r = with_draft_intent();
    r.write(INTENT, &intent("accepted", "higher-risk"));
    r.git(&["add", INTENT]);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("commit the text of"), "{err}");
}

/// Checks the file out again, so that it has the line ends and the filters of
/// the configuration of now.
fn check_out_again(r: &Repo, path: &str) {
    std::fs::remove_file(r.dir.join(path)).unwrap();
    r.git(&["checkout", "-q", "--", path]);
}

#[test]
fn approve_starts_again_when_git_converts_the_line_ends() {
    let r = with_draft_intent();
    r.git(&["config", "core.autocrlf", "true"]);
    check_out_again(&r, INTENT);
    assert!(r.read(INTENT).contains("\r\n"));
    r.write(
        INTENT,
        &r.read(INTENT)
            .replacen("status: draft", "status: accepted", 1),
    );
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.git_out(&["status", "--porcelain"]).is_empty(), "{err}");
}

#[test]
fn approve_accepts_its_commit_of_a_file_with_a_git_filter() {
    let r = start_branch();
    let text = format!("{}\n<!-- $Id$ -->\n", intent("draft", "higher-risk"));
    step(
        &r,
        AGENT,
        "intent draft",
        &[(".gitattributes", "*.md ident\n"), (INTENT, &text)],
    );
    check_out_again(&r, INTENT);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(last_paths(&r), [INTENT]);
}

#[test]
fn approve_keeps_an_edit_of_a_person_when_it_refuses() {
    // The edit looks like the leftover, but the author is no approver.
    let r = with_draft_intent();
    r.write(INTENT, &intent("accepted", "higher-risk"));
    let (code, out, err) = approve(&r, STRANGER, &["valve-timeout", "intent"]);
    assert_eq!(code, 1, "{out}{err}");
    assert_eq!(r.read(INTENT), intent("accepted", "higher-risk"));
    // New line ends are an edit of their own, not the leftover.
    let r = with_draft_intent();
    r.git(&["config", "core.autocrlf", "false"]);
    let crlf = intent("accepted", "higher-risk").replace('\n', "\r\n");
    r.write(INTENT, &crlf);
    let before = head(&r);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("commit the text of"), "{err}");
    assert_eq!(r.read(INTENT), crlf);
    assert_eq!(head(&r), before);
}

#[cfg(unix)]
#[test]
fn approve_says_what_to_do_when_a_hook_adds_a_commit() {
    let r = with_draft_intent();
    hook(
        &r,
        "post-commit",
        "git -c core.hooksPath=/dev/null commit -q --allow-empty -m extra",
    );
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("spec-dna check"), "{err}");
    assert!(err.contains("fix the hook"), "{err}");
    // A commit exists, so the message does not say that none was made.
    assert!(err.contains("the approval is not confirmed"), "{err}");
    assert!(!err.contains("no approval commit was made"), "{err}");
}

#[cfg(unix)]
#[test]
fn approve_restores_the_file_when_the_commit_fails() {
    use std::os::unix::fs::PermissionsExt;
    let r = with_draft_intent();
    let hook = r.dir.join(".git/hooks/commit-msg");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(
        &hook,
        "#!/bin/sh\necho 'the message is not allowed' >&2\nexit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let before = head(&r);
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 4, "{out}{err}");
    assert!(err.contains("the message is not allowed"), "{err}");
    assert_eq!(head(&r), before);
    assert_eq!(r.read(INTENT), intent("draft", "higher-risk"));
    assert!(r.git_out(&["status", "--porcelain"]).is_empty());
}

#[test]
fn approve_unknown_slug_exits_5() {
    let r = start_branch();
    let (code, out, err) = approve(&r, APPROVER, &["no-such-change", "intent"]);
    assert_eq!(code, 5, "{out}{err}");
    // A folder with no file of the artifact exits 5 too.
    let r = with_draft_intent();
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "spec"]);
    assert_eq!(code, 5, "{out}{err}");
    assert!(err.contains("spec.md"), "{err}");
}

#[test]
fn approve_unknown_artifact_exits_2() {
    let r = with_draft_intent();
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "wheel"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("`wheel` is not an artifact"), "{err}");
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("approve"), "{err}");
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent", "--nope"]);
    assert_eq!(code, 2, "{out}{err}");
}

#[test]
fn a_usage_error_of_approve_says_that_no_approval_was_made() {
    let r = with_draft_intent();
    let before = head(&r);
    for args in [
        vec!["valve-timeout"],
        vec!["valve-timeout", "wheel"],
        vec!["a/b", "intent"],
        vec!["valve-timeout", "intent", "--nope"],
        vec!["valve-timeout", "intent", "--base", "main"],
    ] {
        let (code, out, err) = approve(&r, APPROVER, &args);
        assert_eq!(code, 2, "{args:?}: {out}{err}");
        assert!(
            err.contains("no approval commit was made"),
            "{args:?}: {err}"
        );
    }
    assert_eq!(head(&r), before);
}

/// Runs the binary with `args` as they are: no word is added in front.
fn raw(dir: &std::path::Path, args: &[&str]) -> (i32, String) {
    let out = std::process::Command::new(BIN)
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CEILING_DIRECTORIES", dir.parent().unwrap())
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn each_error_of_approve_says_that_no_approval_was_made() {
    let r = with_draft_intent();
    let before = head(&r);
    // A global option can stand before the command.
    for args in [
        &["--json", "approve", "valve-timeout", "wheel"][..],
        &["--base", "main", "approve", "valve-timeout", "intent"][..],
        &["--nope", "approve", "valve-timeout", "intent"][..],
        &[
            "--base",
            "nosuchrev",
            "approve",
            "valve-timeout",
            "acceptance",
        ][..],
    ] {
        let (code, err) = raw(&r.dir, args);
        assert!(code != 0, "{args:?}: {err}");
        assert_eq!(
            err.matches("no approval commit was made").count(),
            1,
            "{args:?}: {err}"
        );
    }
    assert_eq!(head(&r), before);
    // Outside a git working tree, the command ends before it reads a change.
    let dir = std::env::temp_dir().join(format!("spec-dna-no-tree-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (code, err) = raw(&dir, &["approve", "valve-timeout", "intent"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(code != 0, "{err}");
    assert!(err.contains("no approval commit was made"), "{err}");
    // Another command does not say it, also with the word as its argument.
    for args in [&["next", "--nope"][..], &["show", "approve", "--nope"][..]] {
        let (code, err) = raw(&r.dir, args);
        assert_eq!(code, 2, "{err}");
        assert!(!err.contains("approval commit"), "{args:?}: {err}");
    }
}

#[test]
fn approve_json_shape() {
    let r = with_draft_intent();
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    let sha = head(&r);
    assert_eq!(
        out.trim_end(),
        format!(
            "{{\"slug\":\"valve-timeout\",\"artifact\":\"intent\",\"path\":\"{INTENT}\",\"status\":\"accepted\",\"commit\":\"{sha}\",\"author\":\"{APPROVER}\"}}"
        )
    );
}

#[test]
fn approve_stops_on_a_pin_of_another_version() {
    let r = with_draft_intent();
    let cfg = r.read("spec-dna.toml").replacen(VERSION, "0.0.1", 1);
    r.write("spec-dna.toml", &cfg);
    r.commit("pin");
    let (code, out, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
    assert_eq!(code, 3, "{out}{err}");
}

/// `approve` writes the status line of an artifact, and the list of a record,
/// with the text of `HEAD` as a base. A tracked link at the path, to a file
/// outside the repository or to nothing, must give a refusal that names the
/// link, with no commit, no change in the tree and nothing outside.
#[cfg(unix)]
mod links {
    use super::*;
    use common::outside::Outside;

    fn refused_for_a_link(victim: Option<&str>, path: &str) {
        let r = start_branch();
        step(
            &r,
            AGENT,
            "intent draft",
            &[(INTENT, &intent("draft", "higher-risk"))],
        );
        let out = Outside::new(victim);
        // The link takes the place of the file, in a commit of its own.
        std::fs::remove_file(r.dir.join(path)).unwrap();
        out.link_file(&r.dir.join(path));
        r.commit_as("link", AGENT);
        let before = head(&r);
        let status = r.git_out(&["status", "--porcelain"]);
        let (code, o, err) = approve(&r, APPROVER, &["valve-timeout", "intent"]);
        assert!(err.contains("no approval commit was made"), "{o}{err}");
        // A link that points to nothing stops the read of the change first.
        // A link to a file stops at the check of the path.
        if victim.is_some() {
            assert_eq!(code, 1, "{o}{err}");
            assert!(
                err.contains(&format!("`{path}` is, or goes through, the symbolic link"))
                    && err.contains(
                        "approve does not write or move through a link, so nothing changed"
                    ),
                "{err}"
            );
        } else {
            assert!(code != 0, "{o}{err}");
        }
        assert_eq!(head(&r), before, "no commit");
        assert_eq!(r.git_out(&["status", "--porcelain"]), status);
        assert!(
            std::fs::symlink_metadata(r.dir.join(path))
                .unwrap()
                .file_type()
                .is_symlink(),
            "the link stays"
        );
        out.assert_untouched("approve");
    }

    #[test]
    fn approve_does_not_write_through_a_link_to_a_file() {
        refused_for_a_link(Some(&intent("draft", "higher-risk")), INTENT);
    }

    #[test]
    fn approve_does_not_write_through_a_link_that_points_to_nothing() {
        refused_for_a_link(None, INTENT);
    }
}
