//! Integration tests of the approval in the branch (ADR 0012, design 0.7.0,
//! D11 to D17): `[change] approval = "branch"` makes `check` walk the commits
//! of `base..HEAD`. An approval commit of an approver counts before the work
//! that it approves.
//!
//! Each fixture is a real git repository. A commit has the e-mail of its
//! author (`GIT_AUTHOR_EMAIL`), as the lab scripts of the design have it. The
//! tests use example addresses only, and they never read the git
//! configuration of the machine.
//!
//! The 5 variants of the lab model (`ok`, `late`, `stranger`, `mixed` and
//! `backdoor`) build a higher-risk change in one branch. The other tests give
//! the stops of D13, the case of D16, the cases of an approval commit, the
//! output in branch mode and the squash replays of the design.

mod common;

use common::*;

const APPROVER: &str = "approver@example.com";
const NOREPLY: &str = "1234+approver@users.noreply.github.com";
const AGENT: &str = "agent@example.com";
const STRANGER: &str = "intruder@example.com";

const DIR: &str = "docs/intent/valve-timeout";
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
    config_rules(change, "")
}

/// The configuration with more `[rules]` lines.
fn config_rules(change: &str, rules: &str) -> String {
    format!(
        "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\n{change}\n[rules]\nSD608 = \"off\"\n{rules}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\n"
    )
}

/// The keys of `[change]` that turn the branch rule on.
fn branch_keys(approvers: &[&str]) -> String {
    let list: Vec<String> = approvers.iter().map(|a| format!("\"{a}\"")).collect();
    format!("approval = \"branch\"\napprovers = [{}]\n", list.join(", "))
}

fn intent(status: &str, class: &str) -> String {
    format!(
        "---\nstatus: {status}\nclass: {class}\n---\n# Valve timeout\n\n## Intent\n\nClose the valve when a sensor times out.\n\n## Why now\n\nA valve stayed open.\n\n## Out of scope\n\n- An alarm.\n"
    )
}

fn spec(status: &str) -> String {
    format!(
        "---\nstatus: {status}\n---\n# Valve timeout\n\n## Delta\n\n{ADD}\n\n## Interfaces\n\nNone.\n\n## Decisions\n\nNone.\n\n## Concerns\n\n- [x] A slow sensor. Resolution: 60 seconds.\n\n## Open questions\n\n- [x] Does the valve reopen? Answer: no.\n"
    )
}

fn plan(status: &str, files: &[&str]) -> String {
    let items: Vec<String> = files.iter().map(|f| format!("- `{f}`")).collect();
    format!(
        "---\nstatus: {status}\n---\n# Valve timeout\n\n## Files\n\n{}\n\n## Order\n\n- [x] t1: Close the valve. Files: `src/valves.py`. Verify: the test passes.\n\n## Risks\n\n- A slow sensor.\n\n## Proof\n\nThe test covers `requirements/valves#sensor-timeout`.\n",
        items.join("\n")
    )
}

const FILES: [&str; 2] = [CODE, TEST];

/// The base commit on `main`, `origin/HEAD` on it, and the branch `feature`.
fn start(change: &str) -> Repo {
    let r = Repo::with_config(&config(change));
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write("src/other.py", "y = 1\n");
    r.write("README.md", "# Valves\n");
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r
}

/// The default fixture: one approver.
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

fn step_intent_draft(r: &Repo) {
    step(
        r,
        AGENT,
        "intent draft",
        &[(INTENT, &intent("draft", "higher-risk"))],
    );
}
fn step_intent_approved(r: &Repo, who: &str) {
    step(
        r,
        who,
        "approve intent",
        &[(INTENT, &intent("accepted", "higher-risk"))],
    );
}
fn step_spec_draft(r: &Repo) {
    step(r, AGENT, "spec draft", &[(SPEC, &spec("draft"))]);
}
fn step_spec_approved(r: &Repo, who: &str) {
    step(r, who, "approve spec", &[(SPEC, &spec("approved"))]);
}
fn step_plan_draft(r: &Repo) {
    step(r, AGENT, "plan draft", &[(PLAN, &plan("draft", &FILES))]);
}
fn step_plan_approved(r: &Repo, who: &str) {
    step(r, who, "approve plan", &[(PLAN, &plan("approved", &FILES))]);
}
fn step_code(r: &Repo) {
    step(r, AGENT, "code", &[(CODE, CODE_NEW), (TEST, TEST_NEW)]);
}

/// The commits of the lab variant `ok` up to and including the approval of the
/// spec (4 commits).
fn first_four(r: &Repo) {
    step_intent_draft(r);
    step_intent_approved(r, APPROVER);
    step_spec_draft(r);
    step_spec_approved(r, APPROVER);
}

/// The 7 commits of the lab variant `ok`: a higher-risk change in one branch.
fn ok_flow(r: &Repo) {
    first_four(r);
    step_plan_draft(r);
    step_plan_approved(r, APPROVER);
    step_code(r);
}

/// The variants of the lab model.
fn lab(variant: &str) -> Repo {
    let r = start_branch();
    let who = if variant == "stranger" {
        STRANGER
    } else {
        APPROVER
    };
    step_intent_draft(&r);
    if variant == "mixed" {
        // The approval commit of the intent also edits the text.
        let text = format!("{}\nAn extra line.\n", intent("accepted", "higher-risk"));
        step(&r, who, "approve intent", &[(INTENT, &text)]);
    } else {
        step_intent_approved(&r, who);
    }
    step_spec_draft(&r);
    step_spec_approved(&r, who);
    step_plan_draft(&r);
    if variant != "late" {
        step_plan_approved(&r, who);
    }
    step_code(&r);
    if variant == "backdoor" {
        let files = ["src/valves.py", "tests/test_valves.py", "src/backdoor.py"];
        step(
            &r,
            AGENT,
            "widen the scope",
            &[
                (PLAN, &plan("approved", &files)),
                ("src/backdoor.py", "x = 1\n"),
            ],
        );
    }
    if variant == "late" {
        step_plan_approved(&r, APPROVER);
    }
    r
}

/// The SD910 findings of a text output: the path and the message.
fn findings_of(out: &str) -> Vec<(String, String)> {
    out.lines()
        .filter(|l| l.contains(": error SD910 ") || l.contains(": warning SD910 "))
        .map(|l| {
            let path = l.split(':').next().unwrap().to_string();
            let msg = l.split("gate-approval-missing: ").nth(1).unwrap_or(l);
            (path, msg.to_string())
        })
        .collect()
}

