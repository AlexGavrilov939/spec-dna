//! Tests of `check` for the change `agents-skills` (rules 14, 15, 17 and 19 of
//! its spec): SD501, SD502 and SD504 for the 12 paths of `.agents/skills/`,
//! SD503 and SD913 for the files of the tool, and the base of the checks.
//!
//! The setup of each test does not use the new code of `init`: it runs `init`
//! with no key, and then it adds the key to `spec-dna.toml` and copies the
//! generated files by hand. So on the base binary a test fails at the first
//! `check` with `unknown key` (exit code 3), and not in its setup. A test with
//! "guard" in its name passes on the base: it stops a change that is too wide.

mod common;

use common::*;
use std::fs;

const ADAPTER: &str = ".claude/skills/spec-dna/SKILL.md";
const ADAPTER_COPY: &str = ".agents/skills/spec-dna/SKILL.md";

/// The skills of the fixture.
const SKILLS: [&str; 3] = ["brainstorm", "specify", "review"];

fn copy_of(name: &str) -> String {
    format!(".agents/skills/spec-dna-{name}/SKILL.md")
}

fn claude_of(name: &str) -> String {
    format!(".claude/skills/spec-dna-{name}/SKILL.md")
}

/// The 4 copies of the fixture: the adapter copy and the 3 workflow copies.
fn copies() -> Vec<String> {
    let mut v = vec![ADAPTER_COPY.to_string()];
    v.extend(SKILLS.iter().map(|n| copy_of(n)));
    v
}

/// The `[harness]` table of the fixture at the level `level`.
fn harness(level: &str) -> String {
    let skills: Vec<String> = SKILLS.iter().map(|n| format!("\"{n}\"")).collect();
    format!(
        "[harness]\nlevel = \"{level}\"\nskills = [{}]\nreview-md = false\nprotect-tests = \"off\"\n",
        skills.join(", ")
    )
}

/// A committed project that `init` wrote with no key.
fn built(level: &str) -> Repo {
    let r = Repo::with_config(&format!(
        "\n[[roots]]\npath = \"docs\"\n\n{}",
        harness(level)
    ));
    r.write("docs/a.md", "---\ntype: research\n---\n# A\n\nText.\n");
    r.commit("start");
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("init");
    r
}

/// Sets the key in `[harness]`: `Some(value)` writes the line, `None` removes it.
fn set_key(r: &Repo, value: Option<bool>) {
    let text = r.read("spec-dna.toml");
    let text: String = text
        .lines()
        .filter(|l| !l.starts_with("agents-skills ="))
        .map(|l| format!("{l}\n"))
        .collect();
    let text = match value {
        None => text,
        Some(v) => text.replacen(
            "[harness]\n",
            &format!("[harness]\nagents-skills = {v}\n"),
            1,
        ),
    };
    r.write("spec-dna.toml", &text);
}

/// Writes the copies of the files of `.claude/skills/`, byte for byte, as `init` writes
/// them with the key.
fn put_copies(r: &Repo) {
    r.write(ADAPTER_COPY, &r.read(ADAPTER));
    for n in SKILLS {
        r.write(&copy_of(n), &r.read(&claude_of(n)));
    }
}

/// A committed project at the level `lean` with the key and its 4 copies.
fn keyed(value: bool) -> Repo {
    let r = built("lean");
    set_key(&r, Some(value));
    put_copies(&r);
    r.commit("copies");
    r
}

fn edit(r: &Repo, path: &str) {
    r.write(path, &format!("{}Own note.\n", r.read(path)));
}

/// An edit inside the block of the adapter skill, so its hash differs.
fn edit_block(r: &Repo, path: &str) {
    let text = r.read(path);
    assert!(text.contains("# spec-dna\n"), "{text}");
    r.write(path, &text.replacen("# spec-dna\n", "# spec-dna!\n", 1));
}

/// A marker of another version: the text is not what this version generates.
fn old_version(r: &Repo, path: &str) {
    let text = r.read(path);
    let marker = format!("v{VERSION} ");
    assert!(text.contains(&marker), "{path}");
    r.write(path, &text.replacen(&marker, "v0.0.1 ", 1));
}

