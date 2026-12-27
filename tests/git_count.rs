//! A test of the git commands that `status` and `next` run for a record that is
//! stale (change `base-check-git`). A stale record makes the record item ask
//! whether `accept --follow-up` would refuse, and that check once read again what
//! the item had read. The test puts a program `git` first on `PATH`: it logs each
//! call and runs the real `git`. The fixtures use example names only.

#![cfg(unix)]

mod common;

use common::*;

const SLUG: &str = "valve-timeout";
const RECORD: &str = "docs/intent/valve-timeout/acceptance.toml";
const CODE: &str = "src/valves.py";
const TEST: &str = "tests/test_valves.py";
const REQ: &str = "docs/requirements/valves.md";

const VALVES: &str = "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **overflow**: When a bed overflows, the controller SHALL close the valve of that bed.\n";
const CODE_OLD: &str = "def close_valve(bed):\n    bed.valve_open = False\n";
const CODE_NEW: &str = "def close_valve(bed):\n    bed.valve_open = False\n\n\ndef on_sensor_timeout(bed):\n    close_valve(bed)\n";
const TEST_OLD: &str = "# covers: requirements/valves#overflow\ndef test_overflow():\n    ...\n";
const TEST_NEW: &str = "# covers: requirements/valves#overflow\ndef test_overflow():\n    ...\n\n\n# covers: requirements/valves#sensor-timeout\ndef test_sensor_timeout():\n    ...\n";

const INTENT_TEXT: &str = "---\nstatus: accepted\nclass: routine\n---\n# Valve timeout\n\n## Intent\n\nClose the valve when a sensor times out.\n\n## Why now\n\nA valve stayed open.\n\n## Out of scope\n\n- An alarm.\n";
const SPEC_TEXT: &str = "---\nstatus: approved\n---\n# Valve timeout\n\n## Delta\n\n- ADD requirements/valves#sensor-timeout: When a sensor gives no value for 60 seconds, the controller SHALL close the valve of its bed.\n\n## Interfaces\n\nNone.\n\n## Decisions\n\nNone.\n\n## Concerns\n\n- [x] A slow sensor. Resolution: 60 seconds.\n\n## Open questions\n\n- [x] Does the valve reopen? Answer: no.\n";
const PLAN_TEXT: &str = "---\nstatus: approved\n---\n# Valve timeout\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n\n## Order\n\n- [x] t1: Close the valve. Files: `src/valves.py`. Verify: the test passes.\n\n## Risks\n\n- A slow sensor.\n\n## Proof\n\nThe test covers `requirements/valves#sensor-timeout`.\n";

fn config() -> String {
    "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\nacceptance-for = \"all\"\ngate = \"block\"\n\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\n\n[harness]\nlevel = \"lean\"\nskills = [\"review\"]\n".to_string()
}

/// A branch with the plan, the code and a committed record with one note on
/// `src/valves.py`, then a fix of that path: the record is stale, and the cause
/// is the code of the branch.
fn stale_by_a_fix() -> Repo {
    stale_with_a_note_on(CODE)
}

/// `stale_by_a_fix` with the note on `note`. With a path that the fix does not
/// change, `accept --follow-up` refuses.
fn stale_with_a_note_on(note: &str) -> Repo {
    let r = Repo::with_config(&config());
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write("README.md", "# Project\n");
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write("docs/intent/valve-timeout/intent.md", INTENT_TEXT);
    r.write("docs/intent/valve-timeout/spec.md", SPEC_TEXT);
    r.write("docs/intent/valve-timeout/plan.md", PLAN_TEXT);
    r.commit("plan");
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    r.commit("code");
    let (code, out, err) = r.run(&["accept", SLUG, "--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = r.run(&["accept", SLUG, "--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    let hash = out.lines().last().unwrap().strip_prefix("brief ").unwrap();
    let text = r
        .read(RECORD)
        .replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
        .replace("result = \"pending\"", "result = \"accepted\"");
    r.write(
        RECORD,
        &format!(
            "{text}\n[[attempt]]\nacceptor = 1\ntext = \"Sent a NaN value.\"\noutcome = \"held\"\n\n[[finding]]\nacceptor = 1\nseverity = \"note\"\npath = \"{note}\"\nline = 3\ntext = \"The constant has no unit.\"\n"
        ),
    );
    r.commit("record");
    r.write(CODE, &format!("{CODE_NEW}\n# the unit is seconds\n"));
    r.commit("fix");
    r
}

/// The number of `git` programs that the command starts. The program `git` in
/// `shim` logs one line for each call and then runs the real one.
fn git_calls(r: &Repo, args: &[&str]) -> (usize, String) {
    let (calls, code, out, err) = git_calls_any(r, args);
    assert_eq!(code, 0, "{out}{err}");
    (calls, out)
}

/// Like `git_calls`, for a command that can exit with code 1. It returns the
/// number of programs, the exit code, stdout and stderr.
fn git_calls_any(r: &Repo, args: &[&str]) -> (usize, i32, String, String) {
    // Outside the repository, so that the program and its log are no untracked file
    // of the tree that the command reads.
    // The name of the repository keeps 2 tests of this binary apart.
    let repo = r.dir.file_name().unwrap().to_string_lossy();
    let aux = r
        .dir
        .with_file_name(format!("git-count-{}-{repo}", std::process::id()));
    let shim = aux.join("shim");
    let log = aux.join("calls.log");
    let real = std::env::var_os("PATH")
        .and_then(|p| {
            std::env::split_paths(&p)
                .map(|d| d.join("git"))
                .find(|f| f.is_file())
        })
        .expect("git is on PATH");
    stub_bin(
        &shim,
        "git",
        &format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
            log.display(),
            real.display()
        ),
    );
    let _ = std::fs::remove_file(&log);
    let path = path_with(&shim);
    let (code, out, err) = r.run_env(args, &[("PATH", &path)], &[]);
    let calls = std::fs::read_to_string(&log).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&aux);
    (calls.lines().count(), code, out, err)
}

