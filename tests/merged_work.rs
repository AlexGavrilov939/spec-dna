//! Tests of the acceptance record of work that merged earlier (change
//! `finish-merged-work`, rules 1 to 8; ADR 0032, amendment of 2026-12-08). The
//! base holds the plan and the commit that merged the work. A branch accepts the
//! change. A later base commit makes the record stale only when it changes the
//! lines that the record checked.
//!
//! The listed file is `build.cfg`, with 12 lines `k<n> = 1`. The fixtures use
//! example names only. A test with "guard" in its comment passes on 0.9.0 too.

mod common;

use common::*;
use std::fs;
use std::path::{Path, PathBuf};

const SLUG: &str = "pump-limit";
const INTENT: &str = "docs/intent/pump-limit/intent.md";
const PLAN: &str = "docs/intent/pump-limit/plan.md";
const RECORD: &str = "docs/intent/pump-limit/acceptance.toml";
const CFG: &str = "build.cfg";
const APPROVER: &str = "approver@example.com";
const AGENT: &str = "agent@example.com";

const INTENT_TEXT: &str = "---\nstatus: accepted\nclass: routine\n---\n# Pump limit\n\n## Intent\n\nLimit the pump.\n\n## Why now\n\nA pump ran dry.\n\n## Out of scope\n\n- An alarm.\n";

fn config(change: &str) -> String {
    format!(
        "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\nacceptance-for = \"all\"\n{change}\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nkeep = \"until-finished\"\n"
    )
}

fn branch_rule() -> String {
    format!("approval = \"branch\"\napprovers = [\"{APPROVER}\"]\n")
}

fn plan(files: &[&str], done: bool) -> String {
    let list: String = files.iter().map(|f| format!("- `{f}`\n")).collect();
    let tick = if done { "x" } else { " " };
    format!(
        "---\nstatus: approved\n---\n# Pump limit\n\n## Files\n\n{list}\n## Order\n\n- [{tick}] t1: Set the limit. Files: `{CFG}`. Verify: read the file.\n\n## Risks\n\n- A low limit.\n\n## Proof\n\nRead the file.\n"
    )
}

/// The lines of `build.cfg`: `k<n> = 1` for n from 1 to 12.
fn lines() -> Vec<String> {
    (1..=12).map(|n| format!("k{n} = 1")).collect()
}

