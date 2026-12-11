//! Checks the claims of README.md that a test can check: the limits of its
//! form, its codes, skills and commands, its quickstart and its numbers.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use common::Repo;

const HEADLINE: &str =
    "Spec-driven development for coding agents, with a gate they cannot talk their way past.";

fn read(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The text of the section `## <name>`.
fn section(text: &str, name: &str) -> String {
    let head = format!("\n## {name}\n");
    let from = text.find(&head).unwrap_or_else(|| panic!("no `## {name}`")) + head.len();
    let rest = &text[from..];
    rest[..rest.find("\n## ").unwrap_or(rest.len())].to_string()
}

/// The code spans of a text that start with `prefix`.
fn spans<'a>(text: &'a str, prefix: &'a str) -> impl Iterator<Item = &'a str> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .filter_map(move |s| s.strip_prefix(prefix))
}

#[test]
fn the_front_page_stays_short_and_starts_with_the_lifecycle() {
    let readme = read("README.md");
    assert!(
        readme.lines().count() <= 170,
        "{} lines",
        readme.lines().count()
    );
    let badges = readme.lines().filter(|l| l.starts_with("[![")).count();
    assert!(badges <= 3, "{badges} badges");
    let order = [
        "## One change, from the idea to `finish`",
        "## Quickstart",
        "## Why a gate",
        "## The documents stay in order",
        "## Compared with other tools",
        "## Update",
    ];
    let at: Vec<usize> = order
        .iter()
        .map(|h| readme.find(h).unwrap_or_else(|| panic!("no `{h}`")))
        .collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
}

#[test]
fn the_headline_is_the_same_in_each_place() {
    for path in ["README.md", "Cargo.toml", "site/book.toml"] {
        assert!(read(path).contains(HEADLINE), "{path}");
    }
}

#[test]
fn each_code_of_the_readme_is_a_diagnostic() {
    let readme = read("README.md");
    let diagnostics = read("docs/diagnostics.md");
    let codes: BTreeSet<&str> = readme
        .match_indices("SD")
        .filter_map(|(i, _)| readme.get(i..i + 5))
        .filter(|c| c[2..].bytes().all(|b| b.is_ascii_digit()))
        .collect();
    assert!(codes.len() >= 12, "{codes:?}");
    for code in codes {
        assert!(diagnostics.contains(&format!("| {code} |")), "{code}");
    }
}

/// The stage table names the 11 skills of `skill list`, and each name of the
/// column of the commands is a command of the binary.
#[test]
fn the_stage_table_names_real_skills_and_commands() {
    let table = section(&read("README.md"), "One change, from the idea to `finish`");
    let r = Repo::new();
    let (_, help, _) = r.run(&["--help"]);
    let (code, list, err) = r.run(&["skill", "list"]);
    assert_eq!(code, 0, "{err}");
    // A line is `<name>  stage <stage> ...`, or `<name>  event - ...`.
    let skills: BTreeMap<&str, &str> = list
        .lines()
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            let name = words.next()?;
            let kind = words.next()?;
            let stage = words.next()?;
            Some((name, if kind == "event" { "event" } else { stage }))
        })
        .collect();
    // The table leaves `debug` out: the text under it names that skill.
    let mut named = BTreeSet::from(["debug"]);
    for row in table
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| ---"))
        .skip(1)
    {
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        let allowed: &[&str] = match cells[1] {
            "Plan" => &["plan"],
            "Design" => &["design"],
            "Build" => &["build"],
            "Test" => &["test"],
            // `finish` closes a change, and the Deploy stage ends there.
            "Deploy" => &["deploy", "closed"],
            "Maintain" => &["event"],
            other => panic!("no stage `{other}`"),
        };
        for skill in spans(cells[2], "") {
            assert!(
                skills.get(skill).is_some_and(|s| allowed.contains(s)),
                "`{skill}` is not a skill of the stage {}",
                cells[1]
            );
            named.insert(skill);
        }
        for command in spans(cells[3], "") {
            let name = command.split_whitespace().next().unwrap();
            assert!(
                help.lines()
                    .any(|l| l.trim_start().starts_with(&format!("{name} "))),
                "`{command}` is no command"
            );
        }
    }
    assert!(table.contains("`debug`"));
    assert_eq!(named, skills.keys().copied().collect());
}

/// `init` runs with no terminal, so it takes its defaults. The other commands of
/// the section "Update" are named by the install tests and the upgrade tests.
#[test]
fn the_command_of_the_quickstart_runs() {
    let quickstart = section(&read("README.md"), "Quickstart");
    assert!(quickstart.lines().any(|l| l.starts_with("spec-dna init")));
    let r = Repo::new();
    r.write("src/app.py", "def run():\n    pass\n");
    r.commit("code");
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn the_install_line_names_the_script_of_this_repository() {
    let line = "curl -fsSL https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/install.sh | sh";
    assert!(read("README.md").contains(line));
    assert!(read("docs/install.md").contains(line));
    assert!(read("install.sh").starts_with("#!/bin/sh\n"));
}

/// The numbers of the status section are the numbers of docs/evidence.md.
#[test]
fn the_numbers_of_the_evidence_agree() {
    let status = section(&read("README.md"), "Status and evidence");
    let evidence = read("docs/evidence.md");
    for part in ["15 of 15 runs", "6 of 15"] {
        assert!(status.contains(part), "README.md: {part}");
        assert!(evidence.contains(part), "docs/evidence.md: {part}");
    }
}