/// The cost of the state with a stale record, in git programs. A change that adds
/// a git call to this state must raise a number here, and say why in its commit.
/// The limits are the numbers of this fixture after the change `base-check-git`,
/// plus 1: the staleness check asks git which of the paths that the branch changed
/// the base changed too. Before `base-check-git`, the check for a base follow-up
/// read the reasons of SD929 and the list of edited paths again, and `status` ran
/// 82 programs, `next` 83.
#[test]
fn a_stale_record_costs_status_and_next_no_repeated_check() {
    let r = stale_by_a_fix();
    let (status, _) = git_calls(&r, &["status"]);
    let (next, out) = git_calls(&r, &["next", SLUG]);
    // The state is the one with a follow-up: the check ran to its end.
    assert!(out.contains("--follow-up --brief"), "{out}");
    // `next` names the follow-up exactly when the command does not refuse.
    let (code, out, err) = r.run(&["accept", SLUG, "--follow-up", "--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    // A program `git` that logs nothing would pass the limits below.
    assert!(status > 0 && next > 0, "no git program was counted");
    assert!(status <= 69, "status runs {status} git programs");
    assert!(next <= 70, "next runs {next} git programs");
}

/// The same cost where `accept --follow-up` refuses: the check reads the paths that
/// the base and the branch both changed once, not once for the refusal and again
/// for the item.
#[test]
fn a_refused_follow_up_costs_status_and_next_no_second_read() {
    let r = stale_with_a_note_on("README.md");
    let (status, _) = git_calls(&r, &["status"]);
    let (next, out) = git_calls(&r, &["next", SLUG]);
    assert!(out.contains("delete it, commit"), "{out}");
    assert!(status > 0 && next > 0, "no git program was counted");
    assert!(
        status <= STATUS_REFUSED,
        "status runs {status} git programs"
    );
    assert!(next <= NEXT_REFUSED, "next runs {next} git programs");
}

const STATUS_REFUSED: usize = 68;
const NEXT_REFUSED: usize = 69;

/// A branch of a project with one document in force of each of 5 types. Its
/// diff edits the text of 2 of them: no document is deleted, moved or retyped.
fn a_text_edit_of_documents_in_force() -> Repo {
    let r = Repo::with_config(
        "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\n\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n",
    );
    r.write(REQ, VALVES);
    for (path, body) in [
        (
            "docs/decisions/valve-kind.md",
            "status: accepted\n---\n# Valve kind\n\n## Decision Outcome\n\nUse a ball valve.\n",
        ),
        (
            "docs/rules/power.md",
            "status: active\n---\n# Power\n\n## Rules\n\n- **shut**: Each valve SHALL shut on a power loss.\n",
        ),
        (
            "docs/interfaces/bus.md",
            "status: active\n---\n# Bus\n\nThe bus.\n",
        ),
        (
            "docs/procedures/flush.md",
            "status: active\n---\n# Flush\n\nOpen the inlet.\n",
        ),
    ] {
        r.write(path, &format!("---\n{body}"));
    }
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    for path in ["docs/interfaces/bus.md", "docs/procedures/flush.md"] {
        r.write(path, &format!("{}\nOne more line.\n", r.read(path)));
    }
    r.commit("text");
    r
}

/// Rule 13 of the change `in-force-ended`: SD205 starts no git program. The
/// numbers are the numbers of `check` before the code SD205 exists.
#[test]
fn a_diff_that_ends_no_document_costs_check_no_new_git_program() {
    let r = a_text_edit_of_documents_in_force();
    let (calls, _) = git_calls(&r, &["check", "--base", "main"]);
    // A program `git` that logs nothing would pass the limit below.
    assert!(calls > 0, "no git program was counted");
    assert!(calls <= CHECK_TEXT, "check runs {calls} git programs");
    // With a change of spec-dna.toml, `check` reads the base with its own
    // configuration, which is the path of rule 8. The change is alone (SD503).
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "feature"]);
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    let config = r.read("spec-dna.toml");
    r.write("spec-dna.toml", &format!("{config}\n# The roots stay.\n"));
    r.commit("comment");
    let (calls, _) = git_calls(&r, &["check", "--base", "main"]);
    assert!(calls > 0, "no git program was counted");
    assert!(
        calls <= CHECK_CONFIG,
        "check runs {calls} git programs after a change of spec-dna.toml"
    );
}