/// The lines of a report that name `path`.
fn lines_of<'a>(out: &'a str, path: &str) -> Vec<&'a str> {
    out.lines()
        .filter(|l| l.starts_with(&format!("{path}:")))
        .collect()
}

/// The one line for `path`, which must have the code `code`.
fn one<'a>(out: &'a str, path: &str, code: &str) -> &'a str {
    let l = lines_of(out, path);
    assert_eq!(l.len(), 1, "{path}\n{out}");
    assert!(
        l[0].contains(&format!(" error {code} ")),
        "{path}: {}",
        l[0]
    );
    l[0]
}

/// `check` with the arguments `args`: the exit code and both streams together.
fn check(r: &Repo, args: &[&str]) -> (i32, String) {
    let mut a = vec!["check"];
    a.extend_from_slice(args);
    let (code, out, err) = r.run(&a);
    (code, format!("{out}{err}"))
}

/// `check --all` of a project that must have no finding.
fn assert_clean(r: &Repo) {
    let (code, out) = check(r, &["--all"]);
    assert_eq!(code, 0, "{out}");
}

const SD501_WORKFLOW: &str = "the generated harness file was edited by hand";
const SD501_BLOCK: &str = "the generated `skill` block was edited by hand";
const SD501_STRAY: &str = "the configuration does not generate this file, and it has an edit";
const SD502_STRAY: &str =
    "the configuration does not generate this file; run `spec-dna init --reconfigure` to remove it";

// --- SD501, SD502 and SD504 with `true`, rules 14 and 15

#[test]
fn an_edited_workflow_copy_gives_sd501() {
    let r = keyed(true);
    assert_clean(&r);
    let path = copy_of("review");
    edit(&r, &path);
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(one(&out, &path, "SD501").contains(SD501_WORKFLOW), "{out}");
    // The other copies and the files of `.claude/` are clean.
    for p in copies().iter().filter(|p| **p != path) {
        assert!(lines_of(&out, p).is_empty(), "{p}\n{out}");
    }
}

#[test]
fn a_workflow_copy_of_another_version_gives_sd502() {
    let r = keyed(true);
    let path = copy_of("specify");
    old_version(&r, &path);
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 1, "{out}");
    let l = one(&out, &path, "SD502");
    assert!(l.contains("differs from what spec-dna"), "{l}");
}

#[test]
fn an_absent_workflow_copy_gives_sd504() {
    let r = keyed(true);
    let path = copy_of("brainstorm");
    fs::remove_file(r.dir.join(&path)).unwrap();
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        one(&out, &path, "SD504").contains("the generated file is absent"),
        "{out}"
    );
}

#[test]
fn a_file_with_no_marker_at_the_path_of_a_workflow_copy_gives_sd504() {
    let r = keyed(true);
    let path = copy_of("review");
    r.write(&path, "My own skill.\n");
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        one(&out, &path, "SD504").contains("the file has no harness marker"),
        "{out}"
    );
}

#[test]
fn a_file_with_no_marker_at_the_path_of_a_skill_that_skills_does_not_list_is_a_file_of_the_project()
{
    let r = keyed(true);
    let path = copy_of("tdd");
    r.write(&path, "My own skill.\n");
    assert_clean(&r);
}

#[test]
fn the_level_none_scans_the_copies_with_the_key() {
    // At the level `none` no other file is generated, and the key scans the 4 copies.
    let r = built("none");
    set_key(&r, Some(true));
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 1, "{out}");
    for n in SKILLS {
        let path = copy_of(n);
        assert!(
            one(&out, &path, "SD504").contains("the generated file is absent"),
            "{out}"
        );
    }
    assert!(
        one(&out, ADAPTER_COPY, "SD504")
            .contains("the generated file is absent (the copy of the adapter skill)"),
        "{out}"
    );
    // An edited copy at the level `none` gives SD501.
    let lean = keyed(true);
    let path = copy_of("review");
    r.write(&path, &lean.read(&path));
    edit(&r, &path);
    let (_, out) = check(&r, &["--all"]);
    assert!(one(&out, &path, "SD501").contains(SD501_WORKFLOW), "{out}");
}

