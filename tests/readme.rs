//! Checks the claims of README.md and docs/lifecycle.md that a test can check:
//! the limits of the form, the codes, skills and commands, the quickstart and
//! the numbers.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use common::Repo;

const HEADLINE: &str = "Spec-driven development for coding agents. You approve the plan, and a check fails a change that ignores it.";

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
fn the_front_page_stays_short_and_keeps_its_order() {
    let readme = read("README.md");
    assert!(
        readme.lines().count() <= 150,
        "{} lines",
        readme.lines().count()
    );
    let badges = readme.lines().filter(|l| l.starts_with("[![")).count();
    assert!((3..=4).contains(&badges), "{badges} badges");
    let order = [
        "src=\"docs/assets/banner.svg\"",
        HEADLINE,
        "[Quickstart](docs/quickstart.md) · ",
        "[![CI]",
        "## Quickstart",
        "## One change",
        "src=\"docs/assets/how-it-works.svg\"",
        "## Without and with spec-dna",
        "## What it is not",
        "## Compared with other tools",
        "## Where to go",
        "## Documentation",
        "## License",
    ];
    let at: Vec<usize> = order
        .iter()
        .map(|h| readme.find(h).unwrap_or_else(|| panic!("no `{h}`")))
        .collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
}

/// The table "without and with" has at most 6 rows, and the example of the
/// gate shows each code that it names.
#[test]
fn each_row_of_the_gate_table_has_its_proof() {
    let table = section(&read("README.md"), "Without and with spec-dna");
    let rows: Vec<&str> = table
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| ---"))
        .skip(1)
        .collect();
    assert!((1..=6).contains(&rows.len()), "{} rows", rows.len());
    let example = read("examples/gate/README.md");
    for row in rows {
        for (at, _) in row.match_indices("SD") {
            let code = &row[at..at + 5];
            assert!(
                example.contains(&format!("error {code} ")),
                "examples/gate/README.md shows no {code}"
            );
        }
    }
}

#[test]
fn the_headline_is_the_same_in_each_place() {
    for path in ["README.md", "Cargo.toml", "site/book.toml"] {
        assert!(read(path).contains(HEADLINE), "{path}");
    }
}

#[test]
fn each_code_of_the_front_pages_is_a_diagnostic() {
    let pages = read("README.md") + &read("docs/lifecycle.md");
    let diagnostics = read("docs/diagnostics.md");
    let codes: BTreeSet<&str> = pages
        .match_indices("SD")
        .filter_map(|(i, _)| pages.get(i..i + 5))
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
    let page = read("docs/lifecycle.md");
    let table = section(&page, "The stages");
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
    assert!(page.contains("`debug`"));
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

/// The numbers of the front page are the numbers of docs/evidence.md.
#[test]
fn the_numbers_of_the_evidence_agree() {
    let readme = read("README.md");
    let evidence = read("docs/evidence.md");
    for part in ["15 of 15 runs", "6 of 15"] {
        assert!(readme.contains(part), "README.md: {part}");
        assert!(evidence.contains(part), "docs/evidence.md: {part}");
    }
}

/// The verdicts of docs/evidence.md are those of the table of the release.
#[test]
fn the_skill_verdicts_agree_with_the_release_table() {
    let r = Repo::new();
    let (code, out, err) = r.run(&["eval", "verdict", "--release"]);
    assert_eq!(code, 0, "{err}");
    let skills = section(&read("docs/evidence.md"), "The skill evals");
    let mut count = 0;
    for line in out.lines() {
        // `<name> <verdict>[ (rule <n>)]: with <passes>/<runs> ...`
        let (head, rest) = line.split_once(": with ").unwrap();
        let mut words = head.split(' ');
        let (name, verdict) = (words.next().unwrap(), words.next().unwrap());
        if name == "agents-line" {
            continue;
        }
        count += 1;
        let with = rest.split_whitespace().next().unwrap().replace('/', " of ");
        let row = skills
            .lines()
            .find(|l| l.starts_with(&format!("| `{name}` | {with} / ")))
            .unwrap_or_else(|| panic!("docs/evidence.md: no row of `{name}` with {with}"));
        assert!(row.contains(&format!("| `{verdict}` |")), "{row}");
    }
    assert_eq!(count, 11);
}

/// On a narrow screen, the diagram has its vertical file, and each table has
/// 4 columns at most.
#[test]
fn the_front_page_fits_a_phone() {
    let readme = read("README.md");
    for file in ["how-it-works-narrow.svg", "how-it-works-narrow-dark.svg"] {
        let source = format!("srcset=\"docs/assets/{file}\"");
        assert!(readme.contains(&source), "README.md: {file}");
        read(&format!("docs/assets/{file}"));
    }
    for line in readme.lines().filter(|l| l.starts_with('|')) {
        let columns = line.trim().trim_matches('|').split('|').count();
        assert!(columns <= 4, "{line}");
    }
}