const CHECK_TEXT: usize = 22;
const CHECK_CONFIG: usize = 26;

/// A project with `docs` documents of 2 requirements each. A change `drop` has a
/// `draft` spec with a line `REMOVE` for the first requirement of each one. With
/// `approval = "branch"`, an approver approves the spec, and then one commit
/// drops the first requirement of each document (`ended` documents).
fn ended_requirements(docs: usize, ended: bool) -> Repo {
    let owner = "owner@example.org";
    let r = Repo::with_config(&format!(
        "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\napproval = \"branch\"\napprovers = [\"{owner}\"]\n\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\n"
    ));
    let doc = |n: usize, first: bool| {
        let one = format!("- **one-{n}**: The pump {n} SHALL run.\n");
        let two = format!("- **two-{n}**: The pump {n} SHALL stop.\n");
        format!(
            "---\nstatus: active\n---\n# Pump {n}\n\n## Requirements\n\n{}{two}",
            if first { one } else { String::new() }
        )
    };
    for n in 1..=docs {
        r.write(&format!("docs/requirements/pump-{n}.md"), &doc(n, true));
    }
    r.commit("documents");
    let mut lines = String::new();
    for n in 1..=docs {
        let id = format!("requirements/pump-{n}#one-{n}");
        let (code, out, err) = r.run(&["show", &id, "--json"]);
        assert_eq!(code, 0, "{out}{err}");
        let hash = out.split("\"hash\":\"").nth(1).unwrap();
        lines.push_str(&format!(
            "- REMOVE {id}@{}\n",
            hash.split('"').next().unwrap()
        ));
    }
    r.write(
        "docs/intent/drop/intent.md",
        "---\nstatus: accepted\nclass: routine\n---\n# Drop\n\n## Intent\n\nDrop.\n",
    );
    r.write(
        "docs/intent/drop/spec.md",
        &format!("---\nstatus: draft\n---\n# Drop\n\n## Delta\n\n{lines}"),
    );
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "work"]);
    let spec = r.read("docs/intent/drop/spec.md");
    r.write(
        "docs/intent/drop/spec.md",
        &spec.replacen("status: draft", "status: approved", 1),
    );
    r.commit_env("approve the spec", &[("GIT_AUTHOR_EMAIL", owner)]);
    if ended {
        for n in 1..=docs {
            r.write(&format!("docs/requirements/pump-{n}.md"), &doc(n, false));
        }
    } else {
        r.write(
            "docs/intent/drop/intent.md",
            &format!("{}\nMore.\n", r.read("docs/intent/drop/intent.md")),
        );
    }
    r.commit("work");
    r
}

