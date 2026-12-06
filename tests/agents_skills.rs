//! Tests of `init` and `upgrade` for the change `agents-skills` (rules 1 to 5, 7,
//! 9 to 13 of its spec, and the `standard` side of rule 8): the key `[harness]
//! agents-skills`, the 12 copies in `.agents/skills/`, the value `agents-skills`
//! of question 10, the default of rule 9, the removals of rule 5 and the note of
//! `upgrade`. The tests of `check` are in `tests/agents_skills_check.rs`. The
//! guard of `lite` is in `tests/agents_skills_lite.rs`.
//!
//! A test with "guard" in its name passes on the base binary: it stops a change
//! that is too wide. Each other test fails on the base. A test that needs the
//! key fails there with `unknown key` (exit code 3) or, for the value of question
//! 10, with the exit code 2 of an unknown adapter.

mod common;

use common::{Repo, VERSION, normalize_marker};
use std::fs;
use std::path::Path;

/// The 11 names of the skills, in the order of `Skill::ALL`.
const NAMES: [&str; 11] = [
    "brainstorm",
    "specify",
    "clarify",
    "write-plan",
    "execute",
    "tdd",
    "review",
    "verify",
    "finish",
    "debug",
    "post-mortem",
];

/// The 3 skills of the fixtures, in the order of `NAMES`.
const THREE: [&str; 3] = ["brainstorm", "specify", "review"];

/// The e-mail of the project, for the key `approvers`.
const OWNER: &str = "owner@example.test";

const ADAPTER: &str = ".claude/skills/spec-dna/SKILL.md";
const ADAPTER_COPY: &str = ".agents/skills/spec-dna/SKILL.md";

/// The adapters of question 10 with no new value.
const PLAIN: &str = "\"agents-md\", \"claude-md\", \"skill\"";
/// The same with the new value.
const WITH: &str = "\"agents-md\", \"claude-md\", \"skill\", \"agents-skills\"";

/// The earlier pin of a project that `upgrade` moves.
const OLD_PIN: &str = "0.8.1";

/// The note of rule 13.
const NOTE: &str = "note: set [harness] agents-skills = true to write the skills also into .agents/skills/, which Codex and Gemini CLI read";

fn claude_of(name: &str) -> String {
    format!(".claude/skills/spec-dna-{name}/SKILL.md")
}

fn copy_of(name: &str) -> String {
    format!(".agents/skills/spec-dna-{name}/SKILL.md")
}

/// The 12 paths for the skills `names`: the adapter copy, then the workflow copies.
fn copies(names: &[&str]) -> Vec<String> {
    let mut v = vec![ADAPTER_COPY.to_string()];
    v.extend(names.iter().map(|n| copy_of(n)));
    v
}

fn list(names: &[&str]) -> String {
    let q: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    format!("[{}]", q.join(", "))
}

fn golden(name: &str) -> String {
    let p = format!("{}/tests/golden/harness/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"))
}

