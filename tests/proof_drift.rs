//! Integration tests of SD944, the drift of the proof (change `proof-hash`, ADR
//! 0059): a record of the new form holds the count and the hash of the bound
//! cases that passed, and `check --reports`, `finish` and a second `accept` say
//! when the tree binds other cases now. The fixtures use example names only.

mod common;

use common::*;

const SLUG: &str = "valve-timeout";
const FOLDER: &str = "docs/intent/valve-timeout";
const RECORD: &str = "docs/intent/valve-timeout/acceptance.toml";
const ARCHIVE: &str = ".spec-dna/accepted/valve-timeout.toml";
const TEST: &str = "tests/test_valves.py";
const REPORT: &str = "reports/junit.xml";

const VALVES: &str = "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **overflow**: When a bed overflows, the controller SHALL close the valve of that bed.\n";
const INTENT_TEXT: &str = "---\nstatus: accepted\nclass: routine\n---\n# Valve timeout\n\n## Intent\n\nClose the valve when a sensor times out.\n\n## Why now\n\nA valve stayed open.\n\n## Out of scope\n\n- An alarm.\n";
const SPEC_TEXT: &str = "---\nstatus: approved\n---\n# Valve timeout\n\n## Delta\n\n- ADD requirements/valves#sensor-timeout: When a sensor gives no value for 60 seconds, the controller SHALL close the valve of its bed.\n- ADD requirements/valves#sensor-alarm: When a sensor gives no value for 60 seconds, the controller SHALL raise an alarm.\n\n## Interfaces\n\nNone.\n\n## Decisions\n\nNone.\n\n## Concerns\n\n- [x] A slow sensor. Resolution: 60 seconds.\n\n## Open questions\n\n- [x] Does the valve reopen? Answer: no.\n";
// The plan lists the code only, so an edit of the test file after the record
// does not make the record stale (SD929).
const PLAN_TEXT: &str = "---\nstatus: approved\n---\n# Valve timeout\n\n## Files\n\n- `src/valves.py`\n\n## Order\n\n- [x] t1: Close the valve. Files: `src/valves.py`. Verify: the test passes.\n\n## Risks\n\n- A slow sensor.\n\n## Proof\n\nThe tests cover each requirement of the delta.\n";

fn config(profile: &str) -> String {
    format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"three-class\"\nacceptance-for = \"all\"\ngate = \"block\"\n\n[rules]\nSD608 = \"off\"\n\n[evidence]\nreports = [\"reports/*\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\n"
    )
}

/// The test file: one tagged case for each name. `timeout` names prove
/// `sensor-timeout`, and `alarm` names prove `sensor-alarm`.
fn tests_text(timeout: &[&str], alarm: &[&str]) -> String {
    let mut out =
        String::from("# covers: requirements/valves#overflow\ndef test_overflow():\n    ...\n");
    for (req, names) in [("sensor-timeout", timeout), ("sensor-alarm", alarm)] {
        for n in names {
            out.push_str(&format!(
                "\n\n# covers: requirements/valves#{req}\ndef {n}():\n    ...\n"
            ));
        }
    }
    out
}

fn report_text(timeout: &[&str], alarm: &[&str]) -> String {
    let cases: String = std::iter::once("test_overflow")
        .chain(timeout.iter().copied())
        .chain(alarm.iter().copied())
        .map(|n| format!("<testcase classname=\"tests.test_valves\" name=\"{n}\" time=\"0.01\"/>"))
        .collect();
    let n = 1 + timeout.len() + alarm.len();
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><testsuites><testsuite name=\"pytest\" errors=\"0\" failures=\"0\" skipped=\"0\" tests=\"{n}\" time=\"0.1\">{cases}</testsuite></testsuites>"
    )
}

/// Writes the cases, the report and its stamp, and commits the test file.
fn set_cases(r: &Repo, timeout: &[&str], alarm: &[&str]) {
    r.write(TEST, &tests_text(timeout, alarm));
    r.write(REPORT, &report_text(timeout, alarm));
    r.commit("cases");
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
}

