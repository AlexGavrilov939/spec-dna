//! Tests of the class floor and of `spec-dna classify` (ADR 0040, rules 14 to 25
//! of the spec `class-floor`).
//!
//! The guard of `lite` (rule 24) comes first. Its golden files in
//! `tests/golden/classify/lite/` come from the binary of the base, before any
//! code of the change. In `lite`, no output of an existing command changes, so
//! these tests must pass at each later commit with no edit of a golden file.
//! The fixture is a project of `lite` with 1 `routine` change whose plan names
//! a path of `high-risk-paths`. SD917 is off in `lite`, so the project is clean.
//! The tests mask the version, the commit ids and the path of the temporary
//! folder, so the files are the same on each machine.

mod common;

use common::*;
use std::fs;
use std::path::{Path, PathBuf};

const INTENT: &str = "docs/intent/dose/intent.md";
const PLAN: &str = "docs/intent/dose/plan.md";
const PAY: &str = "src/payments/pay.py";

/// Compares `actual` with the golden file `name` of `tests/golden/classify/`.
/// `UPDATE_GOLDEN=1` writes the file.
fn golden(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/classify")
        .join(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, actual).unwrap();
        return;
    }
    let expected = fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing golden {name}; run with UPDATE_GOLDEN=1"));
    assert_eq!(
        actual, expected,
        "golden {name} differs; run with UPDATE_GOLDEN=1 to accept"
    );
}

/// Replaces the text that changes from one run to the next: the folder of the
/// repository, the version of the binary and each run of 7 or more
/// hexadecimal digits that has a digit (a commit id).
fn mask(r: &Repo, text: &str) -> String {
    let dir = fs::canonicalize(&r.dir).unwrap_or_else(|_| r.dir.clone());
    let mut out = text.replace(dir.to_str().unwrap(), "<dir>");
    out = out.replace(r.dir.to_str().unwrap(), "<dir>");
    out = out.replace(VERSION, "<version>");
    mask_ids(&out)
}

fn mask_ids(text: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        let id = word.len() >= 7
            && word.chars().all(|c| c.is_ascii_hexdigit())
            && word.chars().any(|c| c.is_ascii_digit());
        out.push_str(if id { "<id>" } else { word });
        word.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// The answer of a command as a text: the exit code, then both streams.
fn shot(r: &Repo, args: &[&str]) -> String {
    let (code, out, err) = r.run(args);
    mask(
        r,
        &format!("exit {code}\n--- stdout\n{out}--- stderr\n{err}"),
    )
}

/// The exit code and the stdout of a command with `--json`. The test checks
/// the code, and the golden file holds the stdout only.
fn json_of(r: &Repo, args: &[&str], want_code: i32) -> String {
    let (code, out, err) = r.run(args);
    assert_eq!(code, want_code, "{args:?}: {out}{err}");
    mask(r, &out)
}

/// The project of the guard of `lite`; the test of the fixture also builds it
/// with the profile `standard`. The base commit has the intent
/// (`routine`, accepted) and the plan (approved, 1 task that is not done) of
/// the change `dose`. `origin/HEAD` names the base, and the branch `feature`
/// edits a path of `high-risk-paths` that the plan names. The change is no
/// finished change and has no old pin, so the fixes of the slice `carry-fixes`
/// do not reach its output.
fn lite_project(profile: &str) -> Repo {
    let r = Repo::with_config(&format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\nhigh-risk-paths = [\"src/payments/**\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
    ));
    r.write(
        "docs/requirements/valves.md",
        "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **close**: The controller SHALL close the valve in 5 seconds.\n",
    );
    r.write(PAY, "z = 1\n");
    r.write(
        INTENT,
        "---\nstatus: accepted\nclass: routine\n---\n# Dose\n\n## Intent\n\nThe dose is too high.\n",
    );
    r.write(
        PLAN,
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/payments/pay.py`\n\n## Order\n\n- [ ] t1: Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
    );
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(PAY, "z = 2\n");
    r
}

// The guard of `lite` (rule 24)

#[test]
fn lite_check_matches_the_golden_files_of_the_base() {
    // Each run has its own project: the JSON of `check` counts the documents
    // that it parsed and the documents that it read from the cache.
    let text = shot(&lite_project("lite"), &["check"]);
    assert!(text.starts_with("exit 0\n"), "{text}");
    golden("lite/check.txt", &text);
    golden(
        "lite/check.json",
        &json_of(&lite_project("lite"), &["check", "--json"], 0),
    );
}

#[test]
fn the_fixture_of_lite_gives_sd917_in_standard() {
    // The guard holds only if the fixture has the cause of SD917.
    let (code, out, err) = lite_project("standard").run(&["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(": warning SD917 "), "{out}");
}

#[test]
fn lite_next_matches_the_golden_files_of_the_base() {
    let text = shot(&lite_project("lite"), &["next", "dose"]);
    assert!(text.starts_with("exit 0\n"), "{text}");
    golden("lite/next.txt", &text);
    golden(
        "lite/next.json",
        &json_of(&lite_project("lite"), &["next", "dose", "--json"], 0),
    );
}

#[test]
fn lite_status_matches_the_golden_files_of_the_base() {
    let text = shot(&lite_project("lite"), &["status"]);
    assert!(text.starts_with("exit 0\n"), "{text}");
    golden("lite/status.txt", &text);
    golden(
        "lite/status.json",
        &json_of(&lite_project("lite"), &["status", "--json"], 0),
    );
}

/// The `spec-dna.toml` that `init --answers` writes for the profile `lite`,
/// in a repository that has the files that rule 21 reads: a workflow with a
/// test command and a rule file. `lite` writes no key from them.
#[test]
fn lite_init_matches_the_golden_file_of_the_base() {
    let r = Repo::new();
    r.git(&["config", "user.email", "owner@example.test"]);
    r.write("CONTRIBUTING.md", "# Contributing\n");
    r.write(
        ".github/workflows/test.yml",
        "name: test\non: push\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: pytest\n",
    );
    let file = PathBuf::from(format!("{}-answers.toml", r.dir.display()));
    fs::write(&file, "profile = \"lite\"\nharness = \"lean\"\n").unwrap();
    let (code, out, err) = r.run_env(
        &["init", "--answers", file.to_str().unwrap()],
        &[
            ("HOME", r.dir.to_str().unwrap()),
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_NOSYSTEM", "1"),
        ],
        &[],
    );
    let _ = fs::remove_file(&file);
    assert_eq!(code, 0, "{out}{err}");
    golden("lite/init-config.toml", &mask(&r, &r.read("spec-dna.toml")));
}