/// The skills that are on by default in this build (ADR 0023), in the order of
/// `skill list --json`.
fn default_skills() -> Vec<String> {
    let (code, out, err) = Repo::new().run(&["skill", "list", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    out.split("{\"name\":\"")
        .skip(1)
        .filter(|item| item.contains("\"default\":\"on\""))
        .map(|item| item.split('"').next().unwrap().to_string())
        .collect()
}

/// A committed project that has a `CLAUDE.md` and no `AGENTS.md`.
fn project() -> Repo {
    let r = Repo::new();
    r.git(&["config", "user.email", OWNER]);
    r.write(
        "CLAUDE.md",
        "# Project rules\n\n- Run the tests before a commit.\n",
    );
    r.commit("start");
    r
}

/// The answers of `standard` at the level `lean`, with the skills `names`.
fn answers(adapters: &str, names: &[&str]) -> String {
    format!(
        "profile = \"standard\"\nharness = \"lean\"\nharness-skills = {}\nharness-review-md = true\nadapters = [{adapters}]\nevals = \"none\"\nci = \"none\"\nhook = \"none\"\n",
        list(names)
    )
}

/// The answers of `standard` at the level `none`. No answer of a part is allowed there.
fn none_answers(adapters: &str) -> String {
    format!(
        "profile = \"standard\"\nharness = \"none\"\nadapters = [{adapters}]\nevals = \"none\"\nci = \"none\"\nhook = \"none\"\n"
    )
}

/// Runs `init --answers` with a file that lies next to the repository.
fn init_with(r: &Repo, text: &str, args: &[&str]) -> (i32, String, String) {
    let file = r.dir.join("..").join(format!(
        "spec-dna-agents-skills-{}-{}.toml",
        std::process::id(),
        r.dir.file_name().unwrap().to_string_lossy()
    ));
    fs::write(&file, text).unwrap();
    let mut a = vec!["init", "--answers", file.to_str().unwrap()];
    a.extend_from_slice(args);
    let res = r.run(&a);
    let _ = fs::remove_file(&file);
    res
}

/// `init` must succeed: returns its output.
fn init_ok(r: &Repo, text: &str, args: &[&str]) -> String {
    let (code, out, err) = init_with(r, text, args);
    assert_eq!(code, 0, "{out}{err}");
    out
}

/// A committed project that `init` wrote with no key.
fn plain(names: &[&str]) -> Repo {
    let r = project();
    init_ok(&r, &answers(PLAIN, names), &[]);
    r.commit("init");
    r
}

/// A committed project with the key `value` and the copies that `init` writes
/// for it. The setup does not use the value of question 10: it copies the files
/// of `.claude/skills/` by hand, so a test of this file fails at the command that
/// it tests.
fn keyed(names: &[&str], value: bool) -> Repo {
    let r = plain(names);
    r.write(ADAPTER_COPY, &r.read(ADAPTER));
    for n in names {
        r.write(&copy_of(n), &r.read(&claude_of(n)));
    }
    set_key(&r, Some(value));
    r.commit("key and copies");
    r
}

/// Sets the key in `[harness]` of the configuration. The file must have the table.
fn set_key(r: &Repo, value: Option<bool>) {
    let text: String = r
        .read("spec-dna.toml")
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

/// Moves the pin to an earlier version and commits, so that `upgrade` has work.
fn old_pin(r: &Repo) {
    let text = r.read("spec-dna.toml");
    let pin = format!("spec-dna = \"{VERSION}\"");
    assert!(text.contains(&pin), "{text}");
    r.write(
        "spec-dna.toml",
        &text.replacen(&pin, &format!("spec-dna = \"{OLD_PIN}\""), 1),
    );
    r.commit("old pin");
}

fn upgrade_ok(r: &Repo) -> String {
    let (code, out, err) = r.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    format!("{out}{err}")
}

fn exists(r: &Repo, path: &str) -> bool {
    r.dir.join(path).exists()
}

fn append(r: &Repo, path: &str) {
    r.write(path, &format!("{}Own note.\n", r.read(path)));
}

/// An edit inside the block of the adapter skill, so its hash differs.
fn edit_block(r: &Repo, path: &str) {
    let text = r.read(path);
    assert!(text.contains("# spec-dna\n"), "{text}");
    r.write(path, &text.replacen("# spec-dna\n", "# spec-dna!\n", 1));
}

/// The `h:` hash of the marker at the end of a generated file.
fn marker_hash(text: &str) -> String {
    let line = text.lines().last().unwrap();
    let at = line.rfind(" h:").unwrap_or_else(|| panic!("{line}")) + 3;
    line[at..].trim_end_matches(" -->").to_string()
}

/// The paths of the working tree, one for each file (not `.git`).
fn files_of(r: &Repo) -> Vec<String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for p in entries {
            if p.file_name().is_some_and(|n| n == ".git") {
                continue;
            }
            if p.is_dir() {
                walk(&p, base, out);
            } else {
                out.push(p.strip_prefix(base).unwrap().to_string_lossy().into_owned());
            }
        }
    }
    let mut out = Vec::new();
    walk(&r.dir, &r.dir, &mut out);
    out
}

fn kept(path: &str) -> String {
    format!("kept {path}: edited by hand (SD501)")
}

// --- Rule 1: the key

#[test]
fn a_key_that_is_not_a_boolean_gives_exit_code_3() {
    for value in ["\"yes\"", "1", "[true]"] {
        let r = Repo::with_config(&format!(
            "\n[[roots]]\npath = \"docs\"\n\n[harness]\nlevel = \"lean\"\nagents-skills = {value}\n"
        ));
        r.commit("start");
        for args in [&["init"][..], &["check"]] {
            let (code, out, err) = r.run(args);
            assert_eq!(code, 3, "{value}: {out}{err}");
            assert!(
                err.contains("`harness.agents-skills` must be true or false"),
                "{value}: {err}"
            );
        }
    }
}

#[test]
fn guard_the_message_of_the_other_boolean_keys_is_the_same_form() {
    let r = Repo::with_config(
        "\n[[roots]]\npath = \"docs\"\n\n[harness]\nlevel = \"lean\"\nsubagent-card = \"yes\"\n",
    );
    r.commit("start");
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(
        err.contains("`harness.subagent-card` must be true or false"),
        "{err}"
    );
}

// --- Rules 1, 2 and 7: the value and the copies in `standard`

#[test]
fn the_value_writes_the_key_and_a_copy_of_each_generated_skill_at_lean_and_full() {
    for level in ["lean", "full"] {
        let r = project();
        let text = answers(WITH, &NAMES).replace("\"lean\"", &format!("\"{level}\""));
        let out = init_ok(&r, &text, &[]);
        // The key follows the line `review-md`.
        let toml = r.read("spec-dna.toml");
        let lines: Vec<&str> = toml.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.starts_with("review-md = "))
            .unwrap();
        assert_eq!(lines[at + 1], "agents-skills = true", "{level}\n{toml}");
        // Each copy is a real file with the bytes of its file in `.claude/skills/`.
        assert_eq!(r.read(ADAPTER_COPY), r.read(ADAPTER), "{level}");
        for p in copies(&NAMES) {
            assert!(out.contains(&format!("wrote {p}\n")), "{level}: {p}\n{out}");
            let meta = fs::symlink_metadata(r.dir.join(&p)).unwrap();
            assert!(meta.is_file(), "{level}: {p} is no real file");
        }
        for n in NAMES {
            let copy = r.read(&copy_of(n));
            assert_eq!(copy, r.read(&claude_of(n)), "{level}: {n}");
            assert_eq!(
                normalize_marker(&copy),
                golden(&format!("skills/spec-dna-{n}.md")),
                "{level}: {n}"
            );
        }
    }
}

