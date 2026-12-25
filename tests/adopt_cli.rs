//! Tests of `spec-dna adopt` (ADR 0045, "The command" and "Step 1"), of
//! `SD907` and of the candidate list that `init` prints. The fixtures use
//! example names only.

mod common;

use common::*;

const PRIME: &str =
    "# Prime\n\n## Steps\n\nOpen the inlet, then start the pump. See [flush](flush.md).\n";
const FLUSH: &str = "# Flush\n\n## Steps\n\nOpen the outlet. See [prime](prime.md#steps).\n";
const GLOSSARY: &str =
    "# Glossary\n\nA valve closes a pipe. See [prime](../procedures/prime.md).\n";
const PUMP_KIND: &str = "# Pump architecture\n\n## Decision Outcome\n\nUse a diaphragm pump, as [prime](../procedures/prime.md#steps) says.\n";
const AGENTS: &str = "# Agents\n\nRead [the prime steps](docs/procedures/prime.md) before a task.\nThe words are in `docs/notes/glossary.md`.\n";

fn config(profile: &str, extra: &str) -> String {
    let policy = if profile == "lite" {
        "two-class"
    } else {
        "three-class"
    };
    format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"{policy}\"\n\n[rules]\nSD608 = \"off\"\n{extra}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
    )
}

fn doc(front: &str, body: &str) -> String {
    format!("---\n{front}\n---\n{body}")
}

/// A committed project: 2 procedures, a glossary with no status that is a
/// research document, and an accepted decision. `AGENTS.md` names 2 of them.
fn project(profile: &str, extra: &str, more: &[(&str, &str)]) -> Repo {
    let r = Repo::with_config(&config(profile, extra));
    r.write("AGENTS.md", AGENTS);
    r.write("docs/procedures/prime.md", &doc("status: active", PRIME));
    r.write("docs/procedures/flush.md", &doc("status: active", FLUSH));
    r.write("docs/notes/glossary.md", &doc("type: research", GLOSSARY));
    r.write(
        "docs/decisions/pump-kind.md",
        &doc("status: accepted", PUMP_KIND),
    );
    for (path, text) in more {
        r.write(path, text);
    }
    r.commit("base");
    r
}

const ANSWERS: &str = "[types]\n\"docs/procedures/prime.md\" = \"rule\"\n\"notes/glossary\" = \"terms\"\n\"procedures/flush\" = \"keep\"\n";

