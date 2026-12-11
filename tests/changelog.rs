//! `CHANGELOG.md` has one short entry for each release, and
//! `docs/releases/<version>.md` holds the long notes. The first test proves
//! that no fact of the old long form is lost. `scripts/release-notes.sh` gives
//! the body of the GitHub release.
#![cfg(unix)]

mod common;

use common::{Repo, VERSION, git_out};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The tag with the last long `CHANGELOG.md`.
const OLD_TAG: &str = "v0.9.2";
/// One line for each version: the SHA-256 of its old section, as
/// `normalize` gives it. CI has a shallow clone with no tags, so the test
/// cannot read the tag. To make the file again, run
/// `cargo test --test changelog -- --ignored`.
const FIXTURE: &str = "tests/fixtures/changelog/v0.9.2.sha256";
const BLOB: &str = "https://github.com/AlexGavrilov939/spec-dna/blob";
const REPO_URL: &str = "https://github.com/AlexGavrilov939/spec-dna";

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: impl AsRef<Path>) -> String {
    let path = root().join(path);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The text without the link targets, the heading marks, the spaces at the
/// ends of the lines and the blank lines at both ends. Thus a page can move,
/// and its H2 heading can become the H1.
fn normalize(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let line = match line.starts_with('#') {
            true => line.trim_start_matches('#').trim_start(),
            false => line,
        };
        out.push_str(strip_targets(line).trim_end());
        out.push('\n');
    }
    out.trim_matches('\n').to_string()
}

/// `[text](target)` becomes `[text]`.
fn strip_targets(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("](") {
        out.push_str(&rest[..=at]);
        let mut depth = 0;
        let end = rest[at + 1..].char_indices().find(|&(_, c)| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            depth == 0
        });
        let Some((end, _)) = end else {
            out.push_str(&rest[at + 1..]);
            return out;
        };
        rest = &rest[at + 1 + end + 1..];
    }
    out.push_str(rest);
    out
}

fn hash(text: &str) -> String {
    let mut hex = String::new();
    for byte in Sha256::digest(normalize(text).as_bytes()) {
        write!(hex, "{byte:02x}").unwrap();
    }
    hex
}

/// The `## ` sections of `text`: the heading line and the lines below it, up
/// to the next `## ` heading or the first link reference line.
fn sections(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        if line.starts_with("## ") {
            out.push(String::new());
            open = true;
        } else if line.starts_with('[') && line.contains("]: ") {
            open = false;
        }
        if open {
            let section = out.last_mut().unwrap();
            section.push_str(line);
            section.push('\n');
        }
    }
    out
}

struct Entry {
    version: String,
    date: String,
    /// The heading and the lines below it.
    text: String,
}

/// The entries of `CHANGELOG.md`, without `[Unreleased]`.
fn entries() -> Vec<Entry> {
    sections(&read("CHANGELOG.md"))
        .into_iter()
        .filter(|text| !text.starts_with("## [Unreleased]"))
        .map(|text| {
            let heading = text.lines().next().unwrap();
            let parts = heading
                .strip_prefix("## [")
                .and_then(|h| h.split_once("] - "));
            let Some((version, date)) = parts else {
                panic!("the heading is not `## [x.y.z] - YYYY-MM-DD`: {heading}");
            };
            assert_eq!(date.len(), 10, "{heading}");
            Entry {
                version: version.into(),
                date: date.into(),
                text,
            }
        })
        .collect()
}

fn number(version: &str) -> Vec<u32> {
    let parts: Vec<u32> = version.split('.').map(|p| p.parse().unwrap()).collect();
    assert_eq!(parts.len(), 3, "{version}");
    parts
}

fn fixture() -> Vec<(String, String)> {
    read(FIXTURE)
        .lines()
        .map(|line| {
            let (hash, version) = line.split_once("  ").unwrap();
            (version.to_string(), hash.to_string())
        })
        .collect()
}

#[test]
#[ignore = "writes the fixture from the git tag"]
fn write_the_fixture() {
    let old = git_out(root(), &["show", &format!("{OLD_TAG}:CHANGELOG.md")]);
    let mut out = String::new();
    for section in sections(&old) {
        let version = section[3..].split(' ').next().unwrap();
        writeln!(out, "{}  {version}", hash(&section)).unwrap();
    }
    fs::create_dir_all(root().join(FIXTURE).parent().unwrap()).unwrap();
    fs::write(root().join(FIXTURE), out).unwrap();
}

