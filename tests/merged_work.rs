//! Tests of the acceptance record of work that merged earlier (change
//! `finish-merged-work`, rules 1 to 8; ADR 0032, amendment of 2026-12-08). The
//! base holds the plan and the commit that merged the work. A branch accepts the
//! change. A later base commit leaves the record fresh only when it only added
//! lines to a listed file, and brought back no removed line.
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
    plan_verify(files, done, "read the file.")
}

/// The plan with the text `verify` after `Verify:` in task t1.
fn plan_verify(files: &[&str], done: bool, verify: &str) -> String {
    let list: String = files.iter().map(|f| format!("- `{f}`\n")).collect();
    let tick = if done { "x" } else { " " };
    format!(
        "---\nstatus: approved\n---\n# Pump limit\n\n## Files\n\n{list}\n## Order\n\n- [{tick}] t1: Set the limit. Files: `{CFG}`. Verify: {verify}\n\n## Risks\n\n- A low limit.\n\n## Proof\n\nRead the file.\n"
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

/// Inserts the line `new` after the first line `after` of `build.cfg`.
fn insert_after(r: &Repo, after: &str, new: &str) {
    let now = r.read(CFG);
    let edited = now.replacen(&format!("{after}\n"), &format!("{after}\n{new}\n"), 1);
    assert_ne!(now, edited, "no line {after}");
    r.write(CFG, &edited);
}

/// An edit that only adds a line, far from the work.
fn add_far(r: &Repo) {
    insert_after(r, "k10 = 1", "extra = 1");
}

/// Commits an edit on `main` and moves `origin/HEAD`. The current branch is
/// `feature` before and after.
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
    start_with(&config(change))
}

fn start_with(config: &str) -> Repo {
    let r = Repo::with_config(config);
    r.write(CFG, &text(&lines()));
    r.write("README.md", "# Project\n");
    r.commit("base");
    r
}

/// `main` has the plan (the commit A) and, in a later commit E, the work and the
/// tick of its task. The branch `feature` starts at `main`. `work` edits the
/// code of the work.
fn merged_with(change: &str, files: &[&str], work: impl FnOnce(&Repo)) -> Repo {
    merged_plan(start(change), |done| plan(files, done), work)
}

/// Like `merged_with`, for a base that the caller made.
fn merged_on(r: Repo, files: &[&str], work: impl FnOnce(&Repo)) -> Repo {
    merged_plan(r, |done| plan(files, done), work)
}

/// Like `merged_with`, on the repository `r` and with the plan that `make` gives
/// (its argument is true when the task has its tick).
fn merged_plan(r: Repo, make: impl Fn(bool) -> String, work: impl FnOnce(&Repo)) -> Repo {
    r.write(INTENT, INTENT_TEXT);
    r.write(PLAN, &make(false));
    r.commit("the intent and the plan");
    work(&r);
    r.write(PLAN, &make(true));
    r.commit("the work");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r
}

/// The work replaces the value of `k3`, so it removes the line `k3 = 1`.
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

/// A name and an edit of a base commit.
type BaseEdit = (&'static str, fn(&Repo));

const REMOVED_OR_CHANGED: &str = "the base removed or changed a line of the file";
const BROUGHT_BACK: &str = "the base brought back a removed line";

fn assert_stale_for(line: &str, id: &str, why: &str) {
    let want = format!(
        "the base changed `{CFG}` after the acceptance ({}): {why}",
        short(id)
    );
    assert!(line.contains(&want), "{line}");
}

/// The record stays fresh for `next` and `finish` after `base` edits `main` and
/// the branch merges it.
fn assert_fresh_after(r: &Repo, name: &str, base: impl FnOnce(&Repo)) {
    accept(r);
    on_main(r, base);
    merge_main(r);
    let out = next(r);
    assert!(record_item(&out).starts_with("[x] "), "{name}: {out}");
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 0, "{name}: {out}{err}");
}

// Rules 3 and 4: the record that stays fresh.

#[test]
fn a_base_insert_leaves_the_record_fresh_after_finish() {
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
    on_main(&r, add_far);
    test_merge(&r);
    let (code, out, err) = check(&r);
    assert_eq!(code, 0, "{out}{err}");
    // The acknowledgement counts for the record that the base did not touch.
    for c in ["SD929", "SD932", "SD934"] {
        assert!(!has(&out, c), "{out}{err}");
    }
}

#[test]
fn a_base_that_only_adds_lines_leaves_the_record_fresh() {
    let edits: [BaseEdit; 5] = [
        ("another change appends its own block", |r| {
            r.write(CFG, &format!("{}\n[fan]\nspeed = 5\n", r.read(CFG)))
        }),
        ("a line far from the work", add_far),
        ("a line before the first line", |r| {
            r.write(CFG, &format!("extra = 1\n{}", r.read(CFG)))
        }),
        ("a line next to the work", |r| {
            insert_after(r, "k3 = 2", "extra = 1")
        }),
        ("a copy of a line that the work did not touch", |r| {
            insert_after(r, "k10 = 1", "k5 = 1")
        }),
    ];
    for (name, edit) in edits {
        assert_fresh_after(&merged(""), name, edit);
    }
}

/// The stated limit of the amendment: an added line can sit between the lines of
/// the work.
#[test]
fn an_added_line_between_the_lines_of_the_work_leaves_the_record_fresh() {
    let r = merged_with("", &[CFG], |r| {
        insert_after(r, "k6 = 1", "low = 1\nhigh = 9")
    });
    assert_fresh_after(&r, "between 2 work lines", |r| {
        insert_after(r, "low = 1", "mid = 5")
    });
}

#[test]
fn a_final_line_with_no_newline_equals_the_same_line_with_one() {
    let edits: [BaseEdit; 2] = [
        ("the base appends a line", |r| {
            r.write(CFG, &format!("{}\nk13 = 1\n", r.read(CFG)))
        }),
        ("the base adds the final newline", |r| {
            r.write(CFG, &format!("{}\n", r.read(CFG)))
        }),
    ];
    for (name, edit) in edits {
        let r = merged_with("", &[CFG], |r| {
            set_key(r, 3, "2");
            r.write(CFG, r.read(CFG).trim_end_matches('\n'));
        });
        assert_fresh_after(&r, name, edit);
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
        r.write(
            doc,
            &r.read(doc).replace("k10 = 1\n", "k10 = 1\nextra = 1\n"),
        )
    });
    merge_main(&r);
    let out = next(&r);
    assert!(record_item(&out).starts_with("[x] "), "{out}");
}

/// The work creates `limits.cfg`. It lists `other.cfg` and does not change it.
/// Both follow the rule of each listed file.
#[test]
fn a_file_that_the_work_created_or_did_not_change_follows_the_same_rule() {
    let setup = |path: &str| {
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
        r
    };
    for path in ["limits.cfg", "other.cfg"] {
        assert_fresh_after(&setup(path), path, |r| {
            r.write(path, &format!("{}k13 = 1\n", r.read(path)));
        });
        let r = setup(path);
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
        assert!(
            format!("{out}{err}").contains(REMOVED_OR_CHANGED),
            "{out}{err}"
        );
    }
}

