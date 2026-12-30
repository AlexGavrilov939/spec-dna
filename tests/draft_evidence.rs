//! Integration tests of SD625 (change `draft-evidence`): a `draft` document with
//! requirements has no evidence check, so a full `covers:` tag in it proves
//! nothing yet. They cover the warning of `check`, the note of `finish`, and the
//! names of the draft documents in `status`.

mod common;

use common::*;

const VALVES: &str = "---\nstatus: {status}\n---\n# Valves\n\n## Requirements\n\n- **close**: The controller SHALL close the valve in 5 seconds.\n- **open**: The controller SHALL open the valve in 5 seconds.\n- **flush**: The controller SHALL flush the line.\n";
const PUMPS: &str = "---\nstatus: {status}\n---\n# Pumps\n\n## Requirements\n\n- **start**: The controller SHALL start the pump.\n";
const FULL: &str = "# covers: requirements/valves#open\ndef test_opens():\n    assert True\n\n# covers: requirements/valves#flush\ndef test_flushes():\n    assert True\n";
const FOLDER: &str = "docs/intent/dose";

fn config(profile: &str, rules: &str) -> String {
    format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\n\n[rules]\nSD608 = \"off\"\n{rules}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\nstale-days = 14\n"
    )
}

/// A repository with `valves` (status `status`) and the test text `tests`.
fn repo(profile: &str, rules: &str, status: &str, tests: &str) -> Repo {
    let r = Repo::with_config(&config(profile, rules));
    r.write(
        "docs/requirements/valves.md",
        &VALVES.replace("{status}", status),
    );
    r.write("tests/test_valves.py", tests);
    r.commit_base_of_0_7_1("base");
    r
}

fn lines<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines()
        .filter(|l| {
            l.contains(&format!(": error {code} ")) || l.contains(&format!(": warning {code} "))
        })
        .collect()
}

// The warning of `check`

#[test]
fn a_draft_document_with_full_tags_gets_one_warning_in_standard_and_strict() {
    for profile in ["standard", "strict"] {
        let r = repo(profile, "", "draft", FULL);
        let (code, out, err) = r.run(&["check", "--all"]);
        assert_eq!(code, 0, "{profile}: a warning fails nothing: {out}{err}");
        let found = lines(&out, "SD625");
        assert_eq!(found.len(), 1, "{profile}: {out}{err}");
        // The line of `open`, the first requirement that a full tag names.
        assert!(
            found[0].starts_with(
                "docs/requirements/valves.md:9: warning SD625 draft-evidence-unchecked: "
            ),
            "{profile}: {out}"
        );
        for part in [
            "its evidence is not checked while it is `draft`",
            "2 requirement(s) have a full `covers:` tag",
            "the first is `requirements/valves#open`",
        ] {
            assert!(found[0].contains(part), "{profile}: {out}");
        }
        assert!(out.contains("SD625 fix: Set `status: active`"), "{out}");
    }
}

#[test]
fn sd625_stays_silent_where_the_evidence_gate_runs_or_nothing_is_tagged() {
    let partial =
        "# covers: partial requirements/valves#open\ndef test_opens():\n    assert True\n";
    for (profile, rules, status, tests) in [
        ("standard", "", "active", FULL),
        ("standard", "", "draft", partial),
        ("standard", "", "draft", "# nothing\n"),
        ("lite", "", "draft", FULL),
        ("standard", "SD625 = \"off\"\n", "draft", FULL),
    ] {
        let r = repo(profile, rules, status, tests);
        let (_, out, err) = r.run(&["check", "--all"]);
        assert!(
            !out.contains("SD625"),
            "{profile} {status} {rules}: {out}{err}"
        );
    }
}

#[test]
fn a_rule_sets_the_severity_of_sd625() {
    let r = repo("lite", "SD625 = \"warning\"\n", "draft", FULL);
    let (_, out, _) = r.run(&["check", "--all"]);
    assert_eq!(lines(&out, "SD625").len(), 1, "{out}");
    let r = repo("standard", "SD625 = \"error\"\n", "draft", FULL);
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains(": error SD625 "), "{out}");
}