/// The number after `reason ` in a message, or 0 if the message names none.
fn reason(msg: &str) -> u8 {
    let Some(rest) = msg.split("reason ").nth(1) else {
        return 0;
    };
    rest.split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// Runs `check` and returns the exit code, the text and the findings as the
/// sorted pairs (path, reason). The message of each finding names a reason.
fn check(r: &Repo) -> (i32, String, Vec<(String, u8)>) {
    let (code, out, err) = r.run(&["check"]);
    let mut v: Vec<(String, u8)> = findings_of(&out)
        .into_iter()
        .map(|(p, m)| (p, reason(&m)))
        .collect();
    v.sort();
    assert!(code == 0 || code == 1, "check stopped: {out}{err}");
    (code, out, v)
}

fn want(items: &[(&str, u8)]) -> Vec<(String, u8)> {
    let mut v: Vec<(String, u8)> = items.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    v.sort();
    v
}

fn json(r: &Repo) -> String {
    let (code, out, err) = r.run(&["check", "--json"]);
    assert!(code == 0 || code == 1, "{out}{err}");
    out
}

/// The items of the field `approvals` of `check --json`: the text between
/// the brackets.
fn approvals_field(out: &str) -> &str {
    let rest = out
        .split("\"approvals\":[")
        .nth(1)
        .unwrap_or_else(|| panic!("no `approvals` in {out}"));
    rest.split(']').next().unwrap()
}

// The 5 variants of the lab model (design 0.7.0, section 4)

#[test]
fn variant_ok_the_approvers_approve_each_artifact_before_its_successor() {
    let r = lab("ok");
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn variant_late_the_approval_of_the_plan_comes_after_the_code() {
    let r = lab("late");
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(CODE, 2), (TEST, 2)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn variant_stranger_the_approval_commits_come_from_an_author_that_is_not_an_approver() {
    let r = lab("stranger");
    let (code, out, found) = check(&r);
    // The 4 findings of the work and the 3 statuses that no approver set.
    assert_eq!(
        found,
        want(&[
            (SPEC, 3),
            (PLAN, 3),
            (CODE, 3),
            (TEST, 3),
            (INTENT, 3),
            (SPEC, 3),
            (PLAN, 3),
        ]),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
}

#[test]
fn variant_mixed_the_approval_commit_of_the_intent_also_edits_the_text() {
    let r = lab("mixed");
    let (code, out, found) = check(&r);
    // Approvals do not cascade: the spec is reported, the plan and the code
    // clear, and the intent fails the rule of the last approval.
    assert_eq!(found, want(&[(SPEC, 4), (INTENT, 4)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn variant_backdoor_a_later_commit_adds_a_path_to_files_and_creates_the_file() {
    let r = lab("backdoor");
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[("src/backdoor.py", 8)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn the_message_of_each_variant_names_its_reason_and_its_fix() {
    for (variant, n, fix) in [
        ("late", 2, "approval commit"),
        ("stranger", 3, "approvers"),
        ("mixed", 4, "`status` line"),
        ("backdoor", 8, "`Files`"),
    ] {
        let r = lab(variant);
        let (_, out, _) = check(&r);
        let found = findings_of(&out);
        assert!(!found.is_empty(), "{variant}: {out}");
        let msg = &found[0].1;
        assert!(msg.contains(&format!("reason {n}")), "{variant}: {msg}");
        assert!(msg.contains(fix), "{variant}: {msg}");
    }
}

#[test]
fn with_approval_base_the_approval_commits_do_not_count() {
    // The same branch as `ok`, with the 0.6 rule: the base tree holds no
    // approval, so the 4 items of work give SD910 with reason 1.
    let r = start("");
    ok_flow(&r);
    let (code, out, found) = check(&r);
    assert_eq!(
        found,
        want(&[(SPEC, 1), (PLAN, 1), (CODE, 1), (TEST, 1)]),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("get the approval of the earlier artifact into the base first"),
        "{out}"
    );
}

// The stops of D13

/// A new commit on `main` and the tracking ref `origin/main` on it. It is the
/// base that moved while the branch is open.
fn main_moves(r: &Repo) {
    r.git(&["checkout", "-q", "main"]);
    r.write("src/other.py", "y = 2\n");
    r.commit("main moves");
    r.git(&["update-ref", "refs/remotes/origin/main", "main"]);
    r.git(&["checkout", "-q", "feature"]);
}

#[test]
fn a_merge_of_the_base_into_the_branch_is_neutral() {
    let r = start_branch();
    first_four(&r);
    main_moves(&r);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge main", "main"]);
    step_plan_draft(&r);
    step_plan_approved(&r, APPROVER);
    step_code(&r);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
    // The 3 approval commits still count.
    assert_eq!(approvals_field(&json(&r)).matches("\"commit\"").count(), 3);
}

#[test]
fn a_merge_of_another_branch_stops_the_rule() {
    let r = start_branch();
    r.git(&["checkout", "-q", "-b", "other", "main"]);
    r.write("other.txt", "other\n");
    r.commit("other work");
    r.git(&["checkout", "-q", "feature"]);
    first_four(&r);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge other", "other"]);
    step_plan_draft(&r);
    step_plan_approved(&r, APPROVER);
    step_code(&r);
    let (code, out, found) = check(&r);
    // The branch counts no approval, so SD910 reports as in 0.6.
    assert_eq!(
        found,
        want(&[(SPEC, 6), (PLAN, 6), (CODE, 6), (TEST, 6)]),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
    assert_eq!(approvals_field(&json(&r)), "");
}

/// The test merge of a code host: a detached commit with the tip of the base
/// as its first parent and the head of the branch as its second parent.
fn test_merge(r: &Repo) {
    ok_flow(r);
    main_moves(r);
    r.git(&["checkout", "-q", "-b", "merge-ref", "main"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "test merge", "feature"]);
}

#[test]
fn the_test_merge_of_a_host_is_neutral() {
    let r = start_branch();
    test_merge(&r);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
    assert_eq!(approvals_field(&json(&r)).matches("\"commit\"").count(), 3);
}

#[test]
fn a_test_merge_that_the_base_outgrew_is_still_neutral() {
    // The base moves again after the host made the test merge. The first
    // parent of the merge commit is an old tip, which is the merge base. This
    // differs from D13 as written ("the first parent is the base tip"): the
    // rule does not turn red when the base moves under an open pull request.
    let r = start_branch();
    test_merge(&r);
    r.git(&["checkout", "-q", "main"]);
    r.write("src/other.py", "y = 3\n");
    r.commit("main moves again");
    r.git(&["update-ref", "refs/remotes/origin/main", "main"]);
    r.git(&["checkout", "-q", "merge-ref"]);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_merge_queue_commit_stops_the_rule() {
    // The queue puts the pull request on top of another queued pull request:
    // the first parent of its merge commit is not the tip of the base.
    let r = start_branch();
    ok_flow(&r);
    r.git(&["checkout", "-q", "-b", "queued", "main"]);
    r.write("queued.txt", "queued\n");
    r.commit("queued work");
    r.git(&["checkout", "-q", "-b", "queue-1", "main"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "queue entry 1", "queued"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "queue entry 2", "feature"]);
    let (code, out, found) = check(&r);
    assert_eq!(
        found,
        want(&[(SPEC, 6), (PLAN, 6), (CODE, 6), (TEST, 6)]),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
}

/// A shallow clone of the test merge, 2 commits deep: the clone has the merge
/// commit and its 2 parents, and the parents have no history.
fn shallow_test_merge() -> (Repo, Repo) {
    let src = start_branch();
    test_merge(&src);
    let dst = Repo::empty();
    shallow_clone(&src.dir, &dst.dir, 2);
    let tip = src.git_out(&["rev-parse", "main"]);
    origin_head(&dst.dir, &tip);
    (src, dst)
}

#[test]
fn a_shallow_clone_with_an_incomplete_range_stops_the_rule() {
    let (_src, dst) = shallow_test_merge();
    assert_eq!(
        dst.git_out(&["rev-parse", "--is-shallow-repository"]),
        "true"
    );
    let (code, out, found) = check(&dst);
    assert_eq!(
        found,
        want(&[(SPEC, 5), (PLAN, 5), (CODE, 5), (TEST, 5)]),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
    assert!(findings_of(&out)[0].1.contains("shallow clone"), "{out}");
}

/// A depth-1 clone of the branch of `ok_flow`, with the tip of `main` fetched
/// at depth 1: the clone has no merge base.
fn depth_one_clone() -> (Repo, Repo) {
    let src = start_branch();
    ok_flow(&src);
    let dst = Repo::empty();
    shallow_clone(&src.dir, &dst.dir, 1);
    let tip = src.git_out(&["rev-parse", "main"]);
    dst.git(&[
        "fetch",
        "-q",
        "--depth",
        "1",
        "origin",
        &format!("{tip}:refs/remotes/origin/main"),
    ]);
    origin_head(&dst.dir, &tip);
    (src, dst)
}

#[test]
fn a_shallow_clone_with_no_merge_base_gives_reason_5_for_each_change_that_needs_an_approval() {
    // The base is known and the merge base is not reachable. Less history never
    // gives a pass (D13, ADR 0012).
    let (_src, dst) = depth_one_clone();
    for args in [&["check"][..], &["check", "--base", "origin/main"][..]] {
        let (code, out, err) = dst.run(args);
        let mut found: Vec<(String, u8)> = findings_of(&out)
            .into_iter()
            .map(|(p, m)| (p, reason(&m)))
            .collect();
        found.sort();
        assert_eq!(
            found,
            want(&[(SPEC, 5), (PLAN, 5), (CODE, 5), (TEST, 5)]),
            "{args:?}: {out}{err}"
        );
        assert_eq!(code, 1, "{args:?}: {out}{err}");
        assert!(findings_of(&out)[0].1.contains("shallow clone"), "{out}");
    }
}

#[test]
fn a_shallow_clone_with_no_merge_base_and_approval_base_keeps_the_note() {
    // With `approval = "base"` the rule of 0.6.1 stays: no change check.
    let src = start("");
    ok_flow(&src);
    let dst = Repo::empty();
    shallow_clone(&src.dir, &dst.dir, 1);
    let tip = src.git_out(&["rev-parse", "main"]);
    dst.git(&[
        "fetch",
        "-q",
        "--depth",
        "1",
        "origin",
        &format!("{tip}:refs/remotes/origin/main"),
    ]);
    origin_head(&dst.dir, &tip);
    let (code, out, err) = dst.run(&["check", "--base", "origin/main"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(findings_of(&out).is_empty(), "{out}");
    assert!(err.contains("no base for the change checks"), "{err}");
    assert!(!err.contains("pass --base"), "{err}");
}

#[test]
fn an_unknown_base_gives_no_change_check_and_the_note_of_0_6_1() {
    // No `origin/HEAD` and no `--base`: the note asks for a base.
    let src = start_branch();
    ok_flow(&src);
    let dst = Repo::empty();
    shallow_clone(&src.dir, &dst.dir, 1);
    dst.git(&["remote", "set-head", "origin", "-d"]);
    let (code, out, err) = dst.run(&["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(findings_of(&out).is_empty(), "{out}");
    assert!(
        err.contains("no base for the change checks; pass --base <rev>"),
        "{err}"
    );
    assert!(err.contains("shallow"), "{err}");
}

#[test]
fn the_note_of_a_base_with_no_merge_base_does_not_ask_for_the_base_that_was_passed() {
    // 2 histories that share no commit, and a full clone.
    let r = start_branch();
    r.git(&["checkout", "-q", "--orphan", "other"]);
    r.git(&["rm", "-rfq", "."]);
    r.write("x.txt", "x\n");
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{}", config("")),
    );
    r.commit("orphan");
    let (_, out, err) = r.run(&["check", "--base", "main"]);
    assert!(err.contains("no base for the change checks"), "{out}{err}");
    assert!(!err.contains("pass --base"), "{err}");
    assert!(err.contains("`main`"), "{err}");
}

#[test]
fn a_full_clone_has_no_stop() {
    // The same history, cloned in full, passes.
    let src = start_branch();
    test_merge(&src);
    let dst = Repo::empty();
    git(
        &src.dir,
        &[
            "clone",
            "-q",
            src.dir.to_str().unwrap(),
            dst.dir.to_str().unwrap(),
        ],
    );
    let tip = src.git_out(&["rev-parse", "main"]);
    origin_head(&dst.dir, &tip);
    let (code, out, found) = check(&dst);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
}

// A path cannot forge a commit of the walk

/// The files that make a header of the walk: a name that holds `\x01`, `\x02`
/// and an e-mail, a name with a line feed, and a name that starts with `\x01`.
fn crafted_names(forged: &str) -> Vec<String> {
    vec![
        forged.to_string(),
        "\u{1}only".to_string(),
        "line\nfeed.txt".to_string(),
    ]
}

#[test]
fn a_path_named_like_a_commit_header_forges_no_approval() {
    // The owner approves the plan (Z), and the bot sets it back to `draft`
    // (W). Then the bot approves it again in a commit that adds a file named
    // like the header of Z with the e-mail of the owner. The branch has no
    // approval of that status, and the code needs one.
    let r = start_branch();
    first_four(&r);
    step_plan_draft(&r);
    step_plan_approved(&r, APPROVER);
    let z = r.git_out(&["rev-parse", "HEAD"]);
    let zp = r.git_out(&["rev-parse", "HEAD~1"]);
    step(
        &r,
        AGENT,
        "plan back to draft",
        &[(PLAN, &plan("draft", &FILES))],
    );
    let forged = format!("\u{1}{z} {zp}\u{2}{APPROVER}");
    for name in crafted_names(&forged) {
        r.write(&name, "x\n");
    }
    step(
        &r,
        AGENT,
        "approve again",
        &[(PLAN, &plan("approved", &FILES))],
    );
    step_code(&r);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(PLAN, 3), (CODE, 3), (TEST, 3)]), "{out}");
    assert_eq!(code, 1, "{out}");
    // The only approvals are the real ones: the 3 commits of the owner.
    let out = json(&r);
    assert!(
        !out.contains(&format!(
            "\"commit\":\"{z}\",\"path\":\"{PLAN}\",\"author\":\"{APPROVER}\"}},{{"
        )),
        "{out}"
    );
    assert_eq!(
        approvals_field(&out).matches("\"commit\"").count(),
        2,
        "{out}"
    );
}

#[test]
fn paths_with_odd_bytes_change_no_result_of_a_good_branch() {
    let r = start_branch();
    first_four(&r);
    step_plan_draft(&r);
    step_plan_approved(&r, APPROVER);
    let z = r.git_out(&["rev-parse", "HEAD"]);
    let forged = format!("\u{1}{z} {z}\u{2}intruder@example.com");
    for name in crafted_names(&forged) {
        r.write(&name, "x\n");
    }
    step_code(&r);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
    let out = json(&r);
    assert_eq!(
        approvals_field(&out).matches("\"commit\"").count(),
        3,
        "{out}"
    );
    assert!(!approvals_field(&out).contains("intruder"), "{out}");
}

// Work inside a merge commit

#[test]
fn code_inside_a_merge_of_the_base_comes_before_the_approval_of_the_plan() {
    // The merge of `main` also adds `src/a.txt`, the file of the plan. The
    // approval of the plan comes after the merge.
    let r = start_branch();
    let routine = |status: &str| intent(status, "routine");
    let plan_of = |status: &str| plan(status, &["src/a.txt"]);
    step(&r, AGENT, "intent", &[(INTENT, &routine("draft"))]);
    step(
        &r,
        APPROVER,
        "approve intent",
        &[(INTENT, &routine("accepted"))],
    );
    step(&r, AGENT, "plan", &[(PLAN, &plan_of("draft"))]);
    r.git(&["checkout", "-q", "main"]);
    r.write("src/other.txt", "o\n");
    r.commit_as("main moves", APPROVER);
    r.git(&["update-ref", "refs/remotes/origin/main", "main"]);
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "--no-commit", "--no-ff", "main"]);
    r.write("src/a.txt", "a\n");
    r.commit_as("merge main and add the code", AGENT);
    step(
        &r,
        APPROVER,
        "approve plan",
        &[(PLAN, &plan_of("approved"))],
    );
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[("src/a.txt", 2)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

// D16: a change that starts and ends in one branch

#[test]
fn a_change_added_and_finished_in_one_branch_gives_reason_7_with_approval_commits() {
    let r = start_branch();
    ok_flow(&r);
    r.git(&["rm", "-q", "-r", DIR]);
    r.commit_as("finish", AGENT);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(INTENT, 7)]), "{out}");
    assert_eq!(code, 1, "{out}");
    assert!(
        findings_of(&out)[0].1.contains("added and finished"),
        "{out}"
    );
}

// An approval commit and the other cases

#[test]
fn an_approval_commit_that_edits_another_file_gives_no_approval() {
    let r = start_branch();
    step_intent_draft(&r);
    // The commit of the approver also edits `README.md`.
    r.write("README.md", "# Valves, changed\n");
    step_intent_approved(&r, APPROVER);
    step_spec_draft(&r);
    step_spec_approved(&r, APPROVER);
    let (_, out, found) = check(&r);
    assert_eq!(found, want(&[(SPEC, 4), (INTENT, 4)]), "{out}");
}

#[test]
fn an_approval_commit_that_edits_a_file_of_the_plan_gives_no_approval() {
    let r = start_branch();
    first_four(&r);
    step_plan_draft(&r);
    // The approval of the plan also edits the code.
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    step_plan_approved(&r, APPROVER);
    let (_, out, found) = check(&r);
    assert_eq!(found, want(&[(CODE, 4), (TEST, 4), (PLAN, 4)]), "{out}");
}

#[test]
fn the_e_mail_compare_ignores_case_and_needs_an_exact_match() {
    // The list holds one case, the commits another case.
    let r = start(&branch_keys(&["Approver@Example.COM"]));
    ok_flow(&r);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
    // A longer address, and an address with the same name at another host,
    // are no approver.
    for who in ["xapprover@example.com", "approver@example.com.evil.test"] {
        let r = start_branch();
        step_intent_draft(&r);
        step_intent_approved(&r, who);
        let (_, out, found) = check(&r);
        assert_eq!(found, want(&[(INTENT, 3)]), "{who}: {out}");
    }
}

#[test]
fn only_the_author_counts_not_the_committer() {
    // A commit of the web editor of a host: the approver is the author, and
    // the committer is the host.
    let r = start_branch();
    step_intent_draft(&r);
    r.write(INTENT, &intent("accepted", "higher-risk"));
    r.commit_env(
        "approve intent",
        &[
            ("GIT_AUTHOR_EMAIL", APPROVER),
            ("GIT_COMMITTER_EMAIL", "noreply@example.org"),
        ],
    );
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
    // The approver as the committer only is no approval.
    let r = start_branch();
    step_intent_draft(&r);
    r.write(INTENT, &intent("accepted", "higher-risk"));
    r.commit_env(
        "approve intent",
        &[
            ("GIT_AUTHOR_EMAIL", AGENT),
            ("GIT_COMMITTER_EMAIL", APPROVER),
        ],
    );
    let (_, out, found) = check(&r);
    assert_eq!(found, want(&[(INTENT, 3)]), "{out}");
}

#[test]
fn a_noreply_address_in_the_list_counts() {
    let r = start(&branch_keys(&[APPROVER, NOREPLY]));
    step_intent_draft(&r);
    step_intent_approved(&r, NOREPLY);
    step_spec_draft(&r);
    step_spec_approved(&r, APPROVER);
    step_plan_draft(&r);
    step_plan_approved(&r, NOREPLY);
    step_code(&r);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
    // The list with only the other address gives no approval to the first one.
    let r = start(&branch_keys(&[APPROVER]));
    step_intent_draft(&r);
    step_intent_approved(&r, NOREPLY);
    let (_, out, found) = check(&r);
    assert_eq!(found, want(&[(INTENT, 3)]), "{out}");
}

#[test]
fn an_approval_of_a_plan_covers_the_files_that_it_has_at_the_approval_commit() {
    // The plan goes back to `draft`, gets the new path, and an approver
    // approves it again. The scope is the `Files` at that approval commit.
    let r = start_branch();
    first_four(&r);
    step_plan_draft(&r);
    step_plan_approved(&r, APPROVER);
    let files = ["src/valves.py", "tests/test_valves.py", "src/backdoor.py"];
    step(
        &r,
        AGENT,
        "plan back to draft",
        &[(PLAN, &plan("draft", &files))],
    );
    step(
        &r,
        APPROVER,
        "approve the plan again",
        &[(PLAN, &plan("approved", &files))],
    );
    step(
        &r,
        AGENT,
        "code",
        &[
            (CODE, CODE_NEW),
            (TEST, TEST_NEW),
            ("src/backdoor.py", "x = 1\n"),
        ],
    );
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_status_set_back_to_draft_takes_the_approval_away() {
    let r = start_branch();
    first_four(&r);
    step_plan_draft(&r);
    step_plan_approved(&r, APPROVER);
    step(
        &r,
        AGENT,
        "plan back to draft",
        &[(PLAN, &plan("draft", &FILES))],
    );
    step_code(&r);
    let (code, out, found) = check(&r);
    // A `draft` plan needs no approval, but the code needs an approved plan.
    // The step back names reason 9 (ADR 0019), where 0.7.0 part A gave reason 2.
    assert_eq!(found, want(&[(CODE, 9), (TEST, 9)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

// A plan that the base tree approves covers the paths of its `Files`, also in a
// branch with approval commits of its own (ADR 0054, change `record-limit`).

/// The path that the branch edits before its plan lists it.
const LATE: &str = "src/valve_log.py";
const WIDE: [&str; 3] = [CODE, TEST, LATE];

/// A branch with approval commits of its own plan: the first approval lists
/// `FILES`, a commit then edits `LATE`, and a second approval lists `WIDE`. The
/// edit of `LATE` comes before an approved plan of the branch lists it.
fn late_path(r: &Repo) {
    first_four(r);
    step_plan_draft(r);
    step_plan_approved(r, APPROVER);
    step_code(r);
    step(r, AGENT, "log the timeout", &[(LATE, "x = 1\n")]);
    step(
        r,
        AGENT,
        "plan back to draft",
        &[(PLAN, &plan("draft", &WIDE))],
    );
    step(
        r,
        APPROVER,
        "approve the plan again",
        &[(PLAN, &plan("approved", &WIDE))],
    );
}

/// A pull request of its own brings the intent, the spec and `plan_text` into
/// `main`, and the branch merges `main` with the options `merge`. With
/// `-s ours`, the branch keeps its own artifacts.
fn base_gets_the_artifacts(r: &Repo, plan_text: &str, merge: &[&str]) {
    r.git(&["checkout", "-q", "main"]);
    r.write(INTENT, &intent("accepted", "higher-risk"));
    r.write(SPEC, &spec("approved"));
    r.write(PLAN, plan_text);
    r.commit("the artifacts of the change");
    r.git(&["update-ref", "refs/remotes/origin/main", "main"]);
    r.git(&["checkout", "-q", "feature"]);
    let mut args = vec!["merge", "-q", "--no-ff", "-m", "merge main"];
    args.extend_from_slice(merge);
    args.push("main");
    r.git(&args);
}

#[test]
fn a_plan_that_the_base_approves_covers_a_path_that_an_older_approval_of_the_branch_lacks() {
    let r = start_branch();
    late_path(&r);
    base_gets_the_artifacts(&r, &plan("approved", &WIDE), &[]);

    let (code, out, found) = check(&r);

    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_late_path_gives_reason_8_when_the_base_has_no_plan() {
    let r = start_branch();
    late_path(&r);
    main_moves(&r);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge main", "main"]);

    let (code, out, found) = check(&r);

    assert_eq!(found, want(&[(LATE, 8)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_late_path_gives_reason_8_when_the_approved_plan_of_the_base_lacks_it() {
    let r = start_branch();
    late_path(&r);
    base_gets_the_artifacts(&r, &plan("approved", &FILES), &["-s", "ours"]);

    let (code, out, found) = check(&r);

    assert_eq!(found, want(&[(LATE, 8)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_late_path_gives_reason_8_when_the_plan_of_the_base_lists_it_as_a_draft() {
    let r = start_branch();
    late_path(&r);
    base_gets_the_artifacts(&r, &plan("draft", &WIDE), &["-s", "ours"]);

    let (code, out, found) = check(&r);

    assert_eq!(found, want(&[(LATE, 8)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn work_on_a_draft_plan_of_the_branch_keeps_reason_2_when_the_plan_of_the_base_lists_the_path() {
    let r = start_branch();
    base_gets_the_artifacts(&r, &plan("approved", &WIDE), &[]);
    step(
        &r,
        AGENT,
        "plan back to draft",
        &[(PLAN, &plan("draft", &WIDE))],
    );
    step(&r, AGENT, "log the timeout", &[(LATE, "x = 1\n")]);
    step(
        &r,
        APPROVER,
        "approve the plan again",
        &[(PLAN, &plan("approved", &WIDE))],
    );

    let (code, out, found) = check(&r);

    assert_eq!(found, want(&[(LATE, 2)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_step_back_at_the_head_keeps_reason_9_when_the_plan_of_the_base_lists_the_path() {
    let r = start_branch();
    late_path(&r);
    base_gets_the_artifacts(&r, &plan("approved", &WIDE), &[]);
    step(
        &r,
        AGENT,
        "plan back to draft",
        &[(PLAN, &plan("draft", &WIDE))],
    );

    let (code, out, found) = check(&r);

    assert_eq!(found, want(&[(CODE, 9), (TEST, 9), (LATE, 9)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_rebase_that_reorders_the_commits_changes_the_result_not_the_dates() {
    // The commits of `late`, in the order of the commits: the code is before
    // the approval of the plan, although the approval has the older date.
    let r = start_branch();
    first_four(&r);
    step_plan_draft(&r);
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    r.commit_env(
        "code",
        &[
            ("GIT_AUTHOR_EMAIL", AGENT),
            ("GIT_AUTHOR_DATE", "2026-01-03T10:00:00+00:00"),
            ("GIT_COMMITTER_DATE", "2026-01-03T10:00:00+00:00"),
        ],
    );
    r.write(PLAN, &plan("approved", &FILES));
    r.commit_env(
        "approve plan",
        &[
            ("GIT_AUTHOR_EMAIL", APPROVER),
            ("GIT_AUTHOR_DATE", "2026-01-01T10:00:00+00:00"),
            ("GIT_COMMITTER_DATE", "2026-01-01T10:00:00+00:00"),
        ],
    );
    let (_, out, found) = check(&r);
    assert_eq!(found, want(&[(CODE, 2), (TEST, 2)]), "{out}");
    // The order of the commits is the order of the ancestry. The cherry-pick
    // puts the approval before the code, with dates in the other order.
    let approve = r.git_out(&["rev-parse", "HEAD"]);
    let code = r.git_out(&["rev-parse", "HEAD~1"]);
    r.git(&["checkout", "-q", "-b", "reordered", "HEAD~2"]);
    r.git(&["cherry-pick", &approve]);
    r.git(&["cherry-pick", &code]);
    let (code_exit, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code_exit, 0, "{out}");
}

// Work that no commit holds

#[test]
fn an_uncommitted_edit_of_the_code_after_the_approval_counts_as_later_work() {
    let r = start_branch();
    first_four(&r);
    step_plan_draft(&r);
    step_plan_approved(&r, APPROVER);
    r.write(CODE, CODE_NEW);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn an_uncommitted_edit_of_the_code_before_the_approval_gives_sd910() {
    let r = start_branch();
    first_four(&r);
    step_plan_draft(&r);
    r.write(CODE, CODE_NEW);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(CODE, 2)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_status_that_only_the_working_tree_sets_gives_no_finding_and_no_approval() {
    // The approver runs `check`, or the hook of `init`, before the approval
    // commit. A status that no commit holds yet gives no finding.
    let r = start_branch();
    step_intent_draft(&r);
    r.write(INTENT, &intent("accepted", "higher-risk"));
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
    assert_eq!(approvals_field(&json(&r)), "");
    r.git(&["add", INTENT]);
    let (code, out, _) = r.run(&["check", "--staged"]);
    assert!(findings_of(&out).is_empty(), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn work_that_depends_on_a_status_of_the_working_tree_gives_sd910() {
    // The plan is `approved` only in the working tree, so it approves no code.
    let r = start_branch();
    first_four(&r);
    step_plan_draft(&r);
    r.write(PLAN, &plan("approved", &FILES));
    r.write(CODE, CODE_NEW);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(CODE, 2)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_merge_commit_of_an_approver_is_no_approval() {
    // Condition 1 of D11: the approver sets the status in a merge commit.
    let r = start_branch();
    step_intent_draft(&r);
    main_moves(&r);
    r.git(&["merge", "-q", "--no-commit", "--no-ff", "main"]);
    r.write(INTENT, &intent("accepted", "higher-risk"));
    r.commit_as("merge main and approve", APPROVER);
    step_spec_draft(&r);
    step_spec_approved(&r, APPROVER);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(INTENT, 2), (SPEC, 2)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn an_approver_commit_that_adds_the_file_as_accepted_is_no_approval() {
    // Condition 3 of D11: the commit changes the `status` line only.
    let r = start_branch();
    step(
        &r,
        APPROVER,
        "add the intent as accepted",
        &[(INTENT, &intent("accepted", "higher-risk"))],
    );
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(INTENT, 4)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

// A draft needs no approval (design 0.7.0, section 15)

#[test]
fn a_draft_spec_and_a_draft_plan_need_no_approval_in_the_branch() {
    let r = start_branch();
    step_intent_draft(&r);
    step_spec_draft(&r);
    step_plan_draft(&r);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn the_code_needs_an_approved_plan_also_with_a_draft_plan() {
    let r = start_branch();
    step_intent_draft(&r);
    step_intent_approved(&r, APPROVER);
    step_plan_draft(&r);
    step_code(&r);
    let (_, out, found) = check(&r);
    assert_eq!(found, want(&[(CODE, 2), (TEST, 2)]), "{out}");
}

// The output in branch mode

#[test]
fn check_json_lists_the_approval_commits_that_cleared_a_gate() {
    let r = lab("ok");
    let out = json(&r);
    let items = approvals_field(&out);
    assert_eq!(items.matches("\"commit\"").count(), 3, "{out}");
    let shas: Vec<String> = ["HEAD~5", "HEAD~3", "HEAD~1"]
        .iter()
        .map(|rev| r.git_out(&["rev-parse", rev]))
        .collect();
    let mut at = 0;
    for (sha, path) in shas.iter().zip([INTENT, SPEC, PLAN]) {
        let item =
            format!("{{\"commit\":\"{sha}\",\"path\":\"{path}\",\"author\":\"{APPROVER}\"}}");
        let p = items[at..]
            .find(&item)
            .unwrap_or_else(|| panic!("`{item}` is missing or out of order in {items}"));
        at += p + item.len();
    }
}

#[test]
fn check_json_has_the_field_approvals_in_each_mode() {
    // `approval = "base"`: an empty list. The field follows `locked_links`.
    let r = start("");
    ok_flow(&r);
    let out = json(&r);
    assert_eq!(approvals_field(&out), "", "{out}");
    let a = out.find("\"locked_links\":").unwrap();
    let b = out.find("\"approvals\":").unwrap();
    let c = out.find("\"documents\":[").unwrap();
    assert!(a < b && b < c, "{out}");
    // An approval commit that no gate needs gives no item.
    let r = start_branch();
    step_intent_draft(&r);
    let out = json(&r);
    assert_eq!(approvals_field(&out), "", "{out}");
}

#[test]
fn the_last_approval_gives_an_item_also_when_no_work_depends_on_it() {
    let r = start_branch();
    step_intent_draft(&r);
    step_intent_approved(&r, APPROVER);
    let out = json(&r);
    assert_eq!(
        approvals_field(&out).matches("\"commit\"").count(),
        1,
        "{out}"
    );
}

// D7 and D8 in branch mode (the lines of `next` and `status`)

#[test]
fn next_tells_the_approver_to_commit_the_status_line_alone() {
    let r = start_branch();
    step_intent_draft(&r);
    let (code, out, err) = r.run(&["next", "valve-timeout"]);
    assert_eq!(code, 0, "{out}{err}");
    let last = out.lines().last().unwrap();
    assert!(
        last.contains("status: accepted") && last.contains("`status` line alone"),
        "{out}"
    );
    // With `approval = "base"`, the line does not change.
    let r = start("");
    step_intent_draft(&r);
    let (_, out, _) = r.run(&["next", "valve-timeout"]);
    let last = out.lines().last().unwrap();
    assert!(!last.contains("alone"), "{out}");
}

#[test]
fn status_names_the_source_of_each_approval() {
    let r = start_branch();
    first_four(&r);
    let short = r.git_out(&["rev-parse", "--short=12", "HEAD~2"]);
    let (code, out, err) = r.run(&["status", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains(&format!(
            "\"approved_in\":{{\"intent\":\"branch {short}\",\"spec\":\"branch {}\",\"plan\":null}}",
            r.git_out(&["rev-parse", "--short=12", "HEAD"])
        )),
        "{out}"
    );
    let (_, text, _) = r.run(&["status"]);
    assert!(
        text.contains(&format!("accepted (branch {short})")),
        "{text}"
    );
}

#[test]
fn status_names_base_as_the_source_of_an_approval_of_the_base_tree() {
    let r = Repo::with_config(&config(&branch_keys(&[APPROVER])));
    r.write(REQ, VALVES);
    r.write(INTENT, &intent("accepted", "higher-risk"));
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    let (code, out, err) = r.run(&["status", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("\"approved_in\":{\"intent\":\"base\",\"spec\":null,\"plan\":null}"),
        "{out}"
    );
    let (_, text, _) = r.run(&["status"]);
    assert!(text.contains("accepted (base)"), "{text}");
    // With `approval = "base"`, the text has no source.
    let r = start("");
    step_intent_draft(&r);
    step_intent_approved(&r, APPROVER);
    let (_, text, _) = r.run(&["status"]);
    assert!(
        !text.contains("(base)") && !text.contains("(branch"),
        "{text}"
    );
}

// The squash replays of the design (section 4, with the real binary)

/// A scratch repository with a bare origin, `gate = "block"` and a squash merge
/// as a code host makes it.
struct Replay {
    r: Repo,
    _origin: Repo,
}

impl Replay {
    fn new(change: &str) -> Replay {
        Replay::with_rules(change, "")
    }

    fn with_rules(change: &str, rules: &str) -> Replay {
        let origin = Repo::empty();
        git(&origin.dir, &["init", "-q", "--bare", "-b", "main"]);
        let r = Repo::with_config(&config_rules(change, rules));
        r.write(REQ, VALVES);
        r.write(CODE, CODE_OLD);
        r.write(TEST, TEST_OLD);
        r.commit("base");
        r.git(&["remote", "add", "origin", origin.dir.to_str().unwrap()]);
        r.git(&["push", "-q", "-u", "origin", "main"]);
        r.git(&["remote", "set-head", "origin", "main"]);
        Replay { r, _origin: origin }
    }

    /// `check --base origin/main`: the exit code and the SD910 findings.
    fn check(&self) -> (i32, String, Vec<(String, u8)>) {
        let (code, out, err) = self.r.run(&["check", "--base", "origin/main"]);
        assert!(code == 0 || code == 1, "{out}{err}");
        let mut found: Vec<(String, u8)> = findings_of(&out)
            .into_iter()
            .map(|(p, m)| (p, reason(&m)))
            .collect();
        found.sort();
        (code, out, found)
    }

    /// Merges the branch into `main` as one squash commit and pushes it.
    fn squash(&self, branch: &str, n: u32) {
        self.r.git(&["switch", "-q", "main"]);
        self.r.git(&["merge", "-q", "--squash", branch]);
        self.r
            .git(&["commit", "-q", "-m", &format!("{branch} (#{n})")]);
        self.r.git(&["push", "-q", "origin", "main"]);
        self.r.git(&["branch", "-q", "-D", branch]);
    }
}

/// The first pull request of a change: the artifacts and their approvals. A
/// higher-risk change also has a spec.
fn first_pull_request(r: &Repo, class: &str) {
    r.git(&["switch", "-q", "-c", "pr1"]);
    step(r, AGENT, "intent", &[(INTENT, &intent("draft", class))]);
    step(
        r,
        APPROVER,
        "approve intent",
        &[(INTENT, &intent("accepted", class))],
    );
    if class == "higher-risk" {
        step(r, AGENT, "spec", &[(SPEC, &spec("draft"))]);
        step(r, APPROVER, "approve spec", &[(SPEC, &spec("approved"))]);
    }
    let mut files = vec![CODE, TEST];
    if class == "routine" {
        files.push(REQ);
    }
    step(r, AGENT, "plan", &[(PLAN, &plan("draft", &files))]);
    step(
        r,
        APPROVER,
        "approve plan",
        &[(PLAN, &plan("approved", &files))],
    );
}

/// The second pull request: the code and `finish`.
fn second_pull_request(r: &Repo, class: &str) {
    r.git(&["switch", "-q", "-c", "pr2"]);
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    if class == "routine" {
        let text = format!(
            "{VALVES}- **sensor-timeout**: When a sensor gives no value for 60 seconds, the controller SHALL close the valve of its bed.\n"
        );
        r.write(REQ, &text);
    }
    let (code, out, err) = r.run(&["finish", "valve-timeout"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit_as("code and finish", AGENT);
}

fn replay(class: &str) {
    // The test is about the approvals and the squash merges. A `higher-risk`
    // change also needs an acceptance record at the pin of the binary, and
    // `acceptance_need.rs` and `accept_cmd.rs` test that.
    let keys = format!("{}acceptance-for = \"none\"\n", branch_keys(&[APPROVER]));
    let rp = Replay::new(&keys);
    first_pull_request(&rp.r, class);
    let (code, out, found) = rp.check();
    assert_eq!(found, want(&[]), "pr1: {out}");
    assert_eq!(code, 0, "pr1: {out}");
    rp.squash("pr1", 1);
    second_pull_request(&rp.r, class);
    let (code, out, found) = rp.check();
    assert_eq!(found, want(&[]), "pr2: {out}");
    assert_eq!(code, 0, "pr2: {out}");
    rp.squash("pr2", 2);
    // The deletion of `intent.md` is on `main`, so `log` has the record.
    let (code, out, err) = rp.r.run(&["log"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("finished valve-timeout"), "{out}");
    assert!(out.contains(class), "{out}");
}

#[test]
fn a_routine_change_needs_2_pull_requests_with_a_squash_merge() {
    replay("routine");
}

#[test]
fn a_higher_risk_change_needs_2_pull_requests_with_a_squash_merge() {
    replay("higher-risk");
}

#[test]
fn the_same_changes_in_one_pull_request_give_one_error_reason_7() {
    for class in ["routine", "higher-risk"] {
        // The change is branch-born, so its plan is new and needs an acceptance
        // record. This test is about SD910, so the group `acceptance` is off.
        let rp = Replay::with_rules(&branch_keys(&[APPROVER]), "acceptance = \"off\"\n");
        first_pull_request(&rp.r, class);
        // `finish` in the same branch.
        rp.r.write(CODE, CODE_NEW);
        rp.r.write(TEST, TEST_NEW);
        if class == "routine" {
            let text = format!(
                "{VALVES}- **sensor-timeout**: When a sensor gives no value for 60 seconds, the controller SHALL close the valve of its bed.\n"
            );
            rp.r.write(REQ, &text);
        }
        let (code, out, err) = rp.r.run(&["finish", "valve-timeout"]);
        assert_eq!(code, 0, "{out}{err}");
        rp.r.commit_as("code and finish", AGENT);
        let (code, out, found) = rp.check();
        assert_eq!(found, want(&[(INTENT, 7)]), "{class}: {out}");
        assert_eq!(code, 1, "{class}: {out}");
    }
}

#[test]
fn the_squash_replay_with_strict_keeps_the_pull_requests_of_the_base() {
    // `profile = "strict"` reads the approvals of the base only, so the first
    // pull request of the replay still gives SD910.
    let origin = Repo::empty();
    git(&origin.dir, &["init", "-q", "--bare", "-b", "main"]);
    let r = Repo::with_config(&config("approval = \"base\"\n").replace("standard", "strict"));
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.commit("base");
    r.git(&["remote", "add", "origin", origin.dir.to_str().unwrap()]);
    r.git(&["push", "-q", "-u", "origin", "main"]);
    r.git(&["remote", "set-head", "origin", "main"]);
    first_pull_request(&r, "routine");
    let (code, out, _) = r.run(&["check", "--base", "origin/main"]);
    assert_eq!(code, 1, "{out}");
    assert!(!findings_of(&out).is_empty(), "{out}");
    assert!(
        findings_of(&out).iter().all(|(_, m)| reason(m) == 1),
        "{out}"
    );
}

#[test]
fn a_skip_label_in_an_approved_plan_gives_no_sd910() {
    // A commit of the agent adds `Hours:` and `Skip:` to the approved plan.
    // It adds no path to `Files`, so reason 8 does not apply.
    let r = start_branch();
    ok_flow(&r);
    let edited = plan("approved", &FILES).replace(
        "Verify: the test passes.",
        "Verify: the test passes. Hours: 1-2. Skip: the valve has no timer.",
    );
    assert_ne!(edited, plan("approved", &FILES));
    step(&r, AGENT, "skip the task", &[(PLAN, &edited)]);
    let (code, out, found) = check(&r);
    // SD910 gives nothing. `Hours:` is no free label, so SD943 reports the edit,
    // and it is an error in `standard` (ADR 0058).
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("error SD943"), "{out}");
}

// SD926 approver-agent (owner review of 0.7.0, item 1): an item of
// `[change] approvers` that is the address of an agent or a bot.

/// The pairs (line, target) of the SD926 items of a `check --all --json`
/// output, in the order of the output.
fn sd926_items(out: &str) -> Vec<(u32, String)> {
    out.split("{\"code\":\"SD926\"")
        .skip(1)
        .map(|item| {
            let line = item
                .split("\"line\":")
                .nth(1)
                .and_then(|r| r.split(|c: char| !c.is_ascii_digit()).next())
                .and_then(|n| n.parse().ok())
                .expect("a line");
            let target = item
                .split("\"target\":\"")
                .nth(1)
                .and_then(|r| r.split('"').next())
                .expect("a target")
                .to_string();
            (line, target)
        })
        .collect()
}

/// The number of the line that starts with `approvers` in `spec-dna.toml`.
fn approvers_line(r: &Repo) -> u32 {
    let text = r.read("spec-dna.toml");
    let n = text
        .lines()
        .position(|l| l.starts_with("approvers"))
        .expect("an approvers line");
    u32::try_from(n).unwrap() + 1
}

#[test]
fn sd926_warns_on_an_agent_address_in_approvers() {
    let r = start(&branch_keys(&[APPROVER, "noreply@anthropic.com"]));
    // The item is in the base tree, so it is not new: `--all` lists it.
    let (code, all, err) = r.run(&["check", "--all", "--json"]);
    assert_eq!(code, 0, "a warning gives exit code 0: {all}{err}");
    assert_eq!(
        sd926_items(&all),
        [(approvers_line(&r), "noreply@anthropic.com".to_string())],
        "{all}"
    );
    assert!(all.contains("\"severity\":\"warning\""), "{all}");
    assert!(
        all.contains("`[change] approvers` lists `noreply@anthropic.com`, the address of an agent or a bot; a commit of this author can come from an agent, so it proves no approval of a person"),
        "{all}"
    );
    assert!(
        all.contains("Remove the address from `[change] approvers` in spec-dna.toml, in a pull request of its own (SD503). List the e-mails of the persons that approve."),
        "{all}"
    );
}

#[test]
fn sd926_that_a_rule_raises_to_an_error_is_new_until_the_rule_is_in_the_base() {
    // The base lists the address of an agent: SD926 is a warning there. The head
    // only raises it to an error, and `check --all` fails, so the commit must
    // fail too.
    let r = start(&branch_keys(&[APPROVER, "noreply@anthropic.com"]));
    let text = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &text.replace("SD608 = \"off\"\n", "SD608 = \"off\"\nSD926 = \"error\"\n"),
    );
    let (code, out, err) = r.run(&["check"]);
    assert!(out.contains("1 new error"), "{out}{err}");
    assert_eq!(code, 1, "{out}{err}");
    // With the rule in the base, the same finding is no new error.
    r.commit("raise SD926");
    let (code, out, err) = r.run(&["check"]);
    assert!(out.contains("0 new errors"), "{out}{err}");
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn sd926_warns_on_a_bot_address_in_approvers() {
    let bot_a = "41898282+github-actions[bot]@users.noreply.github.com";
    let bot_b = "dependabot[bot]@users.noreply.github.com";
    let r = start(&branch_keys(&[APPROVER, bot_a, bot_b]));
    let (code, all, err) = r.run(&["check", "--all", "--json"]);
    assert_eq!(code, 0, "{all}{err}");
    let line = approvers_line(&r);
    assert_eq!(
        sd926_items(&all),
        [(line, bot_a.to_string()), (line, bot_b.to_string())],
        "one diagnostic for each item: {all}"
    );
}

#[test]
fn sd926_is_silent_for_a_hidden_address_of_a_person() {
    // Guard: the hidden address of a person is no agent address. The same
    // fixture with an agent address warns, so the silence is the rule.
    let r = start(&branch_keys(&[
        APPROVER,
        NOREPLY,
        "bot@users.noreply.github.com",
    ]));
    let (code, all, err) = r.run(&["check", "--all", "--json"]);
    assert_eq!(code, 0, "{all}{err}");
    assert!(!all.contains("SD926"), "{all}");
    let r = start(&branch_keys(&[APPROVER, NOREPLY, "noreply@anthropic.com"]));
    let (_, all, _) = r.run(&["check", "--all", "--json"]);
    assert_eq!(sd926_items(&all).len(), 1, "{all}");
}

#[test]
fn sd926_is_off_with_policy_none() {
    let keys = branch_keys(&["noreply@anthropic.com"]);
    let r = start(&keys);
    let (_, all, _) = r.run(&["check", "--all", "--json"]);
    assert_eq!(sd926_items(&all).len(), 1, "on with the policy: {all}");
    let text = r
        .read("spec-dna.toml")
        .replace("policy = \"three-class\"", "policy = \"none\"");
    r.write("spec-dna.toml", &text);
    let (code, all, err) = r.run(&["check", "--all", "--json"]);
    assert_eq!(code, 0, "{all}{err}");
    assert!(!all.contains("SD926"), "{all}");
    // A rule of the group, or of the code, turns it off too.
    let r = start(&keys);
    let text = r
        .read("spec-dna.toml")
        .replace("[rules]\n", "[rules]\nSD926 = \"off\"\n");
    r.write("spec-dna.toml", &text);
    let (_, all, _) = r.run(&["check", "--all", "--json"]);
    assert!(!all.contains("SD926"), "{all}");
}

#[test]
fn sd926_is_new_when_the_branch_adds_the_address() {
    // Guard: the code is not a state code, and the base configuration gives
    // the base findings. A branch that adds the address gets the warning as a
    // new one, with exit code 0. A base that lists it already gives no new one.
    let r = start_branch();
    let text = r.read("spec-dna.toml").replace(
        &format!("approvers = [\"{APPROVER}\"]"),
        &format!("approvers = [\"{APPROVER}\", \"noreply@anthropic.com\"]"),
    );
    r.write("spec-dna.toml", &text);
    r.commit("list an agent");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains(
            ": warning SD926 approver-agent: `[change] approvers` lists `noreply@anthropic.com`"
        ),
        "{out}"
    );
    // The base already lists the address: the finding is not new.
    r.git(&["checkout", "-q", "-b", "later"]);
    r.write("src/other.py", "y = 2\n");
    r.commit("code");
    let (code, out, err) = r.run(&["check", "--base", "feature"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD926"), "{out}");
    let (_, all, _) = r.run(&["check", "--all"]);
    assert!(all.contains("SD926"), "{all}");
}

// A delta that depends on a spike (design 0.7.0, section 15, D11)

const SPIKE: &str = "src/spike.py";
const ADD_AFTER_SPIKE: &str = "- ADD requirements/valves#sensor-timeout: When a sensor gives no value for 30 seconds, the controller SHALL close the valve of its bed.";

/// The commits up to the approval of a plan that lists the spike file.
fn up_to_the_plan_with_a_spike(r: &Repo) {
    let files = [CODE, TEST, SPIKE];
    first_four(r);
    step(r, AGENT, "plan draft", &[(PLAN, &plan("draft", &files))]);
    step(
        r,
        APPROVER,
        "approve plan",
        &[(PLAN, &plan("approved", &files))],
    );
}

#[test]
fn a_delta_edit_after_the_approval_commit_gives_no_sd910_and_sd943_reports_it() {
    let r = start_branch();
    up_to_the_plan_with_a_spike(&r);
    step(&r, AGENT, "spike", &[(SPIKE, "print(30)\n")]);
    // The edit keeps the status `approved`. No commit approves it again.
    let edited = spec("approved").replace(ADD, ADD_AFTER_SPIKE);
    step(&r, AGENT, "delta after the spike", &[(SPEC, &edited)]);
    step_code(&r);
    let (code, out, found) = check(&r);
    // SD910 asks for no new approval. SD943 reports the edit of the approved
    // spec, and it is an error in `standard` (ADR 0058).
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("error SD943"), "{out}");
}

// The next test follows the rule of SD910 for a plan that the branch sets back
// to `draft` after its code landed. If the decision about that rule changes,
// this test follows it.
#[test]
fn a_plan_set_back_to_draft_and_approved_again_takes_its_new_files() {
    let r = start_branch();
    up_to_the_plan_with_a_spike(&r);
    step(&r, AGENT, "spike", &[(SPIKE, "print(30)\n")]);
    // The spec goes back to `draft` with the edit, and a status-only commit of
    // the approver sets `approved` again.
    let edited = spec("draft").replace(ADD, ADD_AFTER_SPIKE);
    step(
        &r,
        AGENT,
        "spec back to draft, delta edit",
        &[(SPEC, &edited)],
    );
    // Between the step back and the new approval commit, the approved plan
    // has no approved spec at the head (reason 9, ADR 0019). The approval
    // commit below clears it.
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(PLAN, 9)]), "{out}");
    assert_eq!(code, 1, "{out}");
    let edited = spec("approved").replace(ADD, ADD_AFTER_SPIKE);
    step(&r, APPROVER, "approve spec again", &[(SPEC, &edited)]);
    // The plan lists one more path. The same 2 commits approve it.
    let files = [CODE, TEST, SPIKE, "src/extra.py"];
    step(
        &r,
        AGENT,
        "plan back to draft",
        &[(PLAN, &plan("draft", &files))],
    );
    step(
        &r,
        APPROVER,
        "approve plan again",
        &[(PLAN, &plan("approved", &files))],
    );
    step(&r, AGENT, "extra file", &[("src/extra.py", "x = 1\n")]);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
}

// A step back after the approval (reason 9)

/// The commits up to the approval commit of the plan (no code).
fn approved_plan(r: &Repo) {
    first_four(r);
    step_plan_draft(r);
    step_plan_approved(r, APPROVER);
}

/// A commit of the agent that sets the plan back to `draft`.
fn step_plan_back(r: &Repo) {
    step(
        r,
        AGENT,
        "plan back to draft",
        &[(PLAN, &plan("draft", &FILES))],
    );
}

/// The first 12 characters of the id of `HEAD`.
fn short_head(r: &Repo) -> String {
    r.git_out(&["rev-parse", "HEAD"])[..12].to_string()
}

#[test]
fn a_plan_set_back_to_draft_after_the_code_gives_reason_9() {
    // The branch approves the plan, adds the code and sets the plan back to
    // `draft`. A squash merge would put the code and a `draft` plan on the
    // default branch, as `approval = "base"` reports (reason 1).
    let r = start_branch();
    ok_flow(&r);
    step_plan_back(&r);
    let back = short_head(&r);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(CODE, 9), (TEST, 9)]), "{out}");
    assert_eq!(code, 1, "{out}");
    let msg = &findings_of(&out)[0].1;
    assert!(msg.contains(&format!("the commit {back} set `{PLAN}` back to `draft`")));
    assert!(msg.contains("after its approval"), "{msg}");
    assert!(
        msg.contains("approve it again with an approval commit"),
        "{msg}"
    );
}

#[test]
fn code_after_a_plan_set_back_to_draft_gives_reason_9() {
    let r = start_branch();
    approved_plan(&r);
    step_plan_back(&r);
    let back = short_head(&r);
    step_code(&r);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(CODE, 9), (TEST, 9)]), "{out}");
    assert_eq!(code, 1, "{out}");
    assert!(findings_of(&out)[0].1.contains(&back), "{out}");
}

#[test]
fn work_between_a_draft_and_a_new_approval_gives_sd910() {
    // The code comes after the step back and before the new approval commit.
    // The head plan is `approved`, but no approval holds at the commit of the
    // code.
    let r = start_branch();
    approved_plan(&r);
    step_plan_back(&r);
    step_code(&r);
    step_plan_approved(&r, APPROVER);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(CODE, 9), (TEST, 9)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_plan_approved_again_clears_the_work_after_the_new_approval() {
    // Guard: the new approval commit clears the work after it, and the
    // earlier commits stay as they were.
    let r = start_branch();
    approved_plan(&r);
    step_plan_back(&r);
    step_plan_approved(&r, APPROVER);
    step_code(&r);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[]), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_plan_set_back_to_draft_in_the_working_tree_gives_reason_9() {
    // No commit holds the step back, so the message names the working tree.
    let r = start_branch();
    ok_flow(&r);
    r.write(PLAN, &plan("draft", &FILES));
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(CODE, 9), (TEST, 9)]), "{out}");
    assert_eq!(code, 1, "{out}");
    assert!(
        findings_of(&out)[0]
            .1
            .contains(&format!("the working tree set `{PLAN}` back to `draft`")),
        "{out}"
    );
}

/// The end of the message of reason 9 for the working tree (0.7.1, B6): the
/// way of the commit of the step back.
const STEP_BACK_WAY: &str = "; if this is the commit of the step back, a hook that runs `spec-dna check` rejects it: skip only that hook for this commit, name the skip in its body, and make the approval commit next";

#[test]
fn the_working_tree_step_back_names_the_way_of_the_commit_of_the_step_back() {
    let r = start_branch();
    ok_flow(&r);
    r.write(PLAN, &plan("draft", &FILES));
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(CODE, 9), (TEST, 9)]), "{out}");
    assert_eq!(code, 1, "{out}");
    let msg = &findings_of(&out)[0].1;
    assert!(msg.ends_with(STEP_BACK_WAY), "{msg}");
    // The text of before stays in front of the new end.
    assert!(
        msg.contains(
            "approve it again with an approval commit before the work, or take the work out of the branch; if this is the commit"
        ),
        "{msg}"
    );
}

#[test]
fn a_commit_that_set_the_step_back_gets_no_hint_for_its_own_commit() {
    // The commit exists, so the hook already ran for it.
    let r = start_branch();
    ok_flow(&r);
    step_plan_back(&r);
    let (_, out, found) = check(&r);
    assert_eq!(found, want(&[(CODE, 9), (TEST, 9)]), "{out}");
    let msg = &findings_of(&out)[0].1;
    assert!(
        !msg.contains("if this is the commit of the step back"),
        "{msg}"
    );
}

#[test]
fn an_intent_set_back_to_draft_after_its_spec_gives_reason_9() {
    let r = start_branch();
    first_four(&r);
    step_intent_back(&r);
    let (code, out, found) = check(&r);
    assert_eq!(found, want(&[(SPEC, 9)]), "{out}");
    assert_eq!(code, 1, "{out}");
}

fn step_intent_back(r: &Repo) {
    step(
        r,
        AGENT,
        "intent back to draft",
        &[(INTENT, &intent("draft", "higher-risk"))],
    );
}

/// A repository whose base tree holds the change with an `accepted` intent, an
/// `approved` spec and an `approved` plan. The branch is `feature`.
fn start_with_approved_base() -> Repo {
    let r = Repo::with_config(&config(&branch_keys(&[APPROVER])));
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write(INTENT, &intent("accepted", "higher-risk"));
    r.write(SPEC, &spec("approved"));
    r.write(PLAN, &plan("approved", &FILES));
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r
}

#[test]
fn a_base_plan_set_back_to_draft_gives_sd401_and_no_reason_9() {
    // Guard: an approval of the base tree keeps the result of 0.6. The code
    // comes before the step back and stays clear, and SD401 reports the move.
    let r = start_with_approved_base();
    step_code(&r);
    step_plan_back(&r);
    // SD401 compares the 2 trees, so it needs the explicit base.
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert!(findings_of(&out).is_empty(), "{out}{err}");
    assert!(out.contains("SD401 status-transition"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn finish_in_the_branch_keeps_the_approval_of_a_deleted_artifact() {
    // Guard: the base tree has the change with an `accepted` intent and 2
    // drafts. The branch approves the spec and the plan, adds the code and
    // deletes the folder of the change. The head has no artifact, so the head
    // rule reads none.
    let r = Repo::with_config(&config(&branch_keys(&[APPROVER])));
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write(INTENT, &intent("accepted", "higher-risk"));
    r.write(SPEC, &spec("draft"));
    r.write(PLAN, &plan("draft", &FILES));
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    step_spec_approved(&r, APPROVER);
    step_plan_approved(&r, APPROVER);
    step_code(&r);
    r.git(&["rm", "-q", "-r", DIR]);
    r.commit_as("finish", AGENT);
    let (_, out, found) = check(&r);
    assert!(found.iter().all(|(_, n)| *n != 9), "{out}");
    assert_eq!(found, want(&[]), "{out}");
}

// The git access of the walk

#[test]
fn the_walk_runs_the_same_number_of_git_processes_for_each_branch() {
    // A fixed number of processes: the commits of the branch do not count.
    // The trace of git lists each process that `check` starts.
    let count = |commits: usize| {
        let r = start_branch();
        step_intent_draft(&r);
        for i in 0..commits {
            step(
                &r,
                AGENT,
                "edit",
                &[("README.md", &format!("# Valves {i}\n"))],
            );
        }
        let trace = r.dir.join("trace.json");
        let (code, out, err) = r.run_env(
            &["check", "--no-cache"],
            &[("GIT_TRACE2_EVENT", trace.to_str().unwrap())],
            &[],
        );
        assert!(code == 0 || code == 1, "{out}{err}");
        let text = std::fs::read_to_string(&trace).unwrap();
        let all = text
            .lines()
            .filter(|l| l.contains("\"event\":\"start\""))
            .count();
        let diff_tree = text
            .lines()
            .filter(|l| l.contains("\"event\":\"start\"") && l.contains("\"diff-tree\""))
            .count();
        (all, diff_tree)
    };
    let (few, few_diff_tree) = count(3);
    let (many, many_diff_tree) = count(30);
    assert_eq!(few_diff_tree, 1);
    assert_eq!(many_diff_tree, 1);
    assert_eq!(
        few, many,
        "the number of git processes depends on the commits"
    );
}

// The acknowledgement of the acceptance record with `branch` (design 0.8.0, D3
// item 10, D73 item 7, slice S6): `approve <slug> acceptance`, SD932 and SD934.

const RECORD: &str = "docs/intent/valve-timeout/acceptance.toml";
const SECOND: &str = "second@example.com";

/// A higher-risk change in one branch, up to the code. The approvers are
/// `approvers`.
fn ack_repo(approvers: &[&str]) -> Repo {
    let r = start(&format!(
        "{}acceptance-for = \"all\"\n",
        branch_keys(approvers)
    ));
    ok_flow(&r);
    r
}

fn accept(r: &Repo, args: &[&str]) -> (i32, String, String) {
    let mut a = vec!["accept", "valve-timeout"];
    a.extend_from_slice(args);
    r.run(&a)
}

/// The record that the acceptor writes: the skeleton with the hash of its brief,
/// the accepted results, one attempt and one deviation. The deviation makes the
/// record need an acknowledgement. Nothing is committed.
fn write_record(r: &Repo, session: &str) -> String {
    let (code, out, err) = accept(r, &["--session", session]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = accept(r, &["--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    let hash = out
        .lines()
        .last()
        .unwrap()
        .strip_prefix("brief ")
        .unwrap()
        .to_string();
    let mut t = r
        .read(RECORD)
        .replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
        .replace("result = \"pending\"", "result = \"accepted\"")
        .replace("verdict = \"pending\"", "verdict = \"accepted\"");
    t.push_str("\n[[attempt]]\nacceptor = 1\ntext = \"Sent a NaN value.\"\noutcome = \"held\"\n");
    t.push_str("\n[[deviation]]\nid = \"d1\"\nkind = \"plan\"\ntext = \"The check moved.\"\nverdict = \"accepted\"\n");
    r.write(RECORD, &t);
    t
}

/// The record commit of the acceptor: the record alone.
fn record_commit(r: &Repo) {
    write_record(r, "s1");
    r.commit_as("record", AGENT);
}

fn as_person(r: &Repo, who: &str, args: &[&str]) -> (i32, String, String) {
    r.run_env(
        args,
        &[
            ("GIT_AUTHOR_NAME", "Test"),
            ("GIT_COMMITTER_NAME", "Test"),
            ("GIT_AUTHOR_EMAIL", who),
            ("GIT_COMMITTER_EMAIL", who),
        ],
        &[],
    )
}

fn approve_acceptance(r: &Repo, who: &str) -> (i32, String, String) {
    as_person(r, who, &["approve", "valve-timeout", "acceptance"])
}

fn check_base(r: &Repo) -> (i32, String) {
    let (code, out, err) = r.run(&["check", "--base", "origin/HEAD"]);
    assert!(code == 0 || code == 1, "{out}{err}");
    (code, out)
}

fn has(out: &str, code: &str) -> bool {
    out.lines().any(|l| l.contains(&format!(" {code} ")))
}

fn finish_run(r: &Repo) -> (i32, String) {
    let (code, out, err) = r.run(&["finish", "valve-timeout"]);
    (code, format!("{out}{err}"))
}

#[test]
fn a_record_commit_alone_gives_no_sd932_and_the_honest_flow_passes() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    let (code, out) = check_base(&r);
    assert_eq!(code, 0, "{out}");
    assert!(!has(&out, "SD932"), "{out}");
}

#[test]
fn a_commit_that_changes_the_record_and_another_path_gives_sd932() {
    let r = ack_repo(&[APPROVER]);
    write_record(&r, "s1");
    r.write("README.md", "# Valves, edited\n");
    r.commit_as("record and readme", AGENT);
    let (code, out) = check_base(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD932"), "{out}");
    assert!(out.contains("README.md"), "the other path is named: {out}");
}

#[test]
fn a_later_record_commit_that_changes_another_path_too_gives_sd932_also_in_finish() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    // A follow-up commit of the record that also edits a file (D73 item 7).
    let t = r.read(RECORD);
    r.write(
        RECORD,
        &format!("{t}\n[[attempt]]\nacceptor = 1\ntext = \"Another try.\"\noutcome = \"held\"\n"),
    );
    r.write("README.md", "# Valves, edited\n");
    r.commit_as("record and another file", AGENT);
    let (code, out) = finish_run(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD932"), "{out}");
}

#[test]
fn an_approval_commit_of_an_approver_makes_the_entry_count() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    // With no acknowledgement, `finish` stops with SD934 and names the approvers.
    let (code, out) = finish_run(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD934"), "{out}");
    assert!(out.contains(APPROVER), "the approvers are named: {out}");
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.read(RECORD)
            .contains(&format!("acknowledged-by = [\"{APPROVER}\"]"))
    );
    let (code, out) = check_base(&r);
    assert_eq!(code, 0, "{out}");
    let (code, out) = finish_run(&r);
    assert_eq!(code, 0, "{out}");
    assert!(!has(&out, "SD934") && !has(&out, "SD932"), "{out}");
}

#[test]
fn an_entry_that_is_not_the_author_of_its_commit_gives_sd932() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    // An agent writes the e-mail of the approver into the record.
    let t = r.read(RECORD).replace(
        "acknowledged-by = []",
        &format!("acknowledged-by = [\"{APPROVER}\"]"),
    );
    r.write(RECORD, &t);
    r.commit_as("forged acknowledgement", AGENT);
    let (code, out) = check_base(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD932"), "{out}");
    assert!(out.contains(APPROVER), "{out}");
    let (code, out) = finish_run(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD932"), "{out}");
}

#[test]
fn a_record_commit_that_adds_an_entry_with_the_record_gives_sd932() {
    let r = ack_repo(&[APPROVER]);
    let t = write_record(&r, "s1").replace(
        "acknowledged-by = []",
        &format!("acknowledged-by = [\"{APPROVER}\"]"),
    );
    r.write(RECORD, &t);
    r.commit_as("record with an entry", APPROVER);
    let (code, out) = check_base(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD932"), "{out}");
}

#[test]
fn a_commit_that_keeps_an_entry_gives_sd932_and_approve_again_clears_it() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    // The record changes after the approval, and the entry stays.
    let t = r.read(RECORD);
    r.write(
        RECORD,
        &format!("{t}\n[[attempt]]\nacceptor = 1\ntext = \"Another try.\"\noutcome = \"held\"\n"),
    );
    r.commit_as("another attempt", AGENT);
    let (code, out) = check_base(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD932"), "{out}");
    let (code, out) = finish_run(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD932"), "{out}");
    // The approver acknowledges the new text. No finding stays.
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out) = check_base(&r);
    assert_eq!(code, 0, "{out}");
    assert!(!has(&out, "SD932") && !has(&out, "SD934"), "{out}");
    let (code, out) = finish_run(&r);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn approve_when_the_entry_already_counts_is_a_refusal() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    let (code, _, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{err}");
    let head = r.git_out(&["rev-parse", "HEAD"]);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.is_empty(), "{out}");
    for part in [
        "no approval commit was made",
        "already acknowledged",
        "branch `feature`",
        "spec-dna next valve-timeout",
    ] {
        assert!(err.contains(part), "{part}: {err}");
    }
    assert_eq!(r.git_out(&["rev-parse", "HEAD"]), head, "no new commit");
}

#[test]
fn approve_that_only_removes_a_stale_entry_says_that_the_author_counts() {
    let r = ack_repo(&[APPROVER, SECOND]);
    record_commit(&r);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    // An agent adds the address of the second approver, with no approval.
    let t = r.read(RECORD).replace(
        &format!("[\"{APPROVER}\"]"),
        &format!("[\"{APPROVER}\", \"{SECOND}\"]"),
    );
    r.write(RECORD, &t);
    r.commit_as("forged second entry", AGENT);
    let head = r.git_out(&["rev-parse", "HEAD"]);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("already counts"), "{out}");
    assert_eq!(
        r.git_out(&["rev-list", "--count", &format!("{head}..HEAD")]),
        "1"
    );
    assert!(!r.read(RECORD).contains(SECOND));
}

#[test]
fn approve_with_no_base_and_a_listed_entry_asks_for_a_base() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    // An agent writes the e-mail of the approver into the record.
    let t = r.read(RECORD).replace(
        "acknowledged-by = []",
        &format!("acknowledged-by = [\"{APPROVER}\"]"),
    );
    r.write(RECORD, &t);
    r.commit_as("forged acknowledgement", AGENT);
    r.git(&["symbolic-ref", "-d", "refs/remotes/origin/HEAD"]);
    let head = r.git_out(&["rev-parse", "HEAD"]);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("--base"), "{err}");
    // The refusal names the checkout: the branch and the folder.
    assert!(err.contains("branch `feature`"), "{err}");
    let folder = r.dir.file_name().unwrap().to_string_lossy();
    assert!(err.contains(folder.as_ref()), "{err}");
    assert_eq!(r.git_out(&["rev-parse", "HEAD"]), head, "no commit");
    // With the base, the walk runs: the stale entry goes, and the approval counts.
    let (code, out, err) = as_person(
        &r,
        APPROVER,
        &["approve", "valve-timeout", "acceptance", "--base", "main"],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_ne!(r.git_out(&["rev-parse", "HEAD"]), head);
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn approve_of_the_record_on_a_detached_head_makes_no_commit() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    r.git(&["checkout", "-q", "--detach"]);
    let head = r.git_out(&["rev-parse", "HEAD"]);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("HEAD is detached"), "{err}");
    assert_eq!(r.git_out(&["rev-parse", "HEAD"]), head);
}

/// Writes the pre-commit hook of the repository with the body `body`.
#[cfg(unix)]
fn pre_commit(r: &Repo, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    let path = r.dir.join(".git/hooks/pre-commit");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn approve_of_the_record_says_why_a_hook_stopped_it_or_changed_it() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    pre_commit(&r, "exit 1");
    let head = r.git_out(&["rev-parse", "HEAD"]);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 4, "{out}{err}");
    assert!(err.contains("no approval commit was made"), "{err}");
    assert_eq!(r.git_out(&["rev-parse", "HEAD"]), head);
    assert!(
        r.git_out(&["status", "--porcelain", "--", RECORD])
            .is_empty()
    );
    pre_commit(
        &r,
        &format!("echo '# by the hook' >> {RECORD}\ngit add {RECORD}"),
    );
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("gives no approval"), "{err}");
    assert!(!out.contains("acknowledged "), "{out}");
}

#[test]
fn approve_of_the_record_starts_again_after_a_run_that_was_ended() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    let left = r.read(RECORD).replace(
        "acknowledged-by = []",
        &format!("acknowledged-by = [\"{APPROVER}\"]"),
    );
    r.write(RECORD, &left);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        err.contains("an earlier `approve` that made no commit"),
        "{err}"
    );
    let (code, out) = check_base(&r);
    assert_eq!(code, 0, "{out}");
    // Guard: an entry of another address is no leftover.
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    let t = r.read(RECORD).replace(
        "acknowledged-by = []",
        "acknowledged-by = [\"other@example.com\"]",
    );
    r.write(RECORD, &t);
    let head = r.git_out(&["rev-parse", "HEAD"]);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("commit the text of"), "{err}");
    assert_eq!(r.git_out(&["rev-parse", "HEAD"]), head);
}

#[test]
fn approve_after_a_merge_of_another_branch_gives_its_reason_only() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    r.git(&["checkout", "-q", "-b", "side", "main"]);
    r.write("src/side.py", "x = 1\n");
    r.commit("side");
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("merges another branch"), "{err}");
    assert!(!err.contains("fetch"), "{err}");
}

#[test]
fn a_second_acceptor_after_the_approval_clears_the_entry() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    // `accept` adds an entry to a record that has an acknowledgement. The text
    // changes, so the entry would outlive it: `accept` writes the empty list, and
    // the approver acknowledges the new text.
    let (code, out, err) = accept(&r, &["--session", "s2", "--role", "second"]);
    assert_eq!(code, 0, "{out}{err}");
    let t = r.read(RECORD);
    assert!(t.contains("acknowledged-by = []"), "{t}");
    assert!(!t.contains(APPROVER), "{t}");
}

#[test]
fn an_approval_commit_of_a_second_approver_keeps_the_first_entry() {
    let r = ack_repo(&[APPROVER, SECOND]);
    record_commit(&r);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = approve_acceptance(&r, SECOND);
    assert_eq!(code, 0, "{out}{err}");
    let t = r.read(RECORD);
    assert!(t.contains(APPROVER) && t.contains(SECOND), "{t}");
    let (code, out) = check_base(&r);
    assert_eq!(code, 0, "{out}");
    assert!(!has(&out, "SD932") && !has(&out, "SD934"), "{out}");
}

#[test]
fn the_commit_of_finish_moves_the_entry_and_the_check_after_it_finds_nothing() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out) = finish_run(&r);
    assert_eq!(code, 0, "{out}");
    r.commit_as("finish", AGENT);
    // The change was added and finished in this branch, so SD910 reports reason 7.
    // The codes of the record find nothing.
    let (_, out) = check_base(&r);
    assert!(
        !has(&out, "SD932") && !has(&out, "SD934") && !has(&out, "SD927"),
        "{out}"
    );
}

#[test]
fn the_archive_of_a_record_with_an_entry_nobody_added_gives_sd934_after_finish() {
    // The commit of `finish` keeps the entries that count. A record with no
    // acknowledgement keeps none, so the check after `finish` names SD934.
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    let t = r.read(RECORD);
    r.git(&["rm", "-q", "-r", DIR]);
    r.write(".spec-dna/accepted/valve-timeout.toml", &t);
    r.commit_as("finish by hand", AGENT);
    let (code, out) = check_base(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD934"), "{out}");
    assert!(!has(&out, "SD932"), "{out}");
}

/// Like `ack_repo`, but the commit that adds the plan pins 0.8.0 in `spec-dna.toml`,
/// and the next commit sets the pin of the binary again. The plan is then new for a
/// later pull request (D70 item 5).
fn old_pin_repo() -> Repo {
    let r = start_branch_all();
    first_four(&r);
    let now = r.read("spec-dna.toml");
    r.write("spec-dna.toml", &now.replacen(VERSION, "0.8.0", 1));
    step_plan_draft(&r);
    r.write("spec-dna.toml", &now);
    r.commit_as("move the pin", AGENT);
    step_plan_approved(&r, APPROVER);
    step_code(&r);
    r
}

fn start_branch_all() -> Repo {
    start(&format!(
        "{}acceptance-for = \"all\"\n",
        branch_keys(&[APPROVER])
    ))
}

#[test]
fn a_later_pull_request_with_only_finish_reads_the_entry_of_the_base() {
    let r = old_pin_repo();
    record_commit(&r);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    // The work merges into the base with the record and its entry.
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "feature"]);
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "finish-pr"]);
    let (code, out) = finish_run(&r);
    assert_eq!(code, 0, "{out}");
    r.commit_as("finish", AGENT);
    let (_, out) = check_base(&r);
    assert!(
        !has(&out, "SD932") && !has(&out, "SD934") && !has(&out, "SD927"),
        "{out}"
    );
}

#[test]
fn the_test_merge_of_a_code_host_gives_the_same_result_as_the_branch() {
    let src = ack_repo(&[APPROVER]);
    record_commit(&src);
    let (code, out, err) = approve_acceptance(&src, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    src.git(&["checkout", "-q", "main"]);
    src.write("README.md", "# Valves, main moved\n");
    src.commit("main moves on");
    origin_head(&src.dir, "main");
    src.git(&["checkout", "-q", "-b", "queue", "main"]);
    src.git(&["merge", "-q", "--no-ff", "-m", "test merge", "feature"]);
    let (code, out) = check_base(&src);
    assert_eq!(code, 0, "{out}");
    assert!(!has(&out, "SD932") && !has(&out, "SD934"), "{out}");
}

#[test]
fn a_shallow_clone_cuts_the_walk_and_sd932_names_the_fix() {
    let src = ack_repo(&[APPROVER]);
    record_commit(&src);
    let (code, out, err) = approve_acceptance(&src, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    src.git(&["checkout", "-q", "main"]);
    src.write("README.md", "# Valves, main moved\n");
    src.commit("main moves on");
    src.git(&["checkout", "-q", "-b", "queue", "main"]);
    src.git(&["merge", "-q", "--no-ff", "-m", "test merge", "feature"]);
    let dst = Repo::empty();
    shallow_clone(&src.dir, &dst.dir, 2);
    let tip = src.git_out(&["rev-parse", "main"]);
    origin_head(&dst.dir, &tip);
    let (_, out, err) = dst.run(&["check"]);
    let line = out
        .lines()
        .find(|l| l.contains(" SD932 "))
        .unwrap_or_else(|| panic!("{out}{err}"));
    assert!(line.contains("fetch-depth: 0"), "{line}");
}

#[test]
fn the_staged_approval_commit_passes_the_hook_check_and_a_mixed_staged_commit_does_not() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    // The index has the entry, and the commit has not been made yet: the hook of
    // `init` runs `check --staged` before the approval commit.
    let t = r.read(RECORD).replace(
        "acknowledged-by = []",
        &format!("acknowledged-by = [\"{APPROVER}\"]"),
    );
    r.write(RECORD, &t);
    r.git(&["add", RECORD]);
    let (code, out, err) = as_person(&r, APPROVER, &["check", "--staged"]);
    assert!(!has(&out, "SD932"), "{code} {out}{err}");
    // A staged record and another staged path are no record commit.
    r.write("README.md", "# Valves, staged\n");
    r.git(&["add", "README.md"]);
    let (_, out, err) = as_person(&r, APPROVER, &["check", "--staged"]);
    assert!(has(&out, "SD932"), "{out}{err}");
}

#[test]
fn with_approval_base_no_record_commit_is_checked_and_approve_acceptance_refuses() {
    let r = start("acceptance-for = \"all\"\n");
    step_intent_approved(&r, AGENT);
    step(&r, AGENT, "spec", &[(SPEC, &spec("approved"))]);
    step(&r, AGENT, "plan", &[(PLAN, &plan("approved", &FILES))]);
    step_code(&r);
    write_record(&r, "s1");
    r.write("README.md", "# Valves, with the record\n");
    r.commit_as("record and readme", AGENT);
    let (_, out) = check_base(&r);
    assert!(!has(&out, "SD932") && !has(&out, "SD934"), "{out}");
    let (code, out) = finish_run(&r);
    assert!(!has(&out, "SD932") && !has(&out, "SD934"), "{code} {out}");
    // `approve acceptance` is a command of the mode `branch`.
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("branch"), "{err}");
}

#[test]
fn approve_acceptance_refuses_an_author_outside_the_approvers_and_a_missing_record() {
    let r = ack_repo(&[APPROVER]);
    // No record yet: exit code 5.
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 5, "{out}{err}");
    record_commit(&r);
    let (code, out, err) = approve_acceptance(&r, STRANGER);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains(STRANGER) && err.contains("approvers"), "{err}");
    // A record that has an edit that HEAD does not have.
    let t = r.read(RECORD);
    r.write(RECORD, &format!("{t}\n# edit\n"));
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("commit"), "{err}");
}

#[test]
fn the_json_of_approve_acceptance_has_the_fields_of_approve() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    let (code, out, err) = as_person(
        &r,
        APPROVER,
        &["approve", "valve-timeout", "acceptance", "--json"],
    );
    assert_eq!(code, 0, "{out}{err}");
    for key in ["slug", "artifact", "path", "status", "commit", "author"] {
        assert!(out.contains(&format!("\"{key}\":")), "{key}: {out}");
    }
    assert!(out.contains("\"artifact\":\"acceptance\""), "{out}");
}

#[test]
fn the_staged_result_of_finish_in_a_later_pull_request_passes_the_hook_check() {
    // The work and its record merged earlier. In the pull request of `finish`, the
    // command stages the archive file and the deletion of the folder together. The
    // commit of `finish` keeps the entries that count, so `check --staged` finds no
    // SD932 and no SD934. A change that the branch added and finished is not read by
    // `check --staged`: its diff holds no deleted folder (the cause is outside the
    // acknowledgement), so only this case reaches the arm.
    let r = old_pin_repo();
    record_commit(&r);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "feature"]);
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "finish-pr"]);
    let (code, out) = finish_run(&r);
    assert_eq!(code, 0, "{out}");
    let (_, out, err) = r.run(&["check", "--staged"]);
    assert!(
        !has(&out, "SD932") && !has(&out, "SD934") && !has(&out, "SD927"),
        "{out}{err}"
    );
    // The same staged result, but the archive file was committed alone before: the
    // staged deletion of the folder ends the record, as the committed check reads it.
    r.git(&["reset", "-q", "--hard", "HEAD"]);
    r.git(&["clean", "-qfd"]);
    let t = r.read(RECORD);
    r.write(".spec-dna/accepted/valve-timeout.toml", &t);
    r.git(&["add", ".spec-dna"]);
    r.commit_as("archive alone", AGENT);
    r.git(&["rm", "-q", "-r", DIR]);
    let (_, out, err) = r.run(&["check", "--staged"]);
    assert!(has(&out, "SD934"), "{out}{err}");
}

const NOTE: &str = "\n[[finding]]\nacceptor = 1\nseverity = \"note\"\npath = \"src/valves.py\"\nline = 3\ntext = \"The name has no unit.\"\n";

/// A record with one note on `src/valves.py`, committed, then acknowledged. The
/// fix of the note is committed too. The follow-up is not written yet.
fn noted_and_fixed() -> Repo {
    let r = ack_repo(&[APPROVER]);
    let t = write_record(&r, "s1");
    r.write(RECORD, &format!("{t}{NOTE}"));
    r.commit_as("record", AGENT);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    let code_text = r.read(CODE);
    r.write(
        CODE,
        &format!("{code_text}\n\ndef timeout_ms():\n    return 60000\n"),
    );
    r.commit_as("fix", AGENT);
    r
}

/// The follow-up as an agent writes it: the brief, then `accept --follow-up`, then
/// the fields. The record is written, not committed.
fn write_follow_up(r: &Repo) {
    let (code, out, err) = accept(r, &["--follow-up", "--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    let hash = out
        .lines()
        .last()
        .unwrap()
        .strip_prefix("brief ")
        .unwrap()
        .to_string();
    let (code, out, err) = accept(r, &["--follow-up", "--session", "s2"]);
    assert_eq!(code, 0, "{out}{err}");
    let t = r
        .read(RECORD)
        .replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
        .replacen("result = \"pending\"", "result = \"accepted\"", 1)
        .replacen(
            "text = \"pending\"",
            "text = \"The name has a unit now. Proof: the test passed.\"",
            1,
        );
    r.write(RECORD, &t);
}

#[test]
fn a_follow_up_after_the_approval_clears_the_entry_and_the_approver_acknowledges_again() {
    let r = noted_and_fixed();
    write_follow_up(&r);
    // The follow-up changes the text of the record, so the entry is gone.
    assert!(
        r.read(RECORD).contains("acknowledged-by = []"),
        "{}",
        r.read(RECORD)
    );
    r.commit_as("follow-up", AGENT);
    let (code, out) = check_base(&r);
    assert!(!has(&out, "SD932"), "{code} {out}");
    // No acknowledgement of the new text: `finish` stops with SD934.
    let (code, out) = finish_run(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD934"), "{out}");
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out) = check_base(&r);
    assert!(!has(&out, "SD932") && !has(&out, "SD934"), "{code} {out}");
    let (code, out) = finish_run(&r);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_follow_up_commit_that_also_changes_code_gives_sd932() {
    let r = noted_and_fixed();
    write_follow_up(&r);
    let code_text = r.read(CODE);
    r.write(CODE, &format!("{code_text}\n# a second edit\n"));
    r.commit_as("follow-up and code", AGENT);
    let (code, out) = check_base(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD932"), "{out}");
    assert!(out.contains(CODE), "the other path is named: {out}");
}

#[test]
fn a_follow_up_commit_that_keeps_an_entry_gives_sd932() {
    // The agent puts the entry of the approver back by hand in the follow-up commit.
    let r = noted_and_fixed();
    write_follow_up(&r);
    let t = r.read(RECORD).replace(
        "acknowledged-by = []",
        &format!("acknowledged-by = [\"{APPROVER}\"]"),
    );
    r.write(RECORD, &t);
    r.commit_as("follow-up with the old entry", AGENT);
    let (code, out) = check_base(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD932"), "{out}");
}

#[test]
fn the_per_role_rule_of_sd933_reads_the_roles_of_the_entries() {
    // The roles of `[owners]` need `roles` in the record, and the rule is the
    // same with `branch`: an entry with the role passes SD933.
    let r = ack_repo(&[APPROVER]);
    let cfg = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &format!("{cfg}\n[owners]\n\"src/**\" = [\"security-reviewer\"]\n"),
    );
    r.commit_as("owners", AGENT);
    let (code, out, err) = accept(&r, &["--session", "s1", "--role", "acceptor"]);
    assert_eq!(code, 0, "{out}{err}");
    let (_, out, _) = accept(&r, &["--brief", "--role", "acceptor"]);
    let hash = out.lines().last().unwrap().strip_prefix("brief ").unwrap();
    let t = r
        .read(RECORD)
        .replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
        .replace("result = \"pending\"", "result = \"accepted\"")
        .replace("verdict = \"pending\"", "verdict = \"accepted\"");
    r.write(
        RECORD,
        &format!("{t}\n[[attempt]]\nacceptor = 1\ntext = \"Tried.\"\noutcome = \"held\"\n"),
    );
    r.commit_as("record", AGENT);
    let (code, out) = finish_run(&r);
    assert_eq!(code, 1, "{out}");
    assert!(
        has(&out, "SD933") && out.contains("security-reviewer"),
        "{out}"
    );
}

#[test]
fn a_merge_commit_that_carries_the_record_and_another_path_gives_sd932() {
    for extra in ["README.md", CODE] {
        let r = ack_repo(&[APPROVER]);
        r.git(&["checkout", "-q", "main"]);
        r.write("src/other.py", "y = 2\n");
        r.commit("main moves on");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "feature"]);
        r.git(&["merge", "-q", "--no-commit", "--no-ff", "main"]);
        write_record(&r, "s1");
        let text = r.read(extra);
        r.write(extra, &format!("{text}\n# merge edit\n"));
        r.commit_as("merge with the record", AGENT);
        let (code, out) = check_base(&r);
        assert_eq!(code, 1, "{extra}: {out}");
        assert!(has(&out, "SD932"), "{extra}: {out}");
    }
}

#[test]
fn a_merge_of_the_base_that_carries_no_record_change_is_neutral() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    r.git(&["checkout", "-q", "main"]);
    r.write("src/other.py", "y = 2\n");
    r.commit("main moves on");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge the base", "main"]);
    let (code, out) = check_base(&r);
    assert_eq!(code, 0, "{out}");
    assert!(!has(&out, "SD932") && !has(&out, "SD934"), "{out}");
}

#[test]
fn next_names_the_acknowledgement_as_an_item_of_a_person() {
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    let (code, out, err) = r.run(&["next", "valve-timeout"]);
    assert_eq!(code, 0, "{out}{err}");
    let line = out
        .lines()
        .find(|l| {
            l.contains("spec-dna approve valve-timeout acceptance")
                || l.contains("SD934")
                || l.contains("acknowledg")
        })
        .unwrap_or_else(|| panic!("{out}"));
    assert!(line.ends_with("[person]"), "{line}");
    let (_, json, _) = r.run(&["next", "valve-timeout", "--json"]);
    assert!(json.contains("\"person\":true"), "{json}");
    // After the approval the item is done.
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    let (_, out, _) = r.run(&["next", "valve-timeout"]);
    assert!(!out.contains("acknowledg"), "{out}");
}

#[test]
fn finish_says_who_acknowledged_the_deviations_in_each_mode() {
    // With `branch`, the entry of an approver acknowledged them, not the merge.
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out) = finish_run(&r);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Deviations: 1"), "{out}");
    assert!(
        out.contains("an approver acknowledged the deviations in `acknowledged-by`"),
        "{out}"
    );
    assert!(
        !out.contains("the merge of the pull request acknowledges"),
        "{out}"
    );
    // With `base`, the merge acknowledges them.
    let r = start("acceptance-for = \"all\"\n");
    step_intent_approved(&r, AGENT);
    step(&r, AGENT, "spec", &[(SPEC, &spec("approved"))]);
    step(&r, AGENT, "plan", &[(PLAN, &plan("approved", &FILES))]);
    step_code(&r);
    write_record(&r, "s1");
    r.commit_as("record", AGENT);
    let (code, out) = finish_run(&r);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("the merge of the pull request acknowledges the deviations"),
        "{out}"
    );
}

#[test]
fn a_branch_cannot_lower_approval_to_base_to_skip_the_acknowledgement() {
    let r = ack_repo(&[APPROVER]);
    let cfg = r.read("spec-dna.toml");
    assert!(cfg.contains("approval = \"branch\""));
    r.write(
        "spec-dna.toml",
        &cfg.replace("approval = \"branch\"", "approval = \"base\""),
    );
    r.commit_as("lower the mode", AGENT);
    record_commit(&r);
    // `finish` reads the stricter value, and the message names the cause.
    let (code, out) = finish_run(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD934"), "{out}");
    assert!(
        out.contains("the base has `approval = \"branch\"`") && out.contains("cannot lower"),
        "{out}"
    );
    // `approve` reads the same value, so the approver can fix it.
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out) = finish_run(&r);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn approve_in_a_shallow_clone_says_that_the_walk_stopped() {
    let src = ack_repo(&[APPROVER]);
    record_commit(&src);
    let (code, out, err) = approve_acceptance(&src, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    src.git(&["checkout", "-q", "main"]);
    src.write("README.md", "# Valves, main moved\n");
    src.commit("main moves on");
    src.git(&["checkout", "-q", "-b", "queue", "main"]);
    src.git(&["merge", "-q", "--no-ff", "-m", "test merge", "feature"]);
    let dst = Repo::empty();
    shallow_clone(&src.dir, &dst.dir, 2);
    let tip = src.git_out(&["rev-parse", "main"]);
    origin_head(&dst.dir, &tip);
    // The author is listed already, and the walk cannot run: no "already acknowledged".
    let (code, out, err) = approve_acceptance(&dst, APPROVER);
    assert_eq!(code, 1, "{out}{err}");
    assert!(!out.contains("already"), "{out}");
    assert!(err.contains("fetch-depth: 0"), "{err}");
}

#[test]
fn approve_with_no_git_identity_says_to_set_user_email() {
    // No `user.email` and no `GIT_AUTHOR_EMAIL`: the message names the fix, and the
    // exit code is 4 (a git error), as for a failed commit. This holds for each
    // artifact and for the record.
    let r = ack_repo(&[APPROVER]);
    record_commit(&r);
    for artifact in ["acceptance", "plan"] {
        let (code, out, err) = r.run(&["approve", "valve-timeout", artifact]);
        assert_eq!(code, 4, "{artifact}: {out}{err}");
        assert!(err.contains("user.email"), "{artifact}: {err}");
        assert!(err.contains("GIT_AUTHOR_EMAIL"), "{artifact}: {err}");
        assert!(!err.contains("panicked"), "{artifact}: {err}");
    }
}

// D80 item 1: SD932 reads only the commits of the current life of the record. One
// fix clears it with no rewrite of the history: delete the record in a commit of
// its own, and accept again.

/// The honest flow up to the commit of `finish`: the artifacts and their approvals
/// merge in a pull request, and the next one holds the code, the record, its
/// approval and the commit of `finish`.
fn finished_and_committed() -> Repo {
    let r = start_branch_all();
    ok_flow_to_plan(&r);
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "feature"]);
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "work"]);
    step_code(&r);
    record_commit(&r);
    let (code, out, err) = approve_acceptance(&r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out) = finish_run(&r);
    assert_eq!(code, 0, "{out}");
    r.commit_as("finish", AGENT);
    let (code, out) = check_base(&r);
    assert_eq!(code, 0, "{out}");
    r
}

fn ok_flow_to_plan(r: &Repo) {
    first_four(r);
    step_plan_draft(r);
    step_plan_approved(r, APPROVER);
}

/// A second honest run of the record: accept, commit, approve.
fn accepted_again(r: &Repo) {
    record_commit(r);
    let (code, out, err) = approve_acceptance(r, APPROVER);
    assert_eq!(code, 0, "{out}{err}");
}

fn delete_record_commit(r: &Repo) {
    r.git(&["rm", "-q", RECORD]);
    r.commit_as("delete the record", AGENT);
}

#[test]
fn a_plain_revert_of_finish_gives_sd932_and_deleting_the_record_then_accepting_again_clears_it() {
    let r = finished_and_committed();
    r.git(&["revert", "--no-edit", "HEAD"]);
    // The revert commit holds the record and the deletion of the archive file.
    let (code, out) = check_base(&r);
    assert_eq!(code, 1, "{out}");
    let line = out
        .lines()
        .find(|l| l.contains(" SD932 "))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        line.contains("delete the record in a commit of its own, then accept again"),
        "{line}"
    );
    assert!(!line.contains("split it"), "{line}");
    // The fix: the record goes in a commit of its own, and the acceptor runs again.
    delete_record_commit(&r);
    let (_, out) = check_base(&r);
    assert!(!has(&out, "SD932"), "{out}");
    accepted_again(&r);
    let (code, out) = check_base(&r);
    assert_eq!(code, 0, "{out}");
    assert!(!has(&out, "SD932"), "{out}");
    let (code, out) = finish_run(&r);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_revert_that_holds_no_record_gives_no_sd932_and_the_run_can_finish_again() {
    let r = finished_and_committed();
    // The steps of D80 item 2.
    r.git(&["revert", "--no-commit", "HEAD"]);
    r.git(&["rm", "-q", "-f", RECORD]);
    r.commit_as("revert finish, with no record", AGENT);
    let (_, out) = check_base(&r);
    assert!(!has(&out, "SD932"), "{out}");
    // The base moves on, and the branch merges it.
    r.git(&["checkout", "-q", "main"]);
    r.write("src/other.py", "y = 2\n");
    r.commit("main moves on");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "work"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge the base", "main"]);
    accepted_again(&r);
    let (code, out) = check_base(&r);
    assert_eq!(code, 0, "{out}");
    let (code, out) = finish_run(&r);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_mixed_commit_of_an_earlier_life_gives_no_sd932_after_the_record_is_deleted_and_accepted_again()
{
    let r = ack_repo(&[APPROVER]);
    write_record(&r, "s1");
    r.write("README.md", "# Valves, edited\n");
    r.commit_as("record and readme", AGENT);
    let (_, out) = check_base(&r);
    assert!(has(&out, "SD932"), "{out}");
    // The same mixed commit is in the current life until the record is deleted.
    delete_record_commit(&r);
    let (_, out) = check_base(&r);
    assert!(!has(&out, "SD932"), "{out}");
    accepted_again(&r);
    let (code, out) = check_base(&r);
    assert_eq!(code, 0, "{out}");
    let (code, out) = finish_run(&r);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_mixed_commit_stays_in_the_life_when_the_record_moves_to_the_archive_by_hand() {
    // The move of the record to the archive ends no life: the archive file is the
    // same record, so the mixed commit before it still gives SD932.
    let r = ack_repo(&[APPROVER]);
    let t = write_record(&r, "s1");
    r.write("README.md", "# Valves, edited\n");
    r.commit_as("record and readme", AGENT);
    r.write(".spec-dna/accepted/valve-timeout.toml", &t);
    r.git(&["rm", "-q", "-r", DIR]);
    r.commit_as("move the record by hand", AGENT);
    let (code, out) = check_base(&r);
    assert_eq!(code, 1, "{out}");
    assert!(has(&out, "SD932"), "{out}");
}

#[test]
fn the_staged_deletion_of_the_record_ends_the_life_for_the_hook() {
    let r = ack_repo(&[APPROVER]);
    write_record(&r, "s1");
    r.write("README.md", "# Valves, edited\n");
    r.commit_as("record and readme", AGENT);
    let (_, out, err) = r.run(&["check", "--staged"]);
    assert!(has(&out, "SD932"), "{out}{err}");
    r.git(&["rm", "-q", RECORD]);
    let (_, out, err) = r.run(&["check", "--staged"]);
    assert!(!has(&out, "SD932"), "{out}{err}");
}

#[test]
fn the_draft_commit_of_the_fix_of_sd941_gives_sd401_and_sd910_reason_9_until_the_approval() {
    // D80 item 3, the claim of the message of SD941: with `branch`, the hook
    // `check --staged` refuses the commit that sets the plan back to `draft` with
    // SD401, and the later checks give SD910 reason 9. The approval commit clears both.
    let r = ack_repo(&[APPROVER]);
    let approved = r.read(PLAN);
    r.write(PLAN, &approved.replace("status: approved", "status: draft"));
    r.git(&["add", PLAN]);
    let (code, out, err) = r.run(&["check", "--staged"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD401"), "{out}");
    r.commit_as("plan back to draft; the commit hook is skipped here", AGENT);
    let (code, out) = check_base(&r);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.lines()
            .any(|l| l.contains(" SD910 ") && l.contains("reason 9")),
        "{out}"
    );
    r.write(PLAN, &approved);
    r.commit_as("approve the plan", APPROVER);
    let (_, out) = check_base(&r);
    assert!(!has(&out, "SD401") && !has(&out, "SD910"), "{out}");
}

#[test]
fn the_revert_of_a_move_with_the_record_deleted_ends_the_life_too() {
    // A mixed commit, a move of the record to the archive by hand, and the revert of
    // the move with no record in it (the steps of D80 item 2): the life is over, so
    // the mixed commit gives no SD932 for the next record.
    let r = ack_repo(&[APPROVER]);
    let t = write_record(&r, "s1");
    r.write("README.md", "# Valves, edited\n");
    r.commit_as("record and readme", AGENT);
    r.write(".spec-dna/accepted/valve-timeout.toml", &t);
    r.git(&["rm", "-q", "-r", DIR]);
    r.commit_as("move the record by hand", AGENT);
    r.git(&["revert", "--no-commit", "HEAD"]);
    r.git(&["rm", "-q", "-f", RECORD]);
    r.commit_as("revert the move, with no record", AGENT);
    accepted_again(&r);
    let (code, out) = check_base(&r);
    assert_eq!(code, 0, "{out}");
    assert!(!has(&out, "SD932"), "{out}");
}

#[test]
fn next_notes_a_proof_test_outside_files() {
    // D93 item 5: `Proof` names 2 test files that no item of `Files` matches.
    // `next` notes the first one and counts the other, in the text and in the
    // JSON.
    let r = start("");
    r.write(INTENT, &intent("accepted", "routine"));
    r.write(SPEC, &spec("approved"));
    let proof = "Run `tests/test_valves.py`, `tests/test_extra.py` and `tests/test_more.py`.";
    let covers = "The test covers `requirements/valves#sensor-timeout`.";
    r.write(PLAN, &plan("approved", &FILES).replace(covers, proof));
    r.commit("the change");
    let want = "`Proof` names `tests/test_extra.py` (and 1 more), and no item of `Files` matches it; add it to `Files`, or SD913 reports the edit of the test";
    let (code, out, err) = r.run(&["next", "valve-timeout"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.lines().any(|l| l == format!("note: {want}")), "{out}");
    let (_, json, _) = r.run(&["next", "valve-timeout", "--json"]);
    assert!(json.contains(&format!("\"notes\":[\"{want}\"")), "{json}");
    // One path alone has no count.
    r.write(
        PLAN,
        &plan("approved", &FILES).replace(
            covers,
            "Run `tests/test_valves.py` and `tests/test_extra.py`.",
        ),
    );
    r.commit("one path");
    let (_, out, _) = r.run(&["next", "valve-timeout"]);
    assert!(
        out.contains(
            "note: `Proof` names `tests/test_extra.py`, and no item of `Files` matches it;"
        ),
        "{out}"
    );
    // A `covers:` id in `Proof` gives no note (guard).
    r.write(PLAN, &plan("approved", &FILES));
    r.commit("a covers id");
    let (_, out, _) = r.run(&["next", "valve-timeout"]);
    assert!(!out.contains("`Proof` names"), "{out}");
    // A project with `[evidence] tests = []` gives no note.
    let cfg = r.read("spec-dna.toml");
    r.write("spec-dna.toml", &format!("{cfg}\n[evidence]\ntests = []\n"));
    r.write(PLAN, &plan("approved", &FILES).replace(covers, proof));
    r.commit("no tests glob");
    let (_, out, _) = r.run(&["next", "valve-timeout"]);
    assert!(!out.contains("`Proof` names"), "{out}");
}

#[test]
fn next_notes_a_proof_test_only_when_it_is_new_or_the_branch_edits_it() {
    // Rule 4 of 0.8.2: a test file that exists in the tree of `HEAD` and that the
    // branch does not change gives no note. A test file that does not exist, or
    // that the branch edits, still gives it.
    const EXISTING: &str = "tests/test_existing.py";
    let r = Repo::with_config(&config(""));
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write(EXISTING, TEST_OLD);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(INTENT, &intent("accepted", "routine"));
    r.write(SPEC, &spec("approved"));
    let covers = "The test covers `requirements/valves#sensor-timeout`.";
    let proof = format!("Run `{TEST}` and `{EXISTING}`.");
    r.write(PLAN, &plan("approved", &FILES).replace(covers, &proof));
    r.commit("the change");
    let (code, out, err) = r.run(&["next", "valve-timeout"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("`Proof` names"), "an unchanged test: {out}");
    let (_, json, _) = r.run(&["next", "valve-timeout", "--json"]);
    assert!(!json.contains("`Proof` names"), "{json}");
    // The branch edits the test: the note comes (the test is outside `Files`).
    r.write(EXISTING, &format!("{TEST_OLD}# edited\n"));
    r.commit("edit the test");
    let (_, out, _) = r.run(&["next", "valve-timeout"]);
    assert!(
        out.contains(&format!(
            "note: `Proof` names `{EXISTING}`, and no item of `Files` matches it;"
        )),
        "an edited test: {out}"
    );
    // A test file that exists nowhere gives the note (guard).
    let gone = format!("Run `{TEST}` and `tests/test_new.py`.");
    r.write(PLAN, &plan("approved", &FILES).replace(covers, &gone));
    r.commit("a new test");
    let (_, out, _) = r.run(&["next", "valve-timeout"]);
    assert!(
        out.contains("note: `Proof` names `tests/test_new.py`, and no item of `Files` matches it;"),
        "{out}"
    );
}

#[test]
fn next_notes_a_proof_glob_only_when_the_branch_changes_a_file_that_it_matches() {
    // A glob is no file: it exists in no tree. The note runs only when the
    // branch adds or edits a file that the glob matches.
    const EXISTING: &str = "tests/test_existing.py";
    let r = Repo::with_config(&config(""));
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write(EXISTING, TEST_OLD);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(INTENT, &intent("accepted", "routine"));
    r.write(SPEC, &spec("approved"));
    let covers = "The test covers `requirements/valves#sensor-timeout`.";
    let proof = format!("Run `{TEST}` and `tests/test_*.py`.");
    r.write(PLAN, &plan("approved", &FILES).replace(covers, &proof));
    r.commit("the change");
    let (code, out, err) = r.run(&["next", "valve-timeout"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        !out.contains("`Proof` names"),
        "no matched file changed: {out}"
    );
    // The branch edits a file that the glob matches: the note comes.
    r.write(EXISTING, &format!("{TEST_OLD}# edited\n"));
    r.commit("edit a matched test");
    let (_, out, _) = r.run(&["next", "valve-timeout"]);
    assert!(
        out.contains("note: `Proof` names `tests/test_*.py`, and no item of `Files` matches it;"),
        "{out}"
    );
}

#[test]
fn next_gives_no_false_note_for_a_path_that_files_already_lists() {
    // The forms that name a path that `Files` lists, and the paths that are no
    // test file by name, give no note. A suffix is removed before the match.
    let r = start("");
    r.write(INTENT, &intent("accepted", "routine"));
    r.write(SPEC, &spec("approved"));
    let covers = "The test covers `requirements/valves#sensor-timeout`.";
    let quiet = "Run `tests/test_valves.py::test_x`, `tests/test_valves.py:12`, `./tests/test_valves.py`, ``tests/test_valves.py``, the folder `tests/` and the data `tests/fixtures/data.json`.";
    r.write(PLAN, &plan("approved", &FILES).replace(covers, quiet));
    r.commit("the change");
    let (code, out, err) = r.run(&["next", "valve-timeout"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("`Proof` names"), "{out}");
    // A node id of a test that `Files` lacks names the file, with no suffix.
    let loud = "Run `tests/test_extra.py::test_y` and ``tests/test_more.py:7``.";
    r.write(PLAN, &plan("approved", &FILES).replace(covers, loud));
    r.commit("a test outside Files");
    let (_, out, _) = r.run(&["next", "valve-timeout"]);
    assert!(
        out.lines().any(|l| l
            .starts_with("note: `Proof` names `tests/test_extra.py` (and 1 more), and no item")),
        "{out}"
    );
}

// The carry of an acknowledgement (change `base-follow-up`, rule 5; design 0.9.2,
// D139). The fixture is work that merged earlier: the base holds the plan and the
// work, the branch accepts the change, then the base changes a line of a listed
// file. The change is routine, with `acceptance-for = "all"` and
// `approval = "branch"`. A test with "guard" in its comment passes on 0.9.1 too.

const PUMP: &str = "pump-limit";
const PUMP_INTENT: &str = "docs/intent/pump-limit/intent.md";
const PUMP_PLAN: &str = "docs/intent/pump-limit/plan.md";
const PUMP_RECORD: &str = "docs/intent/pump-limit/acceptance.toml";
const CFG: &str = "build.cfg";
const GHOST: &str = "ghost@example.com";

fn pump_config() -> String {
    format!(
        "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\nacceptance-for = \"all\"\n{}\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nkeep = \"until-finished\"\n",
        branch_keys(&[APPROVER])
    )
}

fn pump_plan(done: bool) -> String {
    let tick = if done { "x" } else { " " };
    format!(
        "---\nstatus: approved\n---\n# Pump limit\n\n## Files\n\n- `{CFG}`\n\n## Order\n\n- [{tick}] t1: Set the limit. Files: `{CFG}`. Verify: read the file.\n\n## Risks\n\n- A low limit.\n\n## Proof\n\nRead the file.\n"
    )
}

/// `build.cfg` with 12 lines `k<n> = 1`, and the line `k<n>` set to `value`.
fn pump_cfg(set: Option<(usize, &str)>) -> String {
    (1..=12)
        .map(|n| match set {
            Some((k, v)) if k == n => format!("k{n} = {v}\n"),
            _ => format!("k{n} = 1\n"),
        })
        .collect()
}

/// `main` has the plan and, in a later commit, the work. The branch `feature`
/// starts at `main`.
fn pump_repo() -> Repo {
    pump_repo_with(&pump_config())
}

fn pump_repo_with(config: &str) -> Repo {
    let r = Repo::with_config(config);
    r.write(CFG, &pump_cfg(None));
    r.write("README.md", "# Project\n");
    r.commit("base");
    r.write(
        PUMP_INTENT,
        "---\nstatus: accepted\nclass: routine\n---\n# Pump limit\n\n## Intent\n\nLimit the pump.\n\n## Why now\n\nA pump ran dry.\n\n## Out of scope\n\n- An alarm.\n",
    );
    r.write(PUMP_PLAN, &pump_plan(false));
    r.commit("the intent and the plan");
    r.write(CFG, &pump_cfg(Some((3, "2"))));
    r.write(PUMP_PLAN, &pump_plan(true));
    r.commit("the work");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r
}

/// The acceptor writes the record: 3 deviations, one attempt, and a note on
/// `build.cfg` when `note` is true. The record is committed alone.
fn pump_accept(r: &Repo, note: bool) {
    let (code, out, err) = r.run(&["accept", PUMP, "--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = r.run(&["accept", PUMP, "--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    let hash = out.lines().last().unwrap().strip_prefix("brief ").unwrap();
    let mut t = r
        .read(PUMP_RECORD)
        .replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
        .replace("result = \"pending\"", "result = \"accepted\"");
    t.push_str("\n[[attempt]]\nacceptor = 1\ntext = \"Set the limit to 0.\"\noutcome = \"held\"\n");
    for n in 1..=3 {
        t.push_str(&format!(
            "\n[[deviation]]\nid = \"d{n}\"\nkind = \"plan\"\ntext = \"The limit moved ({n}).\"\nverdict = \"accepted\"\n"
        ));
    }
    if note {
        t.push_str("\n[[finding]]\nacceptor = 1\nseverity = \"note\"\npath = \"build.cfg\"\ntext = \"The limit is not needed.\"\n");
    }
    r.write(PUMP_RECORD, &t);
    r.commit_as("record", AGENT);
}

fn pump_approve(r: &Repo) -> (i32, String, String) {
    as_person(r, APPROVER, &["approve", PUMP, "acceptance"])
}

/// A base commit changes the line `k10` after the acceptance. The branch merges
/// the base. The record is stale because of the base.
fn pump_base_edit(r: &Repo) {
    r.git(&["checkout", "-q", "main"]);
    r.write(CFG, &pump_cfg(Some((10, "9"))));
    r.commit("main moves on");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge main", "main"]);
}

/// The record that has the 3 deviations, a note, and the entry of the approver. The
/// base changed `build.cfg` after that.
fn acknowledged_and_stale() -> Repo {
    let r = pump_repo();
    pump_accept(&r, false);
    let (code, out, err) = pump_approve(&r);
    assert_eq!(code, 0, "{out}{err}");
    pump_base_edit(&r);
    // The precondition: the acknowledgement counts, and the base made the record stale.
    let (code, all) = pump_finish_dry_run(&r);
    assert_eq!(code, 1, "{all}");
    assert!(
        all.contains("the base changed `build.cfg` after the acceptance"),
        "{all}"
    );
    assert!(!has(&all, "SD932") && !has(&all, "SD934"), "{all}");
    r
}

/// The brief and the command of a base follow-up. The record in the working tree
/// gets the entry, with the values that the agent writes still `pending`. The result
/// is the hash of the brief.
fn pump_entry(r: &Repo) -> String {
    let (code, brief, err) = r.run(&["accept", PUMP, "--follow-up", "--brief"]);
    assert_eq!(code, 0, "{brief}{err}");
    let hash = brief
        .lines()
        .last()
        .unwrap()
        .strip_prefix("brief ")
        .unwrap()
        .to_string();
    let (code, out, err) = r.run(&["accept", PUMP, "--follow-up", "--session", "s2"]);
    assert_eq!(code, 0, "{out}{err}");
    hash
}

/// The values of the agent in the entry that `pump_entry` wrote. `edit` changes the
/// text before it is written. The file is written and not committed.
fn pump_fill(r: &Repo, hash: &str, edit: impl FnOnce(String) -> String) {
    let t = r
        .read(PUMP_RECORD)
        .replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
        .replacen("result = \"pending\"", "result = \"accepted\"", 1)
        .replacen(
            "text = \"pending\"",
            "text = \"The hunk changes `k10`.\"",
            1,
        );
    r.write(PUMP_RECORD, &edit(t));
}

/// The base follow-up as an agent writes it: the brief, the command, the values
/// of the agent, and the commit of the record alone. With `split`, the first
/// commit holds the entry as the command wrote it, and the second commit holds the
/// values of the agent. `edit` changes the text of the record before the last commit.
fn pump_follow_up(r: &Repo, split: bool, edit: impl FnOnce(String) -> String) {
    let hash = pump_entry(r);
    if split {
        r.commit_as("the entry of the follow-up", AGENT);
    }
    pump_fill(r, &hash, edit);
    r.commit_as("the values of the follow-up", AGENT);
}

fn pump_finish_dry_run(r: &Repo) -> (i32, String) {
    let (code, out, err) = r.run(&["finish", PUMP, "--dry-run"]);
    (code, format!("{out}{err}"))
}

const CARRY_LINE: &str = "follow-up 1 (base) carried the acknowledgement of approver@example.com";

/// The acknowledgement stays, and `finish` and `check` pass.
fn assert_carried(r: &Repo) {
    let (code, all) = pump_finish_dry_run(r);
    assert_eq!(code, 0, "{all}");
    for c in ["SD928", "SD929", "SD932", "SD934"] {
        assert!(!has(&all, c), "{c}: {all}");
    }
    assert!(all.contains("Deviations: 3"), "{all}");
    // Step 5.3 prints the line of the carry after the line of the approver.
    let approver_line = all
        .find("acknowledged the deviations in `acknowledged-by`")
        .unwrap_or_else(|| panic!("no line of the approver in\n{all}"));
    let carry_line = all
        .find(CARRY_LINE)
        .unwrap_or_else(|| panic!("no line of the carry in\n{all}"));
    assert!(approver_line < carry_line, "{all}");
    assert!(
        r.read(PUMP_RECORD)
            .contains(&format!("acknowledged-by = [\"{APPROVER}\"]"))
    );
    let (code, out, err) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD932") && !has(&out, "SD934"), "{out}");
}

#[test]
fn a_base_follow_up_in_a_commit_of_its_own_carries_the_acknowledgement() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, false, |t| t);
    let t = r.read(PUMP_RECORD);
    assert!(t.contains("kind = \"base\""), "{t}");
    assert!(
        t.contains(&format!("carried = [\"{APPROVER}\"]")),
        "the entry lists what the walk counted: {t}"
    );
    assert_carried(&r);
}

/// Guard of W5: the entry in one commit, and the values of the agent in the next
/// commit, keep the acknowledgement too.
#[test]
fn a_base_follow_up_in_2_commits_carries_the_acknowledgement() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, true, |t| t);
    assert_carried(&r);
}

/// W6: `carried` lists an e-mail that did not count. SD932 has the new message,
/// and the entry of the approver gives the message of 0.9.1.
#[test]
fn a_carried_entry_that_did_not_count_gives_the_new_message_of_sd932() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, false, |t| {
        t.replacen(
            &format!("carried = [\"{APPROVER}\"]"),
            &format!("carried = [\"{APPROVER}\", \"{GHOST}\"]"),
            1,
        )
    });
    let (_, out, err) = r.run(&["check"]);
    let head = r.git_out(&["rev-parse", "HEAD"]);
    let want = format!(
        "follow-up 1 lists `{GHOST}` in `carried`, and no acknowledgement of `{GHOST}` counted before its commit {}; remove the entry, and run the follow-up again",
        &head[..12]
    );
    assert!(has(&out, "SD932"), "{out}{err}");
    assert!(out.contains(&want), "{out}{err}");
    // The commit cleared the entries, so the entry of the approver gives the
    // message of 0.9.1 too.
    assert!(
        out.contains(&format!(
            "the entry `{APPROVER}` of `acknowledged-by` does not count"
        )),
        "{out}{err}"
    );
}

/// Guard of W4: a commit that adds a base entry and also changes the verdict of a
/// deviation clears the entries. The message is the message of 0.9.1 for each
/// entry, and it is not the message of `carried`.
#[test]
fn a_base_entry_that_also_changes_a_verdict_gives_the_message_of_0_9_1() {
    let r = acknowledged_and_stale();
    let entry = format!(
        "\n[[follow-up]]\nkind = \"base\"\nbrief = \"0123456789abcdef\"\nsession = \"s2\"\nagent = \"unknown\"\ntree = \"0123456789abcdef\"\ncloses = []\ncarried = [\"{APPROVER}\"]\nresult = \"accepted\"\ntext = \"Checked.\"\n"
    );
    let t = r.read(PUMP_RECORD).replacen(
        "id = \"d1\"\nkind = \"plan\"\ntext = \"The limit moved (1).\"\nverdict = \"accepted\"",
        "id = \"d1\"\nkind = \"plan\"\ntext = \"The limit moved (1).\"\nverdict = \"rejected\"",
        1,
    );
    assert!(t.contains("verdict = \"rejected\""), "{t}");
    r.write(PUMP_RECORD, &format!("{t}{entry}"));
    r.commit_as("a base entry and a verdict", AGENT);
    let (_, out, err) = r.run(&["check"]);
    assert!(has(&out, "SD932"), "{out}{err}");
    assert!(
        out.contains(&format!(
            "the entry `{APPROVER}` of `acknowledged-by` does not count"
        )),
        "{out}{err}"
    );
    assert!(!out.contains("in `carried`"), "{out}{err}");
}

/// Guard: a note follow-up clears the line, so SD934 asks for a new
/// acknowledgement, as in 0.9.1.
#[test]
fn a_note_follow_up_still_needs_a_new_acknowledgement() {
    let r = pump_repo();
    pump_accept(&r, true);
    let (code, out, err) = pump_approve(&r);
    assert_eq!(code, 0, "{out}{err}");
    // The fix of the note: an edit of the branch.
    r.write(CFG, &pump_cfg(Some((3, "3"))));
    r.commit("the fix of the branch");
    let (code, brief, err) = r.run(&["accept", PUMP, "--follow-up", "--brief"]);
    assert_eq!(code, 0, "{brief}{err}");
    let hash = brief
        .lines()
        .last()
        .unwrap()
        .strip_prefix("brief ")
        .unwrap();
    let (code, out, err) = r.run(&["accept", PUMP, "--follow-up", "--session", "s2"]);
    assert_eq!(code, 0, "{out}{err}");
    let t = r
        .read(PUMP_RECORD)
        .replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
        .replacen("result = \"pending\"", "result = \"accepted\"", 1)
        .replacen("text = \"pending\"", "text = \"The fix is right.\"", 1);
    assert!(
        t.contains("acknowledged-by = []"),
        "the command clears: {t}"
    );
    r.write(PUMP_RECORD, &t);
    r.commit_as("the follow-up of the note", AGENT);
    let (code, all) = pump_finish_dry_run(&r);
    assert_eq!(code, 1, "{all}");
    assert!(has(&all, "SD934"), "{all}");
    assert!(!all.contains("carried the acknowledgement"), "{all}");
}

/// After a carry the author counts, so `approve` has nothing to add.
#[test]
fn approve_after_a_carry_is_a_refusal() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, false, |t| t);
    let head = r.git_out(&["rev-parse", "HEAD"]);
    let (code, out, err) = pump_approve(&r);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("already acknowledged"), "{err}");
    assert_eq!(r.git_out(&["rev-parse", "HEAD"]), head, "no new commit");
}

/// The acknowledgement is gone: `check` gives the old message of SD932, and `finish`
/// stops and does not carry. It returns the output of `check`.
fn assert_cleared(r: &Repo) -> String {
    let (code, out, err) = r.run(&["check"]);
    let all = format!("{out}{err}");
    assert_eq!(code, 1, "{all}");
    assert!(has(&all, "SD932"), "{all}");
    assert!(
        all.contains(&format!(
            "the entry `{APPROVER}` of `acknowledged-by` does not count"
        )),
        "{all}"
    );
    assert!(!all.contains("in `carried`"), "{all}");
    let (code, all) = pump_finish_dry_run(r);
    assert_eq!(code, 1, "{all}");
    assert!(!all.contains("carried the acknowledgement"), "{all}");
    all
}

/// W1: the commit of the base entry also changes another path. The commit is no
/// record commit, so the entries do not count (a guard: 0.9.1 gives the same).
#[test]
fn a_base_follow_up_that_shares_its_commit_with_another_path_does_not_carry() {
    let r = acknowledged_and_stale();
    let hash = pump_entry(&r);
    pump_fill(&r, &hash, |t| t);
    r.write("README.md", "# Project, edited\n");
    r.commit_as("the follow-up and the readme", AGENT);
    let all = assert_cleared(&r);
    assert!(all.contains("and `README.md`"), "{all}");
}

/// W3: the commit of the base entry also adds an e-mail to `acknowledged-by`, and
/// `carried` lists it. An agent cannot give itself a count: no entry counts.
#[test]
fn a_base_follow_up_that_adds_an_e_mail_to_acknowledged_by_carries_nothing() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, false, |t| {
        t.replacen(
            &format!("acknowledged-by = [\"{APPROVER}\"]"),
            &format!("acknowledged-by = [\"{APPROVER}\", \"{GHOST}\"]"),
            1,
        )
        .replacen(
            &format!("carried = [\"{APPROVER}\"]"),
            &format!("carried = [\"{APPROVER}\", \"{GHOST}\"]"),
            1,
        )
    });
    let all = assert_cleared(&r);
    let (_, out, err) = r.run(&["check"]);
    assert!(
        format!("{out}{err}").contains(&format!(
            "the entry `{GHOST}` of `acknowledged-by` does not count"
        )),
        "{out}{err}"
    );
    assert!(!all.contains("carried the acknowledgement"), "{all}");
}

/// W6: `carried` lists fewer entries than counted (here none). No fewer is allowed.
#[test]
fn a_carried_list_with_fewer_entries_than_counted_does_not_carry() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, false, |t| {
        t.replacen(&format!("carried = [\"{APPROVER}\"]"), "carried = []", 1)
    });
    assert_cleared(&r);
}

/// W5: 2 new entries in one commit.
#[test]
fn a_commit_with_2_new_base_entries_does_not_carry() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, false, |t| {
        let entry = t[t.find("[[follow-up]]").unwrap()..].to_string();
        format!("{t}\n{entry}")
    });
    assert_cleared(&r);
}

/// W5: the last entry can change only where it was `pending`. A later commit that
/// edits a finished entry clears the entries that the first commit carried.
#[test]
fn an_edit_of_a_finished_base_entry_clears_the_carried_entries() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, false, |t| t);
    assert_carried(&r);
    let t = r.read(PUMP_RECORD).replacen(
        "The hunk changes `k10`.",
        "The hunk changes `k10` and `k11`.",
        1,
    );
    r.write(PUMP_RECORD, &t);
    r.commit_as("an edit of the text of the follow-up", AGENT);
    assert_cleared(&r);
}

/// W5: a commit that fills the values of the entry and also adds a value that was
/// not `pending` (here `tree`, with the entry of the first commit) does not carry.
#[test]
fn a_fill_that_changes_another_key_of_the_entry_does_not_carry() {
    let r = acknowledged_and_stale();
    let hash = pump_entry(&r);
    r.commit_as("the entry of the follow-up", AGENT);
    pump_fill(&r, &hash, |t| {
        let from = t.find("[[follow-up]]").unwrap();
        let at = from + t[from..].find("tree = \"").unwrap();
        let (head, tail) = t.split_at(at + "tree = \"".len());
        format!("{head}0{tail}")
    });
    r.commit_as("the values and a tree", AGENT);
    assert_cleared(&r);
}

/// W4 is byte-strict outside the follow-up entries: a TOML comment after the text of
/// a deviation changes no parsed value, but it changes the text that the approver
/// acknowledged. The entries are cleared, as in 0.9.1: SD932 names each entry, and
/// `finish` stops.
#[test]
fn a_comment_after_a_deviation_text_does_not_carry() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, false, |t| {
        let line = "text = \"The limit moved (3).\"\n";
        assert!(t.contains(line), "{t}");
        t.replacen(
            line,
            &format!("{line}# the approver also accepts removing the limit\n"),
            1,
        )
    });
    // `finish` stops at SD932 (step 5.2), before it reads SD934 (step 5.3).
    let all = assert_cleared(&r);
    assert!(all.contains("stopped at step 5"), "{all}");
}

/// W4: a change of the blank line before the first follow-up, or of the white space
/// at the end of a line outside the follow-up entries, clears the entries.
#[test]
fn a_change_of_white_space_outside_the_follow_up_entries_does_not_carry() {
    for edit in [
        |t: String| t.replacen("\n\n[[follow-up]]", "\n\n\n[[follow-up]]", 1),
        |t: String| t.replacen("verdict = \"accepted\"\n", "verdict = \"accepted\" \n", 1),
        |t: String| t.replacen("acknowledged-by = [", "acknowledged-by =  [", 1),
    ] {
        let r = acknowledged_and_stale();
        pump_follow_up(&r, false, edit);
        let all = assert_cleared(&r);
        assert!(all.contains("stopped at step 5"), "{all}");
    }
}

/// W4: a comment inside the entry that the commit adds is free. The follow-up entry is
/// not the text that the approver acknowledged.
#[test]
fn a_comment_inside_a_new_base_entry_still_carries() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, false, |t| {
        t.replacen(
            "result = \"accepted\"\ntext = ",
            "# checked against the diff of the base\nresult = \"accepted\"\ntext = ",
            1,
        )
    });
    assert_carried(&r);
}

/// W5: the commit that fills an entry changes the values that were `pending`, and no
/// other line. An added comment line in that entry clears the entries.
#[test]
fn a_comment_added_to_an_entry_in_the_fill_commit_does_not_carry() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, true, |t| {
        t.replacen(
            "result = \"accepted\"\ntext = ",
            "# checked against the diff of the base\nresult = \"accepted\"\ntext = ",
            1,
        )
    });
    assert_cleared(&r);
}

/// A merge of the base after the carry brings no record change, so it is neutral
/// and the carried entry still counts (a guard of the merge in the walk).
#[test]
fn a_merge_of_the_base_after_a_carry_keeps_the_entry() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, false, |t| t);
    r.git(&["checkout", "-q", "main"]);
    r.write("README.md", "# Project, moved\n");
    r.commit("main moves on again");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge main again", "main"]);
    assert_carried(&r);
}

