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

// `classify` (rules 14 to 16 of the spec), the note of `next` (rule 17) and the
// proposal of `next --json`, `status` and `status --json` (rules 18 and 19).
//
// Each fixture is a git repository with a base commit on `main`, an
// `origin/HEAD` that names it, and a branch `feature`. The base has the change
// `dose` (`routine`, accepted) with a plan that names `src/dose.py`. A test
// edits the working tree. Each test of an output that the base cannot print
// fails on the base at its first assertion: `classify` is an unknown command
// there. A test of an absence (no note, no token) has a positive control in the
// same function.

const SPEC: &str = "docs/intent/dose/spec.md";
const ADR: &str = "docs/adr/0001-store.md";
const ADR_ID: &str = "adr/0001-store";
const ADR_PROPOSED: &str = "docs/adr/0002-queue.md";
const ADR_PROPOSED_ID: &str = "adr/0002-queue";
const VALVES: &str = "docs/requirements/valves.md";
const OFF_NOTE: &str = "the change process is off: `[change] policy` is `none`";
const QUESTION: &str = "does an approved higher-risk design hold the contract of this change?";
const RAISE: &str = "raise the class";
const OR_NAME: &str = ", or name an accepted decision in `implements:`";

const VALVES_TEXT: &str = "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **overflow**: When a bed overflows, the controller SHALL close the valve of that bed.\n";
const SPEC_TEXT: &str = "---\nstatus: approved\n---\n# Dose\n\n## Delta\n\n- ADD requirements/valves#sensor-timeout: When a sensor gives no value for 60 seconds, the controller SHALL close the valve of its bed.\n\n## Interfaces\n\nNone.\n\n## Decisions\n\nNone.\n\n## Concerns\n\n- [x] A slow sensor. Resolution: 60 seconds.\n\n## Open questions\n\n- [x] Does the valve reopen? Answer: no.\n";

fn config(policy: &str, profile: &str, change: &str, tail: &str) -> String {
    format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"{policy}\"\ngate = \"block\"\n{change}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.decisions]\ntypes = [\"decision\"]\ndir = \"adr\"\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\", \"decisions\"]\nkeep = \"until-finished\"\n{tail}"
    )
}

fn adr(status: &str) -> String {
    format!("---\nstatus: {status}\n---\n# Store\n\n## Decision Outcome\n\nA file.\n")
}

fn intent_text(class: Option<&str>, implements: Option<&str>) -> String {
    let class = class.map_or(String::new(), |c| format!("class: {c}\n"));
    let field = implements.map_or(String::new(), |v| format!("implements: {v}\n"));
    format!(
        "---\nstatus: accepted\n{class}{field}---\n# Dose\n\n## Intent\n\nThe dose is too high.\n"
    )
}

fn plan_text(files: &[&str]) -> String {
    let items: Vec<String> = files.iter().map(|f| format!("- `{f}`")).collect();
    format!(
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n{}\n\n## Order\n\n- [ ] t1: Edit the code. Files: `{}`. Verify: a test.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
        items.join("\n"),
        files[0]
    )
}

/// The project: the base commit, `origin/HEAD` on it, and the branch `feature`.
/// `prep` adds files to the base commit.
fn project_with(config_text: &str, intent: &str, files: &[&str], prep: &dyn Fn(&Repo)) -> Repo {
    let r = Repo::with_config(config_text);
    r.write(ADR, &adr("accepted"));
    r.write(ADR_PROPOSED, &adr("proposed"));
    r.write(VALVES, VALVES_TEXT);
    r.write(INTENT, intent);
    r.write(PLAN, &plan_text(files));
    r.write("src/dose.py", "x = 1\n");
    r.write("src/other.py", "y = 1\n");
    r.write("src/third.py", "w = 1\n");
    r.write("src/payments/pay.py", "z = 1\n");
    prep(&r);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r
}

/// A project of `standard` with the policy `three-class`. `change` is the text
/// of more keys of `[change]`.
fn project(change: &str, prep: &dyn Fn(&Repo)) -> Repo {
    project_with(
        &config("three-class", "standard", change, ""),
        &intent_text(Some("routine"), None),
        &["src/dose.py"],
        prep,
    )
}

fn nothing(_: &Repo) {}

/// Puts the change `dose` in the diff.
fn touch(r: &Repo) {
    r.write("src/dose.py", "x = 2\n");
}

/// A path of `high-risk-paths`.
const PATHS: &str = "high-risk-paths = [\"src/payments/**\"]\n";

/// The project of the row `path`: the diff holds `src/dose.py` and a path of
/// `high-risk-paths`.
fn path_project() -> Repo {
    let r = project(PATHS, &nothing);
    touch(&r);
    r.write("src/payments/pay.py", "z = 2\n");
    r
}

/// The project of the row `watch`: the diff holds `src/dose.py` and a watched path.
fn watch_project() -> Repo {
    let r = project("watch-paths = [\"ci/**\"]\n", &|r: &Repo| {
        r.write("ci/test.yml", "name: test\n");
    });
    touch(&r);
    r.write("ci/test.yml", "name: test again\n");
    r
}

/// `classify` with the exit code 0. The text of a failure shows both streams.
fn classify(r: &Repo, args: &[&str]) -> String {
    let mut all = vec!["classify"];
    all.extend_from_slice(args);
    let (code, out, err) = r.run(&all);
    assert_eq!(code, 0, "{all:?}\n--- stdout\n{out}--- stderr\n{err}");
    out
}

const PATH_LINE: &str =
    "  higher-risk: `src/payments/pay.py` matches `src/payments/**` of `high-risk-paths`";
const WATCH_LINE: &str = "  higher-risk: `ci/test.yml` matches `ci/**` of `watch-paths`";

#[test]
fn the_fixtures_of_the_classify_tests_have_a_usable_configuration() {
    // The guard: `check` reads each fixture, so an exit code 3 of a test below
    // never comes from the layers, the roots or the tables of its fixture. The
    // fixtures with a new key cannot pass on the base binary, so this test reads
    // the same fixtures with keys of 0.8.2.
    let layers = "high-risk-layers = [\"requirements\"]\n";
    let owners = "\n[owners]\n\"src/other.py\" = [\"valve-reviewer\"]\n";
    let fixtures = [
        path_project(),
        project("", &nothing),
        project(layers, &|r: &Repo| r.write(SPEC, SPEC_TEXT)),
        project_with(
            &config("three-class", "standard", "", owners),
            &intent_text(Some("routine"), Some(ADR_ID)),
            &["src/dose.py"],
            &nothing,
        ),
        project_with(
            &config("none", "standard", "", ""),
            &intent_text(None, None),
            &["src/dose.py"],
            &nothing,
        ),
    ];
    for r in fixtures {
        let (code, out, err) = r.run(&["check"]);
        assert!(code == 0 || code == 1, "check exit {code}\n{out}{err}");
    }
}

// The text and the JSON

#[test]
fn classify_prints_one_block_for_a_change_below_its_proposal() {
    let out = classify(&path_project(), &[]);
    assert_eq!(
        out,
        format!(
            "change dose: class routine, proposal higher-risk (moment code)\n{PATH_LINE}\n  question: {QUESTION}\n"
        )
    );
}

