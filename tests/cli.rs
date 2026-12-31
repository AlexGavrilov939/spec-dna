//! Integration tests: they run the binary on generic fixture repositories.
//! The golden files are in tests/golden. To regenerate them, run
//! `UPDATE_GOLDEN=1 cargo test`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A folder outside the repository, for the tests of the links.
#[cfg(unix)]
#[path = "common/outside.rs"]
mod outside;

const BIN: &str = env!("CARGO_BIN_EXE_spec-dna");
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Fixtures and tests pin this version. The helpers write the version of the
/// binary instead, so that a version bump does not change the tests.
const FIXTURE_PIN: &str = "spec-dna = \"0.1.0\"";

fn pinned(text: &str) -> String {
    text.replace(FIXTURE_PIN, &format!("spec-dna = \"{VERSION}\""))
}
static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Repo {
    dir: PathBuf,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.org",
        ])
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &target);
        } else {
            fs::copy(e.path(), target).unwrap();
        }
    }
}

impl Repo {
    fn empty() -> Repo {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("spec-dna-test-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        Repo { dir }
    }

    /// Makes a repository and commits the fixture to it.
    fn fixture(name: &str) -> Repo {
        let r = Repo::empty();
        copy_dir(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(name),
            &r.dir,
        );
        let cfg = r.dir.join("spec-dna.toml");
        if let Ok(t) = fs::read_to_string(&cfg) {
            fs::write(&cfg, pinned(&t)).unwrap();
        }
        r.commit("fixture");
        r
    }

    fn commit(&self, msg: &str) {
        git(&self.dir, &["add", "-A"]);
        git(&self.dir, &["commit", "-q", "--allow-empty", "-m", msg]);
    }

    /// Runs `init` with an answers file that turns the agent harness off. The
    /// tests of the adapters use it, so that they see the adapter lines only.
    fn init_without_harness(&self) -> (i32, String, String) {
        self.init_with_answers("harness = \"none\"\n")
    }

    /// `init` of a profile with no harness.
    fn init_of_profile(&self, profile: &str) -> (i32, String, String) {
        self.init_with_answers(&format!("profile = \"{profile}\"\nharness = \"none\"\n"))
    }

    fn init_with_answers(&self, text: &str) -> (i32, String, String) {
        let answers = PathBuf::from(format!("{}-answers.toml", self.dir.display()));
        fs::write(&answers, text).unwrap();
        let out = self.run(&["init", "--answers", answers.to_str().unwrap()]);
        let _ = fs::remove_file(&answers);
        out
    }

    /// Runs `init` with the layout that most tests of 0.5 used: the default
    /// graph (a layer for every type) and one mixed root `docs`, whose default
    /// type is `requirements` with the status `draft`. The new layout of
    /// `init` has no default type, so a test that writes a document with no
    /// `type:` line needs this root.
    fn init_old_root(&self) -> (i32, String, String) {
        let answers = PathBuf::from(format!("{}-answers-root.toml", self.dir.display()));
        fs::write(
            &answers,
            "graph = \"default\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n",
        )
        .unwrap();
        let out = self.run(&["init", "--answers", answers.to_str().unwrap()]);
        let _ = fs::remove_file(&answers);
        out
    }

    fn run(&self, args: &[&str]) -> (i32, String, String) {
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

    fn write(&self, path: &str, text: &str) {
        let p = self.dir.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, pinned(text)).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.dir.join(path)).unwrap()
    }

    fn append(&self, path: &str, text: &str) {
        let t = self.read(path);
        self.write(path, &format!("{t}{text}"));
    }

    fn index(&self) -> PathBuf {
        self.dir.join(".git/spec-dna/index-v1.bin")
    }
}

/// Compares the output with a golden file. The golden file has `VERSION` in
/// place of the version of the binary, and `BASE` in place of the base commit.
/// The fixture commit has the pinned version, so its id changes too.
fn golden(name: &str, actual: &str) {
    let mut actual = actual.replace(VERSION, "VERSION");
    if let Some(i) = actual.find("\"base\":\"") {
        let at = i + "\"base\":\"".len();
        if let Some(end) = actual[at..].find('"') {
            actual.replace_range(at..at + end, "BASE");
        }
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &actual).unwrap();
        return;
    }
    let expected = fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing golden {name}; run with UPDATE_GOLDEN=1"));
    assert_eq!(
        actual, expected,
        "golden {name} differs; run with UPDATE_GOLDEN=1 to accept"
    );
}

/// Removes the cache counters, because their values differ between modes by
/// design.
fn without_counters(json: &str) -> String {
    let mut s = json.to_string();
    for key in ["\"parsed\":", "\"cached\":"] {
        if let Some(i) = s.find(key) {
            let end = i + s[i..].find([',', '}']).unwrap();
            s.replace_range(i..end, &format!("{key}0"));
        }
    }
    s
}

#[test]
fn check_all_matches_golden() {
    let r = Repo::fixture("corpus");
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{err}");
    golden("check-all.txt", &out);
    let (code, out, _) = r.run(&["check", "--all", "--json"]);
    assert_eq!(code, 1);
    golden("check-all.json", &without_counters(&out));
}

#[test]
fn context_and_show_match_golden() {
    let r = Repo::fixture("corpus");
    let (code, out, err) = r.run(&[
        "context",
        "irrigation/valves",
        "--path",
        "src/controller.rs",
    ]);
    assert_eq!(code, 0, "{err}");
    golden("context-valves.txt", &out);
    let (code, out, _) = r.run(&[
        "context",
        "irrigation/valves#requirements",
        "--budget",
        "900",
        "--json",
    ]);
    assert_eq!(code, 0);
    golden("context-section.json", &out);
    let (code, out, _) = r.run(&["show", "ADR-1"]);
    assert_eq!(code, 0);
    golden("show-adr.txt", &out);
    let (code, out, _) = r.run(&["show", "irrigation/valves#shutoff", "--json"]);
    assert_eq!(code, 0);
    golden("show-requirement.json", &out);
}

#[test]
fn full_warm_and_incremental_runs_agree() {
    let r = Repo::fixture("corpus");
    let full = |r: &Repo, args: &[&str]| {
        let mut a = args.to_vec();
        a.push("--no-cache");
        without_counters(&r.run(&a).1)
    };
    for args in [&["check", "--all", "--json"][..], &["check", "--json"][..]] {
        let _ = fs::remove_file(r.index());
        let reference = full(&r, args);
        let cold = without_counters(&r.run(args).1);
        assert!(r.index().exists(), "the first cached run writes the index");
        let warm = r.run(args).1;
        assert!(
            warm.contains("\"parsed\":0"),
            "a warm run parses nothing: {warm}"
        );
        assert_eq!(cold, reference);
        assert_eq!(without_counters(&warm), reference);
    }
    // Incremental run: change documents after spec-dna wrote the index.
    r.append(
        "docs/irrigation/sensors.md",
        "- **cleaning**: The installer SHALL clean each sensor every 90 days.\n",
    );
    r.append("docs/guides/logging.md", "\nSee [[irrigation/nothing]].\n");
    fs::remove_file(r.dir.join("docs/harvest/records.md")).unwrap();
    r.write(
        "docs/harvest/storage.md",
        "# Storage\n\n- **window**: The store SHALL keep a harvest for 30 days.\n",
    );
    for args in [
        &["check", "--all", "--json"][..],
        &["check", "--json"][..],
        &["context", "irrigation/valves", "--json"][..],
    ] {
        let incremental = without_counters(&r.run(args).1);
        assert_eq!(incremental, full(&r, args), "{args:?}");
    }
    // `check` sees the new and changed files, and it reports the deleted file.
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("SD101 unresolved-reference: `irrigation/nothing`"),
        "{out}"
    );
    assert!(out.contains("SD202 id-removed"), "{out}");
    // The index is in the git directory, so git status shows nothing to commit.
    assert!(!git(&r.dir, &["status", "--porcelain"]).contains("spec-dna/"));
}

#[test]
fn gating_is_relative_to_the_base() {
    let r = Repo::fixture("corpus");
    // Errors that exist in the base do not fail the check.
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("0 new errors and 0 new warnings against"),
        "{out}"
    );
    git(&r.dir, &["checkout", "-q", "-b", "feature"]);
    r.append(
        "docs/irrigation/valves.md",
        "\nAlso see [the old flow](old-flow.md).\n",
    );
    r.commit("feature");
    let (code, out, _) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 1);
    let new: Vec<&str> = out.lines().filter(|l| l.contains(" SD")).collect();
    assert_eq!(new.len(), 1, "{out}");
    assert!(
        new[0].starts_with("docs/irrigation/valves.md:21: error SD102 unresolved-link"),
        "{out}"
    );
    let (code, _, err) = r.run(&["check", "--base", "no-such-branch"]);
    assert_eq!(code, 3, "{err}");
}

#[test]
fn moves_keep_ids_resolving() {
    let r = Repo::fixture("corpus");
    let (code, out, err) = r.run(&["mv", "irrigation/valves#shutoff", "irrigation/sensors"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("irrigation/valves#shutoff -> irrigation/sensors#shutoff"));
    assert!(
        r.read("docs/irrigation/sensors.md")
            .contains("tray. <!-- aliases: irrigation/valves#shutoff -->")
    );
    assert!(!r.read("docs/irrigation/valves.md").contains("**shutoff**"));
    let (code, out, err) = r.run(&["mv", "irrigation/sensors", "docs/climate/probes.md"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("irrigation/sensors -> climate/probes"),
        "{out}"
    );
    assert!(
        r.read("docs/climate/probes.md")
            .contains("aliases:\n  - irrigation/sensors\n")
    );
    // `mv` updates the relative links to the moved file.
    assert!(
        r.read("docs/irrigation/valves.md")
            .contains("[the sensor rules](../climate/probes.md#requirements)")
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "a move adds no error: {out}");
    // The old forms of the id resolve to the moved requirement.
    let (_, out, _) = r.run(&["show", "irrigation/valves#shutoff"]);
    assert!(out.starts_with("<!-- climate/probes#shutoff h:"), "{out}");
    // A removal without an alias is an error.
    fs::remove_file(r.dir.join("docs/guides/logging.md")).unwrap();
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("SD202 id-removed: `guides/logging` was removed"),
        "{out}"
    );
}

#[test]
fn lifecycle_rules_compare_base_and_head() {
    let r = Repo::fixture("corpus");
    let adr = "docs/decisions/ADR-1-valve-controller.md";
    r.write(
        adr,
        &r.read(adr).replace(
            "Which device opens the valves?",
            "Which device should open the valves?",
        ),
    );
    r.write(
        "docs/guides/logging.md",
        &r.read("docs/guides/logging.md")
            .replace("status: active", "status: draft"),
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1);
    assert!(out.contains("SD405 decision-locked"), "{out}");
    assert!(
        out.contains("SD401 status-transition: status cannot move from `active` to `draft`"),
        "{out}"
    );
    git(&r.dir, &["checkout", "-q", "--", "."]);
    r.append(adr, "\n## Amendments\n\n### Valve timeout\n\nThe controller MUST close a valve after 30 minutes.\n\n### Typo\n\nFixed a typo.\n");
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    let warnings: Vec<&str> = out.lines().filter(|l| l.contains(" SD605")).collect();
    assert_eq!(warnings.len(), 1, "{out}");
    assert!(
        warnings[0].contains(":16: warning SD605 amendment-outcome"),
        "{out}"
    );
}

#[test]
fn localized_amendments_are_not_frozen_text() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"adr\"\ntype = \"decision\"\nrequired-sections = { decision = [\"Lösung\"] }\namendment-sections = { decision = [\"Nachtrag\", \"Nachträge\"] }\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"active\"\n",
    );
    let adr = "adr/d1.md";
    r.write(
        adr,
        "---\nstatus: accepted\n---\n# Water source\n\n## Kontext\n\nWhere does the water come from?\n\n## Lösung\n\nUse the rain tank.\n\n## Folgen\n\nOne more pump.\n",
    );
    r.write("docs/s.md", "# Tanks\n\nSee [[d1]].\n");
    r.commit("docs");
    // A new amendment section in the middle and one at the end: no SD405.
    let text = r.read(adr).replace(
        "## Folgen",
        "## Nachtrag 2026-01-02: TTL\n\nThe controller MUST close the tank after 30 min.\n\n## Folgen",
    );
    r.write(
        adr,
        &format!("{text}\n## Nachträge\n\n### Typo\n\nFixed a typo.\n"),
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    let warnings: Vec<&str> = out.lines().filter(|l| l.contains(" SD605")).collect();
    assert_eq!(warnings.len(), 1, "{out}");
    assert!(warnings[0].contains("adr/d1.md:14: warning SD605"), "{out}");
    // `context` serves the amendments with the outcome of a linked decision.
    let (_, out, _) = r.run(&["context", "s"]);
    for id in [
        "d1#lösung",
        "d1#nachtrag-2026-01-02-ttl",
        "d1#nachträge",
        "d1#typo",
    ] {
        assert!(out.contains(&format!("<!-- {id} h:")), "{id}: {out}");
    }
    assert!(!out.contains("<!-- d1#folgen h:"), "{out}");
    // An edit of other text is still an edit of the accepted decision.
    r.write(
        adr,
        &r.read(adr).replace("One more pump.", "Two more pumps."),
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains(
            "SD405 decision-locked: the text outside the amendment and live sections changed"
        ),
        "{out}"
    );
}

#[test]
fn live_sections_change_in_place_and_frozen_text_does_not() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"adr\"\ntype = \"decision\"\nrequired-sections = { decision = [\"Decisión\"] }\namendment-sections = { decision = [\"Enmiendas\"] }\nlive-sections = { decision = [\"Estado de advance\"] }\n",
    );
    let adr = "adr/d1.md";
    r.write(
        adr,
        "---\nstatus: accepted\n---\n# Histogram\n\n## Decisión\n\nShip the histogram in 2 steps.\n\n## Estado de advance\n\n- step 1: done\n- step 2: open\n\n## Enmiendas\n\nNone yet.\n",
    );
    r.commit("docs");
    // A live section changes in place: no SD405, no SD605.
    r.write(
        adr,
        &r.read(adr).replace(
            "- step 2: open",
            "- step 2: done (the controller SHALL record it)",
        ),
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD405") && !out.contains("SD605"), "{out}");
    r.commit("status");
    // The outcome is still frozen.
    r.write(adr, &r.read(adr).replace("in 2 steps", "in 3 steps"));
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("SD405 decision-locked"), "{out}");
    // A live section of the wrong type is a configuration error.
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"adr\"\ntype = \"decision\"\nlive-sections = { requirements = [\"Status\"] }\n",
    );
    let (code, _, err) = r.run(&["check"]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("live-sections.requirements"), "{err}");
}

#[test]
fn conventions_come_first_and_show_prints_them() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[conventions]\ninterface = [\"docs/README.md#contract-changes\"]\ndecision = [\"rules\"]\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"active\"\n",
    );
    r.write(
        "docs/README.md",
        "---\ntype: research\n---\n# Docs\n\n## Layout\n\nOne file per area.\n\n## Contract changes\n\nA contract change needs a dated amendment and a new `version` value.\n\n### Example\n\nSee the feed contract.\n\n## Other\n\nNot a convention.\n",
    );
    r.write(
        "docs/rules.md",
        "---\ntype: procedure\nstatus: active\n---\n# Decision rules\n\nAmend, do not rewrite.\n",
    );
    r.write(
        "docs/feed.md",
        "---\ntype: interface\nstatus: active\n---\n# Feed\n\n- **interval**: The sensor feed SHALL send a reading every 60 seconds.\n",
    );
    r.write("docs/s.md", "# S\n\n- **run**: The system SHALL run.\n");
    r.commit("docs");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    // `context` serves the conventions of the target type first.
    let (_, out, _) = r.run(&["context", "docs/feed.md"]);
    let conv = out.find("<!-- docs#contract-changes h:").expect(&out);
    let example = out.find("<!-- docs#example h:").expect(&out);
    let entry = out.find("<!-- feed#feed h:").expect(&out);
    assert!(conv < example && example < entry, "{out}");
    assert!(out.contains("convention -->"), "{out}");
    assert!(!out.contains("<!-- docs#other h:"), "{out}");
    assert!(!out.contains("Amend, do not rewrite."), "{out}");
    // A requirements document has no conventions.
    let (_, out, _) = r.run(&["context", "s"]);
    assert!(!out.contains("convention -->"), "{out}");
    // `show --conventions <type>` prints them.
    let (code, out, _) = r.run(&["show", "--conventions", "interface"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.starts_with("<!-- conventions of interface: docs/README.md#contract-changes -->"),
        "{out}"
    );
    assert!(
        out.contains("new `version` value") && out.contains("See the feed contract."),
        "{out}"
    );
    assert!(!out.contains("Not a convention."), "{out}");
    let (_, out, _) = r.run(&["show", "--conventions", "decision"]);
    assert!(out.contains("Amend, do not rewrite."), "{out}");
    assert!(
        out.contains("<!-- decision: amendment sections: Amendments; live sections: Status -->"),
        "{out}"
    );
    let (_, out, _) = r.run(&["show", "--conventions", "requirements"]);
    assert!(out.contains("No conventions for `requirements`"), "{out}");
    let (_, out, _) = r.run(&["show", "--conventions", "interface", "--json"]);
    assert!(
        out.contains("\"type\":\"interface\"") && out.contains("\"sections\":[{"),
        "{out}"
    );
    let (code, _, err) = r.run(&["show", "--conventions", "nope"]);
    assert_eq!(code, 2, "{err}");
    // A pointer that names no section is a new error after a rename.
    r.write(
        "docs/README.md",
        &r.read("docs/README.md")
            .replace("## Contract changes", "## Contracts"),
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("spec-dna.toml:1: error SD106 convention-unresolved: `conventions.interface` points to `docs/README.md#contract-changes`"),
        "{out}"
    );
    let (_, out, _) = r.run(&["show", "--conventions", "interface"]);
    assert!(
        out.contains("names no document, file or section (SD106)"),
        "{out}"
    );
    // An unknown type in `conventions` is a configuration error.
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[conventions]\nadr = [\"rules\"]\n[[roots]]\npath = \"docs\"\n",
    );
    let (code, _, err) = r.run(&["check"]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("conventions.adr"), "{err}");
}

#[test]
fn conventions_can_name_a_file_outside_the_documents() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[conventions]\ninterface = [\"docs/README.md#contract-changes\", \"./CONTRIBUTING.md#docs\"]\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"active\"\nexclude = [\"README.md\"]\n",
    );
    // An excluded README and a file outside every root: not documents.
    r.write(
        "docs/README.md",
        &format!(
            "# Docs\n\n## Contract changes\n\nA contract change needs a dated amendment.\n\n{}\n\n### Example\n\nSee the feed contract.\n\n## Other\n\nNot a convention.\n",
            "Each amendment names its date and its reason. ".repeat(12)
        ),
    );
    r.write(
        "CONTRIBUTING.md",
        "# Contributing\n\n## Docs\n\nWrite docs in plain English.\n\n## Code\n\nNot a docs rule.\n",
    );
    r.write(
        "docs/feed.md",
        "---\ntype: interface\nstatus: active\n---\n# Feed\n\n- **interval**: The sensor feed SHALL send a reading every 60 seconds.\n",
    );
    r.commit("docs");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD106"), "{out}");
    // The files stay outside the corpus: no budget, id or link check sees them.
    let (_, out, _) = r.run(&["check", "--all", "--json"]);
    assert!(!out.contains("\"path\":\"docs/README.md\""), "{out}");
    // `context` serves the file sections first, in the convention tier.
    let (code, out, _) = r.run(&["context", "docs/feed.md"]);
    assert_eq!(code, 0, "{out}");
    let readme = out
        .find("<!-- docs/README.md#contract-changes h:")
        .expect(&out);
    let example = out.find("<!-- docs/README.md#example h:").expect(&out);
    let contributing = out.find("<!-- CONTRIBUTING.md#docs h:").expect(&out);
    let entry = out.find("<!-- feed#feed h:").expect(&out);
    assert!(
        readme < example && example < entry && contributing < entry,
        "{out}"
    );
    assert!(out.contains("file convention -->"), "{out}");
    assert!(out.contains("Write docs in plain English."), "{out}");
    assert!(
        !out.contains("Not a convention.") && !out.contains("Not a docs rule."),
        "{out}"
    );
    let (_, out, _) = r.run(&["context", "docs/feed.md", "--json"]);
    assert!(
        out.contains("\"type\":\"file\"") && out.contains("\"tier\":\"convention\""),
        "{out}"
    );
    // A small budget lists a file section. `show` reads it by its id.
    let (_, out, _) = r.run(&["context", "docs/feed.md", "--budget", "400"]);
    assert!(
        out.contains("- `docs/README.md#contract-changes` h:"),
        "{out}"
    );
    let (code, out, _) = r.run(&["show", "docs/README.md#contract-changes"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("file docs/README.md -->") && out.contains("See the feed contract."),
        "{out}"
    );
    let (_, out, _) = r.run(&["show", "CONTRIBUTING.md#docs", "--json"]);
    assert!(out.contains("\"type\":\"file\""), "{out}");
    // `show --conventions` prints the file sections.
    let (code, out, _) = r.run(&["show", "--conventions", "interface"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("A contract change needs a dated amendment.")
            && out.contains("Write docs in plain English."),
        "{out}"
    );
    // `context` serves a change in the working tree at once (the file is in
    // the status pathspec, so the parse cache does not keep the old text).
    r.write(
        "CONTRIBUTING.md",
        "# Contributing\n\n## Docs\n\nWrite docs in Simplified Technical English.\n",
    );
    let (_, out, _) = r.run(&["show", "--conventions", "interface"]);
    assert!(out.contains("Simplified Technical English"), "{out}");
    // A renamed heading or a removed file is SD106.
    r.write(
        "CONTRIBUTING.md",
        "# Contributing\n\n## Documents\n\nWrite docs.\n",
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("SD106 convention-unresolved: `conventions.interface` points to `./CONTRIBUTING.md#docs`, which names no document, file or section"),
        "{out}"
    );
    r.commit("rename");
    fs::remove_file(r.dir.join("docs/README.md")).unwrap();
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("points to `docs/README.md#contract-changes`"),
        "{out}"
    );
    // A path that leaves the repository is SD106, not a git failure.
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[conventions]\ninterface = [\"../outside.md\", \"/abs.md\"]\n[[roots]]\npath = \"docs\"\n",
    );
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        out.contains("points to `../outside.md`") && out.contains("points to `/abs.md`"),
        "{out}"
    );
}

#[cfg(unix)]
#[test]
fn a_symlinked_convention_file_is_read_again_and_stays_inside() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[conventions]\nrequirements = [\"link.md#rule\"]\ndecision = [\"away.md\"]\n[[roots]]\npath = \"docs\"\ntype = \"requirements\"\nstatus = \"active\"\n",
    );
    r.write("real.md", "# Real\n\n## Rule\n\nold rule\n");
    std::os::unix::fs::symlink("real.md", r.dir.join("link.md")).unwrap();
    // A link to a file outside the repository.
    let outside = r.dir.with_extension("outside.md");
    fs::write(&outside, "# Secret\n\nnot for agents\n").unwrap();
    std::os::unix::fs::symlink(&outside, r.dir.join("away.md")).unwrap();
    r.write("docs/s.md", "# S\n\n- **run**: The system SHALL run.\n");
    r.commit("docs");
    let (_, out, _) = r.run(&["show", "--conventions", "requirements"]);
    assert!(out.contains("old rule"), "{out}");
    // The target changes, the link does not: the next run reads the new text.
    r.write(
        "real.md",
        "# Real\n\n## Intro\n\nA much longer introduction paragraph.\n\n## Rule\n\nnew rule\n",
    );
    let (_, out, _) = r.run(&["show", "--conventions", "requirements"]);
    assert!(out.contains("new rule") && !out.contains("Intro"), "{out}");
    let (_, out, _) = r.run(&["context", "docs/s.md"]);
    assert!(out.contains("new rule"), "{out}");
    // spec-dna does not read a link that leaves the repository.
    let (_, out, _) = r.run(&["show", "--conventions", "decision"]);
    assert!(!out.contains("not for agents"), "{out}");
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("points to `away.md`"), "{out}");
    let _ = fs::remove_file(outside);
}

#[test]
fn many_warnings_of_one_code_are_one_count() {
    // A mature corpus without tests links: one SD608 for each requirement.
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ntype = \"requirements\"\nstatus = \"active\"\n",
    );
    let reqs = |n: usize| -> String {
        (1..=n)
            .map(|i| format!("- **r{i}**: The system SHALL do step {i}.\n"))
            .collect()
    };
    r.write("docs/a.md", &format!("# A\n\n{}", reqs(7)));
    r.write("docs/b.md", &format!("# B\n\n{}", reqs(5)));
    r.commit("docs");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains(
            "warning SD608 requirement-unverified: 12 in 2 documents (`check --json` lists them)"
        ),
        "{out}"
    );
    assert!(!out.contains("docs/a.md:3: warning SD608"), "{out}");
    assert!(out.contains("SD608 fix: "), "{out}");
    assert!(
        out.ends_with("spec-dna check: 2 documents; 0 errors and 12 warnings\n"),
        "{out}"
    );
    let (_, out, _) = r.run(&["check", "--all", "--json"]);
    assert_eq!(out.matches("\"code\":\"SD608\"").count(), 12, "{out}");
    // `check` lists 10 or fewer diagnostics one by one, as in a change with
    // new requirements.
    r.write("docs/b.md", "# B\n\nNo requirements.\n");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(out.contains("docs/a.md:3: warning SD608"), "{out}");
    assert!(!out.contains("(`check --json` lists them)"), "{out}");
}

#[test]
fn lint_severity_follows_the_root() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"old\"\ntype = \"requirements\"\nstatus = \"draft\"\nlint-severity = \"off\"\n[[roots]]\npath = \"new\"\ntype = \"requirements\"\nstatus = \"draft\"\nlint-severity = \"error\"\n[[roots]]\npath = \"docs\"\ntype = \"requirements\"\nstatus = \"draft\"\nprofile = \"strict\"\n[[roots]]\npath = \"std\"\ntype = \"requirements\"\nstatus = \"draft\"\n",
    );
    for root in ["old", "new", "docs", "std"] {
        r.write(
            &format!("{root}/{root}-spec.md"),
            "# S\n\n- **retry**: The client retries.\n",
        );
    }
    r.commit("docs");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(!out.contains("old/old-spec.md"), "{out}");
    assert!(out.contains("new/new-spec.md:3: error SD801"), "{out}");
    // A lint error is listed. A lint warning is a count, and --lint lists it.
    assert!(
        out.contains(
            "warning SD801 requirement-keyword: 1 in docs/docs-spec.md (`check --lint` lists them)"
        ),
        "{out}"
    );
    // The `standard` profile has no lint.
    assert!(!out.contains("std/std-spec.md"), "{out}");
    let (_, out, _) = r.run(&["check", "--all", "--lint"]);
    assert!(out.contains("docs/docs-spec.md:3: warning SD801"), "{out}");
    // The base has the same error, so the gate passes.
    let (code, _, _) = r.run(&["check"]);
    assert_eq!(code, 0);
    let (_, json, _) = r.run(&["check", "--all", "--json"]);
    assert!(
        json.contains("\"code\":\"SD801\",\"name\":\"requirement-keyword\",\"severity\":\"error\""),
        "{json}"
    );
}

/// The skills that are on by default in this build, from `skill list --json`
/// in a folder with no `spec-dna.toml`. A test that names the files of the
/// default skills reads them here, so a new table of the release changes no
/// test.
fn default_skills() -> Vec<String> {
    let r = Repo::empty();
    let (code, out, err) = r.run(&["skill", "list", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    out.split("{\"name\":\"")
        .skip(1)
        .filter(|item| item.contains("\"default\":\"on\""))
        .map(|item| item.split('"').next().unwrap().to_string())
        .collect()
}

#[test]
fn fresh_project_init_check_uninstall() {
    let r = Repo::empty();
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.starts_with(
            &format!(
                "spec-dna init: greenfield repository; profile standard; 1 root (see spec-dna.toml)\nwrote spec-dna.toml\nwrote AGENTS.md\nwrote CLAUDE.md\nwrote .claude/skills/spec-dna/SKILL.md\nwrote .claude/agents/verifier.md\nwrote .claude/agents/acceptor.md\nwrote .claude/agents/Explore.md\n{}wrote REVIEW.md\nwrote .claude/agents/model-team.md\nwrote .claude/settings.json\nwrote evals/check.sh\nwrote evals/example.json\nwrote evals/fixtures/example/notes.txt\nper-request prefix: ",
                default_skills()
                    .iter()
                    .map(|n| format!("wrote .claude/skills/spec-dna-{n}/SKILL.md\n"))
                    .collect::<String>()
            )
        ),
        "{out}"
    );
    assert!(
        out.contains("\nto commit: git add spec-dna.toml AGENTS.md CLAUDE.md .claude/skills/spec-dna/SKILL.md .claude/agents/verifier.md"),
        "{out}"
    );
    // A new project of `standard` has no advisor (D97).
    assert!(!out.contains("fallback-advisor"), "{out}");
    assert!(
        out.contains(
            "\nRestart Claude Code. Then check: the header shows the main model, and @ lists the agents.\n"
        ),
        "{out}"
    );
    assert_eq!(r.read("AGENTS.md").lines().count(), 1);
    // CLAUDE.md has the same line, a blank line and the model-team line.
    let claude = r.read("CLAUDE.md");
    assert!(claude.starts_with(&r.read("AGENTS.md")), "{claude}");
    assert_eq!(claude.lines().count(), 3, "{claude}");
    let docs = [
        (
            "docs/requirements/orders.md",
            "---\nstatus: draft\n---\n# Orders\n\n## Requirements\n\n- **create**: When a client posts an order, the API SHALL return its id.\n- **cancel**: While an order is open, the client MAY cancel it.\n",
        ),
        (
            "docs/decisions/order-ids.md",
            "---\nstatus: accepted\n---\n# Order ids\n\n## Context and Problem Statement\n\nOrders need ids that sort by time.\n\n## Decision Outcome\n\nChosen option: time-ordered ids, used by [[requirements/orders#create]].\n",
        ),
        (
            "docs/rules/errors.md",
            "---\nstatus: active\napplies-to: [requirements]\n---\n# Errors\n\n## Rules\n\n- **problem-details**: The API SHALL return an error as problem details. See [orders](../requirements/orders.md#requirements).\n",
        ),
    ];
    for (p, t) in docs {
        r.write(p, t);
    }
    r.write(
        "tests/test_errors.py",
        "# covers: rules/errors#problem-details\n",
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("0 errors and 0 warnings"), "{out}");
    r.commit("docs");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    let (code, out, _) = r.run(&["context", "requirements/orders"]);
    assert_eq!(code, 0);
    assert!(out.contains("<!-- rules/errors#rules h:"), "{out}");
    assert!(
        out.contains("<!-- decisions/order-ids#decision-outcome h:"),
        "{out}"
    );
    // Uninstall: delete the configuration, the adapters and the cache.
    for p in ["spec-dna.toml", "AGENTS.md", "CLAUDE.md", "REVIEW.md"] {
        fs::remove_file(r.dir.join(p)).unwrap();
    }
    fs::remove_dir_all(r.dir.join(".claude")).unwrap();
    fs::remove_dir_all(r.dir.join("evals")).unwrap();
    fs::remove_dir_all(r.dir.join(".git/spec-dna")).unwrap();
    for (p, t) in docs {
        assert_eq!(r.read(p), t, "{p} is unchanged");
    }
    let status = git(&r.dir, &["status", "--porcelain"]);
    let mut deleted: Vec<String> = [
        ".claude/agents/Explore.md",
        ".claude/agents/acceptor.md",
        ".claude/agents/model-team.md",
        ".claude/agents/verifier.md",
        ".claude/settings.json",
        ".claude/skills/spec-dna/SKILL.md",
        "AGENTS.md",
        "CLAUDE.md",
        "REVIEW.md",
        "evals/check.sh",
        "evals/example.json",
        "evals/fixtures/example/notes.txt",
        "spec-dna.toml",
    ]
    .iter()
    .map(|p| p.to_string())
    .chain(
        default_skills()
            .iter()
            .map(|n| format!(".claude/skills/spec-dna-{n}/SKILL.md")),
    )
    .collect();
    deleted.sort();
    let want: String = deleted.iter().map(|p| format!(" D {p}\n")).collect();
    assert_eq!(status, want);
}

/// The adapters of a new project of `profile`, whose line starts with `start`:
/// `init` writes them, and `check` finds an edit of the line.
fn check_the_adapters_of(profile: &str, start: &str) {
    let r = Repo::empty();
    r.write("AGENTS.md", "# Rules\n\nOwn text stays.\n");
    r.write("CLAUDE.md", "@AGENTS.md\n");
    let (code, out, err) = r.init_of_profile(profile);
    assert_eq!(code, 0, "{out}{err}");
    let agents = r.read("AGENTS.md");
    assert!(
        agents.starts_with(&format!("# Rules\n\nOwn text stays.\n\n{start}")),
        "{agents}"
    );
    assert_eq!(agents.lines().count(), 5);
    assert_eq!(
        r.read("CLAUDE.md"),
        "@AGENTS.md\n",
        "an existing import is kept and gets no line"
    );
    r.commit("init");
    let (code, out, _) = r.run(&["init"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("spec-dna init: everything is up to date\nper-request prefix: "),
        "{out}"
    );
    r.write(
        "AGENTS.md",
        &r.read("AGENTS.md")
            .replace("Before a commit", "Before a push"),
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("AGENTS.md:5: error SD501 adapter-modified"),
        "{out}"
    );
}

#[test]
fn adapters_are_checked() {
    check_the_adapters_of("standard", "Start each task or question with");
}

/// `lite` keeps the line of 0.9.3 (ADR 0046).
#[test]
fn adapters_of_lite_are_checked() {
    check_the_adapters_of("lite", "If a task edits code or docs");
}

#[test]
fn exit_codes() {
    let r = Repo::fixture("corpus");
    assert_eq!(r.run(&["frobnicate"]).0, 2);
    assert_eq!(r.run(&["check", "--bogus"]).0, 2);
    assert_eq!(r.run(&["show", "no/such-doc"]).0, 5);
    // A bare word is no code path. A word with a `/` is one, if no document id
    // starts with its first folder (0.8.2, rule 3): the corpus has no `no/`.
    // `context_change.rs` tests a mistyped id in a folder of the corpus.
    assert_eq!(r.run(&["context", "no-such-doc"]).0, 5);
    assert_eq!(r.run(&["context", "no/such-doc"]).0, 0);
    r.write(
        "spec-dna.toml",
        &r.read("spec-dna.toml")
            .replace(&format!("spec-dna = \"{VERSION}\""), "spec-dna = \"9.9.9\""),
    );
    let (code, _, err) = r.run(&["check"]);
    assert_eq!(code, 3);
    assert!(
        err.contains("cargo install --locked --force --git"),
        "{err}"
    );
    // The pin 9.9.9 is after the binary: the message has no sentence to move
    // the project (D134).
    assert!(!err.contains("To move the project"), "{err}");
    let (code, _, err) = r.run(&["init"]);
    assert_eq!(code, 3, "init does not regenerate adapters for another pin");
    assert!(err.contains("pins version 9.9.9"), "{err}");
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\nkind = \"spec\"\n",
    );
    let (code, _, err) = r.run(&["check"]);
    assert_eq!(code, 3);
    assert!(err.contains("unknown key `roots[0].kind`"), "{err}");
    let outside = std::env::temp_dir();
    let out = Command::new(BIN)
        .arg("check")
        .current_dir(&outside)
        .output()
        .unwrap();
    assert_ne!(out.status.code(), Some(0));
    assert_eq!(
        Command::new(BIN).arg("--version").output().unwrap().stdout,
        format!("spec-dna {VERSION}\n").as_bytes()
    );
}

#[test]
fn help_of_one_command_is_short() {
    let run = |args: &[&str]| {
        let o = Command::new(BIN).args(args).output().unwrap();
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
        )
    };
    let (code, all) = run(&["--help"]);
    assert_eq!(code, Some(0));
    assert!(
        all.contains("Commands:") && all.contains("transcript"),
        "{all}"
    );
    let (code, again) = run(&["help", "help"]);
    assert_eq!((code, again), (Some(0), all.clone()));
    for args in [&["mv", "--help"][..], &["help", "mv"], &["mv", "-h"]] {
        let (code, one) = run(args);
        assert_eq!(code, Some(0), "{args:?}");
        assert!(
            one.starts_with("usage: spec-dna mv <from> <to> [--stub]\n"),
            "{one}"
        );
        assert!(!one.contains("transcript"), "{one}");
        assert!(one.len() * 4 < all.len(), "{} of {}", one.len(), all.len());
    }
    let (code, _) = run(&["nothing", "--help"]);
    assert_eq!(code, Some(2));
}

#[test]
fn hard_budget_is_an_error_for_new_and_growing_documents() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"active\"\n[[roots]]\npath = \"lax\"\ndefault-type = \"requirements\"\nstatus = \"active\"\nenforce-budgets = false\n[budgets]\ngrowth = 20\n[budgets.requirements]\nsoft = 100\nhard = 200\n",
    );
    let words = |n: usize| "word ".repeat(n);
    r.write("docs/big.md", &format!("# Big\n\n{}\n", words(50)));
    r.write("docs/small.md", "# Small\n\nShort.\n");
    r.write("lax/wide.md", &format!("# Wide\n\n{}\n", words(50)));
    // Without a base commit, every document is new.
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("docs/big.md:1: error SD702 budget-hard: 258 characters, over the hard budget of 200 (a new document)"),
        "{out}"
    );
    assert!(
        out.contains("lax/wide.md:1: warning SD704 budget-hard-kept"),
        "{out}"
    );
    r.commit("docs");
    // A document that is over the budget in the base and does not grow gives a
    // warning, also with --all.
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("docs/big.md:1: warning SD704 budget-hard-kept: 258 characters, over the hard budget of 200 (no growth against the base)"),
        "{out}"
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD704"), "an old warning is not new: {out}");
    // Growth within the allowance (`[budgets] growth`, here 20 characters)
    // is a warning: a task can add a short amendment without a split.
    r.append("docs/big.md", "\nA bit more.\n");
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("docs/big.md:1: warning SD703 budget-grew: 271 characters, over the hard budget of 200 (grew by 13 characters, at most 20 in one change)"),
        "{out}"
    );
    git(&r.dir, &["checkout", "-q", "--", "docs/big.md"]);
    // Net growth of a document over the hard budget beyond the allowance is
    // an error.
    r.append("docs/big.md", &format!("\n{}\n", words(10)));
    r.append("lax/wide.md", &format!("\n{}\n", words(10)));
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("docs/big.md:1: error SD702 budget-hard: 310 characters, over the hard budget of 200 (grew from 258 characters in the base)"),
        "{out}"
    );
    assert!(
        out.contains("lax/wide.md:1: warning SD704 budget-hard-kept: 311 characters, over the hard budget of 200 (grew from 259 characters in the base; the root does not enforce budgets)"),
        "{out}"
    );
    // A document that shrinks but stays over the budget is not an error.
    git(&r.dir, &["checkout", "-q", "--", "."]);
    r.write("docs/big.md", &format!("# Big\n\n{}\n", words(45)));
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    // A document that was under the hard budget and is over it in this change
    // is an error.
    r.append("docs/small.md", &format!("\n{}\n", words(50)));
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("docs/small.md:1: error SD702 budget-hard: 268 characters, over the hard budget of 200 (16 characters in the base)"),
        "{out}"
    );
}

#[test]
fn legacy_statuses_and_required_sections_follow_the_root() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"active\"\nstatus-map = { released = \"active\", signed-off = \"accepted\" }\nrequired-sections = { decision = [\"Lösung\"], requirements = [\"Requirements\", \"Anforderungen\"] }\n",
    );
    r.write(
        "docs/cache.md",
        "---\nstatus: released\n---\n# Cache\n\n## Requirements\n\n- **ttl**: The cache SHALL drop an entry after 60 seconds.\n",
    );
    r.write(
        "docs/cache-store.md",
        "---\ntype: decision\nstatus: signed-off\n---\n# Cache store\n\n## Kontext\n\nEin gemeinsamer Speicher für [[cache]].\n\n## Lösung\n\nEine einfache Datei.\n",
    );
    r.write("docs/notes.md", "# Notes\n\nNo requirements here.\n");
    r.write(
        "docs/de.md",
        "# De\n\n## Anforderungen\n\n- **ttl**: The cache SHALL drop an entry after 60 seconds.\n",
    );
    r.write(
        "docs/old-store.md",
        "---\ntype: decision\nstatus: accepted\n---\n# Old store\n\n## Decision Outcome\n\nMemory.\n",
    );
    r.commit("docs");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    let found: Vec<&str> = out.lines().filter(|l| l.contains(" error SD")).collect();
    assert_eq!(
        found,
        [
            "docs/notes.md:1: error SD305 section-missing: type `requirements` needs a section headed `Requirements` or `Anforderungen`",
            "docs/old-store.md:1: error SD305 section-missing: type `decision` needs a section headed `Lösung`"
        ],
        "{out}"
    );
    // The mapped status is equal to `accepted`, so `context` serves the
    // decision with its outcome section.
    let (code, out, _) = r.run(&["context", "cache"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("decision/accepted decision -->\n## Lösung\n\nEine einfache Datei."),
        "{out}"
    );
}

#[test]
fn self_urls_link_documents_inside_the_repository() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\nself-urls = [\"https://example.org/acme/specs/blob/*/\", \"https://example.org/acme/specs/tree/*/\"]\n[[roots]]\npath = \"docs\"\ndefault-type = \"procedure\"\nstatus = \"active\"\n",
    );
    r.write(
        "docs/x/README.md",
        "# X\n\nSee [Y](https://example.org/acme/specs/tree/main/docs/y) and [Z](https://example.org/acme/specs/blob/main/docs/z.md#part), not [W](https://example.org/acme/specs/blob/old/docs/w.md).\n",
    );
    r.write("docs/y/README.md", "# Y\n\nY text.\n");
    r.write("docs/z.md", "# Z\n\n## Part\n\nZ text.\n");
    r.commit("docs");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    let (code, out, _) = r.run(&["context", "x"]);
    assert_eq!(code, 0);
    assert!(out.contains("(linked): Y\n"), "{out}");
    assert!(out.contains("(linked): Z\n"), "{out}");
}

#[test]
fn query_ranks_matching_sections_first() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"procedure\"\nstatus = \"active\"\n",
    );
    let filler = |w: &str| format!("{w} ").repeat(120);
    r.write(
        "docs/long.md",
        &format!(
            "# Long\n\nIntro.\n\n## Alpha\n\n{}\n\n## Beta\n\n{}\n\n## Gamma\n\nThe restart backoff limit is 300 seconds. {}\n",
            filler("apples"),
            filler("pears"),
            filler("plums")
        ),
    );
    r.commit("docs");
    let full = |out: &str, s: &str| out.contains(&format!("<!-- long#{s} h:"));
    let (code, out, _) = r.run(&["context", "long", "--budget", "1200"]);
    assert_eq!(code, 0);
    assert!(full(&out, "alpha") && !full(&out, "gamma"), "{out}");
    let args = [
        "context",
        "long",
        "--budget",
        "1200",
        "--query",
        "Lower the restart backoff",
    ];
    let (code, out, _) = r.run(&args);
    assert_eq!(code, 0);
    assert!(full(&out, "gamma") && !full(&out, "alpha"), "{out}");
    // A section that the target names comes first, whether it matches or not.
    let (_, named, _) = r.run(&[
        "context",
        "long#beta",
        "--budget",
        "1200",
        "--query",
        "restart backoff",
    ]);
    assert!(full(&named, "beta"), "{named}");
    assert!(out.contains("(query: lower restart backoff);"), "{out}");
    assert_eq!(r.run(&args).1, out, "same input, same output");
    let mut json = args.to_vec();
    json.push("--json");
    let (_, out, _) = r.run(&json);
    assert!(
        out.contains("\"query\":[\"lower\",\"restart\",\"backoff\"]"),
        "{out}"
    );
}

#[test]
fn legacy_requirements_without_a_colon_are_recognized() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"active\"\nlegacy-keys = [\"R-{n}\"]\n",
    );
    r.write(
        "docs/orders.md",
        "# Orders\n\n## Rules\n\n- **R-1** The API SHALL return the order id.\n- **R-2:** The client MAY cancel an open order.\n- **Note** a bold label is prose.\n",
    );
    r.write(
        "docs/table.md",
        "# Table\n\n| Key | Rule |\n| --- | --- |\n| R-3 | The API SHALL log. |\n",
    );
    r.commit("docs");
    let (code, out, _) = r.run(&["check", "--all", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("{\"id\":\"orders\",\"path\":\"docs/orders.md\",\"type\":\"requirements\",\"status\":\"active\",\"chars\":"),
        "{out}"
    );
    assert!(out.contains(",\"requirements\":2}"), "{out}");
    assert!(
        out.contains("\"requirements\":2,"),
        "the summary counts them: {out}"
    );
    assert!(
        out.contains("\"code\":\"SD806\",\"name\":\"requirements-unrecognized\""),
        "{out}"
    );
    let (_, out, _) = r.run(&["show", "orders"]);
    assert!(
        out.starts_with("<!-- orders: 2 requirements -->\n"),
        "{out}"
    );
    let (_, out, _) = r.run(&["show", "orders", "--json"]);
    assert!(out.contains("\"requirements\":[\"R-1\",\"R-2\"]"), "{out}");
    let (code, out, _) = r.run(&["show", "orders#R-1"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("- **R-1** The API SHALL return the order id."),
        "{out}"
    );
}

#[test]
fn context_lists_inactive_dependencies() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"active\"\n",
    );
    r.write(
        "docs/app.md",
        "---\ndepends-on: [old-store, store]\n---\n# App\n\n## Requirements\n\n- **save**: The app SHALL save each order.\n",
    );
    r.write(
        "docs/old-store.md",
        "---\nstatus: superseded\n---\n# Old store\n\n## Requirements\n\n- **disk**: The store SHALL write to local disk.\n",
    );
    r.write(
        "docs/store.md",
        "---\nsupersedes: [old-store]\n---\n# Store\n\n## Requirements\n\n- **db**: The store SHALL write to the database.\n",
    );
    r.commit("docs");
    let (code, out, _) = r.run(&["context", "app"]);
    assert_eq!(code, 0);
    assert!(out.contains("<!-- store#requirements h:"), "{out}");
    assert!(!out.contains("local disk"), "{out}");
    assert!(
        out.contains("(depends): Old store [superseded; successor: `store`]\n"),
        "{out}"
    );
    let (_, out, _) = r.run(&["context", "app", "--json"]);
    assert!(
        out.contains("\"status\":\"superseded\",\"anchor\":\"old-store\""),
        "{out}"
    );
    assert!(out.contains("\"successors\":[\"store\"]"), "{out}");
    let (_, out, _) = r.run(&["context", "app", "--include-inactive"]);
    assert!(out.contains("local disk"), "{out}");
    // A target that names the document serves it.
    let (_, out, _) = r.run(&["context", "old-store"]);
    assert!(out.contains("local disk"), "{out}");
}

#[test]
fn context_serves_requirement_sections_first() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"active\"\nlegacy-keys = [\"R-{n}\"]\n",
    );
    r.write(
        "docs/pumps.md",
        "# Pumps\n\nIntro.\n\n## Background\n\n- **Note**: a label, not a requirement.\n\n## Rules\n\n- **R-1** The controller SHALL restart a failed pump once.\n\n## History\n\nOld text.\n\n## Limits\n\n- **R-2** The controller SHALL refuse flows over 10,000 liters.\n",
    );
    r.write(
        "docs/guide.md",
        "---\ntype: procedure\n---\n# Guide\n\n## First\n\nA.\n\n## Second\n\nB.\n",
    );
    r.commit("docs");
    let (code, out, _) = r.run(&["context", "pumps"]);
    assert_eq!(code, 0);
    let order: Vec<&str> = out
        .lines()
        .filter(|l| l.starts_with("<!-- pumps"))
        .map(|l| l.split(' ').nth(1).unwrap())
        .collect();
    assert_eq!(
        order,
        ["pumps#rules", "pumps#limits", "pumps#pumps"],
        "{out}"
    );
    assert!(out.contains("- `pumps#background` h:"), "{out}");
    assert!(out.contains("- `pumps#history` h:"), "{out}");
    // A document without requirements keeps the heading order.
    let (_, out, _) = r.run(&["context", "guide"]);
    let order: Vec<&str> = out
        .lines()
        .filter(|l| l.starts_with("<!-- guide"))
        .map(|l| l.split(' ').nth(1).unwrap())
        .collect();
    assert_eq!(
        order,
        ["guide#guide", "guide#first", "guide#second"],
        "{out}"
    );
}

#[test]
fn base_gate_reads_tracked_files_only() {
    let r = Repo::fixture("corpus");
    r.write("docs/guides/draft.md", "# Draft\n\nSee [gone](gone.md).\n");
    // The working-tree check sees an untracked document.
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("docs/guides/draft.md:3: error SD102"), "{out}");
    // A gate against a base reads tracked files only, as CI does.
    let (code, out, _) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("draft.md"), "{out}");
    git(&r.dir, &["add", "docs/guides/draft.md"]);
    let (code, out, _) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("docs/guides/draft.md:3: error SD102"), "{out}");
}

#[test]
fn transcript_reports_counts_and_ids_only() {
    let r = Repo::fixture("corpus");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/transcripts");
    let dir = dir.to_str().unwrap();
    let (code, out, err) = r.run(&[
        "transcript",
        dir,
        "--expect",
        "irrigation/sensors",
        "--expect",
        "ADR-1",
    ]);
    assert_eq!(code, 0, "{err}");
    let expected = [
        "spec-dna transcript: 1 session, 2 agents, 3 episodes, 10 requests\n",
        // Streamed lines repeat the usage of one request, and a forked
        // subagent repeats a request and a tool call of its parent. Each
        // counts once. A `<synthetic>` message is not a request.
        "  10 requests; tokens: input 26, cache creation 1700, cache read 10930, output 185\n",
        "  11 tool calls (Read 5, Bash 4, Edit 1, Grep 1); 1 error; 1 search\n",
        "    ADR-1-valve-controller: 1 read, full, via read\n",
        // A read with a line range gives sections. spec-dna output gives the
        // sections that it served, and only ids that are documents.
        "    irrigation/valves: 2 reads, irrigation/valves#requirements, via read+spec-dna\n",
        // One of the 2 reads covers the front matter only.
        "    irrigation/sensors: 2 reads, full, via read+shell\n",
        // A shell path relative to the working directory of the agent.
        "    harvest/records: 1 read, full, via shell\n",
        "    guides/logging: 1 read, guides/logging#logging, via spec-dna\n",
        "    document edits: irrigation/valves 1\n",
        "  expected: {\"read\":2,\"of\":2,\"first_relevant_ms\":4000}\n",
        // A compaction summary does not start an episode.
        "  episode 1 (main, human), 60 s:\n",
        "  episode 2 (a1, human), 2 s:\n",
        "  episode 3 (main, task-notification), 6 s:\n",
    ];
    for e in expected {
        assert!(out.contains(e), "missing {e:?} in\n{out}");
    }
    assert!(!out.contains("ghost/missing"), "{out}");
    // A workflow journal in the directory is not a transcript: a warning only.
    assert!(
        err.contains("journal.jsonl: no transcript adapter reads this file"),
        "{err}"
    );
    // The command reads a file once, even if two arguments give it.
    let file = format!("{dir}/session-1.jsonl");
    let (_, twice, _) = r.run(&[
        "transcript",
        dir,
        &file,
        "--expect",
        "irrigation/sensors",
        "--expect",
        "ADR-1",
    ]);
    assert_eq!(twice, out);
    let (code, json, _) = r.run(&["transcript", dir, "--json"]);
    assert_eq!(code, 0);
    assert!(json.contains("\"documents_mapped\":true"), "{json}");
    assert!(
        json.contains(
            "\"tokens\":{\"input\":26,\"cache_creation\":1700,\"cache_read\":10930,\"output\":185}"
        ),
        "{json}"
    );
    assert!(json.contains("\"spec_tokens_estimated\":"), "{json}");
    // The transcripts hold secret text in prompts, commands, file contents,
    // paths and answers. None of it reaches the output.
    for text in [&out, &json] {
        assert!(!text.contains("SECRET"), "{text}");
        assert!(!text.contains("/work/export"), "{text}");
    }
    // Outside a configured repository, file reads are not mapped. The ids in
    // spec-dna output still count.
    let empty = Repo::empty();
    let (code, out, _) = empty.run(&["transcript", dir]);
    assert_eq!(code, 0);
    assert!(
        out.contains("no spec-dna.toml, so file reads are not mapped to documents"),
        "{out}"
    );
    assert!(out.contains("other files: 4 reads"), "{out}");
    assert!(!out.contains("SECRET"), "{out}");
    assert!(
        !out.contains("via read") && !out.contains("via shell"),
        "{out}"
    );
    assert_eq!(empty.run(&["transcript", "no/such/file.jsonl"]).0, 2);
    // A session id, agent id, origin, model or tool name that does not match
    // its strict pattern prints as `<redacted>`.
    let unsafe_dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/transcripts-unsafe");
    let unsafe_dir = unsafe_dir.to_str().unwrap();
    for args in [
        vec!["transcript", unsafe_dir],
        vec!["transcript", unsafe_dir, "--json"],
    ] {
        let (code, out, _) = empty.run(&args);
        assert_eq!(code, 0);
        assert!(!out.contains("SECRET") && !out.contains("sk-"), "{out}");
        assert!(out.contains("<redacted>"), "{out}");
        assert!(out.contains("Read"), "{out}");
    }
    let (_, json, _) = empty.run(&["transcript", unsafe_dir, "--json"]);
    assert!(json.contains("\"models\":[\"<redacted>\"]"), "{json}");
    assert!(json.contains("\"models\":[\"claude-opus-5-5\"]"), "{json}");
    let (_, out, _) = empty.run(&["transcript", unsafe_dir]);
    assert!(out.contains("session <redacted> (claude-code)"), "{out}");
    assert!(out.contains("episode 1 (main, <redacted>)"), "{out}");
    assert!(out.contains("episode 2 (<redacted>, human)"), "{out}");
    assert!(out.contains("(<redacted> 1, Read 1)"), "{out}");
    empty.write("x.jsonl", "{\"not\":\"a transcript\"}\n");
    let (code, _, err) = empty.run(&["transcript", "x.jsonl"]);
    assert_eq!(code, 2);
    assert!(
        err.contains("no transcript adapter reads this file"),
        "{err}"
    );
}

#[test]
fn transcript_counts_outline_as_a_spec_dna_command() {
    let r = Repo::empty();
    r.write(
        "s.jsonl",
        "{\"sessionId\":\"5a1c9f0e-3b7d-4e2a-8c6f-0d9b1a2e3f45\",\"type\":\"assistant\",\"isSidechain\":false,\"timestamp\":\"2026-01-03T00:00:01.000Z\",\"message\":{\"id\":\"m1\",\"model\":\"model-x\",\"content\":[{\"type\":\"tool_use\",\"id\":\"t1\",\"name\":\"Bash\",\"input\":{\"command\":\"spec-dna outline src/a.rs\"}}],\"usage\":{\"input_tokens\":1,\"output_tokens\":1}}}\n",
    );
    let (code, json, err) = r.run(&["transcript", "s.jsonl", "--json"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        json.contains("\"spec_dna_commands\":{\"outline\":1}"),
        "{json}"
    );
}

/// The path of a transcript fixture.
fn transcript_fixture(path: &str) -> String {
    format!("{}/tests/fixtures/{path}", env!("CARGO_MANIFEST_DIR"))
}

/// The prices file of design 0.8.1, item 21. The values are not prices.
const EXAMPLE_PRICES: &str = "# USD for 1 million tokens. These values are an example, not prices.\n[model-x]\ninput = 1.0\noutput = 5.0\ncache-write-5m = 1.25\ncache-write-1h = 2.0\ncache-read = 0.1\n";

/// Made-up rows for the synthetic cases of `transcript --cost`. Each of them
/// replaces or adds a row, so no case depends on the table of the release.
const CASE_PRICES: &str = "[model-x]\ninput = 1.0\noutput = 5.0\ncache-write-5m = 1.25\ncache-write-1h = 2.0\ncache-read = 0.1\n[model-adv]\ninput = 3.0\noutput = 7.0\ncache-write-5m = 4.0\ncache-write-1h = 6.0\ncache-read = 0.5\n[claude-fable-5-2]\ninput = 10.0\noutput = 50.0\ncache-write-5m = 12.5\ncache-write-1h = 20.0\ncache-read = 1.0\n[model-t]\ninput = 0.4\noutput = 0.4\ncache-write-5m = 0.4\ncache-write-1h = 0.4\ncache-read = 0.4\n";

/// A repository with `prices.toml`. `advisor` is the value of the role in
/// `[harness.roles]`. `None`: the folder has no `spec-dna.toml`.
fn cost_repo(advisor: Option<&str>) -> Repo {
    let r = Repo::empty();
    r.write("prices.toml", CASE_PRICES);
    if let Some(advisor) = advisor {
        r.write(
            "spec-dna.toml",
            &format!(
                "spec-dna = \"0.1.0\"\n\n[harness]\nlevel = \"lean\"\n\n[harness.roles]\nadvisor = {{ claude-code = \"{advisor}\" }}\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
            ),
        );
    }
    r
}

const COST_SESSION: &str = "5a1c9f0e-3b7d-4e2a-8c6f-0d9b1a2e3f45";

/// One line of a synthetic assistant message. `agent` is the id of a subagent
/// and its `attributionAgent`. `attributed` sets that key on a main line.
fn cost_line(
    agent: Option<(&str, Option<&str>)>,
    attributed: Option<&str>,
    message: &str,
    model: &str,
    usage: &str,
    content: &str,
) -> String {
    let (side, role) = match agent {
        Some((id, role)) => (format!("true,\"agentId\":\"{id}\""), role),
        None => ("false".into(), attributed),
    };
    let role = role.map_or(String::new(), |r| format!(",\"attributionAgent\":\"{r}\""));
    format!(
        "{{\"sessionId\":\"{COST_SESSION}\",\"type\":\"assistant\",\"isSidechain\":{side}{role},\"timestamp\":\"2026-01-03T00:00:01.000Z\",\"message\":{{\"id\":\"{message}\",\"model\":\"{model}\",\"content\":[{content}],\"usage\":{usage}}}}}\n"
    )
}

/// The usage of a request with no split: input, cache writes, cache read and
/// output, with `more` as further keys.
fn cost_usage(input: u64, writes: u64, read: u64, output: u64, more: &str) -> String {
    format!(
        "{{\"input_tokens\":{input},\"cache_creation_input_tokens\":{writes},\"cache_read_input_tokens\":{read},\"output_tokens\":{output}{more}}}"
    )
}

fn split(five: u64, hour: u64) -> String {
    format!(
        ",\"cache_creation\":{{\"ephemeral_5m_input_tokens\":{five},\"ephemeral_1h_input_tokens\":{hour}}}"
    )
}

fn advisor_block(id: &str) -> String {
    format!("{{\"type\":\"server_tool_use\",\"id\":\"{id}\",\"name\":\"advisor\",\"input\":{{}}}}")
}

/// Millionths of a USD from the text form with 6 decimals.
fn micro_usd(text: &str) -> u64 {
    let (whole, frac) = text.split_once('.').expect("6 decimals");
    assert_eq!(frac.len(), 6, "{text}");
    whole.parse::<u64>().unwrap() * 1_000_000 + frac.parse::<u64>().unwrap()
}

/// In each change of a text report, the USD of the roles add up to the USD of
/// the change, and the changes add up to the total.
fn assert_cost_adds_up(out: &str) {
    let usd = |line: &str| {
        let before = line.split(" USD").next().unwrap();
        micro_usd(before.rsplit(' ').next().unwrap())
    };
    let total = out.lines().next().map(usd).unwrap();
    let mut changes = Vec::new();
    for line in out.lines() {
        if line.starts_with("change ") {
            changes.push((usd(line), 0));
        } else if line.starts_with("  role ") {
            changes.last_mut().unwrap().1 += usd(line);
        }
    }
    for (change, roles) in &changes {
        assert_eq!(change, roles, "{out}");
    }
    assert_eq!(total, changes.iter().map(|c| c.0).sum::<u64>(), "{out}");
}

/// Runs `transcript --cost` on the synthetic lines, in text and in JSON.
fn cost_of(r: &Repo, lines: &str) -> (String, String) {
    r.write("s.jsonl", lines);
    let args = ["transcript", "s.jsonl", "--cost", "--prices", "prices.toml"];
    let (code, text, err) = r.run(&args);
    assert_eq!(code, 0, "{err}");
    assert_cost_adds_up(&text);
    let mut args = args.to_vec();
    args.push("--json");
    let (code, json, err) = r.run(&args);
    assert_eq!(code, 0, "{err}");
    (text, json)
}

#[track_caller]
fn assert_has(out: &str, parts: &[&str]) {
    for p in parts {
        assert!(out.contains(p), "missing {p:?} in\n{out}");
    }
}

#[test]
fn transcript_cost_gives_the_json_of_the_design() {
    let r = Repo::empty();
    r.write("example.toml", EXAMPLE_PRICES);
    let session = transcript_fixture("transcripts/session-1.jsonl");
    let args = ["transcript", &session, "--cost", "--prices", "example.toml"];
    let (code, text, err) = r.run(&args);
    assert_eq!(code, 0, "{err}");
    assert_cost_adds_up(&text);
    let mut args = args.to_vec();
    args.push("--json");
    let (code, json, err) = r.run(&args);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        json,
        format!(
            "{{\"version\":\"{VERSION}\",\"currency\":\"USD\",\"prices\":{{\"source\":\"file\",\"date\":null}},\"total\":{{\"usd\":0.003466,\"requests\":9,\"estimated\":true,\"partial\":false}},\"changes\":[{{\"change\":\"unassigned\",\"sessions\":1,\"usd\":0.003466,\"models\":[{{\"model\":\"model-x\",\"requests\":9,\"tokens\":{{\"input\":23,\"cache_creation\":1200,\"cache_write_5m\":null,\"cache_write_1h\":null,\"cache_read\":10930,\"output\":170}},\"usd\":0.003466}}],\"roles\":[{{\"role\":\"main\",\"usd\":0.003466}}],\"advisor\":{{\"calls\":0,\"usd_lower_limit\":0}}}}],\"unpriced\":[],\"advisor_classes\":[]}}\n"
        )
    );
}

#[test]
fn transcript_cost_counts_the_split_the_advisor_and_the_subagent() {
    let r = cost_repo(Some("fable"));
    let dir = transcript_fixture("transcripts-cost");
    let args = ["transcript", &dir, "--cost", "--prices", "prices.toml"];
    let (code, text, err) = r.run(&args);
    assert_eq!(code, 0, "{err}");
    assert_eq!(err, "");
    // The advisor call has no `advisor_message` entry, so it gets the lower
    // limit: the context of its request (23,550 tokens) at the input rate.
    assert_eq!(
        text,
        concat!(
            "cost: 0.252995 USD for 4 requests (list price, partial); prices: file\n",
            "change unassigned: 1 sessions, 0.252995 USD\n",
            "  model model-unpriced: 1 requests, no price\n",
            "  model model-x: 3 requests, 0.017495 USD\n",
            "  role advisor: 0.235500 USD\n",
            "  role main: 0.015325 USD\n",
            "  role reviewer: 0.002170 USD\n",
            "  advisor: 1 calls, at least 0.235500 USD\n",
            "advisor class unassigned: 1 calls, at least 0.235500 USD\n",
            "unpriced: model-unpriced\n",
        )
    );
    let mut args = args.to_vec();
    args.push("--json");
    let (_, json, _) = r.run(&args);
    assert_has(
        &json,
        &[
            "\"total\":{\"usd\":0.252995,\"requests\":4,\"estimated\":false,\"partial\":true}",
            "{\"model\":\"model-unpriced\",\"requests\":1,\"tokens\":{\"input\":10,\"cache_creation\":0,\"cache_write_5m\":0,\"cache_write_1h\":0,\"cache_read\":100,\"output\":20},\"usd\":null}",
            "{\"model\":\"model-x\",\"requests\":3,\"tokens\":{\"input\":170,\"cache_creation\":4300,\"cache_write_5m\":2300,\"cache_write_1h\":2000,\"cache_read\":47000,\"output\":1150},\"usd\":0.017495}",
            "{\"role\":\"reviewer\",\"usd\":0.00217}",
            "\"advisor\":{\"calls\":1,\"usd_lower_limit\":0.2355}",
            "\"unpriced\":[\"model-unpriced\"],\"advisor_classes\":[{\"class\":\"unassigned\",\"calls\":1,\"usd_lower_limit\":0.2355}]",
        ],
    );
    assert!(!json.contains("SECRET"), "{json}");
    // With no key `--prices`, the table of the release prices the report.
    let (_, built_in, _) = r.run(&["transcript", &dir, "--cost"]);
    assert_has(&built_in, &["prices: built-in 2026-11-25\n"]);
}

/// 3 iterations: the executor, the advisor, and the executor again.
fn exact_iterations(entry_model: &str) -> String {
    format!(
        ",\"iterations\":[{{\"type\":\"message\",\"input_tokens\":10,\"cache_creation_input_tokens\":100,\"cache_read_input_tokens\":1000,\"output_tokens\":50}},{{\"type\":\"advisor_message\",\"model\":\"{entry_model}\",\"input_tokens\":2000,\"cache_creation_input_tokens\":40,\"cache_read_input_tokens\":0,\"output_tokens\":300{}}},{{\"type\":\"message\",\"input_tokens\":20,\"cache_creation_input_tokens\":0,\"cache_read_input_tokens\":2000,\"output_tokens\":150}}]",
        split(0, 40)
    )
}

#[test]
fn transcript_cost_prices_an_advisor_entry_at_its_model() {
    let r = cost_repo(Some("fable"));
    let usage = cost_usage(
        30,
        100,
        3000,
        200,
        &format!("{}{}", split(100, 0), exact_iterations("model-adv")),
    );
    // One request on 2 lines, and a copy of the line with the block: the
    // request, the block and the entry count once.
    let first = cost_line(None, None, "m1", "model-x", &usage, &advisor_block("a1"));
    let second = cost_line(None, None, "m1", "model-x", &usage, "");
    let (text, json) = cost_of(&r, &format!("{first}{second}{first}"));
    // The top counts once at the rates of `model-x` (1,455), and the entry at
    // the rates of its model with its own split (8,340).
    assert_eq!(
        text,
        concat!(
            "cost: 0.009795 USD for 2 requests (list price); prices: file\n",
            "change unassigned: 1 sessions, 0.009795 USD\n",
            "  model model-adv: 1 requests, 0.008340 USD\n",
            "  model model-x: 1 requests, 0.001455 USD\n",
            "  role advisor: 0.008340 USD\n",
            "  role main: 0.001455 USD\n",
            "  advisor: 1 calls, at least 0.008340 USD\n",
            "advisor class unassigned: 1 calls, at least 0.008340 USD\n",
            "unpriced: none\n",
        )
    );
    assert_has(
        &json,
        &[
            "{\"model\":\"model-adv\",\"requests\":1,\"tokens\":{\"input\":2000,\"cache_creation\":40,\"cache_write_5m\":0,\"cache_write_1h\":40,\"cache_read\":0,\"output\":300},\"usd\":0.00834}",
        ],
    );
    // An entry counts also with no block, and an entry model that has a
    // request of its own gets 1 more request.
    let own = cost_line(
        None,
        None,
        "m2",
        "model-adv",
        &cost_usage(1, 0, 0, 0, ""),
        "",
    );
    let (text, _) = cost_of(
        &r,
        &format!(
            "{}{own}",
            cost_line(None, None, "m1", "model-x", &usage, "")
        ),
    );
    assert_has(
        &text,
        &[
            "  model model-adv: 2 requests, 0.008343 USD\n",
            "  advisor: 1 calls, at least 0.008340 USD\n",
        ],
    );
    // An entry with no split takes the 5-minute rate: estimated.
    let unsplit = usage.replace(&split(0, 40), "");
    let (text, _) = cost_of(&r, &cost_line(None, None, "m1", "model-x", &unsplit, ""));
    assert_has(
        &text,
        &[
            "(list price, estimated)",
            "advisor: 1 calls, at least 0.008260 USD",
        ],
    );
}

/// The prompt line of the main agent of a synthetic session.
fn cost_prompt() -> String {
    format!(
        "{{\"sessionId\":\"{COST_SESSION}\",\"type\":\"user\",\"isSidechain\":false,\"uuid\":\"u1\",\"timestamp\":\"2026-01-03T00:00:00.000Z\",\"message\":{{\"role\":\"user\",\"content\":\"SECRET-PROMPT-TEXT\"}}}}\n"
    )
}

/// A synthetic session of 2 files in `t/`: the file of the main agent, and the
/// file of a forked subagent that repeats the request `m1`.
fn write_fork(r: &Repo, main_usage: &str, fork_usage: &str) {
    let main = cost_line(None, None, "m1", "model-x", main_usage, "");
    r.write("t/s.jsonl", &format!("{}{main}", cost_prompt()));
    let fork = Some(("a1b2", Some("fork")));
    r.write(
        "t/s/subagents/agent-a1b2.jsonl",
        &cost_line(fork, None, "m1", "model-x", fork_usage, ""),
    );
}

/// The usage of a full request, and of the early copy of it that the file of a
/// forked subagent holds: the same input and cache counts, fewer output
/// tokens, and no `iterations`.
fn full_and_early() -> (String, String) {
    let iterations = ",\"iterations\":[{\"type\":\"message\",\"input_tokens\":10,\"cache_creation_input_tokens\":0,\"cache_read_input_tokens\":0,\"output_tokens\":100}]";
    (
        cost_usage(10, 0, 0, 100, iterations),
        cost_usage(10, 0, 0, 8, ""),
    )
}

/// Runs a report on the folder `t` and returns stdout.
fn fork_report(r: &Repo, more: &[&str]) -> String {
    let mut args = vec!["transcript", "t"];
    args.extend_from_slice(more);
    let (code, out, err) = r.run(&args);
    assert_eq!(code, 0, "{err}");
    out
}

#[test]
fn transcript_keeps_the_usage_of_the_parent_over_an_early_copy_of_a_fork() {
    let (full, early) = full_and_early();
    let r = cost_repo(Some("fable"));
    write_fork(&r, &full, &early);
    // The read report: the episode and the totals.
    let out = fork_report(&r, &[]);
    assert_has(
        &out,
        &[
            "spec-dna transcript: 1 session, 1 agent, 1 episode, 1 request\n",
            "  episode 1 (main, human)",
        ],
    );
    let tokens = "tokens: input 10, cache creation 0, cache read 0, output 100\n";
    assert_eq!(out.matches(tokens).count(), 2, "{out}");
    assert!(!out.contains("output 8\n"), "{out}");
    // The cost report: 10 input tokens at 1.0 and 100 output tokens at 5.0.
    let cost = ["--cost", "--prices", "prices.toml"];
    let text = fork_report(&r, &cost);
    assert_cost_adds_up(&text);
    assert_has(&text, &["  model model-x: 1 requests, 0.000510 USD\n"]);
    let json = fork_report(&r, &["--cost", "--prices", "prices.toml", "--json"]);
    assert_has(
        &json,
        &[
            "\"cache_read\":0,\"output\":100},\"usd\":0.00051}",
            "\"roles\":[{\"role\":\"main\",\"usd\":0.00051}]",
        ],
    );
    assert!(!json.contains("SECRET"), "{json}");
}

#[test]
fn transcript_counts_a_fuller_copy_in_a_fork_for_the_main_agent() {
    // The episode and the role stay those of the first record (a guard).
    let (full, early) = full_and_early();
    let r = cost_repo(Some("fable"));
    write_fork(&r, &early, &full);
    let out = fork_report(&r, &[]);
    assert_has(
        &out,
        &[
            "1 agent, 1 episode, 1 request\n",
            "  episode 1 (main, human)",
        ],
    );
    let tokens = "tokens: input 10, cache creation 0, cache read 0, output 100\n";
    assert_eq!(out.matches(tokens).count(), 2, "{out}");
    let text = fork_report(&r, &["--cost", "--prices", "prices.toml"]);
    assert_cost_adds_up(&text);
    assert_has(&text, &["  role main: 0.000510 USD\n"]);
    assert!(!text.contains("role fork"), "{text}");
}

#[test]
fn transcript_keeps_the_copy_of_a_request_with_the_most_output_tokens() {
    let (full, early) = full_and_early();
    let r = cost_repo(Some("fable"));
    let line = |usage: &str| cost_line(None, None, "m1", "model-x", usage, "");
    for (first, second) in [(&full, &early), (&early, &full)] {
        let (text, _) = cost_of(&r, &format!("{}{}", line(first), line(second)));
        assert_has(&text, &["  model model-x: 1 requests, 0.000510 USD\n"]);
    }
}

#[test]
fn transcript_takes_the_later_copy_of_equal_output_tokens() {
    let r = cost_repo(Some("fable"));
    let line = |usage: &str| cost_line(None, None, "m1", "model-x", usage, "");
    let first = cost_usage(30, 100, 3000, 100, "");
    let more = format!("{}{}", split(0, 100), exact_iterations("model-adv"));
    let later = cost_usage(30, 100, 3000, 100, &more);
    let (text, json) = cost_of(&r, &format!("{}{}", line(&first), line(&later)));
    assert_has(
        &text,
        &[
            "(list price); prices: file",
            "  model model-adv: 1 requests, 0.008340 USD\n",
            "  model model-x: 1 requests, 0.001030 USD\n",
            "  advisor: 1 calls, at least 0.008340 USD\n",
        ],
    );
    assert_has(&json, &["\"cache_write_5m\":0,\"cache_write_1h\":100"]);
}

/// A usage with an advisor entry. The entry has more output tokens (300) than
/// the top count of each copy in the cases below. Only the top counts decide.
fn usage_with_entry(output: u64) -> String {
    let more = format!("{}{}", split(100, 0), exact_iterations("model-adv"));
    cost_usage(30, 100, 3000, output, &more)
}

#[test]
fn transcript_does_not_merge_2_copies_of_a_request() {
    let r = cost_repo(Some("fable"));
    let line = |model: &str, usage: &str, content: &str| {
        cost_line(None, None, "m1", model, usage, content)
    };
    let plain = cost_usage(30, 100, 3000, 100, "");
    // The fuller copy has no entry: no entry is priced, and the model stays.
    let higher = line("model-x", &plain, "");
    let lower = line("model-t", &usage_with_entry(8), "");
    for lines in [format!("{higher}{lower}"), format!("{lower}{higher}")] {
        let (text, _) = cost_of(&r, &lines);
        assert_eq!(
            text,
            concat!(
                "cost: 0.000955 USD for 1 requests (list price, estimated); prices: file\n",
                "change unassigned: 1 sessions, 0.000955 USD\n",
                "  model model-x: 1 requests, 0.000955 USD\n",
                "  role main: 0.000955 USD\n",
                "  advisor: 0 calls, at least 0.000000 USD\n",
                "unpriced: none\n",
            )
        );
    }
    // The context of the lower limit comes from the kept usage too: its top
    // counts (3,130), not the first entry of the lower copy (1,110).
    let called = line("model-x", &plain, &advisor_block("a1"));
    let lower = line("model-x", &usage_with_entry(8), "");
    let (text, _) = cost_of(&r, &format!("{called}{lower}"));
    assert_has(&text, &["  advisor: 1 calls, at least 0.031300 USD\n"]);
}

#[test]
fn transcript_keeps_the_entry_of_the_fuller_copy() {
    let r = cost_repo(Some("fable"));
    let line = |usage: &str| cost_line(None, None, "m1", "model-x", usage, "");
    let higher = line(&usage_with_entry(100));
    let lower = line(&cost_usage(30, 100, 3000, 8, ""));
    for lines in [format!("{higher}{lower}"), format!("{lower}{higher}")] {
        let (text, _) = cost_of(&r, &lines);
        assert_has(
            &text,
            &[
                "  model model-adv: 1 requests, 0.008340 USD\n",
                "  model model-x: 1 requests, 0.000955 USD\n",
                "  advisor: 1 calls, at least 0.008340 USD\n",
            ],
        );
    }
}

#[test]
fn transcript_cost_gives_a_lower_limit_for_a_call_with_no_entry() {
    let r = cost_repo(Some("fable"));
    let line = |usage: &str, blocks: &[&str]| {
        let content: Vec<String> = blocks.iter().map(|b| advisor_block(b)).collect();
        cost_line(None, None, "m1", "model-x", usage, &content.join(","))
    };
    // 2 entries of the type `message`: the context of the first one counts
    // (10 + 100 + 1,000), not the top counts.
    let message = |input: u64, writes: u64, read: u64| {
        format!(
            "{{\"type\":\"message\",\"input_tokens\":{input},\"cache_creation_input_tokens\":{writes},\"cache_read_input_tokens\":{read},\"output_tokens\":1}}"
        )
    };
    let two = format!(
        ",\"iterations\":[{},{}]",
        message(10, 100, 1000),
        message(20, 0, 2000)
    );
    let with = cost_usage(30, 100, 3000, 200, &two);
    let (text, _) = cost_of(&r, &line(&with, &["a1"]));
    assert_has(&text, &["  advisor: 1 calls, at least 0.011100 USD\n"]);
    // No `iterations`: the context of the top counts (30 + 3,000 + 100).
    let without = cost_usage(30, 100, 3000, 200, "");
    let (text, _) = cost_of(&r, &line(&without, &["a1"]));
    assert_has(&text, &["  advisor: 1 calls, at least 0.031300 USD\n"]);
    // 2 calls: 2 times the limit.
    let (text, json) = cost_of(&r, &line(&with, &["a1", "a2"]));
    assert_has(&text, &["  advisor: 2 calls, at least 0.022200 USD\n"]);
    assert_has(
        &json,
        &["\"advisor\":{\"calls\":2,\"usd_lower_limit\":0.0222}"],
    );
    // 2 blocks and 1 entry: the exact entry (8,340) and 1 limit (11,100).
    let one = cost_usage(30, 100, 3000, 200, &exact_iterations("model-adv"));
    let (text, _) = cost_of(&r, &line(&one, &["a1", "a2"]));
    assert_has(&text, &["  advisor: 2 calls, at least 0.019440 USD\n"]);
}

#[test]
fn transcript_cost_marks_an_advisor_with_no_price_as_partial() {
    let usage = cost_usage(30, 100, 3000, 200, "");
    let line = cost_line(None, None, "m1", "model-x", &usage, &advisor_block("a1"));
    let executor = "change unassigned: 1 sessions, 0.001455 USD\n";
    // The advisor is off, or the folder has no configuration: no model.
    for advisor in [Some("none"), None] {
        let (text, json) = cost_of(&cost_repo(advisor), &line);
        assert_has(
            &text,
            &[
                "(list price, estimated, partial)",
                executor,
                "  role advisor: 0.000000 USD\n",
                "  advisor: 1 calls, no price\n",
                "unpriced: none\n",
            ],
        );
        assert_has(
            &json,
            &["\"advisor\":{\"calls\":1,\"usd_lower_limit\":null}"],
        );
    }
    // An advisor model with no row is in `unpriced`.
    let (text, _) = cost_of(&cost_repo(Some("model-none")), &line);
    assert_has(
        &text,
        &[
            "partial",
            "  advisor: 1 calls, no price\n",
            "unpriced: model-none\n",
        ],
    );
    // An entry model with no row: its row and the limit have no price. The
    // priced call stays in the sum of the role.
    let entry = cost_usage(30, 100, 3000, 200, &exact_iterations("model-none"));
    let both = format!("{},{}", advisor_block("a1"), advisor_block("a2"));
    let (text, json) = cost_of(
        &cost_repo(Some("fable")),
        &cost_line(None, None, "m1", "model-x", &entry, &both),
    );
    assert_has(
        &text,
        &[
            "partial",
            "  model model-none: 1 requests, no price\n",
            "  role advisor: 0.011100 USD\n",
            "  advisor: 2 calls, no price\n",
            "unpriced: model-none\n",
        ],
    );
    assert_has(&json, &["\"usd_lower_limit\":null"]);
}

#[test]
fn transcript_cost_prices_a_past_advisor_call_with_no_entry_as_0_10_4_did() {
    // 0.10.4 read a table with no entry `advisor` as `fable`. The owner removes
    // the entry, as SD508 asks, and the price of the past calls stays.
    let usage = cost_usage(30, 100, 3000, 200, "");
    let line = cost_line(None, None, "m1", "model-x", &usage, &advisor_block("a1"));
    let repo = |harness: &str, roles: &str| {
        let r = Repo::empty();
        r.write("prices.toml", CASE_PRICES);
        r.write(
            "spec-dna.toml",
            &format!(
                "spec-dna = \"0.1.0\"\n\n[harness]\nlevel = \"{harness}\"\n{roles}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
            ),
        );
        r
    };
    let priced = "  advisor: 1 calls, at least 0.031300 USD\n";
    let unpriced = "  advisor: 1 calls, no price\n";
    for (level, roles, want) in [
        ("lean", "", priced),
        (
            "lean",
            "\n[harness.roles]\nverifier = { claude-code = \"opus\" }\n",
            priced,
        ),
        (
            "lean",
            "\n[harness.roles]\nadvisor = { claude-code = \"fable\" }\n",
            priced,
        ),
        (
            "lean",
            "\n[harness.roles]\nadvisor = { agent = \"opus\" }\n",
            priced,
        ),
        (
            "lean",
            "\n[harness.roles]\nadvisor = { claude-code = \"none\" }\n",
            unpriced,
        ),
        (
            "lean",
            "\n[harness.roles]\nadvisor = { claude-code = \"inherit\" }\n",
            unpriced,
        ),
        ("none", "", unpriced),
    ] {
        let (text, _) = cost_of(&repo(level, roles), &line);
        assert_has(&text, &[want]);
    }
}

#[test]
fn transcript_cost_takes_the_role_of_a_subagent_from_its_lines() {
    let r = cost_repo(Some("fable"));
    let usage = cost_usage(1000, 0, 0, 0, "");
    let line =
        |agent, attributed, message| cost_line(agent, attributed, message, "model-x", &usage, "");
    let lines = [
        // A main line keeps the role `main`.
        line(None, Some("reviewer"), "m1"),
        // The first line of the agent has no value. A later one has it.
        line(Some(("aaaa", None)), None, "s1"),
        line(Some(("aaaa", Some("planner"))), None, "s2"),
        line(Some(("bbbb", Some("bad role"))), None, "s3"),
        line(Some(("cccc", None)), None, "s4"),
        // A forked file repeats a request of the main agent: the role stays.
        line(Some(("dddd", Some("fork"))), None, "m1"),
    ]
    .concat();
    let (text, _) = cost_of(&r, &lines);
    assert_has(
        &text,
        &[
            "  role <redacted>: 0.001000 USD\n",
            "  role main: 0.001000 USD\n",
            "  role planner: 0.002000 USD\n",
            "  role subagent: 0.001000 USD\n",
        ],
    );
    assert!(
        !text.contains("bad role") && !text.contains("fork"),
        "{text}"
    );
    assert!(!text.contains("reviewer"), "{text}");
}

#[test]
fn transcript_cost_rounds_each_role_and_adds_the_rounded_values() {
    // Each role costs 0.4 millionths of a USD. The change is the sum of the
    // rounded roles, so the printed values add up.
    let usage = cost_usage(1, 0, 0, 0, "");
    let lines = cost_line(None, None, "m1", "model-t", &usage, "")
        + &cost_line(
            Some(("aaaa", Some("planner"))),
            None,
            "s1",
            "model-t",
            &usage,
            "",
        );
    let (text, _) = cost_of(&cost_repo(None), &lines);
    assert_has(
        &text,
        &[
            "change unassigned: 1 sessions, 0.000000 USD\n",
            "  model model-t: 2 requests, 0.000001 USD\n",
        ],
    );
}

#[test]
fn transcript_cost_sums_the_split_of_the_requests_that_have_it() {
    let with = cost_usage(0, 100, 0, 0, &split(60, 40));
    let without = cost_usage(0, 1000, 0, 0, "");
    let lines = cost_line(None, None, "m1", "model-x", &with, "")
        + &cost_line(None, None, "m2", "model-x", &without, "");
    let (text, json) = cost_of(&cost_repo(None), &lines);
    // 60 and 1,000 at the 5-minute rate, 40 at the 1-hour rate.
    assert_has(
        &text,
        &["cost: 0.001405 USD for 2 requests (list price, estimated)"],
    );
    assert_has(
        &json,
        &["\"cache_creation\":1100,\"cache_write_5m\":60,\"cache_write_1h\":40"],
    );
}

/// A count or a sum that does not fit stops at the maximum, and the report
/// has the mark `partial`.
#[test]
fn transcript_cost_marks_a_sum_that_does_not_fit_as_partial() {
    let r = cost_repo(None);
    let max = u64::MAX;
    // The tokens of 2 requests do not fit.
    let tokens: String = ["a", "b"]
        .iter()
        .map(|id| {
            let usage = cost_usage(max, max, max, max, &split(max, max));
            cost_line(None, None, id, "model-x", &usage, "")
        })
        .collect();
    // The tokens fit. The USD of the 2 roles does not fit in 1 sum.
    let usage = cost_usage(10_000_000_000_000, 0, 0, 0, "");
    let usd = cost_line(None, None, "a", "model-big", &usage, "")
        + &cost_line(
            Some(("a1", Some("Explore"))),
            None,
            "b",
            "model-big",
            &usage,
            "",
        );
    r.write(
        "prices.toml",
        &format!(
            "{CASE_PRICES}[model-big]\ninput = 1000000\noutput = 0\ncache-write-5m = 0\ncache-write-1h = 0\ncache-read = 0\n"
        ),
    );
    for (lines, usd) in [(tokens, None), (usd, Some("18446744073709.551615"))] {
        r.write("s.jsonl", &lines);
        let args = ["transcript", "s.jsonl", "--cost", "--prices", "prices.toml"];
        let (code, text, err) = r.run(&args);
        assert_eq!(code, 0, "{err}");
        assert_has(&text, &["(list price", ", partial)"]);
        let mut args = args.to_vec();
        args.push("--json");
        let (code, json, err) = r.run(&args);
        assert_eq!(code, 0, "{err}");
        assert_has(&json, &["\"partial\":true"]);
        if let Some(usd) = usd {
            assert_has(&text, &[&format!("cost: {usd} USD")]);
        }
        // The read report adds the same tokens, and it does not stop.
        let (code, _, err) = r.run(&["transcript", "s.jsonl"]);
        assert_eq!(code, 0, "{err}");
    }
}

#[test]
fn transcript_cost_reports_calls_of_agent_with_no_file_on_stderr() {
    let r = cost_repo(None);
    let call = "{\"type\":\"tool_use\",\"id\":\"t1\",\"name\":\"Agent\",\"input\":{}}";
    let usage = cost_usage(1, 0, 0, 0, "");
    r.write(
        "s.jsonl",
        &cost_line(None, None, "m1", "model-x", &usage, call),
    );
    let note = "note: 1 sessions call the tool Agent and have no file of a subagent; give the folder of the session\n";
    for json in [false, true] {
        let mut args = vec!["transcript", "s.jsonl", "--cost", "--prices", "prices.toml"];
        if json {
            args.push("--json");
        }
        let (code, out, err) = r.run(&args);
        assert_eq!((code, err.as_str()), (0, note), "{out}");
        assert!(!out.contains("note"), "{out}");
    }
    // With a file of a subagent, there is no note.
    r.write(
        "sub.jsonl",
        &cost_line(Some(("aaaa", None)), None, "s1", "model-x", &usage, ""),
    );
    let (code, _, err) = r.run(&["transcript", "s.jsonl", "sub.jsonl", "--cost"]);
    assert_eq!((code, err.as_str()), (0, ""));
}

/// A repository with a configuration and a change folder for each slug.
fn tie_repo(changes: &[&str]) -> Repo {
    let r = cost_repo(Some("fable"));
    for slug in changes {
        r.write(
            &format!("docs/intent/{slug}/intent.md"),
            "---\nstatus: draft\n---\n# A change\n",
        );
    }
    r
}

/// A synthetic line at the second `at` of the minute.
fn at(line: String, at: u32) -> String {
    line.replace("00:00:01.000Z", &format!("00:00:{at:02}.000Z"))
}

/// A prompt of the main agent, or of a subagent: it starts an episode.
fn prompt_line(agent: Option<&str>, id: &str) -> String {
    let side = match agent {
        Some(a) => format!("true,\"agentId\":\"{a}\""),
        None => "false".into(),
    };
    format!(
        "{{\"sessionId\":\"{COST_SESSION}\",\"type\":\"user\",\"isSidechain\":{side},\"uuid\":\"{id}\",\"timestamp\":\"2026-01-03T00:00:01.000Z\",\"message\":{{\"role\":\"user\",\"content\":\"x\"}}}}\n"
    )
}

fn bash_block(id: &str, command: &str) -> String {
    format!(
        "{{\"type\":\"tool_use\",\"id\":\"{id}\",\"name\":\"Bash\",\"input\":{{\"command\":\"{command}\"}}}}"
    )
}

/// The input tokens of the one model row of a change in the JSON.
fn input_of_change(json: &str, change: &str) -> u64 {
    let head = format!("{{\"change\":{change},");
    let at = json
        .find(&head)
        .unwrap_or_else(|| panic!("no change {change} in {json}"));
    let rest = &json[at..];
    let rest = &rest[rest.find("\"input\":").unwrap() + 8..];
    rest[..rest.find(',').unwrap()].parse().unwrap()
}

#[test]
fn transcript_cost_ties_session_2_to_the_change_that_it_names() {
    let dir = transcript_fixture("transcripts-cost");
    let run = |r: &Repo, more: &[&str]| {
        let mut args = vec!["transcript", &dir, "--cost", "--json"];
        args.extend_from_slice(more);
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 0, "{err}");
        assert_eq!(out.matches("\"change\":").count(), 1, "{out}");
        out
    };
    // The main agent names the change, and its subagent starts with it.
    let r = tie_repo(&["sensor-timeout", "other"]);
    let json = run(&r, &[]);
    assert_has(&json, &["\"changes\":[{\"change\":\"sensor-timeout\","]);
    let text = r.run(&["transcript", &dir, "--cost"]).1;
    assert_has(&text, &["\nchange sensor-timeout: 1 sessions, "]);
    // `--change` puts each session on its slug.
    let json = run(&r, &["--change", "other"]);
    assert_has(&json, &["\"changes\":[{\"change\":\"other\","]);
    // A repository with no such change, and a folder with no configuration.
    let json = run(&tie_repo(&["other"]), &[]);
    assert_has(&json, &["\"changes\":[{\"change\":\"unassigned\","]);
    let bare = cost_repo(None);
    bare.write("docs/intent/sensor-timeout/intent.md", "# A change\n");
    assert_has(
        &run(&bare, &[]),
        &["\"changes\":[{\"change\":\"unassigned\","],
    );
}

#[test]
fn transcript_cost_ties_each_episode_by_the_order_of_the_rules() {
    let r = tie_repo(&["first-change", "second-change", "third-change"]);
    // Each request has its own power of 2 of input tokens.
    let request = |agent: Option<&str>, id: &str, input: u64, content: &str| {
        let usage = cost_usage(input, 0, 0, 0, "");
        let agent = agent.map(|a| (a, None));
        cost_line(agent, None, id, "model-x", &usage, content)
    };
    let edit = "{\"type\":\"tool_use\",\"id\":\"t4\",\"name\":\"Edit\",\"input\":{\"file_path\":\"/work/copy/docs/intent/second-change/plan.md\"}}";
    let lines = [
        // Before the first mention: no change. A subagent that starts here
        // has none either.
        at(prompt_line(None, "p1"), 1),
        at(request(None, "m1", 1, ""), 2),
        at(request(Some("aaaa"), "s1", 2, ""), 3),
        // An unknown slug does not count. The first change of the repository
        // does.
        at(prompt_line(None, "p2"), 10),
        at(
            request(
                None,
                "m2",
                4,
                &bash_block(
                    "t1",
                    "spec-dna next not-a-change; spec-dna next first-change",
                ),
            ),
            11,
        ),
        at(request(Some("bbbb"), "s2", 8, ""), 12),
        // An episode with no mention keeps the change before it, also after
        // an unknown slug.
        at(prompt_line(None, "p3"), 20),
        at(
            request(None, "m3", 16, &bash_block("t2", "spec-dna next typo")),
            21,
        ),
        // An edit below the folder of a change, in a copy of the repository.
        at(prompt_line(None, "p4"), 30),
        at(request(None, "m4", 32, edit), 31).replace(
            "\"type\":\"assistant\"",
            "\"type\":\"assistant\",\"cwd\":\"/work/copy\"",
        ),
        // A subagent keeps its own change. A new one takes the change of the
        // main agent at its start.
        at(prompt_line(Some("bbbb"), "p5"), 40),
        at(request(Some("bbbb"), "s3", 64, ""), 41),
        at(request(Some("cccc"), "s4", 128, ""), 42),
        at(prompt_line(None, "p6"), 50),
        at(
            request(
                None,
                "m5",
                256,
                &bash_block("t3", "spec-dna new intent third-change"),
            ),
            51,
        ),
        at(prompt_line(None, "p7"), 55),
        at(
            request(
                None,
                "m6",
                512,
                &bash_block(
                    "t5",
                    "X=1 spec-dna --json accept --session ab12 first-change",
                ),
            ),
            56,
        ),
    ]
    .concat();
    let (_, json) = cost_of(&r, &lines);
    for (change, input) in [
        ("\"unassigned\"", 1 + 2),
        ("\"first-change\"", 4 + 8 + 16 + 64 + 512),
        ("\"second-change\"", 32 + 128),
        ("\"third-change\"", 256),
    ] {
        assert_eq!(input_of_change(&json, change), input, "{change}: {json}");
    }
}

#[test]
fn transcript_cost_ties_a_session_by_a_record_an_archive_and_the_history() {
    let r = tie_repo(&["in-review", "named", "done-change"]);
    r.commit("changes");
    fs::remove_dir_all(r.dir.join("docs/intent/done-change")).unwrap();
    r.commit("finish a change");
    let session = |n: u32| COST_SESSION.replace("3f45", &format!("3f4{n}"));
    let record = |change: &str, n: u32| {
        format!(
            "format = 2\nchange = \"{change}\"\nscope = []\npaths = []\ntree = \"\"\nresult = \"accepted\"\nacknowledged-by = []\n\n[[acceptor]]\nroles = [\"acceptor\"]\nbrief = \"b\"\nsession = \"{}\"\nagent = \"a\"\nresult = \"accepted\"\n",
            session(n)
        )
    };
    r.write(
        "docs/intent/in-review/acceptance.toml",
        &tie_record("in-review", &session(6), Some(&session(4))),
    );
    r.write(
        ".spec-dna/accepted/old-change-2.toml",
        &record("old-change", 7),
    );
    // The field `change` of an archive file is free text. Only a slug counts.
    r.write(".spec-dna/accepted/junk.toml", &record("SECRET text", 9));
    let request = |n: u32, id: &str, input: u64, content: &str| {
        let usage = cost_usage(input, 0, 0, 0, "");
        cost_line(None, None, id, "model-x", &usage, content).replace(COST_SESSION, &session(n))
    };
    let prompt = |n: u32, id: &str| prompt_line(None, id).replace(COST_SESSION, &session(n));
    let lines = [
        // The record of `in-review` has the session 6, but a name of the
        // episode comes first, and the episode after it keeps that change.
        // The work before the first name is unassigned: it starts earlier.
        request(6, "a1", 1, ""),
        at(prompt(6, "p2"), 10),
        at(
            request(6, "a2", 2, &bash_block("t1", "spec-dna next named")),
            11,
        ),
        at(prompt(6, "p3"), 20),
        at(request(6, "a3", 4, ""), 21),
        // The follow-up entry of that record has the session 4. A session
        // that names no change gets the change of the record for each episode.
        request(4, "e1", 64, ""),
        prompt(4, "p4"),
        request(4, "e2", 128, ""),
        // The archive file gives the change of its field `change`.
        request(7, "b1", 8, ""),
        // A change that `spec-dna log` lists. A slug that no commit had gives
        // no change.
        request(
            8,
            "c1",
            16,
            &bash_block("t2", "spec-dna finish done-change"),
        ),
        request(9, "d1", 32, &bash_block("t3", "spec-dna next never-was")),
    ]
    .concat();
    let (text, json) = cost_of(&r, &lines);
    for (change, input) in [
        ("\"unassigned\"", 1 + 32),
        ("\"in-review\"", 64 + 128),
        ("\"named\"", 2 + 4),
        ("\"old-change\"", 8),
        ("\"done-change\"", 16),
    ] {
        assert_eq!(input_of_change(&json, change), input, "{change}: {json}");
    }
    assert!(!text.contains("SECRET"), "{text}");
    assert!(!text.contains("never-was"), "{text}");
    // `--change` takes a change of each of the 3 kinds.
    for slug in ["named", "old-change", "done-change"] {
        let args = ["transcript", "s.jsonl", "--cost", "--change", slug];
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 0, "{err}");
        assert_has(&out, &[&format!("\nchange {slug}: 5 sessions, ")]);
    }
}

/// A request of a synthetic session with `input` input tokens and no other
/// token, so the input of a change is the sum of its requests.
fn plain_request(
    agent: Option<(&str, Option<&str>)>,
    id: &str,
    input: u64,
    content: &str,
) -> String {
    let usage = cost_usage(input, 0, 0, 0, "");
    cost_line(agent, None, id, "model-x", &usage, content)
}

/// The text of a record that has `session` as its acceptor, and a follow-up
/// entry for `follow_up` if it has a value.
fn tie_record(change: &str, session: &str, follow_up: Option<&str>) -> String {
    let mut text = format!(
        "format = 2\nchange = \"{change}\"\nscope = []\npaths = []\ntree = \"\"\nresult = \"accepted\"\nacknowledged-by = []\n\n[[acceptor]]\nroles = [\"acceptor\"]\nbrief = \"b\"\nsession = \"{session}\"\nagent = \"unknown\"\nresult = \"accepted\"\n"
    );
    if let Some(follow_up) = follow_up {
        text.push_str(&format!(
            "\n[[follow-up]]\nbrief = \"b\"\nsession = \"{follow_up}\"\nagent = \"unknown\"\ntree = \"\"\ncloses = []\nresult = \"accepted\"\ntext = \"t\"\n"
        ));
    }
    text
}

#[test]
fn transcript_cost_leaves_the_work_before_the_first_change_unassigned() {
    let r = tie_repo(&["feature-a"]);
    r.write(
        "docs/intent/feature-a/acceptance.toml",
        &tie_record("feature-a", COST_SESSION, None),
    );
    // The acceptor is a subagent. It runs `accept --session` with the id of
    // the session of its parent, so the record names the whole session.
    let lines = [
        // Work before the change: research.
        at(prompt_line(None, "p1"), 1),
        at(plain_request(None, "m1", 1, ""), 2),
        // The episode that starts the change, and the one after it.
        at(prompt_line(None, "p2"), 10),
        at(
            plain_request(
                None,
                "m2",
                2,
                &bash_block("t1", "spec-dna new intent feature-a"),
            ),
            11,
        ),
        at(prompt_line(None, "p3"), 20),
        at(plain_request(None, "m3", 4, ""), 21),
        at(prompt_line(Some("bbbb"), "q1"), 22),
        at(
            plain_request(
                Some(("bbbb", Some("acceptor"))),
                "s1",
                8,
                &bash_block(
                    "t2",
                    &format!("spec-dna accept feature-a --session {COST_SESSION}"),
                ),
            ),
            23,
        ),
    ]
    .concat();
    let (_, json) = cost_of(&r, &lines);
    for (change, input) in [("\"unassigned\"", 1), ("\"feature-a\"", 2 + 4 + 8)] {
        assert_eq!(input_of_change(&json, change), input, "{change}: {json}");
    }
}

#[test]
fn transcript_cost_keeps_a_verifier_in_the_change_that_it_checks() {
    let r = tie_repo(&["sensor-timeout", "alarm-limits"]);
    // The acceptor of `alarm-limits` has the id of the whole session.
    r.write(
        "docs/intent/alarm-limits/acceptance.toml",
        &tie_record("alarm-limits", COST_SESSION, None),
    );
    let lines = [
        at(prompt_line(None, "p1"), 1),
        at(
            plain_request(
                None,
                "m1",
                1,
                &bash_block("t1", "spec-dna next sensor-timeout"),
            ),
            2,
        ),
        // A checker of `sensor-timeout`. It names no change.
        at(
            plain_request(Some(("aaaa", Some("checker"))), "s1", 2, ""),
            5,
        ),
        at(prompt_line(None, "p2"), 10),
        at(
            plain_request(
                None,
                "m2",
                4,
                &bash_block("t2", "spec-dna next alarm-limits"),
            ),
            11,
        ),
        // The acceptor of `alarm-limits` starts from the change of its parent.
        at(prompt_line(Some("bbbb"), "q1"), 13),
        at(
            plain_request(Some(("bbbb", Some("acceptor"))), "s2", 8, ""),
            14,
        ),
    ]
    .concat();
    let (_, json) = cost_of(&r, &lines);
    for (change, input) in [("\"sensor-timeout\"", 1 + 2), ("\"alarm-limits\"", 4 + 8)] {
        assert_eq!(input_of_change(&json, change), input, "{change}: {json}");
    }
}

#[test]
fn transcript_cost_counts_a_block_and_an_entry_on_2_requests_as_1_call() {
    let r = cost_repo(Some("fable"));
    let top = |more: &str| cost_usage(30, 100, 3000, 200, more);
    let block =
        |id: &str, a: &str| cost_line(None, None, id, "model-x", &top(""), &advisor_block(a));
    let entry = |id: &str| {
        cost_line(
            None,
            None,
            id,
            "model-x",
            &top(&exact_iterations("model-adv")),
            "",
        )
    };
    // Each block is on the request before its entry. The entry is the call:
    // the report counts 2 calls, and it charges no lower limit.
    let lines = [
        block("m1", "a1"),
        entry("m2"),
        block("m3", "a2"),
        entry("m4"),
    ]
    .concat();
    let (text, json) = cost_of(&r, &lines);
    assert_has(
        &text,
        &[
            " USD for 6 requests (list price",
            "  advisor: 2 calls, at least 0.016680 USD\n",
            "advisor class unassigned: 2 calls, at least 0.016680 USD\n",
        ],
    );
    assert_has(
        &json,
        &["\"advisor\":{\"calls\":2,\"usd_lower_limit\":0.01668}"],
    );
    // 2 blocks and 1 entry on other requests: 2 calls, and 1 lower limit. The
    // limit is the smaller context (510 tokens, at 10 USD for 1 million).
    let small = cost_line(
        None,
        None,
        "m3",
        "model-x",
        &cost_usage(10, 0, 500, 200, ""),
        &advisor_block("a2"),
    );
    let lines = [block("m1", "a1"), entry("m2"), small].concat();
    let (text, _) = cost_of(&r, &lines);
    assert_has(&text, &["  advisor: 2 calls, at least 0.013440 USD\n"]);
}

#[test]
fn transcript_cost_keeps_one_call_for_a_block_and_an_entry_on_one_request() {
    // Guard: the shape of docs/transcript.md. Each request has 1 block and 1
    // entry. The 4 requests of the report are 2 requests and 2 entries.
    let r = cost_repo(Some("fable"));
    let usage = cost_usage(30, 100, 3000, 200, &exact_iterations("model-adv"));
    let first = cost_line(None, None, "m1", "model-x", &usage, &advisor_block("a1"));
    let second = cost_line(None, None, "m2", "model-x", &usage, &advisor_block("a2"));
    let (text, _) = cost_of(&r, &format!("{first}{second}"));
    assert_has(
        &text,
        &[
            " USD for 4 requests (list price",
            "  advisor: 2 calls, at least 0.016680 USD\n",
        ],
    );
}

#[test]
fn transcript_cost_ties_a_session_by_the_follow_up_entry_of_a_record() {
    let r = tie_repo(&["change-x", "change-y"]);
    let session = |n: u32| COST_SESSION.replace("3f45", &format!("3f4{n}"));
    // The acceptor of `change-y` has the session 6. Its follow-up has the
    // session 7. The value of `agent` is `unknown` for each entry.
    r.write(
        "docs/intent/change-y/acceptance.toml",
        &tie_record("change-y", &session(6), Some(&session(7))),
    );
    let request = |n: u32, id: &str, input: u64, content: &str| {
        plain_request(None, id, input, content).replace(COST_SESSION, &session(n))
    };
    let prompt = |n: u32, id: &str| prompt_line(None, id).replace(COST_SESSION, &session(n));
    let lines = [
        // The session of the follow-up names no change. Each episode of it
        // is in the change of the record, as in a session of an acceptor.
        request(7, "a1", 1, ""),
        prompt(7, "p2"),
        request(7, "a2", 2, ""),
        request(6, "b1", 4, ""),
        prompt(6, "p3"),
        request(6, "b2", 8, ""),
        // A session that no record names.
        request(8, "c1", 16, ""),
        // A session that names `change-x` and has no record: the episode
        // after the name keeps that change.
        request(9, "d1", 32, &bash_block("t1", "spec-dna next change-x")),
        prompt(9, "p4"),
        request(9, "d2", 64, ""),
    ]
    .concat();
    let (_, json) = cost_of(&r, &lines);
    for (change, input) in [
        ("\"unassigned\"", 16),
        ("\"change-x\"", 32 + 64),
        ("\"change-y\"", 1 + 2 + 4 + 8),
    ] {
        assert_eq!(input_of_change(&json, change), input, "{change}: {json}");
    }
}

#[test]
fn transcript_cost_keeps_an_episode_with_no_name_in_the_change_before_it() {
    let r = tie_repo(&["sensor-timeout", "alarm-limits"]);
    r.write(
        "docs/intent/alarm-limits/acceptance.toml",
        &tie_record("alarm-limits", COST_SESSION, None),
    );
    let lines = [
        // Episode 1 names `sensor-timeout`. Episode 2 names no change, and a
        // checker starts in it. Both are in `sensor-timeout`, not in the
        // change of the record.
        at(prompt_line(None, "p1"), 1),
        at(
            plain_request(
                None,
                "m1",
                1,
                &bash_block("t1", "spec-dna next sensor-timeout"),
            ),
            2,
        ),
        at(prompt_line(None, "p2"), 10),
        at(plain_request(None, "m2", 2, ""), 11),
        at(
            plain_request(Some(("aaaa", Some("checker"))), "s1", 4, ""),
            12,
        ),
        // Episode 3 names `alarm-limits`, and its acceptor names no change.
        at(prompt_line(None, "p3"), 20),
        at(
            plain_request(
                None,
                "m3",
                8,
                &bash_block("t2", "spec-dna next alarm-limits"),
            ),
            21,
        ),
        at(prompt_line(Some("bbbb"), "q1"), 22),
        at(
            plain_request(Some(("bbbb", Some("acceptor"))), "s2", 16, ""),
            23,
        ),
    ]
    .concat();
    let (_, json) = cost_of(&r, &lines);
    for (change, input) in [
        ("\"sensor-timeout\"", 1 + 2 + 4),
        ("\"alarm-limits\"", 8 + 16),
    ] {
        assert_eq!(input_of_change(&json, change), input, "{change}: {json}");
    }
}

#[test]
fn transcript_cost_does_not_put_an_episode_with_no_time_before_the_first_change() {
    let r = tie_repo(&["feature-a"]);
    r.write(
        "docs/intent/feature-a/acceptance.toml",
        &tie_record("feature-a", COST_SESSION, None),
    );
    let no_time = |line: String| line.replace("\"timestamp\":\"2026-01-03T00:00:01.000Z\",", "");
    let lines = [
        // Work before the change.
        at(prompt_line(None, "p1"), 1),
        at(plain_request(None, "m1", 1, ""), 2),
        // The episode that names the change.
        at(prompt_line(None, "p2"), 10),
        at(
            plain_request(
                None,
                "m2",
                2,
                &bash_block("t1", "spec-dna new intent feature-a"),
            ),
            11,
        ),
        // An episode with no time: its place in the session is not known, so
        // it counts as the last one and is not before the first change. It
        // names no change, so it gets the change of the episode before it.
        no_time(prompt_line(None, "p3")),
        no_time(plain_request(None, "m3", 4, "")),
    ]
    .concat();
    let (_, json) = cost_of(&r, &lines);
    for (change, input) in [("\"unassigned\"", 1), ("\"feature-a\"", 2 + 4)] {
        assert_eq!(input_of_change(&json, change), input, "{change}: {json}");
    }
}

#[test]
fn transcript_cost_counts_an_episode_with_no_time_as_the_last_one_that_names_a_change() {
    let r = tie_repo(&["change-a"]);
    r.write(
        "docs/intent/change-a/acceptance.toml",
        &tie_record("change-a", COST_SESSION, None),
    );
    let no_time = |line: String| line.replace("\"timestamp\":\"2026-01-03T00:00:01.000Z\",", "");
    let lines = [
        // The work with a time names no change. The only name is in an episode
        // with no time, which counts as the last one. So the work before it is
        // `unassigned`, and the record does not tie it.
        at(prompt_line(None, "p1"), 1),
        at(plain_request(None, "m1", 1, ""), 2),
        no_time(prompt_line(None, "p2")),
        no_time(plain_request(
            None,
            "m2",
            2,
            &bash_block("t1", "spec-dna next change-a"),
        )),
    ]
    .concat();
    let (_, json) = cost_of(&r, &lines);
    for (change, input) in [("\"unassigned\"", 1), ("\"change-a\"", 2)] {
        assert_eq!(input_of_change(&json, change), input, "{change}: {json}");
    }
}

#[test]
fn transcript_cost_does_not_depend_on_the_order_of_the_lines_of_episodes_that_start_together() {
    let r = tie_repo(&["feature-a", "feature-b"]);
    r.write(
        "docs/intent/feature-b/acceptance.toml",
        &tie_record("feature-b", COST_SESSION, None),
    );
    let research = [
        at(prompt_line(None, "p1"), 1),
        at(plain_request(None, "m1", 1, ""), 2),
    ]
    .concat();
    // 2 subagents start at the same second. One names `feature-a`, and one
    // names no change. The unnamed one does not start before the first name,
    // so the record gives it `feature-b`.
    let unnamed = [
        at(prompt_line(Some("bbbb"), "q2"), 10),
        at(
            plain_request(Some(("bbbb", Some("checker"))), "s2", 2, ""),
            10,
        ),
    ]
    .concat();
    let named = [
        at(prompt_line(Some("aaaa"), "q1"), 10),
        at(
            plain_request(
                Some(("aaaa", Some("builder"))),
                "s1",
                4,
                &bash_block("t1", "spec-dna next feature-a"),
            ),
            10,
        ),
    ]
    .concat();
    let r_unnamed_first = cost_of(&r, &format!("{research}{unnamed}{named}")).1;
    let r_named_first = cost_of(&r, &format!("{research}{named}{unnamed}")).1;
    assert_eq!(r_unnamed_first, r_named_first);
    for (change, input) in [
        ("\"unassigned\"", 1),
        ("\"feature-a\"", 4),
        ("\"feature-b\"", 2),
    ] {
        let json = &r_named_first;
        assert_eq!(input_of_change(json, change), input, "{change}: {json}");
    }
}

/// The lines of a main episode: a prompt and one request, at the second `sec`.
/// With `sec` `None` the lines have no time.
fn main_episode(id: &str, sec: Option<u32>, input: u64, content: &str) -> String {
    let lines = format!(
        "{}{}",
        prompt_line(None, &format!("p-{id}")),
        plain_request(None, id, input, content)
    );
    match sec {
        Some(s) => lines.replace("00:00:01.000Z", &format!("00:00:{s:02}.000Z")),
        None => lines.replace("\"timestamp\":\"2026-01-03T00:00:01.000Z\",", ""),
    }
}

#[test]
fn transcript_cost_does_not_depend_on_the_order_of_main_episodes_that_start_together() {
    let r = tie_repo(&["feature-a", "feature-b"]);
    r.write(
        "docs/intent/feature-b/acceptance.toml",
        &tie_record("feature-b", COST_SESSION, None),
    );
    let name_a = bash_block("t1", "spec-dna next feature-a");
    // Both orders of the same 2 episodes, with a time and with none. The
    // episode that names a change comes first among episodes that start
    // together, so the other one stays in that change and not in the change
    // of the record.
    for sec in [Some(10), None] {
        let research = main_episode("m1", Some(2), 1, "");
        let unnamed = main_episode("m2", sec, 2, "");
        let named = main_episode("m3", sec, 4, &name_a);
        let one = cost_of(&r, &format!("{research}{unnamed}{named}")).1;
        let two = cost_of(&r, &format!("{research}{named}{unnamed}")).1;
        assert_eq!(one, two, "sec {sec:?}");
        for (change, input) in [("\"unassigned\"", 1), ("\"feature-a\"", 2 + 4)] {
            assert_eq!(
                input_of_change(&one, change),
                input,
                "{sec:?} {change}: {one}"
            );
        }
    }
}

#[test]
fn transcript_cost_does_not_depend_on_the_order_of_episodes_of_one_subagent_that_start_together() {
    let r = tie_repo(&["feature-a", "feature-b"]);
    r.write(
        "docs/intent/feature-b/acceptance.toml",
        &tie_record("feature-b", COST_SESSION, None),
    );
    let research = main_episode("m1", Some(2), 1, "");
    let episode = |id: &str, input: u64, content: &str| {
        [
            at(prompt_line(Some("aaaa"), &format!("q-{id}")), 10),
            at(
                plain_request(Some(("aaaa", Some("builder"))), id, input, content),
                10,
            ),
        ]
        .concat()
    };
    let unnamed = episode("s1", 2, "");
    let named = episode("s2", 4, &bash_block("t1", "spec-dna next feature-a"));
    let one = cost_of(&r, &format!("{research}{unnamed}{named}")).1;
    let two = cost_of(&r, &format!("{research}{named}{unnamed}")).1;
    assert_eq!(one, two);
    for (change, input) in [("\"unassigned\"", 1), ("\"feature-a\"", 2 + 4)] {
        assert_eq!(input_of_change(&one, change), input, "{change}: {one}");
    }
}

#[test]
fn transcript_cost_gives_a_subagent_the_same_parent_for_any_order_of_the_lines() {
    let r = tie_repo(&["feature-a", "feature-b"]);
    let first = main_episode(
        "m1",
        Some(10),
        1,
        &bash_block("t1", "spec-dna next feature-a"),
    );
    let second = main_episode(
        "m2",
        Some(10),
        2,
        &bash_block("t2", "spec-dna next feature-b"),
    );
    let sub = [
        at(prompt_line(Some("aaaa"), "q1"), 10),
        at(
            plain_request(Some(("aaaa", Some("checker"))), "s1", 4, ""),
            10,
        ),
    ]
    .concat();
    let one = cost_of(&r, &format!("{first}{second}{sub}")).1;
    let two = cost_of(&r, &format!("{second}{first}{sub}")).1;
    assert_eq!(one, two);
}

#[test]
fn transcript_cost_gives_a_resumed_subagent_the_change_that_its_parent_has_at_its_start() {
    let r = tie_repo(&["feature-a", "feature-b"]);
    r.write(
        "docs/intent/feature-b/acceptance.toml",
        &tie_record("feature-b", COST_SESSION, None),
    );
    let episode = |n: u32, sec: u32, input: u64| {
        [
            at(prompt_line(Some("aaaa"), &format!("q{n}")), sec),
            at(
                plain_request(Some(("aaaa", Some("checker"))), &format!("s{n}"), input, ""),
                sec + 1,
            ),
        ]
        .concat()
    };
    let lines = [
        main_episode("m1", Some(1), 1, ""),
        // The checker starts before the main agent names `feature-a`: its
        // first episode is before the first name.
        episode(1, 3, 4),
        main_episode(
            "m2",
            Some(5),
            2,
            &bash_block("t1", "spec-dna next feature-a"),
        ),
        // The checker is resumed after the name. Its second episode has the
        // change that the main agent has at its start, not the change of the
        // record.
        episode(2, 12, 8),
    ]
    .concat();
    let json = cost_of(&r, &lines).1;
    for (change, input) in [("\"unassigned\"", 1 + 4), ("\"feature-a\"", 2 + 8)] {
        assert_eq!(input_of_change(&json, change), input, "{change}: {json}");
    }
}

#[test]
fn transcript_cost_exit_codes_and_help() {
    let r = tie_repo(&["sensor-timeout"]);
    let dir = transcript_fixture("transcripts-cost");
    let run = |more: &[&str]| {
        let mut args = vec!["transcript", &dir];
        args.extend_from_slice(more);
        r.run(&args)
    };
    for option in [["--change", "sensor-timeout"], ["--prices", "prices.toml"]] {
        let (code, out, err) = run(&option);
        assert_eq!(code, 2, "{option:?}: {out}");
        assert!(err.contains("need `--cost`"), "{err}");
    }
    // The cost report has no list of expected documents.
    let (code, out, err) = run(&["--cost", "--expect", "adr/0001-x"]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(
        err.contains("`--expect` does not combine with `--cost`"),
        "{err}"
    );
    for slug in ["a/b", "../a", "", ".hidden", "a b", "a\nb"] {
        let (code, _, err) = run(&["--cost", "--change", slug]);
        assert_eq!(code, 2, "{slug:?}: {err}");
        assert!(err.contains("is not a name of a change"), "{err}");
    }
    r.write("bad.toml", "[model-x]\ninput = -1\n");
    r.write(
        "high.toml",
        "[model-x]\ninput = 1000001\noutput = 1\ncache-write-5m = 1\ncache-write-1h = 1\ncache-read = 1\n",
    );
    for (file, part) in [
        ("bad.toml", "`model-x."),
        (
            "high.toml",
            "`model-x.input` must be a number from 0 to 1000000",
        ),
        ("none.toml", "none.toml"),
    ] {
        let (code, _, err) = run(&["--cost", "--prices", file]);
        assert_eq!(code, 2, "{file}: {err}");
        assert!(err.contains(part), "{err}");
    }
    let (code, out, err) = run(&["--cost", "--change", "no-such-change"]);
    assert_eq!((code, out.as_str()), (5, ""), "{err}");
    assert!(err.contains("`no-such-change` names no change"), "{err}");
    // Without a configuration, a slug names no change.
    let bare = cost_repo(None);
    let args = ["transcript", &dir, "--cost", "--change", "sensor-timeout"];
    assert_eq!(bare.run(&args).0, 5);
    assert_eq!(run(&["--cost", "--change", "sensor-timeout"]).0, 0);
    let (code, help, _) = r.run(&["transcript", "--help"]);
    assert_eq!(code, 0);
    assert_has(
        &help,
        &[
            "--cost [--change <slug>] [--prices <file>]",
            "Exit codes: 2",
        ],
    );
}

/// A guard: the profile has no effect on the cost report.
#[test]
fn transcript_cost_is_the_same_in_lite_and_standard() {
    let dir = transcript_fixture("transcripts-cost");
    let outputs: Vec<(i32, String, String)> = ["lite", "standard"]
        .iter()
        .map(|profile| {
            let r = tie_repo(&["sensor-timeout"]);
            let config = r.read("spec-dna.toml");
            r.write(
                "spec-dna.toml",
                &config.replace(
                    "\n[harness]\n",
                    &format!("profile = \"{profile}\"\n\n[harness]\n"),
                ),
            );
            assert!(r.read("spec-dna.toml").contains(profile));
            r.run(&["transcript", &dir, "--cost", "--json"])
        })
        .collect();
    assert_eq!(outputs[0], outputs[1]);
    assert_has(&outputs[0].1, &["\"change\":\"sensor-timeout\""]);
    assert_has(&outputs[0].1, &["\"role\":\"advisor\""]);
}

/// A guard of the privacy rule: `unsafe-transcripts` holds secret text in each
/// field that the cost report reads (a model id, a role, a slug, a tool name,
/// a command, a path and an advisor entry).
#[test]
fn transcript_cost_prints_no_secret_text() {
    let dir = transcript_fixture("transcripts-unsafe");
    // The repository has a started change, so the report checks each slug, and
    // the branch and the paths of a session can tie it. 3 more sessions have
    // secret text in their branch and path: the branch names the change, the
    // path is in its `Files`, and no rule ties the third.
    let r = tie_repo(&[]);
    started_change(&r, "sensor-timeout", "routine", &["src/**"]);
    let secret_edit = |n: u32, branch: &str, path: &str| {
        format!(
            "{{\"sessionId\":\"5a1c9f0e-3b7d-4e2a-8c6f-0d9b1a2e3f4{n}\",\"cwd\":\"/work/SECRET-PATH-sk-cwd\",\"gitBranch\":\"{branch}\",\"isSidechain\":false,\"type\":\"assistant\",\"timestamp\":\"2026-01-01T00:00:1{n}.000Z\",\"message\":{{\"id\":\"SECRET-MESSAGE-sk-t{n}\",\"model\":\"claude-opus-5-5\",\"content\":[{{\"type\":\"tool_use\",\"id\":\"SECRET-CALL-sk-t{n}\",\"name\":\"Edit\",\"input\":{{\"file_path\":\"{path}\",\"old_string\":\"SECRET-OLD sk-old\"}}}}],\"usage\":{{\"input_tokens\":1,\"cache_creation_input_tokens\":0,\"cache_read_input_tokens\":0,\"output_tokens\":1}}}}}}\n"
        )
    };
    r.write(
        "ties/s.jsonl",
        &[
            secret_edit(
                6,
                "SECRET-BRANCH sk-branch/sensor-timeout",
                "/work/SECRET-PATH-sk-cwd/SECRET-DIR-sk/SECRET-FILE-sk.rs",
            ),
            secret_edit(
                7,
                "SECRET-BRANCH-sk-other",
                "/work/SECRET-PATH-sk-cwd/src/SECRET-FILE-sk.rs",
            ),
            secret_edit(
                8,
                "SECRET-BRANCH-sk-none",
                "/work/SECRET-PATH-sk-cwd/SECRET-OTHER-sk.rs",
            ),
        ]
        .concat(),
    );
    for more in [
        vec![],
        vec!["--json"],
        vec!["--change", "sensor-timeout"],
        vec!["--json", "--prices", "prices.toml"],
    ] {
        let mut args = vec!["transcript", &dir, "ties", "--cost"];
        args.extend(more);
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 0, "{err}");
        for text in [&out, &err] {
            for secret in ["SECRET", "sk-", "/work"] {
                assert!(!text.contains(secret), "{secret} in {text}");
            }
        }
        assert!(out.contains("<redacted>"), "{out}");
    }
    // The read report reads the branch and the paths too. It prints none.
    for more in [vec![], vec!["--json"]] {
        let mut args = vec!["transcript", "ties"];
        args.extend(more);
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 0, "{err}");
        for text in [&out, &err] {
            for secret in ["SECRET", "sk-", "/work"] {
                assert!(!text.contains(secret), "{secret} in {text}");
            }
        }
        assert!(out.contains("Edit"), "{out}");
    }
    let (_, text, _) = r.run(&["transcript", &dir, "ties", "--cost"]);
    assert_has(
        &text,
        &[
            "\nchange sensor-timeout: 2 sessions, ",
            "\nchange unassigned: 3 sessions, ",
            "  model <redacted>: ",
            "  role <redacted>: ",
            "unpriced: <redacted>\n",
        ],
    );
    let (_, json, _) = r.run(&["transcript", &dir, "ties", "--cost", "--json"]);
    assert_has(
        &json,
        &[
            "\"change\":\"sensor-timeout\"",
            "\"change\":\"unassigned\"",
            "\"role\":\"<redacted>\"",
            "\"unpriced\":[\"<redacted>\"]",
        ],
    );
}

#[test]
fn transcript_cost_takes_each_name_that_the_change_commands_take() {
    let r = tie_repo(&["Fix_Timeout"]);
    // A folder with no `intent.md`, `spec.md` or `plan.md` is no change.
    fs::create_dir_all(r.dir.join("docs/intent/empty-folder")).unwrap();
    let usage = cost_usage(1, 0, 0, 0, "");
    let call = bash_block(
        "t1",
        "spec-dna next empty-folder; spec-dna next Fix_Timeout",
    );
    r.write(
        "s.jsonl",
        &cost_line(None, None, "m1", "model-x", &usage, &call),
    );
    let run = |more: &[&str]| {
        let mut args = vec!["transcript", "s.jsonl", "--cost"];
        args.extend_from_slice(more);
        r.run(&args)
    };
    for more in [vec![], vec!["--change", "Fix_Timeout"]] {
        let (code, out, err) = run(&more);
        assert_eq!(code, 0, "{err}");
        assert_has(&out, &["\nchange Fix_Timeout: 1 sessions, "]);
    }
    assert_eq!(run(&["--change", "empty-folder"]).0, 5);
}

#[cfg(unix)]
#[test]
fn transcript_cost_reads_no_record_through_a_link() {
    let r = tie_repo(&["linked"]);
    r.write(
        "elsewhere.toml",
        &format!(
            "format = 2\nchange = \"linked\"\nscope = []\npaths = []\ntree = \"\"\nresult = \"accepted\"\nacknowledged-by = []\n\n[[acceptor]]\nroles = [\"acceptor\"]\nbrief = \"b\"\nsession = \"{COST_SESSION}\"\nagent = \"a\"\nresult = \"accepted\"\n"
        ),
    );
    std::os::unix::fs::symlink(
        r.dir.join("elsewhere.toml"),
        r.dir.join("docs/intent/linked/acceptance.toml"),
    )
    .unwrap();
    let usage = cost_usage(1, 0, 0, 0, "");
    let (text, _) = cost_of(&r, &cost_line(None, None, "m1", "model-x", &usage, ""));
    assert_has(&text, &["\nchange unassigned: 1 sessions, "]);
}

#[test]
fn transcript_cost_orders_the_episodes_of_an_agent_by_time() {
    let r = tie_repo(&["first-change"]);
    let usage = cost_usage(1, 0, 0, 0, "");
    let named = bash_block("t1", "spec-dna next first-change");
    // The command reads the file of the later episode first.
    r.write(
        "a.jsonl",
        &(at(prompt_line(None, "p2"), 10)
            + &at(cost_line(None, None, "m2", "model-x", &usage, ""), 11)),
    );
    r.write(
        "b.jsonl",
        &(at(prompt_line(None, "p1"), 1)
            + &at(cost_line(None, None, "m1", "model-x", &usage, &named), 2)),
    );
    let (code, out, err) = r.run(&["transcript", "a.jsonl", "b.jsonl", "--cost"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.matches("\nchange ").count(), 1, "{out}");
    assert_has(&out, &["\nchange first-change: 1 sessions, "]);
}

/// Reads the byte counts from the `init` summary line.
fn prefix_bytes(out: &str) -> usize {
    let line = out
        .lines()
        .find(|l| l.starts_with("per-request prefix: "))
        .unwrap();
    line["per-request prefix: ".len()..]
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

/// Runs `init` with the profile `profile` and no harness, so that the test sees the
/// adapter lines only.
fn init_profile_without_harness(r: &Repo, profile: &str) -> (i32, String, String) {
    let answers = PathBuf::from(format!("{}-answers-profile.toml", r.dir.display()));
    fs::write(
        &answers,
        format!("profile = \"{profile}\"\nharness = \"none\"\n"),
    )
    .unwrap();
    let out = r.run(&["init", "--answers", answers.to_str().unwrap()]);
    let _ = fs::remove_file(&answers);
    out
}

/// The number of bytes that the line `per-request prefix:` gives for `AGENTS.md`.
fn agents_md_bytes(out: &str) -> usize {
    let line = out
        .lines()
        .find(|l| l.starts_with("per-request prefix: "))
        .unwrap();
    line.strip_suffix(" bytes for AGENTS.md")
        .and_then(|l| l.rsplit(", ").next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("{line}"))
}

#[test]
fn init_on_an_existing_project_adds_one_line() {
    let r = Repo::empty();
    let own = "# Project rules\n\n- Run the tests before a commit.\n";
    r.write("CLAUDE.md", own);
    r.commit("existing project");
    let (code, out, err) = init_profile_without_harness(&r, "standard");
    assert_eq!(code, 0, "{err}");
    let claude = r.read("CLAUDE.md");
    let added = claude.strip_prefix(own).expect("the own text stays first");
    assert_eq!(added.trim_start().lines().count(), 1, "{claude}");
    assert!(!claude.contains('@'), "no import: {claude}");
    // The line has 400 bytes or fewer with its marker (D6).
    assert!(added.trim().len() <= 400, "{} bytes", added.trim().len());
    // Rule 9 of `agents-skills`: `standard` writes the line of `AGENTS.md` also
    // when `CLAUDE.md` exists. Claude Code reads `AGENTS.md` only when no
    // `CLAUDE.md` exists, so its bytes stay.
    assert!(
        r.dir.join("AGENTS.md").exists(),
        "`standard` writes AGENTS.md next to CLAUDE.md: {out}"
    );
    let agents = r.read("AGENTS.md");
    assert_eq!(agents.trim_end().lines().count(), 1, "{agents}");
    assert!(agents.contains("<!-- spec-dna v"), "{agents}");
    assert!(!agents.contains('@'), "no import: {agents}");
    assert!(agents.trim().len() <= 400, "{} bytes", agents.trim().len());
    assert!(out.contains("wrote AGENTS.md\n"), "{out}");
    // The line of 400 bytes or fewer, a line feed and the skill description.
    let bytes = prefix_bytes(&out);
    assert!(bytes <= 401 + 140, "{out}");
    // The output names the bytes of the new `AGENTS.md`.
    let agents_bytes = agents_md_bytes(&out);
    assert!(
        agents_bytes > 0 && agents_bytes <= 401,
        "the bytes of AGENTS.md: {out}"
    );
    let (code, out, _) = r.run(&["init", "--json"]);
    assert_eq!(code, 0);
    assert!(
        out.contains(&format!("\"prefix_bytes\":{{\"claude_code\":{bytes},")),
        "{out}"
    );
    assert!(
        out.contains(&format!("\"agents_md\":{agents_bytes}")),
        "{out}"
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");

    // An AGENTS.md without CLAUDE.md: the line goes into AGENTS.md, and
    // CLAUDE.md gets its own line, not an import.
    let r = Repo::empty();
    r.write("AGENTS.md", "# Agents\n");
    r.init_without_harness();
    assert_eq!(r.read("AGENTS.md").lines().count(), 3);
    assert_eq!(r.read("CLAUDE.md").lines().count(), 1);
    assert!(!r.read("CLAUDE.md").contains("@AGENTS.md"));
}

#[test]
fn guard_init_in_lite_on_an_existing_project_writes_no_agents_md() {
    // `lite` keeps the default of 0.8.2: with a `CLAUDE.md` and no `AGENTS.md`,
    // `init` writes no `AGENTS.md` (rule 9 of `agents-skills`).
    let r = Repo::empty();
    let own = "# Project rules\n\n- Run the tests before a commit.\n";
    r.write("CLAUDE.md", own);
    r.commit("existing project");
    let (code, out, err) = init_profile_without_harness(&r, "lite");
    assert_eq!(code, 0, "{err}");
    let claude = r.read("CLAUDE.md");
    let added = claude.strip_prefix(own).expect("the own text stays first");
    assert_eq!(added.trim_start().lines().count(), 1, "{claude}");
    assert!(!r.dir.join("AGENTS.md").exists(), "no new AGENTS.md: {out}");
    assert!(out.contains(", 0 bytes for AGENTS.md"), "{out}");
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn init_replaces_the_blocks_of_older_versions() {
    let r = Repo::empty();
    r.init_without_harness();
    let block = "<!-- spec-dna:begin agents v0.0.9 h:0000000000000000 -->\n## Specifications\n\nOld text.\n<!-- spec-dna:end agents -->\n";
    r.write("AGENTS.md", &format!("# Rules\n\n{block}"));
    r.write(
        "CLAUDE.md",
        "<!-- spec-dna:begin claude v0.0.9 h:0000000000000000 -->\n@AGENTS.md\n<!-- spec-dna:end claude -->\n",
    );
    r.commit("old adapters");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 1);
    assert!(out.contains("AGENTS.md:3: error SD502"), "{out}");
    assert!(out.contains("CLAUDE.md:1: error SD502"), "{out}");
    r.run(&["init"]);
    assert_eq!(r.read("AGENTS.md").lines().count(), 3);
    assert_eq!(
        r.read("CLAUDE.md"),
        "@AGENTS.md\n",
        "the import stays, because AGENTS.md has text of its own"
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");

    // An AGENTS.md with only the old block: CLAUDE.md gets the line.
    let r = Repo::empty();
    r.init_without_harness();
    r.write("AGENTS.md", block);
    r.write(
        "CLAUDE.md",
        "<!-- spec-dna:begin claude v0.0.9 h:0000000000000000 -->\n@AGENTS.md\n<!-- spec-dna:end claude -->\n",
    );
    r.run(&["init"]);
    assert_eq!(r.read("CLAUDE.md"), r.read("AGENTS.md"));
    assert_eq!(r.read("CLAUDE.md").lines().count(), 1);

    // A CLAUDE.md that imports AGENTS.md keeps no second copy of the line.
    let r = Repo::empty();
    r.init_without_harness();
    r.write(
        "CLAUDE.md",
        &format!("@AGENTS.md\n\n{}", r.read("CLAUDE.md")),
    );
    r.run(&["init"]);
    assert_eq!(r.read("CLAUDE.md"), "@AGENTS.md\n");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
}

const LOANS_PY: &str = "MAX_RENEWALS = 1\n\n\ndef renew_loan(loan):\n    return loan\n\n\ndef checkoutBook(member, book):\n    return (member, book)\n";

fn code_project() -> Repo {
    let r = Repo::empty();
    r.init_old_root();
    r.write("src/library/loans.py", LOANS_PY);
    r.write(
        "src/library/books.py",
        "def find_book(isbn):\n    return isbn\n",
    );
    r.write("src/library/fees.py", "def daily_fee():\n    return 1\n");
    r.write(
        "docs/loans.md",
        "# Loans\n\nThe loan module.\n\n## Renewals\n\n- **renew-limit**: The library SHALL allow at most `MAX_RENEWALS` renewals of a loan.\n\n## Checkout\n\n- **checkout**: When a member borrows a book, the library SHALL record the loan.\n\n## History\n\nOld notes.\n\n## Code\n\nSee `src/library/loans.py:4`.\n",
    );
    r.write(
        "docs/books.md",
        "# Books\n\n## Catalog\n\nThe catalog uses `find_book()`.\n\n## Lending\n\nA loan calls `checkoutBook()` from the books page.\n",
    );
    r.write(
        "docs/layout.md",
        "---\ntype: procedure\nstatus: active\n---\n# Layout\n\nAll library code is in src/library/.\n",
    );
    r.write(
        "docs/intent/idea/intent.md",
        "---\ntype: intent\nstatus: draft\n---\n# Idea\n\n## Intent\n\nRewrite [loans](../../../src/library/loans.py).\n",
    );
    r.commit("project");
    r
}

#[test]
fn context_serves_the_sections_that_cite_a_code_path() {
    let r = code_project();
    let (code, out, err) = r.run(&["context", "src/library/loans.py"]);
    assert_eq!(code, 0, "{err}");
    let order: Vec<&str> = out
        .lines()
        .filter(|l| l.starts_with("<!-- ") && l.contains(" h:"))
        .map(|l| l.split(' ').nth(1).unwrap())
        .collect();
    assert_eq!(
        order,
        [
            "loans#code",
            "loans#renewals",
            "books#lending",
            "loans#loans",
            "loans#checkout",
            "books#books",
            "layout#layout",
        ],
        "{out}"
    );
    assert!(out.contains("<!-- loans#code h:"), "{out}");
    assert!(out.contains(" cites -->"), "{out}");
    // The `intent` layer is `on-request`: `context` counts the intent in one
    // line and lists no file.
    assert!(!out.contains("intent/idea"), "{out}");
    assert!(
        out.contains("<!-- on-request, not served: intent 1;"),
        "an intent is only counted: {out}"
    );
    assert!(out.contains("- `loans#history`"), "{out}");
    assert!(
        out.contains("- `books#catalog`") && !out.contains("<!-- books#catalog h:"),
        "the other sections of a citing document are only listed: {out}"
    );
    // `--path` gives the same sections after an entry.
    let (_, out, _) = r.run(&["context", "books", "--path", "src/library/loans.py"]);
    assert!(out.contains("<!-- loans#code h:"), "{out}");
    // A file that no document cites gives a hint.
    r.write("src/other.py", "x = 1\n");
    r.commit("other");
    let (code, out, _) = r.run(&["context", "src/other.py"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("<!-- no document cites or applies to src/other.py;"),
        "{out}"
    );
}

#[test]
fn check_warns_when_a_change_removes_cited_code() {
    let r = code_project();
    let base = git(&r.dir, &["rev-parse", "HEAD"]).trim().to_string();
    // Rename a cited function, remove a cited constant, and move the module.
    r.write(
        "src/library/loans.py",
        &LOANS_PY
            .replace("MAX_RENEWALS = 1\n", "")
            .replace("renew_loan", "extend_loan")
            .replace("checkoutBook", "lend_book"),
    );
    git(
        &r.dir,
        &["mv", "src/library/fees.py", "src/library/fines.py"],
    );
    r.append("docs/loans.md", "\nFees: `src/library/fees.py`.\n");
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "drift is a warning: {out}");
    assert!(
        out.contains("docs/loans.md:7: warning SD607 cited-symbol-removed: `MAX_RENEWALS` was removed from `src/library/loans.py` in this change"),
        "{out}"
    );
    assert!(
        out.contains("docs/books.md:9: warning SD607 cited-symbol-removed: `checkoutBook` was removed from `src/library/loans.py`"),
        "{out}"
    );
    assert!(
        out.contains("warning SD606 cited-path-removed: `src/library/fees.py` was removed in this change (renamed to `src/library/fines.py`)"),
        "{out}"
    );
    assert!(!out.contains("renew_loan"), "not cited: {out}");
    // The documents are fixed in the same change: no warning.
    r.write(
        "docs/books.md",
        &r.read("docs/books.md")
            .replace("checkoutBook()", "lend_book()"),
    );
    r.write(
        "docs/loans.md",
        &r.read("docs/loans.md")
            .replace("`MAX_RENEWALS`", "one")
            .replace("fees.py", "fines.py"),
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0);
    assert!(!out.contains("SD60"), "{out}");
    // A cited identifier that still occurs in another file is not removed.
    r.write(
        "docs/books.md",
        &r.read("docs/books.md")
            .replace("lend_book()", "checkoutBook()"),
    );
    r.write("src/library/legacy.py", "def checkoutBook():\n    pass\n");
    r.commit("change");
    let (code, out, _) = r.run(&["check", "--base", &base]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD607"), "{out}");
    // CI-like mode against the base: the rename of the constant is drift.
    r.write(
        "docs/loans.md",
        &r.read("docs/loans.md")
            .replace("at most one", "at most `MAX_RENEWALS`"),
    );
    r.commit("cite again");
    let (code, out, _) = r.run(&["check", "--base", &base]);
    assert_eq!(code, 0);
    assert!(
        out.contains("warning SD607 cited-symbol-removed: `MAX_RENEWALS`"),
        "{out}"
    );
}

#[test]
fn drift_sees_the_working_tree_outside_the_roots() {
    // A plain `rm` or `mv` of a cited file outside the roots, without `git rm`.
    let r = code_project();
    fs::remove_file(r.dir.join("src/library/fees.py")).unwrap();
    r.append("docs/loans.md", "\nFees: `src/library/fees.py`.\n");
    let (_, out, _) = r.run(&["check"]);
    assert!(
        out.contains("warning SD606 cited-path-removed: `src/library/fees.py` was removed"),
        "{out}"
    );
    let r = code_project();
    fs::rename(
        r.dir.join("src/library/loans.py"),
        r.dir.join("src/library/lending.py"),
    )
    .unwrap();
    let (_, out, _) = r.run(&["check"]);
    assert!(
        out.contains("warning SD606 cited-path-removed: `src/library/loans.py`"),
        "{out}"
    );
    assert!(
        !out.contains("SD607"),
        "the identifiers are in the new file: {out}"
    );
    // `check` reads git, but it does not write the git index.
    let index = r.dir.join(".git/index");
    let before = fs::metadata(&index).unwrap().modified().unwrap();
    r.run(&["check"]);
    assert_eq!(fs::metadata(&index).unwrap().modified().unwrap(), before);
}

#[test]
fn drift_has_no_false_warnings() {
    let r = code_project();
    // A file name that still names one file after a move is not drift.
    r.write(
        "docs/books.md",
        &r.read("docs/books.md")
            .replace("uses `find_book()`.", "uses `find_book()` from `books.py`."),
    );
    r.commit("cite a file name");
    git(&r.dir, &["mv", "src/library/books.py", "src/books.py"]);
    let (_, out, _) = r.run(&["check"]);
    assert!(!out.contains("SD606"), "{out}");
    // The grep settings of the user's git config do not change the result.
    git(&r.dir, &["config", "grep.lineNumber", "true"]);
    git(&r.dir, &["config", "grep.column", "true"]);
    r.write("src/library/legacy.py", "def checkoutBook():\n    pass\n");
    r.commit("legacy copy");
    r.write(
        "src/library/loans.py",
        &LOANS_PY.replace("checkoutBook", "lend_book"),
    );
    let (_, out, _) = r.run(&["check"]);
    assert!(!out.contains("SD607"), "{out}");
    // A link whose text is the path gives only the link error.
    r.append(
        "docs/loans.md",
        "\nSee [src/library/fees.py](../src/library/fees.py).\n",
    );
    r.commit("link");
    git(&r.dir, &["rm", "-q", "src/library/fees.py"]);
    let (_, out, _) = r.run(&["check"]);
    assert!(out.contains("error SD102"), "{out}");
    assert!(!out.contains("SD606"), "{out}");
}

#[test]
fn context_keeps_applies_to_above_directory_mentions() {
    let r = code_project();
    for i in 0..12 {
        r.write(
            &format!("docs/area{i}.md"),
            &format!("# Area {i}\n\nAll code is under src/.\n\n## Rules\n\n- **rule-{i}**: The library SHALL keep area {i}.\n"),
        );
    }
    r.write(
        "docs/guides/style.md",
        "---\ntype: procedure\nstatus: active\napplies-to: [src/library/**]\n---\n# Style\n\nUse type hints.\n",
    );
    r.commit("more docs");
    let (_, out, _) = r.run(&["context", "src/library/loans.py"]);
    let served: Vec<&str> = out
        .lines()
        .filter(|l| l.starts_with("<!-- ") && l.contains(" h:"))
        .map(|l| l.split(' ').nth(1).unwrap())
        .collect();
    let style = served.iter().position(|s| *s == "guides/style#style");
    let area = served.iter().position(|s| s.starts_with("area"));
    assert!(style.is_some(), "{out}");
    assert!(area.is_none_or(|a| a > style.unwrap()), "{out}");
    assert!(
        served.iter().filter(|s| s.starts_with("area")).count() <= 5,
        "{out}"
    );
    // An untracked file is a valid target.
    r.write("src/library/new.py", "MAX_RENEWALS = 2\n");
    let (code, out, err) = r.run(&["context", "src/library/new.py"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("<!-- loans#renewals h:"), "{out}");
}

#[test]
fn moving_a_document_keeps_accepted_decisions_frozen() {
    let r = Repo::empty();
    r.init_old_root();
    r.write(
        "docs/loans.md",
        "# Loans\n\n- **daily-fine**: When a member returns a book late, the library SHALL charge a fine.\n",
    );
    r.write(
        "docs/decisions/fine.md",
        "---\ntype: decision\nstatus: accepted\n---\n# Fine\n\n## Decision Outcome\n\nA flat fine. See [daily-fine](../loans.md#daily-fine).\n",
    );
    r.commit("docs");
    let (code, out, err) = r.run(&["mv", "loans", "circulation/loans"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("moved document loans -> circulation/loans"),
        "{out}"
    );
    assert!(
        r.read("docs/decisions/fine.md")
            .contains("(../circulation/loans.md#daily-fine)"),
        "mv rewrites the link"
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(
        code, 0,
        "a rewritten link is not a change of the decision: {out}"
    );
    // A change of the text is still a change.
    r.write(
        "docs/decisions/fine.md",
        &r.read("docs/decisions/fine.md")
            .replace("A flat fine", "A capped fine"),
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1);
    assert!(out.contains("error SD405 decision-locked"), "{out}");
}

fn split_project() -> Repo {
    let r = Repo::empty();
    r.init_old_root();
    r.write(
        "docs/loans.md",
        "---\nstatus: active\n---\n# Loans\n\nThe loan rules. See [membership](#membership).\n\n## Membership\n\n- **member-registration**: When a person applies, the desk SHALL check an identity document.\n- **membership-kinds**: The library SHALL have two membership kinds.\n\n## Fines\n\nThe fine rules.\n\n- **daily-fine**: When a member returns a book late, the library SHALL charge 25 cents for each late day.\n\n### Fine cap\n\n- **fine-cap**: The library SHALL limit a fine to the replacement cost of the book.\n\n## Renewals\n\n- **renewal-limit**: The library SHALL allow 2 renewals of a loan.\n",
    );
    r.write(
        "docs/policy.md",
        "---\nstatus: active\n---\n# Policy\n\n## Scope\n\n- **scope**: The library SHALL apply this policy to all branches.\n",
    );
    r.write(
        "docs/decisions/fines.md",
        "---\ntype: decision\nstatus: accepted\n---\n# Fines\n\n## Decision Outcome\n\nA capped fine: [daily-fine](../loans.md#daily-fine), [cap](../loans.md#fine-cap).\n",
    );
    r.write(
        "docs/guide.md",
        "---\ntype: procedure\nstatus: active\n---\n# Desk guide\n\nCheck [the identity](loans.md#member-registration) and [the fines](loans.md#fines).\n",
    );
    r.commit("docs");
    r
}

#[test]
fn mv_splits_keys_into_a_new_spec() {
    let r = split_project();
    let (code, out, err) = r.run(&[
        "mv",
        "loans#member-registration",
        "loans#membership-kinds",
        "members",
    ]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(
        out.contains("moved 2 requirements to members (docs/members.md, new document)"),
        "{out}"
    );
    assert!(
        out.contains("preservation check: 6 requirement hashes unchanged, 6 ids resolve, 1 accepted decisions unchanged"),
        "{out}"
    );
    assert_eq!(
        r.read("docs/members.md"),
        "---\nstatus: active\n---\n# Members\n\n## Membership\n\n- **member-registration**: When a person applies, the desk SHALL check an identity document. <!-- aliases: loans#member-registration -->\n- **membership-kinds**: The library SHALL have two membership kinds. <!-- aliases: loans#membership-kinds -->\n"
    );
    let loans = r.read("docs/loans.md");
    assert!(
        !loans.contains("## Membership"),
        "the empty section goes: {loans}"
    );
    assert!(
        loans.contains("See [membership](#membership)."),
        "a link to a section that stays is kept: {loans}"
    );
    assert!(
        r.read("docs/guide.md")
            .contains("[the identity](members.md#member-registration)"),
        "links follow the key"
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    let (_, out, _) = r.run(&["show", "loans#membership-kinds"]);
    assert!(out.starts_with("<!-- members#membership-kinds h:"), "{out}");
}

#[test]
fn mv_moves_sections_and_rewrites_links_but_not_decision_text() {
    let r = split_project();
    let before = r.read("docs/decisions/fines.md");
    let (code, out, err) = r.run(&["mv", "loans#fines", "loans#renewals", "policy", "--json"]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(out.contains("\"kind\":\"split\""), "{out}");
    assert!(out.contains("\"requirements\":3,\"sections\":2"), "{out}");
    assert!(
        out.contains("\"preserved\":{\"hashes\":6,\"ids\":9,\"decisions\":1}"),
        "{out}"
    );
    let policy = r.read("docs/policy.md");
    assert!(
        policy.contains("## Fines\n\nThe fine rules.\n\n- **daily-fine**: When a member returns a book late, the library SHALL charge 25 cents for each late day. <!-- aliases: loans#daily-fine -->\n\n### Fine cap\n"),
        "{policy}"
    );
    assert!(
        policy.contains("## Renewals\n\n- **renewal-limit**:"),
        "{policy}"
    );
    assert!(
        r.read("docs/loans.md")
            .contains("## Fines\n\nThis section moved to [Policy](policy.md#fines).\n"),
        "{}",
        r.read("docs/loans.md")
    );
    let decision = r.read("docs/decisions/fines.md");
    assert_eq!(
        decision,
        before.replace("../loans.md#", "../policy.md#"),
        "only the link destinations change"
    );
    assert!(
        r.read("docs/guide.md")
            .contains("[the fines](policy.md#fines)")
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "no SD405, no broken link: {out}");
}

#[test]
fn mv_refuses_bad_splits_and_changes_nothing() {
    let r = split_project();
    let (code, _, err) = r.run(&["mv", "loans#daily-fine", "decisions/fines"]);
    assert_eq!(code, 2, "a decision has no requirements: {err}");
    let (code, _, err) = r.run(&["mv", "loans#loans", "x"]);
    assert_eq!(code, 2, "the title section: {err}");
    assert!(err.contains("to move the whole document"), "{err}");
    r.write(
        "docs/policy.md",
        &r.read("docs/policy.md")
            .replace("**scope**", "**daily-fine**"),
    );
    let (code, _, err) = r.run(&["mv", "loans#fines", "policy"]);
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains("the requirement key `daily-fine` two times"),
        "{err}"
    );
    let (code, _, err) = r.run(&["mv", "loans#nothing", "policy"]);
    assert_eq!(code, 5, "{err}");
    let status = git(&r.dir, &["status", "--porcelain"]);
    assert_eq!(status, " M docs/policy.md\n", "only the edit of the test");
}

#[test]
fn mv_keeps_the_hash_of_a_requirement_whose_link_it_rewrites() {
    // The links to a moved key are in requirements: the move rewrites them,
    // and the preservation check passes (defect D1 of 0.1.1).
    let r = split_project();
    r.write(
        "docs/policy.md",
        "---\nstatus: active\n---\n# Policy\n\n## Scope\n\n- **scope**: The library SHALL apply [the fine](loans.md#daily-fine) to all branches.\n",
    );
    r.append(
        "docs/loans.md",
        "- **renewal-fine**: The library SHALL charge [the daily fine](#daily-fine) for a late renewal.\n",
    );
    r.commit("links in requirements");
    let (code, out, err) = r.run(&["mv", "loans#daily-fine", "loans#fine-cap", "fines"]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(
        r.read("docs/policy.md")
            .contains("[the fine](fines.md#daily-fine)"),
        "{}",
        r.read("docs/policy.md")
    );
    assert!(
        r.read("docs/loans.md")
            .contains("[the daily fine](fines.md#daily-fine)")
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn mv_keeps_the_text_after_a_list_apart_from_the_moved_items() {
    // A paragraph follows the last requirement after a blank line, in the
    // source and in the destination. The moved items must not take it as a
    // lazy continuation line (the cause of defect D1 in a playground task).
    let r = Repo::empty();
    r.init_old_root();
    r.write(
        "docs/panel.md",
        "# Panel\n\n## Requirements\n\n- **panel-home**: The control panel SHALL list the beds.\n- **panel-units**: The control panel SHALL show two units.\n\nThe unit rules are in one place.\n\n## Display\n\nText.\n",
    );
    r.write(
        "docs/units.md",
        "# Units\n\n## Requirements\n\n- **units**: The system SHALL support two units.\n\nThe control panel has the same rule.\n\n## Notes\n\nText.\n",
    );
    r.commit("docs");
    let (code, out, err) = r.run(&["mv", "panel#panel-units", "units"]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(
        r.read("docs/units.md").contains(
            "- **units**: The system SHALL support two units.\n- **panel-units**: The control panel SHALL show two units. <!-- aliases: panel#panel-units -->\n\nThe control panel has the same rule.\n"
        ),
        "{}",
        r.read("docs/units.md")
    );
    assert!(
        r.read("docs/panel.md").contains(
            "- **panel-home**: The control panel SHALL list the beds.\n\nThe unit rules are in one place.\n"
        ),
        "{}",
        r.read("docs/panel.md")
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn mv_records_aliases_only_for_ids_of_the_base_tree() {
    // Keys that are new in the change get no alias (defect D4 of 0.1.1).
    let r = split_project();
    r.write(
        "docs/loans.md",
        &r.read("docs/loans.md").replace(
            "## Renewals\n",
            "## Holds\n\n- **hold-limit**: The library SHALL allow 3 holds for each member.\n- **hold-expiry**: The library SHALL release a hold after 7 days.\n\n## Renewals\n",
        ),
    );
    let (code, out, err) = r.run(&["mv", "loans#holds", "holds"]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(
        out.contains("no alias, because the keys are new in this change"),
        "{out}"
    );
    assert!(
        !r.read("docs/holds.md").contains("aliases"),
        "{}",
        r.read("docs/holds.md")
    );
    // A mix: one key of the base, one new key.
    r.write(
        "docs/loans.md",
        &r.read("docs/loans.md").replace(
            "- **renewal-limit**: The library SHALL allow 2 renewals of a loan.\n",
            "- **renewal-limit**: The library SHALL allow 2 renewals of a loan.\n- **renewal-notice**: The library SHALL send a notice before a loan ends.\n",
        ),
    );
    let (code, out, err) = r.run(&["mv", "loans#renewal-limit", "loans#renewal-notice", "holds"]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(
        out.contains("1 old ids stay as aliases; 1 keys are new in this change and get no alias"),
        "{out}"
    );
    let holds = r.read("docs/holds.md");
    assert!(
        holds.contains("renewals of a loan. <!-- aliases: loans#renewal-limit -->"),
        "{holds}"
    );
    assert!(
        holds.contains("before a loan ends.\n") && !holds.contains("loans#renewal-notice"),
        "{holds}"
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    let (code, out, _) = r.run(&["show", "loans#renewal-limit"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn install_source_goes_into_the_pin_message() {
    let r = Repo::empty();
    r.run(&["init"]);
    let cfg = r.read("spec-dna.toml");
    assert!(
        cfg.contains("# install-source = "),
        "init documents the key: {cfg}"
    );
    r.write(
        "spec-dna.toml",
        &format!(
            "install-source = \"file:///srv/git/spec-dna\"\n{}",
            cfg.replace(
                &format!("spec-dna = \"{}\"", env!("CARGO_PKG_VERSION")),
                "spec-dna = \"9.9.9\""
            )
        ),
    );
    let (code, _, err) = r.run(&["check"]);
    assert_eq!(code, 3, "{err}");
    assert!(
        err.contains(
            "cargo install --locked --force --git file:///srv/git/spec-dna --tag v9.9.9 spec-dna"
        ),
        "{err}"
    );
}

#[test]
fn drift_severity_follows_the_root() {
    for (severity, code, expect) in [("error", 1, Some("error SD607")), ("off", 0, None)] {
        let r = code_project();
        r.append(
            "spec-dna.toml",
            &format!("drift-severity = \"{severity}\"\n"),
        );
        r.commit("severity");
        r.write(
            "src/library/loans.py",
            &LOANS_PY.replace("MAX_RENEWALS = 1\n", ""),
        );
        let (c, out, _) = r.run(&["check"]);
        assert_eq!(c, code, "{severity}: {out}");
        match expect {
            Some(e) => assert!(out.contains(e), "{out}"),
            None => assert!(!out.contains("SD607"), "{out}"),
        }
    }
}

#[test]
fn an_amendment_that_names_the_new_code_clears_drift_of_a_decision() {
    // The frozen text of an accepted decision cites code that the change
    // moves and renames. The amendment is the only valid fix (defect D3 of
    // 0.1.1).
    let r = code_project();
    let adr = "docs/decisions/lending.md";
    r.write(
        adr,
        "---\ntype: decision\nstatus: accepted\n---\n# Lending\n\n## Decision Outcome\n\nThe loan code is in `src/library/loans.py`, and `checkoutBook()` records a loan.\n",
    );
    r.commit("decision");
    let base = git(&r.dir, &["rev-parse", "HEAD"]).trim().to_string();
    git(
        &r.dir,
        &["mv", "src/library/loans.py", "src/library/lending.py"],
    );
    r.write(
        "src/library/lending.py",
        &LOANS_PY
            .replace("checkoutBook", "lend_book")
            .replace("return loan", "return (loan)"),
    );
    r.write(
        "docs/intent/idea/intent.md",
        &r.read("docs/intent/idea/intent.md")
            .replace("loans.py", "lending.py"),
    );
    let warned = |out: &str| {
        out.lines()
            .filter(|l| l.starts_with(adr) && l.contains("SD60"))
            .count()
    };
    let (_, out, _) = r.run(&["check"]);
    assert_eq!(warned(&out), 2, "SD606 and SD607 on the frozen text: {out}");
    // An amendment that names no new code does not clear the drift.
    let frozen = r.read(adr);
    r.write(
        adr,
        &format!("{frozen}\n## Amendments\n\n- The loan code moved.\n"),
    );
    let (_, out, _) = r.run(&["check"]);
    assert_eq!(warned(&out), 2, "{out}");
    // An amendment that names the new path and the new identifier clears it.
    r.write(
        adr,
        &format!("{frozen}\n## Amendments\n\n- The loan code moved to `src/library/lending.py`; `lend_book()` records a loan.\n"),
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(warned(&out), 0, "{out}");
    assert!(!out.contains("SD405"), "the frozen text is the same: {out}");
    // The documents that are not frozen still warn.
    assert!(out.contains("docs/books.md:9: warning SD607"), "{out}");
    // The same in CI mode, against the base.
    r.commit("amend");
    let (code, out, _) = r.run(&["check", "--base", &base]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(warned(&out), 0, "{out}");
    // A citation of removed code in the amendment itself still warns.
    r.write(
        adr,
        &format!("{}- See also `src/library/fees_old.py`.\n", r.read(adr)),
    );
    git(
        &r.dir,
        &["mv", "src/library/fees.py", "src/library/fees_old.py"],
    );
    r.commit("fees");
    git(&r.dir, &["rm", "-q", "src/library/fees_old.py"]);
    let (_, out, _) = r.run(&["check"]);
    assert!(
        out.contains("warning SD606 cited-path-removed: `src/library/fees_old.py`"),
        "{out}"
    );
}

#[test]
fn check_lists_errors_and_drift_before_the_prose_lint() {
    // Many lint warnings must not hide an error or a drift warning (defect
    // D5 of 0.1.1).
    let r = code_project();
    let mut rules = String::from("# Imported\n\n");
    for i in 1..=12 {
        rules.push_str(&format!(
            "- **rule-{i}**: The valve of bed {i} SHALL be closed by the controller.\n"
        ));
    }
    rules.push_str("\nSee [the terms](terms.md).\n");
    r.write("docs/imported.md", &rules);
    r.write(
        "spec-dna.toml",
        &format!("{}\n[rules]\nlint = \"warning\"\n", r.read("spec-dna.toml")),
    );
    // A configuration change is a change of its own (SD503).
    git(&r.dir, &["add", "spec-dna.toml"]);
    git(&r.dir, &["commit", "-q", "-m", "lint on"]);
    r.write(
        "src/library/loans.py",
        &LOANS_PY.replace("MAX_RENEWALS = 1\n", ""),
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 6, "{out}");
    assert!(lines[0].contains("error SD102"), "{out}");
    assert!(lines[1].contains("warning SD607"), "{out}");
    assert_eq!(
        lines[2],
        "warning SD805 passive-voice: 12 in docs/imported.md (`check --lint` lists them)"
    );
    // The fix of each listed code follows, once.
    assert!(
        lines[3].starts_with("SD102 fix: Fix the link target."),
        "{out}"
    );
    assert!(lines[4].starts_with("SD607 fix: "), "{out}");
    assert!(lines[5].starts_with("spec-dna check: "), "{out}");
    assert!(
        lines[5].contains("13 new warnings"),
        "the count is the same: {out}"
    );
    let (_, out, _) = r.run(&["check", "--lint"]);
    assert_eq!(
        out.matches("warning SD805 passive-voice: `rule-").count(),
        12,
        "{out}"
    );
    let (_, json, _) = r.run(&["check", "--json"]);
    assert_eq!(json.matches("\"code\":\"SD805\"").count(), 12, "{json}");
}

#[test]
fn a_bold_slug_without_a_colon_warns() {
    let r = Repo::empty();
    r.init_old_root();
    r.write(
        "docs/rules.md",
        "# Rules\n\n- **member-registration** [1.1]: When a person applies, the desk SHALL check an identity document.\n- **note** this item is prose.\n",
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "a warning: {out}");
    assert!(
        out.contains(
            "docs/rules.md:3: warning SD807 requirement-colon-missing: `**member-registration**`"
        ),
        "{out}"
    );
    assert!(!out.contains("`**note**`"), "{out}");
}

/// A repository with one mixed root `docs` and the given profile line.
fn profile_repo(profile: &str) -> Repo {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        &format!(
            "spec-dna = \"0.1.0\"\n{profile}\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"active\"\n"
        ),
    );
    r.write(
        "docs/loans.md",
        "# Loans\n\n## Requirements\n\n- **loan-period**: When a member borrows a book, the library SHALL set the due date 14 days later.\n- **renew-limit**: The library SHALL allow at most 1 renewal. <!-- verified-by: tests/renew.py -->\n- **fines**: the fine is collected daily.\n",
    );
    r.write("tests/renew.py", "def test_renew():\n    pass\n");
    r.write(
        "tests/test_loans.py",
        "# covers: loans#loan-period\ndef test_period():\n    pass\n",
    );
    r.commit("start");
    r
}

#[test]
fn profiles_set_the_severity_of_each_rule_group() {
    // standard (the default): a broken link is an error, a requirement
    // without evidence is a warning, and there is no lint.
    let r = profile_repo("");
    r.append("docs/loans.md", "\nSee [the terms](terms.md).\n");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("error SD102"), "{out}");
    assert!(
        out.contains("docs/loans.md:7: warning SD608 requirement-unverified: `loans#fines` is active but no test covers it"),
        "{out}"
    );
    assert!(
        !out.contains("SD608 requirement-unverified: `loans#loan-period`"),
        "{out}"
    );
    assert!(!out.contains("`loans#renew-limit` is active"), "{out}");
    assert!(!out.contains("SD80"), "{out}");

    // lite: the broken link is a warning. Evidence and lint are off.
    let r = profile_repo("profile = \"lite\"");
    r.append("docs/loans.md", "\nSee [the terms](terms.md).\n");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("warning SD102"), "{out}");
    assert!(!out.contains("SD608"), "{out}");

    // strict: a requirement without evidence is an error, and the lint gives
    // warnings. A rule of a root or of the project has priority over the profile.
    let r = profile_repo("profile = \"strict\"");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("error SD608"), "{out}");
    assert!(
        out.contains("warning SD801 requirement-keyword: 1 in"),
        "{out}"
    );
    let r = profile_repo("profile = \"strict\"\n[rules]\nevidence = \"warning\"\nlint = \"off\"");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("warning SD608"), "{out}");
    assert!(!out.contains("SD801"), "{out}");
}

#[test]
fn evidence_resolves_covers_tags_and_verified_by() {
    let r = profile_repo("");
    // A tag in any comment syntax, and a tag that names no requirement.
    r.write(
        "tests/fines.test.ts",
        "/* covers: loans#fines */\ntest('x', () => {}) // covers: loans#fine, loans#loan-period\n",
    );
    r.write(
        "src/app.py",
        "# covers: loans#nothing (not a test file, so not a tag)\n",
    );
    r.append(
        "docs/loans.md",
        "- **holds**: The library SHALL keep a hold for 3 days. <!-- verified-by: tests/holds.py -->\n",
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("tests/fines.test.ts:2: error SD105 covers-unresolved: `covers:` tag: `loans` has no requirement `fine`"),
        "{out}"
    );
    assert!(
        out.contains("docs/loans.md:8: error SD103 evidence-missing: `holds`: `verified-by` path `tests/holds.py` is not in the git tree"),
        "{out}"
    );
    assert!(!out.contains("SD608"), "{out}");
    assert!(!out.contains("src/app.py"), "{out}");
    // `show` lists the evidence of a requirement and of a document.
    let (code, out, _) = r.run(&["show", "loans#loan-period"]);
    assert_eq!(code, 0);
    assert!(
        out.contains(
            "<!-- evidence -->\n- loans#loan-period: tests/fines.test.ts:2 [test x], tests/test_loans.py:1 [test test_period]"
        ),
        "{out}"
    );
    let (_, out, _) = r.run(&["show", "loans"]);
    assert!(
        out.contains("- loans#renew-limit: tests/renew.py\n"),
        "{out}"
    );
    assert!(
        out.contains("- loans#fines: tests/fines.test.ts:1 [test x]\n"),
        "{out}"
    );
    // The evidence check is base-relative: an old requirement without
    // evidence is not new.
    r.write("tests/fines.test.ts", "test('x', () => {})\n");
    r.write("tests/holds.py", "def test_holds():\n    pass\n");
    r.commit("tests");
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(
        out.contains("warning SD608 requirement-unverified: `loans#fines`"),
        "{out}"
    );
    // A moved requirement keeps its tag through the alias.
    let (code, out, _) = r.run(&["mv", "loans#loan-period", "periods"]);
    assert_eq!(code, 0, "{out}");
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD105"), "{out}");
}

/// `profile_repo` with a partial tag on `loans#fines`, which has no other
/// evidence.
fn partial_repo(tag: &str) -> Repo {
    let r = profile_repo("");
    r.write(
        "tests/test_fines.py",
        &format!("{tag}\ndef test_fines():\n    pass\n"),
    );
    r.commit("partial");
    r
}

/// `profile_repo` with 3 more test files: a tag above no test, a tag above a
/// group and a partial tag.
fn tagged_repo() -> Repo {
    let r = profile_repo("");
    r.write("tests/test_import.py", "# covers: loans#fines\nimport os\n");
    r.write(
        "tests/valves.test.js",
        "// covers: loans#renew-limit\ndescribe('Loans', () => {\n  it('renews', () => {});\n});\n",
    );
    r.write(
        "tests/test_part.py",
        "# covers: partial loans#loan-period\ndef test_part():\n    pass\n",
    );
    r.commit("tags");
    r
}

#[test]
fn show_gives_the_test_under_each_full_tag_and_its_reason_when_it_has_none() {
    let r = tagged_repo();
    // A full tag: the test under it. A partial tag gets no bracket.
    let (code, out, _) = r.run(&["show", "loans#loan-period"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("- loans#loan-period: tests/test_loans.py:1 [test test_period]; partial: tests/test_part.py:1\n"),
        "{out}"
    );
    // A tag above no test, and a tag above a group, show the reason. The
    // `verified-by` source gets no bracket.
    let (code, out, _) = r.run(&["show", "loans#fines"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("- loans#fines: tests/test_import.py:1 [no test: no-test]\n"),
        "{out}"
    );
    let (code, out, _) = r.run(&["show", "loans#renew-limit"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains(
            "- loans#renew-limit: tests/renew.py, tests/valves.test.js:1 [no test: group]\n"
        ),
        "{out}"
    );
    // The whole document lists one line for each requirement.
    let (code, out, _) = r.run(&["show", "loans"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("[test test_period]"), "{out}");
    assert!(out.contains("[no test: no-test]"), "{out}");
}

#[test]
fn show_json_gives_the_field_binds_with_the_result_not_read() {
    let r = tagged_repo();
    let (code, out, _) = r.run(&["show", "loans#loan-period", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains(r#""evidence":[{"key":"loan-period","sources":["tests/test_loans.py:1"],"partial":["tests/test_part.py:1"],"binds":[{"tag":"tests/test_loans.py:1","test":"test_period","by":"definition","case":null,"cases":0,"fit":null,"shared":false,"result":"not-read","reason":null}]}]"#),
        "{out}"
    );
    let (code, out, _) = r.run(&["show", "loans#fines", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains(r#""binds":[{"tag":"tests/test_import.py:1","test":null,"by":"definition","case":null,"cases":0,"fit":null,"shared":false,"result":"not-read","reason":"no-test"}]"#),
        "{out}"
    );
    // A requirement with no full tag has an empty field.
    let (code, out, _) = r.run(&["show", "loans#renew-limit", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(r#""binds":[{"tag":"tests/valves.test.js:1","test":null,"by":"definition","case":null,"cases":0,"fit":null,"shared":false,"result":"not-read","reason":"group"}]"#), "{out}");
    // `case:` names the test.
    r.write(
        "tests/test_named.py",
        "# covers: loans#fines case:\"Fines are charged\"\nVALUE = 1\n",
    );
    r.commit("named");
    let (code, out, _) = r.run(&["show", "loans#fines", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains(r#"{"tag":"tests/test_named.py:1","test":"Fines are charged","by":"case","case":null,"cases":0,"fit":null,"shared":false,"result":"not-read","reason":null}"#),
        "{out}"
    );
}

/// `tagged_repo` with the key `[evidence] reports`, a Jest file whose tag binds
/// by name, and a stamped report: `test_period` passed, and `Loans renews`
/// (jest-junit with its defaults) passed.
fn reports_repo() -> Repo {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[evidence]\nreports = [\"reports/*\"]\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"active\"\n",
    );
    r.write(".gitignore", "reports/\n");
    r.write(
        "docs/loans.md",
        "# Loans\n\n## Requirements\n\n- **loan-period**: When a member borrows a book, the library SHALL set the due date 14 days later.\n- **renew-limit**: The library SHALL allow at most 1 renewal.\n- **fines**: the fine is collected daily.\n",
    );
    r.write(
        "tests/test_loans.py",
        "# covers: loans#loan-period\ndef test_period():\n    pass\n",
    );
    r.write("tests/test_import.py", "# covers: loans#fines\nimport os\n");
    r.write(
        "tests/loans.test.js",
        "describe('Loans', () => {\n  // covers: loans#renew-limit\n  it('renews', () => {});\n});\n",
    );
    r.commit("start");
    r.write(
        "reports/junit.xml",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites><testsuite name=\"s\" tests=\"2\"><testcase classname=\"tests.test_loans\" name=\"test_period\"/><testcase classname=\"Loans renews\" name=\"Loans renews\"/></testsuite></testsuites>",
    );
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    r
}

#[test]
fn show_with_reports_gives_the_result_of_each_full_tag() {
    let r = reports_repo();
    let (code, out, err) = r.run(&["show", "loans", "--reports"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("- loans#loan-period: tests/test_loans.py:1 [passed test_period]\n"),
        "{out}"
    );
    assert!(
        out.contains("- loans#renew-limit: tests/loans.test.js:2 [passed Loans renews, by name]\n"),
        "{out}"
    );
    assert!(
        out.contains("- loans#fines: tests/test_import.py:1 [unbound: no-test]\n"),
        "{out}"
    );
    // Without the option, `show` reads no report.
    let (code, out, _) = r.run(&["show", "loans"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("- loans#loan-period: tests/test_loans.py:1 [test test_period]\n"),
        "{out}"
    );
    assert!(
        out.contains("- loans#renew-limit: tests/loans.test.js:2 [test renews]\n"),
        "{out}"
    );
    // A skipped case, and a test that no case names.
    r.write(
        "reports/junit.xml",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites><testsuite name=\"s\" tests=\"2\"><testcase classname=\"tests.test_loans\" name=\"test_period\"><skipped/></testcase><testcase classname=\"tests.test_loans\" name=\"test_other\"/></testsuite></testsuites>",
    );
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    let (_, out, _) = r.run(&["show", "loans", "--reports"]);
    assert!(
        out.contains("- loans#loan-period: tests/test_loans.py:1 [skipped test_period]\n"),
        "{out}"
    );
    assert!(
        out.contains("- loans#renew-limit: tests/loans.test.js:2 [unbound: no-case]\n"),
        "{out}"
    );
    // No fresh report: the reason is `no-report`.
    r.write("src/new.py", "x = 1\n");
    r.commit("code");
    let (code, out, _) = r.run(&["show", "loans#loan-period", "--reports"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("- loans#loan-period: tests/test_loans.py:1 [unbound: no-report]\n"),
        "{out}"
    );
}

#[test]
fn show_reports_with_no_key_changes_nothing_and_with_conventions_is_a_usage_error() {
    let r = tagged_repo();
    let (code, with, _) = r.run(&["show", "loans", "--reports"]);
    assert_eq!(code, 0, "{with}");
    let (_, without, _) = r.run(&["show", "loans"]);
    assert_eq!(with, without);
    let (code, _, err) = r.run(&["show", "--conventions", "requirements", "--reports"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("--reports"), "{err}");
    assert!(err.contains("--conventions"), "{err}");
    // The other commands still refuse the option.
    let (code, _, err) = r.run(&["context", "loans", "--reports"]);
    assert_eq!(code, 2, "{err}");
}

#[test]
fn check_reports_json_gives_the_field_binds_after_approvals() {
    let r = reports_repo();
    let (code, out, err) = r.run(&["check", "--reports", "--json", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(r#""approvals":[],"binds":[{"requirement":"loans#renew-limit","tag":"tests/loans.test.js:2","#), "{out}");
    golden("check-binds.json", &without_counters(&out));
    // Without the option, or with no key, the field is not there.
    let (_, out, _) = r.run(&["check", "--json", "--all"]);
    assert!(!out.contains("\"binds\""), "{out}");
    let r = tagged_repo();
    let (_, out, _) = r.run(&["check", "--reports", "--json", "--all"]);
    assert!(!out.contains("\"binds\""), "{out}");
}

#[test]
fn show_reports_json_matches_golden() {
    let r = reports_repo();
    let (code, out, err) = r.run(&["show", "loans", "--reports", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    golden("show-binds.json", &out);
}

#[test]
fn a_partial_tag_alone_gives_sd608_that_names_it() {
    let r = partial_repo("# covers: partial loans#fines");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "a warning: {out}");
    assert!(
        out.contains("docs/loans.md:7: warning SD608 requirement-unverified: `loans#fines` is active, and only a partial `covers:` tag names it (tests/test_fines.py:1); add a test that covers all of it, or a `verified-by`"),
        "{out}"
    );
    assert!(
        out.contains("A `covers: partial` tag alone is not evidence."),
        "{out}"
    );
    // The tag of another requirement stays full evidence.
    assert!(!out.contains("`loans#loan-period` is active"), "{out}");
}

#[test]
fn a_partial_tag_that_names_no_requirement_gives_sd105() {
    let r = partial_repo("# covers: partial loans#fine, loans#fines");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("tests/test_fines.py:1: error SD105 covers-unresolved: `covers:` tag: `loans` has no requirement `fine`"),
        "{out}"
    );
    // The word `partial` applies to each id of the tag.
    assert_eq!(out.matches("error SD105").count(), 1, "{out}");
}

#[test]
fn a_full_tag_beside_a_partial_tag_is_evidence() {
    let r = partial_repo("# covers: partial loans#fines");
    r.write("tests/test_all.py", "# covers: loans#fines\n");
    r.commit("full");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD608"), "{out}");
    let (_, out, _) = r.run(&["show", "loans#fines"]);
    assert!(
        out.contains("- loans#fines: tests/test_all.py:1 [no test: no-test]\n")
            || out.contains("- loans#fines: tests/test_all.py:1 [no test: no-test];"),
        "{out}"
    );
}

#[test]
fn a_word_partial_after_the_ids_keeps_the_tag_full() {
    let r = partial_repo("# covers: loans#fines partial");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD608"), "{out}");
}

#[test]
fn show_gives_the_field_partial_apart_from_the_sources() {
    let r = partial_repo("# covers: partial loans#fines");
    r.write("tests/test_p.py", "# covers: partial loans#loan-period\n");
    r.commit("more");
    let (code, out, _) = r.run(&["show", "loans#fines"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("<!-- evidence -->\n- loans#fines: none; partial: tests/test_fines.py:1"),
        "{out}"
    );
    let (_, out, _) = r.run(&["show", "loans#loan-period"]);
    assert!(
        out.contains("- loans#loan-period: tests/test_loans.py:1 [test test_period]; partial: tests/test_p.py:1"),
        "{out}"
    );
    let (_, out, _) = r.run(&["show", "loans#fines", "--json"]);
    assert!(
        out.contains("\"evidence\":[{\"key\":\"fines\",\"sources\":[],\"partial\":[\"tests/test_fines.py:1\"],\"binds\":[]}]"),
        "{out}"
    );
    // The field is always there, also with no partial tag.
    let (_, out, _) = r.run(&["show", "loans#renew-limit", "--json"]);
    assert!(
        out.contains("\"sources\":[\"tests/renew.py\"],\"partial\":[],\"binds\":[]"),
        "{out}"
    );
}

#[test]
fn knowledge_types_have_templates_sections_and_context_rules() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\nrequired-sections = { procedure = [\"Steps\"] }\n[[roots]]\npath = \"docs/decisions\"\ntype = \"decision\"\n",
    );
    r.write("src/dosing/dose.py", "def add_fertilizer():\n    pass\n");
    r.write(
        "docs/dosing.md",
        "# Dosing\n\n## Requirements\n\n- **dose**: The controller SHALL add fertilizer once a day. See `src/dosing/dose.py`.\n",
    );
    r.commit("start");
    // `new` writes each type into the right root, from its template.
    for (ty, id, path) in [
        ("rule", "water", "docs/rules/water.md"),
        ("procedure", "restart", "docs/procedures/restart.md"),
        ("incident", "flooded-bed", "docs/incidents/flooded-bed.md"),
        ("research", "pumps", "docs/research/pumps.md"),
        ("decision", "pump-choice", "docs/decisions/pump-choice.md"),
    ] {
        let (code, out, err) = r.run(&["new", ty, id]);
        assert_eq!(code, 0, "{out}{err}");
        assert!(
            out.starts_with(&format!("wrote {path} ({ty} template)")),
            "{out}"
        );
    }
    let (code, _, err) = r.run(&["new", "decision", "x", "--root", "docs"]);
    assert_eq!(code, 2, "{err}");
    let (code, _, err) = r.run(&["new", "rule", "water"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("exists"), "{err}");
    let inv = r.read("docs/rules/water.md");
    assert!(
        inv.starts_with("---\nstatus: draft\napplies-to: [\"**\"]\n---\n# Water\n\n## Rules\n"),
        "{inv}"
    );
    // The placeholders of a template stay errors until an author fills them.
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("docs/incidents/flooded-bed.md"), "{out}");
    // Fill the documents.
    r.write(
        "docs/rules/water.md",
        "---\ntype: rule\nstatus: active\napplies-to: [\"src/dosing/**\"]\n---\n# Water\n\n## Rules\n\n- **metric-units**: The system SHALL store volumes in liters.\n",
    );
    r.write(
        "docs/procedures/restart.md",
        "---\ntype: procedure\nstatus: active\n---\n# Restart\n\n## When to use\n\nThe queue stops.\n",
    );
    r.write(
        "docs/incidents/flooded-bed.md",
        "---\ntype: incident\n---\n# Flooded bed\n\n## Summary\n\nWater ran over one bed.\n\n## Root cause\n\nA valve without a timeout.\n",
    );
    r.write(
        "docs/research/pumps.md",
        "---\ntype: research\n---\n# Pump research\n\nThe notes cite `src/dosing/dose.py` many times.\n",
    );
    r.write(
        "docs/decisions/pump-choice.md",
        "---\nstatus: accepted\n---\n# Pump choice\n\n## Decision Outcome\n\nOne pump.\n",
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("docs/procedures/restart.md:1: error SD305 section-missing: type `procedure` needs a section headed `Steps`"),
        "{out}"
    );
    assert!(
        out.contains("docs/incidents/flooded-bed.md:1: warning SD609 incident-unlinked"),
        "{out}"
    );
    r.append(
        "docs/procedures/restart.md",
        "\n## Steps\n\n1. Restart the worker.\n",
    );
    r.append(
        "docs/incidents/flooded-bed.md",
        "\n## Links\n\n- [[dosing#dose]], [[pump-choice]], [[procedures/restart]]\n",
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD609"), "{out}");
    // `context` serves the matching rule first, and
    // never serves the research document or the incident.
    let (code, out, _) = r.run(&["context", "src/dosing/dose.py"]);
    assert_eq!(code, 0, "{out}");
    let first = out.lines().filter(|l| l.starts_with("<!-- ")).nth(1);
    assert!(
        first.is_some_and(|l| l.starts_with("<!-- rules/water")),
        "{out}"
    );
    assert!(out.contains("rule/active rule -->"), "{out}");
    assert!(!out.contains("research/pumps"), "{out}");
    let (_, out, _) = r.run(&["context", "dosing", "--path", "src/dosing/dose.py"]);
    assert!(out.contains("rules/water"), "{out}");
    let (_, out, _) = r.run(&["context", "research/pumps"]);
    assert!(out.contains("The notes cite"), "{out}");
    // A rule out of scope is not served.
    r.write("src/panel/screen.py", "def screen():\n    pass\n");
    let (_, out, _) = r.run(&["context", "src/panel/screen.py"]);
    assert!(!out.contains("rules/water"), "{out}");
}

#[test]
fn init_answers_file_on_a_new_project() {
    let r = Repo::empty();
    let answers = r.dir.join("../answers-new.toml");
    fs::write(
        &answers,
        "profile = \"strict\"\ngraph = \"small\"\nevidence = \"warning\"\nadapters = [\"skill\"]\nci = \"github\"\nhook = \"none\"\nbase = \"trunk\"\nharness = \"none\"\n",
    )
    .unwrap();
    let (code, out, err) = r.run(&["init", "--answers", answers.to_str().unwrap()]);
    let _ = fs::remove_file(&answers);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    for want in [
        "profile = \"strict\"",
        "[layers.requirements]\ntypes = [\"requirements\"]\n",
        "[rules]  # overrides of the profile, by rule group or by code\nevidence = \"warning\"\n",
        "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n",
    ] {
        assert!(cfg.contains(want), "{want}:\n{cfg}");
    }
    assert!(!cfg.contains("default-type"), "{cfg}");
    // The graph, not a `types` key, gives the types.
    assert!(
        !cfg.split("\n[").next().unwrap().contains("types ="),
        "{cfg}"
    );
    assert!(!r.dir.join("AGENTS.md").exists());
    assert!(!r.dir.join("CLAUDE.md").exists());
    // The skill lists the types of the layers of the project, and no other
    // type.
    let skill = r.read(".claude/skills/spec-dna/SKILL.md");
    assert!(
        skill.contains("Types of this project: product, system, terms, roadmap, questions, rule, requirements, decision, incident, intent, spec, plan."),
        "{skill}"
    );
    assert!(!skill.contains("interface"), "{skill}");
    let ci = r.read(".github/workflows/spec-dna.yml");
    assert!(
        ci.contains("spec-dna check --base \"origin/${GITHUB_BASE_REF:-trunk}\""),
        "{ci}"
    );
    assert!(out.contains("to commit: git add spec-dna.toml .claude/skills/spec-dna/SKILL.md .github/workflows/spec-dna.yml"), "{out}");
    // `new` follows the layers: a requirements document goes into the folder
    // of its layer, and the small graph has no layer for an interface.
    let (code, out, _) = r.run(&["new", "requirements", "restart"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.starts_with("wrote docs/requirements/restart.md"),
        "{out}"
    );
    let (code, _, err) = r.run(&["new", "interface", "api"]);
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains("no layer of spec-dna.toml has type `interface`"),
        "{err}"
    );
    r.write(
        "docs/api.md",
        "---\ntype: interface\nstatus: draft\n---\n# Api\n",
    );
    let (_, out, _) = r.run(&["check"]);
    assert!(
        out.contains("error SD303 type-invalid: no layer of spec-dna.toml has type `interface`; run `spec-dna layer add <name> --types interface`"),
        "{out}"
    );
    // The skill that `init` wrote is the skill that `check` expects.
    assert!(!out.contains("SD50"), "{out}");
    // A second `init` updates the adapters only, and the skill stays.
    let (code, out, _) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("spec-dna.toml"), "{out}");
    assert!(!out.contains("SKILL.md"), "the skill is unchanged: {out}");
}

#[test]
fn init_detects_a_brownfield_repository() {
    let r = Repo::fixture("brownfield");
    // The fixture has roots of the types `procedure` and `research`, which the
    // small graph has no layer for. The default graph has all of them.
    let graph = r.dir.join("../answers-brown-graph.toml");
    fs::write(&graph, "graph = \"default\"\n").unwrap();
    let g = graph.to_str().unwrap();
    let (code, out, err) = r.run(&["init", "--dry-run", "--answers", g]);
    assert_eq!(code, 0, "{out}{err}");
    for want in [
        "[evidence]\ntests = [\"**/tests/**\"]",
        "path = \"docs\"\ntype = \"mixed\"\ndefault-type = \"procedure\"\nstatus = \"active\"\nstatus-map = { current = \"active\" }\n",
        "path = \"docs/adr\"\ntype = \"decision\"\nstatus = \"proposed\"\nexclude = [\"ADR-*-notes.md\", \"README.md\"]\nlegacy-ids = [\"ADR-{n}\"]\nrequired-sections = { decision = [\"Decisión\", \"Decision Outcome\", \"Decision\"] }\n",
        "path = \"docs/guides\"\ntype = \"procedure\"\nstatus = \"active\"\nexclude = [\"vendor-*/**\"]\n",
        "path = \"docs/specs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"active\"\nlegacy-keys = [\"R-{n}*\"]\nstatus-map = { shipped = \"active\" }\n",
        "  change AGENTS.md (one generated line)",
        "  change .pre-commit-config.yaml (a local hook at the end: `spec-dna check --staged`)",
        "dry run: nothing written",
    ] {
        assert!(out.contains(want), "{want}:\n{out}");
    }
    assert!(!out.contains("path = \"docs/specs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"active\"\nlegacy-keys = [\"R-{n}*\"]\nstatus-map = { shipped = \"active\" }\nrequired-sections"), "{out}");
    assert!(!r.dir.join("spec-dna.toml").exists());
    let (code, out, _) = r.run(&["init", "--dry-run", "--answers", g, "--json"]);
    let _ = fs::remove_file(&graph);
    assert_eq!(code, 0);
    assert!(out.contains("\"kind\":\"brownfield\""), "{out}");
    assert!(out.contains("\"stack\":[\"Rust\"]"), "{out}");
    assert!(out.contains("\"ci\":[\"GitHub Actions\"]"), "{out}");
    assert!(out.contains("\"hooks\":[\"pre-commit\"]"), "{out}");
    assert!(out.contains("\"written\":[]"), "{out}");

    // An answers file: drop a root, relax the budgets, no CI file.
    let answers = r.dir.join("../answers-brown.toml");
    fs::write(
        &answers,
        "graph = \"default\"\nmapping = \"accept\"\ndrop = [\"docs/guides\"]\nbudgets = \"relaxed\"\nci = \"none\"\n",
    )
    .unwrap();
    let (code, out, err) = r.run(&["init", "--answers", answers.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert!(!cfg.contains("docs/guides"), "{cfg}");
    assert!(
        cfg.contains("[budgets.requirements]\nsoft = 20000\nhard = 40000\n"),
        "{cfg}"
    );
    assert!(!r.dir.join(".github/workflows/spec-dna.yml").exists());
    assert!(
        r.read(".pre-commit-config.yaml")
            .ends_with("  - repo: local\n    hooks:\n      - id: spec-dna\n        name: spec-dna check\n        entry: spec-dna check --staged\n        language: system\n        pass_filenames: false\n        always_run: true\n")
    );
    assert!(
        r.read("AGENTS.md")
            .starts_with("# Agents\n\nRun the tests before a commit.\n")
    );
    // The documents did not change, and `check` finds no error in them.
    assert_eq!(git(&r.dir, &["status", "--porcelain", "--", "docs"]), "");
    r.commit("adopt");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD305"), "{out}");
    assert!(
        out.contains("4 documents") || out.contains("documents;"),
        "{out}"
    );

    // --reconfigure: the current values are the defaults, and the keys that
    // no question asks for stay.
    r.write(
        "spec-dna.toml",
        &r.read("spec-dna.toml").replace(
            "# install-source = \"https://github.com/AlexGavrilov939/spec-dna\"  # a local or private clone\n",
            "install-source = \"file:///srv/git/spec-dna\"\n\n[context]\nbudget = 9000\n",
        ),
    );
    fs::write(&answers, "profile = \"lite\"\n").unwrap();
    let (code, out, err) = r.run(&[
        "init",
        "--reconfigure",
        "--answers",
        answers.to_str().unwrap(),
    ]);
    let _ = fs::remove_file(&answers);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert!(cfg.contains("profile = \"lite\""), "{cfg}");
    assert!(
        cfg.contains("install-source = \"file:///srv/git/spec-dna\""),
        "{cfg}"
    );
    assert!(cfg.contains("[context]\nbudget = 9000\n"), "{cfg}");
    assert!(
        cfg.contains("path = \"docs/adr\"\ntype = \"decision\""),
        "{cfg}"
    );
    assert!(cfg.contains("legacy-ids = [\"ADR-{n}\"]"), "{cfg}");
    assert!(
        cfg.contains("[budgets.requirements]\nsoft = 20000\nhard = 40000\n"),
        "{cfg}"
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn reconfigure_keeps_the_section_keys_and_the_conventions() {
    // The keys of 0.3 that no question asks for: the history, companion and
    // live sections of a root, and `[conventions]`.
    let r = Repo::empty();
    let cfg = "spec-dna = \"0.1.0\"\nprofile = \"standard\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"active\"\nhistory-sections = { requirements = [\"Changelog\"] }\ncompanion-sections = { requirements = [\"Coverage table\"] }\n\n[[roots]]\npath = \"docs/adr\"\ntype = \"decision\"\nlive-sections = { decision = [\"Progress\"] }\n\n[conventions]\ndecision = [\"CONTRIBUTING.md#decisions\"]\nrequirements = [\"docs/guide.md#specs\", \"docs/guide.md#more\"]\n";
    r.write("spec-dna.toml", cfg);
    r.write(
        "docs/guide.md",
        "---\ntype: procedure\nstatus: active\n---\n# Guide\n\n## Specs\n\nOne rule.\n\n## More\n\nAnother rule.\n",
    );
    r.write(
        "CONTRIBUTING.md",
        "# Contributing\n\n## Decisions\n\nAmend.\n",
    );
    r.commit("docs");
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let new = r.read("spec-dna.toml");
    for want in [
        "history-sections = { requirements = [\"Changelog\"] }",
        "companion-sections = { requirements = [\"Coverage table\"] }",
        "live-sections = { decision = [\"Progress\"] }",
        "[conventions]",
        "decision = [\"CONTRIBUTING.md#decisions\"]",
        "requirements = [\"docs/guide.md#specs\", \"docs/guide.md#more\"]",
    ] {
        assert!(new.contains(want), "{want}\n{new}");
    }
    let (_, out, _) = r.run(&["show", "--conventions", "decision"]);
    assert!(
        out.contains(
            "<!-- decision: amendment sections: Amendments; live sections: Status, Progress -->"
        ) && out.contains("Amend."),
        "{out}"
    );
    r.commit("reconfigure");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
}

const SUM_A: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const SUM_B: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

#[test]
fn reconfigure_keeps_the_sha256_table_in_the_same_form() {
    // The asset names contain dots, so the keys need quotes.
    let r = Repo::empty();
    let cfg = format!(
        "spec-dna = \"{VERSION}\"\nprofile = \"standard\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"active\"\n\n[spec-dna-sha256]\n\"spec-dna-{VERSION}-x86_64-pc-windows-gnu.exe\" = \"{SUM_B}\"\n\"spec-dna-{VERSION}-x86_64-unknown-linux-gnu\" = \"{SUM_A}\"\n"
    );
    r.write("spec-dna.toml", &cfg);
    r.write("docs/a.md", "# A\n");
    r.commit("docs");
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let new = r.read("spec-dna.toml");
    let table = format!(
        "[spec-dna-sha256]\n\"spec-dna-{VERSION}-x86_64-pc-windows-gnu.exe\" = \"{SUM_B}\"\n\"spec-dna-{VERSION}-x86_64-unknown-linux-gnu\" = \"{SUM_A}\"\n"
    );
    assert!(new.contains(&table), "{new}");
    assert_eq!(new.matches("[spec-dna-sha256]").count(), 1, "{new}");
    // The new file is valid, and a second run changes nothing.
    r.commit("reconfigure");
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read("spec-dna.toml"), new);
}

#[test]
fn a_bad_sha256_table_is_a_configuration_error_for_the_pin_of_the_binary() {
    let r = Repo::empty();
    let base = format!("spec-dna = \"{VERSION}\"\n[[roots]]\npath = \"docs\"\n");
    for (table, want) in [
        (
            "[spec-dna-sha256]\n\"spec-dna-0.0.1-x86_64-unknown-linux-gnu\" = \"a\"\n".to_string(),
            format!(
                "`spec-dna-sha256`: `spec-dna-0.0.1-x86_64-unknown-linux-gnu` is not a release asset of spec-dna {VERSION}; copy the table from spec-dna-pin.toml of release v{VERSION}"
            ),
        ),
        (
            format!(
                "[spec-dna-sha256]\n\"spec-dna-{VERSION}-aarch64-apple-darwin\" = \"{}\"\n",
                SUM_A.to_uppercase()
            ),
            format!(
                "`spec-dna-sha256`: the sum of `spec-dna-{VERSION}-aarch64-apple-darwin` must be 64 lowercase hexadecimal characters"
            ),
        ),
    ] {
        r.write("spec-dna.toml", &format!("{base}{table}"));
        let (code, _, err) = r.run(&["check"]);
        assert_eq!(code, 3, "{err}");
        assert!(err.contains(&format!("spec-dna.toml: {want}")), "{err}");
    }
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\nspec-dna-sha256 = 1\n[[roots]]\npath = \"docs\"\n"),
    );
    let (code, _, err) = r.run(&["check"]);
    assert_eq!(code, 3, "{err}");
    assert!(
        err.contains("`spec-dna-sha256` must be a table of release assets and their SHA-256 sums"),
        "{err}"
    );
}

#[test]
fn another_pin_does_not_validate_the_sha256_table_and_comes_before_a_parse_error() {
    let r = Repo::empty();
    // A table of another version: no validation, only the mismatch.
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.5.0\"\n[[roots]]\npath = \"docs\"\n[spec-dna-sha256]\n\"bogus\" = 1\n",
    );
    let (code, _, err) = r.run(&["check"]);
    assert_eq!(code, 3, "{err}");
    assert!(
        err.contains(&format!(
            "spec-dna.toml pins version 0.5.0, but this binary is {VERSION}."
        )),
        "{err}"
    );
    assert!(
        err.contains("download https://github.com/AlexGavrilov939/spec-dna/releases/download/")
            && err.contains("outside the repository")
            && err.contains("run `spec-dna upgrade --pin-file ../spec-dna-pin.toml`"),
        "{err}"
    );
    // A key that this binary does not know, in a file of another version.
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.5.0\"\nfuture-key = true\n[[roots]]\npath = \"docs\"\nfuture = 1\n",
    );
    for cmd in [&["check"][..], &["show", "a"], &["context", "a"]] {
        let (code, _, err) = r.run(cmd);
        assert_eq!(code, 3, "{cmd:?}: {err}");
        assert!(err.contains("pins version 0.5.0"), "{cmd:?}: {err}");
        assert!(!err.contains("unknown key"), "{cmd:?}: {err}");
        assert!(err.contains("run `spec-dna upgrade`"), "{cmd:?}: {err}");
    }
    // The same file with the pin of this binary: the parse error.
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\nfuture-key = true\n[[roots]]\npath = \"docs\"\n"),
    );
    let (code, _, err) = r.run(&["check"]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("unknown key `future-key`"), "{err}");
}

/// The pin `0.5.0` is the pin of the last release before this one. It does not
/// match the binary, so each command refuses it with exit code 3.
#[test]
fn the_pin_of_the_previous_release_does_not_match_the_binary() {
    assert_ne!(VERSION, "0.5.0", "the binary is newer than 0.5.0");
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.5.0\"\n[[roots]]\npath = \"docs\"\n",
    );
    let (code, _, err) = r.run(&["check"]);
    assert_eq!(code, 3, "{err}");
    assert!(
        err.contains(&format!(
            "spec-dna.toml pins version 0.5.0, but this binary is {VERSION}."
        )),
        "{err}"
    );
}

#[test]
fn the_github_job_of_init_is_the_job_of_the_ci_guide() {
    let r = Repo::empty();
    let answers = r.dir.join("../answers-ci-job.toml");
    fs::write(&answers, "ci = \"github\"\nbase = \"main\"\n").unwrap();
    let (code, out, err) = r.run(&["init", "--answers", answers.to_str().unwrap()]);
    let _ = fs::remove_file(&answers);
    assert_eq!(code, 0, "{out}{err}");
    let job = r.read(".github/workflows/spec-dna.yml");
    let guide = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/guides/ci.md"))
        .unwrap();
    let block = guide
        .split("```yaml\n")
        .nth(1)
        .and_then(|b| b.split("```\n").next())
        .unwrap();
    assert_eq!(job, block);
    // The release branch verifies the sum. The other branch builds the pin.
    for want in [
        "sum=$(sed -n \"s/^\\\"$asset\\\" = \\\"\\(.*\\)\\\"/\\1/p\" spec-dna.toml)",
        "if [ -z \"$src\" ] && [ -n \"$sum\" ]; then",
        "sha256sum --check -",
        "/releases/download/v$pin/$asset\"",
        "cargo install --locked --git",
    ] {
        assert!(job.contains(want), "{want}\n{job}");
    }
    assert_eq!(job.matches("uses:").count(), 1, "{job}");
}

#[test]
fn init_detects_common_layouts() {
    let r = Repo::fixture("layouts");
    // The roots have the types `research`, `procedure` and `incident`: they
    // need the default graph.
    let graph = r.dir.join("../answers-layouts-graph.toml");
    fs::write(&graph, "graph = \"default\"\n").unwrap();
    let (code, out, err) = r.run(&["init", "--dry-run", "--answers", graph.to_str().unwrap()]);
    let _ = fs::remove_file(&graph);
    assert_eq!(code, 0, "{out}{err}");
    for want in [
        "path = \"doc/adr\"\ntype = \"decision\"\nstatus = \"proposed\"\nlegacy-ids = [{ alias = \"ADR-{n}\", file = \"{n}-*\" }]\n",
        "path = \"rfcs\"\ntype = \"research\"\n",
        "path = \"runbooks\"\ntype = \"procedure\"\n",
        "path = \"incidents\"\ntype = \"incident\"\n",
        "path = \"postmortems\"\ntype = \"incident\"\n",
        "path = \"meetings\"\ntype = \"research\"\n",
        "path = \"research\"\ntype = \"research\"\n",
        // A numbered directory in a mixed root takes the type of its files.
        "path = \"docs/records\"\ntype = \"incident\"\nlegacy-ids = [\"BUG-{n}\"]\n",
    ] {
        assert!(out.contains(want), "{want}:\n{out}");
    }
    let answers = r.dir.join("../answers-layouts.toml");
    fs::write(
        &answers,
        "graph = \"default\"\nmapping = \"accept\"\nci = \"none\"\n",
    )
    .unwrap();
    let (code, out, err) = r.run(&["init", "--answers", answers.to_str().unwrap()]);
    let _ = fs::remove_file(&answers);
    assert_eq!(code, 0, "{out}{err}");
    // A flat folder of proposals is `research`. The note says how to start an
    // open proposal.
    assert!(
        out.contains("To start an open proposal, run `spec-dna new intent <slug>`"),
        "{out}"
    );
    r.commit("adopt");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("0 errors"), "{out}");
    // The adr-tools numbers give the aliases.
    let (code, out, _) = r.run(&["show", "ADR-2"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("# 2. Use Markdown"), "{out}");
}

/// Runs `spec-dna init` on a pseudo-terminal, writes the answers, and returns
/// the exit code and the output.
#[cfg(unix)]
fn on_terminal(dir: &Path, args: &[&str], answers: &str) -> (i32, String) {
    use std::io::{Read, Write};
    use std::os::fd::{FromRawFd, OwnedFd};
    use std::process::Stdio;
    let (mut master, mut slave) = (0, 0);
    // SAFETY: openpty writes two new file descriptors. The null pointers ask
    // for no name and the default terminal settings.
    let rc = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            // `*mut` also coerces to the `*const` arguments of Linux.
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert_eq!(rc, 0, "openpty");
    // SAFETY: the descriptors are new and owned here only.
    let (master, slave) = unsafe {
        (
            std::fs::File::from_raw_fd(master),
            OwnedFd::from_raw_fd(slave),
        )
    };
    let mut child = {
        let mut cmd = Command::new(BIN);
        cmd.args(args)
            .current_dir(dir)
            .stdin(Stdio::from(slave.try_clone().unwrap()))
            .stdout(Stdio::from(slave.try_clone().unwrap()))
            .stderr(Stdio::from(slave));
        cmd.spawn().expect("binary runs")
    };
    let mut reader = master.try_clone().unwrap();
    let out = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        // The read ends with EOF or EIO when the child closes the terminal.
        while let Ok(n) = reader.read(&mut chunk) {
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        buf
    });
    let mut writer = master;
    for line in answers.lines() {
        std::thread::sleep(std::time::Duration::from_millis(30));
        writer.write_all(format!("{line}\n").as_bytes()).unwrap();
    }
    let start = std::time::Instant::now();
    let code = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s.code().unwrap_or(-1);
        }
        if start.elapsed() > std::time::Duration::from_secs(30) {
            let _ = child.kill();
            panic!("init waited for more input");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    drop(writer);
    let text = String::from_utf8_lossy(&out.join().unwrap()).replace("\r\n", "\n");
    (code, text)
}

#[cfg(unix)]
#[test]
fn init_asks_on_a_terminal() {
    let r = Repo::fixture("brownfield");
    // The numbers are the numbers of the design: 1 profile, 2 graph, 3 areas,
    // 4 change policy, 5 gate, 6 evidence, 7 language, 8 mapping (4 roots), 9
    // budgets, 10 adapters, 11 CI, hook and base, 12 harness and its parts, 13
    // models, 14 evals, then the prompt of the system model (no number), then
    // the confirmation.
    let answers = "strict\ndefault\n\ntwo-class\nwarn\nerror, covers\n\n\ndrop\n\ntype=requirements\n\noff\nclaude-md, skill\nnone, none, main\nfull\n\nverifier=sonnet:medium implementer=none\n\n\ny\n";
    let (code, out) = on_terminal(&r.dir, &["init"], answers);
    assert_eq!(code, 0, "{out}");
    for want in [
        "1. Profile (lite, standard, strict) [standard]: ",
        "    Documents found: 9. small: foundation, pending, rules, requirements, decisions, intent and incidents (fewer than 30 documents).",
        "    Found types that the small graph has no layer for: procedure, research. `init` adds a layer for each one that a root needs, as `spec-dna layer add <name> --types <type>` does.",
        "2. Layer graph (small, default, custom) [small]: ",
        "    Areas found: none. An area is a folder of requirements/.",
        "3. Areas of requirements/ (names, or none) [none]: ",
        "4. Change policy (three-class, two-class, none) [three-class]: ",
        "5. Gate (block, warn, off) [block]: ",
        "6. Evidence policy (profile, off, warning, error) and link style (covers, verified-by, both) [profile, both]: ",
        "8. Mapping: 4 roots.",
        "    docs/adr (decision; 3 documents; status proposed; ids ADR-{n}; exclude ADR-*-notes.md, README.md) [accept]: ",
        "9. Budget level (default, relaxed, tight, off) [default]: ",
        "11. CI step (github, gitlab, none), hook (pre-commit, husky, lefthook, none) and base branch [github, pre-commit, main]: ",
        "12. Agent harness (none, lean, full) [lean]: ",
        "12. Harness parts (skills=<names or none> review-md=<true or false> protect-tests=<fix-branches, always or off>) [skills=brainstorm,specify,clarify,write-plan,execute,tdd,review,verify,finish,debug,post-mortem review-md=true protect-tests=fix-branches]: ",
        "13. Models (role=model[:effort] ...) [orchestrator=opus:xhigh verifier=opus:high acceptor=opus:high researcher=haiku:high helper=haiku implementer=sonnet:high code-simplifier=sonnet:high]: ",
        "14. Evals (none, skeleton) [skeleton]: ",
        "Does the project want a system model (LikeC4)? (yes, no) [no]: ",
        "Agent harness: full (for Claude Code)",
        "  create .claude/agents/verifier.md (agent verifier: sonnet, medium)",
        "Each teammate needs spec-dna 0.8.2 or later on PATH for the hooks.",
        "Restart Claude Code. Then check:",
        "--- spec-dna.toml ---",
        "Write these files? [y/N]: ",
        "wrote spec-dna.toml",
    ] {
        assert!(out.contains(want), "{want}:\n{out}");
    }
    let cfg = r.read("spec-dna.toml");
    assert!(cfg.contains("profile = \"strict\""), "{cfg}");
    // The profile `strict` reads the approvals of the base only: no approvers prompt.
    assert!(!out.contains("5. Approvers"), "{out}");
    assert!(cfg.contains("protect-approvals = true"), "{cfg}");
    assert!(
        cfg.contains("evidence = \"error\"\nbudgets = \"off\"\n"),
        "{cfg}"
    );
    assert!(
        cfg.contains("[change]  # the change process (docs/config.md)\npolicy = \"two-class\"  #"),
        "{cfg}"
    );
    assert!(cfg.contains("\ngate = \"warn\"  #"), "{cfg}");
    assert!(!cfg.contains("path = \"docs/adr\""), "{cfg}");
    assert!(
        cfg.contains("path = \"docs/specs\"\ntype = \"requirements\""),
        "{cfg}"
    );
    assert!(
        cfg.contains("path = \"docs/guides\"\ntype = \"procedure\""),
        "{cfg}"
    );
    assert!(r.read("CLAUDE.md").contains("spec-dna check"));
    assert!(r.read("CLAUDE.md").contains("Model team: "));
    assert!(!r.read("AGENTS.md").contains("spec-dna"));
    let cfg = r.read("spec-dna.toml");
    assert!(cfg.contains("[harness]\nlevel = \"full\"\n"), "{cfg}");
    assert!(
        cfg.contains("verifier = { claude-code = \"sonnet\", effort = \"medium\" }"),
        "{cfg}"
    );
    assert!(
        r.read(".claude/agents/verifier.md")
            .contains("model: sonnet\neffort: medium\n")
    );
    assert!(r.dir.join(".claude/agents/code-simplifier.md").exists());
    assert!(!r.dir.join(".claude/agents/implementer.md").exists());
    assert!(!r.read(".pre-commit-config.yaml").contains("spec-dna"));

    // A "no" at the confirmation writes nothing.
    let r = Repo::empty();
    let (code, out) = on_terminal(&r.dir, &["init"], "\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\nn\n");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("nothing written"), "{out}");
    assert!(!r.dir.join("spec-dna.toml").exists());
}

#[test]
fn review_fixes_on_the_command_line() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[evidence]\ntests = [\"/tests/**\"]\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n",
    );
    r.write(
        "docs/rules/water.md",
        "---\ntype: rule\nstatus: active\n---\n# Water\n\n## Rules\n\n- **metric-units**: The system SHALL store volumes in liters.\n",
    );
    r.write("tests/water.py", "# covers: rules/water#metric-units\n");
    r.commit("start");
    // A test glob with a leading slash works (git rejects it as a pathspec).
    let (code, out, err) = r.run(&["show", "rules/water"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("- rules/water#metric-units: tests/water.py:1"),
        "{out}"
    );
    // A rule cannot move back to draft.
    r.write(
        "docs/rules/water.md",
        &r.read("docs/rules/water.md")
            .replace("status: active", "status: draft"),
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("error SD401 status-transition"), "{out}");
    git(&r.dir, &["checkout", "-q", "--", "."]);
    // A placeholder of a template that stays is an error.
    let (code, _, _) = r.run(&["new", "requirements", "loans"]);
    assert_eq!(code, 0);
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("docs/requirements/loans.md:8: error SD306 placeholder-left: the template placeholder `{{trigger}}` is still in the document"),
        "{out}"
    );
    // init does not replace a workflow of the project, and `write = false`
    // shows the preview.
    r.write(".github/workflows/spec-dna.yml", "name: Own\n");
    let answers = r.dir.join("../answers-review.toml");
    fs::write(&answers, "ci = \"github\"\nwrite = false\n").unwrap();
    let (code, out, err) = r.run(&[
        "init",
        "--reconfigure",
        "--answers",
        answers.to_str().unwrap(),
    ]);
    let _ = fs::remove_file(&answers);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("--- spec-dna.toml ---"), "{out}");
    assert!(
        out.contains(".github/workflows/spec-dna.yml exists and differs"),
        "{out}"
    );
    assert!(out.contains("dry run: nothing written"), "{out}");
    assert_eq!(r.read(".github/workflows/spec-dna.yml"), "name: Own\n");
}

/// A project for the hygiene functions of 0.3.0. It has a mixed root with
/// history and companion sections, a decision root, two research roots and a
/// list of incidents.
fn hygiene_project() -> Repo {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"active\"\nlegacy-keys = [\"R-{n}\"]\nhistory-sections = { procedure = [\"Iteration log\"] }\ncompanion-sections = { requirements = [\"Coverage table\"] }\n[[roots]]\npath = \"adr\"\ntype = \"decision\"\nlegacy-ids = [\"ADR-{n}\"]\nhistory-sections = { decision = [\"Discussion\"] }\n[[roots]]\npath = \"refs/drafts\"\ntype = \"research\"\n[[roots]]\npath = \"refs/minutes\"\ntype = \"research\"\n[[roots]]\npath = \"incidents\"\ntype = \"incident\"\nlegacy-ids = [\"INC-{n}\"]\n",
    );
    r.write(
        "docs/watering.md",
        "# Watering\n\n## Schedules\n\n- **R-1**: The controller SHALL water at 6.\n- **R-2**: The controller SHALL send a report.\n\n## Drainage\n\n- **R-3**: The controller SHALL drain a tray within 5 minutes.\n\n## 4. Coverage table\n\n| Key | Test |\n| --- | --- |\n| R-1 | test_schedule |\n| R-2 | test_report |\n| R-3 | test_drain |\n",
    );
    r.write(
        "docs/guides/greenhouse.md",
        "---\ntype: procedure\nstatus: active\n---\n# Greenhouse guide\n\n## Opening\n\nOpen the vents at 9.\n\n## Closing\n\nClose the vents at 5. See [drainage](../watering.md#drainage).\n\n### Meter reading\n\nRead the meter.\n\n## Iteration log\n\n### Round 1\n\nWe tried 8.\n\n### Round 2\n\nWe tried 9.\n",
    );
    r.write(
        "docs/notes/links.md",
        "---\ntype: research\n---\n# Links\n\nSee [the reading](../guides/greenhouse.md#meter-reading), [[guides/greenhouse#closing]] and [the stuck valve](../../incidents/README.md#inc-2-stuck-valve).\n",
    );
    r.write(
        "adr/ADR-3-rainwater.md",
        "---\nstatus: accepted\n---\n# Rainwater only\n\n## Decision Outcome\n\nThe greenhouse takes rainwater only.\n\n## Discussion\n\nRound 1 asked for tap water.\n\n## Amendments\n\n### Amendment 1: well water\n\nThe greenhouse SHALL accept well water too.\n\n### Amendment 2: wording\n\nA typo fix.\n",
    );
    r.write(
        "refs/drafts/irrigation.md",
        "# Irrigation draft\n\nA draft.\n",
    );
    r.write("refs/drafts/harvest.md", "# Harvest draft\n\nA draft.\n");
    r.write(
        "refs/minutes/irrigation/README.md",
        "# Irrigation minutes\n\nMinutes.\n",
    );
    for (n, title) in [(1, "Outage"), (2, "Stuck valve")] {
        r.write(
            &format!("incidents/INC-{n}.md"),
            &format!(
                "# {title}\n\n## Summary\n\nIt broke. See [[ADR-3]].\n\n## Root cause\n\nA bug.\n"
            ),
        );
    }
    r.write(
        "incidents/README.md",
        "# Incidents\n\nThe list.\n\n## INC-1 Outage\n\nA long story.\n\n## INC-2 Stuck valve\n\nAnother long story. See [[ADR-3]].\n\n## Summary\n\nTwo incidents.\n\n## Root cause\n\nMany.\n",
    );
    r.commit("hygiene");
    r
}

#[test]
fn mv_splits_sections_of_every_type_with_section_aliases() {
    let r = hygiene_project();
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{err}{out}");
    // A procedure: the sections go to a new procedure, and every old section id
    // resolves through an alias.
    let (code, out, err) = r.run(&["mv", "guides/greenhouse#closing", "guides/closing"]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(
        out.starts_with(
            "moved 1 section to guides/closing (docs/guides/closing.md, procedure, new document)"
        ),
        "{out}"
    );
    assert!(out.contains("2 section ids stay as aliases"), "{out}");
    let closing = r.read("docs/guides/closing.md");
    assert!(
        closing.starts_with("---\ntype: procedure\nstatus: active\naliases:\n  - guides/greenhouse#closing\n  - guides/greenhouse#meter-reading\n---\n# Closing\n"),
        "{closing}"
    );
    assert!(
        closing.contains("See [drainage](../watering.md#drainage)."),
        "{closing}"
    );
    let guide = r.read("docs/guides/greenhouse.md");
    assert!(!guide.contains("Meter reading"), "{guide}");
    assert!(
        guide.contains("## Closing\n\nThis section moved to [Closing](closing.md#closing).\n"),
        "the heading stays with a pointer: {guide}"
    );
    assert!(
        r.read("docs/notes/links.md").contains(
            "[the reading](../guides/closing.md#meter-reading), [[guides/greenhouse#closing]]"
        ),
        "a link follows the section; an id reference resolves by the alias"
    );
    let (code, out, _) = r.run(&["show", "guides/greenhouse#meter-reading"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Read the meter."), "{out}");
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    // A document split out of a document over its hard budget holds no new
    // text: a warning (SD704), not a new-document error.
    git(&r.dir, &["checkout", "-q", "--", "."]);
    let _ = fs::remove_file(r.dir.join("docs/guides/closing.md"));
    r.append(
        "spec-dna.toml",
        "\n[budgets.procedure]\nsoft = 50\nhard = 100\n",
    );
    git(&r.dir, &["commit", "-qam", "small guides"]);
    let (code, out, err) = r.run(&["mv", "guides/greenhouse#closing", "guides/closing"]);
    assert_eq!(code, 0, "{err}{out}");
    git(&r.dir, &["add", "-A"]);
    let (code, out, _) = r.run(&["check", "--base", "HEAD"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("docs/guides/closing.md:1: warning SD704 budget-hard-kept: 122 characters, over the hard budget of 100 (split out of `guides/greenhouse`, which was over the hard budget in the base)"),
        "{out}"
    );
    git(&r.dir, &["commit", "-qm", "split"]);
    // A procedure section into an existing research document: a pointer stays.
    let (code, out, err) = r.run(&["mv", "guides/greenhouse#opening", "drafts/irrigation"]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(out.contains("left a one-line pointer"), "{out}");
    assert!(
        r.read("docs/guides/greenhouse.md").contains(
            "## Opening\n\nThis section moved to [Irrigation](../../refs/drafts/irrigation.md#opening).\n"
        ),
        "{}",
        r.read("docs/guides/greenhouse.md")
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    // Requirements do not go into a document without requirements.
    let (code, _, err) = r.run(&["mv", "watering#schedules", "guides/closing"]);
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains("requirements live in a requirements, interface or rule document"),
        "{err}"
    );
}

#[test]
fn no_text_of_mv_or_the_schema_says_frozen() {
    let r = hygiene_project();
    let (code, out, err) = r.run(&["help", "mv"]);
    let help = format!("{out}{err}");
    assert_eq!(code, 0, "{help}");
    assert!(help.contains("locked text"), "{help}");
    assert!(!help.to_lowercase().contains("frozen"), "{help}");
    let schema = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schema/spec-dna.schema.json"
    ))
    .unwrap();
    assert!(!schema.to_lowercase().contains("frozen"));
}

#[test]
fn a_decision_keeps_its_frozen_text_and_moves_only_history() {
    let r = hygiene_project();
    let before = r.read("adr/ADR-3-rainwater.md");
    let (code, _, err) = r.run(&["mv", "ADR-3#decision-outcome", "docs/history/adr-3.md"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("is locked text of the decision"), "{err}");
    assert!(!err.to_lowercase().contains("frozen"), "{err}");
    let (code, _, err) = r.run(&["mv", "ADR-3#amendments", "watering"]);
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains("moves only into a `research` document"),
        "{err}"
    );
    assert_eq!(
        r.read("adr/ADR-3-rainwater.md"),
        before,
        "a refusal changes nothing"
    );
    let (code, out, err) = r.run(&[
        "mv",
        "ADR-3#amendments",
        "ADR-3#discussion",
        "docs/history/adr-3.md",
    ]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(
        out.contains("candidates for a superseding decision (the moved amendments state a requirement, a BCP 14 keyword or a status word; spec-dna writes no decision): ADR-3-rainwater#amendment-1-well-water"),
        "{out}"
    );
    let adr = r.read("adr/ADR-3-rainwater.md");
    assert!(
        adr.contains("## Decision Outcome\n\nThe greenhouse takes rainwater only.\n"),
        "{adr}"
    );
    assert!(
        adr.contains(
            "## Amendments\n\nThis section moved to [Adr 3](../docs/history/adr-3.md#amendments).\n"
        ),
        "{adr}"
    );
    let history = r.read("docs/history/adr-3.md");
    assert!(
        history.starts_with("---\ntype: research\naliases:\n"),
        "{history}"
    );
    assert!(
        history
            .contains("This text was split from [Rainwater only](../../adr/ADR-3-rainwater.md)."),
        "{history}"
    );
    assert!(
        history
            .contains("### Amendment 1: well water\n\nThe greenhouse SHALL accept well water too."),
        "{history}"
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "the frozen text did not change: {out}");
    assert!(!out.contains("SD405"), "{out}");
    let (code, out, _) = r.run(&["show", "ADR-3-rainwater#amendment-2-wording"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn companion_rows_move_with_their_requirements() {
    let r = hygiene_project();
    let (code, out, err) = r.run(&["mv", "watering#schedules", "schedules"]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(
        out.contains("moved 2 companion rows with the requirements"),
        "{out}"
    );
    let schedules = r.read("docs/schedules.md");
    assert!(
        schedules.contains("## 4. Coverage table\n\n| Key | Test |\n| --- | --- |\n| R-1 | test_schedule |\n| R-2 | test_report |\n"),
        "{schedules}"
    );
    let watering = r.read("docs/watering.md");
    assert!(
        watering.contains("| Key | Test |\n| --- | --- |\n| R-3 | test_drain |\n")
            && !watering.contains("R-1"),
        "{watering}"
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    git(&r.dir, &["add", "-A"]);
    git(&r.dir, &["commit", "-q", "-m", "split"]);
    // A row of a key that moves and a key that stays cannot move.
    r.write(
        "docs/watering.md",
        &watering.replace("| R-3 | test_drain |", "| R-3, R-9 | test_drain |"),
    );
    r.append(
        "docs/watering.md",
        "\n## Extra\n\n- **R-9**: The controller SHALL stop at 5.\n",
    );
    let (code, _, err) = r.run(&["mv", "watering#drainage", "drainage"]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("names keys that move (R-3) and keys that stay (R-9)"),
        "{err}"
    );
    assert!(!r.dir.join("docs/drainage.md").exists());
    // The rows join the table of an existing companion section.
    git(&r.dir, &["checkout", "-q", "--", "."]);
    let (code, out, err) = r.run(&["mv", "watering#drainage", "schedules"]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(
        r.read("docs/schedules.md")
            .contains("| R-2 | test_report |\n| R-3 | test_drain |\n"),
        "{}",
        r.read("docs/schedules.md")
    );
}

#[test]
fn history_moves_the_configured_sections_into_a_research_document() {
    let r = hygiene_project();
    let (code, out, err) = r.run(&["history", "guides/greenhouse"]);
    assert_eq!(code, 0, "{err}{out}");
    let h = r.read("docs/guides/greenhouse-history.md");
    assert!(h.starts_with("---\ntype: research\naliases:\n"), "{h}");
    assert!(
        h.contains("This text was split from [Greenhouse guide](greenhouse.md)."),
        "{h}"
    );
    assert!(
        h.contains("## Iteration log\n\n### Round 1\n\nWe tried 8."),
        "{h}"
    );
    let guide = r.read("docs/guides/greenhouse.md");
    assert!(
        guide.ends_with("## Iteration log\n\nThis section moved to [Greenhouse history](greenhouse-history.md#iteration-log).\n"),
        "{guide}"
    );
    // A decision root holds decisions only: name the destination.
    let (code, _, err) = r.run(&["history", "ADR-3"]);
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains("give the path of the research document"),
        "{err}"
    );
    let (code, out, err) = r.run(&["history", "ADR-3", "docs/history/adr-3.md"]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(out.starts_with("moved 2 sections"), "{out}");
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    let (code, _, err) = r.run(&["history", "watering"]);
    assert_eq!(code, 5, "{err}");
}

#[test]
fn a_generated_index_replaces_a_hand_kept_list() {
    let r = hygiene_project();
    let (code, _, err) = r.run(&["index", "incidents"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("pass --replace"), "{err}");
    let (code, out, err) = r.run(&["index", "incidents", "--replace"]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(out.contains("a generated index of 2 entries; links to its old sections now go to the entries in 1 documents"), "{out}");
    let index = r.read("incidents/README.md");
    assert!(index.contains("generated: spec-dna index h:"), "{index}");
    assert!(
        index.contains("| [INC-1](INC-1.md) | Outage | |\n| [INC-2](INC-2.md) | Stuck valve | |\n"),
        "{index}"
    );
    assert!(
        r.read("docs/notes/links.md")
            .contains("[the stuck valve](../../incidents/INC-2.md)")
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD610"), "{out}");
    // A new entry makes the index stale.
    r.write(
        "incidents/INC-10.md",
        "# Dry tank\n\n## Summary\n\nX. See [[ADR-3]].\n\n## Root cause\n\nY.\n",
    );
    let (_, out, _) = r.run(&["check"]);
    assert!(out.contains("warning SD610 index-stale"), "{out}");
    let (code, out, err) = r.run(&["index", "incidents"]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(
        r.read("incidents/README.md").contains(
            "| [INC-2](INC-2.md) | Stuck valve | |\n| [INC-10](INC-10.md) | Dry tank | |\n"
        )
    );
    let (_, out, _) = r.run(&["check"]);
    assert!(!out.contains("SD610"), "{out}");
    // A hand edit of the rows makes it stale too.
    r.write(
        "incidents/README.md",
        &r.read("incidents/README.md")
            .replace("| [INC-1](INC-1.md) | Outage | |\n", ""),
    );
    let (_, out, _) = r.run(&["check"]);
    assert!(out.contains("edited by hand"), "{out}");
}

#[test]
fn mv_leaves_a_stub_for_tools_that_read_by_path() {
    let r = hygiene_project();
    let (code, out, err) = r.run(&[
        "mv",
        "guides/greenhouse",
        "guides/main-greenhouse",
        "--stub",
    ]);
    assert_eq!(code, 0, "{err}{out}");
    assert!(
        out.contains("left a stub at docs/guides/greenhouse.md"),
        "{out}"
    );
    assert_eq!(
        r.read("docs/guides/greenhouse.md"),
        "---\nmoved-to: guides/main-greenhouse\n---\n# Greenhouse guide\n\nThis document moved to [Greenhouse guide](main-greenhouse.md).\n"
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "no duplicate id, no type rule for a stub: {out}");
    let (code, out, _) = r.run(&["show", "guides/greenhouse#meter-reading"]);
    assert_eq!(code, 0, "the old id names the moved document: {out}");
    r.write(
        "docs/guides/gone.md",
        "---\nmoved-to: guides/nowhere\n---\n# Gone\n",
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("error SD101 unresolved-reference: `guides/nowhere` names no document"),
        "{out}"
    );
    let (code, _, err) = r.run(&["mv", "watering#schedules", "x", "--stub"]);
    assert_eq!(code, 2, "{err}");
}

#[test]
fn a_configuration_change_must_be_its_own_change() {
    let r = hygiene_project();
    r.append("spec-dna.toml", "\n[context]\nbudget = 9000\n");
    let (code, out, _) = r.run(&["check", "--base", "HEAD"]);
    assert_eq!(code, 0, "the configuration alone: {out}");
    r.append("docs/watering.md", "\nMore text.\n");
    let (code, out, _) = r.run(&["check", "--base", "HEAD"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("spec-dna.toml:1: error SD503 config-not-alone: the change edits spec-dna.toml and 1 other file (first: `docs/watering.md`)"),
        "{out}"
    );
    git(&r.dir, &["checkout", "-q", "--", "docs/watering.md"]);
    r.write("src/new.py", "x = 1\n");
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "an untracked file counts without --base: {out}");
    // The adoption: a new spec-dna.toml with the adapters is not checked.
    let fresh = Repo::empty();
    fresh.write("docs/a.md", "# A\n");
    fresh.commit("docs");
    fresh.run(&["init", "--non-interactive"]);
    let (code, out, _) = fresh.run(&["check", "--base", "HEAD"]);
    assert!(!out.contains("SD503"), "{code} {out}");
}

#[test]
fn the_adapters_of_the_base_are_read_with_the_layers_and_the_profile_of_the_base() {
    // A project that `init` made. The head only adds a layer, or only sets the
    // profile, and nothing else: the pin stays. `check --all` fails on SD502 for
    // a generated file, so the check of the commit must fail too. The base
    // findings of the adapters have the layers, the types and the profile of the
    // base, not those of the head.
    let make = || {
        let r = Repo::empty();
        r.write("docs/a.md", "# A\n\nText.\n");
        r.commit("docs");
        let (code, out, err) = r.run(&["init", "--non-interactive"]);
        assert_eq!(code, 0, "{out}{err}");
        r.commit("init");
        r
    };
    for (what, from, to) in [
        (
            "layer",
            "\n[[roots]]",
            "\n[layers.research]\ntypes = [\"research\"]\n\n[[roots]]",
        ),
        ("profile", "profile = \"standard\"", "profile = \"lite\""),
    ] {
        let r = make();
        let text = r.read("spec-dna.toml");
        assert!(text.contains(from), "{what}: {text}");
        r.write("spec-dna.toml", &text.replacen(from, to, 1));
        let (all, out, err) = r.run(&["check", "--all"]);
        let all_errors = out.matches(": error SD50").count();
        assert_eq!(all, 1, "{what}: {out}{err}");
        assert!(all_errors > 0, "{what}: {out}{err}");
        let (code, out, err) = r.run(&["check"]);
        let new = out.matches(": error SD50").count();
        assert_eq!(new, all_errors, "{what}: every error is new: {out}{err}");
        assert_eq!(code, 1, "{what}: {out}{err}");
        // Guard: a comment alone gives nothing new.
        let r = make();
        let text = r.read("spec-dna.toml");
        r.write("spec-dna.toml", &format!("{text}\n# a comment\n"));
        let (code, out, err) = r.run(&["check"]);
        assert!(out.contains("0 new errors"), "{what}: {out}{err}");
        assert_eq!(code, 0, "{what}: {out}{err}");
    }
}

#[test]
fn ids_of_research_roots_have_the_root_as_namespace() {
    let r = hygiene_project();
    let (code, out, _) = r.run(&["check", "--all", "--json"]);
    assert_eq!(
        code, 0,
        "no SD201 for the same slug in 2 reference roots: {out}"
    );
    assert!(
        out.contains("\"id\":\"drafts/irrigation\"")
            && out.contains("\"id\":\"minutes/irrigation\""),
        "{out}"
    );
    let (code, out, _) = r.run(&["show", "drafts/harvest"]);
    assert_eq!(code, 0, "{out}");
    // The id of 0.2 stays a fallback name if it names one document.
    let (code, out, _) = r.run(&["show", "harvest"]);
    assert_eq!(code, 0, "{out}");
    let (code, _, _) = r.run(&["show", "irrigation"]);
    assert_eq!(code, 5, "two documents had the id `irrigation`");
}

#[test]
fn a_diagnostic_that_moves_with_a_section_is_not_new() {
    let r = hygiene_project();
    r.write(
        "docs/guides/greenhouse.md",
        &r.read("docs/guides/greenhouse.md")
            .replace("Read the meter.", "Read the meter. See [[nowhere/doc]]."),
    );
    r.commit("an old broken reference");
    let (code, out, err) = r.run(&["mv", "guides/greenhouse#closing", "guides/closing"]);
    assert_eq!(code, 0, "{err}{out}");
    git(&r.dir, &["add", "-A"]);
    let (code, out, _) = r.run(&["check", "--base", "HEAD"]);
    assert_eq!(code, 0, "the error was in the base: {out}");
    assert!(out.contains("0 new errors"), "{out}");
}

#[test]
fn new_names_the_placeholder_form_that_the_templates_use() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n",
    );
    let (code, out, err) = r.run(&["new", "requirements", "loans"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("replace each {{...}} placeholder"), "{out}");
    assert!(!out.contains("<placeholder>"), "{out}");
    // The text of the message is true: the template has `{{...}}` placeholders.
    assert!(r.read("docs/requirements/loans.md").contains("{{"));
}

#[test]
fn a_placeholder_key_gives_sd306_and_not_sd203() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n",
    );
    r.write(
        "docs/loans.md",
        "# Loans\n\n## Requirements\n\n- **{{key}}**: The {{system}} SHALL lend a book for 14 days.\n- **BadKey**: The service SHALL renew a loan once.\n",
    );
    r.commit("start");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("SD306 placeholder-left"), "{out}");
    // A key that is not a placeholder still gives SD203.
    assert!(out.contains("SD203 key-format"), "{out}");
    assert!(!out.contains("requirement key `{{key}}`"), "{out}");
}

#[test]
fn how_many_is_not_a_vague_term() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\nprofile = \"strict\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n",
    );
    r.write(
        "docs/loans.md",
        "# Loans\n\n## Requirements\n\n- **count**: The log SHALL record how many loans the reader holds.\n- **bulk**: The service SHALL lend many books.\n",
    );
    r.commit("start");
    let (_, out, _) = r.run(&["check", "--all", "--lint"]);
    assert!(out.contains("SD804") && out.contains("many"), "{out}");
    assert_eq!(out.matches("warning SD804").count(), 1, "{out}");
    assert!(out.contains("`bulk`: vague term `many`"), "{out}");
}

fn answers_file(r: &Repo, name: &str, text: &str) -> PathBuf {
    let p = r.dir.join(format!("../answers-{name}.toml"));
    fs::write(&p, text).unwrap();
    p
}

#[test]
fn init_dry_run_shows_the_diff_that_the_real_run_writes() {
    let r = Repo::empty();
    r.write("AGENTS.md", "# Rules\n\nOwn text.\n");
    r.write(
        ".pre-commit-config.yaml",
        "repos:\n  - repo: https://example.org/hooks\n    rev: v1\n    hooks:\n      - id: x\n",
    );
    r.commit("start");
    let answers = answers_file(
        &r,
        "dry-diff",
        "adapters = [\"agents-md\", \"skill\"]\nci = \"none\"\nhook = \"pre-commit\"\n",
    );
    let a = answers.to_str().unwrap();
    let (code, dry, err) = r.run(&["init", "--dry-run", "--answers", a]);
    assert_eq!(code, 0, "{dry}{err}");
    assert!(dry.contains("dry run: nothing written"), "{dry}");
    for want in [
        "--- a/AGENTS.md\n+++ b/AGENTS.md\n",
        "--- a/.pre-commit-config.yaml\n+++ b/.pre-commit-config.yaml\n",
        "--- /dev/null\n+++ b/.claude/skills/spec-dna/SKILL.md\n",
        "+      - id: spec-dna\n",
        "+        entry: spec-dna check --staged\n",
        "+<!-- spec-dna:begin skill ",
    ] {
        assert!(dry.contains(want), "{want}:\n{dry}");
    }
    // The dry run wrote nothing.
    assert_eq!(r.read("AGENTS.md"), "# Rules\n\nOwn text.\n");
    assert!(!r.dir.join("spec-dna.toml").exists());
    assert!(!r.dir.join(".claude").exists());
    // Each added line of the diff is in the file that the real run writes.
    let (code, out, err) = r.run(&["init", "--answers", a]);
    let _ = fs::remove_file(&answers);
    assert_eq!(code, 0, "{out}{err}");
    let mut path = String::new();
    let mut checked = 0;
    for line in dry.lines() {
        if let Some(p) = line.strip_prefix("+++ b/") {
            path = p.to_string();
        } else if let Some(added) = line.strip_prefix('+')
            && !path.is_empty()
        {
            assert!(r.read(&path).contains(added), "{path}: {added}");
            checked += 1;
        }
    }
    assert!(checked > 10, "{checked}");
}

#[test]
fn init_dry_run_of_the_adapters_shows_the_diff_too() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n",
    );
    r.write("AGENTS.md", "# Rules\n");
    r.commit("start");
    let (code, out, err) = r.run(&["init", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("would change AGENTS.md"), "{out}");
    assert!(out.contains("--- a/AGENTS.md\n+++ b/AGENTS.md\n"), "{out}");
    assert!(
        out.contains("+++ b/.claude/skills/spec-dna/SKILL.md"),
        "{out}"
    );
    assert!(!r.dir.join(".claude").exists());
}

#[test]
fn init_preview_shows_how_each_answer_was_applied() {
    let r = Repo::empty();
    let answers = answers_file(
        &r,
        "resolved",
        "profile = \"strict\"\ngraph = \"default\"\nareas = [\"valves\", \"sensors\"]\nbudgets = \"relaxed\"\nadapters = [\"skill\"]\nci = \"none\"\nhook = \"none\"\n",
    );
    let (code, out, err) = r.run(&["init", "--dry-run", "--answers", answers.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}{err}");
    let shown = out.split("--- spec-dna.toml ---").next().unwrap();
    for want in [
        "How the answers were applied:",
        "  1. profile: strict (changed from standard) -> profile = \"strict\"",
        // The default graph has the layer `summaries` in `strict` (design
        // 0.8.0, D50), so 11 tables. It had 10 before slice S8a.
        "  2. layer graph: default (changed from small) -> 11 [layers.*] tables",
        "  3. areas of requirements: valves, sensors (changed from none) -> areas = [\"valves\", \"sensors\"]",
        "  6. evidence policy and link style: profile, both (default, writes nothing)",
        "  7. normative language and heading aliases: en; outcome: -; amendments: - (default, writes nothing)",
        "  8. mapping: 1 root: docs (mixed, no default type; 0 documents) (default) -> 1 [[roots]] table(s)",
        "  9. budget level: relaxed (changed from default) -> [budgets.<type>] tables",
        "  10. agent adapters: skill (changed from agents-md, claude-md, skill) -> .claude/skills/spec-dna/SKILL.md",
        "  11. CI step, hook and base branch: none, none, main (default, writes nothing)",
        "  12. agent harness: lean (default) -> [harness] level = \"lean\", ",
        "  13. harness models: orchestrator=opus:xhigh verifier=opus:high ",
    ] {
        assert!(shown.contains(want), "{want}:\n{shown}");
    }
    // The block comes before the configuration.
    assert!(out.find("How the answers").unwrap() < out.find("--- spec-dna.toml ---").unwrap());
    // `--json` has the same answers and the diffs.
    let (code, json, err) = r.run(&[
        "init",
        "--dry-run",
        "--json",
        "--answers",
        answers.to_str().unwrap(),
    ]);
    let _ = fs::remove_file(&answers);
    assert_eq!(code, 0, "{json}{err}");
    assert!(
        json.contains("\"answers\":[{\"number\":1,\"name\":\"profile\""),
        "{json}"
    );
    assert!(json.contains("\"is_default\":true"), "{json}");
    assert!(json.contains("\"diff\":\"--- /dev/null"), "{json}");
}

#[test]
fn proposed_on_a_draft_type_points_to_draft() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n",
    );
    r.write(
        "docs/invariants/water.md",
        "---\ntype: rule\nstatus: proposed\n---\n# Water\n\n## Rules\n\n- **units**: The system SHALL store amounts in minor units.\n",
    );
    r.write(
        "docs/decisions/pump.md",
        "---\ntype: decision\nstatus: proposed\n---\n# Pump\n\n## Decision Outcome\n\nUse the small pump.\n",
    );
    r.commit("start");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("error SD304 status-invalid: `proposed` is not a status of type `rule` (draft, active, deprecated, superseded, retired); use `draft` for a proposal, or map `proposed` to it with `status-map`"),
        "{out}"
    );
    // A decision has `proposed`, so it gets no error and no hint.
    assert_eq!(out.matches("SD304 status-invalid").count(), 1, "{out}");
}

/// The 0.5 type names and the types that replace them. `spec` is a name of
/// 0.6 too, so it has no hint.
const OLD_TYPES: [(&str, &str); 7] = [
    ("contract", "interface"),
    ("invariant", "rule"),
    ("guide", "procedure"),
    ("runbook", "procedure"),
    ("change", "intent"),
    ("note", "research"),
    ("reference", "research"),
];

#[test]
fn a_type_of_0_5_in_the_configuration_names_the_new_type() {
    let r = Repo::empty();
    let root = "[[roots]]\npath = \"docs\"\n";
    for (old, new) in OLD_TYPES {
        let cases = [
            format!("types = [\"{old}\"]\n{root}"),
            format!("[[roots]]\npath = \"docs\"\ntype = \"{old}\"\n"),
            format!("{root}default-type = \"{old}\"\n"),
            format!("[budgets.{old}]\nsoft = 1\nhard = 2\n{root}"),
            format!("[conventions]\n{old} = [\"README.md\"]\n{root}"),
            format!("{root}required-sections = {{ {old} = [\"Steps\"] }}\n"),
            format!("{root}amendment-sections = {{ {old} = [\"Notes\"] }}\n"),
            format!("{root}history-sections = {{ {old} = [\"Notes\"] }}\n"),
            format!("{root}companion-sections = {{ {old} = [\"Notes\"] }}\n"),
            format!("{root}live-sections = {{ {old} = [\"Notes\"] }}\n"),
        ];
        for case in cases {
            r.write("spec-dna.toml", &format!("spec-dna = \"0.1.0\"\n{case}"));
            let (code, _, err) = r.run(&["check", "--all"]);
            assert_eq!(code, 3, "{case}\n{err}");
            assert!(
                err.contains(&format!("`{old}`")) && err.contains(&format!("`{new}` replaces it")),
                "{case}\n{err}"
            );
        }
    }
}

#[test]
fn a_type_of_0_5_in_the_front_matter_gives_sd303_with_the_new_type() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"active\"\n",
    );
    for (old, _) in OLD_TYPES {
        r.write(
            &format!("docs/{old}.md"),
            &format!("---\ntype: {old}\n---\n# Old\n"),
        );
    }
    r.commit("start");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    for (old, new) in OLD_TYPES {
        let want = format!(
            "docs/{old}.md:2: error SD303 type-invalid: unknown type `{old}`; `{new}` replaces it from 0.6; use one of "
        );
        assert!(out.contains(&want), "{want}\n{out}");
    }
}

#[test]
fn a_status_of_0_5_on_an_intent_names_the_new_status() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"active\"\n",
    );
    for status in ["proposed", "rejected", "done"] {
        r.write(
            &format!("docs/intent/{status}/intent.md"),
            &format!("---\ntype: intent\nstatus: {status}\n---\n# I\n\n## Intent\n\nText.\n"),
        );
    }
    r.commit("start");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 1, "{out}");
    for (status, hint) in [
        ("proposed", "use `draft` for a proposal"),
        ("rejected", "use `closed`"),
        ("done", "a finished change is a `research` document"),
    ] {
        let line = out
            .lines()
            .find(|l| l.starts_with(&format!("docs/intent/{status}/intent.md:3: error SD304")))
            .unwrap_or_else(|| panic!("{status}: {out}"));
        assert!(
            line.contains("(draft, accepted, closed)") && line.contains(hint),
            "{line}"
        );
    }
}

#[test]
fn new_names_the_new_type_for_a_type_of_0_5() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\n",
    );
    let (code, _, err) = r.run(&["new", "contract", "x"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("use `new interface`"), "{err}");
    let (code, _, err) = r.run(&["new", "change", "x"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("use `new intent`"), "{err}");
    assert!(!r.dir.join("docs").exists());
    // The new names work. The place gives the type, so the file has no
    // `type:` line. The files of a change go into one folder.
    for (ty, id, path) in [
        ("interface", Some("x"), "docs/interfaces/x.md"),
        ("intent", Some("x"), "docs/intent/x/intent.md"),
        ("spec", Some("x"), "docs/intent/x/spec.md"),
        ("plan", Some("x"), "docs/intent/x/plan.md"),
        ("product", None, "docs/product.md"),
    ] {
        let mut args = vec!["new", ty];
        args.extend(id);
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 0, "{ty}: {out}{err}");
        assert!(
            out.starts_with(&format!("wrote {path} ({ty} template)")),
            "{out}"
        );
        assert!(!r.read(path).contains("type:"), "{ty}");
        let (_, json, _) = r.run(&["check", "--all", "--json"]);
        assert!(
            json.contains(&format!("\"path\":\"{path}\",\"type\":\"{ty}\"")),
            "{ty}: {json}"
        );
    }
}

#[test]
fn the_statuses_of_an_intent_a_spec_and_a_plan_move_forward_only() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"active\"\n",
    );
    let files = [
        (
            "docs/intent/a/intent.md",
            "intent",
            "accepted",
            "draft",
            "## Intent",
        ),
        (
            "docs/intent/b/intent.md",
            "intent",
            "closed",
            "accepted",
            "## Intent",
        ),
        (
            "docs/intent/a/spec.md",
            "spec",
            "approved",
            "draft",
            "## Delta",
        ),
        (
            "docs/intent/a/plan.md",
            "plan",
            "approved",
            "draft",
            "## Files",
        ),
    ];
    let doc = |ty: &str, status: &str, heading: &str| {
        format!("---\ntype: {ty}\nstatus: {status}\n---\n# T\n\n{heading}\n\nText.\n")
    };
    for (path, ty, base, _, heading) in files {
        r.write(path, &doc(ty, base, heading));
    }
    r.commit("start");
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    for (path, ty, _, head, heading) in files {
        r.write(path, &doc(ty, head, heading));
    }
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(
        out.matches("error SD401 status-transition").count(),
        4,
        "{out}"
    );
    // A step forward is allowed.
    git(&r.dir, &["checkout", "-q", "--", "."]);
    r.write(
        "docs/intent/a/intent.md",
        &doc("intent", "closed", "## Intent"),
    );
    r.write("docs/intent/c/spec.md", &doc("spec", "draft", "## Delta"));
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_deleted_intent_gives_no_sd202_but_a_research_document_does() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"active\"\n",
    );
    for status in ["closed", "accepted"] {
        r.write(
            &format!("docs/intent/{status}/intent.md"),
            &format!("---\ntype: intent\nstatus: {status}\n---\n# I\n\n## Intent\n\nText.\n"),
        );
    }
    r.write(
        "docs/research.md",
        "---\ntype: research\n---\n# R\n\nText.\n",
    );
    r.commit("start");
    for f in ["intent/closed/intent", "intent/accepted/intent", "research"] {
        fs::remove_file(r.dir.join(format!("docs/{f}.md"))).unwrap();
    }
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    // The layer decides: the `intent` layer is `until-finished`, so no status
    // of an intent matters. A `research` document is in a `forever` layer.
    assert!(
        out.contains("SD202 id-removed: `research` was removed"),
        "{out}"
    );
    assert_eq!(out.matches("error SD202").count(), 1, "{out}");
}

#[test]
fn a_closed_pipe_is_a_normal_exit() {
    use std::process::Stdio;
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n",
    );
    r.write(
        "docs/loans.md",
        "# Loans\n\n## Requirements\n\n- **term**: The library SHALL lend a book for 14 days.\n",
    );
    r.commit("start");
    for (args, want) in [
        (vec!["check", "--all", "--json"], 0),
        (vec!["check", "--all"], 0),
        (vec!["--help"], 0),
    ] {
        // The reader of stdout is gone before the command starts.
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let out = Command::new(BIN)
            .args(&args)
            .current_dir(&r.dir)
            .stdout(Stdio::from(writer))
            .output()
            .expect("binary runs");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(want), "{args:?}: {err}");
        assert!(err.is_empty(), "{args:?}: {err}");
    }
    // The gate keeps its own result: an error still gives exit 1.
    r.write("docs/loans.md", "# Loans\n\nSee [[nowhere/doc]].\n");
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let out = Command::new(BIN)
        .args(["check", "--all", "--json"])
        .current_dir(&r.dir)
        .stdout(Stdio::from(writer))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stderr.is_empty());
}

#[test]
fn lint_runs_in_the_standard_profile_and_never_fails_the_gate() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n",
    );
    r.write(
        "docs/loans.md",
        "# Loans\n\n## Requirements\n\n- **bulk**: The service SHALL lend many books.\n",
    );
    r.commit("start");
    // Without `--lint`, the standard profile prints no lint finding.
    let (code, plain, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{plain}");
    assert!(!plain.contains("SD804"), "{plain}");
    // With `--lint`, the lint runs and lists the finding. The gate is the same.
    let (code, out, _) = r.run(&["check", "--all", "--lint"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("docs/loans.md:5: warning SD804 vague-term: `bulk`: vague term `many`"),
        "{out}"
    );
    let (code, json, _) = r.run(&["check", "--all", "--lint", "--json"]);
    assert_eq!(code, 0, "{json}");
    assert!(json.contains("\"ok\":true"), "{json}");
    assert!(json.contains("\"code\":\"SD804\""), "{json}");
    // A finding that is in the base is not new.
    let (code, out, _) = r.run(&["check", "--lint"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD804"), "{out}");
    // A new finding is listed, and it still does not fail the gate.
    r.append(
        "docs/loans.md",
        "- **fast**: The service SHALL answer fast.\n",
    );
    let (code, out, _) = r.run(&["check", "--lint"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("SD804") && out.contains("`fast`"), "{out}");
    // The output without `--lint` is the same as before.
    let (_, again, _) = r.run(&["check", "--all"]);
    assert_eq!(plain, again);
}

#[test]
fn an_accepted_decision_that_links_an_intent_gets_sd611() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n",
    );
    r.write(
        "docs/intent/rollout/intent.md",
        "---\ntype: intent\nstatus: draft\n---\n# Rollout\n\n## Intent\n\nMove the pump.\n",
    );
    let decision = |body: &str, front: &str| {
        format!(
            "---\ntype: decision\nstatus: accepted\n{front}---\n# Pump\n\n## Decision Outcome\n\nUse the small pump.{body}\n"
        )
    };
    r.write(
        "docs/decisions/pump.md",
        &decision(" See [[intent/rollout/intent]].", ""),
    );
    r.commit("start");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "a warning never fails the gate: {out}");
    assert!(
        out.contains("docs/decisions/pump.md:9: warning SD611 decision-links-intent: the accepted decision links the intent `intent/rollout/intent`"),
        "{out}"
    );
    // A Markdown link to the intent file counts too, and it is one finding.
    r.write(
        "docs/decisions/pump.md",
        &decision(
            " See [[intent/rollout/intent]] and [the plan](../intent/rollout/intent.md).",
            "",
        ),
    );
    let (_, out, _) = r.run(&["check", "--all"]);
    assert_eq!(out.matches("warning SD611").count(), 1, "{out}");
    // `depends-on` counts.
    r.write(
        "docs/decisions/pump.md",
        &decision("", "depends-on: [intent/rollout/intent]\n"),
    );
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(out.contains("warning SD611"), "{out}");
    // A link in an amendment section can change, so it is allowed.
    r.write(
        "docs/decisions/pump.md",
        &decision(
            "\n\n## Amendments\n\nThe plan is in [[intent/rollout/intent]].",
            "",
        ),
    );
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD611"), "{out}");
    // A proposed decision may link a change.
    r.write(
        "docs/decisions/pump.md",
        &decision(" See [[intent/rollout/intent]].", "")
            .replace("status: accepted", "status: proposed"),
    );
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD611"), "{out}");
    // A decision that links a spec is fine, and `[rules] SD611 = "off"` works.
    r.write(
        "docs/decisions/pump.md",
        &decision(" See [[intent/rollout/intent]].", ""),
    );
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[rules]\nSD611 = \"off\"\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n",
    );
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD611"), "{out}");
}

const STAGED_CONFIG: &str = "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n";

fn staged_repo() -> Repo {
    let r = Repo::empty();
    r.write("spec-dna.toml", STAGED_CONFIG);
    r.write(
        "docs/loans.md",
        "# Loans\n\n## Requirements\n\n- **term**: The library SHALL lend a book for 14 days.\n",
    );
    r.commit("start");
    r
}

#[test]
fn staged_checks_the_index_and_not_the_working_tree() {
    let r = staged_repo();
    // A staged document links a document that is not staged.
    r.write("docs/a.md", "# A\n\nSee [[b]].\n");
    r.write("docs/b.md", "# B\n");
    git(&r.dir, &["add", "docs/a.md"]);
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "the working tree is fine: {out}");
    let (code, out, _) = r.run(&["check", "--staged"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("docs/a.md:3: error SD101 unresolved-reference: `b` names no document"),
        "{out}"
    );
    git(&r.dir, &["add", "docs/b.md"]);
    let (code, out, _) = r.run(&["check", "--staged"]);
    assert_eq!(code, 0, "{out}");
    // An edit that is not staged does not count.
    git(&r.dir, &["commit", "-q", "-m", "a and b"]);
    r.write("docs/a.md", "# A\n\nSee [[nowhere]].\n");
    let (code, _, _) = r.run(&["check"]);
    assert_eq!(code, 1);
    let (code, out, _) = r.run(&["check", "--staged"]);
    assert_eq!(code, 0, "{out}");
    // An untracked document does not count, and `--all` and `--json` work.
    r.write("docs/c.md", "# C\n\nSee [[nowhere]].\n");
    let (code, out, _) = r.run(&["check", "--staged", "--all", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("\"documents\":[") && !out.contains("docs/c.md"),
        "{out}"
    );
}

#[test]
fn staged_reads_the_configuration_of_the_index() {
    let r = staged_repo();
    // The configuration on disk is broken, and the index has a good one.
    r.write("spec-dna.toml", "this is not toml [");
    let (code, _, _) = r.run(&["check"]);
    assert_eq!(code, 3);
    let (code, out, err) = r.run(&["check", "--staged"]);
    assert_eq!(code, 0, "{out}{err}");
    // No configuration in the index is a configuration error.
    git(&r.dir, &["rm", "-q", "--cached", "spec-dna.toml"]);
    let (code, _, err) = r.run(&["check", "--staged"]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("no spec-dna.toml in the git index"), "{err}");
}

/// A project with 2 active requirements and no test, with the rule `evidence`
/// set to `rule` in `spec-dna.toml`. The base is on `main`. The branch
/// `feature` sets the rule to `error`, and changes no other file.
fn evidence_rule_repo(rule: &str) -> Repo {
    let config = |rule: &str| {
        format!(
            "profile = \"standard\"\n\n[rules]\nevidence = \"{rule}\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n"
        )
    };
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{}", config(rule)),
    );
    r.write(
        "docs/requirements/valves.md",
        "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **close**: The controller SHALL close the valve in 5 seconds.\n- **open**: The controller SHALL open the valve in 5 seconds.\n",
    );
    r.commit("base");
    git(&r.dir, &["checkout", "-q", "-b", "feature"]);
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{}", config("error")),
    );
    r
}

#[test]
fn a_rule_that_sets_a_group_up_alone_makes_its_findings_new_in_each_entry() {
    // The rule `evidence` goes from "off" to "error": the base read with its
    // own rule has no SD608, so the 2 findings of the head are new.
    let n = |out: &str| out.matches("error SD608 ").count();
    let r = evidence_rule_repo("off");
    let (code, out, err) = r.run(&["check"]);
    assert_eq!((code, n(&out)), (1, 2), "plain: {out}{err}");
    git(&r.dir, &["add", "spec-dna.toml"]);
    let (code, out, err) = r.run(&["check", "--staged"]);
    assert_eq!((code, n(&out)), (1, 2), "--staged: {out}{err}");
    r.commit("chore: the rule");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!((code, n(&out)), (1, 2), "--base: {out}{err}");
    // A rule that does not change the severity of a finding adds nothing new.
    let r = evidence_rule_repo("error");
    r.commit("chore: no change of the rule");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_rule_that_raises_a_warning_to_an_error_alone_makes_it_new_in_each_entry() {
    // The base has SD608 as a warning, and the head only raises the rule to
    // "error". The fingerprint is the same, but a head error that the base has
    // only as a warning is new (ADR 0001, the amendment of 2026-11-30).
    let n = |out: &str| out.matches("error SD608 ").count();
    let r = evidence_rule_repo("warning");
    let (code, out, err) = r.run(&["check"]);
    assert_eq!((code, n(&out)), (1, 2), "plain: {out}{err}");
    git(&r.dir, &["add", "spec-dna.toml"]);
    let (code, out, err) = r.run(&["check", "--staged"]);
    assert_eq!((code, n(&out)), (1, 2), "--staged: {out}{err}");
    r.commit("chore: the rule");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!((code, n(&out)), (1, 2), "--base: {out}{err}");
    // With no change of `spec-dna.toml`, a base error stays old.
    let r = evidence_rule_repo("error");
    r.commit("chore: no change of the rule");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn staged_stops_on_unmerged_paths() {
    let r = staged_repo();
    let oid = |text: &str| {
        let mut child = Command::new("git")
            .arg("-C")
            .arg(&r.dir)
            .args(["hash-object", "-w", "--stdin"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
        String::from_utf8(child.wait_with_output().unwrap().stdout)
            .unwrap()
            .trim()
            .to_string()
    };
    let (one, two) = (oid("# One\n"), oid("# Two\n"));
    let mut child = Command::new("git")
        .arg("-C")
        .arg(&r.dir)
        .args(["update-index", "--index-info"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        let input = format!("100644 {one} 2\tdocs/x.md\n100644 {two} 3\tdocs/x.md\n");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    }
    assert!(child.wait().unwrap().success());
    let (code, _, err) = r.run(&["check", "--staged"]);
    assert_eq!(code, 4, "{err}");
    assert!(err.contains("unmerged paths (first: `docs/x.md`)"), "{err}");
}

#[test]
fn staged_gives_the_drift_of_the_index() {
    let r = Repo::empty();
    r.write("spec-dna.toml", STAGED_CONFIG);
    r.write("src/old.py", "def old():\n    pass\n");
    r.write(
        "docs/loans.md",
        "# Loans\n\n## Requirements\n\n- **term**: The library SHALL lend a book for 14 days. See `src/old.py`.\n",
    );
    r.commit("start");
    // The file is deleted in the working tree only: the index still has it.
    fs::remove_file(r.dir.join("src/old.py")).unwrap();
    let (_, out, _) = r.run(&["check", "--staged"]);
    assert!(!out.contains("SD606"), "{out}");
    let (_, out, _) = r.run(&["check"]);
    assert!(out.contains("SD606"), "{out}");
    // The deletion is staged: the committed tree would cite a removed file.
    git(&r.dir, &["add", "-A"]);
    let (code, out, _) = r.run(&["check", "--staged"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("warning SD606"), "{out}");
}

#[test]
fn the_hook_of_init_blocks_a_commit_that_the_committed_tree_fails() {
    let r = staged_repo();
    let hook = r.dir.join(".git/hooks/pre-commit");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, format!("#!/bin/sh\nexec \"{BIN}\" check --staged\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    r.write("docs/a.md", "# A\n\nSee [[b]].\n");
    r.write("docs/b.md", "# B\n");
    git_status(&r, &["add", "docs/a.md"]);
    // The working tree passes, and the commit would fail SD101.
    let (code, _, _) = r.run(&["check"]);
    assert_eq!(code, 0);
    assert!(!git_status(&r, &["commit", "-q", "-m", "a"]));
    // `git commit <path>` and `git commit -a` check what they record.
    assert!(!git_status(&r, &["commit", "-q", "-m", "a", "docs/a.md"]));
    git(&r.dir, &["add", "docs/b.md"]);
    assert!(git_status(&r, &["commit", "-q", "-m", "a and b"]));
    r.write("docs/a.md", "# A\n\nSee [[nowhere]].\n");
    assert!(!git_status(&r, &["commit", "-q", "-a", "-m", "break"]));
}

/// Runs git with the hooks on, and returns true if it succeeds.
fn git_status(r: &Repo, args: &[&str]) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(&r.dir)
        .args(["-c", "commit.gpgsign=false", "-c", "user.name=Test"])
        .args(["-c", "user.email=test@example.org"])
        .args(args)
        .output()
        .unwrap()
        .status
        .success()
}

const TYPOS_NOTE: &str = "note: the pre-commit hook `typos` can rewrite the 16-digit hashes of the spec-dna markers (`h:<hash>`) and of the lines `tree` and `brief` of `acceptance.toml`. A changed hash makes `check` fail. Under `[default]` in _typos.toml, add this line, or replace the line `extend-ignore-re` that you have (a second line with that key stops `typos`): extend-ignore-re = ['(?:h:|@|tree = \"|brief = \")[0-9a-f]{16}\\b'] (docs/init.md#spell-checkers)";

const TYPOS_HOOK: &str =
    "repos:\n  - repo: https://example.org/typos\n    rev: v1\n    hooks:\n      - id: typos\n";

#[test]
fn init_notes_a_typos_hook_that_can_rewrite_the_hashes() {
    let r = Repo::empty();
    r.write(".pre-commit-config.yaml", TYPOS_HOOK);
    r.commit("start");
    // Each mode prints the note once: a preview, a write and `--reconfigure`.
    let (code, out, err) = r.run(&["init", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out.matches(TYPOS_NOTE).count(), 1, "{out}");
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out.matches(TYPOS_NOTE).count(), 1, "{out}");
    r.commit("init");
    let (code, out, err) = r.run(&["init", "--reconfigure", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out.matches(TYPOS_NOTE).count(), 1, "{out}");
    // A project that has a `spec-dna.toml` and no `--reconfigure` updates the
    // adapters only, and it prints the note too.
    let (code, out, err) = r.run(&["init", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out.matches(TYPOS_NOTE).count(), 1, "{out}");
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out.matches(TYPOS_NOTE).count(), 1, "{out}");
}

#[test]
fn init_gives_no_typos_note_for_a_guard_or_another_checker() {
    for (name, files) in [
        (
            "the pattern in _typos.toml",
            vec![
                (".pre-commit-config.yaml", TYPOS_HOOK),
                (
                    "_typos.toml",
                    "[default]\nextend-ignore-re = ['(?:h:|@|tree = \"|brief = \")[0-9a-f]{16}\\b']\n",
                ),
            ],
        ),
        (
            "the pattern of any 16-digit word",
            vec![
                (".pre-commit-config.yaml", TYPOS_HOOK),
                (
                    "_typos.toml",
                    "[default]\nextend-ignore-re = [\"\\\\b[0-9a-f]{16}\\\\b\"]\n",
                ),
            ],
        ),
        (
            "codespell",
            vec![(
                ".pre-commit-config.yaml",
                "repos:\n  - repo: https://example.org/codespell\n    rev: v1\n    hooks:\n      - id: codespell\n",
            )],
        ),
        (
            "a typos file with no hook",
            vec![("_typos.toml", "[default]\n")],
        ),
    ] {
        let r = Repo::empty();
        for (path, text) in files {
            r.write(path, text);
        }
        r.commit("start");
        let (code, out, err) = r.run(&["init", "--dry-run"]);
        assert_eq!(code, 0, "{name}: {out}{err}");
        assert!(!out.contains("`typos`"), "{name}: {out}");
    }
}

/// The pattern of 0.8.1 does not cover the lines `tree` and `brief` of an
/// acceptance record, so a project that has it gets the note again.
#[test]
fn init_notes_a_typos_hook_whose_pattern_misses_the_record_lines() {
    let r = Repo::empty();
    r.write(".pre-commit-config.yaml", TYPOS_HOOK);
    r.write(
        "_typos.toml",
        "[default]\nextend-ignore-re = ['(?:h:|@)[0-9a-f]{16}\\b']\n",
    );
    r.commit("start");
    let (code, out, err) = r.run(&["init", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out.matches(TYPOS_NOTE).count(), 1, "{out}");
}

#[test]
fn init_upgrades_the_hook_that_0_4_1_wrote() {
    let r = Repo::empty();
    r.write("spec-dna.toml", STAGED_CONFIG);
    r.write(
        ".pre-commit-config.yaml",
        "repos:\n  - repo: https://example.org/hooks\n    rev: v1\n    hooks:\n      - id: x\n  - repo: local\n    hooks:\n      - id: spec-dna\n        name: spec-dna check\n        entry: spec-dna check\n        language: system\n        pass_filenames: false\n        always_run: true\n",
    );
    r.write(".husky/pre-commit", "npm test\nspec-dna check\n");
    r.commit("start");
    let (code, out, err) = r.run(&["init", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("-        entry: spec-dna check\n+        entry: spec-dna check --staged\n"),
        "{out}"
    );
    assert!(
        out.contains("-spec-dna check\n+spec-dna check --staged\n"),
        "{out}"
    );
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    let pc = r.read(".pre-commit-config.yaml");
    assert!(
        pc.contains("        entry: spec-dna check --staged\n"),
        "{pc}"
    );
    assert!(pc.contains("      - id: x\n"), "{pc}");
    assert_eq!(
        r.read(".husky/pre-commit"),
        "npm test\nspec-dna check --staged\n"
    );
    // A second run changes nothing, and a hook with other text stays.
    let (_, out, _) = r.run(&["init", "--dry-run"]);
    assert!(!out.contains("pre-commit"), "{out}");
    r.write(
        ".pre-commit-config.yaml",
        &pc.replace(
            "entry: spec-dna check --staged",
            "entry: spec-dna check --base main",
        ),
    );
    let (_, out, _) = r.run(&["init", "--dry-run"]);
    assert!(!out.contains("pre-commit-config"), "{out}");
}

#[test]
fn staged_leaves_out_a_path_that_is_marked_with_intent_to_add() {
    let r = staged_repo();
    r.write("docs/n.md", "# N\n");
    git(&r.dir, &["add", "-N", "docs/n.md"]);
    r.write("docs/m.md", "# M\n\nSee [[n]].\n");
    git(&r.dir, &["add", "docs/m.md"]);
    // A commit would leave `n.md` out, so `m.md` links a missing document.
    let (code, out, _) = r.run(&["check", "--staged"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("SD101"), "{out}");
    // An empty file that is staged is part of the commit.
    r.write("docs/e.md", "");
    git(&r.dir, &["add", "docs/e.md"]);
    r.write("docs/m.md", "# M\n\nSee [[e]].\n");
    git(&r.dir, &["add", "docs/m.md"]);
    let (code, out, _) = r.run(&["check", "--staged"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn the_dry_run_diff_shows_line_endings_and_the_final_newline() {
    let r = Repo::empty();
    r.write("spec-dna.toml", STAGED_CONFIG);
    r.commit("start");
    // An old file with CRLF and no final newline: the generated line differs
    // from it in more than the text.
    fs::write(r.dir.join("AGENTS.md"), "# Rules\r\nOwn text.").unwrap();
    let (code, out, err) = r.run(&["init", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("-Own text.\n\\ No newline at end of file\n"),
        "{out}"
    );
    // A skill that differs only in its line endings gives a diff with lines.
    let (code, _, _) = r.run(&["init"]);
    assert_eq!(code, 0);
    let skill = r.read(".claude/skills/spec-dna/SKILL.md");
    fs::write(
        r.dir.join(".claude/skills/spec-dna/SKILL.md"),
        skill.replace('\n', "\r\n"),
    )
    .unwrap();
    let (_, out, _) = r.run(&["init", "--dry-run"]);
    assert!(
        out.contains("would change .claude/skills/spec-dna/SKILL.md"),
        "{out}"
    );
    assert!(out.contains("@@ -"), "a header alone is not a diff: {out}");
}

#[test]
fn the_answers_say_when_a_root_changed_and_when_text_is_left_to_the_user() {
    let r = Repo::empty();
    r.write("docs/loans.md", "# Loans\n");
    r.commit("start");
    let answers = answers_file(
        &r,
        "manual",
        "hook = \"lefthook\"\nci = \"none\"\nadapters = [\"skill\"]\n",
    );
    let (code, out, err) = r.run(&["init", "--dry-run", "--answers", answers.to_str().unwrap()]);
    let _ = fs::remove_file(&answers);
    assert_eq!(code, 0, "{out}{err}");
    let shown = out.split("--- spec-dna.toml ---").next().unwrap();
    assert!(
        shown.contains("11. CI step, hook and base branch: none, lefthook, ")
            && shown.contains("-> text to add by hand"),
        "{shown}"
    );
    assert!(
        !shown.contains("lefthook, main (changed from none, none, main, writes nothing)"),
        "{shown}"
    );
}

/// A mixed root `docs` with the default graph and no `default-type`: the
/// place of a document gives its type.
fn place_project() -> Repo {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\n",
    );
    r
}

#[test]
fn mv_to_the_path_of_its_own_alias_drops_the_alias() {
    let r = place_project();
    r.write(
        "docs/old/pumps.md",
        "---\ntype: requirements\nstatus: draft\naliases:\n  - requirements/pumps\n---\n# Pumps\n\n- **flow**: The pump SHALL move 5 liters in 1 minute.\n",
    );
    r.write("docs/old/other.md", "---\ntype: research\n---\n# Other\n");
    r.commit("start");
    // Another document with the alias, or a file at the path, keeps the stop.
    let (code, _, err) = r.run(&["mv", "old/other", "requirements/pumps"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("already exists"), "{err}");
    let (code, out, err) = r.run(&["mv", "old/pumps", "requirements/pumps"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("(alias dropped: requirements/pumps)"), "{out}");
    let text = r.read("docs/requirements/pumps.md");
    assert!(
        text.starts_with("---\nstatus: draft\naliases:\n  - old/pumps\n---\n# Pumps\n"),
        "{text}"
    );
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn mv_json_names_the_dropped_alias() {
    let r = place_project();
    r.write(
        "docs/old/pumps.md",
        "---\ntype: requirements\nstatus: draft\naliases: [requirements/pumps, ADR-7]\n---\n# Pumps\n\n- **flow**: The pump SHALL move 5 liters in 1 minute.\n",
    );
    r.write("docs/old/valves.md", "---\ntype: research\n---\n# Valves\n");
    r.commit("start");
    let (code, out, err) = r.run(&["mv", "old/pumps", "requirements/pumps", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("\"alias_dropped\":\"requirements/pumps\""),
        "{out}"
    );
    assert!(
        r.read("docs/requirements/pumps.md")
            .contains("aliases:\n  - ADR-7\n  - old/pumps\n")
    );
    let (code, out, err) = r.run(&["mv", "old/valves", "notes/valves", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("\"alias_dropped\":null"), "{out}");
}

#[test]
fn mv_into_a_place_fits_the_type_and_the_status() {
    let r = place_project();
    r.write(
        "docs/old/glossary.md",
        "---\ntype: terms\nstatus: active\nowner: ops\n---\n# Glossary\n\nA pump moves water.\n",
    );
    r.write(
        "docs/old/pumps.md",
        "---\ntype: requirements\nstatus: active\n---\n# Pumps\n\n- **flow**: The pump SHALL move 5 liters in 1 minute.\n",
    );
    r.write(
        "docs/old/plan-big.md",
        "---\ntype: research\n---\n# Big plan\n\nA text.\n",
    );
    r.write(
        "docs/intent/big/intent.md",
        "---\nstatus: accepted\nclass: routine\n---\n# Big\n\nThe plan.\n",
    );
    r.write(
        "docs/requirements/x.md",
        "---\nstatus: draft\n---\n# X\n\n- **x-key**: The pump SHALL stop in 1 second.\n",
    );
    r.commit("start");
    // A top file: neither `type` nor `status` stays, and `owner` stays.
    let (code, out, err) = r.run(&["mv", "old/glossary", "docs/terms.md"]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("docs/terms.md");
    assert!(
        !text.contains("type:") && !text.contains("status:"),
        "{text}"
    );
    assert!(text.contains("owner: ops"), "{text}");
    assert!(out.contains("status: active"), "the output names it: {out}");
    // The folder of a layer: the status of the type stays, the type goes.
    let (code, out, err) = r.run(&["mv", "old/pumps", "docs/requirements/pumps.md"]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("docs/requirements/pumps.md");
    assert!(!text.contains("type:"), "{text}");
    assert!(text.contains("status: active"), "{text}");
    // An intent to a top file: the type changes, and the output names it.
    let (code, out, err) = r.run(&["mv", "intent/big/intent", "docs/roadmap.md"]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("docs/roadmap.md");
    assert!(
        !text.contains("type:") && !text.contains("status:"),
        "{text}"
    );
    assert!(text.contains("class: routine"), "{text}");
    assert!(
        out.contains("type: intent -> roadmap (the place gives the type)"),
        "{out}"
    );
    assert!(out.contains("status: accepted"), "{out}");
    // A document with requirements cannot go to a type that has none.
    let before = r.read("docs/requirements/pumps.md");
    let (code, out, err) = r.run(&["mv", "requirements/pumps", "docs/questions.md"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        err.contains("holds no requirements") && err.contains("spec-dna mv requirements/pumps#"),
        "{err}"
    );
    assert_eq!(r.read("docs/requirements/pumps.md"), before);
    assert!(!r.dir.join("docs/questions.md").exists());
    // A place with no type: the type of the old place becomes a line.
    let (code, out, err) = r.run(&["mv", "requirements/x", "docs/notes/x.md"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.read("docs/notes/x.md")
            .starts_with("---\ntype: requirements\n"),
        "{}",
        r.read("docs/notes/x.md")
    );
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn mv_writes_the_first_status_when_the_new_type_does_not_accept_the_old_one() {
    let r = place_project();
    r.write(
        "docs/old/pumps.md",
        "---\ntype: requirements\nstatus: deprecated\n---\n# Pumps\n\nA text.\n",
    );
    r.write(
        "docs/old/lore.md",
        "---\ntype: requirements\nstatus: active\n---\n# Lore\n\nA text.\n",
    );
    r.commit("start");
    let (code, out, err) = r.run(&["mv", "old/pumps", "docs/decisions/pumps.md"]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("docs/decisions/pumps.md");
    assert!(text.contains("status: proposed"), "{text}");
    assert!(!text.contains("type:"), "{text}");
    assert!(
        out.contains("type: requirements -> decision")
            && out.contains("status: deprecated -> proposed"),
        "{out}"
    );
    let (code, out, err) = r.run(&["mv", "old/lore", "docs/intent/lore/intent.md"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.read("docs/intent/lore/intent.md")
            .contains("status: draft"),
        "{}",
        r.read("docs/intent/lore/intent.md")
    );
}

#[test]
fn mv_keeps_the_type_line_in_a_root_of_one_type() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ntype = \"requirements\"\nstatus = \"active\"\n",
    );
    r.write(
        "docs/a/pumps.md",
        "---\ntype: requirements\nstatus: active\n---\n# Pumps\n\n- **flow**: The pump SHALL move 5 liters in 1 minute.\n",
    );
    r.commit("start");
    let (code, out, err) = r.run(&["mv", "a/pumps", "b/pumps"]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("docs/b/pumps.md");
    assert!(
        text.starts_with("---\ntype: requirements\nstatus: active\n"),
        "{text}"
    );
}

#[test]
fn mv_removes_the_folder_that_it_leaves_empty() {
    let r = place_project();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\n[[roots]]\npath = \"other\"\ntype = \"research\"\n",
    );
    r.write(
        "docs/old/deep/pumps.md",
        "---\ntype: research\n---\n# Pumps\n",
    );
    r.write("docs/old/keep.md", "---\ntype: research\n---\n# Keep\n");
    r.write("docs/busy/x.md", "---\ntype: research\n---\n# X\n");
    r.write("docs/busy/scratch.tmp", "scratch\n");
    r.write(".gitignore", "*.tmp\n");
    r.write("other/only/y.md", "# Y\n");
    r.commit("start");
    // The folder of the only document goes, and so does its empty parent.
    let (code, out, err) = r.run(&["mv", "old/deep/pumps", "notes/pumps"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.dir.join("docs/old/deep").exists());
    assert!(
        r.dir.join("docs/old/keep.md").exists(),
        "a folder with a file stays"
    );
    // An ignored file keeps its folder.
    let (code, out, err) = r.run(&["mv", "busy/x", "notes/x"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.dir.join("docs/busy/scratch.tmp").exists());
    // The root folder stays, with the last document of the root gone.
    let (code, out, err) = r.run(&["mv", "only/y", "docs/notes/y.md"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.dir.join("other/only").exists());
    assert!(r.dir.join("other").is_dir(), "the root folder stays");
    // `--stub` leaves the stub, so the folder stays.
    let (code, out, err) = r.run(&["mv", "old/keep", "notes/keep", "--stub"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.dir.join("docs/old/keep.md").exists());
}

#[test]
fn mv_keeps_the_type_of_an_accepted_decision() {
    let r = place_project();
    r.write(
        "docs/old/use-x.md",
        "---\ntype: decision\nstatus: accepted\n---\n# Use X\n\n## Decision Outcome\n\nUse X.\n",
    );
    r.commit("start");
    let (code, out, err) = r.run(&["mv", "old/use-x", "docs/rules/use-x.md"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("accepted decision"), "{err}");
    assert!(r.dir.join("docs/old/use-x.md").exists());
    let (code, out, err) = r.run(&["mv", "old/use-x", "docs/decisions/use-x.md"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn mv_keeps_a_status_word_that_the_status_map_of_the_new_root_accepts() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\nstatus-map = { released = \"active\" }\n",
    );
    r.write(
        "docs/old/pumps.md",
        "---\ntype: requirements\nstatus: released\n---\n# Pumps\n\n- **flow**: The pump SHALL move 5 liters in 1 minute.\n",
    );
    r.commit("start");
    let (code, out, err) = r.run(&["mv", "old/pumps", "docs/requirements/pumps.md"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("status:"), "{out}");
    let text = r.read("docs/requirements/pumps.md");
    assert!(text.starts_with("---\nstatus: released\n"), "{text}");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn mv_adds_no_type_line_when_the_default_type_of_the_new_root_is_the_type() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n",
    );
    r.write(
        "docs/a/pumps.md",
        "# Pumps\n\n- **flow**: The pump SHALL move 5 liters in 1 minute.\n",
    );
    r.commit("start");
    let (code, out, err) = r.run(&["mv", "a/pumps", "b/pumps"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.read("docs/b/pumps.md").contains("type:"));
    assert!(!out.contains("type:"), "{out}");
}

#[test]
fn mv_removes_each_empty_folder_up_to_the_root() {
    let r = place_project();
    r.write("docs/a/b/c.md", "---\ntype: research\n---\n# C\n");
    r.commit("start");
    let (code, out, err) = r.run(&["mv", "a/b/c", "notes/c"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.dir.join("docs/a").exists(), "both levels go");
    assert!(r.dir.join("docs").is_dir());
}

#[test]
fn mv_stops_when_a_file_is_at_the_path_of_its_own_alias() {
    let r = place_project();
    r.write(
        "docs/old/pumps.md",
        "---\ntype: research\naliases:\n  - notes/pumps\n---\n# Pumps\n",
    );
    r.write(
        "docs/notes/pumps.md",
        "---\nmoved-to: somewhere\n---\n# Pumps\n",
    );
    r.commit("start");
    let (code, _, err) = r.run(&["mv", "old/pumps", "notes/pumps"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("already exists"), "{err}");
    assert!(r.dir.join("docs/old/pumps.md").exists());
}

// `eval run --ab`, `eval pack` and `eval verdict` (0.7.0, slice 5).

#[test]
fn the_help_of_eval_lists_the_3_subcommands_and_the_option_ab() {
    let r = Repo::empty();
    let (code, out, err) = r.run(&["eval", "--help"]);
    assert_eq!(code, 0, "{err}");
    for part in [
        "eval run --ab <skill|all|agents-line|accept>",
        "eval pack",
        "eval verdict",
        "SPEC_DNA_EVAL_BACKOFF",
        "api-error",
        "Bash(spec-dna skill:*)",
    ] {
        assert!(out.contains(part), "`{part}` not in the help: {out}");
    }
    let (code, all, _) = r.run(&["--help"]);
    assert_eq!(code, 0);
    assert!(all.contains("eval verdict"), "{all}");
}

#[test]
fn the_new_eval_forms_give_the_usage_errors_of_exit_code_2() {
    let r = place_project();
    r.commit("start");
    for args in [
        vec!["eval"],
        vec!["eval", "bogus"],
        vec!["eval", "run", "--ab"],
        vec!["eval", "run", "--ab", "tdd", "debug"],
        vec!["eval", "run", "--ab", "nonsense"],
        vec!["eval", "run", "--ab", "tdd", "--min-pass-rate", "0.5"],
        vec!["eval", "pack", "tdd"],
        vec!["eval", "pack", "--runs", "2"],
        vec!["eval", "verdict", "--dry-run"],
        vec!["eval", "verdict", "tdd"],
        vec!["check", "--ab"],
    ] {
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 2, "{args:?}: {out}{err}");
        assert!(
            err.contains("Run `spec-dna --help` for usage."),
            "{args:?}: {err}"
        );
    }
}

#[test]
fn eval_pack_and_eval_run_ab_need_the_evals_table_and_eval_verdict_does_not() {
    let r = place_project();
    r.commit("start");
    let (code, _, err) = r.run(&["eval", "pack"]);
    assert_eq!(code, 3, "{err}");
    let (code, _, err) = r.run(&["eval", "run", "--ab", "tdd"]);
    assert_eq!(code, 3, "{err}");
    let (code, out, err) = r.run(&["eval", "verdict"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.lines().count(), 12, "{out}");
    assert!(out.starts_with("brainstorm "), "{out}");
    assert!(out.ends_with(" release\n"), "{out}");
    assert!(out.contains("\nagents-line "), "{out}");
    // The skill `accept` merged into `review` (design 0.8.0, D71): it has no line.
    assert_eq!(out.matches("unmeasured").count(), 0, "{out}");
    assert!(!out.contains("accept"), "{out}");
}

// The status of a generated index (D29 of 0.7.0)

const RULE_DOC: &str = "---\nstatus: draft\n---\n# No secrets\n\n## Rules\n\n- **no-secrets**: The service SHALL keep no secret in the repository.\n";
const DECISION_DOC: &str =
    "---\nstatus: accepted\n---\n# Use a timer\n\n## Decision Outcome\n\nUse a timer.\n";

/// A project with the default layer graph and one mixed root. A document of
/// the folder `docs/rules` and one of `docs/decisions` have a type that needs
/// a status.
fn index_project(root_extra: &str) -> Repo {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        &format!(
            "spec-dna = \"0.1.0\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n{root_extra}"
        ),
    );
    r.write("docs/rules/no-secrets.md", RULE_DOC);
    r.write("docs/decisions/use-timer.md", DECISION_DOC);
    r.commit("start");
    r
}

#[test]
fn index_of_a_rule_folder_writes_the_first_status_of_the_type() {
    let r = index_project("");
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = r.run(&["index", "docs/rules"]);
    assert_eq!(code, 0, "{out}{err}");
    let index = r.read("docs/rules/README.md");
    assert!(
        index.starts_with("---\nstatus: draft\ngenerated: spec-dna index h:"),
        "{index}"
    );
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn index_of_a_decision_folder_writes_proposed() {
    let r = index_project("");
    let (code, out, err) = r.run(&["index", "docs/decisions"]);
    assert_eq!(code, 0, "{out}{err}");
    let index = r.read("docs/decisions/README.md");
    assert!(
        index.starts_with("---\nstatus: proposed\ngenerated:"),
        "{index}"
    );
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn index_in_a_root_of_one_type_writes_the_status() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n\n[[roots]]\npath = \"rules\"\ntype = \"rule\"\n",
    );
    r.write("rules/no-secrets.md", RULE_DOC);
    r.commit("start");
    let (code, out, err) = r.run(&["index", "rules"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.read("rules/README.md")
            .starts_with("---\nstatus: draft\ngenerated:"),
        "{}",
        r.read("rules/README.md")
    );
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn index_replace_writes_a_status_over_a_file_that_has_none() {
    let r = index_project("");
    r.write("docs/rules/README.md", "# Rules\n\nThe list of rules.\n");
    r.commit("a hand-kept index");
    let (code, out, err) = r.run(&["index", "docs/rules", "--replace"]);
    assert_eq!(code, 0, "{out}{err}");
    let index = r.read("docs/rules/README.md");
    assert_eq!(index.matches("status:").count(), 1, "{index}");
    assert!(index.contains("status: draft\n"), "{index}");
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn index_does_not_overwrite_a_file_that_git_ignores_without_replace() {
    let r = index_project("");
    r.write(".gitignore", "docs/rules/README.md\n");
    r.commit("ignore the index file");
    r.write("docs/rules/README.md", "# Rules\n\nA hand-written list.\n");
    let (code, out, err) = r.run(&["index", "docs/rules"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        err.contains("git ignores") && err.contains("--replace"),
        "{err}"
    );
    assert!(
        r.read("docs/rules/README.md")
            .contains("A hand-written list."),
        "{}",
        r.read("docs/rules/README.md")
    );
    let (code, out, err) = r.run(&["index", "docs/rules", "--replace"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        !r.read("docs/rules/README.md")
            .contains("A hand-written list.")
    );
}

#[test]
fn index_replace_keeps_the_status_of_the_file() {
    let r = index_project("");
    r.write(
        "docs/rules/README.md",
        "---\nstatus: active\n---\n# Rules\n\nThe list of rules.\n",
    );
    r.commit("a hand-kept index");
    let (code, out, err) = r.run(&["index", "docs/rules", "--replace"]);
    assert_eq!(code, 0, "{out}{err}");
    let index = r.read("docs/rules/README.md");
    assert_eq!(index.matches("status:").count(), 1, "{index}");
    assert!(index.contains("status: active\n"), "{index}");
}

#[test]
fn index_writes_no_status_line_when_the_root_gives_the_status() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"rule\"\nstatus = \"draft\"\n",
    );
    r.write("docs/misc/no-secrets.md", RULE_DOC);
    r.commit("start");
    let (code, out, err) = r.run(&["index", "docs/misc"]);
    assert_eq!(code, 0, "{out}{err}");
    let index = r.read("docs/misc/README.md");
    assert!(
        index.starts_with("---\ngenerated: spec-dna index h:"),
        "{index}"
    );
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn index_of_a_place_with_no_type_stops_with_exit_code_2_and_writes_nothing() {
    let r = index_project("");
    let (code, out, err) = r.run(&["index", "docs"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        err.contains("the place `docs` gives no type; index a folder of a layer, or set `default-type` of the root"),
        "{err}"
    );
    assert!(!r.dir.join("docs/README.md").exists());
    assert_eq!(git(&r.dir, &["status", "--short"]), "");
}

// A move into an area that differs only in case (D30 of 0.7.0)

#[test]
fn mv_stops_for_an_area_that_differs_from_a_name_of_areas_only_in_case() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        "spec-dna = \"0.1.0\"\nareas = [\"valves\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n",
    );
    r.write(
        "docs/requirements/valves/closing.md",
        "---\nstatus: active\n---\n# Closing\n\n## Requirements\n\n- **close**: The controller SHALL close the valve in 5 seconds.\n",
    );
    r.commit("start");
    let (code, out, err) = r.run(&[
        "mv",
        "requirements/valves/closing",
        "requirements/Valves/closing",
    ]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        err.contains("`Valves`") && err.contains("`valves`") && err.contains("only in case"),
        "{err}"
    );
    assert_eq!(git(&r.dir, &["status", "--short"]), "");
    assert!(r.dir.join("docs/requirements/valves/closing.md").exists());
    // The destination of a split is a new document in the same area.
    let (code, out, err) = r.run(&[
        "mv",
        "requirements/valves/closing#close",
        "requirements/Valves/other",
    ]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("only in case"), "{err}");
    assert_eq!(git(&r.dir, &["status", "--short"]), "");
    // A move inside the area, and a move out of every area, are fine.
    let (code, out, err) = r.run(&[
        "mv",
        "requirements/valves/closing",
        "requirements/valves/shut",
    ]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = r.run(&["mv", "requirements/valves/shut", "requirements/Shut"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn index_of_the_folder_of_a_layer_with_many_types_names_the_layer() {
    let r = index_project("");
    r.write(
        "docs/intent/dose/intent.md",
        "---\nstatus: accepted\nclass: routine\n---\n# Dose\n\n## Intent\n\nThe dose is too high.\n",
    );
    r.commit("a change");
    let (code, out, err) = r.run(&["index", "docs/intent"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        err.contains("the folder `docs/intent` is the folder of the layer `intent`")
            && err.contains("intent, spec, plan")
            && !err.contains("index a folder of a layer"),
        "{err}"
    );
    assert!(!r.dir.join("docs/intent/README.md").exists());
}

#[test]
fn help_lists_approve() {
    let run = |args: &[&str]| {
        let o = Command::new(BIN).args(args).output().unwrap();
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
        )
    };
    let (code, all) = run(&["--help"]);
    assert_eq!(code, Some(0));
    assert!(
        all.contains("approve <slug> intent|spec|plan|acceptance"),
        "{all}"
    );
    let (code, one) = run(&["approve", "--help"]);
    assert_eq!(code, Some(0), "{one}");
    assert!(
        one.starts_with(
            "usage: spec-dna approve <slug> intent|spec|plan|acceptance [--base <rev>] [--json]\n"
        ),
        "{one}"
    );
}

// `import` (0.7.0, slice 6): the help and the usage errors.

#[test]
fn the_help_of_import_lists_the_options_and_the_exit_codes() {
    let r = Repo::empty();
    let (code, out, err) = r.run(&["import", "--help"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.starts_with(
            "usage: spec-dna import speckit|openspec [--dry-run] [--skip-open] [--areas <file>] [--keep none|research] [--json]\n"
        ),
        "{out}"
    );
    for part in [
        "git mv",
        "never deletes",
        "--skip-open",
        "--keep research",
        "git rm",
        "Exit codes",
    ] {
        assert!(out.contains(part), "`{part}` not in the help: {out}");
    }
    let (code, all, _) = r.run(&["--help"]);
    assert_eq!(code, 0);
    assert!(all.contains("import speckit|openspec"), "{all}");
    let (code, again, _) = r.run(&["help", "import"]);
    assert_eq!((code, again), (0, out));
}

#[test]
fn import_forms_give_the_usage_errors_of_exit_code_2() {
    let r = Repo::empty();
    for (args, part) in [
        (vec!["import"], "needs a source"),
        (vec!["import", "bogus"], "unknown source `bogus`"),
        (vec!["import", "speckit", "openspec"], "takes 1 arguments"),
        (
            vec!["import", "speckit", "--keep", "all"],
            "`all` is not none or research",
        ),
        (
            vec!["import", "speckit", "--max-docs", "3"],
            "is an option of `layer add`",
        ),
        (
            vec!["import", "speckit", "--layout"],
            "--layout is an option of `upgrade`",
        ),
        (
            vec!["import", "speckit", "--pin-file", "x.toml"],
            "--pin-file is an option of `upgrade`",
        ),
        (
            vec!["check", "--skip-open"],
            "--skip-open is an option of `import`",
        ),
        (
            vec!["upgrade", "--skip-open"],
            "--skip-open is an option of `import`",
        ),
    ] {
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 2, "{args:?}: {out}{err}");
        assert!(err.contains(part), "{args:?}: `{part}` not in {err}");
        assert!(
            err.contains("Run `spec-dna --help` for usage."),
            "{args:?}: {err}"
        );
    }
}

#[test]
fn import_without_a_project_is_exit_code_3_and_names_init() {
    let r = Repo::empty();
    r.commit("start");
    let (code, out, err) = r.run(&["import", "speckit"]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(err.contains("run `spec-dna init` first"), "{err}");
}

// `mv` and the roll-up (design 0.8.0, D54): the preservation check does not count
// SD641 and SD642, and `mv` names the summaries whose frontier the move changed.

const ROLLUP_REQ_A: &str = "---\nstatus: active\n---\n# Intake\n\n## Requirements\n\n- **fill**: The tank SHALL fill in 10 minutes.\n- **vent**: The tank SHALL vent at 3 bar.\n";
const ROLLUP_REQ_B: &str = "---\nstatus: active\n---\n# Outlet\n\n## Requirements\n\n- **drain**: The tank SHALL drain in 5 minutes.\n";

/// A project with the areas `a` and `b`, each with a summary that has current
/// pins, committed.
fn rollup_project() -> Repo {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        &format!(
            "spec-dna = \"{VERSION}\"\nprofile = \"standard\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.summaries]\ntypes = [\"summary\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
        ),
    );
    r.write("docs/requirements/a/intake.md", ROLLUP_REQ_A);
    r.write("docs/requirements/b/outlet.md", ROLLUP_REQ_B);
    for area in ["a", "b"] {
        let (code, out, err) = r.run(&["new", "summary", area]);
        assert_eq!(code, 0, "{out}{err}");
        let path = format!("docs/summaries/{area}.md");
        let text = r.read(&path);
        let end = text.find("\n---\n").unwrap() + 5;
        r.write(
            &path,
            &format!("{}\n# Area {area}\n\nText.\n", &text[..end]),
        );
    }
    r.commit("start");
    r
}

#[test]
fn a_move_to_another_area_is_no_refusal_and_names_the_2_summaries() {
    let r = rollup_project();
    let (code, out, err) = r.run(&["mv", "requirements/a/intake", "requirements/b/intake"]);
    // Before: the new SD641 and SD642 of the move refused it.
    assert_eq!(code, 0, "{out}{err}");
    let (_, check, _) = r.run(&["check", "--all"]);
    assert!(
        out.contains("roll-up: the move changes the frontier of summaries/a, summaries/b"),
        "{out}\n{check}"
    );
    assert!(out.contains("spec-dna refresh"), "{out}");
    // The summaries are stale now, and the gate shows it.
    let (_, check, _) = r.run(&["check", "--all"]);
    assert!(
        check.contains("SD641") || check.contains("SD642"),
        "{check}"
    );
    // `--json` has the list.
    let r = rollup_project();
    let (code, out, err) = r.run(&[
        "mv",
        "requirements/a/intake",
        "requirements/b/intake",
        "--json",
    ]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("\"summaries\":[\"summaries/a\",\"summaries/b\"]"),
        "{out}"
    );
}

#[test]
fn a_move_of_requirements_to_another_area_names_the_2_summaries() {
    let r = rollup_project();
    let (code, out, err) = r.run(&["mv", "requirements/a/intake#vent", "requirements/b/outlet"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("roll-up: the move changes the frontier of summaries/a, summaries/b"),
        "{out}"
    );
}

#[test]
fn a_move_inside_one_area_changes_no_pin_result() {
    let r = rollup_project();
    let (code, out, err) = r.run(&["mv", "requirements/a/intake", "requirements/a/inlet"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("roll-up"), "{out}");
    let (_, check, _) = r.run(&["check", "--all"]);
    assert!(
        !check.contains("SD641") && !check.contains("SD642"),
        "{check}"
    );
}

#[test]
fn a_project_with_no_summary_sees_no_roll_up_text_in_mv() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        &format!(
            "spec-dna = \"{VERSION}\"\nprofile = \"standard\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
        ),
    );
    r.write("docs/requirements/a/intake.md", ROLLUP_REQ_A);
    r.commit("start");
    let (code, out, err) = r.run(&[
        "mv",
        "requirements/a/intake",
        "requirements/b/intake",
        "--json",
    ]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        !out.contains("summaries") && !out.contains("roll-up"),
        "{out}"
    );
}

// The assignment of a session to a change (0.8.2, #154) and the advisor calls
// by the class of the change. The rules, in the order of use: `--change`; the
// change that an episode names; the branch; the paths that the episode edits
// against the `Files` of the plans of the started changes; the change of the
// episode before it; the acceptor record or follow-up record, only for an
// episode that no other rule ties and that is not before the first change that
// a name or a branch gives. A session that no rule ties is `unassigned`.

/// A started change: its intent is `accepted`, and has the class `class`
/// (an empty text: no class). Its plan lists `files` under `Files`.
fn started_change(r: &Repo, slug: &str, class: &str, files: &[&str]) {
    let class = if class.is_empty() {
        String::new()
    } else {
        format!("class: {class}\n")
    };
    r.write(
        &format!("docs/intent/{slug}/intent.md"),
        &format!("---\nstatus: accepted\n{class}---\n# A change\n"),
    );
    let items: String = files.iter().map(|f| format!("- `{f}`\n")).collect();
    r.write(
        &format!("docs/intent/{slug}/plan.md"),
        &format!("---\nstatus: approved\n---\n# A plan\n\n## Files\n\n{items}"),
    );
}

/// A repository with the started changes `first-change` (`src/first.rs`) and
/// `second-change` (`src/second/**`).
fn two_started_changes() -> Repo {
    let r = cost_repo(Some("fable"));
    started_change(&r, "first-change", "routine", &["src/first.rs"]);
    started_change(&r, "second-change", "routine", &["src/second/**"]);
    r
}

/// A request of the main agent, in the copy `/work/copy` of the repository,
/// on `branch`. It edits each of `paths`, written from the root of the copy.
fn editing(id: &str, input: u64, branch: Option<&str>, paths: &[&str]) -> String {
    let calls: Vec<String> = paths
        .iter()
        .enumerate()
        .map(|(i, p)| {
            format!(
                "{{\"type\":\"tool_use\",\"id\":\"{id}-{i}\",\"name\":\"Edit\",\"input\":{{\"file_path\":\"/work/copy/{p}\"}}}}"
            )
        })
        .collect();
    let usage = cost_usage(input, 0, 0, 0, "");
    let line = cost_line(None, None, id, "model-x", &usage, &calls.join(","));
    let branch = branch.map_or(String::new(), |b| format!(",\"gitBranch\":\"{b}\""));
    line.replace(
        "\"type\":\"assistant\"",
        &format!("\"type\":\"assistant\",\"cwd\":\"/work/copy\"{branch}"),
    )
}

/// The change of the one request of `lines`, in a repository `r`: the name in
/// the text report, with `unassigned` for no change.
fn change_of(r: &Repo, lines: &str) -> String {
    let (text, json) = cost_of(r, lines);
    let line = text
        .lines()
        .find(|l| l.starts_with("change "))
        .unwrap_or_else(|| panic!("{text}"));
    assert_eq!(text.matches("\nchange ").count(), 1, "{text}");
    let name = line["change ".len()..].split(':').next().unwrap();
    assert!(json.contains(&format!("\"change\":\"{name}\"")), "{json}");
    name.to_string()
}

#[test]
fn transcript_cost_ties_a_session_by_the_paths_that_it_edits() {
    // 2 started changes, and a session that edits the files of the second.
    let r = two_started_changes();
    let lines = editing("m1", 1, None, &["src/second/a.rs"]);
    assert_eq!(change_of(&r, &lines), "second-change");
    // The change that has more of the paths takes the episode.
    let lines = editing(
        "m1",
        1,
        None,
        &["src/first.rs", "src/second/a.rs", "src/second/b.rs"],
    );
    assert_eq!(change_of(&r, &lines), "second-change");
    // An equal number of paths is no proof: the session stays `unassigned`.
    let lines = editing("m1", 1, None, &["src/first.rs", "src/second/a.rs"]);
    assert_eq!(change_of(&r, &lines), "unassigned");
    // A path that 2 plans list is no proof either.
    started_change(&r, "third-change", "routine", &["src/second/**"]);
    let lines = editing("m1", 1, None, &["src/second/a.rs"]);
    assert_eq!(change_of(&r, &lines), "unassigned");
    // A path that no plan lists, and a path outside the repository.
    let lines = editing("m1", 1, None, &["src/other.rs"]);
    assert_eq!(change_of(&r, &lines), "unassigned");
    let r = two_started_changes();
    let outside = editing("m1", 1, None, &["src/first.rs"])
        .replace("/work/copy/src/first.rs", "/elsewhere/src/first.rs");
    assert_eq!(change_of(&r, &outside), "unassigned");
}

#[test]
fn transcript_cost_reports_a_session_that_no_rule_ties_as_unassigned() {
    let r = two_started_changes();
    let lines = editing("m1", 1, Some("feature/unrelated"), &["docs/notes.md"]);
    let (text, json) = cost_of(&r, &lines);
    assert_has(&text, &["\nchange unassigned: 1 sessions, "]);
    assert_has(&json, &["\"changes\":[{\"change\":\"unassigned\","]);
    // Neither started change gets the cost.
    assert!(!text.contains("change first-change"), "{text}");
    assert!(!text.contains("change second-change"), "{text}");
    // The same holds with a project that has one started change only.
    let r = cost_repo(Some("fable"));
    started_change(&r, "only-change", "routine", &["src/only.rs"]);
    assert_eq!(change_of(&r, &lines), "unassigned");
}

#[test]
fn transcript_cost_ties_a_session_by_its_branch() {
    let r = two_started_changes();
    // A segment of the branch is the name of a change. The last one counts.
    for (branch, change) in [
        ("second-change", "second-change"),
        ("feat/second-change", "second-change"),
        ("first-change/second-change", "second-change"),
        ("second-change/first-change", "first-change"),
        // The whole segment must be the name.
        ("feat/second-change-2", "unassigned"),
        ("main", "unassigned"),
    ] {
        let lines = editing("m1", 1, Some(branch), &[]);
        assert_eq!(change_of(&r, &lines), change, "{branch}");
    }
    // The branch comes before the paths.
    let lines = editing("m1", 1, Some("feat/first-change"), &["src/second/a.rs"]);
    assert_eq!(change_of(&r, &lines), "first-change");
    // A name of a change that is no change leaves the decision to the branch.
    let usage = cost_usage(1, 0, 0, 0, "");
    let named = bash_block("t1", "spec-dna next not-a-change");
    let line = cost_line(None, None, "m1", "model-x", &usage, &named).replace(
        "\"type\":\"assistant\"",
        "\"type\":\"assistant\",\"gitBranch\":\"second-change\"",
    );
    assert_eq!(change_of(&r, &line), "second-change");
    // A branch that names no change leaves the decision to the paths.
    let lines = editing("m1", 1, Some("feat/other"), &["src/second/a.rs"]);
    assert_eq!(change_of(&r, &lines), "second-change");
    // A change that finished still has its name: the branch of an old session
    // ties it, with no folder to read.
    let r = two_started_changes();
    r.commit("changes");
    fs::remove_dir_all(r.dir.join("docs/intent/first-change")).unwrap();
    r.commit("finish a change");
    let lines = editing("m1", 1, Some("feat/first-change"), &[]);
    assert_eq!(change_of(&r, &lines), "first-change");
}

/// A guard: the rules of 0.8.1 keep their place before the new rules.
#[test]
fn transcript_cost_keeps_the_names_and_the_option_before_the_branch_and_the_paths() {
    let r = two_started_changes();
    let named = bash_block("t1", "spec-dna next first-change");
    let usage = cost_usage(1, 0, 0, 0, "");
    let line = cost_line(None, None, "m1", "model-x", &usage, &named).replace(
        "\"type\":\"assistant\"",
        "\"type\":\"assistant\",\"cwd\":\"/work/copy\",\"gitBranch\":\"feat/second-change\"",
    );
    // The episode names `first-change`, on the branch of `second-change`.
    assert_eq!(change_of(&r, &line), "first-change");
    // `--change` puts each session on its slug, whatever the other rules say.
    let lines = editing("m1", 1, Some("feat/second-change"), &["src/second/a.rs"]);
    r.write("s.jsonl", &lines);
    let args = [
        "transcript",
        "s.jsonl",
        "--cost",
        "--change",
        "first-change",
    ];
    let (code, out, err) = r.run(&args);
    assert_eq!(code, 0, "{err}");
    assert_has(&out, &["\nchange first-change: 1 sessions, "]);
}

/// A guard: a project with one started change keeps the cost of a session that
/// names it.
#[test]
fn transcript_cost_keeps_the_cost_of_a_session_on_the_only_started_change() {
    let r = cost_repo(Some("fable"));
    started_change(&r, "only-change", "routine", &["src/only/**"]);
    // The episode edits the plan of the change and a file of its `Files`.
    let lines = editing(
        "m1",
        1,
        None,
        &["docs/intent/only-change/plan.md", "src/only/a.rs"],
    );
    assert_eq!(change_of(&r, &lines), "only-change");
}

#[test]
fn transcript_cost_gives_a_session_on_the_paths_of_the_only_started_change_its_cost() {
    let r = cost_repo(Some("fable"));
    started_change(&r, "only-change", "routine", &["src/only/**"]);
    // With no name, the paths give the change.
    let lines = editing("m1", 1, None, &["src/only/a.rs"]);
    assert_eq!(change_of(&r, &lines), "only-change");
    // A session on no path of the change is not given to it.
    let lines = editing("m1", 1, None, &["src/else.rs"]);
    assert_eq!(change_of(&r, &lines), "unassigned");
}

#[test]
fn transcript_cost_gives_an_episode_its_own_proof_before_the_change_of_the_episode_before() {
    let r = two_started_changes();
    // Each request has its own power of 2 of input tokens.
    let lines = [
        at(prompt_line(None, "p1"), 1),
        at(editing("m1", 1, None, &["src/second/a.rs"]), 2),
        // No proof: the change of the episode before.
        at(prompt_line(None, "p2"), 10),
        at(editing("m2", 2, None, &[]), 11),
        // Proof of its own, for the other change.
        at(prompt_line(None, "p3"), 20),
        at(editing("m3", 4, None, &["src/first.rs"]), 21),
        // The branch is proof too.
        at(prompt_line(None, "p4"), 30),
        at(editing("m4", 8, Some("feat/second-change"), &[]), 31),
    ]
    .concat();
    let (_, json) = cost_of(&r, &lines);
    for (change, input) in [("\"second-change\"", 1 + 2 + 8), ("\"first-change\"", 4)] {
        assert_eq!(input_of_change(&json, change), input, "{change}: {json}");
    }
    assert!(!json.contains("\"change\":\"unassigned\""), "{json}");
}

#[test]
fn transcript_cost_reports_the_advisor_calls_by_the_class_of_the_change() {
    let r = cost_repo(Some("fable"));
    started_change(&r, "risky-change", "higher-risk", &["src/risky.rs"]);
    started_change(&r, "plain-change", "routine", &["src/plain.rs"]);
    started_change(&r, "no-class-change", "", &["src/none.rs"]);
    let session = |n: u32| COST_SESSION.replace("3f45", &format!("3f4{n}"));
    // Each call has no entry, so it costs its context at the input rate of the
    // advisor model: 3,130 tokens, at 10 USD for 1 million, is 0.031300 USD.
    let usage = cost_usage(30, 100, 3000, 200, "");
    let request = |n: u32, id: &str, name: &str, calls: &[&str]| {
        let mut content = Vec::new();
        if !name.is_empty() {
            content.push(bash_block("t1", &format!("spec-dna next {name}")));
        }
        content.extend(calls.iter().map(|c| advisor_block(c)));
        cost_line(None, None, id, "model-x", &usage, &content.join(","))
            .replace(COST_SESSION, &session(n))
    };
    let lines = [
        request(1, "m1", "risky-change", &["a1"]),
        request(2, "m2", "plain-change", &["a1", "a2"]),
        request(3, "m3", "no-class-change", &["a1"]),
        request(4, "m4", "", &["a1"]),
    ]
    .concat();
    let (text, json) = cost_of(&r, &lines);
    // A class with no call has no row. The classes come in a fixed order, and
    // `unknown` is a change with no valid class.
    assert_has(
        &text,
        &[concat!(
            "advisor class higher-risk: 1 calls, at least 0.031300 USD\n",
            "advisor class routine: 2 calls, at least 0.062600 USD\n",
            "advisor class unknown: 1 calls, at least 0.031300 USD\n",
            "advisor class unassigned: 1 calls, at least 0.031300 USD\n",
            "unpriced: none\n",
        )],
    );
    assert_has(
        &json,
        &[concat!(
            "\"advisor_classes\":[",
            "{\"class\":\"higher-risk\",\"calls\":1,\"usd_lower_limit\":0.0313},",
            "{\"class\":\"routine\",\"calls\":2,\"usd_lower_limit\":0.0626},",
            "{\"class\":\"unknown\",\"calls\":1,\"usd_lower_limit\":0.0313},",
            "{\"class\":\"unassigned\",\"calls\":1,\"usd_lower_limit\":0.0313}]}\n",
        )],
    );
    // A class has the sum of the rows of its changes.
    for (change, calls) in [
        ("risky-change", 1),
        ("plain-change", 2),
        ("no-class-change", 1),
    ] {
        let head = format!("\nchange {change}: 1 sessions, ");
        let at = text.find(&head).unwrap_or_else(|| panic!("{text}"));
        let block = &text[at..];
        let row = block
            .lines()
            .find(|l| l.starts_with("  advisor: "))
            .unwrap();
        assert!(
            row.starts_with(&format!("  advisor: {calls} calls")),
            "{row}"
        );
    }
    // A report with no advisor call has no row.
    let usage = cost_usage(1, 0, 0, 0, "");
    let (text, json) = cost_of(&r, &cost_line(None, None, "m1", "model-x", &usage, ""));
    assert!(!text.contains("advisor class"), "{text}");
    assert_has(&json, &["\"advisor_classes\":[]}\n"]);
}

/// A guard: an episode with no proof of its own keeps the change of the episode
/// before it, as in 0.8.1. Only an episode that has no such episode before it
/// is `unassigned`.
#[test]
fn transcript_cost_keeps_the_change_of_the_episode_before_for_an_episode_with_no_proof() {
    let r = two_started_changes();
    let named = bash_block("t1", "spec-dna next first-change");
    let lines = [
        // No proof, and no episode before it.
        at(prompt_line(None, "p1"), 1),
        at(editing("m1", 1, None, &["src/other.rs"]), 2),
        // It names the change.
        at(prompt_line(None, "p2"), 10),
        at(
            cost_line(
                None,
                None,
                "m2",
                "model-x",
                &cost_usage(2, 0, 0, 0, ""),
                &named,
            ),
            11,
        ),
        // A file that no plan lists is no proof: the change before it stays.
        at(prompt_line(None, "p3"), 20),
        at(editing("m3", 4, None, &["src/other.rs"]), 21),
    ]
    .concat();
    let (_, json) = cost_of(&r, &lines);
    for (change, input) in [("\"unassigned\"", 1), ("\"first-change\"", 2 + 4)] {
        assert_eq!(input_of_change(&json, change), input, "{change}: {json}");
    }
}

#[test]
fn transcript_cost_gives_a_change_with_no_intent_the_class_unknown() {
    let r = cost_repo(Some("fable"));
    r.write(
        "docs/intent/no-intent-change/plan.md",
        "---\nstatus: draft\n---\n# A plan\n\n## Files\n\n- `src/none.rs`\n",
    );
    let usage = cost_usage(30, 100, 3000, 200, "");
    let content = format!(
        "{},{}",
        bash_block("t1", "spec-dna next no-intent-change"),
        advisor_block("a1")
    );
    let line = cost_line(None, None, "m1", "model-x", &usage, &content);
    let (text, _) = cost_of(&r, &line);
    assert_has(
        &text,
        &[
            "\nchange no-intent-change: 1 sessions, ",
            "advisor class unknown: 1 calls, at least 0.031300 USD\n",
        ],
    );
    assert!(!text.contains("advisor class routine"), "{text}");
}

#[test]
fn transcript_cost_warns_about_the_pin_once() {
    let r = tie_repo(&["first-change"]);
    // `write` sets the pin of the binary, so the test writes the file itself.
    let config = r.read("spec-dna.toml").replacen(VERSION, "0.0.1", 1);
    fs::write(r.dir.join("spec-dna.toml"), config).unwrap();
    let usage = cost_usage(1, 0, 0, 0, "");
    r.write(
        "s.jsonl",
        &cost_line(None, None, "m1", "model-x", &usage, ""),
    );
    for more in [vec![], vec!["--json"]] {
        let mut args = vec!["transcript", "s.jsonl", "--cost"];
        args.extend(more);
        let (code, _, err) = r.run(&args);
        assert_eq!(code, 0, "{err}");
        assert_eq!(err.matches("spec-dna.toml pins").count(), 1, "{err}");
    }
}

#[test]
fn new_refuses_the_slug_that_the_cost_report_keeps_for_a_session_with_no_change() {
    let r = cost_repo(Some("fable"));
    for ty in ["intent", "spec", "plan"] {
        let (code, out, err) = r.run(&["new", ty, "unassigned"]);
        assert_eq!(code, 2, "{ty}: {out}{err}");
        assert!(
            err.contains("`unassigned`") && err.contains("reserved"),
            "{err}"
        );
        assert!(!r.dir.join("docs/intent/unassigned").exists(), "{ty}");
    }
    // Another slug is fine.
    let (code, out, err) = r.run(&["new", "intent", "assigned-later"]);
    assert_eq!(code, 0, "{out}{err}");
}

/// `new` writes one document. A folder of its path that is a link to a folder
/// outside the repository must give a refusal that names the link, and the
/// folder outside must stay as it was.
#[cfg(unix)]
#[test]
fn new_does_not_write_through_a_link() {
    for dangling in [false, true] {
        let r = Repo::empty();
        let (code, out, err) = r.init_old_root();
        assert_eq!(code, 0, "{out}{err}");
        let (code, out, err) = r.run(&["new", "requirements", "probe"]);
        assert_eq!(code, 0, "{out}{err}");
        let place = out.split_whitespace().nth(1).unwrap().to_string();
        let folder = Path::new(&place).parent().unwrap().to_path_buf();
        fs::remove_file(r.dir.join(&place)).unwrap();
        if !dangling {
            // The folder of the document is a link to a folder outside.
            fs::remove_dir_all(r.dir.join(&folder)).unwrap();
        }
        let o = outside::Outside::new(None);
        if dangling {
            // The file itself is a link that points to nothing.
            o.link_file(&r.dir.join(&place));
        } else {
            o.link_dir(&r.dir.join(&folder));
        }
        r.commit("link");
        let (code, out, err) = r.run(&["new", "requirements", "probe"]);
        assert_eq!(code, 1, "{out}{err}");
        assert!(
            err.contains("the symbolic link")
                && err.contains("new does not write or move through a link, so nothing changed"),
            "{err}"
        );
        o.assert_untouched("new");
    }
}

/// `init` writes the adapter files, the workflow and the configuration. A link
/// in the path of one of them, to a file outside the repository, to nothing or
/// to a folder, is a refusal that names the link: init changes nothing, and
/// nothing outside changes. A link to a folder is the case that wrote outside
/// the repository before.
#[cfg(unix)]
#[test]
fn init_does_not_write_through_a_link() {
    // The place of the link, the link to a folder, and the text of the file that
    // the link names, if there is one.
    let cases = [
        ("AGENTS.md", false, Some("outside\n")),
        ("AGENTS.md", false, None),
        (".claude", true, None),
    ];
    for (at, folder, victim) in cases {
        let r = Repo::empty();
        let o = outside::Outside::new(victim);
        if folder {
            o.link_dir(&r.dir.join(at));
        } else {
            o.link_file(&r.dir.join(at));
        }
        r.commit("a link");
        let (code, out, err) = r.init_without_harness();
        assert_eq!(code, 1, "{at}: {out}{err}");
        assert!(
            err.contains(&format!("the symbolic link `{at}`"))
                && err.contains("init does not write or move through a link, so nothing changed"),
            "{at}: {err}"
        );
        assert!(!r.dir.join("spec-dna.toml").exists(), "init wrote a file");
        o.assert_untouched("init");
    }
}

/// Runs `init` with the answers of `init_without_harness` and the extra
/// arguments `more`.
#[cfg(unix)]
fn init_without_harness_with(r: &Repo, more: &[&str]) -> (i32, String, String) {
    let answers = PathBuf::from(format!("{}-answers-link.toml", r.dir.display()));
    fs::write(&answers, "harness = \"none\"\n").unwrap();
    let mut args = vec!["init", "--answers", answers.to_str().unwrap()];
    args.extend(more);
    let out = r.run(&args);
    let _ = fs::remove_file(&answers);
    out
}

/// A `CLAUDE.md` that is a link to `AGENTS.md` stops `init` before the preview,
/// also with `--dry-run`, and the message says what to do. With a real
/// `CLAUDE.md` whose only line is `@AGENTS.md`, `init` writes its line in
/// `AGENTS.md` only.
#[cfg(unix)]
#[test]
fn init_refuses_claude_md_that_links_to_agents_md_before_the_preview() {
    let r = Repo::empty();
    r.write("AGENTS.md", "# Agents\n");
    std::os::unix::fs::symlink("AGENTS.md", r.dir.join("CLAUDE.md")).unwrap();
    r.commit("a link");
    let agents = fs::read(r.dir.join("AGENTS.md")).unwrap();
    for more in [&["--dry-run"][..], &[][..]] {
        let (code, out, err) = init_without_harness_with(&r, more);
        assert_eq!(code, 1, "{more:?}: {out}{err}");
        assert!(
            out.trim().is_empty(),
            "{more:?}: a preview came first: {out}"
        );
        assert!(
            err.contains("the symbolic link `CLAUDE.md`")
                && err.contains("so nothing changed. Replace the link with a file that holds the line `@AGENTS.md`, then run `spec-dna init` again. Claude Code reads `AGENTS.md` through this import"),
            "{more:?}: {err}"
        );
        assert_eq!(fs::read(r.dir.join("AGENTS.md")).unwrap(), agents);
        assert!(!r.dir.join("spec-dna.toml").exists(), "{more:?}");
    }
    // The file that the message asks for.
    fs::remove_file(r.dir.join("CLAUDE.md")).unwrap();
    r.write("CLAUDE.md", "@AGENTS.md\n");
    r.commit("an import");
    let (code, out, err) = init_without_harness_with(&r, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.read("AGENTS.md").contains("spec-dna"),
        "{}",
        r.read("AGENTS.md")
    );
    assert_eq!(r.read("CLAUDE.md"), "@AGENTS.md\n");
}

/// With a `spec-dna.toml` that exists, `init` checks the links before the
/// preview too.
#[cfg(unix)]
#[test]
fn init_with_a_configuration_refuses_a_link_before_the_preview() {
    let r = Repo::empty();
    let (code, out, err) = r.init_without_harness();
    assert_eq!(code, 0, "{out}{err}");
    fs::remove_dir_all(r.dir.join(".claude")).unwrap();
    fs::create_dir(r.dir.join("elsewhere")).unwrap();
    std::os::unix::fs::symlink("elsewhere", r.dir.join(".claude")).unwrap();
    r.commit("a link");
    for more in [&["--dry-run"][..], &[][..]] {
        let (code, out, err) = r.run(&[&["init"], more].concat());
        assert_eq!(code, 1, "{more:?}: {out}{err}");
        assert!(out.trim().is_empty(), "{more:?}: {out}");
        assert!(
            err.contains("the symbolic link `.claude`")
                && err.contains("Replace the link with a file or a folder, then run"),
            "{more:?}: {err}"
        );
        assert!(!r.dir.join("elsewhere/skills").exists(), "{more:?}");
    }
}

/// A `CLAUDE.md` link that names the `AGENTS.md` of the repository with an
/// absolute path, or with a `..` part, gets the same advice as the plain name.
#[cfg(unix)]
#[test]
fn init_gives_the_agents_advice_for_each_form_of_the_link_to_agents_md() {
    let advice = "Replace the link with a file that holds the line `@AGENTS.md`";
    for form in ["absolute", "dotdot", "dotdot-no-folder", "dangling"] {
        let r = Repo::empty();
        if form != "dangling" {
            r.write("AGENTS.md", "# Agents\n");
        }
        if form == "dotdot" {
            fs::create_dir(r.dir.join("sub")).unwrap();
        }
        let to = match form {
            "absolute" => r.dir.join("AGENTS.md").to_string_lossy().into_owned(),
            _ => "sub/../AGENTS.md".to_string(),
        };
        std::os::unix::fs::symlink(&to, r.dir.join("CLAUDE.md")).unwrap();
        r.commit("a link");
        let (code, out, err) = init_without_harness_with(&r, &["--dry-run"]);
        assert_eq!(code, 1, "{form}: {out}{err}");
        assert!(err.contains(advice), "{form}: {err}");
    }
    // A link to another file in the same folder keeps the generic ending.
    let r = Repo::empty();
    r.write("real.md", "# Real\n");
    std::os::unix::fs::symlink("sub/../real.md", r.dir.join("CLAUDE.md")).unwrap();
    r.commit("a link");
    let (code, out, err) = init_without_harness_with(&r, &["--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(!err.contains("@AGENTS.md"), "{err}");
}

/// A link that is not `CLAUDE.md` to `AGENTS.md` gets the generic ending.
#[cfg(unix)]
#[test]
fn init_refuses_another_link_with_the_generic_ending() {
    for (at, to) in [("AGENTS.md", "real.md"), ("CLAUDE.md", "real.md")] {
        let r = Repo::empty();
        r.write("real.md", "# Real\n");
        std::os::unix::fs::symlink(to, r.dir.join(at)).unwrap();
        r.commit("a link");
        for more in [&["--dry-run"][..], &[][..]] {
            let (code, out, err) = init_without_harness_with(&r, more);
            assert_eq!(code, 1, "{at} {more:?}: {out}{err}");
            assert!(out.trim().is_empty(), "{at} {more:?}: {out}");
            assert!(
                err.contains(&format!("the symbolic link `{at}`"))
                    && err.contains("so nothing changed. Replace the link with a file or a folder, then run `spec-dna init` again"),
                "{at} {more:?}: {err}"
            );
            assert!(!err.contains("@AGENTS.md"), "{at}: {err}");
            assert!(!r.dir.join("spec-dna.toml").exists(), "{at} {more:?}");
        }
    }
}
