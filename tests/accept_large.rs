//! Integration tests of a record for a large change (ADR 0054, change
//! `record-limit`): the scope that a record stores, the key
//! `[change] max-record-bytes` in `accept` and in SD928, a record of 0.9.3, and
//! the compare of the scope in SD929. The rules of a valid record are unit tests
//! of `src/record.rs`, because the crate is a binary.
//!
//! Each fixture is a pull request: the base commit is on `main` with
//! `origin/HEAD`, and the branch `feature` adds the folder of the change and its
//! code. The fixtures use example names only.

mod common;

use common::*;
use sha2::{Digest, Sha256};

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

/// The number of generated code paths of the large change.
const LARGE: usize = 166;

fn config(change: &str) -> String {
    format!(
        "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\nacceptance-for = \"all\"\ngate = \"block\"\n{change}\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\n"
    )
}

/// The generated code paths: one half under `api/src/`, one half under
/// `web/src/`. Each path has about 47 bytes, as the paths of a real service.
fn large_paths() -> Vec<String> {
    (0..LARGE)
        .map(|i| {
            if i % 2 == 0 {
                format!("api/src/modules/billing-{i:03}/handlers/service.py")
            } else {
                format!("web/src/features/billing-{i:03}/handlers/view.py")
            }
        })
        .collect()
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

/// The first 8 bytes of SHA-256 as 16 hexadecimal digits.
fn sha16(bytes: &[u8]) -> String {
    Sha256::digest(bytes)[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The line of a top-level key of the record text.
fn line<'a>(text: &'a str, key: &str) -> &'a str {
    text.lines()
        .find(|l| l.starts_with(&format!("{key} = ")))
        .unwrap_or_else(|| panic!("no `{key}` in\n{text}"))
}

/// A finding of `bytes` bytes of text, of the severity `note`.
fn finding(bytes: usize) -> String {
    format!(
        "\n[[finding]]\nacceptor = 1\nseverity = \"note\"\npath = \"src/valves.py\"\ntext = \"{}\"\n",
        "A name has no unit. ".repeat(bytes / 20)
    )
}

/// The skeleton of `accept`, filled as an acceptor fills it: the hash of the
/// brief, the result `accepted`, one attempt, and `extra` at the end.
fn filled(r: &Repo, extra: &str) -> String {
    let (code, out, err) = accept(r, &["--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    let b = brief(r);
    let hash = b.lines().last().unwrap().strip_prefix("brief ").unwrap();
    let mut t = r.read(RECORD);
    t = t.replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1);
    t = t.replace("result = \"pending\"", "result = \"accepted\"");
    t.push_str("\n[[attempt]]\nacceptor = 1\ntext = \"Sent a NaN value after the timeout.\"\noutcome = \"held\"\n");
    t.push_str(extra);
    t
}

/// The record of the small change as 0.9.3 wrote it: `scope` holds the 2 globs
/// and the 2 paths that `paths` also lists. The brief hash is the hash of the
/// brief of 0.9.3, whose part `scope` lists the same 4 patterns.
fn record_of_0_9_3(r: &Repo) -> String {
    let (code, out, err) = accept(r, &["--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    let t = r.read(RECORD);
    let b = brief(r);
    let old_brief = b.replace(
        "=== scope ===\n- api/src/**\n- web/src/**\n=== paths ===\n",
        "=== scope ===\n- api/src/**\n- src/valves.py\n- tests/test_valves.py\n- web/src/**\n=== paths ===\n",
    );
    assert_ne!(
        old_brief, b,
        "the brief of 0.10.1 lists the 2 globs only:\n{b}"
    );
    let body = &old_brief[..old_brief.rfind("brief ").unwrap()];
    let hash = sha16(body.as_bytes());
    let full =
        "scope = [\"api/src/**\", \"src/valves.py\", \"tests/test_valves.py\", \"web/src/**\"]";
    let old = t.replace("scope = [\"api/src/**\", \"web/src/**\"]", full);
    assert!(old.contains(full), "{t}");
    old.replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
}

// Rules 1 and 12: the scope of the record holds no entry of `paths`.

#[test]
fn a_change_of_166_code_paths_gets_a_skeleton_with_no_path_twice() {
    let paths = large_paths();
    let r = built(&config(""), &paths);

    let (code, out, err) = accept(&r, &["--session", "s1"]);

    assert_eq!(code, 0, "{out}{err}");
    let t = r.read(RECORD);
    assert_eq!(
        line(&t, "scope"),
        "scope = [\"api/src/**\", \"web/src/**\"]"
    );
    assert_eq!(line(&t, "paths").matches("\", \"").count() + 1, LARGE + 2);
    assert!(t.len() < 16_384, "the skeleton has {} bytes", t.len());
}

#[test]
fn the_brief_shows_the_scope_that_the_record_stores() {
    let paths = large_paths();
    let r = built(&config(""), &paths);

    let b = brief(&r);

    assert!(
        b.contains("=== scope ===\n- api/src/**\n- web/src/**\n=== paths ===\n"),
        "{}",
        &b[b.find("=== scope ===").unwrap()..][..200]
    );
}

// Rules 8 and 9: the key `[change] max-record-bytes`.

#[test]
fn a_filled_record_over_16384_bytes_passes_finish_with_the_key() {
    let paths = large_paths();
    let r = built(&config("max-record-bytes = 32768\n"), &paths);
    let t = filled(&r, &finding(8_000));
    assert!(t.len() > 16_384, "the record has {} bytes", t.len());
    r.write(RECORD, &t);
    r.commit("record");

    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);

    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_filled_record_over_the_default_gives_sd928_that_names_the_key() {
    let paths = large_paths();
    let r = built(&config(""), &paths);
    let t = filled(&r, &finding(8_000));
    r.write(RECORD, &t);
    r.commit("record");

    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);

    assert_eq!(code, 1, "{out}{err}");
    assert!(
        out.contains(&format!(
            "the record has {} bytes, and `[change] max-record-bytes` allows at most 16384",
            t.len()
        )),
        "{out}"
    );
}

#[test]
fn accept_refuses_a_new_acceptor_over_the_limit_and_names_the_key() {
    let paths = large_paths();
    let r = built(&config(""), &paths);
    let (code, out, err) = accept(&r, &["--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    let skeleton = r.read(RECORD);
    let t = format!("{skeleton}{}", finding(16_384 - 120 - skeleton.len()));
    assert!(
        (16_384 - 100..16_384).contains(&t.len()),
        "the record has {} bytes",
        t.len()
    );
    r.write(RECORD, &t);

    let (code, out, err) = accept(&r, &["--role", "reviewer", "--session", "s2"]);

    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("; `[change] max-record-bytes` can raise the limit to 65536 bytes, in a change of its own"),
        "{err}"
    );
}

#[test]
fn accept_adds_an_acceptor_over_16384_bytes_with_the_key() {
    let paths = large_paths();
    let r = built(&config("max-record-bytes = 32768\n"), &paths);
    let (code, out, err) = accept(&r, &["--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    let skeleton = r.read(RECORD);
    r.write(
        RECORD,
        &format!("{skeleton}{}", finding(16_384 - 120 - skeleton.len())),
    );

    let (code, out, err) = accept(&r, &["--role", "reviewer", "--session", "s2"]);

    assert_eq!(code, 0, "{out}{err}");
    let t = r.read(RECORD);
    assert!(t.len() > 16_384, "the record has {} bytes", t.len());
}

// Rules 2 and 6: a record of 0.9.3.

#[test]
fn a_record_of_0_9_3_with_paths_in_scope_passes_finish() {
    let r = built(&config(""), &[]);
    let mut t = record_of_0_9_3(&r);
    t = t.replace("result = \"pending\"", "result = \"accepted\"");
    t.push_str("\n[[attempt]]\nacceptor = 1\ntext = \"Sent a NaN value after the timeout.\"\noutcome = \"held\"\n");
    r.write(RECORD, &t);
    r.commit("record");

    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);

    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_record_of_0_9_3_gets_no_second_acceptor() {
    let r = built(&config(""), &[]);
    r.write(RECORD, &record_of_0_9_3(&r));

    let (code, out, err) = accept(&r, &["--role", "reviewer", "--session", "s2"]);

    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("its `scope`, `paths` or `tree` differ from the repository now; delete the record and accept again"),
        "{err}"
    );
}

// Rule 4: the compare of the scope in SD929.

#[test]
fn a_plan_that_drops_a_listed_path_makes_the_record_stale() {
    let r = built(&config(""), &[]);
    let t = filled(&r, "");
    r.write(RECORD, &t);
    r.commit("record");
    let plan = r.read(PLAN).replace("- `tests/test_valves.py`\n", "");
    r.write(PLAN, &plan);
    r.commit("drop a path of the plan");

    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);

    assert_eq!(code, 1, "{out}{err}");
    assert!(
        out.contains("`scope` of the record has the pattern `tests/test_valves.py`, and neither the plan nor `[change] shared-paths` has it"),
        "{out}"
    );
}

// Rule 14: the brief names the limit of the key.

#[test]
fn the_brief_names_the_limit_that_the_key_sets() {
    let r = built(&config("max-record-bytes = 32768\n"), &[]);

    let b = brief(&r);

    assert!(
        b.contains(
            "- The file is TOML. It has `format = 2`, no unknown key and at most 32,768 bytes.\n"
        ),
        "{b}"
    );
    assert!(!b.contains("16,384"), "{b}");
}

#[test]
fn the_brief_names_16384_bytes_with_no_key() {
    let r = built(&config(""), &[]);

    let b = brief(&r);

    assert!(
        b.contains(
            "- The file is TOML. It has `format = 2`, no unknown key and at most 16,384 bytes.\n"
        ),
        "{b}"
    );
}

#[test]
fn a_raise_of_the_key_after_the_record_keeps_the_brief_of_its_entry() {
    let r = built(&config("max-record-bytes = 32768\n"), &[]);
    r.write(RECORD, &filled(&r, ""));
    r.commit("record");
    let toml = r
        .read("spec-dna.toml")
        .replace("max-record-bytes = 32768\n", "max-record-bytes = 65536\n");
    assert!(toml.contains("max-record-bytes = 65536\n"), "{toml}");
    r.write("spec-dna.toml", &toml);
    r.commit("raise the limit of a record");

    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);

    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_filled_record_over_the_key_gives_sd928_that_names_the_key() {
    let paths = large_paths();
    let r = built(&config("max-record-bytes = 32768\n"), &paths);
    let t = filled(&r, &finding(24_000));
    assert!(t.len() > 32_768, "the record has {} bytes", t.len());
    r.write(RECORD, &t);
    r.commit("record");

    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);

    assert_eq!(code, 1, "{out}{err}");
    assert!(
        out.contains(&format!(
            "the record has {} bytes, and `[change] max-record-bytes` allows at most 32768",
            t.len()
        )),
        "{out}"
    );
}