/// Writes an answers file outside the tree, so the tree stays clean.
fn answers(r: &Repo, text: &str) -> String {
    let path = r.dir.join(".git/answers.toml");
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

fn adopt(r: &Repo, args: &[&str]) -> (i32, String, String) {
    let mut all = vec!["adopt"];
    all.extend(args);
    r.run(&all)
}

fn adopt_with(r: &Repo, text: &str) -> String {
    let file = answers(r, text);
    let (code, out, err) = adopt(r, &["--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    out
}

/// A run whose plan does not pass: exit code 1, and nothing is written.
fn adopt_fails(r: &Repo, text: &str) -> String {
    let file = answers(r, text);
    let before = head(r);
    let mut shown = Vec::new();
    for args in [
        vec!["--dry-run", "--answers", &file],
        vec!["--answers", &file],
    ] {
        let (code, out, err) = adopt(r, &args);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
        assert!(out.contains("nothing was written"), "{out}");
        assert!(
            out.contains("\"keep\"") || out.contains("hold = false"),
            "{out}"
        );
        assert!(!out.contains("Changes:"), "{out}");
        assert_eq!(status(r), "", "{out}");
        assert_eq!(head(r), before);
        // The lines from `Cannot apply` to the state of the corpus.
        shown.push(
            out.lines()
                .skip_while(|l| !l.starts_with("Cannot apply:"))
                .take_while(|l| !l.starts_with("stats --order"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
    // A dry run shows the same result.
    assert_eq!(shown[0], shown[1]);
    shown.remove(0)
}

fn status(r: &Repo) -> String {
    r.git_out(&["status", "--porcelain"])
}

fn head(r: &Repo) -> String {
    r.git_out(&["rev-parse", "HEAD"])
}

fn exists(r: &Repo, path: &str) -> bool {
    r.dir.join(path).exists()
}

fn check_all(r: &Repo) -> String {
    let (_, out, err) = r.run(&["check", "--all"]);
    format!("{out}{err}")
}

fn assert_no_error(r: &Repo) {
    let out = check_all(r);
    assert!(!out.contains(": error "), "{out}");
}

/// The lines of the entry of a document in the list of candidates.
fn entry(out: &str, path: &str) -> String {
    let mut lines = out
        .lines()
        .skip_while(|l| !l.starts_with(&format!("  {path} (")));
    let first = lines
        .next()
        .unwrap_or_else(|| panic!("no entry of {path}: {out}"));
    let more: Vec<&str> = lines.take_while(|l| l.starts_with("    ")).collect();
    format!("{first}\n{}", more.join("\n"))
}

#[test]
fn a_dry_run_lists_each_candidate_with_its_signals_and_writes_nothing() {
    let r = project("standard", "", &[]);
    let before = head(&r);
    let (code, out, err) = adopt(&r, &["--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    let prime = entry(&out, "docs/procedures/prime.md");
    assert!(
        prime.contains("(procedures/prime): procedure, active, "),
        "{prime}"
    );
    assert!(prime.contains("characters"), "{prime}");
    assert!(prime.contains("signals: named by AGENTS.md"), "{prime}");
    assert!(
        prime.contains("offers: rule, requirements, interface"),
        "{prime}"
    );
    let glossary = entry(&out, "docs/notes/glossary.md");
    assert!(
        glossary.contains("signals: named by AGENTS.md; word \"glossary\""),
        "{glossary}"
    );
    assert!(
        glossary.contains("offers: rule, product, system, terms"),
        "{glossary}"
    );
    // An accepted decision keeps its type, and a document with no signal is
    // no candidate.
    assert!(!out.contains("  docs/decisions/pump-kind.md ("), "{out}");
    assert!(!out.contains("  docs/procedures/flush.md ("), "{out}");
    // 2 signals come first.
    let at = |p: &str| out.find(&format!("  {p} (")).unwrap();
    assert!(
        at("docs/notes/glossary.md") < at("docs/procedures/prime.md"),
        "{out}"
    );
    assert!(out.contains("--answers"), "{out}");
    assert!(out.contains("stats --order before:"), "{out}");
    assert!(out.contains("nothing written"), "{out}");
    assert_eq!(status(&r), "");
    assert_eq!(head(&r), before);
}

#[test]
fn a_dry_run_with_answers_prints_the_plan_and_the_state_after() {
    let r = project("standard", "", &[]);
    let file = answers(&r, ANSWERS);
    let (code, out, err) = adopt(&r, &["--dry-run", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("docs/procedures/prime.md -> docs/rules/prime.md: type: procedure -> rule"),
        "{out}"
    );
    assert!(
        out.contains("docs/notes/glossary.md -> docs/terms.md: type: research -> terms"),
        "{out}"
    );
    let after = out.split("stats --order after:").nth(1).unwrap();
    assert!(after.contains("always served: 2 documents"), "{out}");
    assert_eq!(status(&r), "");
    assert!(exists(&r, "docs/procedures/prime.md"));
}

#[test]
fn answers_move_the_documents_and_stage_them_and_make_no_commit() {
    let r = project("standard", "", &[]);
    let before = head(&r);
    let out = adopt_with(&r, ANSWERS);
    assert_eq!(head(&r), before, "no commit");
    assert!(!exists(&r, "docs/procedures/prime.md"));
    assert!(!exists(&r, "docs/notes"), "the empty folder goes");
    let rule = r.read("docs/rules/prime.md");
    assert!(rule.contains("\n## Rules\n"), "{rule}");
    assert!(rule.contains("aliases:\n  - procedures/prime\n"), "{rule}");
    assert!(rule.contains("status: active\n"), "{rule}");
    assert!(rule.contains("[flush](../procedures/flush.md)"), "{rule}");
    let terms = r.read("docs/terms.md");
    assert!(terms.contains("applies-to: [\"**\"]\n"), "{terms}");
    assert!(terms.contains("aliases:\n  - notes/glossary\n"), "{terms}");
    assert!(!terms.contains("type: research"), "{terms}");
    // Each link follows the file, also the link of the locked text.
    assert!(terms.contains("[prime](rules/prime.md)"), "{terms}");
    let decision = r.read("docs/decisions/pump-kind.md");
    assert!(decision.contains("(../rules/prime.md#steps)"), "{decision}");
    assert!(
        r.read("docs/procedures/flush.md")
            .contains("(../rules/prime.md#steps)")
    );
    // `git mv`, and each edit is staged: nothing is left for `git add`.
    let staged = status(&r);
    assert!(
        staged
            .lines()
            .all(|l| !l.starts_with(' ') && !l.starts_with("??")),
        "{staged}"
    );
    assert!(staged.contains("docs/rules/prime.md"), "{staged}");
    // `AGENTS.md` is not edited. `adopt` names the old path.
    assert_eq!(r.read("AGENTS.md"), AGENTS);
    assert!(
        out.contains("AGENTS.md names docs/procedures/prime.md"),
        "{out}"
    );
    let after = out.split("stats --order after:").nth(1).unwrap();
    assert!(after.contains("always served: 2 documents"), "{out}");
    let served = r.run(&["context", "src/pump.rs"]);
    assert!(served.1.contains("rules/prime"), "{served:?}");
    assert!(
        served.1.contains("docs/terms.md") || served.1.contains("terms"),
        "{served:?}"
    );
    r.commit("adopt");
    assert_no_error(&r);
}

#[test]
fn a_second_run_after_the_commit_changes_nothing() {
    let r = project("standard", "", &[]);
    adopt_with(&r, ANSWERS);
    r.commit("adopt");
    let before = head(&r);
    let out = adopt_with(&r, ANSWERS);
    assert!(out.contains("nothing to change"), "{out}");
    assert_eq!(status(&r), "");
    assert_eq!(head(&r), before);
}

#[test]
fn a_tree_that_is_not_clean_stops_with_exit_code_1() {
    let r = project("standard", "", &[]);
    r.write("docs/procedures/new.md", &doc("status: draft", FLUSH));
    let file = answers(&r, ANSWERS);
    for args in [vec!["--dry-run"], vec!["--answers", file.as_str()]] {
        let (code, out, err) = adopt(&r, &args);
        assert_eq!(code, 1, "{out}{err}");
        assert!(err.contains("the working tree is not clean"), "{err}");
    }
    assert!(exists(&r, "docs/procedures/prime.md"));
}

#[test]
fn an_edit_in_a_file_that_git_hides_stops_adopt_before_any_write() {
    // `assume-unchanged` and `skip-worktree` hide an edit from `git status`.
    // The edit is not in a commit, so a write over the file would lose it.
    for flag in ["--assume-unchanged", "--skip-worktree"] {
        let r = project("standard", "", &[]);
        r.git(&["update-index", flag, "docs/procedures/prime.md"]);
        let edited = "# Prime\n\nA local edit that no commit holds.\n";
        r.write("docs/procedures/prime.md", edited);
        assert_eq!(status(&r), "", "git must hide the edit for {flag}");
        let file = answers(&r, ANSWERS);
        for args in [vec!["--dry-run"], vec!["--answers", file.as_str()]] {
            let (code, out, err) = adopt(&r, &args);
            assert_eq!(code, 1, "{flag}: {out}{err}");
            assert!(err.contains("the working tree is not clean"), "{err}");
            assert!(err.contains("docs/procedures/prime.md"), "{err}");
        }
        assert_eq!(r.read("docs/procedures/prime.md"), edited, "{flag}");
    }
}

#[test]
fn a_hidden_file_with_the_committed_text_does_not_stop_adopt() {
    let r = project("standard", "", &[]);
    r.git(&[
        "update-index",
        "--assume-unchanged",
        "docs/procedures/prime.md",
    ]);
    let (code, out, err) = adopt(&r, &["--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_repository_with_no_commit_stops_with_exit_code_1() {
    let r = Repo::with_config(&config("standard", ""));
    let (code, out, err) = adopt(&r, &["--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
}

#[test]
fn no_terminal_and_no_answers_is_a_usage_error() {
    let r = project("standard", "", &[]);
    let (code, out, err) = adopt(&r, &[]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("--answers"), "{err}");
    assert_eq!(status(&r), "");
}

#[test]
fn no_candidate_is_nothing_to_change() {
    // The keys of the budget debt are written already.
    let held = "\n[budgets]\ngrowth = 0\namendment-growth = 4000\n";
    let r = Repo::with_config(&config("standard", held));
    r.write(
        "docs/procedures/flush.md",
        &doc("status: active", "# Flush\n\n## Steps\n\nOpen.\n"),
    );
    r.commit("base");
    let (code, out, err) = adopt(&r, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("nothing to change"), "{out}");
}

#[test]
fn a_wrong_answers_file_is_a_usage_error() {
    let r = project("standard", "", &[]);
    for (text, want) in [
        ("[rules]\n", "`rules`"),
        ("types = 1\n", "types"),
        ("[types]\n\"procedures/prime\" = 1\n", "procedures/prime"),
        ("[types]\n\"procedures/prime\" = \"memo\"\n", "memo"),
        (
            "[types]\n\"procedures/nothing\" = \"rule\"\n",
            "procedures/nothing",
        ),
        // A document in force gets the directions of its table only.
        (
            "[types]\n\"procedures/prime\" = \"terms\"\n",
            "rule, requirements, interface",
        ),
        // An accepted decision keeps its type.
        ("[types]\n\"decisions/pump-kind\" = \"rule\"\n", "pump-kind"),
        (
            "[types]\n\"procedures/prime\" = \"rule\"\n\"docs/procedures/prime.md\" = \"keep\"\n",
            "twice",
        ),
        ("[types\n", "answers"),
    ] {
        let file = answers(&r, text);
        let (code, out, err) = adopt(&r, &["--answers", &file]);
        assert_eq!(code, 2, "{text}: {out}{err}");
        assert!(err.contains(want), "{text}: {err}");
        assert_eq!(status(&r), "", "{text}");
    }
    let (code, _, err) = adopt(&r, &["--answers", "no-such-file.toml"]);
    assert_eq!(code, 2, "{err}");
    // `--json` asks no question, so it needs the answers or a dry run.
    let (code, _, err) = adopt(&r, &["--json"]);
    assert_eq!(code, 2, "{err}");
    let (code, _, err) = adopt(&r, &["docs", "--dry-run"]);
    assert_eq!(code, 2, "{err}");
}

#[test]
fn no_project_and_a_wrong_pin_are_configuration_errors() {
    let r = Repo::new();
    r.write("docs/a.md", "# A\n");
    r.commit("base");
    let (code, out, err) = adopt(&r, &["--dry-run"]);
    assert_eq!(code, 3, "{out}{err}");

    let r = project("standard", "", &[]);
    let text = r.read("spec-dna.toml").replace(VERSION, "0.1.0");
    r.write("spec-dna.toml", &text);
    r.commit("old pin");
    let (code, out, err) = adopt(&r, &["--dry-run"]);
    assert_eq!(code, 3, "{out}{err}");
}

#[test]
fn a_write_error_is_exit_code_4() {
    let r = project("standard", "", &[]);
    let file = answers(&r, ANSWERS);
    std::fs::write(r.dir.join(".git/index.lock"), "").unwrap();
    let (code, out, err) = adopt(&r, &["--answers", &file]);
    assert_eq!(code, 4, "{out}{err}");
}

#[test]
fn a_document_that_is_no_candidate_can_be_named_in_the_answers() {
    let r = project("standard", "", &[]);
    adopt_with(&r, "[types]\n\"procedures/flush\" = \"rule\"\n");
    assert!(exists(&r, "docs/rules/flush.md"));
}

#[test]
fn one_change_that_fails_stops_the_whole_plan() {
    let cfg = "profile = \"strict\"\n\n[change]\npolicy = \"three-class\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";
    let r = Repo::with_config(cfg);
    r.write(
        "docs/invariants.md",
        &doc(
            "type: procedure\nstatus: active",
            "# Invariants\n\n## Steps\n\n- **shut**: Each valve SHALL shut on a power loss.\n",
        ),
    );
    r.write(
        "docs/architecture.md",
        &doc("type: research", "# Architecture\n\nA pump and a tank.\n"),
    );
    r.commit("base");
    let answers_text =
        "[types]\n\"docs/invariants.md\" = \"rule\"\n\"docs/architecture.md\" = \"system\"\n";
    let failed = adopt_fails(&r, answers_text);
    assert!(failed.contains("docs/invariants.md: "), "{failed}");
    assert!(failed.contains("SD608"), "{failed}");
    assert!(!failed.contains("architecture"), "{failed}");

    let out = adopt_with(&r, &answers_text.replace("\"rule\"", "\"keep\""));
    assert!(out.contains("docs/system.md"), "{out}");
    assert!(exists(&r, "docs/invariants.md"));
}

#[test]
fn a_document_not_in_force_over_the_budget_must_be_split_first() {
    let long = format!("# Principles\n\n{}\n", "Keep the pipe dry. ".repeat(1_500));
    let mid = format!(
        "# Glossary rules\n\n## Steps\n\n{}\n",
        "Keep the pipe dry. ".repeat(400)
    );
    let r = Repo::with_config(&config("standard", ""));
    r.write("docs/notes/principles.md", &doc("type: research", &long));
    r.write("docs/procedures/words.md", &doc("status: draft", &mid));
    r.commit("base");
    let (code, out, err) = adopt(&r, &["--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    let principles = entry(&out, "docs/notes/principles.md");
    assert!(principles.contains("offers: none"), "{principles}");
    assert!(principles.contains("split it first"), "{principles}");
    // A draft of 7,600 characters is over the budget of a rule only.
    let words = entry(&out, "docs/procedures/words.md");
    assert!(words.contains("offers: product, system, terms"), "{words}");
    let failed = adopt_fails(&r, "[types]\n\"procedures/words\" = \"rule\"\n");
    assert!(failed.contains("split it first"), "{failed}");
}

#[test]
fn a_document_in_force_over_the_budget_of_a_rule_becomes_debt() {
    let long = format!(
        "# Valve rules\n\n## Steps\n\n{}\n",
        "Keep the pipe dry. ".repeat(400)
    );
    let r = Repo::with_config(&config("standard", ""));
    r.write("docs/procedures/valve.md", &doc("status: active", &long));
    r.commit("base");
    adopt_with(&r, "[types]\n\"procedures/valve\" = \"rule\"\n");
    r.commit("adopt");
    let out = check_all(&r);
    assert!(out.contains("SD704"), "{out}");
    assert!(!out.contains(": error "), "{out}");
}

#[test]
fn a_top_file_that_exists_is_not_offered_and_one_top_type_has_one_document() {
    let terms = doc(
        "applies-to: [\"**\"]",
        "# Terms\n\nA valve closes a pipe.\n",
    );
    let r = project("standard", "", &[("docs/terms.md", &terms)]);
    let (_, out, _) = adopt(&r, &["--dry-run"]);
    let glossary = entry(&out, "docs/notes/glossary.md");
    assert!(
        glossary.contains("offers: rule, product, system\n")
            || glossary.ends_with("offers: rule, product, system"),
        "{glossary}"
    );
    // A served top file is no candidate.
    assert!(!out.contains("  docs/terms.md ("), "{out}");

    let r = project(
        "standard",
        "",
        &[(
            "docs/notes/words.md",
            "---\ntype: research\n---\n# Words\n\nText.\n",
        )],
    );
    let answers_text = "[types]\n\"notes/glossary\" = \"terms\"\n\"notes/words\" = \"terms\"\n";
    let failed = adopt_fails(&r, answers_text);
    assert!(failed.contains("docs/notes/words.md: "), "{failed}");
    assert!(!failed.contains("docs/notes/glossary.md: "), "{failed}");
}

#[test]
fn a_top_file_without_applies_to_gets_it() {
    let r = Repo::with_config(&config("standard", ""));
    r.write("docs/terms.md", "# Terms\n\nA valve closes a pipe.\n");
    r.commit("base");
    let (_, out, _) = adopt(&r, &["--dry-run"]);
    assert!(
        entry(&out, "docs/terms.md").contains("offers: terms"),
        "{out}"
    );
    adopt_with(&r, "[types]\n\"terms\" = \"terms\"\n");
    assert!(r.read("docs/terms.md").contains("applies-to: [\"**\"]"));
    r.commit("adopt");
    let out = adopt_with(&r, "[types]\n\"terms\" = \"terms\"\n");
    assert!(out.contains("nothing to change"), "{out}");
}

#[test]
fn the_word_list_of_the_language_applies() {
    let cfg = format!("language = \"de\"\n{}", config("standard", ""));
    let r = Repo::with_config(&cfg);
    r.write(
        "docs/notes/grundsätze.md",
        "---\ntype: research\n---\n# Ventile\n\nText.\n",
    );
    r.write(
        "docs/notes/invariants.md",
        "---\ntype: research\n---\n# Pipes\n\nText.\n",
    );
    r.write(
        "docs/notes/правила.md",
        "---\ntype: research\n---\n# Pumps\n\nText.\n",
    );
    r.commit("base");
    let (_, out, _) = adopt(&r, &["--dry-run"]);
    assert!(out.contains("word \"grundsätze\""), "{out}");
    assert!(out.contains("word \"invariants\""), "{out}");
    // The list of another language does not apply. The `no budget` line of
    // `stats --order` names each research document, so only the candidates
    // are read.
    let candidates = out.split("stats --order").next().unwrap();
    assert!(!candidates.contains("правила"), "{out}");
}

// SD907 ----------------------------------------------------------------------

/// `n` procedures, and the documents of `more`.
fn many(profile: &str, n: usize, more: &[(&str, &str)]) -> Repo {
    let r = Repo::with_config(&config(profile, ""));
    for i in 0..n {
        r.write(
            &format!("docs/procedures/step-{i}.md"),
            &doc("status: active", "# Step\n\n## Steps\n\nOpen.\n"),
        );
    }
    for (path, text) in more {
        r.write(path, text);
    }
    r.commit("base");
    r
}

fn sd907(r: &Repo) -> Vec<String> {
    check_all(r)
        .lines()
        .filter(|l| l.contains(" SD907 "))
        .map(str::to_string)
        .collect()
}

#[test]
fn sd907_reports_a_project_of_30_documents_with_no_document_always_served() {
    for profile in ["standard", "strict"] {
        let found = sd907(&many(profile, 30, &[]));
        assert_eq!(found.len(), 1, "{profile}: {found:?}");
        assert!(
            found[0].starts_with("spec-dna.toml:1: warning SD907 "),
            "{found:?}"
        );
        assert!(found[0].contains("spec-dna adopt"), "{found:?}");
        assert!(sd907(&many(profile, 29, &[])).is_empty(), "{profile}");
    }
    assert!(sd907(&many("lite", 30, &[])).is_empty());
}

#[test]
fn sd907_counts_the_documents_of_the_first_tier_of_context() {
    let rule =
        "---\nstatus: active\n---\n# Valve\n\n## Rules\n\n- **shut**: Each valve SHALL shut.\n";
    assert!(sd907(&many("standard", 30, &[("docs/rules/valve.md", rule)])).is_empty());
    let narrow = "---\nstatus: active\napplies-to: [\"src/**\"]\n---\n# Valve\n\n## Rules\n\n- **shut**: Each valve SHALL shut.\n";
    assert_eq!(
        sd907(&many("standard", 30, &[("docs/rules/valve.md", narrow)])).len(),
        1
    );
    let top = "# Terms\n\nA valve closes a pipe.\n";
    assert_eq!(
        sd907(&many("standard", 30, &[("docs/terms.md", top)])).len(),
        1
    );
    let served = "---\napplies-to: [\"**\"]\n---\n# Terms\n\nA valve closes a pipe.\n";
    assert!(sd907(&many("standard", 30, &[("docs/terms.md", served)])).is_empty());
}

#[test]
fn sd907_does_not_count_a_rule_of_an_on_request_layer() {
    let rule =
        "---\nstatus: active\n---\n# Valve\n\n## Rules\n\n- **shut**: Each valve SHALL shut.\n";
    let cfg = format!(
        "{}\n[layers.rules]\ncontext = \"on-request\"\n",
        config("standard", "")
    );
    let r = many("standard", 30, &[("docs/rules/valve.md", rule)]);
    r.write("spec-dna.toml", &format!("spec-dna = \"{VERSION}\"\n{cfg}"));
    r.commit("on request");
    assert_eq!(sd907(&r).len(), 1, "{}", check_all(&r));
}

// init ------------------------------------------------------------------------

/// A project with no `spec-dna.toml`: `n` notes, a procedure that `AGENTS.md`
/// names, and the folder of a rule word.
fn fresh(n: usize) -> Repo {
    let r = Repo::new();
    r.write(
        "AGENTS.md",
        "# Agents\n\nRead `docs/procedures/prime.md`.\n",
    );
    r.write("docs/procedures/prime.md", PRIME);
    r.write("docs/procedures/flush.md", FLUSH);
    r.write("docs/invariants.md", "# Invariants\n\nText.\n");
    r.write("docs/notes/principles.md", "# Principles\n\nText.\n");
    for i in 0..n.saturating_sub(4) {
        r.write(&format!("docs/notes/note-{i}.md"), "# Note\n\nText.\n");
    }
    r.commit("base");
    r
}

#[test]
fn init_prints_the_candidates_from_30_documents_and_edits_no_document() {
    let r = fresh(30);
    let (code, out, err) = r.run(&["init", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("Candidates for binding rules and top files"),
        "{out}"
    );
    assert!(out.contains("docs/procedures/prime.md"), "{out}");
    assert!(out.contains("docs/invariants.md"), "{out}");
    assert!(out.contains("spec-dna adopt"), "{out}");
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("Candidates for binding rules and top files"),
        "{out}"
    );
    assert_eq!(r.git_out(&["status", "--porcelain", "--", "docs"]), "");
}

#[test]
fn init_prints_no_list_below_30_documents() {
    // The default graph keeps each folder, so the count is the reason.
    for (n, listed) in [(29, false), (30, true)] {
        let r = fresh(n);
        let file = answers(&r, "graph = \"default\"\n");
        let (code, out, err) = r.run(&["init", "--dry-run", "--answers", &file]);
        assert_eq!(code, 0, "{out}{err}");
        assert_eq!(
            out.contains("Candidates for binding rules"),
            listed,
            "{n}: {out}"
        );
        assert_eq!(out.contains("spec-dna adopt"), listed, "{n}: {out}");
    }
}

#[test]
fn init_json_lists_the_candidates_from_30_documents() {
    let r = fresh(30);
    let (code, out, err) = r.run(&["init", "--dry-run", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("\"candidates\":["), "{out}");
    assert!(out.contains("\"path\":\"docs/invariants.md\""), "{out}");
    let (_, out, _) = fresh(29).run(&["init", "--dry-run", "--json"]);
    assert!(!out.contains("\"candidates\""), "{out}");
}

/// The real flow: `init`, a commit, then `adopt` on the tree that `init` set
/// up.
#[test]
fn adopt_runs_on_the_project_that_init_set_up() {
    let r = fresh(30);
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("init");
    assert_eq!(sd907(&r).len(), 1, "{}", check_all(&r));
    let (code, out, err) = adopt(&r, &["--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("docs/invariants.md ("), "{out}");
    // `init` gives the folder `notes` a root of one type. Its documents can
    // move into the mixed root.
    let principles = entry(&out, "docs/notes/principles.md");
    assert!(
        principles.contains("offers: rule, product, system, terms"),
        "{principles}"
    );
    let out = adopt_with(&r, "[types]\n\"docs/invariants.md\" = \"rule\"\n");
    // The place of the file gave no type, so it stays, as with `mv --type`.
    assert!(
        r.read("docs/invariants.md").contains("type: rule\n"),
        "{out}"
    );
    r.commit("adopt");
    assert!(sd907(&r).is_empty(), "{}", check_all(&r));
}

// Roots of one type -------------------------------------------------------

/// 1 mixed root and 2 roots of one type, with a file of the same name in both.
fn single_roots() -> Repo {
    let cfg = "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\n\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[[roots]]\npath = \"docs/procedures\"\ntype = \"procedure\"\nstatus = \"active\"\nstatus-map = { live = \"active\" }\n\n[[roots]]\npath = \"docs/runbooks\"\ntype = \"procedure\"\nstatus = \"active\"\n";
    let r = Repo::with_config(cfg);
    r.write(
        "docs/procedures/rules.md",
        "---\nstatus: live\n---\n# Field rules\n\n## Steps\n\n- **dry-pipe**: The team SHALL keep the pipe dry.\n",
    );
    r.write(
        "docs/runbooks/rules.md",
        "# Night rules\n\n## Steps\n\nClose the valve. See [field](../procedures/rules.md#steps).\n",
    );
    r.write(
        "docs/runbooks/glossary.md",
        "# Glossary\n\n## Steps\n\n- **closed-valve**: The team SHALL close the valve.\n",
    );
    r.commit("base");
    origin_head(&r.dir, "main");
    r
}

#[test]
fn documents_of_roots_of_one_type_move_into_the_mixed_root() {
    let r = single_roots();
    let (code, out, err) = adopt(&r, &["--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    for path in ["docs/procedures/rules.md", "docs/runbooks/rules.md"] {
        let e = entry(&out, path);
        assert!(e.contains("offers: rule, requirements, interface"), "{e}");
    }
    let answers = "[types]\n\"docs/procedures/rules.md\" = \"rule\"\n\"docs/runbooks/rules.md\" = \"rule\"\n\"docs/runbooks/glossary.md\" = \"rule\"\n";
    // `rules` names 2 documents (SD201). The second move would leave the id
    // with no document, so the plan fails.
    let failed = adopt_fails(&r, answers);
    assert!(failed.contains("docs/runbooks/rules.md: "), "{failed}");
    assert!(
        failed.contains("the id `rules` names 2 documents"),
        "{failed}"
    );
    assert!(!failed.contains("docs/procedures/rules.md: "), "{failed}");
    let first = answers.replace(
        "\"docs/runbooks/rules.md\" = \"rule\"",
        "\"docs/runbooks/rules.md\" = \"keep\"",
    );
    let out = adopt_with(&r, &first);
    for moved in [
        "docs/procedures/rules.md -> docs/rules/procedures/rules.md",
        "docs/runbooks/glossary.md -> docs/rules/glossary.md",
    ] {
        assert!(out.contains(moved), "{moved}: {out}");
    }
    let field = r.read("docs/rules/procedures/rules.md");
    assert!(field.contains("status: active\n"), "{field}");
    assert!(!field.contains("live"), "{field}");
    let night = r.read("docs/runbooks/rules.md");
    assert!(
        night.contains("(../rules/procedures/rules.md#steps)"),
        "{night}"
    );
    r.commit("adopt");
    let (code, out, err) = r.run(&["check", "--base", "HEAD~1"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_no_error(&r);
    // Each id and requirement of the base that named one document resolves.
    for id in [
        "glossary",
        "glossary#closed-valve",
        "rules/glossary",
        "rules/procedures/rules#dry-pipe",
        "rules",
    ] {
        let (code, out, err) = r.run(&["show", id]);
        assert_eq!(code, 0, "{id}: {out}{err}");
    }
    // The old path of the moved file does not name the other document.
    let file = self::answers(&r, &first);
    let (code, _, err) = adopt(&r, &["--answers", &file]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("names no document"), "{err}");
    assert_eq!(status(&r), "");
    // A run for the other document moves it: its id is its own now. In the
    // same change, the gate reads the id of the base as that document, so the
    // first one gives SD205. The user must merge the first change first.
    let base = r.git_out(&["rev-parse", "HEAD~1"]);
    let out = adopt_with(&r, "[types]\n\"docs/runbooks/rules.md\" = \"rule\"\n");
    assert!(
        out.contains("docs/runbooks/rules.md -> docs/rules/rules.md"),
        "{out}"
    );
    r.commit("second");
    let (code, out, err) = r.run(&["check", "--base", "HEAD~1"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = r.run(&["check", "--base", &base]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.contains("SD205"), "{out}{err}");
}

#[test]
fn readme_files_of_2_roots_both_move() {
    let r = single_roots();
    r.write(
        "docs/procedures/README.md",
        "---\nstatus: live\n---\n# Field rules\n\n## Steps\n\nKeep the tap dry.\n",
    );
    r.write(
        "docs/runbooks/README.md",
        "# Night rules\n\n## Steps\n\nClose the tap.\n",
    );
    r.commit("readme");
    origin_head(&r.dir, "main");
    let answers = "[types]\n\"docs/procedures/README.md\" = \"rule\"\n\"docs/runbooks/README.md\" = \"rule\"\n";
    let out = adopt_with(&r, answers);
    for moved in [
        "docs/procedures/README.md -> docs/rules/procedures/README.md",
        "docs/runbooks/README.md -> docs/rules/runbooks/README.md",
    ] {
        assert!(out.contains(moved), "{moved}: {out}");
    }
    assert!(!out.contains("Cannot apply"), "{out}");
    r.commit("adopt");
    let (code, out, err) = r.run(&["check", "--base", "HEAD~1"]);
    assert_eq!(code, 0, "{out}{err}");
    for id in [
        "procedures",
        "runbooks",
        "rules/procedures",
        "rules/runbooks",
    ] {
        let (code, out, err) = r.run(&["show", id]);
        assert_eq!(code, 0, "{id}: {out}{err}");
    }
    let out = adopt_with(&r, answers);
    assert!(out.contains("nothing to change"), "{out}");
}

// The links of a locked text (ADR 0048, SD405) ------------------------------

/// An accepted decision that links to a procedure, in its locked text and in an
/// amendment.
const LINKED: &str = "---\nstatus: accepted\n---\n# Pump order\n\n## Decision Outcome\n\nPrime first: [prime](../procedures/prime.md).\n\n## Amendments\n\n- 2026-01-10: see [prime](../procedures/prime.md) too.\n";

#[test]
fn a_locked_link_to_a_moved_file_takes_the_new_path() {
    let r = project("standard", "", &[("docs/decisions/pump-order.md", LINKED)]);
    origin_head(&r.dir, "main");
    r.git(&["switch", "-q", "-c", "adopt"]);
    let out = adopt_with(&r, ANSWERS);
    let text = r.read("docs/decisions/pump-order.md");
    assert_eq!(
        text.matches("(../rules/prime.md)").count(),
        2,
        "{text}\n{out}"
    );
    let (_, out, err) = r.run(&["check", "--staged"]);
    assert!(!out.contains("SD405"), "{out}{err}");
    r.commit("adopt");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert!(!out.contains("SD405"), "{out}{err}");
    assert_eq!(code, 0, "{out}{err}");
    let out = adopt_with(&r, ANSWERS);
    assert!(out.contains("nothing to change"), "{out}");
    assert_eq!(status(&r), "");
}

#[test]
fn a_locked_link_that_is_no_rename_stays_and_is_listed() {
    // 2 documents have the id `rules`, so the move keeps no alias, and a new
    // destination is no rename. The accepted decision keeps its link.
    let r = single_roots();
    r.write(
        "docs/decisions/dry-pipe.md",
        "---\nstatus: accepted\n---\n# Dry pipe\n\n## Decision Outcome\n\nSee [field](../procedures/rules.md).\n",
    );
    r.commit("decision");
    let answers_text = "[types]\n\"docs/procedures/rules.md\" = \"rule\"\n";
    let out = adopt_with(&r, answers_text);
    assert!(
        out.contains("note: kept the link `../procedures/rules.md` in the locked text of the decision `decisions/dry-pipe`"),
        "{out}"
    );
    // A decision with no other change is not written.
    assert!(!out.contains("dry-pipe.md: links"), "{out}");
    assert!(exists(&r, "docs/rules/procedures/rules.md"), "{out}");
    let text = r.read("docs/decisions/dry-pipe.md");
    assert!(text.contains("(../procedures/rules.md)"), "{text}");
    let (_, out, err) = r.run(&["check", "--staged"]);
    assert!(!out.contains("SD405"), "{out}{err}");
    r.commit("adopt");
    let (code, out, err) = r.run(&["check", "--base", "HEAD~1"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD405"), "{out}{err}");
}

// Step 4: budget debt (ADR 0047) --------------------------------------------

/// A budget of 400 characters for a requirements document.
const SMALL: &str = "\n[budgets]\nrequirements = { soft = 200, hard = 400 }\n";

/// A requirements document over that budget, with 2 sections that can move.
fn long_spec() -> String {
    let fill = "The pump controller reads the level of the tank at each step. ".repeat(3);
    doc(
        "status: active",
        &format!(
            "# Tank\n\n## Filling\n\n- **fill-stop**: The controller SHALL stop the pump at 90 percent.\n\n{fill}\n\n## Draining\n\n- **drain-stop**: The controller SHALL close the drain at 10 percent.\n\nPrime first: [prime](../procedures/prime.md).\n\n{fill}\n"
        ),
    )
}

/// An accepted decision that links to a section of that document, and a
/// procedure that can become a rule.
fn indebted(extra: &str) -> Repo {
    let r = Repo::with_config(&config("standard", extra));
    r.write("docs/requirements/tank.md", &long_spec());
    r.write(
        "docs/decisions/tank-size.md",
        "---\nstatus: accepted\n---\n# Tank size\n\n## Decision Outcome\n\nSee [filling](../requirements/tank.md#filling).\n",
    );
    r.write(
        "docs/procedures/prime.md",
        &doc("status: active", "# Prime\n\n## Steps\n\nOpen the valve.\n"),
    );
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["switch", "-q", "-c", "adopt"]);
    r
}

const DEBT: &str = "[types]\n\"docs/procedures/prime.md\" = \"rule\"\n[split]\n\"requirements/tank\" = \"split\"\n[budgets]\nhold = true\n";

fn merge(r: &Repo, message: &str) {
    r.commit(message);
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 0, "{message}: {out}{err}");
    assert!(!out.contains("SD405"), "{out}");
    r.git(&["branch", "-f", "main", "HEAD"]);
}

#[test]
fn a_dry_run_lists_the_debt_and_writes_nothing() {
    let r = indebted(SMALL);
    let (code, out, err) = adopt(&r, &["--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("Budget debt: 1 document over the hard budget"),
        "{out}"
    );
    let tank = entry(&out, "docs/requirements/tank.md");
    assert!(tank.contains("hard budget 400"), "{tank}");
    assert!(
        tank.contains("split: 2 level 2 section(s) can move"),
        "{tank}"
    );
    assert!(out.contains("do not hold the debt yet"), "{out}");
    assert!(out.contains("[split]"), "{out}");
    assert_eq!(status(&r), "");

    // Without a terminal, adopt needs the answers.
    let (code, _, err) = adopt(&r, &[]);
    assert_eq!(code, 2, "{err}");
}

#[test]
fn the_documents_change_first_and_spec_dna_toml_in_a_run_of_its_own() {
    let r = indebted(SMALL);
    let config_before = r.read("spec-dna.toml");
    let out = adopt_with(&r, DEBT);
    assert!(out.contains("docs/requirements/tank.md: split, "), "{out}");
    assert!(
        out.contains("new: docs/requirements/tank-filling.md, docs/requirements/tank-draining.md"),
        "{out}"
    );
    assert!(out.contains("a pull request of its own (SD503)"), "{out}");
    assert_eq!(r.read("spec-dna.toml"), config_before);
    assert!(exists(&r, "docs/rules/prime.md"));
    // The locked link to the section takes its new place: a rename.
    let decision = r.read("docs/decisions/tank-size.md");
    assert!(
        decision.contains("(../requirements/tank-filling.md#filling)"),
        "{decision}"
    );
    let part = r.read("docs/requirements/tank-draining.md");
    assert!(part.contains("[prime](../rules/prime.md)"), "{part}");
    let (_, out, err) = r.run(&["check", "--staged"]);
    assert!(!out.contains("SD405"), "{out}{err}");
    merge(&r, "documents");
    for id in [
        "requirements/tank#fill-stop",
        "requirements/tank#drain-stop",
    ] {
        let (code, out, err) = r.run(&["show", id]);
        assert_eq!(code, 0, "{id}: {out}{err}");
    }

    let out = adopt_with(&r, DEBT);
    assert!(out.contains("changed spec-dna.toml; merge it"), "{out}");
    assert_eq!(status(&r), "M  spec-dna.toml");
    let text = r.read("spec-dna.toml");
    assert!(
        text.contains("[budgets]\ngrowth = 0\namendment-growth = 4000\nrequirements = "),
        "{text}"
    );
    merge(&r, "budgets");

    // The same answers change nothing now.
    let before = head(&r);
    let out = adopt_with(&r, DEBT);
    assert!(out.contains("nothing to change"), "{out}");
    assert!(!out.contains("do not hold the debt"), "{out}");
    assert_eq!(status(&r), "");
    assert_eq!(head(&r), before);
}

#[test]
fn a_document_that_changes_its_type_is_split_in_the_next_run() {
    let budgets = "\n[budgets]\nrequirements = { soft = 200, hard = 400 }\nrule = { soft = 200, hard = 400 }\n";
    let r = Repo::with_config(&config("standard", budgets));
    r.write("docs/requirements/long.md", &long_spec());
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["switch", "-q", "-c", "adopt"]);
    let answers_text = "[types]\n\"docs/requirements/long.md\" = \"rule\"\n[split]\n\"docs/requirements/long.md\" = \"split\"\n";
    let failed = adopt_fails(&r, answers_text);
    assert!(failed.contains("this run changes its type"), "{failed}");
    let out = adopt_with(&r, &answers_text.replace("\"split\"\n", "\"keep\"\n"));
    assert!(exists(&r, "docs/rules/long.md"), "{out}");
    merge(&r, "type");
    // The old id of the document still names it.
    let out = adopt_with(&r, "[split]\n\"requirements/long\" = \"split\"\n");
    assert!(out.contains("docs/rules/long.md: split, "), "{out}");
    assert!(out.contains("SD917 and SD921 can apply"), "{out}");
    merge(&r, "split");
    // On 1 branch with the type change, the gate gives SD205.
    let (code, out, err) = r.run(&["check", "--base", "HEAD~2"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.contains("SD205"), "{out}{err}");
    for id in ["requirements/long#fill-stop", "rules/long#drain-stop"] {
        let (code, out, err) = r.run(&["show", id]);
        assert_eq!(code, 0, "{id}: {out}{err}");
    }
}

#[test]
fn a_split_that_fails_a_check_leaves_the_document() {
    // In `strict`, a part over the hard budget is a new SD704.
    let budgets = "\n[budgets]\nrequirements = { soft = 100, hard = 150 }\ndecision = { soft = 200, hard = 400 }\n";
    let cfg = config("strict", budgets);
    let r = Repo::with_config(&cfg);
    r.write("docs/requirements/tank.md", &long_spec());
    r.write(
        "docs/decisions/tank-size.md",
        "---\nstatus: accepted\n---\n# Tank size\n\n## Decision Outcome\n\n",
    );
    let fill = "The tank holds 900 litres of clean water. ".repeat(100);
    r.write(
        "docs/decisions/tank-place.md",
        &doc(
            "status: accepted",
            &format!("# Tank place\n\n## Decision Outcome\n\n{fill}\n"),
        ),
    );
    r.commit("base");
    let answers_text = "[split]\n\"requirements/tank\" = \"split\"\n\"decisions/tank-place\" = \"split\"\n\"decisions/tank-size\" = \"split\"\n";
    let failed = adopt_fails(&r, answers_text);
    assert!(
        failed.contains("docs/requirements/tank.md: a new error SD704"),
        "{failed}"
    );
    // A document with nothing to split is no failure.
    assert!(!failed.contains("docs/decisions/"), "{failed}");

    let out = adopt_with(
        &r,
        &answers_text.replace("tank\" = \"split\"", "tank\" = \"keep\""),
    );
    for want in [
        "note: docs/decisions/tank-place.md: not split: no level 2 section can move",
        "note: docs/decisions/tank-size.md: not split: it is not over its hard budget",
        "nothing to change",
    ] {
        assert!(out.contains(want), "{want}: {out}");
    }
    assert_eq!(status(&r), "");
}

#[test]
fn the_budget_keys_go_into_each_form_of_the_table() {
    let answers_text = "[budgets]\nhold = true\n";
    for (extra, want) in [
        ("", "[budgets]\ngrowth = 0\namendment-growth = 4000\n"),
        (
            "\n[budgets] # sizes\ngrowth = 4000\n\n[budgets.area]\nhard = 90000\n",
            "[budgets] # sizes\namendment-growth = 4000\ngrowth = 0\n\n[budgets.area]\nhard = 90000\n",
        ),
        (
            "\n[budgets.area]\nhard = 90000\n",
            "[budgets]\ngrowth = 0\namendment-growth = 4000\n",
        ),
        (
            "\n[budgets]\namendment-growth = 2000\n",
            "[budgets]\ngrowth = 0\namendment-growth = 2000\n",
        ),
    ] {
        let r = Repo::with_config(&config("standard", extra));
        r.commit("base");
        let out = adopt_with(&r, answers_text);
        assert!(out.contains("changed spec-dna.toml"), "{extra}: {out}");
        let text = r.read("spec-dna.toml");
        assert!(text.contains(want), "{extra}: {text}");
        r.commit("budgets");
        let out = adopt_with(&r, answers_text);
        assert!(out.contains("nothing to change"), "{extra}: {out}");
    }
    // A form that adopt does not edit: it names the 2 lines.
    let inline = config("standard", "").replace(
        "profile = \"standard\"\n",
        "profile = \"standard\"\nbudgets = { growth = 100 }\n",
    );
    let r = Repo::with_config(&inline);
    r.commit("base");
    let failed = adopt_fails(&r, answers_text);
    assert!(
        failed
            .contains("write `growth = 0` and `amendment-growth = 4000` under `[budgets]` by hand"),
        "{failed}"
    );

    for text in [
        "[budgets]\ngrowth = 0\n",
        "[budgets]\nhold = \"yes\"\n",
        "[split]\n\"docs/nothing.md\" = \"split\"\n",
    ] {
        let file = self::answers(&r, text);
        let (code, _, err) = adopt(&r, &["--answers", &file]);
        assert_eq!(code, 2, "{text}: {err}");
    }
}

#[test]
fn the_config_commit_needs_the_documents_merged_first() {
    let r = indebted(SMALL);
    adopt_with(&r, DEBT);
    r.commit("documents");
    adopt_with(&r, DEBT);
    r.commit("budgets");
    // On 1 branch, the diff holds spec-dna.toml and the documents.
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.contains("SD503"), "{out}{err}");
}

#[test]
fn a_decision_in_debt_moves_its_amendments_into_research() {
    let budgets = "\n[budgets]\ndecision = { soft = 200, hard = 400 }\n";
    let r = Repo::with_config(&config("standard", budgets));
    let fill = "The tank was checked and no change of the choice followed. ".repeat(10);
    r.write(
        "docs/decisions/tank-size.md",
        &doc(
            "status: accepted",
            &format!(
                "# Tank size\n\n## Decision Outcome\n\nUse 900 litres.\n\n## Amendments\n\n- 2026-01-10: {fill}\n"
            ),
        ),
    );
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["switch", "-q", "-c", "adopt"]);
    let answers_text = "[split]\n\"decisions/tank-size\" = \"split\"\n";
    let out = adopt_with(&r, answers_text);
    assert!(
        out.contains("new: docs/research/tank-size-amendments.md"),
        "{out}"
    );
    let decision = r.read("docs/decisions/tank-size.md");
    assert!(decision.contains("Use 900 litres."), "{decision}");
    assert!(!decision.contains("2026-01-10"), "{decision}");
    merge(&r, "split");
    let out = adopt_with(&r, answers_text);
    assert!(out.contains("nothing to change"), "{out}");
}

/// A document in debt with no section that can move needs no change.
#[test]
fn a_split_with_nothing_to_move_is_no_failure() {
    let budgets = "\n[budgets]\ndecision = { soft = 200, hard = 400 }\n";
    let r = Repo::with_config(&config("standard", budgets));
    let fill = "The tank holds 900 litres of clean water. ".repeat(20);
    r.write(
        "docs/decisions/tank-place.md",
        &doc(
            "status: accepted",
            &format!("# Tank place\n\n## Decision Outcome\n\n{fill}\n"),
        ),
    );
    r.commit("base");
    let out = adopt_with(&r, "[split]\n\"decisions/tank-place\" = \"split\"\n");
    assert!(
        out.contains("note: docs/decisions/tank-place.md: not split: no level 2 section can move"),
        "{out}"
    );
    assert!(out.contains("nothing to change"), "{out}");
}

// `--json` -------------------------------------------------------------------

#[test]
fn json_has_the_candidates_the_plan_and_the_state() {
    let r = indebted(SMALL);
    let (code, out, err) = adopt(&r, &["--dry-run", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out.lines().count(), 1, "{out}");
    for want in [
        concat!(
            "{\"version\":\"",
            env!("CARGO_PKG_VERSION"),
            "\",\"dry_run\":true,\"written\":false,\"candidates\":["
        ),
        "\"debt\":[{\"path\":\"docs/requirements/tank.md\",\"id\":\"requirements/tank\",",
        "\"hard\":400,\"sections\":2}]",
        "\"budgets_held\":false",
        "\"changes\":[],\"splits\":[],\"config_only\":false,\"edited\":[],\"failed\":[]",
        "\"order\":{\"before\":{",
        "\"after\":{",
    ] {
        assert!(out.contains(want), "{want}: {out}");
    }
    assert!(
        !out.contains("\"signals\"") && !out.contains("\"config\":"),
        "{out}"
    );
    assert_eq!(status(&r), "");

    let file = answers(&r, DEBT);
    let (code, out, err) = adopt(&r, &["--json", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out.lines().count(), 1, "{out}");
    for want in [
        "\"dry_run\":false,\"written\":true,",
        "\"changes\":[{\"path\":\"docs/procedures/prime.md\",\"to\":\"docs/rules/prime.md\",\"type\":\"rule\",\"lines\":[\"type: procedure -> rule\"",
        "\"splits\":[{\"path\":\"docs/requirements/tank.md\",\"parts\":[\"docs/requirements/tank-filling.md\",\"docs/requirements/tank-draining.md\"],",
        "\"edited\":[\"docs/decisions/tank-size.md\"]",
        "\"notes\":[",
    ] {
        assert!(out.contains(want), "{want}: {out}");
    }
    assert!(exists(&r, "docs/rules/prime.md"));
}

#[test]
fn json_gives_the_names_and_the_word_of_each_candidate_in_keys() {
    let r = project("standard", "", &[]);
    let (code, out, err) = adopt(&r, &["--dry-run", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out.lines().count(), 1, "{out}");
    for want in [
        "\"named_by\":[\"AGENTS.md\"",
        "\"word\":\"glossary\"",
        "\"word\":null",
        "\"config_only\":false",
    ] {
        assert!(out.contains(want), "{want}: {out}");
    }
    assert!(
        !out.contains("\"signals\"") && !out.contains("\"config\":"),
        "{out}"
    );
}

#[test]
fn json_of_a_plan_that_fails_names_each_document() {
    let r = indebted("\n[budgets]\nrequirements = { soft = 100, hard = 150 }\n");
    let strict = r.read("spec-dna.toml").replace("standard", "strict");
    r.write("spec-dna.toml", &strict);
    r.commit("strict");
    let file = answers(&r, DEBT);
    let (code, out, err) = adopt(&r, &["--json", "--answers", &file]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        out.contains("\"written\":false")
            && out.contains(
                "\"failed\":[{\"path\":\"docs/requirements/tank.md\",\"reason\":\"a new error SD704"
            ),
        "{out}"
    );
    assert_eq!(status(&r), "");
}

// The note of the share (ADR 0045, amendment of 2026-12-16) ---------------------
//
// The tests never write the value of the share. They read the share and the
// numbers from `order.after` of the `--json` output, and they use fixtures that
// are far from the share: under 1,000 characters of rules, or over 13,000.

/// 3 procedures of about 4,600 characters each. When the answers make them
/// rules, the full text of the rules and top files is far over the share.
fn heavy() -> Repo {
    let r = Repo::with_config(&config("standard", ""));
    for name in ["alpha", "beta", "gamma"] {
        r.write(
            &format!("docs/procedures/{name}.md"),
            &doc(
                "status: active",
                &format!(
                    "# Pump {name}\n\n## Steps\n\n{}\n",
                    "Open the inlet and start the pump. ".repeat(130)
                ),
            ),
        );
    }
    r.commit("base");
    r
}

const HEAVY_ANSWERS: &str = "[types]\n\"procedures/alpha\" = \"rule\"\n\"procedures/beta\" = \"rule\"\n\"procedures/gamma\" = \"rule\"\n";

const NOTE_START: &str = "note: the rules and top files for each target have ";

/// The part of the `--json` output of a run from `order.after`.
fn after_of(json: &str) -> &str {
    json.split("\"after\":{")
        .nth(1)
        .unwrap_or_else(|| panic!("no order.after in: {json}"))
}

/// The first number after `"key":` in a text.
fn number_after(text: &str, key: &str) -> usize {
    let pat = format!("\"{key}\":");
    let at = text
        .find(&pat)
        .unwrap_or_else(|| panic!("no key {key}: {text}"))
        + pat.len();
    text[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

/// The `mode` of `per_request` in a part of the JSON output.
fn mode_after(text: &str) -> String {
    let at = text.find("\"per_request\":{").expect("a key per_request");
    let part = &text[at..];
    let from = part.find("\"mode\":\"").expect("a key mode") + "\"mode\":\"".len();
    part[from..].split('"').next().unwrap().to_string()
}

#[test]
fn adopt_warns_when_the_answers_make_the_tier_short() {
    let r = heavy();
    let before = head(&r);
    let file = answers(&r, HEAVY_ANSWERS);
    let (code, json, err) = adopt(&r, &["--dry-run", "--json", "--answers", &file]);
    assert_eq!(code, 0, "{json}{err}");
    // The numbers are those of `order.after`.
    let after = after_of(&json);
    assert_eq!(mode_after(after), "short", "{json}");
    let per = &after[after.find("\"per_request\":{").unwrap()..];
    let (short_chars, share) = (number_after(per, "characters"), number_after(per, "share"));
    let (code, out, err) = adopt(&r, &["--dry-run", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    let note = out
        .lines()
        .find(|l| l.starts_with(NOTE_START))
        .unwrap_or_else(|| panic!("no note: {out}"));
    let full: usize = note[NOTE_START.len()..]
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(full > share, "{note}");
    assert_eq!(
        note,
        format!(
            "{NOTE_START}{full} characters in full, over the share of {share}; each request gets them as short entries, {short_chars} characters"
        )
    );
    // The line `each request` of the state after the changes.
    let state = out.split("stats --order after:").nth(1).unwrap();
    assert!(
        state.contains(&format!(
            "each request: {short_chars} characters, short entries\n"
        )),
        "{out}"
    );
    // `--json` has the note in `notes`.
    assert!(json.contains("\"notes\":["), "{json}");
    // The JSON string has the text with no `note: `.
    assert!(
        json.contains(&format!("\"{}", &note["note: ".len()..])),
        "{json}"
    );
    // A dry run writes nothing.
    assert_eq!(status(&r), "");
    assert_eq!(head(&r), before);
    assert!(exists(&r, "docs/procedures/alpha.md"));
    assert!(!exists(&r, "docs/rules"));
    // A run that writes gives the same note.
    let out = adopt_with(&r, HEAVY_ANSWERS);
    assert!(out.lines().any(|l| l == note), "{out}");
    assert!(exists(&r, "docs/rules/alpha.md"));
}

#[test]
fn adopt_gives_no_note_inside_the_share() {
    let r = project("standard", "", &[]);
    let file = answers(&r, ANSWERS);
    let (code, out, err) = adopt(&r, &["--dry-run", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains(NOTE_START), "{out}");
    let state = out.split("stats --order after:").nth(1).unwrap();
    assert!(state.contains("always served: 2 documents"), "{out}");
    assert!(
        state
            .lines()
            .any(|l| l.trim_start().starts_with("each request: ")
                && l.ends_with(" characters, in full")),
        "{out}"
    );
    let (code, json, err) = adopt(&r, &["--dry-run", "--json", "--answers", &file]);
    assert_eq!(code, 0, "{json}{err}");
    assert_eq!(mode_after(after_of(&json)), "full", "{json}");
    assert!(!json.contains(NOTE_START), "{json}");
    // The run that writes has no note either.
    let out = adopt_with(&r, ANSWERS);
    assert!(!out.contains(NOTE_START), "{out}");
}

#[test]
fn a_run_with_no_change_gives_no_note() {
    let r = heavy();
    let out = adopt_with(&r, HEAVY_ANSWERS);
    assert!(out.contains(NOTE_START), "{out}");
    r.commit("adopt");
    // The tier is still over its share, and the run changes no document.
    let (code, stats, err) = r.run(&["stats", "--order"]);
    assert_eq!(code, 0, "{stats}{err}");
    assert!(stats.contains(" characters, short entries\n"), "{stats}");
    let before = head(&r);
    let out = adopt_with(&r, HEAVY_ANSWERS);
    assert!(out.contains("nothing to change"), "{out}");
    assert!(!out.contains(NOTE_START), "{out}");
    let file = answers(&r, HEAVY_ANSWERS);
    let (code, json, err) = adopt(&r, &["--dry-run", "--json", "--answers", &file]);
    assert_eq!(code, 0, "{json}{err}");
    assert!(!json.contains(NOTE_START), "{json}");
    assert_eq!(status(&r), "");
    assert_eq!(head(&r), before);
    // A project with no candidate and no change has no note.
    let held = "\n[budgets]\ngrowth = 0\namendment-growth = 4000\n";
    let r = Repo::with_config(&config("standard", held));
    r.write(
        "docs/procedures/flush.md",
        &doc("status: active", "# Flush\n\n## Steps\n\nOpen.\n"),
    );
    r.commit("base");
    let (code, out, err) = adopt(&r, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains(NOTE_START), "{out}");
}

// Unread lines of a new rule (ADR 0045): the lines that name keys of other
// documents ------------------------------------------------------------------

/// A procedure with no list item that starts with a bold key. 2 of its lines
/// have a token of the `legacy-keys` pattern `R-{n}`.
const KEYED: &str = "# Pump keys\n\n## Steps\n\nOpen the inlet. This follows R-12 and R-14 of the pump limits.\nThe outlet follows R-20.\nA line with no key.\n";

fn keyed(legacy: bool) -> Repo {
    let r = Repo::with_config(&config(
        "standard",
        "\n[budgets]\ngrowth = 0\namendment-growth = 4000\n",
    ));
    r.write("docs/procedures/keyed.md", &doc("status: active", KEYED));
    r.write(
        "docs/procedures/plain.md",
        &doc(
            "status: active",
            "# Plain\n\n## Steps\n\nOpen the outlet.\n",
        ),
    );
    if legacy {
        // The pattern belongs to the root: write it in the table of the root.
        let cfg = r.read("spec-dna.toml").replace(
            "type = \"mixed\"\n",
            "type = \"mixed\"\nlegacy-keys = [\"R-{n}\"]\n",
        );
        r.write("spec-dna.toml", &cfg);
    }
    r.commit("base");
    r
}

const KEYED_ANSWERS: &str =
    "[types]\n\"procedures/keyed\" = \"rule\"\n\"procedures/plain\" = \"rule\"\n";

#[test]
fn adopt_notes_a_new_rule_whose_lines_have_legacy_keys_and_no_requirement() {
    let r = keyed(true);
    let file = answers(&r, KEYED_ANSWERS);
    let (code, out, err) = adopt(&r, &["--dry-run", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    let notes: Vec<&str> = out
        .lines()
        .filter(|l| l.starts_with("note: ") && l.contains("legacy-keys"))
        .collect();
    assert_eq!(notes.len(), 1, "one note for each document: {out}");
    assert!(notes[0].contains("docs/rules/keyed.md"), "{}", notes[0]);
    assert!(notes[0].contains("has 2 lines"), "{}", notes[0]);
    // The lines of the new file, with the token of each.
    assert!(
        notes[0].contains("(line 12: `R-12`, line 13: `R-20`)"),
        "{}",
        notes[0]
    );
    assert!(notes[0].contains("SD806"), "{}", notes[0]);
    assert!(!notes[0].contains("plain"), "{}", notes[0]);
    // The note is true: the state after the change counts 2 unread lines.
    let state = out.split("stats --order after:").nth(1).unwrap();
    assert!(state.contains("unread requirement lines: 2"), "{out}");
    // `--json` has the note in `notes`, and a run that writes prints it too.
    let (code, json, err) = adopt(&r, &["--dry-run", "--json", "--answers", &file]);
    assert_eq!(code, 0, "{json}{err}");
    assert!(json.contains("\"notes\":["), "{json}");
    assert!(json.contains("docs/rules/keyed.md has 2 lines"), "{json}");
    let out = adopt_with(&r, KEYED_ANSWERS);
    assert!(
        out.lines()
            .any(|l| l.starts_with("note: docs/rules/keyed.md")),
        "{out}"
    );
}

#[test]
fn adopt_gives_no_such_note_without_the_pattern_or_when_the_text_has_a_requirement() {
    // No `legacy-keys`: the tokens are no keys.
    let r = keyed(false);
    let out = adopt_with(&r, KEYED_ANSWERS);
    assert!(!out.contains("legacy-keys"), "{out}");
    // A rule with a recognized requirement has no unread line.
    let r = keyed(true);
    r.write(
        "docs/procedures/keyed.md",
        &doc(
            "status: active",
            "# Pump keys\n\n## Steps\n\n- **R-12**: Open the inlet. See R-14.\n",
        ),
    );
    r.commit("keys");
    let out = adopt_with(&r, KEYED_ANSWERS);
    assert!(!out.contains("legacy-keys"), "{out}");
}

// Line ends and a BOM (ADR 0045) -----------------------------------------------

#[test]
fn adopt_writes_the_added_lines_with_the_line_end_of_the_file() {
    let crlf =
        "---\r\nstatus: active\r\n---\r\n# Pump flush\r\n\r\n## Steps\r\n\r\nOpen the outlet.\r\n";
    let r = project("standard", "", &[]);
    r.write("docs/procedures/flush.md", crlf);
    r.commit("crlf");
    let out = adopt_with(&r, "[types]\n\"procedures/flush\" = \"rule\"\n");
    let bytes = std::fs::read(r.dir.join("docs/rules/flush.md")).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("aliases:"), "{text}\n{out}");
    assert_eq!(
        text.matches('\n').count(),
        text.matches("\r\n").count(),
        "a line with a bare LF: {text:?}"
    );
    assert_no_error(&r);
}

#[test]
fn adopt_stops_on_a_bom_file_that_it_must_edit_and_keeps_one_that_it_does_not_edit() {
    let bom = "\u{feff}# Pump flush\n\n## Steps\n\nOpen the outlet.\n";
    let r = project("standard", "", &[]);
    r.write("docs/procedures/flush.md", bom);
    r.commit("bom");
    // The move adds an alias and a type: the edit would put a front matter
    // before the BOM, or leave the BOM in the middle of the text.
    let file = answers(&r, "[types]\n\"procedures/flush\" = \"rule\"\n");
    let (code, out, err) = adopt(&r, &["--answers", &file]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.contains("byte order mark"), "{out}{err}");
    assert_eq!(status(&r), "");
    assert_eq!(
        std::fs::read(r.dir.join("docs/procedures/flush.md")).unwrap(),
        bom.as_bytes()
    );
}

#[test]
fn a_locked_link_in_angle_brackets_or_with_escapes_that_is_no_rename_stays_and_is_listed() {
    // As `a_locked_link_that_is_no_rename_stays_and_is_listed`, with 2 forms of
    // the destination. Each decision keeps its link, and a note names it.
    let r = single_roots();
    for (name, link) in [
        ("angle", "<../procedures/rules.md#steps>"),
        ("escape", "../procedures/%72ules.md"),
    ] {
        r.write(
            &format!("docs/decisions/{name}.md"),
            &format!("---\nstatus: accepted\n---\n# Dry {name}\n\n## Decision Outcome\n\nSee [field]({link}).\n"),
        );
    }
    r.commit("decisions");
    let out = adopt_with(&r, "[types]\n\"docs/procedures/rules.md\" = \"rule\"\n");
    for (name, link) in [
        ("angle", "<../procedures/rules.md#steps>"),
        ("escape", "../procedures/%72ules.md"),
    ] {
        assert!(
            out.contains(&format!(
                "note: kept the link `{link}` in the locked text of the decision `decisions/{name}`"
            )),
            "{out}"
        );
        let text = r.read(&format!("docs/decisions/{name}.md"));
        assert!(text.contains(&format!("({link})")), "{text}");
    }
    let (_, out, err) = r.run(&["check", "--staged"]);
    assert!(!out.contains("SD405"), "{out}{err}");
}

#[test]
fn the_note_of_unread_lines_has_no_sd806_when_the_rule_is_off() {
    let r = keyed(true);
    let cfg = r
        .read("spec-dna.toml")
        .replace("SD608 = \"off\"\n", "SD608 = \"off\"\nSD806 = \"off\"\n");
    r.write("spec-dna.toml", &cfg);
    r.commit("off");
    let file = answers(&r, KEYED_ANSWERS);
    let (code, out, err) = adopt(&r, &["--dry-run", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    let note = out
        .lines()
        .find(|l| l.starts_with("note: docs/rules/keyed.md"))
        .unwrap_or_else(|| panic!("no note: {out}"));
    assert!(!note.contains("SD806"), "{note}");
    assert!(
        note.contains("`stats --order` counts them as unread"),
        "{note}"
    );
    assert!(note.contains("line 12: `R-12`"), "{note}");
}