// Rules 3, 4 and 6: the record that the base makes stale.

#[test]
fn a_base_commit_that_changes_or_removes_any_line_gives_sd929() {
    let edits: [BaseEdit; 8] = [
        ("the line before the work line", |r| set_key(r, 2, "7")),
        ("the work line", |r| set_key(r, 3, "7")),
        ("a line far from the work", |r| set_key(r, 10, "9")),
        ("a revert of the work", |r| set_key(r, 3, "1")),
        ("the first line is removed", |r| {
            r.write(CFG, &r.read(CFG).replace("k1 = 1\n", ""))
        }),
        ("a line far from the work is removed", |r| {
            r.write(CFG, &r.read(CFG).replace("k10 = 1\n", ""))
        }),
        ("2 lines change their order", |r| {
            r.write(
                CFG,
                &r.read(CFG)
                    .replace("k10 = 1\nk11 = 1\n", "k11 = 1\nk10 = 1\n"),
            )
        }),
        ("a line gets a CRLF end", |r| {
            r.write(CFG, &r.read(CFG).replace("k10 = 1\n", "k10 = 1\r\n"))
        }),
    ];
    for (name, edit) in edits {
        let r = merged("");
        let (line, id) = stale_after_finish(&r, edit);
        assert!(line.contains(REMOVED_OR_CHANGED), "{name}: {line}");
        assert_stale_for(&line, &id, REMOVED_OR_CHANGED);
        assert!(!line.contains("the hash of the code"), "{line}");
    }
}

/// Each base commit only adds a line, and that line is one that left the file:
/// in the work, or in a commit after the work and before the record.
#[test]
fn a_base_commit_that_brings_back_a_removed_line_gives_sd929() {
    let delete = |r: &Repo| r.write(CFG, &r.read(CFG).replace("k7 = 1\n", ""));
    let r = merged_with("", &[CFG], delete);
    let (line, id) = stale_after_finish(&r, |r| insert_after(r, "k6 = 1", "k7 = 1"));
    assert_stale_for(&line, &id, BROUGHT_BACK);
    let r = merged_with("", &[CFG], delete);
    let (line, id) = stale_after_finish(&r, |r| insert_after(r, "k12 = 1", "k7 = 1"));
    assert_stale_for(&line, &id, BROUGHT_BACK);
    // The line that the work replaced.
    let r = merged("");
    let (line, id) = stale_after_finish(&r, |r| insert_after(r, "k10 = 1", "k3 = 1"));
    assert_stale_for(&line, &id, BROUGHT_BACK);
    // One of 2 equal lines that the work removed.
    let r = merged_lines(&["x", "t", "t", "y"], &["x", "t", "y"]);
    let (line, id) = stale_after_finish(&r, |r| insert_after(r, "x", "t"));
    assert_stale_for(&line, &id, BROUGHT_BACK);
    // A commit after the work, with no change of the folder, removed the line.
    let r = merged("");
    on_main(&r, |r| r.write(CFG, &r.read(CFG).replace("k8 = 1\n", "")));
    merge_main(&r);
    let (line, id) = stale_after_finish(&r, |r| insert_after(r, "k12 = 1", "k8 = 1"));
    assert_stale_for(&line, &id, BROUGHT_BACK);
}

#[test]
fn a_binary_file_a_deleted_file_or_a_new_mode_gets_no_relief() {
    let edits: [BaseEdit; 4] = [
        ("it is a binary file", |r| {
            r.write(CFG, &format!("{}k13 = \0\n", r.read(CFG)))
        }),
        // A NUL byte far from the start of the file counts too.
        ("it is a binary file", |r| {
            let long = "x".repeat(9000);
            r.write(CFG, &format!("{}{long}\n\0\n", r.read(CFG)))
        }),
        ("a commit added or deleted it", |r| {
            fs::remove_file(r.dir.join(CFG)).unwrap();
        }),
        ("not a regular file with the same mode", |r| {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::Permissions::from_mode(0o755);
            fs::set_permissions(r.dir.join(CFG), mode).unwrap();
        }),
    ];
    for (why, edit) in edits {
        let r = merged("");
        let (line, _) = stale_after_finish(&r, edit);
        assert!(line.contains("the base changed `build.cfg`"), "{line}");
        assert!(line.contains(why), "{why}: {line}");
    }
}

/// A version before the record that git cannot read, as in a partial clone, is
/// no empty file: it would hide a line that comes back.
#[test]
fn an_old_version_that_git_cannot_read_gets_no_relief() {
    let r = merged("");
    accept(&r);
    on_main(&r, |r| insert_after(r, "k10 = 1", "k3 = 1"));
    merge_main(&r);
    // The file before the plan.
    let id = r.git_out(&["rev-parse", &format!("origin/main~3:{CFG}")]);
    assert_eq!(
        r.git_out(&["cat-file", "-p", &id]),
        text(&lines()).trim_end()
    );
    let object = r.dir.join(".git/objects").join(&id[..2]).join(&id[2..]);
    fs::remove_file(object).unwrap();
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        format!("{out}{err}").contains("git cannot read an earlier version of it"),
        "{out}{err}"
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
    on_main(&r, add_far);
    merge_main(&r);
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(has(&format!("{out}{err}"), "SD929"), "{out}{err}");
}

#[test]
fn a_rebase_gives_no_relief_and_says_to_merge_the_base() {
    let r = merged("");
    accept(&r);
    on_main(&r, add_far);
    r.git(&["rebase", "-q", "main"]);
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(
        all.contains("no commit of the branch holds the tree of the record (for example after a rebase): merge the base, do not rebase"),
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
    on_main(&r, add_far);
    merge_main(&r);
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    // The record merged with the work. A merge of the base cannot fix that, so
    // no message asks for it.
    let all = format!("{out}{err}");
    let on_base = "no commit of the branch holds the tree of the record (the base holds the record already: it merged with the work, and a base follow-up needs the record on the branch)";
    assert!(all.contains(on_base), "{all}");
    assert!(!all.contains("do not rebase"), "{all}");
    let out = next(&r);
    let item = record_item(&out);
    assert!(item.contains(on_base), "{item}");
    assert!(!item.contains("do not rebase"), "{item}");
    for args in [&["--follow-up", "--brief"][..], &["--follow-up"][..]] {
        let mut a = vec!["accept", SLUG];
        a.extend_from_slice(args);
        let (code, out, err) = r.run(&a);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
        assert!(err.contains(on_base), "{args:?}: {err}");
        assert!(err.contains("full run"), "{args:?}: {err}");
    }
}

/// The branch merges a base commit that adds a line, then writes the same
/// record again over the file with no such line and puts the line back. R is
/// then a commit whose version of the file the base does not have, so there is no
/// relief. The base did not change the path after M, so the cause is the cause of
/// 0.9.0 (rule 6).
#[test]
fn a_record_written_again_over_an_old_version_gets_no_relief() {
    let r = merged("");
    accept(&r);
    let record = r.read(RECORD);
    on_main(&r, add_far);
    merge_main(&r);
    r.write(CFG, &r.read(CFG).replace("extra = 1\n", ""));
    r.git(&["rm", "-q", RECORD]);
    r.commit("the old file, with no record");
    r.write(RECORD, &record);
    r.commit_as("the record again", AGENT);
    add_far(&r);
    r.commit("the file of the base");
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

// Rule 4: equal lines. No diff places a change in a run of them.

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
/// that takes the work back and edits or removes another line.
#[test]
fn a_base_revert_of_work_in_a_run_of_equal_lines_gives_sd929() {
    type Case<'a> = (&'a str, &'a [&'a str], &'a [&'a str], &'a [&'a str]);
    let cases: [Case; 7] = [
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
            "a third equal line, and the base leaves 2 adjacent ones",
            &["- run: test", "", "- run: test"],
            &["- run: test", "", "- run: test", "- run: test"],
            &["", "- run: test", "- run: test"],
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
        let stale = format!("{out}{err}").contains(REMOVED_OR_CHANGED);
        if code != 1 || !stale {
            passed.push(name);
        }
    }
    assert_eq!(passed, Vec::<&str>::new(), "these reverts gave no SD929");
}