#[test]
fn the_adapter_copy_gives_sd501_sd502_and_sd504_with_true() {
    let r = keyed(true);
    edit_block(&r, ADAPTER_COPY);
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        one(&out, ADAPTER_COPY, "SD501").contains(SD501_BLOCK),
        "{out}"
    );
    // The copy has the message of `.claude/skills/spec-dna/SKILL.md`.
    let r = keyed(true);
    edit_block(&r, ADAPTER);
    let (_, out) = check(&r, &["--all"]);
    assert!(one(&out, ADAPTER, "SD501").contains(SD501_BLOCK), "{out}");

    let r = keyed(true);
    old_version(&r, ADAPTER_COPY);
    let (_, out) = check(&r, &["--all"]);
    let l = one(&out, ADAPTER_COPY, "SD502");
    assert!(
        l.contains("the `skill` adapter (v0.0.1) differs from what spec-dna"),
        "{l}"
    );

    let r = keyed(true);
    fs::remove_file(r.dir.join(ADAPTER_COPY)).unwrap();
    let (_, out) = check(&r, &["--all"]);
    assert!(
        one(&out, ADAPTER_COPY, "SD504")
            .contains("the generated file is absent (the copy of the adapter skill)"),
        "{out}"
    );
}

// --- SD501 and SD502 with `false`, rules 14 and 15

#[test]
fn with_false_each_unedited_copy_gives_sd502_and_an_edited_one_sd501() {
    let r = keyed(false);
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 1, "{out}");
    for p in copies() {
        assert!(one(&out, &p, "SD502").contains(SD502_STRAY), "{p}\n{out}");
    }
    edit(&r, &copy_of("review"));
    edit_block(&r, ADAPTER_COPY);
    let (_, out) = check(&r, &["--all"]);
    assert!(
        one(&out, &copy_of("review"), "SD501").contains(SD501_STRAY),
        "{out}"
    );
    one(&out, ADAPTER_COPY, "SD501");
    // An unedited copy next to an edited one stays SD502.
    one(&out, &copy_of("specify"), "SD502");
}

#[test]
fn with_false_a_file_with_no_marker_is_a_file_of_the_project() {
    let r = keyed(false);
    for p in copies() {
        r.write(&p, "My own file.\n");
    }
    assert_clean(&r);
}

// --- The tree that `check` reads, rule 17

#[test]
fn an_untracked_copy_counts_in_the_working_tree() {
    // The commit has the key and no copy: each copy is absent.
    let r = built("lean");
    set_key(&r, Some(true));
    r.commit("key");
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 1, "{out}");
    for p in copies() {
        one(&out, &p, "SD504");
    }
    // The copies are in the working tree and not in git: they count there.
    put_copies(&r);
    edit(&r, &copy_of("review"));
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        one(&out, &copy_of("review"), "SD501").contains(SD501_WORKFLOW),
        "{out}"
    );
    for p in copies().iter().filter(|p| **p != copy_of("review")) {
        assert!(lines_of(&out, p).is_empty(), "{p}\n{out}");
    }
}