/// The cost of `check` where documents end under `approval = "branch"`: the texts
/// of the approved spec are read once for all of them, not once for each one.
#[test]
fn ended_requirements_under_approval_branch_cost_few_git_programs() {
    let (none, _, _, _) =
        git_calls_any(&ended_requirements(8, false), &["check", "--base", "main"]);
    let r = ended_requirements(8, true);
    let (few, code, out, err) = git_calls_any(&r, &["check", "--base", "main"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD205"), "{out}");
    let (many, code, out, err) =
        git_calls_any(&ended_requirements(16, true), &["check", "--base", "main"]);
    assert_eq!(code, 0, "{out}{err}");
    // The ended documents add a constant number of programs: the walk of the
    // commits and one read of the texts (37 against 29 when this test was written).
    assert!(
        few <= none + 8,
        "8 ended documents run {few} programs, no ended document {none}"
    );
    assert!(
        many <= few,
        "16 ended documents run {many} programs, 8 run {few}"
    );
}

/// Rule 8 of the change `folder-without-finish`: a diff with no deleted change
/// folder starts no new git program. The number is the number of `check` before
/// the rule exists.
#[test]
fn a_diff_that_deletes_no_change_folder_costs_check_no_new_git_program() {
    let r = ended_requirements(2, false);
    let (calls, _, _, _) = git_calls_any(&r, &["check", "--base", "main"]);
    assert!(calls > 0, "no git program was counted");
    assert!(calls <= CHECK_NO_DELETE, "check runs {calls} git programs");
}

/// 29 before SD943. The diff of this fixture edits an accepted intent, so SD943
/// reads its text in the base tree with 1 program (ADR 0057).
const CHECK_NO_DELETE: usize = 30;

/// A project with a started change and its plan on `main`, a commit after it on
/// the branch, and then 1 commit with `edit` and an edit of `spec-dna.toml`.
fn configuration_and(edit: &str) -> Repo {
    let r = ended_requirements(2, false);
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "work"]);
    r.write("README.md", "Read me.\n");
    r.write("AGENTS.md", "Agents.\n");
    r.write(
        "docs/decisions/timer.md",
        "---\ntype: decision\nstatus: proposed\n---\n# Timer\n\n## Context\n\nA timer.\n",
    );
    r.write(
        "docs/intent/drop/plan.md",
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `README.md`\n\n## Order\n\n- [ ] t1: Write.\n",
    );
    let config = r.read("spec-dna.toml");
    if edit == "upgrade" {
        let pin = format!("spec-dna = \"{VERSION}\"");
        r.write(
            "spec-dna.toml",
            &config.replacen(&pin, "spec-dna = \"0.7.1\"", 1),
        );
    }
    r.commit("more documents");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "work"]);
    r.git(&["merge", "-q", "--ff-only", "main"]);
    r.write("notes.txt", "a commit before the edit\n");
    r.commit("before");
    let change = |path: &str, from: &str, to: &str| {
        let text = r.read(path);
        assert!(text.contains(from), "{path}: {text}");
        r.write(path, &text.replacen(from, to, 1));
    };
    match edit {
        "readme" => change("README.md", "me.", "me first."),
        "decision" => change("docs/decisions/timer.md", "proposed", "accepted"),
        "deleted" => std::fs::remove_file(r.dir.join("docs/requirements/pump-2.md")).unwrap(),
        "tick" => change("docs/intent/drop/plan.md", "- [ ]", "- [x]"),
        "upgrade" => change("AGENTS.md", "Agents.", "Agents!"),
        _ => {}
    }
    match edit {
        "upgrade" => r.write("spec-dna.toml", &config),
        "none" => {
            r.write(
                "spec-dna.toml",
                &config.replacen("\"three-class\"", "\"none\"", 1),
            );
            change("README.md", "me.", "me first.");
        }
        _ => r.write("spec-dna.toml", &format!("{config}\n# a comment\n")),
    }
    r.commit("edit");
    r
}

/// Rule 8 where the diff changes `spec-dna.toml`: no artifact of a change leaves
/// or changes its status, so the base is not read a second time. The numbers are
/// those of the binary before the rule, with `--base main`, with `--base HEAD~1`
/// and with no `--base`.
const CONFIGURATION_AND: [(&str, [usize; 3]); 6] = [
    ("readme", [38, 39, 31]),
    ("decision", [39, 40, 32]),
    ("deleted", [39, 40, 32]),
    // 1 program more than before SD943, which reads the approved text of the
    // plan that the diff ticks (ADR 0057).
    ("tick", [42, 42, 35]),
    ("upgrade", [35, 36, 31]),
    // Rule 8 allows this one: with the policy `none` in the head, `check`
    // reads the diff of the lifecycle base first (21 and 22 before the rule).
    ("none", [28, 30, 11]),
];

#[test]
fn an_edit_of_the_configuration_beside_a_document_costs_no_second_reading() {
    let modes: [&[&str]; 3] = [
        &["check", "--no-cache", "--base", "main"],
        &["check", "--no-cache", "--base", "HEAD~1"],
        &["check", "--no-cache"],
    ];
    let mut wrong = Vec::new();
    for (edit, limits) in CONFIGURATION_AND {
        let mut counts = [0; 3];
        for (n, args) in modes.iter().enumerate() {
            let r = configuration_and(edit);
            let (calls, _, out, err) = git_calls_any(&r, args);
            assert!(calls > 0, "no git program was counted: {out}{err}");
            counts[n] = calls;
        }
        if counts.iter().zip(limits).any(|(c, l)| *c > l) {
            wrong.push(format!("(\"{edit}\", {counts:?}), limit {limits:?}"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
