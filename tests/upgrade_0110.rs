//! The advisor role leaves the product (0.11.0, ADR 0062). The fixtures
//! `tests/fixtures/upgrade/v0104*/` are projects that the real binary 0.10.4
//! wrote, all with the harness `lean`: `v0104/` is the default of `standard`
//! (no advisor), `v0104-advisor/` is `standard` with an advisor model, and
//! `v0104-strict/` is the default of `strict`, which had an advisor in 0.10.4.
//! `tests/fixtures/upgrade/make.sh v0104` records how they were made. A test
//! here runs no old binary.

mod common;

use common::*;

const OLD: &str = "0.10.4";
const FALLBACK: &str = ".claude/agents/fallback-advisor.md";
const SETTINGS: &str = ".claude/settings.json";
const DATE: &str = "2027-01-05";
const LINK: &str = "https://claude.com/changelog/claude-code-advisor-turns-off-by-default";

/// The project of a fixture, as the real binary 0.10.4 wrote it.
fn project(fixture: &str) -> Repo {
    Repo::from_fixture(fixture, &[])
}

/// The project of a fixture with the version of each file at the version of
/// this binary: the pin of `spec-dna.toml` and the marker of each generated
/// file. The hash of a marker does not cover the version, so it stays. Then an
/// `upgrade` shows only what the removal of the advisor changes, whatever the
/// version of the binary is. The tree is committed, as `upgrade` needs a clean
/// tree.
fn current(fixture: &str) -> Repo {
    let r = project(fixture);
    for (path, bytes) in tree_bytes(&r.dir) {
        if path.starts_with(".git/") {
            continue;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        if text.contains(OLD) {
            r.write(&path, &text.replace(OLD, VERSION));
        }
    }
    r.commit("the files at the version of this binary");
    r
}

/// The paths that the report names with `word`.
fn named(out: &str, word: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| l.strip_prefix(&format!("{word} ")))
        .map(|p| p.split(':').next().unwrap().to_string())
        .collect()
}

fn status(repo: &Repo) -> String {
    repo.git_out(&["status", "--porcelain", "-uall"])
}

fn init_with(r: &Repo, answers: &str) -> (i32, String, String) {
    let path = format!("{}-answers.toml", r.dir.display());
    std::fs::write(&path, answers).unwrap();
    let out = r.run(&["init", "--answers", path.as_str()]);
    let _ = std::fs::remove_file(&path);
    out
}

/// A text that no generated file may have after the upgrade.
fn names_the_advisor(text: &str) -> bool {
    let t = text.to_lowercase();
    t.contains("advisor") || t.contains("fallback-advisor")
}

#[test]
fn the_fixtures_are_the_files_that_0_10_4_wrote() {
    // Standard has no advisor in 0.10.4: the row says `none`, and no file or key exists.
    let a = project("v0104");
    assert!(
        a.read("spec-dna.toml")
            .contains("advisor = { claude-code = \"none\"")
    );
    assert!(!a.dir.join(FALLBACK).exists());
    assert!(!a.read(SETTINGS).contains("advisorModel"));
    assert!(
        a.read(".claude/agents/acceptor.md")
            .contains("Advisor: do not consult the advisor")
    );
    for name in ["v0104-advisor", "v0104-strict"] {
        let r = project(name);
        assert!(
            r.read("spec-dna.toml")
                .contains("advisor = { claude-code = \"fable\""),
            "{name}"
        );
        assert!(r.dir.join(FALLBACK).exists(), "{name}");
        assert!(
            r.read(SETTINGS).contains("\"advisorModel\": \"fable\""),
            "{name}"
        );
        assert!(
            r.read(SETTINGS).contains("--agent=fallback-advisor"),
            "{name}"
        );
        assert!(
            r.read("CLAUDE.md").contains("brief `fallback-advisor`"),
            "{name}"
        );
        assert!(
            r.read(FALLBACK).contains(&format!("harness v{OLD} h:")),
            "{name}"
        );
    }
}

