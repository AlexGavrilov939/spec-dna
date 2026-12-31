//! Integration tests of SD943 `approved-edited` and of the stop of `finish`
//! (ADR 0057, issue 305). After the approval of an intent, a spec or a plan, a
//! later commit that changes its body is a finding, except the edits that are
//! part of doing the work. `finish` refuses a delta that differs from the
//! approved text.
//!
//! Each fixture is a real git repository. A commit has the e-mail of its
//! author, and the tests use example addresses only.

mod common;

use common::*;

const APPROVER: &str = "approver@example.com";
const AGENT: &str = "agent@example.com";

const INTENT: &str = "docs/intent/valve-timeout/intent.md";
const SPEC: &str = "docs/intent/valve-timeout/spec.md";
const PLAN: &str = "docs/intent/valve-timeout/plan.md";

fn config(profile: &str, approval: &str, rules: &str) -> String {
    format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\n{approval}\n[rules]\nSD608 = \"off\"\n{rules}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\n"
    )
}

const BRANCH: &str = "approval = \"branch\"\napprovers = [\"approver@example.com\"]\n";

fn intent(status: &str) -> String {
    format!(
        "---\nstatus: {status}\nclass: higher-risk\n---\n# Valve timeout\n\n## Intent\n\nClose the valve when a sensor times out.\n\n## Why now\n\nA valve stayed open.\n\n## Out of scope\n\n- An alarm.\n"
    )
}

fn spec(status: &str) -> String {
    format!(
        "---\nstatus: {status}\n---\n# Valve timeout\n\n## Delta\n\nNone. The rule is in this file.\n\nRule 1: the controller closes the valve of a bed.\n"
    )
}

fn plan(status: &str) -> String {
    format!(
        "---\nstatus: {status}\n---\n# Valve timeout\n\n## Files\n\n- `src/valves.py` The valves.\n\n## Order\n\nThe rules are in [the spec](spec.md).\n\n- [ ] t1: Close the valve. Files: `src/valves.py`. Verify: the test passes.\n\n## Risks\n\n- A slow sensor.\n\n## Proof\n\nThe test.\n"
    )
}

/// The base commit on `main`, `origin/HEAD` on it, and the branch `feature`.
fn start(config: &str) -> Repo {
    let r = Repo::with_config(config);
    r.write("src/valves.py", "def close_valve(bed):\n    pass\n");
    r.write("README.md", "# Valves\n");
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r
}

fn step(r: &Repo, who: &str, msg: &str, files: &[(&str, &str)]) {
    for (p, t) in files {
        r.write(p, t);
    }
    r.commit_as(msg, who);
}

/// A repository with the 3 approved artifacts in the base commit, and the
/// branch `feature`.
fn based(config: &str) -> Repo {
    let r = Repo::with_config(config);
    r.write("src/valves.py", "def close_valve(bed):\n    pass\n");
    r.write(INTENT, &intent("accepted"));
    r.write(SPEC, &spec("approved"));
    r.write(PLAN, &plan("approved"));
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r
}

/// The 6 commits of an approved change: each artifact as a draft, then its
/// approval commit, and no code.
fn approved_flow(r: &Repo) {
    step(r, AGENT, "intent draft", &[(INTENT, &intent("draft"))]);
    step(
        r,
        APPROVER,
        "approve intent",
        &[(INTENT, &intent("accepted"))],
    );
    step(r, AGENT, "spec draft", &[(SPEC, &spec("draft"))]);
    step(r, APPROVER, "approve spec", &[(SPEC, &spec("approved"))]);
    step(r, AGENT, "plan draft", &[(PLAN, &plan("draft"))]);
    step(r, APPROVER, "approve plan", &[(PLAN, &plan("approved"))]);
}

fn flow() -> Repo {
    let r = start(&config("standard", BRANCH, ""));
    approved_flow(&r);
    r
}

/// An edit of the text of a file.
type Edit = fn(&str) -> String;

/// Writes `f` of the text of `path`, and commits it as the agent.
fn edit(r: &Repo, path: &str, f: impl Fn(&str) -> String) {
    let text = f(&r.read(path));
    step(r, AGENT, "edit", &[(path, &text)]);
}

fn sd943(out: &str) -> Vec<String> {
    out.lines()
        .filter(|l| l.contains(" SD943 "))
        .map(str::to_string)
        .collect()
}

/// Runs `check` against `main`: the exit code and the lines of SD943.
fn found(r: &Repo) -> (i32, Vec<String>, String) {
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert!(code == 0 || code == 1, "check stopped: {out}{err}");
    (code, sd943(&out), out)
}

fn one(r: &Repo) -> String {
    let (_, lines, out) = found(r);
    assert_eq!(lines.len(), 1, "{out}");
    lines[0].clone()
}

fn none(r: &Repo) {
    let (_, lines, out) = found(r);
    assert!(lines.is_empty(), "{out}");
}

// Rule 9: no edit, no finding.

#[test]
fn a_change_with_no_edit_after_the_approval_has_no_finding() {
    none(&flow());
}

// Rule 1: the 3 edits of the issue.

#[test]
fn a_line_added_to_an_approved_spec_is_a_finding() {
    let r = flow();
    edit(&r, SPEC, |t| {
        format!("{t}\nRule 2: a rule that nobody approved.\n")
    });
    let line = one(&r);
    assert!(line.starts_with(&format!("{SPEC}:")), "{line}");
    assert!(line.contains("error SD943 approved-edited"), "{line}");
}

#[test]
fn a_line_added_to_an_approved_plan_is_a_finding() {
    let r = flow();
    edit(&r, PLAN, |t| {
        format!("{t}\n- A risk that nobody approved.\n")
    });
    assert!(one(&r).starts_with(&format!("{PLAN}:")));
}

#[test]
fn a_line_added_to_an_accepted_intent_is_a_finding() {
    let r = flow();
    edit(&r, INTENT, |t| {
        format!("{t}\nThe change also drops the test.\n")
    });
    assert!(one(&r).starts_with(&format!("{INTENT}:")));
}

#[test]
fn an_edit_that_no_commit_holds_is_a_finding() {
    let r = flow();
    let text = format!("{}\nRule 2: a rule that nobody approved.\n", r.read(SPEC));
    r.write(SPEC, &text);
    assert!(one(&r).starts_with(&format!("{SPEC}:")));
}

// Rule 7: the message.

#[test]
fn the_message_names_the_approval_commit_the_changed_line_and_the_way_out() {
    let r = flow();
    edit(&r, SPEC, |t| {
        format!("{t}\nRule 2: a rule that nobody approved.\n")
    });
    let line = one(&r);
    let sha = r.git_out(&["log", "--format=%h", "--grep", "approve spec", "-1"]);
    assert!(line.contains(&sha[..7]), "{line}");
    assert!(
        line.contains("Rule 2: a rule that nobody approved."),
        "{line}"
    );
    assert!(
        line.contains("`draft`") && line.contains("approval commit"),
        "{line}"
    );
}