fn text(lines: &[String]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// Sets the value of the key `k<n>` in `build.cfg`.
fn set_key(r: &Repo, n: usize, value: &str) {
    let now = r.read(CFG);
    let new: String = now
        .lines()
        .map(|l| {
            if l.starts_with(&format!("k{n} = ")) {
                format!("k{n} = {value}\n")
            } else {
                format!("{l}\n")
            }
        })
        .collect();
    assert_ne!(now, new, "the key k{n} did not change");
    r.write(CFG, &new);
}

/// Commits an edit of the key `k<n>` on `main` and moves `origin/HEAD`. The
/// current branch is `feature` before and after.
fn on_main(r: &Repo, edit: impl FnOnce(&Repo)) -> String {
    r.git(&["checkout", "-q", "main"]);
    edit(r);
    r.commit("main moves on");
    let id = r.git_out(&["rev-parse", "HEAD"]);
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    id
}

fn merge_main(r: &Repo) {
    r.git(&["merge", "-q", "--no-ff", "-m", "merge main", "main"]);
}

/// The test merge of a code host: a merge commit with `main` as its first
/// parent and the branch as its second.
fn test_merge(r: &Repo) {
    r.git(&["checkout", "-q", "--detach", "main"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "test merge", "feature"]);
}

/// The base before the work: the configuration and `build.cfg`.
fn start(change: &str) -> Repo {
    let r = Repo::with_config(&config(change));
    r.write(CFG, &text(&lines()));
    r.write("README.md", "# Project\n");
    r.commit("base");
    r
}

/// `main` has the plan (the commit A) and, in a later commit E, the work and the
/// tick of its task. The branch `feature` starts at `main`. `work` edits the
/// code of the work.
fn merged_with(change: &str, files: &[&str], work: impl FnOnce(&Repo)) -> Repo {
    let r = start(change);
    r.write(INTENT, INTENT_TEXT);
    r.write(PLAN, &plan(files, false));
    r.commit("the intent and the plan");
    work(&r);
    r.write(PLAN, &plan(files, true));
    r.commit("the work");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r
}

/// The work replaces the value of `k3`, so the record guards the lines 2 to 4.
fn merged(change: &str) -> Repo {
    merged_with(change, &[CFG], |r| set_key(r, 3, "2"))
}

fn brief_hash(r: &Repo) -> String {
    let (code, out, err) = r.run(&["accept", SLUG, "--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    out.lines()
        .last()
        .unwrap()
        .strip_prefix("brief ")
        .unwrap()
        .to_string()
}

/// The acceptor writes the record and commits it alone. With `deviation`, the
/// record has one deviation, so it needs an acknowledgement.
fn accept_with(r: &Repo, deviation: bool) {
    let (code, out, err) = r.run(&["accept", SLUG, "--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    let hash = brief_hash(r);
    let mut t = r
        .read(RECORD)
        .replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
        .replace("result = \"pending\"", "result = \"accepted\"");
    t.push_str("\n[[attempt]]\nacceptor = 1\ntext = \"Set the limit to 0.\"\noutcome = \"held\"\n");
    if deviation {
        t.push_str("\n[[deviation]]\nid = \"d1\"\nkind = \"plan\"\ntext = \"The limit moved.\"\nverdict = \"accepted\"\n");
    }
    r.write(RECORD, &t);
    r.commit_as("record", AGENT);
}

fn accept(r: &Repo) {
    accept_with(r, false);
}

fn finish(r: &Repo) {
    let (code, out, err) = r.run(&["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
}

fn check(r: &Repo) -> (i32, String, String) {
    let (code, out, err) = r.run(&["check"]);
    assert!(code == 0 || code == 1, "{out}{err}");
    (code, out, err)
}

fn has(out: &str, code: &str) -> bool {
    out.lines().any(|l| l.contains(&format!(" {code} ")))
}

fn sd929(out: &str) -> &str {
    out.lines()
        .find(|l| l.contains(" SD929 "))
        .unwrap_or_else(|| panic!("no SD929 in\n{out}"))
}

fn next(r: &Repo) -> String {
    let (code, out, err) = r.run(&["next", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    out
}

/// The record item of `next`: the item `review`.
fn record_item(out: &str) -> &str {
    out.lines()
        .find(|l| l.ends_with("[skill: review]") || l.ends_with("[person]"))
        .unwrap_or_else(|| panic!("no record item in\n{out}"))
}

fn short(id: &str) -> &str {
    &id[..12]
}

fn paths_line(r: &Repo) -> String {
    r.read(RECORD)
        .lines()
        .find(|l| l.starts_with("paths = "))
        .unwrap()
        .to_string()
}

/// The base cause of SD929 for `build.cfg` in the test merge of a finished
/// change, after `base` edits `main`.
fn stale_after_finish(r: &Repo, base: impl FnOnce(&Repo)) -> (String, String) {
    accept(r);
    finish(r);
    let id = on_main(r, base);
    test_merge(r);
    let (code, out, err) = check(r);
    assert_eq!(code, 1, "{out}{err}");
    (sd929(&out).to_string(), id)
}

fn assert_lines_changed(line: &str, id: &str) {
    let want = format!(
        "the base changed `{CFG}` after the acceptance ({}): the lines that the record checked changed",
        short(id)
    );
    assert!(line.contains(&want), "{line}");
}

// Rules 3 and 4: the record that stays fresh.

#[test]
fn a_base_edit_outside_the_work_lines_leaves_the_record_fresh_after_finish() {
    let r = merged(&branch_rule());
    accept_with(&r, true);
    let (code, out, err) = r.run_env(
        &["approve", SLUG, "acceptance"],
        &[
            ("GIT_AUTHOR_NAME", "Test"),
            ("GIT_COMMITTER_NAME", "Test"),
            ("GIT_AUTHOR_EMAIL", APPROVER),
            ("GIT_COMMITTER_EMAIL", APPROVER),
        ],
        &[],
    );
    assert_eq!(code, 0, "{out}{err}");
    finish(&r);
    on_main(&r, |r| set_key(r, 10, "9"));
    test_merge(&r);
    let (code, out, err) = check(&r);
    assert_eq!(code, 0, "{out}{err}");
    // The acknowledgement counts for the record that the base did not touch.
    for c in ["SD929", "SD932", "SD934"] {
        assert!(!has(&out, c), "{out}{err}");
    }
}

#[test]
fn next_and_finish_keep_a_record_that_the_base_changed_elsewhere() {
    // A line next to the guarded range, and a new line far from it.
    let edits: [fn(&Repo); 3] = [
        |r| set_key(r, 5, "9"),
        |r| set_key(r, 1, "9"),
        |r| r.write(CFG, &format!("{}k13 = 1\n", r.read(CFG))),
    ];
    for edit in edits {
        let r = merged("");
        accept(&r);
        on_main(&r, edit);
        merge_main(&r);
        let out = next(&r);
        assert!(record_item(&out).starts_with("[x] "), "{out}");
        let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
        assert_eq!(code, 0, "{out}{err}");
    }
}

#[test]
fn a_document_path_of_the_record_follows_the_same_rule() {
    let doc = "notes.md";
    let change = "\n[evidence]\ntree-exclude = [\"notes.md\"]\n";
    let r = start("");
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{}{change}", config("")),
    );
    r.write(doc, &text(&lines()));
    r.commit("the notes");
    r.write(INTENT, INTENT_TEXT);
    r.write(
        PLAN,
        &plan(&[doc], false).replace(&format!("Files: `{CFG}`"), "Files: `notes.md`"),
    );
    r.commit("the intent and the plan");
    r.write(doc, &r.read(doc).replace("k3 = 1", "k3 = 2"));
    r.write(
        PLAN,
        &plan(&[doc], true).replace(&format!("Files: `{CFG}`"), "Files: `notes.md`"),
    );
    r.commit("the work");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    accept(&r);
    assert_eq!(paths_line(&r), "paths = [\"notes.md\"]");
    on_main(&r, |r| {
        r.write(doc, &r.read(doc).replace("k10 = 1", "k10 = 9"))
    });
    merge_main(&r);
    let out = next(&r);
    assert!(record_item(&out).starts_with("[x] "), "{out}");
}

// Rules 3, 4 and 6: the record that the base makes stale.

#[test]
fn a_base_edit_of_a_work_line_or_next_to_it_gives_sd929_with_the_base_cause() {
    for key in [2, 3, 4] {
        let r = merged("");
        let (line, id) = stale_after_finish(&r, |r| set_key(r, key, "7"));
        assert_lines_changed(&line, &id);
        assert!(!line.contains("the hash of the code"), "{line}");
    }
}

#[test]
fn a_base_revert_of_the_work_gives_sd929() {
    let r = merged("");
    let (line, id) = stale_after_finish(&r, |r| set_key(r, 3, "1"));
    assert_lines_changed(&line, &id);
}

#[test]
fn a_base_re_insert_of_the_deleted_lines_gives_sd929() {
    let r = merged_with("", &[CFG], |r| {
        r.write(CFG, &r.read(CFG).replace("k7 = 1\n", ""));
    });
    let (line, id) = stale_after_finish(&r, |r| {
        r.write(CFG, &r.read(CFG).replace("k6 = 1\n", "k6 = 1\nk7 = 1\n"));
    });
    assert_lines_changed(&line, &id);
}

#[test]
fn a_base_insert_between_2_added_lines_gives_sd929_and_one_beside_them_does_not() {
    let add = |r: &Repo| {
        r.write(
            CFG,
            &r.read(CFG)
                .replace("k6 = 1\n", "k6 = 1\nlow = 1\nhigh = 9\n"),
        );
    };
    let r = merged_with("", &[CFG], add);
    let (line, id) = stale_after_finish(&r, |r| {
        r.write(CFG, &r.read(CFG).replace("low = 1\n", "low = 1\nmid = 5\n"));
    });
    assert_lines_changed(&line, &id);
    // A pure addition guards its own lines only: an insert after the last one.
    let r = merged_with("", &[CFG], add);
    accept(&r);
    on_main(&r, |r| {
        r.write(
            CFG,
            &r.read(CFG).replace("high = 9\n", "high = 9\nmid = 5\n"),
        );
    });
    merge_main(&r);
    let out = next(&r);
    assert!(record_item(&out).starts_with("[x] "), "{out}");
}

#[test]
fn a_file_that_the_work_created_or_did_not_change_gets_no_relief() {
    // The work creates `limits.cfg` and lists `other.cfg`, which it did not
    // change: neither has a work line.
    for (path, why) in [
        ("limits.cfg", "a commit added or deleted it"),
        ("other.cfg", "the work changed no line of it"),
    ] {
        let r = start("");
        r.write("other.cfg", &text(&lines()));
        r.commit("other");
        let files = [CFG, "limits.cfg", "other.cfg"];
        r.write(INTENT, INTENT_TEXT);
        r.write(PLAN, &plan(&files, false));
        r.commit("the intent and the plan");
        set_key(&r, 3, "2");
        r.write("limits.cfg", &text(&lines()));
        r.write(PLAN, &plan(&files, true));
        r.commit("the work");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "feature"]);
        // The record lists `other.cfg`: it is in the paths since the plan only
        // when a commit after the plan changes it.
        if path == "other.cfg" {
            on_main(&r, |r| {
                r.write(
                    "other.cfg",
                    &r.read("other.cfg").replace("k1 = 1", "k1 = 8"),
                );
            });
            merge_main(&r);
        }
        accept(&r);
        let id = on_main(&r, |r| {
            r.write(path, &r.read(path).replace("k10 = 1", "k10 = 9"));
        });
        merge_main(&r);
        let item = next(&r);
        let item = record_item(&item);
        let want = format!(
            "is stale, because the base changed `{path}` after the acceptance ({})",
            short(&id)
        );
        assert!(item.contains(&want), "{item}");
        let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
        assert_eq!(code, 1, "{out}{err}");
        assert!(format!("{out}{err}").contains(why), "{out}{err}");
    }
}

#[test]
fn a_binary_file_or_a_new_mode_gets_no_relief() {
    let r = merged("");
    let (line, _) = stale_after_finish(&r, |r| {
        r.write(CFG, &r.read(CFG).replace("k10 = 1", "k10 = \0"));
    });
    assert!(line.contains("the base changed `build.cfg`"), "{line}");
    assert!(line.contains("it is a binary file"), "{line}");
    let r = merged("");
    let (line, _) = stale_after_finish(&r, |r| {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::Permissions::from_mode(0o755);
        fs::set_permissions(r.dir.join(CFG), mode).unwrap();
    });
    assert!(
        line.contains("not a regular file with the same mode"),
        "{line}"
    );
}

#[test]
fn the_base_cause_names_at_most_4_commits() {
    let r = merged("");
    accept(&r);
    let mut ids: Vec<String> = Vec::new();
    for n in 0..6 {
        ids.push(on_main(&r, |r| set_key(r, 3, &format!("{}", n + 3))));
    }
    merge_main(&r);
    let out = next(&r);
    let want = format!(
        "the base changed `{CFG}` after the acceptance ({}, {}, {}, {} and 2 more)",
        short(&ids[5]),
        short(&ids[4]),
        short(&ids[3]),
        short(&ids[2])
    );
    assert!(record_item(&out).contains(&want), "{out}");
}

/// Guard: an edit of the branch keeps the message of 0.9.0.
#[test]
fn a_branch_edit_of_a_listed_path_keeps_the_message_of_0_9_0() {
    let r = merged("");
    accept(&r);
    set_key(&r, 10, "9");
    r.commit("a branch edit");
    let out = next(&r);
    let item = record_item(&out);
    assert!(
        item.contains("stale") && !item.contains("the base changed"),
        "{out}"
    );
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(
        all.contains("the hash of the code that `paths` lists"),
        "{all}"
    );
    assert!(!all.contains("the base changed"), "{all}");
}

/// Guard: the record of work that is not merged stays stale after a base edit.
#[test]
fn a_base_edit_of_open_work_gives_sd929() {
    let r = start("");
    r.write(INTENT, INTENT_TEXT);
    r.write(PLAN, &plan(&[CFG], false));
    r.commit("the intent and the plan");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    set_key(&r, 3, "2");
    r.write(PLAN, &plan(&[CFG], true));
    r.commit("the work");
    accept(&r);
    on_main(&r, |r| set_key(r, 10, "9"));
    merge_main(&r);
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&format!("{out}{err}"), "SD929"), "{out}{err}");
}

#[test]
fn a_rebase_gives_no_relief_and_says_to_merge_the_base() {
    let r = merged("");
    accept(&r);
    on_main(&r, |r| set_key(r, 10, "9"));
    r.git(&["rebase", "-q", "main"]);
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(
        all.contains("no commit of the branch holds the tree of the record (a rebase, or a record that the base has): merge the base, do not rebase"),
        "{all}"
    );
    let out = next(&r);
    let item = record_item(&out);
    assert!(
        item.contains("is stale, because no commit of the branch holds the tree of the record"),
        "{item}"
    );
    assert!(!item.contains("--follow-up"), "{item}");
}

#[test]
fn a_record_that_the_base_has_gets_no_relief() {
    let r = merged("");
    accept(&r);
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "feature"]);
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    on_main(&r, |r| set_key(r, 10, "9"));
    merge_main(&r);
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        format!("{out}{err}").contains("no commit of the branch holds the tree of the record"),
        "{out}{err}"
    );
}

/// The branch merges a base edit of a work line, then writes the same
/// record again over the old text of the line and puts the base text back. R is
/// then a commit whose version of the file the base does not have, so there is no
/// relief. The base did not change the path after M, so the cause is the cause of
/// 0.9.0 (rule 6).
#[test]
fn a_record_written_again_over_an_old_version_gets_no_relief() {
    let r = merged("");
    accept(&r);
    let record = r.read(RECORD);
    on_main(&r, |r| set_key(r, 3, "7"));
    merge_main(&r);
    set_key(&r, 3, "2");
    r.git(&["rm", "-q", RECORD]);
    r.commit("the old line, with no record");
    r.write(RECORD, &record);
    r.commit_as("the record again", AGENT);
    set_key(&r, 3, "7");
    r.commit("the line of the base");
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(has(&all, "SD929"), "{all}");
    assert!(
        all.contains("the hash of the code that `paths` lists"),
        "{all}"
    );
    assert!(!all.contains("the base changed"), "{all}");
}

/// Rule 6: the branch changes a path after the acceptance and sets it back to
/// the text of the base. The path is not in the diff of the branch, and the base
/// did not change it: the cause is the cause of 0.9.0, with the follow-up.
#[test]
fn a_path_that_the_branch_sets_back_keeps_the_cause_of_0_9_0_and_the_follow_up() {
    let r = start("");
    r.write(INTENT, INTENT_TEXT);
    r.write(PLAN, &plan(&[CFG, "extra.cfg"], false));
    r.commit("the intent and the plan");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    set_key(&r, 3, "2");
    r.write("extra.cfg", "a = 1\n");
    r.write(PLAN, &plan(&[CFG, "extra.cfg"], true));
    r.commit("the work");
    accept(&r);
    let note = "\n[[finding]]\nacceptor = 1\nseverity = \"note\"\npath = \"build.cfg\"\ntext = \"The limit is not needed.\"\n";
    r.write(RECORD, &format!("{}{note}", r.read(RECORD)));
    r.commit_as("a note", AGENT);
    set_key(&r, 3, "1");
    r.commit("set the line back");
    let out = next(&r);
    let item = record_item(&out);
    assert!(
        item.contains("the record is stale after a fix of an open note"),
        "{out}"
    );
    assert!(item.contains("--follow-up --brief"), "{out}");
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(
        all.contains("the hash of the code that `paths` lists"),
        "{all}"
    );
    assert!(!all.contains("the base changed"), "{all}");
}

// Rule 4: a diff can place a change at any line of a run of equal lines.

/// `main` has `build.cfg` with the lines `before`, then the plan, then the work
/// that gives it the lines `work`.
fn merged_lines(before: &[&str], work: &[&str]) -> Repo {
    let file = |lines: &[&str]| lines.iter().map(|l| format!("{l}\n")).collect::<String>();
    let r = start("");
    r.write(CFG, &file(before));
    r.commit("the file before the work");
    r.write(INTENT, INTENT_TEXT);
    r.write(PLAN, &plan(&[CFG], false));
    r.commit("the intent and the plan");
    r.write(CFG, &file(work));
    r.write(PLAN, &plan(&[CFG], true));
    r.commit("the work");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r
}

/// Each case is the file before the work, after the work, and after a base commit
/// that takes the work back and edits a line next to the run.
#[test]
fn a_base_revert_of_work_in_a_run_of_equal_lines_gives_sd929() {
    type Case<'a> = (&'a str, &'a [&'a str], &'a [&'a str], &'a [&'a str]);
    let cases: [Case; 6] = [
        (
            "a second equal line, and the line before the run changes",
            &["steps:", "  - run: check", "  - run: test", "end"],
            &[
                "steps:",
                "  - run: check",
                "  - run: test",
                "  - run: test",
                "end",
            ],
            &["steps:", "  - run: lint", "  - run: test", "end"],
        ),
        (
            "one of 2 equal lines deleted, and a line before them changes",
            &["a", "a", "}", "}"],
            &["a", "a", "}"],
            &["a", "q", "}", "}"],
        ),
        (
            "the run at the start of the file",
            &["t", "x", "y"],
            &["t", "t", "x", "y"],
            &["t", "z", "y"],
        ),
        (
            "the run at the end of the file",
            &["x", "y", "t"],
            &["x", "y", "t", "t"],
            &["x", "z", "t"],
        ),
        (
            "a deletion in a run at the end of the file",
            &["x", "y", "t", "t", "t"],
            &["x", "y", "t", "t"],
            &["x", "z", "t", "t", "t"],
        ),
        (
            "a run of 2 lines that repeat",
            &["head", "a", "b", "tail"],
            &["head", "a", "b", "a", "b", "tail"],
            &["h2", "a", "b", "tail"],
        ),
    ];
    let mut passed: Vec<&str> = Vec::new();
    for (name, before, work, base) in cases {
        let r = merged_lines(before, work);
        accept(&r);
        let text: String = base.iter().map(|l| format!("{l}\n")).collect();
        on_main(&r, |r| r.write(CFG, &text));
        merge_main(&r);
        let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
        let stale = format!("{out}{err}").contains("the lines that the record checked changed");
        if code != 1 || !stale {
            passed.push(name);
        }
    }
    assert_eq!(passed, Vec::<&str>::new(), "these reverts gave no SD929");
}