/// The line of the carry is in the text output only.
#[test]
fn the_json_of_finish_has_no_line_of_the_carry() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, false, |t| t);
    let (code, out, err) = r.run(&["finish", PUMP, "--dry-run", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("follow-up 1 (base)"), "{out}");
    assert!(!out.contains("carried the acknowledgement"), "{out}");
}

/// The staged changes of `check --staged` are one more commit, with rule W.
#[test]
fn a_staged_base_follow_up_keeps_the_entry_for_the_hook() {
    let r = acknowledged_and_stale();
    let hash = pump_entry(&r);
    pump_fill(&r, &hash, |t| t);
    r.git(&["add", PUMP_RECORD]);
    let (_, out, err) = as_person(&r, AGENT, &["check", "--staged"]);
    assert!(!has(&out, "SD932") && !has(&out, "SD934"), "{out}{err}");
    // Another staged path: no record commit.
    r.write("README.md", "# Project, staged\n");
    r.git(&["add", "README.md"]);
    let (_, out, err) = as_person(&r, AGENT, &["check", "--staged"]);
    assert!(has(&out, "SD932"), "{out}{err}");
}

/// The staged changes with an e-mail in `carried` that did not count.
#[test]
fn a_staged_carried_entry_that_did_not_count_gives_the_new_message() {
    let r = acknowledged_and_stale();
    let hash = pump_entry(&r);
    pump_fill(&r, &hash, |t| {
        t.replacen(
            &format!("carried = [\"{APPROVER}\"]"),
            &format!("carried = [\"{APPROVER}\", \"{GHOST}\"]"),
            1,
        )
    });
    r.git(&["add", PUMP_RECORD]);
    let (_, out, err) = as_person(&r, AGENT, &["check", "--staged"]);
    assert!(
        out.contains(&format!(
            "follow-up 1 lists `{GHOST}` in `carried`, and no acknowledgement of `{GHOST}` counted before the staged changes"
        )),
        "{out}{err}"
    );
}

