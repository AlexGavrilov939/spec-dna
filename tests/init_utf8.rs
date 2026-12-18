//! Tests that `init` stops before any question and before any write if
//! `AGENTS.md` or `CLAUDE.md` is not valid UTF-8. A read with a lossy text would
//! replace the file with the generated line, or change each byte that is no
//! UTF-8 into U+FFFD. The fixtures use example names only.

mod common;

use common::*;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Text with a Latin-1 byte (`\xe8`).
const LATIN: &[u8] = b"# R\xe8gles\n\nUse the names.\n";

fn answers_file(text: &str) -> String {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!(
        "spec-dna-init-utf8-{}-{n}.toml",
        std::process::id()
    ));
    fs::write(&path, text).unwrap();
    path.display().to_string()
}

/// The answers that write the most files: the strictest profile, the full
/// harness with each skill, the copies, the evals, a CI file and a hook.
fn max_answers(hook: &str) -> String {
    format!(
        "profile = \"strict\"\nharness = \"full\"\nharness-skills = [\"brainstorm\", \"specify\", \"clarify\", \"write-plan\", \"execute\", \"tdd\", \"review\", \"verify\", \"finish\", \"debug\", \"post-mortem\"]\nharness-review-md = true\nadapters = [\"agents-md\", \"claude-md\", \"skill\", \"agents-skills\"]\nevals = \"skeleton\"\nci = \"github\"\nhook = \"{hook}\"\n"
    )
}

/// A project of one committed file.
fn bare() -> Repo {
    let r = Repo::new();
    r.write("README.md", "# Project\n");
    r.commit("base");
    r
}

/// Each file that `init` writes with the answers `max_answers`, from a run in
/// a project of one file. The copies in `.agents/` are not in the list: they
/// have their own rule. The list is found by a run, so no list is written by
/// hand.
fn written_paths(hook: &str) -> Vec<String> {
    let r = bare();
    let answers = answers_file(&max_answers(hook));
    let (code, out, err) = r.run(&["init", "--answers", &answers]);
    assert_eq!(code, 0, "{out}{err}");
    let _ = fs::remove_file(answers);
    let mut paths: Vec<String> = r
        .git_out(&["status", "--porcelain", "-uall"])
        .lines()
        .map(|l| l[3..].to_string())
        .filter(|p| !p.starts_with(".agents/"))
        .collect();
    paths.sort();
    assert!(paths.len() > 25, "{paths:?}");
    paths
}

fn project(files: &[&str]) -> Repo {
    let r = Repo::new();
    r.write("README.md", "# Project\n");
    for f in files {
        let full = r.dir.join(f);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, LATIN).unwrap();
    }
    r.commit("base");
    r
}

fn assert_stops(r: &Repo, bad: &[&str]) {
    let valid = answers_file("harness = \"none\"\n");
    let invalid = answers_file("no-such-key = 1\n");
    let forms: [Vec<&str>; 7] = [
        vec!["init"],
        vec!["init", "--non-interactive"],
        vec!["init", "--dry-run"],
        vec!["init", "--answers", &valid],
        // An answer file that is not valid must not come before the refusal.
        vec!["init", "--answers", &invalid],
        vec!["init", "--reconfigure", "--non-interactive"],
        vec!["init", "--non-interactive", "--dry-run", "--json"],
    ];
    let before = tree_bytes(&r.dir);
    for args in forms {
        let (code, out, err) = r.run(&args);
        let said = format!("{out}{err}");
        assert_eq!(code, 1, "{args:?}: {said}");
        assert!(out.trim().is_empty(), "{args:?}: stdout: {out}");
        for path in bad {
            assert!(said.contains(&format!("`{path}`")), "{args:?}: {said}");
        }
        assert!(said.contains("not valid UTF-8"), "{args:?}: {said}");
        assert!(said.contains("init changes nothing"), "{args:?}: {said}");
        assert!(!said.contains('\u{fffd}'), "{args:?}: {said}");
        assert_eq!(tree_bytes(&r.dir), before, "{args:?}: the tree changed");
    }
    let _ = fs::remove_file(valid);
    let _ = fs::remove_file(invalid);
}

#[test]
fn a_file_that_is_not_utf8_stops_init_before_any_question_or_write() {
    for bad in [&["AGENTS.md"][..], &["CLAUDE.md"][..]] {
        let r = project(bad);
        assert_stops(&r, bad);
        assert!(!r.dir.join("spec-dna.toml").exists());
    }
}

/// The other files that `init` reads as text and can change.
#[test]
fn a_hook_or_settings_or_review_file_that_is_not_utf8_stops_init_too() {
    for bad in [
        ".pre-commit-config.yaml",
        ".husky/pre-commit",
        ".claude/settings.json",
        "REVIEW.md",
    ] {
        let r = project(&[bad]);
        assert_stops(&r, &[bad]);
    }
}

#[test]
fn init_names_each_file_that_is_not_utf8() {
    let r = project(&["AGENTS.md", "CLAUDE.md"]);
    assert_stops(&r, &["AGENTS.md", "CLAUDE.md"]);
}

/// With a configuration that exists, the same stop holds.
#[test]
fn a_file_that_is_not_utf8_stops_init_with_a_configuration_that_exists() {
    let r = Repo::new();
    r.write("README.md", "# Project\n");
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("init");
    fs::write(r.dir.join("AGENTS.md"), LATIN).unwrap();
    r.commit("not utf-8");
    let before = tree_bytes(&r.dir);
    for args in [&["init"][..], &["init", "--dry-run"]] {
        let (code, out, err) = r.run(args);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
        assert!(out.trim().is_empty(), "{args:?}: {out}");
        assert!(
            err.contains("`AGENTS.md`") && err.contains("not valid UTF-8"),
            "{err}"
        );
        assert_eq!(tree_bytes(&r.dir), before, "{args:?}");
    }
}