#[test]
fn the_adapter_copy_does_not_depend_on_the_value_skill() {
    let with_skill = project();
    init_ok(&with_skill, &answers(WITH, &THREE), &[]);
    let without = project();
    init_ok(
        &without,
        &answers("\"agents-md\", \"claude-md\", \"agents-skills\"", &THREE),
        &[],
    );
    assert!(
        !exists(&without, ADAPTER),
        "no `skill`, no Claude Code form"
    );
    assert!(exists(&without, ADAPTER_COPY));
    assert_eq!(without.read(ADAPTER_COPY), with_skill.read(ADAPTER));
    assert!(
        without
            .read("spec-dna.toml")
            .contains("agents-skills = true\n")
    );
}

#[test]
fn a_wrong_value_gives_the_error_of_rule_7() {
    let r = project();
    let (code, out, err) = init_with(&r, &answers("\"agents-skill\"", &THREE), &[]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        err.contains(
            "adapter `agents-skill`: use agents-md, claude-md, skill, agents-skills or none"
        ),
        "{err}"
    );
}

#[test]
fn the_level_none_with_the_value_writes_the_key_the_skills_and_the_copies_only() {
    let r = project();
    let text = none_answers("\"agents-skills\"");
    let before = r.read("CLAUDE.md");
    init_ok(&r, &text, &[]);
    // The skills are the defaults of the release, because the prompt of the parts
    // does not run at the level `none`.
    let defaults = default_skills();
    let names: Vec<&str> = defaults.iter().map(String::as_str).collect();
    assert!(!names.is_empty());
    let toml = r.read("spec-dna.toml");
    let table = toml.split("[harness]\n").nth(1).expect("[harness]");
    // Rule 10 names the 3 keys, and rule 1 fixes only the place of the key
    // `agents-skills` after `review-md`: the test compares the 3 lines as a set.
    let mut table: Vec<String> = table
        .lines()
        .take_while(|l| !l.starts_with('[') && !l.is_empty())
        .map(str::to_string)
        .collect();
    table.sort();
    let mut want_table = vec![
        "level = \"none\"".to_string(),
        "agents-skills = true".to_string(),
        format!("skills = {}", list(&names)),
    ];
    want_table.sort();
    assert_eq!(table, want_table, "{toml}");
    // The files: the configuration, the `CLAUDE.md` of the project, and the copies.
    let mut want: Vec<String> = copies(&names);
    want.extend(["CLAUDE.md".to_string(), "spec-dna.toml".to_string()]);
    want.sort();
    let mut got = files_of(&r);
    got.sort();
    assert_eq!(got, want);
    assert_eq!(r.read("CLAUDE.md"), before, "no line at the level `none`");
}

#[test]
fn upgrade_at_the_level_none_follows_the_key_for_the_copies() {
    let r = project();
    init_ok(&r, &none_answers("\"agents-skills\""), &[]);
    r.commit("init");
    let defaults = default_skills();
    let names: Vec<&str> = defaults.iter().map(String::as_str).collect();
    // `true`: an absent copy of the adapter and of a skill come back.
    let skill = copy_of(names[0]);
    let skill_text = r.read(&skill);
    fs::remove_file(r.dir.join(ADAPTER_COPY)).unwrap();
    fs::remove_file(r.dir.join(&skill)).unwrap();
    r.commit("delete the copies");
    old_pin(&r);
    let out = upgrade_ok(&r);
    assert!(out.contains(&format!("wrote {ADAPTER_COPY}")), "{out}");
    assert!(out.contains(&format!("wrote {skill}")), "{out}");
    assert_eq!(r.read(&skill), skill_text);
    assert!(exists(&r, ADAPTER_COPY));
    // The note is for a table with no key only.
    assert!(!out.contains(NOTE), "{out}");
    r.commit("upgrade");
    // `false`: each unedited copy goes.
    set_key(&r, Some(false));
    r.commit("false");
    old_pin(&r);
    let out = upgrade_ok(&r);
    assert!(out.contains(&format!("removed {ADAPTER_COPY}")), "{out}");
    for p in copies(&names) {
        assert!(!exists(&r, &p), "{p}");
    }
}

