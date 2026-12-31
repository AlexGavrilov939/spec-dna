//! Integration tests of the preset of each profile in `spec-dna init`
//! (design 0.7.0, D37, and ADR 0023). A new project gets the keys of its
//! profile. `--reconfigure` keeps the current values. No test here names the
//! default skills: each reads them from `spec-dna skill list --json`, so a new
//! table of the release or a new value of the constant changes no test.

mod common;

use common::*;
use std::fs;
use std::path::PathBuf;

/// The e-mail of the project, for the key `approvers`.
const OWNER: &str = "owner@example.test";

/// The folder `.claude/skills/spec-dna-<name>/SKILL.md` of a skill.
fn skill_file(name: &str) -> String {
    format!(".claude/skills/spec-dna-{name}/SKILL.md")
}

/// A new git repository with a `user.email`.
fn repo() -> Repo {
    let r = Repo::new();
    r.git(&["config", "user.email", OWNER]);
    r
}

/// Runs `init` with an answers file.
fn init_with(r: &Repo, answers: &str, args: &[&str]) -> (i32, String, String) {
    let file = PathBuf::from(format!("{}-answers.toml", r.dir.display()));
    fs::write(&file, answers).unwrap();
    let mut a = vec!["init", "--answers", file.to_str().unwrap()];
    a.extend_from_slice(args);
    let out = run(r, &a);
    let _ = fs::remove_file(&file);
    out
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

/// The skills that are on by default in this build, in the order of
/// `skill list`. The folder has no `spec-dna.toml`.
fn default_skills() -> Vec<String> {
    let r = Repo::new();
    let (code, out, err) = r.run(&["skill", "list", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    out.split("{\"name\":\"")
        .skip(1)
        .filter(|item| item.contains("\"default\":\"on\""))
        .map(|item| item.split('"').next().unwrap().to_string())
        .collect()
}

/// The names of the 11 skills, in the order of `skill list`.
fn all_skills() -> Vec<String> {
    let r = Repo::new();
    let (_, out, _) = r.run(&["skill", "list", "--json"]);
    out.split("{\"name\":\"")
        .skip(1)
        .map(|item| item.split('"').next().unwrap().to_string())
        .collect()
}

fn table(r: &Repo) -> toml::Table {
    r.read("spec-dna.toml").parse().unwrap()
}

fn skills_of(r: &Repo) -> Vec<String> {
    table(r)
        .get("harness")
        .and_then(|h| h.get("skills"))
        .and_then(toml::Value::as_array)
        .map(|a| a.iter().map(|v| v.as_str().unwrap().to_string()).collect())
        .unwrap_or_default()
}

/// The skill files that the repository has.
fn skill_files(r: &Repo) -> Vec<String> {
    all_skills()
        .into_iter()
        .filter(|s| r.dir.join(skill_file(s)).exists())
        .collect()
}

fn str_key<'a>(t: &'a toml::Table, section: &str, key: &str) -> Option<&'a str> {
    t.get(section)?.get(key)?.as_str()
}

#[test]
fn lite_writes_two_class_warn_and_no_review_md_no_protect_tests_no_evals() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"lite\"\nharness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let t = table(&r);
    assert_eq!(str_key(&t, "change", "policy"), Some("two-class"));
    assert_eq!(str_key(&t, "change", "gate"), Some("warn"));
    // `lite` keeps the approval in the branch, with the e-mail of git.
    assert_eq!(str_key(&t, "change", "approval"), Some("branch"));
    let harness = t.get("harness").unwrap();
    assert_eq!(harness.get("review-md"), Some(&toml::Value::Boolean(false)));
    assert_eq!(
        harness.get("protect-tests").and_then(toml::Value::as_str),
        Some("off")
    );
    assert!(harness.get("protect-approvals").is_none());
    assert!(!r.dir.join("REVIEW.md").exists());
    assert!(t.get("evals").is_none(), "{t:?}");
    assert!(!r.dir.join("evals").exists());
    assert!(!out.contains("eval pack"), "{out}");
    // `check` accepts the project.
    r.commit("adopt spec-dna");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn lite_proposes_only_its_3_skills_with_default_on() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"lite\"\nharness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let want: Vec<String> = default_skills()
        .into_iter()
        .filter(|s| ["brainstorm", "write-plan", "finish"].contains(&s.as_str()))
        .collect();
    assert_eq!(skills_of(&r), want);
    assert_eq!(skill_files(&r), want);
}

#[test]
fn standard_writes_three_class_block_and_skeleton() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"standard\"\nharness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let t = table(&r);
    assert_eq!(str_key(&t, "change", "policy"), Some("three-class"));
    assert_eq!(str_key(&t, "change", "gate"), Some("block"));
    assert_eq!(str_key(&t, "change", "approval"), Some("branch"));
    assert!(t.get("evals").is_some());
    assert!(r.dir.join("evals/check.sh").exists());
    let harness = t.get("harness").unwrap();
    assert_eq!(harness.get("review-md"), Some(&toml::Value::Boolean(true)));
    assert_eq!(
        harness.get("protect-tests").and_then(toml::Value::as_str),
        Some("fix-branches")
    );
    assert!(harness.get("protect-approvals").is_none());
    assert!(r.dir.join("REVIEW.md").exists());
    assert_eq!(skills_of(&r), default_skills());
    assert_eq!(skill_files(&r), default_skills());
    // No note on the eval pack for `standard`.
    assert!(!out.contains("eval pack"), "{out}");
}

#[test]
fn strict_writes_base_and_protect_approvals() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"strict\"\nharness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let t = table(&r);
    assert_eq!(str_key(&t, "change", "policy"), Some("three-class"));
    assert_eq!(str_key(&t, "change", "gate"), Some("block"));
    assert_eq!(str_key(&t, "change", "approval"), Some("base"));
    let harness = t.get("harness").unwrap();
    assert_eq!(
        harness.get("protect-approvals"),
        Some(&toml::Value::Boolean(true))
    );
    assert_eq!(harness.get("review-md"), Some(&toml::Value::Boolean(true)));
    assert_eq!(skills_of(&r), default_skills());
}

#[test]
fn strict_prints_the_note_of_eval_pack_and_writes_no_pack() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"strict\"\nharness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("note: the profile `strict` uses the verdicts of the skills; run `spec-dna eval pack` to write the 62 evals of the pack into `evals/pack/` before `spec-dna eval run --ab` (docs/evals.md)"),
        "{out}"
    );
    assert!(!r.dir.join("evals/pack").exists());
    assert!(r.dir.join("evals/check.sh").exists());
    // `--json` has the note in `notes`.
    let r = repo();
    let (code, out, err) = init_with(
        &r,
        "profile = \"strict\"\nharness = \"lean\"\n",
        &["--dry-run", "--json"],
    );
    assert_eq!(code, 0, "{out}{err}");
    let notes = out.split("\"notes\":[").nth(1).expect("notes").to_string();
    let notes = notes.split("],\"warnings\"").next().unwrap();
    assert!(notes.contains("spec-dna eval pack"), "{notes}");
    // The answer `none` for the evals gives no note.
    let r = repo();
    let (_, out, _) = init_with(
        &r,
        "profile = \"strict\"\nharness = \"lean\"\nevals = \"none\"\n",
        &[],
    );
    assert!(!out.contains("eval pack"), "{out}");
}

#[test]
fn full_proposes_the_11_skills_in_each_profile() {
    for profile in ["lite", "standard", "strict"] {
        let r = repo();
        let (code, out, err) = init_with(
            &r,
            &format!("profile = \"{profile}\"\nharness = \"full\"\n"),
            &[],
        );
        assert_eq!(code, 0, "{profile}: {out}{err}");
        // The skill `accept` merged into `review` (design 0.8.0, D71), so each
        // profile has the same 11 skills.
        let want: Vec<String> = all_skills();
        assert_eq!(want.len(), 11, "{want:?}");
        assert!(!want.iter().any(|s| s == "accept"), "{want:?}");
        assert_eq!(skills_of(&r), want, "{profile}");
        assert_eq!(skill_files(&r), want, "{profile}");
    }
}

#[test]
fn the_skills_of_init_equal_the_default_of_skill_list() {
    let r = repo();
    let (code, out, err) = init_with(&r, "harness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(skills_of(&r), default_skills());
    // The files are the skills of the list, and no other.
    assert_eq!(skill_files(&r), default_skills());
}

#[test]
fn an_answer_of_a_question_replaces_the_preset() {
    let r = repo();
    let (code, out, err) = init_with(
        &r,
        "profile = \"lite\"\nharness = \"lean\"\nchange-policy = \"three-class\"\ngate = \"block\"\nharness-review-md = true\nharness-protect-tests = \"always\"\nevals = \"skeleton\"\n",
        &[],
    );
    assert_eq!(code, 0, "{out}{err}");
    let t = table(&r);
    assert_eq!(str_key(&t, "change", "policy"), Some("three-class"));
    assert_eq!(str_key(&t, "change", "gate"), Some("block"));
    assert_eq!(
        t.get("harness")
            .unwrap()
            .get("protect-tests")
            .unwrap()
            .as_str(),
        Some("always")
    );
    assert!(t.get("evals").is_some());
    assert!(r.dir.join("REVIEW.md").exists());
}

#[test]
fn reconfigure_gives_a_missing_part_the_default_of_the_profile() {
    // A `lite` file with a `[harness]` table and no `review-md`,
    // `protect-tests` or `skills`.
    let r = Repo::with_config(
        "profile = \"lite\"\n\n[change]\npolicy = \"two-class\"\ngate = \"warn\"\n\n[harness]\nlevel = \"lean\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n",
    );
    r.git(&["config", "user.email", OWNER]);
    r.commit("start");
    let (code, out, err) = run(&r, &["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let t = table(&r);
    let harness = t.get("harness").unwrap();
    assert_eq!(harness.get("review-md"), Some(&toml::Value::Boolean(false)));
    assert_eq!(
        harness.get("protect-tests").and_then(toml::Value::as_str),
        Some("off")
    );
    let want: Vec<String> = default_skills()
        .into_iter()
        .filter(|s| ["brainstorm", "write-plan", "finish"].contains(&s.as_str()))
        .collect();
    assert_eq!(skills_of(&r), want);
    assert!(!r.dir.join("REVIEW.md").exists());
}

#[test]
fn reconfigure_with_another_profile_keeps_the_values_and_prints_a_note() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"lite\"\nharness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let before = table(&r);
    r.commit("adopt spec-dna");
    let (code, out, err) = init_with(
        &r,
        "profile = \"standard\"\nharness = \"lean\"\n",
        &["--reconfigure"],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("note: the profile `standard` sets other defaults only for a new project; answer questions 4, 5, 12, 13 and 14 to change them (docs/profiles.md)"),
        "{out}"
    );
    let after = table(&r);
    // Only the profile changed.
    assert_eq!(
        after.get("profile").and_then(toml::Value::as_str),
        Some("standard")
    );
    assert_eq!(after.get("change"), before.get("change"));
    assert_eq!(after.get("evals"), before.get("evals"));
    assert_eq!(after.get("harness"), before.get("harness"));
    assert!(!r.dir.join("REVIEW.md").exists());
    // The same profile gives no note.
    let (_, out, _) = init_with(
        &r,
        "profile = \"standard\"\nharness = \"lean\"\n",
        &["--reconfigure"],
    );
    assert!(!out.contains("sets other defaults"), "{out}");
}

#[test]
fn reconfigure_to_strict_turns_branch_into_base_with_a_note_and_keeps_the_approvers() {
    let r = repo();
    let (code, out, err) = init_with(
        &r,
        "profile = \"standard\"\nharness = \"lean\"\napprovers = [\"owner@example.test\"]\n",
        &[],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        str_key(&table(&r), "change", "approval"),
        Some("branch"),
        "the start is a project with the approval in the branch"
    );
    r.commit("adopt spec-dna");
    let (code, out, err) = init_with(
        &r,
        "profile = \"strict\"\nharness = \"lean\"\n",
        &["--reconfigure"],
    );
    assert_eq!(code, 0, "{out}{err}");
    // `strict` reads the approvals of the base only, so `branch` cannot stay.
    let t = table(&r);
    assert_eq!(str_key(&t, "change", "approval"), Some("base"));
    assert_eq!(
        t["change"]["approvers"].as_array().unwrap()[0].as_str(),
        Some(OWNER),
        "the list stays"
    );
    assert_eq!(
        t["harness"].get("protect-approvals"),
        Some(&toml::Value::Boolean(true))
    );
    assert!(
        out.contains("note: the profile `strict` reads the approvals of the base only, so `init` changes `approval = \"branch\"` to `\"base\"`"),
        "{out}"
    );
    // A second run has nothing to change, so it prints no such note.
    r.commit("strict");
    let (_, out, _) = init_with(
        &r,
        "profile = \"strict\"\nharness = \"lean\"\n",
        &["--reconfigure"],
    );
    assert!(!out.contains("changes `approval = \"branch\"`"), "{out}");
}

#[test]
fn the_note_of_eval_pack_goes_when_the_pack_folder_exists() {
    let r = repo();
    let answers = "profile = \"strict\"\nharness = \"lean\"\n";
    let (code, out, err) = init_with(&r, answers, &[]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("adopt spec-dna");
    // No pack yet: `--reconfigure` repeats the note.
    let (_, out, _) = init_with(&r, answers, &["--reconfigure"]);
    assert!(out.contains("run `spec-dna eval pack`"), "{out}");
    // After `eval pack`, the folder exists and the note goes.
    r.write("evals/pack/placeholder.json", "{}\n");
    let (_, out, _) = init_with(&r, answers, &["--reconfigure"]);
    assert!(!out.contains("spec-dna eval pack"), "{out}");
}

/// The key `[evidence] reports` (design 0.8.0, D1): `standard` and `strict`
/// write `reports = []` with a comment, and `lite` writes none. `init` knows
/// no runner, so it writes no glob.
#[test]
fn standard_and_strict_write_the_key_reports_and_lite_writes_none() {
    for (profile, writes) in [("lite", false), ("standard", true), ("strict", true)] {
        let r = repo();
        let (code, out, err) = init_with(
            &r,
            &format!("profile = \"{profile}\"\nharness = \"lean\"\n"),
            &[],
        );
        assert_eq!(code, 0, "{profile}: {out}{err}");
        let text = r.read("spec-dna.toml");
        let t = table(&r);
        let reports = t.get("evidence").and_then(|e| e.get("reports"));
        if writes {
            assert_eq!(
                reports.and_then(toml::Value::as_array).map(Vec::len),
                Some(0),
                "{profile}: {text}"
            );
            assert!(text.contains("\n[evidence]\nreports = []  # "), "{text}");
            // One table `[evidence]`, and `tree-exclude` is not written.
            assert_eq!(text.matches("[evidence]").count(), 1, "{text}");
            assert!(!text.contains("tree-exclude"), "{text}");
        } else {
            assert!(t.get("evidence").is_none(), "{profile}: {text}");
        }
        // `check` accepts the project, with and without the flag.
        r.commit("adopt spec-dna");
        for args in [&["check"][..], &["check", "--reports"][..]] {
            let (code, out, err) = run(&r, args);
            assert_eq!(code, 0, "{profile} {args:?}: {out}{err}");
        }
    }
}

#[test]
fn reconfigure_keeps_the_reports_and_the_tree_exclude() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"standard\"\nharness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("spec-dna.toml").replace(
        "reports = []",
        "reports = [\"out/*.xml\"]\ntree-exclude = [\"**/*.txt\"]\ntests = [\"checks/**\"]",
    );
    r.write("spec-dna.toml", &text);
    r.commit("adopt spec-dna");
    let (code, out, err) = init_with(
        &r,
        "profile = \"standard\"\nharness = \"lean\"\n",
        &["--reconfigure"],
    );
    assert_eq!(code, 0, "{out}{err}");
    let t = table(&r);
    let list = |key: &str| -> Vec<String> {
        t["evidence"][key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(list("reports"), ["out/*.xml"]);
    assert_eq!(list("tree-exclude"), ["**/*.txt"]);
    assert_eq!(list("tests"), ["checks/**"]);
    // A profile of `lite` keeps a list that is not empty.
    let (code, out, err) = init_with(
        &r,
        "profile = \"lite\"\nharness = \"lean\"\n",
        &["--reconfigure"],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        table(&r)["evidence"]["reports"].as_array().map(Vec::len),
        Some(1)
    );
}

/// The key `[evidence] reliable-for` (design 0.8.0, D2): `strict` writes it as a
/// comment, because the key needs `reports`. `standard` and `lite` write none.
#[test]
fn strict_writes_reliable_for_as_a_comment_and_the_other_profiles_write_none() {
    for (profile, writes) in [("lite", false), ("standard", false), ("strict", true)] {
        let r = repo();
        let (code, out, err) = init_with(
            &r,
            &format!("profile = \"{profile}\"\nharness = \"lean\"\n"),
            &[],
        );
        assert_eq!(code, 0, "{profile}: {out}{err}");
        let text = r.read("spec-dna.toml");
        assert_eq!(
            text.contains("# reliable-for = \"higher-risk\""),
            writes,
            "{profile}: {text}"
        );
        // It is a comment: the table has no key, and `reliable-runs` is absent.
        assert!(!text.contains("\nreliable-for"), "{profile}: {text}");
        assert!(!text.contains("reliable-runs"), "{profile}: {text}");
        let t = table(&r);
        assert!(
            t.get("evidence")
                .and_then(|e| e.get("reliable-for"))
                .is_none(),
            "{profile}: {text}"
        );
        // The comment is in the table `[evidence]`, under `reports`.
        if writes {
            let at = text.find("reports = []").expect("reports");
            assert!(text[at..].contains("# reliable-for"), "{text}");
            assert!(
                text.contains("\"Proof levels and the proof debt\""),
                "{text}"
            );
        }
        r.commit("adopt spec-dna");
        for args in [&["check"][..], &["check", "--reports"][..]] {
            let (code, out, err) = run(&r, args);
            assert_eq!(code, 0, "{profile} {args:?}: {out}{err}");
        }
    }
}

#[test]
fn reconfigure_keeps_reliable_for_and_reliable_runs() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"strict\"\nharness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("spec-dna.toml").replace(
        "reports = []",
        "reports = [\"out/*.xml\"]\nreliable-runs = 5\nreliable-for = \"all\"",
    );
    r.write("spec-dna.toml", &text);
    r.commit("adopt spec-dna");
    for profile in ["strict", "standard"] {
        let (code, out, err) = init_with(
            &r,
            &format!("profile = \"{profile}\"\nharness = \"lean\"\n"),
            &["--reconfigure"],
        );
        assert_eq!(code, 0, "{profile}: {out}{err}");
        let t = table(&r);
        let ev = &t["evidence"];
        assert_eq!(ev["reliable-runs"].as_integer(), Some(5), "{profile}");
        assert_eq!(ev["reliable-for"].as_str(), Some("all"), "{profile}");
        let key_lines = r
            .read("spec-dna.toml")
            .lines()
            .filter(|l| l.starts_with("reliable-for"))
            .count();
        assert_eq!(key_lines, 1);
    }
}

/// The key `[change] higher-risk-acceptors` (design 0.8.0, D3 item 7): `strict`
/// writes 2, `standard` and `lite` write none.
#[test]
fn strict_writes_two_higher_risk_acceptors_and_the_other_profiles_write_none() {
    for (profile, want) in [("lite", None), ("standard", None), ("strict", Some(2))] {
        let r = repo();
        let (code, out, err) = init_with(
            &r,
            &format!("profile = \"{profile}\"\nharness = \"lean\"\n"),
            &[],
        );
        assert_eq!(code, 0, "{profile}: {out}{err}");
        let t = table(&r);
        let got = t
            .get("change")
            .and_then(|c| c.get("higher-risk-acceptors"))
            .and_then(toml::Value::as_integer);
        assert_eq!(got, want, "{profile}: {}", r.read("spec-dna.toml"));
        r.commit("adopt spec-dna");
        let (code, out, err) = run(&r, &["check"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
    }
}

#[test]
fn reconfigure_keeps_max_record_bytes() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"standard\"\nharness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("spec-dna.toml").replace(
        "[change]  # the change process (docs/config.md)\n",
        "[change]  # the change process (docs/config.md)\nmax-record-bytes = 32768\n",
    );
    assert!(text.contains("max-record-bytes = 32768\n"), "{text}");
    r.write("spec-dna.toml", &text);
    r.commit("adopt spec-dna");

    let (code, out, err) = init_with(
        &r,
        "profile = \"standard\"\nharness = \"lean\"\n",
        &["--reconfigure"],
    );

    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        table(&r)["change"]["max-record-bytes"].as_integer(),
        Some(32768)
    );
}

