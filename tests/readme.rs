//! Checks the claims of README.md that a test can check: the limits of its
//! form, the commands of its quickstart and its numbers.

mod common;

use std::fs;
use std::path::Path;

use common::Repo;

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

#[test]
fn the_readme_stays_short() {
    let readme = read("README.md");
    assert!(
        readme.lines().count() <= 150,
        "{} lines",
        readme.lines().count()
    );
    let badges = readme.lines().filter(|l| l.starts_with("[![")).count();
    assert!(badges <= 3, "{badges} badges");
    let commands = section(&readme, "Commands");
    let rows = commands.lines().filter(|l| l.starts_with("| `")).count();
    assert!((1..=5).contains(&rows), "{rows} rows");
    let items = section(&readme, "What it does");
    let items = items.lines().filter(|l| l.starts_with("- ")).count();
    assert!((6..=8).contains(&items), "{items} items");
}

/// Each command of the quickstart runs in a project with 1 source file, with no
/// terminal, so `init` takes its defaults.
#[test]
fn the_3_commands_of_the_quickstart_run() {
    let quickstart = section(&read("README.md"), "Quickstart");
    let commands: Vec<Vec<&str>> = quickstart
        .lines()
        .filter_map(|l| l.strip_prefix("spec-dna "))
        .map(|l| l.split('#').next().unwrap().split_whitespace().collect())
        .collect();
    assert_eq!(commands.len(), 3, "{commands:?}");
    let r = Repo::new();
    r.write("src/app.py", "def run():\n    pass\n");
    r.commit("code");
    for command in commands {
        let (code, out, err) = r.run(&command);
        assert_eq!(code, 0, "{command:?}: {out}{err}");
    }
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