#[test]
fn a_base_insert_far_from_a_run_of_equal_lines_leaves_the_record_fresh() {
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
    assert_fresh_after(&merged_lines(&before, &work), "an insert", |r| {
        insert_after(r, "three", "3")
    });
}

// Rule 1: the anchor comes from the base.

#[test]
fn a_plan_that_the_branch_deletes_and_adds_again_does_not_move_the_anchor() {
    let moved = || {
        let r = merged("");
        r.git(&["rm", "-q", PLAN]);
        r.commit("delete the plan");
        r.write(PLAN, &plan(&[CFG], true));
        r.commit("add the plan again");
        r
    };
    let r = moved();
    accept(&r);
    assert_eq!(paths_line(&r), "paths = [\"build.cfg\"]");
    // The file before the plan comes from the base too: the line that the work
    // removed cannot come back.
    let id = on_main(&r, |r| insert_after(r, "k10 = 1", "k3 = 1"));
    merge_main(&r);
    let out = next(&r);
    let want = format!(
        "the base changed `{CFG}` after the acceptance ({})",
        short(&id)
    );
    assert!(record_item(&out).contains(&want), "{out}");
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(format!("{out}{err}").contains(BROUGHT_BACK), "{out}{err}");
    // And an insert keeps the record: the anchor is the one of the base.
    assert_fresh_after(&moved(), "an insert", add_far);
}

// Rule 5: a second entry needs the exact tree.

#[test]
fn a_second_accept_on_a_record_that_only_rule_3_keeps_fresh_is_refused() {
    let r = merged("");
    accept(&r);
    on_main(&r, add_far);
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
    // A base follow-up is callable (design 0.9.2, D137): an unrelated file that is
    // not committed does not refuse it, so the item names its prompt.
    let out = next(&r);
    let prompt = format!(
        " with the prompt `cd '{}' && spec-dna accept {SLUG} --follow-up --brief`, and add no word; it checks the diff of the base and commits a base follow-up [skill: review]",
        root.display()
    );
    let item = record_item(&out);
    assert!(
        item.starts_with(&want[..want.find(": delete it").unwrap()]),
        "{out}"
    );
    assert!(item.ends_with(&prompt), "{out}");
    // An uncommitted edit that `accept` refuses is one more clause at the end, and
    // the item keeps the full run of 0.9.1: `accept` refuses until the commit.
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
        "the base `origin/HEAD` (local tip {}, no fetch) changes `{CFG}` after the merge base, and the test merge makes the record of `{SLUG}` stale; fetch first, then merge the base, then run `spec-dna next {SLUG}`",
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
        &format!("fetch first, then merge the base, then run `spec-dna next {SLUG}`"),
        "fetch first; the fix of SD929 applies after the merge of the base",
    );
    let (code, out, err) = check(&r);
    assert_eq!(code, 0, "{out}{err}");
    assert!(err.contains(&format!("note: {note}")), "{err}");
    assert!(!err.contains("spec-dna next"), "{err}");
    assert!(!out.contains(&note), "{out}");
    assert_eq!(err.matches(&note).count(), 1, "{err}");
}

/// The record merged with the work, so a merge of the base cannot keep it. The
/// note of the local tip does not ask for `next` after that merge.
#[test]
fn the_note_of_the_local_tip_names_a_full_acceptance_for_a_record_on_the_base() {
    let r = merged("");
    accept(&r);
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "feature"]);
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    on_main(&r, |r| set_key(r, 3, "7"));
    let note = tip_note(&r).replace(
        &format!("fetch first, then merge the base, then run `spec-dna next {SLUG}`"),
        "fetch first; the record merged with the work, so a full acceptance is due after the merge of the base",
    );
    let out = next(&r);
    assert!(out.contains(&format!("note: {note}")), "{out}");
}

/// The branch changes a listed file after the record merged. Then `next` after
/// the merge can offer a follow-up, so the note keeps its end.
#[test]
fn the_note_of_the_local_tip_keeps_its_end_when_the_branch_changes_a_listed_file() {
    let r = merged("");
    accept(&r);
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "feature"]);
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    set_key(&r, 11, "5");
    r.commit("a branch edit");
    on_main(&r, |r| set_key(r, 3, "7"));
    let note = tip_note(&r);
    let out = next(&r);
    assert!(out.contains(&format!("note: {note}")), "{out}");
}