#[test]
fn guard_the_level_none_with_no_value_writes_no_key() {
    let r = project();
    let text = none_answers(PLAIN);
    init_ok(&r, &text, &[]);
    let toml = r.read("spec-dna.toml");
    assert!(!toml.contains("agents-skills"), "{toml}");
    assert!(!exists(&r, ".agents"));
}

// --- Rule 8: a key that a person set by hand in `lite`

fn lite_project() -> Repo {
    let r = Repo::with_config(&format!(
        "profile = \"lite\"\n\n[[roots]]\npath = \"docs\"\n\n[harness]\nlevel = \"lean\"\nagents-skills = true\nskills = {}\nreview-md = true\n",
        list(&NAMES)
    ));
    r.git(&["config", "user.email", OWNER]);
    r.write("docs/a.md", "# A\n\nText.\n");
    r.commit("start");
    r
}

#[test]
fn a_key_set_by_hand_in_lite_writes_copies_with_the_text_of_0_7_1() {
    let r = lite_project();
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    for n in NAMES {
        assert_eq!(
            normalize_marker(&r.read(&copy_of(n))),
            golden(&format!("skills-0.7.1/spec-dna-{n}.md")),
            "{n}"
        );
        assert_eq!(r.read(&copy_of(n)), r.read(&claude_of(n)), "{n}");
    }
    assert_eq!(r.read(ADAPTER_COPY), r.read(ADAPTER));
}

#[test]
fn reconfigure_keeps_a_key_that_a_person_set_by_hand_in_lite() {
    let r = lite_project();
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("init");
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let toml = r.read("spec-dna.toml");
    assert!(toml.contains("agents-skills = true\n"), "{toml}");
    assert!(toml.contains("profile = \"lite\""), "{toml}");
    for p in copies(&NAMES) {
        assert!(exists(&r, &p), "{p}");
    }
}

// --- Rule 9: the default of question 10

/// Rule 9 for the profile `profile`, with only a `CLAUDE.md`.
fn assert_default_writes_agents_md(profile: &str) {
    {
        let r = project();
        let text = format!(
            "profile = \"{profile}\"\nharness = \"none\"\nevals = \"none\"\nci = \"none\"\nhook = \"none\"\n"
        );
        let out = init_ok(&r, &text, &[]);
        assert!(exists(&r, "AGENTS.md"), "{profile}\n{out}");
        assert!(out.contains("wrote AGENTS.md\n"), "{profile}\n{out}");
        assert!(r.read("AGENTS.md").contains("<!-- spec-dna v"), "{profile}");
        // The output names its bytes: more than 0 for `AGENTS.md`.
        let line = out
            .lines()
            .find(|l| l.starts_with("per-request prefix: "))
            .unwrap_or_else(|| panic!("{profile}\n{out}"));
        assert!(
            line.contains(" bytes for AGENTS.md") && !line.contains(", 0 bytes for AGENTS.md"),
            "{profile}: {line}"
        );
        // The new default has no key and no neutral folder.
        assert!(
            !r.read("spec-dna.toml").contains("agents-skills"),
            "{profile}"
        );
        assert!(!exists(&r, ".agents"), "{profile}");
        // The line of `CLAUDE.md` stays one line.
        assert!(r.read("CLAUDE.md").contains("<!-- spec-dna v"), "{profile}");
    }
}

#[test]
fn a_new_configuration_of_standard_writes_the_line_of_agents_md_next_to_claude_md() {
    assert_default_writes_agents_md("standard");
}

#[test]
fn a_new_configuration_of_strict_writes_the_line_of_agents_md_next_to_claude_md() {
    assert_default_writes_agents_md("strict");
}

#[test]
fn non_interactive_init_writes_the_line_of_agents_md_next_to_claude_md() {
    let r = project();
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(exists(&r, "AGENTS.md"), "{out}");
    assert!(!r.read("spec-dna.toml").contains("agents-skills"));
    assert!(!exists(&r, ".agents"));
}

// --- Guards of the setup: what the base does with the Claude Code form

#[test]
fn guard_init_names_an_edited_skill_and_writes_an_edited_adapter_block_again() {
    // Rule 4 repeats the line `kept` for a copy, so the line must be what the base
    // prints for `.claude/skills/`. The adapter skill is a block: the base writes
    // an edited block again and names no `kept` line. Rule 4 does not say if the
    // adapter copy follows the workflow files or the adapter skill, so no test of
    // `true` asserts a `kept` line for the adapter copy (a question in the report).
    let r = plain(&THREE);
    append(&r, &claude_of("review"));
    edit_block(&r, ADAPTER);
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&kept(&claude_of("review"))), "{out}");
    assert!(!out.contains(&kept(ADAPTER)), "{out}");
    assert!(!r.read(ADAPTER).contains("# spec-dna!\n"), "{out}");
}