#[test]
fn classify_with_a_slug_and_with_a_base_prints_the_same_block() {
    let r = path_project();
    let all = classify(&r, &[]);
    assert!(all.starts_with("change dose: class routine, proposal higher-risk"));
    assert_eq!(classify(&r, &["dose"]), all);
    assert_eq!(classify(&r, &["--base", "main"]), all);
    assert_eq!(classify(&r, &["dose", "--base", "main"]), all);
}

#[test]
fn classify_names_a_class_that_is_at_or_above_the_proposal() {
    let r = project_with(
        &config("three-class", "standard", PATHS, ""),
        &intent_text(Some("higher-risk"), None),
        &["src/dose.py"],
        &nothing,
    );
    touch(&r);
    r.write("src/payments/pay.py", "z = 2\n");
    let out = classify(&r, &[]);
    assert_eq!(
        out,
        format!(
            "change dose: class higher-risk, proposal higher-risk (moment code)\n{PATH_LINE}\n  the class is at or above the proposal\n"
        )
    );
    assert!(classify(&r, &["--json"]).contains("\"below\":false"));
}

#[test]
fn classify_names_an_intent_with_no_class() {
    let r = project_with(
        &config("three-class", "standard", PATHS, ""),
        &intent_text(None, None),
        &["src/dose.py"],
        &nothing,
    );
    touch(&r);
    r.write("src/payments/pay.py", "z = 2\n");
    let out = classify(&r, &[]);
    assert!(
        out.starts_with("change dose: class not set, proposal higher-risk (moment code)\n"),
        "{out}"
    );
    let json = classify(&r, &["--json"]);
    assert!(json.contains("\"class\":null"), "{json}");
    // A class that is not set counts as `routine`.
    assert!(json.contains("\"below\":true"), "{json}");
}

#[test]
fn classify_json_has_the_fields_of_rule_16() {
    let r = path_project();
    let json = classify(&r, &["--json"]);
    assert!(
        json.starts_with(&format!("{{\"version\":\"{VERSION}\",\"base\":\"")),
        "{json}"
    );
    assert!(json.ends_with("\"diff\":null,\"notes\":[]}\n"), "{json}");
    let change = "{\"slug\":\"dose\",\"class\":\"routine\",\"proposal\":\"higher-risk\",\"moment\":\"code\",\"below\":true,\"implements\":null,\"rows\":[{\"row\":\"path\",\"floor\":\"higher-risk\",";
    assert!(json.contains(change), "{json}");
    assert!(json.contains("\"path\":\"src/payments/pay.py\""), "{json}");
    assert!(json.contains("\"glob\":\"src/payments/**\""), "{json}");
    assert!(
        json.contains(
            "\"text\":\"`src/payments/pay.py` matches `src/payments/**` of `high-risk-paths`\""
        ),
        "{json}"
    );
}

#[test]
fn classify_shows_the_row_watch_and_its_reason() {
    let out = classify(&watch_project(), &[]);
    assert_eq!(
        out,
        format!(
            "change dose: class routine, proposal higher-risk (moment code)\n{WATCH_LINE}\n  question: {QUESTION}\n"
        )
    );
    let json = classify(&watch_project(), &["--json"]);
    assert!(json.contains("\"row\":\"watch\""), "{json}");
    assert!(json.contains("\"glob\":\"ci/**\""), "{json}");
}

#[test]
fn classify_prints_one_line_for_each_row_that_applies() {
    let r = project(PATHS, &|r: &Repo| {
        for n in 1..=5 {
            r.write(&format!("src/payments/p{n}.py"), "a = 1\n");
        }
    });
    touch(&r);
    for n in 1..=5 {
        r.write(&format!("src/payments/p{n}.py"), "a = 2\n");
    }
    let out = classify(&r, &[]);
    let reasons = out
        .lines()
        .filter(|l| l.contains("of `high-risk-paths`"))
        .count();
    assert_eq!(reasons, 5, "{out}");
    for n in 1..=5 {
        assert!(out.contains(&format!("src/payments/p{n}.py")), "{out}");
    }
    // No line counts the rest (rule 6 of the change `wrapper-and-notes`).
    assert!(!out.lines().any(|l| l.trim().starts_with("and ")), "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[lines.len() - 1].starts_with("  question: "), "{out}");
    // `rows` lists each row too.
    let json = classify(&r, &["--json"]);
    assert_eq!(json.matches("\"row\":\"path\"").count(), 5, "{json}");
}

#[test]
fn the_row_size_names_the_counts_in_plain_digits() {
    let r = project("large-change = { files = 2, lines = 1000 }\n", &nothing);
    touch(&r);
    r.write("src/other.py", "y = 2\n");
    r.write("src/third.py", "w = 2\n");
    let out = classify(&r, &[]);
    assert!(
        out.contains(
            "  higher-risk: the diff of the change has 3 files and 6 lines without the files of the tool, more than `large-change` (2 files or 1000 lines)\n"
        ),
        "{out}"
    );
    let json = classify(&r, &["--json"]);
    for field in [
        "\"row\":\"size\"",
        "\"files\":3",
        "\"lines\":6",
        "\"max_files\":2",
        "\"max_lines\":1000",
    ] {
        assert!(json.contains(field), "{field}: {json}");
    }
}

#[test]
fn the_row_size_counts_an_untracked_file_and_skips_a_binary_file() {
    let r = project("large-change = { files = 100, lines = 5 }\n", &nothing);
    // 2 lines (1 added and 1 deleted), 3 lines of an untracked file, and a
    // binary file with 0 lines: 5 lines are not more than 5.
    touch(&r);
    r.write("src/new.py", "a = 1\nb = 2\nc = 3\n");
    r.write("src/blob.bin", "\0\u{1}\u{2}\0");
    let out = classify(&r, &[]);
    assert!(out.contains("change dose: class routine"), "{out}");
    assert!(!out.contains("more than `large-change`"), "{out}");
    // One more line is more than 5.
    r.write("src/new.py", "a = 1\nb = 2\nc = 3\nd = 4\n");
    let out = classify(&r, &[]);
    assert!(
        out.contains(
            "the diff of the change has 3 files and 6 lines without the files of the tool, more than `large-change` (100 files or 5 lines)"
        ),
        "{out}"
    );
}

#[test]
fn the_row_size_reads_a_diff_that_is_large_in_files_alone() {
    let r = project("large-change = { files = 2, lines = 1000000 }\n", &nothing);
    touch(&r);
    r.write("src/other.py", "y = 2\n");
    let out = classify(&r, &[]);
    assert!(out.contains("change dose: class routine"), "{out}");
    assert!(!out.contains("more than `large-change`"), "{out}");
    r.write("src/third.py", "w = 2\n");
    assert!(classify(&r, &[]).contains("more than `large-change`"));
}

#[test]
fn a_diff_with_no_change_has_a_block_of_its_own_and_the_row_owner() {
    let r = project("", &nothing);
    // A clean tree.
    assert_eq!(classify(&r, &[]), "no change and no path in the diff\n");
    // A path that no change holds, and no row.
    r.write("src/other.py", "y = 2\n");
    let out = classify(&r, &[]);
    assert_eq!(out, "diff: proposal small-fix (moment code)\n", "{out}");
    let json = classify(&r, &["--json"]);
    assert!(json.contains("\"changes\":[]"), "{json}");
    assert!(
        json.contains("\"diff\":{\"proposal\":\"small-fix\",\"moment\":\"code\",\"rows\":[]}"),
        "{json}"
    );
    // The row `owner`.
    let r = project_with(
        &config(
            "three-class",
            "standard",
            "",
            "\n[owners]\n\"src/other.py\" = [\"valve-reviewer\"]\n",
        ),
        &intent_text(Some("routine"), None),
        &["src/dose.py"],
        &nothing,
    );
    r.write("src/other.py", "y = 2\n");
    let out = classify(&r, &[]);
    assert_eq!(
        out,
        "diff: proposal routine (moment code)\n  routine: `src/other.py` has the role `valve-reviewer` of `[owners]`\n"
    );
    let json = classify(&r, &["--json"]);
    assert!(json.contains("\"row\":\"owner\""), "{json}");
    assert!(json.contains("\"role\":\"valve-reviewer\""), "{json}");
}

#[test]
fn a_path_that_no_change_holds_goes_into_the_diff_when_2_changes_are_in_it() {
    let prep = |r: &Repo| {
        r.write(
            "docs/intent/flow/intent.md",
            &intent_text(Some("routine"), None),
        );
        r.write("docs/intent/flow/plan.md", &plan_text(&["src/other.py"]));
    };
    let r = project(PATHS, &prep);
    touch(&r);
    r.write("src/other.py", "y = 2\n");
    r.write("src/payments/pay.py", "z = 2\n");
    let out = classify(&r, &[]);
    // With no key `watch-paths` and `large-change`, the moment keeps the rule of
    // 0.9.0.
    assert!(
        out.contains("change dose: class routine, proposal routine (moment code)\n"),
        "{out}"
    );
    assert!(
        out.contains("change flow: class routine, proposal routine (moment code)\n"),
        "{out}"
    );
    assert!(
        out.contains(&format!(
            "diff: proposal higher-risk (moment code)\n{PATH_LINE}\n"
        )),
        "{out}"
    );
    let json = classify(&r, &["--json"]);
    assert!(json.contains("\"slug\":\"dose\""), "{json}");
    assert!(json.contains("\"slug\":\"flow\""), "{json}");
    assert!(!json.contains("\"diff\":null"), "{json}");
    // The control: with one change in the diff, each path belongs to it.
    let r = project(PATHS, &prep);
    touch(&r);
    r.write("src/payments/pay.py", "z = 2\n");
    let out = classify(&r, &[]);
    assert!(!out.contains("diff: proposal"), "{out}");
    assert!(
        out.contains(&format!(
            "change dose: class routine, proposal higher-risk (moment code)\n{PATH_LINE}\n"
        )),
        "{out}"
    );
    assert!(classify(&r, &["--json"]).contains("\"diff\":null"));
}

/// The started change `ward`, with an open task and the paths `files`.
fn with_ward(files: &'static [&'static str]) -> impl Fn(&Repo) {
    move |r: &Repo| {
        r.write(
            "docs/intent/ward/intent.md",
            &intent_text(Some("routine"), None),
        );
        r.write("docs/intent/ward/plan.md", &plan_text(files));
        r.write("ci/test.yml", "name: test\n");
    }
}

