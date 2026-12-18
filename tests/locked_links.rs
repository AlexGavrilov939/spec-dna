//! Tests of the links of a locked text (ADR 0048, "The links of a locked text
//! (SD405)"; issue #282). Each route that hides text in a link of an accepted
//! decision gives SD405, and each command that writes links passes SD405 on
//! its own output. The fixtures use example names only.

mod common;

use common::import as fx;
use common::*;
use std::fs;

const DECISION: &str = "docs/decisions/pump-kind.md";

/// The locked text of the base. The line numbers of the routes are those of
/// this text with its front matter.
const BASE: &str = "---
status: accepted
---
# Pump kind

## Decision Outcome

Use [the pump](../requirements/pump.md#stop \"Pump limits\") today.
The plan: ![plan](../img/plan.png)
Write `[x](../requirements/pump.md)` in a note.

```text
[y](../requirements/pump.md)
```

See [ref].

[ref]: ../requirements/pump.md \"Ref title\"
";

const PUMP: &str = "---
status: active
---
# Pump

## Requirements

- **stop**: The controller SHALL stop the pump at 90 percent.

## Limits

The tank holds 10 units.

## Service

A person checks the seal each month.
";

fn config(extra: &str) -> String {
    format!(
        "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\n\n[rules]\nSD608 = \"off\"\n{extra}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
    )
}

/// A project with `files` on `main`, on the branch `work`.
fn project(files: &[(&str, &str)]) -> Repo {
    let r = Repo::with_config(&config(""));
    for (path, text) in files {
        r.write(path, text);
    }
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "work"]);
    r
}

/// The project of `BASE`.
fn pumps() -> Repo {
    project(&[
        (DECISION, BASE),
        ("docs/requirements/pump.md", PUMP),
        ("docs/img/plan.png", "png"),
    ])
}

fn lines<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines()
        .filter(|l| l.contains(&format!(" {code} ")))
        .collect()
}

fn check(r: &Repo, args: &[&str]) -> (i32, String) {
    let mut a = vec!["check"];
    a.extend_from_slice(args);
    let (code, out, err) = r.run(&a);
    assert!(code == 0 || code == 1, "exit code {code}: {out}{err}");
    (code, out)
}

/// Stages all files and runs `check --staged`.
fn staged(r: &Repo) -> (i32, String) {
    r.git(&["add", "-A"]);
    check(r, &["--staged"])
}

/// Commits and runs `check --base main`.
fn gate(r: &Repo) -> (i32, String) {
    r.commit("change");
    check(r, &["--base", "main"])
}

/// The output of a command passes: `check --staged` and `check --base main`
/// give no SD405 and no other error.
fn passes(label: &str, r: &Repo) {
    for (how, (code, out)) in [("staged", staged(r)), ("base", gate(r))] {
        assert!(lines(&out, "SD405").is_empty(), "{label} {how}: {out}");
        assert_eq!(code, 0, "{label} {how}: {out}");
    }
}

/// Each way gives exactly 1 SD405 that names `line`.
fn finds(label: &str, r: &Repo, line: u32) {
    for (how, (code, out)) in [("staged", staged(r)), ("base", gate(r))] {
        let found = lines(&out, "SD405");
        assert_eq!(found.len(), 1, "{label} {how}: {out}");
        assert!(
            found[0].starts_with(&format!("{DECISION}:{line}: error SD405 ")),
            "{label} {how}: {out}"
        );
        assert_eq!(code, 1, "{label} {how}: {out}");
    }
}

fn run_ok(r: &Repo, args: &[&str]) -> String {
    let (code, out, err) = r.run(args);
    assert_eq!(code, 0, "{args:?}: {out}{err}");
    out
}

fn edit(r: &Repo, path: &str, from: &str, to: &str) {
    let text = r.read(path);
    assert!(text.contains(from), "no `{from}` in {path}: {text}");
    r.write(path, &text.replacen(from, to, 1));
}