#[test]
fn reconfigure_keeps_higher_risk_acceptors() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"strict\"\nharness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r
        .read("spec-dna.toml")
        .replace("higher-risk-acceptors = 2", "higher-risk-acceptors = 3");
    r.write("spec-dna.toml", &text);
    r.commit("adopt spec-dna");
    for profile in ["strict", "standard"] {
        let (code, out, err) = init_with(
            &r,
            &format!("profile = \"{profile}\"\nharness = \"lean\"\n"),
            &["--reconfigure"],
        );
        assert_eq!(code, 0, "{profile}: {out}{err}");
        let t = table(&r);
        assert_eq!(
            t["change"]["higher-risk-acceptors"].as_integer(),
            Some(3),
            "{profile}"
        );
        assert_eq!(
            r.read("spec-dna.toml")
                .matches("higher-risk-acceptors")
                .count(),
            1
        );
    }
}

/// The key `[change] invariants` (design 0.8.0, D6): `strict` writes `true`,
/// `standard` and `lite` write none.
#[test]
fn strict_writes_the_key_invariants_and_the_other_profiles_write_none() {
    for (profile, want) in [("lite", None), ("standard", None), ("strict", Some(true))] {
        let r = repo();
        let (code, out, err) = init_with(
            &r,
            &format!("profile = \"{profile}\"\nharness = \"lean\"\n"),
            &[],
        );
        assert_eq!(code, 0, "{profile}: {out}{err}");
        let got = table(&r)
            .get("change")
            .and_then(|c| c.get("invariants"))
            .and_then(toml::Value::as_bool);
        assert_eq!(got, want, "{profile}: {}", r.read("spec-dna.toml"));
        r.commit("adopt spec-dna");
        let (code, out, err) = run(&r, &["check"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
    }
}

#[test]
fn reconfigure_keeps_the_key_invariants_as_the_file_sets_it() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"strict\"\nharness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("adopt spec-dna");
    // `standard` with the key that `strict` wrote: the key stays.
    let (code, out, err) = init_with(
        &r,
        "profile = \"standard\"\nharness = \"lean\"\n",
        &["--reconfigure"],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(table(&r)["change"]["invariants"].as_bool(), Some(true));
    assert_eq!(r.read("spec-dna.toml").matches("invariants").count(), 1);
    // A file that sets `false` keeps `false` in `strict`.
    let text = r
        .read("spec-dna.toml")
        .replace("invariants = true", "invariants = false");
    r.write("spec-dna.toml", &text);
    r.commit("turn the key off");
    let (code, out, err) = init_with(
        &r,
        "profile = \"strict\"\nharness = \"lean\"\n",
        &["--reconfigure"],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(table(&r)["change"]["invariants"].as_bool(), Some(false));
}

/// The area budget (design 0.8.0, D55) of a file: its `[budgets.area]` as 2
/// numbers.
fn area_budget(r: &Repo) -> Option<(i64, i64)> {
    let t = table(r);
    let a = t.get("budgets")?.get("area")?;
    Some((a.get("soft")?.as_integer()?, a.get("hard")?.as_integer()?))
}

/// `standard` writes `[budgets.area]` with 60,000 and 120,000, `strict` with
/// 40,000 and 80,000, and `lite` writes none. The budget level scales it as it
/// scales the budget of a type, and `off` writes none.
#[test]
fn a_new_project_gets_the_area_budget_of_its_profile_and_budget_level() {
    for (profile, level, want) in [
        ("lite", "default", None),
        ("standard", "default", Some((60_000, 120_000))),
        ("strict", "default", Some((40_000, 80_000))),
        ("standard", "relaxed", Some((120_000, 240_000))),
        ("standard", "tight", Some((30_000, 60_000))),
        ("standard", "off", None),
        ("strict", "off", None),
    ] {
        let r = repo();
        let (code, out, err) = init_with(
            &r,
            &format!("profile = \"{profile}\"\nharness = \"lean\"\nbudgets = \"{level}\"\n"),
            &[],
        );
        assert_eq!(code, 0, "{profile} {level}: {out}{err}");
        let text = r.read("spec-dna.toml");
        assert_eq!(area_budget(&r), want, "{profile} {level}: {text}");
        assert_eq!(
            text.matches("[budgets.area]").count(),
            usize::from(want.is_some()),
            "{profile} {level}: {text}"
        );
        // `check` accepts the new project.
        r.commit("adopt spec-dna");
        let (code, out, err) = run(&r, &["check"]);
        assert_eq!(code, 0, "{profile} {level}: {out}{err}");
    }
}

/// `--reconfigure` keeps the table of the file with its values, writes none
/// for a file that has none, and never writes it twice.
#[test]
fn reconfigure_keeps_the_area_budget_and_adds_none() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"standard\"\nharness = \"lean\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r
        .read("spec-dna.toml")
        .replace("hard = 120000", "hard = 99000");
    r.write("spec-dna.toml", &text);
    r.commit("adopt spec-dna");
    // The budget level scales the tables of the types. It never changes the
    // table of the area.
    for level in ["default", "default", "relaxed", "tight", "off", "default"] {
        let (code, out, err) = init_with(
            &r,
            &format!("profile = \"standard\"\nharness = \"lean\"\nbudgets = \"{level}\"\n"),
            &["--reconfigure"],
        );
        assert_eq!(code, 0, "{level}: {out}{err}");
        assert_eq!(area_budget(&r), Some((60_000, 99_000)), "{level}");
        assert_eq!(
            r.read("spec-dna.toml").matches("[budgets.area]").count(),
            1,
            "{level}"
        );
    }
    // A file of another profile keeps it too.
    let (code, out, err) = init_with(
        &r,
        "profile = \"lite\"\nharness = \"lean\"\nbudgets = \"relaxed\"\n",
        &["--reconfigure"],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(area_budget(&r), Some((60_000, 99_000)));
    // A file with no table gets none: the table is for a new project.
    let text = r.read("spec-dna.toml");
    let at = text.find("\n[budgets.area]").unwrap();
    let end = text[at + 1..]
        .find("\n\n")
        .map_or(text.len(), |i| at + 1 + i);
    r.write("spec-dna.toml", &format!("{}{}", &text[..at], &text[end..]));
    r.commit("drop the area budget");
    assert_eq!(area_budget(&r), None);
    let (code, out, err) = init_with(
        &r,
        "profile = \"standard\"\nharness = \"lean\"\n",
        &["--reconfigure"],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(area_budget(&r), None, "{}", r.read("spec-dna.toml"));
}

/// The key `[evals] min-free-mib` (D100). `init` writes none, so `--reconfigure`
/// keeps a value that is not the default, and writes the key at most once.
#[test]
fn reconfigure_keeps_min_free_mib_when_it_is_not_the_default() {
    let r = repo();
    let answers = "profile = \"standard\"\nharness = \"lean\"\nevals = \"skeleton\"\n";
    let (code, out, err) = init_with(&r, answers, &[]);
    assert_eq!(code, 0, "{out}{err}");
    let fresh = r.read("spec-dna.toml");
    assert!(fresh.contains("\n[evals]"), "{fresh}");
    assert!(!fresh.contains("min-free-mib"), "{fresh}");
    r.commit("adopt spec-dna");
    for value in [0_i64, 512, 20_000] {
        let text = r.read("spec-dna.toml");
        let at = text.find("\n[evals]").unwrap() + 1;
        let line_end = at + text[at..].find('\n').unwrap() + 1;
        let rest: String = text[line_end..]
            .split_inclusive('\n')
            .filter(|l| !l.starts_with("min-free-mib"))
            .collect();
        r.write(
            "spec-dna.toml",
            &format!("{}min-free-mib = {value}\n{rest}", &text[..line_end]),
        );
        r.commit("set the floor");
        for round in 1..=2 {
            let (code, out, err) = init_with(&r, answers, &["--reconfigure"]);
            assert_eq!(code, 0, "{value} {round}: {out}{err}");
            let new = r.read("spec-dna.toml");
            assert_eq!(
                table(&r)["evals"]
                    .get("min-free-mib")
                    .and_then(|v| v.as_integer()),
                Some(value),
                "{value} {round}: {new}"
            );
            assert_eq!(new.matches("min-free-mib").count(), 1, "{new}");
        }
        r.commit("reconfigure");
    }
    // The default value needs no line.
    let text = r
        .read("spec-dna.toml")
        .replace("min-free-mib = 20000", "min-free-mib = 2048");
    r.write("spec-dna.toml", &text);
    r.commit("the default");
    let (code, out, err) = init_with(&r, answers, &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    let new = r.read("spec-dna.toml");
    assert!(!new.contains("min-free-mib"), "{new}");
}

/// The key `[change] acceptance-for` (design 0.8.0, D70). `init` writes none,
/// so `--reconfigure` keeps the value that the file sets, also a value that is
/// the default of the profile. It never writes the key twice.
#[test]
fn reconfigure_keeps_the_key_acceptance_for_in_each_profile() {
    for profile in ["lite", "standard", "strict"] {
        for value in ["none", "higher-risk", "all"] {
            let r = repo();
            let answers = format!("profile = \"{profile}\"\nharness = \"lean\"\n");
            let (code, out, err) = init_with(&r, &answers, &[]);
            assert_eq!(code, 0, "{profile} {value}: {out}{err}");
            assert!(!r.read("spec-dna.toml").contains("acceptance-for"));
            let text = r.read("spec-dna.toml").replace(
                "\nmax-fanout = 8",
                &format!("\nacceptance-for = \"{value}\"\nmax-fanout = 8"),
            );
            r.write("spec-dna.toml", &text);
            r.commit("set the key");
            for round in 1..=2 {
                let (code, out, err) = init_with(&r, &answers, &["--reconfigure"]);
                assert_eq!(code, 0, "{profile} {value} {round}: {out}{err}");
                assert_eq!(
                    table(&r)["change"]["acceptance-for"].as_str(),
                    Some(value),
                    "{profile} {value} {round}: {}",
                    r.read("spec-dna.toml")
                );
                assert_eq!(
                    r.read("spec-dna.toml").matches("acceptance-for").count(),
                    1,
                    "{profile} {value} {round}"
                );
            }
        }
    }
}

/// Reads the value at a dotted path of a TOML table. No key of the path has a
/// dot.
fn at<'a>(t: &'a toml::Table, path: &str) -> Option<&'a toml::Value> {
    let mut keys = path.split('.');
    let mut v = t.get(keys.next()?)?;
    for k in keys {
        v = v.get(k)?;
    }
    Some(v)
}

/// Each key that 0.8.0 added and that `init` does not ask for (the list is
/// `schema/spec-dna.schema.json` against the tag `v0.7.1`, and the groups of
/// `[rules]`, `[layers.summaries]` and `[owners]`). A value that a person set
/// survives `init --reconfigure` in each profile, and a second run changes
/// nothing.
#[test]
fn reconfigure_keeps_each_key_that_0_8_0_added() {
    use toml::Value;
    let s = |x: &str| Value::String(x.to_string());
    let list = |xs: &[&str]| Value::Array(xs.iter().map(|x| s(x)).collect());
    let keys: Vec<(&str, Value)> = vec![
        ("change.acceptance-for", s("none")),
        ("change.higher-risk-acceptors", Value::Integer(3)),
        ("change.invariants", Value::Boolean(true)),
        ("change.max-task-files", Value::Integer(5)),
        ("owners.src/**", list(&["security"])),
        ("budgets.area.soft", Value::Integer(111)),
        ("budgets.area.hard", Value::Integer(222)),
        ("budgets.summary.soft", Value::Integer(33)),
        ("budgets.summary.hard", Value::Integer(44)),
        ("evidence.reports", list(&["reports/**/*.xml"])),
        ("evidence.reliable-runs", Value::Integer(4)),
        ("evidence.reliable-for", s("all")),
        ("evidence.tree-exclude", list(&["**/*.txt"])),
        ("rules.acceptance", s("off")),
        ("rules.rollup", s("warning")),
        ("rules.area-budget", s("off")),
        ("rules.proof", s("off")),
        ("rules.reports", s("off")),
        ("layers.summaries.types", list(&["summary"])),
        ("harness.roles.acceptor.claude-code", s("sonnet")),
        ("harness.roles.acceptor.effort", s("low")),
        ("harness.roles.acceptor.advisor", Value::Boolean(true)),
    ];
    let mut report = Vec::new();
    for profile in ["lite", "standard", "strict"] {
        let r = repo();
        let answers = format!("profile = \"{profile}\"\nharness = \"lean\"\n");
        r.write("docs/a.md", "# A\n\nText.\n");
        r.write(
            "spec-dna.toml",
            &format!(
                "spec-dna = \"{VERSION}\"\nprofile = \"{profile}\"\n\n[change]\npolicy = \"three-class\"\ngate = \"warn\"\nacceptance-for = \"none\"\nhigher-risk-acceptors = 3\ninvariants = true\nmax-task-files = 5\n\n[owners]\n\"src/**\" = [\"security\"]\n\n[budgets.area]\nsoft = 111\nhard = 222\n\n[budgets.summary]\nsoft = 33\nhard = 44\n\n[evidence]\nreports = [\"reports/**/*.xml\"]\nreliable-runs = 4\nreliable-for = \"all\"\ntree-exclude = [\"**/*.txt\"]\n\n[rules]\nacceptance = \"off\"\nrollup = \"warning\"\narea-budget = \"off\"\nproof = \"off\"\nreports = \"off\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\n\n[layers.summaries]\ntypes = [\"summary\"]\n\n[harness]\nlevel = \"lean\"\n\n[harness.roles]\nacceptor = {{ claude-code = \"sonnet\", effort = \"low\", advisor = true }}\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
            ),
        );
        r.commit("set the keys");
        let mut first = String::new();
        for round in 1..=2 {
            let (code, out, err) = init_with(&r, &answers, &["--reconfigure"]);
            assert_eq!(code, 0, "{profile} {round}: {out}{err}");
            let got = table(&r);
            let lost: Vec<&str> = keys
                .iter()
                .filter(|(path, v)| at(&got, path) != Some(v))
                .map(|(path, _)| *path)
                .collect();
            if !lost.is_empty() {
                report.push(format!("{profile} {round}: {lost:?}"));
            }
            if round == 1 {
                first = r.read("spec-dna.toml");
            } else {
                assert_eq!(r.read("spec-dna.toml"), first, "{profile}: second run");
            }
        }
    }
    assert_eq!(
        report,
        Vec::<String>::new(),
        "keys that `--reconfigure` lost"
    );
}

/// A value of the role `acceptor` that a person set stays when the configuration
/// has no such role: the profile `lite`, or a skill list with no `review`. It
/// comes back into use with the skill. A new project writes no entry then.
#[test]
fn reconfigure_keeps_the_acceptor_entry_where_the_role_is_not_in_use() {
    for (profile, skills) in [
        ("standard", "[\"brainstorm\"]"),
        ("strict", "[]"),
        ("lite", "[\"brainstorm\"]"),
    ] {
        let r = repo();
        let answers = format!("profile = \"{profile}\"\nharness = \"lean\"\n");
        r.write("docs/a.md", "# A\n\nText.\n");
        r.write(
            "spec-dna.toml",
            &format!(
                "spec-dna = \"{VERSION}\"\nprofile = \"{profile}\"\n\n[harness]\nlevel = \"lean\"\nskills = {skills}\n\n[harness.roles]\nacceptor = {{ claude-code = \"sonnet\", effort = \"low\" }}\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
            ),
        );
        r.commit("set the role");
        let (code, out, err) = init_with(&r, &answers, &["--reconfigure"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        let t = table(&r);
        assert_eq!(
            at(&t, "harness.roles.acceptor.claude-code").and_then(toml::Value::as_str),
            Some("sonnet"),
            "{profile}: {}",
            r.read("spec-dna.toml")
        );
        assert!(
            !r.dir.join(".claude/agents/acceptor.md").exists(),
            "{profile}: the role is not in use, so it has no file"
        );
        r.commit("reconfigure");
        let (code, out, err) = run(&r, &["check"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
    }
}

// ---- The key `advisor` of the acceptor (design 0.8.0, D81) ----

/// The line that `acceptor.md` has with `advisor = false` (D81 item 4).
const NO_ADVISOR: &str = "Advisor: do not consult the advisor in this task. This rule has priority over each project instruction that tells you to consult the advisor.";

const ACCEPTOR_FILE: &str = ".claude/agents/acceptor.md";

/// `[harness.roles] acceptor.advisor` of `spec-dna.toml`.
fn advisor_key(r: &Repo) -> Option<bool> {
    at(&table(r), "harness.roles.acceptor.advisor").and_then(toml::Value::as_bool)
}

/// The number of lines of `acceptor.md` that are the line of the key, or
/// `None` if the file does not exist.
fn advisor_lines(r: &Repo) -> Option<usize> {
    fs::read_to_string(r.dir.join(ACCEPTOR_FILE))
        .ok()
        .map(|t| t.matches(NO_ADVISOR).count())
}

/// The profile answers of a project at the level `lean`.
fn answers_of(profile: &str) -> String {
    format!("profile = \"{profile}\"\nharness = \"lean\"\n")
}

/// The test of the owner (Q54). `init` writes the default of each profile: the
/// key and the text of the agent `acceptor`.
#[test]
fn each_profile_writes_the_advisor_of_the_acceptor() {
    assert_eq!(NO_ADVISOR.len(), 141);
    for (profile, key, lines) in [
        ("lite", None, None),
        ("standard", Some(false), Some(1)),
        ("strict", Some(true), Some(0)),
    ] {
        let r = repo();
        let (code, out, err) = init_with(&r, &answers_of(profile), &[]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        assert_eq!(
            advisor_key(&r),
            key,
            "{profile}: {}",
            r.read("spec-dna.toml")
        );
        assert_eq!(advisor_lines(&r), lines, "{profile}");
        if profile == "lite" {
            // The role does not exist: no entry and no file, as in 0.7.1.
            assert!(
                at(&table(&r), "harness.roles.acceptor").is_none(),
                "{}",
                r.read("spec-dna.toml")
            );
        }
        let (code, out, err) = run(&r, &["check"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
    }
}

/// `--reconfigure` keeps the key, also a value that is the default of the
/// profile, and it never writes the key twice. A file with the entry and no key
/// gets the default of its profile.
#[test]
fn reconfigure_keeps_the_advisor_of_the_acceptor_in_each_profile() {
    for profile in ["standard", "strict"] {
        let default = profile == "strict";
        for value in [true, false] {
            let r = repo();
            let answers = answers_of(profile);
            let (code, out, err) = init_with(&r, &answers, &[]);
            assert_eq!(code, 0, "{profile} {value}: {out}{err}");
            let text = r.read("spec-dna.toml").replace(
                &format!("advisor = {default}"),
                &format!("advisor = {value}"),
            );
            r.write("spec-dna.toml", &text);
            r.commit("set the key");
            for round in 1..=2 {
                let (code, out, err) = init_with(&r, &answers, &["--reconfigure"]);
                assert_eq!(code, 0, "{profile} {value} {round}: {out}{err}");
                assert_eq!(advisor_key(&r), Some(value), "{profile} {value} {round}");
                assert_eq!(
                    r.read("spec-dna.toml").matches(", advisor = ").count(),
                    1,
                    "{profile} {value} {round}"
                );
                assert_eq!(
                    advisor_lines(&r),
                    Some(usize::from(!value)),
                    "{profile} {value} {round}"
                );
            }
        }
        // A file of the release candidate: the entry has no key.
        let r = repo();
        let answers = answers_of(profile);
        let (code, out, err) = init_with(&r, &answers, &[]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        let text = r
            .read("spec-dna.toml")
            .replace(&format!(", advisor = {default}"), "");
        r.write("spec-dna.toml", &text);
        r.commit("remove the key");
        let mut first = String::new();
        for round in 1..=2 {
            let (code, out, err) = init_with(&r, &answers, &["--reconfigure"]);
            assert_eq!(code, 0, "{profile} {round}: {out}{err}");
            assert_eq!(advisor_key(&r), Some(default), "{profile} {round}");
            if round == 1 {
                first = r.read("spec-dna.toml");
            } else {
                assert_eq!(r.read("spec-dna.toml"), first, "{profile}: second run");
            }
        }
    }
}

/// A new answer to question 1 moves a value that is the default of the old
/// profile to the default of the new profile (D81 item 7). Another value stays.
#[test]
fn reconfigure_with_another_profile_moves_a_default_advisor() {
    let r = repo();
    let (code, out, err) = init_with(&r, &answers_of("standard"), &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(advisor_key(&r), Some(false));
    r.commit("adopt spec-dna");
    // `standard` to `strict`: the default `false` becomes `true`.
    let (code, out, err) = init_with(&r, &answers_of("strict"), &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(advisor_key(&r), Some(true), "{}", r.read("spec-dna.toml"));
    assert_eq!(advisor_lines(&r), Some(0));
    // A second run with the same profile changes nothing.
    let first = r.read("spec-dna.toml");
    let (code, out, err) = init_with(&r, &answers_of("strict"), &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read("spec-dna.toml"), first);
    r.commit("strict");
    // The way back: `true` becomes `false`, and the line returns.
    let (code, out, err) = init_with(&r, &answers_of("standard"), &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(advisor_key(&r), Some(false), "{}", r.read("spec-dna.toml"));
    assert_eq!(advisor_lines(&r), Some(1));
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");

    // A value that is not the default of the old profile stays: `true` in a
    // `standard` file stays in `strict`.
    let r = repo();
    let (code, out, err) = init_with(&r, &answers_of("standard"), &[]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r
        .read("spec-dna.toml")
        .replace("advisor = false", "advisor = true");
    r.write("spec-dna.toml", &text);
    r.commit("set the key");
    let (code, out, err) = init_with(&r, &answers_of("strict"), &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(advisor_key(&r), Some(true));
    assert_eq!(advisor_lines(&r), Some(0));
    // The file is now the same as a `strict` file with the default, so the way
    // back moves the value: a file holds no mark of the person (D81 item 7).
    let fresh = repo();
    let (code, out, err) = init_with(&fresh, &answers_of("strict"), &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        at(&table(&r), "harness.roles.acceptor"),
        at(&table(&fresh), "harness.roles.acceptor")
    );
    assert_eq!(r.read(ACCEPTOR_FILE), fresh.read(ACCEPTOR_FILE));
    r.commit("strict");
    let (code, out, err) = init_with(&r, &answers_of("standard"), &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(advisor_key(&r), Some(false));

    // `false` in a `strict` file is not the default of `strict`: it stays.
    let r = repo();
    let (code, out, err) = init_with(&r, &answers_of("strict"), &[]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r
        .read("spec-dna.toml")
        .replace("advisor = true", "advisor = false");
    r.write("spec-dna.toml", &text);
    r.commit("set the key");
    let (code, out, err) = init_with(&r, &answers_of("standard"), &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(advisor_key(&r), Some(false));
    assert_eq!(advisor_lines(&r), Some(1));
}

/// A `lite` file with a kept entry (a model of a person) and `advisor = true`
/// keeps the value when the answer to question 1 is `standard` (D81 item 7: `lite`
/// has no default to move). It keeps it also when the skill `review` returns.
#[test]
fn reconfigure_from_lite_keeps_the_advisor_of_a_kept_entry() {
    let file = |skills: &str| {
        format!(
            "spec-dna = \"{VERSION}\"\nprofile = \"lite\"\n\n[harness]\nlevel = \"lean\"\nskills = {skills}\n\n[harness.roles]\nacceptor = {{ claude-code = \"sonnet\", effort = \"high\", advisor = true }}\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
        )
    };
    let answers = answers_of("standard");
    let want = Some(true);
    // Without `review`, the role does not exist: the entry stays, with no file.
    let r = repo();
    r.write("docs/a.md", "# A\n\nText.\n");
    r.write("spec-dna.toml", &file("[\"brainstorm\"]"));
    r.commit("set the role");
    let (code, out, err) = init_with(&r, &answers, &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(advisor_key(&r), want, "{}", r.read("spec-dna.toml"));
    assert_eq!(
        at(&table(&r), "harness.roles.acceptor.claude-code").and_then(toml::Value::as_str),
        Some("sonnet")
    );
    assert_eq!(advisor_lines(&r), None);
    // The skill `review` returns: the file has no line, and `check` is clean.
    r.write(
        "spec-dna.toml",
        &r.read("spec-dna.toml")
            .replace("skills = [\"brainstorm\"]", "skills = [\"review\"]"),
    );
    r.commit("add review");
    let (code, out, err) = init_with(&r, &answers, &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(advisor_key(&r), want, "{}", r.read("spec-dna.toml"));
    assert_eq!(advisor_lines(&r), Some(0));
    r.commit("reconfigure");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    // With `review` in the list at once, the role appears with the answer
    // `standard`, and the value is not the default of `lite` to move.
    let r = repo();
    r.write("docs/a.md", "# A\n\nText.\n");
    r.write("spec-dna.toml", &file("[\"review\"]"));
    r.commit("set the role");
    let (code, out, err) = init_with(&r, &answers, &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(advisor_key(&r), want, "{}", r.read("spec-dna.toml"));
    assert_eq!(advisor_lines(&r), Some(0));
}

/// Where the role `acceptor` does not exist, the key `advisor` alone never
/// keeps the entry (D81 item 8). A model or an effort of a person keeps it, with
/// its key.
#[test]
fn reconfigure_drops_an_entry_with_no_effect_that_holds_only_the_advisor() {
    let skills_of_file = |r: &Repo, list: &str| {
        let text = r.read("spec-dna.toml");
        let line = text
            .lines()
            .find(|l| l.starts_with("skills = "))
            .unwrap()
            .to_string();
        r.write(
            "spec-dna.toml",
            &text.replace(&line, &format!("skills = {list}")),
        );
        r.commit("set the skills");
    };
    // The skill `review` goes: the default entry goes too, with its key.
    for (profile, value) in [("standard", false), ("standard", true), ("strict", true)] {
        let r = repo();
        let answers = answers_of(profile);
        let (code, out, err) = init_with(&r, &answers, &[]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        let text = r.read("spec-dna.toml").replace(
            &format!("advisor = {}", profile == "strict"),
            &format!("advisor = {value}"),
        );
        r.write("spec-dna.toml", &text);
        skills_of_file(&r, "[\"brainstorm\"]");
        let (code, out, err) = init_with(&r, &answers, &["--reconfigure"]);
        assert_eq!(code, 0, "{profile} {value}: {out}{err}");
        let t = table(&r);
        assert!(
            at(&t, "harness.roles.acceptor").is_none(),
            "{profile} {value}: {}",
            r.read("spec-dna.toml")
        );
        assert_eq!(advisor_lines(&r), None, "{profile} {value}");
    }
    // A model of a person keeps the entry with both values.
    let r = repo();
    let answers = answers_of("standard");
    let (code, out, err) = init_with(&r, &answers, &[]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("spec-dna.toml").replace(
        "claude-code = \"opus\", effort = \"high\", advisor = false",
        "claude-code = \"sonnet\", effort = \"high\", advisor = true",
    );
    r.write("spec-dna.toml", &text);
    skills_of_file(&r, "[\"brainstorm\"]");
    let (code, out, err) = init_with(&r, &answers, &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    let t = table(&r);
    assert_eq!(
        at(&t, "harness.roles.acceptor.claude-code").and_then(toml::Value::as_str),
        Some("sonnet")
    );
    assert_eq!(advisor_key(&r), Some(true));
    // A `strict` file that moves to `lite` loses the entry.
    let r = repo();
    let (code, out, err) = init_with(&r, &answers_of("strict"), &[]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("adopt spec-dna");
    let (code, out, err) = init_with(&r, &answers_of("lite"), &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        at(&table(&r), "harness.roles.acceptor").is_none(),
        "{}",
        r.read("spec-dna.toml")
    );
}

/// The warning of D97: the advisor is on, and no change has a class.
const NO_CLASS_WARNING: &str = "warning: the advisor is on, and the policy `none` has no change of class `higher-risk`, so the model-team line asks for no consult; write advisor=none, or choose the policy three-class or two-class";

#[test]
fn the_advisor_with_the_policy_none_gives_a_warning() {
    let r = repo();
    let answers = "change-policy = \"none\"\nharness-models = [\"advisor=fable\"]\n";
    let (code, out, err) = init_with(&r, answers, &["--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(NO_CLASS_WARNING), "{out}");
    let (code, out, err) = init_with(&r, answers, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(NO_CLASS_WARNING), "{out}");
    // A plain `init` on the configuration gives the warning too.
    let (code, out, err) = run(&r, &["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(NO_CLASS_WARNING), "{out}");
}

#[test]
fn no_advisor_or_a_change_policy_gives_no_warning_of_the_advisor() {
    for answers in [
        "change-policy = \"three-class\"\nharness-models = [\"advisor=fable\"]\n",
        "change-policy = \"two-class\"\nharness-models = [\"advisor=fable\"]\n",
        "change-policy = \"none\"\nharness-models = [\"advisor=none\"]\n",
        "change-policy = \"none\"\nharness = \"none\"\n",
    ] {
        let r = repo();
        let (code, out, err) = init_with(&r, answers, &[]);
        assert_eq!(code, 0, "{answers}: {out}{err}");
        assert!(!out.contains("has no change of class"), "{answers}: {out}");
        let (code, out, err) = run(&r, &["init"]);
        assert_eq!(code, 0, "{answers}: {out}{err}");
        assert!(!out.contains("has no change of class"), "{answers}: {out}");
    }
}

// ---- The advisor of a new project (design 0.8.1, D97) ----

/// The row of the role `advisor` of a new project of `lite` or `standard`.
const NO_ADVISOR_ROW: &str =
    "\nadvisor = { claude-code = \"none\", agent = \"opus\", effort = \"xhigh\" }\n";

/// The row of the role `advisor` of a new project of `strict`.
const ADVISOR_ROW: &str =
    "\nadvisor = { claude-code = \"fable\", agent = \"opus\", effort = \"xhigh\" }\n";

const FALLBACK: &str = ".claude/agents/fallback-advisor.md";

fn harness_golden(name: &str) -> String {
    let p = format!("{}/tests/golden/harness/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"))
}

/// The project has no row, no setting, no file and no sentence of the advisor.
fn assert_no_advisor(r: &Repo, profile: &str) {
    let cfg = r.read("spec-dna.toml");
    assert!(cfg.contains(NO_ADVISOR_ROW), "{profile}:\n{cfg}");
    assert!(!r.dir.join(FALLBACK).exists(), "{profile}: {FALLBACK}");
    let settings = r.read(".claude/settings.json");
    assert!(!settings.contains("advisorModel"), "{profile}:\n{settings}");
    let claude = r.read("CLAUDE.md");
    for gone in ["advisor", "consult"] {
        assert!(!claude.contains(gone), "{profile}: {gone}\n{claude}");
    }
}

#[test]
fn a_new_standard_project_has_no_advisor() {
    let r = repo();
    let (code, out, err) = run(&r, &["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_no_advisor(&r, "standard");
    assert_eq!(
        r.read(".claude/settings.json"),
        harness_golden("settings-standard.json")
    );
    let page = harness_golden("model-team-no-advisor.md");
    assert_eq!(
        normalize_marker(&r.read(".claude/agents/model-team.md")),
        page
    );
    assert_eq!(md_lint(&page), [], "model-team-no-advisor.md");
    r.commit("adopt spec-dna");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    // The same in `lite`.
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"lite\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_no_advisor(&r, "lite");
}

#[test]
fn a_new_strict_project_has_the_advisor() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"strict\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert!(cfg.contains(ADVISOR_ROW), "{cfg}");
    assert!(r.dir.join(FALLBACK).exists(), "{out}");
    let settings = r.read(".claude/settings.json");
    assert!(
        settings.contains("\"advisorModel\": \"fable\""),
        "{settings}"
    );
    let claude = r.read("CLAUDE.md");
    assert!(claude.contains("Consult the advisor only"), "{claude}");
    // With the advisor, the restart line is the line of 0.8.0.
    assert!(
        out.contains(
            "\nRestart Claude Code. Then check: the header shows the main model, /advisor shows the advisor, and @ lists the agents.\n"
        ),
        "{out}"
    );
}

// ---- The keys of the 3 hooks (harness additions of 0.8.1) ----

/// The keys `subagent-card` and `fix-limit` of the file.
fn report_keys(r: &Repo) -> (Option<bool>, Option<i64>) {
    let t = table(r);
    let h = t.get("harness").unwrap();
    (
        h.get("subagent-card").and_then(toml::Value::as_bool),
        h.get("fix-limit").and_then(toml::Value::as_integer),
    )
}

/// Replaces the harness keys `from` of the file with `to`, and commits.
fn set_keys(r: &Repo, from: &str, to: &str) {
    let cfg = r.read("spec-dna.toml");
    assert_eq!(cfg.matches(from).count(), 1, "{from}\n{cfg}");
    r.write("spec-dna.toml", &cfg.replace(from, to));
    r.commit("set the keys");
}

#[test]
fn a_new_project_gets_the_report_keys_of_its_profile() {
    for (profile, card, limit) in [
        ("lite", false, 0),
        ("standard", true, 3),
        ("strict", true, 3),
    ] {
        for level in ["lean", "full"] {
            let r = repo();
            let answers = format!("profile = \"{profile}\"\nharness = \"{level}\"\n");
            let (code, out, err) = init_with(&r, &answers, &[]);
            assert_eq!(code, 0, "{profile} {level}: {out}{err}");
            assert_eq!(
                report_keys(&r),
                (Some(card), Some(limit)),
                "{profile} {level}"
            );
            let settings = r.read(".claude/settings.json");
            assert_eq!(settings.contains("spec-dna hook subagent-card"), card);
            assert_eq!(settings.contains("spec-dna hook return-state"), card);
            assert_eq!(settings.contains("spec-dna hook fix-limit"), limit > 0);
        }
    }
    // The level `none` writes no key.
    let r = repo();
    let (code, out, err) = init_with(&r, "harness = \"none\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert!(
        !cfg.contains("subagent-card") && !cfg.contains("fix-limit"),
        "{cfg}"
    );
}

#[test]
fn reconfigure_keeps_the_report_keys_of_the_file() {
    const NEW: &str = "subagent-card = true\nfix-limit = 3\n";
    // The keys of a new project stay with another profile, and with no flag.
    let r = project_of("standard");
    reconfigure(&r, "profile = \"lite\"\n");
    assert_eq!(report_keys(&r), (Some(true), Some(3)));
    assert!(
        r.read(".claude/settings.json")
            .contains("spec-dna hook fix-limit --limit 3 ")
    );
    // A value that a person set stays, in each direction.
    set_keys(&r, NEW, "subagent-card = false\nfix-limit = 5\n");
    for profile in ["standard", "strict"] {
        reconfigure(&r, &format!("profile = \"{profile}\"\n"));
        assert_eq!(report_keys(&r), (Some(false), Some(5)), "{profile}");
    }
    let (code, out, err) = run(&r, &["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(report_keys(&r), (Some(false), Some(5)));
    // A key that a person sets to `true` in `lite` writes the hooks.
    let r = project_of("lite");
    assert_eq!(report_keys(&r), (Some(false), Some(0)));
    set_keys(
        &r,
        "subagent-card = false\nfix-limit = 0\n",
        "subagent-card = true\nfix-limit = 2\n",
    );
    reconfigure(&r, "");
    let settings = r.read(".claude/settings.json");
    assert!(
        settings.contains("spec-dna hook subagent-card"),
        "{settings}"
    );
    assert!(
        settings.contains("spec-dna hook fix-limit --limit 2 "),
        "{settings}"
    );
}

/// A project of 0.8.0 has a file with no key. `init` and `--reconfigure` add
/// none, so it gets no hook.
#[test]
fn a_file_with_no_report_key_gets_none() {
    const NEW: &str = "subagent-card = true\nfix-limit = 3\n";
    let r = project_of("standard");
    // The positive control: the file of a new project has the keys.
    set_keys(&r, NEW, "");
    let no_key = |r: &Repo, what: &str| {
        assert_eq!(report_keys(r), (None, None), "{what}");
    };
    reconfigure(&r, "");
    no_key(&r, "reconfigure");
    let settings = r.read(".claude/settings.json");
    for gone in ["subagent-card", "return-state", "fix-limit"] {
        assert!(!settings.contains(gone), "{gone}\n{settings}");
    }
    let (code, out, err) = run(&r, &["init"]);
    assert_eq!(code, 0, "{out}{err}");
    no_key(&r, "init");
    reconfigure(&r, "profile = \"strict\"\n");
    no_key(&r, "reconfigure to strict");
    // A new harness in an existing file is no new configuration.
    let r = repo();
    let (code, out, err) = init_with(&r, "harness = \"none\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("adopt spec-dna");
    reconfigure(&r, "harness = \"lean\"\n");
    no_key(&r, "from the level none");
}

// ---- `lite` keeps its files (harness additions of 0.8.1) ----

/// The adapter line of 0.8.0, in `AGENTS.md` and `CLAUDE.md`. `{V}` stands for
/// the version of the binary.
const LITE_ADAPTER_LINE: &str = "If a task edits code or docs, run `spec-dna context <files>` once. Before a commit, run `spec-dna check`. Rules: test first (tdd), cause first (debug), proof before done (verify), review is data (review), isolated work (execute). Detail: `spec-dna skill show <name>`. An agent writes an approval commit only when the owner says so explicitly in the chat.<!-- spec-dna v{V} h:b9b4ed5ebfbbd534 -->";

/// The model-team lines of 0.8.0 for a new project of `lite`, by level.
const LITE_TEAM_LINES: [(&str, &str); 2] = [
    (
        "lean",
        "Model team: opus builds. `verifier` (opus) tests finished work. `Explore` (haiku) searches. Run `verifier` before you say that a task is done. A trivial task needs only the one command that proves it. Send a search that needs more than one command, and a docs search, to `Explore`. Run a one-command search yourself. Give a subagent that writes code or reviews work the model `sonnet` or `opus`, not `haiku`. For a small task that fits in this session, use no subagent. <!-- spec-dna harness v{V} h:3d5380c9b5698d17 -->",
    ),
    (
        "full",
        "Model team: opus builds. `verifier` (opus) tests finished work. `Explore` (haiku) searches. Run `verifier` before you say that a task is done. A trivial task needs only the one command that proves it. Send a search that needs more than one command, and a docs search, to `Explore`. Run a one-command search yourself. Give a code change to `implementer`. After the checks pass, give the diff to `code-simplifier`. Give a subagent that writes code or reviews work the model `sonnet` or `opus`, not `haiku`. For a small task that fits in this session, use no subagent. <!-- spec-dna harness v{V} h:025cb55ceb82cd0b -->",
    ),
];

/// The hash of the team page that 0.8.0 wrote for a new project of `lite`, by
/// level. The page of a new project has no advisor, so it is not the file
/// `model-team-0.7.1.md`.
const LITE_PAGE_HASHES: [(&str, &str); 2] =
    [("lean", "ab92f591110b9695"), ("full", "c52a50a56812fa89")];

/// The list "Check after a restart" that 0.8.0 wrote in the team page of
/// `lite`, also for a team with no advisor.
const CHECK_LIST_0_8_0: &str = "\n## Check after a restart\n\n1. Read the header. It shows the main model.\n2. Run `/advisor`. It shows the advisor.\n3. Type `@`. The list shows the agents.\n4. Run `/tasks`. It lists the running agents.\n5. When Claude consults the advisor, an `Advising` line shows. Press `Ctrl+O` to read the advice.\n6. Run `/usage`. It shows the cost of each model.\n";

/// The list of this release for a team with no advisor (ADR 0032).
const CHECK_LIST_NO_ADVISOR: &str = "\n## Check after a restart\n\n1. Read the header. It shows the main model.\n2. Type `@`. The list shows the agents.\n3. Run `/tasks`. It lists the running agents.\n4. Run `/usage`. It shows the cost of each model.\n";

/// The hash that a marker has for `body`: the first 8 bytes of SHA-256 over
/// the text with each run of white space as one space. The page is in ASCII.
fn marker_hash(body: &str) -> String {
    use sha2::{Digest, Sha256};
    let text = body.split_whitespace().collect::<Vec<_>>().join(" ");
    Sha256::digest(text.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The names of the entries of a folder, in order.
fn names_in(r: &Repo, dir: &str) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(r.dir.join(dir))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    out.sort();
    out
}

/// Guard: each generated file of a new project of `lite` keeps its bytes. Only
/// `spec-dna.toml` gets new lines, and this test does not read it. The one
/// exception is the check list of the team page: a team with no advisor has no
/// step on it (ADR 0032).
#[test]
fn a_new_lite_project_keeps_the_files_of_0_8_0() {
    let version = |line: &str| line.replace("{V}", VERSION);
    for (level, team_line) in LITE_TEAM_LINES {
        let r = repo();
        let answers = format!("profile = \"lite\"\nharness = \"{level}\"\n");
        let (code, out, err) = init_with(&r, &answers, &[]);
        assert_eq!(code, 0, "{level}: {out}{err}");
        assert_eq!(
            r.read(".claude/settings.json"),
            harness_golden("settings-lite.json"),
            "{level}"
        );
        assert_eq!(
            r.read("AGENTS.md"),
            format!("{}\n", version(LITE_ADAPTER_LINE)),
            "{level}"
        );
        assert_eq!(
            r.read("CLAUDE.md"),
            format!("{}\n\n{}\n", version(LITE_ADAPTER_LINE), version(team_line)),
            "{level}"
        );
        let agents: &[&str] = match level {
            "lean" => &["Explore.md", "model-team.md", "verifier.md"],
            _ => &[
                "Explore.md",
                "code-simplifier.md",
                "implementer.md",
                "model-team.md",
                "verifier.md",
            ],
        };
        assert_eq!(names_in(&r, ".claude/agents"), agents, "{level}");
        for name in agents.iter().filter(|n| **n != "model-team.md") {
            assert_eq!(
                normalize_marker(&r.read(&format!(".claude/agents/{name}"))),
                harness_golden(&format!("agents-0.7.1/{name}")),
                "{level}: {name}"
            );
        }
        let page = r.read(".claude/agents/model-team.md");
        let hash = LITE_PAGE_HASHES.iter().find(|h| h.0 == level).unwrap().1;
        // The page ends with the marker of its own text.
        let marker = format!("\n<!-- spec-dna harness v{VERSION} h:");
        let (body, tail) = page.split_once(&marker).unwrap();
        assert_eq!(
            tail,
            format!("{} -->\n", marker_hash(body)),
            "{level}:\n{page}"
        );
        // With the list of 0.8.0 in place of the new list, the text has the
        // hash that 0.8.0 wrote. So the list is the only change.
        assert_eq!(
            body.matches(CHECK_LIST_NO_ADVISOR).count(),
            1,
            "{level}:\n{page}"
        );
        assert_eq!(
            marker_hash(&body.replace(CHECK_LIST_NO_ADVISOR, CHECK_LIST_0_8_0)),
            hash,
            "{level}:\n{page}"
        );
        let skills: Vec<String> = names_in(&r, ".claude/skills")
            .into_iter()
            .filter(|s| s != "spec-dna")
            .collect();
        assert!(skills.len() >= 3, "{level}: {skills:?}");
        for skill in &skills {
            assert_eq!(
                normalize_marker(&r.read(&format!(".claude/skills/{skill}/SKILL.md"))),
                harness_golden(&format!("skills-0.7.1/{skill}.md")),
                "{level}: {skill}"
            );
        }
        // A clean tree for `check`.
        r.commit("adopt spec-dna");
        let (code, out, err) = run(&r, &["check"]);
        assert_eq!(code, 0, "{level}: {out}{err}");
    }
    // With the parts of the page of 0.7.1, a new project of `lite` writes that
    // page.
    let r = repo();
    let answers = format!(
        "profile = \"lite\"\nharness = \"full\"\nharness-models = [\"advisor=fable\"]\nharness-skills = [{}]\nharness-review-md = true\nharness-protect-tests = \"fix-branches\"\n",
        all_skills()
            .iter()
            .map(|s| format!("\"{s}\""))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let (code, out, err) = init_with(&r, &answers, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        normalize_marker(&r.read(".claude/agents/model-team.md")),
        harness_golden("model-team-0.7.1.md")
    );
}

/// A new project of `profile` at the level `lean`, in a commit.
fn project_of(profile: &str) -> Repo {
    let r = repo();
    let (code, out, err) = init_with(&r, &format!("profile = \"{profile}\"\n"), &[]);
    assert_eq!(code, 0, "{profile}: {out}{err}");
    r.commit("adopt spec-dna");
    r
}

/// `init --reconfigure` with the answers, then a commit. Returns the output.
fn reconfigure(r: &Repo, answers: &str) -> String {
    let (code, out, err) = init_with(r, answers, &["--reconfigure"]);
    assert_eq!(code, 0, "{answers}: {out}{err}");
    r.commit("reconfigure");
    out
}

/// Asserts the row of the role `advisor` and the file of `fallback-advisor`.
fn assert_row(r: &Repo, row: &str, what: &str) {
    let cfg = r.read("spec-dna.toml");
    assert!(cfg.contains(row), "{what}:\n{cfg}");
    assert_eq!(r.dir.join(FALLBACK).exists(), row == ADVISOR_ROW, "{what}");
}

/// L3: under `--reconfigure`, a new answer to question 1 moves no role
/// `advisor` of a harness that the file has. Question 13 changes the role.
#[test]
fn reconfigure_keeps_the_advisor_with_a_new_profile() {
    let strict = "profile = \"strict\"\n";
    let standard = "profile = \"standard\"\n";
    let lite = "profile = \"lite\"\n";
    let r = project_of("standard");
    let out = reconfigure(&r, strict);
    assert_row(&r, NO_ADVISOR_ROW, "standard to strict");
    assert!(
        !r.read(".claude/settings.json").contains("advisorModel"),
        "{out}"
    );
    assert!(
        out.contains("answer questions 4, 5, 12, 13 and 14 to change them (docs/profiles.md)"),
        "{out}"
    );
    // The other direction: the advisor of `strict` stays, with its setting.
    let r = project_of("strict");
    let out = reconfigure(&r, standard);
    assert_row(&r, ADVISOR_ROW, "strict to standard");
    assert!(
        r.read(".claude/settings.json")
            .contains("\"advisorModel\": \"fable\""),
        "{out}"
    );
    assert!(!out.contains("kept advisorModel"), "{out}");
    // The same with `lite`.
    reconfigure(&r, lite);
    assert_row(&r, ADVISOR_ROW, "standard to lite");
    let r = project_of("lite");
    reconfigure(&r, strict);
    assert_row(&r, NO_ADVISOR_ROW, "lite to strict");
    // A value that a person set stays.
    let r = project_of("standard");
    reconfigure(&r, "harness-models = [\"advisor=opus\"]\n");
    let opus = "\nadvisor = { claude-code = \"opus\", agent = \"opus\", effort = \"xhigh\" }\n";
    for profile in [strict, standard] {
        reconfigure(&r, profile);
        let cfg = r.read("spec-dna.toml");
        assert!(cfg.contains(opus), "{profile}:\n{cfg}");
    }
    // Guard: the answer of question 13 wins, in each direction.
    let r = project_of("standard");
    reconfigure(
        &r,
        "profile = \"strict\"\nharness-models = [\"advisor=fable\"]\n",
    );
    assert_row(&r, ADVISOR_ROW, "the answer of question 13: fable");
    reconfigure(
        &r,
        "profile = \"standard\"\nharness-models = [\"advisor=none\"]\n",
    );
    assert_row(&r, NO_ADVISOR_ROW, "the answer of question 13: none");
    // With no answer, each project keeps its role.
    let r = project_of("strict");
    reconfigure(&r, "");
    assert_row(&r, ADVISOR_ROW, "no answer");
}

/// L4: `--reconfigure` that turns the advisor off removes `advisorModel` if it
/// has the model of the old configuration. The preview shows the removal.
#[test]
fn reconfigure_removes_advisor_model_with_the_advisor() {
    let off = "harness-models = [\"advisor=none\"]\n";
    let r = project_of("standard");
    reconfigure(&r, "harness-models = [\"advisor=fable\"]\n");
    let before = r.read(".claude/settings.json");
    assert!(before.contains("\"advisorModel\": \"fable\""), "{before}");
    let (code, out, err) = init_with(&r, off, &["--reconfigure", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("advisorModel removed"), "{out}");
    assert!(
        out.lines()
            .any(|l| l.starts_with('-') && l.contains("\"advisorModel\": \"fable\"")),
        "{out}"
    );
    assert_eq!(r.read(".claude/settings.json"), before);
    let out = reconfigure(&r, off);
    assert_no_advisor(&r, "standard, advisor=none");
    assert!(!out.contains("kept advisorModel"), "{out}");
    // Guard: another value is the value of a person. It stays, with its line.
    let r = project_of("strict");
    let settings = r
        .read(".claude/settings.json")
        .replace("\"advisorModel\": \"fable\"", "\"advisorModel\": \"opus\"");
    r.write(".claude/settings.json", &settings);
    r.commit("a person sets another advisor");
    let out = reconfigure(&r, off);
    assert!(out.contains("kept advisorModel: "), "{out}");
    let settings = r.read(".claude/settings.json");
    assert!(
        settings.contains("\"advisorModel\": \"opus\""),
        "{settings}"
    );
}

/// Guard: under `--reconfigure`, a harness from the level `none`, or from a
/// file with no table `[harness]`, is new. It takes the preset of the profile.
#[test]
fn reconfigure_gives_a_new_harness_the_advisor_of_the_profile() {
    for (profile, row) in [("standard", NO_ADVISOR_ROW), ("strict", ADVISOR_ROW)] {
        // From the level `none`.
        let r = repo();
        let answers = format!("profile = \"{profile}\"\nharness = \"none\"\n");
        let (code, out, err) = init_with(&r, &answers, &[]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        r.commit("adopt spec-dna");
        reconfigure(&r, "harness = \"lean\"\n");
        assert_row(&r, row, &format!("{profile}: from none"));
        // From a file with no table.
        let r = repo();
        r.write(
            "spec-dna.toml",
            &format!(
                "spec-dna = \"{VERSION}\"\nprofile = \"{profile}\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
            ),
        );
        r.write("docs/a.md", "# A\n\nText.\n");
        r.commit("start");
        reconfigure(&r, "harness = \"lean\"\n");
        assert_row(&r, row, &format!("{profile}: no table"));
    }
    // A new harness and a new profile in one run: the new profile decides.
    let r = repo();
    let (code, out, err) = init_with(&r, "harness = \"none\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("adopt spec-dna");
    reconfigure(&r, "profile = \"strict\"\nharness = \"lean\"\n");
    assert_row(&r, ADVISOR_ROW, "from none to strict");
}

/// Guard (D97, item 2): `upgrade` applies no preset. A project keeps its
/// advisor, also with a table that has no row `advisor`, which still reads as
/// `fable`.
#[test]
fn upgrade_keeps_the_advisor_of_a_project_of_0_8_0() {
    const ROW: &str =
        "advisor = { claude-code = \"fable\", agent = \"opus\", effort = \"xhigh\" }\n";
    for name in ["v061", "v070", "v071", "v071-lite", "v071-strict"] {
        for keep_row in [true, false] {
            let what = format!("{name}, row {keep_row}");
            let r = Repo::from_fixture(name, &[]);
            if !keep_row {
                let cfg = r.read("spec-dna.toml");
                assert_eq!(cfg.matches(ROW).count(), 1, "{what}\n{cfg}");
                r.write("spec-dna.toml", &cfg.replace(ROW, ""));
                r.commit("no row of the advisor");
            }
            let (code, out, err) = run(&r, &["upgrade"]);
            assert_eq!(code, 0, "{what}: {out}{err}");
            let cfg = r.read("spec-dna.toml");
            assert!(cfg.contains(&format!("spec-dna = \"{VERSION}\"")), "{cfg}");
            assert_eq!(cfg.contains(ROW), keep_row, "{what}\n{cfg}");
            assert_eq!(cfg.contains("advisor = {"), keep_row, "{what}\n{cfg}");
            let settings = r.read(".claude/settings.json");
            assert!(
                settings.contains("\"advisorModel\": \"fable\""),
                "{what}\n{settings}"
            );
            assert!(r.dir.join(FALLBACK).exists(), "{what}");
            let claude = r.read("CLAUDE.md");
            assert!(claude.contains("The advisor (fable)"), "{what}\n{claude}");
            // The advisor rule of the line changed: one note says so, with
            // the files, and a second run is silent.
            let notes: Vec<&str> = out
                .lines()
                .filter(|l| l.starts_with("note: the advisor rule changed in "))
                .collect();
            assert_eq!(notes.len(), 1, "{what}\n{out}");
            assert!(notes[0].contains("`CLAUDE.md`"), "{what}\n{}", notes[0]);
            r.commit("move to the new version");
            let (code, out, err) = run(&r, &["upgrade"]);
            assert_eq!(code, 0, "{what}: {out}{err}");
            assert!(!out.contains("the advisor rule changed"), "{what}\n{out}");
        }
    }
}

#[test]
fn the_ci_jobs_that_init_writes_install_the_version_of_the_binary() {
    // GitLab: `init` prints the job, with the tag of its own version.
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"standard\"\nci = \"gitlab\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains(&format!("--tag v{VERSION}\n")),
        "the GitLab job installs the tag of this version:\n{out}"
    );
    // GitHub: the workflow builds the tag `v<pin>`, and the pin of the new
    // `spec-dna.toml` is the version of the binary.
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"standard\"\nci = \"github\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let flow = r.read(".github/workflows/spec-dna.yml");
    assert!(flow.contains("--tag \"v$pin\" spec-dna"), "{flow}");
    assert!(
        r.read("spec-dna.toml")
            .contains(&format!("spec-dna = \"{VERSION}\"")),
        "the pin is the version"
    );
}

// ---- The return states and the card agents (design 0.8.2, D105) ----

/// An agent file of the project: a front matter `name`, and no marker.
const OWN_AGENT: &str =
    "---\nname: builder\ndescription: Builds the code of this project.\n---\nBuild the task.\n";

/// The 0.8.1 text of step 3 of the skill `execute`, in its first words.
const STEP_3_OF_0_8_1: &str = "3. If the report ends with `State: <state>`, act on it.";

/// The text of step 3 when `return-states` is `[]`.
const STEP_3_OFF: &str = "3. Read the report, and act on it by the rules of the agent file of the subagent. Do not send the same brief again.";

/// The words of a team, in the order of the 4 meanings.
const TEAM_WORDS: [&str; 4] = ["FINISHED", "FINISHED_WITH_NOTES", "NEED_INFO", "STUCK"];

/// The file `spec-dna.toml` without the 2 keys of 0.8.2. The result is the file
/// of a project of 0.8.1.
fn without_new_keys(cfg: &str) -> String {
    cfg.lines()
        .filter(|l| !l.starts_with("card-agents") && !l.starts_with("return-states"))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// A project of 0.8.1: the file of a new project with none of the 2 new keys,
/// and the files that `init --reconfigure` writes for it. A build that writes
/// the keys in a new file gets the project of 0.8.1 by this step.
fn project_of_0_8_1(profile: &str) -> Repo {
    project_of_0_8_1_with(profile, false)
}

/// Like `project_of_0_8_1`, with the skill `execute` on: it is off by default,
/// and its step 3 holds the states.
fn project_with_execute(profile: &str) -> Repo {
    project_of_0_8_1_with(profile, true)
}

fn project_of_0_8_1_with(profile: &str, execute: bool) -> Repo {
    let mut answers = format!("profile = \"{profile}\"\n");
    if execute {
        let mut skills = default_skills();
        skills.push("execute".to_string());
        let list: Vec<String> = skills.iter().map(|s| format!("\"{s}\"")).collect();
        answers += &format!("harness-skills = [{}]\n", list.join(", "));
    }
    let r = repo();
    let (code, out, err) = init_with(&r, &answers, &[]);
    assert_eq!(code, 0, "{profile}: {out}{err}");
    r.commit("adopt spec-dna");
    r.write("spec-dna.toml", &without_new_keys(&r.read("spec-dna.toml")));
    reconfigure(&r, "");
    r
}

/// Commits an agent file of the project in `.claude/agents/builder.md`.
fn add_own_agent(r: &Repo) {
    r.write(".claude/agents/builder.md", OWN_AGENT);
    r.commit("an agent of the project");
}

/// The strings of a list key of `[harness]`, or `None` if the key is absent.
fn harness_list(r: &Repo, key: &str) -> Option<Vec<String>> {
    at(&table(r), &format!("harness.{key}"))
        .and_then(toml::Value::as_array)
        .map(|a| a.iter().map(|v| v.as_str().unwrap().to_string()).collect())
}

/// The words of a shell command, as a POSIX shell gives them: single quotes
/// keep a word, and `''` is an empty word.
fn shell_words(command: &str) -> Vec<String> {
    let (mut words, mut word, mut open, mut quoted) = (Vec::new(), String::new(), false, false);
    for c in command.chars() {
        match c {
            '\'' => {
                open = !open;
                quoted = true;
            }
            c if c.is_whitespace() && !open => {
                if quoted || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                quoted = false;
            }
            c => word.push(c),
        }
    }
    if quoted || !word.is_empty() {
        words.push(word);
    }
    words
}

/// The command of the hook `name` in `.claude/settings.json`, without the
/// `spec-dna hook ` and the end `2>/dev/null || true`.
fn hook_command(r: &Repo, name: &str) -> Option<String> {
    let settings = r.read(".claude/settings.json");
    let head = format!("\"command\": \"spec-dna hook {name}");
    let line = settings.lines().find(|l| l.contains(&head))?;
    let text = line.trim().strip_prefix("\"command\": \"")?;
    let text = text
        .strip_suffix('"')?
        .strip_suffix(" 2>/dev/null || true")?;
    text.strip_prefix("spec-dna hook ").map(str::to_string)
}

/// Runs the hook `name` as the settings file of the project runs it: the same
/// flags, `stdin` as the event, and the folder `tmp` as `TMPDIR`. Returns the
/// output.
fn run_hook(r: &Repo, tmp: &Repo, name: &str, stdin: &str) -> String {
    let command = hook_command(r, name).unwrap_or_else(|| panic!("no hook {name}"));
    run_hook_args(r, tmp, &shell_words(&command), stdin)
}

fn run_hook_args(r: &Repo, tmp: &Repo, args: &[String], stdin: &str) -> String {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new(BIN)
        .arg("hook")
        .args(args)
        .current_dir(&r.dir)
        .env("TMPDIR", &tmp.dir)
        .env("CLAUDE_PROJECT_DIR", &r.dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{args:?}");
    assert_eq!(out.stderr, b"", "{args:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn start_event(agent_type: &str) -> String {
    format!(
        r#"{{"session_id":"s1","hook_event_name":"SubagentStart","agent_id":"a1","agent_type":"{agent_type}"}}"#
    )
}

fn stop_event(agent_type: &str, report: &str) -> String {
    format!(
        r#"{{"session_id":"s1","hook_event_name":"SubagentStop","agent_id":"a1","agent_type":"{agent_type}","stop_hook_active":false,"last_assistant_message":"{}"}}"#,
        report.replace('\n', "\\n")
    )
}

/// The card in the output of `subagent-card`, or `None` for no output.
fn card_of(out: &str) -> Option<String> {
    let rest = out.split("\"additionalContext\":\"").nth(1)?;
    Some(rest.strip_suffix("\"}}\n")?.replace("\\n", "\n"))
}

/// The reason in the output of `return-state`, or `None` for no output.
fn block_reason(out: &str) -> Option<String> {
    out.strip_prefix("{\"decision\":\"block\",\"reason\":\"")?
        .strip_suffix("\"}\n")
        .map(str::to_string)
}

/// Commits the key `return-states` with `words`, after the key
/// `subagent-card`.
fn set_states(r: &Repo, words: &[&str]) {
    let list: Vec<String> = words.iter().map(|w| format!("\"{w}\"")).collect();
    let cfg = r.read("spec-dna.toml");
    assert_eq!(cfg.matches("subagent-card = true\n").count(), 1, "{cfg}");
    r.write(
        "spec-dna.toml",
        &cfg.replace(
            "subagent-card = true\n",
            &format!(
                "subagent-card = true\nreturn-states = [{}]\n",
                list.join(", ")
            ),
        ),
    );
    r.commit("set the return states");
}

/// #153: the test of the change. A project with an agent file of its own gets
/// no state of spec-dna from `upgrade`.
#[test]
fn upgrade_turns_the_return_states_off_for_an_agent_file_of_the_project() {
    let r = project_with_execute("standard");
    let skill = skill_file("execute");
    // The positive control: the skill holds the 4 states, and with no agent file
    // of the project `upgrade` changes nothing.
    assert!(r.read(&skill).contains(STEP_3_OF_0_8_1));
    assert!(hook_command(&r, "return-state").is_some());
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("nothing to change"), "{out}");
    add_own_agent(&r);
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(harness_list(&r, "return-states"), Some(Vec::new()), "{out}");
    // The entry of `return-state` goes too: it would block each agent that has
    // no line of the 0.8.1 states. The card hook stays.
    assert_eq!(hook_command(&r, "return-state"), None);
    assert!(!r.read(".claude/settings.json").contains("return-state"));
    assert!(hook_command(&r, "subagent-card").is_some());
    let text = r.read(&skill);
    assert!(!text.contains("State:"), "{text}");
    assert!(text.contains(STEP_3_OFF), "{text}");
    let note = "note: .claude/agents/ has 1 agent files of the project, so upgrade turned the return states of spec-dna off ([harness] return-states = []); to use them, set the 4 lines of your team (docs/harness.md#return-states)";
    assert!(out.lines().any(|l| l == note), "{out}");
    // A second run is silent.
    r.commit("upgrade");
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("nothing to change"), "{out}");
    assert!(!out.contains("agent files of the project"), "{out}");
}

/// Carry-over rule 13: the removal of the handlers of a hook that is off
/// leaves no key of an event with an empty list.
#[test]
fn upgrade_leaves_no_empty_list_of_an_event_after_the_removal_of_return_state() {
    let r = project_of_0_8_1("standard");
    assert!(hook_command(&r, "return-state").is_some());
    add_own_agent(&r);
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    let settings = r.read(".claude/settings.json");
    assert!(!settings.contains("return-state"), "{settings}");
    assert!(!settings.contains("SubagentStop"), "{settings}");
    // The object `hooks` and the other events stay.
    assert!(settings.contains("\"hooks\""), "{settings}");
    assert!(settings.contains("\"SubagentStart\""), "{settings}");
    r.commit("upgrade");
    // The file of 0.8.2 has the key with an empty list, and the next `upgrade`
    // removes it.
    let old = settings.replacen("\"hooks\": {", "\"hooks\": {\n    \"SubagentStop\": [],", 1);
    assert_ne!(old, settings);
    r.write(".claude/settings.json", &old);
    r.commit("the file of 0.8.2");
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    let now = r.read(".claude/settings.json");
    assert!(!now.contains("SubagentStop"), "{now}");
    assert!(now.contains("\"hooks\""), "{now}");
}

#[test]
fn upgrade_gives_the_card_to_the_agents_of_spec_dna_only() {
    let r = project_of_0_8_1("standard");
    add_own_agent(&r);
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        harness_list(&r, "card-agents"),
        Some(vec!["spec-dna".to_string()]),
        "{out}"
    );
    let note = "note: .claude/agents/ has 1 agent files of the project, so upgrade gave the card of spec-dna to the agents of spec-dna only ([harness] card-agents = [\"spec-dna\"]); to give it to each agent, set card-agents = [\"*\"]";
    assert!(out.lines().any(|l| l == note), "{out}");
    // The files follow the keys, and `check` agrees.
    let command = hook_command(&r, "subagent-card").unwrap();
    assert!(command.contains("--agent=general-purpose"), "{command}");
    assert!(!command.contains("--agent=builder"), "{command}");
    r.commit("upgrade");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    // A key that the file sets stays: `["*"]` is the choice of the person.
    let r = project_of_0_8_1("standard");
    let cfg = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &cfg.replace(
            "subagent-card = true\n",
            "subagent-card = true\ncard-agents = [\"*\"]\n",
        ),
    );
    add_own_agent(&r);
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(harness_list(&r, "card-agents"), Some(vec!["*".to_string()]));
    assert!(!out.contains("gave the card of spec-dna"), "{out}");
    // No `subagent-card = true`: no card to limit.
    let r = project_of_0_8_1("lite");
    add_own_agent(&r);
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(harness_list(&r, "card-agents"), None, "{out}");
    assert!(!out.contains("gave the card of spec-dna"), "{out}");
}

/// Guard: a file that is no agent file of the project gives no new line.
#[test]
fn upgrade_adds_no_line_where_the_project_has_no_agent_file_of_its_own() {
    let r = project_of_0_8_1("standard");
    let before = r.read("spec-dna.toml");
    // A README with no front matter, a file in a folder, a file with a front
    // matter and no `name`, and a generated file that a person edited.
    r.write(".claude/agents/README.md", "# The agents\n\nNotes.\n");
    r.write(".claude/agents/old/builder.md", OWN_AGENT);
    r.write(
        ".claude/agents/notes.md",
        "---\ndescription: Notes.\n---\nText.\n",
    );
    let generated = names_in(&r, ".claude/agents")
        .into_iter()
        .find(|n| n != "model-team.md" && r.read(&format!(".claude/agents/{n}")).contains("name: "))
        .expect("the project has a generated agent file");
    let path = format!(".claude/agents/{generated}");
    let text = r.read(&path);
    assert!(text.contains("<!-- spec-dna harness v"), "{text}");
    r.write(&path, &text.replacen("\n---\n", "\n---\nMy own rule.\n", 1));
    r.commit("files that are no agent file of the project");
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read("spec-dna.toml"), before, "{out}");
    assert!(!out.contains("agent files of the project"), "{out}");
    // `init --reconfigure` adds no key to a file of 0.8.1 either, also with an
    // agent file of the project.
    add_own_agent(&r);
    reconfigure(&r, "");
    assert_eq!(r.read("spec-dna.toml"), before);
}

/// Guard: a project of 0.8.1 with no new key keeps the bytes of 0.8.1, and
/// `check` gives no SD502.
#[test]
fn a_project_of_0_8_1_with_no_new_key_keeps_the_bytes_of_0_8_1() {
    let r = project_of_0_8_1("standard");
    assert_eq!(
        r.read(".claude/settings.json"),
        harness_golden("settings-standard-0.8.1.json")
    );
    assert_eq!(
        normalize_marker(&r.read(".claude/agents/model-team.md")),
        harness_golden("model-team-no-advisor-0.8.1.md")
    );
    let tmp = Repo::empty();
    let card = harness_golden("card-0.8.1.txt");
    let card = card.trim_end_matches('\n');
    assert_eq!(card.len(), 788);
    let out = run_hook(&r, &tmp, "subagent-card", &start_event("builder"));
    assert_eq!(card_of(&out).as_deref(), Some(card));
    let out = run_hook(&r, &tmp, "subagent-card", &start_event("acceptor"));
    let acceptor = card_of(&out).unwrap();
    assert_eq!(acceptor.len(), 791);
    assert_eq!(
        acceptor,
        card.replacen(
            "3. Do not commit, push or change the git state.",
            "3. Commit only `acceptance.toml`, and do not push.",
            1
        )
    );
    let out = run_hook(&r, &tmp, "return-state", &stop_event("builder", "Done."));
    assert!(block_reason(&out).unwrap().ends_with(
        "`State: COMPLETE`, `State: COMPLETE_WITH_CONCERNS`, `State: NEEDS_CONTEXT` or `State: BLOCKED`."
    ));
    let done = stop_event("builder", "Done.\nState: BLOCKED");
    assert_eq!(run_hook(&r, &tmp, "return-state", &done), "");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD502"), "{out}");
    // The skill `execute` of such a project is the skill of 0.8.1.
    let r = project_with_execute("standard");
    assert_eq!(
        normalize_marker(&r.read(&skill_file("execute"))),
        harness_golden("skills/spec-dna-execute.md")
    );
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn the_return_states_of_the_file_reach_the_card_and_the_hook() {
    let r = project_with_execute("standard");
    set_states(&r, &TEAM_WORDS);
    let (code, out, err) = run(&r, &["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let tmp = Repo::empty();
    let out = run_hook(&r, &tmp, "subagent-card", &start_event("builder"));
    let card = card_of(&out).unwrap();
    let line6 = "6. End the report with one line: `FINISHED`, `FINISHED_WITH_NOTES`, `NEED_INFO` or `STUCK`.";
    assert_eq!(card.lines().last(), Some(line6), "{card}");
    assert!(!card.contains("State:"), "{card}");
    // A report that ends with the first word gives no block, and the state of
    // 0.8.1 is no state of this team.
    let done = stop_event("builder", "Done.\nFINISHED");
    assert_eq!(run_hook(&r, &tmp, "return-state", &done), "");
    let old = stop_event("builder", "Done.\nState: COMPLETE");
    let reason = block_reason(&run_hook(&r, &tmp, "return-state", &old)).expect("a block");
    assert!(
        reason.ends_with("`FINISHED`, `FINISHED_WITH_NOTES`, `NEED_INFO` or `STUCK`."),
        "{reason}"
    );
    // The skill holds the words too.
    let skill = r.read(&skill_file("execute"));
    assert!(!skill.contains("State:"), "{skill}");
    for word in TEAM_WORDS {
        assert!(skill.contains(word), "{word}\n{skill}");
    }
    // The card of `acceptor` keeps 800 bytes or fewer with 80 bytes of words.
    let long = [
        "A".repeat(20),
        "B".repeat(20),
        "C".repeat(20),
        "D".repeat(20),
    ];
    let cfg = r.read("spec-dna.toml");
    let old = cfg
        .lines()
        .find(|l| l.starts_with("return-states"))
        .unwrap();
    let quoted: Vec<String> = long.iter().map(|w| format!("\"{w}\"")).collect();
    let new = format!("return-states = [{}]", quoted.join(", "));
    r.write("spec-dna.toml", &cfg.replace(old, &new));
    reconfigure(&r, "");
    let out = run_hook(&r, &tmp, "subagent-card", &start_event("acceptor"));
    let card = card_of(&out).unwrap();
    assert!(card.len() <= 800, "{} bytes\n{card}", card.len());
    assert!(card.contains(&format!("`{}`", long[3])), "{card}");
}

#[test]
fn an_empty_list_of_return_states_has_no_line_6_and_no_check() {
    let r = project_with_execute("standard");
    set_states(&r, &[]);
    let (code, out, err) = run(&r, &["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let tmp = Repo::empty();
    let out = run_hook(&r, &tmp, "subagent-card", &start_event("builder"));
    let card = card_of(&out).unwrap();
    assert_eq!(card.lines().count(), 6, "{card}");
    assert!(!card.contains("State"), "{card}");
    assert!(
        card.contains("add `Lessons:` at the end of the report, with one line for each:"),
        "{card}"
    );
    // The harness writes no entry for `return-state`.
    assert_eq!(hook_command(&r, "return-state"), None);
    let skill = r.read(&skill_file("execute"));
    assert!(skill.contains(STEP_3_OFF), "{skill}");
    // The message of `fix-limit` has no last sentence.
    let args = shell_words(&hook_command(&r, "fix-limit").unwrap());
    let fail = r#"{"session_id":"s1","hook_event_name":"PostToolUseFailure","tool_name":"Bash","tool_input":{"command":"make test"}}"#;
    let edit = format!(
        r#"{{"session_id":"s1","hook_event_name":"PostToolUse","tool_name":"Edit","tool_input":{{"file_path":"{}/src/a.rs"}}}}"#,
        r.dir.display()
    );
    assert_eq!(run_hook_args(&r, &tmp, &args, fail), "");
    let mut said = String::new();
    for _ in 0..3 {
        run_hook_args(&r, &tmp, &args, &edit);
        said = run_hook_args(&r, &tmp, &args, fail);
    }
    assert!(
        said.contains("spec-dna fix limit: this command failed after 3 fixes."),
        "{said}"
    );
    assert!(!said.contains("State"), "{said}");
    assert!(said.contains("the next step that you propose.\""), "{said}");
}

#[test]
fn card_agents_limit_the_card_and_the_check() {
    let r = project_of_0_8_1("standard");
    let cfg = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &cfg.replace(
            "subagent-card = true\n",
            "subagent-card = true\ncard-agents = [\"spec-dna\"]\n",
        ),
    );
    reconfigure(&r, "");
    let tmp = Repo::empty();
    for (agent, card) in [
        ("builder", false),
        ("Plan", false),
        ("Explore", true),
        ("general-purpose", true),
        ("verifier", true),
    ] {
        let out = run_hook(&r, &tmp, "subagent-card", &start_event(agent));
        assert_eq!(card_of(&out).is_some(), card, "{agent}: {out}");
        let out = run_hook(&r, &tmp, "return-state", &stop_event(agent, "Done."));
        assert_eq!(block_reason(&out).is_some(), card, "{agent}: {out}");
    }
    // Names of the project join the agents of spec-dna.
    let cfg = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &cfg.replace(
            "card-agents = [\"spec-dna\"]",
            "card-agents = [\"spec-dna\", \"builder\"]",
        ),
    );
    reconfigure(&r, "");
    let out = run_hook(&r, &tmp, "subagent-card", &start_event("builder"));
    assert!(card_of(&out).is_some(), "{out}");
    let out = run_hook(&r, &tmp, "subagent-card", &start_event("Plan"));
    assert_eq!(out, "");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn init_writes_the_keys_of_a_new_configuration() {
    for profile in ["lite", "standard", "strict"] {
        let answers = format!("profile = \"{profile}\"\n");
        // No file of the project.
        let r = repo();
        let (code, out, err) = init_with(&r, &answers, &[]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        let agents = Some(vec!["spec-dna".to_string()]);
        assert_eq!(harness_list(&r, "card-agents"), agents, "{profile}");
        assert_eq!(harness_list(&r, "return-states"), None, "{profile}");
        // An agent file of the project, not in git yet: `init` reads the disk.
        let r = repo();
        r.write(".claude/agents/builder.md", OWN_AGENT);
        let (code, out, err) = init_with(&r, &answers, &[]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        assert_eq!(harness_list(&r, "card-agents"), agents, "{profile}");
        let states = Some(Vec::new());
        assert_eq!(harness_list(&r, "return-states"), states, "{profile}");
        assert_eq!(
            at(&table(&r), "harness.subagent-card").and_then(toml::Value::as_bool),
            Some(false),
            "{profile}"
        );
        assert!(
            !r.read(".claude/settings.json")
                .contains("hook subagent-card")
        );
        assert_eq!(r.read(".claude/agents/builder.md"), OWN_AGENT);
        r.commit("adopt spec-dna");
        let (code, out, err) = run(&r, &["check"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
    }
}

#[test]
fn a_value_of_the_new_keys_that_the_rules_refuse_is_exit_code_3() {
    let r = project_of_0_8_1("standard");
    let cfg = r.read("spec-dna.toml");
    let try_value = |line: &str| {
        let with = format!("subagent-card = true\n{line}\n");
        r.write(
            "spec-dna.toml",
            &cfg.replace("subagent-card = true\n", &with),
        );
        run(&r, &["check"])
    };
    // The positive control: 4 valid lines. The files are not written again, so
    // `check` gives SD502 (exit code 1), and a configuration error is exit code 3.
    let (code, out, err) =
        try_value(r#"return-states = ["Done", "Done: notes", "Need info", "Stuck"]"#);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.contains("SD502"), "{out}");
    let long = |n: usize| "D".repeat(n);
    let bad_states = [
        r#"return-states = ["A", "B", "C"]"#.to_string(),
        r#"return-states = ["A", "B", "C", "D", "E"]"#.to_string(),
        r#"return-states = ["A", "B", "C", "it's"]"#.to_string(),
        r#"return-states = ["A", "B", "C", "D;"]"#.to_string(),
        r#"return-states = ["A", "B", "C", " D"]"#.to_string(),
        r#"return-states = ["A", "B", "C", "A"]"#.to_string(),
        r#"return-states = ["A", "B", "C", ""]"#.to_string(),
        format!(r#"return-states = ["A", "B", "C", "{}"]"#, long(41)),
        // 4 lines of 20 bytes and 1 more: 81 bytes together.
        format!(
            r#"return-states = ["{}", "{}", "{}", "{}"]"#,
            "A".repeat(20),
            "B".repeat(20),
            "C".repeat(20),
            long(21)
        ),
        "return-states = [1, 2, 3, 4]".to_string(),
        "return-states = \"A\"".to_string(),
    ];
    for line in &bad_states {
        let (code, out, err) = try_value(line);
        assert_eq!(code, 3, "{line}: {out}{err}");
        assert!(err.contains("harness.return-states"), "{line}: {err}");
    }
    // 80 bytes together are valid.
    let line = format!(
        r#"return-states = ["{}", "{}", "{}", "{}"]"#,
        "A".repeat(20),
        "B".repeat(20),
        "C".repeat(20),
        long(20)
    );
    let (code, out, err) = try_value(&line);
    assert_eq!(code, 1, "{out}{err}");
    let many = format!("card-agents = [{}]", vec!["\"a\""; 33].join(", "));
    let name_of_65 = format!("card-agents = [\"{}\"]", "a".repeat(65));
    for line in [
        r#"card-agents = ["*", "builder"]"#,
        "card-agents = []",
        r#"card-agents = ["bad name"]"#,
        r#"card-agents = ["it's"]"#,
        r#"card-agents = [""]"#,
        "card-agents = \"spec-dna\"",
        &many,
        &name_of_65,
    ] {
        let (code, out, err) = try_value(line);
        assert_eq!(code, 3, "{line}: {out}{err}");
        assert!(err.contains("harness.card-agents"), "{line}: {err}");
    }
    let name_of_64 = format!("card-agents = [\"{}\"]", "a".repeat(64));
    for line in [
        r#"card-agents = ["*"]"#,
        r#"card-agents = ["spec-dna", "my_agent-2"]"#,
        &name_of_64,
    ] {
        let (code, out, err) = try_value(line);
        assert!(code == 0 || code == 1, "{line}: {out}{err}");
    }
}

#[test]
fn sd503_does_not_count_the_pin_and_the_2_lines_of_upgrade() {
    let r = project_of_0_8_1("standard");
    let cfg = r.read("spec-dna.toml");
    let pin = format!("spec-dna = \"{VERSION}\"");
    // The base is a project of an earlier version.
    r.write(
        "spec-dna.toml",
        &cfg.replacen(&pin, "spec-dna = \"0.8.0\"", 1),
    );
    r.commit("an earlier pin");
    // The first commit of a branch: the edit of `upgrade`, and a code file.
    let upgraded = cfg.replace(
        "subagent-card = true\n",
        "subagent-card = true\ncard-agents = [\"spec-dna\"]\nreturn-states = []\n",
    );
    r.write("spec-dna.toml", &upgraded);
    r.write("src/lib.rs", "pub fn a() {}\n");
    // `--base` reads the files that git tracks.
    r.git(&["add", "src/lib.rs"]);
    let (code, out, err) = run(&r, &["check", "--base", "HEAD"]);
    assert_ne!(code, 3, "{out}{err}");
    assert!(!out.contains("SD503"), "{out}");
    // The positive control: another edit of the file counts.
    let other = upgraded.replace("fix-limit = 3", "fix-limit = 4");
    assert_ne!(other, upgraded);
    r.write("spec-dna.toml", &other);
    let (code, out, err) = run(&r, &["check", "--base", "HEAD"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.contains("SD503"), "{out}");
    // Another value of the key counts too.
    let words = cfg.replace(
        "subagent-card = true\n",
        "subagent-card = true\nreturn-states = [\"A\", \"B\", \"C\", \"D\"]\n",
    );
    r.write("spec-dna.toml", &words);
    let (code, out, err) = run(&r, &["check", "--base", "HEAD"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.contains("SD503"), "{out}");
}

// ---- `skill show` and the version of the hooks (design 0.8.2, D105) ----

/// The text that `spec-dna skill show execute` prints.
fn shown_execute(r: &Repo) -> String {
    let (code, out, err) = run(r, &["skill", "show", "execute"]);
    assert_eq!(code, 0, "{out}{err}");
    out
}

#[test]
fn skill_show_execute_follows_the_return_states_of_the_file() {
    let r = project_with_execute("standard");
    // No key: the text of 0.8.1.
    let out = shown_execute(&r);
    assert!(out.contains(STEP_3_OF_0_8_1), "{out}");
    // 4 lines.
    set_states(&r, &TEAM_WORDS);
    let out = shown_execute(&r);
    assert!(!out.contains("State:"), "{out}");
    let words = "3. Act on the last line. `FINISHED`: done. `FINISHED_WITH_NOTES`:";
    assert!(out.contains(words), "{out}");
    let (code, json, err) = run(&r, &["skill", "show", "execute", "--json"]);
    assert_eq!(code, 0, "{json}{err}");
    assert!(
        json.contains("3. Act on the last line. `FINISHED`: done."),
        "{json}"
    );
    // `[]`, and the shown text is the text of the file that `init` writes.
    let r = project_with_execute("standard");
    set_states(&r, &[]);
    let out = shown_execute(&r);
    assert!(out.contains(STEP_3_OFF), "{out}");
    assert!(!out.contains("State:"), "{out}");
    reconfigure(&r, "");
    assert!(r.read(&skill_file("execute")).contains(STEP_3_OFF));
    // A folder with no project shows the text of 0.8.1.
    let none = Repo::new();
    let out = shown_execute(&none);
    assert!(out.contains(STEP_3_OF_0_8_1), "{out}");
}

#[test]
fn the_note_on_the_hooks_names_0_8_2_only_where_a_flag_is_written() {
    let note = "Each teammate needs spec-dna 0.8.2 or later on PATH for the hooks.";
    let page = |v: &str| format!("Each teammate needs spec-dna {v} or later on `PATH`.");
    let team = |r: &Repo| r.read(".claude/agents/model-team.md");
    // A new standard project has `card-agents = ["spec-dna"]`: the flags need 0.8.2.
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"standard\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(note), "{out}");
    assert!(team(&r).contains(&page("0.8.2")));
    // A project of 0.8.1 with no new key writes no flag, so it keeps the text of 0.8.1.
    let r = project_of_0_8_1("standard");
    assert!(team(&r).contains(&page("0.8.1")));
    // `["*"]` is no flag either.
    let cfg = r.read("spec-dna.toml");
    let star = "subagent-card = true\ncard-agents = [\"*\"]\n";
    r.write(
        "spec-dna.toml",
        &cfg.replace("subagent-card = true\n", star),
    );
    reconfigure(&r, "");
    assert!(team(&r).contains(&page("0.8.1")));
    // Another state line is a flag.
    set_states(&r, &TEAM_WORDS);
    reconfigure(&r, "");
    assert!(team(&r).contains(&page("0.8.2")));
    // A limited list is a flag.
    let r = project_of_0_8_1("standard");
    let cfg = r.read("spec-dna.toml");
    let list = "subagent-card = true\ncard-agents = [\"spec-dna\"]\n";
    r.write(
        "spec-dna.toml",
        &cfg.replace("subagent-card = true\n", list),
    );
    reconfigure(&r, "");
    assert!(team(&r).contains(&page("0.8.2")));
    // `return-states = []` writes `--blocked ''` into `fix-limit`.
    let r = project_of_0_8_1("lite");
    let cfg = r.read("spec-dna.toml");
    let off = "fix-limit = 3\nreturn-states = []\n";
    r.write("spec-dna.toml", &cfg.replace("fix-limit = 0\n", off));
    reconfigure(&r, "");
    assert!(team(&r).contains(&page("0.8.2")));
}

// ---- The old entry of `return-state`, and a value that starts with `-` ----

#[test]
fn the_entry_of_return_state_goes_in_each_mode_when_the_states_are_off() {
    // A person sets `[]`. The entry of 0.8.1 still blocks each agent, so `check`
    // says so (SD502), and a plain `init` removes it.
    let r = project_of_0_8_1("standard");
    assert!(hook_command(&r, "return-state").is_some());
    // Not committed: the base of `check` is the tree before the edit.
    let cfg = r.read("spec-dna.toml");
    let off = "subagent-card = true\nreturn-states = []\n";
    r.write("spec-dna.toml", &cfg.replace("subagent-card = true\n", off));
    let (code, out, err) = run(&r, &["check", "--base", "HEAD"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        out.contains("SD502") && out.contains("return-state"),
        "{out}"
    );
    let (code, out, err) = run(&r, &["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(hook_command(&r, "return-state"), None, "{out}");
    assert!(hook_command(&r, "subagent-card").is_some());
    r.commit("init");
    let (code, out, err) = run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    // The stale entry no longer blocks: no hook runs for a report with no line.
    assert!(
        !r.read(".claude/settings.json")
            .contains("hook return-state")
    );
    // `upgrade` with `card-agents = ["*"]` set by the person removes it too.
    let r = project_of_0_8_1("standard");
    let cfg = r.read("spec-dna.toml");
    let star = "subagent-card = true\ncard-agents = [\"*\"]\n";
    r.write(
        "spec-dna.toml",
        &cfg.replace("subagent-card = true\n", star),
    );
    reconfigure(&r, "");
    add_own_agent(&r);
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(harness_list(&r, "return-states"), Some(Vec::new()));
    assert_eq!(hook_command(&r, "return-state"), None, "{out}");
    // With the card off, the key `[]` has no entry to remove: nothing changes.
    let r = project_of_0_8_1("lite");
    let cfg = r.read("spec-dna.toml");
    let off = "subagent-card = false\nreturn-states = []\n";
    r.write(
        "spec-dna.toml",
        &cfg.replace("subagent-card = false\n", off),
    );
    let (code, out, err) = run(&r, &["check", "--base", "HEAD"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_line_or_a_name_that_starts_with_a_dash_is_a_value_of_its_flag() {
    let r = project_of_0_8_1("standard");
    let cfg = r.read("spec-dna.toml");
    let keys = "subagent-card = true\ncard-agents = [\"spec-dna\", \"--state\"]\nreturn-states = [\"--agent\", \"--state\", \"-x\", \"--blocked\"]\n";
    r.write(
        "spec-dna.toml",
        &cfg.replace("subagent-card = true\n", keys),
    );
    reconfigure(&r, "");
    let card = hook_command(&r, "subagent-card").unwrap();
    assert!(
        card.starts_with("subagent-card --state='--agent' --state='--state' --state='-x' --state='--blocked' --agent=verifier "),
        "{card}"
    );
    assert!(card.contains(" --agent=--state"), "{card}");
    assert!(
        !card.contains(" --state '") && !card.contains(" --agent v"),
        "{card}"
    );
    let fix = hook_command(&r, "fix-limit").unwrap();
    assert!(fix.contains(" --blocked='--blocked'"), "{fix}");
    let tmp = Repo::empty();
    // The agent named `--state` gets the card, with the 4 lines as values.
    let out = run_hook(&r, &tmp, "subagent-card", &start_event("--state"));
    let text = card_of(&out).expect("a card");
    assert!(
        text.ends_with(
            "6. End the report with one line: `--agent`, `--state`, `-x` or `--blocked`."
        ),
        "{text}"
    );
    let out = run_hook(&r, &tmp, "subagent-card", &start_event("builder"));
    assert_eq!(out, "");
    // The 4 lines are the states: a report that ends with `--agent` passes.
    let done = stop_event("verifier", "Done.\n--agent");
    assert_eq!(run_hook(&r, &tmp, "return-state", &done), "");
    let old = stop_event("verifier", "Done.\nState: COMPLETE");
    assert!(block_reason(&run_hook(&r, &tmp, "return-state", &old)).is_some());
    // The key `[]` keeps the empty value in the form with `=`.
    let cfg = r.read("spec-dna.toml");
    let line = cfg
        .lines()
        .find(|l| l.starts_with("return-states"))
        .unwrap();
    r.write("spec-dna.toml", &cfg.replace(line, "return-states = []"));
    reconfigure(&r, "");
    let card = hook_command(&r, "subagent-card").unwrap();
    assert!(card.contains(" --state='' "), "{card}");
    let fix = hook_command(&r, "fix-limit").unwrap();
    assert!(fix.contains(" --blocked=''"), "{fix}");
}

// 0.8.2, the change `guide-and-leftovers`: the notes of `upgrade` for the files
// that name the old version, and for the acceptance records.

/// The files that name the old version `0.7.1`, and a decoy file for each rule
/// of the list.
const OLD_NAMES: [(&str, &str); 3] = [
    (
        ".github/workflows/ci.yml",
        "jobs:\n  check:\n    steps:\n      - run: cargo install spec-dna --version 0.7.1\n",
    ),
    (
        "scripts/install.sh",
        "#!/bin/sh\ncurl -L https://example.test/spec-dna/releases/download/v0.7.1/spec-dna.tgz\n",
    ),
    ("NOTES.txt", "The project pins spec-dna 0.7.1.\n"),
];

/// A project of 0.7.1 with the files of `OLD_NAMES`, and files that name the
/// version and do not count: a lock file, a changelog, a binary file, the version
/// inside a longer number, and a file of the state of spec-dna.
fn project_of_0_7_1_with_old_names() -> Repo {
    let r = Repo::from_fixture("v071", &[]);
    for (path, text) in OLD_NAMES {
        r.write(path, text);
    }
    r.write(
        "Cargo.lock",
        "[[package]]\nname = \"other\"\nversion = \"0.7.1\"\n",
    );
    r.write("CHANGELOG.md", "# Changelog\n\n## 0.7.1\n\nA fix.\n");
    r.write("data/blob.bin", "0.7.1\0\n");
    r.write(
        "data/longer.txt",
        "10.7.1 and 0.7.10 and 0.7.1.2 and 0.7.1x\n",
    );
    r.write(".spec-dna/state.txt", "0.7.1\n");
    r.commit("files that name the old version");
    r
}

/// The `note:` lines of the text output of `upgrade`.
fn notes_of(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.starts_with("note: ")).collect()
}

/// The text of the note about the old version, for the paths `list`.
fn old_version_note(from: &str, count: usize, list: &str) -> String {
    let files = if count == 1 {
        "1 file that upgrade does not write".to_string()
    } else {
        format!("{count} files that upgrade does not write")
    };
    format!(
        "note: the old version `{from}` is still in {files}: {list}. A tag such as `v{from}` counts. upgrade edits none of them. A match can be the version of another tool with the same number. If a file names the version of spec-dna, change it to `{VERSION}` by hand"
    )
}

#[test]
fn upgrade_lists_the_files_outside_its_set_that_name_the_old_version() {
    let r = project_of_0_7_1_with_old_names();
    // The files of `upgrade`, from its own list.
    let (code, json, err) = run(&r, &["upgrade", "--dry-run", "--json"]);
    assert_eq!(code, 0, "{json}{err}");
    let own: Vec<&str> = json
        .split("\"path\":\"")
        .skip(1)
        .filter_map(|s| s.split('"').next())
        .collect();
    assert!(own.contains(&"spec-dna.toml"), "{own:?}");
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    // The tree after `upgrade` differs from the commit in its own files only.
    for line in r.git_out(&["status", "--porcelain", "-uall"]).lines() {
        assert!(own.contains(&&line[3..]), "{line}\n{own:?}");
    }
    // The 3 files, in the order of their paths. No file that `upgrade` writes
    // (the generated files name 0.7.1 too), no lock file, no changelog, no
    // binary file, no longer number and no file of `.spec-dna/`.
    let want = old_version_note(
        "0.7.1",
        3,
        "`.github/workflows/ci.yml`, `NOTES.txt`, `scripts/install.sh`",
    );
    assert!(notes_of(&out).contains(&want.as_str()), "{out}");
    assert_eq!(
        notes_of(&out)
            .iter()
            .filter(|n| n.contains("old version"))
            .count(),
        1,
        "{out}"
    );
    // `upgrade` edits none of them: each file keeps its bytes, and git sees no
    // change in them.
    for (path, text) in OLD_NAMES {
        assert_eq!(r.read(path), text, "{path}");
    }
    let status = r.git_out(&["status", "--porcelain"]);
    for path in OLD_NAMES.map(|(p, _)| p).into_iter().chain([
        "Cargo.lock",
        "CHANGELOG.md",
        "data/blob.bin",
        "data/longer.txt",
    ]) {
        assert!(!status.contains(path), "{path}\n{status}");
    }
    assert!(status.contains("spec-dna.toml"), "{status}");
    // Guard: after the commit the pin is the new version, so a second run is
    // silent about the files that it no longer changes.
    r.commit("move to the new version");
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("nothing to change"), "{out}");
    assert!(!out.contains("old version"), "{out}");
}

/// A generated file that a person edited stays: `upgrade` reports it as `kept`,
/// so it is not a file to edit by hand for the version.
#[test]
fn the_list_of_the_old_version_leaves_out_a_kept_harness_file() {
    let r = project_of_0_7_1_with_old_names();
    let path = ".claude/agents/verifier.md";
    let text = r.read(path);
    assert!(text.contains("<!-- spec-dna harness v0.7.1 "), "{text}");
    r.write(path, &text.replacen("\n---\n", "\n---\nMy own rule.\n", 1));
    r.commit("an edited generated file");
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.lines().any(|l| l.contains("kept") && l.contains(path)),
        "{out}"
    );
    assert_eq!(
        r.read(path),
        text.replacen("\n---\n", "\n---\nMy own rule.\n", 1)
    );
    let note = notes_of(&out)
        .into_iter()
        .find(|n| n.contains("old version"))
        .expect("a note");
    assert!(note.contains("is still in 3 files"), "{note}");
    assert!(!note.contains(path), "{note}");
}

#[test]
fn the_list_of_the_old_version_has_at_most_20_paths() {
    let r = project_of_0_7_1_with_old_names();
    for n in 0..25 {
        r.write(&format!("old/f{n:02}.txt"), "spec-dna 0.7.1\n");
    }
    r.commit("25 more files");
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    let note = notes_of(&out)
        .into_iter()
        .find(|n| n.contains("old version"))
        .expect("a note");
    assert!(
        note.contains("is still in 28 files that upgrade does not write: "),
        "{note}"
    );
    // 2 files sort before `old/`, and `scripts/install.sh` after it.
    assert_eq!(note.matches("`old/f").count(), 18, "{note}");
    assert!(note.contains(", and 8 more. A tag such as"), "{note}");
    assert!(!note.contains('\n'), "{note}");
}

#[test]
fn a_project_with_no_file_that_names_the_old_version_gets_no_note() {
    let r = Repo::from_fixture("v071", &[]);
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("old version"), "{out}");
}

/// The text of a note or of a JSON array item, as JSON writes it.
fn json_text(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[test]
fn upgrade_json_has_the_notes_of_the_text_output() {
    let r = project_of_0_7_1_with_old_names();
    let (code, text, err) = run(&r, &["upgrade", "--dry-run"]);
    assert_eq!(code, 0, "{text}{err}");
    let notes: Vec<String> = notes_of(&text)
        .iter()
        .map(|n| json_text(n.strip_prefix("note: ").unwrap()))
        .collect();
    // The advisor rule and the old version: more than one note.
    assert!(notes.len() >= 2, "{text}");
    let (code, json, err) = run(&r, &["upgrade", "--dry-run", "--json"]);
    assert_eq!(code, 0, "{json}{err}");
    let want = format!("\"notes\":[\"{}\"]", notes.join("\",\""));
    assert!(json.contains(&want), "{want}\n{json}");
    // A second run has the field, and none of the 2 notes of the first run. The
    // note about `typos` is not about a change of the plan, so it stays.
    let (code, _, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{err}");
    r.commit("move to the new version");
    let (code, json, err) = run(&r, &["upgrade", "--json"]);
    assert_eq!(code, 0, "{json}{err}");
    assert!(json.contains("\"notes\":["), "{json}");
    assert!(!json.contains("old version"), "{json}");
    assert!(!json.contains("acceptance record"), "{json}");
}

/// A record of an open change, with the minimal fields that the reader needs.
fn record_of(paths: &str) -> String {
    format!(
        "format = 2\nchange = \"demo\"\nscope = [\"src/**\"]\npaths = [{paths}]\ntree = \"0000000000000000\"\nresult = \"accepted\"\nacknowledged-by = []\n"
    )
}

/// A project of 0.8.1 with a pin of 0.8.0, 2 open changes with a record, and the
/// code that the records list.
fn project_with_2_records() -> Repo {
    let r = project_of_0_8_1("standard");
    let cfg = r.read("spec-dna.toml");
    assert!(cfg.contains(&format!("spec-dna = \"{VERSION}\"")), "{cfg}");
    r.write(
        "spec-dna.toml",
        &cfg.replacen(
            &format!("spec-dna = \"{VERSION}\""),
            "spec-dna = \"0.8.0\"",
            1,
        ),
    );
    r.write("src/a.rs", "fn a() {}\n");
    r.write("src/b.rs", "fn b() {}\n");
    r.write(
        "docs/intent/pump/acceptance.toml",
        &record_of("\"src/a.rs\""),
    );
    r.write(
        "docs/intent/valve/acceptance.toml",
        &record_of("\"src/a.rs\", \"src/b.rs\""),
    );
    r.commit("2 open changes with a record");
    r
}

#[test]
fn upgrade_names_the_acceptance_records_that_stay_valid() {
    let r = project_with_2_records();
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    // `upgrade` writes the configuration only: it is a tool file, so it is no
    // code path, and the hash of `paths` of each record stays. The records of
    // this test hold a made up `tree`: the note does not read it.
    let want = "note: the commit of upgrade makes none of these acceptance records stale (SD929): `pump`, `valve`. upgrade changes no code path that a record lists or that its scope matches. The note does not check the state of a record before the commit";
    assert!(notes_of(&out).contains(&want), "{out}");
    // A second run is silent.
    r.commit("move to the new version");
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("nothing to change"), "{out}");
    assert!(!out.contains("acceptance record"), "{out}");
}

#[test]
fn the_note_on_records_counts_the_records_that_it_cannot_read() {
    let r = project_with_2_records();
    r.write("docs/intent/bad/acceptance.toml", "format = 2\n[[[\n");
    r.commit("a record that does not read");
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    let want = "note: the commit of upgrade makes none of these acceptance records stale (SD929): `pump`, `valve`. upgrade changes no code path that a record lists or that its scope matches. The note does not check the state of a record before the commit. 1 record could not be read, so the note leaves it out";
    assert!(notes_of(&out).contains(&want), "{out}");
    // Only unreadable records: the note says so.
    let r = project_with_2_records();
    r.git(&["rm", "-q", "docs/intent/pump/acceptance.toml"]);
    r.git(&["rm", "-q", "docs/intent/valve/acceptance.toml"]);
    r.write("docs/intent/bad/acceptance.toml", "format = 2\n[[[\n");
    r.write("docs/intent/bad2/acceptance.toml", "format = 2\n[[[\n");
    r.commit("only records that do not read");
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    let want = "note: 2 acceptance records could not be read, so the note on the records that the commit of upgrade makes stale (SD929) names no record";
    assert!(notes_of(&out).contains(&want), "{out}");
}

/// Guard: no record, no note.
#[test]
fn upgrade_prints_no_note_on_records_for_a_project_with_none() {
    let r = project_of_0_7_1_with_old_names();
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("acceptance record"), "{out}");
}

// --- the keys `large-change` and `watch-paths` of [change] (ADR 0040, rules 20 to 22) ---

/// The line of the key `key` in the table `[change]`.
fn change_line(r: &Repo, key: &str) -> String {
    let text = r.read("spec-dna.toml");
    let mut in_change = false;
    for line in text.lines() {
        if line.starts_with('[') {
            in_change = line.starts_with("[change]");
        } else if in_change && line.starts_with(&format!("{key} = ")) {
            return line.to_string();
        }
    }
    panic!("no key `{key}` in [change]: {text}");
}

/// `large-change` as `(files, lines)`, or `None` when the key is absent.
fn large_change(r: &Repo) -> Option<(i64, i64)> {
    let t = table(r);
    let v = t.get("change")?.get("large-change")?;
    Some((
        v.get("files").and_then(toml::Value::as_integer)?,
        v.get("lines").and_then(toml::Value::as_integer)?,
    ))
}

/// `watch-paths`, or `None` when the key is absent.
fn watch_paths(r: &Repo) -> Option<Vec<String>> {
    let t = table(r);
    let list = t.get("change")?.get("watch-paths")?.as_array()?;
    Some(
        list.iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect(),
    )
}

/// A repository with the files of the proof of rule 21, all committed: a
/// workflow that runs `pytest`, a workflow that runs no test, a rule file, a
/// runner file in a fixture folder (never listed), and `pyproject.toml` (never listed).
fn repo_with_gates() -> Repo {
    let r = repo();
    r.write(
        ".github/workflows/test.yml",
        "name: test\non: push\njobs:\n  t:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: pytest -q\n",
    );
    r.write(
        ".github/workflows/lint.yml",
        "name: lint\non: push\njobs:\n  l:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo clippy\n",
    );
    r.write("CONTRIBUTING.md", "# Contributing\n\nRun the tests.\n");
    r.write("tests/fixtures/x/jest.config.js", "module.exports = {};\n");
    r.write("pyproject.toml", "[project]\nname = \"x\"\n");
    r.commit("the project");
    r
}

#[test]
fn standard_and_strict_write_the_two_change_keys_with_a_comment() {
    for profile in ["standard", "strict"] {
        let r = repo();
        let (code, out, err) = init_with(
            &r,
            &format!("profile = \"{profile}\"\nharness = \"none\"\n"),
            &[],
        );
        assert_eq!(code, 0, "{profile}: {out}{err}");
        assert_eq!(large_change(&r), Some((100, 10000)), "{profile}");
        assert_eq!(watch_paths(&r), Some(Vec::new()), "{profile}");
        for key in ["large-change", "watch-paths"] {
            let line = change_line(&r, key);
            assert!(line.contains("  # "), "{profile}: no comment: {line}");
        }
        assert!(
            change_line(&r, "large-change")
                .starts_with("large-change = { files = 100, lines = 10000 }"),
            "{profile}"
        );
        // `check` accepts the file.
        r.commit("adopt spec-dna");
        let (code, out, err) = run(&r, &["check"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
    }
}

#[test]
fn the_preview_shows_both_change_keys_and_writes_nothing() {
    let r = repo_with_gates();
    let (code, out, err) = init_with(
        &r,
        "profile = \"standard\"\nharness = \"none\"\n",
        &["--dry-run"],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("\nlarge-change = { files = 100, lines = 10000 }"),
        "{out}"
    );
    assert!(
        out.contains("\nwatch-paths = [\".github/workflows/test.yml\", \"CONTRIBUTING.md\"]"),
        "{out}"
    );
    assert!(!r.dir.join("spec-dna.toml").exists());
}

#[test]
fn non_interactive_writes_the_detected_list_of_the_root_files_that_git_tracks() {
    let r = repo_with_gates();
    // An untracked file of a listed name is not in the list: git does not track it.
    r.write("tox.ini", "[tox]\n");
    let (code, out, err) = run(&r, &["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(large_change(&r), Some((100, 10000)));
    // The workflow that runs `pytest` and `CONTRIBUTING.md`: sorted. Not in the
    // list: the workflow with no test, `tests/fixtures/x/jest.config.js` (in a
    // fixture folder), `pyproject.toml`, and the untracked `tox.ini`.
    assert_eq!(
        watch_paths(&r),
        Some(vec![
            ".github/workflows/test.yml".to_string(),
            "CONTRIBUTING.md".to_string()
        ])
    );
}

#[test]
fn the_detected_list_names_each_root_test_gate_and_rule_file() {
    let r = repo();
    let names = [
        "pytest.ini",
        "tox.ini",
        "jest.config.ts",
        "vitest.config.mjs",
        "playwright.config.ts",
        ".config/nextest.toml",
        "phpunit.xml.dist",
        "karma.conf.js",
        ".mocharc.json",
        ".pre-commit-config.yaml",
        ".husky/pre-commit",
        "lefthook.yml",
        ".gitlab-ci.yml",
        "AGENTS.md",
        "CLAUDE.md",
        "CONTRIBUTING.md",
        "CODEOWNERS",
        ".github/CODEOWNERS",
        "_typos.toml",
        "typos.toml",
        ".typos.toml",
    ];
    for name in names {
        let text = if name == ".gitlab-ci.yml" {
            "test:\n  script:\n    - pytest\n"
        } else {
            "x\n"
        };
        r.write(name, text);
    }
    r.commit("the project");
    let (code, out, err) = init_with(&r, "profile = \"standard\"\nharness = \"none\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    // The list follows the order of the paths. A runner configuration and a rule
    // file for agents that the list takes by its name give `**/<file name>`; each
    // other item keeps its text (ADR 0040, the amendment of 2026-12-10).
    let want = [
        "**/.config/nextest.toml",
        ".github/CODEOWNERS",
        ".gitlab-ci.yml",
        ".husky/pre-commit",
        "**/.mocharc.json",
        ".pre-commit-config.yaml",
        ".typos.toml",
        "**/AGENTS.md",
        "**/CLAUDE.md",
        "CODEOWNERS",
        "CONTRIBUTING.md",
        "_typos.toml",
        "**/jest.config.ts",
        "**/karma.conf.js",
        "lefthook.yml",
        "**/phpunit.xml.dist",
        "**/playwright.config.ts",
        "**/pytest.ini",
        "**/tox.ini",
        "typos.toml",
        "**/vitest.config.mjs",
    ];
    assert_eq!(
        watch_paths(&r),
        Some(want.iter().map(|w| w.to_string()).collect())
    );
}

#[test]
fn a_name_in_two_folders_gives_one_glob() {
    let r = repo();
    r.write("AGENTS.md", "# Rules\n");
    r.write("sub/AGENTS.md", "# Rules\n");
    r.write("web/jest.config.ts", "export default {};\n");
    r.write("api/jest.config.ts", "export default {};\n");
    r.commit("the project");
    let (code, out, err) = run(&r, &["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        watch_paths(&r),
        Some(vec![
            "**/AGENTS.md".to_string(),
            "**/jest.config.ts".to_string()
        ])
    );
    assert!(
        change_line(&r, "watch-paths")
            .starts_with("watch-paths = [\"**/AGENTS.md\", \"**/jest.config.ts\"]"),
        "{}",
        change_line(&r, "watch-paths")
    );
}

#[test]
fn upgrade_keeps_a_literal_list_that_an_earlier_init_wrote() {
    let r = repo();
    r.write("AGENTS.md", "# Rules\n");
    r.write("sub/AGENTS.md", "# Rules\n");
    r.commit("the project");
    let (code, out, err) = init_with(&r, "profile = \"standard\"\nharness = \"none\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    // A configuration of 0.9.1 or earlier has the literal paths.
    let text = r
        .read("spec-dna.toml")
        .replace("[\"**/AGENTS.md\"]", "[\"AGENTS.md\", \"sub/AGENTS.md\"]");
    assert!(
        text.contains("watch-paths = [\"AGENTS.md\", \"sub/AGENTS.md\"]"),
        "{text}"
    );
    r.write("spec-dna.toml", &text);
    r.commit("adopt");
    let (code, out, err) = run(&r, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read("spec-dna.toml"), text);
}

#[test]
fn non_interactive_lists_a_runner_file_in_a_folder_a_nested_rule_file_and_a_rule_folder() {
    let r = repo();
    r.write("packages/web/jest.config.ts", "export default {};\n");
    r.write("tests/fixtures/x/jest.config.js", "module.exports = {};\n");
    r.write(".cursor/rules/a.mdc", "A rule.\n");
    r.write(".cursor/rules/b.mdc", "A rule.\n");
    r.write("sub/AGENTS.md", "# Rules\n");
    r.write("vendor/p/AGENTS.md", "# Rules\n");
    r.write("sub/lefthook.yml", "x\n");
    r.commit("the project");
    let (code, out, err) = run(&r, &["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    // Sorted. Not in the list: the fixture, the vendored file, and the hook
    // file in a folder.
    assert_eq!(
        watch_paths(&r),
        Some(vec![
            ".cursor/rules/**".to_string(),
            "**/jest.config.ts".to_string(),
            "**/AGENTS.md".to_string(),
        ])
    );
}

#[test]
fn an_answers_key_replaces_the_detected_values() {
    let r = repo_with_gates();
    let (code, out, err) = init_with(
        &r,
        "profile = \"strict\"\nharness = \"none\"\nchange-large-change = { files = 40, lines = 900 }\nchange-watch-paths = [\"Makefile\", \"ci/**\"]\n",
        &[],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(large_change(&r), Some((40, 900)));
    assert_eq!(
        watch_paths(&r),
        Some(vec!["Makefile".to_string(), "ci/**".to_string()])
    );
    // An empty list replaces the detected list too.
    let r = repo_with_gates();
    let (code, out, err) = init_with(
        &r,
        "profile = \"standard\"\nharness = \"none\"\nchange-watch-paths = []\n",
        &[],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(watch_paths(&r), Some(Vec::new()));
    assert_eq!(large_change(&r), Some((100, 10000)));
}

#[test]
fn a_bad_answers_value_gives_exit_code_2_and_names_the_key() {
    let cases = [
        ("change-large-change = 100", "change-large-change"),
        (
            "change-large-change = { files = 0, lines = 10 }",
            "change-large-change",
        ),
        (
            "change-large-change = { files = 10 }",
            "change-large-change",
        ),
        (
            "change-large-change = { files = 10, lines = 1000001 }",
            "change-large-change",
        ),
        (
            "change-watch-paths = \"CONTRIBUTING.md\"",
            "change-watch-paths",
        ),
        ("change-watch-paths = [\"/abs\"]", "change-watch-paths"),
        ("change-watch-paths = [1]", "change-watch-paths"),
    ];
    for (line, key) in cases {
        let r = repo();
        let (code, out, err) = init_with(
            &r,
            &format!("profile = \"standard\"\nharness = \"none\"\n{line}\n"),
            &[],
        );
        assert_eq!(code, 2, "{line}: {out}{err}");
        // The key is known: the error is about its value, not an unknown key.
        assert!(
            !err.contains("unknown key") && err.contains(&format!("`{key}`")),
            "{line}: {err}"
        );
        assert!(!r.dir.join("spec-dna.toml").exists(), "{line}");
    }
}

#[test]
fn the_error_of_an_unknown_answers_key_lists_the_two_new_keys() {
    let r = repo();
    let (code, out, err) = init_with(&r, "profile = \"standard\"\ninvented = 1\n", &[]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("unknown key `invented`"), "{err}");
    assert!(
        err.contains("change-large-change") && err.contains("change-watch-paths"),
        "{err}"
    );
}

#[test]
fn lite_writes_neither_change_key_and_the_answers_keys_give_a_note() {
    let note = "note: the answers keys `change-large-change` and `change-watch-paths` have no effect in `lite`; SD917 is off";
    let r = repo_with_gates();
    let (code, out, err) = init_with(
        &r,
        "profile = \"lite\"\nharness = \"none\"\nchange-watch-paths = [\"Makefile\"]\n",
        &[],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out.matches(note).count(), 1, "{out}");
    assert_eq!(large_change(&r), None);
    assert_eq!(watch_paths(&r), None);
    // Both answers keys give the note once.
    let r = repo_with_gates();
    let (code, out, err) = init_with(
        &r,
        "profile = \"lite\"\nharness = \"none\"\nchange-large-change = { files = 5, lines = 50 }\nchange-watch-paths = []\n",
        &["--dry-run", "--json"],
    );
    assert_eq!(code, 0, "{out}{err}");
    // The items of `notes` in the JSON have no `note: ` prefix.
    let bare = note.strip_prefix("note: ").unwrap();
    assert!(out.contains(bare) && !out.contains(note), "{out}");
    // Guard: with no answers key, `lite` prints no note and writes no key.
    let r = repo_with_gates();
    let (code, out, err) = init_with(&r, "profile = \"lite\"\nharness = \"none\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("have no effect in `lite`"), "{out}");
    assert_eq!(large_change(&r), None);
    assert_eq!(watch_paths(&r), None);
}

#[test]
fn reconfigure_keeps_the_two_keys_of_the_file_and_adds_none() {
    let r = repo_with_gates();
    let (code, out, err) = init_with(&r, "profile = \"standard\"\nharness = \"none\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(large_change(&r), Some((100, 10000)));
    // The project edits both keys by hand.
    let text = r
        .read("spec-dna.toml")
        .replace("files = 100, lines = 10000", "files = 7, lines = 70")
        .replace(
            "watch-paths = [\".github/workflows/test.yml\", \"CONTRIBUTING.md\"]",
            "watch-paths = [\"Makefile\"]",
        );
    r.write("spec-dna.toml", &text);
    r.commit("adopt and edit");
    let (code, out, err) = run(&r, &["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(large_change(&r), Some((7, 70)));
    assert_eq!(watch_paths(&r), Some(vec!["Makefile".to_string()]));
    // A file with no key gets none from `--reconfigure`, also with files that
    // the detection lists (a guard after the proof above).
    let text = r
        .read("spec-dna.toml")
        .lines()
        .filter(|l| !l.starts_with("large-change = ") && !l.starts_with("watch-paths = "))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    r.write("spec-dna.toml", &text);
    r.commit("remove the keys");
    let (code, out, err) = run(&r, &["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(large_change(&r), None);
    assert_eq!(watch_paths(&r), None);
    // An answers file that names a key writes it (rule 20), and no other key.
    let (code, out, err) = init_with(
        &r,
        "change-watch-paths = [\"Makefile\"]\n",
        &["--reconfigure"],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(watch_paths(&r), Some(vec!["Makefile".to_string()]));
    assert_eq!(large_change(&r), None);
}
