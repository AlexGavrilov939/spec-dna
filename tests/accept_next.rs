//! Tests of the item `review` of `spec-dna next` for a change that needs a record
//! (design 0.8.0, D3 item 9 and D71 item 2). In the stage `deploy`, `next` has
//! one item `review`, before `finish`, with the skill `review`. For a change that
//! needs a record, that item is the record item, and it opens again after a code
//! edit. There is no item with the skill `accept`. The fixtures use example
//! names only.

mod common;

use common::*;

const SLUG: &str = "valve-timeout";
const INTENT: &str = "docs/intent/valve-timeout/intent.md";
const SPEC: &str = "docs/intent/valve-timeout/spec.md";
const PLAN: &str = "docs/intent/valve-timeout/plan.md";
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

fn config(profile: &str) -> String {
    format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"three-class\"\nacceptance-for = \"all\"\ngate = \"block\"\n\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\n"
    )
}

fn base_files(r: &Repo) {
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write("README.md", "# Project\n");
}

fn change_files(r: &Repo) {
    r.write(INTENT, INTENT_TEXT);
    r.write(SPEC, SPEC_TEXT);
    r.write(PLAN, PLAN_TEXT);
}

fn add_code(r: &Repo) {
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    r.commit("code");
}

/// A pull request that adds the plan in one commit and the code in the next.
/// The plan is new, so the change needs a record in `standard`.
fn built(profile: &str) -> Repo {
    let r = Repo::with_config(&config(profile));
    base_files(&r);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    change_files(&r);
    r.commit("plan");
    add_code(&r);
    r
}

/// The plan is on the base, added when the pin was `pin`.
fn on_base(pin: &str) -> Repo {
    let r = Repo::new();
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{pin}\"\n{}", config("standard")),
    );
    base_files(&r);
    change_files(&r);
    r.commit("plan");
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{}", config("standard")),
    );
    r.write("README.md", "# Project, with the new pin\n");
    r.commit("move the pin");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    add_code(&r);
    r
}