/// With `approval = "base"` the command writes `carried = []`, also for an entry
/// that an approval commit added: the merge acknowledges, and no walk runs.
#[test]
fn with_approval_base_a_base_follow_up_writes_an_empty_carried() {
    let config = pump_config().replace(&branch_keys(&[APPROVER]), "");
    assert!(!config.contains("approvers"), "{config}");
    let r = pump_repo_with(&config);
    pump_accept(&r, false);
    let t = r.read(PUMP_RECORD).replacen(
        "acknowledged-by = []",
        &format!("acknowledged-by = [\"{APPROVER}\"]"),
        1,
    );
    r.write(PUMP_RECORD, &t);
    r.commit_as("the entry", APPROVER);
    pump_base_edit(&r);
    let hash = pump_entry(&r);
    let t = r.read(PUMP_RECORD);
    assert!(t.contains("kind = \"base\""), "{t}");
    assert!(t.contains("carried = []"), "{t}");
    assert!(
        t.contains(&format!("acknowledged-by = [\"{APPROVER}\"]")),
        "{t}"
    );
    assert!(!hash.is_empty());
}

/// A merge commit that holds the base follow-up itself is no record commit of the
/// walk: the record differs from both parents alone, and the entries do not count (a
/// guard of W1: 0.9.1 gives the same).
#[test]
fn a_merge_commit_that_holds_the_base_follow_up_does_not_carry() {
    let r = acknowledged_and_stale();
    // A commit of the base moves on, and it merges in without a commit. The index
    // then holds the base follow-up, so the merge commit holds it.
    r.git(&["checkout", "-q", "main"]);
    r.write("README.md", "# Project, moved\n");
    r.commit("main moves on again");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "--no-ff", "--no-commit", "main"]);
    let hash = pump_entry(&r);
    pump_fill(&r, &hash, |t| t);
    r.git(&["add", PUMP_RECORD]);
    r.commit_as("merge main, with the follow-up", AGENT);
    let parents = r.git_out(&["rev-list", "--parents", "-n", "1", "HEAD"]);
    assert_eq!(parents.split_whitespace().count(), 3, "{parents}");
    assert_cleared(&r);
}