#[test]
fn guard_without_the_value_skill_init_writes_no_adapter_skill_of_claude_code() {
    let r = project();
    init_ok(&r, &answers("\"agents-md\", \"claude-md\"", &THREE), &[]);
    assert!(!exists(&r, ADAPTER));
}

// --- Rule 11: `--reconfigure`

#[test]
fn guard_reconfigure_with_no_terminal_adds_no_key() {
    let r = plain(&THREE);
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.read("spec-dna.toml").contains("agents-skills"));
    assert!(!exists(&r, ".agents"));
}

#[test]
fn reconfigure_with_no_terminal_keeps_true_and_never_turns_false_into_true() {
    let r = keyed(&THREE, true);
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.read("spec-dna.toml").contains("agents-skills = true\n"));
    for p in copies(&THREE) {
        assert!(exists(&r, &p), "{p}");
    }
    r.commit("reconfigure");
    set_key(&r, Some(false));
    r.commit("false");
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.read("spec-dna.toml").contains("agents-skills = false\n"));
    for p in copies(&THREE) {
        assert!(!exists(&r, &p), "{p}");
    }
}

#[test]
fn an_answer_without_the_value_writes_false_and_an_answer_with_it_writes_true() {
    let r = keyed(&THREE, true);
    let out = init_ok(&r, &format!("adapters = [{PLAIN}]\n"), &["--reconfigure"]);
    let toml = r.read("spec-dna.toml");
    assert!(toml.contains("agents-skills = false\n"), "{toml}\n{out}");
    for p in copies(&THREE) {
        assert!(!exists(&r, &p), "{p}\n{out}");
    }
    r.commit("false");
    let out = init_ok(&r, &format!("adapters = [{WITH}]\n"), &["--reconfigure"]);
    let toml = r.read("spec-dna.toml");
    assert!(toml.contains("agents-skills = true\n"), "{toml}\n{out}");
    assert!(!toml.contains("agents-skills = false"), "{toml}");
    for p in copies(&THREE) {
        assert!(exists(&r, &p), "{p}\n{out}");
    }
}

// --- Rule 4: `true`

#[test]
fn with_true_init_keeps_an_edited_copy_and_names_it() {
    let r = keyed(&THREE, true);
    append(&r, &copy_of("review"));
    let edited = r.read(&copy_of("review"));
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&kept(&copy_of("review"))), "{out}");
    assert_eq!(r.read(&copy_of("review")), edited);
    // A copy that is not edited is not named.
    assert!(!out.contains(&kept(&copy_of("specify"))), "{out}");
}

#[test]
fn with_true_a_file_with_no_marker_at_the_path_of_a_copy_gives_exit_code_2() {
    let r = Repo::with_config(&format!(
        "\n[[roots]]\npath = \"docs\"\n\n[harness]\nlevel = \"lean\"\nagents-skills = true\nskills = {}\n",
        list(&THREE)
    ));
    r.write("docs/a.md", "# A\n\nText.\n");
    r.write(&copy_of("review"), "My own skill.\n");
    r.commit("start");
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        err.contains(&format!(
            "{} exists, and spec-dna did not generate it;",
            copy_of("review")
        )),
        "{err}"
    );
    assert_eq!(r.read(&copy_of("review")), "My own skill.\n");
}

#[test]
fn guard_a_file_with_no_marker_at_a_claude_skill_path_gives_the_same_error() {
    // The message of the base for a skill path, which rule 4 repeats for a copy.
    let r = Repo::with_config(&format!(
        "\n[[roots]]\npath = \"docs\"\n\n[harness]\nlevel = \"lean\"\nskills = {}\n",
        list(&THREE)
    ));
    r.write("docs/a.md", "# A\n\nText.\n");
    r.write(&claude_of("review"), "My own skill.\n");
    r.commit("start");
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        err.contains(&format!(
            "{} exists, and spec-dna did not generate it;",
            claude_of("review")
        )),
        "{err}"
    );
}

#[test]
fn with_true_only_reconfigure_removes_the_copy_of_a_skill_that_skills_no_longer_lists() {
    let r = keyed(&THREE, true);
    let toml = r.read("spec-dna.toml").replace(
        &format!("skills = {}", list(&THREE)),
        &format!("skills = {}", list(&["brainstorm", "review"])),
    );
    assert!(
        toml.contains("skills = [\"brainstorm\", \"review\"]"),
        "{toml}"
    );
    r.write("spec-dna.toml", &toml);
    r.commit("drop specify");
    // `init` keeps the files of a skill that the list drops, in both folders.
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(exists(&r, &copy_of("specify")), "{out}");
    assert!(exists(&r, &claude_of("specify")), "{out}");
    // `init --reconfigure` removes both, and the empty folder.
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!exists(&r, &claude_of("specify")), "{out}");
    assert!(!exists(&r, &copy_of("specify")), "{out}");
    assert!(!exists(&r, ".agents/skills/spec-dna-specify"), "{out}");
    assert!(exists(&r, &copy_of("review")));
}

