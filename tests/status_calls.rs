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

const WATCH: &str = "watch-paths = [\"ci/**\", \"src/**\"]\n";

/// A config with the table `[change]` and the keys `keys` in it. It has no
/// layer `interfaces` and no layer `rules`, so no high-risk layer is set.
fn config_with(keys: &str) -> String {
    format!(
        "[change]\npolicy = \"three-class\"\n{keys}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nkeep = \"until-finished\"\n"
    )
}

fn config() -> String {
    config_with(WATCH)
}

/// The same config with the rule SD917 off: the 2 commands then read no floor.
fn off(config: &str) -> String {
    format!("{config}\n[rules]\nSD917 = \"off\"\n")
}

fn intent(title: &str, class: &str) -> String {
    format!(
        "---\nstatus: draft\nclass: {class}\n---\n# {title}\n\n## Intent\n\nThe dose is too high.\n"
    )
}

fn plan() -> String {
    "---\nstatus: draft\n---\n# Plan\n\n## Files\n\n- `src/dose.py`\n\n## Order\n\n- [ ] t1: Edit the code. Files: `src/dose.py`. Verify: a test.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n"
        .to_string()
}

/// The project: a base commit, the live change `live` (with a plan when
/// `with_plan`), then `born` pairs of commits that add and delete a change.
fn project(born: usize, with_plan: bool) -> Repo {
    project_with(&config(), "routine", born, with_plan)
}

/// `project` with the config `config` and the class `class` of the live change.
fn project_with(config: &str, class: &str, born: usize, with_plan: bool) -> Repo {
    let r = Repo::with_config(config);
    r.write("docs/readme.md", "# Readme\n");
    r.write("src/dose.py", "x = 1\n");
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(LIVE, &intent("Live", class));
    if with_plan {
        r.write(LIVE_PLAN, &plan());
    }
    r.write("ci/build.yml", "on: push\n");
    r.write("src/dose.py", "x = 2\n");
    r.commit("live");
    for k in 0..born {
        let path = format!("docs/intent/c{k}/intent.md");
        r.write(&path, &intent(&format!("Born {k}"), "routine"));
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

/// The count of git calls of `args` on the project with `config`, and on the
/// same project with SD917 off. The 2 counts differ by the git calls that
/// only the floor needs.
fn calls_with_and_without_floor(config: &str, class: &str, args: &[&str]) -> (usize, usize) {
    let (_, on) = counted(&project_with(config, class, 0, false), args);
    let (_, off) = counted(&project_with(&off(config), class, 0, false), args);
    (on, off)
}

/// A floor that cannot show costs no git call: with no key that makes a row,
/// the proposal is `routine` for any change.
#[test]
fn a_project_with_no_floor_key_reads_no_floor() {
    for args in [vec!["status"], vec!["next", "live"]] {
        let (on, off) = calls_with_and_without_floor(&config_with(""), "routine", &args);
        assert_eq!(on, off, "git calls of {args:?}: SD917 on {on}, off {off}");
    }
}

/// The token shows only for a `routine` change, so a `higher-risk` change
/// needs no floor even when a key is set.
#[test]
fn a_higher_risk_change_reads_no_floor() {
    for args in [vec!["status"], vec!["next", "live"]] {
        let (on, off) = calls_with_and_without_floor(&config(), "higher-risk", &args);
        assert_eq!(on, off, "git calls of {args:?}: SD917 on {on}, off {off}");
    }
}

/// The control: a `routine` change on a watched path still shows the token
/// and the note.
#[test]
fn a_routine_change_on_a_watched_path_still_shows_the_proposal() {
    let (out, on) = counted(&project(0, false), &["status"]);
    assert!(out.contains(" proposal higher-risk"), "{out}");
    let (out, _) = counted(&project(0, false), &["next", "live"]);
    assert!(out.contains("is below the proposal"), "{out}");
    let (_, off) = counted(
        &project_with(&off(&config()), "routine", 0, false),
        &["status"],
    );
    assert!(on > off, "git calls of `status`: SD917 on {on}, off {off}");
}

/// A key that makes a row of 0.8.2, and none of `watch-paths` and
/// `large-change`.
const PATHS: &str = "high-risk-paths = [\"ci/**\"]\n";

/// The base has the change `held` with the intent status `status` and an open
/// task. The branch edits its code and does not touch its folder, and the subject
/// of the commit names it.
fn held_project(keys: &str, status: &str) -> Repo {
    let r = Repo::with_config(&config_with(keys));
    r.write("src/dose.py", "x = 1\n");
    r.write(
        "docs/intent/held/intent.md",
        &intent("Held", "routine").replace("status: draft", &format!("status: {status}")),
    );
    r.write(
        "docs/intent/held/plan.md",
        &plan().replace("status: draft", "status: approved"),
    );
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write("src/dose.py", "x = 2\n");
    r.commit("feat: build held");
    r
}

/// The arguments of each git call of `args`, one call on each line.
fn git_args(r: &Repo, args: &[&str]) -> Vec<String> {
    let stubs = Repo::empty();
    let log = stubs.dir.join("calls");
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
        log.display(),
        real_git().display()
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
            vec!["next", "held"],
            vec!["classify", "held"],
            vec!["classify"],
            vec!["check"],
        ] {
            let calls = git_args(&held_project(keys, "accepted"), &args);
            assert!(!reads_subjects(&calls), "{keys:?} {args:?}: {calls:#?}");
        }
        // `classify` reads no record, so a `draft` intent, which no step of the
        // rule reads, gives the count of the base.
        for args in [vec!["classify", "held"], vec!["classify"]] {
            let (_, started) = counted(&held_project(keys, "accepted"), &args);
            let (_, draft) = counted(&held_project(keys, "draft"), &args);
            assert_eq!(started, draft, "git calls of {args:?} with {keys:?}");
        }
    }
    // The control: with a key, `classify` reads them.
    let calls = git_args(&held_project(WATCH, "accepted"), &["classify", "held"]);
    assert!(reads_subjects(&calls), "{calls:#?}");
}