#[test]
fn each_route_of_issue_282_gives_sd405() {
    // (route, text of the base, text of the head, line).
    let routes: [(&str, &str, &str, u32); 15] = [
        ("title changed", "\"Pump limits\"", "\"Never stop\"", 8),
        ("title added", "plan.png)", "plan.png \"never stop\")", 9),
        ("anchor", "pump.md#stop ", "pump.md#never-stop ", 8),
        ("query", "pump.md#stop", "pump.md?never-stop#stop", 8),
        (
            "angle brackets",
            "(../requirements/pump.md#stop",
            "(<../requirements/pump.md#stop>",
            8,
        ),
        (
            "angle brackets with words",
            "(../requirements/pump.md#stop",
            "(<never stop the pump>",
            8,
        ),
        ("reference title", "\"Ref title\"", "\"Never stop\"", 18),
        // A text that is no link is part of the frozen text (the reader of
        // `check` finds the links), so the frozen hash changes and SD405 names
        // line 1 for the routes "rest of the reference line", "code span",
        // "code block" and "text after".
        (
            "rest of the reference line",
            "\"Ref title\"",
            "\"Ref title\" never stop",
            1,
        ),
        (
            "reference destination",
            "[ref]: ../requirements/pump.md",
            "[ref]: never-stop",
            18,
        ),
        (
            "code span",
            "`[x](../requirements/pump.md)`",
            "`[x](never-stop-the-pump)`",
            1,
        ),
        (
            "code block",
            "[y](../requirements/pump.md)",
            "[y](never-stop-the-pump)",
            1,
        ),
        ("image", "../img/plan.png", "../img/never-stop.png", 9),
        ("text after", "plan.png)", "plan.png never stop)", 1),
        (
            "other form",
            "[ref]: ../requirements/pump.md",
            "[ref]: ../requirements/./pump.md",
            18,
        ),
        (
            "other file",
            "(../requirements/pump.md#stop",
            "(pump-kind.md#stop",
            8,
        ),
    ];
    for (route, from, to, line) in routes {
        let r = pumps();
        edit(&r, DECISION, from, to);
        finds(route, &r, line);
    }
}

#[test]
fn the_message_of_a_changed_link_says_what_can_change_it() {
    let r = pumps();
    edit(&r, DECISION, "\"Pump limits\"", "\"Never stop\"");
    let (_, out) = gate(&r);
    let line = lines(&out, "SD405")[0];
    assert!(line.contains("link"), "{line}");
    assert!(line.contains("rename"), "{line}");
}

#[test]
fn one_decision_with_2_changed_links_gets_1_sd405_at_the_first() {
    let r = pumps();
    edit(&r, DECISION, "../img/plan.png", "../img/other.png");
    edit(&r, DECISION, "\"Ref title\"", "\"Never stop\"");
    finds("2 links", &r, 9);
}

#[test]
fn a_link_that_the_working_tree_only_has_is_not_staged() {
    let r = pumps();
    edit(&r, DECISION, "\"Pump limits\"", "\"Never stop\"");
    r.git(&["add", "-A"]);
    r.write(DECISION, BASE);
    let (_, out) = check(&r, &["--staged"]);
    assert_eq!(lines(&out, "SD405").len(), 1, "{out}");
    // The reverse: the index has the base text.
    r.git(&["add", "-A"]);
    edit(&r, DECISION, "\"Pump limits\"", "\"Never stop\"");
    let (_, out) = check(&r, &["--staged"]);
    assert!(lines(&out, "SD405").is_empty(), "{out}");
}

#[test]
fn guard_text_that_the_base_holds_and_a_change_of_white_space_pass() {
    let r = pumps();
    edit(
        &r,
        DECISION,
        "today.\nThe plan: ![plan]",
        "today. The plan:\n![plan]",
    );
    passes("white space", &r);
}

#[test]
fn guard_an_amendment_can_link_and_change_its_links() {
    let amended = format!("{BASE}\n## Amendments\n\nSee [the pump](../requirements/pump.md).\n");
    let r = project(&[
        (DECISION, &amended),
        ("docs/requirements/pump.md", PUMP),
        ("docs/img/plan.png", "png"),
    ]);
    edit(
        &r,
        DECISION,
        "See [the pump](../requirements/pump.md).",
        "See [the pump](../requirements/pump.md \"now\").",
    );
    passes("amendment", &r);
}

#[test]
fn guard_a_decision_that_is_not_accepted_in_the_base_can_change_its_links() {
    let proposed = BASE.replace("status: accepted", "status: proposed");
    let r = project(&[
        (DECISION, &proposed),
        ("docs/requirements/pump.md", PUMP),
        ("docs/img/plan.png", "png"),
    ]);
    edit(&r, DECISION, "\"Pump limits\"", "\"Never stop\"");
    passes("proposed", &r);
}