#[test]
fn sd625_is_new_where_the_diff_adds_the_first_tag_and_not_after() {
    let r = repo("standard", "", "draft", "# nothing\n");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write("tests/test_valves.py", FULL);
    r.commit("tags");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(lines(&out, "SD625").len(), 1, "{out}{err}");
    assert!(out.contains("0 new errors and 1 new warning"), "{out}");
    // A third tag in the same document: the warning is not new.
    r.git(&["checkout", "-q", "main"]);
    r.write("tests/test_valves.py", FULL);
    r.commit("tags on main");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "more"]);
    r.write(
        "tests/test_more.py",
        "# covers: requirements/valves#close\ndef test_closes():\n    assert True\n",
    );
    r.commit("one more tag");
    let (_, out, err) = r.run(&["check", "--base", "main"]);
    assert!(
        out.contains("0 new errors and 0 new warnings"),
        "{out}{err}"
    );
    assert!(!out.contains("SD625"), "{out}{err}");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert_eq!(lines(&out, "SD625").len(), 1, "{out}");
    assert!(out.contains("3 requirement(s) have a full"), "{out}");
}

#[test]
fn a_moved_draft_document_keeps_its_sd625_and_it_is_not_new() {
    for rules in ["", "SD625 = \"error\"\n"] {
        let r = repo("standard", rules, "draft", FULL);
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "feature"]);
        let (code, out, err) = r.run(&["mv", "requirements/valves", "docs/requirements/taps.md"]);
        assert_eq!(code, 0, "{out}{err}");
        r.commit("move");
        let (code, out, err) = r.run(&["check", "--base", "main"]);
        assert!(
            out.contains("0 new errors and 0 new warnings"),
            "{rules}: {out}{err}"
        );
        assert_eq!(code, 0, "{rules}: {out}{err}");
        // The warning is still there for the whole tree, under the new id.
        let (_, out, _) = r.run(&["check", "--all"]);
        assert_eq!(lines(&out, "SD625").len(), 1, "{out}");
        assert!(out.contains("docs/requirements/taps.md:"), "{out}");
    }
}

// The note of `finish`

const INTENT: &str = "---\nstatus: accepted\nclass: higher-risk\n---\n# Dose\n\n## Intent\n\nThe dose is too high.\n";
const PLAN: &str = "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/dose.py`\n- `tests/test_valves.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n";

/// The base commit holds the document `valves` (status `status`), the change
/// `dose` with the delta `delta`, and the tests `tests`. The branch is `feature`.
fn change(profile: &str, status: &str, delta: &str, tests: &str) -> Repo {
    let r = Repo::with_config(&config(profile, ""));
    r.write(
        "docs/requirements/valves.md",
        &VALVES.replace("{status}", status),
    );
    r.write(
        "docs/requirements/pumps.md",
        &PUMPS.replace("{status}", "draft"),
    );
    r.write("src/dose.py", "x = 1\n");
    r.write("tests/test_valves.py", tests);
    r.write(&format!("{FOLDER}/intent.md"), INTENT);
    r.write(&format!("{FOLDER}/plan.md"), PLAN);
    r.write(
        &format!("{FOLDER}/spec.md"),
        &format!("---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n{delta}\n"),
    );
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r
}

const ADD_2: &str = "- ADD requirements/valves#purge: The controller SHALL purge the line.\n- ADD requirements/valves#vent: The controller SHALL vent the line.";
const TAGS_2: &str = "# covers: requirements/valves#purge\n# covers: requirements/valves#vent\n";

#[test]
fn finish_names_a_draft_document_that_got_add_lines_and_changes_no_status() {
    let r = change("standard", "draft", ADD_2, TAGS_2);
    for dry in [true, false] {
        let args: Vec<&str> = if dry {
            vec!["finish", "dose", "--dry-run"]
        } else {
            vec!["finish", "dose"]
        };
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 0, "{out}{err}");
        let notes: Vec<&str> = err.lines().filter(|l| l.contains("SD625")).collect();
        assert_eq!(notes.len(), 1, "dry {dry}: {err}");
        for part in [
            "note: ",
            "`requirements/valves` (2 added)",
            "`finish` does not change a status",
            "Set `status: active`",
            "SD608 then reports each requirement that has no test",
        ] {
            assert!(notes[0].contains(part), "dry {dry}: {err}");
        }
        assert!(!out.contains("SD625"), "{out}");
    }
    assert!(
        r.read("docs/requirements/valves.md")
            .contains("status: draft")
    );
}