#[test]
fn staged_reads_the_index_for_the_copies() {
    let r = keyed(true);
    let path = copy_of("review");
    edit(&r, &path);
    // The edit is not staged: the index has the clean copy.
    let (code, out) = check(&r, &["--staged", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(lines_of(&out, &path).is_empty(), "{out}");
    // The edit is staged: the index has the edited copy.
    r.git(&["add", &path]);
    let (code, out) = check(&r, &["--staged", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(one(&out, &path, "SD501").contains(SD501_WORKFLOW), "{out}");
    // A copy that the index lacks is absent.
    r.git(&["rm", "-q", "--cached", &path]);
    let (code, out) = check(&r, &["--staged", "--all"]);
    assert_eq!(code, 1, "{out}");
    one(&out, &path, "SD504");
}

#[test]
fn a_finding_that_the_base_holds_is_not_new() {
    // Each copy of the base is already edited or old: the base reports it.
    let r = keyed(true);
    edit(&r, &copy_of("review"));
    old_version(&r, &copy_of("specify"));
    edit_block(&r, ADAPTER_COPY);
    fs::remove_file(r.dir.join(copy_of("brainstorm"))).unwrap();
    r.commit("findings");
    let (code, out) = check(&r, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains(" SD50"), "{out}");
    // The teeth: `--all` reports each finding, so the binary reads the copies.
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 1, "{out}");
    one(&out, &copy_of("review"), "SD501");
    one(&out, &copy_of("specify"), "SD502");
    one(&out, ADAPTER_COPY, "SD501");
    one(&out, &copy_of("brainstorm"), "SD504");
}

#[test]
fn a_new_finding_next_to_a_finding_of_the_base_is_new() {
    let r = keyed(true);
    edit(&r, &copy_of("review"));
    r.commit("a finding");
    // The same finding is not new. A second copy that is edited is the one new finding.
    edit(&r, &copy_of("specify"));
    let (code, out) = check(&r, &[]);
    assert_eq!(code, 1, "{out}");
    one(&out, &copy_of("specify"), "SD501");
    assert!(lines_of(&out, &copy_of("review")).is_empty(), "{out}");
}

// --- No key: the guards of rules 14, 15 and 3

#[test]
fn guard_the_edits_of_these_tests_give_the_findings_for_the_claude_code_form() {
    // The helpers `edit`, `edit_block` and `old_version` must give the codes that
    // the tests above expect. The base gives them for `.claude/skills/`, with no key.
    let r = built("lean");
    edit(&r, &claude_of("review"));
    old_version(&r, &claude_of("specify"));
    edit_block(&r, ADAPTER);
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        one(&out, &claude_of("review"), "SD501").contains(SD501_WORKFLOW),
        "{out}"
    );
    assert!(
        one(&out, &claude_of("specify"), "SD502").contains("differs from what spec-dna"),
        "{out}"
    );
    assert!(one(&out, ADAPTER, "SD501").contains(SD501_BLOCK), "{out}");
    // A version-only change of the block marker is SD502.
    let r = built("lean");
    old_version(&r, ADAPTER);
    let (_, out) = check(&r, &["--all"]);
    let l = one(&out, ADAPTER, "SD502");
    assert!(
        l.contains("the `skill` adapter (v0.0.1) differs from what spec-dna"),
        "{l}"
    );
    // An absent workflow file is SD504, and a file with no marker too.
    let r = built("lean");
    fs::remove_file(r.dir.join(claude_of("brainstorm"))).unwrap();
    r.write(&claude_of("review"), "My own skill.\n");
    let (_, out) = check(&r, &["--all"]);
    assert!(
        one(&out, &claude_of("brainstorm"), "SD504").contains("the generated file is absent"),
        "{out}"
    );
    assert!(
        one(&out, &claude_of("review"), "SD504").contains("the file has no harness marker"),
        "{out}"
    );
}

#[test]
fn guard_with_no_key_a_copy_with_any_text_gives_no_sd501_sd502_or_sd504() {
    let r = built("lean");
    for p in copies() {
        r.write(&p, "Any text.\n");
    }
    // A copy with a marker of this version, also edited, gives nothing.
    r.write(
        &copy_of("review"),
        &format!("{}Own note.\n", r.read(&claude_of("review"))),
    );
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 0, "{out}");
    for p in copies() {
        assert!(lines_of(&out, &p).is_empty(), "{p}\n{out}");
    }
    // The same at the level `none`.
    let r = built("none");
    for p in copies() {
        r.write(&p, "Any text.\n");
    }
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn with_false_and_no_copy_the_check_is_clean() {
    let r = built("lean");
    set_key(&r, Some(false));
    assert_clean(&r);
}

// --- SD503, rule 19

/// The text of the pin line of the configuration, so that a test can edit
/// something else in the same file.
fn other_edit(r: &Repo) {
    let text = r.read("spec-dna.toml");
    r.write("spec-dna.toml", &format!("{text}\n# a note\n"));
}

fn sd503(out: &str) -> bool {
    out.contains(" SD503 ")
}

#[test]
fn the_commit_that_sets_the_key_and_adds_the_copies_gives_no_sd503() {
    let r = built("lean");
    set_key(&r, Some(true));
    put_copies(&r);
    r.commit("copies");
    let (code, out) = check(&r, &["--base", "HEAD~1"]);
    assert_eq!(code, 0, "{out}");
    assert!(!sd503(&out), "{out}");
    // The teeth: a document in a later commit gives SD503 for the same
    // configuration change.
    r.write("docs/b.md", "---\ntype: research\n---\n# B\n\nText.\n");
    r.commit("document");
    let (_, out) = check(&r, &["--base", "HEAD~2"]);
    assert!(sd503(&out), "{out}");
}

#[test]
fn the_commit_that_sets_false_and_removes_the_copies_gives_no_sd503() {
    // The key is only in the base: the head has `false`.
    let r = keyed(true);
    set_key(&r, Some(false));
    for p in copies() {
        fs::remove_file(r.dir.join(p)).unwrap();
    }
    r.commit("remove the copies");
    let (code, out) = check(&r, &["--base", "HEAD~1"]);
    assert_eq!(code, 0, "{out}");
    assert!(!sd503(&out), "{out}");
    // The key is deleted in the head: the base has `true`.
    let r = keyed(true);
    set_key(&r, None);
    for p in copies() {
        fs::remove_file(r.dir.join(p)).unwrap();
    }
    r.commit("remove the key");
    let (_, out) = check(&r, &["--base", "HEAD~1"]);
    assert!(!sd503(&out), "{out}");
}

#[test]
fn guard_with_no_key_sd503_counts_a_copy() {
    let r = built("lean");
    other_edit(&r);
    r.write(ADAPTER_COPY, "Any text.\n");
    r.commit("config and a copy");
    let (_, out) = check(&r, &["--base", "HEAD~1"]);
    assert!(sd503(&out), "{out}");
}

#[test]
fn with_false_in_both_sd503_counts_a_copy() {
    // The key alone does not make a copy a file of the tool.
    let r = built("lean");
    set_key(&r, Some(false));
    r.commit("false");
    other_edit(&r);
    r.write(ADAPTER_COPY, "Any text.\n");
    r.commit("config and a copy");
    let (_, out) = check(&r, &["--base", "HEAD~1"]);
    assert!(sd503(&out), "{out}");
}

// --- SD913, rule 19

const CONFIG: &str = "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.decisions]\ntypes = [\"decision\"]\ndir = \"adr\"\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"decisions\"]\nkeep = \"until-finished\"\n";
const INTENT: &str =
    "---\nstatus: accepted\nclass: routine\n---\n# Dose\n\n## Intent\n\nThe dose is too high.\n";
const PLAN: &str = "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/dose.py`\n\n## Order\n\n- [ ] t1: Edit the code. Files: `src/dose.py`. Verify: a test.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n";
const ADR: &str = "---\nstatus: accepted\n---\n# Store\n\n## Decision Outcome\n\nA file.\n";

/// The `[harness]` table of the change fixtures: the level `none`, so that no other file is expected.
fn none_table(key: Option<bool>) -> String {
    match key {
        None => "\n[harness]\nlevel = \"none\"\n".to_string(),
        Some(v) => format!("\n[harness]\nlevel = \"none\"\nagents-skills = {v}\n"),
    }
}

/// A project with the change `dose`, the base commit on `main`, and the branch
/// `feature`. The head edits the code of the plan and adds a copy.
fn change(base_key: Option<bool>, head_key: Option<bool>) -> Repo {
    let r = Repo::with_config(&format!("{CONFIG}{}", none_table(base_key)));
    r.write("docs/adr/0001-store.md", ADR);
    r.write("docs/intent/dose/intent.md", INTENT);
    r.write("docs/intent/dose/plan.md", PLAN);
    r.write("src/dose.py", "x = 1\n");
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    if head_key != base_key {
        let text = r
            .read("spec-dna.toml")
            .replace(&none_table(base_key), &none_table(head_key));
        r.write("spec-dna.toml", &text);
    }
    r.write("src/dose.py", "x = 2\n");
    // The pull request touches the folder of the change, so the change is a part of it.
    r.write(
        "docs/intent/dose/plan.md",
        &PLAN.replace("- [ ] t1:", "- [x] t1:"),
    );
    r.write(ADAPTER_COPY, "Any text.\n");
    r
}

fn sd913(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.contains(" SD913 ")).collect()
}

fn run_change(r: &Repo) -> String {
    let (code, out, err) = r.run(&["check"]);
    assert!(
        code == 0 || code == 1,
        "check exit {code}\n--- stdout\n{out}--- stderr\n{err}"
    );
    out
}

#[test]
fn guard_with_no_key_sd913_reports_a_copy_outside_the_plan() {
    let out = run_change(&change(None, None));
    let found = sd913(&out);
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].starts_with(&format!("{ADAPTER_COPY}:")), "{out}");
}

