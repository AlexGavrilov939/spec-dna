//! Integration tests of the checks of a finished change and of staleness (step
//! 3, slice S5): SD915, SD916, SD920 (a decision that is not `accepted`), SD914
//! by touch and SD911.
//!
//! Each fixture has a `main` branch with the base commit, a
//! `refs/remotes/origin/HEAD` that names it, and a `feature` branch. The base
//! commit holds the folder of the change `dose`. A test acts as the pull
//! request of the feature branch: it edits the truth, and it deletes the folder.

mod common;

use common::*;
use std::process::Command;

const VALVES: &str = "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **close**: The controller SHALL close the valve in 5 seconds.\n- **open**: The controller SHALL open the valve in 5 seconds.\n";
const DECISION: &str =
    "---\nstatus: {status}\n---\n# Use a timer\n\n## Decision Outcome\n\nUse a timer.\n";
const COVERS: &str = "# covers: requirements/valves#close\n";

const FOLDER: &str = "docs/intent/dose";
const SPEC: &str = "docs/intent/dose/spec.md";
const INTENT: &str = "docs/intent/dose/intent.md";
const CLOSE_4: &str = "The controller SHALL close the valve in 4 seconds.";

fn config(profile: &str, rules: &str) -> String {
    format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\n\n[rules]\nSD608 = \"off\"\n{rules}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.decisions]\ntypes = [\"decision\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\nstale-days = 14\n"
    )
}

fn intent(status: &str, class: &str) -> String {
    format!(
        "---\nstatus: {status}\nclass: {class}\n---\n# Dose\n\n## Intent\n\nThe dose is too high.\n"
    )
}

fn plan(files: &[&str]) -> String {
    let items: Vec<String> = files.iter().map(|f| format!("- `{f}`")).collect();
    plan_of(&items.join("\n"), "- Edit the code.")
}

/// A plan with the given text of `Files` and `Order`.
fn plan_of(files: &str, order: &str) -> String {
    format!(
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n{files}\n\n## Order\n\n{order}\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n"
    )
}

/// What the base commit holds for the change `dose`.
struct Fx<'a> {
    profile: &'a str,
    rules: &'a str,
    /// The status of the intent.
    status: &'a str,
    /// The delta lines of the spec. `{close}` and `{open}` stand for the hash
    /// of the requirement. No line and no decision: no spec.
    delta: &'a [&'a str],
    /// The `[[id]]` items of `Decisions` of the spec.
    decisions: &'a [&'a str],
    /// The status of the decision `decisions/timer`, or `None` for no document.
    decision_doc: Option<&'a str>,
    files: &'a [&'a str],
    /// The text of `Order` of the plan, or `None` for an item that is no task.
    order: Option<&'a str>,
    /// The text of `Files` of the plan, in place of the list of `files`.
    files_text: Option<&'a str>,
    /// `approval = "branch"` in place of the default.
    branch: bool,
}

impl Default for Fx<'_> {
    fn default() -> Self {
        Fx {
            profile: "standard",
            rules: "",
            status: "accepted",
            delta: &[],
            decisions: &[],
            decision_doc: None,
            files: &["src/dose.py"],
            order: None,
            files_text: None,
            branch: false,
        }
    }
}

fn hash(r: &Repo, id: &str) -> String {
    let (code, out, err) = r.run(&["show", id, "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    let rest = out.split("\"hash\":\"").nth(1).expect("a hash");
    rest.split('"').next().unwrap().to_string()
}

impl Fx<'_> {
    /// The base commit on `main`, `origin/HEAD` on it, and the branch
    /// `feature`.
    fn start(&self) -> Repo {
        let mut text = config(self.profile, self.rules);
        if self.branch {
            text = text.replacen(
                "gate = \"block\"\n",
                "gate = \"block\"\napproval = \"branch\"\napprovers = [\"owner@example.org\"]\n",
                1,
            );
        }
        let r = Repo::with_config(&text);
        r.write("docs/requirements/valves.md", VALVES);
        r.write("src/dose.py", "x = 1\n");
        r.write("tests/test_other.py", "# nothing\n");
        if let Some(s) = self.decision_doc {
            r.write("docs/decisions/timer.md", &DECISION.replace("{status}", s));
        }
        let close = hash(&r, "requirements/valves#close");
        let open = hash(&r, "requirements/valves#open");
        let class = if self.delta.is_empty() && self.decisions.is_empty() {
            "routine"
        } else {
            "higher-risk"
        };
        r.write(INTENT, &intent(self.status, class));
        let listed: Vec<String> = self
            .files
            .iter()
            .copied()
            .chain(["tests/test_valves.py"])
            .map(|f| format!("- `{f}`"))
            .collect();
        r.write(
            "docs/intent/dose/plan.md",
            &plan_of(
                &self.files_text.map_or(listed.join("\n"), str::to_string),
                self.order.unwrap_or("- Edit the code."),
            ),
        );
        if !self.delta.is_empty() || !self.decisions.is_empty() {
            let mut body = String::new();
            if !self.delta.is_empty() {
                body.push_str("## Delta\n\n");
                for l in self.delta {
                    body.push_str(&format!(
                        "{}\n",
                        l.replace("{close}", &close).replace("{open}", &open)
                    ));
                }
            }
            if !self.decisions.is_empty() {
                body.push_str("\n## Decisions\n\n");
                for d in self.decisions {
                    body.push_str(&format!("- [[{d}]]\n"));
                }
            }
            r.write(
                SPEC,
                &format!("---\nstatus: approved\n---\n# Spec\n\n{body}"),
            );
        }
        r.commit_base_of_0_7_1("base");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "feature"]);
        r
    }
}

fn valves_with(close: &str) -> String {
    VALVES.replace("The controller SHALL close the valve in 5 seconds.", close)
}

/// The pull request of `finish`: it deletes the folder of the change.
fn finish(r: &Repo) {
    std::fs::remove_dir_all(r.dir.join(FOLDER)).unwrap();
    r.commit("finish");
}

fn check(r: &Repo) -> (i32, String) {
    let (code, out, _) = r.run(&["check"]);
    (code, out)
}

fn lines<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines()
        .filter(|l| {
            l.contains(&format!(": error {code} ")) || l.contains(&format!(": warning {code} "))
        })
        .collect()
}

fn has(out: &str, code: &str) -> bool {
    !lines(out, code).is_empty()
}

/// The 3 codes of a finished change.
fn finished_codes(out: &str) -> Vec<&str> {
    ["SD915", "SD916", "SD920"]
        .into_iter()
        .filter(|c| has(out, c))
        .collect()
}

const CHANGE_CLOSE: &str = "- CHANGE requirements/valves#close@{close}: The controller SHALL close the valve in 4 seconds.";

// SD915: a delta that the head does not apply