/// Guard: an edit far from the run leaves the record fresh.
#[test]
fn a_base_edit_far_from_a_run_of_equal_lines_leaves_the_record_fresh() {
    let before = ["steps:", "  - run: test", "one", "two", "three", "four"];
    let work = [
        "steps:",
        "  - run: test",
        "  - run: test",
        "one",
        "two",
        "three",
        "four",
    ];
    let r = merged_lines(&before, &work);
    accept(&r);
    on_main(&r, |r| r.write(CFG, &r.read(CFG).replace("three", "3")));
    merge_main(&r);
    let out = next(&r);
    assert!(record_item(&out).starts_with("[x] "), "{out}");
}

// Rule 1: the anchor comes from the base.

#[test]
fn a_plan_that_the_branch_deletes_and_adds_again_does_not_move_the_anchor() {
    let r = merged("");
    r.git(&["rm", "-q", PLAN]);
    r.commit("delete the plan");
    r.write(PLAN, &plan(&[CFG], true));
    r.commit("add the plan again");
    accept(&r);
    assert_eq!(paths_line(&r), "paths = [\"build.cfg\"]");
    // The work lines come from the base too: a work line stays guarded.
    let id = on_main(&r, |r| set_key(r, 3, "7"));
    merge_main(&r);
    let out = next(&r);
    let want = format!(
        "the base changed `{CFG}` after the acceptance ({})",
        short(&id)
    );
    assert!(record_item(&out).contains(&want), "{out}");
}

