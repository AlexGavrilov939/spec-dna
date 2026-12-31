//! SD503 reads the generated files against a run of `init --reconfigure`, and
//! SD509 reports the entries of `.claude/settings.json` that the configuration
//! does not write (ADR 0061).

mod common;

use common::Repo;

const VERIFIER: &str = ".claude/agents/verifier.md";

/// A project with the harness `lean`, committed on `main`, and a branch `work`.
fn project() -> Repo {
    let repo = Repo::new();
    repo.write("docs/a.md", "# Notes\n\nSome text.\n");
    let (code, out, err) = repo.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "work"]);
    repo
}

/// Changes a line of `spec-dna.toml` that starts with `key`.
fn set(repo: &Repo, key: &str, line: &str) {
    let text = repo.read("spec-dna.toml");
    let out: Vec<String> = text
        .lines()
        .map(|l| {
            if l.starts_with(key) {
                line.to_string()
            } else {
                l.to_string()
            }
        })
        .collect();
    assert_ne!(text.lines().count(), 0);
    repo.write("spec-dna.toml", &(out.join("\n") + "\n"));
}

fn reconfigure(repo: &Repo) {
    let (code, out, err) = repo.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
}

fn check(repo: &Repo) -> String {
    let (_, out, err) = repo.run(&["check", "--base", "main"]);
    format!("{out}{err}")
}

fn lines<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines()
        .filter(|l| l.contains(&format!(" {code} ")))
        .collect()
}

#[test]
fn a_configuration_change_with_the_files_that_init_writes_gives_no_sd503() {
    let repo = project();
    set(
        &repo,
        "verifier =",
        "verifier = { claude-code = \"sonnet\", effort = \"medium\" }",
    );
    reconfigure(&repo);
    repo.commit("config");
    let out = check(&repo);
    assert!(lines(&out, "SD503").is_empty(), "{out}");
    assert!(out.contains("0 new errors"), "{out}");
}

#[test]
fn a_generated_file_with_a_hand_edit_gives_sd503() {
    let repo = project();
    set(
        &repo,
        "verifier =",
        "verifier = { claude-code = \"sonnet\", effort = \"medium\" }",
    );
    reconfigure(&repo);
    let text = repo.read(VERIFIER);
    repo.write(
        VERIFIER,
        &format!("{text}\nMy own rule for the verifier.\n"),
    );
    repo.commit("config");
    let out = check(&repo);
    let found = lines(&out, "SD503");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("(first: `.claude/agents/verifier.md`)"),
        "{out}"
    );
    assert!(
        found[0].contains("1 of them differs from what `init --reconfigure` writes"),
        "{out}"
    );
}

#[test]
fn a_file_that_init_does_not_write_gives_sd503() {
    let repo = project();
    set(
        &repo,
        "verifier =",
        "verifier = { claude-code = \"sonnet\", effort = \"medium\" }",
    );
    reconfigure(&repo);
    repo.write("docs/b.md", "# Other\n\nText.\n");
    repo.commit("config and a document");
    let out = check(&repo);
    let found = lines(&out, "SD503");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("1 other file (first: `docs/b.md`)"),
        "{out}"
    );
}

#[test]
fn a_generated_file_that_the_run_writes_and_the_diff_lacks_gives_no_sd503() {
    let repo = project();
    set(
        &repo,
        "verifier =",
        "verifier = { claude-code = \"sonnet\", effort = \"medium\" }",
    );
    reconfigure(&repo);
    // Only the configuration and `CLAUDE.md` go into the commit.
    repo.git(&["add", "spec-dna.toml", "CLAUDE.md"]);
    repo.git(&["commit", "-q", "-m", "partial"]);
    // The file of the head tree is the file of the base.
    repo.git(&["checkout", "-q", "HEAD", "--", ".claude/agents/verifier.md"]);
    let out = check(&repo);
    assert!(lines(&out, "SD503").is_empty(), "{out}");
    // The head tree disagrees with the configuration, and SD502 says so.
    assert!(!lines(&out, "SD502").is_empty(), "{out}");
}

#[test]
fn a_deleted_generated_file_is_a_file_of_the_run() {
    let repo = project();
    set(&repo, "verifier =", "verifier = { claude-code = \"none\" }");
    reconfigure(&repo);
    assert!(!repo.dir.join(VERIFIER).exists());
    repo.commit("config");
    let out = check(&repo);
    assert!(lines(&out, "SD503").is_empty(), "{out}");
    // A file that the run keeps gives SD503 when the diff deletes it.
    repo.git(&["rm", "-q", ".claude/agents/acceptor.md"]);
    repo.git(&["commit", "-q", "-m", "delete"]);
    let out = check(&repo);
    assert_eq!(lines(&out, "SD503").len(), 1, "{out}");
}

#[test]
fn a_hook_file_keeps_the_rule_of_the_path() {
    let repo = project();
    set(
        &repo,
        "verifier =",
        "verifier = { claude-code = \"sonnet\", effort = \"medium\" }",
    );
    reconfigure(&repo);
    repo.write(".pre-commit-config.yaml", "repos: []\n");
    repo.commit("config and a hook file");
    let out = check(&repo);
    assert!(lines(&out, "SD503").is_empty(), "{out}");
}