// --- Rules 5 and 12: `false`, and the copies of `init` with a configuration

/// A project with the key `false` and its copies still on the disk.
fn leftovers() -> Repo {
    keyed(&THREE, false)
}

/// Runs `init`, `init --reconfigure` or `upgrade` on a project with the key
/// `false`, 3 unedited copies, one edited workflow copy, and an edited adapter
/// copy.
fn removes_the_unedited_copies(mode: &str) {
    let r = leftovers();
    if mode == "upgrade" {
        old_pin(&r);
    }
    append(&r, &copy_of("review"));
    edit_block(&r, ADAPTER_COPY);
    r.commit("edits");
    let edited = r.read(&copy_of("review"));
    let (code, out, err) = match mode {
        "init" => r.run(&["init"]),
        "reconfigure" => r.run(&["init", "--reconfigure", "--non-interactive"]),
        _ => r.run(&["upgrade"]),
    };
    assert_eq!(code, 0, "{mode}: {out}{err}");
    let all = format!("{out}{err}");
    for n in ["brainstorm", "specify"] {
        assert!(!exists(&r, &copy_of(n)), "{mode}: {n}\n{all}");
        assert!(
            !exists(&r, &format!(".agents/skills/spec-dna-{n}")),
            "{mode}: {n}\n{all}"
        );
    }
    assert!(all.contains(&kept(&copy_of("review"))), "{mode}\n{all}");
    assert!(all.contains(&kept(ADAPTER_COPY)), "{mode}\n{all}");
    assert_eq!(r.read(&copy_of("review")), edited, "{mode}");
    // The files of the Claude Code form stay.
    assert!(exists(&r, &claude_of("review")), "{mode}");
}

#[test]
fn with_false_init_removes_the_unedited_copies_and_keeps_an_edited_one() {
    removes_the_unedited_copies("init");
}

#[test]
fn with_false_init_reconfigure_removes_the_unedited_copies_and_keeps_an_edited_one() {
    removes_the_unedited_copies("reconfigure");
}

#[test]
fn with_false_upgrade_removes_the_unedited_copies_and_keeps_an_edited_one() {
    removes_the_unedited_copies("upgrade");
}

#[test]
fn with_false_each_unedited_copy_goes_and_so_does_the_empty_folder() {
    let r = leftovers();
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    for p in copies(&THREE) {
        assert!(!exists(&r, &p), "{p}\n{out}");
    }
    for n in THREE {
        assert!(!exists(&r, &format!(".agents/skills/spec-dna-{n}")), "{n}");
    }
    assert!(!exists(&r, ".agents/skills/spec-dna"), "{out}");
}

/// A project with no key and the copies of the generated files at the 12 paths.
fn plain_with_copies() -> Repo {
    let r = plain(&THREE);
    r.write(ADAPTER_COPY, &r.read(ADAPTER));
    for n in THREE {
        r.write(&copy_of(n), &r.read(&claude_of(n)));
    }
    r.commit("copies");
    r
}

#[test]
fn guard_with_no_key_init_and_upgrade_do_not_read_the_neutral_folder() {
    for mode in ["init", "reconfigure", "upgrade"] {
        let r = plain_with_copies();
        if mode == "upgrade" {
            old_pin(&r);
        }
        let before: Vec<(String, String)> = copies(&THREE)
            .into_iter()
            .map(|p| {
                let t = r.read(&p);
                (p, t)
            })
            .collect();
        // An edited copy is no business of `init` or `upgrade` either.
        append(&r, &copy_of("review"));
        let edited = r.read(&copy_of("review"));
        r.commit("edit");
        let (code, out, err) = match mode {
            "init" => r.run(&["init"]),
            "reconfigure" => r.run(&["init", "--reconfigure", "--non-interactive"]),
            _ => r.run(&["upgrade"]),
        };
        assert_eq!(code, 0, "{mode}: {out}{err}");
        // The note of rule 13 names the folder, so the guard reads the other lines.
        let shown = format!("{out}{err}").replace(NOTE, "");
        assert!(!shown.contains(".agents/"), "{mode}: {out}{err}");
        for (p, t) in &before {
            let now = r.read(p);
            if *p == copy_of("review") {
                assert_eq!(now, edited, "{mode}");
            } else {
                assert_eq!(&now, t, "{mode}: {p}");
            }
        }
    }
}

#[test]
fn guard_with_no_key_init_and_upgrade_write_no_file_in_the_neutral_folder() {
    let r = plain(&THREE);
    assert!(!exists(&r, ".agents"));
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!exists(&r, ".agents"), "{out}");
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!exists(&r, ".agents"), "{out}");
    old_pin(&r);
    let out = upgrade_ok(&r);
    assert!(!exists(&r, ".agents"), "{out}");
}