// Rule 5: a second entry needs the exact tree.

#[test]
fn a_second_accept_on_a_record_that_only_rule_3_keeps_fresh_is_refused() {
    let r = merged("");
    accept(&r);
    on_main(&r, |r| set_key(r, 10, "9"));
    merge_main(&r);
    let before = r.read(RECORD);
    let (code, out, err) = r.run(&["accept", SLUG, "--session", "s2"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("is fresh for `finish`"), "{err}");
    assert!(err.contains("a new entry needs a new record"), "{err}");
    assert_eq!(r.read(RECORD), before);
}

// Rule 7: the record item of `next` for a cause of the base.

#[test]
fn next_names_the_base_and_its_commits_when_an_unrelated_file_is_uncommitted() {
    let r = merged("");
    accept(&r);
    let id = on_main(&r, |r| set_key(r, 3, "7"));
    merge_main(&r);
    r.write("README.md", "# Project, not committed\n");
    r.write("scratch.txt", "x\n");
    let root = fs::canonicalize(&r.dir).unwrap();
    let want = format!(
        "[ ] the record `{RECORD}` is stale, because the base changed `{CFG}` after the acceptance ({}): delete it, commit, and start one agent that did not build the change with the prompt `cd '{}' && spec-dna accept {SLUG} --brief` again [skill: review]",
        short(&id),
        root.display()
    );
    let out = next(&r);
    assert_eq!(record_item(&out), want, "{out}");
    // An uncommitted edit that `accept` refuses is one more clause at the end.
    r.write(INTENT, &format!("{INTENT_TEXT}\nMore.\n"));
    let out = next(&r);
    let with_clause = want.replace(
        " again [skill: review]",
        &format!(
            " again; first commit `{INTENT}`: `accept` refuses an uncommitted edit [skill: review]"
        ),
    );
    assert_eq!(record_item(&out), with_clause, "{out}");
}

// Rule 8: the note about the local tip of the base.

fn tip_note(r: &Repo) -> String {
    let tip = r.git_out(&["rev-parse", "origin/main"]);
    format!(
        "the base `origin/HEAD` (local tip {}, no fetch) changes `{CFG}` after the merge base, and the test merge makes the record of `{SLUG}` stale; merge the base, then run `spec-dna next {SLUG}`",
        short(&tip)
    )
}

#[test]
fn next_finish_and_check_print_the_note_of_the_local_tip() {
    let r = merged("");
    accept(&r);
    on_main(&r, |r| set_key(r, 3, "7"));
    let note = tip_note(&r);
    let out = next(&r);
    assert!(out.contains(&format!("note: {note}")), "{out}");
    assert!(record_item(&out).starts_with("[x] "), "{out}");
    let (code, json, err) = r.run(&["next", SLUG, "--json"]);
    assert_eq!(code, 0, "{json}{err}");
    assert!(json.contains(&note), "{json}");
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(err.contains(&format!("note: {note}")), "{err}");
    assert!(!out.contains(&note), "{out}");
    finish(&r);
    // `finish` deleted the folder, so `next` has no change to name.
    let note = note.replace(
        &format!("merge the base, then run `spec-dna next {SLUG}`"),
        "the fix of SD929 applies after the merge of the base",
    );
    let (code, out, err) = check(&r);
    assert_eq!(code, 0, "{out}{err}");
    assert!(err.contains(&format!("note: {note}")), "{err}");
    assert!(!err.contains("spec-dna next"), "{err}");
    assert!(!out.contains(&note), "{out}");
    assert_eq!(err.matches(&note).count(), 1, "{err}");
}

/// Guard: no note when the tip changes only other lines or other files.
#[test]
fn a_tip_that_does_not_make_the_record_stale_gives_no_note() {
    let edits: [fn(&Repo); 2] = [
        |r| set_key(r, 10, "9"),
        |r| r.write("README.md", "# Project, on the base\n"),
    ];
    for edit in edits {
        let r = merged("");
        accept(&r);
        on_main(&r, edit);
        let out = next(&r);
        assert!(!out.contains("no fetch"), "{out}");
        let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
        assert_eq!(code, 0, "{out}{err}");
        assert!(!err.contains("no fetch"), "{err}");
    }
}

/// Guard: open work, and a base commit to a file that the record does not list.
#[test]
fn open_work_and_an_unrelated_base_commit_give_no_note() {
    let r = start("");
    r.write(INTENT, INTENT_TEXT);
    r.write(PLAN, &plan(&[CFG], false));
    r.commit("the intent and the plan");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    set_key(&r, 3, "2");
    r.write(PLAN, &plan(&[CFG], true));
    r.commit("the work");
    accept(&r);
    on_main(&r, |r| r.write("README.md", "# Project, on the base\n"));
    let out = next(&r);
    assert!(!out.contains("no fetch"), "{out}");
}

// The cost (ADR 0019): no git process for each commit.

fn real_git() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is set");
    std::env::split_paths(&path)
        .map(|d| d.join("git"))
        .find(|p| p.is_file())
        .expect("git is on PATH")
}