#[test]
fn a_standard_project_with_no_advisor_loses_only_the_advisor_lines() {
    let r = current("v0104");
    let before = tree_bytes(&r.dir);
    let (code, out, err) = r.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        named(&out, "wrote"),
        [
            ".claude/agents/acceptor.md",
            ".claude/agents/model-team.md",
            ".claude/skills/spec-dna-review/SKILL.md",
            "REVIEW.md"
        ],
        "{out}"
    );
    assert!(named(&out, "removed").is_empty(), "{out}");
    assert!(!out.contains("kept "), "{out}");
    assert!(
        out.contains("errors of `check --all` on the new tree: none"),
        "{out}"
    );
    // Each other byte of the tree stays.
    let after = tree_bytes(&r.dir);
    let changed: Vec<&String> = before
        .iter()
        .filter(|(p, b)| after.iter().find(|(q, _)| q == p).map(|(_, c)| c) != Some(b))
        .map(|(p, _)| p)
        .collect();
    assert_eq!(changed.len(), 4, "{changed:?}");
    // The acceptor file loses its line.
    assert!(!r.read(".claude/agents/acceptor.md").contains("Advisor:"));
    for p in named(&out, "wrote") {
        assert!(!names_the_advisor(&r.read(&p)), "{p}");
    }
    // `check` has no SD508: the row says `none`.
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD508"), "{out}");
}

#[test]
fn an_advisor_model_goes_with_its_agent_file_and_its_key() {
    for name in ["v0104-advisor", "v0104-strict"] {
        let r = current(name);
        let toml = r.read("spec-dna.toml");
        let (code, out, err) = r.run(&["upgrade"]);
        assert_eq!(code, 0, "{name}: {out}{err}");
        assert_eq!(named(&out, "removed"), [FALLBACK], "{name}: {out}");
        assert!(
            named(&out, "wrote").contains(&SETTINGS.to_string()),
            "{name}: {out}"
        );
        assert!(!r.dir.join(FALLBACK).exists(), "{name}");
        let settings = r.read(SETTINGS);
        assert!(!settings.contains("advisorModel"), "{name}: {settings}");
        assert!(!settings.contains("fallback-advisor"), "{name}: {settings}");
        // The hooks stay, with one agent less. The keys of the person stay.
        assert!(
            settings.contains("spec-dna hook subagent-card --agent=verifier"),
            "{name}: {settings}"
        );
        assert!(
            settings.contains("\"model\": \"opus\""),
            "{name}: {settings}"
        );
        // The line of `CLAUDE.md` has no advisor.
        assert!(!names_the_advisor(&r.read("CLAUDE.md")), "{name}");
        // `upgrade` never edits the configuration.
        assert_eq!(
            r.read("spec-dna.toml"),
            toml.replace(OLD, VERSION),
            "{name}"
        );
        // The warning stays until the owner removes the entry.
        let (code, out, err) = r.run(&["check", "--all"]);
        assert_eq!(code, 0, "{name}: {out}{err}");
        let line = out
            .lines()
            .find(|l| l.contains("warning SD508 advisor-configured"))
            .unwrap_or_else(|| panic!("{name}: {out}"));
        assert!(line.contains(DATE) && line.contains(LINK), "{name}: {line}");
        assert!(line.contains("`fable`"), "{name}: {line}");
        assert!(!out.contains("error SD5"), "{name}: {out}");
    }
}

#[test]
fn a_second_upgrade_changes_nothing_and_check_gives_no_new_finding() {
    for name in ["v0104", "v0104-advisor", "v0104-strict"] {
        let r = current(name);
        r.git(&["switch", "-q", "-c", "up"]);
        let (code, out, err) = r.run(&["upgrade"]);
        assert_eq!(code, 0, "{name}: {out}{err}");
        r.commit("upgrade");
        let before = tree_bytes(&r.dir);
        for args in [&["upgrade"][..], &["upgrade", "--dry-run"], &["init"]] {
            let (code, out, err) = r.run(args);
            assert_eq!(code, 0, "{name} {args:?}: {out}{err}");
            if args[0] == "upgrade" {
                assert!(out.contains("nothing to change"), "{name} {args:?}: {out}");
            }
            assert_eq!(tree_bytes(&r.dir), before, "{name} {args:?}: {out}");
        }
        assert_eq!(status(&r), "", "{name}");
        let (code, out, err) = r.run(&["check", "--base", "main"]);
        assert_eq!(code, 0, "{name}: {out}{err}");
        assert!(
            out.contains("0 new errors and 0 new warnings"),
            "{name}: {out}"
        );
    }
}

