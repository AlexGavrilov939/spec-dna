//! Integration tests of the agent harness (ADR 0004): `init` and `check` on the
//! harness files. The git calls, the binary path and the version are the
//! shared ones of tests/common. The roles of step 4 are in
//! tests/harness_roles.rs.

mod common;

use common::{BIN, VERSION, git};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Repo {
    dir: PathBuf,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
        let _ = fs::remove_file(self.answers_path());
    }
}

impl Repo {
    /// A repository with one document and the given harness table.
    fn with_harness(harness: &str) -> Repo {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("spec-dna-harness-test-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        let r = Repo { dir };
        r.write(
            "spec-dna.toml",
            &format!("spec-dna = \"{VERSION}\"\n\n[[roots]]\npath = \"docs\"\n\n{harness}"),
        );
        r.write("docs/a.md", "# A\n\nText.\n");
        r.commit("start");
        r
    }

    /// An empty repository.
    fn empty() -> Repo {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("spec-dna-harness-test-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        Repo { dir }
    }

    /// The path of the answers file. It is outside the repository.
    fn answers_path(&self) -> PathBuf {
        PathBuf::from(format!("{}-answers.toml", self.dir.display()))
    }

    /// Runs `init` with an answers file and the other arguments.
    fn init_with(&self, answers: &str, extra: &[&str]) -> (i32, String, String) {
        let path = self.answers_path();
        fs::write(&path, answers).unwrap();
        let mut args = vec!["init", "--answers", path.to_str().unwrap()];
        args.extend_from_slice(extra);
        self.run3(&args)
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.dir.join(path)).unwrap()
    }

    fn exists(&self, path: &str) -> bool {
        self.dir.join(path).exists()
    }

    /// Like `run`, with the text of stderr.
    fn run3(&self, args: &[&str]) -> (i32, String, String) {
        let out = Command::new(BIN)
            .args(args)
            .current_dir(&self.dir)
            .output()
            .expect("binary runs");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn commit(&self, msg: &str) {
        git(&self.dir, &["add", "-A"]);
        git(&self.dir, &["commit", "-q", "--allow-empty", "-m", msg]);
    }

    fn write(&self, path: &str, text: &str) {
        let p = self.dir.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        let out = Command::new(BIN)
            .args(args)
            .current_dir(&self.dir)
            .output()
            .expect("binary runs");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }
}

#[test]
fn check_reports_each_missing_harness_file() {
    let r = Repo::with_harness("[harness]\nlevel = \"lean\"\n");
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    for file in [
        ".claude/agents/fallback-advisor.md",
        ".claude/agents/verifier.md",
        ".claude/agents/Explore.md",
        ".claude/agents/model-team.md",
    ] {
        assert!(
            out.contains(&format!("{file}:1: error SD504 harness-missing")),
            "{file}: {out}"
        );
    }
    assert!(
        out.contains("CLAUDE.md:1: error SD504 harness-missing"),
        "{out}"
    );
    assert!(out.contains("SD504 fix: Run `spec-dna init`"), "{out}");
    // Without `[harness]`, with level none, and with the rule off: no finding.
    for harness in [
        "",
        "[harness]\nlevel = \"none\"\n",
        "[harness]\nlevel = \"lean\"\n[rules]\nSD504 = \"off\"\n",
    ] {
        let r = Repo::with_harness(harness);
        let (code, out) = r.run(&["check"]);
        assert!(!out.contains("SD504"), "{harness}: {code} {out}");
    }
}

#[test]
fn check_reads_untracked_files_and_reports_a_file_that_spec_dna_did_not_write() {
    let r = Repo::with_harness("[harness]\nlevel = \"lean\"\n");
    r.write(".claude/agents/verifier.md", "my own agent\n");
    let (_, out) = r.run(&["check"]);
    assert!(
        out.contains("verifier.md:1: error SD504 harness-missing: the file has no harness marker"),
        "{out}"
    );
    assert!(
        !out.contains("verifier.md:1: error SD504 harness-missing: the generated file is absent")
    );
    // The gate against a base reads tracked files only.
    let (_, out) = r.run(&["check", "--base", "HEAD"]);
    assert!(
        out.contains("verifier.md:1: error SD504 harness-missing: the generated file is absent"),
        "{out}"
    );
}

#[test]
fn check_reports_a_settings_file_that_is_not_json() {
    let r = Repo::with_harness("[harness]\nlevel = \"lean\"\n");
    r.write(".claude/settings.json", "{\"model\": ");
    let (code, out) = r.run(&["check", "--json"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("\"code\":\"SD505\",\"name\":\"harness-settings-invalid\""),
        "{out}"
    );
    assert!(!out.contains("\"code\":\"SD502\""), "{out}");
    r.write(".claude/settings.json", "{}");
    let (_, out) = r.run(&["check", "--json"]);
    assert!(!out.contains("SD505"), "{out}");
    assert!(out.contains("\"target\":\"advisorModel\""), "{out}");
}

#[test]
fn harness_files_do_not_make_a_configuration_change_impure() {
    let r = Repo::with_harness("");
    r.write(
        "spec-dna.toml",
        &format!(
            "spec-dna = \"{VERSION}\"\n\n[[roots]]\npath = \"docs\"\n\n[harness]\nlevel = \"lean\"\n"
        ),
    );
    // The files that `init` writes for this configuration do not count (ADR 0061).
    let (code, out, err) = r.run3(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let (_, out) = r.run(&["check"]);
    assert!(!out.contains("SD503"), "{out}");
    // A hand edit of such a file counts.
    let verifier = r.read(".claude/agents/verifier.md");
    r.write(
        ".claude/agents/verifier.md",
        &format!("{verifier}Own note.\n"),
    );
    let (_, out) = r.run(&["check"]);
    assert!(
        out.contains("error SD503 config-not-alone: the change edits spec-dna.toml and 1 other file (first: `.claude/agents/verifier.md`)"),
        "{out}"
    );
    r.write(".claude/agents/verifier.md", &verifier);
    r.write("src/new.py", "x = 1\n");
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("error SD503 config-not-alone: the change edits spec-dna.toml and 1 other file (first: `src/new.py`)"),
        "{out}"
    );
}

const LEAN_FILES: [&str; 4] = [
    ".claude/agents/fallback-advisor.md",
    ".claude/agents/verifier.md",
    ".claude/agents/Explore.md",
    ".claude/agents/model-team.md",
];

/// A repository with the lean harness that `init` wrote.
fn lean_repo() -> Repo {
    let r = Repo::empty();
    let (code, out, err) = r.run3(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    r
}

/// The answer of question 13 of a test that reads the files of the advisor. A
/// new project of `standard` has no advisor (D97).
const ADVISOR: &str = "harness-models = [\"advisor=fable\"]\n";

/// The file that only a project with the advisor has.
const FALLBACK: &str = ".claude/agents/fallback-advisor.md";

/// `lean_repo` with the advisor.
fn advisor_repo() -> Repo {
    let r = Repo::empty();
    let (code, out, err) = r.init_with(ADVISOR, &[]);
    assert_eq!(code, 0, "{out}{err}");
    r
}

/// The files of the team of a new project of `standard`.
fn new_team_files() -> impl Iterator<Item = &'static str> {
    LEAN_FILES.into_iter().filter(|f| *f != FALLBACK)
}

/// Replaces the version of the marker of a generated file with an old one. The
/// hash covers the text above the marker, so it stays valid.
fn age_marker(text: &str) -> String {
    text.replace(&format!("harness v{VERSION} "), "harness v0.0.1 ")
}

#[test]
fn init_writes_the_lean_harness_and_check_is_clean() {
    let r = Repo::empty();
    let (code, out, err) = r.run3(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    for f in new_team_files() {
        assert!(r.exists(f), "{f}");
        assert!(out.contains(&format!("wrote {f}\n")), "{out}");
    }
    assert!(!r.exists(FALLBACK));
    assert!(!out.contains("fallback-advisor"), "{out}");
    assert!(!r.exists(".claude/agents/implementer.md"));
    assert!(!r.exists(".claude/agents/code-simplifier.md"));
    let cfg = r.read("spec-dna.toml");
    assert!(
        cfg.contains("\n[harness]\nlevel = \"lean\"\ndeny = [\"NotebookEdit\"]\n"),
        "{cfg}"
    );
    let claude = r.read("CLAUDE.md");
    assert!(claude.contains("\n\nModel team: opus builds."), "{claude}");
    assert!(claude.contains("<!-- spec-dna v"), "{claude}");
    let settings = r.read(".claude/settings.json");
    assert!(!settings.contains("advisorModel"), "{settings}");
    for want in [
        "\"model\": \"opus\"",
        "\"CLAUDE_CODE_SUBAGENT_MODEL\": \"haiku\"",
        "\"NotebookEdit\"",
        "spec-dna hook context-meter --levels 300000,600000 --subagent 250000 2>/dev/null || true",
        "spec-dna hook fanout-cap --cap 10 2>/dev/null || true",
    ] {
        assert!(settings.contains(want), "{want}\n{settings}");
    }
    assert!(out.contains("The harness adds about "), "{out}");
    assert!(
        out.contains("Each teammate needs spec-dna 0.8.2 or later on PATH for the hooks."),
        "{out}"
    );
    // A team with no advisor: the line names no `/advisor`.
    assert!(
        out.contains(
            "\nRestart Claude Code. Then check: the header shows the main model, and @ lists the agents.\n"
        ),
        "{out}"
    );
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    // A second `init` has nothing to write.
    let (code, out, err) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.starts_with("spec-dna init: everything is up to date\n"),
        "{out}"
    );
    assert!(!out.contains("Restart Claude Code"), "{out}");
}

#[test]
fn a_dry_run_shows_the_harness_and_writes_nothing() {
    let r = Repo::empty();
    let (code, out, err) = r.run3(&["init", "--dry-run", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("Agent harness: lean (for Claude Code)\n"),
        "{out}"
    );
    assert!(
        out.contains("  create .claude/agents/verifier.md (agent verifier: opus, high)\n"),
        "{out}"
    );
    assert!(
        out.contains("  create .claude/settings.json (settings: ") && out.contains("7 hooks)\n"),
        "{out}"
    );
    assert!(
        out.contains("  create CLAUDE.md (one generated line; CLAUDE.md: model-team line)\n"),
        "{out}"
    );
    assert!(!r.exists(".claude"));
    assert!(!r.exists("spec-dna.toml"));
    let (code, out, _) = r.run3(&["init", "--dry-run", "--non-interactive", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("\"harness\":{\"level\":\"lean\",\"files\":[{\"path\":\".claude/agents/verifier.md\",\"action\":\"create\",\"note\":\"agent verifier: opus, high\"}"),
        "{out}"
    );
    assert!(!out.contains("fallback-advisor.md"), "{out}");
}

#[test]
fn an_answers_file_writes_the_full_harness_with_the_chosen_models() {
    let r = Repo::empty();
    let (code, out, err) = r.init_with(
        "harness = \"full\"\nharness-models = [\"orchestrator=sonnet:high\", \"advisor=opus/none\"]\nharness-deny = []\n",
        &[],
    );
    assert_eq!(code, 0, "{out}{err}");
    for f in [
        ".claude/agents/implementer.md",
        ".claude/agents/code-simplifier.md",
        ".claude/agents/verifier.md",
        ".claude/agents/Explore.md",
        ".claude/agents/model-team.md",
    ] {
        assert!(r.exists(f), "{f}");
    }
    assert!(!r.exists(".claude/agents/fallback-advisor.md"));
    let cfg = r.read("spec-dna.toml");
    for want in [
        "level = \"full\"\ndeny = []\n",
        "orchestrator = { claude-code = \"sonnet\", effort = \"high\"",
        "advisor = { claude-code = \"opus\", agent = \"none\"",
        "implementer = { claude-code = \"sonnet\", effort = \"high\" }",
    ] {
        assert!(cfg.contains(want), "{want}\n{cfg}");
    }
    let settings = r.read(".claude/settings.json");
    assert!(settings.contains("\"model\": \"sonnet\""), "{settings}");
    assert!(
        settings.contains("\"advisorModel\": \"opus\""),
        "{settings}"
    );
    assert!(!settings.contains("NotebookEdit"), "{settings}");
    let claude = r.read("CLAUDE.md");
    assert!(claude.contains("Model team: sonnet builds."), "{claude}");
    assert!(
        claude.contains("Give a code change to `implementer`"),
        "{claude}"
    );
    assert!(!claude.contains("fallback-advisor"), "{claude}");
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    // A bad model line is a usage error, and nothing is written.
    let r = Repo::empty();
    for answers in [
        "harness = \"wide\"\n",
        "harness-models = [\"verifier\"]\n",
        "harness-models = [\"judge=opus\"]\n",
        "harness-models = [\"implementer=opus\"]\n",
        "harness-models = [\"advisor=haiku\"]\n",
        "harness-models = [\"orchestrator=none\"]\n",
        "harness-models = [\"helper=haiku:high\"]\n",
    ] {
        let (code, out, err) = r.init_with(answers, &[]);
        assert_eq!(code, 2, "{answers}: {out}{err}");
        assert!(!r.exists("spec-dna.toml"), "{answers}");
    }
}

#[test]
fn reconfigure_moves_between_the_levels_and_removes_what_it_wrote() {
    let r = advisor_repo();
    r.commit("init");
    let (code, out, err) = r.init_with("harness = \"full\"\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.exists(".claude/agents/implementer.md"));
    assert!(r.exists(".claude/agents/code-simplifier.md"));
    assert!(
        out.contains("wrote .claude/agents/implementer.md\n"),
        "{out}"
    );
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    // Back to lean: the two files go.
    let (code, out, err) = r.init_with("harness = \"lean\"\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.exists(".claude/agents/implementer.md"));
    assert!(
        out.contains("removed .claude/agents/implementer.md\n"),
        "{out}"
    );
    // Off: the agent files, the team page and the model-team line go.
    r.commit("lean again");
    let (code, out, err) = r.init_with("harness = \"none\"\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    for f in LEAN_FILES {
        assert!(!r.exists(f), "{f}");
        assert!(out.contains(&format!("removed {f}\n")), "{out}");
    }
    let claude = r.read("CLAUDE.md");
    assert!(!claude.contains("Model team"), "{claude}");
    assert!(
        claude.contains("<!-- spec-dna v"),
        "the adapter line stays: {claude}"
    );
    // The scalar keys stay, the hook handlers go, and `init` says what stays.
    // The advisor goes with the level, so `advisorModel` goes too.
    let settings = r.read(".claude/settings.json");
    assert!(settings.contains("\"model\": \"opus\""), "{settings}");
    assert!(!settings.contains("advisorModel"), "{settings}");
    assert!(!out.contains("kept advisorModel"), "{out}");
    assert!(!settings.contains("spec-dna hook"), "{settings}");
    assert!(
        out.contains(
            "kept model: spec-dna no longer sets it; remove it by hand if you do not want it\n"
        ),
        "{out}"
    );
    assert!(
        r.read("spec-dna.toml")
            .contains("[harness]\nlevel = \"none\"\n")
    );
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    // A plain `init` after that writes no harness.
    let (code, out, _) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}");
    assert!(!r.exists(".claude/agents/verifier.md"));
}

#[test]
fn reconfigure_keeps_a_generated_file_that_a_person_edited() {
    let r = lean_repo();
    let p = ".claude/agents/verifier.md";
    r.write(
        p,
        &r.read(p)
            .replace("<!-- spec-dna harness", "Mine.\n<!-- spec-dna harness"),
    );
    let (code, out, err) = r.init_with("harness = \"none\"\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.exists(p));
    assert!(r.read(p).contains("Mine."));
    assert!(
        out.contains("kept .claude/agents/verifier.md: edited by hand (SD501)\n"),
        "{out}"
    );
    assert!(!r.exists(".claude/agents/Explore.md"));
}

#[test]
fn a_file_of_the_project_makes_its_role_none_and_stays() {
    let r = Repo::empty();
    let own = "---\nname: verifier\ndescription: mine\n---\n\nMy verifier.\n";
    r.write(".claude/agents/verifier.md", own);
    let (code, out, err) = r.run3(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read(".claude/agents/verifier.md"), own);
    assert!(
        out.contains("note: .claude/agents/verifier.md holds the agent `verifier`, and spec-dna did not generate it: the role `verifier` is none\n"),
        "{out}"
    );
    assert!(
        r.read("spec-dna.toml")
            .contains("verifier = { claude-code = \"none\"")
    );
    assert!(!r.read("CLAUDE.md").contains("`verifier`"));
    assert!(r.exists(".claude/agents/Explore.md"));
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    // Another repository: the answers force the role. That is a usage error.
    let r = Repo::empty();
    r.write(".claude/agents/verifier.md", own);
    let (code, out, err) = r.init_with("harness-models = [\"verifier=opus\"]\n", &[]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("holds the agent `verifier`"), "{err}");
    assert!(!r.exists("spec-dna.toml"));
    assert_eq!(r.read(".claude/agents/verifier.md"), own);
    // An agent with the name of the advisor agent turns off only its file.
    let r = Repo::empty();
    r.write(".claude/agents/fallback-advisor.md", "own\n");
    let (code, out, err) = r.init_with(ADVISOR, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read(".claude/agents/fallback-advisor.md"), "own\n");
    assert!(
        r.read("spec-dna.toml")
            .contains("advisor = { claude-code = \"fable\", agent = \"none\"")
    );
    assert!(
        r.read(".claude/settings.json")
            .contains("\"advisorModel\": \"fable\"")
    );
}

#[test]
fn a_git_ignore_of_the_claude_folder_refuses_the_harness() {
    let r = Repo::empty();
    r.write(".gitignore", ".claude/\n");
    for args in [
        &["init", "--non-interactive"][..],
        &["init", "--dry-run", "--non-interactive"][..],
    ] {
        let (code, out, err) = r.run3(args);
        assert_eq!(code, 2, "{out}{err}");
        assert!(err.contains("git ignores .claude/"), "{err}");
    }
    assert!(!r.exists("spec-dna.toml"));
    // The rule for the agents folder alone refuses too.
    r.write(".gitignore", ".claude/agents/\n");
    let (code, _, err) = r.run3(&["init", "--non-interactive"]);
    assert_eq!(code, 2, "{err}");
    // So does the rule for one agent file, or for `CLAUDE.md`.
    for (rule, path) in [
        (".claude/agents/verifier.md\n", ".claude/agents/verifier.md"),
        ("Explore.md\n", ".claude/agents/Explore.md"),
        ("CLAUDE.md\n", "CLAUDE.md"),
        ("settings.json\n", ".claude/settings.json"),
    ] {
        r.write(".gitignore", rule);
        let (code, out, err) = r.run3(&["init", "--non-interactive"]);
        assert_eq!(code, 2, "{rule}: {out}{err}");
        assert!(
            err.contains(&format!("git ignores {path}")),
            "{rule}: {err}"
        );
    }
    // With the harness off, nothing is refused.
    r.write(".gitignore", ".claude/agents/\n");
    let (code, out, err) = r.init_with("harness = \"none\"\nadapters = [\"agents-md\"]\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn settings_that_are_not_json_refuse_the_harness() {
    let r = Repo::empty();
    r.write(".claude/settings.json", "{\"model\": ");
    let (code, out, err) = r.run3(&["init", "--non-interactive"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        err.contains(".claude/settings.json is not valid JSON"),
        "{err}"
    );
    assert!(!r.exists("spec-dna.toml"));
    assert_eq!(r.read(".claude/settings.json"), "{\"model\": ");
}

#[test]
fn check_reports_each_kind_of_drift_after_init() {
    let r = advisor_repo();
    r.commit("init");
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    let (agent, settings, explore) = (
        ".claude/agents/verifier.md",
        ".claude/settings.json",
        ".claude/agents/Explore.md",
    );
    let (agent_text, settings_text, explore_text) =
        (r.read(agent), r.read(settings), r.read(explore));
    // SD501: a hand edit of a generated file.
    r.write(
        agent,
        &agent_text.replace("<!-- spec-dna harness", "Mine.\n<!-- spec-dna harness"),
    );
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("verifier.md:") && out.contains("error SD501"),
        "{out}"
    );
    r.write(agent, &agent_text);
    // SD502: a settings entry that differs.
    r.write(
        settings,
        &settings_text.replace("\"advisorModel\": \"fable\"", "\"advisorModel\": \"opus\""),
    );
    let (code, out) = r.run(&["check", "--json"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("\"code\":\"SD502\"") && out.contains("\"target\":\"advisorModel\""),
        "{out}"
    );
    // `init` writes the entry again.
    let (code, out, _) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(r.read(settings), settings_text);
    // SD504: a deleted file.
    fs::remove_file(r.dir.join(explore)).unwrap();
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("Explore.md:1: error SD504"), "{out}");
    r.write(explore, &explore_text);
    // SD505: settings that are not JSON.
    r.write(settings, "{\"model\": ");
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("error SD505"), "{out}");
    r.write(settings, &settings_text);
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn the_upgrade_regenerates_an_old_file_and_keeps_an_edited_one() {
    let r = lean_repo();
    let (old, edited) = (".claude/agents/verifier.md", ".claude/agents/Explore.md");
    let (old_text, edited_text) = (r.read(old), r.read(edited));
    r.write(old, &age_marker(&old_text));
    assert_ne!(r.read(old), old_text);
    let by_hand = edited_text.replace("<!-- spec-dna harness", "Mine.\n<!-- spec-dna harness");
    r.write(edited, &by_hand);
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("verifier.md:24: error SD502"), "{out}");
    let (code, out, err) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read(old), old_text, "the old file is generated again");
    assert_eq!(r.read(edited), by_hand, "the edited file stays");
    assert!(out.contains("wrote .claude/agents/verifier.md\n"), "{out}");
    assert!(!out.contains("wrote .claude/agents/Explore.md"), "{out}");
    assert!(
        out.contains("kept .claude/agents/Explore.md: edited by hand (SD501); delete it and run `spec-dna init` to generate it again\n"),
        "{out}"
    );
    assert!(out.contains("Restart Claude Code."), "{out}");
    // `--dry-run` shows the same and writes nothing.
    r.write(old, &age_marker(&old_text));
    let (code, out, _) = r.run3(&["init", "--dry-run"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("would change .claude/agents/verifier.md ("),
        "{out}"
    );
    assert_eq!(r.read(old), age_marker(&old_text));
}

#[test]
fn a_configuration_without_a_harness_table_gets_none_until_reconfigure() {
    let r = Repo::with_harness("");
    let (code, out, err) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.exists(".claude/agents"), "an upgrade adds no harness");
    assert!(!r.exists(".claude/settings.json"));
    assert!(!out.contains("Agent harness"), "{out}");
    let (code, out, err) = r.run3(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.exists(".claude/agents/verifier.md"),
        "reconfigure defaults to lean"
    );
    assert!(
        r.read("spec-dna.toml")
            .contains("[harness]\nlevel = \"lean\"")
    );
}

#[test]
fn init_keeps_foreign_settings_in_order() {
    let r = Repo::empty();
    r.write(
        ".claude/settings.json",
        "{\n  \"theme\": \"dark\",\n  \"permissions\": {\n    \"allow\": [\"Bash(ls)\"],\n    \"deny\": [\"WebFetch\"]\n  },\n  \"hooks\": {\n    \"PostToolUse\": [\n      {\n        \"matcher\": \"Edit\",\n        \"hooks\": [{\"type\": \"command\", \"command\": \"echo foreign\"}]\n      }\n    ]\n  },\n  \"zeta\": 1\n}\n",
    );
    let (code, out, err) = r.run3(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let s = r.read(".claude/settings.json");
    let at = |needle: &str| s.find(needle).unwrap_or_else(|| panic!("{needle}\n{s}"));
    assert!(at("\"theme\"") < at("\"permissions\""), "{s}");
    assert!(at("\"permissions\"") < at("\"hooks\""), "{s}");
    assert!(at("\"hooks\"") < at("\"zeta\""), "{s}");
    assert!(
        at("\"zeta\"") < at("\"model\""),
        "new keys go at the end: {s}"
    );
    assert!(at("\"Bash(ls)\"") < at("\"deny\""), "{s}");
    assert!(at("\"WebFetch\"") < at("\"NotebookEdit\""), "{s}");
    assert!(
        at("echo foreign") < at("spec-dna hook context-meter"),
        "{s}"
    );
    assert!(s.contains("\"matcher\": \"Edit\""), "{s}");
    assert!(s.ends_with("}\n"), "{s}");
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn the_detected_models_and_notebooks_set_the_defaults() {
    let r = Repo::empty();
    r.write(
        ".claude/settings.json",
        "{\"model\": \"sonnet\", \"advisorModel\": \"opus\"}\n",
    );
    r.write("notes/analysis.ipynb", "{}\n");
    r.commit("start");
    let (code, out, err) = r.run3(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert!(cfg.contains("deny = []\n"), "git tracks a notebook: {cfg}");
    assert!(
        cfg.contains("orchestrator = { claude-code = \"sonnet\""),
        "{cfg}"
    );
    assert!(cfg.contains("advisor = { claude-code = \"opus\""), "{cfg}");
    let s = r.read(".claude/settings.json");
    assert!(s.contains("\"model\": \"sonnet\""), "{s}");
    assert!(!s.contains("NotebookEdit"), "{s}");
}

#[test]
fn a_claude_file_with_an_import_gets_the_model_team_line_after_it() {
    let r = Repo::empty();
    r.write("AGENTS.md", "# Agents\n\nOwn text.\n");
    r.write("CLAUDE.md", "@AGENTS.md\n");
    let (code, out, err) = r.run3(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let claude = r.read("CLAUDE.md");
    assert!(claude.starts_with("@AGENTS.md\n\nModel team: "), "{claude}");
    assert!(
        !claude.contains("<!-- spec-dna v"),
        "the import gives the line: {claude}"
    );
    assert!(r.read("AGENTS.md").contains("<!-- spec-dna v"));
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    // The block of an older version: the import stays, and so does the line.
    let r = Repo::empty();
    r.write("AGENTS.md", "# Agents\n\nOwn text.\n");
    r.write(
        "CLAUDE.md",
        "<!-- spec-dna:begin claude v0.0.9 h:0000000000000000 -->\n@AGENTS.md\n<!-- spec-dna:end claude -->\n",
    );
    let (code, out, err) = r.run3(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let claude = r.read("CLAUDE.md");
    assert!(claude.starts_with("@AGENTS.md\n\nModel team: "), "{claude}");
    let (code, out) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    // Off again: the import stays alone.
    let (code, out, err) = r.init_with("harness = \"none\"\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read("CLAUDE.md"), "@AGENTS.md\n");
}

#[test]
fn a_change_of_the_harness_table_alone_is_new_drift() {
    let r = lean_repo();
    r.commit("harness");
    let (code, out) = r.run(&["check", "--base", "HEAD"]);
    assert_eq!(code, 0, "{out}");
    let cfg = r.read("spec-dna.toml");
    assert!(cfg.contains("verifier = { claude-code = \"opus\""), "{cfg}");
    r.write(
        "spec-dna.toml",
        &cfg.replace(
            "verifier = { claude-code = \"opus\"",
            "verifier = { claude-code = \"sonnet\"",
        ),
    );
    for args in [&["check"][..], &["check", "--base", "HEAD"][..]] {
        let (code, out) = r.run(args);
        assert_eq!(code, 1, "{args:?}: {out}");
        assert!(out.contains("SD502"), "{args:?}: {out}");
    }
    // The finding is not new when the base has the same drift.
    r.commit("drift");
    let (code, out) = r.run(&["check", "--base", "HEAD"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn text_after_the_marker_is_a_hand_edit_for_init_and_check() {
    for file in [".claude/agents/verifier.md", ".claude/agents/model-team.md"] {
        let r = lean_repo();
        r.commit("init");
        let text = format!("{}extra\n", r.read(file));
        r.write(file, &text);
        // Another file is stale: `init` repairs it and keeps the edited one.
        let other = ".claude/agents/Explore.md";
        r.write(
            other,
            &r.read(other).replace("harness v", "harness v0.0.0-"),
        );
        let (code, out) = r.run(&["check", "--all"]);
        assert_eq!(code, 1, "{file}: {out}");
        assert!(
            out.contains(&format!("{file}:"))
                && out.contains("error SD501")
                && out.contains("delete the file and run `spec-dna init`"),
            "{file}: {out}"
        );
        assert!(!out.contains(&format!("{file}:1: error SD504")), "{out}");
        for args in [&["init", "--dry-run"][..], &["init"][..]] {
            let (code, out, err) = r.run3(args);
            assert_eq!(code, 0, "{file} {args:?}: {out}{err}");
            assert!(
                out.contains(&format!("kept {file}: edited by hand")),
                "{file} {args:?}: {out}"
            );
        }
        assert_eq!(r.read(file), text);
        assert!(r.read(other).contains(&format!("harness v{VERSION} ")));
        let (_, out) = r.run(&["check", "--all"]);
        assert!(out.contains("error SD501"), "{out}");
    }
}

#[test]
fn a_deny_rule_that_removes_each_tool_of_an_agent_is_refused() {
    let r = Repo::empty();
    let answers = format!("harness-deny = [\"Read\", \"Bash\"]\n{ADVISOR}");
    let (code, out, err) = r.init_with(&answers, &[]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("fallback-advisor"), "{err}");
    assert!(!r.exists("spec-dna.toml"));
    assert!(!r.exists(".claude/agents/fallback-advisor.md"));
}

#[test]
fn a_model_word_with_an_unknown_effort_is_refused() {
    let r = Repo::empty();
    for word in ["verifier=opus:ultra", "verifier=opus:"] {
        let (code, out, err) = r.init_with(&format!("harness-models = [\"{word}\"]\n"), &[]);
        assert_eq!(code, 2, "{word}: {out}{err}");
        assert!(err.contains("unknown effort"), "{word}: {err}");
    }
    let (code, out, err) = r.init_with("harness-models = [\"advisor=claude-haiku-4-5\"]\n", &[]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("cannot be haiku"), "{err}");
}

#[test]
fn a_settings_value_of_the_wrong_type_is_refused_and_reported() {
    let r = lean_repo();
    r.commit("init");
    let text = "{\"permissions\":{\"deny\":\"Bash\"}}\n";
    r.write(".claude/settings.json", text);
    let (code, out) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("error SD505") && out.contains("`permissions.deny` must be an array"),
        "{out}"
    );
    let (code, out, err) = r.run3(&["init"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("`permissions.deny` must be an array"), "{err}");
    assert_eq!(r.read(".claude/settings.json"), text);
}

#[test]
fn a_second_handler_with_wrong_flags_is_reported_and_repaired() {
    let r = lean_repo();
    r.commit("init");
    let text = r.read(".claude/settings.json").replace(
        "\"PostToolUse\": [",
        "\"PostToolUse\": [{\"matcher\":\"Bash\",\"hooks\":[{\"type\":\"command\",\"command\":\"spec-dna hook context-meter --levels 1\"}]},",
    );
    r.write(".claude/settings.json", &text);
    let (code, out) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("error SD502"), "{out}");
    let (code, out, err) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.read(".claude/settings.json").contains("--levels 1\""));
    let (code, out) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn the_help_of_init_matches_the_docs() {
    let r = Repo::empty();
    for args in [
        &["init", "--help"][..],
        &["help", "init"][..],
        &["--help"][..],
    ] {
        let (code, out) = r.run(args);
        assert_eq!(code, 0, "{args:?}");
        assert!(out.contains("at most 14 questions"), "{args:?}: {out}");
        assert!(!out.contains("8 questions"), "{args:?}: {out}");
        assert!(!out.contains("adapters only"), "{args:?}: {out}");
        assert!(out.contains("and the harness"), "{args:?}: {out}");
    }
}

#[test]
fn lean_after_none_takes_the_fresh_defaults_and_none_prints_no_restart_line() {
    let r = lean_repo();
    r.commit("init");
    let (code, out, err) = r.init_with("harness = \"none\"\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("removed .claude/agents/verifier.md\n"),
        "{out}"
    );
    assert!(!out.contains("Restart Claude Code"), "{out}");
    r.commit("none");
    let (code, out, err) = r.init_with("harness = \"lean\"\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert!(cfg.contains("deny = [\"NotebookEdit\"]\n"), "{cfg}");
    assert!(out.contains("Restart Claude Code"), "{out}");
    // A level that stays none keeps none.
    let (code, out, err) = r.init_with("harness = \"none\"\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = r.init_with("", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.read("spec-dna.toml")
            .contains("[harness]\nlevel = \"none\"\n"),
        "{}",
        r.read("spec-dna.toml")
    );
}

#[test]
fn a_dry_run_gives_the_diff_of_each_harness_file_in_text_and_json() {
    // A new project: each harness file is a diff against `/dev/null`.
    let r = Repo::empty();
    let (code, out, err) = r.run3(&["init", "--dry-run", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    for f in new_team_files() {
        assert!(
            out.contains(&format!("--- /dev/null\n+++ b/{f}\n")),
            "{f}: {out}"
        );
    }
    assert!(!out.contains(&format!("+++ b/{FALLBACK}\n")), "{out}");
    assert!(
        out.contains("--- /dev/null\n+++ b/.claude/settings.json\n"),
        "{out}"
    );
    assert!(!r.exists(".claude"));
    let (code, json, err) = r.run3(&["init", "--dry-run", "--non-interactive", "--json"]);
    assert_eq!(code, 0, "{json}{err}");
    for f in new_team_files().chain([".claude/settings.json"]) {
        assert!(
            json.contains(&format!(
                "{{\"path\":\"{f}\",\"action\":\"create\",\"note\":"
            )) && json.contains(&format!("\"diff\":\"--- /dev/null\\n+++ b/{f}\\n")),
            "{f}: {json}"
        );
    }
    // A removal is a diff to `/dev/null`, in text and in JSON.
    let r = lean_repo();
    r.commit("init");
    let (code, out, err) = r.init_with("harness = \"none\"\n", &["--reconfigure", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("--- a/.claude/agents/verifier.md\n+++ /dev/null\n@@ -1,"),
        "{out}"
    );
    assert!(out.contains("-name: verifier\n"), "{out}");
    let (code, json, err) = r.init_with(
        "harness = \"none\"\n",
        &["--reconfigure", "--dry-run", "--json"],
    );
    assert_eq!(code, 0, "{json}{err}");
    assert!(
        json.contains("\"path\":\".claude/agents/verifier.md\",\"action\":\"remove\",\"note\":")
            && json
                .contains("\"diff\":\"--- a/.claude/agents/verifier.md\\n+++ /dev/null\\n@@ -1,"),
        "{json}"
    );
    assert!(
        r.exists(".claude/agents/verifier.md"),
        "a dry run removes nothing"
    );
    // A change of a file: the diff has the lines of the change.
    let (code, out, err) = r.init_with(
        "harness-models = [\"verifier=sonnet:medium\"]\n",
        &["--reconfigure", "--dry-run"],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("--- a/.claude/agents/verifier.md\n+++ b/.claude/agents/verifier.md\n@@ "),
        "{out}"
    );
}

#[test]
fn the_upgrade_dry_run_gives_the_diff_of_each_harness_file() {
    let r = lean_repo();
    let old = ".claude/agents/verifier.md";
    let old_text = r.read(old);
    r.write(old, &age_marker(&old_text));
    let (code, out, err) = r.run3(&["init", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("would change .claude/agents/verifier.md ("),
        "{out}"
    );
    assert!(
        out.contains("--- a/.claude/agents/verifier.md\n+++ b/.claude/agents/verifier.md\n@@ "),
        "{out}"
    );
    assert!(out.contains("-<!-- spec-dna harness v0.0.1 "), "{out}");
    let (code, json, err) = r.run3(&["init", "--dry-run", "--json"]);
    assert_eq!(code, 0, "{json}{err}");
    assert!(
        json.contains("\"dry_run\":true,\"files\":[{\"path\":\".claude/agents/verifier.md\",\"action\":\"change\",\"note\":")
            && json.contains("\"diff\":\"--- a/.claude/agents/verifier.md\\n+++ b/.claude/agents/verifier.md\\n@@ "),
        "{json}"
    );
    assert_eq!(
        r.read(old),
        age_marker(&old_text),
        "a dry run writes nothing"
    );
}

#[test]
fn the_preview_has_14_answers_and_questions_13_and_14_write_nothing_without_a_harness() {
    let r = Repo::empty();
    let (code, out, err) = r.run3(&["init", "--dry-run", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let shown = out.split("--- spec-dna.toml ---").next().unwrap();
    for want in [
        "  1. profile: ",
        "  11. CI step, hook and base branch: ",
        "  12. agent harness: lean (default) -> [harness] level = \"lean\", ",
        ".claude/agents/verifier.md",
        ".claude/settings.json",
        "  13. harness models: orchestrator=opus:xhigh advisor=none ",
        " (default) -> [harness.roles] table\n",
    ] {
        assert!(shown.contains(want), "{want}:\n{shown}");
    }
    // The adapter answer does not list the files of the harness.
    let adapters = shown
        .lines()
        .find(|l| l.contains("10. agent adapters"))
        .unwrap();
    assert!(!adapters.contains(".claude/agents"), "{adapters}");
    // The level `none`: question 13 writes nothing.
    let (code, out, err) = r.init_with("harness = \"none\"\n", &["--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    let shown = out.split("--- spec-dna.toml ---").next().unwrap();
    assert!(
        shown.contains(
            "  12. agent harness: none (changed from lean) -> [harness] level = \"none\"\n"
        ),
        "{shown}"
    );
    assert!(
        shown.contains("  13. harness models: - (changed from orchestrator=opus:xhigh ")
            && shown.contains(", writes nothing)\n"),
        "{shown}"
    );
    assert!(!shown.contains("/8 "), "{shown}");
    // `--json` has the 14 answers.
    let (code, json, err) = r.init_with("harness = \"none\"\n", &["--dry-run", "--json"]);
    assert_eq!(code, 0, "{json}{err}");
    assert_eq!(json.matches("\"number\":").count(), 14, "{json}");
    assert!(
        json.contains("{\"number\":13,\"name\":\"harness models\",\"value\":\"-\","),
        "{json}"
    );
    // A reconfigure to `none` lists the removed files in answer 12.
    let r = lean_repo();
    r.commit("init");
    let (code, out, err) = r.init_with("harness = \"none\"\n", &["--reconfigure", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("(changed from lean) -> [harness] level = \"none\", removes ")
            && out.contains("removes .claude/agents/verifier.md"),
        "{out}"
    );
}

#[test]
fn check_staged_reads_the_harness_files_of_the_index() {
    let r = lean_repo();
    r.commit("init");
    let (code, out) = r.run(&["check", "--staged"]);
    assert_eq!(code, 0, "{out}");
    let file = ".claude/agents/verifier.md";
    let by_hand = r
        .read(file)
        .replacen("<!-- spec-dna harness", "Mine.\n<!-- spec-dna harness", 1);
    r.write(file, &by_hand);
    // The edit is not staged, so the next commit does not hold it.
    let (code, out) = r.run(&["check", "--staged"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD501"), "{out}");
    // The working tree has the edit.
    let (code, out) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("error SD501"), "{out}");
    // Staged, the edit is in the next commit.
    git(&r.dir, &["add", file]);
    let (code, out) = r.run(&["check", "--staged"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("verifier.md") && out.contains("error SD501"),
        "{out}"
    );
    // An untracked harness file does not count either: delete a staged one
    // from the index only.
    git(&r.dir, &["restore", "--staged", file]);
    git(
        &r.dir,
        &["rm", "-q", "--cached", ".claude/agents/Explore.md"],
    );
    let (code, out) = r.run(&["check", "--staged"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("Explore.md:1: error SD504 harness-missing: the generated file is absent"),
        "{out}"
    );
}

#[test]
fn the_upgrade_changes_the_hook_of_0_4_1_and_the_harness_files_together() {
    let r = lean_repo();
    let old = ".claude/agents/verifier.md";
    let old_text = r.read(old);
    r.write(old, &age_marker(&old_text));
    let hook = "repos:\n  - repo: local\n    hooks:\n      - id: spec-dna\n        name: spec-dna check\n        entry: spec-dna check\n        language: system\n        pass_filenames: false\n        always_run: true\n      - id: other\n        name: other\n        entry: spec-dna checkout\n        language: system\n";
    r.write(".pre-commit-config.yaml", hook);
    let (code, out, err) = r.run3(&["init", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("would change .pre-commit-config.yaml (the hook of 0.4.1")
            && out.contains(
                "-        entry: spec-dna check\n+        entry: spec-dna check --staged\n"
            )
            && out.contains("would change .claude/agents/verifier.md ("),
        "{out}"
    );
    let (code, out, err) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("wrote .pre-commit-config.yaml\n")
            && out.contains("wrote .claude/agents/verifier.md\n"),
        "{out}"
    );
    assert_eq!(r.read(old), old_text);
    assert_eq!(
        r.read(".pre-commit-config.yaml"),
        hook.replace(
            "entry: spec-dna check\n",
            "entry: spec-dna check --staged\n"
        )
    );
    // Another run has nothing to do.
    let (code, out, _) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.starts_with("spec-dna init: everything is up to date\n"),
        "{out}"
    );
}

#[test]
fn the_skill_lists_the_project_types_and_check_accepts_it_with_the_harness() {
    let r = Repo::empty();
    let (code, out, err) = r.init_with("graph = \"small\"\nharness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let skill = r.read(".claude/skills/spec-dna/SKILL.md");
    assert!(
        skill.contains("Types of this project: product, system, terms, roadmap, questions, rule, requirements, decision, incident, intent, spec, plan."),
        "{skill}"
    );
    let (code, out) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD50"), "{out}");
    // Another `init` keeps the skill and the harness.
    r.commit("init");
    let (code, out, _) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.starts_with("spec-dna init: everything is up to date\n"),
        "{out}"
    );
}

#[test]
fn text_after_the_marker_of_the_claude_line_is_a_hand_edit() {
    let r = lean_repo();
    r.commit("init");
    let before = r.read("CLAUDE.md");
    let at = before.find("<!-- spec-dna harness v").unwrap();
    let close = at + before[at..].find(" -->").unwrap() + " -->".len();
    let edited = format!("{} tail{}", &before[..close], &before[close..]);
    r.write("CLAUDE.md", &edited);
    let (code, out) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("error SD501") && out.contains("delete the line and run `spec-dna init`"),
        "{out}"
    );
    assert!(!out.contains("SD504"), "{out}");
    for args in [&["init", "--dry-run"][..], &["init"][..]] {
        let (code, out, err) = r.run3(args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        assert!(out.contains("kept CLAUDE.md:"), "{args:?}: {out}");
    }
    // The line stays as it is, and no second line appears.
    assert_eq!(r.read("CLAUDE.md"), edited);
}

#[test]
fn a_second_model_team_line_is_reported_and_init_keeps_one() {
    let r = lean_repo();
    r.commit("init");
    let one = r.read("CLAUDE.md");
    let line = one
        .lines()
        .find(|l| l.contains("<!-- spec-dna harness v"))
        .unwrap()
        .to_string();
    r.write("CLAUDE.md", &format!("{one}\n{line}\n"));
    let (code, out) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("error SD502") && out.contains("delete this line"),
        "{out}"
    );
    let (code, out, err) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("CLAUDE.md");
    assert_eq!(text.matches("<!-- spec-dna harness v").count(), 1, "{text}");
    let (code, out) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn the_fix_texts_of_sd501_and_sd505_say_to_delete_and_name_the_types() {
    let r = lean_repo();
    r.commit("init");
    let file = ".claude/agents/verifier.md";
    r.write(file, &format!("{}extra\n", r.read(file)));
    r.write(".claude/settings.json", "{\"model\": ");
    let (code, out) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("SD501 fix: Run `spec-dna init` to regenerate the adapter. For a harness file or the model-team line, delete it first. Put your own text outside of the generated text. If the configuration does not generate the file, delete the file, or delete its marker line to keep it as a file of the project.\n"),
        "{out}"
    );
    assert!(
        out.contains("SD505 fix: Make .claude/settings.json valid JSON, with the value types that the message names. spec-dna cannot check the harness settings in a file that it cannot read.\n"),
        "{out}"
    );
}

#[test]
fn the_upgrade_from_0_4_1_is_not_a_configuration_change_with_other_files() {
    for hook_file in [".pre-commit-config.yaml", ".husky/pre-commit"] {
        let r = lean_repo();
        let old_hook = if hook_file == ".husky/pre-commit" {
            "#!/bin/sh\nspec-dna check\n"
        } else {
            "repos:\n  - repo: local\n    hooks:\n      - id: spec-dna\n        name: spec-dna check\n        entry: spec-dna check\n        language: system\n        pass_filenames: false\n        always_run: true\n"
        };
        r.write(hook_file, old_hook);
        // The state of 0.4.1: the old pin, a configuration that 0.4.1 read
        // (`check` plans such a base with the code of `upgrade`), and the old
        // hook line.
        let toml = r.read("spec-dna.toml");
        r.write(
            "spec-dna.toml",
            "spec-dna = \"0.4.1\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"spec\"\n",
        );
        r.commit("0.4.1");
        // The upgrade: set the pin, run `init`.
        r.write("spec-dna.toml", &toml);
        let (code, out, err) = r.run3(&["init"]);
        assert_eq!(code, 0, "{hook_file}: {out}{err}");
        assert!(
            r.read(hook_file).contains("spec-dna check --staged"),
            "{hook_file}: {}",
            r.read(hook_file)
        );
        for args in [&["check"][..], &["check", "--base", "HEAD"][..]] {
            let (code, out) = r.run(args);
            assert!(!out.contains("SD503"), "{hook_file} {args:?}: {out}");
            assert_eq!(code, 0, "{hook_file} {args:?}: {out}");
        }
        git(&r.dir, &["add", "-A"]);
        let (code, out) = r.run(&["check", "--staged"]);
        assert!(!out.contains("SD503"), "{hook_file}: {out}");
        assert_eq!(code, 0, "{hook_file}: {out}");
    }
}

#[test]
fn a_hook_line_that_init_upgrades_is_not_a_configuration_change_with_other_files() {
    // The base pins the version of the binary, so SD503 applies (D156): only
    // the hook files that `init` writes with the configuration do not count.
    for hook_file in [".pre-commit-config.yaml", ".husky/pre-commit"] {
        let r = lean_repo();
        let old_hook = if hook_file == ".husky/pre-commit" {
            "#!/bin/sh\nspec-dna check\n"
        } else {
            "repos:\n  - repo: local\n    hooks:\n      - id: spec-dna\n        name: spec-dna check\n        entry: spec-dna check\n        language: system\n        pass_filenames: false\n        always_run: true\n"
        };
        r.write(hook_file, old_hook);
        r.commit("base");
        let toml = r.read("spec-dna.toml");
        r.write("spec-dna.toml", &format!("{toml}\n# A comment.\n"));
        let (code, out, err) = r.run3(&["init"]);
        assert_eq!(code, 0, "{hook_file}: {out}{err}");
        assert!(
            r.read(hook_file).contains("spec-dna check --staged"),
            "{hook_file}: {}",
            r.read(hook_file)
        );
        let (code, out) = r.run(&["check", "--base", "HEAD"]);
        assert!(!out.contains("SD503"), "{hook_file}: {out}");
        assert_eq!(code, 0, "{hook_file}: {out}");
        // A document in the same change gives SD503, so the test has teeth.
        r.write("docs/extra.md", "# Extra\n\nA text.\n");
        git(&r.dir, &["add", "-A"]);
        let (code, out) = r.run(&["check", "--base", "HEAD"]);
        assert!(out.contains("SD503"), "{hook_file}: {out}");
        assert_eq!(code, 1, "{hook_file}: {out}");
    }
}

#[test]
fn an_effort_word_without_a_digit_must_be_an_effort_and_a_cloud_id_stays_a_model() {
    let r = Repo::empty();
    for word in [
        "verifier=opus:x-high",
        "verifier=opus:xhigh-",
        "verifier=opus:Ultra",
    ] {
        let (code, out, err) = r.init_with(&format!("harness-models = [\"{word}\"]\n"), &[]);
        assert_eq!(code, 2, "{word}: {out}{err}");
        assert!(err.contains("unknown effort"), "{word}: {err}");
    }
    let (code, out, err) = r.init_with(
        "harness-models = [\"verifier=anthropic.claude-opus-4-v1:0\"]\n",
        &[],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.read("spec-dna.toml")
            .contains("claude-code = \"anthropic.claude-opus-4-v1:0\""),
        "{}",
        r.read("spec-dna.toml")
    );
}

#[test]
fn the_haiku_rule_of_the_advisor_ignores_case() {
    let r = Repo::empty();
    for word in ["advisor=HAIKU", "advisor=Claude-Haiku-4-5"] {
        let (code, out, err) = r.init_with(&format!("harness-models = [\"{word}\"]\n"), &[]);
        assert_eq!(code, 2, "{word}: {out}{err}");
        assert!(err.contains("cannot be haiku"), "{word}: {err}");
    }
}

#[test]
fn a_deny_rule_for_a_whole_tool_counts_as_a_deny_of_the_tool() {
    let r = Repo::empty();
    for deny in ["[\"Read(*)\", \"Bash(*)\"]", "[\"Read(**)\", \"Bash\"]"] {
        let (code, out, err) = r.init_with(&format!("harness-deny = {deny}\n{ADVISOR}"), &[]);
        assert_eq!(code, 2, "{deny}: {out}{err}");
        assert!(err.contains("fallback-advisor"), "{deny}: {err}");
    }
    // A rule for a part of a tool leaves the tool.
    let r = Repo::empty();
    let (code, out, err) = r.init_with("harness-deny = [\"Bash(rm:*)\", \"WebFetch(x)\"]\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    // A whole-tool rule is removed from the tools of an agent, like a plain deny.
    let r = Repo::empty();
    let (code, out, err) = r.init_with("harness-deny = [\"WebFetch(*)\"]\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let t = r.read(".claude/agents/Explore.md");
    let tools = t.lines().find(|l| l.starts_with("tools:")).unwrap();
    assert!(
        tools.contains("WebSearch") && !tools.contains("WebFetch"),
        "{tools}"
    );
}

#[test]
fn a_detected_orchestrator_model_leaves_out_its_efforts_entry() {
    let r = Repo::empty();
    r.write(".claude/settings.json", "{\"model\": \"sonnet\"}\n");
    r.commit("start");
    let (code, out, err) = r.run3(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert!(!cfg.contains("sonnet = \"high\""), "{cfg}");
    assert!(
        cfg.contains("orchestrator = { claude-code = \"sonnet\""),
        "{cfg}"
    );
    let (code, out) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
}

// The key `protect-approvals` and its hook entry (owner review of 0.7.0, item 2)

/// The command of the entry that the harness writes for the hook.
const APPROVALS_COMMAND: &str =
    "spec-dna hook protect-approvals --intent 'docs/intent' 2>/dev/null || true";

#[test]
fn strict_init_writes_protect_approvals_and_the_hook_entry() {
    let r = Repo::empty();
    let (code, out, err) = r.init_with("profile = \"strict\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert!(cfg.contains("\nprotect-approvals = true\n"), "{cfg}");
    let settings = r.read(".claude/settings.json");
    assert!(
        settings.contains(&format!("\"command\": \"{APPROVALS_COMMAND}\"")),
        "{settings}"
    );
    assert!(settings.contains("\"matcher\": \"Bash\""), "{settings}");
    let golden = format!(
        "{}/tests/golden/harness/settings-strict.json",
        env!("CARGO_MANIFEST_DIR")
    );
    assert_eq!(settings, fs::read_to_string(golden).unwrap());
    assert!(
        out.contains("spec-dna 0.8.2 or later on PATH for the hooks"),
        "{out}"
    );
    // `check` finds the file that `init` wrote clean: no SD501 and no SD502.
    r.commit("adopt");
    let (code, out) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD501") && !out.contains("SD502"), "{out}");
    assert_eq!(code, 0, "{out}");
    // A second `init` has nothing to write.
    let (code, out, err) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("everything is up to date"), "{out}");
}

#[test]
fn standard_init_writes_no_approval_hook() {
    let r = Repo::empty();
    let (code, out, err) = r.init_with("profile = \"standard\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.read("spec-dna.toml").contains("protect-approvals"));
    let settings = r.read(".claude/settings.json");
    assert!(!settings.contains("protect-approvals"), "{settings}");
    // The positive control: the key, set by hand, writes the entry.
    let cfg = r
        .read("spec-dna.toml")
        .replace("\nreview-md = ", "\nprotect-approvals = true\nreview-md = ");
    assert!(cfg.contains("protect-approvals = true"), "{cfg}");
    r.write("spec-dna.toml", &cfg);
    r.commit("adopt");
    let (code, out, err) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.read(".claude/settings.json").contains(APPROVALS_COMMAND));
}

#[test]
fn reconfigure_keeps_the_key_of_the_file() {
    let r = Repo::empty();
    let (code, out, err) = r.init_with("profile = \"strict\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("adopt");
    // Back to `standard`: the file has the key, so it keeps it.
    let (code, out, err) = r.init_with("profile = \"standard\"\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.read("spec-dna.toml")
            .contains("\nprotect-approvals = true\n")
    );
    // A file with the key `false` stays `false` when the profile is `strict`.
    let r = Repo::empty();
    let (code, out, err) = r.init_with("profile = \"standard\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml").replace(
        "\nreview-md = ",
        "\nprotect-approvals = false\nreview-md = ",
    );
    r.write("spec-dna.toml", &cfg);
    r.commit("adopt");
    let (code, out, err) = r.init_with("profile = \"strict\"\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert!(cfg.contains("\nprotect-approvals = false\n"), "{cfg}");
    assert!(
        !r.read(".claude/settings.json")
            .contains("protect-approvals")
    );
}

// The keys `subagent-card` and `fix-limit` and their hook entries (harness
// additions of 0.8.1, items 18 and 19)

/// A level `lean` configuration with the 3 hooks on.
const ADDITIONS: &str = "[harness]\nlevel = \"lean\"\nsubagent-card = true\nfix-limit = 3\n";

const NEW_HOOKS: [&str; 3] = [
    "spec-dna hook subagent-card",
    "spec-dna hook return-state",
    "spec-dna hook fix-limit",
];

#[test]
fn the_keys_of_the_report_hooks_write_the_4_entries() {
    let r = Repo::with_harness(ADDITIONS);
    let (code, out, err) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    let golden = format!(
        "{}/tests/golden/harness/settings-additions.json",
        env!("CARGO_MANIFEST_DIR")
    );
    assert_eq!(
        r.read(".claude/settings.json"),
        fs::read_to_string(golden).unwrap()
    );
    assert!(
        out.contains("spec-dna 0.8.1 or later on PATH for the hooks"),
        "{out}"
    );
    r.commit("adopt");
    // `check` finds no harness finding in the files that `init` wrote.
    let (_, out) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD50"), "{out}");
    // A second `init` has nothing to write.
    let (code, out, err) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("everything is up to date"), "{out}");
    // One key alone writes its own entries only.
    for (keys, on) in [
        ("subagent-card = true\n", [true, true, false]),
        ("fix-limit = 5\n", [false, false, true]),
    ] {
        let r = Repo::with_harness(&format!("[harness]\nlevel = \"lean\"\n{keys}"));
        let (code, out, err) = r.run3(&["init"]);
        assert_eq!(code, 0, "{keys}: {out}{err}");
        assert!(
            out.contains("spec-dna 0.8.1 or later on PATH for the hooks"),
            "{keys}: {out}"
        );
        let settings = r.read(".claude/settings.json");
        for (hook, on) in NEW_HOOKS.iter().zip(on) {
            assert_eq!(settings.contains(hook), on, "{keys}: {hook}\n{settings}");
        }
    }
}

#[test]
fn reconfigure_removes_the_entries_of_a_report_hook_that_is_off() {
    let r = Repo::with_harness(ADDITIONS);
    let (code, out, err) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    // The positive control.
    for hook in NEW_HOOKS {
        assert!(r.read(".claude/settings.json").contains(hook), "{hook}");
    }
    r.commit("adopt");
    let cfg = r
        .read("spec-dna.toml")
        .replace("subagent-card = true", "subagent-card = false")
        .replace("fix-limit = 3", "fix-limit = 0");
    r.write("spec-dna.toml", &cfg);
    r.commit("off");
    let (code, out, err) = r.run3(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let settings = r.read(".claude/settings.json");
    for hook in NEW_HOOKS {
        assert!(!settings.contains(hook), "{hook}\n{settings}");
    }
    assert!(
        settings.contains("spec-dna hook context-meter"),
        "{settings}"
    );
    let cfg = r.read("spec-dna.toml");
    assert!(
        cfg.contains("\nsubagent-card = false\nfix-limit = 0\n"),
        "{cfg}"
    );
    r.commit("reconfigure");
    let (_, out) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD50"), "{out}");
}

/// Guard: a configuration with no key writes no entry of the 3 hooks.
#[test]
fn a_configuration_with_no_key_writes_no_report_hook() {
    let r = Repo::with_harness("[harness]\nlevel = \"lean\"\n");
    let (code, out, err) = r.run3(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    let settings = r.read(".claude/settings.json");
    for gone in ["SubagentStart", "SubagentStop", "PostToolUseFailure"]
        .into_iter()
        .chain(NEW_HOOKS)
    {
        assert!(!settings.contains(gone), "{gone}\n{settings}");
    }
    assert!(
        out.contains("spec-dna 0.5.0 or later on PATH for the hooks"),
        "{out}"
    );
}

#[test]
fn protect_approvals_must_be_a_boolean() {
    let r = Repo::with_harness("[harness]\nlevel = \"lean\"\nprotect-approvals = \"yes\"\n");
    let (code, out, err) = r.run3(&["check"]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(
        err.contains("`harness.protect-approvals` must be true or false"),
        "{err}"
    );
}