#[test]
fn init_with_a_configuration_and_upgrade_write_the_copies_and_the_absent_adapter_copy() {
    // `init` with a configuration: the key is in the file, and no copy exists.
    let r = Repo::with_config(&format!(
        "\n[[roots]]\npath = \"docs\"\n\n[harness]\nlevel = \"lean\"\nagents-skills = true\nskills = {}\n",
        list(&THREE)
    ));
    r.write("docs/a.md", "# A\n\nText.\n");
    r.commit("start");
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    for p in copies(&THREE) {
        assert!(out.contains(&format!("wrote {p}\n")), "{p}\n{out}");
    }
    assert_eq!(r.read(ADAPTER_COPY), r.read(ADAPTER));
    r.commit("init");
    // The adapter copy is absent: `init` writes it again.
    fs::remove_file(r.dir.join(ADAPTER_COPY)).unwrap();
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read(ADAPTER_COPY), r.read(ADAPTER), "{out}");
    r.commit("again");
    // `upgrade` writes it too, and it writes the 3 workflow copies at the new text.
    fs::remove_file(r.dir.join(ADAPTER_COPY)).unwrap();
    fs::remove_file(r.dir.join(copy_of("brainstorm"))).unwrap();
    let old = r
        .read(&copy_of("review"))
        .replacen(&format!("v{VERSION} "), "v0.0.1 ", 1);
    r.write(&copy_of("review"), &old);
    append(&r, &copy_of("specify"));
    let edited = r.read(&copy_of("specify"));
    old_pin(&r);
    let out = upgrade_ok(&r);
    assert_eq!(r.read(ADAPTER_COPY), r.read(ADAPTER), "{out}");
    assert_eq!(
        r.read(&copy_of("brainstorm")),
        r.read(&claude_of("brainstorm")),
        "{out}"
    );
    assert_eq!(
        r.read(&copy_of("review")),
        r.read(&claude_of("review")),
        "{out}"
    );
    // A copy with a hand edit stays, and `upgrade` names it.
    assert_eq!(r.read(&copy_of("specify")), edited);
    assert!(out.contains(&kept(&copy_of("specify"))), "{out}");
}

// --- Rule 13: the note of `upgrade`

/// Rule 13 for the profile `profile`.
fn assert_upgrade_prints_the_note(profile: &str) {
    {
        let r = project();
        let text = answers(PLAIN, &THREE).replace("standard", profile);
        init_ok(&r, &text, &[]);
        r.commit("init");
        old_pin(&r);
        let out = upgrade_ok(&r);
        assert_eq!(out.matches(NOTE).count(), 1, "{profile}\n{out}");
        // `upgrade` adds no key and writes no copy.
        assert!(
            !r.read("spec-dna.toml").contains("agents-skills"),
            "{profile}"
        );
        assert!(!exists(&r, ".agents"), "{profile}");
    }
}

#[test]
fn upgrade_prints_the_note_in_standard_with_a_table_and_no_key() {
    assert_upgrade_prints_the_note("standard");
}

#[test]
fn upgrade_prints_the_note_in_strict_with_a_table_and_no_key() {
    assert_upgrade_prints_the_note("strict");
}

#[test]
fn upgrade_prints_no_note_with_the_key() {
    for value in [true, false] {
        let r = keyed(&THREE, value);
        old_pin(&r);
        let out = upgrade_ok(&r);
        assert!(!out.contains("agents-skills"), "{value}\n{out}");
    }
}

#[test]
fn guard_upgrade_prints_no_note_in_lite() {
    let r = project();
    let text = answers(PLAIN, &THREE).replace("standard", "lite");
    init_ok(&r, &text, &[]);
    r.commit("init");
    assert!(r.read("spec-dna.toml").contains("[harness]\n"));
    old_pin(&r);
    let out = upgrade_ok(&r);
    assert!(!out.contains("agents-skills"), "{out}");
}

#[test]
fn guard_upgrade_prints_no_note_with_no_table_harness() {
    let r = Repo::with_config("profile = \"standard\"\n\n[[roots]]\npath = \"docs\"\n");
    r.write("docs/a.md", "# A\n\nText.\n");
    r.commit("start");
    old_pin(&r);
    let out = upgrade_ok(&r);
    assert!(!out.contains("agents-skills"), "{out}");
}

// --- Rule 6: the copies change no text, no hash and no listing byte