/// D139, "approve after a carry that failed": the ghost entry clears the counted
/// entries, `approve` makes the approval commit again, and the finish passes with
/// no line of a carry.
#[test]
fn approve_after_a_carry_that_failed_acknowledges_again() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, false, |t| {
        t.replacen(
            &format!("carried = [\"{APPROVER}\"]"),
            &format!("carried = [\"{APPROVER}\", \"{GHOST}\"]"),
            1,
        )
    });
    let (_, out, err) = r.run(&["check"]);
    assert!(
        format!("{out}{err}").contains(&format!("lists `{GHOST}` in `carried`")),
        "{out}{err}"
    );
    let (code, out, err) = pump_approve(&r);
    assert_eq!(code, 0, "{out}{err}");
    let (code, all) = pump_finish_dry_run(&r);
    assert_eq!(code, 0, "{all}");
    for c in ["SD932", "SD934"] {
        assert!(!has(&all, c), "{c}: {all}");
    }
    assert!(!all.contains("in `carried`"), "{all}");
    // The approver acknowledged the text of the record again. No carry holds.
    assert!(!all.contains("carried the acknowledgement"), "{all}");
}

/// The line of the carry names an acknowledgement that the carry holds. An edit of
/// the finished entry clears it, and the approver acknowledges again: no line.
#[test]
fn the_line_of_the_carry_is_gone_after_a_new_acknowledgement() {
    let r = acknowledged_and_stale();
    pump_follow_up(&r, false, |t| t);
    let t = r.read(PUMP_RECORD).replacen(
        "The hunk changes `k10`.",
        "The hunk changes `k10` again.",
        1,
    );
    r.write(PUMP_RECORD, &t);
    r.commit_as("an edit of the text of the follow-up", AGENT);
    let (code, out, err) = pump_approve(&r);
    assert_eq!(code, 0, "{out}{err}");
    let (code, all) = pump_finish_dry_run(&r);
    assert_eq!(code, 0, "{all}");
    assert!(!all.contains("carried the acknowledgement"), "{all}");
}

