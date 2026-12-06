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