#[test]
fn the_message_shows_up_to_200_characters_of_the_first_line_and_the_count_of_lines() {
    let long = format!("Rule 2: {}.", "a rule that nobody approved ".repeat(5));
    assert!(long.chars().count() > 60 && long.chars().count() <= 200);
    let r = flow();
    edit(&r, SPEC, |t| format!("{t}\n{long}\n"));
    let line = one(&r);
    assert!(line.contains(&format!("`{long}`")), "{line}");
    assert!(line.contains("1 line differs"), "{line}");

    let longer = format!("Rule 2: {}.", "a rule that nobody approved ".repeat(10));
    assert!(longer.chars().count() > 200);
    let r = flow();
    edit(&r, SPEC, |t| format!("{t}\n{longer}\nRule 3: one more.\n"));
    let line = one(&r);
    let shown: String = longer.chars().take(200).collect();
    assert!(line.contains(&format!("`{shown}...`")), "{line}");
    assert!(line.contains("2 lines differ"), "{line}");
}

// Rule 4: the free edits.

#[test]
fn the_free_edits_of_a_plan_give_no_finding() {
    let cases: [(&str, Edit); 8] = [
        ("tick", |t| t.replace("- [ ] t1", "- [x] t1")),
        ("skip", |t| {
            t.replace("- [ ] t1", "- [x] t1").replace(
                "the test passes.",
                "the test passes. Skip: the test is enough.",
            )
        }),
        ("actual", |t| {
            t.replace("- [ ] t1", "- [x] t1")
                .replace("the test passes.", "the test passes. Actual: 1.5.")
        }),
        ("deviations", |t| {
            format!("{t}\n## Deviations\n\n- d1 (plan): The test needed one more step.\n")
        }),
        ("lessons", |t| {
            format!("{t}\n## Lessons\n\n- The test is enough.\n")
        }),
        ("link", |t| t.replace("(spec.md)", "(./spec.md)")),
        ("trailing space", |t| t.replace("## Risks", "## Risks  ")),
        ("line ends", |t| t.replace('\n', "\r\n")),
    ];
    for (name, f) in cases {
        let r = flow();
        edit(&r, PLAN, f);
        let (_, lines, out) = found(&r);
        assert!(lines.is_empty(), "{name}: {out}");
    }
}

#[test]
fn a_task_edit_that_is_no_free_label_is_a_finding() {
    let cases: [(&str, Edit); 4] = [
        ("task text", |t| {
            t.replace("Close the valve.", "Open the valve.")
        }),
        ("files label", |t| {
            t.replace("Files: `src/valves.py`.", "Files: `src/other.py`.")
        }),
        ("verify label", |t| {
            t.replace("the test passes.", "nothing.")
        }),
        ("files item", |t| {
            t.replace("The valves.", "The valves and more.")
        }),
    ];
    for (name, f) in cases {
        let r = flow();
        edit(&r, PLAN, f);
        let (_, lines, out) = found(&r);
        assert_eq!(lines.len(), 1, "{name}: {out}");
    }
}

#[test]
fn a_free_section_does_not_hide_an_edit_next_to_it() {
    let r = flow();
    edit(&r, PLAN, |t| {
        format!("{t}\n## Deviations\n\n- d1 (plan): A step.\n\n## Notes\n\nA new section.\n")
    });
    assert_eq!(found(&r).1.len(), 1);
}

#[test]
fn the_front_matter_is_not_the_body() {
    let r = flow();
    edit(&r, INTENT, |t| {
        t.replace("class: higher-risk", "class: higher-risk\nareas: [valves]")
    });
    none(&r);
}

// Rule 2 and 5: the approved text, and the way out.

#[test]
fn an_edit_before_the_approval_commit_is_covered() {
    let r = start(&config("standard", BRANCH, ""));
    step(&r, AGENT, "intent draft", &[(INTENT, &intent("draft"))]);
    step(
        &r,
        AGENT,
        "edit",
        &[(INTENT, &format!("{}\nAn extra line.\n", intent("draft")))],
    );
    step(
        &r,
        APPROVER,
        "approve intent",
        &[(INTENT, &format!("{}\nAn extra line.\n", intent("accepted")))],
    );
    none(&r);
}

#[test]
fn a_new_approval_covers_the_edit() {
    let r = flow();
    edit(&r, SPEC, |t| {
        format!("{t}\nRule 2: a rule that the approver sees.\n")
    });
    assert_eq!(found(&r).1.len(), 1);
    edit(&r, SPEC, |t| t.replace("status: approved", "status: draft"));
    // The draft has no approved text.
    none(&r);
    step(
        &r,
        APPROVER,
        "approve spec again",
        &[(
            SPEC,
            &r.read(SPEC).replace("status: draft", "status: approved"),
        )],
    );
    none(&r);
    // A later edit is a finding again, with the new approval commit as its text.
    edit(&r, SPEC, |t| format!("{t}\nRule 3: one more.\n"));
    let line = one(&r);
    let sha = r.git_out(&["log", "--format=%h", "--grep", "approve spec again", "-1"]);
    assert!(line.contains(&sha[..7]), "{line}");
}

#[test]
fn the_base_tree_is_the_approved_text_of_an_artifact_that_it_approves() {
    let r = based(&config("standard", BRANCH, ""));
    edit(&r, SPEC, |t| {
        format!("{t}\nRule 2: a rule that nobody approved.\n")
    });
    let line = one(&r);
    assert!(line.contains("base tree"), "{line}");
    // A free edit of the plan is still free.
    edit(&r, PLAN, |t| t.replace("- [ ] t1", "- [x] t1"));
    assert_eq!(found(&r).1.len(), 1);
}

#[test]
fn the_rule_reads_the_base_tree_when_approval_is_base() {
    let r = based(&config("standard", "approval = \"base\"\n", ""));
    edit(&r, SPEC, |t| {
        format!("{t}\nRule 2: a rule that nobody approved.\n")
    });
    assert!(one(&r).contains("base tree"));
}

#[test]
fn a_draft_and_a_change_that_has_no_approval_get_no_finding() {
    let r = start(&config("standard", BRANCH, ""));
    step(&r, AGENT, "intent draft", &[(INTENT, &intent("draft"))]);
    edit(&r, INTENT, |t| format!("{t}\nA line.\n"));
    none(&r);
}

// Rule 6: the severity (ADR 0058).

#[test]
fn the_finding_is_an_error_in_standard_and_strict_and_a_warning_in_lite() {
    let edit_spec = |r: &Repo| {
        edit(r, SPEC, |t| {
            format!("{t}\nRule 2: a rule that nobody approved.\n")
        });
    };
    // `strict` reads the approvals of the base only, so its fixture has the
    // approval in the base commit.
    for (profile, severity, exit) in [
        ("lite", "warning", 0),
        ("standard", "error", 1),
        ("strict", "error", 1),
    ] {
        let r = if profile == "strict" {
            based(&config(profile, "approval = \"base\"\n", ""))
        } else {
            let r = start(&config(profile, BRANCH, ""));
            approved_flow(&r);
            r
        };
        edit_spec(&r);
        let (code, lines, out) = found(&r);
        assert_eq!(code, exit, "{profile}: {out}");
        assert!(
            lines[0].contains(&format!("{severity} SD943")),
            "{profile}: {out}"
        );
    }
}

