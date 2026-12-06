//! The git calls of `status`, `next` and `classify <slug>` (ADR 0040). A change
//! that a commit of the branch added and then deleted (a born change) takes part
//! in the count of the changes of the diff, and in nothing else that these
//! commands print. So these commands must not read its text from history: the
//! number of git calls stays the same for 0 and for 5 born changes. `classify`
//! with no slug keeps the full read, because the table of the diff needs it.
//!
//! Each fixture is a git repository with a base commit on `main`, an
//! `origin/HEAD` that names it, and a branch `feature` with 1 live change and
//! `n` born changes. A stub `git` on `PATH` writes 1 line to a log for each call.

mod common;

use common::*;
use std::fs;
use std::path::{Path, PathBuf};

const LIVE: &str = "docs/intent/live/intent.md";
const LIVE_PLAN: &str = "docs/intent/live/plan.md";

fn config() -> String {
    "[change]\npolicy = \"three-class\"\nwatch-paths = [\"ci/**\", \"src/**\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nkeep = \"until-finished\"\n".to_string()
}

fn intent(title: &str) -> String {
    format!(
        "---\nstatus: draft\nclass: routine\n---\n# {title}\n\n## Intent\n\nThe dose is too high.\n"
    )
}

fn plan() -> String {
    "---\nstatus: draft\n---\n# Plan\n\n## Files\n\n- `src/dose.py`\n\n## Order\n\n- [ ] t1: Edit the code. Files: `src/dose.py`. Verify: a test.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n"
        .to_string()
}

/// The project: a base commit, the live change `live` (with a plan when
/// `with_plan`), then `born` pairs of commits that add and delete a change.
fn project(born: usize, with_plan: bool) -> Repo {
    let r = Repo::with_config(&config());
    r.write("docs/readme.md", "# Readme\n");
    r.write("src/dose.py", "x = 1\n");
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(LIVE, &intent("Live"));
    if with_plan {
        r.write(LIVE_PLAN, &plan());
    }
    r.write("ci/build.yml", "on: push\n");
    r.write("src/dose.py", "x = 2\n");
    r.commit("live");
    for k in 0..born {
        let path = format!("docs/intent/c{k}/intent.md");
        r.write(&path, &intent(&format!("Born {k}")));
        r.commit(&format!("add c{k}"));
        r.git(&["rm", "-q", &path]);
        r.commit(&format!("remove c{k}"));
    }
    r
}

/// The path of the first `git` on `PATH`.
fn real_git() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is set");
    std::env::split_paths(&path)
        .map(|d| d.join("git"))
        .find(|p| p.is_file())
        .expect("git is on PATH")
}

/// The output of `args` and the number of git calls that it made.
fn counted(r: &Repo, args: &[&str]) -> (String, usize) {
    let stubs = Repo::empty();
    let log = stubs.dir.join("calls");
    let script = format!(
        "#!/bin/sh\necho call >> '{}'\nexec '{}' \"$@\"\n",
        log.display(),
        real_git().display()
    );
    let bin = stubs.dir.join("bin");
    stub_bin(&bin, "git", &script);
    let mut full: Vec<&str> = args.to_vec();
    full.push("--no-cache");
    let (code, out, err) = r.run_env(&full, &[("PATH", &path_with(&bin))], &[]);
    assert!(
        code == 0 || code == 1,
        "{args:?} exit {code}\n--- stdout\n{out}--- stderr\n{err}"
    );
    (out, calls(&log))
}

fn calls(log: &Path) -> usize {
    fs::read_to_string(log).map_or(0, |t| t.lines().count())
}

#[test]
fn status_makes_the_same_git_calls_for_0_and_5_born_changes() {
    let (_, none) = counted(&project(0, false), &["status"]);
    let (_, five) = counted(&project(5, false), &["status"]);
    assert_eq!(
        five, none,
        "git calls of `status`: 0 born {none}, 5 born {five}"
    );
}

#[test]
fn next_makes_the_same_git_calls_for_0_and_5_born_changes() {
    let (_, none) = counted(&project(0, false), &["next", "live"]);
    let (_, five) = counted(&project(5, false), &["next", "live"]);
    assert_eq!(
        five, none,
        "git calls of `next`: 0 born {none}, 5 born {five}"
    );
}

#[test]
fn classify_of_a_slug_makes_the_same_git_calls_for_0_and_5_born_changes() {
    let (_, none) = counted(&project(0, false), &["classify", "live"]);
    let (_, five) = counted(&project(5, false), &["classify", "live"]);
    assert_eq!(
        five, none,
        "git calls of `classify live`: 0 born {none}, 5 born {five}"
    );
}

/// The control: the table of the diff reads the text of each born change.
#[test]
fn classify_of_the_diff_still_reads_each_born_change() {
    let (_, none) = counted(&project(0, false), &["classify"]);
    let (_, five) = counted(&project(5, false), &["classify"]);
    assert!(
        five > none,
        "git calls of `classify`: 0 born {none}, 5 born {five}"
    );
}

/// A born change counts in the diff, so the live change is not the only one:
/// the path `ci/build.yml` is no row of the live change, with or without the
/// read of the born text. The path `src/dose.py` is in the `Files` of the live
/// change, so its row stays. With no born change, the live change is the only
/// one and holds each path of the diff.
#[test]
fn a_born_change_still_stops_the_live_change_from_holding_each_path() {
    for cmd in [
        vec!["status", "--json"],
        vec!["classify", "live", "--json"],
        vec!["next", "live", "--json"],
    ] {
        let (alone, _) = counted(&project(0, true), &cmd);
        let (shared, _) = counted(&project(2, true), &cmd);
        for out in [&alone, &shared] {
            assert!(out.contains("`src/dose.py` matches"), "{cmd:?}:\n{out}");
        }
        assert!(
            alone.contains("`ci/build.yml` matches"),
            "{cmd:?} with no born change:\n{alone}"
        );
        assert!(
            !shared.contains("`ci/build.yml` matches"),
            "{cmd:?} with 2 born changes:\n{shared}"
        );
    }
}