fn next_text(r: &Repo) -> String {
    let (code, out, err) = r.run(&["next", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    out
}

fn next_json(r: &Repo) -> String {
    let (code, out, err) = r.run(&["next", SLUG, "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    out
}

/// The text lines of a `next` output: no header.
fn items(out: &str) -> Vec<&str> {
    out.lines().skip(2).collect()
}

/// The one item `review`, if it is the item of the record: the item of 0.7.1
/// says "review the diff against".
fn accept_line(out: &str) -> Option<&str> {
    items(out)
        .into_iter()
        .find(|l| l.ends_with("[skill: review]") && !l.contains("review the diff against"))
}

/// The note of a plan that a commit added when `spec-dna.toml` pinned 0.7.1
/// (design 0.8.1, D86), as `next` prints it after the checklist. The project has
/// no agent `acceptor`.
fn old_plan_note(r: &Repo) -> String {
    format!(
        "note: `docs/intent/valve-timeout/plan.md` was added when spec-dna.toml pinned 0.7.1, before 0.8.0, so the change needs no acceptance record; to opt in, start one agent that did not build the change with the prompt `cd '{}' && spec-dna accept valve-timeout --brief`: its record ends the exemption",
        std::fs::canonicalize(&r.dir).unwrap().to_string_lossy()
    )
}

/// A project with the plan on the base, added when the pin was `pin`, and the
/// code on the branch. `cfg` is the configuration. `extra` has a file to add with
/// the plan.
fn on_base_with(pin: &str, cfg: &str, extra: Option<(&str, &str)>) -> Repo {
    let r = Repo::new();
    r.write("spec-dna.toml", &format!("spec-dna = \"{pin}\"\n{cfg}"));
    base_files(&r);
    change_files(&r);
    if let Some((path, text)) = extra {
        r.write(path, text);
    }
    r.commit("plan");
    r.write("spec-dna.toml", &format!("spec-dna = \"{VERSION}\"\n{cfg}"));
    r.write("README.md", "# Project, with the new pin\n");
    r.commit("move the pin");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    add_code(&r);
    r
}

/// The hash of the brief of the change.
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

/// A finished record with the real brief. The file is committed alone.
fn commit_record(r: &Repo, result: &str) {
    write_record(r, result);
    r.commit("record");
}

/// A finished record with the real brief, in the folder of the change.
fn write_record(r: &Repo, result: &str) {
    let (code, out, err) = r.run(&["accept", SLUG, "--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    let hash = brief_hash(r);
    let text = r
        .read(RECORD)
        .replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
        .replace("result = \"pending\"", &format!("result = \"{result}\""));
    let mut text = format!(
        "{text}\n[[attempt]]\nacceptor = 1\ntext = \"Sent a NaN value after the timeout.\"\noutcome = \"held\"\n"
    );
    // A `rejected` record has a reason (D72 item 2): a blocker.
    if result == "rejected" {
        text.push_str("\n[[finding]]\nacceptor = 1\nseverity = \"blocker\"\npath = \"src/valves.py\"\ntext = \"The timeout is not checked.\"\n");
    }
    r.write(RECORD, &text);
}

#[test]
fn next_has_one_review_item_before_finish_and_no_item_accept() {
    let r = built("standard");
    let out = next_text(&r);
    let lines = items(&out);
    let at = |tail: &str| {
        lines
            .iter()
            .position(|l| l.ends_with(tail))
            .unwrap_or_else(|| panic!("no `{tail}` in\n{out}"))
    };
    let (verify, review, finish) = (
        at("[skill: verify]"),
        at("[skill: review]"),
        at("[skill: finish]"),
    );
    assert!(verify + 1 == review && review + 1 == finish, "{out}");
    // D71 item 2: one item `review`, not 2 items.
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.ends_with("[skill: review]"))
            .count(),
        1,
        "{out}"
    );
    assert!(!out.contains("[skill: accept]"), "{out}");
    let line = accept_line(&out).unwrap();
    assert!(line.starts_with("[ ] "), "{line}");
    assert!(
        line.contains("spec-dna accept valve-timeout --brief"),
        "{line}"
    );
    assert!(line.contains("with the prompt `cd '"), "{line}");
    // `finish` stays the last item: the next gate.
    assert!(lines.last().unwrap().ends_with("[skill: finish]"), "{out}");
}

#[test]
fn next_json_has_no_accept_skill_and_one_review_item() {
    let r = built("standard");
    let json = next_json(&r);
    let skills: Vec<&str> = json
        .split("\"skill\":\"")
        .skip(1)
        .map(|s| s.split('"').next().unwrap())
        .collect();
    assert!(!skills.contains(&"accept"), "{json}");
    assert_eq!(
        skills.iter().filter(|s| **s == "review").count(),
        1,
        "{json}"
    );
    let at = |n: &str| skills.iter().position(|s| *s == n).unwrap();
    assert!(at("review") < at("finish"), "{json}");
    assert!(json.contains("\"stage\":\"deploy\""), "{json}");
    // D71 item 2: the skill names are the 9 names of 0.7.1.
    for name in &skills {
        assert!(
            [
                "brainstorm",
                "specify",
                "clarify",
                "write-plan",
                "execute",
                "tdd",
                "review",
                "verify",
                "finish"
            ]
            .contains(name),
            "{name}"
        );
    }
}

#[test]
fn in_lite_next_has_no_accept_item() {
    let r = built("lite");
    let out = next_text(&r);
    assert!(
        accept_line(&out).is_none() && !out.contains("spec-dna accept"),
        "{out}"
    );
    // The review item of 0.7.1 stays.
    assert!(
        items(&out)
            .iter()
            .any(|l| l.ends_with("[skill: review]") && l.contains("review the diff against")),
        "{out}"
    );
    assert!(
        items(&out).last().unwrap().ends_with("[skill: finish]"),
        "{out}"
    );
}

/// Without the record item, the output is the output of 0.7.1 byte for byte: the
/// output of `lite` and the output of a plan of an earlier version have the same
/// lines, review line included. The output of `standard` has the same lines less
/// the review line, which is the record item. The id of the base commit differs in
/// each repository, so the 2nd line is out.
#[test]
fn the_record_item_replaces_only_the_review_line_and_no_need_gives_the_output_of_0_7_1() {
    let no_base = |text: &str| -> String {
        text.split_inclusive('\n')
            .filter(|l| !l.starts_with("base "))
            .collect()
    };
    let no_review = |text: &str| -> String {
        no_base(text)
            .split_inclusive('\n')
            .filter(|l| !l.trim_end().ends_with("[skill: review]"))
            .collect()
    };
    let standard = next_text(&built("standard"));
    let lite = next_text(&built("lite"));
    assert_eq!(
        no_review(&standard),
        no_review(&lite),
        "{standard}\n---\n{lite}"
    );
    // The record item is the one line `review` of `standard`.
    assert!(accept_line(&standard).is_some(), "{standard}");
    assert!(accept_line(&lite).is_none(), "{lite}");
    // A plan of an earlier version has the same lines as `lite`, with the review
    // line of 0.7.1, and the note of the old plan after them (design 0.8.1, D86).
    let r = on_base("0.7.1");
    let old = next_text(&r);
    assert_eq!(
        no_base(&old),
        format!("{}{}\n", no_base(&lite), old_plan_note(&r)),
        "{old}\n---\n{lite}"
    );
    let (s, l) = (next_json(&built("standard")), next_json(&built("lite")));
    assert!(!s.contains("\"skill\":\"accept\""), "{s}");
    assert!(!l.contains("\"skill\":\"accept\""), "{l}");
}

#[test]
fn a_plan_that_was_added_before_0_8_0_needs_no_accept_item() {
    let r = on_base("0.7.1");
    let out = next_text(&r);
    assert!(out.contains("[skill: finish]"), "{out}");
    // No line of the checklist names the command. The note after the checklist
    // does (design 0.8.1, D86).
    assert!(
        !out.lines()
            .filter(|l| !l.starts_with("note: "))
            .any(|l| l.contains("spec-dna accept")),
        "{out}"
    );
    // The same plan, added at a pin of 0.8.0, needs the item.
    let r = on_base("0.8.0");
    assert!(accept_line(&next_text(&r)).is_some());
}

#[test]
fn a_fresh_accepted_record_makes_the_item_done_and_a_code_edit_opens_it_again() {
    let r = built("standard");
    commit_record(&r, "accepted");
    let out = next_text(&r);
    let line = accept_line(&out).unwrap_or_else(|| panic!("{out}"));
    assert!(line.starts_with("[x] "), "{line}");
    // A Markdown edit changes nothing.
    r.write("README.md", "# Project, edited\n");
    assert!(accept_line(&next_text(&r)).unwrap().starts_with("[x] "));
    // A code edit makes the record stale.
    r.write(CODE, &format!("{CODE_NEW}\n\ndef more():\n    pass\n"));
    r.commit("fix");
    let out = next_text(&r);
    let line = accept_line(&out).unwrap();
    assert!(line.starts_with("[ ] "), "{line}");
    assert!(line.contains("stale") && line.contains("accept"), "{line}");
}

#[test]
fn a_path_that_the_plan_adds_or_drops_after_the_record_opens_the_item_again() {
    for drop in [false, true] {
        let r = built("standard");
        commit_record(&r, "accepted");
        assert!(accept_line(&next_text(&r)).unwrap().starts_with("[x] "));
        let plan = std::fs::read_to_string(r.dir.join(PLAN)).unwrap();
        if drop {
            r.write(PLAN, &plan.replace("- `tests/test_valves.py`\n", ""));
        } else {
            r.write(
                PLAN,
                &plan.replace(
                    "- `tests/test_valves.py`\n",
                    "- `tests/test_valves.py`\n- `src/backdoor.py`\n",
                ),
            );
            r.write("src/backdoor.py", "def hidden():\n    pass\n");
        }
        r.commit("the plan changes its paths");
        let out = next_text(&r);
        let line = accept_line(&out).unwrap();
        assert!(line.starts_with("[ ] "), "{line}");
        assert!(line.contains("stale") && line.contains("accept"), "{line}");
    }
}

#[test]
fn a_rejected_record_leaves_the_item_open() {
    let r = built("standard");
    commit_record(&r, "rejected");
    let out = next_text(&r);
    let line = accept_line(&out).unwrap();
    assert!(
        line.starts_with("[ ] ") && line.contains("rejected"),
        "{line}"
    );
}

/// The item runs the checks of `finish` step 5.2: a record that `finish` stops
/// on is no done item (a wrong brief hash, SD931 and SD933).
#[test]
fn a_record_with_a_wrong_brief_leaves_the_item_open_with_the_first_problem() {
    let r = built("standard");
    commit_record(&r, "accepted");
    let text = r.read(RECORD);
    let hash = text
        .lines()
        .find_map(|l| l.strip_prefix("brief = \""))
        .unwrap()
        .trim_end_matches('"')
        .to_string();
    r.write(RECORD, &text.replace(&hash, "0123456789abcdef"));
    r.commit("a wrong brief");
    let out = next_text(&r);
    let line = accept_line(&out).unwrap();
    assert!(line.starts_with("[ ] ") && line.contains("brief"), "{line}");
}

#[test]
fn too_few_acceptors_and_a_self_accepted_record_leave_the_item_open() {
    // SD933: a higher-risk change needs 2 acceptors, and the record has 1.
    let two = config("standard").replace(
        "gate = \"block\"",
        "gate = \"block\"\nhigher-risk-acceptors = 2",
    );
    let r = Repo::with_config(&two);
    base_files(&r);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    change_files(&r);
    r.write(
        INTENT,
        &INTENT_TEXT.replace("class: routine", "class: higher-risk"),
    );
    r.commit("plan");
    add_code(&r);
    commit_record(&r, "accepted");
    let out = next_text(&r);
    let line = accept_line(&out).unwrap();
    assert!(
        line.starts_with("[ ] ") && line.contains("acceptor entries"),
        "{line}"
    );
    // SD931: 2 entries with the same session and the same agent.
    let (code, out, err) = r.run(&["accept", SLUG, "--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    let hash = brief_hash(&r);
    let text = r
        .read(RECORD)
        .replace("agent = \"unknown\"", "agent = \"a1\"")
        .replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
        .replace("result = \"pending\"", "result = \"accepted\"");
    let text = format!(
        "{text}\n[[attempt]]\nacceptor = 2\ntext = \"Sent a NaN value.\"\noutcome = \"held\"\n"
    );
    r.write(RECORD, &text);
    r.commit("a second entry");
    let out = next_text(&r);
    let line = accept_line(&out).unwrap();
    assert!(
        line.starts_with("[ ] ") && line.contains("same `session`"),
        "{line}"
    );
}

/// `finish` reads the record of `HEAD` (step 0 refuses an uncommitted record),
/// so `next` shows the item done only for a committed record.
#[test]
fn an_uncommitted_record_leaves_the_item_open_and_says_commit_the_record() {
    let r = built("standard");
    commit_record(&r, "accepted");
    assert!(accept_line(&next_text(&r)).unwrap().starts_with("[x] "));
    // A new edit of the committed record: the working tree differs from HEAD.
    let text = r.read(RECORD);
    r.write(RECORD, &format!("# a note\n{text}"));
    let out = next_text(&r);
    let line = accept_line(&out).unwrap();
    assert!(
        line.starts_with("[ ] ") && line.contains("commit the record"),
        "{line}"
    );
    // An untracked record: the commit of it is not made yet.
    let r = built("standard");
    commit_record(&r, "accepted");
    r.git(&["reset", "-q", "--hard", "HEAD~1"]);
    r.write(RECORD, &text);
    let out = next_text(&r);
    let line = accept_line(&out).unwrap();
    assert!(
        line.starts_with("[ ] ") && line.contains("commit the record"),
        "{line}"
    );
}

/// CRLF (ADR 0019): with `core.autocrlf = true` the record is CRLF on disk and
/// LF in `HEAD`, with a clean `git status`. It is the same record.
#[test]
fn a_record_with_crlf_on_disk_and_lf_in_head_leaves_the_item_done() {
    let r = built("standard");
    commit_record(&r, "accepted");
    r.git(&["config", "core.autocrlf", "true"]);
    let text = r.read(RECORD).replace('\n', "\r\n");
    std::fs::write(r.dir.join(RECORD), text).unwrap();
    // The refresh of the index that a checkout does: the blob stays the LF blob.
    r.git(&["add", "-A"]);
    assert_eq!(r.git_out(&["status", "--porcelain"]).trim(), "");
    let out = next_text(&r);
    let line = accept_line(&out).unwrap();
    assert!(line.starts_with("[x] "), "{line}");
}

/// `next` and `finish` share the decision of which checks of the record run. With
/// SD928 off and SD927 on, `finish` passes a record that does not read, so `next`
/// shows the item done.
#[test]
fn next_skips_the_checks_that_finish_skips() {
    let cfg = config("standard").replace("SD608 = \"off\"", "SD608 = \"off\"\nSD928 = \"off\"");
    let r = Repo::with_config(&cfg);
    base_files(&r);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    change_files(&r);
    r.commit("plan");
    add_code(&r);
    r.write(RECORD, "this is = not a record [\n");
    r.commit("a record that does not read");
    let out = next_text(&r);
    let line = accept_line(&out).unwrap();
    assert!(line.starts_with("[x] "), "{line}");
    // The text says only what was checked: no "valid", no "accepted".
    assert!(line.contains("passes the checks that are on"), "{line}");
    assert!(
        !line.contains("valid") && !line.contains("accepted"),
        "{line}"
    );
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    // With SD930 off, a `rejected` record is done, and the text does not say
    // that it is accepted.
    let cfg = config("standard").replace("SD608 = \"off\"", "SD608 = \"off\"\nSD930 = \"off\"");
    let r = Repo::with_config(&cfg);
    base_files(&r);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    change_files(&r);
    r.commit("plan");
    add_code(&r);
    commit_record(&r, "rejected");
    let line = accept_line(&next_text(&r)).map(str::to_string).unwrap();
    assert!(line.starts_with("[x] "), "{line}");
    assert!(line.contains("passes the checks that are on"), "{line}");
    assert!(!line.contains("accepted"), "{line}");
    // With each check on, the text is the text of before.
    let r = built("standard");
    commit_record(&r, "accepted");
    let line = accept_line(&next_text(&r)).map(str::to_string).unwrap();
    assert!(line.contains("valid, fresh and accepted"), "{line}");
    // With SD928 on, both stop.
    let r = built("standard");
    r.write(RECORD, "this is = not a record [\n");
    r.commit("a record that does not read");
    let line = accept_line(&next_text(&r)).map(str::to_string).unwrap();
    assert!(line.starts_with("[ ] "), "{line}");
    let (code, _, _) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_ne!(code, 0);
}

/// Commits the plan under the pin 0.8.0, then sets the pin of the binary in a
/// commit of its own. The sections `Invariants` and `Deviations` are read as 0.8.0
/// reads them only in a file whose adding commit has a pin of 0.8.0 or later.
fn commit_plan_at_0_8_0(r: &Repo) {
    let t = r.read("spec-dna.toml");
    let (_, rest) = t.split_once('\n').unwrap();
    r.write("spec-dna.toml", &format!("spec-dna = \"0.8.0\"\n{rest}"));
    r.commit("plan");
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{rest}"),
    );
    r.commit("move the pin");
}

/// The item runs the checks of the sections too (design 0.8.0, D6 and D7): a
/// deviation that the record does not copy leaves it open, with the message of
/// SD938, and a bad item of the plan leaves it open with SD939.
#[test]
fn a_deviation_that_the_record_lacks_and_a_bad_deviation_leave_the_item_open() {
    let with_plan = |devs: &str| {
        let r = Repo::with_config(&config("standard"));
        base_files(&r);
        r.commit("base");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "feature"]);
        change_files(&r);
        r.write(PLAN, &format!("{PLAN_TEXT}\n## Deviations\n\n{devs}\n"));
        commit_plan_at_0_8_0(&r);
        add_code(&r);
        r
    };
    let r = with_plan("- d1 (plan): The check moved.");
    commit_record(&r, "accepted");
    // `commit_record` leaves the verdict `pending`, so the record is not valid.
    // Answer it, then remove the entry: the answer is missing.
    let t = r.read(RECORD);
    let cut = t.find("[[deviation]]").unwrap();
    let end = t[cut..].find("\n[[attempt]]").map_or(t.len(), |i| cut + i);
    r.write(RECORD, &format!("{}{}", &t[..cut], &t[end..]));
    r.commit("an answer is missing");
    let out = next_text(&r);
    let line = accept_line(&out).unwrap();
    assert!(
        line.starts_with("[ ] ") && line.contains("no entry for the deviation `d1`"),
        "{line}"
    );
    // `accept` refuses a plan with an item that is not valid (D88), so the item
    // breaks after the record.
    let r = with_plan("- d1 (plan): The check moved.");
    commit_record(&r, "accepted");
    let t = r
        .read(RECORD)
        .replace("verdict = \"pending\"", "verdict = \"accepted\"");
    r.write(RECORD, &t);
    r.commit("answer the deviation");
    let plan = r.read(PLAN).replace("- d1 (plan):", "- d1:");
    r.write(PLAN, &plan);
    r.commit("break the item");
    let out = next_text(&r);
    let line = accept_line(&out).unwrap();
    assert!(
        line.starts_with("[ ] ") && line.contains("the item of `Deviations` is not valid"),
        "{line}"
    );
}

/// A built change whose plan has the section `Deviations` with `devs`, and no
/// record. The plan is added under the pin 0.8.0.
fn built_with_deviations(devs: &str) -> Repo {
    let r = Repo::with_config(&config("standard"));
    base_files(&r);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    change_files(&r);
    r.write(PLAN, &format!("{PLAN_TEXT}\n## Deviations\n\n{devs}\n"));
    commit_plan_at_0_8_0(&r);
    add_code(&r);
    r
}

/// D88: the acceptor edits neither the plan nor the spec, so `next` names the
/// builder, not the acceptor, while an item of the plan is not valid.
#[test]
fn next_stops_before_the_acceptor_on_a_repeated_deviation_id() {
    let r = built_with_deviations("- d1 (plan): The check moved.\n- d1 (plan): The test moved.");
    let line = record_item(&r);
    assert!(
        line.starts_with(
            "[ ] the plan of the change `valve-timeout` has an item that is not valid (SD939 at "
        ) && line.contains("docs/intent/valve-timeout/plan.md:")
            && line.contains("the id `d1` is used already in `Deviations`")
            && line.ends_with(
                "the builder fixes it and commits, and then starts the acceptor [skill: review]"
            ),
        "{line}"
    );
    assert!(!line.contains("accept valve-timeout --brief"), "{line}");
    // A valid list names the acceptor, as before (guard).
    let r = built_with_deviations("- d1 (plan): The check moved.\n- d2 (plan): The test moved.");
    let line = record_item(&r);
    assert!(
        line.contains("spec-dna accept valve-timeout --brief"),
        "{line}"
    );
}

// L5: SD942 before the acceptor, and the item of a record that `HEAD` does not
// have.

/// A built change that needs a record, with a plan that the branch added when
/// `spec-dna.toml` pinned 0.7.1. The plan has the section `Deviations` with
/// `devs`.
fn built_early_with_deviations(devs: &str) -> Repo {
    built_early(&config("standard"), devs)
}

/// Like [`built_early_with_deviations`], with the configuration `cfg`.
fn built_early(cfg: &str, devs: &str) -> Repo {
    let r = Repo::new();
    r.write("spec-dna.toml", &format!("spec-dna = \"0.7.1\"\n{cfg}"));
    base_files(&r);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    change_files(&r);
    r.write(PLAN, &format!("{PLAN_TEXT}\n## Deviations\n\n{devs}\n"));
    r.commit("plan");
    r.write("spec-dna.toml", &format!("spec-dna = \"{VERSION}\"\n{cfg}"));
    r.commit("move the pin");
    add_code(&r);
    r
}

const T1_TWICE: &str = "- t1 (plan): The check moved.\n- t1 (plan): The test moved.";
const T1_OWN_IDS: &str = "- t1 (plan): The check moved.\n- t1-2 (plan): The test moved.";

/// The item of the record for the finding SD942, up to the line number.
const SD942_ITEM: &str = "[ ] the plan of the change `valve-timeout` has an item that is not valid (SD942 at docs/intent/valve-timeout/plan.md:";

#[test]
fn next_stops_before_the_acceptor_on_sd942_in_an_early_plan() {
    let r = built_early_with_deviations(T1_TWICE);
    let line = record_item(&r);
    assert!(
        line.starts_with(SD942_ITEM)
            && line.contains("the id `t1` is used already in `Deviations`; SD939 reads")
            && line.ends_with(
                "the builder fixes it and commits, and then starts the acceptor [skill: review]"
            ),
        "{line}"
    );
    assert!(!line.contains("accept valve-timeout --brief"), "{line}");
}

/// Guard: `finish` step 5.2 does not stop on SD942. A valid record of an early
/// plan needs no `[[deviation]]` entry.
#[test]
fn a_valid_record_of_an_early_plan_with_a_repeated_id_passes() {
    let r = built_early_with_deviations("- t1 (plan): The check moved.");
    commit_record(&r, "accepted");
    r.write(PLAN, &format!("{PLAN_TEXT}\n## Deviations\n\n{T1_TWICE}\n"));
    r.commit("a second item with the same id");
    let line = record_item(&r);
    assert!(line.starts_with("[x] "), "{line}");
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn next_names_the_problem_of_an_uncommitted_record_that_is_not_valid() {
    let r = built("standard");
    let (code, out, err) = r.run(&["accept", SLUG, "--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    let line = record_item(&r);
    assert!(
        line.starts_with("[ ] the record `docs/intent/valve-timeout/acceptance.toml` has an edit that `HEAD` does not have, and it is not valid (SD928: ")
            && line.contains("pending")
            && line.ends_with("); fix the record, then commit it alone [skill: review]"),
        "{line}"
    );
    // With SD928 off, the item is the item of 0.8.0 (guard).
    let off = r
        .read("spec-dna.toml")
        .replace("[rules]\n", "[rules]\nSD928 = \"off\"\n");
    r.git(&["checkout", "-q", "main"]);
    r.write("spec-dna.toml", &off);
    r.git(&["add", "spec-dna.toml"]);
    r.git(&["commit", "-q", "-m", "turn SD928 off"]);
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "--no-edit", "main"]);
    let line = record_item(&r);
    assert!(
        line.contains("commit the record alone, then run `spec-dna finish valve-timeout`"),
        "{line}"
    );
}

/// Does what the item of the record says about the record, word for word: it
/// deletes the file that the text says to delete, then it runs each `git`
/// command of the line in a shell at the root of the repository.
fn follow_record_advice(r: &Repo, line: &str) {
    if line.contains(&format!("delete the uncommitted record `{RECORD}`")) {
        std::fs::remove_file(r.dir.join(RECORD)).unwrap();
    }
    // The odd parts of a split at the backtick are the code spans.
    for command in line.split('`').skip(1).step_by(2) {
        if !command.starts_with("git ") {
            continue;
        }
        let out = std::process::Command::new("sh")
            .args(["-c", command])
            .current_dir(&r.dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .expect("sh runs");
        assert!(
            out.status.success(),
            "{command}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// The status of the record in the index and on the disk, empty if the two are
/// as in `HEAD`.
fn record_status(r: &Repo) -> String {
    r.git_out(&[
        "status",
        "--porcelain",
        "--untracked-files=all",
        "--",
        RECORD,
    ])
}

/// The builder gives each item of `Deviations` its own id, and commits with no
/// path, so the commit takes each file of the index.
fn builder_fixes_the_ids(r: &Repo) {
    r.write(
        PLAN,
        &format!("{PLAN_TEXT}\n## Deviations\n\n{T1_OWN_IDS}\n"),
    );
    r.git(&["add", PLAN]);
    r.git(&["commit", "-q", "-m", "give each deviation its own id"]);
    assert_eq!(
        r.git_out(&["show", "--name-only", "--format=", "HEAD"]),
        PLAN
    );
}

/// The check of the commit hook passes on the index, with no SD928.
fn check_staged_passes(r: &Repo) {
    let (code, out, err) = r.run(&["check", "--staged"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains(" SD928 "), "{out}{err}");
}

/// The configuration with the gate `warn`. The fixtures of an early plan add the
/// plan on the branch, so SD910 of the gate `block` would fail each `check`.
fn warn_gate() -> String {
    config("standard").replace("gate = \"block\"", "gate = \"warn\"")
}

/// The next commit of the acceptor: it writes and stages the record, and the
/// check of the commit hook passes. Then it commits, and the item is done.
fn the_next_acceptor_commit_passes(r: &Repo) {
    let line = record_item(r);
    assert!(
        line.contains("spec-dna accept valve-timeout --brief"),
        "{line}"
    );
    write_record(r, "accepted");
    r.git(&["add", RECORD]);
    check_staged_passes(r);
    r.git(&["commit", "-q", "-m", "record"]);
    let line = record_item(r);
    assert!(line.starts_with("[x] "), "{line}");
}

/// The index can have the record or not: a commit that a rule refused leaves it
/// staged. The advice takes it out of the index in the 2 states, so the commit of
/// the builder does not take a stale copy.
#[test]
fn next_names_sd942_and_the_delete_of_an_uncommitted_record() {
    // `staged` and then edited on the disk is the third state.
    for (staged, edited) in [(true, false), (false, false), (true, true)] {
        let r = built_early(&warn_gate(), T1_TWICE);
        r.write(RECORD, "format = 2\n");
        if staged {
            r.git(&["add", RECORD]);
        }
        if edited {
            r.write(RECORD, "format = 2\n# An edit after the refused commit.\n");
        }
        let line = record_item(&r);
        follow_record_advice(&r, &line);
        assert_eq!(record_status(&r), "", "staged {staged}, edited {edited}");
        assert!(!r.dir.join(RECORD).exists());
        assert!(
            line.starts_with(SD942_ITEM)
                && line.ends_with(
                    "); delete the uncommitted record `docs/intent/valve-timeout/acceptance.toml`, and take it out of the index with `git rm --cached --force --ignore-unmatch -- 'docs/intent/valve-timeout/acceptance.toml'`; the builder fixes the item and commits, and then starts the acceptor [skill: review]"
                ),
            "{line}"
        );
        builder_fixes_the_ids(&r);
        the_next_acceptor_commit_passes(&r);
    }
}

/// `next` never tells a person to delete a record that `HEAD` has: the record
/// can hold the acknowledgement of a person. For an edit that `HEAD` does not
/// have, the advice restores the committed record.
#[test]
fn next_restores_a_committed_record_with_an_edit_and_a_section_finding() {
    for staged in [false, true] {
        let r = built_early(&warn_gate(), "- t1 (plan): The check moved.");
        commit_record(&r, "accepted");
        let text = r.read(RECORD);
        assert!(text.contains("acknowledged-by = []"), "{text}");
        r.write(
            RECORD,
            &text.replacen(
                "acknowledged-by = []",
                "acknowledged-by = [\"owner@example.org\"]",
                1,
            ),
        );
        r.commit("acknowledge");
        let committed = r.read(RECORD);
        r.write(
            PLAN,
            &format!("{PLAN_TEXT}\n## Deviations\n\n- t1 (plan): The check moved.\n- t1 (plan): A third item.\n"),
        );
        r.commit("a second item with the same id");
        let edit = format!(
            "{committed}\n[[attempt]]\nacceptor = 1\ntext = \"Closed the valve twice.\"\noutcome = \"held\"\n"
        );
        r.write(RECORD, &edit);
        if staged {
            r.git(&["add", RECORD]);
        }
        let line = record_item(&r);
        follow_record_advice(&r, &line);
        assert!(r.dir.join(RECORD).exists(), "the record is gone: {line}");
        assert_eq!(r.read(RECORD), committed, "{line}");
        assert_eq!(record_status(&r), "", "{line}");
        assert!(!line.contains("delete"), "{line}");
        assert!(
            line.starts_with(SD942_ITEM)
                && line.ends_with(
                    "); restore the committed record with `git restore --staged --worktree -- 'docs/intent/valve-timeout/acceptance.toml'`; the builder fixes the item and commits; then run `spec-dna next valve-timeout` again [skill: review]"
                ),
            "{line}"
        );
        builder_fixes_the_ids(&r);
        // The record is still the record of `HEAD`, with the acknowledgement.
        assert_eq!(
            r.git_out(&["show", &format!("HEAD:{RECORD}")]),
            committed.trim_end()
        );
        let line = record_item(&r);
        assert!(line.starts_with("[x] "), "{line}");
        // The next commit of the acceptor adds its attempt to the record again.
        r.write(RECORD, &edit);
        r.git(&["add", RECORD]);
        check_staged_passes(&r);
        r.git(&["commit", "-q", "-m", "record: one more attempt"]);
        let line = record_item(&r);
        assert!(line.starts_with("[x] "), "{line}");
    }
}

/// Guard: a valid record that `HEAD` does not have keeps the item of 0.8.0.
#[test]
fn next_keeps_the_commit_item_for_a_valid_uncommitted_record() {
    const KEPT: &str = "[ ] the record `docs/intent/valve-timeout/acceptance.toml` has an edit that `HEAD` does not have: commit the record alone, then run `spec-dna finish valve-timeout` [skill: review]";
    let r = built("standard");
    commit_record(&r, "accepted");
    let text = r.read(RECORD);
    r.write(RECORD, &format!("{text}\n# A note of the acceptor.\n"));
    assert_eq!(record_item(&r), KEPT);
}

// Rule 11 of the change `finish-merged-work`: a record that `HEAD` has and that
// the working tree or the index deleted.

fn deleted_item(r: &Repo) -> String {
    format!(
        "[ ] the record `{RECORD}` is deleted: commit the deletion, then start one agent that did not build the change with the prompt `cd '{}' && spec-dna accept {SLUG} --brief` [skill: review]",
        root_of(r)
    )
}

#[test]
fn next_names_a_deleted_record_as_deleted() {
    // The working tree only, the working tree and the index, the index only.
    let ways: [&[&str]; 3] = [
        &[],
        &["rm", "-q", RECORD],
        &["rm", "-q", "--cached", RECORD],
    ];
    for git in ways {
        let r = built("standard");
        commit_record(&r, "accepted");
        if git.is_empty() {
            std::fs::remove_file(r.dir.join(RECORD)).unwrap();
        } else {
            r.git(git);
        }
        assert_eq!(record_item(&r), deleted_item(&r), "{git:?}");
    }
}

/// A stale record that the user deleted and staged: the item says that it is
/// deleted, not that it has an edit.
#[test]
fn next_names_a_staged_deletion_of_a_stale_record() {
    let r = built("standard");
    commit_record(&r, "accepted");
    r.write(CODE, &format!("{CODE_NEW}\n\ndef more():\n    pass\n"));
    r.commit("fix");
    assert!(record_item(&r).contains("is stale"));
    r.git(&["rm", "-q", RECORD]);
    assert_eq!(record_item(&r), deleted_item(&r));
}

// Rules 9 and 10 of the change `finish-merged-work`: merged work.

const BUILD_CFG: &str = "build.cfg";
const CFG_1: &str = "a = 1\nb = 1\nc = 1\nd = 1\ne = 1\nf = 1\ng = 1\nh = 1\n";

fn merged_plan(done: bool) -> String {
    let tick = if done { "x" } else { " " };
    PLAN_TEXT
        .replace(
            "- `src/valves.py`\n- `tests/test_valves.py`\n",
            "- `build.cfg`\n",
        )
        .replace(
            "- [x] t1: Close the valve. Files: `src/valves.py`. Verify: the test passes.",
            &format!("- [{tick}] t1: Set the value. Files: `build.cfg`. Verify: read the file."),
        )
}

fn replace_in(r: &Repo, path: &str, old: &str, new: &str) {
    let text = r.read(path);
    assert!(text.contains(old), "{text}");
    r.write(path, &text.replace(old, new));
}

/// The life cycle of a change whose slug was used before. `main` has: c0 the
/// base, c1 adds a plan and c2 deletes the folder (an earlier change of the
/// slug), c3 adds the plan again, c4 changes a line of `build.cfg` and ticks
/// the task (the merge of the work), and c5 is another change of another line.
/// The branch `feature` starts at c5. It returns the repository and c4.
fn merged_life() -> (Repo, String) {
    let r = Repo::with_config(&config("standard"));
    r.write(BUILD_CFG, CFG_1);
    r.write("README.md", "# Project\n");
    r.commit("c0");
    r.write(INTENT, INTENT_TEXT);
    r.write(PLAN, &merged_plan(false));
    r.commit("c1: an earlier change of the slug");
    r.git(&["rm", "-q", "-r", "docs/intent/valve-timeout"]);
    r.commit("c2: its finish");
    r.write(INTENT, INTENT_TEXT);
    r.write(PLAN, &merged_plan(false));
    r.commit("c3: the plan");
    replace_in(&r, BUILD_CFG, "b = 1", "b = 2");
    r.write(PLAN, &merged_plan(true));
    r.commit("c4: the work");
    let work = r.git_out(&["rev-parse", "HEAD"]);
    replace_in(&r, BUILD_CFG, "e = 1", "e = 2");
    r.commit("c5: another change");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    (r, work)
}

/// The branch accepts and finishes, `main` edits a third line, and the branch
/// follows the recipe of SD929: revert the `finish`, delete the record, commit,
/// and merge the base.
fn after_the_recipe() -> (Repo, String) {
    let (r, work) = merged_life();
    commit_record(&r, "accepted");
    let (code, out, err) = r.run(&["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    let finished = r.git_out(&["rev-parse", "HEAD"]);
    r.git(&["checkout", "-q", "main"]);
    replace_in(&r, BUILD_CFG, "h = 1", "h = 2");
    r.commit("c6: a third line");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["revert", "--no-commit", &finished]);
    r.git(&["rm", "-q", "--force", RECORD]);
    r.commit("revert the finish and delete the record");
    r.git(&["merge", "-q", "--no-ff", "-m", "merge main", "main"]);
    (r, work)
}

fn merged_since(work: &str) -> String {
    format!(
        "[x] the files of `Files` are in the base already (since {}) [skill: execute]",
        &work[..12]
    )
}

#[test]
fn next_shows_finish_for_merged_work_after_the_recipe_of_sd929() {
    let (r, work) = after_the_recipe();
    let out = next_text(&r);
    assert!(
        out.starts_with("change valve-timeout (routine), stage deploy\n"),
        "{out}"
    );
    assert!(items(&out).contains(&merged_since(&work).as_str()), "{out}");
    assert!(!out.contains("none differs from the base"), "{out}");
    assert!(
        items(&out).last().unwrap().ends_with("[skill: finish]"),
        "{out}"
    );
    let (code, status, err) = r.run(&["status"]);
    assert_eq!(code, 0, "{status}{err}");
    assert!(status.contains("deploy"), "{status}");
    // A new record and a new `finish` work.
    commit_record(&r, "accepted");
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn the_proof_of_merged_work_is_optional() {
    let (r, work) = merged_life();
    let want = format!(
        "[x] optional: the commands of `Proof` of {PLAN}: the code merged earlier (since {}), and a command can be old or can act on a shared environment; read each command before you run it [skill: verify]",
        &work[..12]
    );
    let out = next_text(&r);
    assert!(items(&out).contains(&want.as_str()), "{out}");
    assert!(!out.contains("run the proof of"), "{out}");
}

/// Guard: work that the branch holds keeps the item of the proof.
#[test]
fn the_proof_of_open_work_stays_a_step() {
    let out = next_text(&built("standard"));
    let want =
        format!("[ ] run the proof of {PLAN}: the commands of its `Proof` section [skill: verify]");
    assert!(items(&out).contains(&want.as_str()), "{out}");
}

/// A plan of 0.7.1 on the base needs no record. Its SD942 is in the base too, so
/// `check` does not report it as new. A person can still start an acceptor, and
/// `accept --brief` stops on it.
#[test]
fn sd942_of_a_plan_on_the_base_is_not_new_and_stops_accept() {
    let plan = format!("{PLAN_TEXT}\n## Deviations\n\n{T1_TWICE}\n");
    let r = on_base_with("0.7.1", &config("standard"), Some((PLAN, &plan)));
    let (_, out, err) = r.run(&["check", "--base", "main"]);
    assert!(!out.contains("SD942"), "{out}{err}");
    let (_, out, err) = r.run(&["check", "--all"]);
    assert!(out.contains(" SD942 "), "{out}{err}");
    let (code, out, err) = r.run(&["accept", SLUG, "--brief"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("(SD942 at line "), "{err}");
}

// D71 item 2 and D75 items 1 and 6, D73 item 10: the prompt line, the follow-up line
// and the open task of the acceptance.

/// The absolute root of the repository, as `next` prints it.
fn root_of(r: &Repo) -> String {
    std::fs::canonicalize(&r.dir)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// The configuration with the harness at the level `lean` and the skill `review`:
/// the project has the agent `acceptor`.
fn with_agent(profile: &str) -> String {
    format!(
        "{}\n[harness]\nlevel = \"lean\"\nskills = [\"review\"]\n",
        config(profile)
    )
}

fn built_with_config(cfg: &str) -> Repo {
    let r = Repo::with_config(cfg);
    base_files(&r);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    change_files(&r);
    r.commit("plan");
    add_code(&r);
    r
}

fn record_item(r: &Repo) -> String {
    let out = next_text(r);
    accept_line(&out)
        .unwrap_or_else(|| panic!("no record item in\n{out}"))
        .to_string()
}

#[test]
fn the_item_gives_the_prompt_line_with_the_absolute_root_and_no_word_to_add() {
    // The project has no agent `acceptor`: any agent that did not build the change.
    let r = built("standard");
    let want = format!(
        "[ ] start one agent that did not build the change with the prompt `cd '{}' && spec-dna accept valve-timeout --brief`, and add no word; it writes and commits the record [skill: review]",
        root_of(&r)
    );
    assert_eq!(record_item(&r), want);
    // The project has the agent `acceptor`.
    let r = built_with_config(&with_agent("standard"));
    let want = format!(
        "[ ] start one agent `acceptor` with the prompt `cd '{}' && spec-dna accept valve-timeout --brief`, and add no word; it writes and commits the record [skill: review]",
        root_of(&r)
    );
    assert_eq!(record_item(&r), want);
    // The text no longer asks the builder to give the whole output to an agent.
    assert!(!record_item(&r).contains("give the whole output"));
}

#[test]
fn a_root_with_a_space_and_a_quote_is_one_shell_word() {
    let mut r = built("standard");
    let old = r.dir.clone();
    let parent = old.parent().unwrap().to_path_buf();
    let new = parent.join(format!("spec dna's root {}", std::process::id()));
    std::fs::rename(&old, &new).unwrap();
    r.dir = new;
    let root = root_of(&r);
    let quoted = root.replace('\'', "'\\''");
    let item = record_item(&r);
    assert!(
        item.contains(&format!(
            "`cd '{quoted}' && spec-dna accept valve-timeout --brief`"
        )),
        "{item}"
    );
    assert!(root.contains(' ') && root.contains('\''));
}

#[test]
fn lite_with_a_rule_for_the_group_names_an_agent_that_did_not_build_the_change() {
    let cfg = config("lite").replace("SD608 = \"off\"", "SD608 = \"off\"\nacceptance = \"error\"");
    let r = built_with_config(&format!(
        "{cfg}\n[harness]\nlevel = \"lean\"\nskills = [\"review\"]\n"
    ));
    let item = record_item(&r);
    assert!(
        item.starts_with("[ ] start one agent that did not build the change with the prompt `cd '"),
        "{item}"
    );
}

/// A committed record with one note on `src/valves.py`.
fn commit_record_with_note(r: &Repo) {
    let (code, out, err) = r.run(&["accept", SLUG, "--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    let hash = brief_hash(r);
    let text = r
        .read(RECORD)
        .replacen("brief = \"pending\"", &format!("brief = \"{hash}\""), 1)
        .replace("result = \"pending\"", "result = \"accepted\"");
    r.write(
        RECORD,
        &format!(
            "{text}\n[[attempt]]\nacceptor = 1\ntext = \"Sent a NaN value.\"\noutcome = \"held\"\n\n[[finding]]\nacceptor = 1\nseverity = \"note\"\npath = \"src/valves.py\"\nline = 3\ntext = \"The constant has no unit.\"\n"
        ),
    );
    r.commit("record");
}

#[test]
fn a_fix_of_a_note_path_names_the_follow_up_and_any_other_edit_names_a_full_run() {
    let r = built_with_config(&with_agent("standard"));
    commit_record_with_note(&r);
    assert!(record_item(&r).starts_with("[x] "));
    // A fix of the path of the open note: the follow-up.
    r.write(CODE, &format!("{CODE_NEW}\n# the unit is seconds\n"));
    r.commit("fix");
    let item = record_item(&r);
    let want = format!(
        "[ ] the record is stale after a fix of an open note: start one agent `acceptor` with the prompt `cd '{}' && spec-dna accept valve-timeout --follow-up --brief`, and add no word; it writes and commits the follow-up [skill: review]",
        root_of(&r)
    );
    assert_eq!(item, want);
    // The item names the follow-up only when `accept --follow-up` does not refuse.
    let (code, out, err) = r.run(&["accept", SLUG, "--follow-up", "--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    // Another edit, on a path that no open note names: a full run.
    let r = built_with_config(&with_agent("standard"));
    commit_record_with_note(&r);
    r.write(TEST, &format!("{TEST_NEW}\n# an edit\n"));
    r.commit("another edit");
    let item = record_item(&r);
    assert!(!item.contains("--follow-up"), "{item}");
    assert!(
        item.contains("is stale")
            && item.contains("prompt `cd '")
            && item.contains("accept valve-timeout --brief`"),
        "{item}"
    );
    let (code, _, _) = r.run(&["accept", SLUG, "--follow-up", "--brief"]);
    assert_eq!(code, 1);
}

// The open task of the acceptance (D75 item 6).

const ACCEPT_TASK: &str = "- [ ] t2: Run spec-dna accept valve-timeout from the brief.\n";

fn with_accept_task(cfg: &str, task: &str) -> Repo {
    let r = Repo::with_config(cfg);
    base_files(&r);
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(INTENT, INTENT_TEXT);
    r.write(SPEC, SPEC_TEXT);
    let plan = PLAN_TEXT.replace("## Risks", &format!("{task}\n## Risks"));
    r.write(PLAN, &plan);
    r.commit("plan");
    add_code(&r);
    r
}

#[test]
fn an_open_task_that_names_accept_closes_with_finish_where_the_acceptance_is_on() {
    let r = with_accept_task(&config("standard"), ACCEPT_TASK);
    // `next` shows the stage `deploy`, with the task counted for `finish`.
    let (code, json, err) = r.run(&["next", SLUG, "--json"]);
    assert_eq!(code, 0, "{json}{err}");
    assert!(json.contains("\"stage\":\"deploy\""), "{json}");
    // `finish --dry-run` reaches step 5 (the record is missing), not step 0.
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("step 5") && !err.contains("step 0"), "{err}");
    // With the record, `finish` passes.
    commit_record(&r, "accepted");
    let (code, out, err) = r.run(&["finish", SLUG]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn the_task_stays_open_in_lite_and_for_another_slug() {
    // `lite`: the acceptance is off, so the task stops step 0, as in 0.7.1.
    let r = with_accept_task(&config("lite"), ACCEPT_TASK);
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("step 0"), "{err}");
    let (_, json, _) = r.run(&["next", SLUG, "--json"]);
    assert!(json.contains("\"stage\":\"build\""), "{json}");
    // Another slug, and a command with another text, are no such task.
    for task in [
        "- [ ] t2: Run spec-dna accept other-change from the brief.\n",
        "- [ ] t2: Accept the change by hand.\n",
    ] {
        let r = with_accept_task(&config("standard"), task);
        let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
        assert_eq!(code, 1, "{out}{err}");
        assert!(err.contains("step 0"), "{task}: {err}");
    }
}

#[test]
fn an_edit_that_head_does_not_have_asks_for_the_commit_before_a_follow_up() {
    let r = built_with_config(&with_agent("standard"));
    commit_record_with_note(&r);
    // The fix is not committed: `accept --follow-up` would refuse.
    r.write(CODE, &format!("{CODE_NEW}\n# the unit is seconds\n"));
    let item = record_item(&r);
    assert!(
        item.contains("is stale")
            && item.contains("commit the work, then run `spec-dna next` again"),
        "{item}"
    );
    assert!(
        !item.contains("--follow-up") && !item.contains("delete it"),
        "{item}"
    );
    let (code, _, _) = r.run(&["accept", SLUG, "--follow-up", "--brief"]);
    assert_eq!(code, 1);
}

#[test]
fn a_stale_record_with_an_uncommitted_edit_names_the_paths_and_prints_no_prompt_line() {
    // D80 item 4: the follow-up case and the full-run case read the same refusal.
    let r = built_with_config(&with_agent("standard"));
    commit_record_with_note(&r);
    r.write(CODE, &format!("{CODE_NEW}\n# the unit is seconds\n"));
    let item = record_item(&r);
    assert!(
        item.contains(&format!("`{CODE}`"))
            && item.contains("commit the work, then run `spec-dna next` again"),
        "{item}"
    );
    // Another edit on a path that no open note names: a full run is next, but the
    // work is not committed, and `accept` refuses.
    let r = built_with_config(&with_agent("standard"));
    commit_record_with_note(&r);
    r.write(TEST, &format!("{TEST_NEW}\n# an edit\n"));
    let (code, _, _) = r.run(&["accept", SLUG, "--brief"]);
    assert_eq!(code, 1);
    let item = record_item(&r);
    assert!(
        item.contains("is stale")
            && item.contains(&format!("`{TEST}`"))
            && item.contains("commit the work, then run `spec-dna next` again"),
        "{item}"
    );
    assert!(
        !item.contains("prompt") && !item.contains("spec-dna accept"),
        "{item}"
    );
}

// D80 item 4: `next` reads the refusal of `accept` before it prints the prompt line.

#[test]
fn an_uncommitted_edit_with_no_record_asks_for_the_commit_and_names_the_path() {
    let r = built("standard");
    // A code path of the scope, and the plan of the change: each edit is one case.
    for (path, extra) in [(CODE, "\n# the unit is seconds\n"), (PLAN, "\nA line.\n")] {
        let old = r.read(path);
        r.write(path, &format!("{old}{extra}"));
        // The command that the prompt runs refuses.
        let (code, _, err) = r.run(&["accept", SLUG, "--brief"]);
        assert_eq!(code, 1, "{err}");
        let item = record_item(&r);
        assert!(
            item.contains(&format!("`{path}`"))
                && item.contains("commit the work, then run `spec-dna next` again"),
            "{item}"
        );
        assert!(
            !item.contains("prompt") && !item.contains("spec-dna accept"),
            "{item}"
        );
        let json = next_json(&r);
        assert!(
            json.contains(&format!("`{path}`")) && !json.contains("spec-dna accept"),
            "{json}"
        );
        // The commit brings the prompt line back.
        r.commit("the edit");
        let item = record_item(&r);
        assert!(item.contains("with the prompt `cd '"), "{item}");
    }
}

#[test]
fn an_edit_outside_the_scope_does_not_hide_the_prompt_line() {
    let r = built("standard");
    r.write("README.md", "# Project, edited\n");
    let item = record_item(&r);
    assert!(item.contains("with the prompt `cd '"), "{item}");
}

#[test]
fn a_branch_that_turns_sd927_off_does_not_change_the_gate_of_the_open_task() {
    // The base has the acceptance on. The branch turns SD927 off in its own
    // `spec-dna.toml`. The need rule reads the stricter of the head and the base
    // (D70 item 6), so the task closes with `finish` as before, and step 5.2
    // still asks for the record.
    let r = with_accept_task(&config("standard"), ACCEPT_TASK);
    let off = r
        .read("spec-dna.toml")
        .replace("SD608 = \"off\"", "SD608 = \"off\"\nSD927 = \"off\"");
    r.write("spec-dna.toml", &off);
    r.commit("the branch turns SD927 off");
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(!err.contains("step 0"), "{err}");
    let (_, json, _) = r.run(&["next", SLUG, "--json"]);
    assert!(json.contains("\"stage\":\"deploy\""), "{json}");
    // The base has the acceptance off, and the head too: the task stays open.
    let r = with_accept_task(&config("lite"), ACCEPT_TASK);
    let (_, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert!(err.contains("step 0"), "{out}{err}");
}

// The note of a plan before 0.8.0 (design 0.8.1, D86).

#[test]
fn a_plan_before_0_8_0_gets_the_note_as_the_last_line_of_next_byte_for_byte() {
    let r = on_base("0.7.1");
    let out = next_text(&r);
    assert_eq!(out.lines().last().unwrap(), old_plan_note(&r), "{out}");
    // One line only, and the checklist before it has no record item.
    assert_eq!(out.matches("\nnote: ").count(), 1, "{out}");
    assert!(accept_line(&out).is_none(), "{out}");
    // The project has the agent `acceptor`.
    let r = on_base_with("0.7.1", &with_agent("standard"), None);
    let out = next_text(&r);
    assert_eq!(
        out.lines().last().unwrap(),
        old_plan_note(&r).replace(
            "one agent that did not build the change",
            "one agent `acceptor`"
        ),
        "{out}"
    );
}

#[test]
fn the_json_of_next_has_the_note_of_an_old_plan_in_notes() {
    let r = on_base("0.7.1");
    let out = next_json(&r);
    let note = old_plan_note(&r);
    let note = note.strip_prefix("note: ").unwrap();
    assert!(out.contains(&format!("\"notes\":[\"{note}\"]")), "{out}");
}

#[test]
fn the_note_of_an_old_plan_comes_before_the_note_of_the_roll_up() {
    let cfg = format!(
        "{}\n[layers.foundation]\ntypes = [\"product\", \"system\", \"terms\"]\nfiles = [\"product.md\", \"system.md\", \"terms.md\"]\n",
        config("standard")
    );
    let r = on_base_with(
        "0.7.1",
        &cfg,
        Some((
            "docs/system.md",
            "---\nrests-on: []\n---\n# System\n\nValves.\n",
        )),
    );
    let out = next_text(&r);
    let notes: Vec<&str> = out.lines().filter(|l| l.starts_with("note: ")).collect();
    assert_eq!(notes.len(), 2, "{out}");
    assert!(notes[0].contains("before 0.8.0"), "{out}");
    assert!(notes[1].contains("makes system due"), "{out}");
    let json = next_json(&r);
    let at = |needle: &str| {
        json.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {json}"))
    };
    assert!(at("before 0.8.0") < at("makes system due"), "{json}");
}

#[test]
fn a_change_that_would_need_no_record_gets_no_note() {
    // `lite`: the acceptance is off.
    let r = on_base_with("0.7.1", &config("lite"), None);
    let out = next_text(&r);
    assert!(!out.contains("note: "), "{out}");
    assert!(!next_json(&r).contains("before 0.8.0"));
    // A routine change in `standard` with the default `acceptance-for`.
    let cfg = config("standard").replace("acceptance-for = \"all\"\n", "");
    let r = on_base_with("0.7.1", &cfg, None);
    let out = next_text(&r);
    assert!(!out.contains("note: "), "{out}");
    // A plan of 0.8.0 needs a record: no note, and the record item.
    let out = next_text(&on_base("0.8.0"));
    assert!(!out.contains("before 0.8.0"), "{out}");
}

#[test]
fn a_record_in_the_folder_of_an_old_plan_ends_the_note_and_gives_the_record_item() {
    let r = on_base("0.7.1");
    commit_record(&r, "accepted");
    let out = next_text(&r);
    assert!(!out.contains("before 0.8.0"), "{out}");
    let line = accept_line(&out).unwrap_or_else(|| panic!("{out}"));
    assert!(line.starts_with("[x] "), "{line}");
}

// The change `status-record-step`: `status` and the field `next` name the record
// item while it is open.

/// The open item of the record in `next`, with no box and no tail.
fn record_step(r: &Repo, tail: &str) -> String {
    let out = next_text(r);
    items(&out)
        .into_iter()
        .find_map(|l| l.strip_prefix("[ ] ")?.strip_suffix(tail))
        .unwrap_or_else(|| panic!("no open item with `{tail}` in\n{out}"))
        .to_string()
}

/// The line `next:` of `status`, with no indent.
fn status_next(r: &Repo) -> String {
    let (code, out, err) = r.run(&["status"]);
    assert_eq!(code, 0, "{out}{err}");
    out.lines()
        .find_map(|l| l.strip_prefix("  next: "))
        .unwrap_or_else(|| panic!("no line `next:` in\n{out}"))
        .to_string()
}

/// `status` and the 2 JSON outputs name `step`. `tail` ends the line of
/// `status`.
fn assert_named(r: &Repo, step: &str, tail: &str) {
    assert_eq!(status_next(r), format!("{step}{tail}"));
    let field = format!("\"next\":\"{step}\"");
    let (code, status, err) = r.run(&["status", "--json"]);
    assert_eq!(code, 0, "{status}{err}");
    assert!(status.contains(&field), "{field}\nnot in\n{status}");
    let next = next_json(r);
    assert!(next.contains(&field), "{field}\nnot in\n{next}");
}

/// The line of `finish` is the last item, and each output names it.
fn assert_finish_named(r: &Repo) {
    let out = next_text(r);
    let step = items(&out)
        .last()
        .and_then(|l| l.strip_prefix("[ ] ")?.strip_suffix(" [skill: finish]"))
        .unwrap_or_else(|| panic!("no line of `finish` last in\n{out}"))
        .to_string();
    assert!(step.contains("spec-dna finish valve-timeout"), "{step}");
    assert_named(r, &step, "");
}

#[test]
fn status_names_a_record_that_a_base_commit_made_stale() {
    let (r, _) = merged_life();
    commit_record(&r, "accepted");
    assert_finish_named(&r);
    r.git(&["checkout", "-q", "main"]);
    replace_in(&r, BUILD_CFG, "b = 2", "b = 3");
    r.commit("c6: the base edits the line of the work");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "feature"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge main", "main"]);
    let step = record_step(&r, " [skill: review]");
    assert!(
        step.contains("is stale, because the base changed"),
        "{step}"
    );
    let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert_named(&r, &step, "");
}

#[test]
fn status_names_the_acceptor_while_the_change_has_no_record() {
    let r = built("standard");
    let step = record_step(&r, " [skill: review]");
    assert!(
        step.contains("spec-dna accept valve-timeout --brief"),
        "{step}"
    );
    assert_named(&r, &step, "");
}

#[test]
fn status_names_the_wait_for_the_owner_as_an_item_of_a_person() {
    let r = built("standard");
    for _ in 0..2 {
        commit_record(&r, "rejected");
        r.git(&["rm", "-q", RECORD]);
        r.commit("delete the record");
    }
    let step = record_step(&r, " [person]");
    assert!(step.starts_with("wait for the owner:"), "{step}");
    assert_named(&r, &step, " [person]");
}

/// Guard: a committed record that says `rejected` leaves the item open, and the
/// 3 outputs name `rejected`.
#[test]
fn status_names_a_rejected_record() {
    let r = built("standard");
    commit_record(&r, "rejected");
    let step = record_step(&r, " [skill: review]");
    assert!(step.contains("says `rejected`"), "{step}");
    assert!(
        step.contains("delete the record, commit, and accept again"),
        "{step}"
    );
    assert!(!step.contains("finish"), "{step}");
    assert_named(&r, &step, "");
}

/// Guard: a committed record that does not read leaves the item open, and the
/// 3 outputs say that it does not read.
#[test]
fn status_names_a_record_that_is_not_valid() {
    let r = built("standard");
    r.write(RECORD, "this is = not a record [\n");
    r.commit("a record that does not read");
    let step = record_step(&r, " [skill: review]");
    assert!(
        step.contains("`docs/intent/valve-timeout/acceptance.toml` does not read"),
        "{step}"
    );
    assert!(step.contains("the acceptor fixes it"), "{step}");
    assert!(!step.contains("finish"), "{step}");
    assert_named(&r, &step, "");
}

/// Guard: a done record, and a change that needs none, keep the line of `finish`.
#[test]
fn status_names_finish_with_a_done_record_and_with_no_need() {
    let r = built("standard");
    commit_record(&r, "accepted");
    assert_finish_named(&r);
    let cfg = config("standard").replace("acceptance-for = \"all\"\n", "");
    let r = built_with_config(&cfg);
    assert!(next_text(&r).contains("review the diff against"));
    assert_finish_named(&r);
}