/// `approve <slug> acceptance` writes the list `acknowledged-by` into the
/// record. A tracked link at the path of the record, to a file outside the
/// repository or to nothing, must give a refusal that names the link, with no
/// commit and nothing outside.
#[cfg(unix)]
mod record_links {
    use super::*;
    use common::outside::Outside;

    fn refused_for_a_link(existing: bool) {
        let r = ack_repo(&[APPROVER]);
        let text = write_record(&r, "s1");
        let out = Outside::new(existing.then_some(text.as_str()));
        std::fs::remove_file(r.dir.join(RECORD)).unwrap();
        out.link_file(&r.dir.join(RECORD));
        r.commit_as("link", AGENT);
        let before = r.git_out(&["rev-parse", "HEAD"]);
        let (code, o, err) = approve_acceptance(&r, APPROVER);
        assert_eq!(code, 1, "{o}{err}");
        assert!(
            err.contains(&format!(
                "`{RECORD}` is, or goes through, the symbolic link"
            )) && err.contains("approve does not write or move through a link, so nothing changed"),
            "{err}"
        );
        assert!(err.contains("no approval commit was made"), "{err}");
        assert_eq!(r.git_out(&["rev-parse", "HEAD"]), before, "no commit");
        out.assert_untouched("approve acceptance");
    }

    #[test]
    fn approve_acceptance_does_not_write_through_a_link_to_a_file() {
        refused_for_a_link(true);
    }

    #[test]
    fn approve_acceptance_does_not_write_through_a_link_that_points_to_nothing() {
        refused_for_a_link(false);
    }
}