/// Puts the folder of `dose` in the diff, with an edit of its plan.
fn touch_plan(r: &Repo) {
    let text = r.read(PLAN);
    r.write(
        PLAN,
        &text.replace("- None.\n", "- None.\n- One more risk.\n"),
    );
}

#[test]
fn a_change_that_the_diff_does_not_hold_gets_no_row_watch_or_size() {
    // Rule 2. The diff touches the folder of `dose`. The plan of `ward` names the
    // watched path `ci/test.yml`, and the diff does not hold `ward`.
    let r = project("watch-paths = [\"ci/**\"]\n", &with_ward(&["ci/test.yml"]));
    touch_plan(&r);
    let json = classify(&r, &["ward", "--json"]);
    assert!(json.contains("\"slug\":\"ward\""), "{json}");
    assert!(json.contains("\"moment\":\"plan\""), "{json}");
    assert!(json.contains("\"rows\":[]"), "{json}");
    assert!(!json.contains("\"row\":\"watch\""), "{json}");
    let out = classify(&r, &["ward"]);
    assert!(!out.contains("matches `ci/**`"), "{out}");
    // `next` shows no proposal for it.
    let (code, json, err) = r.run(&["next", "ward", "--json"]);
    assert_eq!(code, 0, "{json}{err}");
    assert!(json.contains("\"proposal\":null"), "{json}");
    // `status` shows no proposal for it either.
    let all = status(&r, &["--json"]);
    let at = all.find("\"slug\":\"ward\"").expect("ward is listed");
    let ward = &all[at..];
    let end = ward[1..].find("\"slug\":").map_or(ward.len(), |e| e + 1);
    assert!(ward[..end].contains("\"proposal\":null"), "{all}");
    // The control: `dose` holds the plan that names the path, and it is a change
    // of the branch at the moment `plan`.
    let r = project("watch-paths = [\"ci/**\"]\n", &with_ward(&["src/other.py"]));
    r.write(
        PLAN,
        &plan_text(&["src/dose.py", "ci/test.yml"]).replace("- None.\n", "- None.\n- One.\n"),
    );
    let json = classify(&r, &["dose", "--json"]);
    assert!(json.contains("\"row\":\"watch\""), "{json}");
}

#[test]
fn a_diff_with_no_change_of_the_branch_shows_the_row_watch_in_the_block_diff() {
    // Rule 5. `dose` and `ward` both name `src/dose.py` and both have an open
    // task. The watched path belongs to no change of the branch.
    let r = project("watch-paths = [\"src/**\"]\n", &with_ward(&["src/dose.py"]));
    touch(&r);
    let json = classify(&r, &["--json"]);
    assert!(
        json.contains("\"diff\":{\"proposal\":\"higher-risk\",\"moment\":\"code\",\"rows\":[{\"row\":\"watch\""),
        "{json}"
    );
    assert!(!json.contains("\"diff\":null"), "{json}");
    // Each change has no row.
    assert_eq!(json.matches("\"row\":\"watch\"").count(), 1, "{json}");
    let out = classify(&r, &[]);
    assert!(
        out.contains("diff: proposal higher-risk (moment code)\n  higher-risk: `src/dose.py` matches `src/**` of `watch-paths`\n"),
        "{out}"
    );
}

#[test]
fn a_change_that_only_a_subject_names_gets_no_row_layer_delta() {
    // Rule 4. The delta of `dose` targets a requirement of a high-risk layer. The
    // diff does not hold `dose`: it has a path that no `Files` item names, and
    // only the subject names the change.
    let change = "high-risk-layers = [\"requirements\"]\nwatch-paths = [\"ci/**\"]\n";
    let r = project(change, &|r: &Repo| r.write(SPEC, SPEC_TEXT));
    r.write("src/third.py", "w = 2\n");
    r.commit("fix: tune dose");
    let (code, out, err) = r.run(&["check"]);
    assert!(code == 0 || code == 1, "{out}{err}");
    assert!(!out.contains("SD917"), "{out}");
    let json = classify(&r, &["--json"]);
    assert!(json.contains("\"slug\":\"dose\""), "{json}");
    assert!(!json.contains("\"row\":\"layer-delta\""), "{json}");
    // The control: `classify <slug>` reads the delta as before.
    let json = classify(&r, &["dose", "--json"]);
    assert!(json.contains("\"row\":\"layer-delta\""), "{json}");
}

