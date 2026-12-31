//! Integration tests of `spec-dna accept <slug>` and `accept <slug> --brief`
//! (design 0.8.0, D3 item 5): the skeleton of the acceptance record, the brief,
//! the refusals and the exit codes. The rules of a valid record are unit tests
//! of `src/record.rs`, because the crate is a binary.
//!
//! Each fixture is a pull request: the base commit is on `main` with
//! `origin/HEAD`, and the branch `feature` adds the folder of the change and its
//! code. The fixtures use example names only.

mod common;

use common::*;
use sha2::{Digest, Sha256};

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
const SPEC_TEXT: &str = "---\nstatus: approved\n---\n# Valve timeout\n\n## Delta\n\n- ADD requirements/valves#sensor-timeout: When a sensor gives no value for 60 seconds, the controller SHALL close the valve of its bed.\n- ADD requirements/valves#sensor-alarm: When a sensor gives no value for 60 seconds, the controller SHALL raise an alarm.\n\n## Interfaces\n\nNone.\n\n## Decisions\n\nNone.\n\n## Concerns\n\n- [x] A slow sensor. Resolution: 60 seconds.\n\n## Open questions\n\n- [x] Does the valve reopen? Answer: no.\n";
const PLAN_TEXT: &str = "---\nstatus: approved\n---\n# Valve timeout\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n\n## Order\n\n- [x] t1: Close the valve. Files: `src/valves.py`. Verify: the test passes.\n\n## Risks\n\n- A slow sensor.\n\n## Proof\n\nThe test covers `requirements/valves#sensor-timeout`.\n";

fn config(profile: &str, change: &str) -> String {
    format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"three-class\"\nacceptance-for = \"all\"\ngate = \"block\"\n{change}\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\n"
    )
}

/// The base commit on `main`, `origin/HEAD` on it, and the branch `feature`.
fn start(config_text: &str) -> Repo {
    let r = Repo::with_config(config_text);
    r.write(".gitignore", "reports/\n");
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write("src/other.py", "y = 1\n");
    r.write("README.md", "# Project\n");
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r
}

/// The pull request of a change: the plan in one commit, the code in the next.
/// The tree is clean.
fn built_with(config_text: &str) -> Repo {
    let r = start(config_text);
    r.write(INTENT, INTENT_TEXT);
    r.write(SPEC, SPEC_TEXT);
    r.write(PLAN, PLAN_TEXT);
    r.commit("plan");
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    r.commit("code");
    r
}

fn built() -> Repo {
    built_with(&config("standard", ""))
}

fn accept(r: &Repo, args: &[&str]) -> (i32, String, String) {
    let mut a = vec!["accept"];
    a.extend_from_slice(args);
    r.run(&a)
}

/// The brief of the change, with the exit code 0.
fn brief(r: &Repo, extra: &[&str]) -> String {
    let mut a = vec![SLUG, "--brief"];
    a.extend_from_slice(extra);
    let (code, out, err) = accept(r, &a);
    assert_eq!(code, 0, "{out}{err}");
    out
}

fn last_line(text: &str) -> &str {
    text.lines().last().unwrap()
}