#[test]
fn a_finished_delta_change_gives_none_of_the_codes() {
    let r = Fx {
        delta: &[CHANGE_CLOSE],
        ..Fx::default()
    }
    .start();
    r.write("docs/requirements/valves.md", &valves_with(CLOSE_4));
    r.write("tests/test_valves.py", COVERS);
    finish(&r);
    let (code, out) = check(&r);
    assert!(finished_codes(&out).is_empty(), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_delta_that_the_head_does_not_apply_gives_sd915() {
    let r = Fx {
        delta: &[CHANGE_CLOSE],
        ..Fx::default()
    }
    .start();
    // The head has another text than the line.
    r.write(
        "docs/requirements/valves.md",
        &valves_with("The controller SHALL close the valve in 3 seconds."),
    );
    finish(&r);
    let (code, out) = check(&r);
    let found = lines(&out, "SD915");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].starts_with(&format!("{SPEC}:")) && found[0].contains(": error SD915 "),
        "{out}"
    );
    assert!(
        found[0].contains("`requirements/valves#close`") && found[0].contains("`accepted`"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
    // The target of the diagnostic is the target of the line.
    let (_, json, _) = r.run(&["check", "--json"]);
    assert!(
        json.contains("\"code\":\"SD915\"")
            && json.contains("\"target\":\"requirements/valves#close\""),
        "{json}"
    );
}

#[test]
fn a_correction_in_the_finish_pull_request_has_no_effect() {
    // The pull request edits the line of the spec to the text that it writes,
    // and then it deletes the folder. The check reads the line of the base.
    let r = Fx {
        delta: &[CHANGE_CLOSE],
        ..Fx::default()
    }
    .start();
    let three = "The controller SHALL close the valve in 3 seconds.";
    r.write("docs/requirements/valves.md", &valves_with(three));
    let text = r.read(SPEC).replace(CLOSE_4, three);
    r.write(SPEC, &text);
    r.commit("correct the line");
    finish(&r);
    let (code, out) = check(&r);
    assert_eq!(lines(&out, "SD915").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_remove_line_needs_the_key_to_be_absent() {
    let remove = "- REMOVE requirements/valves#open@{open}";
    let r = Fx {
        delta: &[remove],
        ..Fx::default()
    }
    .start();
    finish(&r);
    let (code, out) = check(&r);
    let found = lines(&out, "SD915");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("`requirements/valves#open`"), "{out}");
    assert_eq!(code, 1, "{out}");
    // The head does not have the key: the line is applied.
    let r = Fx {
        delta: &[remove],
        ..Fx::default()
    }
    .start();
    let gone = VALVES.replace(
        "- **open**: The controller SHALL open the valve in 5 seconds.\n",
        "",
    );
    r.write("docs/requirements/valves.md", &gone);
    finish(&r);
    let (code, out) = check(&r);
    assert!(finished_codes(&out).is_empty(), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn an_add_line_needs_the_text_in_the_head() {
    let add = "- ADD requirements/valves#flush: The controller SHALL flush the line.";
    let r = Fx {
        delta: &[add],
        ..Fx::default()
    }
    .start();
    finish(&r);
    let (_, out) = check(&r);
    assert_eq!(lines(&out, "SD915").len(), 1, "{out}");
    let r = Fx {
        delta: &[add],
        ..Fx::default()
    }
    .start();
    r.write(
        "docs/requirements/valves.md",
        &format!("{VALVES}- **flush**: The controller SHALL flush the line.\n"),
    );
    r.write(
        "tests/test_valves.py",
        "# covers: requirements/valves#flush\n",
    );
    finish(&r);
    let (code, out) = check(&r);
    assert!(finished_codes(&out).is_empty(), "{out}");
    assert_eq!(code, 0, "{out}");
}

// SD915: a change with no delta

#[test]
fn a_routine_change_needs_a_changed_files_path_or_a_changed_hash() {
    // The test deletes the folder, and nothing else changes.
    let r = Fx::default().start();
    finish(&r);
    let (code, out) = check(&r);
    let found = lines(&out, "SD915");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].starts_with(&format!("{INTENT}:1: error SD915 "))
            && found[0].contains("no `Files` path and no requirement hash"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
    // A path of `Files` changes.
    let r = Fx::default().start();
    r.write("src/dose.py", "x = 2\n");
    finish(&r);
    let (code, out) = check(&r);
    assert!(finished_codes(&out).is_empty(), "{out}");
    assert_eq!(code, 0, "{out}");
    // A path outside `Files` does not count.
    let r = Fx::default().start();
    r.write("src/other.py", "y = 2\n");
    finish(&r);
    let (_, out) = check(&r);
    assert_eq!(lines(&out, "SD915").len(), 1, "{out}");
    // A requirement hash changes, and `Files` does not list the document.
    let r = Fx::default().start();
    // The test file is in `Files`, so the fixture does not write it here: the
    // hash is the only change.
    r.write("docs/requirements/valves.md", &valves_with(CLOSE_4));
    finish(&r);
    let (_, out) = check(&r);
    assert!(!has(&out, "SD915"), "{out}");
}

// SD915: a change with no delta and a plan with tasks (D87)

const DONE: &str = "- [x] t1: Edit the code. Files: `src/dose.py`.\n- [x] t2: Run the tests.";
const OPEN: &str = "- [x] t1: Edit the code. Files: `src/dose.py`.\n- [ ] t2: Run the tests.";

#[test]
fn a_routine_change_finishes_in_a_pull_request_of_its_own() {
    // The code merged before: the pull request of `finish` deletes the folder
    // only, and each task of the plan is ticked.
    let r = Fx {
        order: Some(DONE),
        ..Fx::default()
    }
    .start();
    finish(&r);
    let (code, out) = check(&r);
    assert!(!has(&out, "SD915"), "{out}");
    assert_eq!(code, 0, "{out}");
    // A task that names `spec-dna finish <slug>` closes with `finish`, so it
    // is no open task.
    let r = Fx {
        order: Some("- [x] t1: Edit the code.\n- [ ] t2: Run `spec-dna finish dose`."),
        ..Fx::default()
    }
    .start();
    finish(&r);
    let (_, out) = check(&r);
    assert!(!has(&out, "SD915"), "{out}");
}

#[test]
fn a_plan_that_states_no_files_finishes() {
    let r = Fx {
        files_text: Some("- None: this change is research."),
        order: Some("- [x] t1: Write the notes."),
        ..Fx::default()
    }
    .start();
    finish(&r);
    let (code, out) = check(&r);
    assert!(!has(&out, "SD915"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn an_open_task_with_no_edit_gives_sd915_with_the_ids() {
    let r = Fx {
        order: Some(OPEN),
        ..Fx::default()
    }
    .start();
    finish(&r);
    let (code, out) = check(&r);
    let found = lines(&out, "SD915");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("its plan has 1 open task(s) (t2)")
            && found[0].contains("`Skip: <reason>`")
            && found[0].contains("`spec-dna finish dose`"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
}

#[test]
fn an_open_task_with_an_edit_of_files_gives_sd915() {
    let r = Fx {
        order: Some(OPEN),
        ..Fx::default()
    }
    .start();
    r.write("src/dose.py", "x = 2\n");
    finish(&r);
    let (code, out) = check(&r);
    let found = lines(&out, "SD915");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("its plan has 1 open task(s) (t2)"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_person_task_ticked_in_the_branch_counts() {
    let base = "- [x] t1: Edit the code. Files: `src/dose.py`.\n- [ ] t2: Review by the owner. By: the owner.";
    let ticked = base.replace("- [ ] t2", "- [x] t2");
    let r = Fx {
        order: Some(base),
        ..Fx::default()
    }
    .start();
    // The person ticks the task in a commit of the branch.
    r.write(
        "docs/intent/dose/plan.md",
        &plan_of("- `src/dose.py`\n- `tests/test_valves.py`", &ticked),
    );
    r.commit("tick the review");
    finish(&r);
    let (code, out) = check(&r);
    assert!(!has(&out, "SD915"), "{out}");
    assert_eq!(code, 0, "{out}");
}

// A close and a finish in one pull request

#[test]
fn a_close_and_a_finish_in_one_pull_request_give_sd915() {
    // The base status is `accepted`. The pull request sets `closed` and then
    // deletes the folder, so the base status does not count as `closed`.
    for (name, fx) in [
        (
            "delta",
            Fx {
                delta: &[CHANGE_CLOSE],
                ..Fx::default()
            },
        ),
        ("routine", Fx::default()),
    ] {
        let r = fx.start();
        let class = if name == "delta" {
            "higher-risk"
        } else {
            "routine"
        };
        r.write(INTENT, &intent("closed", class));
        r.commit("close");
        finish(&r);
        let (code, out) = check(&r);
        let found = lines(&out, "SD915");
        assert_eq!(found.len(), 1, "{name}: {out}");
        assert!(found[0].contains("its base status is `accepted`"), "{out}");
        assert_eq!(code, 1, "{name}: {out}");
    }
}

#[test]
fn the_deletion_of_a_closed_change_gives_none_of_the_codes() {
    // The base status is `closed`, so the change is dropped, not finished.
    for fx in [
        Fx {
            status: "closed",
            delta: &[CHANGE_CLOSE],
            decisions: &["decisions/timer", "decisions/none"],
            decision_doc: Some("proposed"),
            ..Fx::default()
        },
        Fx {
            status: "closed",
            ..Fx::default()
        },
    ] {
        let r = fx.start();
        finish(&r);
        let (code, out) = check(&r);
        assert!(finished_codes(&out).is_empty(), "{out}");
        assert_eq!(code, 0, "{out}");
    }
}

#[test]
fn the_codes_follow_the_profile() {
    for (profile, word, exit) in [
        ("lite", "warning", 0),
        ("standard", "error", 1),
        ("strict", "error", 1),
    ] {
        let r = Fx {
            profile,
            delta: &[CHANGE_CLOSE],
            decisions: &["decisions/timer"],
            decision_doc: Some("proposed"),
            ..Fx::default()
        }
        .start();
        r.write("docs/requirements/valves.md", &valves_with(CLOSE_4));
        finish(&r);
        let (code, out) = check(&r);
        for c in ["SD915", "SD916", "SD920"] {
            let found = lines(&out, c);
            let applied = c == "SD915";
            // The line is applied, so SD915 stays silent.
            assert_eq!(found.len(), usize::from(!applied), "{profile} {c}: {out}");
            if !applied {
                assert!(
                    found[0].contains(&format!(": {word} {c} ")),
                    "{profile}: {out}"
                );
            }
        }
        assert_eq!(code, exit, "{profile}: {out}");
    }
}

// SD916

#[test]
fn a_requirement_that_the_delta_changes_needs_evidence() {
    let fx = || Fx {
        delta: &[CHANGE_CLOSE],
        ..Fx::default()
    };
    // No tag and no marker.
    let r = fx().start();
    r.write("docs/requirements/valves.md", &valves_with(CLOSE_4));
    finish(&r);
    let (code, out) = check(&r);
    let found = lines(&out, "SD916");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].starts_with("docs/requirements/valves.md:") && found[0].contains(": error SD916 "),
        "{out}"
    );
    assert!(!has(&out, "SD915"), "{out}");
    assert_eq!(code, 1, "{out}");
    // A `covers:` tag.
    let r = fx().start();
    r.write("docs/requirements/valves.md", &valves_with(CLOSE_4));
    r.write("tests/test_valves.py", COVERS);
    finish(&r);
    let (_, out) = check(&r);
    assert!(!has(&out, "SD916"), "{out}");
    // A `verified-by` marker.
    let r = fx().start();
    r.write(
        "docs/requirements/valves.md",
        &valves_with(&format!(
            "{CLOSE_4} <!-- verified-by: tests/test_other.py -->"
        )),
    );
    finish(&r);
    let (code, out) = check(&r);
    assert!(finished_codes(&out).is_empty(), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_partial_tag_alone_gives_sd916_and_stops_finish() {
    let partial = "# covers: partial requirements/valves#close\n";
    let fx = || Fx {
        delta: &[CHANGE_CLOSE],
        ..Fx::default()
    };
    // `check` on the result of `finish`.
    let r = fx().start();
    r.write("docs/requirements/valves.md", &valves_with(CLOSE_4));
    r.write("tests/test_valves.py", partial);
    finish(&r);
    let (code, out) = check(&r);
    let found = lines(&out, "SD916");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("adds or changes the requirement `requirements/valves#close`, and only a partial `covers:` tag names it (tests/test_valves.py:1); add a test that covers all of it"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
    // The command stops at step 5 and writes nothing.
    let r = fx().start();
    r.write("tests/test_valves.py", partial);
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("step 5"), "{err}");
    assert!(
        out.contains("only a partial `covers:` tag names it"),
        "{out}"
    );
    assert!(r.dir.join(FOLDER).exists());
    // A full tag next to the partial tag is evidence.
    r.write("tests/test_full.py", COVERS);
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_requirement_that_a_routine_change_edits_needs_evidence() {
    let r = Fx::default().start();
    r.write("docs/requirements/valves.md", &valves_with(CLOSE_4));
    finish(&r);
    let (_, out) = check(&r);
    let found = lines(&out, "SD916");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("`requirements/valves#close`"), "{out}");
    // The requirement `open` did not change, so it needs nothing.
    assert!(!found[0].contains("valves#open"), "{out}");
    r.write("tests/test_valves.py", COVERS);
    r.commit("tag");
    let (_, out) = check(&r);
    assert!(!has(&out, "SD916"), "{out}");
}

#[test]
fn sd916_reads_the_tags_when_sd105_and_sd608_are_off() {
    let r = Fx {
        rules: "SD105 = \"off\"\n",
        delta: &[CHANGE_CLOSE],
        ..Fx::default()
    }
    .start();
    r.write("docs/requirements/valves.md", &valves_with(CLOSE_4));
    r.write("tests/test_valves.py", COVERS);
    finish(&r);
    let (_, out) = check(&r);
    assert!(!has(&out, "SD916"), "{out}");
}

// SD920

#[test]
fn a_decision_that_is_not_accepted_gives_sd920() {
    for (doc, why) in [
        (Some("proposed"), Some("is `proposed`")),
        (Some("accepted"), None),
        (None, Some("names no document")),
    ] {
        let r = Fx {
            decisions: &["decisions/timer"],
            decision_doc: doc,
            ..Fx::default()
        }
        .start();
        r.write("src/dose.py", "x = 2\n");
        finish(&r);
        let (code, out) = check(&r);
        let found = lines(&out, "SD920");
        match why {
            Some(w) => {
                assert_eq!(found.len(), 1, "{doc:?}: {out}");
                assert!(
                    found[0].starts_with(&format!("{SPEC}:"))
                        && found[0].contains(": error SD920 ")
                        && found[0].contains(w),
                    "{doc:?}: {out}"
                );
                assert_eq!(code, 1, "{doc:?}: {out}");
            }
            None => {
                assert!(found.is_empty(), "{doc:?}: {out}");
                assert_eq!(code, 0, "{doc:?}: {out}");
            }
        }
    }
}

// SD914 by touch

fn bad_line(doc: &str) -> String {
    format!(
        "---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- CHANGE {doc}#close@0123456789abcdef: Text.\n"
    )
}

#[test]
fn sd914_is_an_error_for_a_spec_that_the_diff_touches_and_a_warning_for_another() {
    let build = |origin: bool| {
        let r = Repo::with_config(&config("standard", ""));
        r.write("docs/requirements/valves.md", VALVES);
        r.write(
            "docs/requirements/pumps.md",
            &VALVES.replace("Valves", "Pumps"),
        );
        for (slug, doc) in [
            ("dose", "requirements/valves"),
            ("flow", "requirements/pumps"),
        ] {
            r.write(
                &format!("docs/intent/{slug}/intent.md"),
                &intent("accepted", "routine"),
            );
            r.write(&format!("docs/intent/{slug}/spec.md"), &bad_line(doc));
        }
        r.commit_base_of_0_7_1("base");
        if origin {
            origin_head(&r.dir, "main");
        }
        r.git(&["checkout", "-q", "-b", "feature"]);
        r.write(
            SPEC,
            &format!("{}\nA note.\n", bad_line("requirements/valves")),
        );
        r.commit("touch dose");
        r
    };
    let r = build(true);
    let (code, out, _) = r.run(&["check", "--all"]);
    let found = lines(&out, "SD914");
    assert_eq!(found.len(), 2, "{out}");
    let word = |path: &str| {
        let l = found.iter().find(|l| l.contains(path)).expect("a line");
        l.contains(": error SD914 ")
    };
    assert!(word("docs/intent/dose/spec.md"), "{out}");
    assert!(!word("docs/intent/flow/spec.md"), "{out}");
    assert_eq!(code, 1, "{out}");
    // With no lifecycle base, no spec is touched.
    let r = build(false);
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(lines(&out, "SD914").len(), 2, "{out}");
    assert!(!out.contains(": error SD914 "), "{out}");
    assert_eq!(code, 0, "{out}");
}

// SD911

const D1: &str = "2001-01-01T00:00:00+00:00";
const D2: &str = "2001-03-01T00:00:00+00:00";

/// A repository with an `accepted` change. The base commit is at `D1`, and a
/// commit that touches nothing of the change is at `late`. `origin/HEAD` names
/// the last commit.
fn dated(late: &str) -> Repo {
    let r = Repo::with_config(&config("standard", ""));
    r.write("docs/requirements/valves.md", VALVES);
    r.write("src/dose.py", "x = 1\n");
    r.write(INTENT, &intent("accepted", "routine"));
    r.write("docs/intent/dose/plan.md", &plan(&["src/dose.py"]));
    r.commit_at("base", D1);
    r.write("README.md", "Read me.\n");
    r.commit_at("later", late);
    origin_head(&r.dir, "main");
    r
}

#[test]
fn a_change_without_a_commit_for_stale_days_is_stale() {
    let r = dated(D2);
    // `check` shows a state code only with `--all`.
    let (code, out, _) = r.run(&["check"]);
    assert!(!has(&out, "SD911"), "{out}");
    assert_eq!(code, 0, "{out}");
    let (code, out, _) = r.run(&["check", "--all"]);
    let found = lines(&out, "SD911");
    assert_eq!(found.len(), 1, "{out}");
    assert_eq!(code, 0, "a warning does not fail the check: {out}");
    assert!(
        found[0].starts_with(&format!("{INTENT}:1: warning SD911 "))
            && found[0].contains("59 days"),
        "{out}"
    );
    // The check reads the dates of the commits, so the age is the age at the
    // base commit. 9 days are fewer than 14.
    let r = dated("2001-01-10T00:00:00+00:00");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(!has(&out, "SD911"), "{out}");
    // 15 days are more than 14.
    let r = dated("2001-01-16T00:00:00+00:00");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(has(&out, "SD911"), "{out}");
    let (_, json, _) = r.run(&["check", "--all", "--json"]);
    assert!(
        json.contains("\"code\":\"SD911\"") && json.contains("\"new\":false"),
        "{json}"
    );
}

#[test]
fn a_commit_to_a_files_path_keeps_the_change_alive() {
    let r = dated(D2);
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write("src/dose.py", "x = 2\n");
    r.commit_at("code", "2001-02-25T00:00:00+00:00");
    // The merge base is the commit at `D2`, and the code is 4 days older.
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(!has(&out, "SD911"), "{out}");
    // A path outside `Files` does not.
    let r = dated(D2);
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write("src/other.py", "y = 2\n");
    r.commit_at("other", "2001-02-25T00:00:00+00:00");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(has(&out, "SD911"), "{out}");
}

#[test]
fn sd911_is_off_in_lite_and_follows_a_rule() {
    let r = dated(D2);
    let cfg = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &cfg.replace("profile = \"standard\"", "profile = \"lite\""),
    );
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(!has(&out, "SD911"), "{out}");
    // A rule makes it an error.
    r.write(
        "spec-dna.toml",
        &cfg.replace("SD608 = \"off\"", "SD608 = \"off\"\nSD911 = \"error\""),
    );
    let (code, out, _) = r.run(&["check", "--all"]);
    assert!(lines(&out, "SD911")[0].contains(": error SD911 "), "{out}");
    assert_eq!(code, 1, "{out}");
    // The change of the configuration is not committed yet: it raises SD911, so
    // the finding is new (ADR 0001, the amendment of 2026-11-30).
    let (code, out, _) = r.run(&["check"]);
    assert!(has(&out, "SD911"), "{out}");
    assert_eq!(code, 1, "{out}");
    // With the rule in the base, SD911 is a state code again. It is never new,
    // so only `--all` fails.
    r.commit("chore: turn SD911 into an error");
    let (code, out, _) = r.run(&["check"]);
    assert!(!has(&out, "SD911"), "{out}");
    assert_eq!(code, 0, "{out}");
    let (code, _, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 1);
}

#[test]
fn a_depth_1_clone_gives_no_sd911_where_the_full_clone_gives_it() {
    let src = dated(D2);
    let url = format!(
        "file://{}",
        std::fs::canonicalize(&src.dir).unwrap().display()
    );
    // The full clone has both commits.
    let full = Repo::empty();
    git(&src.dir, &["clone", "-q", &url, full.dir.to_str().unwrap()]);
    let (_, out, _) = full.run(&["check", "--all"]);
    assert_eq!(lines(&out, "SD911").len(), 1, "{out}");
    // The depth-1 clone has the last commit only. Each file of the change
    // shows as added there, so the clone cannot tell how old the change is.
    let shallow = Repo::empty();
    shallow_clone(&src.dir, &shallow.dir, 1);
    assert_eq!(
        shallow.git_out(&["rev-parse", "--is-shallow-repository"]),
        "true"
    );
    let (code, out, _) = shallow.run(&["check", "--all"]);
    assert!(!has(&out, "SD911"), "{out}");
    assert_eq!(code, 0, "{out}");
    // The clone has a lifecycle base, so the silence is not a missing base.
    let (_, json, _) = shallow.run(&["check", "--all", "--json"]);
    assert!(!json.contains("\"change_base\":null"), "{json}");
    assert!(json.contains("\"change_base\":\""), "{json}");
}

/// `check --all` in a given time zone.
fn check_in_zone(r: &Repo, zone: &str) -> (i32, String, String) {
    let out = Command::new(BIN)
        .args(["check", "--all"])
        .current_dir(&r.dir)
        .env("TZ", zone)
        .output()
        .expect("binary runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn sd911_reads_the_dates_of_the_commits_and_not_the_clock_or_the_time_zone() {
    // The commits are from 2001. A check that reads the clock would find
    // 25 years, in any case. The result is the same in 2 time zones.
    let stale = dated(D2);
    let near = dated("2001-01-10T00:00:00+00:00");
    for zone in ["Pacific/Auckland", "America/Los_Angeles"] {
        let (_, out, _) = check_in_zone(&stale, zone);
        let found = lines(&out, "SD911");
        assert_eq!(found.len(), 1, "{zone}: {out}");
        assert!(found[0].contains("59 days"), "{zone}: {out}");
        let (_, out, _) = check_in_zone(&near, zone);
        assert!(!has(&out, "SD911"), "{zone}: {out}");
    }
    // A date that is near a day change in a time zone gives the same count.
    let edge = dated("2001-03-01T23:59:59-11:00");
    let a = check_in_zone(&edge, "Pacific/Auckland");
    let b = check_in_zone(&edge, "America/Los_Angeles");
    assert_eq!(a, b);
    assert!(lines(&a.1, "SD911")[0].contains("60 days"), "{}", a.1);
}

#[test]
fn sd911_is_silent_with_no_merge_base() {
    // `--base solo` names an unrelated history, so the command uses the tip
    // for the gate, and it has no lifecycle base.
    let r = dated(D2);
    r.git(&["checkout", "-q", "--orphan", "solo"]);
    r.git(&["rm", "-rfq", "."]);
    r.write("solo.txt", "solo\n");
    r.commit_at("solo", D1);
    r.git(&["checkout", "-q", "main"]);
    let (_, out, err) = r.run(&["check", "--all", "--base", "solo"]);
    assert!(!has(&out, "SD911"), "{out}");
    assert!(err.contains("no base for the change checks"), "{err}");
    // With no base at all, it is silent too.
    r.git(&["update-ref", "-d", "refs/remotes/origin/main"]);
    let (_, out, err) = r.run(&["check", "--all"]);
    assert!(!has(&out, "SD911"), "{out}");
    assert!(err.contains("no base for the change checks"), "{err}");
}

#[test]
fn a_closed_or_draft_change_is_never_stale() {
    for status in ["draft", "closed"] {
        let r = dated(D2);
        r.write(INTENT, &intent(status, "routine"));
        r.commit_at("status", D1);
        let (_, out, _) = r.run(&["check", "--all"]);
        assert!(!has(&out, "SD911"), "{status}: {out}");
    }
}

// A dead link in the locked text of an accepted decision

const LINKED: &str = "---\nstatus: accepted\n---\n# Use a timer\n\n## Decision Outcome\n\nUse a timer, as [the intent](../intent/dose/intent.md) says.\n";
const TIMER: &str = "docs/decisions/timer.md";
const POINTER: &str = "the change `dose` (`spec-dna log` names its commit)";

fn info_lines(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.contains(": info: ")).collect()
}

/// The date of the last commit in UTC, as `log` prints it.
fn commit_date(r: &Repo) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(&r.dir)
        .args(["log", "-1", "--format=%cd", "--date=format-local:%Y-%m-%d"])
        .env("TZ", "UTC")
        .output()
        .expect("git runs");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A decision that links the intent `dose` in its locked text, in a commit.
fn linked() -> Repo {
    let r = Fx::default().start();
    r.git(&["checkout", "-q", "main"]);
    r.write(TIMER, LINKED);
    r.commit("decision");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-B", "feature", "main"]);
    r
}

#[test]
fn check_all_names_a_dead_link_in_locked_text_after_finish() {
    let r = linked();
    // The intent exists: SD611 warns, and there is no info line.
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(has(&out, "SD611"), "{out}");
    assert!(info_lines(&out).is_empty(), "{out}");
    let (_, json, _) = r.run(&["check", "--all", "--json"]);
    assert!(json.contains("\"locked_links\":[]"), "{json}");
    // After `finish`, the intent is gone. The link is quiet (no SD101, no
    // SD102), and `check --all` says how to record it.
    r.write("src/dose.py", "x = 2\n");
    finish(&r);
    let sha = r.git_out(&["rev-parse", "HEAD"]);
    let date = commit_date(&r);
    let pointer = format!(
        "the change `dose` (finished in commit {} on {date})",
        &sha[..12]
    );
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(!has(&out, "SD102") && !has(&out, "SD611"), "{out}");
    let want = format!(
        "{TIMER}:8: info: the locked text links `../intent/dose/intent.md`, which no longer exists; add an amendment that names `../intent/dose/intent.md` and points to {pointer}"
    );
    assert_eq!(info_lines(&out), vec![want.as_str()], "{out}");
    // The line is before the summary line, and the counts do not change.
    let last = out.lines().last().unwrap();
    assert!(last.starts_with("spec-dna check: "), "{out}");
    assert!(last.contains("0 errors and 0 warnings"), "{out}");
    // `--json` has the same record.
    let (code, json, _) = r.run(&["check", "--all", "--json"]);
    assert_eq!(code, 0, "{json}");
    let field = format!(
        "\"locked_links\":[{{\"path\":\"{TIMER}\",\"line\":8,\"target\":\"../intent/dose/intent.md\",\"pointer\":\"{pointer}\",\"commit\":\"{sha}\"}}]"
    );
    assert!(json.contains(&field), "{json}");
    // Without `--all`, the human output has no such line.
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    assert!(info_lines(&out).is_empty(), "{out}");
    // The field is always in the JSON output.
    let (_, json, _) = r.run(&["check", "--json"]);
    assert!(json.contains("\"locked_links\":["), "{json}");
}

#[test]
fn a_dead_locked_link_of_no_intent_folder_gets_the_general_pointer() {
    let r = Fx::default().start();
    r.write(
        TIMER,
        &LINKED.replace("../intent/dose/intent.md", "../old/notes.md"),
    );
    r.commit("decision");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    let want = format!(
        "{TIMER}:8: info: the locked text links `../old/notes.md`, which no longer exists; add an amendment that names `../old/notes.md` and points to the new place of the text, or the reason for its removal"
    );
    assert_eq!(info_lines(&out), vec![want.as_str()], "{out}");
    assert!(!has(&out, "SD102"), "{out}");
}

#[test]
fn a_dead_link_outside_locked_text_keeps_its_diagnostic_and_gets_no_info_line() {
    let r = Fx::default().start();
    // The same dead link: in an amendment section of the decision, and in a
    // document that is not a decision.
    r.write(
        TIMER,
        &format!(
            "{}\n## Amendments\n\nSee [the notes](../old/notes.md).\n",
            LINKED.replace("../intent/dose/intent.md", "../intent/dose/plan.md")
        ),
    );
    r.write(
        "docs/requirements/other.md",
        "---\nstatus: active\n---\n# Other\n\nSee [the notes](../old/notes.md).\n",
    );
    r.commit("documents");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert_eq!(lines(&out, "SD102").len(), 2, "{out}");
    assert!(info_lines(&out).is_empty(), "{out}");
}

// The amendment that names the dead target, and the commit of the change

/// `linked()` after `finish dose`: the helper `finish` commits the deletion.
fn linked_and_finished() -> Repo {
    let r = linked();
    r.write("src/dose.py", "x = 2\n");
    finish(&r);
    r
}

const AMENDMENT: &str = "\n## Amendments\n\n### 2026-11-16\n\nThe change `dose` is finished.\n";

#[test]
fn an_amendment_that_names_the_dead_target_clears_the_info_line() {
    let r = linked_and_finished();
    let sha = r.git_out(&["rev-parse", "HEAD"]);
    let date = commit_date(&r);
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    let want = format!(
        "{TIMER}:8: info: the locked text links `../intent/dose/intent.md`, which no longer exists; add an amendment that names `../intent/dose/intent.md` and points to the change `dose` (finished in commit {} on {date})",
        &sha[..12]
    );
    assert_eq!(info_lines(&out), vec![want.as_str()], "{out}");
    let (_, json, _) = r.run(&["check", "--all", "--json"]);
    assert!(json.contains(&format!("\"commit\":\"{sha}\"")), "{json}");
    // The amendment names the change in a code span: the line is gone.
    let text = r.read(TIMER);
    r.write(TIMER, &format!("{text}{AMENDMENT}"));
    r.commit("amendment");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(info_lines(&out).is_empty(), "{out}");
    let (_, json, _) = r.run(&["check", "--all", "--json"]);
    assert!(json.contains("\"locked_links\":[]"), "{json}");
}

#[test]
fn an_amendment_clears_a_line_with_the_target_the_id_or_the_path() {
    for named in [
        "`../intent/dose/intent.md#intent`",
        "`intent/dose/intent`",
        "`docs/intent/dose/intent.md`",
        "../intent/dose/intent.md.",
    ] {
        let r = linked_and_finished();
        let text = r.read(TIMER);
        r.write(
            TIMER,
            &format!("{text}\n## Amendments\n\nThe place {named} is gone.\n"),
        );
        r.commit("amendment");
        let (_, out, _) = r.run(&["check", "--all"]);
        assert!(info_lines(&out).is_empty(), "{named}: {out}");
    }
}

#[test]
fn text_outside_an_amendment_or_another_name_does_not_clear_the_line() {
    // The slug is in a code span of the locked text, not of an amendment.
    let r = linked_and_finished();
    let text = r.read(TIMER).replace("Use a timer", "Use a timer (`dose`)");
    r.write(
        TIMER,
        &format!("{text}\n## Amendments\n\nThe change is finished.\n"),
    );
    r.commit("text");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert_eq!(info_lines(&out).len(), 1, "{out}");
    // A word of the amendment that is not a code span does not name a slug.
    let r = linked_and_finished();
    let text = r.read(TIMER);
    r.write(
        TIMER,
        &format!("{text}\n## Amendments\n\nThe dose change is finished.\n"),
    );
    r.commit("text");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert_eq!(info_lines(&out).len(), 1, "{out}");
    // A link in the amendment to the dead target stays SD102.
    let r = linked_and_finished();
    let text = r.read(TIMER);
    r.write(
        TIMER,
        &format!("{text}\n## Amendments\n\nSee [it](../intent/dose/intent.md).\n"),
    );
    r.commit("link");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert_eq!(lines(&out, "SD102").len(), 1, "{out}");
}

#[test]
fn a_closed_change_gives_closed_in_the_pointer() {
    let r = linked();
    r.write(INTENT, &intent("closed", "routine"));
    r.commit("close");
    r.git(&["rm", "-q", "-r", FOLDER]);
    r.commit("delete");
    let sha = r.git_out(&["rev-parse", "HEAD"]);
    let (_, out, _) = r.run(&["check", "--all"]);
    let found = info_lines(&out);
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains(&format!(
            "points to the change `dose` (closed in commit {} on ",
            &sha[..12]
        )),
        "{out}"
    );
}

#[test]
fn a_deletion_with_no_commit_keeps_the_pointer_of_the_last_release() {
    let r = linked();
    std::fs::remove_dir_all(r.dir.join(FOLDER)).unwrap();
    let (_, out, _) = r.run(&["check", "--all"]);
    let want = format!(
        "{TIMER}:8: info: the locked text links `../intent/dose/intent.md`, which no longer exists; add an amendment that names `../intent/dose/intent.md` and points to {POINTER}"
    );
    assert_eq!(info_lines(&out), vec![want.as_str()], "{out}");
    let (_, json, _) = r.run(&["check", "--all", "--json"]);
    assert!(json.contains("\"commit\":null"), "{json}");
}

#[test]
fn check_reads_only_the_changes_that_a_dead_locked_link_names() {
    // 3 other changes ended in the history. Their commits need no read: the
    // dead link names only `dose`. `git diff-tree` runs once for each ended
    // change that the code reads (`moved_out`).
    let r = linked();
    for slug in ["alpha", "beta", "gamma"] {
        let path = format!("docs/intent/{slug}/intent.md");
        r.write(&path, &intent("accepted", "routine"));
        r.commit(&format!("add {slug}"));
        std::fs::remove_dir_all(r.dir.join(format!("docs/intent/{slug}"))).unwrap();
        r.commit(&format!("finish {slug}"));
    }
    r.write("src/dose.py", "x = 2\n");
    finish(&r);
    let trace = r.dir.join("..").join(format!(
        "trace-{}.txt",
        r.dir.file_name().unwrap().to_string_lossy()
    ));
    // The extra changes were added and finished in the branch: SD910 reports
    // them, and it does not matter here.
    let (_, out, _) = r.run_env(
        &["check", "--all"],
        &[("GIT_TRACE", trace.to_str().unwrap())],
        &[],
    );
    assert_eq!(info_lines(&out).len(), 1, "{out}");
    let log = std::fs::read_to_string(&trace).unwrap_or_default();
    let _ = std::fs::remove_file(&trace);
    let reads = log.lines().filter(|l| l.contains("diff-tree")).count();
    assert_eq!(reads, 1, "{log}");
}

// SD915: a folder that leaves the tree without `finish` (the rows of item 2 of
// the design of 0.9.3)

const TICKED: &str = "- [x] t1: Edit the code. Files: `src/dose.py`.\n- [x] t2: Run the tests.";
const SKIPPED: &str = "- [x] t1: Edit the code. Files: `src/dose.py`.\n- [ ] t2: Run the tests. Skip: no test runner here.";
const ONE_TASK: &str = "- [x] t1: Edit the code. Files: `src/dose.py`.";

/// The profiles with the severity word of SD915.
const SEVERITIES: [(&str, &str); 3] = [
    ("lite", "warning"),
    ("standard", "error"),
    ("strict", "error"),
];

/// Writes the plan of the change with the tasks `order`.
fn replan(r: &Repo, order: &str) {
    r.write(
        "docs/intent/dose/plan.md",
        &plan_of("- `src/dose.py`\n- `tests/test_valves.py`", order),
    );
}

/// Runs `route` on a change with an open task in each profile, and expects 1
/// line of SD915 that holds `words`. `lite` and `standard` also run with
/// `approval = "branch"` where `branch` is true.
fn route_gives_sd915(delta: &[&str], branch: bool, words: &str, route: impl Fn(&Repo)) {
    let mut wrong = Vec::new();
    for (profile, word) in SEVERITIES {
        for approval in [false, true] {
            if approval && (!branch || profile == "strict") {
                continue;
            }
            let r = Fx {
                profile,
                delta,
                order: Some(OPEN),
                branch: approval,
                ..Fx::default()
            }
            .start();
            route(&r);
            let (code, out) = check(&r);
            let found = lines(&out, "SD915");
            let want = i32::from(word == "error");
            let ok = found.len() == 1
                && found[0].contains(&format!(": {word} SD915 "))
                && found[0].contains(words)
                && (word != "error" || code == want);
            if !ok {
                wrong.push(format!("{profile} branch={approval}: exit {code}\n{out}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn row_a_open_tasks_with_the_code_give_sd915() {
    route_gives_sd915(&[], true, "open task(s) (t2)", |r| {
        r.write("src/dose.py", "x = 2\n");
        finish(r);
    });
}

#[test]
fn row_d_a_delta_applied_by_hand_with_open_tasks_gives_sd915() {
    route_gives_sd915(&[CHANGE_CLOSE], false, "open task(s) (t2)", |r| {
        r.write("docs/requirements/valves.md", &valves_with(CLOSE_4));
        finish(r);
    });
}

#[test]
fn row_h_a_task_that_the_branch_deletes_counts_as_open() {
    let words = "open task(s) (t2, which the branch took out of the approved plan)";
    route_gives_sd915(&[], true, words, |r| {
        replan(r, ONE_TASK);
        r.commit("drop the task");
        r.write("src/dose.py", "x = 2\n");
        finish(r);
    });
}

#[test]
fn row_h_an_open_task_stays_apart_from_a_deleted_one() {
    let words = "2 open task(s) (t3; t2, which the branch took out of the approved plan)";
    route_gives_sd915(&[], true, words, |r| {
        replan(r, &format!("{ONE_TASK}\n- [ ] t3: Write the docs."));
        r.commit("replace the task");
        r.write("src/dose.py", "x = 2\n");
        finish(r);
    });
}

#[test]
fn row_j_a_moved_folder_with_open_tasks_gives_sd915() {
    route_gives_sd915(&[], false, "open task(s) (t2)", |r| {
        r.write("src/dose.py", "x = 2\n");
        r.git(&["mv", FOLDER, "docs/intent/dose-2"]);
        r.commit("move the folder");
    });
}

#[test]
fn row_l_the_ticks_and_the_deletion_in_one_commit_give_sd915() {
    route_gives_sd915(&[], false, "open task(s) (t2)", |r| {
        replan(r, TICKED);
        r.write("src/dose.py", "x = 2\n");
        finish(r);
    });
}

/// Each way to close the tasks before the deletion passes.
#[test]
fn guard_rows_c_i_and_o_give_no_sd915() {
    for profile in ["lite", "standard", "strict"] {
        for (row, order) in [("c", TICKED), ("i", SKIPPED)] {
            let r = Fx {
                profile,
                order: Some(OPEN),
                ..Fx::default()
            }
            .start();
            replan(&r, order);
            r.write("src/dose.py", "x = 2\n");
            r.commit("do the work");
            finish(&r);
            let (_, out) = check(&r);
            assert!(!has(&out, "SD915"), "row {row} {profile}: {out}");
        }
    }
    // Row o and rule 9: the program makes the deletion.
    let r = Fx {
        order: Some(OPEN),
        ..Fx::default()
    }
    .start();
    replan(&r, TICKED);
    r.write("src/dose.py", "x = 2\n");
    r.commit("do the work");
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    let (_, out) = check(&r);
    assert!(!has(&out, "SD915"), "row o: {out}");
}

#[test]
fn guard_row_g_a_draft_change_with_open_tasks_and_code_gives_no_sd915() {
    let r = Fx {
        status: "draft",
        order: Some(OPEN),
        ..Fx::default()
    }
    .start();
    r.write("src/dose.py", "x = 2\n");
    finish(&r);
    let (_, out) = check(&r);
    assert!(!has(&out, "SD915"), "{out}");
}

#[test]
fn guard_row_e_ticked_tasks_and_a_delta_not_applied_give_sd915() {
    let r = Fx {
        delta: &[CHANGE_CLOSE],
        order: Some(OPEN),
        ..Fx::default()
    }
    .start();
    replan(&r, TICKED);
    r.commit("tick");
    finish(&r);
    let (code, out) = check(&r);
    assert_eq!(lines(&out, "SD915").len(), 1, "{out}");
    assert!(out.contains("the head does not have the result"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn guard_row_p_a_change_closed_before_gives_no_sd915() {
    let r = Fx {
        status: "closed",
        order: Some(OPEN),
        ..Fx::default()
    }
    .start();
    r.write("src/dose.py", "x = 2\n");
    finish(&r);
    let (_, out) = check(&r);
    assert!(!has(&out, "SD915"), "{out}");
}

// A change of `spec-dna.toml` in the same pull request as the deletion

/// Writes the configuration of the head, with the pin of the binary.
fn head_config(r: &Repo, text: &str) {
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{text}"),
    );
}

#[test]
fn a_weaker_configuration_does_not_hide_a_folder_that_leaves() {
    let off = "SD503 = \"off\"\nSD915 = \"off\"\n";
    let none = config("standard", "SD503 = \"off\"\n").replacen(
        "policy = \"three-class\"",
        "policy = \"none\"",
        1,
    );
    let mut wrong = Vec::new();
    for (name, head) in [
        ("SD915 off", config("standard", off)),
        ("profile lite", config("lite", "SD503 = \"off\"\n")),
        ("policy none", none),
    ] {
        // An open task, and a delta that the head does not apply.
        for (kind, delta, words) in [
            ("task", &[][..], "open task(s) (t2)"),
            (
                "delta",
                &[CHANGE_CLOSE][..],
                "the head does not have the result",
            ),
        ] {
            let r = Fx {
                delta,
                order: Some(if delta.is_empty() { OPEN } else { TICKED }),
                ..Fx::default()
            }
            .start();
            head_config(&r, &head);
            r.write("src/dose.py", "x = 2\n");
            finish(&r);
            let (code, out) = check_base(&r);
            let found = lines(&out, "SD915");
            let ok = found.len() == 1
                && found[0].contains(": error SD915 ")
                && found[0].contains(words)
                && code == 1;
            if !ok {
                wrong.push(format!("{name}, {kind}: exit {code}\n{out}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The approver that the pull request adds approves a plan with a task less.
#[test]
fn an_approver_that_the_pull_request_adds_does_not_drop_a_task() {
    let r = Fx {
        order: Some(OPEN),
        ..Fx::default()
    }
    .start();
    let head = config("standard", "SD503 = \"off\"\n").replacen(
        "gate = \"block\"\n",
        "gate = \"block\"\napproval = \"branch\"\napprovers = [\"owner@example.org\"]\n",
        1,
    );
    head_config(&r, &head);
    r.commit("the approver");
    replan(&r, ONE_TASK);
    let plan = r.read("docs/intent/dose/plan.md");
    r.write(
        "docs/intent/dose/plan.md",
        &plan.replacen("status: approved", "status: draft", 1),
    );
    r.commit("drop the task");
    r.write("docs/intent/dose/plan.md", &plan);
    r.commit_env(
        "approve the plan",
        &[("GIT_AUTHOR_EMAIL", "owner@example.org")],
    );
    r.write("src/dose.py", "x = 2\n");
    finish(&r);
    let (code, out) = check(&r);
    let found = lines(&out, "SD915");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("t2, which the branch took out of the approved plan"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
}

// An artifact that leaves before the folder does

/// Merges `feature` into `main`, so the next commit is another pull request.
fn merge_pr(r: &Repo) {
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "feature"]);
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
}

fn check_base(r: &Repo) -> (i32, String) {
    let (code, out, _) = r.run(&["check", "--base", "main"]);
    (code, out)
}

#[test]
fn an_artifact_of_a_started_change_that_leaves_alone_gives_sd915() {
    let mut wrong = Vec::new();
    for (profile, word) in SEVERITIES {
        for name in ["intent.md", "spec.md", "plan.md"] {
            let r = Fx {
                profile,
                delta: &[CHANGE_CLOSE],
                order: Some(OPEN),
                ..Fx::default()
            }
            .start();
            std::fs::remove_file(r.dir.join(format!("{FOLDER}/{name}"))).unwrap();
            r.commit("remove one artifact");
            let (code, out) = check_base(&r);
            let found = lines(&out, "SD915");
            let ok = found.len() == 1
                && found[0].contains(&format!(": {word} SD915 "))
                && found[0].contains(&format!("the diff removes `{FOLDER}/{name}`"))
                && (word != "error" || code == 1);
            if !ok {
                wrong.push(format!("{profile} {name}: exit {code}\n{out}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A draft spec or plan is no promise yet, and `finish` removes each artifact.
#[test]
fn guard_a_draft_artifact_and_a_closed_change_can_lose_a_file() {
    for (status, plan_status) in [("accepted", "draft"), ("closed", "approved")] {
        let r = Fx {
            status,
            order: Some(OPEN),
            ..Fx::default()
        }
        .start();
        let plan = r.read("docs/intent/dose/plan.md");
        r.write(
            "docs/intent/dose/plan.md",
            &plan.replacen("status: approved", &format!("status: {plan_status}"), 1),
        );
        r.commit("the plan");
        merge_pr(&r);
        std::fs::remove_file(r.dir.join("docs/intent/dose/plan.md")).unwrap();
        r.commit("remove the plan");
        let (_, out) = check_base(&r);
        assert!(!has(&out, "SD915"), "{status} {plan_status}: {out}");
    }
}

/// One pull request moves the layer of the changes and deletes the folder.
#[test]
fn a_moved_intent_layer_does_not_hide_a_folder_that_leaves() {
    for head in [
        config("standard", "SD503 = \"off\"\nSD202 = \"off\"\n").replacen(
            "keep = \"until-finished\"\n",
            "keep = \"until-finished\"\ndir = \"changes\"\n",
            1,
        ),
        config("standard", "SD503 = \"off\"\nSD202 = \"off\"\n").replacen(
            "types = [\"intent\", \"spec\", \"plan\"]",
            "types = [\"spec\", \"plan\"]",
            1,
        ),
    ] {
        let r = Fx {
            order: Some(OPEN),
            ..Fx::default()
        }
        .start();
        head_config(&r, &head);
        r.write("src/dose.py", "x = 2\n");
        finish(&r);
        let (code, out) = check_base(&r);
        assert_eq!(lines(&out, "SD915").len(), 1, "{head}\n{out}");
        assert!(out.contains("open task(s) (t2)"), "{head}\n{out}");
        assert_eq!(code, 1, "{out}");
    }
}

/// An intent that leaves `accepted` and a spec or plan that leaves `approved`
/// are no longer started. The rules of one pull request can set SD401 down, and
/// the deletion comes in the next one.
#[test]
fn an_artifact_that_leaves_its_started_status_gives_sd915() {
    let mut wrong = Vec::new();
    for name in ["intent.md", "spec.md", "plan.md"] {
        for rules in ["", "SD401 = \"off\"\nSD915 = \"off\"\nSD503 = \"off\"\n"] {
            let r = Fx {
                delta: &[CHANGE_CLOSE],
                order: Some(OPEN),
                ..Fx::default()
            }
            .start();
            if !rules.is_empty() {
                head_config(&r, &config("standard", rules));
            }
            let path = format!("{FOLDER}/{name}");
            let started = if name == "intent.md" {
                "accepted"
            } else {
                "approved"
            };
            let text = r
                .read(&path)
                .replacen(&format!("status: {started}"), "status: draft", 1);
            r.write(&path, &text);
            r.commit("back to draft");
            let (code, out) = check_base(&r);
            let found = lines(&out, "SD915");
            if found.len() != 1 || !found[0].contains(&path) || code != 1 {
                wrong.push(format!("{name} {rules:?}: exit {code}\n{out}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A pull request that moves the pin reads the base with the configuration of
/// the head, as for SD205, so `check` loads the base once.
#[test]
fn guard_a_pin_move_reads_the_base_with_the_configuration_of_the_head() {
    let r = Fx {
        order: Some(OPEN),
        ..Fx::default()
    }
    .start();
    let pinned = r.read("spec-dna.toml");
    r.git(&["checkout", "-q", "main"]);
    r.write(
        "spec-dna.toml",
        &pinned.replacen(
            &format!("spec-dna = \"{VERSION}\""),
            "spec-dna = \"0.7.1\"",
            1,
        ),
    );
    r.commit("an older pin");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-B", "feature", "main"]);
    head_config(
        &r,
        &config("standard", "SD915 = \"off\"\nSD503 = \"off\"\n"),
    );
    r.write("src/dose.py", "x = 2\n");
    finish(&r);
    let (_, out) = check_base(&r);
    assert!(!has(&out, "SD915"), "{out}");
}

/// A task that only an approval commit of the branch holds, and that a later
/// commit takes out, stays open for `finish` and for `check`.
#[test]
fn a_task_approved_in_the_branch_and_then_deleted_stays_open() {
    let r = Fx {
        order: Some(OPEN),
        branch: true,
        ..Fx::default()
    }
    .start();
    let plan = "docs/intent/dose/plan.md";
    let base = r
        .read(plan)
        .replacen("- [ ] t2: Run the tests.", "- [x] t2: Run the tests.", 1);
    let more = base.replacen(
        "- [x] t2: Run the tests.",
        "- [x] t2: Run the tests.\n- [ ] t3: Write the docs.",
        1,
    );
    r.write(plan, &more.replacen("status: approved", "status: draft", 1));
    r.commit("a new task");
    r.write(plan, &more);
    r.commit_as("approve the plan", "owner@example.org");
    r.write(plan, &base);
    r.write("src/dose.py", "x = 2\n");
    r.commit("the task is gone");
    let (code, out, err) = r.run(&["finish", "dose", "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("t3 (not in the plan of the branch)"),
        "{out}{err}"
    );
}

/// A new `type:` keeps the file and the status, and the document is no artifact
/// of the change after it. The next pull request would delete a folder with no
/// started change.
#[test]
fn an_artifact_that_gets_another_type_gives_sd915() {
    let research = "[layers.research]\ntypes = [\"research\"]\n";
    let quiet = "SD915 = \"off\"\nSD503 = \"off\"\n";
    let mut wrong = Vec::new();
    for name in ["intent.md", "spec.md", "plan.md"] {
        for head_rules in [None, Some(quiet)] {
            let r = Fx {
                rules: research,
                delta: &[CHANGE_CLOSE],
                order: Some(OPEN),
                ..Fx::default()
            }
            .start();
            if let Some(rules) = head_rules {
                head_config(&r, &config("standard", &format!("{rules}{research}")));
            }
            let path = format!("{FOLDER}/{name}");
            let text = r
                .read(&path)
                .replacen("---\n", "---\ntype: research\nwas-type: note\n", 1);
            r.write(&path, &text);
            r.commit("another type");
            let (code, out) = check_base(&r);
            let found = lines(&out, "SD915");
            if found.len() != 1 || !found[0].contains(&path) || code != 1 {
                wrong.push(format!("{name} {head_rules:?}: exit {code}\n{out}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A change of `spec-dna.toml` alone can take a started change out of the gate.
/// The next pull request would delete a folder that no check reads.
#[test]
fn a_configuration_that_hides_a_started_change_gives_sd915() {
    let mixed = "type = \"mixed\"\n";
    let exclude = |glob: &str| format!("{mixed}exclude = [\"{glob}\"]\n");
    let quiet = "SD915 = \"off\"\nSD503 = \"off\"\n";
    let mut wrong = Vec::new();
    for (profile, word) in SEVERITIES {
        for (name, from, to) in [
            ("the intent layer", mixed, exclude("intent/**")),
            ("the folder", mixed, exclude("intent/dose/**")),
            ("the intent", mixed, exclude("intent/dose/intent.md")),
            ("the plan", mixed, exclude("intent/dose/plan.md")),
            (
                "the top key",
                "[change]\n",
                "exclude = [\"docs/intent/**\"]\n\n[change]\n".to_string(),
            ),
            (
                "another root",
                "path = \"docs\"\n",
                "path = \"docs/requirements\"\n".to_string(),
            ),
        ] {
            // The second run: the same pull request turns SD915 off, and the
            // base branch is ahead of the merge base.
            for hard in [false, true] {
                let r = Fx {
                    profile,
                    delta: &[CHANGE_CLOSE],
                    order: Some(OPEN),
                    ..Fx::default()
                }
                .start();
                let rules = if hard { quiet } else { "" };
                let text = config(profile, rules);
                assert!(text.contains(from), "{text}");
                head_config(&r, &text.replacen(from, &to, 1));
                r.commit("hide the change");
                if hard {
                    r.git(&["checkout", "-q", "main"]);
                    r.write("src/other.py", "y = 1\n");
                    r.commit("main moves");
                    r.git(&["checkout", "-q", "feature"]);
                }
                let (code, out) = check_base(&r);
                let found = lines(&out, "SD915");
                let ok = !found.is_empty()
                    && found
                        .iter()
                        .all(|l| l.contains(&format!(": {word} SD915 ")))
                    && (word == "warning" || code == 1);
                if !ok {
                    wrong.push(format!("{profile} {name} {hard}: exit {code}\n{out}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_configuration_that_hides_no_started_change_gives_no_sd915() {
    let mixed = "type = \"mixed\"\n";
    let exclude = |glob: &str| format!("{mixed}exclude = [\"{glob}\"]\n");
    let mut wrong = Vec::new();
    for (name, status, to) in [
        ("another folder", "accepted", exclude("decisions/**")),
        ("a draft intent", "draft", exclude("intent/**")),
        ("a closed intent", "closed", exclude("intent/**")),
    ] {
        let r = Fx {
            status,
            order: Some(OPEN),
            ..Fx::default()
        }
        .start();
        let text = config("standard", "").replacen(mixed, &to, 1);
        head_config(&r, &text);
        r.commit("configuration");
        let (code, out) = check_base(&r);
        if has(&out, "SD915") {
            wrong.push(format!("{name}: exit {code}\n{out}"));
        }
    }
    // The base branch accepts the intent after the branch forks: the head still
    // has the text of the fork, and no configuration hides it.
    let r = Fx {
        status: "draft",
        order: Some(OPEN),
        ..Fx::default()
    }
    .start();
    head_config(&r, &config("standard", "SD503 = \"off\"\n"));
    r.commit("configuration");
    r.git(&["checkout", "-q", "main"]);
    r.write(INTENT, &intent("accepted", "routine"));
    r.commit("accept");
    r.git(&["checkout", "-q", "feature"]);
    let (code, out) = check_base(&r);
    if has(&out, "SD915") {
        wrong.push(format!("main moves ahead: exit {code}\n{out}"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The stricter severity of the 2 configurations counts, in each direction.
#[test]
fn a_hidden_change_takes_the_stricter_severity_of_the_2_configurations() {
    let mixed = "type = \"mixed\"\n";
    let hide = "type = \"mixed\"\nexclude = [\"intent/**\"]\n";
    let warn = "SD915 = \"warning\"\nSD503 = \"off\"\n";
    let error = "SD915 = \"error\"\nSD503 = \"off\"\n";
    let mut wrong = Vec::new();
    for (name, base, head) in [
        ("head down", "", warn),
        ("base down, head up", warn, error),
        ("base up, head down", error, warn),
    ] {
        let r = Fx {
            rules: base,
            order: Some(OPEN),
            ..Fx::default()
        }
        .start();
        head_config(&r, &config("standard", head).replacen(mixed, hide, 1));
        r.commit("hide the change");
        let (code, out) = check_base(&r);
        let found = lines(&out, "SD915");
        if found.is_empty() || !found.iter().all(|l| l.contains(": error SD915 ")) || code != 1 {
            wrong.push(format!("{name}: exit {code}\n{out}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