#[test]
fn each_old_section_is_in_its_page() {
    let old = fixture();
    assert_eq!(old.len(), 23, "the versions up to {OLD_TAG}");
    for (version, expected) in old {
        let mut page = read(format!("docs/releases/{version}.md"));
        // The one other edit of a page: `check` reports the bare literal with
        // SD306. The escapes render as the same text.
        if version == "0.4.2" {
            page = page.replace(r"\{\{...\}\}", "{{...}}");
        }
        assert_eq!(
            hash(&page),
            expected,
            "docs/releases/{version}.md differs from its section in {OLD_TAG}"
        );
    }
}

#[test]
fn the_changelog_has_unreleased_first_the_newest_next_and_each_link() {
    let text = read("CHANGELOG.md");
    let first = text.lines().find(|l| l.starts_with("## ")).unwrap();
    assert_eq!(first, "## [Unreleased]");

    let entries = entries();
    let versions: Vec<&str> = entries.iter().map(|e| e.version.as_str()).collect();
    assert!(
        versions.windows(2).all(|w| number(w[0]) > number(w[1])),
        "the newest version is not first: {versions:?}"
    );
    for (version, _) in fixture() {
        assert!(versions.contains(&version.as_str()), "no entry: {version}");
    }

    let mut links = vec![format!(
        "[Unreleased]: {REPO_URL}/compare/v{}...HEAD",
        versions[0]
    )];
    links.extend(
        versions
            .windows(2)
            .map(|w| format!("[{}]: {REPO_URL}/compare/v{}...v{}", w[0], w[1], w[0])),
    );
    let oldest = versions.last().unwrap();
    links.push(format!("[{oldest}]: {REPO_URL}/releases/tag/v{oldest}"));
    let found: Vec<&str> = text
        .lines()
        .filter(|l| l.starts_with('[') && l.contains("]: "))
        .collect();
    assert_eq!(found, links);
}

#[test]
fn each_entry_is_short_and_links_its_page() {
    let index = read("docs/releases/README.md");
    for e in entries() {
        let v = &e.version;
        // The lines that hold text, the heading included.
        let lines = e.text.lines().filter(|l| !l.trim().is_empty()).count();
        assert!((5..=15).contains(&lines), "{v} has {lines} lines");
        assert!(
            e.text.contains(&format!("](docs/releases/{v}.md)")),
            "{v} has no link to its page"
        );
        let page = read(format!("docs/releases/{v}.md"));
        assert_eq!(
            page.lines().next(),
            Some(format!("# {v} - {}", e.date).as_str()),
            "the H1 of the page of {v}"
        );
        assert!(index.contains(&format!("]({v}.md)")), "the index lacks {v}");
    }
}

fn script() -> PathBuf {
    root().join("scripts/release-notes.sh")
}