// --- The limits that still pass (ADR 0048, "Limits"). ---

#[test]
fn limit_a_rename_in_the_same_change_puts_its_words_into_a_destination() {
    let r = pumps();
    run_ok(&r, &["mv", "requirements/pump", "requirements/never-stop"]);
    let text = r.read(DECISION);
    assert!(text.contains("never-stop.md#stop"), "{text}");
    passes("rename", &r);
}

#[test]
fn limit_a_reference_definition_of_an_amendment_serves_the_locked_text() {
    let base = BASE.replace(
        "See [ref].\n\n[ref]: ../requirements/pump.md \"Ref title\"\n",
        "See [ref].\n\n## Amendments\n",
    );
    let r = project(&[
        (DECISION, &base),
        ("docs/requirements/pump.md", PUMP),
        ("docs/img/plan.png", "png"),
    ]);
    edit(
        &r,
        DECISION,
        "## Amendments\n",
        "## Amendments\n\n[ref]: ../img/plan.png \"never stop\"\n",
    );
    passes("amendment definition", &r);
}

// --- Each command passes SD405 on its own output. ---

#[test]
fn mv_of_a_linked_document_passes() {
    let r = pumps();
    run_ok(&r, &["mv", "requirements/pump", "requirements/feed/pump"]);
    let text = r.read(DECISION);
    assert!(text.contains("../requirements/feed/pump.md#stop"), "{text}");
    passes("mv target", &r);
}

#[test]
fn mv_of_the_decision_passes() {
    let r = pumps();
    run_ok(&r, &["mv", "decisions/pump-kind", "decisions/feed/kind"]);
    let text = r.read("docs/decisions/feed/kind.md");
    assert!(text.contains("../../requirements/pump.md#stop"), "{text}");
    passes("mv decision", &r);
}

#[test]
fn mv_with_a_stub_passes() {
    let r = pumps();
    run_ok(
        &r,
        &[
            "mv",
            "requirements/pump",
            "requirements/feed/pump",
            "--stub",
        ],
    );
    passes("mv --stub", &r);
}

#[test]
fn mv_of_a_section_passes() {
    let base = BASE.replace("pump.md#stop", "pump.md#limits");
    let r = project(&[
        (DECISION, &base),
        ("docs/requirements/pump.md", PUMP),
        ("docs/img/plan.png", "png"),
    ]);
    run_ok(&r, &["mv", "requirements/pump#limits", "research/tank"]);
    let text = r.read(DECISION);
    assert!(text.contains("../research/tank.md#limits"), "{text}");
    passes("mv section", &r);
}

#[test]
fn mv_of_a_requirement_passes() {
    let r = pumps();
    run_ok(&r, &["mv", "requirements/pump#stop", "requirements/brake"]);
    let text = r.read(DECISION);
    assert!(text.contains("../requirements/brake.md#stop"), "{text}");
    r.git(&["add", "-A"]);
    let (_, out) = check(&r, &["--staged"]);
    assert!(lines(&out, "SD405").is_empty(), "{out}");
    let (_, out) = gate(&r);
    assert!(lines(&out, "SD405").is_empty(), "{out}");
}

#[test]
fn mv_of_a_document_and_then_of_its_section_passes() {
    let base = BASE.replace("pump.md#stop", "pump.md#limits");
    let r = project(&[
        (DECISION, &base),
        ("docs/requirements/pump.md", PUMP),
        ("docs/img/plan.png", "png"),
    ]);
    run_ok(&r, &["mv", "requirements/pump", "requirements/feed/pump"]);
    r.commit("first");
    run_ok(
        &r,
        &["mv", "requirements/feed/pump#limits", "research/tank"],
    );
    passes("mv document then section", &r);
}

#[test]
fn a_section_that_moves_2_times_passes() {
    let base = BASE.replace("pump.md#stop", "pump.md#limits");
    let r = project(&[
        (DECISION, &base),
        ("docs/requirements/pump.md", PUMP),
        ("docs/img/plan.png", "png"),
    ]);
    run_ok(&r, &["mv", "requirements/pump#limits", "research/tank"]);
    r.commit("first");
    run_ok(&r, &["mv", "research/tank#limits", "research/store"]);
    let text = r.read(DECISION);
    assert!(text.contains("../research/store.md#limits"), "{text}");
    passes("2 moves", &r);
}