#[test]
fn a_key_of_rules_sets_the_severity_of_the_finding() {
    let edit_spec = |r: &Repo| {
        edit(r, SPEC, |t| {
            format!("{t}\nRule 2: a rule that nobody approved.\n")
        });
    };
    let r = start(&config("standard", BRANCH, "SD943 = \"warning\""));
    approved_flow(&r);
    edit_spec(&r);
    let (code, lines, out) = found(&r);
    assert_eq!(code, 0, "{out}");
    assert!(lines[0].contains("warning SD943"), "{out}");
    let r = start(&config("lite", BRANCH, "SD943 = \"error\""));
    approved_flow(&r);
    edit_spec(&r);
    let (code, lines, out) = found(&r);
    assert_eq!(code, 1, "{out}");
    assert!(lines[0].contains("error SD943"), "{out}");
    let r = start(&config("standard", BRANCH, "SD943 = \"off\""));
    approved_flow(&r);
    edit_spec(&r);
    none(&r);
}

#[test]
fn the_json_has_the_code() {
    let r = flow();
    edit(&r, SPEC, |t| {
        format!("{t}\nRule 2: a rule that nobody approved.\n")
    });
    let (_, out, _) = r.run(&["check", "--base", "main", "--json"]);
    assert!(out.contains("\"code\":\"SD943\""), "{out}");
    assert!(
        out.contains("\"name\":\"approved-edited\"") || out.contains("approved-edited"),
        "{out}"
    );
}

// Rule 8: `finish`.

const VALVES: &str = "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **close**: The controller SHALL close the valve in 5 seconds.\n";
const VALVES_PATH: &str = "docs/requirements/valves.md";
const FDIR: &str = "docs/intent/dose";
const FINTENT: &str = "docs/intent/dose/intent.md";
const FSPEC: &str = "docs/intent/dose/spec.md";
const FPLAN: &str = "docs/intent/dose/plan.md";
const ADD_FLUSH: &str =
    "- ADD requirements/valves#flush: The controller SHALL flush the line before it closes.";
const ADD_FLUSH_EDITED: &str =
    "- ADD requirements/valves#flush: The controller SHALL flush the line for 9 seconds.";

fn fspec(status: &str, line: &str) -> String {
    format!("---\nstatus: {status}\n---\n# Spec\n\n## Delta\n\n{line}\n")
}

/// A change on `main`: the spec is a draft in the first commit.
fn finish_base() -> Repo {
    finish_base_in("standard")
}

/// The same, with a profile. `strict` reads the approvals of the base only.
fn finish_base_in(profile: &str) -> Repo {
    let r = finish_tree(profile);
    write_change(&r);
    close_base(&r);
    r
}

/// The tree of a project with no change yet.
fn finish_tree(profile: &str) -> Repo {
    let approval = if profile == "strict" {
        "approval = \"base\"\n"
    } else {
        BRANCH
    };
    let r = Repo::with_config(&config(profile, approval, ""));
    r.write(VALVES_PATH, VALVES);
    r.write("src/dose.py", "x = 1\n");
    r.write(
        "tests/test_valves.py",
        "# covers: requirements/valves#flush\n",
    );
    r
}

/// The 3 files of the change `dose`: the intent, the plan and the draft spec.
fn write_change(r: &Repo) {
    r.write(
        FINTENT,
        "---\nstatus: accepted\nclass: higher-risk\n---\n# Dose\n\n## Intent\n\nThe dose is too high.\n",
    );
    r.write(
        FPLAN,
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/dose.py`\n- `tests/test_valves.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
    );
    r.write(FSPEC, &fspec("draft", ADD_FLUSH));
}

/// Commits the base with the pin 0.7.1, and a later commit with the pin of now.
/// A plan that a commit with the old pin adds needs no acceptance record (design
/// 0.8.0, P5). The branch starts there: its approval commits are in `base..HEAD`.
fn close_base(r: &Repo) {
    let toml = r.read("spec-dna.toml");
    let pin = format!("spec-dna = \"{VERSION}\"");
    r.write(
        "spec-dna.toml",
        &toml.replacen(&pin, "spec-dna = \"0.7.1\"", 1),
    );
    r.commit("base");
    r.write("spec-dna.toml", &toml);
    r.commit("move the pin");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
}

/// A project whose base has no change: the branch adds the change `dose` (under
/// the old pin, so no record is needed), and the spec is still a draft.
fn finish_branch() -> Repo {
    finish_branch_in("standard")
}

fn finish_branch_in(profile: &str) -> Repo {
    let r = finish_tree(profile);
    let toml = r.read("spec-dna.toml");
    let pin = format!("spec-dna = \"{VERSION}\"");
    r.write(
        "spec-dna.toml",
        &toml.replacen(&pin, "spec-dna = \"0.7.1\"", 1),
    );
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    write_change(&r);
    r.commit_as("add the change", AGENT);
    r.write("spec-dna.toml", &toml);
    r.commit_as("move the pin", AGENT);
    r
}

/// True if `finish` got past the step 3 (the delta). A change that the branch
/// adds needs an acceptance record, so these tests stop at the step 5 at best.
fn past_the_delta(out: &str, err: &str) -> bool {
    let all = format!("{out}{err}");
    !all.contains("SD914") && !all.contains("stopped at step 3")
}

fn finish_with(r: &Repo) -> (i32, String, String) {
    r.run(&["finish", "dose"])
}

fn approve_spec(r: &Repo) {
    let text = r.read(FSPEC).replace("status: draft", "status: approved");
    step(r, APPROVER, "approve spec", &[(FSPEC, &text)]);
}

#[test]
fn finish_applies_a_delta_that_the_approval_commit_approved() {
    let r = finish_branch();
    approve_spec(&r);
    let (_, out, err) = finish_with(&r);
    assert!(past_the_delta(&out, &err), "{out}{err}");
}

