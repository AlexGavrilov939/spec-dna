//! Tests that `init` checks the links of the files that it writes before it
//! reads a configuration, asks a question or reads an answer file. A link at
//! `spec-dna.toml`, `AGENTS.md`, `CLAUDE.md` or in the path of the adapter
//! skill (`.claude`, `.claude/skills`, `.claude/skills/spec-dna`) stops `init`
//! with exit code 1. The command names the link, prints nothing to stdout and
//! writes nothing, also outside the repository. The fixtures use example names
//! only.

#![cfg(unix)]

mod common;

use common::outside::Outside;
use common::*;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// The links that stop `init` at once: the link, and the kind of its target.
/// `true` means a folder in the path of a file.
const LINKS: [(&str, bool); 7] = [
    ("CLAUDE.md", false),
    ("AGENTS.md", false),
    ("spec-dna.toml", false),
    (".claude", true),
    (".claude/skills", true),
    (".claude/skills/spec-dna", true),
    (".claude/skills/spec-dna/SKILL.md", false),
];

/// Where a link points.
#[derive(Clone, Copy, Debug)]
enum Target {
    /// A file or a folder in the repository.
    Inside,
    /// A file or a folder outside the repository.
    Outside,
    /// A name that does not exist.
    Dangling,
}

const TARGETS: [Target; 3] = [Target::Inside, Target::Outside, Target::Dangling];

/// Each file, folder and link of `dir`, with its bytes or its target. It follows
/// no link, so a dangling link and a link to a folder outside are safe.
fn snapshot(dir: &Path) -> Vec<(String, String)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
        for e in fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            let rel = path.strip_prefix(root).unwrap().display().to_string();
            if rel == ".git" {
                continue;
            }
            let meta = fs::symlink_metadata(&path).unwrap();
            if meta.file_type().is_symlink() {
                let to = fs::read_link(&path).unwrap();
                out.push((rel, format!("link to {}", to.display())));
            } else if meta.is_dir() {
                out.push((rel.clone(), "folder".into()));
                walk(root, &path, out);
            } else {
                out.push((
                    rel,
                    String::from_utf8_lossy(&fs::read(&path).unwrap()).into(),
                ));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// A repository with a link at `at`, and the folder outside that the link can
/// name. The commit holds the link.
fn case(at: &str, folder: bool, target: Target) -> (Repo, Outside) {
    let r = Repo::new();
    r.write("README.md", "# Project\n");
    let outside = Outside::new(if matches!(target, Target::Dangling) {
        None
    } else {
        Some("kept\n")
    });
    let link = r.dir.join(at);
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    match (target, folder) {
        (Target::Inside, false) => {
            r.write("real.md", "# Real\n");
            symlink("real.md", &link).unwrap();
        }
        (Target::Inside, true) => {
            fs::create_dir_all(r.dir.join("elsewhere")).unwrap();
            let up = "../".repeat(at.matches('/').count());
            symlink(format!("{up}elsewhere"), &link).unwrap();
        }
        (Target::Outside, false) | (Target::Dangling, false) => outside.link_file(&link),
        (Target::Outside, true) => outside.link_dir(&link),
        (Target::Dangling, true) => symlink(outside.dir.join("no-such"), &link).unwrap(),
    }
    r.commit("a link");
    (r, outside)
}

/// A file for `--answers` outside the repository.
fn answers_file(text: &str) -> String {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!(
        "spec-dna-entry-links-{}-{n}.toml",
        std::process::id()
    ));
    fs::write(&path, text).unwrap();
    path.display().to_string()
}

/// Runs each form of `init` against `r` and checks the refusal.
fn assert_refused(r: &Repo, outside: &Outside, at: &str, label: &str) {
    let valid = answers_file("harness = \"none\"\n");
    let invalid = answers_file("no-such-key = 1\n");
    let forms: [Vec<&str>; 8] = [
        vec!["init"],
        vec!["init", "--non-interactive"],
        vec!["init", "--dry-run"],
        vec!["init", "--answers", &valid],
        vec!["init", "--answers", &valid, "--dry-run"],
        // An answer file that is not valid must not come before the refusal.
        vec!["init", "--answers", &invalid],
        vec!["init", "--reconfigure", "--non-interactive"],
        vec!["init", "--non-interactive", "--dry-run", "--json"],
    ];
    let before = snapshot(&r.dir);
    for args in forms {
        let form = format!("{label} {args:?}");
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 1, "{form}: {out}{err}");
        assert!(out.trim().is_empty(), "{form}: stdout: {out}");
        assert!(
            err.contains(&format!("the symbolic link `{at}`")),
            "{form}: {err}"
        );
        assert!(
            err.contains("init does not write or move through a link")
                || err.contains("init does not write a path that is outside"),
            "{form}: {err}"
        );
        assert_eq!(snapshot(&r.dir), before, "{form}: the tree changed");
        outside.assert_untouched(&form);
    }
    let _ = fs::remove_file(valid);
    let _ = fs::remove_file(invalid);
}

#[test]
fn a_link_at_an_entry_file_stops_init_before_everything_else() {
    for (at, folder) in LINKS {
        for target in TARGETS {
            let (r, outside) = case(at, folder, target);
            assert_refused(&r, &outside, at, &format!("{at} {target:?}"));
        }
    }
}