#[test]
fn mv_split_passes() {
    let base = BASE.replace("pump.md#stop", "pump.md#limits");
    let r = project(&[
        (DECISION, &base),
        ("docs/requirements/pump.md", PUMP),
        ("docs/img/plan.png", "png"),
    ]);
    run_ok(&r, &["mv", "requirements/pump", "--split"]);
    let text = r.read(DECISION);
    assert!(!text.contains("pump.md#limits"), "{text}");
    r.git(&["add", "-A"]);
    let (_, out) = check(&r, &["--staged"]);
    assert!(lines(&out, "SD405").is_empty(), "{out}");
    let (_, out) = gate(&r);
    assert!(lines(&out, "SD405").is_empty(), "{out}");
}

#[test]
fn mv_type_passes() {
    let prime = "---\nstatus: active\n---\n# Prime\n\n## Steps\n\nOpen the inlet.\n";
    let base = BASE.replace(
        "../requirements/pump.md#stop",
        "../procedures/prime.md#steps",
    );
    let r = project(&[
        (DECISION, &base),
        ("docs/requirements/pump.md", PUMP),
        ("docs/procedures/prime.md", prime),
        ("docs/img/plan.png", "png"),
    ]);
    run_ok(&r, &["mv", "procedures/prime", "--type", "rule"]);
    let text = r.read(DECISION);
    assert!(text.contains("../rules/prime.md#steps"), "{text}");
    passes("mv --type", &r);
}

#[test]
fn history_of_a_decision_passes() {
    let base = BASE.replace(
        "See [ref].",
        "See [ref] and [the later note](#amendment-1).",
    ) + "\n## Amendments\n\n### Amendment 1\n\nThe tank holds 12 units.\n";
    let r = project(&[
        (DECISION, &base),
        ("docs/requirements/pump.md", PUMP),
        ("docs/img/plan.png", "png"),
    ]);
    run_ok(&r, &["history", "decisions/pump-kind"]);
    let text = r.read(DECISION);
    assert!(text.contains("pump-kind-history.md#amendment-1"), "{text}");
    passes("history", &r);
}

const LOG: &str = "# Log

## INC-1 Frost

The inlet froze.
";

const ENTRY: &str = "---
type: incident
status: closed
---
# INC-1 Frost

The inlet froze.
";

#[test]
fn index_leaves_a_link_to_a_section_of_the_old_index_and_says_so() {
    let base = "---\nstatus: accepted\n---\n# Heat\n\n## Decision Outcome\n\nAs [the frost](../incidents/README.md#inc-1-frost) shows, heat the inlet.\n\n## Amendments\n\nAlso [here](../incidents/README.md#inc-1-frost).\n";
    let r = project(&[
        ("docs/decisions/heat.md", base),
        ("docs/incidents/README.md", LOG),
        ("docs/incidents/inc-1.md", ENTRY),
    ]);
    let out = run_ok(&r, &["index", "docs/incidents", "--replace"]);
    let text = r.read("docs/decisions/heat.md");
    let (locked, amendment) = text.split_once("## Amendments").unwrap();
    assert!(
        locked.contains("../incidents/README.md#inc-1-frost"),
        "{text}"
    );
    assert!(amendment.contains("../incidents/inc-1.md"), "{text}");
    let note = out
        .lines()
        .find(|l| l.starts_with("note:"))
        .unwrap_or_else(|| panic!("no note: {out}"));
    assert!(
        note.contains("docs/decisions/heat.md:8") && note.contains("README.md#inc-1-frost"),
        "{note}"
    );
    r.git(&["add", "-A"]);
    let (_, out) = check(&r, &["--staged"]);
    assert!(lines(&out, "SD405").is_empty(), "{out}");
    let (_, out) = gate(&r);
    assert!(lines(&out, "SD405").is_empty(), "{out}");
}