#[test]
fn finish_refuses_a_delta_that_differs_from_the_approval_commit() {
    let r = finish_branch();
    approve_spec(&r);
    let text = fspec("approved", ADD_FLUSH_EDITED);
    step(&r, AGENT, "edit the delta", &[(FSPEC, &text)]);
    let before = r.read(VALVES_PATH);
    let (code, out, err) = finish_with(&r);
    assert_ne!(code, 0, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(
        all.contains("differs from the text that the approval commit"),
        "{all}"
    );
    assert!(
        all.contains("`draft`") && all.contains("approve it again"),
        "{all}"
    );
    assert!(r.dir.join(FDIR).exists(), "the folder went");
    assert_eq!(r.read(VALVES_PATH), before, "a requirement was written");
}

#[test]
fn finish_refuses_in_each_profile() {
    for profile in ["lite", "standard", "strict"] {
        let r = finish_branch_in(profile);
        approve_spec(&r);
        step(
            &r,
            AGENT,
            "edit the delta",
            &[(FSPEC, &fspec("approved", ADD_FLUSH_EDITED))],
        );
        let (code, out, err) = finish_with(&r);
        assert_ne!(code, 0, "{profile}: {out}{err}");
        assert!(
            format!("{out}{err}").contains("differs from the text that the approval commit"),
            "{profile}: {out}{err}"
        );
        // `strict` has `approval = "base"`: the new approval comes later.
        assert_eq!(
            format!("{out}{err}").contains("later pull request"),
            profile == "strict",
            "{profile}: {out}{err}"
        );
    }
}

#[test]
fn finish_accepts_the_delta_after_a_new_approval_commit() {
    let r = finish_branch();
    approve_spec(&r);
    step(
        &r,
        AGENT,
        "edit the delta",
        &[(FSPEC, &fspec("draft", ADD_FLUSH_EDITED))],
    );
    approve_spec(&r);
    let (_, out, err) = finish_with(&r);
    assert!(past_the_delta(&out, &err), "{out}{err}");
}

#[test]
fn finish_has_the_base_tree_only_when_no_approval_commit_is_in_the_history() {
    // A squash merge puts the approval commit out of the history: the spec
    // comes as approved in one commit, as in 0.10.2.
    let r = finish_branch();
    step(
        &r,
        AGENT,
        "squash",
        &[(FSPEC, &fspec("approved", ADD_FLUSH_EDITED))],
    );
    let (_, out, err) = finish_with(&r);
    assert!(past_the_delta(&out, &err), "{out}{err}");
}

#[test]
fn a_change_of_a_free_edit_of_the_spec_does_not_stop_finish() {
    let r = finish_branch();
    approve_spec(&r);
    let text = format!("{}\n## Deviations\n\n- d1 (plan): A step.\n", r.read(FSPEC));
    step(&r, AGENT, "a free section", &[(FSPEC, &text)]);
    let (_, out, err) = finish_with(&r);
    assert!(past_the_delta(&out, &err), "{out}{err}");
}

#[test]
fn an_artifact_that_the_base_approves_is_cleared_by_a_new_approval_commit_of_the_branch() {
    let r = based(&config("standard", BRANCH, ""));
    edit(&r, SPEC, |t| {
        format!("{t}\nRule 2: a rule that the approver sees.\n")
    });
    assert_eq!(found(&r).1.len(), 1);
    edit(&r, SPEC, |t| t.replace("status: approved", "status: draft"));
    let text = r.read(SPEC).replace("status: draft", "status: approved");
    step(&r, APPROVER, "approve spec again", &[(SPEC, &text)]);
    none(&r);
}

#[test]
fn with_approval_base_the_message_names_a_later_pull_request() {
    let r = based(&config("standard", "approval = \"base\"\n", ""));
    edit(&r, SPEC, |t| {
        format!("{t}\nRule 2: a rule that nobody approved.\n")
    });
    let line = one(&r);
    assert!(line.contains("in a later pull request"), "{line}");
    let r = based(&config("standard", BRANCH, ""));
    edit(&r, SPEC, |t| {
        format!("{t}\nRule 2: a rule that nobody approved.\n")
    });
    assert!(!one(&r).contains("later pull request"));
}

#[test]
fn a_staged_edit_is_a_finding_and_the_file_of_the_disk_is_not_read() {
    let r = flow();
    let text = format!("{}\nRule 2: a rule that nobody approved.\n", r.read(SPEC));
    r.write(SPEC, &text);
    r.git(&["add", SPEC]);
    // The disk has the approved text again, and the index keeps the edit.
    r.write(SPEC, &spec("approved"));
    let (code, out, err) = r.run(&["check", "--base", "main", "--staged"]);
    assert!(code == 0 || code == 1, "{out}{err}");
    assert_eq!(sd943(&out).len(), 1, "{out}");
}

#[test]
fn spec_dna_mv_gives_no_finding() {
    // `mv` rewrites the destination of each link to the document that it moves,
    // and a definition of a link too.
    let r = Repo::with_config(&config("standard", BRANCH, ""));
    r.write("src/valves.py", "def close_valve(bed):\n    pass\n");
    r.write(
        "docs/requirements/valves.md",
        "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **close**: The controller SHALL close the valve in 5 seconds.\n",
    );
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    let linked = |t: String| {
        t.replace(
            "## Out of scope",
            "See [the valves](../../requirements/valves.md).\n\n[ref]: ../../requirements/valves.md\n\n## Out of scope",
        )
    };
    step(
        &r,
        AGENT,
        "intent draft",
        &[(INTENT, &linked(intent("draft")))],
    );
    step(
        &r,
        APPROVER,
        "approve intent",
        &[(INTENT, &linked(intent("accepted")))],
    );
    let (code, out, err) = r.run(&[
        "mv",
        "docs/requirements/valves.md",
        "docs/requirements/pumps.md",
    ]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.read(INTENT).contains("../../requirements/pumps.md"),
        "mv wrote no link"
    );
    none(&r);
}

#[test]
fn finish_does_not_read_an_approval_commit_of_the_base() {
    // The base holds an approval commit, and a later commit of the base changes
    // the delta with the status still `approved` (a squash of a re-approval).
    // The branch starts after both, so only the base tree is the reference, as in
    // 0.10.2.
    let r = finish_base();
    approve_spec(&r);
    step(
        &r,
        AGENT,
        "squash of a re-approval",
        &[(FSPEC, &fspec("approved", ADD_FLUSH_EDITED))],
    );
    // The base has now both commits: the branch starts after them.
    origin_head(&r.dir, "HEAD");
    let (code, out, err) = finish_with(&r);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_status_that_draft_and_a_non_approver_restore_does_not_hide_an_edit() {
    // The base approves the intent. The branch sets it to `draft` and an agent sets
    // it to `accepted` again with a new line: no approval commit made this text, so
    // the base tree is the approved text.
    let r = based(&config("standard", BRANCH, ""));
    step(&r, AGENT, "draft intent", &[(INTENT, &intent("draft"))]);
    let text = format!("{}\nThe agent adds a line.\n", intent("accepted"));
    step(&r, AGENT, "accept again", &[(INTENT, &text)]);
    let line = one(&r);
    assert!(
        line.contains("intent.md") && line.contains("the base tree"),
        "{line}"
    );
}

#[test]
fn finish_does_not_stop_for_the_destination_of_a_link_in_the_delta() {
    // `spec-dna mv` rewrites the destination of a link in an approved delta.
    let with = |dest: &str| format!("{ADD_FLUSH} See [the guide](../../requirements/{dest}).");
    let r = finish_branch();
    r.write(FSPEC, &fspec("draft", &with("guide.md")));
    r.commit_as("the link", AGENT);
    let text = r.read(FSPEC).replace("status: draft", "status: approved");
    step(&r, APPROVER, "approve spec", &[(FSPEC, &text)]);
    step(
        &r,
        AGENT,
        "mv",
        &[(FSPEC, &fspec("approved", &with("handbook.md")))],
    );
    let (_, out, err) = finish_with(&r);
    assert!(past_the_delta(&out, &err), "{out}{err}");
}

#[test]
fn a_delta_or_a_files_list_under_a_free_heading_is_a_finding() {
    // The forms that hid a line from SD943 in the first builds: a quote under a
    // `Delta` heading inside `## Deviations`, and a `Files` list there.
    for add in [
        "\n## Deviations\n\n### Delta\n\n> - ADD requirements/valves#a: A new rule.\n",
        "\n## Lessons\n\n### Delta\n\n- ADD requirements/valves#a: A new rule.\n",
        "\n## Deviations\n\n### Files\n\n- `src/other.py` Another file.\n",
    ] {
        let r = flow();
        let path = if add.contains("### Files") {
            PLAN
        } else {
            SPEC
        };
        edit(&r, path, |t| format!("{t}{add}"));
        let line = one(&r);
        assert!(
            line.contains(path.rsplit('/').next().unwrap()),
            "{add}: {line}"
        );
    }
    // The prose of the same sections stays free.
    let r = flow();
    edit(&r, SPEC, |t| {
        format!("{t}\n## Deviations\n\n- d1 (plan): A step.\n\n## Lessons\n\nA lesson.\n")
    });
    none(&r);
}

#[test]
fn a_change_of_the_class_is_a_finding() {
    let r = flow();
    edit(&r, INTENT, |t| {
        t.replace("class: higher-risk", "class: routine")
    });
    let line = one(&r);
    assert!(
        line.contains("intent.md") && line.contains("class: routine"),
        "{line}"
    );
}

// A merge commit of another branch stops SD910 (reason 6). It does not stop
// SD943: the approved text is on the first-parent line of the branch.

/// A branch `side` from `main` with one commit, merged into `feature` with a
/// merge commit. `feature` has a commit of its own before the merge, so the
/// merge is no fast-forward.
fn merge_side(r: &Repo) {
    r.git(&["checkout", "-q", "-b", "side", "main"]);
    r.write("other.txt", "other\n");
    r.commit("side work");
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
}

/// The lines of SD910 of a check against `main`.
fn sd910(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.contains(" SD910 ")).collect()
}

fn spec_rule(t: &str) -> String {
    format!("{t}\nRule 2: a rule that nobody approved.\n")
}

#[test]
fn a_merge_of_another_branch_does_not_hide_an_edit() {
    let r = flow();
    merge_side(&r);
    edit(&r, SPEC, spec_rule);
    let (code, lines, out) = found(&r);
    // SD910 stops with reason 6, and SD943 still reports the edit.
    assert_eq!(code, 1, "{out}");
    assert!(sd910(&out).iter().all(|l| l.contains("reason 6")), "{out}");
    assert!(!sd910(&out).is_empty(), "{out}");
    assert_eq!(lines.len(), 1, "{out}");
    let sha = r.git_out(&["log", "--format=%h", "--grep", "approve spec", "-1"]);
    assert!(lines[0].starts_with(&format!("{SPEC}:")), "{}", lines[0]);
    assert!(lines[0].contains(&sha[..7]), "{}", lines[0]);
    assert!(lines[0].contains("Rule 2: a rule that nobody"), "{out}");
}

#[test]
fn an_edit_before_the_merge_is_a_finding_and_a_merge_alone_is_none() {
    let r = flow();
    merge_side(&r);
    none(&r);
    let r = flow();
    edit(&r, PLAN, |t| {
        format!("{t}\n- A risk that nobody approved.\n")
    });
    merge_side(&r);
    assert!(one(&r).starts_with(&format!("{PLAN}:")));
}

#[test]
fn the_lines_of_sd910_do_not_change_with_the_finding() {
    let r = flow();
    merge_side(&r);
    let (_, _, before) = found(&r);
    edit(&r, SPEC, spec_rule);
    let (_, lines, after) = found(&r);
    assert_eq!(lines.len(), 1, "{after}");
    assert_eq!(sd910(&before).len(), sd910(&after).len(), "{after}");
    for l in sd910(&before) {
        assert!(after.contains(l.trim_end()), "{l}\n{after}");
    }
}

#[test]
fn a_new_approval_after_the_merge_covers_the_edit_before_it() {
    // The base tree approves the 3 artifacts. The edit differs from it, but the
    // new approval commit of the line approves the edit.
    let r = based(&config("standard", BRANCH, ""));
    edit(&r, SPEC, spec_rule);
    merge_side(&r);
    assert!(one(&r).contains("base tree"));
    edit(&r, SPEC, |t| t.replace("status: approved", "status: draft"));
    step(
        &r,
        APPROVER,
        "approve spec again",
        &[(
            SPEC,
            &r.read(SPEC).replace("status: draft", "status: approved"),
        )],
    );
    none(&r);
    edit(&r, SPEC, |t| format!("{t}\nRule 3: one more.\n"));
    let line = one(&r);
    let sha = r.git_out(&["log", "--format=%h", "--grep", "approve spec again", "-1"]);
    assert!(line.contains(&sha[..7]), "{line}");
}

#[test]
fn an_edit_that_the_merged_branch_brings_is_a_finding() {
    let r = flow();
    r.git(&["checkout", "-q", "-b", "side", "feature"]);
    edit(&r, SPEC, spec_rule);
    r.git(&["checkout", "-q", "feature"]);
    step(&r, AGENT, "feature work", &[("other.txt", "other\n")]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    let line = one(&r);
    assert!(line.starts_with(&format!("{SPEC}:")), "{line}");
}

#[test]
fn an_approval_commit_that_only_the_merged_branch_brings_is_not_counted() {
    // The limit of the first-parent line: the merged branch approved the spec,
    // and the branch took it in. SD910 reports reason 6, and SD943 has no
    // approved text.
    let r = start(&config("standard", BRANCH, ""));
    step(&r, AGENT, "intent draft", &[(INTENT, &intent("draft"))]);
    step(
        &r,
        APPROVER,
        "approve intent",
        &[(INTENT, &intent("accepted"))],
    );
    r.git(&["checkout", "-q", "-b", "side", "feature"]);
    step(&r, AGENT, "spec draft", &[(SPEC, &spec("draft"))]);
    step(&r, APPROVER, "approve spec", &[(SPEC, &spec("approved"))]);
    r.git(&["checkout", "-q", "feature"]);
    step(&r, AGENT, "feature work", &[("other.txt", "other\n")]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    edit(&r, SPEC, spec_rule);
    let (code, lines, out) = found(&r);
    assert_eq!(code, 1, "{out}");
    assert!(lines.is_empty(), "{out}");
    assert!(sd910(&out).iter().any(|l| l.contains("reason 6")), "{out}");
}

#[test]
fn a_merge_of_the_base_keeps_the_finding() {
    let r = flow();
    r.git(&["checkout", "-q", "main"]);
    step(&r, AGENT, "main moves", &[("README.md", "# Valves\n")]);
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge main", "main"]);
    edit(&r, SPEC, spec_rule);
    let (code, lines, out) = found(&r);
    assert_eq!(code, 1, "{out}");
    assert_eq!(lines.len(), 1, "{out}");
}

#[test]
fn a_merge_of_a_newer_base_than_the_checked_one_does_not_hide_an_edit() {
    // `--base` names an older commit of `main`. The merge takes a newer commit
    // of `main`, which is no commit of that base, so SD910 reports reason 6.
    let r = flow();
    r.git(&["branch", "stale", "main"]);
    r.git(&["checkout", "-q", "main"]);
    step(&r, AGENT, "main moves", &[("README.md", "# Valves\n")]);
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge main", "main"]);
    edit(&r, SPEC, spec_rule);
    let (code, out, _) = r.run(&["check", "--base", "stale"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("reason 6"), "{out}");
    assert_eq!(sd943(&out).len(), 1, "{out}");
}

#[test]
fn with_approval_base_a_merge_of_another_branch_changes_nothing() {
    let r = based(&config("standard", "approval = \"base\"\n", ""));
    merge_side(&r);
    edit(&r, SPEC, spec_rule);
    let line = one(&r);
    assert!(line.contains("base tree"), "{line}");
}

#[test]
fn a_new_approval_after_a_merged_draft_is_the_approved_text() {
    // The branch approved the spec. A merged branch sets it to `draft` and edits
    // it. An approver then approves it again on the branch itself: the way out
    // of SD943 is followed, so no finding is left.
    let r = flow();
    r.git(&["checkout", "-q", "-b", "side", "feature"]);
    edit(&r, SPEC, |t| {
        spec_rule(&t.replace("status: approved", "status: draft"))
    });
    r.git(&["checkout", "-q", "feature"]);
    step(&r, AGENT, "feature work", &[("other.txt", "other\n")]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    // The draft has no approved text.
    none(&r);
    step(
        &r,
        APPROVER,
        "approve spec again",
        &[(
            SPEC,
            &r.read(SPEC).replace("status: draft", "status: approved"),
        )],
    );
    let (code, lines, out) = found(&r);
    assert_eq!(code, 1, "{out}");
    assert!(lines.is_empty(), "{out}");
    assert!(sd910(&out).iter().any(|l| l.contains("reason 6")), "{out}");
    // A later edit is a finding, and the new approval commit is its text.
    edit(&r, SPEC, |t| format!("{t}\nRule 3: one more.\n"));
    let sha = r.git_out(&["log", "--format=%h", "--grep", "approve spec again", "-1"]);
    let line = one(&r);
    assert!(line.contains(&sha[..7]), "{line}");
}

#[test]
fn the_test_merge_of_a_code_host_does_not_hide_an_edit() {
    // The default checkout of a pull request is a merge commit: the base is its
    // first parent, and the branch is its second parent. The branch has a merge
    // of another branch, so SD910 reports reason 6, and the line of SD943 starts
    // at the tip of the branch, not at the test merge.
    let r = flow();
    merge_side(&r);
    edit(&r, SPEC, spec_rule);
    r.git(&["checkout", "-q", "-b", "merge-ref", "main"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "test merge", "feature"]);
    let (code, lines, out) = found(&r);
    assert_eq!(code, 1, "{out}");
    assert!(sd910(&out).iter().any(|l| l.contains("reason 6")), "{out}");
    assert_eq!(lines.len(), 1, "{out}");
    let sha = r.git_out(&[
        "log",
        "--format=%h",
        "--grep",
        "approve spec",
        "-1",
        "feature",
    ]);
    assert!(lines[0].contains(&sha[..7]), "{}", lines[0]);
}

// ADR 0058: the line, the shown text and the free task fields.

/// The number of the line of `needle` in the file at `path`, from 1.
fn line_of(r: &Repo, path: &str, needle: &str) -> usize {
    r.read(path)
        .lines()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line with `{needle}`"))
        + 1
}

/// The line that the finding names.
fn named(line: &str, path: &str) -> usize {
    line.strip_prefix(&format!("{path}:"))
        .and_then(|rest| rest.split(':').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("no line number: {line}"))
}

/// The text after `the first change is `, up to the closing mark.
fn first_change(line: &str) -> &str {
    let rest = line
        .split("the first change is `")
        .nth(1)
        .expect("a change");
    rest.split("`; ").next().expect("an end")
}

/// A plan with a task of 3 lines: its first line is the line `t1`.
fn long_plan(text: &str) -> String {
    format!(
        "---\nstatus: approved\n---\n# Valve timeout\n\n## Files\n\n- `src/valves.py` The valves.\n\n## Order\n\n- [ ] t1: Close the valve.\n  Files: `src/valves.py`.\n  Verify: {text}.\n- [ ] t2: Check it. Files: `src/valves.py`. Verify: the check passes.\n\n## Risks\n\n- A slow sensor.\n"
    )
}

fn plan_flow(plan_text: &dyn Fn(&str) -> String) -> Repo {
    let r = start(&config("standard", BRANCH, ""));
    step(&r, AGENT, "intent draft", &[(INTENT, &intent("draft"))]);
    step(
        &r,
        APPROVER,
        "approve intent",
        &[(INTENT, &intent("accepted"))],
    );
    step(&r, AGENT, "spec draft", &[(SPEC, &spec("draft"))]);
    step(&r, APPROVER, "approve spec", &[(SPEC, &spec("approved"))]);
    step(&r, AGENT, "plan draft", &[(PLAN, &plan_text("draft"))]);
    step(
        &r,
        APPROVER,
        "approve plan",
        &[(PLAN, &plan_text("approved"))],
    );
    r
}

#[test]
fn a_change_in_a_later_line_of_a_task_names_that_line() {
    let r = plan_flow(&|status| long_plan("the test passes").replace("approved", status));
    let t1 = line_of(&r, PLAN, "t1: Close");
    // The change is in the 3rd line of the task, and a tick is on its 1st line.
    edit(&r, PLAN, |t| {
        t.replace("- [ ] t1", "- [x] t1")
            .replace("the test passes.", "the test passes and more.")
    });
    let line = one(&r);
    assert_eq!(named(&line, PLAN), t1 + 2, "{line}");
    assert!(line.contains("the test passes and more."), "{line}");
    // The change is in the 2nd line.
    let r = plan_flow(&|status| long_plan("the test passes").replace("approved", status));
    edit(&r, PLAN, |t| {
        t.replace("Files: `src/valves.py`.\n", "Files: `src/other.py`.\n")
    });
    assert_eq!(named(&one(&r), PLAN), t1 + 1);
    // The change is in the 1st line.
    let r = plan_flow(&|status| long_plan("the test passes").replace("approved", status));
    edit(&r, PLAN, |t| {
        t.replace("Close the valve.", "Open the valve.")
    });
    assert_eq!(named(&one(&r), PLAN), t1);
}

#[test]
fn a_line_that_loses_or_gains_words_at_its_end_is_named_and_not_the_next_line() {
    // A line of the task is cut or extended at its end, and more lines follow:
    // its text is a start of the approved task, and the line is still the line.
    let cases: [(&str, &str, usize); 5] = [
        ("Close the valve.\n", "Close the\n", 0),
        ("Close the valve.\n", "Close\n", 0),
        ("Close the valve.\n", "Close the valve. Files:\n", 0),
        (
            "  Files: `src/valves.py`.\n",
            "  Files: `src/valves.py`. Verify:\n",
            1,
        ),
        ("  Verify: the test passes.\n", "  Verify: the test\n", 2),
    ];
    for (from, to, at) in cases {
        let r = plan_flow(&|status| long_plan("the test passes").replace("approved", status));
        let t1 = line_of(&r, PLAN, "t1: Close");
        edit(&r, PLAN, |t| t.replace(from, to));
        let line = one(&r);
        assert_eq!(named(&line, PLAN), t1 + at, "{from:?} to {to:?}: {line}");
    }
}

#[test]
fn a_free_edit_before_the_change_in_a_task_does_not_move_the_line() {
    let r = plan_flow(&|status| long_plan("the test passes").replace("approved", status));
    let t1 = line_of(&r, PLAN, "t1: Close");
    edit(&r, PLAN, |t| {
        t.replace(
            "  Files: `src/valves.py`.\n",
            "  Actual: 2.5. Files: `src/valves.py`.\n",
        )
        .replace("the test passes.", "the test fails.")
    });
    assert_eq!(named(&one(&r), PLAN), t1 + 2);
}

#[test]
fn a_task_that_lost_its_last_line_names_its_last_line() {
    let r = plan_flow(&|status| long_plan("the test passes").replace("approved", status));
    let t1 = line_of(&r, PLAN, "t1: Close");
    edit(&r, PLAN, |t| t.replace("\n  Verify: the test passes.", ""));
    assert_eq!(named(&one(&r), PLAN), t1 + 1);
}

/// A spec of 70 lines: line `n` is `Rule n`.
fn long_spec(status: &str) -> String {
    let mut t = format!(
        "---\nstatus: {status}\n---\n# Valve timeout\n\n## Delta\n\nNone. The rule is in this file.\n\n"
    );
    for n in 1..=60 {
        t.push_str(&format!(
            "Rule {n}: the controller closes the valve of bed {n}.\n"
        ));
    }
    t
}

fn spec_flow(crlf: bool) -> Repo {
    let text = |status: &str| {
        let t = long_spec(status);
        if crlf { t.replace('\n', "\r\n") } else { t }
    };
    let r = start(&config("standard", BRANCH, ""));
    step(&r, AGENT, "intent draft", &[(INTENT, &intent("draft"))]);
    step(
        &r,
        APPROVER,
        "approve intent",
        &[(INTENT, &intent("accepted"))],
    );
    step(&r, AGENT, "spec draft", &[(SPEC, &text("draft"))]);
    step(&r, APPROVER, "approve spec", &[(SPEC, &text("approved"))]);
    r
}

/// A named edit of the text, and the line that the finding must name.
type Case = (&'static str, Box<dyn Fn(&str) -> String>, usize);

#[test]
fn the_line_is_the_line_of_the_file_as_an_editor_shows_it() {
    for crlf in [false, true] {
        let eol = if crlf { "\r\n" } else { "\n" };
        let cases: [Case; 6] = [
            (
                "the first line of the body",
                Box::new(|t| t.replace("# Valve timeout", "# Valve timeouts")),
                4,
            ),
            (
                "a line in the middle",
                Box::new(|t| {
                    t.replace("closes the valve of bed 30.", "closes the valve of bed 31.")
                }),
                9 + 30,
            ),
            (
                "the last line",
                Box::new(|t| t.replace("of bed 60.", "of bed 61.")),
                9 + 60,
            ),
            (
                "a line that is added",
                Box::new(|t| t.replace("Rule 40: ", "Rule 39b: new.\nRule 40: ")),
                9 + 40,
            ),
            (
                "a line that is removed",
                Box::new(|t| {
                    t.replace("Rule 40: the controller closes the valve of bed 40.\n", "")
                }),
                9 + 40,
            ),
            (
                "a line that is added at the end",
                Box::new(|t| format!("{t}Rule 61: the last.\n")),
                9 + 61,
            ),
        ];
        for (what, f, want) in cases {
            let r = spec_flow(crlf);
            edit(&r, SPEC, |t| {
                let lf = t.replace("\r\n", "\n");
                let out = f(&lf);
                if crlf { out.replace('\n', "\r\n") } else { out }
            });
            let line = one(&r);
            assert_eq!(
                named(&line, SPEC),
                want,
                "{what} (crlf {crlf}, {eol:?}): {line}"
            );
        }
    }
}

#[test]
fn a_change_of_blank_lines_only_names_the_next_line_of_the_body() {
    let r = spec_flow(false);
    // 2 blank lines come before the rule, so a line that the body has does not move.
    edit(&r, SPEC, |t| t.replace("Rule 10: ", "\n\nRule 10: new. "));
    let line = one(&r);
    assert_eq!(named(&line, SPEC), 9 + 10 + 2, "{line}");
}

/// The finding for a spec that has `old` as its last line, when `f` edits the
/// file.
fn edited_last_line(old: &str, f: impl Fn(&str) -> String) -> String {
    let r = start(&config("standard", BRANCH, ""));
    let text = |status: &str| format!("{}{old}\n", long_spec(status));
    step(&r, AGENT, "intent draft", &[(INTENT, &intent("draft"))]);
    step(
        &r,
        APPROVER,
        "approve intent",
        &[(INTENT, &intent("accepted"))],
    );
    step(&r, AGENT, "spec draft", &[(SPEC, &text("draft"))]);
    step(&r, APPROVER, "approve spec", &[(SPEC, &text("approved"))]);
    edit(&r, SPEC, f);
    one(&r)
}

#[test]
fn a_change_at_the_end_of_a_long_line_shows_the_end_with_40_characters_before_it() {
    let old = format!("Rule 61: {}END", "a".repeat(100));
    let msg = edited_last_line(&old, |t| t.replace(&old, &format!("{old} Tail.")));
    let want = format!("...{}END Tail.", "a".repeat(37));
    assert_eq!(first_change(&msg), want, "{msg}");
    assert_eq!(named(&msg, SPEC), 9 + 61, "{msg}");
}

#[test]
fn a_change_in_the_middle_shows_40_characters_on_each_side() {
    let (x, y) = ("x".repeat(100), "y".repeat(100));
    let old = format!("Rule 61: {x}MID{y}");
    let msg = edited_last_line(&old, |t| t.replace("MID", "MIDDLE"));
    let want = format!("...{}MIDDLE{}...", "x".repeat(37), "y".repeat(40));
    // The part that differs is `DLE`: the 40 characters before it end with `MID`.
    assert_eq!(first_change(&msg), want, "{msg}");
}

#[test]
fn the_window_cuts_at_a_character_and_not_at_a_byte() {
    let old = format!(
        "Rule 61: {}A{}",
        "\u{e9}".repeat(60),
        "\u{fc}\u{1f600}".repeat(30)
    );
    let msg = edited_last_line(&old, |t| t.replace('A', "B"));
    let want = format!(
        "...{}B{}...",
        "\u{e9}".repeat(40),
        "\u{fc}\u{1f600}".repeat(20)
    );
    assert_eq!(first_change(&msg), want, "{msg}");
}

#[test]
fn a_line_that_is_shorter_than_the_window_is_shown_whole() {
    let msg = edited_last_line("Rule 61: short.", |t| t.replace("short.", "short!"));
    assert_eq!(first_change(&msg), "Rule 61: short!", "{msg}");
}

#[test]
fn a_part_that_differs_and_is_longer_than_200_characters_is_cut() {
    let msg = edited_last_line("Rule 61: a.", |t| {
        t.replace("Rule 61: a.", &format!("Rule 61: {}", "z".repeat(300)))
    });
    assert_eq!(
        first_change(&msg),
        format!("Rule 61: {}...", "z".repeat(200)),
        "{msg}"
    );
}

#[test]
fn an_added_line_shows_its_first_200_characters_and_a_lost_line_shows_the_approved_line() {
    let r = spec_flow(false);
    let added = format!("Rule 41: {}", "q".repeat(300));
    edit(&r, SPEC, |t| {
        t.replace("Rule 41: ", &format!("{added}\nRule 41: "))
    });
    let msg = one(&r);
    assert_eq!(first_change(&msg), format!("{}...", &added[..200]), "{msg}");
    assert_eq!(named(&msg, SPEC), 9 + 41, "{msg}");
    let r = spec_flow(false);
    edit(&r, SPEC, |t| {
        t.replace("Rule 41: the controller closes the valve of bed 41.\n", "")
    });
    let msg = one(&r);
    assert_eq!(
        first_change(&msg),
        "(a line of the approved text is gone) Rule 41: the controller closes the valve of bed 41.",
        "{msg}"
    );
    assert_eq!(named(&msg, SPEC), 9 + 41, "{msg}");
}

#[test]
fn a_block_of_added_or_lost_lines_names_its_first_line() {
    let r = spec_flow(false);
    edit(&r, SPEC, |t| {
        t.replace(
            "Rule 41: ",
            "Rule 40b: first.\nRule 40c: second.\nRule 41: ",
        )
    });
    let msg = one(&r);
    assert_eq!(first_change(&msg), "Rule 40b: first.", "{msg}");
    assert_eq!(named(&msg, SPEC), 9 + 41, "{msg}");
    assert!(msg.contains("2 lines differ"), "{msg}");
    let r = spec_flow(false);
    edit(&r, SPEC, |t| {
        t.replace("Rule 41: the controller closes the valve of bed 41.\n", "")
            .replace("Rule 42: the controller closes the valve of bed 42.\n", "")
    });
    let msg = one(&r);
    assert_eq!(
        first_change(&msg),
        "(a line of the approved text is gone) Rule 41: the controller closes the valve of bed 41.",
        "{msg}"
    );
    assert_eq!(named(&msg, SPEC), 9 + 41, "{msg}");
}

/// A plan whose task has a field `Notes:` and, at its end, a field `State:`.
/// `Notes:` is no label of a task, so its text is part of the value of `Verify:`.
fn state_plan(status: &str, state: &str, notes: &str) -> String {
    format!(
        "---\nstatus: {status}\n---\n# Valve timeout\n\n## Files\n\n- `src/valves.py` The valves.\n\n## Order\n\n- [ ] t1: Close the valve. Files: `src/valves.py`. Verify: the test passes. Notes: {notes}. State: {state}.\n\n## Risks\n\n- A slow sensor.\n"
    )
}

fn state_flow(keys: &str) -> Repo {
    let r = start(&config("standard", &format!("{BRANCH}{keys}"), ""));
    step(&r, AGENT, "intent draft", &[(INTENT, &intent("draft"))]);
    step(
        &r,
        APPROVER,
        "approve intent",
        &[(INTENT, &intent("accepted"))],
    );
    step(&r, AGENT, "spec draft", &[(SPEC, &spec("draft"))]);
    step(&r, APPROVER, "approve spec", &[(SPEC, &spec("approved"))]);
    step(
        &r,
        AGENT,
        "plan draft",
        &[(PLAN, &state_plan("draft", "todo", "a"))],
    );
    step(
        &r,
        APPROVER,
        "approve plan",
        &[(PLAN, &state_plan("approved", "todo", "a"))],
    );
    r
}

#[test]
fn an_edit_of_a_state_field_is_a_finding_by_default() {
    let r = state_flow("");
    edit(&r, PLAN, |t| t.replace("State: todo", "State: doing"));
    let line = one(&r);
    assert_eq!(named(&line, PLAN), 12, "{line}");
}

#[test]
fn a_listed_field_is_free_when_the_base_lists_it_too() {
    let r = state_flow("free-task-fields = [\"State:\"]\n");
    edit(&r, PLAN, |t| t.replace("State: todo", "State: doing"));
    none(&r);
    // Another field is still compared.
    edit(&r, PLAN, |t| t.replace("Notes: a.", "Notes: b."));
    let line = one(&r);
    assert_eq!(named(&line, PLAN), 12, "{line}");
}

#[test]
fn a_field_in_the_middle_of_a_task_ends_at_the_next_label() {
    let r = state_flow("free-task-fields = [\"State:\"]\n");
    // The text after the field and before `Verify:` is no part of the field.
    edit(&r, PLAN, |t| {
        t.replace(
            "Files: `src/valves.py`. Verify:",
            "State: later. Files: `src/valves.py`. Verify:",
        )
    });
    none(&r);
    edit(&r, PLAN, |t| {
        t.replace("the test passes.", "the test fails.")
    });
    assert_eq!(named(&one(&r), PLAN), 12);
}

#[test]
fn a_key_that_only_the_head_has_frees_nothing() {
    let r = state_flow("");
    let cfg = r.read("spec-dna.toml");
    let with_key = cfg.replace(
        "gate = \"block\"\n",
        "gate = \"block\"\nfree-task-fields = [\"State:\"]\n",
    );
    assert_ne!(cfg, with_key);
    step(&r, AGENT, "key", &[("spec-dna.toml", &with_key)]);
    edit(&r, PLAN, |t| t.replace("State: todo", "State: doing"));
    let line = one(&r);
    assert_eq!(named(&line, PLAN), 12, "{line}");
}

#[test]
fn the_list_does_not_free_a_label_in_a_code_span_or_in_the_middle_of_a_word() {
    let r = state_flow("free-task-fields = [\"State:\"]\n");
    edit(&r, PLAN, |t| {
        t.replace("Notes: a.", "Notes: a. `State: x` and XState: y")
    });
    one(&r);
}