/// The first 8 bytes of SHA-256 as 16 hexadecimal digits.
fn sha16(bytes: &[u8]) -> String {
    Sha256::digest(bytes)[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A top-level value `key = "value"` of the record text.
fn field(text: &str, key: &str) -> String {
    let line = text
        .lines()
        .find(|l| l.starts_with(&format!("{key} = ")))
        .unwrap_or_else(|| panic!("no `{key}` in\n{text}"));
    line.split_once(" = ")
        .unwrap()
        .1
        .trim_matches('"')
        .to_string()
}

fn write_record(r: &Repo) -> String {
    let (code, out, err) = accept(r, &[SLUG, "--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
    r.read(RECORD)
}

#[test]
fn the_brief_twice_on_one_tree_prints_the_same_bytes() {
    let r = built();
    assert_eq!(brief(&r, &[]), brief(&r, &[]));
}

#[test]
fn the_brief_has_the_first_line_the_files_whole_the_fields_and_its_own_hash() {
    let r = built();
    let b = brief(&r, &[]);
    assert!(
        b.starts_with(&format!("spec-dna-brief 2 {SLUG} acceptor\n")),
        "{b}"
    );
    // The fixed text of the format, about 4 KB, comes before the files.
    let fixed_end = b.find("=== intent.md ===").unwrap();
    assert!(
        (2000..=4500).contains(&fixed_end),
        "the fixed text has {fixed_end} bytes"
    );
    // The 3 files whole, in this order.
    let at = |s: &str| b.find(s).unwrap_or_else(|| panic!("no {s}"));
    assert!(at("=== intent.md ===") < at("=== spec.md ==="));
    assert!(at("=== spec.md ===") < at("=== plan.md ==="));
    for (name, text) in [
        ("intent.md", INTENT_TEXT),
        ("spec.md", SPEC_TEXT),
        ("plan.md", PLAN_TEXT),
    ] {
        assert!(b.contains(&format!("=== {name} ===\n{text}")), "{name}");
    }
    // scope, paths and tree as the record writes them: `scope` holds no entry
    // of `paths` (ADR 0054).
    assert!(
        b.contains("=== scope ===\nnone\n=== paths ===\n- src/valves.py\n- tests/test_valves.py\n=== tree ===\n"),
        "{b}"
    );
    // No invariants, no deviations and no owner roles yet.
    for name in ["invariants", "deviations", "roles"] {
        assert!(!b.contains(&format!("=== {name} ===")), "{name}");
    }
    // The last line is the hash of the text before it, computed again here.
    let last = last_line(&b);
    let at_last = b.rfind(last).unwrap();
    assert_eq!(last, format!("brief {}", sha16(&b.as_bytes()[..at_last])));
    assert!(b.ends_with('\n') && !b.ends_with("\n\n"));
    // The same tree gives the tree of the record.
    let rec = write_record(&r);
    let tree = field(&rec, "tree");
    assert!(b.contains(&format!("=== tree ===\n{tree}\n")));
}

#[test]
fn an_edit_of_the_plan_changes_the_last_line() {
    let r = built();
    let before = brief(&r, &[]);
    r.write(
        PLAN,
        &PLAN_TEXT.replace("A slow sensor.", "A slow sensor, again."),
    );
    r.commit("plan edit");
    let after = brief(&r, &[]);
    assert_ne!(last_line(&before), last_line(&after));
    assert!(after.contains("A slow sensor, again."));
    // An edit of the spacing counts too: the hash covers the bytes.
    r.write(
        PLAN,
        &format!(
            "{}\n",
            PLAN_TEXT.replace("A slow sensor.", "A slow sensor, again.")
        ),
    );
    r.commit("trailing blank line");
    assert_ne!(last_line(&after), last_line(&brief(&r, &[])));
}

#[test]
fn the_role_changes_the_first_line_and_the_hash() {
    let r = built();
    let plain = brief(&r, &[]);
    let role = brief(&r, &["--role", "security-reviewer"]);
    assert!(
        role.starts_with(&format!("spec-dna-brief 2 {SLUG} security-reviewer\n")),
        "{role}"
    );
    assert_ne!(last_line(&plain), last_line(&role));
    // The rest of the text is the same.
    let rest = |t: &str| {
        t.split_once('\n')
            .unwrap()
            .1
            .rsplit_once("brief ")
            .unwrap()
            .0
            .to_string()
    };
    assert_eq!(rest(&plain), rest(&role));
    // The role `acceptor` is the role that `--role` leaves out.
    assert_eq!(brief(&r, &["--role", "acceptor"]), plain);
}

/// D72 item 4: `--role` can come more than once. The roles are sorted with no
/// duplicate, in the first line of the brief and in the entry of the skeleton.
#[test]
fn the_role_can_come_more_than_once_and_the_roles_are_sorted_in_the_line_and_the_entry() {
    let r = built();
    let two = brief(
        &r,
        &["--role", "security-reviewer", "--role", "db-reviewer"],
    );
    assert!(
        two.starts_with(&format!(
            "spec-dna-brief 2 {SLUG} db-reviewer,security-reviewer\n"
        )),
        "{two}"
    );
    // The order and a repeat change nothing.
    let swapped = brief(
        &r,
        &[
            "--role",
            "db-reviewer",
            "--role",
            "security-reviewer",
            "--role",
            "db-reviewer",
        ],
    );
    assert_eq!(two, swapped);
    assert_ne!(last_line(&two), last_line(&brief(&r, &[])));
    // The skeleton has one entry with both roles, and the number 1.
    let (code, out, err) = accept(
        &r,
        &[
            SLUG,
            "--session",
            "s1",
            "--role",
            "security-reviewer",
            "--role",
            "db-reviewer",
        ],
    );
    assert_eq!(code, 0, "{out}{err}");
    let t = r.read(RECORD);
    assert!(
        t.contains(
            "[[acceptor]]\nroles = [\"db-reviewer\", \"security-reviewer\"]\nbrief = \"pending\"\n"
        ),
        "{t}"
    );
    assert_eq!(t.matches("[[acceptor]]").count(), 1);
    // The JSON field is `roles`, an array of strings, and no field `role` (D72
    // item 6).
    std::fs::remove_file(r.dir.join(RECORD)).unwrap();
    let (code, out, err) = accept(
        &r,
        &[
            SLUG,
            "--session",
            "s1",
            "--role",
            "b-one",
            "--role",
            "a-two",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("\"roles\":[\"a-two\",\"b-one\"]"), "{out}");
    assert!(!out.contains("\"role\""), "{out}");
    // A bad name among the roles is a usage error.
    let (code, _, err) = accept(&r, &[SLUG, "--brief", "--role", "ok", "--role", "Bad"]);
    assert_eq!(code, 2, "{err}");
}

/// D72 item 3: a record of format 1 gets no new entry. The message says to delete
/// the record and accept again.
#[test]
fn a_record_of_format_1_is_refused_for_a_second_entry() {
    let r = built();
    write_record(&r);
    let old = r
        .read(RECORD)
        .replace("format = 2", "format = 1")
        .replace("roles = [\"acceptor\"]", "role = \"acceptor\"");
    r.write(RECORD, &old);
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s2"]);
    assert_eq!(code, 1, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(
        all.contains("format 1 is the format of the pre-release of 0.8.0; delete the record, commit, and accept again"),
        "{all}"
    );
    assert_eq!(r.read(RECORD), old, "the record is not changed");
}

#[test]
fn the_brief_reads_the_committed_files() {
    let r = built();
    let committed = brief(&r, &[]);
    // A file with an edit that HEAD does not have is a refusal, not another text.
    r.write(PLAN, &format!("{PLAN_TEXT}\nMore.\n"));
    let (code, out, err) = accept(&r, &[SLUG, "--brief"]);
    assert_eq!(code, 1, "{out}{err}");
    r.git(&["checkout", "--", PLAN]);
    assert_eq!(brief(&r, &[]), committed);
}

#[test]
fn the_skeleton_lists_each_requirement_with_its_proof_state_and_pending() {
    let r = built();
    let (code, out, err) = accept(&r, &[SLUG, "--session", "6c0e2f1a"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("wrote {RECORD}")), "{out}");
    assert!(out.lines().any(|l| l == "acceptor: 1"), "{out}");
    let t = r.read(RECORD);
    assert_eq!(field(&t, "format"), "2");
    assert_eq!(field(&t, "change"), SLUG);
    assert!(t.contains("scope = []\n"), "{t}");
    assert!(t.contains("paths = [\"src/valves.py\", \"tests/test_valves.py\"]\n"));
    assert_eq!(field(&t, "tree").len(), 16);
    assert_eq!(field(&t, "result"), "pending");
    assert!(t.contains("acknowledged-by = []\n"));
    // One acceptor entry with `pending` and the claims.
    assert!(t.contains("[[acceptor]]\nroles = [\"acceptor\"]\nbrief = \"pending\"\nsession = \"6c0e2f1a\"\nagent = \"unknown\"\nresult = \"pending\"\n"), "{t}");
    // One proof for each requirement of the delta. The tag proves one of them
    // in no report, so its state is `tagged`; the other has no tag.
    assert!(t.contains("[[proof]]\nrequirement = \"requirements/valves#sensor-alarm\"\nstate = \"none\"\ncount = 0\nhash = \"6394ce7293274888\"\n"), "{t}");
    assert!(t.contains("[[proof]]\nrequirement = \"requirements/valves#sensor-timeout\"\nstate = \"tagged\"\ncount = 0\nhash = \"6394ce7293274888\"\n"), "{t}");
    assert_eq!(t.matches("[[proof]]").count(), 2);
    // The folder is the only place that changed, and nothing is committed.
    assert_eq!(
        r.git_out(&["status", "--porcelain"]),
        format!("?? {RECORD}")
    );
    assert!(r.git_out(&["log", "-1", "--format=%s"]) == "code");
}

#[test]
fn the_tree_of_the_record_is_the_hash_of_the_listed_paths() {
    let r = built();
    let t = write_record(&r);
    let oid = |p: &str| r.git_out(&["rev-parse", &format!("HEAD:{p}")]);
    let text = format!(
        "spec-dna-tree 1\n100644 {}\t{CODE}\n100644 {}\t{TEST}\n",
        oid(CODE),
        oid(TEST)
    );
    assert_eq!(field(&t, "tree"), sha16(text.as_bytes()));
}

#[test]
fn a_proof_with_a_fresh_report_is_passed_once_and_names_its_case() {
    let evidence = "[evidence]\nreports = [\"reports/*\"]\n";
    let r = built_with(&format!("{}\n{evidence}", config("standard", "")));
    // The config keys of one table: write `[evidence]` before `[[roots]]` is not
    // needed, because a table can follow the arrays of tables.
    r.write(
        "reports/junit.xml",
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><testsuites><testsuite name=\"pytest\" errors=\"0\" failures=\"0\" skipped=\"0\" tests=\"2\" time=\"0.1\"><testcase classname=\"tests.test_valves\" name=\"test_overflow\" time=\"0.01\"/><testcase classname=\"tests.test_valves\" name=\"test_sensor_timeout\" time=\"0.01\"/></testsuite></testsuites>",
    );
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    let t = write_record(&r);
    // The entry holds the count and the hash of the names, not the names (ADR
    // 0059). The hash is the first 8 bytes of SHA-256 over the line
    // `spec-dna-cases 1` and the line `<length>:<name>` of each name.
    let hash = sha16(
        format!(
            "spec-dna-cases 1\n{}:test_sensor_timeout\n",
            "test_sensor_timeout".len()
        )
        .as_bytes(),
    );
    assert!(
        t.contains(&format!("requirement = \"requirements/valves#sensor-timeout\"\nstate = \"passed-once\"\ncount = 1\nhash = \"{hash}\"\n")),
        "{t}"
    );
    assert!(!t.contains("test_sensor_timeout"), "{t}");
    assert!(!t.contains("cases = "), "{t}");
    // A requirement that no tag names stays `none`.
    assert!(
        t.contains("requirement = \"requirements/valves#sensor-alarm\"\nstate = \"none\""),
        "{t}"
    );
}

#[test]
fn a_tag_above_an_import_line_binds_no_case_and_its_proof_is_tagged() {
    // The tag stands above an import line with the word `it`. The only case
    // that ends with `it` is `Pumps stops it` of another file, and its
    // `classname` is a path. The tag stands above no test, so it binds no case.
    let evidence = "[evidence]\nreports = [\"reports/*\"]\n";
    let r = built_with(&format!("{}\n{evidence}", config("standard", "")));
    r.write(
        TEST,
        "# covers: requirements/valves#overflow\ndef test_overflow():\n    ...\n\n\n# covers: requirements/valves#sensor-timeout\nfrom valves import it\n",
    );
    r.commit("tags");
    r.write(
        "reports/junit.xml",
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><testsuites><testsuite name=\"runner\" errors=\"0\" failures=\"0\" skipped=\"0\" tests=\"2\" time=\"0.1\"><testcase classname=\"tests.test_valves\" name=\"test_overflow\" time=\"0.01\"/><testcase classname=\"tests/test_pumps.py\" name=\"Pumps stops it\" time=\"0.01\"/></testsuite></testsuites>",
    );
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    let t = write_record(&r);
    assert!(
        t.contains(
            "requirement = \"requirements/valves#sensor-timeout\"\nstate = \"tagged\"\ncount = 0\nhash = \"6394ce7293274888\"\n"
        ),
        "{t}"
    );
}

#[test]
fn a_requirement_in_the_tree_has_its_state_from_the_tree() {
    // The requirement is in the tree already (a change with no delta): its
    // `verified-by` gives the state `verified`.
    let r = start(&config("standard", ""));
    r.write(INTENT, INTENT_TEXT);
    r.write(
        SPEC,
        "---\nstatus: approved\n---\n# Valve timeout\n\n## Delta\n\n- CHANGE requirements/valves#overflow@0000000000000000: When a bed overflows, the controller SHALL close the valve of that bed in 5 seconds.\n\n## Interfaces\n\nNone.\n\n## Decisions\n\nNone.\n\n## Concerns\n\n- [x] None.\n\n## Open questions\n\n- [x] None.\n",
    );
    r.write(PLAN, PLAN_TEXT);
    r.commit("plan");
    r.write(CODE, CODE_NEW);
    r.commit("code");
    let t = write_record(&r);
    // The target resolves, and the test file has a tag, so `tagged`.
    assert!(
        t.contains("[[proof]]\nrequirement = \"requirements/valves#overflow\"\nstate = \"tagged\""),
        "{t}"
    );
}

#[test]
fn the_scope_has_the_plan_and_the_shared_paths_and_the_paths_are_code_in_scope() {
    let r = built_with(&config(
        "standard",
        "shared-paths = [\"deps/*.lock\", \"docs/*.md\"]\n",
    ));
    r.write("deps/a.lock", "1\n");
    r.write("src/other.py", "y = 2\n");
    r.write("README.md", "# Project, edited\n");
    r.write("docs/notes.md", "# Notes\n");
    r.commit("more");
    let t = write_record(&r);
    // The 2 paths of the plan are in `paths`, so `scope` does not hold them
    // again (ADR 0054).
    assert!(
        t.contains("scope = [\"deps/*.lock\", \"docs/*.md\"]\n"),
        "{t}"
    );
    // The lock file is in the scope and is code. `src/other.py` is code outside
    // the scope, and the Markdown files are no code.
    assert!(
        t.contains("paths = [\"deps/a.lock\", \"src/valves.py\", \"tests/test_valves.py\"]\n"),
        "{t}"
    );
}

#[test]
fn a_deleted_code_path_stays_in_paths_with_an_absent_line() {
    let r = built();
    std::fs::remove_file(r.dir.join(CODE)).unwrap();
    r.commit("delete the code");
    let t = write_record(&r);
    assert!(
        t.contains("paths = [\"src/valves.py\", \"tests/test_valves.py\"]\n"),
        "{t}"
    );
    let oid = r.git_out(&["rev-parse", &format!("HEAD:{TEST}")]);
    let text = format!("spec-dna-tree 1\nabsent\t{CODE}\n100644 {oid}\t{TEST}\n");
    assert_eq!(field(&t, "tree"), sha16(text.as_bytes()));
}

#[test]
fn another_open_change_does_not_change_the_paths() {
    let r = built();
    let alone = {
        let t = write_record(&r);
        std::fs::remove_file(r.dir.join(RECORD)).unwrap();
        t
    };
    // The change `other` edits `src/other.py` in the same diff.
    r.write(
        "docs/intent/other/intent.md",
        &INTENT_TEXT.replace("Valve timeout", "Other"),
    );
    r.write(
        "docs/intent/other/plan.md",
        &PLAN_TEXT
            .replace("src/valves.py", "src/other.py")
            .replace("tests/test_valves.py", "tests/test_other.py"),
    );
    r.write("src/other.py", "y = 3\n");
    r.write("tests/test_other.py", "# nothing\n");
    r.commit("another change");
    let with_other = write_record(&r);
    assert_eq!(alone, with_other);
    assert_eq!(field(&with_other, "tree"), field(&alone, "tree"));
}

#[test]
fn after_the_code_merged_the_paths_are_the_paths_since_the_commit_of_the_plan() {
    let r = built();
    // The base is the head now: the diff against the base is empty.
    origin_head(&r.dir, "HEAD");
    let t = write_record(&r);
    assert!(
        t.contains("paths = [\"src/valves.py\", \"tests/test_valves.py\"]\n"),
        "{t}"
    );
    assert_eq!(field(&t, "tree").len(), 16);
}

#[test]
fn a_squash_commit_that_holds_the_plan_and_the_code_gives_the_code_paths() {
    // The pull request merged as one commit: it adds the plan and the code. The
    // fallback diffs from the first parent of that commit, so the code is in
    // `paths` (Q8 of the design 0.8.1).
    let r = start(&config("standard", ""));
    r.write(INTENT, INTENT_TEXT);
    r.write(SPEC, SPEC_TEXT);
    r.write(PLAN, PLAN_TEXT);
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    r.commit("the squash commit");
    // The base is the head now: the diff against the base is empty.
    origin_head(&r.dir, "HEAD");
    let t = write_record(&r);
    assert!(
        t.contains("paths = [\"src/valves.py\", \"tests/test_valves.py\"]\n"),
        "{t}"
    );
}

#[test]
fn a_root_commit_that_holds_the_plan_and_the_code_gives_the_code_paths() {
    // The first commit of the repository holds everything. It has no parent, so
    // the diff since the plan starts at the empty tree.
    let r = Repo::with_config(&config("standard", ""));
    r.write(".gitignore", "reports/\n");
    r.write(REQ, VALVES);
    r.write(INTENT, INTENT_TEXT);
    r.write(SPEC, SPEC_TEXT);
    r.write(PLAN, PLAN_TEXT);
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    r.commit("the root commit");
    origin_head(&r.dir, "HEAD");
    let t = write_record(&r);
    assert!(
        t.contains("paths = [\"src/valves.py\", \"tests/test_valves.py\"]\n"),
        "{t}"
    );
}

// A repository with the object format SHA-256. The empty tree of such a
// repository has another id than in a SHA-1 repository, and `before_commit`
// starts the diff at it for a root commit. Each case runs the same history in
// the default format too, so the 2 formats must give the same result.

/// A repository with the object format SHA-256 and a `spec-dna.toml`, as
/// [`Repo::with_config`] makes one. `None` when this git cannot make such a
/// repository. The test then has nothing to prove, and it says so.
fn sha256_repo(config_text: &str) -> Option<Repo> {
    let r = Repo::empty();
    let made = std::process::Command::new("git")
        .arg("-C")
        .arg(&r.dir)
        .args(["init", "-q", "-b", "main", "--object-format=sha256"])
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .expect("git runs");
    if !made.status.success() {
        eprintln!(
            "skip: this git cannot make a SHA-256 repository: {}",
            String::from_utf8_lossy(&made.stderr).trim()
        );
        return None;
    }
    assert_eq!(r.git_out(&["rev-parse", "--show-object-format"]), "sha256");
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{config_text}"),
    );
    Some(r)
}

/// The root commit holds the plan and the code. It has no parent.
fn root_commit_with_all(r: &Repo) {
    r.write(".gitignore", "reports/\n");
    r.write(REQ, VALVES);
    r.write(INTENT, INTENT_TEXT);
    r.write(SPEC, SPEC_TEXT);
    r.write(PLAN, PLAN_TEXT);
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    r.commit("the root commit");
}

#[test]
fn in_a_sha256_repository_a_root_commit_with_the_plan_gives_the_code_paths() {
    let Some(r) = sha256_repo(&config("standard", "")) else {
        return;
    };
    root_commit_with_all(&r);
    origin_head(&r.dir, "HEAD");
    let t = write_record(&r);
    assert!(
        t.contains("paths = [\"src/valves.py\", \"tests/test_valves.py\"]\n"),
        "{t}"
    );
}

/// Only a role of `[owners]` makes a record necessary here: the change is
/// `routine`, and `acceptance-for` is `none`.
fn owners_config() -> String {
    let base =
        config("standard", "").replace("acceptance-for = \"all\"", "acceptance-for = \"none\"");
    format!("{base}\n[owners]\n\"src/**\" = [\"valve-reviewer\"]\n")
}

/// The root commit on `main` with `origin/HEAD` on it, then the branch
/// `feature`. The branch changes no code, so the roles read the code paths since
/// the root commit that added the plan.
fn branch_with_no_code(r: &Repo) {
    root_commit_with_all(r);
    origin_head(&r.dir, "HEAD");
    r.git(&["checkout", "-q", "-b", "feature"]);
}

#[test]
fn in_a_sha256_repository_finish_reads_the_roles_since_a_root_commit() {
    // The change stays in the head: `finish`, `next` and `status` read its need.
    let run = |r: Repo| {
        branch_with_no_code(&r);
        r.write(INTENT, &INTENT_TEXT.replace("An alarm.", "A second alarm."));
        r.commit("docs");
        let (code, out, err) = r.run(&["finish", SLUG, "--dry-run"]);
        assert_eq!(code, 1, "{out}{err}");
        assert!(
            out.contains("SD927") && out.contains("needs the role `valve-reviewer`"),
            "{out}{err}"
        );
        let text = |args: &[&str]| {
            let (code, out, err) = r.run(args);
            assert_eq!(code, 0, "{args:?}: {out}{err}");
            // The line of the base names a commit id, which differs by format.
            out.lines()
                .filter(|l| !l.contains("base "))
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        (text(&["next", SLUG]), text(&["status"]))
    };
    let expected = run(Repo::with_config(&owners_config()));
    let Some(r) = sha256_repo(&owners_config()) else {
        return;
    };
    assert_eq!(run(r), expected);
}

#[test]
fn in_a_sha256_repository_check_reads_the_roles_of_a_deleted_change() {
    // The diff deletes the folder: `check` reads the need of the deleted change.
    let run = |r: Repo| {
        branch_with_no_code(&r);
        r.git(&["rm", "-r", "-q", "docs/intent/valve-timeout"]);
        r.commit("delete the folder");
        let (code, out, err) = r.run(&["check"]);
        assert_eq!(code, 1, "{out}{err}");
        // The summary names the commit of the base, which differs by format.
        out.lines()
            .filter(|l| !l.starts_with("spec-dna check:"))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let expected = run(Repo::with_config(&owners_config()));
    assert!(
        expected.iter().any(|l| l.contains("SD927")),
        "{expected:#?}"
    );
    let Some(r) = sha256_repo(&owners_config()) else {
        return;
    };
    assert_eq!(run(r), expected);
}

/// The pull request of a change whose plan has the section `Deviations`.
fn built_with_deviations(devs: &str) -> Repo {
    let r = start(&config("standard", ""));
    r.write(INTENT, INTENT_TEXT);
    r.write(SPEC, SPEC_TEXT);
    r.write(PLAN, &format!("{PLAN_TEXT}\n## Deviations\n\n{devs}\n"));
    r.commit("plan");
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    r.commit("code");
    r
}

#[test]
fn accept_refuses_a_plan_with_a_repeated_deviation_id() {
    // D88: the acceptor edits neither the plan nor the spec, so an item that is
    // not valid is a refusal before any write and before the brief.
    let r = built_with_deviations("- d1 (plan): The check moved.\n- d1 (plan): The test moved.");
    for args in [&[SLUG, "--session", "s1"][..], &[SLUG, "--brief"][..]] {
        let (code, out, err) = accept(&r, args);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
        assert!(
            err.contains("has an item that is not valid (SD939 at line ")
                && err.contains("the id `d1` is used already in `Deviations`")
                && err.contains("the builder fixes the item and commits, then run accept again"),
            "{args:?}: {err}"
        );
        assert!(out.is_empty(), "{args:?}: {out}");
        assert!(!r.dir.join(RECORD).exists());
    }
    // A valid list is no refusal (guard).
    let r = built_with_deviations("- d1 (plan): The check moved.\n- d2 (plan): The test moved.");
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn accept_refuses_an_early_plan_with_a_repeated_deviation_id() {
    // SD942: SD939 does not read a plan that the branch added at the pin 0.7.1,
    // but a record takes one entry for each id.
    let r = start(&config("standard", ""));
    let current = r.read("spec-dna.toml");
    let (_, rest) = current.split_once('\n').unwrap();
    r.write("spec-dna.toml", &format!("spec-dna = \"0.7.1\"\n{rest}"));
    r.write(INTENT, INTENT_TEXT);
    r.write(SPEC, SPEC_TEXT);
    r.write(
        PLAN,
        &format!(
            "{PLAN_TEXT}\n## Deviations\n\n- d1 (plan): The check moved.\n- d1 (plan): The test moved.\n"
        ),
    );
    r.commit("plan");
    r.write("spec-dna.toml", &current);
    r.commit("move the pin");
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    r.commit("code");
    for args in [&[SLUG, "--session", "s1"][..], &[SLUG, "--brief"][..]] {
        let (code, out, err) = accept(&r, args);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
        assert!(
            err.contains("has an item that is not valid (SD942 at line ")
                && err.contains("the id `d1` is used already in `Deviations`")
                && err.contains("the builder fixes the item and commits, then run accept again"),
            "{args:?}: {err}"
        );
        assert!(out.is_empty(), "{args:?}: {out}");
        assert!(!r.dir.join(RECORD).exists(), "{args:?}");
    }
}

#[test]
fn a_second_run_adds_an_acceptor_and_keeps_every_other_byte() {
    let r = built();
    write_record(&r);
    // The first acceptor writes its work by hand, with a comment.
    let mut t = r.read(RECORD);
    t = format!(
        "# my note\n{t}\n[[attempt]]\nacceptor = 1\ntext = \"Sent a NaN value.\"\noutcome = \"held\"\n"
    );
    r.write(RECORD, &t);
    let (code, out, err) = accept(
        &r,
        &[SLUG, "--role", "security-reviewer", "--session", "s2"],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.lines().any(|l| l == "acceptor: 2"), "{out}");
    let after = r.read(RECORD);
    assert!(after.starts_with("# my note\n"));
    assert!(
        after.contains(
            "[[attempt]]\nacceptor = 1\ntext = \"Sent a NaN value.\"\noutcome = \"held\"\n"
        )
    );
    assert!(after.contains("[[acceptor]]\nroles = [\"security-reviewer\"]\nbrief = \"pending\"\nsession = \"s2\"\nagent = \"unknown\"\nresult = \"pending\"\n"));
    assert_eq!(after.matches("[[acceptor]]").count(), 2);
    // Each byte of the old text is still there, in order.
    let (head, tail) = t.split_once("[[proof]]").unwrap();
    assert!(after.starts_with(head));
    assert!(after.contains(tail.trim_end()));
    // A third run gives the number 3.
    let (_, out, _) = accept(&r, &[SLUG, "--session", "s3"]);
    assert!(out.lines().any(|l| l == "acceptor: 3"), "{out}");
}

#[test]
fn a_second_run_after_a_code_edit_exits_1() {
    for committed in [true, false] {
        let r = built();
        write_record(&r);
        let first = r.read(RECORD);
        r.write(CODE, &format!("{CODE_NEW}\n\ndef more():\n    pass\n"));
        if committed {
            r.commit("edit the code");
        }
        let (code, out, err) = accept(&r, &[SLUG, "--session", "s2"]);
        assert_eq!(code, 1, "committed {committed}: {out}{err}");
        if committed {
            assert!(
                err.contains("changed since the record")
                    && err.contains("delete the record and accept again"),
                "{err}"
            );
        } else {
            // An edit that HEAD does not have is a refusal before the compare.
            assert!(err.contains("commit or remove"), "{err}");
        }
        assert_eq!(r.read(RECORD), first, "the refusal changes nothing");
    }
}

#[test]
fn a_second_run_after_a_markdown_edit_is_not_refused() {
    let r = built();
    write_record(&r);
    r.write("README.md", "# Project, edited\n");
    r.commit("docs");
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s2"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_session_that_is_absent_or_empty_is_unknown() {
    for args in [
        vec![SLUG],
        vec![SLUG, "--session", ""],
        vec![SLUG, "--session", "  "],
    ] {
        let r = built();
        let (code, out, err) = accept(&r, &args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        assert!(
            r.read(RECORD)
                .contains("session = \"unknown\"\nagent = \"unknown\"\n"),
            "{args:?}"
        );
    }
    // A value with a quote and a backslash is written as TOML.
    let r = built();
    let (code, _, err) = accept(&r, &[SLUG, "--session", "a\"b\\c"]);
    assert_eq!(code, 0, "{err}");
    assert!(r.read(RECORD).contains("session = \"a\\\"b\\\\c\"\n"));
}

#[test]
fn an_edit_that_head_does_not_have_is_a_refusal_in_both_forms() {
    type Edit = fn(&Repo);
    let edits: [(&str, Edit); 7] = [
        ("plan", |r| r.write(PLAN, &format!("{PLAN_TEXT}\nMore.\n"))),
        ("spec", |r| r.write(SPEC, &format!("{SPEC_TEXT}\nMore.\n"))),
        ("intent", |r| {
            r.write(INTENT, &format!("{INTENT_TEXT}\nMore.\n"))
        }),
        ("config", |r| {
            let t = r.read("spec-dna.toml");
            r.write("spec-dna.toml", &format!("{t}\n# edit\n"));
        }),
        ("staged plan", |r| {
            r.write(PLAN, &format!("{PLAN_TEXT}\nMore.\n"));
            r.git(&["add", PLAN]);
            // The working tree has the committed text again.
            r.write(PLAN, PLAN_TEXT);
        }),
        ("untracked file in the folder", |r| {
            r.write("docs/intent/valve-timeout/notes.txt", "x\n");
        }),
        ("deleted file", |r| {
            std::fs::remove_file(r.dir.join(SPEC)).unwrap();
        }),
    ];
    for (name, edit) in edits {
        for form in [vec![SLUG, "--brief"], vec![SLUG]] {
            let r = built();
            edit(&r);
            let before = r.git_out(&["status", "--porcelain"]);
            let (code, out, err) = accept(&r, &form);
            assert_eq!(code, 1, "{name} {form:?}: {out}{err}");
            assert!(
                err.contains("commit the work, then accept"),
                "{name}: {err}"
            );
            assert!(out.is_empty(), "{name}: {out}");
            assert_eq!(r.git_out(&["status", "--porcelain"]), before, "{name}");
            assert!(!r.dir.join(RECORD).exists(), "{name}");
        }
    }
}

#[test]
fn a_code_path_in_scope_with_an_edit_that_head_does_not_have_is_a_refusal_in_both_forms() {
    type Edit = fn(&Repo);
    let edits: [(&str, Edit); 5] = [
        ("untracked file", |r| r.write("src/scratch.py", "z = 1\n")),
        ("unstaged edit", |r| {
            r.write(CODE, &format!("{CODE_NEW}\n\ndef more():\n    pass\n"));
        }),
        ("staged edit", |r| {
            r.write(CODE, &format!("{CODE_NEW}\n\ndef more():\n    pass\n"));
            r.git(&["add", CODE]);
            r.write(CODE, CODE_NEW);
        }),
        ("deleted file", |r| {
            std::fs::remove_file(r.dir.join(TEST)).unwrap();
        }),
        ("untracked file in a new folder", |r| {
            r.write("src/new/scratch.py", "z = 1\n");
        }),
    ];
    for (name, edit) in edits {
        for form in [vec![SLUG, "--brief"], vec![SLUG]] {
            let r = built_with(&config("standard", ""));
            // The plan lists `src/valves.py` and `tests/test_valves.py` only, so
            // a scratch file is in scope through a glob.
            r.write(
                PLAN,
                &PLAN_TEXT.replace(
                    "- `tests/test_valves.py`\n",
                    "- `tests/test_valves.py`\n- `src/**`\n",
                ),
            );
            r.commit("a wider scope");
            edit(&r);
            let before = r.git_out(&["status", "--porcelain"]);
            let (code, out, err) = accept(&r, &form);
            assert_eq!(code, 1, "{name} {form:?}: {out}{err}");
            assert!(err.contains("commit or remove"), "{name}: {err}");
            assert!(out.is_empty(), "{name}: {out}");
            assert_eq!(r.git_out(&["status", "--porcelain"]), before, "{name}");
            assert!(!r.dir.join(RECORD).exists(), "{name}");
        }
    }
}

#[test]
fn an_untracked_file_out_of_scope_or_not_code_is_no_refusal() {
    let r = built();
    // `src/scratch.py` is code, but the plan lists exact paths and not this one.
    r.write("src/scratch.py", "z = 1\n");
    let (code, out, err) = accept(&r, &[SLUG, "--brief"]);
    assert_eq!(code, 0, "{out}{err}");
    // A Markdown file is not code.
    let r = built();
    r.write("notes.md", "# Notes\n");
    let (code, out, err) = accept(&r, &[SLUG, "--brief"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn an_uncommitted_record_alone_is_no_refusal() {
    let r = built();
    write_record(&r);
    // The record is untracked, and it is the only edit.
    assert_eq!(
        r.git_out(&["status", "--porcelain"]),
        format!("?? {RECORD}")
    );
    let (code, _, err) = accept(&r, &[SLUG, "--brief"]);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = accept(&r, &[SLUG, "--session", "s2"]);
    assert_eq!(code, 0, "{err}");
    // An edit of the record that is tracked and changed is no refusal either.
    r.commit("record");
    r.write(RECORD, &format!("{}\n# edit\n", r.read(RECORD)));
    let (code, _, err) = accept(&r, &[SLUG, "--brief"]);
    assert_eq!(code, 0, "{err}");
    // The brief does not read the record: the same text with or without it.
    let with_record = brief(&r, &[]);
    r.git(&["rm", "-q", "-f", RECORD]);
    r.commit("remove the record");
    assert_eq!(brief(&r, &[]), with_record);
}

#[test]
fn the_exit_codes() {
    let r = built();
    // 5: no folder for the slug.
    let (code, _, err) = accept(&r, &["no-such-change"]);
    assert_eq!(code, 5, "{err}");
    let (code, _, _) = accept(&r, &["no-such-change", "--brief"]);
    assert_eq!(code, 5);
    // 2: usage.
    for args in [
        vec![],
        vec![SLUG, "extra"],
        vec![SLUG, "--role", "Bad Role"],
        vec![SLUG, "--role", ""],
        vec![SLUG, "--role", "1abc"],
        vec![SLUG, "--brief", "--session", "s1"],
        vec!["a/b"],
        vec![".."],
    ] {
        let (code, _, err) = accept(&r, &args);
        assert_eq!(code, 2, "{args:?}: {err}");
    }
    // The options belong to `accept`.
    for args in [
        vec!["status", "--brief"],
        vec!["status", "--role", "x"],
        vec!["status", "--session", "x"],
    ] {
        let (code, _, err) = r.run(&args);
        assert_eq!(code, 2, "{args:?}: {err}");
        assert!(err.contains("is an option of `accept`"), "{err}");
    }
    // 3: the pin names another version.
    let toml = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &toml.replace(env!("CARGO_PKG_VERSION"), "0.0.1"),
    );
    r.commit("pin");
    let (code, _, err) = accept(&r, &[SLUG]);
    assert_eq!(code, 3, "{err}");
    r.write("spec-dna.toml", &toml);
    r.commit("pin back");
    // 0: both forms.
    assert_eq!(accept(&r, &[SLUG, "--brief"]).0, 0);
    assert_eq!(accept(&r, &[SLUG]).0, 0);
}

#[test]
fn a_change_with_no_plan_or_no_intent_is_a_refusal() {
    let r = start(&config("standard", ""));
    r.write(INTENT, INTENT_TEXT);
    r.commit("intent only");
    let (code, _, err) = accept(&r, &[SLUG]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("has no `plan.md`"), "{err}");
    let (code, _, _) = accept(&r, &[SLUG, "--brief"]);
    assert_eq!(code, 1);
    let r = start(&config("standard", ""));
    r.write(PLAN, PLAN_TEXT);
    r.commit("plan only");
    let (code, _, err) = accept(&r, &[SLUG]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("has no `intent.md`"), "{err}");
}

#[test]
fn the_command_works_in_each_profile() {
    for profile in ["lite", "standard", "strict"] {
        let r = built_with(&config(profile, ""));
        let b = brief(&r, &[]);
        assert!(b.starts_with("spec-dna-brief 2 "), "{profile}");
        let (code, out, err) = accept(&r, &[SLUG, "--session", "s1"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        assert!(r.read(RECORD).contains("[[acceptor]]"), "{profile}");
    }
}

#[test]
fn the_json_forms() {
    let r = built();
    let (code, out, err) = accept(&r, &[SLUG, "--brief", "--json"]);
    assert_eq!(code, 0, "{err}");
    let plain = brief(&r, &[]);
    assert!(
        out.starts_with(&format!(
            "{{\"slug\":\"{SLUG}\",\"roles\":[\"acceptor\"],\"brief\":\""
        )),
        "{out}"
    );
    let hash = last_line(&plain).strip_prefix("brief ").unwrap();
    assert!(out.contains(&format!("\"brief\":\"{hash}\"")), "{out}");
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s1", "--json"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out.trim_end(),
        format!(
            "{{\"slug\":\"{SLUG}\",\"path\":\"{RECORD}\",\"acceptor\":1,\"roles\":[\"acceptor\"],\"session\":\"s1\",\"created\":true}}"
        )
    );
    let (_, out, _) = accept(&r, &[SLUG, "--session", "s2", "--json"]);
    assert!(
        out.contains("\"acceptor\":2") && out.contains("\"created\":false"),
        "{out}"
    );
}

#[test]
fn the_help_lists_the_command_and_its_options() {
    let r = built();
    let (code, out, _) = r.run(&["accept", "--help"]);
    assert_eq!(code, 0);
    for word in [
        "--brief",
        "--role",
        "--session",
        "acceptance.toml",
        "spec-dna-brief 2",
    ] {
        assert!(out.contains(word), "{word}: {out}");
    }
    // The builder gives no paste: the acceptor runs the prompt line of `next`.
    assert!(
        out.contains("cd '<root>' && spec-dna accept <slug> --brief"),
        "{out}"
    );
    assert!(!out.contains("Give the whole output"), "{out}");
    let (_, all, _) = r.run(&["--help"]);
    assert!(all.contains("accept <slug>"), "{all}");
}

#[test]
fn a_skeleton_over_the_size_limit_is_refused_and_names_the_cause_and_the_fix() {
    // 500 code paths of 40 bytes each make a `paths` line over 16,384 bytes.
    let r = built_with(&config("standard", "shared-paths = [\"gen/*.txt\"]\n"));
    for n in 0..500 {
        r.write(&format!("gen/a_module_with_a_long_name_{n:04}.txt"), "x\n");
    }
    r.commit("many files");
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s1"]);
    assert_eq!(code, 1, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(all.contains("16384") || all.contains("16,384"), "{all}");
    assert!(
        all.contains("too many paths") && all.contains("Split the change"),
        "{all}"
    );
    // No file is written.
    assert!(!r.dir.join(RECORD).exists());
}

/// The `Files` section of a real plan has prose around its code spans. A word
/// in a code span (`accept`, `next`) or a phrase (`eval run --ab`) is no path,
/// so it stays out of `scope`. So is a bare name with no `/`, `.` or `*` (`Makefile`): the scope is a function of the plan text alone.
#[test]
fn the_scope_leaves_out_the_code_spans_that_are_no_paths() {
    let plan = "---\nstatus: approved\n---\n# Valve timeout\n\n## Files\n\n\
- `src/valves.py`, `src/other.py` The record, its rules, its writer, and the command with the brief.\n\
- `src/stage.rs`, `src/harness.rs` The item `accept` of `next`, the agent `acceptor`, the skill and the hook.\n\
- `src/check.rs`, `src/diag.rs` The codes, the group `acceptance`, the keys and the CLI.\n\
- `src/init.rs` The key that `init` writes, and the step of `finish` and `check`.\n\
- `schema/spec-dna.schema.json` The keys.\n\
- `tests/*.py`, `tests/golden/**` The tests and the golden files.\n\
- `.claude/agents/ownership.md` The file rows.\n\
- `src/eval_ab.rs` The arm `without` of `eval run --ab`.\n\
- `Makefile`, `Dockerfile`, `Cargo.toml` Three names.\n\
\n## Order\n\n- [x] t1: Close the valve. Files: `src/valves.py`. Verify: the test passes.\n\
\n## Risks\n\n- A slow sensor.\n\n## Proof\n\nThe test covers `requirements/valves#sensor-timeout`.\n";
    let r = start(&config("standard", ""));
    r.write(INTENT, INTENT_TEXT);
    r.write(SPEC, SPEC_TEXT);
    r.write(PLAN, plan);
    r.commit("plan");
    r.write(CODE, CODE_NEW);
    r.commit("code");
    let t = write_record(&r);
    let scope = t
        .lines()
        .find(|l| l.starts_with("scope = "))
        .unwrap_or_else(|| panic!("{t}"));
    for word in [
        "\"accept\"",
        "\"acceptance\"",
        "\"acceptor\"",
        "\"check\"",
        "\"finish\"",
        "\"init\"",
        "\"next\"",
        "\"without\"",
        "eval run --ab",
        "\"Dockerfile\"",
        "\"Makefile\"",
    ] {
        assert!(!scope.contains(word), "{word} in {scope}");
    }
    for path in [
        "\".claude/agents/ownership.md\"",
        "\"tests/*.py\"",
        "\"tests/golden/**\"",
        "\"schema/spec-dna.schema.json\"",
        "\"Cargo.toml\"",
    ] {
        assert!(scope.contains(path), "{path} not in {scope}");
    }
}

/// The scope is a function of the plan text. A bare word `next` in a code span
/// stays out, so an ignored untracked file of that name changes no byte of the
/// brief. A deleted root file with a dot stays in `paths`, as an `absent` line.
#[test]
fn the_scope_and_the_brief_do_not_depend_on_the_disk() {
    let plan = PLAN_TEXT.replace(
        "- `tests/test_valves.py`\n",
        "- `tests/test_valves.py`\n- `config.ini`, `Makefile`, `next` A setting, a build file and a word.\n",
    );
    let r = Repo::with_config(&config("standard", ""));
    r.write(".gitignore", "reports/\nnext\n");
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write("config.ini", "a = 1\n");
    r.write("Makefile", "all:\n");
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(INTENT, INTENT_TEXT);
    r.write(SPEC, SPEC_TEXT);
    r.write(PLAN, &plan);
    r.commit("plan");
    r.write(CODE, CODE_NEW);
    r.commit("code");
    let before = brief(&r, &[]);
    r.write("next", "an ignored file\n");
    assert_eq!(before, brief(&r, &[]));
    // A deleted root file with a dot stays in `paths`. A bare root file is no
    // part of the scope, with the file or without it.
    std::fs::remove_file(r.dir.join("config.ini")).unwrap();
    r.git(&["add", "-A"]);
    r.commit("delete files");
    let t = write_record(&r);
    assert!(t.contains("\"config.ini\""), "{t}");
    let scope = t.lines().find(|l| l.starts_with("scope = ")).unwrap();
    assert!(
        !scope.contains("Makefile") && !scope.contains("\"next\""),
        "{scope}"
    );
    let paths = t.lines().find(|l| l.starts_with("paths = ")).unwrap();
    assert!(paths.contains("\"config.ini\""), "{paths}");
}

/// A hand-written layout: other header forms, and an attempt between 2 acceptor
/// tables. The printed number is the position of the new entry.
#[test]
fn a_second_run_numbers_the_new_entry_by_its_position_in_a_hand_written_layout() {
    let r = built();
    write_record(&r);
    let t = r
        .read(RECORD)
        .replace("[[acceptor]]\n", "[[ acceptor ]]  # the first\n");
    let t = format!("{t}\n[[attempt]]\nacceptor = 1\ntext = \"Tried.\"\noutcome = \"held\"\n");
    r.write(RECORD, &t);
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s2"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.lines().any(|l| l == "acceptor: 2"), "{out}");
    // The attempt sits between the 2 acceptor tables: the third run still
    // numbers by position, after the last acceptor table.
    let t = r.read(RECORD);
    let t = format!("{t}\n[[attempt]]\nacceptor = 2\ntext = \"Tried 2.\"\noutcome = \"held\"\n");
    r.write(RECORD, &t);
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s3"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.lines().any(|l| l == "acceptor: 3"), "{out}");
    let after = r.read(RECORD);
    let at = |needle: &str| after.find(needle).unwrap();
    assert!(at("session = \"s2\"") < at("session = \"s3\""), "{after}");
    assert!(at("session = \"s3\"") < at("Tried 2."), "{after}");
}

/// A pull request whose plan has the `Files` lines `files`, and whose code
/// commit changes only the files that `edit` names. The base has a `Makefile`.
fn with_files(config_text: &str, files: &str, edit: &[&str]) -> Repo {
    // The task of the plan lists the first path of `files`.
    let task = files.split('`').nth(1).unwrap_or("src/valves.py");
    let plan = PLAN_TEXT
        .replace("- `src/valves.py`\n- `tests/test_valves.py`\n", files)
        .replace("Files: `src/valves.py`.", &format!("Files: `{task}`."));
    let r = Repo::with_config(config_text);
    r.write(".gitignore", "reports/\n");
    r.write(REQ, VALVES);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write("Makefile", "all:\n");
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(INTENT, INTENT_TEXT);
    r.write(SPEC, SPEC_TEXT);
    r.write(PLAN, &plan);
    r.commit("plan");
    for f in edit {
        r.write(f, "changed\n");
    }
    r.commit("code");
    r
}

#[test]
fn a_plan_with_bare_names_only_gives_no_record_that_could_never_be_fixed() {
    let r = with_files(
        &config("standard", ""),
        "- `Makefile`, `LICENSE`\n",
        &["Makefile"],
    );
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s1"]);
    assert_eq!(code, 1, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(all.contains("scope of the record is empty"), "{all}");
    assert!(
        all.contains("shared-paths") && all.contains("./Makefile"),
        "{all}"
    );
    assert!(!r.dir.join(RECORD).exists());
    // The brief refuses in the same way: it would give the same scope.
    let (code, out, err) = accept(&r, &[SLUG, "--brief"]);
    assert_eq!(code, 1, "{out}{err}");
}

#[test]
fn a_mixed_plan_where_only_a_bare_name_changes_is_refused_with_the_two_ways_out() {
    let r = with_files(
        &config("standard", ""),
        "- `src/valves.py`\n- `Makefile`\n",
        &["Makefile"],
    );
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s1"]);
    assert_eq!(code, 1, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(
        all.contains("`Makefile`") && all.contains("no `/`"),
        "{all}"
    );
    assert!(
        all.contains("shared-paths") && all.contains("./Makefile"),
        "{all}"
    );
}

#[test]
fn a_path_of_files_with_a_space_is_refused_with_the_real_cause_and_the_glob() {
    // The scope is not empty, and the changed file is only in `Files` with a space.
    let r = with_files(
        &config("standard", ""),
        "- `src/valves.py`\n- `src/a b.py`\n",
        &["src/a b.py"],
    );
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s1"]);
    assert_eq!(code, 1, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(
        all.contains("`src/a b.py`") && all.contains("has a space"),
        "{all}"
    );
    assert!(all.contains("`src/a*b.py`"), "the glob: {all}");
    assert!(!all.contains("no `/`"), "no false cause: {all}");
    // The scope is empty: the same cause.
    let r = with_files(&config("standard", ""), "- `src/a b.py`\n", &["src/a b.py"]);
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s1"]);
    assert_eq!(code, 1, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(
        all.contains("has a space") && all.contains("`src/a*b.py`"),
        "{all}"
    );
    assert!(!all.contains("no `/`"), "no false cause: {all}");
}

#[test]
fn the_two_ways_out_work_the_form_with_a_dot_slash_and_shared_paths() {
    // The form `./Makefile`.
    let r = with_files(
        &config("standard", ""),
        "- `src/valves.py`\n- `./Makefile`\n",
        &["Makefile"],
    );
    let t = write_record(&r);
    assert!(t.contains("\"./Makefile\""), "{t}");
    let paths = t.lines().find(|l| l.starts_with("paths = ")).unwrap();
    assert!(paths.contains("\"Makefile\""), "{paths}");
    // The key `shared-paths`.
    let r = with_files(
        &config("standard", "shared-paths = [\"Makefile\"]\n"),
        "- `src/valves.py`\n- `Makefile`\n",
        &["Makefile"],
    );
    let t = write_record(&r);
    let paths = t.lines().find(|l| l.starts_with("paths = ")).unwrap();
    assert!(paths.contains("\"Makefile\""), "{paths}");
}

// The invariants and the deviations in the skeleton and the brief (design
// 0.8.0, D6 and D7, slice S5).

const RULE_DOC: &str = "---\nstatus: active\napplies-to: [\"**\"]\n---\n# Safety\n\n## Rules\n\n- **valve-closed**: The controller SHALL close each valve on a fault.\n";

fn s5_config(keys: &str) -> String {
    config("standard", keys).replace(
        "[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]",
        "[layers.rules]\ntypes = [\"rule\"]\nmoves-to = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\", \"rules\"]",
    )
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

/// A pull request whose spec has the section `Invariants` with `items` and whose
/// plan has the section `Deviations` with `devs` (a section with no text is not
/// written).
fn s5_built(keys: &str, items: &dyn Fn(&str) -> String, devs: &str) -> Repo {
    s5_built_in(&s5_config(keys), items, devs)
}

/// Like `s5_built`, with the text of the configuration.
fn s5_built_in(config_text: &str, items: &dyn Fn(&str) -> String, devs: &str) -> Repo {
    let r = Repo::with_config(config_text);
    r.write(REQ, VALVES);
    r.write("docs/rules/safety.md", RULE_DOC);
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write("README.md", "# Project\n");
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    let (_, out, _) = r.run(&["show", "rules/safety#valve-closed", "--json"]);
    let h = out
        .split("\"hash\":\"")
        .nth(1)
        .and_then(|t| t.split('"').next())
        .unwrap()
        .to_string();
    let inv = items(&h);
    let spec = if inv.is_empty() {
        SPEC_TEXT.to_string()
    } else {
        SPEC_TEXT.replace(
            "## Concerns",
            &format!("## Invariants\n\n{inv}\n\n## Concerns"),
        )
    };
    let plan = if devs.is_empty() {
        PLAN_TEXT.to_string()
    } else {
        format!("{PLAN_TEXT}\n## Deviations\n\n{devs}\n")
    };
    r.write(INTENT, INTENT_TEXT);
    r.write(SPEC, &spec);
    r.write(PLAN, &plan);
    commit_plan_at_0_8_0(&r);
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    r.commit("code");
    r
}

fn pin_item(h: &str) -> String {
    format!("- rules/safety#valve-closed@{h}")
}

const DEVS: &str = "- d1 (plan): The timeout check moved to `src/sensors.rs`.\n- d2 (spec): The valve closes after 2 reads. Delta: ADD requirements/valves#sensor-timeout.";

#[test]
fn with_the_key_the_skeleton_has_one_pending_invariant_entry_for_each_item() {
    let r = s5_built("invariants = true\n", &pin_item, "");
    let (_, out, _) = r.run(&["show", "rules/safety#valve-closed", "--json"]);
    let h = out
        .split("\"hash\":\"")
        .nth(1)
        .and_then(|t| t.split('"').next())
        .unwrap();
    let t = write_record(&r);
    assert!(
        t.contains(&format!(
            "[[invariant]]\nid = \"rules/safety#valve-closed@{h}\"\nanswer = \"pending\"\n"
        )),
        "{t}"
    );
    assert_eq!(t.matches("[[invariant]]").count(), 1, "{t}");
    assert_eq!(t.matches("[[deviation]]").count(), 0, "{t}");
    // A second acceptor adds an acceptor entry and no second answer.
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s2", "--role", "second"]);
    assert_eq!(code, 0, "{out}{err}");
    let t = r.read(RECORD);
    assert_eq!(t.matches("[[invariant]]").count(), 1, "{t}");
    assert_eq!(t.matches("[[acceptor]]").count(), 2, "{t}");
}

#[test]
fn without_the_key_the_skeleton_and_the_brief_have_no_invariant() {
    let r = s5_built("", &pin_item, "");
    let t = write_record(&r);
    assert!(!t.contains("[[invariant]]"), "{t}");
    assert!(!brief(&r, &[]).contains("=== invariants ==="));
    // With the key the brief lists it, in the order of the file.
    let r = s5_built("invariants = true\n", &pin_item, "");
    let b = brief(&r, &[]);
    assert!(
        b.contains("=== invariants ===\n- rules/safety#valve-closed@"),
        "{b}"
    );
    assert!(b.find("=== tree ===").unwrap() < b.find("=== invariants ===").unwrap());
}

#[test]
fn the_skeleton_and_the_brief_list_the_deviations_with_no_key() {
    let r = s5_built("", &|_| String::new(), DEVS);
    let t = write_record(&r);
    assert_eq!(t.matches("[[deviation]]").count(), 2, "{t}");
    assert!(
        t.contains("[[deviation]]\nid = \"d1\"\nkind = \"plan\"\ntext = \"The timeout check moved to `src/sensors.rs`.\"\nverdict = \"pending\"\n"),
        "{t}"
    );
    assert!(t.contains("id = \"d2\"\nkind = \"spec\""), "{t}");
    let b = brief(&r, &[]);
    assert!(
        b.contains("=== deviations ===\n- d1 (plan): The timeout check moved to `src/sensors.rs`.\n- d2 (spec): The valve closes after 2 reads. Delta: ADD requirements/valves#sensor-timeout.\n"),
        "{b}"
    );
}

#[test]
fn none_gives_no_entry_and_an_item_that_is_not_valid_is_a_refusal() {
    // The item `none` is valid and gives no entry.
    let r = s5_built(
        "invariants = true\n",
        &|_| "- none".to_string(),
        "- d2 (plan): fine",
    );
    let t = write_record(&r);
    assert!(!t.contains("[[invariant]]"), "{t}");
    assert_eq!(t.matches("[[deviation]]").count(), 1, "{t}");
    assert!(t.contains("id = \"d2\""), "{t}");
    // An item that is not valid is a refusal, and it writes no record (D88).
    let r = s5_built(
        "invariants = true\n",
        &|_| "- none".to_string(),
        "- d1: no kind\n- d2 (plan): fine",
    );
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s1"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("has an item that is not valid (SD939 at line "),
        "{err}"
    );
    assert!(!r.dir.join(RECORD).exists(), "no write");
}

#[test]
fn the_brief_changes_when_an_invariant_or_a_deviation_changes() {
    let a = brief(&s5_built("invariants = true\n", &pin_item, ""), &[]);
    let b = brief(
        &s5_built("invariants = true\n", &pin_item, "- d1 (plan): A note."),
        &[],
    );
    assert_ne!(last_line(&a), last_line(&b));
    // The same files give the same brief.
    let c = brief(&s5_built("invariants = true\n", &pin_item, ""), &[]);
    assert_eq!(last_line(&a), last_line(&c));
}

/// A pull request whose base already holds the change, added under the pin
/// `pin`; a later commit of the base sets the pin of the binary. The spec has the
/// stale pin item and the plan has one deviation. The branch adds the code.
fn s5_in_base(pin: &str, keys: &str) -> Repo {
    let cfg = s5_config(keys);
    let r = Repo::new();
    // The binary reads the hash of the rule under its own pin.
    r.write("spec-dna.toml", &format!("spec-dna = \"{VERSION}\"\n{cfg}"));
    r.write(REQ, VALVES);
    r.write("docs/rules/safety.md", RULE_DOC);
    let (_, out, _) = r.run(&["show", "rules/safety#valve-closed", "--json"]);
    let h = out
        .split("\"hash\":\"")
        .nth(1)
        .and_then(|t| t.split('"').next())
        .unwrap()
        .to_string();
    r.write("spec-dna.toml", &format!("spec-dna = \"{pin}\"\n{cfg}"));
    r.write(CODE, CODE_OLD);
    r.write(TEST, TEST_OLD);
    r.write("README.md", "# Project\n");
    r.write(INTENT, INTENT_TEXT);
    r.write(
        SPEC,
        &SPEC_TEXT.replace(
            "## Concerns",
            &format!("## Invariants\n\n- rules/safety#valve-closed@{h}\n\n## Concerns"),
        ),
    );
    r.write(
        PLAN,
        &format!("{PLAN_TEXT}\n## Deviations\n\n- d1 (plan): The check moved.\n"),
    );
    r.commit("the change");
    r.write("spec-dna.toml", &format!("spec-dna = \"{VERSION}\"\n{cfg}"));
    r.write("README.md", "# Project, new pin\n");
    r.commit("move the pin");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(CODE, CODE_NEW);
    r.write(TEST, TEST_NEW);
    r.commit("code");
    r
}

#[test]
fn a_spec_and_a_plan_of_0_7_1_declare_nothing_to_the_skeleton_and_the_brief() {
    let r = s5_in_base("0.7.1", "invariants = true\n");
    let t = write_record(&r);
    assert!(
        !t.contains("[[invariant]]") && !t.contains("[[deviation]]"),
        "{t}"
    );
    let b = brief(&r, &[]);
    assert!(
        !b.contains("=== invariants ===") && !b.contains("=== deviations ==="),
        "{b}"
    );
}

#[test]
fn a_spec_and_a_plan_of_0_8_0_in_the_base_declare_their_items() {
    let r = s5_in_base("0.8.0", "invariants = true\n");
    let t = write_record(&r);
    assert!(
        t.contains("id = \"rules/safety#valve-closed@") && t.contains("[[deviation]]\nid = \"d1\""),
        "{t}"
    );
    let b = brief(&r, &[]);
    assert!(
        b.contains("=== invariants ===") && b.contains("=== deviations ==="),
        "{b}"
    );
}

#[test]
fn a_record_over_the_size_limit_names_the_largest_part_and_its_fix() {
    // Many deviations.
    let devs: String = (1..=300)
        .map(|n| format!("- d{n} (plan): The check number {n} moved.\n"))
        .collect();
    let r = s5_built("", &|_| String::new(), &devs);
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s1"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("the largest part is deviations")
            && err.contains("`Deviations` of the plan lists 300 items")
            && err.contains("Shorten the text of each item"),
        "{err}"
    );
    assert!(!err.contains("too many paths"), "{err}");
    assert!(!r.dir.join(RECORD).exists(), "no write");
    // One deviation with a long text: the same part, its size is named.
    let long = format!("- d1 (plan): {}", "long ".repeat(4000));
    let r = s5_built("", &|_| String::new(), &long);
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s1"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("the largest part is deviations (")
            && err.contains("`Deviations` of the plan lists 1 items"),
        "{err}"
    );
    // Many invariants (the key is on).
    let inv = |h: &str| -> String {
        (1..=250)
            .map(|n| format!("- rules/safety#rule-{n}@{h}\n"))
            .collect()
    };
    // The pins name rules that the fixture does not have: SD936 is off in the
    // base, so that the check of the size of the record is the one that refuses.
    let cfg = s5_config("invariants = true\n")
        .replace("SD608 = \"off\"", "SD608 = \"off\"\nSD936 = \"off\"");
    let r = s5_built_in(&cfg, &inv, "");
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s1"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("the largest part is invariants")
            && err.contains("`Invariants` of the spec lists 250 items")
            && err.contains("List fewer rules"),
        "{err}"
    );
    // A record under the limit is written.
    let r = s5_built("", &|_| String::new(), "- d1 (plan): fine");
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s1"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn the_message_of_a_record_over_the_limit_names_the_part_of_the_text_that_would_be_written() {
    // The paths: the message names the largest part with its size.
    let r = built_with(&config("standard", "shared-paths = [\"gen/*.txt\"]\n"));
    for n in 0..500 {
        r.write(&format!("gen/a_module_with_a_long_name_{n:04}.txt"), "x\n");
    }
    r.commit("many files");
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s1"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("the largest part is paths (") && err.contains("too many paths"),
        "{err}"
    );
    // The other tables: the record holds a long attempt, and a second acceptor
    // would push it over the limit.
    let r = built();
    write_record(&r);
    let t = r.read(RECORD);
    r.write(
        RECORD,
        &format!(
            "{t}\n[[attempt]]\nacceptor = 1\ntext = \"{}\"\noutcome = \"held\"\n",
            "a".repeat(16_384 - t.len() - 70)
        ),
    );
    assert!(r.read(RECORD).len() <= 16_384);
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s2", "--role", "second"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("the largest part is the other lines (")
            && err.contains("Shorten the text of the attempts"),
        "{err}"
    );
    // The answers of the invariants: a long reason that an acceptor wrote counts
    // under the invariants, not under the other tables.
    let r = s5_built("invariants = true\n", &pin_item, "");
    write_record(&r);
    let base_len = r.read(RECORD).len();
    let t = r.read(RECORD).replace(
        "answer = \"pending\"",
        &format!(
            "answer = \"not-affected\"\nreason = \"{}\"",
            "b".repeat(16_384 - base_len - 60)
        ),
    );
    assert!(t.len() <= 16_384, "{}", t.len());
    r.write(RECORD, &t);
    let (code, out, err) = accept(&r, &[SLUG, "--session", "s2", "--role", "second"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("the largest part is invariants (") && err.contains("shorten the answers"),
        "{err}"
    );
}

// A change of documents only (the amendment of 2026-12-07 of ADR 0032).

const GUIDE: &str = "docs/guides/setup.md";
const GUIDE_OLD: &str =
    "---\ntype: procedure\nstatus: active\n---\n# Setup\n\n## Steps\n\n- Install the controller.\n";
const GUIDE_NEW: &str = "---\ntype: procedure\nstatus: active\n---\n# Setup\n\n## Steps\n\n- Install the controller.\n- Calibrate each sensor.\n";
const HIGHER_RISK_INTENT: &str = "---\nstatus: accepted\nclass: higher-risk\n---\n# Valve timeout\n\n## Intent\n\nExplain the set-up of the controller.\n\n## Why now\n\nThe guide is short.\n\n## Out of scope\n\n- Code.\n";

/// A plan whose `Files` section lists `files` (code spans), and whose task has
/// the same paths in its `Files:` line.
fn plan_of(files: &[&str]) -> String {
    let list: String = files.iter().map(|f| format!("- `{f}`\n")).collect();
    let task: Vec<String> = files.iter().map(|f| format!("`{f}`")).collect();
    format!(
        "---\nstatus: approved\n---\n# Valve timeout\n\n## Files\n\n{list}\n## Order\n\n- [x] t1: Edit the guide. Files: {}. Verify: read it.\n\n## Risks\n\n- None.\n\n## Proof\n\nRead it.\n",
        task.join(", ")
    )
}

/// The base with the guide, then a branch with the plan in one commit and
/// `edits` in the next. The spec is `SPEC_TEXT` when `with_spec` is true.
fn docs_built(files: &[&str], with_spec: bool, edits: &[(&str, &str)]) -> Repo {
    let r = start(&config("standard", ""));
    r.write(GUIDE, GUIDE_OLD);
    r.commit("the guide");
    origin_head(&r.dir, "HEAD");
    r.write(INTENT, HIGHER_RISK_INTENT);
    if with_spec {
        r.write(SPEC, SPEC_TEXT);
    }
    r.write(PLAN, &plan_of(files));
    r.commit("plan");
    for (path, text) in edits {
        r.write(path, text);
    }
    r.commit("the work");
    r
}

fn docs_only() -> Repo {
    docs_built(&[GUIDE], false, &[(GUIDE, GUIDE_NEW)])
}

#[test]
fn the_brief_of_a_change_of_documents_lists_the_document_and_its_entry_is_the_tree() {
    let r = docs_only();
    let b = brief(&r, &[]);
    assert!(
        b.contains(&format!(
            "=== scope ===\nnone\n=== paths ===\n- {GUIDE}\n=== tree ===\n"
        )),
        "{b}"
    );
    let oid = r.git_out(&["rev-parse", &format!("HEAD:{GUIDE}")]);
    let text = format!("spec-dna-tree 1\n100644 {oid}\t{GUIDE}\n");
    assert!(
        b.contains(&format!("=== tree ===\n{}\n", sha16(text.as_bytes()))),
        "{b}"
    );
}

#[test]
fn the_skeleton_of_a_change_of_documents_has_the_same_paths_and_tree() {
    let r = docs_only();
    let b = brief(&r, &[]);
    let t = write_record(&r);
    assert!(t.contains(&format!("paths = [\"{GUIDE}\"]\n")), "{t}");
    let tree = field(&t, "tree");
    assert!(b.contains(&format!("=== tree ===\n{tree}\n")), "{b}");
    assert_ne!(tree, sha16(b"spec-dna-tree 1\n"));
}

#[test]
fn after_the_documents_merged_the_paths_are_the_documents_since_the_commit_of_the_plan() {
    // Step 4 of `paths`: the base is the head now, so the diff is empty, and the
    // document comes from the commits since the plan.
    let r = docs_only();
    origin_head(&r.dir, "HEAD");
    let t = write_record(&r);
    assert!(t.contains(&format!("paths = [\"{GUIDE}\"]\n")), "{t}");
    let oid = r.git_out(&["rev-parse", &format!("HEAD:{GUIDE}")]);
    let text = format!("spec-dna-tree 1\n100644 {oid}\t{GUIDE}\n");
    assert_eq!(field(&t, "tree"), sha16(text.as_bytes()));
}

#[test]
fn accept_refuses_an_uncommitted_edit_of_a_listed_document_in_both_forms() {
    type Edit = fn(&Repo);
    let edits: [(&str, Edit); 3] = [
        ("unstaged edit", |r| {
            r.write(GUIDE, &format!("{GUIDE_NEW}- More.\n"));
        }),
        ("staged edit", |r| {
            r.write(GUIDE, &format!("{GUIDE_NEW}- More.\n"));
            r.git(&["add", GUIDE]);
            r.write(GUIDE, GUIDE_NEW);
        }),
        ("deleted file", |r| {
            std::fs::remove_file(r.dir.join(GUIDE)).unwrap();
        }),
    ];
    for (name, edit) in edits {
        for form in [vec![SLUG, "--brief"], vec![SLUG]] {
            let r = docs_only();
            edit(&r);
            let (code, out, err) = accept(&r, &form);
            assert_eq!(code, 1, "{name} {form:?}: {out}{err}");
            assert!(
                err.contains("commit or remove") && err.contains(GUIDE),
                "{name}: {err}"
            );
            assert!(out.is_empty(), "{name}: {out}");
            assert!(!r.dir.join(RECORD).exists(), "{name}");
        }
    }
}

#[test]
fn guard_an_edit_of_a_document_out_of_scope_is_no_refusal_for_a_change_of_documents() {
    let r = docs_only();
    r.write("README.md", "# Project, edited\n");
    r.write("notes/draft.md", "# Draft\n");
    let (code, out, err) = accept(&r, &[SLUG, "--brief"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn the_documents_that_finish_writes_stay_out_of_paths() {
    // The glob of `Files` matches 3 documents that `finish` writes: the target of a
    // delta line, a roll-up document and a generated index. They are in the diff
    // and in scope, and `paths` does not list them.
    let rollup = "docs/requirements/system.md";
    let index = "docs/requirements/index.md";
    let r = docs_built(
        &[GUIDE, "docs/requirements/**"],
        true,
        &[
            (GUIDE, GUIDE_NEW),
            (REQ, &format!("{VALVES}\nA note.\n")),
            (
                rollup,
                "---\ntype: system\nrests-on: []\n---\n# System\n\n## Overview\n\nValves.\n\n## Constraints\n\n- None.\n",
            ),
            (
                index,
                "---\ngenerated: spec-dna index h:0000000000000000\n---\n# Requirements\n\n| Entry | Title | Status |\n| --- | --- | --- |\n| [valves](valves.md) | Valves | active |\n",
            ),
        ],
    );
    let t = write_record(&r);
    assert!(t.contains(&format!("paths = [\"{GUIDE}\"]\n")), "{t}");
}

#[test]
fn guard_a_change_of_code_keeps_its_paths_its_tree_and_its_brief_hash_of_0_9_0() {
    let r = built();
    let b = brief(&r, &[]);
    let t = write_record(&r);
    assert!(
        t.contains("paths = [\"src/valves.py\", \"tests/test_valves.py\"]\n"),
        "{t}"
    );
    // The values of the base d0b435db (0.9.0): a literal, so a change of the form is seen.
    assert_eq!(field(&t, "tree"), "f813d57cd8281aa3");
    // The brief of 0.9.0 to 0.9.3 had `d5b51c79cd127b72`. From 0.10.1, its part
    // `scope` holds no entry of `paths` (ADR 0054).
    assert_eq!(last_line(&b), "brief 4fb1eeaf821400cd");
}

#[test]
fn guard_a_change_with_code_and_documents_lists_the_code_only() {
    let r = docs_built(
        &[CODE, GUIDE],
        false,
        &[(CODE, CODE_NEW), (GUIDE, GUIDE_NEW)],
    );
    let t = write_record(&r);
    assert!(t.contains(&format!("paths = [\"{CODE}\"]\n")), "{t}");
    let oid = r.git_out(&["rev-parse", &format!("HEAD:{CODE}")]);
    let text = format!("spec-dna-tree 1\n100644 {oid}\t{CODE}\n");
    assert_eq!(field(&t, "tree"), sha16(text.as_bytes()));
}

/// `accept` writes the record `acceptance.toml` of the change. A link at that
/// path, to a file outside the repository or to nothing, is a refusal: the
/// reader of the record refuses a link first, and the check of the path before
/// the write (`mv::write_checked`) stops a link in a folder of the path. The link
/// stays, and nothing outside changes.
#[cfg(unix)]
#[test]
fn accept_does_not_write_the_record_through_a_link() {
    use common::outside::Outside;
    for victim in [Some("victim\n"), None] {
        let r = built();
        let out = Outside::new(victim);
        out.link_file(&r.dir.join(RECORD));
        let (code, o, err) = accept(&r, &[SLUG, "--session", "s1"]);
        assert_eq!(code, 1, "{o}{err}");
        assert!(
            err.contains("is not a regular file") || err.contains("the symbolic link"),
            "{err}"
        );
        let meta = std::fs::symlink_metadata(r.dir.join(RECORD)).unwrap();
        assert!(meta.file_type().is_symlink(), "the link stays");
        out.assert_untouched("accept");
    }
}