fn run(script: &Path, args: &[&str]) -> Output {
    // `sh` reads the script, so a copy needs no execute bit. `current_dir`
    // shows that the script finds the repository from its own path.
    Command::new("sh")
        .arg(script)
        .args(args)
        .current_dir(std::env::temp_dir())
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn the_release_notes_of_this_version_are_its_entry_with_absolute_links() {
    let entries = entries();
    let entry = entries
        .iter()
        .find(|e| e.version == VERSION)
        .unwrap_or_else(|| panic!("CHANGELOG.md has no entry for {VERSION}"));

    let out = run(&script(), &[VERSION]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let notes = text(&out.stdout);

    // The commands of the template stand first, and the entry ends the notes.
    let body = entry.text.split_once('\n').unwrap().1;
    assert!(normalize(&notes).ends_with(&normalize(body)), "{notes}");
    assert!(
        notes.contains(&format!("]({BLOB}/v{VERSION}/docs/releases/{VERSION}.md)")),
        "{notes}"
    );
    for target in notes.split("](").skip(1) {
        assert!(target.starts_with("https://"), "a relative link: {target}");
    }
}

#[test]
fn the_notes_of_the_oldest_version_stop_before_the_link_lines() {
    let out = run(&script(), &["0.1.0"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let notes = text(&out.stdout);
    assert!(notes.contains("/v0.1.0/docs/releases/0.1.0.md)"), "{notes}");
    assert!(!notes.contains("]: "), "{notes}");
}

#[test]
fn the_release_notes_fail_without_an_entry_or_a_page() {
    for args in [&[][..], &["9.9.9"]] {
        let out = run(&script(), args);
        assert!(!out.status.success(), "{args:?}");
        assert_eq!(text(&out.stdout), "", "{args:?}");
    }

    // A copy of the script in a repository with an entry and no page.
    let repo = Repo::empty();
    repo.write(
        "CHANGELOG.md",
        "# Changelog\n\n## [9.9.9] - 2026-01-15\n\n- A fix.\n",
    );
    repo.write(
        "scripts/release-notes.sh",
        &read("scripts/release-notes.sh"),
    );
    let copy = repo.dir.join("scripts/release-notes.sh");
    let out = run(&copy, &["9.9.9"]);
    assert!(!out.status.success());
    assert_eq!(text(&out.stdout), "");
    assert!(
        text(&out.stderr).contains("docs/releases/9.9.9.md"),
        "{}",
        text(&out.stderr)
    );

    // With the page, the same copy gives the notes.
    repo.write("docs/releases/9.9.9.md", "# 9.9.9\n");
    let out = run(&copy, &["9.9.9"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(text(&out.stdout).contains("- A fix."));
}

/// A link definition inside an entry does not end the notes, and a relative
/// target with a colon or in angle brackets becomes an absolute link.
#[test]
fn the_script_keeps_a_whole_entry_and_each_link() {
    let dir = std::env::temp_dir().join(format!("spec-dna-notes-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for sub in ["scripts", "docs/releases"] {
        fs::create_dir_all(dir.join(sub)).unwrap();
    }
    fs::copy(
        root().join("scripts/release-notes.sh"),
        dir.join("scripts/release-notes.sh"),
    )
    .unwrap();
    fs::write(dir.join("docs/releases/1.0.0.md"), "# 1.0.0\n").unwrap();
    fs::write(
        dir.join("CHANGELOG.md"),
        "# Changelog\n\n## [1.0.0] - 2027-01-01\n\n[a](docs/a:b.md) [b](<docs/c.md>) [c](https://example.com/x) [d](#top)\n\n[ref]: docs/ref.md\n\n### Fixed\n\n- x\n\n[1.0.0]: https://example.com/tag\n",
    )
    .unwrap();
    let out = Command::new("sh")
        .arg(dir.join("scripts/release-notes.sh"))
        .arg("1.0.0")
        .output()
        .unwrap();
    let notes = String::from_utf8_lossy(&out.stdout).to_string();
    let _ = fs::remove_dir_all(&dir);
    assert!(out.status.success(), "{notes}");
    for part in [
        &format!("[a]({BLOB}/v1.0.0/docs/a:b.md)"),
        &format!("[b]({BLOB}/v1.0.0/docs/c.md)"),
        "[c](https://example.com/x)",
        &format!("[d]({BLOB}/v1.0.0/CHANGELOG.md#top)"),
        "### Fixed",
    ] {
        assert!(notes.contains(part), "no `{part}` in:\n{notes}");
    }
    assert!(!notes.contains("example.com/tag"), "{notes}");
}

/// The body of a release starts with the commands to install and to update,
/// then the entry of the changelog.
#[test]
fn the_release_notes_start_with_the_commands() {
    let out = Command::new("sh")
        .arg(root().join("scripts/release-notes.sh"))
        .arg(VERSION)
        .output()
        .unwrap();
    assert!(out.status.success());
    let notes = String::from_utf8_lossy(&out.stdout);
    assert!(
        notes.starts_with("Install:\n\n```sh\ncurl -fsSL "),
        "{notes}"
    );
    for part in [
        format!("/spec-dna/v{VERSION}/install.sh | sh -s -- --version {VERSION}\n"),
        "spec-dna upgrade".to_string(),
        format!("{BLOB}/v{VERSION}/docs/install.md#update)"),
    ] {
        assert!(notes.contains(&part), "no `{part}` in:\n{notes}");
    }
    let entry = notes.find("[Full notes]").expect("the entry");
    assert!(notes.find("spec-dna upgrade").unwrap() < entry, "{notes}");
}