#[test]
fn a_run_with_no_result_gives_the_message_with_the_reason() {
    let repo = project();
    set(
        &repo,
        "verifier =",
        "verifier = { claude-code = \"sonnet\", effort = \"medium\" }",
    );
    reconfigure(&repo);
    repo.write("docs/b.md", "# Other\n\nText.\n");
    repo.commit("config and a document");
    // `init` stops on a link in an entry file of the base.
    repo.git(&["checkout", "-q", "main"]);
    repo.git(&["rm", "-q", "--cached", "AGENTS.md"]);
    repo.write("AGENTS.real", "real\n");
    std::fs::remove_file(repo.dir.join("AGENTS.md")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("AGENTS.real", repo.dir.join("AGENTS.md")).unwrap();
    repo.git(&["add", "AGENTS.md", "AGENTS.real"]);
    repo.git(&["commit", "-q", "-m", "link"]);
    repo.git(&["checkout", "-q", "work"]);
    repo.git(&["rebase", "-q", "main"]);
    let out = check(&repo);
    let found = lines(&out, "SD503");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("gave no result"), "{out}");
    assert!(
        std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .flatten()
            .all(|e| !e
                .file_name()
                .to_string_lossy()
                .starts_with(&format!("spec-dna-generated-{}-", std::process::id()))),
        "a scratch copy stays"
    );
}

// --- SD509 ---

#[test]
fn sd509_names_a_hook_entry_that_the_configuration_turns_off() {
    let repo = project();
    repo.git(&["checkout", "-q", "main"]);
    let (code, out, err) = repo.run(&["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(lines(&out, "SD509").is_empty(), "{out}");
    assert!(repo.read("spec-dna.toml").contains("subagent-card = true"));
    set(&repo, "subagent-card", "subagent-card = false");
    let (_, out, _) = repo.run(&["check"]);
    // The card hook and the state hook go off together.
    let found = lines(&out, "SD509");
    assert_eq!(found.len(), 2, "{out}");
    assert!(found.iter().all(|l| l.contains("warning SD509")), "{out}");
    assert!(
        found
            .iter()
            .all(|l| l.starts_with(".claude/settings.json:1:")),
        "{out}"
    );
    assert!(
        found[0].contains("hooks.SubagentStart (spec-dna hook subagent-card)"),
        "{out}"
    );
    // `init --reconfigure` removes the entry, and SD509 stops.
    reconfigure(&repo);
    let (_, out, _) = repo.run(&["check"]);
    assert!(lines(&out, "SD509").is_empty(), "{out}");
}

#[test]
fn sd509_names_the_model_key_of_a_role_that_is_none() {
    let repo = project();
    repo.git(&["checkout", "-q", "main"]);
    set(&repo, "helper =", "helper = { claude-code = \"none\" }");
    reconfigure(&repo);
    let (_, out, _) = repo.run(&["check"]);
    let found = lines(&out, "SD509");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("env.CLAUDE_CODE_SUBAGENT_MODEL"), "{out}");
    assert!(found[0].contains("`haiku`"), "{out}");
    // The rule is off with the entry of `[rules]`.
    let text = repo.read("spec-dna.toml");
    repo.write(
        "spec-dna.toml",
        &text.replace("[change]", "[rules]\nSD509 = \"off\"\n\n[change]"),
    );
    let (_, out, _) = repo.run(&["check"]);
    assert!(lines(&out, "SD509").is_empty(), "{out}");
}

#[test]
fn sd509_is_a_warning_that_the_base_does_not_make_new() {
    let repo = project();
    repo.git(&["checkout", "-q", "main"]);
    set(&repo, "helper =", "helper = { claude-code = \"none\" }");
    reconfigure(&repo);
    repo.commit("helper none");
    repo.git(&["checkout", "-q", "-b", "later"]);
    repo.write("docs/b.md", "# Other\n\nText.\n");
    repo.commit("a document");
    let (code, out, _) = repo.run(&["check", "--base", "main"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("0 new errors and 0 new warnings"), "{out}");
    // The same finding is new for the change that makes it.
    let (_, out, _) = repo.run(&["check", "--base", "main~1"]);
    assert!(out.contains("1 new warning"), "{out}");
}

#[test]
fn sd509_is_off_in_lite() {
    let repo = Repo::new();
    repo.write("docs/a.md", "# Notes\n\nSome text.\n");
    let (code, out, err) = repo.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let text = repo.read("spec-dna.toml");
    assert!(text.contains("subagent-card = true"), "{text}");
    repo.write(
        "spec-dna.toml",
        &text
            .replace("subagent-card = true", "subagent-card = false")
            .replace("[rules]", "[rules]\n"),
    );
    let (_, std_out, _) = repo.run(&["check"]);
    assert_eq!(lines(&std_out, "SD509").len(), 2, "{std_out}");
    let lite = repo
        .read("spec-dna.toml")
        .replace("profile = \"standard\"", "profile = \"lite\"");
    repo.write("spec-dna.toml", &lite);
    let (_, lite_out, _) = repo.run(&["check"]);
    assert!(lines(&lite_out, "SD509").is_empty(), "{lite_out}");
}