#[test]
fn sd913_reports_a_copy_with_false_in_both() {
    let out = run_change(&change(Some(false), Some(false)));
    assert_eq!(sd913(&out).len(), 1, "{out}");
}

#[test]
fn sd913_does_not_report_a_copy_with_the_key_in_the_head() {
    let out = run_change(&change(None, Some(true)));
    assert!(sd913(&out).is_empty(), "{out}");
    let out = run_change(&change(Some(true), Some(true)));
    assert!(sd913(&out).is_empty(), "{out}");
}

#[test]
fn sd913_does_not_report_a_copy_with_the_key_only_in_the_lifecycle_base() {
    let out = run_change(&change(Some(true), Some(false)));
    assert!(sd913(&out).is_empty(), "{out}");
    let out = run_change(&change(Some(true), None));
    assert!(sd913(&out).is_empty(), "{out}");
}

// --- A symbolic link at a copy path, rule 2: each copy is a real file

/// The link of a case, as `(path of the link, paths that it covers)`.
#[cfg(unix)]
fn linked(r: &Repo, kind: &str) -> (String, Vec<String>) {
    let (at, to, covered): (&str, &str, Vec<String>) = match kind {
        "file" => (
            ".agents/skills/spec-dna-review/SKILL.md",
            "../../../.claude/skills/spec-dna-review/SKILL.md",
            vec![copy_of("review")],
        ),
        "folder" => (
            ".agents/skills/spec-dna-review",
            "../../.claude/skills/spec-dna-review",
            vec![copy_of("review")],
        ),
        _ => (".agents/skills", "../.claude/skills", copies()),
    };
    let p = r.dir.join(at);
    if p.is_dir() {
        fs::remove_dir_all(&p).unwrap();
    } else {
        fs::remove_file(&p).unwrap();
    }
    std::os::unix::fs::symlink(to, &p).unwrap();
    (at.to_string(), covered)
}