/// A pull request with a plan on the base, the code, 2 cases for
/// `sensor-timeout` and 1 for `sensor-alarm`.
fn built(profile: &str) -> Repo {
    let r = Repo::with_config(&config(profile));
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", VALVES);
    r.write(
        "src/valves.py",
        "def close_valve(bed):\n    bed.valve_open = False\n",
    );
    r.write(TEST, &tests_text(&[], &[]));
    r.write("README.md", "# Project\n");
    r.write(&format!("{FOLDER}/intent.md"), INTENT_TEXT);
    r.write(&format!("{FOLDER}/spec.md"), SPEC_TEXT);
    r.write(&format!("{FOLDER}/plan.md"), PLAN_TEXT);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(
        "src/valves.py",
        "def close_valve(bed):\n    bed.valve_open = False\n\n\ndef on_sensor_timeout(bed):\n    close_valve(bed)\n",
    );
    set_cases(&r, &["test_a", "test_b"], &["test_alarm"]);
    r
}

/// Writes the record, fills it in as an acceptor does, and commits it.
fn record(r: &Repo) -> String {
    let (code, out, err) = r.run(&["accept", SLUG, "--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, brief, err) = r.run(&["accept", SLUG, "--brief"]);
    assert_eq!(code, 0, "{brief}{err}");
    let hash = brief
        .lines()
        .last()
        .unwrap()
        .strip_prefix("brief ")
        .unwrap();
    let t = r
        .read(RECORD)
        .replace("brief = \"pending\"", &format!("brief = \"{hash}\""))
        .replace("result = \"pending\"", "result = \"accepted\"");
    let t = format!(
        "{t}\n[[attempt]]\nacceptor = 1\ntext = \"Sent a NaN value.\"\noutcome = \"held\"\n"
    );
    r.write(RECORD, &t);
    r.commit("record");
    t
}

/// The lines of SD944 in the output of `check --reports`.
fn drift(r: &Repo) -> Vec<String> {
    let (_, out, err) = r.run(&["check", "--reports"]);
    format!("{out}{err}")
        .lines()
        .filter(|l| l.contains(" SD944 proof-drifted: "))
        .map(String::from)
        .collect()
}

fn notes(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.starts_with("note: the proof of"))
        .map(String::from)
        .collect()
}

#[test]
fn the_record_holds_the_count_and_a_check_with_no_change_of_the_cases_is_silent() {
    let r = built("standard");
    let t = record(&r);
    assert!(t.contains("count = 2\nhash = \""), "{t}");
    assert_eq!(drift(&r), Vec::<String>::new());
}

#[test]
fn an_added_case_gives_sd944_with_both_counts() {
    let r = built("standard");
    record(&r);
    set_cases(&r, &["test_a", "test_b", "test_c"], &["test_alarm"]);
    let d = drift(&r);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].contains("warning SD944"), "{d:?}");
    assert!(
        d[0].contains("`requirements/valves#sensor-timeout`"),
        "{d:?}"
    );
    assert!(
        d[0].contains("the record has 2 bound cases that passed, and the tree binds 3 now"),
        "{d:?}"
    );
    assert!(!d[0].contains("hash of the names differs"), "{d:?}");
    assert!(d[0].contains("The test reports hold the names"), "{d:?}");
    assert!(d[0].contains("Run the acceptor again"), "{d:?}");
}

#[test]
fn a_removed_case_gives_sd944() {
    let r = built("standard");
    record(&r);
    set_cases(&r, &["test_a"], &["test_alarm"]);
    let d = drift(&r);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(
        d[0].contains("the record has 2 bound cases that passed, and the tree binds 1 now"),
        "{d:?}"
    );
}

#[test]
fn a_renamed_case_gives_sd944_that_says_the_hash_differs() {
    let r = built("standard");
    record(&r);
    set_cases(&r, &["test_a", "test_renamed"], &["test_alarm"]);
    let d = drift(&r);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(
        d[0].contains("the record has 2 bound cases that passed, and the tree binds 2 now; the counts are equal, and the hash of the names differs"),
        "{d:?}"
    );
}