#[test]
fn finish_gives_no_note_for_an_active_document_or_a_new_document() {
    // An active document.
    let r = change("standard", "active", ADD_2, TAGS_2);
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!err.contains("SD625"), "{err}");
    // A new document: `finish` creates it with the status `active`.
    let add = "- ADD requirements/seals#seat: The controller SHALL seat the seal.";
    let r = change(
        "standard",
        "draft",
        add,
        "# covers: requirements/seals#seat\n",
    );
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!err.contains("SD625"), "{err}");
}

#[test]
fn finish_gives_no_note_in_lite_or_with_sd625_off() {
    for (profile, rules) in [("lite", ""), ("standard", "SD625 = \"off\"\n")] {
        let r = change(profile, "draft", ADD_2, TAGS_2);
        if !rules.is_empty() {
            let text = r.read("spec-dna.toml");
            r.write(
                "spec-dna.toml",
                &text.replace("[rules]\n", &format!("[rules]\n{rules}")),
            );
            r.commit("rule");
        }
        let (code, out, err) = r.run(&["finish", "dose"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        assert!(!err.contains("SD625"), "{profile}: {err}");
    }
}

#[test]
fn finish_names_each_draft_document_in_one_note() {
    let delta =
        format!("{ADD_2}\n- ADD requirements/pumps#stop: The controller SHALL stop the pump.");
    let tags = format!("{TAGS_2}# covers: requirements/pumps#stop\n");
    let r = change("standard", "draft", &delta, &tags);
    let (code, out, err) = r.run(&["finish", "dose", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    let notes: Vec<&str> = err.lines().filter(|l| l.contains("SD625")).collect();
    assert_eq!(notes.len(), 1, "{err}");
    assert!(
        notes[0].contains("`requirements/pumps` (1 added), `requirements/valves` (2 added)"),
        "{err}"
    );
}

#[test]
fn the_result_of_finish_gives_sd625_in_check() {
    let r = change("standard", "draft", ADD_2, TAGS_2);
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 0, "{out}{err}");
    let found = lines(&out, "SD625");
    assert_eq!(found.len(), 1, "{out}{err}");
    assert!(found[0].contains("2 requirement(s) have a full"), "{out}");
}

// `status`

#[test]
fn status_names_each_draft_document_and_keeps_the_old_line_and_keys() {
    let r = repo("standard", "", "draft", FULL);
    r.write(
        "docs/requirements/pumps.md",
        &PUMPS.replace("{status}", "draft"),
    );
    r.write(
        "tests/test_pumps.py",
        "# covers: requirements/pumps#start\ndef test_starts():\n    assert True\n",
    );
    r.commit("pumps");
    let (code, out, err) = r.run(&["status"]);
    assert_eq!(code, 0, "{out}{err}");
    let all: Vec<&str> = out.lines().collect();
    let at = all
        .iter()
        .position(|l| *l == "drafts: 3 covered requirement(s) in draft documents")
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        all[at + 1].starts_with("draft document requirements/pumps: 1 covered requirement(s); "),
        "{out}"
    );
    assert!(
        all[at + 2].starts_with("draft document requirements/valves: 2 covered requirement(s); "),
        "{out}"
    );
    assert_eq!(all.len(), at + 3, "{out}");
    let (_, out, _) = r.run(&["status", "--json"]);
    assert!(
        out.trim_end().ends_with(
            ",\"draft_documents\":[{\"id\":\"requirements/pumps\",\"covered\":1},{\"id\":\"requirements/valves\",\"covered\":2}],\"draft_covered\":3}"
        ),
        "{out}"
    );
}

#[test]
fn status_names_no_document_where_it_gave_no_drafts_line() {
    for (profile, status) in [("standard", "active"), ("lite", "draft")] {
        let r = repo(profile, "", status, FULL);
        let (_, out, err) = r.run(&["status"]);
        assert!(!out.contains("draft document"), "{profile}: {out}{err}");
        let (_, out, _) = r.run(&["status", "--json"]);
        assert!(!out.contains("draft_documents"), "{profile}: {out}");
    }
}