#[test]
fn a_change_that_the_diff_deletes_has_the_facts_of_the_base() {
    let r = project(PATHS, &|r: &Repo| {
        r.write(PLAN, &plan_text(&["src/payments/pay.py"]));
    });
    r.git(&["rm", "-rq", "docs/intent/dose"]);
    r.commit("finish");
    let out = classify(&r, &[]);
    assert!(
        out.starts_with("change dose: class routine, proposal higher-risk (moment plan)\n"),
        "{out}"
    );
    assert!(out.contains(PATH_LINE), "{out}");
    // A finished change has no folder, so its slug gives exit code 5.
    let (code, out, err) = r.run(&["classify", "dose"]);
    assert_eq!(code, 5, "{out}{err}");
}

#[test]
fn the_rows_of_the_layers_show_in_classify() {
    let layers = "high-risk-layers = [\"requirements\"]\n";
    // The row `layer-delta`: the spec of the change targets a requirement.
    let r = project(layers, &|r: &Repo| r.write(SPEC, SPEC_TEXT));
    r.write(
        INTENT,
        &intent_text(Some("routine"), None).replace("too high", "too big"),
    );
    let out = classify(&r, &[]);
    assert!(
        out.contains("higher-risk: the delta targets `")
            && out.contains("in the layer `requirements` of `high-risk-layers`"),
        "{out}"
    );
    assert!(out.starts_with("change dose: class routine, proposal higher-risk (moment plan)\n"));
    assert!(classify(&r, &["--json"]).contains("\"row\":\"layer-delta\""));
    // The row `layer-diff`: no delta, and the diff changes a requirement.
    let r = project(layers, &nothing);
    touch(&r);
    r.write(VALVES, &VALVES_TEXT.replace("of that bed", "of its bed"));
    let out = classify(&r, &[]);
    assert!(
        out.contains("higher-risk: the diff changes the requirement `")
            && out.contains("in the layer `requirements` of `high-risk-layers`"),
        "{out}"
    );
    assert!(classify(&r, &["--json"]).contains("\"row\":\"layer-diff\""));
}

// The exit codes and the policy

#[test]
fn classify_exits_with_5_for_a_slug_with_no_folder() {
    let r = path_project();
    classify(&r, &["dose"]);
    let (code, out, err) = r.run(&["classify", "ghost"]);
    assert_eq!(code, 5, "{out}{err}");
    assert!(
        err.contains(
            "no folder `docs/intent/ghost` for the change `ghost`; a finished change has no proposal"
        ),
        "{err}"
    );
}