/// A link at `CLAUDE.md` stops `init` also when a `spec-dna.toml` exists, so
/// the refusal does not depend on the pin or on the answers.
#[test]
fn a_link_stops_init_with_a_configuration_that_exists() {
    for (at, folder) in LINKS {
        if at == "spec-dna.toml" {
            continue;
        }
        let r = Repo::new();
        r.write("README.md", "# Project\n");
        let (code, out, err) = r.run(&["init", "--non-interactive"]);
        assert_eq!(code, 0, "{out}{err}");
        r.commit("init");
        let outside = Outside::new(Some("kept\n"));
        let link = r.dir.join(at);
        if folder {
            fs::remove_dir_all(&link).unwrap();
            outside.link_dir(&link);
        } else {
            fs::remove_file(&link).unwrap_or(());
            outside.link_file(&link);
        }
        r.commit("a link");
        for args in [
            &["init"][..],
            &["init", "--dry-run"],
            &["init", "--reconfigure"],
        ] {
            let before = snapshot(&r.dir);
            let (code, out, err) = r.run(args);
            let form = format!("{at} {args:?}");
            assert_eq!(code, 1, "{form}: {out}{err}");
            assert!(out.trim().is_empty(), "{form}: {out}");
            assert!(
                err.contains(&format!("the symbolic link `{at}`")),
                "{form}: {err}"
            );
            assert_eq!(snapshot(&r.dir), before, "{form}");
            outside.assert_untouched(&form);
        }
    }
}

/// A link at a file that the chosen adapters do not write still stops `init`:
/// the check comes before the questions, so it cannot know the answers.
#[test]
fn the_refusal_does_not_wait_for_the_answers() {
    let (r, outside) = case("CLAUDE.md", false, Target::Inside);
    let only_agents = answers_file("harness = \"none\"\nadapters = [\"agents-md\"]\n");
    let (code, out, err) = r.run(&["init", "--answers", &only_agents]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("the symbolic link `CLAUDE.md`"), "{err}");
    assert!(!r.dir.join("spec-dna.toml").exists());
    outside.assert_untouched("answers");
    let _ = fs::remove_file(only_agents);
}

/// A repository with no link still runs `init`.
#[test]
fn a_repository_with_no_link_runs_init() {
    let r = Repo::new();
    r.write("README.md", "# Project\n");
    r.commit("base");
    let valid = answers_file("harness = \"none\"\n");
    let (code, out, err) = r.run(&["init", "--answers", &valid]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.dir.join("spec-dna.toml").exists());
    let _ = fs::remove_file(valid);
}

/// A `spec-dna.toml` that is a link to a valid configuration stops `init`: the
/// check does not read the file through the link. The pin of the target does
/// not matter.
#[test]
fn a_link_to_a_valid_configuration_stops_init() {
    for pin in [VERSION, "0.1.0"] {
        let r = Repo::new();
        r.write("README.md", "# Project\n");
        r.write(
            "real.toml",
            &format!("spec-dna = \"{pin}\"\nprofile = \"standard\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"),
        );
        symlink("real.toml", r.dir.join("spec-dna.toml")).unwrap();
        r.commit("a link");
        let before = snapshot(&r.dir);
        let (code, out, err) = r.run(&["init", "--non-interactive"]);
        assert_eq!(code, 1, "{pin}: {out}{err}");
        assert!(out.trim().is_empty(), "{pin}: {out}");
        assert!(
            err.contains("the symbolic link `spec-dna.toml`"),
            "{pin}: {err}"
        );
        assert_eq!(snapshot(&r.dir), before, "{pin}");
    }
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

/// Each folder and file in the path of each file that `init` writes.
fn every_place() -> Vec<String> {
    let mut places = Vec::new();
    for hook in ["pre-commit", "husky"] {
        for path in written_paths(hook) {
            let parts: Vec<&str> = path.split('/').collect();
            for i in 1..=parts.len() {
                places.push(parts[..i].join("/"));
            }
        }
    }
    places.sort();
    places.dedup();
    places
}

/// A link at any file that `init` writes, or at any folder above it, stops
/// `init` before its first question (an answer file that is not valid comes
/// after the stop), so the run writes nothing. This holds for a link inside the
/// repository, a link to a folder outside and a link to nothing.
#[test]
fn a_link_anywhere_in_the_path_of_a_written_file_stops_init_at_once() {
    let invalid = answers_file("no-such-key = 1\n");
    let places = every_place();
    assert!(places.len() > 30, "{places:?}");
    for at in &places {
        for target in TARGETS {
            let r = bare();
            let outside = Outside::new(if matches!(target, Target::Dangling) {
                None
            } else {
                Some("kept\n")
            });
            let link = r.dir.join(at);
            fs::create_dir_all(link.parent().unwrap()).unwrap();
            match target {
                Target::Inside => {
                    fs::create_dir_all(r.dir.join("elsewhere")).unwrap();
                    let up = "../".repeat(at.matches('/').count());
                    symlink(format!("{up}elsewhere"), &link).unwrap();
                }
                Target::Outside => outside.link_dir(&link),
                Target::Dangling => symlink(outside.dir.join("no-such"), &link).unwrap(),
            }
            r.commit("a link");
            let before = snapshot(&r.dir);
            for args in [
                vec!["init", "--answers", &invalid],
                vec!["init", "--non-interactive", "--dry-run"],
            ] {
                let form = format!("{at} {target:?} {args:?}");
                let (code, out, err) = r.run(&args);
                assert_eq!(code, 1, "{form}: {out}{err}");
                assert!(out.trim().is_empty(), "{form}: stdout: {out}");
                assert!(err.contains("the symbolic link"), "{form}: {err}");
                assert!(err.contains(&format!("`{at}`")), "{form}: {err}");
                assert_eq!(snapshot(&r.dir), before, "{form}: the tree changed");
                outside.assert_untouched(&form);
            }
        }
    }
    let _ = fs::remove_file(invalid);
}