/// Guard: no note when the tip only adds lines, or changes other files.
#[test]
fn a_tip_that_does_not_make_the_record_stale_gives_no_note() {
    let edits: [fn(&Repo); 2] = [add_far, |r| {
        r.write("README.md", "# Project, on the base\n")
    }];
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
    for stale in [true, false] {
        let calls = |commits: usize| {
            let r = merged("");
            accept(&r);
            for n in 0..commits {
                on_main(&r, |r| {
                    if stale {
                        set_key(r, 3, &format!("{}", n + 3));
                    } else {
                        r.write(CFG, &format!("{}extra{n} = 1\n", r.read(CFG)));
                    }
                });
                merge_main(&r);
            }
            let out = next(&r);
            assert_eq!(record_item(&out).starts_with("[x] "), !stale, "{out}");
            git_calls(&r)
        };
        assert_eq!(calls(1), calls(5), "stale: {stale}");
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

// The base follow-up (change `base-follow-up`, rules 1 to 8; design 0.9.2, D137
// to D141; ADR 0044). A base commit changes a line of a listed file after the
// acceptance, and the branch merges the base. A test with "guard" in its comment
// passes on 0.9.1 too.

const BASE_BRIEF: &str = "spec-dna-base-follow-up 1 pump-limit";

/// The record is stale because of the base: the base commit changes the line `k10`
/// after the acceptance, and the branch merges it. It gives the id of that commit.
fn stale_by_base(r: &Repo) -> String {
    accept(r);
    let id = on_main(r, |r| set_key(r, 10, "9"));
    merge_main(r);
    id
}

/// The output of `accept --follow-up --brief`. The command must exit with 0.
fn follow_up_brief(r: &Repo) -> String {
    let (code, out, err) = r.run(&["accept", SLUG, "--follow-up", "--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    out
}

/// The lines of the part `name` of a brief, with no header. A part ends at the next
/// header or at the line `brief <hash>`.
fn part(brief: &str, name: &str) -> String {
    let header = format!("=== {name} ===");
    let mut out = String::new();
    for l in brief.lines().skip_while(|l| *l != header).skip(1) {
        if l.starts_with("=== ") || l.starts_with("brief ") {
            break;
        }
        out.push_str(l);
        out.push('\n');
    }
    out
}

fn sha16(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The agent of a base follow-up: it asks for the brief, runs the command, fills in
/// the entry and commits the record alone. With `result` `rejected`, the top result
/// of the record is `rejected` too.
fn commit_base_follow_up(r: &Repo, result: &str) {
    let brief = follow_up_brief(r);
    let hash = brief
        .lines()
        .last()
        .unwrap()
        .strip_prefix("brief ")
        .unwrap()
        .to_string();
    let (code, out, err) = r.run(&["accept", SLUG, "--follow-up", "--session", "s2"]);
    assert_eq!(code, 0, "{out}{err}");
    let mut t = r
        .read(RECORD)
        .replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
        .replacen("result = \"pending\"", &format!("result = \"{result}\""), 1)
        .replacen(
            "text = \"pending\"",
            "text = \"Ran no command. The hunk changes `k10`.\"",
            1,
        );
    if result == "rejected" {
        t = t.replacen("result = \"accepted\"", "result = \"rejected\"", 1);
    }
    r.write(RECORD, &t);
    r.commit_as("base follow-up", AGENT);
}

/// One round: the base changes `k10` to `value`, the branch merges the base, and
/// an agent commits a base follow-up.
fn base_round(r: &Repo, value: &str) {
    on_main(r, |r| set_key(r, 10, value));
    merge_main(r);
    commit_base_follow_up(r, "accepted");
}

/// A record with 3 base follow-ups.
fn three_base_follow_ups() -> Repo {
    let r = merged("");
    accept(&r);
    for value in ["9", "8", "7"] {
        base_round(&r, value);
    }
    r
}

/// The text of `finish --dry-run`: the output and the error stream together.
fn dry_run(r: &Repo) -> (i32, String) {
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    (code, format!("{out}{err}"))
}

/// The brief of a base follow-up holds the invariants of the spec only with
/// `[change] invariants`. The fixed text names them in each case.
#[test]
fn the_base_brief_holds_the_invariants_only_with_the_key() {
    const RULE: &str = "---\nstatus: active\n---\n# Pump\n\n## Requirements\n\n- **dry-run**: The controller SHALL stop a pump that runs dry.\n";
    const SPEC: &str = "docs/intent/pump-limit/spec.md";
    for (key, held) in [("", false), ("invariants = true\n", true)] {
        let cfg = config(key).replace(
            "[layers.intent]",
            "[layers.rules]\ntypes = [\"rule\"]\n\n[layers.intent]",
        );
        let r = start_with(&cfg);
        r.write("docs/rules/pump.md", RULE);
        r.commit("a rule");
        let (code, out, err) = r.run(&["show", "rules/pump#dry-run", "--json"]);
        assert_eq!(code, 0, "{out}{err}");
        let hash = out.split("\"hash\":\"").nth(1).unwrap();
        let hash = hash.split('"').next().unwrap();
        let pin = format!("rules/pump#dry-run@{hash}");
        r.write(
            SPEC,
            &format!("---\nstatus: approved\n---\n# Pump limit\n\n## Delta\n\nNone.\n\n## Invariants\n\n- {pin}\n\n## Interfaces\n\nNone.\n\n## Decisions\n\nNone.\n\n## Concerns\n\n- [x] A low limit. Resolution: 2.\n\n## Open questions\n\n- [x] Is 2 enough? Answer: yes.\n"),
        );
        let r = merged_on(r, &[CFG], |r| set_key(r, 3, "2"));
        stale_by_base(&r);
        let brief = follow_up_brief(&r);
        assert!(brief.contains("delta, the invariants"), "{brief}");
        assert_eq!(brief.contains("\n=== invariants ===\n"), held, "{brief}");
        assert_eq!(brief.contains(&pin), held, "{brief}");
    }
}

/// Guard: refuse, and name a full run. `--brief` and the other form both refuse
/// and change no file.
fn assert_full_run_refusal(r: &Repo) {
    let before = r.read(RECORD);
    for args in [&["--follow-up", "--brief"][..], &["--follow-up"][..]] {
        let mut a = vec!["accept", SLUG];
        a.extend_from_slice(args);
        let (code, out, err) = r.run(&a);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
        assert!(err.contains("full run"), "{args:?}: {err}");
        assert!(!out.starts_with("spec-dna-base-follow-up"), "{out}");
    }
    assert_eq!(r.read(RECORD), before, "a refusal writes no entry");
}

// D137: the kind of the follow-up and its brief (rules 1 and 2).

#[test]
fn a_base_edit_of_a_listed_line_gives_a_base_follow_up_brief() {
    let r = merged("");
    let id = stale_by_base(&r);
    let out = follow_up_brief(&r);
    assert_eq!(out.lines().next(), Some(BASE_BRIEF), "{out}");
    // The parts come in the order of rule 2. The parts `delta`, `invariants` and
    // `deviations` depend on the text of the spec and the plan, so a fixture
    // with no spec gives no sure answer for them. The parts below always exist.
    let at = |h: &str| {
        out.find(&format!("\n=== {h} ===\n"))
            .unwrap_or_else(|| panic!("no part {h} in\n{out}"))
    };
    let order = ["proof", "trees", "fix", "diff", "base"].map(at);
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{out}");
    // No part of the notes and no part of the work.
    assert!(!out.contains("=== notes ==="), "{out}");
    assert!(!out.contains("=== work ==="), "{out}");
    // The trees, the fix, the diff and the base commits.
    let trees = part(&out, "trees");
    let tree = |l: &str, p: &str| l.strip_prefix(p).is_some_and(|t| t.len() == 16);
    let rows: Vec<&str> = trees.lines().collect();
    assert!(
        rows.len() == 2 && tree(rows[0], "from ") && tree(rows[1], "to "),
        "{out}"
    );
    let fix = part(&out, "fix");
    let fields: Vec<&str> = fix.split_whitespace().collect();
    assert_eq!(fields.len(), 5, "{out}");
    assert_eq!(
        (fields[0], fields[1], fields[3]),
        (CFG, "100644", "100644"),
        "{out}"
    );
    let diff = part(&out, "diff");
    for want in ["diff --git a/build.cfg b/build.cfg", "-k10 = 1", "+k10 = 9"] {
        assert!(diff.contains(want), "{want}: {out}");
    }
    assert_eq!(part(&out, "base"), format!("{}\n", short(&id)), "{out}");
    // The last line is the hash of each byte before `=== diff ===`.
    let hash = out.lines().last().unwrap().strip_prefix("brief ").unwrap();
    let pre = &out[..out.rfind("=== diff ===\n").unwrap()];
    assert_eq!(hash, sha16(pre.as_bytes()), "{out}");
    // The same tree gives the same bytes.
    assert_eq!(out, follow_up_brief(&r));
}

#[test]
fn next_names_the_prompt_of_the_base_follow_up() {
    let r = merged("");
    let id = stale_by_base(&r);
    let root = fs::canonicalize(&r.dir).unwrap();
    let out = next(&r);
    let item = record_item(&out);
    // The words of `<who>` are not fixed by the design, so the test leaves them.
    let start = format!(
        "[ ] the record `{RECORD}` is stale, because the base changed `{CFG}` after the acceptance ({}): start ",
        short(&id)
    );
    let end = format!(
        " with the prompt `cd '{}' && spec-dna accept {SLUG} --follow-up --brief`, and add no word; it checks the diff of the base and commits a base follow-up [skill: review]",
        root.display()
    );
    assert!(item.starts_with(&start), "{item}");
    assert!(item.ends_with(&end), "{item}");
    assert!(!item.contains("delete it"), "{item}");
}

/// Guard of B2: a base edit and an edit of the branch to a listed path give a
/// full run.
#[test]
fn a_base_edit_and_a_branch_edit_of_the_same_path_give_a_full_run() {
    let r = merged("");
    stale_by_base(&r);
    set_key(&r, 11, "5");
    r.commit("a branch edit");
    assert_full_run_refusal(&r);
    let out = next(&r);
    assert!(!record_item(&out).contains("base follow-up"), "{out}");
    assert_both_changed(&r);
}

/// Every message of a path that the base and the branch both changed names the
/// path and says that a full acceptance is due.
fn assert_both_changed(r: &Repo) {
    let both = format!("the base and the branch both changed `{CFG}`, so a full acceptance is due");
    for args in [&["--follow-up", "--brief"][..], &["--follow-up"][..]] {
        let mut a = vec!["accept", SLUG];
        a.extend_from_slice(args);
        let (code, out, err) = r.run(&a);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
        assert!(err.contains(&both), "{args:?}: {err}");
        assert!(!err.contains("open note"), "{args:?}: {err}");
    }
    let out = next(r);
    assert!(record_item(&out).contains(&both), "{out}");
    let (code, all) = dry_run(r);
    assert_eq!(code, 1, "{all}");
    assert!(
        all.contains(&format!("the base and the branch both changed `{CFG}`;")),
        "{all}"
    );
}

/// Open work, and a base edit of another line of the file of the work. The note
/// of the record is on a path that did not change.
#[test]
fn a_base_edit_of_a_file_of_open_work_names_the_shared_path() {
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
    let noted = format!(
        "{}\n[[finding]]\nacceptor = 1\nseverity = \"note\"\npath = \"README.md\"\nline = 1\ntext = \"The title is short.\"\n",
        r.read(RECORD)
    );
    r.write(RECORD, &noted);
    r.commit_as("record", AGENT);
    on_main(&r, add_far);
    merge_main(&r);
    assert_both_changed(&r);
}

/// With 2 merge bases of the record commit and the base, `git diff` reads 1 of
/// them, so a message cannot say which edit of the base the record saw. No
/// message names a path that the base changed (as a base follow-up, it fails
/// closed).
#[test]
fn with_2_merge_bases_no_message_says_that_the_base_changed_the_path() {
    let r = merged("");
    set_key(&r, 6, "7");
    r.commit("a second edit of the branch");
    let first = r.git_out(&["rev-parse", "HEAD"]);
    on_main(&r, |r| set_key(r, 10, "9"));
    merge_main(&r);
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge the branch", &first]);
    r.git(&["checkout", "-q", "feature"]);
    origin_head(&r.dir, "main");
    assert_eq!(
        r.git_out(&["merge-base", "--all", "HEAD", "main"])
            .lines()
            .count(),
        2
    );
    accept(&r);
    // The record saw both edits. The base then changes another file only.
    on_main(&r, |r| r.write("README.md", "# Project, on the base\n"));
    merge_main(&r);
    set_key(&r, 11, "5");
    r.commit("a branch edit");
    let out = next(&r);
    assert!(record_item(&out).contains("is stale"), "{out}");
    assert!(!record_item(&out).contains("both changed"), "{out}");
}

/// Guard: an edit of the branch alone does not name the base.
#[test]
fn a_branch_edit_alone_does_not_say_that_the_base_changed_the_path() {
    let r = merged("");
    accept(&r);
    // The record saw both edits. The base then changes another file only.
    on_main(&r, |r| r.write("README.md", "# Project, on the base\n"));
    merge_main(&r);
    set_key(&r, 11, "5");
    r.commit("a branch edit");
    let out = next(&r);
    assert!(record_item(&out).contains("is stale"), "{out}");
    assert!(!record_item(&out).contains("both changed"), "{out}");
    let (code, _, err) = r.run(&["accept", SLUG, "--follow-up", "--brief"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("no open note"), "{err}");
}

/// Guard of B2: after a rebase, no commit holds the tree of the record.
#[test]
fn a_rebase_gives_no_base_follow_up() {
    let r = merged("");
    accept(&r);
    on_main(&r, |r| set_key(r, 10, "9"));
    r.git(&["rebase", "-q", "main"]);
    assert_full_run_refusal(&r);
    let out = next(&r);
    assert!(!record_item(&out).contains("--follow-up"), "{out}");
}

/// B7: the plan lists `other.cfg`, and the work does not change it, so `paths`
/// does not list it. A later base commit changes `other.cfg`. The base follow-up
/// does not refuse for it: the check of `scope` reads the diff of the branch.
#[test]
fn a_later_base_commit_to_a_path_of_scope_that_paths_does_not_list_does_not_refuse() {
    let r = start("");
    r.write("other.cfg", &text(&lines()));
    r.commit("other");
    let files = [CFG, "other.cfg"];
    let r = merged_plan(r, |done| plan(&files, done), |r| set_key(r, 3, "2"));
    accept(&r);
    assert_eq!(paths_line(&r), "paths = [\"build.cfg\"]");
    on_main(&r, |r| set_key(r, 10, "9"));
    on_main(&r, |r| {
        r.write(
            "other.cfg",
            &r.read("other.cfg").replace("k5 = 1", "k5 = 7"),
        )
    });
    merge_main(&r);
    let out = follow_up_brief(&r);
    assert_eq!(out.lines().next(), Some(BASE_BRIEF), "{out}");
    assert!(part(&out, "fix").starts_with("build.cfg "), "{out}");
}

/// B7 for a bare name: the plan lists `Makefile` only as a bare name, so a record
/// cannot hold it. A later base commit changes it. The base follow-up reads the
/// diff of the branch for this check too, so it does not refuse for `Makefile`.
#[test]
fn a_later_base_commit_to_a_bare_name_of_files_does_not_refuse() {
    let r = start("");
    r.write("Makefile", "all:\n");
    r.commit("makefile");
    let r = merged_plan(
        r,
        |done| plan(&[CFG, "Makefile"], done),
        |r| set_key(r, 3, "2"),
    );
    accept(&r);
    on_main(&r, |r| set_key(r, 10, "9"));
    on_main(&r, |r| r.write("Makefile", "all:\n\techo done\n"));
    merge_main(&r);
    let out = follow_up_brief(&r);
    assert_eq!(out.lines().next(), Some(BASE_BRIEF), "{out}");
    assert!(part(&out, "fix").starts_with("build.cfg "), "{out}");
}

/// B3: the brief form ignores an entry that the agent has not finished, and the
/// other form refuses until the agent fills it in.
#[test]
fn the_brief_form_ignores_a_pending_base_entry() {
    let r = merged("");
    stale_by_base(&r);
    let before = follow_up_brief(&r);
    let (code, out, err) = r.run(&["accept", SLUG, "--follow-up", "--session", "s2"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(follow_up_brief(&r), before);
    let (code, out, err) = r.run(&["accept", SLUG, "--follow-up", "--session", "s3"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("`pending`"), "{err}");
}

// Rule 7: the other surfaces name the base follow-up.

#[test]
fn status_and_finish_name_the_base_follow_up_too() {
    let r = merged("");
    stale_by_base(&r);
    let prompt = format!("spec-dna accept {SLUG} --follow-up --brief");
    let (code, out, err) = r.run(&["status"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&prompt), "{out}");
    let (code, json, err) = r.run(&["status", "--json"]);
    assert_eq!(code, 0, "{json}{err}");
    assert!(json.contains(&prompt), "{json}");
    // SD929 in `finish` names `next` first, while the folder exists.
    let (code, all) = dry_run(&r);
    assert_eq!(code, 1, "{all}");
    let want = format!(
        "run `spec-dna next {SLUG}`: it names a base follow-up when the record allows one; else"
    );
    assert!(sd929(&all).contains(&want), "{all}");
}

// Rule 8: the field `kind` and the field `carried`.

#[test]
fn the_json_of_accept_names_the_kind_and_the_carried_entries() {
    let r = merged("");
    stale_by_base(&r);
    let (code, out, err) = r.run(&["accept", SLUG, "--follow-up", "--brief", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.starts_with(&format!("{{\"slug\":\"{SLUG}\",\"brief\":\"")),
        "{out}"
    );
    assert!(out.trim_end().ends_with(",\"kind\":\"base\"}"), "{out}");
    let (code, out, err) = r.run(&["accept", SLUG, "--follow-up", "--json", "--session", "s2"]);
    assert_eq!(code, 0, "{out}{err}");
    // With `approval = "base"` the entry carries nothing.
    assert!(out.contains("\"kind\":\"base\""), "{out}");
    assert!(out.contains("\"carried\":[]"), "{out}");
    assert!(out.contains("\"follow_up\":1"), "{out}");
}

// D138: the chain (SD928, rule 4).

/// The record of the change has a note on `build.cfg`, and the branch fixes the
/// file. It gives the brief of the note follow-up, which names the tree now.
fn branch_fix_after_a_note(r: &Repo) -> (String, String) {
    accept(r);
    let note = "\n[[finding]]\nacceptor = 1\nseverity = \"note\"\npath = \"build.cfg\"\ntext = \"The limit is not needed.\"\n";
    r.write(RECORD, &format!("{}{note}", r.read(RECORD)));
    r.commit_as("a note", AGENT);
    set_key(r, 10, "9");
    r.commit("the fix of the branch");
    let brief = follow_up_brief(r);
    let hash = brief
        .lines()
        .last()
        .unwrap()
        .strip_prefix("brief ")
        .unwrap();
    let tree = part(&brief, "trees")
        .lines()
        .find_map(|l| l.strip_prefix("to ").map(str::to_string))
        .unwrap();
    (hash.to_string(), tree)
}

/// The text of a base entry that an agent writes by hand.
fn hand_base_entry(brief: &str, tree: &str) -> String {
    format!(
        "\n[[follow-up]]\nkind = \"base\"\nbrief = \"{brief}\"\nsession = \"s2\"\nagent = \"unknown\"\ntree = \"{tree}\"\ncloses = []\ncarried = []\nresult = \"accepted\"\ntext = \"Checked.\"\n"
    )
}

#[test]
fn a_base_entry_with_a_fix_that_the_branch_made_gives_sd928_with_rule_c2() {
    let r = merged("");
    let (hash, tree) = branch_fix_after_a_note(&r);
    r.write(
        RECORD,
        &format!("{}{}", r.read(RECORD), hand_base_entry(&hash, &tree)),
    );
    r.commit_as("a base entry for an edit of the branch", AGENT);
    let (code, all) = dry_run(&r);
    assert_eq!(code, 1, "{all}");
    let want = format!(
        "follow-up 1: `{CFG}` has at its commit another entry than the base that the commit holds, so the fix is no diff of the base; remove the entry, and accept again with a full run"
    );
    assert!(has(&all, "SD928"), "{all}");
    assert!(all.contains(&want), "{all}");
}

#[test]
fn a_fourth_base_entry_gives_sd928_with_rule_c3() {
    let r = three_base_follow_ups();
    // The agent cannot get a fourth entry from `accept`, so it writes one.
    on_main(&r, |r| set_key(r, 10, "6"));
    merge_main(&r);
    r.write(
        RECORD,
        &format!(
            "{}{}",
            r.read(RECORD),
            hand_base_entry("0123456789abcdef", "0123456789abcdef")
        ),
    );
    r.commit_as("a fourth base entry", AGENT);
    let (code, all) = dry_run(&r);
    assert_eq!(code, 1, "{all}");
    // The design says that the message names the count and a full run.
    let line = all
        .lines()
        .find(|l| l.contains(" SD928 ") && l.contains("full run") && l.contains("base"))
        .unwrap_or_else(|| panic!("no SD928 line for the count in\n{all}"));
    assert!(line.contains('4') && line.contains('3'), "{line}");
}

// D140: the proof of a base follow-up (rule 6).

const TIE: &str = "`sh check.sh`.";

/// Merged work with a plan whose task t1 has the text `verify` after `Verify:`.
fn merged_verify(verify: &'static str) -> Repo {
    merged_plan(
        start(""),
        move |done| plan_verify(&[CFG], done, verify),
        |r| set_key(r, 3, "2"),
    )
}

#[test]
fn the_proof_of_a_base_brief_lists_the_command_of_the_tie() {
    let r = merged_verify(TIE);
    stale_by_base(&r);
    let out = follow_up_brief(&r);
    assert_eq!(out.lines().next(), Some(BASE_BRIEF), "{out}");
    assert_eq!(
        part(&out, "proof"),
        "`sh check.sh` (task t1: `build.cfg`)\n",
        "{out}"
    );
}

/// The fixture of 0.9.1: `Verify:` has no code span, so the tool cannot tell.
#[test]
fn the_proof_is_optional_where_a_verify_has_no_code_span() {
    let r = merged("");
    stale_by_base(&r);
    let out = follow_up_brief(&r);
    assert_eq!(out.lines().next(), Some(BASE_BRIEF), "{out}");
    let proof = part(&out, "proof");
    let want = "optional: no task of `Order` ties `build.cfg` to a command in `Verify:`; read each command of `Proof` below before you run it\n";
    assert!(proof.starts_with(want), "{proof}");
    assert!(proof.contains("Read the file."), "{proof}");
}

#[test]
fn the_proof_item_of_next_names_the_same_command() {
    let item_of = |r: &Repo| {
        let out = next(r);
        out.lines()
            .find(|l| l.contains("the code merged earlier"))
            .unwrap_or_else(|| panic!("no proof item in\n{out}"))
            .to_string()
    };
    let r = merged_verify(TIE);
    stale_by_base(&r);
    let item = item_of(&r);
    let head = "optional for you: the base follow-up runs `sh check.sh` (task t1: `build.cfg`), the checks that the base commits can affect; the other commands of `Proof` of ";
    assert!(item.contains(head), "{item}");
    assert!(
        item.contains("are optional: the code merged earlier (since "),
        "{item}"
    );
    // The command of the brief and the command of the item are one command.
    assert!(follow_up_brief(&r).contains("`sh check.sh` (task t1:"));
    // With no tie: the text of 0.9.1 and, at its end, the first path with no tie.
    let r = merged("");
    stale_by_base(&r);
    let item = item_of(&r);
    assert!(
        item.trim_end_matches(" [skill: verify]")
            .ends_with("; no task ties `build.cfg` to a command"),
        "{item}"
    );
    assert!(
        item.contains("optional: the commands of `Proof` of"),
        "{item}"
    );
}

/// The decision: D140 says that a tie has a command when the `Verify:` holds a code
/// span. A code span is a command only when it has white space or starts with `./`.
/// A bare name, such as `pump_limit`, is no command, so the part `proof` says
/// `optional`.
#[test]
fn a_code_span_that_is_a_name_is_no_command_in_the_proof() {
    let r = merged_verify("`pump_limit` is in the file.");
    stale_by_base(&r);
    let out = follow_up_brief(&r);
    let proof = part(&out, "proof");
    assert!(proof.starts_with("optional"), "{proof}");
    assert!(!proof.contains("(task t1:"), "{proof}");
}

/// A code span with white space that shows a value, such as `k3 = 2`, is no command:
/// its second word is `=`. The part `proof` and the item of `next` say `optional`.
#[test]
fn a_code_span_that_shows_an_assignment_is_no_command_in_the_proof() {
    let r = merged_verify("the line `k3 = 2` is in the file.");
    stale_by_base(&r);
    let out = follow_up_brief(&r);
    let proof = part(&out, "proof");
    assert!(proof.starts_with("optional"), "{proof}");
    assert!(
        !proof.contains("k3 = 2") && !proof.contains("(task t1:"),
        "{proof}"
    );
    let out = next(&r);
    let item = out
        .lines()
        .find(|l| l.contains("the code merged earlier"))
        .unwrap_or_else(|| panic!("no proof item in\n{out}"));
    assert!(!item.contains("k3 = 2"), "{item}");
    assert!(
        item.contains("optional: the commands of `Proof` of"),
        "{item}"
    );
}

// D141: the limits (rules 4 and 6).

#[test]
fn a_fourth_base_edit_refuses_the_follow_up_and_names_the_count() {
    let r = three_base_follow_ups();
    let (code, all) = dry_run(&r);
    assert_eq!(code, 0, "3 base follow-ups pass: {all}");
    on_main(&r, |r| set_key(r, 10, "6"));
    merge_main(&r);
    for args in [&["--follow-up", "--brief"][..], &["--follow-up"][..]] {
        let mut a = vec!["accept", SLUG];
        a.extend_from_slice(args);
        let (code, out, err) = r.run(&a);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
        // The design does not fix the words of the message. It names the count of
        // base follow-ups, and a full run.
        assert!(err.contains("full run"), "{err}");
        assert!(err.contains("base follow-up") && err.contains('3'), "{err}");
    }
    let out = next(&r);
    let item = record_item(&out);
    assert!(item.contains("; no base follow-up: "), "{item}");
    assert!(!item.contains("--follow-up --brief"), "{item}");
    assert!(
        item.contains(&format!("spec-dna accept {SLUG} --brief")),
        "{item}"
    );
}

#[test]
fn a_base_diff_over_the_budget_of_the_chain_names_the_budget() {
    let r = merged("");
    accept(&r);
    on_main(&r, |r| {
        let big = format!("k10 = {}\n", "x".repeat(20_000));
        r.write(CFG, &r.read(CFG).replace("k10 = 1\n", &big));
    });
    merge_main(&r);
    let (code, out, err) = r.run(&["accept", SLUG, "--follow-up", "--brief"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("16384"), "{err}");
    assert!(err.contains("full run"), "{err}");
}

#[test]
fn a_rejected_base_follow_up_gives_sd930_and_counts_as_a_rejected_run() {
    let r = merged("");
    stale_by_base(&r);
    commit_base_follow_up(&r, "rejected");
    // `finish` stops with SD930; `check` reports it only for an archive file.
    let (code, all) = dry_run(&r);
    assert_eq!(code, 1, "{all}");
    assert!(has(&all, "SD930"), "{all}");
    // The full run that follows: delete the record, then accept again.
    r.git(&["rm", "-q", RECORD]);
    r.commit("delete the record");
    accept(&r);
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.lines().any(|l| l == "Acceptance runs: 2, 1 rejected"),
        "{out}"
    );
}

// Rule M (design 0.9.2, D142): a diff that changes only the version of a marker
// is no work.

const AGENTS: &str = "AGENTS.md";
const ADAPTER: &str = "<!-- spec-dna v0.9.0 h:0123456789abcdef -->";
const TEAM: &str = "<!-- spec-dna harness v0.9.0 h:fedcba9876543210 -->";

/// The configuration of a `standard` project that needs no record.
fn config_plain() -> String {
    "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\n\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nkeep = \"until-finished\"\n".to_string()
}

fn agents_text(lines: &[&str]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// `main` holds the work: the file `AGENTS.md` with `before`. The branch then
/// writes `after` to it and commits. Gives the repository and the commit of the
/// work.
fn marker_edit(before: &[&str], after: &[&str]) -> (Repo, String) {
    let r = merged_on(start_with(&config_plain()), &[AGENTS], |r| {
        r.write(AGENTS, &agents_text(before));
    });
    let work = r.git_out(&["rev-parse", "main"]);
    r.write(AGENTS, &agents_text(after));
    r.commit("upgrade");
    (r, work)
}

/// The generated lines, and the own lines around them.
fn before_lines() -> Vec<&'static str> {
    vec!["# Agents", "", "Use the tool.", "", ADAPTER, TEAM]
}

fn newer(line: &str) -> String {
    line.replace("v0.9.0", "v0.9.1")
}

fn differs_line(out: &str) -> bool {
    out.contains("a file of `Files` differs from the base")
}

fn in_base_line(work: &str) -> String {
    format!(
        "[x] the files of `Files` are in the base already (since {}) [skill: execute]",
        short(work)
    )
}

/// The marker edit of the adapter line: the work is merged, and the proof is
/// optional.
#[test]
fn a_marker_version_edit_only_is_no_work() {
    let new_adapter = newer(ADAPTER);
    let mut after = before_lines();
    after[4] = &new_adapter;
    let (r, work) = marker_edit(&before_lines(), &after);
    let out = next(&r);
    assert!(!differs_line(&out), "{out}");
    assert!(out.lines().any(|l| l == in_base_line(&work)), "{out}");
    assert!(
        out.lines()
            .any(|l| l.starts_with("[x] optional: the commands of `Proof`")),
        "{out}"
    );
}

/// Guard: a change of the mode with the same text is work, not a marker edit.
#[test]
fn a_mode_change_with_the_same_text_is_work() {
    use std::os::unix::fs::PermissionsExt;
    let before = before_lines();
    let r = merged_on(start_with(&config_plain()), &[AGENTS], |r| {
        r.write(AGENTS, &agents_text(&before));
    });
    let path = r.dir.join(AGENTS);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    r.commit("mode");
    let out = next(&r);
    assert!(differs_line(&out), "{out}");
}

/// Guard: a mode change that comes with a marker edit is work.
#[test]
fn a_mode_change_with_a_marker_edit_is_work() {
    use std::os::unix::fs::PermissionsExt;
    let new_adapter = newer(ADAPTER);
    let mut after = before_lines();
    after[4] = &new_adapter;
    let (r, _work) = marker_edit(&before_lines(), &after);
    let path = r.dir.join(AGENTS);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    r.commit("mode");
    let out = next(&r);
    assert!(differs_line(&out), "{out}");
}

/// A marker edit in a file with CRLF line ends is no work: the carriage return
/// is not part of the marker.
#[test]
fn a_marker_version_edit_in_a_crlf_file_is_no_work() {
    let new_adapter = newer(ADAPTER);
    let crlf = |lines: &[&str]| -> String { lines.iter().map(|l| format!("{l}\r\n")).collect() };
    let before = before_lines();
    let r = merged_on(start_with(&config_plain()), &[AGENTS], |r| {
        r.write(AGENTS, &crlf(&before));
    });
    let work = r.git_out(&["rev-parse", "main"]);
    let mut after = before_lines();
    after[4] = &new_adapter;
    r.write(AGENTS, &crlf(&after));
    r.commit("upgrade");
    let out = next(&r);
    assert!(!differs_line(&out), "{out}");
    assert!(out.lines().any(|l| l == in_base_line(&work)), "{out}");
}

/// The 2 marker forms of F13: the harness line alone, and both lines.
#[test]
fn a_harness_marker_version_edit_only_is_no_work() {
    let (new_adapter, new_team) = (newer(ADAPTER), newer(TEAM));
    let mut team_only = before_lines();
    team_only[5] = &new_team;
    let mut both = team_only.clone();
    both[4] = &new_adapter;
    for after in [team_only, both] {
        let (r, work) = marker_edit(&before_lines(), &after);
        let out = next(&r);
        assert!(!differs_line(&out), "{out}");
        assert!(out.lines().any(|l| l == in_base_line(&work)), "{out}");
    }
}

/// Guard: a marker edit with one more changed line is work. So is a marker edit
/// that adds or removes a line.
#[test]
fn a_marker_edit_with_another_change_is_work() {
    let new_adapter = newer(ADAPTER);
    let cases: [(&str, Vec<&str>); 3] = [
        (
            "one more changed line",
            vec!["# Agents", "", "Use the tool well.", "", &new_adapter, TEAM],
        ),
        (
            "one more line",
            vec![
                "# Agents",
                "",
                "Use the tool.",
                "",
                "More.",
                &new_adapter,
                TEAM,
            ],
        ),
        (
            "one line less",
            vec!["# Agents", "", "Use the tool.", &new_adapter, TEAM],
        ),
    ];
    for (name, after) in cases {
        let (r, _) = marker_edit(&before_lines(), &after);
        let out = next(&r);
        assert!(differs_line(&out), "{name}\n{out}");
        assert!(!out.contains("are in the base already"), "{name}\n{out}");
    }
}

/// Guard: an edit of a line that is not a marker pair of the 2 forms is work: a
/// version that is no number, and a hash that changes.
#[test]
fn an_edit_of_a_line_that_is_no_marker_pair_is_work() {
    let cases = [
        (
            "<!-- spec-dna v0.9.x h:0123456789abcdef -->",
            "<!-- spec-dna v0.9.1 h:0123456789abcdef -->",
        ),
        (
            "<!-- spec-dna v0.9.0 h:0123456789abcdef -->",
            "<!-- spec-dna v0.9.1 h:0123456789abcdee -->",
        ),
        (
            "<!-- spec-dna v0.9.0 h:not-a-hash -->",
            "<!-- spec-dna v0.9.1 h:not-a-hash -->",
        ),
    ];
    for (old, new) in cases {
        let (r, _) = marker_edit(&["# Agents", "", old], &["# Agents", "", new]);
        let out = next(&r);
        assert!(differs_line(&out), "{old}\n{out}");
    }
}

// The review item of merged work (design 0.9.2, D143).

/// A routine change of merged work, in `standard`, with no `acceptance-for`.
#[test]
fn the_review_item_of_merged_work_is_done_and_names_the_commit() {
    let r = merged_on(start_with(&config_plain()), &[CFG], |r| set_key(r, 3, "2"));
    let work = r.git_out(&["rev-parse", "main"]);
    let id = short(&work);
    let out = next(&r);
    assert_eq!(
        record_item(&out),
        format!(
            "[x] optional: review the commit {id} that merged the work against {PLAN} (`git show {id}`); the diff of the branch holds no work [skill: review]"
        ),
        "{out}"
    );
}

/// Guard: the work is in the branch, so the item of 0.7.1 stays.
#[test]
fn the_review_item_of_work_in_the_branch_is_open() {
    let r = merged_on(start_with(&config_plain()), &[CFG], |_| {});
    set_key(&r, 3, "2");
    r.commit("the work of the branch");
    let out = next(&r);
    assert_eq!(
        record_item(&out),
        format!("[ ] review the diff against {PLAN} [skill: review]"),
        "{out}"
    );
}
