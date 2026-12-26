//! Integration tests of the warning of `accept --brief` when the skeleton of
//! the record leaves the acceptor little room (change `accept-room-warning`;
//! ADR 0054, amendment of 2026-12-26). The size rules are also unit tests of
//! `src/accept.rs`, because the crate is a binary.
//!
//! Each fixture is a pull request, as in `accept_large.rs`. The fixtures use
//! example names only.

mod common;

use common::*;

const SLUG: &str = "valve-timeout";
const PLAN: &str = "docs/intent/valve-timeout/plan.md";
const RECORD: &str = "docs/intent/valve-timeout/acceptance.toml";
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
const PLAN_HEAD: &str = "---\nstatus: approved\n---\n# Valve timeout\n\n## Files\n\n";
const PLAN_TAIL: &str = "\n## Order\n\n- [x] t1: Close the valve. Files: `src/valves.py`. Verify: the test passes.\n\n## Risks\n\n- A slow sensor.\n\n## Proof\n\nThe test covers `requirements/valves#sensor-timeout`.\n";

fn config(change: &str) -> String {
    format!(
        "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\nacceptance-for = \"all\"\ngate = \"block\"\n{change}\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\n"
    )
}

/// The plan: the 2 globs, then each path of `paths` as an exact path, as SD923
/// asks.
fn plan_text(paths: &[String]) -> String {
    let mut files = String::from(
        "- `api/src/**`\n- `web/src/**`\n- `src/valves.py`\n- `tests/test_valves.py`\n",
    );
    for p in paths {
        files.push_str(&format!("- `{p}`\n"));
    }
    format!("{PLAN_HEAD}{files}{PLAN_TAIL}")
}

/// A pull request: the base with the code, the plan in one commit, the code in
/// the next. `paths` are the generated code paths that the change edits.
fn built(config_text: &str, paths: &[String]) -> Repo {
    let r = Repo::with_config(config_text);
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    for p in paths {
        r.write(p, "x = 0\n");
    }
    r.write("README.md", "# Project\n");
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write("docs/intent/valve-timeout/intent.md", INTENT_TEXT);
    r.write("docs/intent/valve-timeout/spec.md", SPEC_TEXT);
    r.write(PLAN, &plan_text(paths));
    r.commit("plan");
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    for p in paths {
        r.write(p, "x = 1\n");
    }
    r.commit("code");
    r
}

fn accept(r: &Repo, args: &[&str]) -> (i32, String, String) {
    let mut a = vec!["accept", SLUG];
    a.extend_from_slice(args);
    r.run(&a)
}

/// The brief of the change, with the exit code 0.
fn brief(r: &Repo) -> String {
    let (code, out, err) = accept(r, &["--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    out
}

/// `n` generated code paths of about 47 bytes. The first 20 paths share `pad`
/// more characters, so a test can set the size of the line `paths` to the byte
/// and no path is too long for a file system.
fn paths_of(n: usize, pad: usize) -> Vec<String> {
    (0..n)
        .map(|i| {
            let extra = if i < 20 {
                "x".repeat(pad / 20 + usize::from(i < pad % 20))
            } else {
                String::new()
            };
            if i % 2 == 0 {
                format!("api/src/modules/billing-{i:03}{extra}/handlers/service.py")
            } else {
                format!("web/src/features/billing-{i:03}{extra}/handlers/view.py")
            }
        })
        .collect()
}

/// The bytes of a record skeleton without its `[[proof]]` entries: the bytes
/// that the warning counts. An entry starts with a blank line and ends before
/// the blank line of the next entry.
fn without_proofs(text: &str) -> usize {
    let mut total = 0;
    let mut rest = text;
    while let Some(i) = rest.find("\n[[proof]]\n") {
        total += i;
        let after = &rest[i + 1..];
        match after.find("\n[[") {
            Some(k) => rest = &after[k..],
            None => rest = "",
        }
    }
    total + rest.len()
}

/// The bytes of the skeleton that `accept` writes, without its proof entries,
/// for a fixture of `n` paths with `pad` more characters in the first.
fn skeleton_bytes(n: usize, pad: usize) -> usize {
    let r = built(&config(""), &paths_of(n, pad));
    let (code, out, err) = accept(&r, &[]);
    assert_eq!(code, 0, "{out}{err}");
    without_proofs(&r.read(RECORD))
}

/// The pad that gives a skeleton of exactly `want` bytes without its proof
/// entries, for `n` paths.
fn pad_for(n: usize, want: usize) -> usize {
    let base = skeleton_bytes(n, 0);
    assert!(base <= want, "{n} paths give {base} bytes, over {want}");
    want - base
}

fn warned(err: &str) -> bool {
    err.lines().any(|l| l.starts_with("warning:"))
}

#[test]
fn a_skeleton_with_room_gives_no_warning() {
    let r = built(&config(""), &paths_of(10, 0));
    let (code, out, err) = accept(&r, &["--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!warned(&err), "{err}");
    assert!(!out.contains("warning"), "{out}");
    let (_, json, jerr) = accept(&r, &["--brief", "--json"]);
    assert!(!json.contains("\"warning\""), "{json}{jerr}");
}

#[test]
fn a_skeleton_that_leaves_under_a_quarter_gives_a_warning_that_names_the_key() {
    let n = 200;
    let pad = pad_for(n, 12_289);
    let r = built(&config(""), &paths_of(n, pad));
    let (code, out, err) = accept(&r, &["--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(warned(&err), "{err}");
    assert!(err.contains("max-record-bytes"), "{err}");
    // The brief has no session, so the number is the size of the skeleton with
    // the session `unknown`, which is what `accept` writes with no `--session`.
    assert!(err.contains("12289 bytes"), "{err}");
    assert!(err.contains("16384"), "{err}");
    assert!(err.contains("4095"), "{err}");
    assert!(err.contains("paths"), "{err}");
    assert!(err.contains("65536"), "{err}");
    // The brief is on stdout, with no warning in it.
    assert!(!out.contains("warning:"), "{out}");
    assert_eq!(
        out.lines().last().unwrap().len(),
        "brief ".len() + 16,
        "{out}"
    );
}

#[test]
fn a_skeleton_that_leaves_exactly_a_quarter_gives_no_warning() {
    let n = 200;
    let pad = pad_for(n, 12_288);
    let r = built(&config(""), &paths_of(n, pad));
    let (code, out, err) = accept(&r, &["--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!warned(&err), "{err}");
}

#[test]
fn a_raised_limit_is_the_base_of_the_quarter() {
    // 12,289 bytes leave 20,479 of 32,768: more than a quarter.
    let n = 200;
    let pad = pad_for(n, 12_289);
    let r = built(&config("max-record-bytes = 32768\n"), &paths_of(n, pad));
    let (code, out, err) = accept(&r, &["--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!warned(&err), "{err}");
}

#[test]
fn the_json_object_has_the_key_warning_only_with_a_warning() {
    let n = 200;
    let pad = pad_for(n, 12_289);
    let r = built(&config(""), &paths_of(n, pad));
    let (code, json, err) = accept(&r, &["--brief", "--json"]);
    assert_eq!(code, 0, "{json}{err}");
    assert!(json.contains("\"warning\":\"warning:"), "{json}");
    assert!(json.contains("\"brief\":\""), "{json}");
}

#[test]
fn accept_with_no_brief_and_a_skeleton_with_room_prints_no_warning() {
    let r = built(&config(""), &paths_of(200, pad_for(200, 12_289)));
    let (code, out, err) = accept(&r, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!warned(&err), "{err}");
    assert!(!out.contains("warning:"), "{out}");
}
