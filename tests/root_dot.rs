//! Rules 10 and 11 of the change `carry-fixes`: a root `.` reads no file that
//! `init` or `upgrade` writes whole. The path rule is in `Config::is_excluded`
//! (the adapter skill, the workflow skills, the generated agents and the team
//! page). The rule after the parse is in `Corpus::build`: an `AGENTS.md`,
//! `CLAUDE.md` or `REVIEW.md` of the top folder with no `type` is no document,
//! unless a pointer of `[conventions]` names it (design 0.9.0, D136).
//!
//! A test with "guard" in its name passes on the base. It stops a fix that is
//! too wide.

mod common;

use common::*;

/// The e-mail of the project, for the key `approvers`.
const OWNER: &str = "owner@example.test";

/// A page of the project: typed, so that it is no finding of its own.
const PAGE: &str =
    "---\ntype: rule\nstatus: active\n---\n# Page\n\n## Rules\n\nText of the page.\n";

/// A git repository with a `user.email`.
fn repo() -> Repo {
    let r = Repo::new();
    r.git(&["config", "user.email", OWNER]);
    r
}

/// A repository with a `spec-dna.toml` of the version of the binary.
fn repo_with(toml: &str) -> Repo {
    let r = Repo::with_config(toml);
    r.git(&["config", "user.email", OWNER]);
    r
}

/// Runs the binary with no git configuration of the machine.
fn run(r: &Repo, args: &[&str]) -> (i32, String, String) {
    r.run_env(
        args,
        &[
            ("HOME", r.dir.to_str().unwrap()),
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_NOSYSTEM", "1"),
        ],
        &[],
    )
}

/// The lines of `out` that give the code `code`.
fn lines_of<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines()
        .filter(|l| {
            l.contains(&format!(" error {code} ")) || l.contains(&format!(" warning {code} "))
        })
        .collect()
}