#[cfg(unix)]
#[test]
fn a_link_at_a_copy_path_gives_one_finding_for_the_link() {
    // With `true` the finding is SD504 (the real files are absent); with `false`
    // it is SD502 (the configuration does not generate the files). The paths that
    // the link covers have no finding of their own, also a copy that `skills` does
    // not list and a path that does not exist.
    for (value, code_name) in [(true, "SD504"), (false, "SD502")] {
        for kind in ["file", "folder", "top"] {
            let r = keyed(value);
            let (at, covered) = linked(&r, kind);
            let (code, out) = check(&r, &["--all"]);
            let label = format!("{value} {kind}");
            assert_eq!(code, 1, "{label}: {out}");
            let l = one(&out, &at, code_name);
            assert!(l.contains("symbolic link"), "{label}: {l}");
            assert!(l.contains(&format!("`{at}`")), "{label}: {l}");
            for p in covered.iter().filter(|p| **p != at) {
                assert!(lines_of(&out, p).is_empty(), "{label}: {p}\n{out}");
            }
            // A path that the link does not cover has no finding of the link. With
            // `false`, it is a stray copy (SD502), as with no link.
            for p in copies().iter().filter(|p| !covered.contains(p)) {
                for l in lines_of(&out, p) {
                    assert!(!l.contains("symbolic link"), "{label}: {l}");
                }
                assert_eq!(
                    lines_of(&out, p).len(),
                    usize::from(!value),
                    "{label}: {p}\n{out}"
                );
            }
            // No path of a copy that the project does not have is named.
            let all = out
                .lines()
                .filter(|l| l.starts_with(".agents/skills/spec-dna-tdd"))
                .count();
            assert_eq!(all, 0, "{label}: {out}");
        }
    }
}