#[test]
fn the_copies_change_no_hash_and_no_generated_byte_of_the_claude_code_form() {
    let with = project();
    let out_with = init_ok(&with, &answers(WITH, &NAMES), &[]);
    let without = project();
    let out_without = init_ok(&without, &answers(PLAIN, &NAMES), &[]);
    let mut paths: Vec<String> = NAMES.iter().map(|n| claude_of(n)).collect();
    paths.extend([ADAPTER.to_string(), "REVIEW.md".to_string()]);
    for p in &paths {
        assert_eq!(with.read(p), without.read(p), "{p}");
    }
    // Each hash is the hash of the golden file of the base.
    for n in NAMES {
        assert_eq!(
            marker_hash(&with.read(&copy_of(n))),
            marker_hash(&golden(&format!("skills/spec-dna-{n}.md"))),
            "{n}"
        );
    }
    // The listing bytes count `.claude/skills/` only.
    let line = |out: &str, key: &str| {
        out.lines()
            .find(|l| l.contains(key))
            .unwrap_or_else(|| panic!("no `{key}`\n{out}"))
            .to_string()
    };
    for key in ["per-request prefix:", "The harness adds about "] {
        assert_eq!(line(&out_with, key), line(&out_without, key));
    }
}

#[test]
fn guard_each_hash_of_the_generated_skills_is_the_hash_of_the_golden_files() {
    let r = project();
    init_ok(&r, &answers(PLAIN, &NAMES), &[]);
    for n in NAMES {
        assert_eq!(
            marker_hash(&r.read(&claude_of(n))),
            marker_hash(&golden(&format!("skills/spec-dna-{n}.md"))),
            "{n}"
        );
    }
}

// --- A symbolic link at a copy path, rules 2, 4 and 5

/// Where the link is: the file, the folder of one skill, or `.agents/skills`.
#[cfg(unix)]
const LINKS: [(&str, &str, &str); 3] = [
    (
        ".agents/skills/spec-dna-review/SKILL.md",
        "../../../.claude/skills/spec-dna-review/SKILL.md",
        "file",
    ),
    (
        ".agents/skills/spec-dna-review",
        "../../.claude/skills/spec-dna-review",
        "folder",
    ),
    (".agents/skills", "../.claude/skills", "top"),
];

/// Replaces `at` (a file or a folder with its content) with a symbolic link to `to`.
#[cfg(unix)]
fn link(r: &Repo, at: &str, to: &str) {
    let p = r.dir.join(at);
    if p.is_dir() {
        fs::remove_dir_all(&p).unwrap();
    } else {
        fs::remove_file(&p).unwrap();
    }
    std::os::unix::fs::symlink(to, &p).unwrap();
    r.commit("link");
}

#[cfg(unix)]
#[test]
fn a_link_at_a_copy_path_stops_init_and_changes_no_file() {
    for value in [false, true] {
        for (at, to, what) in LINKS {
            for mode in ["init", "reconfigure"] {
                let r = keyed(&THREE, value);
                link(&r, at, to);
                let before = common::tree_bytes(&r.dir);
                let (code, out, err) = match mode {
                    "init" => r.run(&["init"]),
                    _ => r.run(&["init", "--reconfigure", "--non-interactive"]),
                };
                let label = format!("{value} {what} {mode}");
                assert_eq!(code, 1, "{label}: {out}{err}");
                assert!(err.contains("symbolic link"), "{label}: {err}");
                assert!(err.contains(&format!("`{at}`")), "{label}: {err}");
                // Nothing is written and nothing is removed, in both folders.
                assert_eq!(common::tree_bytes(&r.dir), before, "{label}: {out}{err}");
                assert!(
                    fs::symlink_metadata(r.dir.join(at))
                        .unwrap()
                        .file_type()
                        .is_symlink(),
                    "{label}"
                );
                for n in THREE {
                    assert!(exists(&r, &claude_of(n)), "{label}: {n}");
                }
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn guard_with_no_key_a_link_in_the_neutral_folder_is_no_business_of_init() {
    // With no key, `init` does not read `.agents/skills/`: a link there stays.
    let r = plain(&THREE);
    std::fs::create_dir_all(r.dir.join(".agents")).unwrap();
    std::os::unix::fs::symlink("../.claude/skills", r.dir.join(".agents/skills")).unwrap();
    r.commit("link");
    let before = common::tree_bytes(&r.dir);
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(common::tree_bytes(&r.dir), before, "{out}");
}

// --- A file that is not text at a copy path, rule 4

#[test]
fn with_true_a_file_that_is_not_text_at_the_path_of_a_copy_gives_exit_code_2() {
    for path in [copy_of("review"), ADAPTER_COPY.to_string()] {
        let r = keyed(&THREE, true);
        let bytes = [0xff_u8, 0xfe, 0x00, 0x41];
        fs::write(r.dir.join(&path), bytes).unwrap();
        let (code, out, err) = r.run(&["init"]);
        assert_eq!(code, 2, "{path}: {out}{err}");
        assert!(
            err.contains(&format!("{path} exists, and spec-dna did not generate it;")),
            "{path}: {err}"
        );
        assert_eq!(fs::read(r.dir.join(&path)).unwrap(), bytes, "{path}");
    }
}