#[test]
fn a_case_that_moves_to_another_requirement_gives_sd944_for_each() {
    let r = built("standard");
    record(&r);
    set_cases(&r, &["test_a"], &["test_alarm", "test_b"]);
    let d = drift(&r);
    assert_eq!(d.len(), 2, "{d:?}");
    assert!(
        d.iter()
            .any(|l| l.contains("`requirements/valves#sensor-alarm`")
                && l.contains("the record has 1 bound case that passed, and the tree binds 2 now"))
    );
    assert!(
        d.iter()
            .any(|l| l.contains("`requirements/valves#sensor-timeout`")
                && l.contains(
                    "the record has 2 bound cases that passed, and the tree binds 1 now"
                ))
    );
}

#[test]
fn plain_check_reads_no_report_and_gives_no_sd944() {
    let r = built("standard");
    record(&r);
    set_cases(&r, &["test_a"], &["test_alarm"]);
    let (_, out, err) = r.run(&["check"]);
    assert!(!format!("{out}{err}").contains("SD944"), "{out}{err}");
}

#[test]
fn a_record_of_the_old_form_gives_no_sd944() {
    let r = built("standard");
    let t = record(&r);
    let old = t
        .replace("count = 2\n", "cases = [\"test_a\", \"test_b\"]\n")
        .lines()
        .filter(|l| !l.starts_with("hash = "))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    r.write(RECORD, &old);
    r.commit("old form");
    set_cases(&r, &["test_a", "test_renamed", "test_c"], &["test_alarm"]);
    assert_eq!(drift(&r), Vec::<String>::new());
}

#[test]
fn lite_turns_sd944_off_and_a_rule_sets_it() {
    let lite = built("lite");
    record(&lite);
    set_cases(&lite, &["test_a"], &["test_alarm"]);
    assert_eq!(drift(&lite), Vec::<String>::new());
    let off = built("standard");
    record(&off);
    let cfg = off
        .read("spec-dna.toml")
        .replace("SD608 = \"off\"", "SD608 = \"off\"\nSD944 = \"off\"");
    off.write("spec-dna.toml", &cfg);
    off.commit("rule");
    set_cases(&off, &["test_a"], &["test_alarm"]);
    assert_eq!(drift(&off), Vec::<String>::new());
}

#[test]
fn sd944_is_a_warning_and_the_exit_code_stays_0() {
    let r = built("strict");
    record(&r);
    set_cases(&r, &["test_a"], &["test_alarm"]);
    let (code, out, err) = r.run(&["check", "--reports"]);
    assert!(out.contains("warning SD944"), "{out}{err}");
    assert!(!out.contains("error SD944"), "{out}{err}");
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn finish_prints_one_note_for_each_drifted_requirement_and_does_not_stop() {
    let r = built("standard");
    record(&r);
    set_cases(&r, &["test_a", "test_renamed"], &["test_alarm"]);
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    let n = notes(&err);
    assert_eq!(n.len(), 1, "{err}");
    assert!(n[0].contains("the hash of the names differs"), "{n:?}");
    let (code, out, err) = r.run(&["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(notes(&err).len(), 1, "{err}");
}

#[test]
fn finish_with_no_drift_prints_no_note() {
    let r = built("standard");
    record(&r);
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(notes(&err), Vec::<String>::new(), "{err}");
}

#[test]
fn a_second_accept_prints_one_note_for_each_drifted_requirement_before_it_writes() {
    let r = built("standard");
    record(&r);
    set_cases(&r, &["test_a"], &["test_alarm", "test_b"]);
    let (code, out, err) = r.run(&["accept", SLUG, "--session", "s2"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(notes(&err).len(), 2, "{err}");
    assert!(out.contains("acceptor: 2"), "{out}");
    // No drift, no note.
    let quiet = built("standard");
    record(&quiet);
    let (code, out, err) = quiet.run(&["accept", SLUG, "--session", "s2"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(notes(&err), Vec::<String>::new(), "{err}");
}

#[test]
fn the_archive_of_a_finished_change_gets_no_sd944() {
    let r = built("standard");
    record(&r);
    let (code, out, err) = r.run(&["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.dir.join(ARCHIVE).exists());
    r.commit("finished");
    set_cases(&r, &["test_a"], &["test_alarm"]);
    assert_eq!(drift(&r), Vec::<String>::new());
}