#[cfg(unix)]
#[test]
fn guard_with_no_key_a_link_in_the_neutral_folder_gives_no_finding() {
    let r = built("lean");
    std::fs::create_dir_all(r.dir.join(".agents")).unwrap();
    std::os::unix::fs::symlink("../.claude/skills", r.dir.join(".agents/skills")).unwrap();
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 0, "{out}");
}

// --- A file that is not text at a copy path

const NOT_TEXT: [u8; 4] = [0xff, 0xfe, 0x00, 0x41];

#[test]
fn a_copy_that_is_not_text_is_reported_as_such_and_not_as_absent() {
    let r = keyed(true);
    let path = copy_of("review");
    fs::write(r.dir.join(&path), NOT_TEXT).unwrap();
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 1, "{out}");
    let l = one(&out, &path, "SD504");
    assert!(l.contains("the file has no harness marker"), "{l}");
    assert!(!l.contains("absent"), "{l}");
    // The adapter copy: no message of an absent file either. As for
    // `.claude/skills/spec-dna/SKILL.md`, a file with no block gives no other finding.
    let r = keyed(true);
    fs::write(r.dir.join(ADAPTER_COPY), NOT_TEXT).unwrap();
    let (_, out) = check(&r, &["--all"]);
    assert!(
        !lines_of(&out, ADAPTER_COPY)
            .iter()
            .any(|l| l.contains("absent")),
        "{out}"
    );
}

#[test]
fn a_finding_for_a_copy_that_is_not_text_is_not_new_when_the_base_has_the_same_bytes() {
    let r = keyed(true);
    fs::write(r.dir.join(copy_of("review")), NOT_TEXT).unwrap();
    fs::write(r.dir.join(ADAPTER_COPY), NOT_TEXT).unwrap();
    r.commit("not text");
    // The working tree reads the same bytes as the base: no new finding.
    let (code, out) = check(&r, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains(" SD50"), "{out}");
    // The teeth: `--all` reports them.
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(!lines_of(&out, &copy_of("review")).is_empty(), "{out}");
}

// --- Rule 21: a file that is not text, other than a copy, keeps the read of 0.8.2

#[test]
fn guard_lite_with_no_key_a_claude_md_that_is_not_text_gives_the_result_of_0_8_2() {
    // The working tree reads `CLAUDE.md` as text, so a file that is not UTF-8 gives no
    // line, also when the generated line is in it. The base commit reads the bytes as
    // lossy text. The result of 0.8.2 is the new finding `the model-team line is absent`.
    let r = Repo::with_config(&format!(
        "profile = \"lite\"\n\n[[roots]]\npath = \"docs\"\n\n{}",
        harness("lean")
    ));
    r.write("docs/a.md", "---\ntype: research\n---\n# A\n\nText.\n");
    r.commit("start");
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("init");
    // The generated line stays, and a byte that is not UTF-8 follows it.
    let mut bytes = fs::read(r.dir.join("CLAUDE.md")).unwrap();
    bytes.extend_from_slice(&[0xe9, b'\n']);
    fs::write(r.dir.join("CLAUDE.md"), bytes).unwrap();
    r.commit("not text");
    let (code, out) = check(&r, &["--base", "HEAD~1"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        one(&out, "CLAUDE.md", "SD504").contains("the model-team line is absent"),
        "{out}"
    );
}
