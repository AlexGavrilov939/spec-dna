//! Integration tests of the summary tier of `context --path <source file>` on
//! the layout of a real project (ADR 0035, amendment of 2026-11-29). The
//! requirement documents cite no source path. The link from code to a
//! requirement is the `covers:` tag of a test file in the same package. The
//! tier is filled by the first of 4 rules that gives a result: `applies-to`,
//! evidence, citation, and the fallback. The helpers are small copies of the
//! ones in tests/context_layers.rs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const BIN: &str = env!("CARGO_BIN_EXE_spec-dna");
const VERSION: &str = env!("CARGO_PKG_VERSION");
static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Repo {
    dir: PathBuf,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn git(dir: &Path, args: &[&str]) {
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
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

impl Repo {
    fn with(head: &str) -> Repo {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("spec-dna-ctxe-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        fs::write(
            dir.join("spec-dna.toml"),
            format!(
                "spec-dna = \"{VERSION}\"\n{head}[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
            ),
        )
        .unwrap();
        Repo { dir }
    }

    fn write(&self, path: &str, text: &str) {
        let p = self.dir.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    /// Commits the tree, then runs the binary.
    fn run(&self, args: &[&str]) -> (i32, String, String) {
        git(&self.dir, &["add", "-A"]);
        git(&self.dir, &["commit", "-q", "--allow-empty", "-m", "x"]);
        self.run_committed(args)
    }

    fn run_committed(&self, args: &[&str]) -> (i32, String, String) {
        let out = Command::new(BIN)
            .args(args)
            .current_dir(&self.dir)
            .output()
            .expect("binary runs");
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        let code = out
            .status
            .code()
            .unwrap_or_else(|| panic!("{args:?}: no exit code, {}\n{stderr}", out.status));
        (
            code,
            String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr,
        )
    }

    /// The output of `context --path <path> --budget <budget>`.
    fn context(&self, path: &str, budget: u32) -> String {
        let b = budget.to_string();
        let (code, out, err) = self.run_committed(&["context", "--path", path, "--budget", &b]);
        assert_eq!(code, 0, "{out}{err}");
        out
    }
}

/// The configuration of the layout of the real project: foundation files,
/// rules, requirements, interfaces, decisions and area summaries. The summaries
/// roll up the requirements, the interfaces and the decisions. The tests are
/// the files `*.test.ts`.
const HEAD: &str = "[evidence]\ntests = [\"**/*.test.ts\"]\n\n[layers.foundation]\ntypes = [\"product\", \"system\", \"terms\"]\nfiles = [\"product.md\", \"system.md\", \"terms.md\"]\n\n[layers.rules]\ntypes = [\"rule\"]\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.interfaces]\ntypes = [\"interface\"]\n\n[layers.decisions]\ntypes = [\"decision\"]\n\n[layers.summaries]\ntypes = [\"summary\"]\nrolls-up = [\"requirements\", \"interfaces\", \"decisions\"]\n\n";

/// A sentence pool, so that each summary has a body of a real size.
const POOL: [&str; 8] = [
    "The controller keeps the state of each device in one record.",
    "A device that does not answer in time is marked as lost.",
    "Each report carries the time of the reading and its unit.",
    "The operator can read the last state of each area.",
    "A change of a limit takes effect at the next cycle.",
    "The log keeps each order with its result.",
    "A fault stops the cycle and raises one alert.",
    "The areas share no state except the clock.",
];

fn para(sentences: usize, seed: usize) -> String {
    (0..sentences)
        .map(|i| POOL[(seed + i) % POOL.len()])
        .collect::<Vec<_>>()
        .join(" ")
}

fn requirements(title: &str, keys: [&str; 2], seed: usize) -> String {
    format!(
        "---\nstatus: active\n---\n# {title}\n\n{}\n\n## Requirements\n\n- **{}**: The controller SHALL keep this rule. {}\n- **{}**: The controller SHALL keep this other rule. {}\n",
        para(2, seed),
        keys[0],
        para(1, seed + 1),
        keys[1],
        para(1, seed + 2)
    )
}

/// Writes the summary of `area` with `new summary`, and gives it `body` under
/// the title and the extra lines of the front matter.
fn summary(r: &Repo, area: &str, extra: &str, body: &str) {
    let (code, out, err) = r.run(&["new", "summary", area]);
    assert_eq!(code, 0, "{out}{err}");
    let path = format!("docs/summaries/{area}.md");
    let text = fs::read_to_string(r.dir.join(&path)).unwrap();
    let at = text.find("\n---\n").expect("front matter") + 1;
    let title = area.rsplit('/').next().unwrap();
    r.write(
        &path,
        &format!("{}{extra}{}\n# {title}\n\n{body}\n", &text[..at], "---"),
    );
}

/// A roll-up document at the top: `rests-on: []`, then `refresh --holds`.
fn top(r: &Repo, path: &str, id: &str, title: &str, body: &str) {
    r.write(
        path,
        &format!("---\nrests-on: []\n---\n# {title}\n\n{body}\n"),
    );
    let (code, out, err) = r.run(&["refresh", id, "--holds"]);
    assert_eq!(code, 0, "{out}{err}");
}

fn test_file(covers: &[&str]) -> String {
    covers
        .iter()
        .enumerate()
        .map(|(i, t)| format!("// covers: {t}\ntest('case {i}', () => {{}});\n"))
        .collect()
}

/// The paths of the fixture, one for each rule and each limit.
///
/// - `packages/x/src/a.ts`: a test beside it covers a requirement of `valves`
///   and one of `sensors` (rule 2).
/// - `packages/x/src/deep/f.ts`: no test in its folder, so the climb goes up to
///   `packages/x/src`.
/// - `packages/v/src/g.ts`: the test is in `packages/v/test`, and the manifest of
///   the package is in `packages/v`.
/// - `packages/w/src/d.ts`: a test beside it covers `valves`, but a summary
///   names the file in its `applies-to` (rule 1).
/// - `packages/y/src/b.ts`: no test; an interface and a decision of `sensors`
///   cite it (rule 3).
/// - `packages/z/src/c.ts`: a package with no test and no citation (rule 4).
/// - `tools/h.sh`: no manifest, no test, and no citation (rule 4).
const EVIDENCE: &str = "packages/x/src/a.ts";
const DEEP: &str = "packages/x/src/deep/f.ts";
const OWN_TEST: &str = "packages/v/src/g.ts";
const EXPLICIT: &str = "packages/w/src/d.ts";
const CITED: &str = "packages/y/src/b.ts";
const BARE: &str = "packages/z/src/c.ts";
const TOOL: &str = "tools/h.sh";

fn real_layout() -> Repo {
    let r = Repo::with(HEAD);
    for (path, title, keys, seed) in [
        (
            "requirements/valves/flow",
            "Flow",
            ["flow-open", "flow-close"],
            0,
        ),
        (
            "requirements/sensors/probe",
            "Probe",
            ["probe-read", "probe-fail"],
            2,
        ),
        (
            "requirements/reports/daily",
            "Daily report",
            ["daily-send", "daily-keep"],
            4,
        ),
    ] {
        r.write(&format!("docs/{path}.md"), &requirements(title, keys, seed));
    }
    r.write(
        "docs/interfaces/sensors/api.md",
        &format!(
            "---\nstatus: active\n---\n# Sensor API\n\n- **api-read**: The sensor API SHALL return the last reading. It lives in `{CITED}`.\n"
        ),
    );
    r.write(
        "docs/decisions/sensors/use-poll.md",
        &format!(
            "---\nstatus: accepted\n---\n# Poll the sensors\n\n## Context and Problem Statement\n\nThe sensors push no data. See `{CITED}`.\n\n## Decision Outcome\n\nThe controller polls each sensor once in a second.\n"
        ),
    );
    r.write(
        "docs/rules/style.md",
        "---\ntype: rule\nstatus: active\n---\n# Style\n\n## Rules\n\n- **short-lines**: Each line SHALL have at most 100 characters.\n",
    );
    r.write(
        "docs/terms.md",
        "---\n---\n# Terms\n\n- **reading**: the value that a sensor returns.\n",
    );
    for (path, text) in [
        ("packages/x/package.json", "{}\n"),
        ("packages/x/src/a.ts", "export const a = 1;\n"),
        ("packages/x/src/deep/f.ts", "export const f = 1;\n"),
        (
            "packages/x/src/__tests__/a.test.ts",
            &test_file(&[
                "requirements/valves/flow#flow-open",
                "requirements/sensors/probe#probe-read",
            ]),
        ),
        ("packages/v/package.json", "{}\n"),
        ("packages/v/src/g.ts", "export const g = 1;\n"),
        (
            "packages/v/test/g.test.ts",
            &test_file(&["requirements/reports/daily#daily-send"]),
        ),
        ("packages/w/package.json", "{}\n"),
        ("packages/w/src/d.ts", "export const d = 1;\n"),
        (
            "packages/w/src/d.test.ts",
            &test_file(&["requirements/valves/flow#flow-close"]),
        ),
        ("packages/y/package.json", "{}\n"),
        ("packages/y/src/b.ts", "export const b = 1;\n"),
        ("packages/z/package.json", "{}\n"),
        ("packages/z/src/c.ts", "export const c = 1;\n"),
        ("tools/h.sh", "echo tool\n"),
    ] {
        r.write(path, text);
    }
    summary(
        &r,
        "valves",
        "",
        &format!("{}\n\n## Motion\n\n{}", para(8, 0), para(8, 3)),
    );
    summary(
        &r,
        "sensors",
        "",
        &format!("{}\n\n## Reading\n\n{}", para(8, 1), para(8, 4)),
    );
    summary(
        &r,
        "reports",
        "applies-to: [\"packages/w/**\"]\n",
        &format!("{}\n\n## Delivery\n\n{}", para(8, 2), para(8, 5)),
    );
    top(
        &r,
        "docs/system.md",
        "system",
        "Control system",
        &format!("{}\n\n## Parts\n\n{}", para(6, 0), para(6, 4)),
    );
    top(
        &r,
        "docs/product.md",
        "product",
        "Control product",
        &format!("{}\n\n## Users\n\n{}", para(6, 2), para(6, 6)),
    );
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    r
}

/// True for the header of a full section of the tier `summary`: the header
/// ends with the tier, and `stale` can follow it.
fn is_tier_header(line: &str) -> bool {
    line.starts_with("<!-- ")
        && line.contains(" h:")
        && (line.ends_with(" summary -->") || line.ends_with(" summary stale -->"))
}

/// The sections of the tier `summary` of a text output: the id, and true if
/// the section is in full. A full section has a header line, and a stub has a
/// line of the list.
fn tier(out: &str) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    for line in out.lines() {
        if is_tier_header(line) {
            found.push((line.split(' ').nth(1).unwrap().to_string(), true));
        } else if line.starts_with("- `") && line.contains(" (summary)") {
            let id = line.trim_start_matches("- `").split('`').next().unwrap();
            found.push((id.to_string(), false));
        }
    }
    found
}

/// The documents of the tier, without the anchor, sorted.
fn tier_docs(out: &str) -> Vec<String> {
    let mut docs: Vec<String> = tier(out)
        .into_iter()
        .map(|(id, _)| id.split('#').next().unwrap().to_string())
        .collect();
    docs.sort();
    docs.dedup();
    docs
}

/// The note line that says which rule applied.
fn note(out: &str) -> String {
    out.lines()
        .find(|l| l.starts_with("<!-- summary: "))
        .unwrap_or_else(|| panic!("no note of the summary in {out}"))
        .to_string()
}

fn used(out: &str) -> u32 {
    // `<!-- spec-dna context V: ...; N of M characters; ...`
    let head = out.lines().next().unwrap();
    let at = head.find(" of ").unwrap();
    head[..at].rsplit(' ').next().unwrap().parse().unwrap()
}

/// The characters of the full sections of the tier and of its stub lines.
fn tier_chars(out: &str) -> usize {
    let mut total = 0;
    let mut open = false;
    for line in out.lines().skip(1) {
        if line.starts_with("<!-- ") && line.contains(" h:") {
            open = is_tier_header(line);
            if open {
                total += line.chars().count() + 1;
            }
        } else if line.starts_with("<!--") {
            open = false;
        } else if (line.starts_with("- `") && line.contains(" (summary)")) || open {
            total += line.chars().count() + 1;
        }
    }
    total
}

fn docs(names: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = names.iter().map(|s| s.to_string()).collect();
    v.sort();
    v
}

#[test]
fn the_fixture_has_the_layout_of_a_real_project() {
    let r = real_layout();
    // No requirement document names a source path, so rule 3 cannot serve a
    // summary for a file that only a test reaches.
    for doc in [
        "requirements/valves/flow",
        "requirements/sensors/probe",
        "requirements/reports/daily",
    ] {
        let text = fs::read_to_string(r.dir.join(format!("docs/{doc}.md"))).unwrap();
        assert!(!text.contains("packages/"), "{doc}");
    }
}

#[test]
fn rule_2_serves_the_summaries_of_the_requirements_that_the_tests_beside_the_file_cover() {
    let r = real_layout();
    let out = r.context(EVIDENCE, 8_000);
    // The tests cover a requirement of `valves` and one of `sensors`. The
    // summaries of these 2 areas rest on them, and `system` and `product` rest
    // on the summaries. The summary of `reports` is not in the tier.
    assert_eq!(
        tier_docs(&out),
        docs(&["product", "system", "summaries/sensors", "summaries/valves"]),
        "{out}"
    );
    assert_eq!(
        note(&out),
        "<!-- summary: evidence, tests under packages/x/src -->",
        "{out}"
    );
}

#[test]
fn rule_2_climbs_to_the_first_directory_with_a_tag() {
    let r = real_layout();
    // A file in a folder with no test: the tests are in `packages/x/src`.
    let out = r.context(DEEP, 8_000);
    assert_eq!(
        note(&out),
        "<!-- summary: evidence, tests under packages/x/src -->",
        "{out}"
    );
    assert!(tier_docs(&out).contains(&"summaries/valves".to_string()));
    // A package whose tests are in a sibling folder `test`: the manifest
    // directory is the nearest one.
    let out = r.context(OWN_TEST, 8_000);
    assert_eq!(
        note(&out),
        "<!-- summary: evidence, tests under packages/v -->",
        "{out}"
    );
    assert_eq!(
        tier_docs(&out),
        docs(&["product", "system", "summaries/reports"]),
        "{out}"
    );
}

#[test]
fn the_climb_stops_at_the_manifest_of_the_package() {
    let r = real_layout();
    // `packages/y` has a manifest and no test. The tests of its siblings are
    // not its tags: rule 2 gives no result, and the citation serves the file.
    let out = r.context(CITED, 8_000);
    assert_ne!(
        note(&out),
        "<!-- summary: evidence, tests under packages -->"
    );
    assert!(!note(&out).contains("evidence"), "{out}");
}

#[test]
fn rule_1_serves_the_summary_that_names_the_file_in_its_applies_to() {
    let r = real_layout();
    let out = r.context(EXPLICIT, 8_000);
    // A test beside the file covers `valves`, but the explicit rule comes
    // first: the tier has `reports` and the summaries above it.
    assert_eq!(
        tier_docs(&out),
        docs(&["product", "system", "summaries/reports"]),
        "{out}"
    );
    assert_eq!(note(&out), "<!-- summary: applies-to -->", "{out}");
}

#[test]
fn rule_3_serves_the_summaries_of_the_areas_of_the_documents_that_cite_the_file() {
    let r = real_layout();
    let out = r.context(CITED, 8_000);
    // The interface and the decision of `sensors` cite the file.
    assert_eq!(
        tier_docs(&out),
        docs(&["product", "system", "summaries/sensors"]),
        "{out}"
    );
    assert_eq!(note(&out), "<!-- summary: citation -->", "{out}");
}

#[test]
fn rule_4_serves_the_top_level_and_one_line_for_each_area() {
    let r = real_layout();
    for path in [BARE, TOOL] {
        let out = r.context(path, 8_000);
        assert_eq!(
            tier_docs(&out),
            docs(&[
                "product",
                "system",
                "summaries/reports",
                "summaries/sensors",
                "summaries/valves"
            ]),
            "{path}: {out}"
        );
        assert_eq!(note(&out), "<!-- summary: fallback -->", "{path}: {out}");
        // An area has a stub line only. The heads are in full.
        for (id, full) in tier(&out) {
            let area = id.starts_with("summaries/");
            assert_eq!(full, !area, "{path}: {id}: {out}");
        }
    }
}

#[test]
fn rule_1_ignores_an_entry_that_is_no_repository_path() {
    let r = real_layout();
    // An empty entry would match every path. The rule skips it, so the file of
    // rule 4 still gets the fallback.
    let path = "docs/summaries/reports.md";
    let text = fs::read_to_string(r.dir.join(path)).unwrap();
    r.write(
        path,
        &text.replace(
            "applies-to: [\"packages/w/**\"]",
            "applies-to: [\"\", \"/tools\"]",
        ),
    );
    let out = r.context(BARE, 8_000);
    assert_eq!(note(&out), "<!-- summary: fallback -->", "{out}");
}

#[test]
fn the_fallback_keeps_a_citing_section_of_the_system_document_in_its_tier() {
    let r = real_layout();
    let path = "docs/system.md";
    let text = fs::read_to_string(r.dir.join(path)).unwrap();
    r.write(
        path,
        &text.replace(
            "## Parts\n",
            &format!("## Parts\n\nThe tool is `{TOOL}`.\n"),
        ),
    );
    let out = r.context(TOOL, 8_000);
    assert_eq!(note(&out), "<!-- summary: fallback -->", "{out}");
    assert!(
        out.lines()
            .any(|l| l.starts_with("<!-- system#parts ") && l.ends_with(" system cites -->")),
        "{out}"
    );
    // The title section of the document cites the file too, so it stays in
    // that tier, and the tier `summary` adds no second unit for it.
    assert!(
        out.lines()
            .any(|l| l.starts_with("<!-- system#control-system ")
                && l.ends_with(" system cites -->")),
        "{out}"
    );
    assert!(
        !tier(&out)
            .iter()
            .any(|(id, _)| id == "system#control-system"),
        "{out}"
    );
}

#[test]
fn the_climb_stops_at_the_manifest_of_a_package_that_git_does_not_track_yet() {
    let r = real_layout();
    // A new package with no commit: its manifest ends the climb, so the tests
    // of the other packages are not its tags.
    r.write("packages/n/package.json", "{}\n");
    r.write("packages/n/src/q.ts", "export const q = 1;\n");
    let out = r.context("packages/n/src/q.ts", 8_000);
    assert_eq!(note(&out), "<!-- summary: fallback -->", "{out}");
}

#[test]
fn rule_1_trims_an_entry_as_check_does() {
    let r = real_layout();
    let path = "docs/summaries/reports.md";
    let text = fs::read_to_string(r.dir.join(path)).unwrap();
    r.write(
        path,
        &text.replace("\"packages/w/**\"", "\" packages/w/** \""),
    );
    let out = r.context(EXPLICIT, 8_000);
    assert_eq!(note(&out), "<!-- summary: applies-to -->", "{out}");
}

#[test]
fn the_fallback_moves_a_head_that_only_the_tier_more_plans_into_the_tier_summary() {
    let r = real_layout();
    // A rule cites the file and depends on a section of `product`. The plan then holds the title section of `product` in the tier
    // `more`, as a stub. Rule 4 serves that head in full in the tier `summary`,
    // once.
    r.write(
        "docs/rules/tool.md",
        &format!(
            "---\ntype: rule\nstatus: active\ndepends-on: [product#users]\n---\n# Run the tool\n\nRun `{TOOL}` in the tools folder.\n"
        ),
    );
    let out = r.context(TOOL, 8_000);
    assert_eq!(note(&out), "<!-- summary: fallback -->", "{out}");
    let heads: Vec<_> = out
        .lines()
        .filter(|l| l.contains("product#control-product"))
        .collect();
    assert_eq!(heads.len(), 1, "{heads:?}\n{out}");
    assert!(
        heads[0].starts_with("<!-- product#control-product ")
            && heads[0].ends_with(" product summary -->"),
        "{heads:?}\n{out}"
    );
}

#[test]
fn the_fallback_keeps_the_section_of_a_summary_that_cites_the_file() {
    let r = real_layout();
    // The title section of the summary `valves` cites the file of rule 4. It
    // stays in the tier `cites`, in full, as before this change.
    let path = "docs/summaries/valves.md";
    let text = fs::read_to_string(r.dir.join(path)).unwrap();
    r.write(
        path,
        &text.replacen(
            "# valves\n",
            &format!("# valves\n\nThe code is `{BARE}`.\n"),
            1,
        ),
    );
    let out = r.context(BARE, 8_000);
    assert_eq!(note(&out), "<!-- summary: fallback -->", "{out}");
    assert!(
        out.lines()
            .any(|l| l.starts_with("<!-- summaries/valves#valves ")
                && l.ends_with(" summary cites -->")),
        "{out}"
    );
    // The area has no second line in the tier.
    let valves: Vec<_> = tier(&out)
        .into_iter()
        .filter(|(id, _)| id == "summaries/valves#valves")
        .collect();
    assert!(valves.is_empty(), "{valves:?}\n{out}");
}

/// The tier of each rule at 4,000, 8,000 and 20,000: the characters that the
/// output uses and that the tier uses, and each section of the tier with the
/// word `(stub)` for a stub line. The order is the order of the output.
const TIERS: &str = "\
applies-to    4000 used   2107 tier  1899 chars  product#control-product, system#control-system, summaries/reports#reports, summaries/reports#delivery, product#users (stub), system#parts (stub)
applies-to    8000 used   2731 tier  2525 chars  product#control-product, product#users, system#control-system, system#parts, summaries/reports#reports, summaries/reports#delivery
applies-to   20000 used   2731 tier  2525 chars  product#control-product, product#users, system#control-system, system#parts, summaries/reports#reports, summaries/reports#delivery
evidence      4000 used   2191 tier  1982 chars  product#control-product, system#control-system, summaries/sensors#sensors, summaries/valves#valves, system#parts (stub), summaries/sensors#reading (stub), summaries/valves#motion (stub)
evidence      8000 used   3707 tier  3502 chars  product#control-product, product#users, system#control-system, system#parts, summaries/sensors#sensors, summaries/sensors#reading, summaries/valves#valves, summaries/valves#motion
evidence     20000 used   3707 tier  3502 chars  product#control-product, product#users, system#control-system, system#parts, summaries/sensors#sensors, summaries/sensors#reading, summaries/valves#valves, summaries/valves#motion
citation      4000 used   2782 tier  1897 chars  product#control-product, system#control-system, summaries/sensors#sensors, summaries/sensors#reading, product#users (stub), system#parts (stub)
citation      8000 used   3406 tier  2523 chars  product#control-product, product#users, system#control-system, system#parts, summaries/sensors#sensors, summaries/sensors#reading
citation     20000 used   3406 tier  2523 chars  product#control-product, product#users, system#control-system, system#parts, summaries/sensors#sensors, summaries/sensors#reading
fallback      4000 used   1225 tier  1016 chars  product#control-product, system#control-system, summaries/reports#reports (stub), summaries/sensors#sensors (stub), summaries/valves#valves (stub)
fallback      8000 used   1225 tier  1016 chars  product#control-product, system#control-system, summaries/reports#reports (stub), summaries/sensors#sensors (stub), summaries/valves#valves (stub)
fallback     20000 used   1225 tier  1016 chars  product#control-product, system#control-system, summaries/reports#reports (stub), summaries/sensors#sensors (stub), summaries/valves#valves (stub)
";

#[test]
fn each_rule_serves_its_tier_and_keeps_the_sizes_at_4000_8000_and_20000() {
    let r = real_layout();
    let mut table = String::new();
    for (rule, path) in [
        ("applies-to", EXPLICIT),
        ("evidence", EVIDENCE),
        ("citation", CITED),
        ("fallback", BARE),
    ] {
        for budget in [4_000, 8_000, 20_000] {
            let out = r.context(path, budget);
            assert!(note(&out).contains(rule), "{rule} at {budget}: {out}");
            // The tier never goes over a half of the budget.
            assert!(used(&out) <= budget, "{rule} at {budget}: {out}");
            assert!(
                tier_chars(&out) <= (budget / 2) as usize,
                "{rule} at {budget}: {} characters of the tier\n{out}",
                tier_chars(&out)
            );
            let ids: Vec<String> = tier(&out)
                .iter()
                .map(|(id, full)| format!("{id}{}", if *full { "" } else { " (stub)" }))
                .collect();
            table.push_str(&format!(
                "{rule:11} {budget:6} used {:6} tier {:5} chars  {}\n",
                used(&out),
                tier_chars(&out),
                ids.join(", ")
            ));
        }
    }
    assert_eq!(table, TIERS);
}

#[test]
fn the_json_output_names_the_rule() {
    let r = real_layout();
    for (path, rule) in [
        (EXPLICIT, "applies-to"),
        (EVIDENCE, "evidence"),
        (CITED, "citation"),
        (BARE, "fallback"),
    ] {
        let (code, out, err) = r.run_committed(&["context", "--path", path, "--json"]);
        assert_eq!(code, 0, "{out}{err}");
        assert!(
            out.contains(&format!("\"summary_by\":\"{rule}\"")),
            "{path}: {out}"
        );
        // The key comes after `omitted` and before `units`.
        let at = out.find("\"summary_by\"").unwrap();
        assert!(out.find("\"omitted\"").unwrap() < at, "{out}");
        assert!(at < out.find("\"units\"").unwrap(), "{out}");
    }
}

#[test]
fn a_request_with_a_document_target_or_a_query_has_no_note_and_no_key() {
    let r = real_layout();
    for args in [
        vec!["context", "requirements/valves/flow", "--path", EVIDENCE],
        vec!["context", "--path", EVIDENCE, "--query", "valve flow"],
    ] {
        let (code, out, err) = r.run_committed(&args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        assert!(!out.contains("<!-- summary: "), "{args:?}: {out}");
        let mut json_args = args.clone();
        json_args.push("--json");
        let (code, out, err) = r.run_committed(&json_args);
        assert_eq!(code, 0, "{json_args:?}: {out}{err}");
        assert!(!out.contains("summary_by"), "{json_args:?}: {out}");
    }
}

#[test]
fn a_tree_with_no_roll_up_document_keeps_its_output() {
    let head = "[evidence]\ntests = [\"**/*.test.ts\"]\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.rules]\ntypes = [\"rule\"]\n\n";
    let r = Repo::with(head);
    r.write(
        "docs/requirements/valves/flow.md",
        &requirements("Flow", ["flow-open", "flow-close"], 0),
    );
    r.write("packages/x/package.json", "{}\n");
    r.write("packages/x/src/a.ts", "export const a = 1;\n");
    r.write(
        "packages/x/src/a.test.ts",
        &test_file(&["requirements/valves/flow#flow-open"]),
    );
    let (code, out, err) = r.run(&["context", "--path", "packages/x/src/a.ts"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("<!-- summary: "), "{out}");
    assert!(tier(&out).is_empty(), "{out}");
    let (code, json, err) =
        r.run_committed(&["context", "--path", "packages/x/src/a.ts", "--json"]);
    assert_eq!(code, 0, "{json}{err}");
    assert!(!json.contains("summary_by"), "{json}");
}

/// The recall and the size of `context --path` on the fixture, for the report
/// of the change. It asserts nothing, so it runs on the binary of the base too:
/// `cargo test --test context_evidence report_the_retrieval -- --ignored
/// --nocapture`. The required sections of a file are the title sections of the
/// summaries of the areas that its tests cover, that its `applies-to` names,
/// or that a document citing it belongs to. Recall (full) counts a required
/// section in full, and recall (listed) counts a section in full or listed.
#[test]
#[ignore = "prints numbers for the report"]
fn report_the_retrieval_of_the_paths() {
    let r = real_layout();
    let cases: [(&str, &[&str]); 5] = [
        (
            EVIDENCE,
            &["summaries/valves#valves", "summaries/sensors#sensors"],
        ),
        (OWN_TEST, &["summaries/reports#reports"]),
        (EXPLICIT, &["summaries/reports#reports"]),
        (CITED, &["summaries/sensors#sensors"]),
        (BARE, &[]),
    ];
    println!("path budget recall_full recall_listed chars tier_sections");
    for (path, need) in cases {
        for budget in [4_000, 8_000, 20_000] {
            let out = r.context(path, budget);
            let got = tier(&out);
            let full = need
                .iter()
                .filter(|n| got.iter().any(|(id, f)| id == *n && *f))
                .count();
            let listed = need
                .iter()
                .filter(|n| got.iter().any(|(id, _)| id == *n))
                .count();
            let ratio = |k: usize| {
                if need.is_empty() {
                    "n/a".to_string()
                } else {
                    format!("{:.2}", k as f64 / need.len() as f64)
                }
            };
            println!(
                "{path} {budget} {} {} {} {}",
                ratio(full),
                ratio(listed),
                out.chars().count(),
                got.len()
            );
        }
    }
}
