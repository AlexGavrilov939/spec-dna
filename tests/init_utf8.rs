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