/// Runs `check --all` after `git add -A`, and asserts that no file gives
/// SD303, SD304 or SD305, and that the exit code is 0.
fn assert_own_check_passes(r: &Repo) {
    r.git(&["add", "-A"]);
    let (code, out, err) = run(r, &["check", "--all"]);
    for sd in ["SD303", "SD304", "SD305"] {
        let found = lines_of(&out, sd);
        assert!(
            found.is_empty(),
            "{sd} for a file of init:\n{}",
            found.join("\n")
        );
    }
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn init_in_a_repository_with_top_level_documents_passes_its_own_check() {
    let r = repo();
    r.write("README.md", "# Project\n\nText.\n");
    for i in 1..=6 {
        r.write(&format!("page-{i}.md"), PAGE);
    }
    r.commit("base");
    let (code, out, err) = run(&r, &["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    // The fixture must give a root `.`, else it proves nothing.
    let toml = r.read("spec-dna.toml");
    assert!(toml.contains("[[roots]]\npath = \".\"\n"), "{toml}");
    assert!(r.dir.join("AGENTS.md").exists() && r.dir.join("CLAUDE.md").exists());
    assert_own_check_passes(&r);
}

#[test]
fn a_root_dot_with_default_type_decision_passes_check_after_the_harness_is_written() {
    let r = repo_with(
        "profile = \"standard\"\n\n[harness]\nlevel = \"lean\"\n\n[[roots]]\npath = \".\"\ntype = \"mixed\"\ndefault-type = \"decision\"\nexclude = [\"README.md\"]\n",
    );
    r.write("README.md", "# Project\n\nText.\n");
    r.commit("base");
    let (code, out, err) = run(&r, &["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.dir.join("AGENTS.md").exists() && r.dir.join(".claude/skills/spec-dna/SKILL.md").exists()
    );
    assert_own_check_passes(&r);
}

#[test]
fn a_new_repository_with_root_dot_passes_its_own_check() {
    let r = repo();
    let (code, out, err) = run(&r, &["init", "--non-interactive", "--root", "."]);
    assert_eq!(code, 0, "{out}{err}");
    let toml = r.read("spec-dna.toml");
    assert!(toml.contains("[[roots]]\npath = \".\"\n"), "{toml}");
    assert!(r.dir.join(".claude/skills/spec-dna/SKILL.md").exists());
    assert_own_check_passes(&r);
}

#[test]
fn a_typed_agents_md_stays_a_document_guard() {
    let r = repo_with(
        "profile = \"standard\"\n\n[[roots]]\npath = \".\"\ntype = \"mixed\"\nexclude = [\"README.md\"]\n",
    );
    r.write("README.md", "# Project\n");
    // The status is not valid, so a finding shows that the file is a document.
    r.write(
        "AGENTS.md",
        "---\ntype: rule\nstatus: bogus\n---\n# Agents\n\n## Rules\n\nKeep each function short.\n",
    );
    r.commit("base");
    let (_, out, err) = run(&r, &["check", "--all"]);
    let found = lines_of(&out, "SD304");
    assert!(
        found.len() == 1 && found[0].starts_with("AGENTS.md:"),
        "{out}{err}"
    );
}

#[test]
fn an_untyped_agents_md_in_a_sub_folder_is_still_a_document_guard() {
    let r = repo_with(
        "profile = \"standard\"\n\n[[roots]]\npath = \".\"\ntype = \"mixed\"\nexclude = [\"README.md\"]\n",
    );
    r.write("README.md", "# Project\n");
    r.write("docs/AGENTS.md", "# Agents\n\nText.\n");
    r.commit("base");
    let (_, out, err) = run(&r, &["check", "--all"]);
    let found = lines_of(&out, "SD303");
    assert!(
        found.len() == 1 && found[0].starts_with("docs/AGENTS.md:"),
        "{out}{err}"
    );
}

#[test]
fn an_untyped_review_md_that_the_harness_does_not_write_is_no_document() {
    // No `[harness]` table: `REVIEW.md` is a file of the project. With no
    // `type`, it is no document. `CLAUDE.md` follows the same rule.
    let r = repo_with(
        "profile = \"standard\"\n\n[[roots]]\npath = \".\"\ntype = \"mixed\"\nexclude = [\"README.md\"]\n",
    );
    r.write("README.md", "# Project\n");
    r.write("REVIEW.md", "# Review\n\nText.\n");
    r.write("CLAUDE.md", "# Claude\n\nText.\n");
    r.write("page.md", PAGE);
    r.commit("base");
    let (code, out, err) = run(&r, &["check", "--all"]);
    assert!(lines_of(&out, "SD303").is_empty(), "{out}{err}");
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_pointer_of_conventions_keeps_an_untyped_agents_md_as_a_document_guard() {
    let r = repo_with(
        "profile = \"standard\"\n\n[conventions]\nrule = [\"AGENTS.md#rules\"]\n\n[[roots]]\npath = \".\"\ntype = \"mixed\"\ndefault-type = \"rule\"\nexclude = [\"README.md\"]\n",
    );
    r.write("README.md", "# Project\n");
    r.write(
        "AGENTS.md",
        "# Agents\n\n## Rules\n\nKeep each function short.\n",
    );
    r.commit("base");
    let (_, out, err) = run(&r, &["check", "--all"]);
    assert!(lines_of(&out, "SD106").is_empty(), "{out}{err}");
    let (code, out, err) = run(&r, &["show", "--conventions", "rule"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("Keep each function short."), "{out}{err}");
    assert!(!out.contains("SD106"), "{out}");
}

#[test]
fn the_dry_run_of_finish_passes_in_a_root_dot_guard() {
    let r = repo();
    r.write("README.md", "# Project\n\nText.\n");
    for i in 1..=6 {
        r.write(&format!("page-{i}.md"), PAGE);
    }
    r.commit("base");
    let (code, out, err) = run(&r, &["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("init");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(
        "intent/dose/intent.md",
        "---\nstatus: accepted\nclass: routine\n---\n# Dose\n\n## Intent\n\nFlush the line.\n",
    );
    r.write(
        "intent/dose/spec.md",
        "---\nstatus: approved\n---\n# Dose\n\n## Delta\n\nNone.\n",
    );
    r.write(
        "intent/dose/plan.md",
        "---\nstatus: approved\n---\n# Dose\n\n## Files\n\n- `page-1.md`\n\n## Order\n\n- [x] t1: Edit the page. Files: `page-1.md`. Verify: read it.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A read.\n",
    );
    r.commit("the change");
    r.write("page-1.md", &format!("{PAGE}\nMore text.\n"));
    r.commit("the work");
    let (code, out, err) = run(&r, &["finish", "dose", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("(dry run)"), "{out}");
}

// Rule 18 of the change `agents-skills`: a root `.` reads none of the 12 paths of
// `.agents/skills/`, whatever the key. `Config::is_written_whole` gives the rule.

/// The 11 names of the skills.
const SKILLS: [&str; 11] = [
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

/// The 12 paths: the adapter copy and the 11 workflow copies.
fn neutral_paths() -> Vec<String> {
    let mut v = vec![".agents/skills/spec-dna/SKILL.md".to_string()];
    v.extend(
        SKILLS
            .iter()
            .map(|n| format!(".agents/skills/spec-dna-{n}/SKILL.md")),
    );
    v
}

/// A root `.` with `[harness] level = "none"`, the key line `key`, and the 12
/// paths with the text of a skill file. Each file has no `type`, so a root that
/// reads it gives SD303.
fn root_dot_with_copies(key: &str) -> Repo {
    let r = repo_with(&format!(
        "profile = \"standard\"\n\n[harness]\nlevel = \"none\"\n{key}\n[[roots]]\npath = \".\"\ntype = \"mixed\"\nexclude = [\"README.md\"]\n"
    ));
    r.write("README.md", "# Project\n");
    r.write("page.md", PAGE);
    for p in neutral_paths() {
        r.write(
            &p,
            "---\nname: a-skill\ndescription: A skill that a person wrote.\n---\n\n# A skill\n\nText.\n",
        );
    }
    r.commit("base");
    r
}

/// The lines of `out` that give the code `code` for a path of `.agents/`.
fn neutral_lines<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    lines_of(out, code)
        .into_iter()
        .filter(|l| l.starts_with(".agents/"))
        .collect()
}

/// `check --all` reads none of the 12 paths as a document.
fn assert_no_neutral_document(r: &Repo, what: &str) {
    let (code, out, err) = run(r, &["check", "--all"]);
    // The configuration loads: the key is known.
    assert!(code == 0 || code == 1, "{what}: exit {code}\n{out}{err}");
    for sd in ["SD303", "SD304", "SD305"] {
        let found = neutral_lines(&out, sd);
        assert!(
            found.is_empty(),
            "{what}: {sd} for a copy:\n{}",
            found.join("\n")
        );
    }
}

#[test]
fn a_root_dot_reads_none_of_the_12_paths_with_no_key() {
    assert_no_neutral_document(&root_dot_with_copies(""), "no key");
}

#[test]
fn a_root_dot_reads_none_of_the_12_paths_with_the_key_true() {
    assert_no_neutral_document(&root_dot_with_copies("agents-skills = true\n"), "true");
}

#[test]
fn a_root_dot_reads_none_of_the_12_paths_with_the_key_false() {
    assert_no_neutral_document(&root_dot_with_copies("agents-skills = false\n"), "false");
}

#[test]
fn guard_a_root_dot_reads_a_file_of_the_neutral_folder_that_is_not_one_of_the_12_paths() {
    // A page that a person keeps in `.agents/` is a document of the root: the rule
    // names the 12 paths only.
    let r = root_dot_with_copies("");
    r.write(".agents/notes.md", "# Notes\n\nText.\n");
    r.write(".agents/skills/mine/SKILL.md", "# Mine\n\nText.\n");
    r.commit("pages");
    let (_, out, err) = run(&r, &["check", "--all"]);
    let found = neutral_lines(&out, "SD303");
    assert!(
        found.iter().any(|l| l.starts_with(".agents/notes.md:")),
        "{out}{err}"
    );
    assert!(
        found
            .iter()
            .any(|l| l.starts_with(".agents/skills/mine/SKILL.md:")),
        "{out}{err}"
    );
}

// Guard of the path rule of `Config::is_written_whole`: a check on the prefix of
// the path must not change the set of files that a root `.` reads. This test
// passes on the base.

#[test]
fn guard_a_root_dot_with_no_harness_reads_the_files_that_init_does_not_write_whole() {
    let r = repo_with(
        "profile = \"standard\"\n\n[[roots]]\npath = \".\"\ntype = \"mixed\"\nexclude = [\"README.md\"]\n",
    );
    for p in [
        "docs/a.md",
        ".agents/skills/spec-dna/SKILL.md",
        ".agents/skills/spec-dna-review/SKILL.md",
        ".agents/skills/mine/SKILL.md",
        ".agents/skills/spec-dna-review/notes.md",
        ".claude/skills/spec-dna-review/SKILL.md",
        ".claude/agents/checker.md",
        ".claude/notes.md",
    ] {
        // No `type`: a root that reads the file gives SD303.
        r.write(p, "# Page\n\nText.\n");
    }
    r.commit("base");
    let (_, out, err) = run(&r, &["check", "--all"]);
    let mut read: Vec<&str> = lines_of(&out, "SD303")
        .into_iter()
        .filter_map(|l| l.split(':').next())
        .collect();
    read.sort_unstable();
    assert_eq!(
        read,
        [
            ".agents/skills/mine/SKILL.md",
            ".agents/skills/spec-dna-review/notes.md",
            ".claude/notes.md",
            "docs/a.md",
        ],
        "{out}{err}"
    );
}