#[test]
fn an_agent_file_with_a_hand_edit_stays_and_the_report_says_so() {
    let r = current("v0104-advisor");
    let text = r.read(FALLBACK);
    r.write(FALLBACK, &format!("{text}\nMy own rule.\n"));
    r.commit("edit the agent file");
    let (code, out, err) = r.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(named(&out, "removed").is_empty(), "{out}");
    assert!(
        out.lines().any(|l| l.starts_with(&format!(
            "kept {FALLBACK}: edited by hand (SD501), and the advisor role ended; delete the file if you do not need it"
        ))),
        "{out}"
    );
    assert!(r.read(FALLBACK).ends_with("My own rule.\n"));
    // The other files and the key follow the plan. The report lists the file.
    assert!(!r.read(SETTINGS).contains("advisorModel"));
    assert!(out.contains("SD501"), "{out}");
    // The edited file keeps giving SD501 until the person deletes it.
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.lines()
            .any(|l| l.contains(FALLBACK) && l.contains("error SD501")),
        "{out}"
    );
    std::fs::remove_file(r.dir.join(FALLBACK)).unwrap();
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_value_of_a_person_in_advisor_model_stays() {
    let r = current("v0104-advisor");
    let text = r.read(SETTINGS);
    r.write(
        SETTINGS,
        &text.replace(
            "\"advisorModel\": \"fable\"",
            "\"advisorModel\": \"my-model\"",
        ),
    );
    r.commit("a person sets the key");
    let (code, out, err) = r.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.read(SETTINGS).contains("\"advisorModel\": \"my-model\""));
    // The agent file goes, because its marker shows no edit.
    assert_eq!(named(&out, "removed"), [FALLBACK], "{out}");
    // The report names the key that stays, one line. A run with nothing to
    // write prints no `kept` line, as for each other kept file.
    let kept = |out: &str| {
        out.lines()
            .filter(|l| {
                l.starts_with(
                    "kept advisorModel: its value is not the one that spec-dna 0.10.4 wrote",
                )
            })
            .count()
    };
    assert_eq!(kept(&out), 1, "{out}");
    r.commit("upgrade");
    let (code, out, err) = r.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("nothing to change"), "{out}");
    assert_eq!(kept(&out), 0, "{out}");
}

#[test]
fn an_entry_removed_before_upgrade_leaves_another_model_with_a_line_that_says_so() {
    // The order that SD508 gave in the first text: remove the entry, then
    // upgrade. The model of the entry was `opus`.
    let r = current("v0104-advisor");
    let toml = r
        .read("spec-dna.toml")
        .replace("claude-code = \"fable\"", "claude-code = \"opus\"");
    r.write("spec-dna.toml", &toml);
    let s = r
        .read(SETTINGS)
        .replace("\"advisorModel\": \"fable\"", "\"advisorModel\": \"opus\"");
    r.write(SETTINGS, &s);
    r.commit("the advisor is opus");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(out.contains("warning SD508"), "{out}");
    // The message gives the order that works: `upgrade`, then the entry.
    let msg = out.lines().find(|l| l.contains("warning SD508")).unwrap();
    let (up, rm) = (
        msg.find("Run `spec-dna upgrade`"),
        msg.find("then remove the entry"),
    );
    assert!(up.is_some() && rm.is_some() && up < rm, "{msg}");
    let cut: String = toml
        .lines()
        .filter(|l| !l.starts_with("advisor = "))
        .map(|l| format!("{l}\n"))
        .collect();
    r.write("spec-dna.toml", &cut);
    r.commit("remove the entry first");
    let (code, out, err) = r.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.read(SETTINGS).contains("\"advisorModel\": \"opus\""));
    assert!(
        out.lines().any(|l| l.starts_with("kept advisorModel:")),
        "{out}"
    );
}