#[test]
fn classify_exits_with_3_for_a_base_that_is_no_commit_and_a_bad_configuration() {
    let r = path_project();
    classify(&r, &["--base", "main"]);
    let (code, out, err) = r.run(&["classify", "--base", "nothing"]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(err.contains("nothing"), "{err}");
    // A configuration that is not valid is exit code 3 too.
    let bad = project("large-change = 5\n", &nothing);
    let (code, out, err) = bad.run(&["classify"]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(err.contains("`change.large-change` must be"), "{err}");
}

#[test]
fn classify_exits_with_2_for_a_usage_error() {
    let r = path_project();
    classify(&r, &[]);
    let (code, out, err) = r.run(&["classify", "--nope"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("unknown option `--nope`"), "{err}");
    // 2 slugs, and an option with no value.
    let (code, out, err) = r.run(&["classify", "dose", "flow"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(!err.contains("unknown command"), "{err}");
    let (code, out, err) = r.run(&["classify", "--base"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(!err.contains("unknown command"), "{err}");
}

#[test]
fn classify_exits_with_0_for_a_class_below_the_proposal() {
    // `check` is the gate. `classify` never exits with 1.
    let r = path_project();
    let (code, out, err) = r.run(&["classify"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(QUESTION), "{out}");
}

#[test]
fn the_policy_none_prints_the_note_and_exits_with_0() {
    let r = project_with(
        &config("none", "standard", "", ""),
        &intent_text(Some("routine"), None),
        &["src/dose.py"],
        &nothing,
    );
    touch(&r);
    let out = classify(&r, &[]);
    assert!(out.contains(OFF_NOTE), "{out}");
    assert!(!out.contains("change dose"), "{out}");
    let json = classify(&r, &["--json"]);
    assert!(json.contains(OFF_NOTE), "{json}");
    // The control: with a policy, the same tree has a block.
    let r = project("", &nothing);
    touch(&r);
    assert!(classify(&r, &[]).contains("change dose: class routine"));
}

#[test]
fn classify_runs_in_lite_where_sd917_is_off() {
    let r = lite_project("lite");
    let out = classify(&r, &[]);
    assert!(
        out.starts_with("change dose: class routine, proposal higher-risk (moment code)\n"),
        "{out}"
    );
    // The same project gives no SD917 in `lite`.
    let (code, out, err) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD917"), "{out}");
}

#[test]
fn the_help_text_names_classify() {
    let (code, all, _) = Repo::new().run(&["--help"]);
    assert_eq!(code, 0);
    assert!(
        all.contains("classify [<slug>] [--base <rev>] [--head <rev>] [--json]"),
        "{all}"
    );
    for args in [["classify", "--help"], ["help", "classify"]] {
        let (code, out, err) = Repo::new().run(&args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        assert!(
            out.starts_with(
                "usage: spec-dna classify [<slug>] [--base <rev>] [--head <rev>] [--json]\n"
            ),
            "{out}"
        );
        for needle in ["5 no folder", "proposal", "never exits with 1", "--head"] {
            assert!(out.contains(needle), "{needle}: {out}");
        }
    }
}

// `classify --head` (rules 8 to 10 of the change `class-proposal-noise`)

const HEAD_KEYS: &str = "watch-paths = [\"ci/**\"]\nlarge-change = { files = 2, lines = 1000 }\n";

/// A pull request of `dose` that edits 3 files: `src/dose.py`, `ci/test.yml` and
/// `src/other.py`. Its commit subject names `dose`. The neighbour `ward` names
/// `ci/test.yml` and has an open task. The branch is then merged into `main` as
/// `how` says (`merge`: a merge commit, else a squash commit). After it, `main`
/// gets a later commit, and the working tree has an edit of a tracked file and an
/// untracked watched file that no commit holds. It returns the repository, with
/// the keys `keys` in the tree of the pull request, and the merged commit.
fn merged(how: &str, keys: &str) -> (Repo, String) {
    let r = project(keys, &with_ward(&["ci/test.yml"]));
    r.write("src/dose.py", "x = 2\n");
    r.write("ci/test.yml", "name: test again\n");
    r.write("src/other.py", "y = 2\n");
    r.commit("feat: build dose");
    r.git(&["checkout", "-q", "main"]);
    if how == "merge" {
        r.git(&[
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "Merge pull request #1",
            "feature",
        ]);
    } else {
        r.git(&["merge", "-q", "--squash", "feature"]);
        r.commit("feat: build dose (#1)");
    }
    let done = r.git_out(&["rev-parse", "HEAD"]);
    r.write("src/later.py", "l = 1\n");
    r.commit("chore: a later commit");
    r.write("src/third.py", "w = 2\n");
    r.write("ci/extra.yml", "name: extra\n");
    (r, done)
}

/// Puts the keys of `HEAD_KEYS` in the configuration of the working tree.
fn add_head_keys(r: &Repo) {
    let text = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &text.replace("[change]\n", &format!("[change]\n{HEAD_KEYS}")),
    );
}

/// The part of the JSON of `classify` for the change `slug`.
fn change_json<'a>(json: &'a str, slug: &str) -> &'a str {
    let at = json
        .find(&format!("{{\"slug\":\"{slug}\""))
        .unwrap_or_else(|| panic!("no change {slug}: {json}"));
    let rest = &json[at..];
    let end = rest.find("]}").map_or(rest.len(), |e| e + 2);
    &rest[..end]
}

fn assert_merged_rows(json: &str) {
    let dose = change_json(json, "dose");
    assert!(dose.contains("\"moment\":\"code\""), "{json}");
    assert!(
        dose.contains("`ci/test.yml` matches `ci/**` of `watch-paths`"),
        "{json}"
    );
    assert!(dose.contains("\"row\":\"size\""), "{json}");
    assert!(dose.contains("\"files\":3,"), "{json}");
    // The edit and the file that no commit holds, and the later commit, count not.
    assert!(!json.contains("ci/extra.yml"), "{json}");
    assert_eq!(json.matches("\"row\":\"watch\"").count(), 1, "{json}");
    // The neighbour gets no row.
    let ward = change_json(json, "ward");
    assert!(ward.contains("\"rows\":[]"), "{json}");
}

#[test]
fn head_reads_a_merge_commit_of_a_merged_pull_request() {
    let (r, m) = merged("merge", HEAD_KEYS);
    let base = format!("{m}^1");
    let json = classify(&r, &["--base", &base, "--head", &m, "--json"]);
    assert_merged_rows(&json);
    // The base is the parent of the merge, and no note says that it changed.
    let parent = r.git_out(&["rev-parse", &base]);
    assert!(json.contains(&format!("\"base\":\"{parent}\"")), "{json}");
    assert!(json.contains("\"notes\":[]"), "{json}");
    // The text has the same rows.
    let out = classify(&r, &["--base", &base, "--head", &m]);
    assert!(
        out.contains("change dose: class routine, proposal higher-risk (moment code)\n"),
        "{out}"
    );
    assert!(!out.contains("note:"), "{out}");
}

#[test]
fn head_reads_a_squash_commit_of_a_merged_pull_request() {
    let (r, s) = merged("squash", HEAD_KEYS);
    let base = format!("{s}^");
    let json = classify(&r, &["--base", &base, "--head", &s, "--json"]);
    assert_merged_rows(&json);
}

#[test]
fn head_reads_a_rebase_merge_with_the_commit_before_the_first_commit() {
    let r = project(HEAD_KEYS, &with_ward(&["ci/test.yml"]));
    let before = r.git_out(&["rev-parse", "HEAD"]);
    r.write("src/dose.py", "x = 2\n");
    r.write("ci/test.yml", "name: test again\n");
    r.write("src/other.py", "y = 2\n");
    r.commit("feat: build dose");
    let last = r.git_out(&["rev-parse", "HEAD"]);
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "feature"]);
    r.write("src/later.py", "l = 1\n");
    r.commit("chore: a later commit");
    let json = classify(&r, &["--base", &before, "--head", &last, "--json"]);
    assert_merged_rows(&json);
}

#[test]
fn head_reads_the_keys_of_the_working_tree_and_the_commit_for_the_rest() {
    // The tree of the pull request has no key, and the working tree has them.
    let (r, m) = merged("merge", "");
    let base = format!("{m}^1");
    let args = ["--base", base.as_str(), "--head", m.as_str(), "--json"];
    let before = classify(&r, &args);
    assert!(!before.contains("\"row\":\"watch\""), "{before}");
    add_head_keys(&r);
    assert_merged_rows(&classify(&r, &args));
    // The control: with no `--head`, the working tree gives other paths.
    let plain = classify(&r, &["--base", &base, "--json"]);
    assert!(plain.contains("ci/extra.yml"), "{plain}");
}

#[test]
fn head_reads_a_pull_request_that_deleted_the_folder_of_its_change() {
    let r = project(HEAD_KEYS, &nothing);
    r.write("src/dose.py", "x = 2\n");
    r.write("ci/test.yml", "name: test again\n");
    r.git(&["rm", "-rq", "docs/intent/dose"]);
    r.commit("feat: build dose");
    r.git(&["checkout", "-q", "main"]);
    r.git(&[
        "merge",
        "-q",
        "--no-ff",
        "-m",
        "Merge pull request #1",
        "feature",
    ]);
    let m = r.git_out(&["rev-parse", "HEAD"]);
    // The folder is not in the tree of the merge, so no slug is needed.
    assert!(!r.dir.join("docs/intent/dose").exists());
    let base = format!("{m}^1");
    let json = classify(&r, &["--base", &base, "--head", &m, "--json"]);
    let dose = change_json(&json, "dose");
    assert!(
        dose.contains("`ci/test.yml` matches `ci/**` of `watch-paths`"),
        "{json}"
    );
}

#[test]
fn head_needs_base_and_a_commit() {
    let (r, m) = merged("merge", HEAD_KEYS);
    let (code, out, err) = r.run(&["classify", "--head", &m]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        err.contains(
            "--head needs --base; for a merged pull request, pass the first parent of the commit, such as `--base <rev>^1`"
        ),
        "{err}"
    );
    let base = format!("{m}^1");
    let (code, out, err) = r.run(&["classify", "--base", &base, "--head", "nothing"]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(err.contains("`nothing` is not a commit here"), "{err}");
    let (code, out, err) = r.run(&["classify", "--base", "nothing", "--head", &m]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(err.contains("`nothing` is not a commit here"), "{err}");
}

#[test]
fn head_is_an_unknown_option_of_the_other_commands() {
    let (r, m) = merged("merge", HEAD_KEYS);
    for args in [
        vec!["next", "dose", "--head", &m],
        vec!["status", "--head", &m],
        vec!["check", "--head", &m],
    ] {
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 2, "{args:?}: {out}{err}");
        assert!(err.contains("unknown option `--head`"), "{args:?}: {err}");
    }
}

// The note of a replaced base (rule 11 of the change `class-proposal-noise`)

/// The note of `check` for an older `--base`, as the 4 commands print it.
fn raised(rev: &str, sha12: &str) -> String {
    format!(
        "`--base {rev}` is older than the merge base of HEAD and origin/HEAD ({sha12}), so the change checks use that merge base: the commits between them are merged pull requests, and a squash merge keeps no approval commit"
    )
}

/// A project whose `main` has one more commit after the tag `v0`, and whose
/// `origin/HEAD` names the tip of `main`. The branch `feature` starts there and
/// edits `src/dose.py`. `--base v0` is older than the merge base of `origin/HEAD`.
fn raised_project() -> Repo {
    let r = project("watch-paths = [\"ci/**\"]\n", &nothing);
    r.git(&["tag", "v0"]);
    r.git(&["checkout", "-q", "main"]);
    r.write("src/other.py", "y = 2\n");
    r.commit("second");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-B", "feature", "main"]);
    touch(&r);
    r
}

fn short_of(r: &Repo, rev: &str) -> String {
    r.git_out(&["rev-parse", rev])[..12].to_string()
}

#[test]
fn classify_prints_the_note_of_a_replaced_base() {
    let r = raised_project();
    let note = raised("v0", &short_of(&r, "origin/HEAD"));
    let out = classify(&r, &["--base", "v0"]);
    assert!(out.starts_with(&format!("note: {note}\n")), "{out}");
    assert_eq!(out.matches("is older than").count(), 1, "{out}");
    let json = classify(&r, &["--base", "v0", "--json"]);
    assert!(json.contains(&format!("\"notes\":[\"{note}\"]")), "{json}");
    // The base that it reads is the later merge base.
    let full = r.git_out(&["rev-parse", "origin/HEAD"]);
    assert!(json.contains(&format!("\"base\":\"{full}\"")), "{json}");
}

#[test]
fn classify_prints_no_note_for_a_base_that_stays() {
    // The guard: no `--base`, and a base at the merge base with `origin/HEAD`.
    let r = raised_project();
    assert!(!classify(&r, &[]).contains("is older than"));
    let out = classify(&r, &["--base", "origin/HEAD"]);
    assert!(!out.contains("is older than"), "{out}");
    let json = classify(&r, &["--base", "origin/HEAD", "--json"]);
    assert!(json.contains("\"notes\":[]"), "{json}");
}

#[test]
fn next_prints_the_note_of_a_replaced_base() {
    let r = raised_project();
    let note = raised("v0", &short_of(&r, "origin/HEAD"));
    let out = next(&r, &["--base", "v0"]);
    assert_eq!(out.matches(&format!("note: {note}\n")).count(), 1, "{out}");
    let json = next(&r, &["--base", "v0", "--json"]);
    assert!(json.contains(&format!("\"notes\":[\"{note}\"")), "{json}");
    assert!(!next(&r, &[]).contains("is older than"));
}

#[test]
fn status_prints_the_note_of_a_replaced_base() {
    let r = raised_project();
    let note = raised("v0", &short_of(&r, "origin/HEAD"));
    let out = status(&r, &["--base", "v0"]);
    assert_eq!(out.matches(&format!("note: {note}\n")).count(), 1, "{out}");
    let json = status(&r, &["--base", "v0", "--json"]);
    assert!(json.contains(&format!("\"notes\":[\"{note}\"]")), "{json}");
    assert!(!status(&r, &[]).contains("is older than"));
}

// The calls of git with no key of the rows `watch` and `size`

/// The base has the change `dose` with the intent status `status` and an open
/// task. The branch edits its code and does not touch its folder, and the subject
/// of the commit names it. `keys` holds the keys of `[change]`.
fn held_project(keys: &str, status: &str) -> Repo {
    let intent = intent_text(Some("routine"), None)
        .replace("status: accepted", &format!("status: {status}"));
    let r = project_with(
        &config("three-class", "standard", keys, ""),
        &intent,
        &["src/dose.py"],
        &nothing,
    );
    touch(&r);
    r.commit("feat: build dose");
    r
}

/// The arguments of each git call of `args`, one call on each line. A stub `git`
/// on `PATH` writes them to a log.
fn git_calls(r: &Repo, args: &[&str]) -> Vec<String> {
    let path = std::env::var_os("PATH").expect("PATH is set");
    let real = std::env::split_paths(&path)
        .map(|d| d.join("git"))
        .find(|p| p.is_file())
        .expect("git is on PATH");
    let stubs = Repo::empty();
    let log = stubs.dir.join("calls");
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
        log.display(),
        real.display()
    );
    let bin = stubs.dir.join("bin");
    stub_bin(&bin, "git", &script);
    let mut full: Vec<&str> = args.to_vec();
    full.push("--no-cache");
    let (code, out, err) = r.run_env(&full, &[("PATH", &path_with(&bin))], &[]);
    assert!(code == 0 || code == 1, "{args:?} exit {code}\n{out}{err}");
    fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

/// The read of the subjects of the commits of the branch.
fn reads_subjects(calls: &[String]) -> bool {
    calls.iter().any(|c| c.contains("log --format=%B"))
}

/// With no `watch-paths` and no `large-change`, no row can use the change of the
/// branch, so no command reads the subjects of the commits.
#[test]
fn with_no_key_of_the_rows_watch_and_size_no_command_reads_the_subjects() {
    for keys in ["", PATHS] {
        for args in [
            vec!["status"],
            vec!["next", "dose"],
            vec!["classify", "dose"],
            vec!["classify"],
            vec!["check"],
        ] {
            let calls = git_calls(&held_project(keys, "accepted"), &args);
            assert!(!reads_subjects(&calls), "{keys:?} {args:?}: {calls:#?}");
        }
        // `classify` reads no record, and no step of the rule reads a `draft`
        // intent, so the `draft` project gives the count of calls of the base.
        for args in [vec!["classify", "dose"], vec!["classify"]] {
            let started = git_calls(&held_project(keys, "accepted"), &args);
            let draft = git_calls(&held_project(keys, "draft"), &args);
            assert_eq!(
                started.len(),
                draft.len(),
                "git calls of {args:?} with {keys:?}"
            );
        }
    }
    // The control: with a key, `classify` reads them.
    let keys = "watch-paths = [\"ci/**\"]\n";
    let calls = git_calls(&held_project(keys, "accepted"), &["classify", "dose"]);
    assert!(reads_subjects(&calls), "{calls:#?}");
}

// `implements:` in `classify`

/// A project with the row `watch` and a field `implements` that names `value`.
fn implements_project(value: &str) -> Repo {
    let r = project_with(
        &config("three-class", "standard", "watch-paths = [\"ci/**\"]\n", ""),
        &intent_text(Some("routine"), Some(value)),
        &["src/dose.py"],
        &|r: &Repo| r.write("ci/test.yml", "name: test\n"),
    );
    touch(&r);
    r.write("ci/test.yml", "name: test again\n");
    r
}

#[test]
fn an_implements_field_that_counts_ends_the_block() {
    let r = implements_project(ADR_ID);
    let out = classify(&r, &[]);
    assert_eq!(
        out,
        format!(
            "change dose: class routine, proposal higher-risk (moment code)\n{WATCH_LINE}\n  implements: `{ADR_ID}` holds the contract of this change\n"
        )
    );
    let json = classify(&r, &["--json"]);
    assert!(
        json.contains(&format!("\"implements\":\"{ADR_ID}\"")),
        "{json}"
    );
    assert!(json.contains("\"below\":true"), "{json}");
}

#[test]
fn an_implements_field_that_does_not_count_names_its_cause() {
    // The decision is `proposed` in the base.
    let r = implements_project(ADR_PROPOSED_ID);
    let out = classify(&r, &[]);
    assert_eq!(
        out,
        format!(
            "change dose: class routine, proposal higher-risk (moment code)\n{WATCH_LINE}\n  implements: `{ADR_PROPOSED_ID}` does not count: it names no decision with the status `accepted` in the base\n  question: {QUESTION}\n"
        )
    );
    assert!(classify(&r, &["--json"]).contains("\"implements\":null"));
}

#[test]
fn an_implements_field_never_lifts_a_row_of_0_8_2() {
    let r = project_with(
        &config("three-class", "standard", PATHS, ""),
        &intent_text(Some("routine"), Some(ADR_ID)),
        &["src/dose.py"],
        &nothing,
    );
    touch(&r);
    r.write("src/payments/pay.py", "z = 2\n");
    let out = classify(&r, &[]);
    assert!(
        out.contains(&format!(
            "  implements: `{ADR_ID}` does not count: it lifts only the rows `watch` and `size`\n"
        )),
        "{out}"
    );
    assert!(out.ends_with(&format!("  question: {QUESTION}\n")), "{out}");
}

// The note of `next` (rule 17)

fn next(r: &Repo, args: &[&str]) -> String {
    let mut all = vec!["next", "dose"];
    all.extend_from_slice(args);
    let (code, out, err) = r.run(&all);
    assert_eq!(code, 0, "{all:?}\n{out}{err}");
    out
}

fn note_path() -> String {
    format!(
        "note: class `routine` is below the proposal `higher-risk` (moment code): `src/payments/pay.py` matches `src/payments/**` of `high-risk-paths`; {RAISE}"
    )
}

#[test]
fn next_prints_the_note_as_its_third_line() {
    let out = next(&path_project(), &[]);
    let lines: Vec<&str> = out.lines().collect();
    assert!(
        lines[0].starts_with("change dose (routine), stage "),
        "{out}"
    );
    assert!(lines[1].starts_with("base "), "{out}");
    // The rows of 0.8.2 give no part on `implements:`.
    assert_eq!(lines[2], note_path(), "{out}");
    // The note is no item: it has no box, and the next task stays.
    assert!(lines[3..].iter().all(|l| !l.starts_with("note:")), "{out}");
    assert!(out.contains("[ ] task t1: Edit the code"), "{out}");
}

#[test]
fn the_note_of_a_watch_row_offers_implements() {
    let out = next(&watch_project(), &[]);
    let line = out.lines().nth(2).unwrap();
    assert_eq!(
        line,
        format!(
            "note: class `routine` is below the proposal `higher-risk` (moment code): `ci/test.yml` matches `ci/**` of `watch-paths`; {RAISE}{OR_NAME}"
        ),
        "{out}"
    );
}

#[test]
fn the_note_has_at_most_300_bytes() {
    let dir = format!("ci/{0}/{0}/{0}/{0}", "d".repeat(60));
    let path = format!("{dir}/test.yml");
    let r = project("watch-paths = [\"ci/**\"]\n", &|r: &Repo| {
        r.write(&path, "name: test\n");
    });
    touch(&r);
    r.write(&path, "name: test again\n");
    let out = next(&r, &[]);
    let line = out.lines().nth(2).unwrap();
    assert!(
        line.starts_with("note: class `routine` is below the proposal `higher-risk`"),
        "{out}"
    );
    assert!(line.len() <= 300, "{} bytes: {line}", line.len());
    // The reason ends with `...` at the cut, and the end of the note stays.
    assert!(line.ends_with(&format!("...; {RAISE}{OR_NAME}")), "{line}");
}

#[test]
fn next_prints_no_note_for_a_class_at_the_proposal() {
    let high = || {
        let r = project_with(
            &config("three-class", "standard", PATHS, ""),
            &intent_text(Some("higher-risk"), None),
            &["src/dose.py"],
            &nothing,
        );
        touch(&r);
        r.write("src/payments/pay.py", "z = 2\n");
        r
    };
    // The control: the same diff in a `routine` change gives the note.
    assert!(next(&path_project(), &[]).contains("note: class `routine`"));
    let out = next(&high(), &[]);
    assert!(!out.contains("note: class"), "{out}");
    assert!(next(&high(), &["--json"]).contains("\"proposal\":null"));
}

#[test]
fn next_prints_no_note_when_a_decision_covers_each_row() {
    // The control: a decision that does not count leaves the note.
    let out = next(&implements_project(ADR_PROPOSED_ID), &[]);
    assert!(
        out.contains("note: class `routine` is below the proposal"),
        "{out}"
    );
    let r = implements_project(ADR_ID);
    let out = next(&r, &[]);
    assert!(!out.contains("note: class"), "{out}");
    // The JSON keeps the proposal and names the decision.
    let json = next(&r, &["--json"]);
    assert!(
        json.contains(&format!(
            "\"proposal\":{{\"class\":\"routine\",\"proposal\":\"higher-risk\",\"moment\":\"code\",\"reasons\":[\"`ci/test.yml` matches `ci/**` of `watch-paths`\"],\"implements\":\"{ADR_ID}\"}}"
        )),
        "{json}"
    );
}

#[test]
fn next_prints_no_note_where_sd917_is_off_by_a_rule() {
    // The control: without the rule, the same tree gives the note.
    assert!(next(&path_project(), &[]).contains("note: class `routine`"));
    let off = project_with(
        &config(
            "three-class",
            "standard",
            PATHS,
            "\n[rules]\nSD917 = \"off\"\n",
        ),
        &intent_text(Some("routine"), None),
        &["src/dose.py"],
        &nothing,
    );
    touch(&off);
    off.write("src/payments/pay.py", "z = 2\n");
    let out = next(&off, &[]);
    assert!(!out.contains("note: class"), "{out}");
    assert!(!next(&off, &["--json"]).contains("\"proposal\""));
}

#[test]
fn next_json_has_the_field_proposal_and_no_note_in_notes() {
    let json = next(&path_project(), &["--json"]);
    assert!(
        json.contains(
            "\"proposal\":{\"class\":\"routine\",\"proposal\":\"higher-risk\",\"moment\":\"code\",\"reasons\":[\"`src/payments/pay.py` matches `src/payments/**` of `high-risk-paths`\"],\"implements\":null}"
        ),
        "{json}"
    );
    assert!(json.contains("\"notes\":[]"), "{json}");
    assert!(!json.contains("note: class"), "{json}");
    // No row applies: the field is null.
    let r = project("", &nothing);
    touch(&r);
    assert!(next(&r, &["--json"]).contains("\"proposal\":null"));
}

#[test]
fn next_json_holds_the_texts_of_at_most_3_rows() {
    let r = project(PATHS, &|r: &Repo| {
        for n in 1..=5 {
            r.write(&format!("src/payments/p{n}.py"), "a = 1\n");
        }
    });
    touch(&r);
    for n in 1..=5 {
        r.write(&format!("src/payments/p{n}.py"), "a = 2\n");
    }
    let json = next(&r, &["--json"]);
    let start = json.find("\"reasons\":[").expect("reasons");
    let end = start + json[start..].find(']').unwrap();
    let reasons = &json[start..end];
    assert_eq!(reasons.matches("of `high-risk-paths`").count(), 3, "{json}");
}

// The token and the field of `status` (rule 19)

fn status(r: &Repo, args: &[&str]) -> String {
    let mut all = vec!["status"];
    all.extend_from_slice(args);
    let (code, out, err) = r.run(&all);
    assert_eq!(code, 0, "{all:?}\n{out}{err}");
    out
}

fn line_of_dose(out: &str) -> &str {
    out.lines()
        .find(|l| l.starts_with("dose "))
        .expect("a line of dose")
}

#[test]
fn status_has_the_token_after_the_class() {
    let out = status(&path_project(), &[]);
    assert!(
        line_of_dose(&out).starts_with("dose routine proposal higher-risk "),
        "{out}"
    );
    // No row applies: no token.
    let r = project("", &nothing);
    touch(&r);
    let out = status(&r, &[]);
    assert!(line_of_dose(&out).starts_with("dose routine "), "{out}");
    assert!(!out.contains("proposal"), "{out}");
}

#[test]
fn status_has_no_token_for_a_valid_implements_and_keeps_the_field() {
    // The control: a decision that does not count leaves the token.
    let out = status(&implements_project(ADR_PROPOSED_ID), &[]);
    assert!(
        line_of_dose(&out).contains(" proposal higher-risk "),
        "{out}"
    );
    let r = implements_project(ADR_ID);
    let out = status(&r, &[]);
    assert!(!out.contains("proposal"), "{out}");
    let json = status(&r, &["--json"]);
    assert!(
        json.contains(&format!("\"implements\":\"{ADR_ID}\"}}")),
        "{json}"
    );
}

#[test]
fn status_json_has_the_field_proposal_for_each_change() {
    let json = status(&path_project(), &["--json"]);
    assert!(
        json.contains(
            "\"proposal\":{\"class\":\"routine\",\"proposal\":\"higher-risk\",\"moment\":\"code\",\"reasons\":[\"`src/payments/pay.py` matches `src/payments/**` of `high-risk-paths`\"],\"implements\":null}"
        ),
        "{json}"
    );
}

#[test]
fn status_and_next_show_no_proposal_in_lite() {
    // The guard of `lite` has the golden files. The control: `standard` shows it.
    let json = status(&lite_project("standard"), &["--json"]);
    assert!(json.contains("\"proposal\":{"), "{json}");
    let json = status(&lite_project("lite"), &["--json"]);
    assert!(!json.contains("\"proposal\""), "{json}");
    assert!(!next(&lite_project("lite"), &["--json"]).contains("\"proposal\""));
    assert!(next(&lite_project("standard"), &[]).contains("note: class `routine`"));
}

// The golden files of the 7 cases of rules 15 and 16. Each case is a fixture
// where only its row applies. The files come from the binary of the change, and
// the author reads each one against the rules (tasks t18 to t22 of the plan).
// Record them with a narrow filter, such as `UPDATE_GOLDEN=1 cargo test --test
// classify_cmd golden_layer_delta`. The filter `golden` also matches the 4
// guards of `lite` (`lite_*_matches_the_golden_file*`), and `UPDATE_GOLDEN`
// would overwrite their files of the base.

/// The project of one case, with the diff of the case in the working tree.
fn golden_case(name: &str) -> Repo {
    let layers = "high-risk-layers = [\"requirements\"]\n";
    match name {
        "layer-delta" => {
            let r = project(layers, &|r: &Repo| r.write(SPEC, SPEC_TEXT));
            r.write(
                INTENT,
                &intent_text(Some("routine"), None).replace("too high", "too big"),
            );
            r
        }
        "layer-diff" => {
            let r = project(layers, &nothing);
            touch(&r);
            r.write(VALVES, &VALVES_TEXT.replace("of that bed", "of its bed"));
            r
        }
        "path" => path_project(),
        "watch" => watch_project(),
        "size" => {
            let r = project("large-change = { files = 2, lines = 1000 }\n", &nothing);
            touch(&r);
            r.write("src/other.py", "y = 2\n");
            r.write("src/third.py", "w = 2\n");
            r
        }
        "owner" => {
            let r = project_with(
                &config(
                    "three-class",
                    "standard",
                    "",
                    "\n[owners]\n\"src/other.py\" = [\"valve-reviewer\"]\n",
                ),
                &intent_text(Some("routine"), None),
                &["src/dose.py"],
                &nothing,
            );
            r.write("src/other.py", "y = 2\n");
            r
        }
        "none" => {
            let r = project("", &nothing);
            touch(&r);
            r
        }
        other => panic!("no case {other}"),
    }
}

#[test]
fn the_fixtures_of_the_rows_of_0_8_2_give_sd917_in_check() {
    // The guard, with a positive control: each fixture has the cause of its row,
    // so a golden case below never reads a fixture that its row does not reach.
    for (case, needle) in [
        ("layer-delta", "the delta targets `"),
        ("layer-diff", "the diff changes the requirement `"),
        ("path", "of `high-risk-paths`"),
    ] {
        let (code, out, err) = golden_case(case).run(&["check"]);
        // The fixture `layer-delta` edits an accepted intent, so SD943 is an
        // error there (ADR 0058).
        let want = if case == "layer-delta" { 1 } else { 0 };
        assert_eq!(code, want, "{case}: {out}{err}");
        let line = out
            .lines()
            .find(|l| l.contains(": warning SD917 "))
            .unwrap_or_else(|| panic!("{case}: no SD917\n{out}"));
        assert!(line.contains(needle), "{case}: {line}");
    }
}

fn golden_text(name: &str) {
    let r = golden_case(name);
    let out = classify(&r, &[]);
    golden(&format!("{name}.txt"), &mask(&r, &out));
}

fn golden_json(name: &str) {
    let r = golden_case(name);
    let out = classify(&r, &["--json"]);
    golden(&format!("{name}.json"), &mask(&r, &out));
}

#[test]
fn golden_layer_delta_txt() {
    golden_text("layer-delta");
}

#[test]
fn golden_layer_delta_json() {
    golden_json("layer-delta");
}

#[test]
fn golden_layer_diff_txt() {
    golden_text("layer-diff");
}

#[test]
fn golden_layer_diff_json() {
    golden_json("layer-diff");
}

#[test]
fn golden_path_txt() {
    golden_text("path");
}

#[test]
fn golden_path_json() {
    golden_json("path");
}

#[test]
fn golden_watch_txt() {
    golden_text("watch");
}

#[test]
fn golden_watch_json() {
    golden_json("watch");
}

#[test]
fn golden_size_txt() {
    golden_text("size");
}

#[test]
fn golden_size_json() {
    golden_json("size");
}

#[test]
fn golden_owner_txt() {
    golden_text("owner");
}

#[test]
fn golden_owner_json() {
    golden_json("owner");
}

#[test]
fn golden_none_txt() {
    golden_text("none");
}

#[test]
fn golden_none_json() {
    golden_json("none");
}