/// The number of git calls of `next`.
fn git_calls(r: &Repo) -> usize {
    git_calls_of(r, SLUG)
}

/// The number of git calls of `next <slug>`.
fn git_calls_of(r: &Repo, slug: &str) -> usize {
    let stubs = Repo::empty();
    let log = stubs.dir.join("calls");
    let script = format!(
        "#!/bin/sh\necho call >> '{}'\nexec '{}' \"$@\"\n",
        log.display(),
        real_git().display()
    );
    let bin = stubs.dir.join("bin");
    stub_bin(&bin, "git", &script);
    let (code, out, err) = r.run_env(
        &["next", slug, "--no-cache"],
        &[("PATH", &path_with(&bin))],
        &[],
    );
    assert_eq!(code, 0, "{out}{err}");
    count(&log)
}

fn count(log: &Path) -> usize {
    fs::read_to_string(log).map_or(0, |t| t.lines().count())
}

/// Guard: a stale record and a fresh one cost the same number of git calls for
/// 1 and for 5 base commits.
#[test]
fn the_git_calls_do_not_grow_with_the_commits() {
    for key in [3, 10] {
        let calls = |commits: usize| {
            let r = merged("");
            accept(&r);
            for n in 0..commits {
                on_main(&r, |r| set_key(r, key, &format!("{}", n + 3)));
                merge_main(&r);
            }
            git_calls(&r)
        };
        assert_eq!(calls(1), calls(5), "the key k{key}");
    }
}

