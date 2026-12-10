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
    assert_eq!(code, 0, "{out}{err}");
    let calls = std::fs::read_to_string(&log).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&aux);
    (calls.lines().count(), out)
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
