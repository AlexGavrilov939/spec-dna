//! The guard of `lite` for the change `agents-skills` (rules 8 and 21): in
//! `lite` with no key `agents-skills`, no output of an existing command
//! changes. The golden files of `tests/golden/agents-skills/lite/` were
//! recorded with the binary of the base, before any code change of the slice.
//! A later change of an output of `lite` changes those files in the plan of its
//! own change. To regenerate them:
//! `UPDATE_GOLDEN=1 cargo test --test agents_skills_lite`.

mod common;

use common::*;
use std::fs;
use std::path::{Path, PathBuf};

/// The answers of the guard: `lite` with the lean harness.
const ANSWERS: &str = "profile = \"lite\"\nharness = \"lean\"\n";

/// The e-mail of the project, for the key `approvers`.
const OWNER: &str = "owner@example.test";

/// A project that has a `CLAUDE.md` and no `AGENTS.md`.
fn fixture() -> Repo {
    let r = Repo::new();
    r.git(&["config", "user.email", OWNER]);
    r.write(
        "CLAUDE.md",
        "# Project rules\n\n- Run the tests before a commit.\n",
    );
    r.commit_at("existing project", FIXTURE_DATE);
    r
}

/// Runs the binary with no git configuration of the machine.
fn run(r: &Repo, args: &[&str]) -> (i32, String, String) {
    r.run_env(
        args,
        &[
            ("HOME", r.dir.to_str().unwrap()),
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_NOSYSTEM", "1"),
        ],
        &[],
    )
}

/// Runs `init` with an answers file that lies next to the repository.
fn init_with(r: &Repo, answers: &str) -> (i32, String, String) {
    let file = PathBuf::from(format!("{}-answers.toml", r.dir.display()));
    fs::write(&file, answers).unwrap();
    let out = run(r, &["init", "--answers", file.to_str().unwrap()]);
    let _ = fs::remove_file(&file);
    out
}

/// Replaces the parts that change from run to run: the path of the
/// repository and the version of the binary.
fn mask(r: &Repo, text: &str) -> String {
    let mut out = text.to_string();
    let dir = r.dir.to_string_lossy().into_owned();
    let canonical = fs::canonicalize(&r.dir)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| dir.clone());
    for path in [canonical, dir] {
        out = out.replace(&path, "<DIR>");
    }
    out = out.replace(VERSION, "<VERSION>");
    // Each commit id, full or shortened to 7 characters or more.
    let id = r.git_out(&["rev-parse", "HEAD"]);
    for len in (7..=id.len()).rev() {
        out = out.replace(&id[..len], "<COMMIT>");
    }
    out
}

/// The text of one run: the command, the exit code, stdout and stderr.
fn section(r: &Repo, args: &[&str], result: &(i32, String, String)) -> String {
    let (code, out, err) = result;
    let mut text = format!("$ spec-dna {}\nexit: {code}\n", args.join(" "));
    text.push_str("--- stdout\n");
    text.push_str(out);
    if !out.ends_with('\n') && !out.is_empty() {
        text.push('\n');
    }
    text.push_str("--- stderr\n");
    text.push_str(err);
    if !err.ends_with('\n') && !err.is_empty() {
        text.push('\n');
    }
    mask(r, &text)
}

/// The paths of the working tree, one on each line. `.git` is not in it.
fn files_of(r: &Repo) -> String {
    let mut text = String::from("--- files\n");
    for (path, _) in tree_bytes(&r.dir) {
        text.push_str(&path);
        text.push('\n');
    }
    text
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

/// Compares `actual` with the golden file `name`, or writes it with
/// `UPDATE_GOLDEN`.
fn golden(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/agents-skills/lite")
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

#[test]
fn lite_init_matches_the_golden_files_of_the_base() {
    let r = fixture();
    let result = init_with(&r, ANSWERS);
    assert_eq!(result.0, 0, "{}{}", result.1, result.2);
    let mut text = section(&r, &["init", "--answers", "<ANSWERS>"], &result);
    text.push_str(&files_of(&r));
    golden("init.txt", &text);
    golden("init-config.toml", &mask(&r, &r.read("spec-dna.toml")));
    // The facts that the guard needs: no `AGENTS.md` and no neutral folder.
    assert!(!r.dir.join("AGENTS.md").exists());
    assert!(!r.dir.join(".agents").exists());
}

#[test]
fn lite_answers_with_the_value_agents_skills_match_the_golden_file_of_the_base() {
    let r = fixture();
    let answers = "profile = \"lite\"\nharness = \"lean\"\nadapters = [\"agents-skills\"]\n";
    let result = init_with(&r, answers);
    // The base knows no such value: the error is the same as for any wrong name.
    assert_ne!(result.0, 0, "{}{}", result.1, result.2);
    let mut text = section(&r, &["init", "--answers", "<ANSWERS>"], &result);
    text.push_str(&files_of(&r));
    golden("answers-error.txt", &text);
}

#[test]
fn lite_check_matches_the_golden_files_of_the_base() {
    let r = fixture();
    let result = init_with(&r, ANSWERS);
    assert_eq!(result.0, 0, "{}{}", result.1, result.2);
    r.commit_at("init", FIXTURE_DATE);
    for (name, args) in [
        ("check.txt", &["check", "--all"][..]),
        ("check.json", &["check", "--all", "--json"][..]),
    ] {
        let result = run(&r, args);
        let text = if name.ends_with(".json") {
            // A JSON file holds only the JSON. The text file records the exit code.
            assert_eq!(result.0, 0, "{}{}", result.1, result.2);
            assert!(result.2.is_empty(), "{}", result.2);
            zero_counters(&mask(&r, result.1.trim_end()))
        } else {
            section(&r, args, &result)
        };
        golden(name, &format!("{}\n", text.trim_end()));
    }
}

/// A `lite` project of 0.6.1 with a `[harness]` table, so that `upgrade` has
/// an earlier pin to move.
fn upgrade_fixture() -> Repo {
    let r = Repo::from_fixture("v061", &[]);
    let text = r.read("spec-dna.toml");
    assert!(text.contains("spec-dna = \"0.6.1\""), "{text}");
    assert!(text.contains("\n[harness]\n"), "{text}");
    r.write(
        "spec-dna.toml",
        &text.replace("profile = \"standard\"", "profile = \"lite\""),
    );
    r.commit_at("lite", FIXTURE_DATE);
    r
}

#[test]
fn lite_upgrade_matches_the_golden_file_of_the_base() {
    let r = upgrade_fixture();
    let result = run(&r, &["upgrade"]);
    assert_eq!(result.0, 0, "{}{}", result.1, result.2);
    let mut text = section(&r, &["upgrade"], &result);
    // A leading space of the status code becomes `_`, so that no line has an
    // odd indent (`.editorconfig`).
    text.push_str("--- status\n");
    for line in r.git_out(&["status", "--porcelain"]).lines() {
        match line.strip_prefix(' ') {
            Some(rest) => text.push_str(&format!("_{rest}\n")),
            None => text.push_str(&format!("{line}\n")),
        }
    }
    golden("upgrade.txt", &text);
}