#[test]
fn upgrade_first_removes_the_model_of_the_entry_and_check_is_clean_after_the_entry_goes() {
    let r = current("v0104-advisor");
    let toml = r
        .read("spec-dna.toml")
        .replace("claude-code = \"fable\"", "claude-code = \"opus\"");
    r.write("spec-dna.toml", &toml);
    let s = r
        .read(SETTINGS)
        .replace("\"advisorModel\": \"fable\"", "\"advisorModel\": \"opus\"");
    r.write(SETTINGS, &s);
    r.commit("the advisor is opus");
    let (code, out, err) = r.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.read(SETTINGS).contains("advisorModel"));
    assert!(!out.contains("kept advisorModel"), "{out}");
    let cut: String = toml
        .lines()
        .filter(|l| !l.starts_with("advisor = "))
        .map(|l| format!("{l}\n"))
        .collect();
    r.write("spec-dna.toml", &cut);
    r.commit("upgrade, then remove the entry");
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_file_with_no_marker_stays_and_the_report_says_so() {
    let r = current("v0104-advisor");
    r.write(FALLBACK, "# my own agent\n");
    r.commit("an own file");
    let (code, out, err) = r.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(named(&out, "removed").is_empty(), "{out}");
    assert!(
        out.lines().any(|l| l.starts_with(&format!(
            "kept {FALLBACK}: no marker (an own file or a symbolic link)"
        ))),
        "{out}"
    );
    assert_eq!(r.read(FALLBACK), "# my own agent\n");
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_stays_and_the_report_says_so() {
    let r = current("v0104-advisor");
    let text = r.read(FALLBACK);
    r.write("real-advisor.md", &text);
    std::fs::remove_file(r.dir.join(FALLBACK)).unwrap();
    std::os::unix::fs::symlink("../../real-advisor.md", r.dir.join(FALLBACK)).unwrap();
    r.commit("a link");
    let (code, out, err) = r.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(named(&out, "removed").is_empty(), "{out}");
    assert!(
        out.lines().any(|l| l.starts_with(&format!(
            "kept {FALLBACK}: no marker (an own file or a symbolic link)"
        ))),
        "{out}"
    );
    assert!(
        std::fs::symlink_metadata(r.dir.join(FALLBACK))
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(r.read("real-advisor.md"), text);
    // `check` reads the file through the link, and its text says what to do.
    r.commit("upgrade");
    let (_, out, _) = r.run(&["check", "--all"]);
    let line = out
        .lines()
        .find(|l| l.contains(FALLBACK) && l.contains("SD502"))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        line.contains("or delete the file (`upgrade` keeps a symbolic link)"),
        "{line}"
    );
}

#[test]
fn reconfigure_from_the_level_none_keeps_the_advisor_model_of_a_person() {
    // 0.10.4 wrote no key at the level `none`, so the key is not generated.
    let r = Repo::with_config(
        "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\n\n[harness]\nlevel = \"none\"\n",
    );
    r.write(SETTINGS, "{\n  \"advisorModel\": \"fable\"\n}\n");
    r.commit("a person sets the key");
    let path = format!("{}-answers.toml", r.dir.display());
    std::fs::write(&path, "harness = \"lean\"\n").unwrap();
    let (code, out, err) = r.run(&["init", "--reconfigure", "--answers", path.as_str()]);
    let _ = std::fs::remove_file(&path);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.read(SETTINGS).contains("\"advisorModel\": \"fable\""),
        "{out}"
    );
    assert!(
        out.lines()
            .any(|l| l.trim_start().starts_with("kept advisorModel:")),
        "{out}"
    );
}

#[test]
fn an_entry_that_the_owner_removed_first_gives_the_value_fable_to_remove() {
    // 0.10.4 read a table with no row as `fable`, so `upgrade` removes this value.
    let r = current("v0104-strict");
    let toml = r.read("spec-dna.toml");
    let cut: String = toml
        .lines()
        .filter(|l| !l.starts_with("advisor = "))
        .map(|l| format!("{l}\n"))
        .collect();
    r.write("spec-dna.toml", &cut);
    r.commit("remove the entry");
    let (code, out, err) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD508"), "{out}{err}");
    assert_eq!(code, 1, "the files are outdated: {out}");
    let (code, out, err) = r.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.read(SETTINGS).contains("advisorModel"));
    assert!(!r.dir.join(FALLBACK).exists());
}

#[test]
fn reconfigure_removes_the_same_files_and_writes_no_row() {
    let r = current("v0104-advisor");
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.dir.join(FALLBACK).exists(), "{out}");
    assert!(!r.read(SETTINGS).contains("advisorModel"));
    let toml = r.read("spec-dna.toml");
    assert!(!toml.contains("advisor"), "{toml}");
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD508"), "{out}");
}

#[test]
fn sd508_follows_the_profile_and_the_model() {
    // (profile, row, warns)
    let cases = [
        ("standard", "advisor = { claude-code = \"fable\" }", true),
        (
            "strict",
            "advisor = { claude-code = \"opus\", agent = \"opus\" }",
            true,
        ),
        ("lite", "advisor = { claude-code = \"fable\" }", false),
        ("standard", "advisor = { agent = \"opus\" }", true),
        ("standard", "advisor = { claude-code = \"none\" }", false),
        ("standard", "advisor = { claude-code = \"inherit\" }", false),
    ];
    for (profile, row, warns) in cases {
        // The files of the level `lean` are absent, so `check` gives other
        // errors. The test reads SD508 only.
        let r = Repo::with_config(&format!(
            "profile = \"{profile}\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\n\n[harness]\nlevel = \"lean\"\n\n[harness.roles]\n{row}\n"
        ));
        r.write("docs/a.md", "---\nstatus: draft\n---\n# A\n\nText.\n");
        r.commit("start");
        let (_, out, _) = r.run(&["check", "--all"]);
        assert_eq!(
            out.contains("warning SD508"),
            warns,
            "{profile} {row}: {out}"
        );
    }
    // The level `none` writes no harness file, so the entry has no effect.
    let r = Repo::with_config(
        "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\n\n[harness]\nlevel = \"none\"\n\n[harness.roles]\nadvisor = { claude-code = \"fable\" }\n",
    );
    r.write("docs/a.md", "---\nstatus: draft\n---\n# A\n\nText.\n");
    r.commit("start");
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD508"), "{out}");
    // The acceptor key `advisor` never gives the warning.
    let r = Repo::with_config(
        "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\n\n[harness]\nlevel = \"none\"\n\n[harness.roles]\nacceptor = { claude-code = \"opus\", advisor = true }\n",
    );
    r.write("docs/a.md", "---\nstatus: draft\n---\n# A\n\nText.\n");
    r.commit("start");
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD508"), "{out}");
}