/// `main` has 2 merged changes, `pump-limit` with `build.cfg` and `fan-limit`
/// with `fan.cfg`, and the branch has a record for each.
fn two_records() -> Repo {
    let r = start("");
    r.write("fan.cfg", &text(&lines()));
    r.commit("the fan file");
    let other = |p: &str| {
        p.replace("# Pump limit", "# Fan limit")
            .replace(&format!("`{CFG}`"), "`fan.cfg`")
    };
    r.write(INTENT, INTENT_TEXT);
    r.write(PLAN, &plan(&[CFG], false));
    r.write("docs/intent/fan-limit/intent.md", &other(INTENT_TEXT));
    r.write(
        "docs/intent/fan-limit/plan.md",
        &other(&plan(&[CFG], false)),
    );
    r.commit("the intents and the plans");
    set_key(&r, 3, "2");
    r.write("fan.cfg", &r.read("fan.cfg").replace("k3 = 1", "k3 = 2"));
    r.write(PLAN, &plan(&[CFG], true));
    r.write("docs/intent/fan-limit/plan.md", &other(&plan(&[CFG], true)));
    r.commit("the work");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    accept(&r);
    let record = "docs/intent/fan-limit/acceptance.toml";
    let (code, out, err) = r.run(&["accept", "fan-limit", "--session", "s2"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, brief, err) = r.run(&["accept", "fan-limit", "--brief"]);
    assert_eq!(code, 0, "{brief}{err}");
    let hash = brief.lines().last().unwrap().replace("brief ", "");
    let t = r
        .read(record)
        .replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
        .replace("result = \"pending\"", "result = \"accepted\"");
    r.write(
        record,
        &format!("{t}\n[[attempt]]\nacceptor = 1\ntext = \"Set 0.\"\noutcome = \"held\"\n"),
    );
    r.commit_as("the fan record", AGENT);
    r
}

/// `next <slug>` does not pay for the record of another change: its cost is the
/// same when the base changed a listed file of that change.
#[test]
fn next_does_not_check_the_record_of_another_change() {
    let calls = |path: &str| {
        let r = two_records();
        on_main(&r, |r| {
            r.write(path, &format!("{}k13 = 1\n", r.read(path)));
        });
        merge_main(&r);
        let out = next(&r);
        assert!(record_item(&out).starts_with("[x] "), "{out}");
        git_calls(&r)
    };
    assert_eq!(calls("fan.cfg"), calls("README.md"));
}

/// Guard: `status` still reads the record of each change.
#[test]
fn status_shows_the_stage_of_each_change_with_a_record() {
    let r = two_records();
    let (code, out, err) = r.run(&["status"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("pump-limit") && out.contains("fan-limit"),
        "{out}"
    );
}