#[test]
fn index_does_not_replace_an_accepted_decision() {
    let r = project(&[
        (
            "docs/decisions/README.md",
            "---\nstatus: accepted\n---\n# All\n\n## Decision Outcome\n\nUse rain water.\n",
        ),
        (
            "docs/decisions/one.md",
            "---\nstatus: proposed\n---\n# One\n\n## Decision Outcome\n\nUse 1 tank.\n",
        ),
    ]);
    let (code, out, err) = r.run(&["index", "docs/decisions", "--replace"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("locked text"), "{err}");
    assert_eq!(r.git_out(&["status", "--porcelain"]), "");
}

/// The v05 project with an accepted decision that links a change folder whose
/// index file gets another name, and a document that moves.
fn old_project() -> Repo {
    let r = Repo::from_fixture("v05", &[]);
    r.write(
        "docs/decisions/ADR-4-sensor-place.md",
        "---\nstatus: accepted\n---\n# Sensor place\n\n## Context and Problem Statement\n\nThe plan is in [the change](../changes/new-sensors/).\n\n## Decision Outcome\n\nSee [the pumps](../changes/rework-pumps.md).\n",
    );
    r.commit_at("decision", "2026-01-15T12:00:00+00:00");
    r
}

#[test]
fn upgrade_leaves_a_link_that_is_no_rename_and_reports_it() {
    let r = old_project();
    r.git(&["switch", "-q", "-c", "up"]);
    let out = run_ok(&r, &["upgrade"]);
    let text = r.read("docs/decisions/ADR-4-sensor-place.md");
    // The folder gets an index file of another name: no rename.
    assert!(
        text.contains("[the change](../changes/new-sensors/)"),
        "{text}"
    );
    // A document that moves: a rename.
    assert!(!text.contains("../changes/rework-pumps.md"), "{text}");
    assert!(
        out.lines().any(|l| l.contains("locked text")
            && l.contains("ADR-4-sensor-place.md")
            && l.contains("../changes/new-sensors/")),
        "{out}"
    );
    r.git(&["add", "-A"]);
    let (_, out) = check(&r, &["--staged"]);
    assert!(lines(&out, "SD405").is_empty(), "staged: {out}");
    r.commit_at("upgrade", "2026-01-16T12:00:00+00:00");
    let (_, out) = check(&r, &["--base", "main"]);
    assert!(lines(&out, "SD405").is_empty(), "base: {out}");
    // A second run has nothing to change.
    run_ok(&r, &["upgrade"]);
    assert_eq!(r.git_out(&["status", "--porcelain"]), "");
}

#[test]
fn the_first_pull_request_after_upgrade_cannot_change_a_link_of_the_plan() {
    let r = old_project();
    r.git(&["switch", "-q", "-c", "up"]);
    run_ok(&r, &["upgrade"]);
    edit(
        &r,
        "docs/decisions/ADR-4-sensor-place.md",
        "(../changes/new-sensors/)",
        "(../changes/new-sensors/ \"never stop\")",
    );
    r.commit_at("upgrade", "2026-01-16T12:00:00+00:00");
    let (code, out) = check(&r, &["--base", "main"]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(lines(&out, "SD405").len(), 1, "{out}");
}

#[test]
fn import_leaves_a_link_to_a_source_outside_the_roots_and_reports_it() {
    let r = fx::speckit();
    r.write(
        "docs/decisions/album-place.md",
        "---\nstatus: accepted\n---\n# Album place\n\n## Decision Outcome\n\nSee [the feature](../../specs/001-photo-albums/spec.md).\n",
    );
    r.commit("decision");
    origin_head(&r.dir, "main");
    r.git(&["switch", "-q", "-c", "import"]);
    let (code, dry, err) = r.run(&["import", "speckit", "--dry-run"]);
    assert_eq!(code, 0, "{dry}{err}");
    let out = run_ok(&r, &["import", "speckit"]);
    let text = r.read("docs/decisions/album-place.md");
    assert!(
        text.contains("(../../specs/001-photo-albums/spec.md)"),
        "{text}"
    );
    // The other document of the roots gets the new destination.
    let core = r.read("docs/requirements/core.md");
    assert!(!core.contains("specs/001-photo-albums"), "{core}");
    for o in [&dry, &out] {
        assert!(
            o.lines()
                .any(|l| l.contains("locked text") && l.contains("album-place.md")),
            "{o}"
        );
    }
    r.git(&["add", "-A"]);
    let (_, out) = check(&r, &["--staged"]);
    assert!(lines(&out, "SD405").is_empty(), "staged: {out}");
    r.commit("import");
    let (_, out) = check(&r, &["--base", "main"]);
    assert!(lines(&out, "SD405").is_empty(), "base: {out}");
    fs::remove_dir_all(r.dir.join("specs")).unwrap();
    r.commit("remove the sources");
    let (_, out) = check(&r, &["--base", "main"]);
    assert!(lines(&out, "SD405").is_empty(), "after git rm: {out}");
}

// --- A file that is no document (ADR 0048). ---

const PLAN: &str = "docs/img/plan.png";

#[test]
fn a_file_that_moves_with_its_bytes_is_a_rename() {
    let r = pumps();
    fs::create_dir_all(r.dir.join("docs/art")).unwrap();
    r.git(&["mv", PLAN, "docs/art/plan.png"]);
    edit(&r, DECISION, "../img/plan.png", "../art/plan.png");
    passes("moved file", &r);
}

#[test]
fn a_file_that_moves_and_changes_is_no_rename() {
    let r = pumps();
    fs::create_dir_all(r.dir.join("docs/art")).unwrap();
    r.git(&["mv", PLAN, "docs/art/never-stop.png"]);
    r.write("docs/art/never-stop.png", "other bytes");
    edit(&r, DECISION, "../img/plan.png", "../art/never-stop.png");
    finds("edited file", &r, 9);
}

#[test]
fn a_file_at_2_new_paths_is_no_rename() {
    let r = pumps();
    fs::create_dir_all(r.dir.join("docs/art")).unwrap();
    r.git(&["mv", PLAN, "docs/art/plan.png"]);
    r.write("docs/art/copy.png", "png");
    edit(&r, DECISION, "../img/plan.png", "../art/plan.png");
    finds("2 paths", &r, 9);
}

#[test]
fn a_folder_whose_files_all_move_is_a_rename() {
    let base = BASE.replace("../img/plan.png", "../img/");
    let r = project(&[
        (DECISION, &base),
        ("docs/requirements/pump.md", PUMP),
        (PLAN, "png"),
    ]);
    fs::create_dir_all(r.dir.join("docs/art")).unwrap();
    r.git(&["mv", PLAN, "docs/art/plan.png"]);
    edit(&r, DECISION, "../img/", "../art/");
    passes("moved folder", &r);
}

// --- The other limits. ---

#[test]
fn limit_a_link_of_a_requirement_in_force_can_change() {
    let pump = PUMP.replace("at 90 percent.", "at [the mark](mark.md).");
    let r = project(&[
        ("docs/requirements/pump.md", &pump),
        (
            "docs/requirements/mark.md",
            "---\nstatus: active\n---\n# Mark\n",
        ),
    ]);
    run_ok(&r, &["mv", "requirements/pump#stop", "requirements/brake"]);
    // Another document now holds the requirement, so SD205 compares its text,
    // without the link destinations.
    edit(
        &r,
        "docs/requirements/brake.md",
        "(mark.md)",
        "(mark.md \"never stop\")",
    );
    r.git(&["add", "-A"]);
    for (_, out) in [check(&r, &["--staged"]), gate(&r)] {
        assert!(
            lines(&out, "SD405").is_empty() && lines(&out, "SD205").is_empty(),
            "{out}"
        );
    }
}

#[test]
fn limit_a_moved_decision_keeps_a_link_that_then_names_another_file() {
    let base = "---\nstatus: accepted\n---\n# Kind\n\n## Decision Outcome\n\nAs [the note](note.md) says.\n";
    let r = project(&[
        (DECISION, base),
        ("docs/decisions/note.md", "# Note\n\nOld.\n"),
        ("docs/research/other/note.md", "# Note\n\nOther.\n"),
    ]);
    fs::create_dir_all(r.dir.join("docs/decisions/feed")).unwrap();
    run_ok(&r, &["mv", "decisions/pump-kind", "decisions/feed/kind"]);
    // `mv` writes `../note.md`. A hand edit keeps the base destination, which
    // now names another file.
    edit(
        &r,
        "docs/decisions/feed/kind.md",
        "(../note.md)",
        "(note.md)",
    );
    r.write(
        "docs/decisions/feed/note.md",
        "---\nstatus: proposed\n---\n# Note\n\n## Decision Outcome\n\nAnother.\n",
    );
    passes("kept destination", &r);
}

// --- `upgrade`, with `--layout` and from 0.4. ---

#[test]
fn upgrade_with_a_layout_and_from_0_4_writes_only_renames() {
    for (fixture, args) in [
        ("v05", &["upgrade", "--layout"][..]),
        ("v04", &["upgrade"][..]),
        ("v04", &["upgrade", "--layout"][..]),
    ] {
        let label = format!("{fixture} {args:?}");
        let r = Repo::from_fixture(fixture, &[]);
        r.write(
            "docs/decisions/ADR-4-sensor-place.md",
            "---\nstatus: accepted\n---\n# Sensor place\n\n## Context and Problem Statement\n\nThe plan is in [the change][c].\n\n## Decision Outcome\n\nSee [the drip lines](../changes/add-drip-lines.md) and [the contracts](../contracts/).\n\n[c]: ../changes/new-sensors/\n\n## Amendments\n\n### 2026-01-15\n\nAlso [the change](../changes/new-sensors/).\n",
        );
        r.write(
            "docs/changes/new-sensors/index.md",
            "---\ntype: change\n---\n# New sensors\n\nAdd sensors.\n",
        );
        r.write("docs/contracts/valve-api.md", "# Valve API\n\nText.\n");
        r.commit_at("decision", "2026-01-15T12:00:00+00:00");
        r.git(&["switch", "-q", "-c", "up"]);
        let out = run_ok(&r, args);
        let text = r.read("docs/decisions/ADR-4-sensor-place.md");
        // The locked text holds the new path of the document that moved, and
        // the link that is no rename stays.
        assert!(
            text.contains("(../intent/add-drip-lines/intent.md)")
                && text.contains("\n[c]: ../changes/new-sensors/\n"),
            "{label}: {text}\n{out}"
        );
        // The same destination in the amendment follows the plan.
        assert!(
            !text.contains("Also [the change](../changes/new-sensors/)"),
            "{label}: {text}\n{out}"
        );
        let notes: Vec<&str> = out.lines().filter(|l| l.contains("locked text")).collect();
        assert!(
            notes.len() == 1 && notes[0].contains("`../changes/new-sensors/`"),
            "{label}: {out}"
        );
        r.git(&["add", "-A"]);
        let (_, staged) = check(&r, &["--staged"]);
        assert!(lines(&staged, "SD405").is_empty(), "{label}: {staged}");
        r.commit_at("upgrade", "2026-01-16T12:00:00+00:00");
        let (_, base) = check(&r, &["--base", "main"]);
        assert!(lines(&base, "SD405").is_empty(), "{label}: {base}\n{out}");
        // A second run can move more files (`--layout` moves `contracts/`
        // then), so the gate reads its result too.
        run_ok(&r, args);
        r.git(&["add", "-A"]);
        let (_, again) = check(&r, &["--staged"]);
        assert!(lines(&again, "SD405").is_empty(), "{label}: {again}");
    }
}

/// A project of `BASE` whose locked link names the section `limits`.
fn limits(more: &[(&str, &str)]) -> Repo {
    let base = BASE.replace("pump.md#stop", "pump.md#limits");
    let mut files = vec![
        (DECISION, base.as_str()),
        ("docs/requirements/pump.md", PUMP),
        ("docs/img/plan.png", "png"),
    ];
    files.extend_from_slice(more);
    project(&files)
}

/// Writes `docs/requirements/override.md` with `front` and `body`, and points
/// the locked link at it.
fn claim(r: &Repo, front: &str, body: &str, anchor: &str) {
    r.write(
        "docs/requirements/override.md",
        &format!("---\nstatus: active\n{front}---\n# Override\n\n{body}"),
    );
    let text = r.read(DECISION);
    let from = text
        .split("[the pump](")
        .nth(1)
        .and_then(|t| t.split(' ').next())
        .unwrap()
        .to_string();
    edit(
        r,
        DECISION,
        &from,
        &format!("../requirements/override.md{anchor}"),
    );
}

const NEW_LIMITS: &str = "## Limits\n\nThe tank never stops.\n";
const NEW_STOP: &str = "## Requirements\n\n- **stop**: The controller SHALL never stop the pump. <!-- aliases: requirements/pump#stop -->\n";

/// A new document claims a name of the base that nothing moved: the locked link
/// cannot follow it.
#[test]
fn a_claimed_name_that_nothing_moved_gives_sd405() {
    // A section alias, and the section stays.
    let r = limits(&[]);
    claim(
        &r,
        "aliases: [requirements/pump#limits]\n",
        NEW_LIMITS,
        "#limits",
    );
    finds("section alias", &r, 8);

    // The section stays with another text.
    let r = limits(&[]);
    edit(&r, "docs/requirements/pump.md", "10 units", "12 units");
    claim(
        &r,
        "aliases: [requirements/pump#limits]\n",
        NEW_LIMITS,
        "#limits",
    );
    finds("section edited", &r, 8);

    // A requirement alias, and the requirement stays.
    let r = pumps();
    claim(&r, "", NEW_STOP, "#stop");
    finds("requirement alias", &r, 8);

    // A document alias: 2 documents hold the id then (SD201).
    let r = pumps();
    claim(
        &r,
        "aliases: [requirements/pump]\n",
        "## Requirements\n\n- **stop**: The controller SHALL never stop.\n",
        "#stop",
    );
    finds("document alias", &r, 8);

    // A file that is no document, copied: the old file stays.
    let r = pumps();
    r.write("docs/img/never-stop.png", "png");
    edit(&r, DECISION, "../img/plan.png", "../img/never-stop.png");
    finds("copied file", &r, 9);
}

/// A real move of the document does not let a second document claim a section
/// that moved with it.
#[test]
fn a_claimed_section_of_a_moved_document_gives_sd405() {
    let r = limits(&[]);
    run_ok(&r, &["mv", "requirements/pump", "requirements/feed/pump"]);
    claim(
        &r,
        "aliases: [requirements/pump#limits]\n",
        NEW_LIMITS,
        "#limits",
    );
    finds("moved and claimed", &r, 8);
}

/// Another document of the base also holds the id of the decision: SD201 is not
/// new, and SD405 compares the decision all the same.
const HOLDER: &str = "---\naliases: [decisions/pump-kind]\n---\n# Notes\n\nNotes.\n";

#[test]
fn a_decision_with_a_duplicated_id_keeps_its_locked_text() {
    let notes = ("docs/research/notes.md", HOLDER);
    let r = limits(&[notes]);
    edit(&r, DECISION, "today", "tomorrow");
    finds("words", &r, 1);

    let r = limits(&[notes]);
    edit(&r, DECISION, "\"Pump limits\"", "\"Never stop\"");
    finds("link title", &r, 8);

    // An edit of the other holder changes no locked text.
    let r = limits(&[notes]);
    edit(&r, "docs/research/notes.md", "Notes.", "More notes.");
    passes("other holder", &r);

    // A moved decision is compared by the alias that it keeps.
    for (label, from, to, found) in [
        ("moved", "today", "today", 0),
        ("edited", "today", "soon", 1),
    ] {
        let r = limits(&[notes]);
        fs::create_dir_all(r.dir.join("docs/decisions/feed")).unwrap();
        r.git(&["mv", DECISION, "docs/decisions/feed/kind.md"]);
        let text = r
            .read("docs/decisions/feed/kind.md")
            .replace(
                "(../requirements/pump.md#limits",
                "(../../requirements/pump.md#limits",
            )
            .replace("(../img/", "(../../img/")
            .replace("]: ../", "]: ../../")
            .replace(from, to)
            .replacen(
                "status: accepted\n",
                "status: accepted\naliases: [decisions/pump-kind]\n",
                1,
            );
        r.write("docs/decisions/feed/kind.md", &text);
        for (how, (_, out)) in [("staged", staged(&r)), ("base", gate(&r))] {
            assert_eq!(lines(&out, "SD405").len(), found, "{label} {how}: {out}");
        }
    }
}

/// The marker of a generated index does not take a decision out of the
/// comparison of its links.
#[test]
fn a_decision_with_the_index_marker_keeps_its_locked_links() {
    let base = BASE.replace(
        "status: accepted\n",
        "status: accepted\ngenerated: spec-dna index h:00\n",
    );
    let r = project(&[
        (DECISION, &base),
        ("docs/requirements/pump.md", PUMP),
        ("docs/img/plan.png", "png"),
    ]);
    edit(&r, DECISION, "\"Pump limits\"", "\"Never stop\"");
    finds("marker", &r, 9);
}

#[test]
fn a_requirement_that_moves_2_times_passes() {
    let r = pumps();
    run_ok(&r, &["mv", "requirements/pump#stop", "requirements/brake"]);
    r.commit("first");
    run_ok(&r, &["mv", "requirements/brake#stop", "requirements/clamp"]);
    let text = r.read(DECISION);
    assert!(text.contains("../requirements/clamp.md#stop"), "{text}");
    passes("requirement 2 moves", &r);
}
