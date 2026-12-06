//! The guard of `lite` for the change `carry-fixes` (rule 14): in `lite`, the
//! output of 7 commands stays as the base of the change gave it. The fixture
//! has 2 draft documents with 3 full tags that name 2 requirements, one stamped
//! report, and one started change with an approved plan and an open task. It has
//! no case of the rules 4 to 13. The golden file `tests/golden/lite-outputs.txt`
//! was recorded before any fix. A later change of an output of `lite` changes
//! that file in the plan of its own change. To regenerate it:
//! `UPDATE_GOLDEN=1 cargo test --test lite_outputs`.

mod common;

use common::*;
use std::path::Path;

const COMMANDS: [&[&str]; 7] = [
    &["check", "--all"],
    &["check", "--all", "--json"],
    &["check", "--reports", "--all"],
    &["status"],
    &["status", "--json"],
    &["next", "dose"],
    &["next", "dose", "--json"],
];

const CONFIG: &str = "profile = \"lite\"\n\n[change]\npolicy = \"three-class\"\n\n[evidence]\nreports = [\"reports/*\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\nstale-days = 14\n";

const VALVES: &str = "---\nstatus: draft\n---\n# Valves\n\n## Requirements\n\n- **close**: The controller SHALL close the valve in 5 seconds.\n- **open**: The controller SHALL open the valve in 5 seconds.\n";
const SENSORS: &str = "---\nstatus: draft\n---\n# Sensors\n\n## Requirements\n\n- **timeout**: The controller SHALL report a sensor timeout.\n";

const TESTS: &str = "# covers: requirements/valves#close\ndef test_closes():\n    assert True\n\n# covers: requirements/valves#close\ndef test_closes_late():\n    assert True\n\n# covers: requirements/sensors#timeout\ndef test_times_out():\n    assert True\n";

const REPORT: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?><testsuites><testsuite name=\"pytest\" errors=\"0\" failures=\"0\" skipped=\"0\" tests=\"3\" time=\"0.1\"><testcase classname=\"tests.test_all\" name=\"test_closes\" time=\"0.01\"/><testcase classname=\"tests.test_all\" name=\"test_times_out\" time=\"0.01\"/><testcase classname=\"tests.test_all\" name=\"test_closes_late\" time=\"0.01\"/></testsuite></testsuites>";

const INTENT: &str =
    "---\nstatus: accepted\nclass: routine\n---\n# Dose\n\n## Intent\n\nFlush the line.\n";
const SPEC: &str = "---\nstatus: approved\n---\n# Spec\n\n## Delta\n\nNone.\n";
const PLAN: &str = "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/valves.py`\n\n## Order\n\n- [ ] t1: Edit the code. Files: `src/valves.py`. Verify: `pytest`.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n";

/// The repository: the base on `main`, then the branch `feature` with the
/// started change. The commits have a fixed date.
fn fixture() -> Repo {
    let r = Repo::with_config(CONFIG);
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", VALVES);
    r.write("docs/requirements/sensors.md", SENSORS);
    r.write("src/valves.py", "x = 1\n");
    r.write("tests/test_all.py", TESTS);
    r.write("docs/intent/dose/intent.md", INTENT);
    r.write("docs/intent/dose/spec.md", SPEC);
    r.commit_at("base", FIXTURE_DATE);
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write("docs/intent/dose/plan.md", PLAN);
    r.commit_at("start the change", FIXTURE_DATE);
    r.write("reports/junit.xml", REPORT);
    // `check --reports` reads only a report that `evidence stamp` recorded.
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    r
}

/// Replaces the parts that change from run to run: the path of the
/// repository, the version of the binary, and each commit id (full or
/// shortened to 7 characters or more).
fn mask(r: &Repo, text: &str) -> String {
    let mut out = text.to_string();
    let dir = r.dir.to_string_lossy().into_owned();
    let canonical = std::fs::canonicalize(&r.dir)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| dir.clone());
    for path in [canonical, dir] {
        out = out.replace(&path, "<DIR>");
    }
    out = out.replace(VERSION, "<VERSION>");
    for rev in ["HEAD", "main", "feature~0"] {
        let id = r.git_out(&["rev-parse", rev]);
        for len in (7..=id.len()).rev() {
            out = out.replace(&id[..len], "<COMMIT>");
        }
    }
    out
}

/// Sets the cache counters of the JSON to 0, as `tests/cli.rs` does: their
/// values depend on the state of the cache, not on the rules.
fn zero_counters(text: &str) -> String {
    let mut out = text.to_string();
    for key in ["\"parsed\":", "\"cached\":"] {
        let mut from = 0;
        while let Some(i) = out[from..].find(key) {
            let at = from + i + key.len();
            let end = at + out[at..].find([',', '}']).unwrap();
            out.replace_range(at..end, "0");
            from = at;
        }
    }
    out
}

fn record(r: &Repo) -> String {
    let mut text = String::new();
    for args in COMMANDS {
        let (code, out, err) = r.run(args);
        text.push_str(&format!("$ spec-dna {}\nexit: {code}\n", args.join(" ")));
        text.push_str("--- stdout\n");
        text.push_str(&out);
        if !out.ends_with('\n') && !out.is_empty() {
            text.push('\n');
        }
        text.push_str("--- stderr\n");
        text.push_str(&err);
        if !err.ends_with('\n') && !err.is_empty() {
            text.push('\n');
        }
        text.push('\n');
    }
    let text = mask(r, &text);
    let text = zero_counters(&text);
    format!("{}\n", text.trim_end())
}

#[test]
fn lite_outputs_match_the_golden_file_of_the_base() {
    let r = fixture();
    let actual = record(&r);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/lite-outputs.txt");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing golden lite-outputs.txt; run with UPDATE_GOLDEN=1"));
    assert_eq!(
        actual, expected,
        "golden lite-outputs.txt differs; run with UPDATE_GOLDEN=1 to accept"
    );
}

#[test]
fn the_fixture_has_the_facts_that_the_guard_needs() {
    let r = fixture();
    let (code, out, err) = r.run(&["check", "--reports", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = r.run(&["next", "dose"]);
    assert_eq!(code, 0, "{out}{err}");
    // The plan is approved and a task is open, so the stage is `build`.
    assert!(out.contains("build"), "{out}");
}