#[test]
fn sd508_is_on_the_line_of_the_entry_in_each_form() {
    // (the text after `[harness]`, the line of the entry)
    let cases = [
        (
            "[harness.roles]\nverifier = { claude-code = \"opus\" }\nadvisor = { claude-code = \"fable\" }\n",
            12,
        ),
        (
            "[harness.roles]\n\"advisor\" = { claude-code = \"fable\" }\n",
            11,
        ),
        (
            "[harness.roles.acceptor]\nadvisor = true\n\n[harness.roles.advisor]\nclaude-code = \"fable\"\n",
            13,
        ),
        ("[harness.roles.\"advisor\"]\nclaude-code = \"fable\"\n", 10),
    ];
    for (tail, line) in cases {
        let r = Repo::with_config(&format!(
            "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\n\n[harness]\nlevel = \"lean\"\n\n{tail}"
        ));
        r.write("docs/a.md", "---\nstatus: draft\n---\n# A\n\nText.\n");
        r.commit("start");
        let (_, out, _) = r.run(&["check", "--all"]);
        let at = format!("spec-dna.toml:{line}: warning SD508");
        assert!(out.contains(&at), "{tail}\nwant {at}\n{out}");
    }
}

#[test]
fn sd508_is_new_only_when_the_branch_adds_the_entry() {
    // The base has no entry. 0.10.4 read that as `fable`, so the files are the
    // same with the entry `fable`, and SD508 is the only new finding.
    let r = current("v0104-advisor");
    let with_entry = r.read("spec-dna.toml");
    let cut: String = with_entry
        .lines()
        .filter(|l| !l.starts_with("advisor = "))
        .map(|l| format!("{l}\n"))
        .collect();
    r.write("spec-dna.toml", &cut);
    r.commit("start");
    r.git(&["switch", "-q", "-c", "topic"]);
    r.write("spec-dna.toml", &with_entry);
    r.commit("name an advisor");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("0 new errors and 1 new warning"), "{out}");
    assert!(out.contains("warning SD508"), "{out}");
    // A branch that keeps the entry adds no new warning.
    r.git(&["switch", "-q", "-c", "next"]);
    r.write("docs/a.md", "---\nstatus: draft\n---\n# A\n\nMore text.\n");
    r.commit("add a document");
    let (code, out, err) = r.run(&["check", "--base", "topic"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("0 new errors and 0 new warnings"), "{out}");
}

#[test]
fn init_writes_no_advisor_for_any_profile() {
    for profile in ["lite", "standard", "strict"] {
        let r = Repo::new();
        let (code, out, err) = init_with(
            &r,
            &format!("profile = \"{profile}\"\nharness = \"full\"\n"),
        );
        assert_eq!(code, 0, "{profile}: {out}{err}");
        let toml = r.read("spec-dna.toml");
        assert!(!toml.contains("advisor"), "{profile}\n{toml}");
        assert!(!r.dir.join(FALLBACK).exists(), "{profile}");
        for p in tracked_or_new(&r) {
            if p == "spec-dna.toml" || !(p.starts_with(".claude/") || p.ends_with(".md")) {
                continue;
            }
            assert!(!names_the_advisor(&r.read(&p)), "{profile}: {p}");
        }
        assert!(!out.to_lowercase().contains("advisor"), "{profile}: {out}");
    }
}

/// Each file of the tree, with its path from the root.
fn tracked_or_new(r: &Repo) -> Vec<String> {
    tree_bytes(&r.dir)
        .into_iter()
        .map(|(p, _)| p)
        .filter(|p| !p.starts_with(".git/"))
        .collect()
}