/// A UTF-8 file with the same content keeps its lines and gets the line.
#[test]
fn a_utf8_file_keeps_its_lines() {
    let r = Repo::new();
    r.write("README.md", "# Project\n");
    r.write("AGENTS.md", "# R\u{e8}gles\n\nUse the names.\n");
    r.commit("base");
    let valid = answers_file("harness = \"none\"\n");
    let (code, out, err) = r.run(&["init", "--answers", &valid]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.read("AGENTS.md")
            .starts_with("# R\u{e8}gles\n\nUse the names.\n")
    );
    let _ = fs::remove_file(valid);
}

/// The files that `init` writes, found by a run with the most answers.
fn every_written_path() -> Vec<String> {
    let mut all = written_paths("pre-commit");
    all.extend(written_paths("husky"));
    all.sort();
    all.dedup();
    all
}

/// Each file that `init` can write stops `init` if it is not UTF-8: in a new
/// project, with the default answers and with the answers that write it.
#[test]
fn every_file_that_init_writes_stops_init_when_it_is_not_utf8() {
    let paths = every_written_path();
    for path in &paths {
        let r = project(&[path]);
        let answers = answers_file(&max_answers("pre-commit"));
        let before = tree_bytes(&r.dir);
        for args in [
            vec!["init", "--non-interactive"],
            vec!["init", "--answers", &answers],
        ] {
            let (code, out, err) = r.run(&args);
            let said = format!("{out}{err}");
            assert_eq!(code, 1, "{path} {args:?}: {said}");
            assert!(said.contains(&format!("`{path}`")), "{path}: {said}");
            assert!(said.contains("not valid UTF-8"), "{path}: {said}");
            assert_eq!(tree_bytes(&r.dir), before, "{path} {args:?}");
        }
        let _ = fs::remove_file(answers);
    }
}

/// The same in a project that `init` set up, for the run that adds the
/// adapters and for `--reconfigure`.
#[test]
fn every_file_that_init_wrote_stops_a_second_run_when_it_is_not_utf8() {
    let paths = every_written_path();
    for path in &paths {
        let r = bare();
        let answers = answers_file(&max_answers("pre-commit"));
        let (code, out, err) = r.run(&["init", "--answers", &answers]);
        assert_eq!(code, 0, "{out}{err}");
        r.commit("init");
        if !r.dir.join(path).exists() {
            // A file of the other hook: not in this project.
            let _ = fs::remove_file(answers);
            continue;
        }
        fs::write(r.dir.join(path), LATIN).unwrap();
        r.commit("not utf-8");
        let before = tree_bytes(&r.dir);
        for args in [
            vec!["init", "--non-interactive"],
            vec!["init", "--reconfigure", "--answers", &answers],
            vec!["init", "--non-interactive", "--dry-run"],
        ] {
            let (code, out, err) = r.run(&args);
            let said = format!("{out}{err}");
            assert_eq!(code, 1, "{path} {args:?}: {said}");
            assert!(said.contains(&format!("`{path}`")), "{path}: {said}");
            assert_eq!(tree_bytes(&r.dir), before, "{path} {args:?}");
        }
        let _ = fs::remove_file(answers);
    }
}

/// The repro of the report: an agent file of the project, with a Latin-1 byte,
/// at a path that `init` writes.
#[test]
fn a_file_of_the_project_that_is_not_utf8_is_never_replaced() {
    let r = Repo::new();
    r.write("docs/a.md", "# D\n");
    let full = r.dir.join(".claude/agents/verifier.md");
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(&full, b"my agent calf\xe9\n").unwrap();
    r.commit("base");
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("`.claude/agents/verifier.md`"), "{err}");
    assert_eq!(fs::read(&full).unwrap(), b"my agent calf\xe9\n");
}

/// A file of the project in a folder that `init` reads, with a name that
/// `init` does not write, is read too, so it is not treated as absent.
#[test]
fn an_own_agent_or_skill_file_that_is_not_utf8_stops_init() {
    for path in [".claude/agents/mine.md", ".claude/skills/mine/SKILL.md"] {
        let r = project(&[path]);
        assert_stops(&r, &[path]);
    }
}

/// A non-UTF-8 configuration is named as such, and not as a missing file.
#[test]
fn a_configuration_that_is_not_utf8_is_named() {
    let r = project(&["spec-dna.toml"]);
    for args in [
        &["init"][..],
        &["init", "--non-interactive"],
        &["init", "--reconfigure"],
    ] {
        let (code, out, err) = r.run(args);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
        assert!(
            err.contains("`spec-dna.toml`") && err.contains("not valid UTF-8"),
            "{err}"
        );
        assert!(!err.contains("no spec-dna.toml"), "{err}");
    }
}

/// A file that exists and cannot be read is no absent file.
#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_stops_init() {
    use std::os::unix::fs::PermissionsExt;
    let r = bare();
    r.write("REVIEW.md", "# Review\n");
    r.commit("a file");
    let full = r.dir.join("REVIEW.md");
    fs::set_permissions(&full, fs::Permissions::from_mode(0o000)).unwrap();
    // A process that can read the file (root) cannot show the case.
    if fs::read(&full).is_ok() {
        fs::set_permissions(&full, fs::Permissions::from_mode(0o644)).unwrap();
        return;
    }
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    fs::set_permissions(&full, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("`REVIEW.md`") && err.contains("cannot be read"),
        "{err}"
    );
}
