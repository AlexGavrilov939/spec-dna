//! Integration tests of the test report as evidence (design 0.8.0, D1):
//! `spec-dna evidence stamp`, `check --reports`, the bind of a `covers:` tag to
//! a test case, SD613 to SD617, and the step 5 of `finish`.
//!
//! Each fixture is a pull request. The base commit is on `main`, and it holds
//! the folder of the change `dose`, with a delta line that adds the requirement
//! `requirements/valves#flush`. The branch `feature` adds the requirement, the
//! tests and deletes the folder, as the pull request of `finish` does. The
//! reports are in `reports/`, which git ignores. The 5 reports of the runners
//! are small neutral examples of the files that the runners write.

mod common;
/// The JSON reader of the binary: it reads the output of `check --json`.
#[path = "../src/json.rs"]
#[allow(dead_code)]
mod json;

use common::*;
use sha2::{Digest, Sha256};

const VALVES: &str = "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **close**: The controller SHALL close the valve in 5 seconds.\n- **open**: The controller SHALL open the valve in 5 seconds.\n";
const FLUSH: &str = "- **flush**: The controller SHALL flush the line.\n";
const FOLDER: &str = "docs/intent/dose";
const TAG: &str = "requirements/valves#flush";

fn config(profile: &str, evidence: &str) -> String {
    config_with(profile, "", evidence)
}

/// The configuration, with the lines `rules` added to `[rules]`.
fn config_with(profile: &str, rules: &str, evidence: &str) -> String {
    format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\n\n[rules]\nSD608 = \"off\"\n{rules}\n[evidence]\n{evidence}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\nstale-days = 14\n"
    )
}

const REPORTS: &str = "reports = [\"reports/*\"]\n";

/// The pull request: the base on `main`, then the branch `feature` with the
/// requirement, the test files and no folder of the change. The result has
/// no report yet.
fn pr(profile: &str, evidence: &str, tests: &[(&str, &str)]) -> Repo {
    pr_with(profile, "", evidence, tests)
}

/// Like `pr`, with the lines `rules` added to `[rules]`.
fn pr_with(profile: &str, rules: &str, evidence: &str, tests: &[(&str, &str)]) -> Repo {
    pr_in(&config_with(profile, rules, evidence), tests)
}

/// Like `pr`, with the text of the configuration.
fn pr_in(config: &str, tests: &[(&str, &str)]) -> Repo {
    pr_class_in("higher-risk", config, tests)
}

/// Like `pr_in`, with the `class` of the intent.
fn pr_class_in(class: &str, config: &str, tests: &[(&str, &str)]) -> Repo {
    let r = Repo::with_config(config);
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", VALVES);
    r.write("src/valves.py", "x = 1\n");
    r.write("tests/test_other.py", "# nothing\n");
    r.write(
        &format!("{FOLDER}/intent.md"),
        &format!(
            "---\nstatus: accepted\nclass: {class}\n---\n# Dose\n\n## Intent\n\nFlush the line.\n"
        ),
    );
    r.write(
        &format!("{FOLDER}/plan.md"),
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n- `tests/valve.sh`\n- `tests/valves.test.ts`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
    );
    r.write(
        &format!("{FOLDER}/spec.md"),
        &format!(
            "---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- ADD {TAG}: The controller SHALL flush the line.\n"
        ),
    );
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write("docs/requirements/valves.md", &format!("{VALVES}{FLUSH}"));
    for (path, text) in tests {
        r.write(path, text);
    }
    std::fs::remove_dir_all(r.dir.join(FOLDER)).unwrap();
    r.commit("finish");
    r
}

/// The text of a pytest report (`junit_family = xunit2`): a `classname` and a
/// `name`, with no `file`. `child` is the element in the case.
fn junit(suite: &str, cases: &[(&str, &str, &str)]) -> String {
    let body: String = cases
        .iter()
        .map(|(cn, name, child)| {
            format!("<testcase classname=\"{cn}\" name=\"{name}\" time=\"0.01\">{child}</testcase>")
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><testsuites><testsuite name=\"{suite}\" errors=\"0\" failures=\"0\" skipped=\"0\" tests=\"{}\" time=\"0.1\">{body}</testsuite></testsuites>",
        cases.len()
    )
}

const SKIPPED: &str = "<skipped type=\"skip\" message=\"later\"/>";
const FAILED: &str = "<failure message=\"assert False\">trace</failure>";

/// The test of a pytest file with the tag above `test_closes_on_timeout`.
const PY_TEST: &str =
    "# covers: requirements/valves#flush\ndef test_closes_on_timeout():\n    assert True\n";

fn stamp(r: &Repo) {
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
}

fn check(r: &Repo, extra: &[&str]) -> (i32, String) {
    let mut args = vec!["check", "--reports", "--base", "main"];
    args.extend(extra);
    let (code, out, err) = r.run(&args);
    (code, format!("{out}{err}"))
}

fn lines<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines()
        .filter(|l| {
            l.contains(&format!(": error {code} ")) || l.contains(&format!(": warning {code} "))
        })
        .collect()
}

fn has(out: &str, code: &str) -> bool {
    !lines(out, code).is_empty()
}

/// A pull request with one pytest report that holds `child` for the case.
fn pytest_pr(profile: &str, child: &str) -> Repo {
    pytest_pr_with(profile, "", child)
}

/// Like `pytest_pr`, with the lines `rules` added to `[rules]`.
fn pytest_pr_with(profile: &str, rules: &str, child: &str) -> Repo {
    let r = pr_with(
        profile,
        rules,
        REPORTS,
        &[("tests/test_valves.py", PY_TEST)],
    );
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", child)],
        ),
    );
    stamp(&r);
    r
}

// The proof of a requirement of a change (SD617)

#[test]
fn a_skipped_case_gives_sd617_and_a_passed_case_gives_none() {
    let r = pytest_pr("strict", SKIPPED);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains(": error SD617 "), "{out}");
    assert!(found[0].contains("`requirements/valves#flush`"), "{out}");
    assert!(
        found[0].contains("`test_closes_on_timeout` was skipped"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
    // The same tree with the case passed.
    let r = pytest_pr("strict", "");
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD617"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_failed_case_gives_sd617_and_names_the_case() {
    let r = pytest_pr("standard", FAILED);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("`test_closes_on_timeout` failed"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_case_that_passed_after_a_rerun_counts_as_a_fail() {
    let r = pytest_pr("standard", "<flakyFailure message=\"x\"/>");
    let (_, out) = check(&r, &[]);
    assert!(has(&out, "SD617"), "{out}");
}

#[test]
fn without_the_flag_the_tag_is_the_evidence_as_in_0_7_1() {
    let r = pytest_pr("strict", SKIPPED);
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!has(&out, "SD617") && !has(&out, "SD613"), "{out}");
}

#[test]
fn a_verified_by_marker_keeps_its_meaning_and_needs_no_report() {
    let r = pr("strict", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
    r.write(
        "docs/requirements/valves.md",
        &format!("{VALVES}- **flush**: The controller SHALL flush the line. <!-- verified-by: tests/test_other.py -->\n"),
    );
    r.commit("verified");
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", SKIPPED)],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD617") && !has(&out, "SD616"), "{out}");
    assert_eq!(code, 0, "{out}");
}

// The runners: the shapes of the reports of 7 runners (design 0.8.1, D82). The
// names of the projects are made up.

/// One runner: the test file with its tag, a twin file that has a test of the
/// same name, and the reports that the runner writes.
struct Runner {
    name: &'static str,
    path: &'static str,
    test: &'static str,
    /// A second test file with a test of the same name, and no tag. It is in
    /// another class, module or package, as the runner needs.
    twin_path: &'static str,
    twin_test: &'static str,
    /// The reports: the child of the case under the tag, then the child of the
    /// case of the twin, or `None` for a report with no twin.
    report: fn(&str, Option<&str>) -> Reports,
}

/// The reports of a runner as (file, text).
type Reports = Vec<(&'static str, String)>;

/// The test file of a Vitest or Jest test with the tag above the test.
const JS_TEST: &str = "describe('Valves', () => {\n  // covers: requirements/valves#flush\n  it('closes on timeout', () => {\n    expect(1).toBe(1);\n  });\n});\n";
const JS_TWIN: &str = "describe('Valves', () => {\n  it('closes on timeout', () => {\n    expect(1).toBe(1);\n  });\n});\n";
/// The same files with the title of the test on the line below `it(`, and the
/// title of the group on the line below `describe(`.
const JS_TEST_2_LINES: &str = "describe(\n  'Valves',\n  () => {\n    // covers: requirements/valves#flush\n    it(\n      'closes on timeout',\n      () => {\n        expect(1).toBe(1);\n      },\n    );\n  },\n);\n";
const JS_TWIN_2_LINES: &str = "describe('Valves', () => {\n  it(\n    'closes on timeout',\n    () => {\n      expect(1).toBe(1);\n    },\n  );\n});\n";

fn runners() -> Vec<Runner> {
    vec![
        Runner {
            name: "pytest xunit2",
            path: "tests/test_valves.py",
            test: PY_TEST,
            twin_path: "tests/test_pumps.py",
            twin_test: "def test_closes_on_timeout():\n    assert True\n",
            report: |c, t| {
                let mut cases = vec![("tests.test_valves", "test_closes_on_timeout", c)];
                cases.extend(t.map(|t| ("tests.test_pumps", "test_closes_on_timeout", t)));
                vec![("r.xml", junit("pytest", &cases))]
            },
        },
        Runner {
            name: "cargo-nextest",
            path: "tests/valves.rs",
            test: "// covers: requirements/valves#flush\n#[test]\nfn closes() {\n    assert!(true);\n}\n",
            twin_path: "tests/pumps.rs",
            twin_test: "#[test]\nfn closes() {\n    assert!(true);\n}\n",
            report: |c, t| {
                let suite = |bin: &str, child: &str| {
                    format!(
                        "<testsuite name=\"app::{bin}\" tests=\"1\" disabled=\"0\" errors=\"0\" failures=\"0\"><testcase name=\"closes\" classname=\"app::{bin}\" timestamp=\"2026-01-01T00:00:00.000+00:00\" time=\"0.01\">{child}</testcase></testsuite>"
                    )
                };
                let twin = t.map(|t| suite("pumps", t)).unwrap_or_default();
                vec![(
                    "r.xml",
                    format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites name=\"nextest-run\" tests=\"2\" failures=\"0\" errors=\"0\" time=\"0.1\">{}{twin}</testsuites>",
                        suite("valves", c)
                    ),
                )]
            },
        },
        Runner {
            name: "Jest with addFileAttribute",
            path: "tests/valves.test.js",
            test: JS_TEST,
            twin_path: "tests/pumps.test.js",
            twin_test: JS_TWIN,
            report: |c, t| {
                let case = |file: &str, child: &str| {
                    format!(
                        "<testsuite name=\"Valves\" errors=\"0\" failures=\"0\" skipped=\"0\" time=\"0.3\" tests=\"1\"><testcase classname=\"Valves closes on timeout\" name=\"Valves closes on timeout\" time=\"0.002\" file=\"{file}\">{child}</testcase></testsuite>"
                    )
                };
                let twin = t
                    .map(|t| case("tests/pumps.test.js", t))
                    .unwrap_or_default();
                vec![(
                    "r.xml",
                    format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites name=\"jest tests\" tests=\"2\" failures=\"0\" errors=\"0\" time=\"0.5\">{}{twin}</testsuites>",
                        case("tests/valves.test.js", c)
                    ),
                )]
            },
        },
        Runner {
            name: "Jest with addFileAttribute, call head over 2 lines",
            path: "tests/valves.test.js",
            test: JS_TEST_2_LINES,
            twin_path: "tests/pumps.test.js",
            twin_test: JS_TWIN_2_LINES,
            report: |c, t| {
                let case = |file: &str, child: &str| {
                    format!(
                        "<testsuite name=\"Valves\" errors=\"0\" failures=\"0\" skipped=\"0\" time=\"0.3\" tests=\"1\"><testcase classname=\"Valves closes on timeout\" name=\"Valves closes on timeout\" time=\"0.002\" file=\"{file}\">{child}</testcase></testsuite>"
                    )
                };
                let twin = t
                    .map(|t| case("tests/pumps.test.js", t))
                    .unwrap_or_default();
                vec![(
                    "r.xml",
                    format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites name=\"jest tests\" tests=\"2\" failures=\"0\" errors=\"0\" time=\"0.5\">{}{twin}</testsuites>",
                        case("tests/valves.test.js", c)
                    ),
                )]
            },
        },
        Runner {
            name: "Vitest",
            path: "tests/valves.test.ts",
            test: JS_TEST,
            twin_path: "tests/pumps.test.ts",
            twin_test: JS_TWIN,
            report: |c, t| {
                let suite = |file: &str, child: &str| {
                    format!(
                        "<testsuite name=\"{file}\" timestamp=\"2026-01-01T00:00:00.000Z\" hostname=\"ci\" tests=\"1\" failures=\"0\" errors=\"0\" skipped=\"0\" time=\"0.001\"><testcase classname=\"{file}\" name=\"Valves &gt; closes on timeout\" time=\"0.001\">{child}</testcase></testsuite>"
                    )
                };
                let twin = t
                    .map(|t| suite("tests/pumps.test.ts", t))
                    .unwrap_or_default();
                vec![(
                    "r.xml",
                    format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\" ?><testsuites name=\"vitest tests\" tests=\"2\" failures=\"0\" errors=\"0\" time=\"0.01\">{}{twin}</testsuites>",
                        suite("tests/valves.test.ts", c)
                    ),
                )]
            },
        },
        Runner {
            name: "Vitest, call head over 2 lines",
            path: "tests/valves.test.ts",
            test: JS_TEST_2_LINES,
            twin_path: "tests/pumps.test.ts",
            twin_test: JS_TWIN_2_LINES,
            report: |c, t| {
                let suite = |file: &str, child: &str| {
                    format!(
                        "<testsuite name=\"{file}\" timestamp=\"2026-01-01T00:00:00.000Z\" hostname=\"ci\" tests=\"1\" failures=\"0\" errors=\"0\" skipped=\"0\" time=\"0.001\"><testcase classname=\"{file}\" name=\"Valves &gt; closes on timeout\" time=\"0.001\">{child}</testcase></testsuite>"
                    )
                };
                let twin = t
                    .map(|t| suite("tests/pumps.test.ts", t))
                    .unwrap_or_default();
                vec![(
                    "r.xml",
                    format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\" ?><testsuites name=\"vitest tests\" tests=\"2\" failures=\"0\" errors=\"0\" time=\"0.01\">{}{twin}</testsuites>",
                        suite("tests/valves.test.ts", c)
                    ),
                )]
            },
        },
        Runner {
            name: "Go, go-junit-report",
            path: "valves/sensor_test.go",
            test: "package valves\n\n// covers: requirements/valves#flush\nfunc TestTimeout(t *testing.T) {\n\tt.Run(\"no_reply\", func(t *testing.T) {})\n}\n",
            twin_path: "pumps/sensor_test.go",
            twin_test: "package pumps\n\nfunc TestTimeout(t *testing.T) {\n}\n",
            report: |c, t| {
                let suite = |pkg: &str, child: &str| {
                    format!(
                        "<testsuite name=\"example.org/app/{pkg}\" tests=\"2\" failures=\"0\" errors=\"0\" id=\"0\" hostname=\"ci\" time=\"0.000\" timestamp=\"2026-01-01T00:00:00Z\"><properties><property name=\"go.version\" value=\"go1.22\"></property></properties><testcase name=\"TestTimeout\" classname=\"example.org/app/{pkg}\" time=\"0.000\">{child}</testcase><testcase name=\"TestTimeout/no_reply\" classname=\"example.org/app/{pkg}\" time=\"0.000\">{child}</testcase></testsuite>"
                    )
                };
                let twin = t.map(|t| suite("pumps", t)).unwrap_or_default();
                vec![(
                    "r.xml",
                    format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites tests=\"4\">{}{twin}</testsuites>",
                        suite("valves", c)
                    ),
                )]
            },
        },
        Runner {
            name: "JUnit 5, Surefire",
            path: "src/test/java/com/example/ValveTest.java",
            test: "package com.example;\n\nclass ValveTest {\n    // covers: requirements/valves#flush\n    @Test\n    void flushesFirst() {\n        assertTrue(true);\n    }\n}\n",
            twin_path: "src/test/java/com/example/PumpTest.java",
            twin_test: "package com.example;\n\nclass PumpTest {\n    @Test\n    void flushesFirst() {\n        assertTrue(true);\n    }\n}\n",
            report: |c, t| {
                let suite = |class: &str, child: &str| {
                    format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuite version=\"3.0\" name=\"com.example.{class}\" time=\"0.01\" tests=\"1\" errors=\"0\" skipped=\"0\" failures=\"0\"><properties><property name=\"java.version\" value=\"21\"/></properties><testcase name=\"flushesFirst\" classname=\"com.example.{class}\" time=\"0.01\">{child}</testcase></testsuite>"
                    )
                };
                let mut out = vec![("TEST-com.example.ValveTest.xml", suite("ValveTest", c))];
                out.extend(t.map(|t| ("TEST-com.example.PumpTest.xml", suite("PumpTest", t))));
                out
            },
        },
        Runner {
            name: "PHPUnit",
            path: "tests/ValveTest.php",
            test: "<?php\n\nclass ValveTest extends TestCase\n{\n    // covers: requirements/valves#flush\n    public function testClosesOnTimeout()\n    {\n        $this->assertTrue(true);\n    }\n}\n",
            twin_path: "tests/PumpTest.php",
            twin_test: "<?php\n\nclass PumpTest extends TestCase\n{\n    public function testClosesOnTimeout()\n    {\n        $this->assertTrue(true);\n    }\n}\n",
            report: |c, t| {
                let suite = |class: &str, child: &str| {
                    format!(
                        "<testsuite name=\"Tests\\{class}\" file=\"/work/app/tests/{class}.php\" tests=\"1\" assertions=\"1\" errors=\"0\" failures=\"0\" skipped=\"0\" time=\"0.01\"><testcase name=\"testClosesOnTimeout with data set #0\" file=\"/work/app/tests/{class}.php\" line=\"9\" class=\"Tests\\{class}\" classname=\"Tests.{class}\" assertions=\"1\" time=\"0.01\">{child}</testcase></testsuite>"
                    )
                };
                let twin = t.map(|t| suite("PumpTest", t)).unwrap_or_default();
                let n = 1 + usize::from(t.is_some());
                vec![(
                    "r.xml",
                    format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites><testsuite name=\"Valves\" tests=\"{n}\" assertions=\"{n}\" errors=\"0\" failures=\"0\" skipped=\"0\" time=\"0.02\">{}{twin}</testsuite></testsuites>",
                        suite("ValveTest", c)
                    ),
                )]
            },
        },
    ]
}

/// A pull request with the test file of `run`, and the test file of its twin
/// when `twin` is set. The reports hold the cases as the runner writes them.
fn runner_pr(run: &Runner, child: &str, twin: Option<&str>) -> Repo {
    let mut files = vec![(run.path, run.test)];
    if twin.is_some() {
        files.push((run.twin_path, run.twin_test));
    }
    let r = pr("strict", REPORTS, &files);
    for (file, text) in (run.report)(child, twin) {
        r.write(&format!("reports/{file}"), &text);
    }
    stamp(&r);
    r
}

#[test]
fn a_tag_above_the_test_binds_to_its_case_in_the_report_of_each_runner() {
    for run in runners() {
        // Passed: the tag proves the requirement.
        let r = runner_pr(&run, "", None);
        let (code, out) = check(&r, &[]);
        assert!(!has(&out, "SD617"), "{}: {out}", run.name);
        assert_eq!(code, 0, "{}: {out}", run.name);
        // Each shape names its test file, so no bind is by name only.
        let (code, out) = check(&r, &["--all"]);
        assert!(!has(&out, "SD621"), "{}: {out}", run.name);
        assert_eq!(code, 0, "{}: {out}", run.name);
        // Skipped: the tag is bound, so the message names the skipped case.
        let r = runner_pr(&run, SKIPPED, None);
        let (code, out) = check(&r, &[]);
        let found = lines(&out, "SD617");
        assert_eq!(found.len(), 1, "{}: {out}", run.name);
        assert!(found[0].contains("was skipped"), "{}: {out}", run.name);
        assert_eq!(code, 1, "{}: {out}", run.name);
    }
}

#[test]
fn a_passed_twin_of_the_same_name_in_a_second_file_does_not_prove_the_tag() {
    let mut failed = Vec::new();
    for run in runners() {
        let r = runner_pr(&run, SKIPPED, Some(""));
        let (code, out) = check(&r, &[]);
        let found = lines(&out, "SD617");
        if found.len() != 1 || !found[0].contains("was skipped") || code != 1 {
            failed.push(format!("{}: {out}", run.name));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

// The bind

#[test]
fn a_tag_with_no_case_in_the_report_is_not_bound_and_the_message_names_case() {
    let r = pr("strict", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
    r.write(
        "reports/junit.xml",
        &junit("pytest", &[("tests.test_valves", "test_unrelated", "")]),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains(
            "names the test `test_closes_on_timeout` of the tag at tests/test_valves.py:1"
        ),
        "{out}"
    );
    assert!(found[0].contains("case:\"<name>\""), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_tag_with_case_binds_to_the_case_that_it_names() {
    // The block of the tag has no test word, so only `case:` binds.
    let test = "# covers: requirements/valves#flush case:\"closes on timeout\"\nVALUE = 1\n";
    let r = pr("strict", REPORTS, &[("tests/test_valves.py", test)]);
    r.write(
        "reports/junit.xml",
        &junit("pytest", &[("tests.test_valves", "closes on timeout", "")]),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD617") && !has(&out, "SD105"), "{out}");
    assert_eq!(code, 0, "{out}");
    // Without the name, the same report binds nothing.
    let test = "# covers: requirements/valves#flush\nVALUE = 1\n";
    let r = pr("strict", REPORTS, &[("tests/test_valves.py", test)]);
    r.write(
        "reports/junit.xml",
        &junit("pytest", &[("tests.test_valves", "closes on timeout", "")]),
    );
    stamp(&r);
    let (_, out) = check(&r, &[]);
    assert!(has(&out, "SD617"), "{out}");
}

// A call head over 2 lines, and the wildcard of `case:` (the change `bind-fixes`)

/// The test of Vitest with the tag above a test whose title is on the next line.
const VITEST_2_LINES: &str = "describe('Valves', () => {\n  // covers: requirements/valves#flush\n  it(\n    'closes on timeout',\n    () => {\n      expect(1).toBe(1);\n    },\n  );\n});\n";

#[test]
fn a_tag_above_a_call_with_the_title_on_the_next_line_binds_its_case() {
    let case = [("tests/valves.test.ts", "Valves > closes on timeout")];
    let run = |child: &str| {
        let cases: Vec<(&str, &str, &str)> = case.iter().map(|(f, n)| (*f, *n, child)).collect();
        bind_check("tests/valves.test.ts", VITEST_2_LINES, &cases)
    };
    let (code, out) = run("");
    assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
    // The bind is real: a skipped case is named.
    let (code, out) = run(SKIPPED);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("was skipped"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_tag_above_a_test_in_a_group_head_over_2_lines_binds_its_case() {
    let layouts = [
        // The title and the callback on the line below the head.
        "describe(\n  'Valves', () => {\n    // covers: requirements/valves#flush\n    it('closes on timeout', () => {\n      expect(1).toBe(1);\n    });\n  },\n);\n",
        // The title and the callback on 2 lines.
        "describe(\n  'Valves',\n  () => {\n    // covers: requirements/valves#flush\n    it('closes on timeout', () => {\n      expect(1).toBe(1);\n    });\n  },\n);\n",
        // Both heads over 2 lines.
        "describe(\n  'Valves',\n  () => {\n    // covers: requirements/valves#flush\n    it(\n      'closes on timeout',\n      () => {\n        expect(1).toBe(1);\n      },\n    );\n  },\n);\n",
    ];
    for (i, text) in layouts.iter().enumerate() {
        let (code, out) = bind_check(
            "tests/valves.test.ts",
            text,
            &[("tests/valves.test.ts", "Valves > closes on timeout", "")],
        );
        assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{i}: {out}");
        assert_eq!(code, 0, "{i}: {out}");
    }
}

/// The test of a pytest file with a tag that names the cases of a test.
fn wild(value: &str) -> String {
    format!("# covers: requirements/valves#flush case:{value}\nVALUE = 1\n")
}

#[test]
fn a_wildcard_binds_each_case_whose_name_starts_with_the_text_before_the_star() {
    let both = [
        ("tests.test_valves", "closes[1]", ""),
        ("tests.test_valves", "closes[2]", ""),
    ];
    for value in ["\"closes*\"", "closes*"] {
        let (code, out) = bind_check("tests/test_valves.py", &wild(value), &both);
        assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{value}: {out}");
        assert_eq!(code, 0, "{value}: {out}");
    }
    // A name that has no tail syntax binds as well: the test is not a key.
    let (code, out) = bind_check(
        "tests/test_valves.py",
        &wild("\"close*\""),
        &[
            ("tests.test_valves", "closes slowly", ""),
            ("tests.test_valves", "closes fast", ""),
        ],
    );
    assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
    // Each case counts: a failed case and a skipped case are named.
    let (code, out) = bind_check(
        "tests/test_valves.py",
        &wild("\"closes*\""),
        &[
            ("tests.test_valves", "closes[1]", ""),
            ("tests.test_valves", "closes[2]", FAILED),
        ],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("`closes[2]` failed"), "{out}");
    assert_eq!(code, 1, "{out}");
    let (code, out) = bind_check(
        "tests/test_valves.py",
        &wild("\"closes*\""),
        &[
            ("tests.test_valves", "closes[1]", SKIPPED),
            ("tests.test_valves", "closes[2]", ""),
        ],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("`closes[1]` was skipped"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_value_with_no_star_stays_exact_and_a_wildcard_needs_a_text_before_it() {
    let both = [
        ("tests.test_valves", "closes[1]", ""),
        ("tests.test_valves", "closes[2]", ""),
    ];
    // Guard: the exact name of 1 row binds that row only.
    let (code, out) = bind_check("tests/test_valves.py", &wild("\"closes[1]\""), &both);
    assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
    // Guard: with no `*`, the head of the name binds no row.
    let (code, out) = bind_check("tests/test_valves.py", &wild("closes"), &both);
    assert!(has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
    // A star with no text before it is no wildcard: `*` binds no case.
    for value in ["*", "\"*\""] {
        let (code, out) = bind_check("tests/test_valves.py", &wild(value), &both);
        let found = lines(&out, "SD617");
        assert_eq!(found.len(), 1, "{value}: {out}");
        assert_eq!(code, 1, "{value}: {out}");
    }
    // The text before the star starts the name: it is no part inside it.
    let (code, out) = bind_check("tests/test_valves.py", &wild("\"losess*\""), &both);
    assert!(has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
    let (code, out) = bind_check("tests/test_valves.py", &wild("\"loses*\""), &both);
    assert!(has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
    // A wildcard that binds no case gives the reason `no-case`.
    let (code, out) = bind_check("tests/test_valves.py", &wild("\"opens*\""), &both);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("opens*"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_wildcard_that_binds_cases_of_a_module_name_of_2_files_is_a_weak_bind() {
    // `test_valves` is the module of 2 files, so the 2 cases fit both of them.
    let r = pr(
        "strict",
        REPORTS,
        &[
            ("tests/a/test_valves.py", &wild("\"closes*\"")),
            ("tests/b/test_valves.py", "def test_closes():\n    pass\n"),
        ],
    );
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[
                ("test_valves", "closes[1]", ""),
                ("test_valves", "closes[2]", ""),
            ],
        ),
    );
    stamp(&r);
    let (_, out) = check(&r, &[]);
    let found = lines(&out, "SD621");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("names the case `closes*`"), "{out}");
    assert!(found[0].contains("cause `not-unique`"), "{out}");
    assert!(!has(&out, "SD617"), "{out}");
}

#[test]
fn a_weak_pass_of_a_wildcard_does_not_stand_beside_a_failed_case_of_another_file() {
    // The line format has no full field, so the passed case is weak. The failed
    // case is of `tests/test_b.py`, and its name starts with the same text. As
    // for an exact name, it fails the tag.
    for (value, passed, failed) in [
        ("\"closes[1]\"", "closes[1]", "closes[1]"),
        ("\"closes*\"", "closes[1]", "closes[2]"),
    ] {
        let r = pr(
            "strict",
            REPORTS,
            &[
                ("tests/test_a.py", &wild(value)),
                ("tests/test_b.py", "def test_closes():\n    pass\n"),
            ],
        );
        // The failed case has the `file` of the other test file: it is no case
        // of the set, and only the rule of the weak pass sees it.
        r.write(
            "reports/lines.txt",
            &lines_report(&[("pass", "-", passed), ("fail", "tests/test_b.py", failed)]),
        );
        stamp(&r);
        let (code, out) = check(&r, &[]);
        let found = lines(&out, "SD617");
        assert_eq!(found.len(), 1, "{value}: {out}");
        assert!(found[0].contains(&format!("`{failed}`")), "{value}: {out}");
        assert!(found[0].contains("in tests/test_b.py"), "{value}: {out}");
        assert!(found[0].contains("failed"), "{value}: {out}");
        assert_eq!(code, 1, "{value}: {out}");
    }
}

/// The cases of the parameterised test are absent from the report (a rename or
/// a delete), and a test of the same file with a longer name has a case that
/// starts with the same text. The wildcard binds that case of another test, so
/// the bind is weak (SD621 `not-unique`), as the exact name gives `no-case`.
#[test]
fn a_wildcard_that_binds_a_case_of_another_test_of_the_file_is_a_weak_bind() {
    let py = "# covers: requirements/valves#flush case:\"test_closes*\"\n@pytest.mark.parametrize(\"n\", [1, 2])\ndef test_closes(n):\n    assert n\n\n\ndef test_closes_slowly():\n    assert True\n";
    let js = "describe('Valves', () => {\n  // covers: requirements/valves#flush case:\"Valves closes*\"\n  it.each([1, 2])('closes %s', (n) => {\n    expect(n).toBe(n);\n  });\n\n  it('closes slowly', () => {\n    expect(1).toBe(1);\n  });\n});\n";
    let jest = |name: &str| {
        format!(
            "<testcase classname=\"{name}\" name=\"{name}\" time=\"0.002\" file=\"tests/valves.test.js\"></testcase>"
        )
    };
    let jest_report = |cases: &[&str]| {
        let body: String = cases.iter().map(|c| jest(c)).collect();
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites name=\"jest tests\" tests=\"{n}\" failures=\"0\" errors=\"0\" time=\"0.5\"><testsuite name=\"Valves\" errors=\"0\" failures=\"0\" skipped=\"0\" time=\"0.3\" tests=\"{n}\">{body}</testsuite></testsuites>",
            n = cases.len()
        )
    };
    let pytest = |cases: &[&str]| {
        let cases: Vec<(&str, &str, &str)> =
            cases.iter().map(|n| ("tests.test_valve", *n, "")).collect();
        junit("pytest", &cases)
    };
    // (path, test file, report) for the rows of the parameterised test absent,
    // and for the rows present.
    let rows: [(&str, &str, String); 4] = [
        ("tests/test_valve.py", py, pytest(&["test_closes_slowly"])),
        (
            "tests/valves.test.js",
            js,
            jest_report(&["Valves closes slowly"]),
        ),
        (
            "tests/test_valve.py",
            py,
            pytest(&["test_closes[1]", "test_closes[2]", "test_closes_slowly"]),
        ),
        (
            "tests/valves.test.js",
            js,
            jest_report(&["Valves closes 1", "Valves closes 2", "Valves closes slowly"]),
        ),
    ];
    for (i, (path, text, report)) in rows.iter().enumerate() {
        let r = pr("strict", REPORTS, &[(path, text)]);
        r.write("reports/r.xml", report);
        stamp(&r);
        let (_, out) = check(&r, &[]);
        let found = lines(&out, "SD621");
        assert_eq!(found.len(), 1, "{i}: {out}");
        assert!(found[0].contains("cause `not-unique`"), "{i}: {out}");
        assert!(!has(&out, "SD617"), "{i}: {out}");
    }
    // Guard: the exact name of the parameterised rows binds no case here.
    let exact = py.replace("\"test_closes*\"", "\"test_closes[1]\"");
    let r = pr("strict", REPORTS, &[("tests/test_valve.py", &exact)]);
    r.write("reports/r.xml", &pytest(&["test_closes_slowly"]));
    stamp(&r);
    let (_, out) = check(&r, &[]);
    assert!(has(&out, "SD617"), "{out}");
    // Guard: the test under the tag is no other test. Its own case stays own.
    let own = "# covers: requirements/valves#flush case:\"test_closes*\"\ndef test_closes():\n    assert True\n";
    let r = pr("strict", REPORTS, &[("tests/test_valve.py", own)]);
    r.write("reports/r.xml", &pytest(&["test_closes"]));
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
}

/// The wildcard binds the rows of another parameterised test of the file: the
/// rows have the name of that test before a row tail, or a template of that test
/// makes their title. The report has no row of the test under the tag, so the
/// bind is weak (SD621), as an exact name gives `no-case`. The test under the
/// tag keeps its own rows.
#[test]
fn a_wildcard_that_binds_the_rows_of_another_parameterised_test_is_a_weak_bind() {
    let py = "# covers: requirements/valves#flush case:\"test_closes*\"\n@pytest.mark.parametrize(\"n\", [1, 2])\ndef test_closes(n):\n    assert n\n\n\n@pytest.mark.parametrize(\"n\", [1, 2])\ndef test_closes_slowly(n):\n    assert n\n";
    let js = "describe('Valves', () => {\n  // covers: requirements/valves#flush case:\"Valves closes*\"\n  it.each([1, 2])('closes %s', (n) => {\n    expect(n).toBe(n);\n  });\n\n  it.each([1, 2])('closes slowly %s', (n) => {\n    expect(n).toBe(n);\n  });\n});\n";
    let jest_report = |cases: &[&str]| {
        let body: String = cases
            .iter()
            .map(|name| {
                format!(
                    "<testcase classname=\"{name}\" name=\"{name}\" time=\"0.002\" file=\"tests/valves.test.js\"></testcase>"
                )
            })
            .collect();
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites name=\"jest tests\" tests=\"{n}\" failures=\"0\" errors=\"0\" time=\"0.5\"><testsuite name=\"Valves\" errors=\"0\" failures=\"0\" skipped=\"0\" time=\"0.3\" tests=\"{n}\">{body}</testsuite></testsuites>",
            n = cases.len()
        )
    };
    let pytest = |cases: &[&str]| {
        let cases: Vec<(&str, &str, &str)> =
            cases.iter().map(|n| ("tests.test_valve", *n, "")).collect();
        junit("pytest", &cases)
    };
    // The rows of the other test only: the test under the tag never ran.
    let weak: [(&str, &str, String); 2] = [
        (
            "tests/test_valve.py",
            py,
            pytest(&["test_closes_slowly[1]", "test_closes_slowly[2]"]),
        ),
        (
            "tests/valves.test.js",
            js,
            jest_report(&["Valves closes slowly 1", "Valves closes slowly 2"]),
        ),
    ];
    for (i, (path, text, report)) in weak.iter().enumerate() {
        let r = pr("strict", REPORTS, &[(path, text)]);
        r.write("reports/r.xml", report);
        stamp(&r);
        let (_, out) = check(&r, &[]);
        let found = lines(&out, "SD621");
        assert_eq!(found.len(), 1, "{i}: {out}");
        assert!(found[0].contains("cause `not-unique`"), "{i}: {out}");
        assert!(!has(&out, "SD617"), "{i}: {out}");
    }
    // Guard: the rows of the test under the tag, with the rows of the other
    // test beside them, are not read as the other test's rows.
    let strong: [(&str, &str, String); 2] = [
        (
            "tests/test_valve.py",
            py,
            pytest(&["test_closes[1]", "test_closes[2]"]),
        ),
        (
            "tests/valves.test.js",
            js,
            jest_report(&["Valves closes 1", "Valves closes 2"]),
        ),
    ];
    for (i, (path, text, report)) in strong.iter().enumerate() {
        let r = pr("strict", REPORTS, &[(path, text)]);
        r.write("reports/r.xml", report);
        stamp(&r);
        let (code, out) = check(&r, &[]);
        assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{i}: {out}");
        assert_eq!(code, 0, "{i}: {out}");
    }
    // Guard: another test with a shorter name is no owner of a longer row.
    let short = "# covers: requirements/valves#flush case:\"test_closes*\"\n@pytest.mark.parametrize(\"n\", [1, 2])\ndef test_closes(n):\n    assert n\n\n\ndef test_close():\n    assert True\n";
    let r = pr("strict", REPORTS, &[("tests/test_valve.py", short)]);
    r.write(
        "reports/r.xml",
        &pytest(&["test_closes[1]", "test_closes[2]"]),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
}

/// A wildcard names a prefix, so it can reach a case of another test file that
/// starts with the same text. Only the `file` of a case tells that it is of
/// another file. A case with no `file` is in the set, as it is for an exact name:
/// it is weak, and a failed weak case fails the tag.
#[test]
fn a_wildcard_leaves_out_a_case_with_the_file_of_another_file_and_keeps_the_others() {
    let own = "# covers: requirements/valves#flush case:\"test_closes*\"\n@pytest.mark.parametrize(\"n\", [1, 2])\ndef test_closes(n):\n    assert n\n";
    let other = "def test_closes_fast():\n    assert True\n";
    let r = pr(
        "strict",
        REPORTS,
        &[("tests/test_valves.py", own), ("tests/test_b.py", other)],
    );
    let with_file = |file: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites><testsuite name=\"pytest\" tests=\"3\"><testcase classname=\"tests.test_valves\" file=\"tests/test_valves.py\" name=\"test_closes[1]\"/><testcase classname=\"tests.test_valves\" file=\"tests/test_valves.py\" name=\"test_closes[2]\"/><testcase classname=\"tests.test_b\" file=\"{file}\" name=\"test_closes_fast\"><failure/></testcase></testsuite></testsuites>"
        )
    };
    // The report gives the `file` of the failed case: it is another test.
    r.write("reports/r.xml", &with_file("tests/test_b.py"));
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(
        !has(&out, "SD616") && !has(&out, "SD617") && !has(&out, "SD621"),
        "{out}"
    );
    assert_eq!(code, 0, "{out}");
    // The report gives no `file`: the case is in the set, weak, and it failed.
    r.write(
        "reports/r.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_valves", "test_closes[1]", ""),
                ("tests.test_valves", "test_closes[2]", ""),
                ("tests.test_b", "test_closes_fast", FAILED),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(has(&out, "SD616") || has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
}

/// A test in another file can run the test of the tag again (a subclass), and its
/// failed row must fail the tag: no guess of another file leaves it out.
#[test]
fn a_wildcard_keeps_a_failed_row_that_a_subclass_in_another_file_runs() {
    let base = "class TestBaseCl:\n    # covers: requirements/valves#flush case:\"test_cl_closes*\"\n    @pytest.mark.parametrize(\"n\", [1, 2])\n    def test_cl_closes(self, n):\n        assert n\n";
    let sub =
        "from tests.test_basecl import TestBaseCl\n\n\nclass TestSubCl(TestBaseCl):\n    pass\n";
    let r = pr(
        "strict",
        REPORTS,
        &[("tests/test_basecl.py", base), ("tests/test_subcl.py", sub)],
    );
    r.write(
        "reports/r.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_basecl.TestBaseCl", "test_cl_closes[1]", ""),
                ("tests.test_basecl.TestBaseCl", "test_cl_closes[2]", ""),
                ("tests.test_subcl.TestSubCl", "test_cl_closes[1]", FAILED),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(has(&out, "SD616") || has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
}

/// A `classname` that is a script name by its shape but a title by its meaning
/// (`describe('format.js')`) is no path of another file.
#[test]
fn a_wildcard_keeps_the_rows_of_a_describe_title_that_looks_like_a_file() {
    let own = "// covers: requirements/valves#flush case:\"format.js pads*\"\ndescribe('format.js', () => {\n  it.each([1, 2])('pads %s', (n) => {\n    expect(n).toBe(n);\n  });\n});\n";
    let r = pr(
        "strict",
        REPORTS,
        &[
            ("tests/format.test.js", own),
            ("src/format.js", "export {};\n"),
        ],
    );
    r.write(
        "reports/r.xml",
        &junit(
            "runner",
            &[
                ("format.js", "format.js pads 1", ""),
                ("format.js", "format.js pads 2", FAILED),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(!out.contains("no case of the test file"), "{out}");
    assert!(has(&out, "SD616") || has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
}

/// A file of the tree that only shares a word with the `classname` of an own
/// case is no sign of another file: the case stays in the set.
#[test]
fn a_wildcard_keeps_an_own_case_whose_classname_names_no_other_file_by_a_sure_sign() {
    // A subclass in the tag file fails. A tracked file `TestPya.py` at the root
    // has the name of that class, but no module `tests.test_pya.TestPya` is a
    // path of it: the failed row is an own row, and the tag fails.
    let own = "class TestBasePya:\n    # covers: requirements/valves#flush case:\"test_pya_closes*\"\n    @pytest.mark.parametrize(\"n\", [1, 2])\n    def test_pya_closes(self, n):\n        assert n\n\n\nclass TestPya(TestBasePya):\n    pass\n";
    let r = pr(
        "strict",
        REPORTS,
        &[("tests/test_pya.py", own), ("TestPya.py", "x = 1\n")],
    );
    r.write(
        "reports/r.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_pya.TestBasePya", "test_pya_closes[1]", ""),
                ("tests.test_pya.TestBasePya", "test_pya_closes[2]", ""),
                ("tests.test_pya.TestPya", "test_pya_closes[1]", FAILED),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(has(&out, "SD616") || has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
    // A word that names a source file is no sign: the case stays, weak.
    let own = "// covers: requirements/valves#flush case:\"closes*\"\nconst x = 1;\n";
    let r = pr(
        "strict",
        REPORTS,
        &[
            ("tests/valves.test.ts", own),
            ("src/Valves.ts", "export {};\n"),
        ],
    );
    r.write(
        "reports/r.xml",
        &junit(
            "runner",
            &[("Valves", "closes a", ""), ("Valves", "closes b", "")],
        ),
    );
    stamp(&r);
    let (_, out) = check(&r, &[]);
    assert!(!has(&out, "SD617"), "{out}");
    assert!(
        !out.contains("no case of the test file"),
        "the cases stay in the set: {out}"
    );
}

/// The text of the failed row of one parameterised test names the case: the rows
/// of a wildcard are no tests that share their cases.
#[test]
fn a_failed_row_of_a_wildcard_has_the_plain_text_of_a_failed_case() {
    let own = "# covers: requirements/valves#flush case:\"test_shut*\"\n@pytest.mark.parametrize(\"n\", [1, 2])\ndef test_shut(n):\n    assert n\n";
    let r = pr("strict", REPORTS, &[("tests/test_w2.py", own)]);
    r.write(
        "reports/r.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_w2", "test_shut[1]", ""),
                ("tests.test_w2", "test_shut[2]", FAILED),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("the bound case `test_shut[2]` failed"),
        "{out}"
    );
    assert!(!out.contains("share their cases"), "{out}");
    assert_eq!(code, 1, "{out}");
}

/// The text of `no-case` for a wildcard names the test file: a case of another
/// file that starts with the text is no case of the tag.
#[test]
fn the_no_case_text_of_a_wildcard_names_the_test_file() {
    let own = "# covers: requirements/valves#flush case:\"test_gone*\"\ndef test_here():\n    assert True\n";
    let r = pr(
        "strict",
        REPORTS,
        &[("tests/test_a.py", own), ("tests/test_other.py", "x = 1\n")],
    );
    r.write(
        "reports/r.xml",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites><testsuite name=\"pytest\" tests=\"1\"><testcase classname=\"tests.test_other\" file=\"tests/test_other.py\" name=\"test_gone_x\"/></testsuite></testsuites>",
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("no case of the test file"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_wildcard_tag_above_no_test_makes_no_test_of_the_file_another_test() {
    // The tag stands above no test, so no test is under it: each test of the
    // file is a test that the text names. Its rows are own cases.
    let text = format!(
        "{}\n\n@pytest.mark.parametrize(\"n\", [1, 2])\ndef test_closes(n):\n    assert n\n",
        wild("\"test_closes*\"")
    );
    let (code, out) = bind_check(
        "tests/test_valves.py",
        &text,
        &[
            ("tests.test_valves", "test_closes[1]", ""),
            ("tests.test_valves", "test_closes[2]", ""),
        ],
    );
    assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_wildcard_binds_the_cases_of_a_parameterised_test_with_a_file_of_its_runner() {
    // Jest with `addFileAttribute`: `it.each` makes 1 title for each row.
    let text = "// covers: requirements/valves#flush case:\"Valves closes*\"\nconst x = 1;\n";
    let r = pr("strict", REPORTS, &[("tests/valves.test.js", text)]);
    let case = |name: &str| {
        format!(
            "<testcase classname=\"{name}\" name=\"{name}\" time=\"0.002\" file=\"tests/valves.test.js\"></testcase>"
        )
    };
    r.write(
        "reports/r.xml",
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites name=\"jest tests\" tests=\"2\" failures=\"0\" errors=\"0\" time=\"0.5\"><testsuite name=\"Valves\" errors=\"0\" failures=\"0\" skipped=\"0\" time=\"0.3\" tests=\"2\">{}{}</testsuite></testsuites>",
            case("Valves closes a"),
            case("Valves closes b")
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_tag_above_a_function_that_is_no_test_does_not_bind_to_the_next_test() {
    let test = "# covers: requirements/valves#flush\ndef check_timeout():\n    assert True\n\ndef test_next():\n    assert True\n";
    let r = pr("strict", REPORTS, &[("tests/test_valves.py", test)]);
    r.write(
        "reports/junit.xml",
        &junit("pytest", &[("tests.test_valves", "test_next", "")]),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_tag_in_the_body_of_a_skipped_test_does_not_bind_to_the_next_test() {
    let test = "@pytest.mark.skip\ndef test_a():\n    # covers: requirements/valves#flush\n    assert True\n\ndef test_b():\n    assert True\n";
    let r = pr("strict", REPORTS, &[("tests/test_valves.py", test)]);
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_valves", "test_a", SKIPPED),
                ("tests.test_valves", "test_b", ""),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn the_classname_binds_a_case_to_its_own_test_file() {
    // `test_a.py` and `test_b.py` both have `test_init`. Only the first has
    // the tag. Its case is skipped, and the case of the other file passed.
    let tag = "# covers: requirements/valves#flush\ndef test_init():\n    assert True\n";
    let plain = "def test_init():\n    assert True\n";
    let r = pr(
        "strict",
        REPORTS,
        &[("tests/test_a.py", tag), ("tests/test_b.py", plain)],
    );
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_a", "test_init", SKIPPED),
                ("tests.test_b", "test_init", ""),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("`test_init` was skipped"), "{out}");
    assert_eq!(code, 1, "{out}");
}

/// The fixture of an untracked twin: the tag is in `tests/test_a.py` (skipped),
/// and `tests/test_b.py` (passed) has a case of the same name. Both are new and
/// never added.
fn untracked_twins(evidence: &str, args: &[&str]) -> (i32, String) {
    let tag = "# covers: requirements/valves#flush\ndef test_init():\n    assert True\n";
    let plain = "def test_init():\n    assert True\n";
    let r = pr("strict", evidence, &[]);
    r.write("tests/test_a.py", tag);
    r.write("tests/test_b.py", plain);
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_a", "test_init", SKIPPED),
                ("tests.test_b", "test_init", ""),
            ],
        ),
    );
    stamp(&r);
    let mut all = vec!["check", "--reports"];
    all.extend(args);
    let (code, out, err) = r.run(&all);
    (code, format!("{out}{err}"))
}

/// The tag is in a file that git does not track: SD617 gives the reason
/// `outside-tree` (design 0.8.1, D85).
fn assert_outside_tree(code: i32, out: &str) {
    let found = lines(out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("tests/test_a.py:1 is in a file that is not in the code tree"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
}

#[test]
fn the_tag_of_a_test_file_that_git_does_not_track_proves_nothing() {
    // Both test files are new and never added, so the tag of `test_a.py` is in
    // no file of the code tree.
    let (code, out) = untracked_twins(REPORTS, &["--all"]);
    assert_outside_tree(code, &out);
}

#[test]
fn an_unusable_test_glob_does_not_turn_the_untracked_file_into_a_proof() {
    // A glob with `..` is no pathspec: the list of files is not limited, and
    // the filter keeps the test files.
    let evidence = format!("{REPORTS}tests = [\"tests/test_*.py\", \"../none/*.py\"]\n");
    let (code, out) = untracked_twins(&evidence, &["--all"]);
    assert_outside_tree(code, &out);
}

// The reports: SD613 to SD615

#[test]
fn a_committed_report_and_stamp_give_sd615() {
    let r = pr(
        "strict",
        "reports = [\"out/*.xml\"]\n",
        &[("tests/test_valves.py", PY_TEST)],
    );
    r.write(
        "out/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", "")],
        ),
    );
    stamp(&r);
    // The report and its stamp are in a commit: a hand-written report can be.
    r.commit("report");
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD615");
    assert!(
        found
            .iter()
            .any(|l| l.contains("git tracks `out/junit.xml`")),
        "{out}"
    );
    assert!(
        found
            .iter()
            .any(|l| l.contains("git tracks `out/junit.xml.stamp`")),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
    // `evidence stamp` refuses it too.
    let (code, _, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("git tracks"), "{err}");
}

#[test]
fn no_report_and_no_stamp_give_sd613() {
    let r = pr("standard", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD613");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("no file matches"), "{out}");
    assert_eq!(code, 1, "{out}");
    // A report with no stamp.
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", "")],
        ),
    );
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD613");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("has no stamp"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_code_edit_after_the_stamp_gives_sd614_and_a_markdown_edit_does_not() {
    // The file of the archive has no record text, so the group `acceptance` is off.
    let r = pytest_pr_with("standard", "acceptance = \"off\"\n", "");
    let (code, out) = check(&r, &[]);
    assert_eq!(code, 0, "{out}");
    // A Markdown edit, and an edit of the record: the tree is the same.
    r.write("README.md", "# A new readme\n");
    r.write(
        "docs/requirements/notes.md",
        "---\nstatus: active\n---\n# Notes\n",
    );
    r.write(".spec-dna/accepted/x.toml", "a = 1\n");
    r.commit("docs");
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD614"), "{out}");
    assert_eq!(code, 0, "{out}");
    // A code edit, committed or not.
    r.write("src/valves.py", "x = 2\n");
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD614");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("names the code tree"), "{out}");
    assert_eq!(code, 1, "{out}");
    // A stamp again makes it fresh.
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert_eq!(code, 0, "{out}");
    // A change of the report bytes after the stamp.
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", FAILED)],
        ),
    );
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD614");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("bytes of the report"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_cut_report_and_a_report_with_a_dtd_give_sd615_and_no_stamp() {
    let whole = junit(
        "pytest",
        &[("tests.test_valves", "test_closes_on_timeout", "")],
    );
    let cut = &whole[..whole.len() - 40];
    let dtd = format!("<!DOCTYPE x [<!ENTITY e SYSTEM \"file:///etc/passwd\">]>{whole}");
    for (what, text) in [("cut", cut.to_string()), ("dtd", dtd)] {
        let r = pr("strict", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
        r.write("reports/junit.xml", &text);
        let (code, out, err) = r.run(&["evidence", "stamp"]);
        assert_eq!(code, 1, "{what}: {out}{err}");
        assert!(!r.dir.join("reports/junit.xml.stamp").exists(), "{what}");
        // A stamp that a person wrote does not help: the report stays unreadable.
        r.write(
            "reports/junit.xml.stamp",
            "spec-dna-stamp 1\ntree 0000000000000000\nreport 0000000000000000\n",
        );
        let (code, out) = check(&r, &[]);
        let found = lines(&out, "SD615");
        assert_eq!(found.len(), 1, "{what}: {out}");
        assert!(
            found[0].contains("`reports/junit.xml` is unreadable"),
            "{what}: {out}"
        );
        assert_eq!(code, 1, "{what}: {out}");
    }
}

#[test]
fn a_report_of_an_unknown_format_gives_sd615() {
    let r = pr("strict", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
    r.write("reports/out.txt", "ok 1 - something\n");
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("unknown format"), "{err}");
}

#[test]
fn a_report_of_0_bytes_gives_the_message_empty_and_names_the_file() {
    for (what, text) in [("0 bytes", ""), ("white space", "  \n\t\n")] {
        let r = pr("strict", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
        r.write("reports/empty.xml", text);
        // A good report in the same batch gets no stamp: `stamp` still stops.
        r.write(
            "reports/junit.xml",
            &junit(
                "pytest",
                &[("tests.test_valves", "test_closes_on_timeout", "")],
            ),
        );
        let (code, out, err) = r.run(&["evidence", "stamp"]);
        assert_eq!(code, 1, "{what}: {out}{err}");
        assert!(err.contains("`reports/empty.xml`: "), "{what}: {err}");
        assert!(err.contains("the report is empty"), "{what}: {err}");
        assert!(!err.contains("unknown format"), "{what}: {err}");
        assert!(!r.dir.join("reports/junit.xml.stamp").exists(), "{what}");
        // SD615 gives the same words.
        let (code, out) = check(&r, &[]);
        let found = lines(&out, "SD615");
        let empty: Vec<_> = found
            .iter()
            .filter(|l| l.contains("`reports/empty.xml` is unreadable"))
            .collect();
        assert_eq!(empty.len(), 1, "{what}: {out}");
        assert!(empty[0].contains("the report is empty"), "{what}: {out}");
        assert!(!empty[0].contains("unknown format"), "{what}: {out}");
        assert_eq!(code, 1, "{what}: {out}");
    }
}

#[test]
fn a_run_that_writes_a_report_of_0_bytes_gives_the_message_empty() {
    let r = pr("strict", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
    std::fs::create_dir_all(r.dir.join("reports")).unwrap();
    let (code, out, err) = r.run(&["evidence", "run", "--", "sh", "-c", ": > reports/out.xml"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("`reports/out.xml`: "), "{err}");
    assert!(err.contains("the report is empty"), "{err}");
    assert!(!err.contains("unknown format"), "{err}");
    assert!(!r.dir.join("reports/out.xml.stamp").exists());
}

// The line format

#[test]
fn the_line_format_is_a_report_for_any_runner() {
    let r = pr("strict", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
    r.write(
        "reports/cases.txt",
        "spec-dna-report 1\n# a comment\nskip\ttests/test_valves.py\ttest_closes_on_timeout\n",
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
    r.write(
        "reports/cases.txt",
        "spec-dna-report 1\npass\ttests/test_valves.py\ttest_closes_on_timeout\n",
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD617"), "{out}");
    // Changed: the line format has no full field, so its bind is weak. No
    // setting of a runner removes this link, so SD621 is a warning in `strict`
    // (design 0.8.1, part B, section 4).
    assert!(out.contains("(cause `by-name`)"), "{out}");
    assert!(out.contains(": warning SD621 "), "{out}");
    assert_eq!(code, 0, "{out}");
    // A case of another file does not bind.
    r.write(
        "reports/cases.txt",
        "spec-dna-report 1\npass\ttests/test_other.py\ttest_closes_on_timeout\n",
    );
    stamp(&r);
    let (_, out) = check(&r, &[]);
    assert!(has(&out, "SD617"), "{out}");
}

// The state code SD616

#[test]
fn sd616_is_a_state_code_of_check_all() {
    // The requirement is active in the base, and it has a skipped test.
    let r = Repo::with_config(&config("standard", REPORTS));
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", &format!("{VALVES}{FLUSH}"));
    r.write("tests/test_valves.py", PY_TEST);
    r.commit_base_of_0_7_1("base");
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", SKIPPED)],
        ),
    );
    stamp(&r);
    // Never new: `check` prints it with `--all` only.
    let (code, out, err) = r.run(&["check", "--reports"]);
    assert!(!has(&out, "SD616"), "{out}{err}");
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = r.run(&["check", "--reports", "--all"]);
    let found = lines(&out, "SD616");
    assert_eq!(found.len(), 1, "{out}{err}");
    assert!(
        found[0].contains(": warning SD616 requirement-unproven"),
        "{out}"
    );
    assert!(found[0].contains("`requirements/valves#flush`"), "{out}");
    assert_eq!(code, 0, "a warning in `standard`: {out}{err}");
}

#[test]
fn sd616_is_an_error_in_strict_and_off_in_lite() {
    for (profile, want) in [("strict", Some("error")), ("lite", None)] {
        let r = Repo::with_config(&config(profile, REPORTS));
        r.write(".gitignore", "reports/\n");
        r.write("docs/requirements/valves.md", &format!("{VALVES}{FLUSH}"));
        r.write("tests/test_valves.py", PY_TEST);
        r.commit_base_of_0_7_1("base");
        r.write(
            "reports/junit.xml",
            &junit(
                "pytest",
                &[("tests.test_valves", "test_closes_on_timeout", SKIPPED)],
            ),
        );
        stamp(&r);
        let (code, out, err) = r.run(&["check", "--reports", "--all"]);
        match want {
            Some(sev) => {
                assert!(
                    out.contains(&format!(": {sev} SD616 ")),
                    "{profile}: {out}{err}"
                );
                assert_eq!(code, 1, "{profile}: {out}{err}");
            }
            None => {
                assert!(!has(&out, "SD616"), "{profile}: {out}{err}");
                assert_eq!(code, 0, "{profile}: {out}{err}");
            }
        }
    }
}

// SD624: a failed bound case (design 0.8.2, `gate-holes`)

/// A project with the active requirement `flush`, its test `tests/test_valves.py`
/// with the tag, and the unrelated file `src/other.py`. The base is on `main`.
/// The branch `feature` appends a line to `touch`, then the project gets a
/// report, and the report has `child` for the case of the test.
fn failed_project(config: &str, touch: Option<&str>, child: &str) -> Repo {
    failed_project_with(config, touch, &[], child)
}

/// Like `failed_project`. The branch `feature` also adds the files `added`.
fn failed_project_with(
    config: &str,
    touch: Option<&str>,
    added: &[(&str, &str)],
    child: &str,
) -> Repo {
    let r = Repo::with_config(config);
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", &format!("{VALVES}{FLUSH}"));
    r.write("tests/test_valves.py", PY_TEST);
    r.write("src/other.py", "x = 1\n");
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    if let Some(path) = touch {
        r.write(path, &format!("{}\n# edit\n", r.read(path)));
    }
    for (path, text) in added {
        r.write(path, text);
    }
    r.commit("feature");
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", child)],
        ),
    );
    stamp(&r);
    r
}

#[test]
fn sd624_a_failed_bound_case_is_an_error_in_standard_and_strict_and_off_in_lite() {
    for (profile, want) in [("standard", true), ("strict", true), ("lite", false)] {
        let r = failed_project(&config(profile, REPORTS), None, FAILED);
        let (code, out, err) = r.run(&["check", "--reports", "--all"]);
        let found = lines(&out, "SD624");
        if !want {
            assert!(found.is_empty() && !has(&out, "SD616"), "{profile}: {out}");
            assert_eq!(code, 0, "{profile}: {out}{err}");
            continue;
        }
        assert_eq!(found.len(), 1, "{profile}: {out}{err}");
        let line = found[0];
        assert!(line.contains(": error SD624 requirement-failed"), "{line}");
        // The message names the requirement, the case and its classname.
        assert!(line.contains("`requirements/valves#flush`"), "{line}");
        assert!(line.contains("`test_closes_on_timeout`"), "{line}");
        assert!(line.contains("tests.test_valves"), "{line}");
        // SD624 replaces SD616 for the tag.
        assert!(!has(&out, "SD616"), "{profile}: {out}");
        assert_eq!(code, 1, "{profile}: {out}{err}");
    }
}

#[test]
fn sd624_the_json_of_a_failed_case_gives_the_fix() {
    let r = failed_project(&config("standard", REPORTS), None, FAILED);
    let (code, out, err) = r.run(&["check", "--reports", "--all", "--json"]);
    assert_eq!(code, 1, "{out}{err}");
    let at = out.find("\"code\":\"SD624\"").expect(&out);
    let item = &out[at..];
    let item = &item[..item[10..]
        .find("\"code\":\"")
        .map_or(item.len(), |i| i + 10)];
    assert!(item.contains("\"name\":\"requirement-failed\""), "{item}");
    assert!(item.contains("\"severity\":\"error\""), "{item}");
    assert!(item.contains("verified-by"), "{item}");
}

#[test]
fn sd624_a_diff_that_touches_the_test_the_tag_or_the_requirement_fails_check() {
    // The test file, and the text of the requirement itself.
    let changed = format!(
        "{VALVES}{}",
        FLUSH.replace("flush the line", "flush the line in 9 seconds")
    );
    for (touch, added) in [
        (Some("tests/test_valves.py"), vec![]),
        (
            None,
            vec![("docs/requirements/valves.md", changed.as_str())],
        ),
    ] {
        let r = failed_project_with(&config("standard", REPORTS), touch, &added, FAILED);
        let (code, out) = check(&r, &[]);
        assert_eq!(lines(&out, "SD624").len(), 1, "{touch:?}: {out}");
        assert_eq!(code, 1, "{touch:?}: {out}");
    }
}

#[test]
fn sd624_an_edit_of_the_document_that_leaves_the_requirement_alone_does_not_touch_it() {
    // The requirement is the same, so the finding is the same as in the base. A
    // note below the list and the text of another requirement do not touch it.
    let r = failed_project(
        &config("standard", REPORTS),
        Some("docs/requirements/valves.md"),
        FAILED,
    );
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD624"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn sd624_a_diff_that_touches_none_of_them_gives_no_new_error_but_all_still_does() {
    let r = failed_project(&config("standard", REPORTS), Some("src/other.py"), FAILED);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD624"), "{out}");
    assert_eq!(code, 0, "{out}");
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn sd624_a_file_of_the_same_name_in_another_folder_does_not_touch_the_finding() {
    // The diff adds `valves.md` and `test_valves.py` at the top of the
    // repository. The paths of the requirement and of the test end with these
    // names, but they are other files: the finding is not touched.
    let added = [
        ("valves.md", "# Notes\n"),
        ("test_valves.py", "def test_other():\n    pass\n"),
    ];
    let r = failed_project_with(&config("standard", REPORTS), None, &added, FAILED);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD624"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn sd624_a_failed_case_of_a_second_file_is_touched_by_any_form_of_its_path() {
    // The subclass in `tests/test_fast.py` runs the test of the tag again, and
    // its case failed. The report writes the file of the case with a `..`
    // segment, or as an absolute path. The diff touches only that file. The
    // binder reads each form as the file, so the filter does too.
    const PY: &str = "class TestValve:\n    # covers: requirements/valves#flush\n    def test_closes(self):\n        pass\n";
    const FAST: &str =
        "from tests.test_valves import TestValve\n\n\nclass TestFastValve(TestValve):\n    pass\n";
    for form in ["tests/../tests/test_fast.py", "<root>/tests/test_fast.py"] {
        let config = "profile = \"standard\"\n\n[rules]\nSD608 = \"off\"\n\n[evidence]\nreports = [\"reports/*\"]\ntests = [\"tests/**\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";
        let r = Repo::with_config(config);
        let file = form.replace("<root>", &r.dir.display().to_string());
        r.write(".gitignore", "reports/\n");
        r.write("docs/requirements/valves.md", &format!("{VALVES}{FLUSH}"));
        r.write("tests/test_valves.py", PY);
        r.write("tests/test_fast.py", FAST);
        r.write("src/other.py", "x = 1\n");
        r.commit_base_of_0_7_1("base");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "feature"]);
        r.write("tests/test_fast.py", &format!("{FAST}\n# edit\n"));
        r.commit("feature");
        let cases = format!(
            "<testcase classname=\"tests.test_valves.TestValve\" name=\"test_closes\"/><testcase classname=\"tests.test_fast.TestFastValve\" file=\"{file}\" name=\"test_closes\"><failure/></testcase>"
        );
        r.write(
            "reports/r1.xml",
            &format!("<testsuite name=\"s\">{cases}</testsuite>\n"),
        );
        stamp(&r);
        let (code, out) = check(&r, &["--all"]);
        assert_eq!(lines(&out, "SD624").len(), 1, "{form}: {out}");
        let (code_new, out) = check(&r, &[]);
        assert_eq!(lines(&out, "SD624").len(), 1, "{form}: {out}");
        assert_eq!((code, code_new), (1, 1), "{form}: {out}");
    }
}

#[test]
fn sd624_the_filter_of_the_diff_needs_no_change_policy() {
    // With the policy `none`, `check` has no lifecycle base and no diff of its
    // own, so the filter reads the diff against the base of the gate.
    let none = config("standard", REPORTS).replace(
        "policy = \"three-class\"\ngate = \"block\"",
        "policy = \"none\"",
    );
    assert!(none.contains("policy = \"none\""), "{none}");
    let r = failed_project(&none, Some("tests/test_valves.py"), FAILED);
    let (code, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
    let r = failed_project(&none, Some("src/other.py"), FAILED);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD624"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn sd624_a_requirement_with_no_bound_case_or_a_skipped_case_stays_sd616_in_standard() {
    // No case of the report names the test: the tag binds no case.
    let r = failed_project(&config("standard", REPORTS), None, "");
    r.write(
        "reports/junit.xml",
        &junit("pytest", &[("tests.test_other", "test_x", "")]),
    );
    stamp(&r);
    let (code, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD624"), "{out}");
    assert_eq!(lines(&out, "SD616").len(), 1, "{out}");
    assert!(
        lines(&out, "SD616")[0].contains(": warning SD616 requirement-unproven"),
        "{out}"
    );
    assert_eq!(code, 0, "{out}");
    // A skipped case.
    let r = failed_project(&config("standard", REPORTS), None, SKIPPED);
    let (code, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD624"), "{out}");
    assert!(
        lines(&out, "SD616")[0].contains(": warning SD616 requirement-unproven"),
        "{out}"
    );
    assert_eq!(code, 0, "{out}");
}

#[test]
fn sd624_a_rule_for_the_group_or_the_code_sets_it_down() {
    // The group `reports` sets SD624 to a warning.
    let c = config_with("standard", "reports = \"warning\"\n", REPORTS);
    let r = failed_project(&c, None, FAILED);
    let (code, out) = check(&r, &["--all"]);
    let found = lines(&out, "SD624");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains(": warning SD624 "), "{out}");
    assert_eq!(code, 0, "{out}");
    // The code sets it to a warning, and a rule for the code wins.
    let c = config_with("strict", "SD624 = \"warning\"\n", REPORTS);
    let r = failed_project(&c, None, FAILED);
    let (code, out) = check(&r, &["--all"]);
    assert!(
        lines(&out, "SD624")[0].contains(": warning SD624 "),
        "{out}"
    );
    assert_eq!(code, 0, "{out}");
    // A rule that turns SD624 off gives back the warning SD616 for the tag.
    let c = config_with("standard", "SD624 = \"off\"\n", REPORTS);
    let r = failed_project(&c, None, FAILED);
    let (code, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD624"), "{out}");
    let found = lines(&out, "SD616");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains(": warning SD616 "), "{out}");
    assert!(found[0].contains("failed"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn sd624_a_failed_case_beside_a_passed_case_of_the_same_requirement_is_sd624() {
    // 2 tests cover the requirement, and one of them failed: SD616 gave the
    // reason "a failed case" for it, so SD624 does.
    let r = Repo::with_config(&config("standard", REPORTS));
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", &format!("{VALVES}{FLUSH}"));
    r.write(
        "tests/test_valves.py",
        "# covers: requirements/valves#flush\ndef test_flush_a():\n    assert True\n\n# covers: requirements/valves#flush\ndef test_flush_b():\n    assert True\n",
    );
    r.commit_base_of_0_7_1("base");
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_valves", "test_flush_a", ""),
                ("tests.test_valves", "test_flush_b", FAILED),
            ],
        ),
    );
    stamp(&r);
    let (code, out, err) = r.run(&["check", "--reports", "--all"]);
    let found = lines(&out, "SD624");
    assert_eq!(found.len(), 1, "{out}{err}");
    assert!(found[0].contains("`test_flush_b`"), "{out}");
    assert_eq!(code, 1, "{out}{err}");
}

#[test]
fn sd624_a_diff_that_touches_the_file_of_any_failed_tag_of_the_requirement_fails_check() {
    // 2 tags of one requirement stand in 2 files, and each test failed. A diff
    // that touches the second file touches the finding, as one that touches the
    // first file does.
    for touch in ["tests/test_valves.py", "tests/test_more.py"] {
        let r = Repo::with_config(&config("standard", REPORTS));
        r.write(".gitignore", "reports/\n");
        r.write("docs/requirements/valves.md", &format!("{VALVES}{FLUSH}"));
        r.write("tests/test_valves.py", PY_TEST);
        r.write(
            "tests/test_more.py",
            "# covers: requirements/valves#flush\ndef test_flush_more():\n    assert True\n",
        );
        r.commit_base_of_0_7_1("base");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "feature"]);
        r.write(touch, &format!("{}\n# edit\n", r.read(touch)));
        r.commit("feature");
        r.write(
            "reports/junit.xml",
            &junit(
                "pytest",
                &[
                    ("tests.test_valves", "test_closes_on_timeout", FAILED),
                    ("tests.test_more", "test_flush_more", FAILED),
                ],
            ),
        );
        stamp(&r);
        let (code, out) = check(&r, &[]);
        assert_eq!(lines(&out, "SD624").len(), 1, "{touch}: {out}");
        assert_eq!(code, 1, "{touch}: {out}");
    }
}

/// A project whose base on `main` has `base_text` for `docs/requirements/valves.md`
/// and `base_config`. The branch `feature` has `head_text` and the configuration
/// that `head_config` makes from the text of the base configuration. The report
/// has a failed case of the test of the tag.
fn raised_project(
    base_config: &str,
    base_text: &str,
    head_text: &str,
    head_config: impl Fn(&str) -> String,
) -> Repo {
    let r = Repo::with_config(base_config);
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", base_text);
    r.write("tests/test_valves.py", PY_TEST);
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write("docs/requirements/valves.md", head_text);
    let text = r.read("spec-dna.toml");
    r.write("spec-dna.toml", &head_config(&text));
    r.commit("feature");
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", FAILED)],
        ),
    );
    stamp(&r);
    r
}

#[test]
fn sd624_a_change_of_the_configuration_that_raises_it_is_new() {
    // The base sets SD624 down to a warning. The branch deletes that rule, and
    // nothing else changes. `check --all` fails, so the check of the branch must
    // fail too.
    let text = format!("{VALVES}{FLUSH}");
    let r = raised_project(
        &config_with("standard", "SD624 = \"warning\"\n", REPORTS),
        &text,
        &text,
        |t| t.replace("SD624 = \"warning\"\n", ""),
    );
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
    let (code, out) = check(&r, &[]);
    assert!(out.contains(": error SD624 "), "{out}");
    assert!(out.contains("1 new error"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn sd618_a_change_of_the_configuration_that_raises_a_state_code_is_new() {
    // A state code is never new, except for an error that the change of the
    // configuration raised: the base has the finding as a warning.
    let marked = format!(
        "{}{FLUSH}",
        VALVES.replace(
            "SHALL open the valve in 5 seconds.\n",
            "SHALL open the valve in 5 seconds. <!-- proof-owed: manual -->\n"
        )
    );
    let r = raised_project(&config("standard", REPORTS), &marked, &marked, |t| {
        t.replace("SD608 = \"off\"\n", "SD608 = \"off\"\nSD618 = \"error\"\n")
    });
    let (code, out) = check(&r, &[]);
    assert!(out.contains(": error SD618 "), "{out}");
    assert!(out.contains("1 new error"), "{out}");
    assert_eq!(code, 1, "{out}");
    // Guard: the same state with no change of the configuration is no new error.
    let r = raised_project(
        &config_with("standard", "SD618 = \"error\"\n", REPORTS),
        &marked,
        &marked,
        |t| format!("{t}\n# a comment\n"),
    );
    let (code, out) = check(&r, &[]);
    assert!(out.contains("0 new errors"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn sd624_a_requirement_that_becomes_active_is_touched_by_that_change() {
    // The base has the document as a draft: no SD624 can exist. The branch only
    // makes it active, and the text of the requirement is the same.
    let text = format!("{VALVES}{FLUSH}");
    let draft = text.replace("status: active", "status: draft");
    let r = raised_project(&config("standard", REPORTS), &draft, &text, |t| {
        t.to_string()
    });
    let (code, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn sd624_a_requirement_that_loses_its_verified_by_is_touched_by_that_change() {
    // The base guards the document with a `verified-by`: a person checked it.
    // The branch removes it, and the failed test then counts.
    let text = format!("{VALVES}{FLUSH}");
    let guarded = text.replacen(
        "status: active\n",
        "status: active\nverified-by: tests/test_valves.py\n",
        1,
    );
    let r = raised_project(&config("standard", REPORTS), &guarded, &text, |t| {
        t.to_string()
    });
    let (code, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
    // Guard: with the `verified-by` kept, no SD624 stands, and the check passes.
    let r = raised_project(&config("standard", REPORTS), &guarded, &guarded, |t| {
        t.to_string()
    });
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD624"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn sd624_each_file_of_a_failed_case_of_the_same_name_touches_the_finding() {
    // The tag stands in `tests/test_base.py`. 2 subclasses in 2 files run the
    // test of the tag, and both cases failed. The diff touches only one of them,
    // and either file touches the finding.
    const BASE: &str = "class TestValve:\n    # covers: requirements/valves#flush\n    def test_closes(self):\n        pass\n";
    for touch in ["tests/test_fast.py", "tests/test_slow.py"] {
        let r = Repo::with_config(&config("standard", REPORTS));
        r.write(".gitignore", "reports/\n");
        r.write("docs/requirements/valves.md", &format!("{VALVES}{FLUSH}"));
        r.write("tests/test_base.py", BASE);
        for name in ["fast", "slow"] {
            r.write(
                &format!("tests/test_{name}.py"),
                &format!("from tests.test_base import TestValve\n\n\nclass Test{name}(TestValve):\n    pass\n"),
            );
        }
        r.write("src/other.py", "x = 1\n");
        r.commit_base_of_0_7_1("base");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "feature"]);
        r.write(touch, &format!("{}\n# edit\n", r.read(touch)));
        r.commit("feature");
        let case = |name: &str| {
            format!(
                "<testcase classname=\"tests.test_{name}.Test{name}\" file=\"tests/test_{name}.py\" name=\"test_closes\"><failure/></testcase>"
            )
        };
        r.write(
            "reports/junit.xml",
            &format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites><testsuite name=\"pytest\" tests=\"3\"><testcase classname=\"tests.test_base.TestValve\" name=\"test_closes\"/>{}{}</testsuite></testsuites>",
                case("fast"),
                case("slow")
            ),
        );
        stamp(&r);
        let (code, out) = check(&r, &[]);
        assert_eq!(lines(&out, "SD624").len(), 1, "{touch}: {out}");
        assert_eq!(code, 1, "{touch}: {out}");
    }
}

const PUMPS: &str = "---\nstatus: active\n---\n# Pumps\n\n## Requirements\n\n- **flush**: The controller SHALL flush the pump.\n";
const PUMP_TEST: &str = "# covers: requirements/pumps#flush\ndef test_pumps():\n    assert True\n";

/// The configuration with the roots `docs` and `more`, in this order or in the
/// other. The root `docs` sets SD624 down to a warning.
fn two_roots(more_first: bool) -> String {
    let docs = "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\nrules = { SD624 = \"warning\" }\n\n";
    let more = "[[roots]]\npath = \"more\"\ntype = \"mixed\"\n\n";
    let roots = if more_first {
        format!("{more}{docs}")
    } else {
        format!("{docs}{more}")
    };
    format!(
        "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\n\n[rules]\nSD608 = \"off\"\n\n[evidence]\n{REPORTS}\n{roots}"
    )
}

fn pumps_report(r: &Repo) {
    r.write(
        "reports/junit.xml",
        &junit("pytest", &[("tests.test_pumps", "test_pumps", FAILED)]),
    );
    stamp(r);
}

#[test]
fn a_root_that_the_head_adds_is_no_index_into_the_configuration_of_the_base() {
    // The base has the root `docs` only. The tree already holds `more/`, outside
    // each root. The head adds the root `more`, and nothing else. The root of a
    // finding is a root of the head, so the base configuration must not read it
    // by that index.
    let r = Repo::with_config(&config("standard", REPORTS));
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", &format!("{VALVES}{FLUSH}"));
    r.write("more/requirements/pumps.md", PUMPS);
    r.write("tests/test_pumps.py", PUMP_TEST);
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    let text = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &format!("{text}\n[[roots]]\npath = \"more\"\ntype = \"mixed\"\n"),
    );
    r.commit("feature");
    pumps_report(&r);
    let (code, out) = check(&r, &[]);
    assert!(out.contains("spec-dna check:"), "{out}");
    assert!(!out.contains("panicked"), "{out}");
    // The finding exists only because of the head configuration: it is new.
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn the_roots_of_the_base_are_read_by_path_when_the_head_reorders_them() {
    // The finding of `more` is an error in both configurations. The head only
    // swaps the 2 roots, so it is not new.
    let r = Repo::with_config(&two_roots(false));
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", &format!("{VALVES}{FLUSH}"));
    r.write("more/requirements/pumps.md", PUMPS);
    r.write("tests/test_pumps.py", PUMP_TEST);
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    let pin = r.read("spec-dna.toml");
    let pin = pin.lines().next().unwrap_or_default().to_string();
    assert!(pin.starts_with("spec-dna"), "{pin}");
    r.write("spec-dna.toml", &format!("{pin}\n{}", two_roots(true)));
    r.commit("feature");
    pumps_report(&r);
    let (code, out) = check(&r, &[]);
    assert!(out.contains("spec-dna check:"), "{out}");
    assert!(!has(&out, "SD624") || out.contains("0 new errors"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_change_that_turns_the_reports_on_makes_each_finding_of_them_new() {
    // The base has no `reports` key, so it reads no report. The head adds the key
    // and nothing else: the failed case is the change's.
    let text = format!("{VALVES}{FLUSH}");
    let r = raised_project(&config_with("standard", "", ""), &text, &text, |t| {
        t.replace("[evidence]\n", &format!("[evidence]\n{REPORTS}"))
    });
    let (code, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
    // Guard: the same configuration in both trees gives nothing new.
    let r = raised_project(&config("standard", REPORTS), &text, &text, |t| {
        t.to_string()
    });
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD624"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_change_of_the_report_or_test_files_that_it_reads_makes_each_finding_new() {
    // The base reads `reports/a.xml` only, and the failure stands in
    // `reports/b.xml`. The head widens the glob: the failed case is the change's.
    let text = format!("{VALVES}{FLUSH}");
    let base = config("standard", "reports = [\"reports/a.xml\"]\n");
    let r = Repo::with_config(&base);
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", &text);
    r.write("tests/test_valves.py", PY_TEST);
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    let toml = r.read("spec-dna.toml");
    assert!(toml.contains("reports/a.xml"), "{toml}");
    r.write("spec-dna.toml", &toml.replace("reports/a.xml", "reports/*"));
    r.commit("feature");
    r.write(
        "reports/b.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", FAILED)],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
    // The same for the test files: the base reads the tests of `spec/` only.
    let base =
        config("standard", REPORTS).replace("[evidence]\n", "[evidence]\ntests = [\"spec/**\"]\n");
    let r = Repo::with_config(&base);
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", &text);
    r.write("tests/test_valves.py", PY_TEST);
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    let toml = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &toml.replace("tests = [\"spec/**\"]\n", ""),
    );
    r.commit("feature");
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", FAILED)],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_reorder_of_the_report_globs_makes_no_finding_new() {
    // The same globs in another order read the same files: the failed case that
    // the diff does not touch is no new finding.
    let text = format!("{VALVES}{FLUSH}");
    let base = config(
        "standard",
        "reports = [\"reports/a.xml\", \"reports/b.xml\"]\n",
    );
    let r = Repo::with_config(&base);
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", &text);
    r.write("tests/test_valves.py", PY_TEST);
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    let toml = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &toml.replace(
            "reports = [\"reports/a.xml\", \"reports/b.xml\"]",
            "reports = [\"reports/b.xml\", \"reports/a.xml\"]",
        ),
    );
    r.commit("feature");
    r.write(
        "reports/a.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", FAILED)],
        ),
    );
    r.write(
        "reports/b.xml",
        &junit("pytest", &[("tests.test_other", "test_other", "")]),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD624"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn sd624_a_requirement_that_moves_is_judged_as_the_same_requirement() {
    // The requirement moves from a draft document to a new document that is
    // active: it becomes eligible, so the failed case counts.
    let draft = format!("{VALVES}{FLUSH}").replace("status: active", "status: draft");
    let r = Repo::with_config(&config("standard", REPORTS));
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", &draft);
    r.write("tests/test_valves.py", PY_TEST);
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    let (code, out, err) = r.run(&["mv", "requirements/valves#flush", "requirements/lines"]);
    assert_eq!(code, 0, "{out}{err}");
    let moved = r.read("docs/requirements/lines.md");
    r.write(
        "docs/requirements/lines.md",
        &moved.replace("status: draft", "status: active"),
    );
    r.commit("feature");
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", FAILED)],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
    // An active requirement that moves into an active document, with no change
    // of its text, was failing in the base too: it is no new finding.
    let r = Repo::with_config(&config("standard", REPORTS));
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", &format!("{VALVES}{FLUSH}"));
    r.write(
        "docs/requirements/lines.md",
        "---\nstatus: active\n---\n# Lines\n\n## Requirements\n\n- **drain**: The controller SHALL drain the line.\n",
    );
    r.write("tests/test_valves.py", PY_TEST);
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    let (code, out, err) = r.run(&["mv", "requirements/valves#flush", "requirements/lines"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("feature");
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", FAILED)],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD624"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn sd624_a_subclass_that_the_report_gives_no_file_is_placed_by_the_files_of_the_subclasses() {
    // The default pytest report has no `file`. `TestA` has the tag and passes.
    // `TestSub(TestA)` and `TestSub2(TestA)` in other files run the test again
    // and fail. The binder knows the files that hold a class of a second name, so
    // a change to one of them touches the finding, and a change to an unrelated
    // file does not.
    const A: &str = "class TestA:\n    # covers: requirements/valves#flush\n    def test_closes(self):\n        pass\n";
    const SUB: &str = "from tests.test_a import TestA\n\n\nclass TestSub(TestA):\n    pass\n";
    const SUB2: &str = "from tests.test_a import TestA\n\n\nclass TestSub2(TestA):\n    pass\n";
    for (touch, new) in [
        ("tests/test_sub.py", true),
        ("tests/test_sub2.py", true),
        ("src/other.py", false),
    ] {
        let r = Repo::with_config(&config("standard", REPORTS));
        r.write(".gitignore", "reports/\n");
        r.write("docs/requirements/valves.md", &format!("{VALVES}{FLUSH}"));
        r.write("tests/test_a.py", A);
        r.write("tests/test_sub.py", SUB);
        r.write("tests/test_sub2.py", SUB2);
        r.write("src/other.py", "x = 1\n");
        r.commit_base_of_0_7_1("base");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "feature"]);
        r.write(touch, &format!("{}\n# edit\n", r.read(touch)));
        r.commit("feature");
        r.write(
            "reports/junit.xml",
            &junit(
                "pytest",
                &[
                    ("tests.test_a.TestA", "test_closes", ""),
                    ("tests.test_sub.TestSub", "test_closes", FAILED),
                    ("tests.test_sub2.TestSub2", "test_closes", FAILED),
                ],
            ),
        );
        stamp(&r);
        let (code, out) = check(&r, &[]);
        if new {
            assert_eq!(lines(&out, "SD624").len(), 1, "{touch}: {out}");
            assert_eq!(code, 1, "{touch}: {out}");
        } else {
            assert!(!has(&out, "SD624"), "{touch}: {out}");
            assert_eq!(code, 0, "{touch}: {out}");
        }
    }
}

#[test]
fn sd624_a_failed_test_of_the_same_name_that_the_tag_does_not_bind_does_not_touch_the_finding() {
    // `TestA.test_closes` has the tag, and `TestB.test_closes` has none. Both are
    // in one file, and both failed. The branch edits only `src/other.py`: it
    // touches none of the requirement, the test file of a failed case that the tag
    // binds, and the tag. The message names the case of `TestA`.
    let py = "class TestA:\n    # covers: requirements/valves#flush\n    def test_closes(self):\n        pass\n\n\nclass TestB:\n    def test_closes(self):\n        pass\n";
    for b_first in [false, true] {
        let r = Repo::with_config(&config("standard", REPORTS));
        r.write(".gitignore", "reports/\n");
        r.write("docs/requirements/valves.md", &format!("{VALVES}{FLUSH}"));
        r.write("tests/test_valves.py", py);
        r.write("src/other.py", "x = 1\n");
        r.commit_base_of_0_7_1("base");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "feature"]);
        r.write("src/other.py", "x = 2\n");
        r.commit("feature");
        let a = ("tests.test_valves.TestA", "test_closes", FAILED);
        let b = ("tests.test_valves.TestB", "test_closes", FAILED);
        let cases = if b_first { [b, a] } else { [a, b] };
        r.write("reports/junit.xml", &junit("pytest", &cases));
        stamp(&r);
        let (code, out) = check(&r, &[]);
        assert!(!has(&out, "SD624"), "b_first {b_first}: {out}");
        assert_eq!(code, 0, "b_first {b_first}: {out}");
        let (_, out) = check(&r, &["--all"]);
        let found = lines(&out, "SD624");
        assert_eq!(found.len(), 1, "{out}");
        assert!(found[0].contains("tests.test_valves.TestA"), "{}", found[0]);
        assert!(!found[0].contains("TestB"), "{}", found[0]);
    }
}

#[test]
fn sd624_a_failed_case_of_a_shared_set_stays_sd616() {
    // `TestA` is defined twice, each with `test_x`, and the tag stands above the
    // first. The cases of the 2 tests share a name: one failed, one passed. A
    // shared set stays SD616, so the rule of SD624 does not apply to it.
    let py = "class TestA:\n    # covers: requirements/valves#flush\n    def test_x(self):\n        pass\n\n\nclass TestA:\n    def test_x(self):\n        pass\n";
    let r = pr("standard", REPORTS, &[("tests/test_valves.py", py)]);
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_valves.TestA", "test_x", ""),
                ("tests.test_valves.TestA", "test_x", FAILED),
            ],
        ),
    );
    stamp(&r);
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD624"), "{out}");
    assert!(has(&out, "SD616"), "{out}");
}

#[test]
fn sd624_a_failed_row_of_a_parameterised_test_is_an_error() {
    // The tag stands above a parameterised test. The report has a passed row and a
    // failed row: the names differ, so they are no tests that share a name.
    let py = "# covers: requirements/valves#flush\n@pytest.mark.parametrize(\"n\", [1, 2])\ndef test_close_ok(n):\n    assert n\n";
    for (profile, error) in [("standard", true), ("strict", true), ("lite", false)] {
        let r = pr(profile, REPORTS, &[("tests/test_valves.py", py)]);
        r.write(
            "reports/junit.xml",
            &junit(
                "pytest",
                &[
                    ("tests.test_valves", "test_close_ok[1]", ""),
                    ("tests.test_valves", "test_close_ok[2]", FAILED),
                ],
            ),
        );
        stamp(&r);
        let (code, out) = check(&r, &["--all"]);
        if error {
            let found = lines(&out, "SD624");
            assert_eq!(found.len(), 1, "{profile}: {out}");
            assert!(found[0].contains(": error SD624 "), "{profile}: {out}");
            assert!(found[0].contains("`test_close_ok[2]`"), "{profile}: {out}");
            assert!(!has(&out, "SD616"), "{profile}: {out}");
            assert_eq!(code, 1, "{profile}: {out}");
        } else {
            assert!(
                !has(&out, "SD624") && !has(&out, "SD616"),
                "{profile}: {out}"
            );
            assert_eq!(code, 0, "{profile}: {out}");
        }
    }
}

#[test]
fn sd624_a_failed_subtest_of_a_go_test_is_an_error() {
    // `TestTimeout` and its subtest failed: 2 cases with 2 names.
    let go = "package valves\n\n// covers: requirements/valves#flush\nfunc TestTimeout(t *testing.T) {\n\tt.Run(\"no_reply\", func(t *testing.T) {})\n}\n";
    let r = pr("standard", REPORTS, &[("valves/valves_test.go", go)]);
    r.write(
        "reports/junit.xml",
        &junit(
            "gotest",
            &[
                ("valves", "TestTimeout", FAILED),
                ("valves", "TestTimeout/no_reply", FAILED),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert!(!has(&out, "SD616"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn sd624_a_playwright_test_that_failed_in_one_project_is_an_error() {
    // The default reporter of Playwright writes one case for each project, with
    // one name in one report: it is one test that ran again, not 2 tests with one
    // name. It failed in one project, so the tag fails (SD624), also where another
    // project passed or skipped it.
    let ts = "import { test, expect } from '@playwright/test';\n\ntest.describe('Valves', () => {\n  // covers: requirements/valves#flush\n  test('flushes', async ({ page }) => {\n    expect(1).toBe(1);\n  });\n});\n";
    let suite = |host: &str, body: &str| {
        format!(
            "<testsuite name=\"valves.spec.ts\" timestamp=\"2026-12-01T00:00:00.000Z\" hostname=\"{host}\" tests=\"1\" failures=\"0\" skipped=\"0\" time=\"0.5\" errors=\"0\"><testcase name=\"Valves › flushes\" classname=\"tests/valves.spec.ts\" time=\"0.5\">{body}</testcase></testsuite>"
        )
    };
    for other in ["", "<skipped/>"] {
        let r = pr("standard", REPORTS, &[("tests/valves.spec.ts", ts)]);
        r.write(
            "reports/junit.xml",
            &format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites id=\"\" name=\"\" tests=\"2\" failures=\"1\" skipped=\"0\" errors=\"0\" time=\"1.0\">{}{}</testsuites>",
                suite("chromium", FAILED),
                suite("firefox", other)
            ),
        );
        stamp(&r);
        let (code, out) = check(&r, &["--all"]);
        assert_eq!(lines(&out, "SD624").len(), 1, "{other}: {out}");
        assert!(!has(&out, "SD616"), "{other}: {out}");
        assert_eq!(code, 1, "{other}: {out}");
    }
}

#[test]
fn sd624_a_name_that_each_case_failed_is_a_failure() {
    // The report holds 2 cases with one name, and both failed (a runner that
    // writes each retry as a case, or 2 tests that both failed). The report says
    // that the test failed: the error SD624, not the warning SD616.
    let py = "# covers: requirements/valves#flush\ndef test_broken():\n    assert False\n";
    let r = pr("standard", REPORTS, &[("tests/test_valves.py", py)]);
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_valves", "test_broken", FAILED),
                ("tests.test_valves", "test_broken", FAILED),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert!(!has(&out, "SD616"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn sd624_2_tests_with_one_name_in_a_summary_report_stay_sd616() {
    // The line format with no path gives no `classname` or `file`: its cases are
    // the cases of a summary. The name `test_init` has 2 tests (one in each file),
    // one passed and one failed: the report does not tell which test failed.
    let a = "# covers: requirements/valves#flush\ndef test_init():\n    pass\n";
    let b = "def test_init():\n    assert False\n";
    let r = pr(
        "standard",
        REPORTS,
        &[("tests/test_a.py", a), ("tests/test_b.py", b)],
    );
    r.write(
        "reports/r.txt",
        &lines_report(&[("pass", "-", "test_init"), ("fail", "-", "test_init")]),
    );
    stamp(&r);
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD624"), "{out}");
    assert!(has(&out, "SD616"), "{out}");
}

#[test]
fn sd624_a_name_that_failed_with_no_twin_is_a_failure_beside_a_name_with_a_twin() {
    // `TestTimeout` failed in both runs of `-count=2`, so it failed. Each of its
    // subtests failed in one run and passed in the other: the report does not tell
    // which run failed, but the test itself did, so the tag fails (SD624).
    let go = "package valves\n\n// covers: requirements/valves#flush\nfunc TestTimeout(t *testing.T) {\n\tt.Run(\"no_reply\", func(t *testing.T) {})\n\tt.Run(\"late\", func(t *testing.T) {})\n}\n";
    let r = pr("standard", REPORTS, &[("valves/valves_test.go", go)]);
    r.write(
        "reports/junit.xml",
        &junit(
            "gotest",
            &[
                ("valves", "TestTimeout", FAILED),
                ("valves", "TestTimeout/no_reply", FAILED),
                ("valves", "TestTimeout/late", FAILED),
                ("valves", "TestTimeout", FAILED),
                ("valves", "TestTimeout/no_reply", ""),
                ("valves", "TestTimeout/late", ""),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert!(!has(&out, "SD616"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn sd624_a_failed_row_of_a_wildcard_tag_beside_a_row_of_another_class_is_an_error() {
    // The same row of 2 classes: the `classname` tells them apart, so the passed
    // row of `tests.test_other` is no twin of the failed row of `tests.test_valves`.
    let tagged = "# covers: requirements/valves#flush case:\"test_closes*\"\n@pytest.mark.parametrize(\"n\", [1, 2])\ndef test_closes(n):\n    assert n\n";
    let other = "@pytest.mark.parametrize(\"n\", [1, 2])\ndef test_closes(n):\n    assert n\n";
    let r = pr(
        "standard",
        REPORTS,
        &[
            ("tests/test_valves.py", tagged),
            ("tests/test_other.py", other),
        ],
    );
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_valves", "test_closes[1]", ""),
                ("tests.test_valves", "test_closes[2]", FAILED),
                ("tests.test_other", "test_closes[1]", ""),
                ("tests.test_other", "test_closes[2]", ""),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &["--all"]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert!(!has(&out, "SD616"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn sd624_2_playwright_tests_with_one_title_stay_sd616() {
    // 2 `describe` blocks of one title, each with the test `flushes`: the bind is
    // not unique, so the 2 cases of the one project are no repeat of one test.
    // The first passed and the second failed: the report does not tell which.
    let ts = "import { test, expect } from '@playwright/test';\n\ntest.describe('Valves', () => {\n  // covers: requirements/valves#flush\n  test('flushes', async ({ page }) => {\n    expect(1).toBe(1);\n  });\n});\n\ntest.describe('Valves', () => {\n  test('flushes', async ({ page }) => {\n    expect(1).toBe(1);\n  });\n});\n";
    let case = |body: &str| {
        format!(
            "<testcase name=\"Valves › flushes\" classname=\"tests/valves.spec.ts\" time=\"0.5\">{body}</testcase>"
        )
    };
    let r = pr("standard", REPORTS, &[("tests/valves.spec.ts", ts)]);
    r.write(
        "reports/junit.xml",
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites id=\"\" name=\"\" tests=\"2\" failures=\"1\" skipped=\"0\" errors=\"0\" time=\"1.0\"><testsuite name=\"valves.spec.ts\" timestamp=\"2026-12-01T00:00:00.000Z\" hostname=\"chromium\" tests=\"2\" failures=\"1\" skipped=\"0\" time=\"1.0\" errors=\"0\">{}{}</testsuite></testsuites>",
            case(""),
            case(FAILED)
        ),
    );
    stamp(&r);
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD624"), "{out}");
    assert!(has(&out, "SD616"), "{out}");
}

#[test]
fn sd624_a_failed_case_of_a_wildcard_tag_is_an_error_beside_a_case_of_its_name() {
    // A wildcard tag binds each case whose name starts with the text: a case of a
    // name that passed does not hide a case of the name that failed.
    let py = "# covers: requirements/valves#flush case:\"test_closes*\"\ndef test_closes_a():\n    pass\n";
    for cases in [
        [
            ("tests.test_valves", "test_closes_a", ""),
            ("tests.test_valves", "test_closes_a", FAILED),
        ],
        [
            ("tests.test_valves", "test_closes_a", FAILED),
            ("tests.test_valves", "test_closes_a", SKIPPED),
        ],
    ] {
        let r = pr("standard", REPORTS, &[("tests/test_valves.py", py)]);
        r.write("reports/junit.xml", &junit("pytest", &cases));
        stamp(&r);
        let (code, out) = check(&r, &["--all"]);
        assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
        assert!(!has(&out, "SD616"), "{out}");
        assert_eq!(code, 1, "{out}");
    }
}

// The profiles and the key

#[test]
fn lite_turns_each_code_off_and_a_rule_for_the_group_turns_them_on() {
    let r = pr("lite", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
    // No report and no stamp: no SD613 in `lite`.
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD613"), "{out}");
    assert_eq!(code, 0, "{out}");
    // The group `reports` turns the codes on. A rule of the group `evidence`
    // of 0.7.1 does not.
    let on = |rules: &str| {
        let text = r
            .read("spec-dna.toml")
            .replace("[rules]\n", &format!("[rules]\n{rules}"));
        r.write("spec-dna.toml", &text);
    };
    on("evidence = \"error\"\n");
    let (_, out) = check(&r, &[]);
    assert!(!has(&out, "SD613"), "{out}");
    on("reports = \"error\"\n");
    let (code, out) = check(&r, &[]);
    assert!(has(&out, "SD613"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn with_no_reports_key_the_flag_changes_nothing_in_each_profile() {
    for profile in ["lite", "standard", "strict"] {
        let r = pr(profile, "", &[("tests/test_valves.py", PY_TEST)]);
        let plain = r.run(&["check", "--base", "main", "--all"]);
        let flagged = r.run(&["check", "--reports", "--base", "main", "--all"]);
        assert_eq!(plain, flagged, "{profile}");
        assert!(!plain.1.contains("SD61"), "{profile}: {}", plain.1);
        // An empty list is the same.
        let r = pr(
            profile,
            "reports = []\n",
            &[("tests/test_valves.py", PY_TEST)],
        );
        let flagged = r.run(&["check", "--reports", "--base", "main", "--all"]);
        assert_eq!(plain.0, flagged.0, "{profile}");
        assert!(!flagged.1.contains("SD61"), "{profile}: {}", flagged.1);
    }
}

#[test]
fn the_flag_does_not_combine_with_staged_and_belongs_to_check() {
    let r = pytest_pr("standard", "");
    let (code, out, err) = r.run(&["check", "--reports", "--staged"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("--staged"), "{err}");
    let (code, _, err) = r.run(&["context", "requirements/valves", "--reports"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("option of `check`"), "{err}");
}

#[test]
fn the_config_keys_are_checked() {
    let r = Repo::with_config(
        "[evidence]\nreports = \"junit.xml\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n",
    );
    r.commit("x");
    let (code, _, err) = r.run(&["check"]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("evidence.reports"), "{err}");
    let r = Repo::with_config(
        "[evidence]\ntree-exclude = [1]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n",
    );
    r.commit("x");
    let (code, _, err) = r.run(&["check"]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("evidence.tree-exclude"), "{err}");
}

// `evidence stamp`

#[test]
fn evidence_stamp_writes_the_stamp_and_prints_the_counts() {
    let r = pr("standard", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_valves", "test_a", ""),
                ("tests.test_valves", "test_b", ""),
                ("tests.test_valves", "test_c", FAILED),
                ("tests.test_valves", "test_d", SKIPPED),
            ],
        ),
    );
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    let stamp_text = r.read("reports/junit.xml.stamp");
    let mut it = stamp_text.lines();
    assert_eq!(it.next(), Some("spec-dna-stamp 2"));
    let tree = it
        .next()
        .unwrap()
        .strip_prefix("tree ")
        .unwrap()
        .to_string();
    assert!(it.next().unwrap().starts_with("report "), "{stamp_text}");
    assert_eq!(it.next(), Some("kind plain"), "{stamp_text}");
    assert_eq!(it.next(), None, "{stamp_text}");
    assert_eq!(tree.len(), 16);
    assert_eq!(
        out.trim(),
        format!(
            "stamped 1 report(s) at tree {tree}: 2 pass, 1 fail, 1 skip\nreport reports/junit.xml: whole tree"
        )
    );
    // JSON.
    let (code, out, err) = r.run(&["evidence", "stamp", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("\"stamped\":1") && out.contains("\"fail\":1"),
        "{out}"
    );
    assert!(out.contains(&format!("\"tree\":\"{tree}\"")), "{out}");
    assert!(out.contains("\"format\":\"junit\""), "{out}");
}

#[test]
fn the_tree_of_a_clean_checkout_equals_the_hash_of_ls_tree() {
    let r = pr("standard", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
    r.write(
        "reports/junit.xml",
        &junit("pytest", &[("tests.test_valves", "test_a", "")]),
    );
    let (_, out, _) = r.run(&["evidence", "stamp"]);
    let tree = out
        .split("at tree ")
        .nth(1)
        .unwrap()
        .split(':')
        .next()
        .unwrap()
        .to_string();
    // The paths of the code tree: no Markdown, no tool file, no folder of an
    // intent, and no file of `.spec-dna`.
    let listing = r.git_out(&["ls-tree", "-r", "HEAD"]);
    let mut entries: Vec<(String, String, String)> = listing
        .lines()
        .map(|l| {
            let (meta, path) = l.split_once('\t').unwrap();
            let mut m = meta.split(' ');
            (
                m.next().unwrap().to_string(),
                m.nth(1).unwrap().to_string(),
                path.to_string(),
            )
        })
        .filter(|(_, _, p)| {
            !p.ends_with(".md")
                && !p.starts_with(".spec-dna/")
                && !p.starts_with("docs/intent/")
                && !p.starts_with("spec-dna")
        })
        .collect();
    entries.sort_by(|a, b| a.2.as_bytes().cmp(b.2.as_bytes()));
    let mut text = String::from("spec-dna-tree 1\n");
    for (mode, oid, path) in &entries {
        text.push_str(&format!("{mode} {oid}\t{path}\n"));
    }
    let digest = Sha256::digest(text.as_bytes());
    let want: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(tree, want, "{text}");
}

#[test]
fn evidence_stamp_has_exit_codes_for_each_failure() {
    // 3: no key.
    let r = pr("standard", "", &[("tests/test_valves.py", PY_TEST)]);
    let (code, _, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("[evidence] reports"), "{err}");
    // 1: no file matches.
    let r = pr("standard", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
    let (code, _, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("no file matches"), "{err}");
    // 2: no subcommand.
    let (code, _, err) = r.run(&["evidence"]);
    assert_eq!(code, 2, "{err}");
}

#[test]
fn a_stamp_file_is_never_a_report() {
    // The glob `reports/*` matches the stamp too. The stamp is no report.
    let r = pytest_pr("standard", "");
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.starts_with("stamped 1 report(s)"), "{out}");
}

// `finish`

#[test]
fn finish_stops_at_step_5_without_a_stamp_and_with_a_skipped_case() {
    let setup = || {
        let r = Repo::with_config(&config("standard", REPORTS));
        r.write(".gitignore", "reports/\n");
        r.write("docs/requirements/valves.md", VALVES);
        r.write("src/valves.py", "x = 1\n");
        r.write(
            &format!("{FOLDER}/intent.md"),
            "---\nstatus: accepted\nclass: higher-risk\n---\n# Dose\n\n## Intent\n\nFlush the line.\n",
        );
        r.write(
            &format!("{FOLDER}/plan.md"),
            "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
        );
        r.write(
            &format!("{FOLDER}/spec.md"),
            &format!("---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- ADD {TAG}: The controller SHALL flush the line.\n"),
        );
        r.commit_base_of_0_7_1("base");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "feature"]);
        r.write("tests/test_valves.py", PY_TEST);
        r.commit("test");
        r
    };
    // No report and no stamp: SD613 at step 5. Nothing changes.
    let r = setup();
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("step 5"), "{err}");
    assert!(out.contains("SD613"), "{out}");
    assert!(r.dir.join(FOLDER).exists());
    // A skipped case: SD617 at step 5.
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", SKIPPED)],
        ),
    );
    stamp(&r);
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("step 5"), "{err}");
    assert!(
        out.contains("SD617") && out.contains("was skipped"),
        "{out}"
    );
    assert!(r.dir.join(FOLDER).exists());
    // A code edit after the stamp: SD614.
    r.write("src/valves.py", "x = 3\n");
    let (code, out, _) = r.run(&["finish", "dose"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("SD614"), "{out}");
    r.git(&["checkout", "-q", "src/valves.py"]);
    // The case passed: `finish` goes on.
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", "")],
        ),
    );
    stamp(&r);
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.dir.join(FOLDER).exists());
}

#[test]
fn finish_stops_at_step_5_on_a_failed_case_that_the_diff_touches() {
    // The requirement `close` is old, and its test file is in the plan. The
    // change edits that file, and the case of `close` failed. The result adds no
    // error, but the pull request of `finish` would stop on SD624 (the diff
    // touches the test of the tag), so `finish` stops at step 5 too.
    let r = failed_close_setup(&config("standard", REPORTS), true, "");
    let (code, out, err) = r.run(&["finish", "dose", "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("step 5"), "{err}");
    assert!(
        out.contains("SD624") && out.contains("test_close_ok"),
        "{out}"
    );
    assert!(r.dir.join(FOLDER).exists());
    // A failed case that the diff does not touch does not stop `finish`.
    let r = failed_close_setup(&config("standard", REPORTS), false, "");
    let (code, out, err) = r.run(&["finish", "dose", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn finish_and_the_pull_request_agree_on_a_requirement_that_the_delta_does_not_touch() {
    // `close` is old and its case failed. The change edits `src/valves.py` and
    // its delta adds `flush` to the document `valves.md`. The result writes that
    // document, but the requirement `close` is the same: no SD624 for it, in
    // `finish` and in the check of the pull request that holds its result.
    let r = failed_close_setup(&config("standard", REPORTS), false, "");
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("finish");
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD624"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn finish_and_the_pull_request_agree_on_a_requirement_whose_own_text_changed() {
    // The delta changes the text of `close`, and its case failed. With SD617 off,
    // `finish` stops on SD624 at step 5, and the check of a pull request that
    // holds the changed text gives SD624 as new.
    let rules = "SD617 = \"off\"\n";
    let r = failed_close_setup(&config_with("standard", rules, REPORTS), false, "CHANGE");
    let (code, out, err) = r.run(&["finish", "dose", "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("step 5"), "{err}");
    assert!(
        out.contains("SD624") && out.contains("test_close_ok"),
        "{out}"
    );
    // The pull request: the text of `close` is changed and the folder is gone.
    let r = failed_close_setup(&config_with("standard", rules, REPORTS), false, "");
    let doc = r.read("docs/requirements/valves.md");
    r.write(
        "docs/requirements/valves.md",
        &doc.replace(
            "close the valve in 5 seconds",
            "close the valve in 6 seconds",
        ),
    );
    std::fs::remove_dir_all(r.dir.join(FOLDER)).unwrap();
    r.commit("finish");
    let (code, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD624").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
}

/// A change `dose` with the old requirement `close`, whose test file
/// `tests/test_close.py` has a case that failed. The delta adds `flush`, or with
/// `delta = "CHANGE"` it changes the text of `close`. With `touch_the_test`, the
/// branch edits the test file of `close`, else `src/valves.py`.
fn failed_close_setup(config: &str, touch_the_test: bool, delta: &str) -> Repo {
    let r = Repo::with_config(config);
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", VALVES);
    r.write("src/valves.py", "x = 1\n");
    r.write(
        "tests/test_close.py",
        "# covers: requirements/valves#close\ndef test_close_ok():\n    assert True\n",
    );
    let line = if delta == "CHANGE" {
        // The hash that `show` prints for `close`.
        let shown = r.run(&["show", "requirements/valves#close"]).1;
        let at = shown.find(" h:").expect(&shown);
        let hash = shown[at + 3..].split_whitespace().next().unwrap();
        format!(
            "CHANGE requirements/valves#close@{hash}: The controller SHALL close the valve in 6 seconds."
        )
    } else {
        format!("ADD {TAG}: The controller SHALL flush the line.")
    };
    r.write(
        &format!("{FOLDER}/intent.md"),
        "---\nstatus: accepted\nclass: higher-risk\n---\n# Dose\n\n## Intent\n\nFlush the line.\n",
    );
    r.write(
        &format!("{FOLDER}/plan.md"),
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n- `tests/test_close.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
    );
    r.write(
        &format!("{FOLDER}/spec.md"),
        &format!("---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- {line}\n"),
    );
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write("tests/test_valves.py", PY_TEST);
    if touch_the_test {
        r.write(
            "tests/test_close.py",
            &format!("{}\n# edit\n", r.read("tests/test_close.py")),
        );
    } else {
        r.write("src/valves.py", "x = 2\n");
    }
    r.commit("test");
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_valves", "test_closes_on_timeout", ""),
                ("tests.test_close", "test_close_ok", FAILED),
            ],
        ),
    );
    stamp(&r);
    r
}

#[test]
fn finish_stops_at_step_5_on_sd624_where_sd617_is_off() {
    // SD617 stops `finish` for a failed case of a requirement that the change
    // adds. With a rule that turns SD617 off, SD624 stops it: the check of the
    // result counts an error that the result adds.
    let r = Repo::with_config(&config_with("standard", "SD617 = \"off\"\n", REPORTS));
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", VALVES);
    r.write("src/valves.py", "x = 1\n");
    r.write(
        &format!("{FOLDER}/intent.md"),
        "---\nstatus: accepted\nclass: higher-risk\n---\n# Dose\n\n## Intent\n\nFlush the line.\n",
    );
    r.write(
        &format!("{FOLDER}/plan.md"),
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
    );
    r.write(
        &format!("{FOLDER}/spec.md"),
        &format!("---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- ADD {TAG}: The controller SHALL flush the line.\n"),
    );
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write("tests/test_valves.py", PY_TEST);
    r.commit("test");
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", FAILED)],
        ),
    );
    stamp(&r);
    let (code, out, err) = r.run(&["finish", "dose", "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("step 5"), "{err}");
    assert!(out.contains("SD624"), "{out}");
    assert!(!out.contains("SD617"), "{out}");
    assert!(r.dir.join(FOLDER).exists());
}

#[test]
fn finish_reads_untracked_test_files_too_so_a_twin_case_does_not_prove_a_skipped_one() {
    // `finish` reads the working tree, also the files that git does not track.
    // The tagged test is skipped. An untracked file has a passed case of the
    // same name. The case of the untracked file must not bind to the tag.
    let r = Repo::with_config(&config("standard", REPORTS));
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", VALVES);
    r.write("src/valves.py", "x = 1\n");
    r.write(
        &format!("{FOLDER}/intent.md"),
        "---\nstatus: accepted\nclass: higher-risk\n---\n# Dose\n\n## Intent\n\nFlush the line.\n",
    );
    r.write(
        &format!("{FOLDER}/plan.md"),
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
    );
    r.write(
        &format!("{FOLDER}/spec.md"),
        &format!("---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- ADD {TAG}: The controller SHALL flush the line.\n"),
    );
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write("tests/test_valves.py", PY_TEST);
    r.commit("test");
    // The twin: never added to git.
    r.write(
        "tests/test_twin.py",
        "def test_closes_on_timeout():\n    assert True\n",
    );
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_valves", "test_closes_on_timeout", SKIPPED),
                ("tests.test_twin", "test_closes_on_timeout", ""),
            ],
        ),
    );
    stamp(&r);
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        out.contains("SD617") && out.contains("was skipped"),
        "{out}{err}"
    );
    assert!(r.dir.join(FOLDER).exists());
}

// `init`

#[test]
fn the_ci_job_of_init_has_no_reports_flag() {
    // The job runs no tests, and `init` does not know the test command.
    for profile in ["standard", "strict"] {
        let r = Repo::new();
        r.git(&["config", "user.email", "owner@example.test"]);
        let answers = r.dir.join("../answers-reports-ci.toml");
        std::fs::write(
            &answers,
            format!("profile = \"{profile}\"\nci = \"github\"\nbase = \"main\"\n"),
        )
        .unwrap();
        let (code, out, err) = r.run(&["init", "--answers", answers.to_str().unwrap()]);
        let _ = std::fs::remove_file(&answers);
        assert_eq!(code, 0, "{out}{err}");
        let job = r.read(".github/workflows/spec-dna.yml");
        assert!(job.contains("spec-dna check --base"), "{job}");
        assert!(!job.contains("--reports"), "{job}");
        assert!(!job.contains("evidence stamp"), "{job}");
    }
}

// SD916 and SD617 are 2 checks of one function: each follows its own code

#[test]
fn a_rule_that_turns_sd916_off_does_not_turn_sd617_off_and_the_reverse() {
    // With no key, `changes = "off"` keeps the output of 0.7.1: no SD916, and
    // no SD617 (no report is read).
    let r = pr_with("standard", "changes = \"off\"\n", "", &[]);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD916") && !has(&out, "SD617"), "{out}");
    assert_eq!(code, 0, "{out}");
    // The requirement has no tag, and the code is on: SD916, and no SD617.
    let r = pr("standard", REPORTS, &[]);
    let (_, out) = check(&r, &[]);
    assert!(has(&out, "SD916") && !has(&out, "SD617"), "{out}");
    // With the key and SD916 off, a skipped case still gives SD617.
    let r = pr_with(
        "standard",
        "SD916 = \"off\"\n",
        REPORTS,
        &[("tests/test_valves.py", PY_TEST)],
    );
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", SKIPPED)],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(has(&out, "SD617") && !has(&out, "SD916"), "{out}");
    assert_eq!(code, 1, "{out}");
    // SD617 off: the skipped case proves the requirement again.
    let r = pr_with(
        "standard",
        "SD617 = \"off\"\n",
        REPORTS,
        &[("tests/test_valves.py", PY_TEST)],
    );
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", SKIPPED)],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD617") && !has(&out, "SD916"), "{out}");
    assert_eq!(code, 0, "{out}");
}

// The local flow: the stamp comes before the commit

#[test]
fn a_stamp_of_an_uncommitted_edit_stays_fresh_after_the_commit() {
    let r = pytest_pr("standard", "");
    // The agent edits the code, runs the tests, stamps, and then commits.
    r.write("src/valves.py", "x = 2\n");
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", "")],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD614"), "{out}");
    assert_eq!(code, 0, "{out}");
    r.commit("code");
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD614"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_file_that_git_does_not_track_at_stamp_time_makes_the_report_stale_after_git_add() {
    // An untracked file is not in the code tree. After `git add`, it is.
    let r = pytest_pr("standard", "");
    r.write("tests/test_new.py", "def test_new():\n    assert True\n");
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD614"), "{out}");
    assert_eq!(code, 0, "{out}");
    r.git(&["add", "tests/test_new.py"]);
    let (_, out) = check(&r, &[]);
    assert!(has(&out, "SD614"), "{out}");
}

// A setting of the report codes cannot hide an unproven requirement

#[test]
fn a_warning_or_off_setting_of_sd613_to_sd615_does_not_hide_an_unproven_requirement() {
    // A stale report, with a skipped case: SD614 is a warning, SD617 stays.
    let r = pr_with(
        "standard",
        "SD614 = \"warning\"\n",
        REPORTS,
        &[("tests/test_valves.py", PY_TEST)],
    );
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", SKIPPED)],
        ),
    );
    stamp(&r);
    r.write("src/valves.py", "x = 2\n");
    let (code, out) = check(&r, &[]);
    assert!(out.contains(": warning SD614 "), "{out}");
    assert!(out.contains(": error SD617 "), "{out}");
    assert_eq!(code, 1, "{out}");
    // No report, and the 3 codes off.
    let r = pr_with(
        "standard",
        "SD613 = \"off\"\nSD614 = \"off\"\nSD615 = \"off\"\n",
        REPORTS,
        &[("tests/test_valves.py", PY_TEST)],
    );
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD613") && !has(&out, "SD614") && !has(&out, "SD615"));
    assert!(out.contains(": error SD617 "), "{out}");
    assert!(out.contains("no case of a fresh report"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_report_outside_every_root_does_not_turn_the_root_profile_off() {
    // The project is `lite`, the root is `standard`, and the report is in a
    // folder that no root holds, so SD614 is off for it. The requirement of
    // the root is still unproven.
    let text = config_with("lite", "", "reports = [\"out/*.xml\"]\n").replace(
        "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n",
        "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\nprofile = \"standard\"\n",
    );
    let r = pr_in(&text, &[("tests/test_valves.py", PY_TEST)]);
    r.write(".gitignore", "out/\n");
    r.write(
        "out/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", SKIPPED)],
        ),
    );
    stamp(&r);
    r.write("src/valves.py", "x = 2\n");
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD614"), "{out}");
    assert!(out.contains(": error SD617 "), "{out}");
    assert_eq!(code, 1, "{out}");
}

// The code tree

/// The hash that `evidence stamp` writes now.
fn tree_of(r: &Repo) -> String {
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    out.split("at tree ")
        .nth(1)
        .unwrap()
        .split(':')
        .next()
        .unwrap()
        .to_string()
}

#[cfg(unix)]
#[test]
fn two_paths_that_are_not_utf8_both_count_in_the_tree() {
    use std::os::unix::ffi::OsStrExt;
    let r = pytest_pr("standard", "");
    let oid = |p: &str| r.git_out(&["rev-parse", &format!("HEAD:{p}")]);
    let (one, two) = (oid("src/valves.py"), oid("tests/test_other.py"));
    // Both names give the same text when a reader replaces the bad byte.
    let names: [&[u8]; 2] = [b"bin/a\xff.dat", b"bin/a\xfe.dat"];
    let index = |name: &[u8], id: &str| {
        // The path is part of the argument: build it from bytes.
        let mut arg = format!("100644,{id},").into_bytes();
        arg.extend_from_slice(name);
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&r.dir)
            .args(["update-index", "--add", "--cacheinfo"])
            .arg(std::ffi::OsStr::from_bytes(&arg))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&r.dir)
            .args(["update-index", "--assume-unchanged", "--"])
            .arg(std::ffi::OsStr::from_bytes(name))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    index(names[0], &one);
    index(names[1], &one);
    let before = tree_of(&r);
    // A change of the blob of the first name in the index changes the tree.
    index(names[0], &two);
    let after = tree_of(&r);
    assert_ne!(before, after);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_that_changes_on_disk_changes_the_tree() {
    let r = pytest_pr("standard", "");
    std::os::unix::fs::symlink("valves.py", r.dir.join("src/link")).unwrap();
    r.commit("link");
    let committed = tree_of(&r);
    // The link points to another file. Nothing is staged.
    std::fs::remove_file(r.dir.join("src/link")).unwrap();
    std::os::unix::fs::symlink("../tests/test_other.py", r.dir.join("src/link")).unwrap();
    let moved = tree_of(&r);
    assert_ne!(committed, moved);
    // The same link text as the commit: the same tree.
    std::fs::remove_file(r.dir.join("src/link")).unwrap();
    std::os::unix::fs::symlink("valves.py", r.dir.join("src/link")).unwrap();
    assert_eq!(tree_of(&r), committed);
    // A file that replaces the link is in the tree as a file.
    std::fs::remove_file(r.dir.join("src/link")).unwrap();
    r.write("src/link", "plain\n");
    let file = tree_of(&r);
    assert!(file != committed && file != moved);
}

// The globs of `reports`

#[test]
fn a_glob_that_leaves_the_repository_is_a_configuration_error() {
    for glob in [
        "/tmp/out/*.xml",
        "../out/*.xml",
        "reports/../../x.xml",
        "C:/out/*.xml",
    ] {
        let r = Repo::with_config(&format!(
            "[evidence]\nreports = [\"{glob}\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
        ));
        r.commit("x");
        let (code, _, err) = r.run(&["check"]);
        assert_eq!(code, 3, "{glob}: {err}");
        assert!(err.contains("evidence.reports"), "{glob}: {err}");
    }
    // A name with `..` inside it is fine.
    let r = Repo::with_config(
        "[evidence]\nreports = [\"out/a..b/*.xml\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n",
    );
    r.commit("x");
    let (code, _, err) = r.run(&["check"]);
    assert_eq!(code, 0, "{err}");
}

#[cfg(unix)]
#[test]
fn a_folder_of_reports_that_cannot_be_read_is_an_io_error() {
    use std::os::unix::fs::PermissionsExt;
    let r = pytest_pr("standard", "");
    let dir = r.dir.join("reports");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).unwrap();
    // A process of the super user reads the folder: nothing to test.
    if std::fs::read_dir(&dir).is_ok() {
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    let stamp_run = r.run(&["evidence", "stamp"]);
    let check_run = r.run(&["check", "--reports", "--base", "main"]);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(stamp_run.0, 4, "{}{}", stamp_run.1, stamp_run.2);
    assert!(stamp_run.2.contains("reports"), "{}", stamp_run.2);
    assert_eq!(check_run.0, 4, "{}{}", check_run.1, check_run.2);
    // A folder that does not exist is no error: SD613 says it.
    std::fs::remove_dir_all(&dir).unwrap();
    let (code, out) = check(&r, &[]);
    assert!(has(&out, "SD613"), "{out}");
    assert_eq!(code, 1, "{out}");
}

// The reliable level (design 0.8.0, D2)

/// The keys of `[evidence]` for the reliable level.
fn reliable(runs: u32, for_: &str) -> String {
    format!("{REPORTS}reliable-runs = {runs}\nreliable-for = \"{for_}\"\n")
}

/// A pull request with the tag above `test_closes_on_timeout`, and one report
/// file for each item of `children`: the child element of the case. The
/// reports are stamped.
fn runs_pr(class: &str, profile: &str, rules: &str, evidence: &str, children: &[&str]) -> Repo {
    let r = pr_class_in(
        class,
        &config_with(profile, rules, evidence),
        &[("tests/test_valves.py", PY_TEST)],
    );
    for (i, child) in children.iter().enumerate() {
        r.write(
            &format!("reports/run{i}.xml"),
            &junit(
                "pytest",
                &[("tests.test_valves", "test_closes_on_timeout", child)],
            ),
        );
    }
    stamp(&r);
    r
}

fn proof_counts(r: &Repo) -> String {
    let (code, out, err) = r.run(&["stats", "--sdlc", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    let at = out.find("\"proof\":").unwrap_or_else(|| panic!("{out}"));
    out[at..].split('}').next().unwrap().to_string()
}

#[test]
fn three_passes_of_the_case_on_one_tree_make_the_requirement_reliable() {
    let r = runs_pr(
        "higher-risk",
        "strict",
        "",
        &reliable(3, "all"),
        &["", "", ""],
    );
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD620") && !has(&out, "SD617"), "{out}");
    assert_eq!(code, 0, "{out}");
    let counts = proof_counts(&r);
    assert!(
        counts.contains("\"reliable\":1,\"passed_once\":0"),
        "{counts}"
    );
}

#[test]
fn two_passes_are_passed_once_and_reliable_for_all_gives_sd620() {
    for profile in ["standard", "strict"] {
        let r = runs_pr("higher-risk", profile, "", &reliable(3, "all"), &["", ""]);
        let (code, out) = check(&r, &[]);
        let found = lines(&out, "SD620");
        assert_eq!(found.len(), 1, "{profile}: {out}");
        assert!(
            found[0].contains(": error SD620 proof-not-reliable"),
            "{out}"
        );
        assert!(found[0].contains("`requirements/valves#flush`"), "{out}");
        assert!(found[0].contains("`test_closes_on_timeout`"), "{out}");
        assert!(found[0].contains("passed 2 times"), "{out}");
        assert!(found[0].contains("`reliable-runs` is 3"), "{out}");
        assert!(!has(&out, "SD617"), "{out}");
        assert_eq!(code, 1, "{out}");
        let counts = proof_counts(&r);
        assert!(
            counts.contains("\"reliable\":0,\"passed_once\":1"),
            "{counts}"
        );
    }
}

#[test]
fn sd620_needs_the_flag_the_key_and_the_class_that_reliable_for_names() {
    // No flag: the reports are not read.
    let r = runs_pr("higher-risk", "strict", "", &reliable(3, "all"), &[""]);
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert!(!has(&out, "SD620"), "{out}{err}");
    assert_eq!(code, 0, "{out}{err}");
    // `none` (the default): no SD620 with one pass.
    let r = runs_pr("higher-risk", "strict", "", &reliable(3, "none"), &[""]);
    let (_, out) = check(&r, &[]);
    assert!(!has(&out, "SD620"), "{out}");
    // `higher-risk` covers a higher-risk change and no routine change.
    for (class, evidence, want) in [
        ("higher-risk", reliable(3, "higher-risk"), true),
        ("routine", reliable(3, "higher-risk"), false),
        ("routine", reliable(3, "all"), true),
    ] {
        let r = runs_pr(class, "strict", "", &evidence, &[""]);
        let (_, out) = check(&r, &[]);
        assert_eq!(has(&out, "SD620"), want, "{class} {evidence}: {out}");
    }
}

#[test]
fn three_passes_and_one_fail_of_one_case_are_not_proven() {
    let r = runs_pr(
        "higher-risk",
        "strict",
        "",
        &reliable(3, "all"),
        &["", "", "", FAILED],
    );
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("failed"), "{out}");
    // A fail is not "passed once": SD620 is silent, SD617 stops the change.
    assert!(!has(&out, "SD620"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn the_reliable_level_is_off_in_lite_and_a_rule_for_the_group_proof_turns_it_on() {
    let r = runs_pr("higher-risk", "lite", "", &reliable(3, "all"), &[""]);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD620"), "{out}");
    assert_eq!(code, 0, "{out}");
    // The reports are read for SD620 alone, with each report code off.
    let r = runs_pr(
        "higher-risk",
        "lite",
        "proof = \"error\"\n",
        &reliable(3, "all"),
        &[""],
    );
    let (code, out) = check(&r, &[]);
    assert!(has(&out, "SD620"), "{out}");
    assert_eq!(code, 1, "{out}");
    // A rule for the group `reports` does not change SD620.
    let r = runs_pr(
        "higher-risk",
        "standard",
        "reports = \"off\"\n",
        &reliable(3, "all"),
        &[""],
    );
    let (_, out) = check(&r, &[]);
    assert!(has(&out, "SD620"), "{out}");
}

#[test]
fn finish_stops_at_step_5_with_sd620_until_the_case_passed_n_times() {
    let setup = |children: &[&str]| {
        let r = Repo::with_config(&config("standard", &reliable(3, "all")));
        r.write(".gitignore", "reports/\n");
        r.write("docs/requirements/valves.md", VALVES);
        r.write("src/valves.py", "x = 1\n");
        r.write(
            &format!("{FOLDER}/intent.md"),
            "---\nstatus: accepted\nclass: routine\n---\n# Dose\n\n## Intent\n\nFlush the line.\n",
        );
        r.write(
            &format!("{FOLDER}/plan.md"),
            "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
        );
        r.write(
            &format!("{FOLDER}/spec.md"),
            &format!("---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- ADD {TAG}: The controller SHALL flush the line.\n"),
        );
        r.commit_base_of_0_7_1("base");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "feature"]);
        r.write("tests/test_valves.py", PY_TEST);
        r.commit("test");
        for (i, child) in children.iter().enumerate() {
            r.write(
                &format!("reports/run{i}.xml"),
                &junit(
                    "pytest",
                    &[("tests.test_valves", "test_closes_on_timeout", child)],
                ),
            );
        }
        stamp(&r);
        r
    };
    let r = setup(&["", ""]);
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("step 5"), "{err}");
    assert!(
        out.contains("SD620") && out.contains("passed 2 times"),
        "{out}"
    );
    assert!(r.dir.join(FOLDER).exists());
    let r = setup(&["", "", ""]);
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.dir.join(FOLDER).exists());
}

/// D70 item 3: SD620 reads the class of the acceptance, so a branch that sets
/// `routine` on an intent that the base has as `higher-risk` does not skip the
/// level `reliable` (before: the class of the head, and `finish` exited 0).
#[test]
fn a_branch_that_lowers_the_class_of_the_base_does_not_skip_sd620_in_finish() {
    let setup = |class_in_branch: &str| {
        let r = Repo::with_config(&config("standard", &reliable(3, "higher-risk")));
        r.write(".gitignore", "reports/\n");
        r.write("docs/requirements/valves.md", VALVES);
        r.write("src/valves.py", "x = 1\n");
        r.write(
            &format!("{FOLDER}/intent.md"),
            "---\nstatus: accepted\nclass: higher-risk\n---\n# Dose\n\n## Intent\n\nFlush the line.\n",
        );
        r.write(
            &format!("{FOLDER}/plan.md"),
            "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
        );
        r.write(
            &format!("{FOLDER}/spec.md"),
            &format!("---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- ADD {TAG}: The controller SHALL flush the line.\n"),
        );
        r.commit_base_of_0_7_1("base");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "feature"]);
        if !class_in_branch.is_empty() {
            r.write(
                &format!("{FOLDER}/intent.md"),
                &format!("---\nstatus: accepted\nclass: {class_in_branch}\n---\n# Dose\n\n## Intent\n\nFlush the line.\n"),
            );
            r.commit("set the class");
        }
        r.write("tests/test_valves.py", PY_TEST);
        r.commit("test");
        for i in 0..2 {
            r.write(
                &format!("reports/run{i}.xml"),
                &junit(
                    "pytest",
                    &[("tests.test_valves", "test_closes_on_timeout", "")],
                ),
            );
        }
        stamp(&r);
        r
    };
    // The base has `higher-risk`, the branch sets `routine`, and the case passed
    // 2 times: SD620.
    let r = setup("routine");
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("step 5"), "{err}");
    assert!(
        out.contains("SD620") && out.contains("passed 2 times"),
        "{out}"
    );
    assert!(r.dir.join(FOLDER).exists());
}

#[test]
fn a_requirement_with_no_pass_gives_sd620_when_sd617_is_off() {
    // With SD617 on, the requirement is SD617 and no SD620.
    for child in [SKIPPED, FAILED] {
        let r = runs_pr("higher-risk", "strict", "", &reliable(3, "all"), &[child]);
        let (_, out) = check(&r, &[]);
        assert!(has(&out, "SD617") && !has(&out, "SD620"), "{out}");
        // SD617 off: a skipped or failed case is fewer than N passes, so it
        // must not pass the gate while a case that passed once stops it.
        for (profile, rules) in [
            ("lite", "proof = \"error\"\n"),
            ("strict", "SD617 = \"off\"\n"),
        ] {
            let r = runs_pr("higher-risk", profile, rules, &reliable(3, "all"), &[child]);
            let (code, out) = check(&r, &[]);
            let found = lines(&out, "SD620");
            assert_eq!(found.len(), 1, "{profile} {child}: {out}");
            assert!(!has(&out, "SD617"), "{out}");
            assert!(
                found[0].contains("skipped") || found[0].contains("failed"),
                "{out}"
            );
            assert_eq!(code, 1, "{profile} {child}: {out}");
        }
    }
}

#[test]
fn the_message_of_sd620_names_the_case_with_the_fewest_passes() {
    // `test_x[1]` passed in 3 reports and `test_x[2]` in 2: both bind to the
    // tag above `test_x`, and the case with 2 passes is named.
    let r = pr_class_in(
        "higher-risk",
        &config_with("strict", "", &reliable(3, "all")),
        &[(
            "tests/test_valves.py",
            "# covers: requirements/valves#flush\ndef test_x():\n    assert True\n",
        )],
    );
    for (i, names) in [
        ["test_x[1]", "test_x[2]"],
        ["test_x[1]", "test_x[2]"],
        ["test_x[1]", ""],
    ]
    .iter()
    .enumerate()
    {
        let cases: Vec<(&str, &str, &str)> = names
            .iter()
            .filter(|n| !n.is_empty())
            .map(|n| ("tests.test_valves", *n, ""))
            .collect();
        r.write(&format!("reports/run{i}.xml"), &junit("pytest", &cases));
    }
    stamp(&r);
    let (_, out) = check(&r, &[]);
    let found = lines(&out, "SD620");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("`test_x[2]` passed 2 times"), "{out}");
}

#[test]
fn a_verified_by_record_does_not_hide_a_tag_that_is_below_reliable() {
    let verified = format!(
        "{VALVES}- **flush**: The controller SHALL flush the line. <!-- verified-by: tests/test_other.py -->\n"
    );
    let setup = |tests: &[(&str, &str)], children: &[&str]| {
        let r = pr_class_in(
            "higher-risk",
            &config_with("strict", "", &reliable(3, "all")),
            tests,
        );
        r.write("docs/requirements/valves.md", &verified);
        r.commit("verified");
        for (i, child) in children.iter().enumerate() {
            r.write(
                &format!("reports/run{i}.xml"),
                &junit(
                    "pytest",
                    &[("tests.test_valves", "test_closes_on_timeout", child)],
                ),
            );
        }
        stamp(&r);
        r
    };
    let tag = [("tests/test_valves.py", PY_TEST)];
    // A tag with a bound case below `reliable` gives SD620, whether the case
    // failed, was skipped or passed too few times.
    for (children, want) in [
        (&[FAILED][..], "failed"),
        (&[SKIPPED][..], "skipped"),
        (&["", ""][..], "passed 2 times"),
    ] {
        let r = setup(&tag, children);
        let (code, out) = check(&r, &[]);
        let found = lines(&out, "SD620");
        assert_eq!(found.len(), 1, "{want}: {out}");
        assert!(found[0].contains(want), "{want}: {out}");
        assert!(!has(&out, "SD617"), "{out}");
        assert_eq!(code, 1, "{want}: {out}");
    }
    let r = setup(&tag, &["", "", ""]);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD620"), "{out}");
    assert_eq!(code, 0, "{out}");
    // The `verified-by` alone, with no tag, stays exempt.
    let r = setup(&[], &["", ""]);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD620") && !has(&out, "SD617"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn finish_names_both_causes_when_sd617_and_sd620_stop_it() {
    let r = Repo::with_config(&config("standard", &reliable(3, "all")));
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", VALVES);
    r.write("src/valves.py", "x = 1\n");
    r.write(
        &format!("{FOLDER}/intent.md"),
        "---\nstatus: accepted\nclass: routine\n---\n# Dose\n\n## Intent\n\nFlush the line.\n",
    );
    r.write(
        &format!("{FOLDER}/plan.md"),
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
    );
    r.write(
        &format!("{FOLDER}/spec.md"),
        &format!("---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- ADD {TAG}: The controller SHALL flush the line.\n- ADD requirements/valves#purge: The controller SHALL purge the line.\n"),
    );
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(
        "tests/test_valves.py",
        "# covers: requirements/valves#flush\ndef test_flushes():\n    assert True\n\n# covers: requirements/valves#purge\ndef test_purges():\n    assert True\n",
    );
    r.commit("test");
    for i in 0..3 {
        let purge: &[(&str, &str, &str)] = if i < 2 {
            &[("tests.test_valves", "test_purges", "")]
        } else {
            &[]
        };
        let mut cases = vec![("tests.test_valves", "test_flushes", SKIPPED)];
        cases.extend_from_slice(purge);
        r.write(&format!("reports/run{i}.xml"), &junit("pytest", &cases));
    }
    stamp(&r);
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.contains("SD617") && out.contains("SD620"), "{out}");
    assert!(err.contains("SD617") && err.contains("SD620"), "{err}");
}

// The test under the tag (design 0.8.1, D82 items 1 to 5)

/// One `strict` check of one tagged test file with one report. The report
/// holds `cases` as (classname, name, child). Returns the exit code and the
/// output.
fn bind_check(path: &str, test: &str, cases: &[(&str, &str, &str)]) -> (i32, String) {
    let r = pr("strict", REPORTS, &[(path, test)]);
    r.write("reports/r.xml", &junit("runner", cases));
    stamp(&r);
    check(&r, &[])
}

/// The tag of the examples, as a line comment of JavaScript and Rust.
const SLASH_TAG: &str = "// covers: requirements/valves#flush\n";

#[test]
fn a_tag_above_an_import_line_binds_no_case_of_another_file() {
    // The defect (E22): the line below the tag is an import with the word
    // `it`, and the only passed case is `Pumps > stops it` of another file.
    let valves = format!(
        "{SLASH_TAG}import {{ describe, it, expect }} from 'vitest'\n\ndescribe('Valves', () => {{\n  it('closes on timeout', () => {{\n    expect(1).toBe(1);\n  }});\n}});\n"
    );
    let (code, out) = bind_check(
        "tests/valves.test.ts",
        &valves,
        &[("tests/pumps.test.ts", "Pumps > stops it", "")],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("stands above no test"), "{out}");
    assert!(found[0].contains("tests/valves.test.ts:1"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_tag_above_a_group_binds_no_test_of_the_group() {
    let text = format!(
        "{SLASH_TAG}describe('Valves', () => {{\n  it('closes on timeout', () => {{\n    expect(1).toBe(1);\n  }});\n}});\n"
    );
    let (code, out) = bind_check(
        "tests/valves.test.ts",
        &text,
        &[("tests/valves.test.ts", "Valves > closes on timeout", "")],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("stands above a group"), "{out}");
    // The fix is the one of SD623.
    assert!(
        found[0].contains("put the tag above each test of the group, or add `case:\"<name>\"`"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_tag_above_a_test_with_a_template_name_binds_no_case() {
    let text = format!(
        "{SLASH_TAG}it.each(rows)('closes %s', (row) => {{\n  expect(row).toBe(1);\n}});\n"
    );
    let (code, out) = bind_check(
        "tests/valves.test.ts",
        &text,
        &[("tests/valves.test.ts", "closes a", "")],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("has a template name"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_case_with_the_group_separator_does_not_match_the_end_of_a_shorter_title() {
    // The case `Valves > never closes` ends with both names. It has a segment
    // of ` > `, so the end after a space does not count, and the tag above
    // `closes` has no case.
    let text = format!(
        "describe('Valves', () => {{\n  {SLASH_TAG}  it('closes', () => {{\n    expect(1).toBe(1);\n  }});\n\n  it('never closes', () => {{\n    expect(1).toBe(1);\n  }});\n}});\n"
    );
    let (code, out) = bind_check(
        "tests/valves.test.ts",
        &text,
        &[("tests/valves.test.ts", "Valves > never closes", "")],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("names the test `closes`"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_tag_in_the_body_of_a_test_stands_above_no_test() {
    let text = "def test_a():\n    # covers: requirements/valves#flush\n    assert True\n\n\ndef test_b():\n    assert True\n";
    let (code, out) = bind_check(
        "tests/test_valves.py",
        text,
        &[
            ("tests.test_valves", "test_a", ""),
            ("tests.test_valves", "test_b", ""),
        ],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("stands above no test"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_tag_above_a_multi_line_decorator_binds_the_test_below_it() {
    // The 0.8.0 block ends at the line `)`, before the definition.
    let text = "# covers: requirements/valves#flush\n@pytest.mark.parametrize(\n    \"a, b\",\n    [(1, 2), (3, 4)],\n)\ndef test_x(a, b):\n    assert a < b\n";
    let case = |child| [("tests.test_valves", "test_x[1-2]", child)];
    let (code, out) = bind_check("tests/test_valves.py", text, &case(""));
    assert!(!has(&out, "SD617"), "{out}");
    assert_eq!(code, 0, "{out}");
    let (code, out) = bind_check("tests/test_valves.py", text, &case(SKIPPED));
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("`test_x[1-2]` was skipped"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_tag_on_the_line_of_the_definition_binds_that_test() {
    // The 0.8.0 block starts at the line below the tag.
    let text = "def test_x():  # covers: requirements/valves#flush\n    assert True\n\n\ndef test_y():\n    assert True\n";
    let case = |child| [("tests.test_valves", "test_x", child)];
    let (code, out) = bind_check("tests/test_valves.py", text, &case(""));
    assert!(!has(&out, "SD617"), "{out}");
    assert_eq!(code, 0, "{out}");
    let (code, out) = bind_check("tests/test_valves.py", text, &case(SKIPPED));
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("`test_x` was skipped"), "{out}");
    assert_eq!(code, 1, "{out}");
}

/// Guard: each layout binds to its case, and a skipped case names itself.
#[test]
fn a_tag_binds_the_test_under_its_attributes_and_annotations() {
    let layouts: [(&str, &str, &str, &str); 5] = [
        // Rust attributes.
        (
            "tests/valves.rs",
            "// covers: requirements/valves#flush\n#[test]\n#[should_panic(expected = \"x\")]\nfn closes() {\n    panic!(\"x\");\n}\n",
            "app::valves",
            "closes",
        ),
        // Java annotations.
        (
            "src/test/java/com/example/ValveTest.java",
            // Changed: `@Tag` takes the place of `@DisplayName`, which makes a
            // bind weak. The case below the table has it.
            "class ValveTest {\n    // covers: requirements/valves#flush\n    @Test\n    @Tag(\"closes\")\n    void flushesFirst() {\n        assertTrue(true);\n    }\n}\n",
            "com.example.ValveTest",
            "flushesFirst",
        ),
        // Kotlin: the annotation and the function on one line.
        (
            "src/test/kotlin/com/example/ValveTest.kt",
            "class ValveTest {\n    // covers: requirements/valves#flush\n    @Test fun closes() {\n        assertTrue(true)\n    }\n}\n",
            "com.example.ValveTest",
            "closes",
        ),
        // C#: the attribute and the method on one line.
        (
            "Valves/Tests/ValveTest.cs",
            "public class ValveTest {\n    // covers: requirements/valves#flush\n    [Fact] public void ClosesOnTimeout() {\n    }\n}\n",
            "Valves.Tests.ValveTest",
            "ClosesOnTimeout",
        ),
        // A Go test with a comment line between the tag and the function.
        (
            "valves/sensor_test.go",
            "package valves\n\n// covers: requirements/valves#flush\n// More text.\nfunc TestTimeout(t *testing.T) {\n}\n",
            "example.org/valves",
            "TestTimeout",
        ),
    ];
    for (path, text, classname, name) in layouts {
        let (code, out) = bind_check(path, text, &[(classname, name, "")]);
        assert!(!has(&out, "SD617"), "{path}: {out}");
        assert_eq!(code, 0, "{path}: {out}");
        let (code, out) = bind_check(path, text, &[(classname, name, SKIPPED)]);
        let found = lines(&out, "SD617");
        assert_eq!(found.len(), 1, "{path}: {out}");
        assert!(found[0].contains("was skipped"), "{path}: {out}");
        assert_eq!(code, 1, "{path}: {out}");
    }
    // A runner can write the display name in place of the method name, so the
    // scanner cannot build the identity: `case:` is the way out.
    let named = "package com.example;\n\nclass ValveTest {\n    // covers: requirements/valves#flush\n    @Test\n    @DisplayName(\"closes\")\n    void flushesFirst() {\n    }\n}\n";
    let (code, out) = bind_check(
        "src/test/java/com/example/ValveTest.java",
        named,
        &[("com.example.ValveTest", "flushesFirst", "")],
    );
    assert!(!has(&out, "SD617"), "{out}");
    assert!(out.contains("(cause `no-identity`)"), "{out}");
    assert!(out.contains("add `case:\"flushesFirst\"`"), "{out}");
    // Changed: no setting removes `no-identity`, so it is a warning in `strict`.
    assert!(out.contains(": warning SD621 "), "{out}");
    assert_eq!(code, 0, "{out}");
}

// The file of a case, the shared cases and the exact `case:` (design 0.8.1, D82
// items 6 to 8)

/// A line-format report: `spec-dna-report 1`, then one line for each case.
fn lines_report(cases: &[(&str, &str, &str)]) -> String {
    let mut out = String::from("spec-dna-report 1\n");
    for (outcome, file, name) in cases {
        out.push_str(&format!("{outcome}\t{file}\t{name}\n"));
    }
    out
}

#[test]
fn a_classname_that_is_the_path_of_another_file_binds_no_case() {
    // The report has the case `Valves > closes` of `tests/b.test.ts`, and no
    // case of `tests/a.test.ts`, which has the tag.
    let tag = format!(
        "describe('Valves', () => {{\n  {SLASH_TAG}  it('closes', () => {{\n    expect(1).toBe(1);\n  }});\n}});\n"
    );
    let plain =
        "describe('Valves', () => {\n  it('closes', () => {\n    expect(1).toBe(1);\n  });\n});\n";
    let r = pr(
        "strict",
        REPORTS,
        &[("tests/a.test.ts", &tag), ("tests/b.test.ts", plain)],
    );
    r.write(
        "reports/r.xml",
        &junit("vitest", &[("tests/b.test.ts", "Valves > closes", "")]),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("names the test `closes` of the tag at tests/a.test.ts:2"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_passed_case_of_no_file_does_not_hide_a_skipped_case_of_the_file() {
    // Changed: the drop of the cases that fit by name only went. The line of
    // the line format stays as a weak link, and the worst case decides.
    let tag = "# covers: requirements/valves#flush\ndef test_init():\n    assert True\n";
    let r = pr("strict", REPORTS, &[("tests/test_a.py", tag)]);
    r.write(
        "reports/junit.xml",
        &junit("pytest", &[("tests.test_a", "test_init", SKIPPED)]),
    );
    r.write(
        "reports/lines.txt",
        &lines_report(&[("pass", "-", "test_init")]),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(has(&out, "SD621"), "{out}");
    assert!(found[0].contains("`test_init` was skipped"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_test_of_the_same_name_in_another_class_does_not_share_the_tag() {
    // `test_init` is in 2 classes. The tag is above the first, whose case was
    // skipped. The case of the second passed.
    let text = "class TestA:\n    # covers: requirements/valves#flush\n    def test_init(self):\n        assert True\n\n\nclass TestB:\n    def test_init(self):\n        assert True\n";
    let run = |a: &str, b: &str| {
        bind_check(
            "tests/test_valves.py",
            text,
            &[
                ("tests.test_valves.TestA", "test_init", a),
                ("tests.test_valves.TestB", "test_init", b),
            ],
        )
    };
    // Changed: the class chain is a full field, so the reason is the skip of
    // the one case, not a shared set.
    let (code, out) = run(SKIPPED, "");
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("`test_init` was skipped"), "{out}");
    assert!(!found[0].contains("share their cases"), "{out}");
    assert_eq!(code, 1, "{out}");
    // A failed case of the other class does not touch the tag.
    let (code, out) = run("", FAILED);
    assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn jest_twins_in_2_files_share_their_cases() {
    // 2 files have the same titles. The default of jest-junit writes no file,
    // so the 2 cases fit both files by their name only.
    let text = format!(
        "describe('Valves', () => {{\n  {SLASH_TAG}  it('closes', () => {{\n    expect(1).toBe(1);\n  }});\n}});\n"
    );
    let twin =
        "describe('Valves', () => {\n  it('closes', () => {\n    expect(1).toBe(1);\n  });\n});\n";
    let r = pr(
        "standard",
        REPORTS,
        &[("tests/a.test.js", &text), ("tests/b.test.js", twin)],
    );
    r.write(
        "reports/r.xml",
        &junit(
            "jest",
            &[
                ("Valves closes", "Valves closes", SKIPPED),
                ("Valves closes", "Valves closes", ""),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("the tests of the name `closes` in tests/a.test.js share their cases"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
}

#[test]
fn case_is_exact_and_the_message_names_the_case_that_ends_with_the_value() {
    let text = "# covers: requirements/valves#flush case:closes\nVALUE = 1\n";
    let (code, out) = bind_check(
        "tests/test_valves.py",
        text,
        &[("tests.test_valves", "Valves closes", "")],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("`closes`"), "{out}");
    assert!(found[0].contains("`Valves closes`"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn case_binds_a_name_with_a_slash_a_space_and_a_hash() {
    // Guard: the explicit name binds, and the `#` of a data set is no id.
    let go = "package valves\n\n// covers: requirements/valves#flush case:\"TestTimeout/no_reply\"\nVALUE = 1\n";
    let (code, out) = bind_check(
        "valves/sensor_test.go",
        go,
        &[("example.org/valves", "TestTimeout/no_reply", "")],
    );
    assert!(!has(&out, "SD617") && !has(&out, "SD105"), "{out}");
    assert_eq!(code, 0, "{out}");
    // Changed: the file has its namespace and its class. A `case:` is silent
    // only when a full field ties the case to the file.
    let php = "<?php\nnamespace Tests;\n\nclass ValveTest {\n    // covers: requirements/valves#flush case:\"testOne with data set #0\"\n}\n";
    let (code, out) = bind_check(
        "tests/ValveTest.php",
        php,
        &[("Tests.ValveTest", "testOne with data set #0", "")],
    );
    assert!(!has(&out, "SD617") && !has(&out, "SD105"), "{out}");
    assert_eq!(code, 0, "{out}");
}

// A test file outside the code tree (design 0.8.1, D85)

/// `check --reports` in the working tree, which reads the files that git does
/// not track. A check with `--base` reads the tracked files only.
fn check_tree(r: &Repo, extra: &[&str]) -> (i32, String) {
    let mut args = vec!["check", "--reports"];
    args.extend(extra);
    let (code, out, err) = r.run(&args);
    (code, format!("{out}{err}"))
}

/// A pull request with a new test file that git does not track, its passed
/// case and a stamp.
fn untracked_new_file() -> Repo {
    let r = pr("strict", REPORTS, &[]);
    r.write(
        "tests/test_new.py",
        "# covers: requirements/valves#flush\ndef test_new():\n    assert True\n",
    );
    r.write(
        "reports/junit.xml",
        &junit("pytest", &[("tests.test_new", "test_new", "")]),
    );
    stamp(&r);
    r
}

#[test]
fn a_tag_in_an_untracked_test_file_gives_sd617_with_the_reason_outside_tree() {
    let r = untracked_new_file();
    let (code, out) = check_tree(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0]
            .contains("the tag at tests/test_new.py:1 is in a file that is not in the code tree"),
        "{out}"
    );
    assert!(found[0].contains("`git add` the file"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn an_edit_of_the_untracked_file_after_the_stamp_still_gives_sd617() {
    // Issue 113: the edit left the report fresh, and the requirement stayed
    // proven by a test that no longer had its form.
    let r = untracked_new_file();
    r.write(
        "tests/test_new.py",
        "# covers: requirements/valves#flush\ndef test_new():\n    assert False\n",
    );
    let (code, out) = check_tree(&r, &[]);
    assert_eq!(lines(&out, "SD617").len(), 1, "{out}");
    assert!(out.contains("not in the code tree"), "{out}");
    assert!(!has(&out, "SD614"), "{out}");
    assert_eq!(code, 1, "{out}");
    // `--all` reports the state of the requirement.
    let (_, out) = check_tree(&r, &["--all"]);
    assert_eq!(lines(&out, "SD616").len(), 1, "{out}");
}

#[test]
fn a_new_report_and_a_stamp_after_git_add_prove_the_requirement() {
    // Guard: the file is in the index, so it is in the code tree.
    let r = untracked_new_file();
    r.git(&["add", "tests/test_new.py"]);
    stamp(&r);
    let (code, out) = check_tree(&r, &[]);
    assert!(!has(&out, "SD617"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_tracked_test_file_that_tree_exclude_matches_gives_sd617_outside_tree() {
    let evidence = format!("{REPORTS}tree-exclude = [\"tests/test_valves.py\", \"**/*.md\"]\n");
    let r = pr("strict", &evidence, &[("tests/test_valves.py", PY_TEST)]);
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", "")],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("not in the code tree"), "{out}");
    assert!(found[0].contains("tree-exclude"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn an_untracked_twin_keeps_its_own_file_and_does_not_prove_a_tracked_tag() {
    // Guard: the tag is in the tracked `test_a.py` (skipped). The untracked
    // `test_b.py` has the same test name, and its case passed. Its
    // `classname` names its own file, so the case does not fit `test_a.py`.
    let tag = "# covers: requirements/valves#flush\ndef test_init():\n    assert True\n";
    let r = pr("strict", REPORTS, &[("tests/test_a.py", tag)]);
    r.write("tests/test_b.py", "def test_init():\n    assert True\n");
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[
                ("tests.test_a", "test_init", SKIPPED),
                ("tests.test_b", "test_init", ""),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check_tree(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("`test_init` was skipped"), "{out}");
    assert_eq!(code, 1, "{out}");
}

// The hook that runs the tests (design 0.8.1, D89)

#[test]
fn a_report_written_again_after_the_stamp_gives_the_hook_text() {
    let r = pytest_pr("strict", "");
    let (code, out) = check(&r, &[]);
    assert_eq!(code, 0, "{out}");
    // A commit hook runs the tests again: new bytes, no stamp.
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", "")],
        )
        .replace("time=\"0.1\"", "time=\"0.2\""),
    );
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD614");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("the bytes of the report `reports/junit.xml` changed after its stamp"),
        "{out}"
    );
    assert!(
        found[0].contains("a commit hook or a second test run"),
        "{out}"
    );
    assert!(found[0].contains("one hook entry"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn the_setup_of_the_hook_keeps_the_stamp_fresh() {
    // The entry of the setup: the test command, then the stamp, in one
    // `sh -c`. The stub test command writes new bytes at each run.
    let r = pr("strict", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
    let entry = format!(
        "mkdir -p reports && printf '<testsuites><testsuite name=\"s\" tests=\"1\" time=\"%s\"><testcase classname=\"tests.test_valves\" name=\"test_closes_on_timeout\" time=\"0.01\"/></testsuite></testsuites>' \"$$\" > reports/junit.xml && \"{BIN}\" evidence stamp"
    );
    let mut seen = Vec::new();
    for _ in 0..2 {
        let status = std::process::Command::new("sh")
            .arg("-c")
            .arg(&entry)
            .current_dir(&r.dir)
            .output()
            .unwrap();
        assert!(status.status.success(), "{status:?}");
        seen.push(r.read("reports/junit.xml"));
        let (code, out) = check(&r, &[]);
        assert!(!has(&out, "SD614"), "{out}");
        assert_eq!(code, 0, "{out}");
    }
    // The 2 runs wrote different bytes.
    assert_ne!(seen[0], seen[1]);
}

// A bind by name: SD621 (design 0.8.1, D82 items 6 and 9)

/// The lines of a state code: they say that the requirement "is active". The
/// check of a change gives its own lines of the same code.
fn state_lines<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    lines(out, code)
        .into_iter()
        .filter(|l| l.contains("` is active, and "))
        .collect()
}

/// The report of jest-junit with its defaults: the `classname` and the `name`
/// are the same title, and the case has no `file`.
const JEST_DEFAULTS: [(&str, &str, &str); 1] =
    [("Valves closes on timeout", "Valves closes on timeout", "")];

#[test]
fn jest_junit_with_its_defaults_binds_by_name_and_gives_sd621() {
    for (profile, severity, code) in [("standard", "warning", 0), ("strict", "error", 1)] {
        let r = pr(profile, REPORTS, &[("tests/valves.test.js", JS_TEST)]);
        r.write("reports/r.xml", &junit("jest", &JEST_DEFAULTS));
        stamp(&r);
        // The bind counts: the requirement is proven.
        let (_, out) = check(&r, &[]);
        assert!(!has(&out, "SD617"), "{profile}: {out}");
        // SD621 is a state code, so `--all` shows it.
        let (exit, out) = check(&r, &["--all"]);
        let found = state_lines(&out, "SD621");
        assert_eq!(found.len(), 1, "{profile}: {out}");
        assert!(found[0].contains(&format!(": {severity} SD621 ")), "{out}");
        assert!(
            found[0].contains(
                "the tag at tests/valves.test.js:2 binds the case `Valves closes on timeout`"
            ),
            "{out}"
        );
        assert!(found[0].contains("the test `closes on timeout`"), "{out}");
        // Changed: the cause `by-name` names the runner config and never
        // `case:`, which does not end this SD621.
        assert!(found[0].contains("(cause `by-name`)"), "{out}");
        assert!(!found[0].contains("add `case:"), "{out}");
        assert!(found[0].contains("addFileAttribute: \"true\""), "{out}");
        assert_eq!(exit, code, "{profile}: {out}");
        assert!(!has(&out, "SD616") && !has(&out, "SD617"), "{out}");
    }
    // `lite` turns the report codes off.
    let r = pr(
        "lite",
        "reports = [\"reports/*\"]\n",
        &[("tests/valves.test.js", JS_TEST)],
    );
    r.write("reports/r.xml", &junit("jest", &JEST_DEFAULTS));
    stamp(&r);
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD621"), "{out}");
}

#[test]
fn the_report_of_jest_junit_with_the_file_gives_no_sd621() {
    let r = pr("strict", REPORTS, &[("tests/valves.test.js", JS_TEST)]);
    r.write(
        "reports/r.xml",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites><testsuite name=\"Valves\" tests=\"1\"><testcase classname=\"Valves closes on timeout\" name=\"Valves closes on timeout\" file=\"tests/valves.test.js\"/></testsuite></testsuites>",
    );
    stamp(&r);
    let (code, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD621") && !has(&out, "SD617"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn case_with_jest_junit_defaults_gives_sd621_also_for_one_case() {
    // Changed: jest-junit defaults hold no full field of the tag file, so the
    // case of the tag can be absent and another one can take its place.
    let test =
        "// covers: requirements/valves#flush case:\"Valves closes on timeout\"\nVALUE = 1\n";
    let two = [JEST_DEFAULTS[0], JEST_DEFAULTS[0]];
    for cases in [&JEST_DEFAULTS[..], &two[..]] {
        let r = pr("strict", REPORTS, &[("tests/valves.test.js", test)]);
        r.write("reports/r.xml", &junit("jest", cases));
        stamp(&r);
        let (code, out) = check(&r, &["--all"]);
        assert!(!has(&out, "SD617"), "{out}");
        let found = state_lines(&out, "SD621");
        assert_eq!(found.len(), 1, "{out}");
        // The tag has `case:` already, so the message does not tell the author
        // to add it.
        assert!(
            found[0].contains("names the case `Valves closes on timeout`"),
            "{out}"
        );
        assert!(found[0].contains("(cause `by-name`)"), "{out}");
        assert!(!found[0].contains("add `case:"), "{out}");
        assert_eq!(code, 1, "{out}");
    }
}

#[test]
fn a_bind_by_name_of_a_requirement_of_the_change_gives_sd621_where_sd617_runs() {
    // The diff deletes the folder of the change `dose`, which adds `flush`.
    for (profile, severity, code) in [("standard", "warning", 0), ("strict", "error", 1)] {
        let r = pr(profile, REPORTS, &[("tests/valves.test.js", JS_TEST)]);
        r.write("reports/r.xml", &junit("jest", &JEST_DEFAULTS));
        stamp(&r);
        let (exit, out) = check(&r, &[]);
        let found = lines(&out, "SD621");
        assert_eq!(found.len(), 1, "{profile}: {out}");
        assert!(found[0].contains(&format!(": {severity} SD621 ")), "{out}");
        assert!(found[0].contains("the change `dose`"), "{out}");
        assert!(found[0].contains("`requirements/valves#flush`"), "{out}");
        assert_eq!(exit, code, "{profile}: {out}");
        assert!(!has(&out, "SD617"), "{out}");
    }
}

#[test]
fn a_bind_by_name_of_a_requirement_that_no_change_touches_shows_only_with_all() {
    // `close` has a tag in a Jest file (by name), and `flush`, the requirement
    // of the change, has an exact tag.
    let close = "describe('Valves', () => {\n  // covers: requirements/valves#close\n  it('closes on timeout', () => {\n    expect(1).toBe(1);\n  });\n});\n";
    let r = pr(
        "strict",
        REPORTS,
        &[
            ("tests/valves.test.js", close),
            ("tests/test_valves.py", PY_TEST),
        ],
    );
    r.write(
        "reports/r.xml",
        &junit(
            "mixed",
            &[
                ("Valves closes on timeout", "Valves closes on timeout", ""),
                ("tests.test_valves", "test_closes_on_timeout", ""),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
    let (code, out) = check(&r, &["--all"]);
    let found = lines(&out, "SD621");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("`requirements/valves#close`"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn finish_stops_on_sd621_in_strict_and_goes_on_in_standard() {
    // Changed: in `strict`, SD621 stops `finish` only where a setting of the
    // runner removes the weak link (design 0.8.1, part B, section 4). So the
    // stop uses the defaults of jest-junit, and a line of the line format with
    // no path, which no setting fixes, does not stop.
    let setup = |profile: &str, test: (&str, &str), report: &str| {
        let r = Repo::with_config(&config(profile, REPORTS));
        r.write(".gitignore", "reports/\n");
        r.write("docs/requirements/valves.md", VALVES);
        r.write("src/valves.py", "x = 1\n");
        r.write(
            &format!("{FOLDER}/intent.md"),
            "---\nstatus: accepted\nclass: higher-risk\n---\n# Dose\n\n## Intent\n\nFlush the line.\n",
        );
        r.write(
            &format!("{FOLDER}/plan.md"),
            "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
        );
        r.write(
            &format!("{FOLDER}/spec.md"),
            &format!("---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- ADD {TAG}: The controller SHALL flush the line.\n"),
        );
        r.commit_base_of_0_7_1("base");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "feature"]);
        r.write(test.0, test.1);
        r.commit("test");
        r.write("reports/junit.xml", report);
        stamp(&r);
        r
    };
    let jest = ("tests/valves.test.js", JS_TEST);
    let jest_report = junit("jest", &JEST_DEFAULTS);
    let line = ("tests/test_valves.py", PY_TEST);
    let line_report = "spec-dna-report 1\npass\t-\ttest_closes_on_timeout\n";
    let r = setup("strict", jest, &jest_report);
    let (code, out, err) = r.run(&["finish", "dose"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("step 5"), "{err}");
    // Step 5.4 names the cause, as it does for SD617 and SD620.
    assert!(err.contains("SD621"), "{err}");
    assert!(err.contains("a tag with a weak bind"), "{err}");
    assert!(out.contains("SD621"), "{out}");
    assert!(out.contains("(cause `by-name`)"), "{out}");
    assert!(r.dir.join(FOLDER).exists());
    // In `standard` SD621 is a warning, and it never stops `finish`. Nor does
    // the weak bind of the line format in `strict`.
    for (profile, test, report) in [
        ("standard", jest, jest_report.as_str()),
        ("strict", line, line_report),
    ] {
        let r = setup(profile, test, report);
        let (code, out, err) = r.run(&["finish", "dose"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        assert!(!r.dir.join(FOLDER).exists());
    }
}

// Regressions against 0.8.0 that the review found

#[test]
fn a_kotlin_test_name_with_spaces_binds_the_case_of_the_report() {
    let text = "class ValveTest {\n    // covers: requirements/valves#flush\n    @Test fun `closes on timeout`() {\n    }\n}\n";
    let path = "src/test/kotlin/com/example/ValveTest.kt";
    for name in ["closes on timeout()", "closes on timeout"] {
        let (code, out) = bind_check(path, text, &[("com.example.ValveTest", name, "")]);
        assert!(!has(&out, "SD617"), "{name}: {out}");
        assert_eq!(code, 0, "{name}: {out}");
        let (code, out) = bind_check(path, text, &[("com.example.ValveTest", name, SKIPPED)]);
        let found = lines(&out, "SD617");
        assert_eq!(found.len(), 1, "{name}: {out}");
        assert!(found[0].contains("was skipped"), "{name}: {out}");
        assert_eq!(code, 1, "{name}: {out}");
    }
}

#[test]
fn a_go_method_of_a_testify_suite_binds_the_case_of_its_suite_function() {
    let text = "package valves\n\ntype ValveSuite struct{ suite.Suite }\n\nfunc TestValveSuite(t *testing.T) {\n\tsuite.Run(t, new(ValveSuite))\n}\n\n// covers: requirements/valves#flush\nfunc (s *ValveSuite) TestCloses() {\n}\n\nfunc (s *ValveSuite) TestOther() {\n}\n";
    let path = "valves/suite_test.go";
    let pkg = "example.org/app/valves";
    let report = |closes: &'static str| {
        [
            (pkg, "TestValveSuite", ""),
            (pkg, "TestValveSuite/TestCloses", closes),
            (pkg, "TestValveSuite/TestOther", ""),
        ]
    };
    let (code, out) = bind_check(path, text, &report(""));
    assert!(!has(&out, "SD617"), "{out}");
    assert_eq!(code, 0, "{out}");
    let (code, out) = bind_check(path, text, &report(SKIPPED));
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("`TestValveSuite/TestCloses` was skipped"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
    // A case of the suite function alone, or of another method, binds nothing.
    let (code, out) = bind_check(
        path,
        text,
        &[
            (pkg, "TestValveSuite", ""),
            (pkg, "TestValveSuite/TestOther", ""),
        ],
    );
    assert!(has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
    // A case of a suite in another package does not fit the file.
    let (code, out) = bind_check(
        path,
        text,
        &[
            ("example.org/app/pumps", "TestValveSuite/TestCloses", ""),
            (pkg, "TestValveSuite/TestCloses", SKIPPED),
        ],
    );
    assert!(has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_byte_order_mark_before_the_tag_of_line_1_does_not_hide_the_test() {
    let text = "\u{feff}# covers: requirements/valves#flush\ndef test_closes_on_timeout():\n    assert True\n";
    let (code, out) = bind_check(
        "tests/test_valves.py",
        text,
        &[("tests.test_valves", "test_closes_on_timeout", SKIPPED)],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("was skipped"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_broken_quote_in_case_binds_no_case_and_never_the_test_under_the_tag() {
    // The test under the tag passed. The tag has a `"` inside its name, or a
    // quote that is not closed, so it must not bind that test.
    for tag in [
        "# covers: requirements/valves#flush case:\"say \"hi\" now\"",
        "# covers: requirements/valves#flush case:\"test_closes_on_timeout",
    ] {
        let text = format!("{tag}\ndef test_closes_on_timeout():\n    assert True\n");
        let (code, out) = bind_check(
            "tests/test_valves.py",
            &text,
            &[("tests.test_valves", "test_closes_on_timeout", "")],
        );
        let found = lines(&out, "SD617");
        assert_eq!(found.len(), 1, "{tag}: {out}");
        assert!(
            found[0].contains("`case:` of the tag at tests/test_valves.py:1 is not valid"),
            "{tag}: {out}"
        );
        assert!(found[0].contains("no `\"` inside the name"), "{tag}: {out}");
        assert_eq!(code, 1, "{tag}: {out}");
    }
}

/// Note 3: with 2 `case:` words, the tag binds no case, and the message says
/// that one tag takes one `case:`.
#[test]
fn a_second_case_of_a_tag_binds_no_case() {
    let text = "# covers: requirements/valves#flush case:test_closes_on_timeout case:test_other\ndef test_closes_on_timeout():\n    assert True\n";
    let (code, out) = bind_check(
        "tests/test_valves.py",
        text,
        &[("tests.test_valves", "test_closes_on_timeout", "")],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains(
            "the `case:` of the tag at tests/test_valves.py:1 is not valid: write one `case:\"<name>\"` in the tag, with the whole name of a case between 2 double quotes and no `\"` inside the name"
        ),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
}

// The review of 0.8.1: false proofs of the new rule

#[test]
fn a_testify_method_binds_only_the_cases_of_the_suite_function_that_runs_its_type() {
    // The tag is above `ValveSuite.TestCloses`. `BSuite` has a method of the
    // same name in another file of the package.
    let a = "package valves\n\nfunc TestValveSuite(t *testing.T) {\n\tsuite.Run(t, new(ValveSuite))\n}\n\n// covers: requirements/valves#flush\nfunc (s *ValveSuite) TestCloses() {\n}\n";
    let b = "package valves\n\nfunc TestBSuite(t *testing.T) {\n\tsuite.Run(t, &BSuite{})\n}\n\nfunc (s *BSuite) TestCloses() {\n}\n";
    let pkg = "example.org/app/valves";
    let r = pr(
        "strict",
        REPORTS,
        &[("valves/suite_test.go", a), ("valves/b_test.go", b)],
    );
    r.write(
        "reports/r.xml",
        &junit(
            "go",
            &[
                (pkg, "TestValveSuite/TestCloses", SKIPPED),
                (pkg, "TestBSuite/TestCloses", ""),
            ],
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("`TestValveSuite/TestCloses` was skipped"),
        "{out}"
    );
    assert_eq!(code, 1, "{out}");
    // With no case of the suite of the tag, nothing binds.
    let r = pr(
        "strict",
        REPORTS,
        &[("valves/suite_test.go", a), ("valves/b_test.go", b)],
    );
    r.write(
        "reports/r.xml",
        &junit("go", &[(pkg, "TestBSuite/TestCloses", "")]),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
    // A suite method binds no top-level test of the same name.
    let (code, out) = bind_check("valves/suite_test.go", a, &[(pkg, "TestCloses", "")]);
    assert!(has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
    // No suite function runs the type: the tag fails closed.
    let lone = "package valves\n\n// covers: requirements/valves#flush\nfunc (s *ValveSuite) TestCloses() {\n}\n";
    let (code, out) = bind_check(
        "valves/suite_test.go",
        lone,
        &[(pkg, "TestValveSuite/TestCloses", "")],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("names the test `TestCloses`"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_javascript_name_binds_the_exact_case_and_not_the_cases_of_a_table() {
    let text = "describe('Valves', () => {\n  // covers: requirements/valves#flush\n  it('flushes', () => {\n  });\n\n  it.each(['slow', 'fast'])('flushes (%s)', (m) => {\n  });\n});\n";
    let cl = "tests/valves.test.js";
    let (code, out) = bind_check(
        "tests/valves.test.js",
        text,
        &[
            (cl, "Valves > flushes", SKIPPED),
            (cl, "Valves > flushes (slow)", ""),
            (cl, "Valves > flushes (fast)", ""),
        ],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains("`Valves > flushes` was skipped"), "{out}");
    assert_eq!(code, 1, "{out}");
    // With no case of the test, the cases of the table prove nothing.
    let (code, out) = bind_check(
        "tests/valves.test.js",
        text,
        &[
            (cl, "Valves > flushes (slow)", ""),
            (cl, "Valves > flushes (fast)", ""),
        ],
    );
    assert!(has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_kotlin_name_in_backticks_binds_a_parameterized_case() {
    let text = "class ValveTest {\n    // covers: requirements/valves#flush\n    @Test fun `closes`(n: Int) {\n    }\n}\n";
    let (code, out) = bind_check(
        "src/test/kotlin/com/example/ValveTest.kt",
        text,
        &[("com.example.ValveTest", "closes(int) [1] 3", "")],
    );
    assert!(!has(&out, "SD617"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_case_with_a_space_after_the_colon_or_a_stray_quote_is_not_valid() {
    for tag in [
        "# covers: requirements/valves#flush case:",
        "# covers: requirements/valves#flush case: \"test_closes_on_timeout\"",
        "# covers: requirements/valves#flush case:\"test_closes_on_timeout\"-x\"",
        "# covers: requirements/valves#flush case:\"test_closes_on_timeout\" x\"",
    ] {
        let text = format!("{tag}\ndef test_closes_on_timeout():\n    assert True\n");
        let (code, out) = bind_check(
            "tests/test_valves.py",
            &text,
            &[("tests.test_valves", "test_closes_on_timeout", "")],
        );
        let found = lines(&out, "SD617");
        assert_eq!(found.len(), 1, "{tag}: {out}");
        assert!(found[0].contains("is not valid"), "{tag}: {out}");
        assert_eq!(code, 1, "{tag}: {out}");
    }
}

// The name of a case is a whole segment: the review of the acceptor

/// The check of a pull request with the test files `files` and the cases of one
/// report. Returns the exit code and the output.
fn bind_files(files: &[(&str, &str)], cases: &[(&str, &str, &str)]) -> (i32, String) {
    let r = pr("strict", REPORTS, files);
    r.write("reports/r.xml", &junit("runner", cases));
    stamp(&r);
    check(&r, &[])
}

#[test]
fn a_template_of_the_file_takes_part_in_the_worst_case_of_the_test() {
    let cl = "tests/valves.test.js";
    // The tag is above a skipped test. The template `%s opens` is a test of
    // the file, and its case ends with the word `opens`: it is a case of the set.
    for template in [
        "  it.each(['fast'])('%s opens', (x) => {\n  });\n",
        "  test.each`\n    a\n    ${1}\n  `('$a opens', (x) => {\n  });\n",
        "  it(`${speed} opens`, () => {\n  });\n",
    ] {
        let text = format!(
            "describe('Valves', () => {{\n  // covers: requirements/valves#flush\n  it.skip('opens', () => {{\n  }});\n\n{template}}});\n"
        );
        let report = [(cl, "Valves opens", SKIPPED), (cl, "Valves fast opens", "")];
        assert!(
            unproven("tests/valves.test.js", &text, &report),
            "{template}"
        );
        // A case that a runner separates with ` > ` never binds by its last word.
        let report = [(cl, "Valves > fast opens", "")];
        assert!(
            unproven("tests/valves.test.js", &text, &report),
            "{template}"
        );
        // Changed: the report has no case of the skipped test, and a case with
        // another full title is another test, so the tag has no case.
        let report = [(cl, "Valves fast opens", "")];
        let (code, out) = bind_check("tests/valves.test.js", &text, &report);
        let found = lines(&out, "SD617");
        assert_eq!(found.len(), 1, "{template}: {out}");
        assert!(
            found[0].contains("names the test `opens`"),
            "{template}: {out}"
        );
        assert!(!has(&out, "SD621"), "{template}: {out}");
        assert_eq!(code, 1, "{template}: {out}");
    }
    let text = "describe('Valves', () => {\n  // covers: requirements/valves#flush\n  it('opens', () => {\n  });\n});\n";
    let report = [(cl, "Valves > fast opens", "")];
    assert!(unproven("tests/valves.test.js", text, &report));
}

#[test]
fn a_shared_example_of_rspec_is_another_example() {
    let text = "describe Valve do\n  it_behaves_like 'closable'\n\n  # covers: requirements/valves#flush\n  it 'closes' do\n  end\nend\n";
    let run = |cases: &str| {
        let r = pr("strict", REPORTS, &[("spec/valve_spec.rb", text)]);
        let n = cases.matches("<testcase ").count();
        r.write(
            "reports/r.xml",
            &format!(
                "<?xml version=\"1.0\"?><testsuite name=\"rspec\" tests=\"{n}\">{cases}</testsuite>"
            ),
        );
        stamp(&r);
        check(&r, &[])
    };
    let case = |name: &str, child: &str| {
        format!(
            "<testcase classname=\"spec.valve_spec\" name=\"{name}\" file=\"./spec/valve_spec.rb\">{child}</testcase>"
        )
    };
    // Changed: the full title of the shared example is another name, so it is
    // another example: it does not touch the tag, and it cannot prove it.
    for child in [FAILED, ""] {
        let (code, out) = run(&format!(
            "{}{}",
            case("Valve closes", ""),
            case("Valve behaves like closable closes", child)
        ));
        assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
        assert_eq!(code, 0, "{out}");
    }
    let (code, out) = run(&case("Valve behaves like closable closes", ""));
    assert_eq!(lines(&out, "SD617").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
    // A tag inside `shared_examples`: the scanner cannot build the full title
    // of the cases that include it, so the bind is weak.
    let inside = "shared_examples 'closable' do\n  # covers: requirements/valves#flush\n  it 'closes' do\n  end\nend\n";
    let r = pr("strict", REPORTS, &[("spec/valve_spec.rb", inside)]);
    r.write(
        "reports/r.xml",
        &format!(
            "<?xml version=\"1.0\"?><testsuite name=\"rspec\" tests=\"1\">{}</testsuite>",
            case("Valve behaves like closable closes", "")
        ),
    );
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD617"), "{out}");
    assert!(out.contains("(cause `no-identity`)"), "{out}");
    // Changed: no setting removes `no-identity`, so it is a warning in `strict`.
    assert!(out.contains(": warning SD621 "), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_display_name_of_another_test_binds_nothing() {
    // xUnit: the test under the tag is skipped, and the report has the case of
    // another test that starts with its name.
    let cs = "public class ValveTest {\n    // covers: requirements/valves#flush\n    [Fact(Skip = \"later\")] public void Closes() {\n    }\n\n    [Fact(DisplayName = \"Closes when cold\")] public void Other() {\n    }\n}\n";
    let (code, out) = bind_check(
        "Valves/Tests/ValveTest.cs",
        cs,
        &[("Valves.Tests.ValveTest", "Closes when cold", "")],
    );
    assert_eq!(lines(&out, "SD617").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
    // JUnit 5 with a display name.
    let java = "class ValveTest {\n    // covers: requirements/valves#flush\n    @Test\n    @Disabled\n    void closes() {\n    }\n\n    @Test\n    @DisplayName(\"closes when cold\")\n    void other() {\n    }\n}\n";
    let (code, out) = bind_check(
        "src/test/java/com/example/ValveTest.java",
        java,
        &[("com.example.ValveTest", "closes when cold", "")],
    );
    assert_eq!(lines(&out, "SD617").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
    // A parameter tail that starts right after the name still binds.
    let (code, out) = bind_check(
        "src/test/java/com/example/ValveTest.java",
        java,
        &[("com.example.ValveTest", "closes(int) [1] 3", "")],
    );
    assert!(!has(&out, "SD617"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_classname_fits_a_test_file_only_by_its_whole_dotted_path() {
    // The case of `tests/test_close.py` must not fit `app/tests.py` (a Django
    // layout), because the part before the last dot of its `classname` is
    // `tests`.
    let tag = "# covers: requirements/valves#flush\ndef test_close():\n    assert True\n";
    let plain = "def test_close():\n    assert True\n";
    let (code, out) = bind_files(
        &[("app/tests/tests.py", tag), ("tests/test_close.py", plain)],
        &[("tests.test_close", "test_close", "")],
    );
    assert_eq!(lines(&out, "SD617").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
    // A test in a class has the class after the module, and it still fits.
    let class = "class TestValves:\n    # covers: requirements/valves#flush\n    def test_close(self):\n        assert True\n";
    let (code, out) = bind_files(
        &[("tests/test_valves.py", class)],
        &[("tests.test_valves.TestValves", "test_close", "")],
    );
    assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_nextest_unit_test_of_the_library_does_not_prove_a_test_of_a_binary_with_its_name() {
    // `app` is the binary id of the unit tests of the library. The file
    // `tests/app.rs` is the binary `app::app`.
    let rs = "// covers: requirements/valves#flush\n#[test]\n#[ignore]\nfn closes() {\n}\n";
    let (code, out) = bind_files(
        &[("tests/app.rs", rs)],
        &[("app", "valves::tests::closes", "")],
    );
    assert_eq!(lines(&out, "SD617").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
    // The binary id of the file still binds, and it gives no SD621.
    let (code, out) = bind_files(&[("tests/app.rs", rs)], &[("app::app", "closes", "")]);
    assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_function_that_runs_2_suites_with_one_method_name_binds_no_case() {
    let text = "package valves\n\nfunc TestAll(t *testing.T) {\n\tsuite.Run(t, new(BSuite))\n\tsuite.Run(t, &ASuite{})\n}\n\nfunc (s *BSuite) TestOpen() {\n}\n\n// covers: requirements/valves#flush\nfunc (s *ASuite) TestOpen() {\n}\n";
    let pkg = "example.org/app/valves";
    // Go names the second subtest of one name with `#01`.
    let (code, out) = bind_check(
        "valves/suite_test.go",
        text,
        &[
            (pkg, "TestAll", ""),
            (pkg, "TestAll/TestOpen", ""),
            (pkg, "TestAll/TestOpen#01", SKIPPED),
        ],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
    // A method that no other suite of the function has still binds.
    let only = text.replace("func (s *BSuite) TestOpen()", "func (s *BSuite) TestShut()");
    let (code, out) = bind_check(
        "valves/suite_test.go",
        &only,
        &[(pkg, "TestAll/TestOpen", "")],
    );
    assert!(!has(&out, "SD617"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_kotlin_name_in_backticks_with_parentheses_or_brackets_binds_whole() {
    let path = "src/test/kotlin/com/example/ValveTest.kt";
    let cl = "com.example.ValveTest";
    for name in ["stops (fast)", "stops [fast]"] {
        let text = format!(
            "class ValveTest {{\n    // covers: requirements/valves#flush\n    @Test fun `{name}`() {{\n    }}\n}}\n"
        );
        for case in [
            name.to_string(),
            format!("{name}()"),
            format!("{name}(int) [1] 3"),
        ] {
            let (code, out) = bind_check(path, &text, &[(cl, &case, "")]);
            assert!(!has(&out, "SD617"), "{case}: {out}");
            assert_eq!(code, 0, "{case}: {out}");
            let (code, out) = bind_check(path, &text, &[(cl, &case, SKIPPED)]);
            assert_eq!(lines(&out, "SD617").len(), 1, "{case}: {out}");
            assert_eq!(code, 1, "{case}: {out}");
        }
        // A case that has only the first word of the name binds nothing.
        let (code, out) = bind_check(path, &text, &[(cl, "stops()", "")]);
        assert!(has(&out, "SD617"), "{out}");
        assert_eq!(code, 1, "{out}");
    }
}

// Never hide: the worst of all cases that fit the name (the third checker pass)

/// The check of one tagged file with the cases of one report: true when the
/// tag is unproven (SD617) and the exit code is 1.
fn unproven(path: &str, test: &str, cases: &[(&str, &str, &str)]) -> bool {
    let (code, out) = bind_check(path, test, cases);
    let found = lines(&out, "SD617");
    assert!(found.len() <= 1, "{out}");
    !found.is_empty() && code == 1
}

/// The reverse: no SD617. More than one case fits the tag, so SD621 can be
/// the only error (`strict`).
fn proven(path: &str, test: &str, cases: &[(&str, &str, &str)]) -> bool {
    let (code, out) = bind_check(path, test, cases);
    !has(&out, "SD617") && (code == 0 || has(&out, "SD621"))
}

#[test]
fn an_rspec_twin_with_the_name_inside_its_own_name_never_hides_the_failed_test() {
    let cl = "spec.valve_spec";
    let text = "describe Valve do\n  # covers: requirements/valves#flush\n  it 'flushes' do\n  end\n\n  it 'calls #flushes' do\n  end\nend\n";
    let path = "spec/valve_spec.rb";
    let failed = [
        (cl, "Valve flushes", FAILED),
        (cl, "Valve calls #flushes", ""),
    ];
    assert!(unproven(path, text, &failed));
    // The test with the tag passes, and so does its twin.
    let passed = [(cl, "Valve flushes", ""), (cl, "Valve calls #flushes", "")];
    assert!(proven(path, text, &passed));
    // The twin comes first in the file and in the report.
    let text = "describe Valve do\n  it 'calls #flushes' do\n  end\n\n  # covers: requirements/valves#flush\n  it 'flushes' do\n  end\nend\n";
    let failed = [
        (cl, "Valve calls #flushes", ""),
        (cl, "Valve flushes", FAILED),
    ];
    assert!(unproven(path, text, &failed));
    // The group is `RSpec.describe`, the title of a method starts with `#`.
    let text = "RSpec.describe Valve do\n  describe '#open' do\n    # covers: requirements/valves#flush\n    it 'closes' do\n    end\n\n    it 'also closes' do\n    end\n  end\nend\n";
    let failed = [
        (cl, "Valve#open closes", FAILED),
        (cl, "Valve#open also closes", ""),
    ];
    assert!(unproven(path, text, &failed));
    let passed = [
        (cl, "Valve#open closes", ""),
        (cl, "Valve#open also closes", ""),
    ];
    assert!(proven(path, text, &passed));
}

/// One check of an RSpec file with the cases of `rspec_junit_formatter`: each
/// case has the `file` of the spec. `cases` are (name, child).
fn rspec_check(text: &str, cases: &[(&str, &str)]) -> (i32, String) {
    let body: String = cases
        .iter()
        .map(|(name, child)| {
            format!(
                "<testcase classname=\"spec.valve_spec\" name=\"{name}\" file=\"./spec/valve_spec.rb\" time=\"0.1\">{child}</testcase>"
            )
        })
        .collect();
    let r = pr("strict", REPORTS, &[("spec/valve_spec.rb", text)]);
    r.write(
        "reports/r.xml",
        &format!("<?xml version=\"1.0\"?><testsuite name=\"rspec\" tests=\"2\">{body}</testsuite>"),
    );
    stamp(&r);
    check(&r, &[])
}

#[test]
fn an_rspec_example_with_the_name_inside_another_name_never_hides_the_failed_example() {
    // The rspec_junit_formatter writes the `file` of each case.
    for head in ["describe Valve do", "RSpec.describe Valve do"] {
        let text = format!(
            "{head}\n  # covers: requirements/valves#flush\n  it 'flushes' do\n  end\n\n  it 'calls #flushes' do\n  end\nend\n"
        );
        let (code, out) = rspec_check(
            &text,
            &[("Valve flushes", FAILED), ("Valve calls #flushes", "")],
        );
        assert!(has(&out, "SD617"), "{head}: {out}");
        assert_eq!(code, 1, "{head}: {out}");
        let (code, out) = rspec_check(
            &text,
            &[("Valve calls #flushes", ""), ("Valve flushes", FAILED)],
        );
        assert!(has(&out, "SD617"), "{head}: {out}");
        assert_eq!(code, 1, "{head}: {out}");
        // Nested: the title of the group starts with `#`.
        let nested = format!(
            "{head}\n  describe '#flush' do\n    # covers: requirements/valves#flush\n    it 'works' do\n    end\n\n    it 'also works' do\n    end\n  end\nend\n"
        );
        let (code, out) = rspec_check(
            &nested,
            &[
                ("Valve#flush works", FAILED),
                ("Valve#flush also works", ""),
            ],
        );
        assert!(has(&out, "SD617"), "{head}: {out}");
        assert_eq!(code, 1, "{head}: {out}");
        // Changed: each example has its own full title, so the bind is silent.
        let (code, out) = rspec_check(
            &nested,
            &[("Valve#flush works", ""), ("Valve#flush also works", "")],
        );
        assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{head}: {out}");
        assert_eq!(code, 0, "{head}: {out}");
    }
}

#[test]
fn a_describe_title_that_is_the_name_of_a_test_never_hides_the_skipped_test() {
    let path = "tests/valves.test.js";
    let cl = "tests/valves.test.js";
    let text = "describe('Valves', () => {\n  // covers: requirements/valves#flush\n  it.skip('closes the valve', () => {\n  });\n\n  describe('closes the valve', () => {\n    it('fast', () => {\n    });\n  });\n});\n";
    let report = [
        (cl, "Valves > closes the valve", SKIPPED),
        (cl, "Valves > closes the valve > fast", ""),
    ];
    assert!(unproven(path, text, &report));
    let text = "describe('Valves', () => {\n  describe('opens', () => {\n    it.each([1, 2])('case %i', (n) => {\n    });\n  });\n\n  // covers: requirements/valves#flush\n  it.skip('opens', () => {\n  });\n});\n";
    let report = [
        (cl, "Valves > opens > case 1", ""),
        (cl, "Valves > opens > case 2", ""),
        (cl, "Valves > opens", SKIPPED),
    ];
    assert!(unproven(path, text, &report));
    // The test with the tag passes: the cases of the group pass too.
    let report = [
        (cl, "Valves > opens > case 1", ""),
        (cl, "Valves > opens > case 2", ""),
        (cl, "Valves > opens", ""),
    ];
    assert!(proven(path, text, &report));
}

#[test]
fn a_template_with_the_literal_of_the_test_never_hides_the_skipped_test() {
    let path = "tests/valves.test.js";
    let cl = "tests/valves.test.js";
    let text = "describe('Valves', () => {\n  // covers: requirements/valves#flush\n  it.skip('closes', () => {\n  });\n\n  it.each(['a', 'b'])('closes', (x) => {\n  });\n});\n";
    let report = [
        (cl, "Valves > closes", SKIPPED),
        (cl, "Valves > closes", ""),
        (cl, "Valves > closes", ""),
    ];
    assert!(unproven(path, text, &report));
    let report = [(cl, "Valves > closes", ""); 3];
    assert!(proven(path, text, &report));
    // The test with the tag fails, and a template of the same literal passes.
    let report = [(cl, "Valves > closes", FAILED), (cl, "Valves > closes", "")];
    assert!(unproven(path, text, &report));
}

#[test]
fn a_dotnet_display_name_never_hides_the_skipped_theory() {
    let cs = "public class ValveTest {\n    // covers: requirements/valves#flush\n    [Theory(Skip = \"later\")] public void Closes(int n) {\n    }\n\n    [Fact(DisplayName = \"Closes.WhenCold\")] public void Other() {\n    }\n}\n";
    let path = "Valves/Tests/ValveTest.cs";
    let cl = "Valves.Tests.ValveTest";
    let report = [(cl, "Closes(n: 1)", SKIPPED), (cl, "Closes.WhenCold", "")];
    assert!(unproven(path, cs, &report));
    let report = [(cl, "Closes(n: 1)", ""), (cl, "Closes.WhenCold", "")];
    assert!(proven(path, cs, &report));
}

#[test]
fn a_go_test_a_suite_method_and_a_subtest_of_one_name_all_take_part() {
    let pkg = "example.org/app/valves";
    let path = "valves/valve_test.go";
    let text = "package valves\n\ntype VSuite struct{ suite.Suite }\n\nfunc TestV(t *testing.T) {\n\tsuite.Run(t, new(VSuite))\n}\n\n// covers: requirements/valves#flush\nfunc TestOpen(t *testing.T) {\n}\n\nfunc (s *VSuite) TestOpen() {\n}\n";
    let report = [(pkg, "TestOpen", SKIPPED), (pkg, "TestV/TestOpen", "")];
    assert!(unproven(path, text, &report));
    let report = [(pkg, "TestOpen", ""), (pkg, "TestV/TestOpen", "")];
    assert!(proven(path, text, &report));
    // A subtest of another test function has the name of the test.
    let text = "package valves\n\n// covers: requirements/valves#flush\nfunc TestClose(t *testing.T) {\n}\n\nfunc TestTable(t *testing.T) {\n\tt.Run(\"TestClose\", func(t *testing.T) {\n\t})\n}\n";
    let report = [
        (pkg, "TestClose", SKIPPED),
        (pkg, "TestTable/TestClose", ""),
    ];
    assert!(unproven(path, text, &report));
    let report = [(pkg, "TestClose", ""), (pkg, "TestTable/TestClose", "")];
    assert!(proven(path, text, &report));
}

#[test]
fn a_test_of_the_same_name_in_another_describe_is_another_test() {
    let path = "tests/valves.test.js";
    let cl = "tests/valves.test.js";
    let text = "describe('Valves', () => {\n  // covers: requirements/valves#flush\n  it('closes', () => {\n  });\n});\n\ndescribe('Pumps', () => {\n  it('closes', () => {\n  });\n});\n";
    // Changed: `Pumps > closes` has another title chain, so it is another test.
    let (code, out) = bind_check(
        path,
        text,
        &[(cl, "Valves > closes", ""), (cl, "Pumps > closes", SKIPPED)],
    );
    assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
    let report = [(cl, "Valves > closes", SKIPPED), (cl, "Pumps > closes", "")];
    assert!(unproven(path, text, &report));
}

#[test]
fn a_rust_file_of_a_folder_of_tests_fits_the_binary_of_the_folder() {
    let main = "mod valves;\n";
    let text =
        "// covers: requirements/valves#flush\n#[test]\nfn closes() {\n    assert!(true);\n}\n";
    for child in ["", SKIPPED] {
        let (code, out) = bind_files(
            &[("tests/it/main.rs", main), ("tests/it/valves.rs", text)],
            &[("mycrate::it", "valves::closes", child)],
        );
        assert_eq!(has(&out, "SD617"), !child.is_empty(), "{out}");
        assert_eq!(code, i32::from(!child.is_empty()), "{out}");
    }
    // The binary of another test file does not fit.
    let (code, out) = bind_files(
        &[
            ("tests/it/main.rs", main),
            ("tests/it/valves.rs", text),
            ("tests/pumps.rs", "#[test]\nfn closes() {\n}\n"),
        ],
        &[("mycrate::pumps", "valves::closes", "")],
    );
    assert!(has(&out, "SD617"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_case_with_a_very_long_name_gives_the_reason_long_name_and_does_not_stall() {
    let text = "# covers: requirements/valves#flush\ndef test_closes():\n    assert True\n";
    let dots = format!("test_closes{}", ".".repeat(8_000));
    let parens = format!("test_closes{}", "(a.".repeat(1_200));
    for name in [dots, parens] {
        let r = pr("strict", REPORTS, &[("tests/test_valves.py", text)]);
        r.write(
            "reports/r.xml",
            &junit("runner", &[("tests.test_valves", &name, "")]),
        );
        stamp(&r);
        let start = std::time::Instant::now();
        let (code, out) = check(&r, &[]);
        let took = start.elapsed();
        // The bound is wide: the check starts a process and reads git. The unit
        // test `a_long_case_name_is_read_in_less_than_2_seconds` has the tight one.
        assert!(took.as_secs_f64() < 30.0, "{took:?}");
        let found = lines(&out, "SD617");
        assert_eq!(found.len(), 1, "{out}");
        assert!(found[0].contains("long"), "{out}");
        assert_eq!(code, 1, "{out}");
    }
    // A long case that has no part of the name of the test is no reason: the
    // tag has a typo, and the reason stays `no-case`.
    let (code, out) = bind_check(
        "tests/test_valves.py",
        text,
        &[(
            "tests.test_valves",
            &format!("test_other{}", ".".repeat(8_000)),
            "",
        )],
    );
    let found = lines(&out, "SD617");
    assert_eq!(found.len(), 1, "{out}");
    assert!(!found[0].contains("too long"), "{out}");
    assert_eq!(code, 1, "{out}");
}

// Changed: a segment of a longer name was a weak link (`Why::NotWhole`). The
// name is a full field now, so such a case is another test.
#[test]
fn a_case_that_only_holds_the_name_of_the_test_is_another_test() {
    let silent = |path: &str, text: &str, cases: &[(&str, &str, &str)]| {
        let (code, out) = bind_check(path, text, cases);
        assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
        assert_eq!(code, 0, "{out}");
    };
    let unbound = |path: &str, text: &str, cases: &[(&str, &str, &str)]| {
        let (code, out) = bind_check(path, text, cases);
        let found = lines(&out, "SD617");
        assert_eq!(found.len(), 1, "{out}");
        assert!(found[0].contains("names the test"), "{out}");
        assert_eq!(code, 1, "{out}");
    };
    let cs = "public class ValveTest {\n    // covers: requirements/valves#flush\n    [Theory(Skip = \"later\")] public void Closes(int n) {\n    }\n}\n";
    unbound(
        "Valves/Tests/ValveTest.cs",
        cs,
        &[("Valves.Tests.ValveTest", "Closes.WhenCold", "")],
    );
    let pkg = "example.org/app/valves";
    let go = "package valves\n\n// covers: requirements/valves#flush\nfunc TestClose(t *testing.T) {\n}\n\nfunc TestTable(t *testing.T) {\n\tt.Run(\"TestClose\", func(t *testing.T) {\n\t})\n}\n";
    unbound(
        "valves/valve_test.go",
        go,
        &[(pkg, "TestTable/TestClose", "")],
    );
    // A function and a suite method of one name are 2 tests.
    let go = "package valves\n\ntype VSuite struct{ suite.Suite }\n\nfunc TestV(t *testing.T) {\n\tsuite.Run(t, new(VSuite))\n}\n\n// covers: requirements/valves#flush\nfunc TestOpen(t *testing.T) {\n}\n\nfunc (s *VSuite) TestOpen() {\n}\n";
    silent(
        "valves/valve_test.go",
        go,
        &[(pkg, "TestOpen", ""), (pkg, "TestV/TestOpen", FAILED)],
    );
    // The subtests and the rows of one test are one test: no SD621.
    let go = "package valves\n\n// covers: requirements/valves#flush\nfunc TestOpen(t *testing.T) {\n\tt.Run(\"fast\", func(t *testing.T) {})\n}\n";
    silent(
        "valves/valve_test.go",
        go,
        &[(pkg, "TestOpen", ""), (pkg, "TestOpen/fast", "")],
    );
    // `closes` beside `never closes`, with the titles joined with a space.
    let js = "describe('Valves', () => {\n  // covers: requirements/valves#flush\n  it('closes', () => {\n  });\n\n  it('never closes', () => {\n  });\n});\n";
    silent(
        "tests/valves.test.js",
        js,
        &[
            ("tests/valves.test.js", "Valves closes", ""),
            ("tests/valves.test.js", "Valves never closes", FAILED),
        ],
    );
}

/// A strict pull request with the tag in `path`, the other files and one
/// report: the exit code and the output of `check --reports`.
fn manifest_check(files: &[(&str, &str)], cases: &[(&str, &str, &str)]) -> (i32, String) {
    let r = pr("strict", REPORTS, files);
    r.write("reports/r.xml", &junit("runner", cases));
    stamp(&r);
    check(&r, &[])
}

#[test]
fn the_package_of_cargo_toml_tells_2_crates_of_a_workspace_apart() {
    let tag = "// covers: requirements/valves#flush\n#[test]\nfn runs() {\n}\n";
    let files = [
        ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
        ("crates/a/Cargo.toml", "[package]\nname = \"a-cli\"\n"),
        ("crates/b/Cargo.toml", "[package]\nname = \"b-cli\"\n"),
        ("crates/a/tests/cli.rs", tag),
        ("crates/b/tests/cli.rs", "#[test]\nfn runs() {\n}\n"),
    ];
    // The own case passed and the case of the other crate failed: silent.
    let (code, out) = manifest_check(
        &files,
        &[("a-cli::cli", "runs", ""), ("b-cli::cli", "runs", FAILED)],
    );
    assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
    // The case of the other crate alone proves nothing.
    let (code, out) = manifest_check(&files, &[("b-cli::cli", "runs", "")]);
    assert_eq!(lines(&out, "SD617").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn the_module_line_of_go_mod_tells_2_folders_of_one_name_apart() {
    let tag = "package server\n\n// covers: requirements/valves#flush\nfunc TestServe(t *testing.T) {\n}\n";
    let files = [
        ("go.mod", "module example.org/app\n\ngo 1.22\n"),
        ("server/serve_test.go", tag),
        (
            "cmd/server/serve_test.go",
            "package server\n\nfunc TestServe(t *testing.T) {\n}\n",
        ),
    ];
    let own = "example.org/app/server";
    let other = "example.org/app/cmd/server";
    let (code, out) = manifest_check(
        &files,
        &[(own, "TestServe", ""), (other, "TestServe", FAILED)],
    );
    assert!(!has(&out, "SD617") && !has(&out, "SD621"), "{out}");
    assert_eq!(code, 0, "{out}");
    let (code, out) = manifest_check(&files, &[(other, "TestServe", "")]);
    assert_eq!(lines(&out, "SD617").len(), 1, "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_clash_with_a_tracked_file_outside_the_test_globs_makes_the_bind_weak() {
    let evidence = format!("{REPORTS}tests = [\"tests/**\"]\n");
    let files = [
        ("tests/test_valves.py", PY_TEST),
        // No glob of the tests matches this file. Its dotted path ends with the
        // same `classname`.
        (
            "vendor/tests/test_valves.py",
            "def test_closes_on_timeout():\n    assert True\n",
        ),
    ];
    let r = pr("strict", &evidence, &files);
    r.write(
        "reports/r.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", "")],
        ),
    );
    stamp(&r);
    let (_, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD621").len(), 1, "{out}");
    assert!(!has(&out, "SD617"), "{out}");
}

/// The binds of the reports that real runners wrote (design 0.8.1, part B,
/// section 5). `fixtures/runners/generate.sh` writes the reports again. Each
/// test of the sources passes, fails or is skipped on purpose, so the sources
/// tell the result of the case of each tag.
mod runners {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;

    /// One bind for each tag of each report, with the report alone. The fields:
    /// the report, the key of the tag, the result, the fit, `shared`, the cause
    /// of SD621 or the reason for no case, and the name of the case that decides.
    /// `-` is no value.
    const TABLE: &str = "
go/default|alarms|failed|classname|-|-|TestAlarms
go/default|count|failed|classname|shared|-|TestCounter/daily/counts_car_2
go/default|entry-timeout|passed|classname|-|-|TestClosesOnTimeout
go/default|exit-timeout|failed|classname|-|-|TestClosesOnTimeout
go/default|lane-lamp|failed|classname|shared|-|TestLaneLamp/lane_south/lights_the_lamp
go/default|locks|failed|classname|-|-|TestLocksWhenIdle
go/default|opens|passed|classname|-|-|TestOpensOnRequest
go/default|solo-alarms|unbound|-|-|no-case|-
go/default|stuck-arm|skipped|classname|-|-|TestReportsAStuckArm
go/go-junit-report|alarms|failed|classname|-|-|TestAlarms
go/go-junit-report|count|failed|classname|shared|-|TestCounter
go/go-junit-report|entry-timeout|passed|classname|-|-|TestClosesOnTimeout
go/go-junit-report|exit-timeout|failed|classname|-|-|TestClosesOnTimeout
go/go-junit-report|lane-lamp|failed|classname|shared|-|TestLaneLamp
go/go-junit-report|locks|failed|classname|-|-|TestLocksWhenIdle
go/go-junit-report|opens|passed|classname|-|-|TestOpensOnRequest
go/go-junit-report|solo-alarms|unbound|-|-|no-case|-
go/go-junit-report|stuck-arm|skipped|classname|-|-|TestReportsAStuckArm
go/relative|alarms|failed|name|-|not-unique|TestAlarms
go/relative|count|failed|classname|shared|-|TestCounter/daily/counts_car_2
go/relative|entry-timeout|passed|classname|-|-|TestClosesOnTimeout
go/relative|exit-timeout|failed|classname|-|-|TestClosesOnTimeout
go/relative|lane-lamp|failed|classname|shared|-|TestLaneLamp/lane_south/lights_the_lamp
go/relative|locks|failed|classname|-|-|TestLocksWhenIdle
go/relative|opens|passed|classname|-|-|TestOpensOnRequest
go/relative|solo-alarms|failed|name|-|not-unique|TestAlarms
go/relative|stuck-arm|skipped|classname|-|-|TestReportsAStuckArm
go/short|alarms|failed|classname|-|-|TestAlarms
go/short|count|failed|classname|shared|-|TestCounter/daily/counts_car_2
go/short|entry-timeout|passed|classname|-|-|TestClosesOnTimeout
go/short|exit-timeout|failed|classname|-|-|TestClosesOnTimeout
go/short|lane-lamp|failed|classname|shared|-|TestLaneLamp/lane_south/lights_the_lamp
go/short|locks|failed|classname|-|-|TestLocksWhenIdle
go/short|opens|passed|classname|-|-|TestOpensOnRequest
go/short|solo-alarms|unbound|-|-|no-case|-
go/short|stuck-arm|skipped|classname|-|-|TestReportsAStuckArm
go/solo-default|alarms|unbound|-|-|no-case|-
go/solo-default|count|unbound|-|-|no-case|-
go/solo-default|entry-timeout|unbound|-|-|no-case|-
go/solo-default|exit-timeout|unbound|-|-|no-case|-
go/solo-default|lane-lamp|unbound|-|-|no-case|-
go/solo-default|locks|unbound|-|-|no-case|-
go/solo-default|opens|unbound|-|-|no-case|-
go/solo-default|solo-alarms|failed|classname|-|-|TestAlarms
go/solo-default|stuck-arm|unbound|-|-|no-case|-
go/solo-go-junit-report|alarms|unbound|-|-|no-case|-
go/solo-go-junit-report|count|unbound|-|-|no-case|-
go/solo-go-junit-report|entry-timeout|unbound|-|-|no-case|-
go/solo-go-junit-report|exit-timeout|unbound|-|-|no-case|-
go/solo-go-junit-report|lane-lamp|unbound|-|-|no-case|-
go/solo-go-junit-report|locks|unbound|-|-|no-case|-
go/solo-go-junit-report|opens|unbound|-|-|no-case|-
go/solo-go-junit-report|solo-alarms|failed|classname|-|-|TestAlarms
go/solo-go-junit-report|stuck-arm|unbound|-|-|no-case|-
jest/classname-describe|alarms|failed|name|-|by-name| alarms
jest/classname-describe|count|unbound|-|-|template|-
jest/classname-describe|drops|failed|name|-|by-name|Barrier drops
jest/classname-describe|entry-timeout|failed|name|shared|by-name|Gate closes on timeout
jest/classname-describe|exit-timeout|failed|name|shared|by-name|Gate closes on timeout
jest/classname-describe|lane-lamp|failed|name|shared|no-identity|lane south lights the lamp
jest/classname-describe|locks|failed|name|-|by-name|Gate locks when idle
jest/classname-describe|opens|passed|name|-|by-name|Gate opens on request
jest/classname-describe|stuck-arm|skipped|name|-|by-name|Gate reports a stuck arm
jest/classname-describe|total|unbound|-|-|template|-
jest/classname-filepath|alarms|failed|classname|-|-| alarms
jest/classname-filepath|count|unbound|-|-|template|-
jest/classname-filepath|drops|failed|classname|-|-|Barrier drops
jest/classname-filepath|entry-timeout|passed|classname|-|-|Gate closes on timeout
jest/classname-filepath|exit-timeout|failed|classname|-|-|Gate closes on timeout
jest/classname-filepath|lane-lamp|failed|name|shared|no-identity|lane south lights the lamp
jest/classname-filepath|locks|failed|classname|-|-|Gate locks when idle
jest/classname-filepath|opens|passed|classname|-|-|Gate opens on request
jest/classname-filepath|stuck-arm|skipped|classname|-|-|Gate reports a stuck arm
jest/classname-filepath|total|unbound|-|-|template|-
jest/cwd-above|alarms|failed|file|-|-| alarms
jest/cwd-above|count|unbound|-|-|template|-
jest/cwd-above|drops|failed|file|-|-|Barrier drops
jest/cwd-above|entry-timeout|passed|file|-|-|Gate closes on timeout
jest/cwd-above|exit-timeout|failed|file|-|-|Gate closes on timeout
jest/cwd-above|lane-lamp|failed|name|shared|no-identity|lane south lights the lamp
jest/cwd-above|locks|failed|file|-|-|Gate locks when idle
jest/cwd-above|opens|passed|file|-|-|Gate opens on request
jest/cwd-above|stuck-arm|skipped|file|-|-|Gate reports a stuck arm
jest/cwd-above|total|unbound|-|-|template|-
jest/default|alarms|failed|name|-|by-name| alarms
jest/default|count|unbound|-|-|template|-
jest/default|drops|failed|name|-|by-name|Barrier drops
jest/default|entry-timeout|failed|name|shared|by-name|Gate closes on timeout
jest/default|exit-timeout|failed|name|shared|by-name|Gate closes on timeout
jest/default|lane-lamp|failed|name|shared|no-identity|lane south lights the lamp
jest/default|locks|failed|name|-|by-name|Gate locks when idle
jest/default|opens|passed|name|-|by-name|Gate opens on request
jest/default|stuck-arm|skipped|name|-|by-name|Gate reports a stuck arm
jest/default|total|unbound|-|-|template|-
jest/separator|alarms|failed|file|-|-| alarms
jest/separator|count|unbound|-|-|template|-
jest/separator|drops|failed|file|-|-|Barrier drops
jest/separator|entry-timeout|passed|file|-|-|Gate closes on timeout
jest/separator|exit-timeout|failed|file|-|-|Gate closes on timeout
jest/separator|lane-lamp|failed|name|shared|no-identity|lane south lights the lamp
jest/separator|locks|failed|file|-|-|Gate locks when idle
jest/separator|opens|passed|file|-|-|Gate opens on request
jest/separator|stuck-arm|skipped|file|-|-|Gate reports a stuck arm
jest/separator|total|unbound|-|-|template|-
jest/strong|alarms|failed|file|-|-| alarms
jest/strong|count|unbound|-|-|template|-
jest/strong|drops|failed|file|-|-|Barrier drops
jest/strong|entry-timeout|passed|file|-|-|Gate closes on timeout
jest/strong|exit-timeout|failed|file|-|-|Gate closes on timeout
jest/strong|lane-lamp|failed|name|shared|no-identity|lane south lights the lamp
jest/strong|locks|failed|file|-|-|Gate locks when idle
jest/strong|opens|passed|file|-|-|Gate opens on request
jest/strong|stuck-arm|skipped|file|-|-|Gate reports a stuck arm
jest/strong|total|unbound|-|-|template|-
jest/title-only|alarms|failed|name|-|by-name|alarms
jest/title-only|count|unbound|-|-|template|-
jest/title-only|drops|unbound|-|-|no-case|-
jest/title-only|entry-timeout|unbound|-|-|no-case|-
jest/title-only|exit-timeout|unbound|-|-|no-case|-
jest/title-only|lane-lamp|failed|name|shared|no-identity|lights the lamp
jest/title-only|locks|unbound|-|-|no-case|-
jest/title-only|opens|unbound|-|-|no-case|-
jest/title-only|stuck-arm|unbound|-|-|no-case|-
jest/title-only|total|unbound|-|-|template|-
namesake/jest|core-timeout|unbound|-|-|no-case|-
namesake/jest|core-unit-timeout|unbound|-|-|no-case|-
namesake/jest|py-timeout|unbound|-|-|no-case|-
namesake/jest|web-timeout|failed|name|-|by-name| test_closes_on_timeout
namesake/nextest|core-timeout|passed|classname|-|-|test_closes_on_timeout
namesake/nextest|core-unit-timeout|passed|classname|-|-|tests::test_closes_on_timeout
namesake/nextest|py-timeout|unbound|-|-|no-case|-
namesake/nextest|web-timeout|unbound|-|-|no-case|-
namesake/pytest|core-timeout|unbound|-|-|no-case|-
namesake/pytest|core-unit-timeout|unbound|-|-|no-case|-
namesake/pytest|py-timeout|failed|classname|-|-|test_closes_on_timeout
namesake/pytest|web-timeout|unbound|-|-|no-case|-
nextest/default|alarms|failed|classname|-|-|tests::alarms
nextest/default|arm-timeout|passed|classname|-|-|arm::tests::closes_on_timeout
nextest/default|blinks|failed|classname|-|-|blinks
nextest/default|entry-timeout|passed|classname|-|-|closes_on_timeout
nextest/default|exit-timeout|failed|classname|-|-|closes_on_timeout
nextest/default|lane-lamp|failed|name|shared|no-identity|south::lights_the_lamp
nextest/default|locks|failed|classname|-|-|locks_when_idle
nextest/default|main-timeout|failed|classname|-|-|tests::closes_on_timeout
nextest/default|opens|passed|classname|-|-|opens_on_request
nextest/default|probe|failed|classname|-|-|probes
nextest/default|stuck-arm|unbound|-|-|no-case|-
nextest/default|top-limit|failed|classname|-|-|limits::stops_at_the_top
nextest/report-skipped|alarms|failed|classname|-|-|tests::alarms
nextest/report-skipped|arm-timeout|passed|classname|-|-|arm::tests::closes_on_timeout
nextest/report-skipped|blinks|failed|classname|-|-|blinks
nextest/report-skipped|entry-timeout|passed|classname|-|-|closes_on_timeout
nextest/report-skipped|exit-timeout|failed|classname|-|-|closes_on_timeout
nextest/report-skipped|lane-lamp|failed|name|shared|no-identity|south::lights_the_lamp
nextest/report-skipped|locks|failed|classname|-|-|locks_when_idle
nextest/report-skipped|main-timeout|failed|classname|-|-|tests::closes_on_timeout
nextest/report-skipped|opens|passed|classname|-|-|opens_on_request
nextest/report-skipped|probe|failed|classname|-|-|probes
nextest/report-skipped|stuck-arm|skipped|classname|-|-|reports_a_stuck_arm
nextest/report-skipped|top-limit|failed|classname|-|-|limits::stops_at_the_top
pytest/default|alarms|failed|classname|-|-|test_alarms
pytest/default|count|failed|classname|shared|-|test_counts_car[2]
pytest/default|drops|failed|classname|-|-|test_drops
pytest/default|entry-timeout|passed|classname|-|-|test_closes_on_timeout
pytest/default|exit-timeout|failed|classname|-|-|test_closes_on_timeout
pytest/default|lane-lamp|failed|classname|shared|-|test_lights_the_lamp[south]
pytest/default|locks|failed|classname|-|-|test_locks_when_idle
pytest/default|opens|passed|classname|-|-|test_opens_on_request
pytest/default|stuck-arm|skipped|classname|-|-|test_reports_a_stuck_arm
pytest/default|total|failed|classname|shared|-|test_totals_cars[lane/b total]
pytest/rootdir-below|alarms|unbound|-|-|no-case|-
pytest/rootdir-below|count|failed|classname|shared|-|test_counts_car[2]
pytest/rootdir-below|drops|unbound|-|-|no-case|-
pytest/rootdir-below|entry-timeout|passed|classname|-|-|test_closes_on_timeout
pytest/rootdir-below|exit-timeout|failed|classname|-|-|test_closes_on_timeout
pytest/rootdir-below|lane-lamp|failed|classname|shared|-|test_lights_the_lamp[south]
pytest/rootdir-below|locks|failed|classname|-|-|test_locks_when_idle
pytest/rootdir-below|opens|passed|classname|-|-|test_opens_on_request
pytest/rootdir-below|stuck-arm|skipped|classname|-|-|test_reports_a_stuck_arm
pytest/rootdir-below|total|failed|classname|shared|-|test_totals_cars[lane/b total]
pytest/strong|alarms|failed|file|-|-|test_alarms
pytest/strong|count|failed|file|shared|-|test_counts_car[2]
pytest/strong|drops|failed|file|-|-|test_drops
pytest/strong|entry-timeout|passed|file|-|-|test_closes_on_timeout
pytest/strong|exit-timeout|failed|file|-|-|test_closes_on_timeout
pytest/strong|lane-lamp|failed|file|shared|-|test_lights_the_lamp[south]
pytest/strong|locks|failed|file|-|-|test_locks_when_idle
pytest/strong|opens|passed|file|-|-|test_opens_on_request
pytest/strong|stuck-arm|skipped|file|-|-|test_reports_a_stuck_arm
pytest/strong|total|failed|file|shared|-|test_totals_cars[lane/b total]
vitest/classname-describe|alarms|failed|name|-|by-name|alarms
vitest/classname-describe|count|unbound|-|-|template|-
vitest/classname-describe|drops|failed|name|-|by-name|Barrier > drops
vitest/classname-describe|entry-timeout|failed|name|shared|by-name|Gate > closes on timeout
vitest/classname-describe|exit-timeout|failed|name|shared|by-name|Gate > closes on timeout
vitest/classname-describe|lane-lamp|failed|name|shared|no-identity|lane south > lights the lamp
vitest/classname-describe|locks|failed|name|-|by-name|Gate > locks when idle
vitest/classname-describe|opens|passed|name|-|by-name|Gate > opens on request
vitest/classname-describe|stuck-arm|skipped|name|-|by-name|Gate > reports a stuck arm
vitest/classname-describe|total|unbound|-|-|template|-
vitest/default|alarms|failed|classname|-|-|alarms
vitest/default|count|unbound|-|-|template|-
vitest/default|drops|failed|classname|-|-|Barrier > drops
vitest/default|entry-timeout|passed|classname|-|-|Gate > closes on timeout
vitest/default|exit-timeout|failed|classname|-|-|Gate > closes on timeout
vitest/default|lane-lamp|failed|name|shared|no-identity|lane south > lights the lamp
vitest/default|locks|failed|classname|-|-|Gate > locks when idle
vitest/default|opens|passed|classname|-|-|Gate > opens on request
vitest/default|stuck-arm|skipped|classname|-|-|Gate > reports a stuck arm
vitest/default|total|unbound|-|-|template|-
vitest/strong|alarms|failed|file|-|-|alarms
vitest/strong|count|unbound|-|-|template|-
vitest/strong|drops|failed|file|-|-|Barrier > drops
vitest/strong|entry-timeout|passed|file|-|-|Gate > closes on timeout
vitest/strong|exit-timeout|failed|file|-|-|Gate > closes on timeout
vitest/strong|lane-lamp|failed|name|shared|no-identity|lane south > lights the lamp
vitest/strong|locks|failed|file|-|-|Gate > locks when idle
vitest/strong|opens|passed|file|-|-|Gate > opens on request
vitest/strong|stuck-arm|skipped|file|-|-|Gate > reports a stuck arm
vitest/strong|total|unbound|-|-|template|-
";

    const RUNNERS: [&str; 6] = ["go", "jest", "namesake", "nextest", "pytest", "vitest"];

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Own {
        Passed,
        Failed,
        Skipped,
    }

    /// What the sources of a folder say for the test under each tag: it passes,
    /// it fails or it is skipped. A tag of a template fails when one row fails.
    fn outcomes(folder: &str) -> Vec<(&'static str, Own)> {
        use Own::{Failed as F, Passed as P, Skipped as S};
        const GATE: [(&str, Own); 5] = [
            ("opens", P),
            ("locks", F),
            ("stuck-arm", S),
            ("entry-timeout", P),
            ("exit-timeout", F),
        ];
        const TABLES: [(&str, Own); 5] = [
            ("alarms", F),
            ("drops", F),
            ("lane-lamp", F),
            ("count", F),
            ("total", F),
        ];
        let more: &[(&str, Own)] = match folder {
            "vitest" | "jest" | "pytest" => &TABLES,
            "go" => &[
                ("alarms", F),
                ("solo-alarms", F),
                ("lane-lamp", F),
                ("count", F),
            ],
            "nextest" => &[
                ("arm-timeout", P),
                ("blinks", F),
                ("alarms", F),
                ("main-timeout", F),
                ("probe", F),
                ("lane-lamp", F),
                ("top-limit", F),
            ],
            "namesake" => {
                return vec![
                    ("py-timeout", F),
                    ("web-timeout", F),
                    ("core-unit-timeout", P),
                    ("core-timeout", P),
                ];
            }
            other => panic!("no folder {other}"),
        };
        GATE.iter().chain(more).copied().collect()
    }

    /// True if the runner wrote a case of the test under the tag into the
    /// report: some reports run a part of the tests, and nextest writes no test
    /// that it does not run.
    fn ran(report: &str, key: &str) -> bool {
        match report {
            "go/solo-default" | "go/solo-go-junit-report" => key == "solo-alarms",
            "go/default" | "go/relative" | "go/short" | "go/go-junit-report" => {
                key != "solo-alarms"
            }
            "pytest/rootdir-below" => key != "alarms" && key != "drops",
            "nextest/default" => key != "stuck-arm",
            "namesake/jest" => key == "web-timeout",
            "namesake/pytest" => key == "py-timeout",
            "namesake/nextest" => key.starts_with("core-"),
            _ => true,
        }
    }

    fn fixtures() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/runners")
    }

    /// The reports of a folder, as `<folder>/<name>`.
    fn reports_of(folder: &str) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(fixtures().join(folder).join("reports"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter_map(|n| n.strip_suffix(".xml").map(|n| format!("{folder}/{n}")))
            .collect();
        out.sort();
        out
    }

    fn report_text(report: &str) -> String {
        let (folder, name) = report.split_once('/').unwrap();
        let path = fixtures().join(folder).join(format!("reports/{name}.xml"));
        std::fs::read_to_string(path).unwrap()
    }

    /// The files of a folder of sources, by their path from the folder. A
    /// manifest gets its real name.
    fn sources(folder: &str) -> Vec<(String, String)> {
        fn walk(at: &Path, rel: &str, out: &mut Vec<(String, String)>) {
            for entry in std::fs::read_dir(at).unwrap() {
                let entry = entry.unwrap();
                let name = entry.file_name().into_string().unwrap();
                if entry.file_type().unwrap().is_dir() {
                    walk(&entry.path(), &format!("{rel}{name}/"), out);
                } else {
                    let real = name.strip_suffix(".fixture").unwrap_or(&name);
                    let text = std::fs::read_to_string(entry.path()).unwrap();
                    out.push((format!("{rel}{real}"), text));
                }
            }
        }
        let mut out = Vec::new();
        walk(&fixtures().join(folder).join("project"), "", &mut out);
        out.sort();
        out
    }

    /// The change of a folder of sources before the commit.
    #[derive(Default)]
    struct Edit<'a> {
        add: &'a [(&'a str, &'a str)],
        drop: &'a [&'a str],
    }

    /// A git repository with the sources of a folder, a requirement for each key
    /// of a tag, and the reports with their stamp.
    fn project(profile: &str, rules: &str, folder: &str, reports: &[String], edit: &Edit) -> Repo {
        let config = format!(
            "profile = \"{profile}\"\n\n[rules]\n{rules}\n[evidence]\nreports = [\"reports/*\"]\ntests = [\"**/*.go\", \"**/*.js\", \"**/*.py\", \"**/*.rs\", \"**/*.ts\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
        );
        let r = Repo::with_config(&config);
        r.write(".gitignore", "reports/\n");
        let mut files = sources(folder);
        files.retain(|(path, _)| !edit.drop.contains(&path.as_str()));
        files.extend(edit.add.iter().map(|(p, t)| (p.to_string(), t.to_string())));
        let keys: BTreeSet<&str> = files
            .iter()
            .flat_map(|(_, text)| text.split("covers: requirements/gates#").skip(1))
            .map(|rest| rest.split_whitespace().next().unwrap())
            .collect();
        let requirements: String = keys
            .iter()
            .map(|k| format!("- **{k}**: The gate SHALL do `{k}`.\n"))
            .collect();
        r.write(
            "docs/requirements/gates.md",
            &format!("---\nstatus: active\n---\n# Gates\n\n## Requirements\n\n{requirements}"),
        );
        for (path, text) in &files {
            r.write(path, text);
        }
        r.commit("base");
        for (i, text) in reports.iter().enumerate() {
            r.write(&format!("reports/r{i}.xml"), text);
        }
        stamp(&r);
        r
    }

    /// For each tag of the repository, by its key: the row of the table after
    /// the report and the key.
    fn rows(r: &Repo) -> BTreeMap<String, String> {
        let (_, out, err) = r.run(&["check", "--reports", "--all", "--json"]);
        let data = json::parse(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"));
        let mut causes: BTreeMap<String, String> = BTreeMap::new();
        for d in data.get("diagnostics").as_arr() {
            if d.get("code").as_str() == Some("SD621") {
                let message = d.get("message").as_str().unwrap();
                let cause = message.split("(cause `").nth(1).unwrap();
                let cause = cause.split('`').next().unwrap().to_string();
                let key = d.get("target").as_str().unwrap().to_string();
                assert!(causes.insert(key, cause).is_none(), "2 lines: {message}");
            }
        }
        let mut rows = BTreeMap::new();
        for b in data.get("binds").as_arr() {
            let key = b.get("requirement").as_str().unwrap();
            let key = key.split_once('#').unwrap().1.to_string();
            let text = |field: &str| b.get(field).as_str().unwrap_or("-").to_string();
            let cause = causes.get(&key).cloned();
            let row = format!(
                "{}|{}|{}|{}|{}",
                text("result"),
                text("fit"),
                if b.get("shared").is_true() {
                    "shared"
                } else {
                    "-"
                },
                cause.unwrap_or_else(|| text("reason")),
                text("case"),
            );
            assert!(rows.insert(key, row).is_none(), "2 tags of one key");
        }
        rows
    }

    /// The rows of the table for one report.
    fn expected(report: &str) -> BTreeMap<String, String> {
        TABLE
            .lines()
            .filter_map(|line| line.split_once('|'))
            .filter(|(of, _)| *of == report)
            .map(|(_, rest)| {
                let (key, row) = rest.split_once('|').unwrap();
                (key.to_string(), row.to_string())
            })
            .collect()
    }

    fn differences(
        label: &str,
        want: &BTreeMap<String, String>,
        got: &BTreeMap<String, String>,
        red: &mut Vec<String>,
    ) {
        let keys: BTreeSet<&String> = want.keys().chain(got.keys()).collect();
        for key in keys {
            let (want, got) = (want.get(key), got.get(key));
            if want != got {
                let none = String::new();
                red.push(format!(
                    "row {label}|{key}|{}\n  table: {}",
                    got.unwrap_or(&none),
                    want.unwrap_or(&none),
                ));
            }
        }
    }

    /// A1: a tag that reads passed with no SD621 has its own case passed in the
    /// report. A2: a tag whose own case failed or was skipped in the report does
    /// not read passed. `own` gives the result of the own case in the reports, or
    /// `None` when they hold none.
    fn invariants(
        label: &str,
        got: &BTreeMap<String, String>,
        own: &dyn Fn(&str) -> Option<Own>,
        red: &mut Vec<String>,
    ) {
        for (key, row) in got {
            let fields: Vec<&str> = row.splitn(5, '|').collect();
            let passed = fields[0] == "passed";
            let silent = fields[3] == "-";
            let own = own(key);
            if passed && silent && own != Some(Own::Passed) {
                red.push(format!("A1 {label}|{key}|{row}: the own case is {own:?}"));
            }
            if passed && matches!(own, Some(Own::Failed | Own::Skipped)) {
                red.push(format!("A2 {label}|{key}|{row}: the own case is {own:?}"));
            }
        }
    }

    /// The result of the own case of a tag in a set of reports.
    fn own_in(folder: &'static str, reports: Vec<String>) -> impl Fn(&str) -> Option<Own> {
        move |key| {
            let of = outcomes(folder);
            let outcome = of.iter().find(|(k, _)| *k == key).unwrap().1;
            reports.iter().any(|r| ran(r, key)).then_some(outcome)
        }
    }

    fn none_red(red: &[String]) {
        assert!(red.is_empty(), "{} red\n{}", red.len(), red.join("\n"));
    }

    #[test]
    fn each_tag_of_each_real_report_has_the_bind_of_the_table() {
        let mut red = Vec::new();
        let (mut reports, mut binds, mut tags) = (0, 0, 0);
        for folder in RUNNERS {
            tags += outcomes(folder).len();
            for report in reports_of(folder) {
                let texts = [report_text(&report)];
                let got = rows(&project("standard", "", folder, &texts, &Edit::default()));
                reports += 1;
                binds += got.len();
                let keys: BTreeSet<&str> = got.keys().map(String::as_str).collect();
                let of: BTreeSet<&str> = outcomes(folder).iter().map(|o| o.0).collect();
                assert_eq!(keys, of, "{report}");
                differences(&report, &expected(&report), &got, &mut red);
                invariants(
                    &report,
                    &got,
                    &own_in(folder, vec![report.clone()]),
                    &mut red,
                );
            }
        }
        assert_eq!((reports, binds, tags), (24, 220, 55));
        none_red(&red);
    }

    /// E2e, B2 on a real report: the `classname` `Gate` of jest-junit is a title,
    /// also when the code tree has a file `src/Gate.js`.
    #[test]
    fn a_title_that_is_the_stem_of_a_file_does_not_leave_the_own_case_out() {
        let report = "jest/classname-describe".to_string();
        let edit = Edit {
            add: &[("src/Gate.js", "module.exports = {};\n")],
            ..Edit::default()
        };
        let texts = [report_text(&report)];
        let got = rows(&project("standard", "", "jest", &texts, &edit));
        let mut red = Vec::new();
        differences("with src/Gate.js", &expected(&report), &got, &mut red);
        invariants(
            "with src/Gate.js",
            &got,
            &own_in("jest", vec![report]),
            &mut red,
        );
        none_red(&red);
    }

    /// The rows of the reports of `namesake/` for the tags whose test each one
    /// ran, and the binds of the 3 reports together.
    fn namesake_together(edit: &Edit) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
        let reports = reports_of("namesake");
        let texts: Vec<String> = reports.iter().map(|r| report_text(r)).collect();
        let got = rows(&project("standard", "", "namesake", &texts, edit));
        let want = reports
            .iter()
            .flat_map(|report| {
                expected(report)
                    .into_iter()
                    .filter(move |(key, _)| ran(report, key))
            })
            .collect();
        (want, got)
    }

    #[test]
    fn the_3_reports_of_3_languages_together_give_the_binds_of_each_report_alone() {
        let (want, got) = namesake_together(&Edit::default());
        let mut red = Vec::new();
        differences("namesake together", &want, &got, &mut red);
        let own = own_in("namesake", reports_of("namesake"));
        invariants("namesake together", &got, &own, &mut red);
        none_red(&red);
    }

    /// E2f on real reports: with the module of the failed pytest case out of the
    /// code tree, spec-dna finds its test in no file, so the case stays in the
    /// set of each tag of its name as a weak link (deviation d2, section 8.3 of
    /// the design).
    #[test]
    fn a_failed_case_of_a_module_outside_the_tree_stays_in_the_set() {
        let edit = Edit {
            drop: &["py/test_gate.py"],
            ..Edit::default()
        };
        let (mut want, got) = namesake_together(&edit);
        // The tag of the module is gone with the module.
        want.remove("py-timeout");
        let failed = "failed|classname|shared|by-name|test_closes_on_timeout";
        want.insert("core-timeout".to_string(), failed.to_string());
        want.insert("core-unit-timeout".to_string(), failed.to_string());
        want.insert(
            "web-timeout".to_string(),
            "failed|name|shared|by-name| test_closes_on_timeout".to_string(),
        );
        let label = "namesake with no py/test_gate.py";
        let mut red = Vec::new();
        differences(label, &want, &got, &mut red);
        invariants(
            label,
            &got,
            &own_in("namesake", reports_of("namesake")),
            &mut red,
        );
        none_red(&red);
    }

    /// E2c: gotestsum `relative` writes `.` for the root of each module. A
    /// passed `.` of one module never proves the tag of the other one in
    /// silence.
    #[test]
    fn the_dot_of_gotestsum_relative_is_the_root_of_each_module() {
        let text = report_text("go/relative");
        let at = text
            .find("<testcase classname=\".\" name=\"TestAlarms\"")
            .unwrap();
        let open = at + text[at..].find('>').unwrap() + 1;
        let end = at + text[at..].find("</testcase>").unwrap();
        assert!(text[open..end].contains("<failure"), "{}", &text[at..end]);
        let passed = format!("{}{}", &text[..open], &text[end..]);
        let got = rows(&project("standard", "", "go", &[passed], &Edit::default()));
        let mut want = expected("go/relative");
        let row = "passed|name|-|not-unique|TestAlarms".to_string();
        want.insert("alarms".to_string(), row.clone());
        want.insert("solo-alarms".to_string(), row);
        let of_report = own_in("go", vec!["go/relative".to_string()]);
        let own = |key: &str| match key {
            "alarms" => Some(Own::Passed),
            _ => of_report(key),
        };
        let label = "go/relative with a passed root";
        let mut red = Vec::new();
        differences(label, &want, &got, &mut red);
        invariants(label, &got, &own, &mut red);
        none_red(&red);
    }

    /// The fix of each kind of weak bind (design 0.8.1, part B, section 4).
    const FIX_TEST_PATH: &str = "make the runner write the path of the test file (jest-junit: `addFileAttribute: \"true\"`; Vitest: the default `classname`)";
    const FIX_IMPORT_PATH: &str =
        "make gotestsum write the import path (the default `--junitfile-testcase-classname=full`)";
    const FIX_NONE: &str = "no setting of the runner writes that field; keep the `Cargo.toml` or `go.mod` above the test file, or see docs/test-report.md#the-settings-that-give-a-strong-bind";

    /// The lines of SD621 of a repository: for the key of each requirement, its
    /// level, its cause and its message.
    fn weak_lines(r: &Repo) -> BTreeMap<String, (String, String, String)> {
        let (_, out, err) = r.run(&["check", "--reports", "--all", "--json"]);
        let data = json::parse(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"));
        data.get("diagnostics")
            .as_arr()
            .iter()
            .filter(|d| d.get("code").as_str() == Some("SD621"))
            .map(|d| {
                let text = |field: &str| d.get(field).as_str().unwrap().to_string();
                let message = text("message");
                let cause = message.split("(cause `").nth(1).unwrap();
                let cause = cause.split('`').next().unwrap().to_string();
                (text("target"), (text("severity"), cause, message))
            })
            .collect()
    }

    /// The level and the cause of each line of SD621 of one report in a
    /// profile, as `<key> <level> <cause>`.
    fn levels(profile: &str, rules: &str, report: &str) -> Vec<String> {
        let folder = report.split_once('/').unwrap().0;
        let texts = [report_text(report)];
        let r = project(profile, rules, folder, &texts, &Edit::default());
        weak_lines(&r)
            .into_iter()
            .map(|(key, (level, cause, _))| format!("{key} {level} {cause}"))
            .collect()
    }

    /// The keys of `jest/default` and of `vitest/classname-describe` with a
    /// weak bind by name that a setting fixes.
    const FIXABLE: [&str; 6] = [
        "drops",
        "entry-timeout",
        "exit-timeout",
        "locks",
        "opens",
        "stuck-arm",
    ];

    /// The lines of `FIXABLE` with the level `level`, and the lines `more`, in
    /// the order of the keys.
    fn with_fixable(level: &str, more: &[&str]) -> Vec<String> {
        let mut out: Vec<String> = FIXABLE
            .iter()
            .map(|key| format!("{key} {level} by-name"))
            .chain(more.iter().map(|line| line.to_string()))
            .collect();
        out.sort();
        out
    }

    #[test]
    fn in_strict_sd621_of_the_defaults_of_jest_junit_is_an_error_where_a_setting_fixes_it() {
        assert_eq!(
            levels("strict", "", "jest/default"),
            with_fixable(
                "error",
                &["alarms error by-name", "lane-lamp warning no-identity"]
            )
        );
        // An empty `classname` is no `classname`: the row of the line format.
        for report in ["jest/classname-describe", "vitest/classname-describe"] {
            assert_eq!(
                levels("strict", "", report),
                with_fixable(
                    "error",
                    &["alarms warning by-name", "lane-lamp warning no-identity"]
                ),
                "{report}"
            );
        }
    }

    #[test]
    fn in_strict_sd621_of_a_word_of_gotestsum_is_an_error() {
        assert_eq!(
            levels("strict", "", "go/relative"),
            ["alarms error not-unique", "solo-alarms error not-unique"]
        );
        assert_eq!(levels("strict", "", "go/short"), Vec::<String>::new());
        // `standard` keeps the warning.
        assert_eq!(
            levels("standard", "", "go/relative"),
            [
                "alarms warning not-unique",
                "solo-alarms warning not-unique"
            ]
        );
    }

    #[test]
    fn each_line_of_sd621_names_the_setting_of_its_row_or_says_that_none_exists() {
        for (report, key, fix) in [
            ("jest/default", "alarms", FIX_TEST_PATH),
            ("vitest/classname-describe", "opens", FIX_TEST_PATH),
            ("vitest/classname-describe", "alarms", FIX_NONE),
            ("go/relative", "solo-alarms", FIX_IMPORT_PATH),
        ] {
            let folder = report.split_once('/').unwrap().0;
            let texts = [report_text(report)];
            let r = project("strict", "", folder, &texts, &Edit::default());
            let message = weak_lines(&r).remove(key).unwrap().2;
            assert!(message.ends_with(fix), "{report} {key}: {message}");
        }
    }

    /// 8.2.4: a module of pytest in the row of the defaults of jest-junit has
    /// no setting, so the bind of the tag is a warning in `strict`. With the
    /// rootdir below `py/`, pytest writes the module as a word.
    #[test]
    fn in_strict_a_module_of_pytest_in_the_row_of_jest_junit_gives_a_warning() {
        let pytest = report_text("namesake/pytest");
        assert!(pytest.contains("classname=\"py.test_gate\""), "{pytest}");
        let below = pytest.replace("classname=\"py.test_gate\"", "classname=\"test_gate\"");
        let texts = [report_text("namesake/jest"), below];
        let r = project("strict", "", "namesake", &texts, &Edit::default());
        let found = weak_lines(&r);
        let (level, cause, message) = &found["web-timeout"];
        assert_eq!((level.as_str(), cause.as_str()), ("warning", "by-name"));
        assert!(message.ends_with(FIX_NONE), "{message}");
    }

    /// The same with the dotted module of a pytest report, whose file is not in
    /// the code tree.
    /// The shapes S1, S3 and S4 of section 8.10 of the design on whole
    /// projects, in each profile with the codes of the reports: the case of the
    /// tagged test failed or was skipped, and a weak passed case of the name is
    /// in a second report (section 8.11).
    #[test]
    fn a_failed_case_that_left_the_set_fails_a_tag_with_no_passed_case_of_its_own() {
        const TAG: &str = "describe('Valves', () => {\n  // covers: requirements/gates#shut\n  it('closes', () => {\n  });\n});\n";
        const SAME: &str = "describe('Valves', () => {\n  it('closes', () => {\n  });\n});\n";
        const RUST: &str = "// covers: requirements/gates#shut\n#[test]\nfn closes() {\n}\n";
        let case = |attributes: &str, body: &str| {
            format!("<testsuite name=\"s\"><testcase {attributes}>{body}</testcase></testsuite>\n")
        };
        let templated = "classname=\"Valves.spec.js\" name=\"Valves closes\"";
        let passed = (
            "r2.xml",
            case("classname=\"Valves closes\" name=\"Valves closes\"", ""),
        );
        let js: &[(&str, &str)] = &[("tests/valves.test.ts", TAG)];
        let s1 = vec![js[0], ("e2e/Valves.spec.js", SAME)];
        let shapes = [
            (
                "S1",
                s1.clone(),
                case(templated, "<failure/>"),
                passed.clone(),
                "failed|name|shared|by-name|Valves closes",
            ),
            (
                "S1 skipped",
                s1,
                case(templated, "<skipped/>"),
                passed.clone(),
                "skipped|name|shared|by-name|Valves closes",
            ),
            (
                "S3",
                js.to_vec(),
                case(
                    "classname=\"Valves\" name=\"closes\" file=\"tests/valves.test.ts\"",
                    "<failure/>",
                ),
                passed.clone(),
                "failed|name|shared|by-name|closes",
            ),
            (
                "S3 with a title template alone",
                js.to_vec(),
                case("classname=\"Valves closes\" name=\"closes\"", "<failure/>"),
                passed.clone(),
                "failed|name|shared|by-name|closes",
            ),
            (
                "S3b with both templates",
                js.to_vec(),
                case("classname=\"Valves\" name=\"closes\"", "<failure/>"),
                passed.clone(),
                "failed|name|shared|by-name|closes",
            ),
            (
                "S4",
                vec![
                    ("rust/tests/gate.rs", RUST),
                    ("rust/Cargo.toml", "[package]\nname = \"gate-core\"\n"),
                ],
                case(
                    "classname=\"gate_core::gate\" name=\"closes\"",
                    "<failure/>",
                ),
                ("r2.txt", "spec-dna-report 1\npass\t-\tcloses\n".to_string()),
                "failed|name|shared|by-name|closes",
            ),
        ];
        let mut red = Vec::new();
        for (shape, files, failed, passed, want) in &shapes {
            for profile in ["standard", "strict"] {
                let config = format!(
                    "profile = \"{profile}\"\n\n[evidence]\nreports = [\"reports/*\"]\ntests = [\"**/*.ts\", \"**/*.js\", \"**/*.rs\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
                );
                let r = Repo::with_config(&config);
                r.write(".gitignore", "reports/\n");
                r.write(
                    "docs/requirements/gates.md",
                    "---\nstatus: active\n---\n# Gates\n\n## Requirements\n\n- **shut**: The gate SHALL shut.\n",
                );
                for (path, text) in files {
                    r.write(path, text);
                }
                r.commit("base");
                r.write("reports/r1.xml", failed);
                r.write(&format!("reports/{}", passed.0), &passed.1);
                stamp(&r);
                let row = rows(&r).remove("shut").unwrap_or_default();
                if row != *want {
                    red.push(format!("{shape} in {profile}: want {want}, got {row}"));
                }
                // The requirement is not proven: a failed case gives SD624, and a
                // skipped case gives SD616.
                let (_, out, _) = r.run(&["check", "--reports", "--all"]);
                let (code, name) = if want.starts_with("failed") {
                    ("SD624", "requirement-failed")
                } else {
                    ("SD616", "requirement-unproven")
                };
                if !out.contains(&format!(" {code} {name}: ")) {
                    red.push(format!("{shape} in {profile}: no {code}"));
                }
            }
        }
        none_red(&red);
    }

    /// Section 8.13: a failed run of an inherited test under the name of a
    /// subclass fails the tag, in each profile with the codes of the reports.
    /// A subclass in a file that `[evidence] tests` does not match is a limit.
    #[test]
    fn a_failed_run_of_a_subclass_fails_the_tag_of_the_test() {
        const PY: &str = "class TestValve:\n    # covers: requirements/gates#shut\n    def test_closes(self):\n        pass\n";
        const FAST: &str = "from tests.test_valves import TestValve\n\n\nclass TestFastValve(TestValve):\n    pass\n";
        const JAVA: &str = "package com.example;\n\nclass ValveTest {\n    // covers: requirements/gates#shut\n    @Test\n    void closes() {\n    }\n}\n";
        const SUB: &str = "package com.example;\n\nclass FastValveTest extends ValveTest {\n}\n";
        let report = |cases: [(&str, &str, &str); 2]| {
            let body: String = cases
                .iter()
                .map(|(cn, name, body)| {
                    format!("<testcase classname=\"{cn}\" name=\"{name}\">{body}</testcase>")
                })
                .collect();
            format!("<testsuite name=\"s\">{body}</testsuite>\n")
        };
        let py = report([
            ("tests.test_valves.TestValve", "test_closes", ""),
            ("tests.test_fast.TestFastValve", "test_closes", "<failure/>"),
        ]);
        let java = report([
            ("com.example.ValveTest", "closes", ""),
            ("com.example.FastValveTest", "closes", "<failure/>"),
        ]);
        let all = "\"tests/**\", \"src/test/**\"";
        let shapes = [
            (
                "py-sub-file",
                all,
                vec![("tests/test_valves.py", PY), ("tests/test_fast.py", FAST)],
                &py,
                "failed|classname|shared|-|test_closes",
            ),
            (
                "java-sub",
                all,
                vec![
                    ("src/test/java/com/example/ValveTest.java", JAVA),
                    ("src/test/java/com/example/FastValveTest.java", SUB),
                ],
                &java,
                "failed|classname|shared|-|closes",
            ),
            (
                "a subclass outside `tests`",
                "\"tests/test_valves.py\"",
                vec![("tests/test_valves.py", PY), ("tests/test_fast.py", FAST)],
                &py,
                "passed|classname|-|-|test_closes",
            ),
        ];
        let mut red = Vec::new();
        for (shape, tests, files, report, want) in &shapes {
            for profile in ["standard", "strict"] {
                let config = format!(
                    "profile = \"{profile}\"\n\n[evidence]\nreports = [\"reports/*\"]\ntests = [{tests}]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
                );
                let r = Repo::with_config(&config);
                r.write(".gitignore", "reports/\n");
                r.write(
                    "docs/requirements/gates.md",
                    "---\nstatus: active\n---\n# Gates\n\n## Requirements\n\n- **shut**: The gate SHALL shut.\n",
                );
                for (path, text) in files {
                    r.write(path, text);
                }
                r.commit("base");
                r.write("reports/r1.xml", report);
                stamp(&r);
                let row = rows(&r).remove("shut").unwrap_or_default();
                if row != *want {
                    red.push(format!("{shape} in {profile}: want {want}, got {row}"));
                }
            }
        }
        none_red(&red);
    }

    /// R7 of section 8.14: SD624 names the `classname` of the case that
    /// decided, for a second name and for the rule beside a weak pass. These
    /// cases failed, so the code is SD624 and no more SD616 (design 0.8.2).
    #[test]
    fn the_text_of_sd624_names_the_case_that_decided() {
        const PY: &str = "class TestValve:\n    # covers: requirements/gates#shut\n    def test_closes(self):\n        pass\n";
        const FAST: &str = "from tests.test_valves import TestValve\n\n\nclass TestFastValve(TestValve):\n    pass\n";
        const TAG: &str = "describe('Valves', () => {\n  // covers: requirements/gates#shut\n  it('closes', () => {\n  });\n});\n";
        const SAME: &str = "describe('Valves', () => {\n  it('closes', () => {\n  });\n});\n";
        let shapes = [
            (
                vec![("tests/test_valves.py", PY), ("tests/test_fast.py", FAST)],
                "<testcase classname=\"tests.test_valves.TestValve\" name=\"test_closes\"/><testcase classname=\"tests.test_fast.TestFastValve\" name=\"test_closes\"><failure/></testcase>",
                "the test `test_closes` of the tag at tests/test_valves.py:2 runs again as `tests.test_fast.TestFastValve` (a subclass or an import), and that case `test_closes` failed",
            ),
            (
                vec![("tests/test_valves.py", PY), ("tests/test_fast.py", FAST)],
                "<testcase classname=\"tests.test_valves.TestValve\" name=\"test_closes\"/><testcase classname=\"tests.test_fast.TestFastValve\" file=\"tests/test_fast.py\" name=\"test_closes\"><failure/></testcase>",
                "runs again as `tests.test_fast.TestFastValve` in tests/test_fast.py (a subclass or an import)",
            ),
            (
                vec![("tests/valves.test.ts", TAG), ("e2e/Valves.spec.js", SAME)],
                "<testcase classname=\"Valves closes\" name=\"Valves closes\"/><testcase classname=\"Valves.spec.js\" name=\"Valves closes\"><failure/></testcase>",
                "the tag at tests/valves.test.ts:2 has no passed case of its own test `closes`, and the case `Valves closes` of `Valves.spec.js` with the name of the test failed",
            ),
        ];
        let mut red = Vec::new();
        for (files, cases, want) in &shapes {
            let config = "profile = \"standard\"\n\n[evidence]\nreports = [\"reports/*\"]\ntests = [\"tests/**\", \"e2e/**\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";
            let r = Repo::with_config(config);
            r.write(".gitignore", "reports/\n");
            r.write(
                "docs/requirements/gates.md",
                "---\nstatus: active\n---\n# Gates\n\n## Requirements\n\n- **shut**: The gate SHALL shut.\n",
            );
            for (path, text) in files {
                r.write(path, text);
            }
            r.commit("base");
            r.write(
                "reports/r1.xml",
                &format!("<testsuite name=\"s\">{cases}</testsuite>\n"),
            );
            stamp(&r);
            let (_, out, _) = r.run(&["check", "--reports", "--all"]);
            let line = out.lines().find(|l| l.contains("SD624 requirement-failed"));
            if !line.is_some_and(|l| l.contains(want)) {
                red.push(format!("want {want}\n got {}", line.unwrap_or("no SD624")));
            }
            assert!(!out.contains("SD616"), "SD624 replaces SD616: {out}");
            let (_, json, _) = r.run(&["check", "--reports", "--all", "--json"]);
            for key in ["\"decided\"", "\"classname_of_case\""] {
                assert!(!json.contains(key), "{key} is no field of the JSON output");
            }
        }
        none_red(&red);
    }

    #[test]
    fn in_strict_a_dotted_module_outside_the_tree_gives_a_warning() {
        let texts = [report_text("namesake/jest"), report_text("namesake/pytest")];
        let edit = Edit {
            drop: &["py/test_gate.py"],
            ..Edit::default()
        };
        let r = project("strict", "", "namesake", &texts, &edit);
        let (level, cause, _) = &weak_lines(&r)["web-timeout"];
        assert_eq!((level.as_str(), cause.as_str()), ("warning", "by-name"));
    }

    /// A library test of Rust with no `Cargo.toml`: nextest writes no file, so
    /// the bind is weak, and no setting changes it.
    fn nextest_with_no_manifest(profile: &str, rules: &str) -> Repo {
        let config = format!(
            "profile = \"{profile}\"\n\n[rules]\n{rules}\n[evidence]\nreports = [\"reports/*\"]\ntests = [\"**/*.rs\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
        );
        let r = Repo::with_config(&config);
        r.write(".gitignore", "reports/\n");
        r.write(
            "docs/requirements/gates.md",
            "---\nstatus: active\n---\n# Gates\n\n## Requirements\n\n- **opens**: The gate SHALL open.\n",
        );
        r.write(
            "src/lib.rs",
            "#[cfg(test)]\nmod tests {\n    // covers: requirements/gates#opens\n    #[test]\n    fn opens() {\n    }\n}\n",
        );
        r.commit("base");
        r.write(
            "reports/r.xml",
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuites name=\"nextest-run\"><testsuite name=\"app\"><testcase name=\"tests::opens\" classname=\"app\"/></testsuite></testsuites>",
        );
        stamp(&r);
        r
    }

    #[test]
    fn in_strict_a_weak_bind_that_no_setting_fixes_is_a_warning_and_a_rule_sets_each_line() {
        let r = nextest_with_no_manifest("strict", "");
        let found = weak_lines(&r);
        let (level, cause, message) = &found["opens"];
        assert_eq!((level.as_str(), cause.as_str()), ("warning", "by-name"));
        assert!(message.ends_with(FIX_NONE), "{message}");
        let (code, out, err) = r.run(&["check", "--reports", "--all"]);
        assert_eq!(code, 0, "{out}{err}");
        // A rule for the code gives its level to each line, as for each code.
        let r = nextest_with_no_manifest("strict", "SD621 = \"error\"");
        assert_eq!(weak_lines(&r)["opens"].0, "error");
        let (code, out, err) = r.run(&["check", "--reports", "--all"]);
        assert_eq!(code, 1, "{out}{err}");
        // A rule for the group makes each line a warning.
        assert_eq!(
            levels("strict", "reports = \"warning\"", "jest/default"),
            with_fixable(
                "warning",
                &["alarms warning by-name", "lane-lamp warning no-identity"]
            )
        );
    }
}

// `evidence run` and SD622 (design 0.8.2, D102 and D103)
//
// A test of a time sets each modification time with `File::set_modified`, so no
// test reads the clock of the file system. The files that a program of the run
// writes get the real time, and it is later than each fixed time.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A fixed time: `secs` seconds after a base in the past.
fn at(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_700_000_000 + secs)
}

fn set_time(r: &Repo, path: &str, secs: u64) {
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(r.dir.join(path))
        .unwrap();
    f.set_modified(at(secs)).unwrap();
}

/// Gives each tracked file the time `at(0)`, so a file that a test edits and
/// dates later is the only newer file.
fn age_tracked(r: &Repo) {
    for p in r.git_out(&["ls-files"]).lines() {
        set_time(r, p, 0);
    }
}

/// The report of the line format with one passed case.
const LINE_REPORT: &str = "spec-dna-report 1\npass\ttests/test_valves.py\ttest_closes_on_timeout\n";

/// A shell command that writes `LINE_REPORT` to `path`.
fn write_report(path: &str) -> String {
    format!(
        "mkdir -p reports; printf 'spec-dna-report 1\\npass\\ttests/test_valves.py\\ttest_closes_on_timeout\\n' > {path}"
    )
}

fn line_pr(profile: &str) -> Repo {
    pr(profile, REPORTS, &[("tests/test_valves.py", PY_TEST)])
}

/// `evidence run -- sh -c <script>`: exit code, stdout, stderr.
fn run_sh(r: &Repo, script: &str) -> (i32, String, String) {
    r.run(&["evidence", "run", "--", "sh", "-c", script])
}

/// The tree hash of a stamp file.
fn stamp_tree(r: &Repo, report: &str) -> String {
    r.read(&format!("{report}.stamp"))
        .lines()
        .find_map(|l| l.strip_prefix("tree "))
        .expect("the stamp has a tree line")
        .to_string()
}

#[test]
fn an_old_report_with_no_earlier_stamp_gives_sd622() {
    for profile in ["standard", "strict"] {
        let r = line_pr(profile);
        r.write("reports/r.txt", LINE_REPORT);
        age_tracked(&r);
        set_time(&r, "reports/r.txt", 10);
        // The edit is the newest file of the code tree.
        r.write("src/valves.py", "x = 2\n");
        set_time(&r, "src/valves.py", 20);
        let (code, out, err) = r.run(&["evidence", "stamp"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        assert!(
            err.contains("reused file src/valves.py"),
            "{profile}: {err}"
        );
        assert!(
            r.read("reports/r.txt.stamp")
                .contains("reused file src/valves.py"),
            "{profile}"
        );
        let (code, out) = check(&r, &[]);
        let found = lines(&out, "SD622");
        assert_eq!(found.len(), 1, "{profile}: {out}");
        assert!(found[0].contains(": warning SD622 "), "{profile}: {out}");
        assert!(
            found[0].contains("reused file src/valves.py"),
            "{profile}: {out}"
        );
        // The report still counts: no SD613 and no SD614. A warning gives code 0.
        assert!(!has(&out, "SD613") && !has(&out, "SD614"), "{out}");
        if profile == "standard" {
            assert_eq!(code, 0, "{out}");
        }
    }
}

#[test]
fn a_plain_stamp_of_an_old_report_gives_sd622() {
    let r = line_pr("standard");
    r.write("reports/r.txt", LINE_REPORT);
    stamp(&r);
    let first = stamp_tree(&r, "reports/r.txt");
    // The code changes. The report is no newer than its stamp, and no file of
    // the code tree is newer than the report: only the earlier stamp shows it.
    age_tracked(&r);
    r.write("src/valves.py", "x = 2\n");
    set_time(&r, "src/valves.py", 5);
    set_time(&r, "reports/r.txt", 10);
    set_time(&r, "reports/r.txt.stamp", 20);
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(err.contains(&format!("reused stamp {first}")), "{err}");
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD622");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains(&format!("reused stamp {first}")), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn the_documented_hook_gives_no_sd622() {
    // Guard: the tests write the report after the edit, then the stamp runs.
    let r = line_pr("standard");
    r.write("reports/r.txt", LINE_REPORT);
    stamp(&r);
    age_tracked(&r);
    set_time(&r, "reports/r.txt", 10);
    set_time(&r, "reports/r.txt.stamp", 20);
    r.write("src/valves.py", "x = 2\n");
    set_time(&r, "src/valves.py", 30);
    let hook = format!(
        "{} && '{}' evidence stamp",
        write_report("reports/r.txt"),
        BIN
    );
    let out = std::process::Command::new("sh")
        .args(["-c", &hook])
        .current_dir(&r.dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    assert!(!err.contains("reused"), "{err}");
    assert!(!r.read("reports/r.txt.stamp").contains("reused"));
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD622") && !has(&out, "SD614"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_deterministic_report_gives_no_sd622() {
    // Guard of the compare of times in R1: a new run writes the same bytes.
    let r = line_pr("standard");
    r.write("reports/r.txt", LINE_REPORT);
    stamp(&r);
    age_tracked(&r);
    r.write("src/valves.py", "x = 2\n");
    set_time(&r, "src/valves.py", 5);
    set_time(&r, "reports/r.txt.stamp", 20);
    // The same bytes again, and a time that is later than the stamp.
    r.write("reports/r.txt", LINE_REPORT);
    set_time(&r, "reports/r.txt", 30);
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!err.contains("reused"), "{err}");
    let (_, out) = check(&r, &[]);
    assert!(!has(&out, "SD622"), "{out}");
}

#[test]
fn a_stamp_of_version_1_gives_no_sd622() {
    // Guard: 0.8.2 reads version 1 as a plain stamp with no `reused` line.
    let r = line_pr("standard");
    r.write("reports/r.txt", LINE_REPORT);
    stamp(&r);
    let text = r.read("reports/r.txt.stamp");
    let keep: Vec<&str> = text
        .lines()
        .filter(|l| l.starts_with("tree ") || l.starts_with("report "))
        .collect();
    r.write(
        "reports/r.txt.stamp",
        &format!("spec-dna-stamp 1\n{}\n", keep.join("\n")),
    );
    // A file of the code tree is newer than the report, but a read of the
    // stamp makes no such compare.
    age_tracked(&r);
    set_time(&r, "reports/r.txt", 10);
    set_time(&r, "src/valves.py", 20);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD622") && !has(&out, "SD615"), "{out}");
    assert!(!has(&out, "SD614") && !has(&out, "SD613"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn sd622_is_off_in_lite() {
    // Guard: the code is off in `lite`, and the stamp still warns on stderr.
    let r = line_pr("lite");
    r.write("reports/r.txt", LINE_REPORT);
    age_tracked(&r);
    set_time(&r, "reports/r.txt", 10);
    set_time(&r, "src/valves.py", 20);
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD622"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_rule_makes_sd622_an_error_and_a_rule_turns_it_off() {
    // Before the fix, the rule names no code: a configuration error.
    let setup = |rules: &str| {
        let r = pr_with(
            "standard",
            rules,
            REPORTS,
            &[("tests/test_valves.py", PY_TEST)],
        );
        r.write("reports/r.txt", LINE_REPORT);
        age_tracked(&r);
        set_time(&r, "reports/r.txt", 10);
        r.write("src/valves.py", "x = 2\n");
        set_time(&r, "src/valves.py", 20);
        let (code, out, err) = r.run(&["evidence", "stamp"]);
        assert_eq!(code, 0, "{out}{err}");
        r
    };
    let r = setup("SD622 = \"error\"\n");
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD622");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains(": error SD622 "), "{out}");
    assert_eq!(code, 1, "{out}");
    // The group `reports` sets it too, and `off` hides it.
    let r = setup("reports = \"off\"\n");
    let (_, out) = check(&r, &[]);
    assert!(!has(&out, "SD622"), "{out}");
}

#[test]
fn evidence_stamp_json_gives_the_field_reused() {
    let r = line_pr("standard");
    r.write("reports/r.txt", LINE_REPORT);
    age_tracked(&r);
    set_time(&r, "reports/r.txt", 10);
    let (code, out, err) = r.run(&["evidence", "stamp", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("\"reused\":null"), "{out}");
    r.write("src/valves.py", "x = 2\n");
    set_time(&r, "src/valves.py", 20);
    // With the first stamp, R1 would name it: R2 is the case of this test.
    std::fs::remove_file(r.dir.join("reports/r.txt.stamp")).unwrap();
    let (code, out, err) = r.run(&["evidence", "stamp", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("\"reused\":\"file src/valves.py\""), "{out}");
}

#[test]
fn evidence_run_writes_a_stamp_of_the_kind_run_and_the_report_is_fresh() {
    let r = line_pr("standard");
    let (code, out, err) = run_sh(&r, &write_report("reports/r.txt"));
    assert_eq!(code, 0, "{out}{err}");
    let stamp_text = r.read("reports/r.txt.stamp");
    assert_eq!(stamp_text.lines().next(), Some("spec-dna-stamp 2"));
    assert!(stamp_text.contains("\nkind run\n"), "{stamp_text}");
    assert!(stamp_text.contains("\nexit 0\n"), "{stamp_text}");
    assert!(
        stamp_text.contains("\ncommand sh -c mkdir -p reports; printf "),
        "{stamp_text}"
    );
    let tree = stamp_tree(&r, "reports/r.txt");
    assert!(out.starts_with("ran `sh` (exit 0) at tree "), "{out}");
    assert!(
        out.contains(&format!(
            "at tree {tree}; stamped 1 report(s): 1 pass, 0 fail, 0 skip"
        )),
        "{out}"
    );
    let (code, out) = check(&r, &[]);
    assert!(
        !has(&out, "SD613") && !has(&out, "SD614") && !has(&out, "SD615"),
        "{out}"
    );
    assert!(!has(&out, "SD622"), "{out}");
    assert_eq!(code, 0, "{out}");
    // A code edit makes the report stale, as for a plain stamp.
    r.write("src/valves.py", "x = 2\n");
    let (code, out) = check(&r, &[]);
    assert!(has(&out, "SD614"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn evidence_run_gives_the_arguments_after_the_double_dash_to_the_program() {
    let r = line_pr("standard");
    let script = format!(
        "{}; test \"$1\" = --json && test \"$2\" = --all",
        write_report("reports/r.txt")
    );
    let (code, out, err) = r.run(&[
        "evidence", "run", "--", "sh", "-c", &script, "sh", "--json", "--all",
    ]);
    assert_eq!(code, 0, "{out}{err}");
    // The flags are the flags of the program: the output is the text output.
    assert!(out.starts_with("ran `sh` (exit 0)"), "{out}");
}

#[test]
fn a_program_that_exits_with_1_gets_a_stamp_with_exit_1_and_evidence_run_exits_with_1() {
    let r = line_pr("standard");
    let script = format!("{}; exit 1", write_report("reports/r.txt"));
    let (code, out, err) = run_sh(&r, &script);
    assert_eq!(code, 1, "{out}{err}");
    let stamp_text = r.read("reports/r.txt.stamp");
    assert!(stamp_text.contains("\nkind run\n"), "{stamp_text}");
    assert!(stamp_text.contains("\nexit 1\n"), "{stamp_text}");
    assert!(err.contains("exit code 1"), "{err}");
    assert!(out.contains("(exit 1)"), "{out}");
}

#[test]
fn a_program_that_edits_a_tracked_code_file_gives_exit_1_and_no_stamp() {
    let r = line_pr("standard");
    r.write("reports/r.txt", LINE_REPORT);
    stamp(&r);
    let before = r.read("reports/r.txt.stamp");
    set_time(&r, "reports/r.txt", 10);
    let script = format!("echo y >> src/valves.py; {}", write_report("reports/r.txt"));
    let (code, out, err) = run_sh(&r, &script);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("tree"), "{err}");
    assert_eq!(r.read("reports/r.txt.stamp"), before);
    // The same with a report that has no earlier stamp: no stamp appears.
    let r = line_pr("standard");
    let (code, out, err) = run_sh(&r, &script);
    assert_eq!(code, 1, "{out}{err}");
    assert!(!r.dir.join("reports/r.txt.stamp").exists());
}

#[test]
fn a_program_that_writes_no_report_gives_exit_1_and_keeps_the_old_stamp() {
    let r = line_pr("standard");
    r.write("reports/r.txt", LINE_REPORT);
    stamp(&r);
    set_time(&r, "reports/r.txt", 10);
    let before = r.read("reports/r.txt.stamp");
    let (code, out, err) = run_sh(&r, ":");
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("no report"), "{err}");
    assert_eq!(r.read("reports/r.txt.stamp"), before);
    // After an edit of code, the old report is stale (SD614).
    r.write("src/valves.py", "x = 2\n");
    let (code, out) = check(&r, &[]);
    assert!(has(&out, "SD614"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_program_that_writes_the_same_bytes_again_gets_a_new_stamp() {
    let r = line_pr("standard");
    r.write("reports/r.txt", LINE_REPORT);
    stamp(&r);
    let plain = r.read("reports/r.txt.stamp");
    assert!(plain.contains("\nkind plain\n"), "{plain}");
    // The old time differs from the time of a new write, whatever the clock.
    set_time(&r, "reports/r.txt", 10);
    let (code, out, err) = run_sh(&r, &write_report("reports/r.txt"));
    assert_eq!(code, 0, "{out}{err}");
    let run = r.read("reports/r.txt.stamp");
    assert!(run.contains("\nkind run\n"), "{run}");
}

#[test]
fn evidence_run_json_gives_the_fields_exit_and_kept() {
    let r = line_pr("standard");
    r.write("reports/old.txt", LINE_REPORT);
    set_time(&r, "reports/old.txt", 10);
    let (code, out, err) = run_sh(&r, &write_report("reports/new.txt"));
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("kept reports/old.txt: the run did not write it"),
        "{out}"
    );
    assert!(r.dir.join("reports/new.txt.stamp").exists());
    assert!(!r.dir.join("reports/old.txt.stamp").exists());
    // The program shares stdout, so the JSON is the last line.
    let (code, out, err) = r.run(&[
        "evidence",
        "run",
        "--json",
        "--",
        "sh",
        "-c",
        &write_report("reports/new.txt"),
    ]);
    assert_eq!(code, 0, "{out}{err}");
    let last = out.lines().last().unwrap();
    assert!(last.contains("\"stamped\":1"), "{last}");
    assert!(last.contains("\"exit\":0"), "{last}");
    assert!(last.contains("\"kept\":[\"reports/old.txt\"]"), "{last}");
}

#[test]
fn evidence_run_refuses_a_bad_command_line_or_a_bad_start() {
    let r = line_pr("standard");
    // No `--`, and no program after it: usage, exit code 2.
    for args in [&["evidence", "run"][..], &["evidence", "run", "--"][..]] {
        let (code, out, err) = r.run(args);
        assert_eq!(code, 2, "{args:?}: {out}{err}");
    }
    // Another command keeps the old error for `--`.
    let (code, _, err) = r.run(&["check", "--"]);
    assert_eq!(code, 2, "{err}");
    // A program that cannot start: exit code 4.
    let (code, out, err) = r.run(&["evidence", "run", "--", "/nonexistent/program"]);
    assert_eq!(code, 4, "{out}{err}");
    // A program that a signal ends: exit code 1, and no stamp.
    let script = format!("{}; kill -9 $$", write_report("reports/r.txt"));
    let (code, out, err) = run_sh(&r, &script);
    assert_eq!(code, 1, "{out}{err}");
    assert!(!r.dir.join("reports/r.txt.stamp").exists());
}

// `evidence run` with no key (rules 1 and 2 of the change `wrapper-and-notes`):
// a wrapper keeps its exit code, and nothing gets a stamp.

const NOTHING_STAMPED: &str = "spec-dna: warning: `evidence run` stamped nothing: `[evidence] reports` in spec-dna.toml is absent or empty; set it to the globs of the report files (docs/guides/change.md#turn-the-reports-on-in-2-pull-requests)";

/// A project with an absent key, and one with an empty list. Each has a report
/// file that no run may stamp.
fn no_key_projects() -> [Repo; 2] {
    ["", "[evidence]\nreports = []\n\n"].map(|evidence| {
        let r = Repo::with_config(&format!(
            "{evidence}[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
        ));
        r.write(".gitignore", "reports/\n");
        r.commit("base");
        r.write("reports/r.txt", LINE_REPORT);
        r
    })
}

#[test]
fn with_no_reports_key_evidence_run_runs_the_program_and_stamps_nothing() {
    for r in no_key_projects() {
        for exit in [0, 7, 255] {
            let (code, out, err) = run_sh(&r, &format!("echo out; echo bad >&2; exit {exit}"));
            assert_eq!(code, exit, "{out}{err}");
            assert_eq!(out, "out\n", "{err}");
            // The warning comes after the program ends.
            assert_eq!(err, format!("bad\n{NOTHING_STAMPED}\n"));
        }
        // No shell: the program gets each argument as it is.
        let (code, out, err) = r.run(&["evidence", "run", "--", "echo", "$HOME *", "--json"]);
        assert_eq!((code, out.as_str()), (0, "$HOME * --json\n"), "{err}");
        assert!(!r.dir.join("reports/r.txt.stamp").exists());
        // The program may change the code tree: no tree is computed.
        let (code, out, err) = run_sh(&r, "touch made-by-the-run");
        assert_eq!(code, 0, "{out}{err}");
    }
}

#[test]
fn with_no_reports_key_evidence_run_json_has_no_tree() {
    for r in no_key_projects() {
        let (code, out, err) = r.run(&[
            "evidence",
            "run",
            "--json",
            "--",
            "sh",
            "-c",
            "printf out; exit 7",
        ]);
        assert_eq!(code, 7, "{out}{err}");
        assert_eq!(
            out,
            "out\n{\"stamped\":0,\"tree\":null,\"exit\":7,\"pass\":0,\"fail\":0,\"skip\":0,\"reports\":[],\"kept\":[]}\n"
        );
        assert_eq!(err, format!("{NOTHING_STAMPED}\n"));
    }
}

#[test]
fn with_no_reports_key_evidence_run_keeps_the_codes_of_a_signal_and_of_a_bad_start() {
    let [r, _] = no_key_projects();
    // A signal: exit code 1, with the warning, and no object.
    let (code, out, err) = r.run(&["evidence", "run", "--json", "--", "sh", "-c", "kill -9 $$"]);
    assert_eq!(code, 1, "{out}{err}");
    assert_eq!(out, "", "{err}");
    assert!(err.contains(NOTHING_STAMPED), "{err}");
    // A program that cannot start: exit code 4, and no warning.
    let (code, out, err) = r.run(&["evidence", "run", "--", "/nonexistent/program"]);
    assert_eq!(code, 4, "{out}{err}");
    assert!(!err.contains("stamped nothing"), "{err}");
}

/// Guard: `stamp` runs no program, so it keeps exit code 3 and its message.
#[test]
fn with_no_reports_key_evidence_stamp_names_the_guard_of_a_wrapper() {
    for r in no_key_projects() {
        let (code, out, err) = r.run(&["evidence", "stamp"]);
        assert_eq!(code, 3, "{out}{err}");
        let want = "`evidence stamp` needs `[evidence] reports` in spec-dna.toml: set it to the globs of the report files. Until the key is set, a wrapper such as a CI step or a `make` target runs the test command alone, with the guard `grep -q '^reports *= *\\[ *\"' spec-dna.toml` (docs/guides/change.md#turn-the-reports-on-in-2-pull-requests)";
        assert!(err.contains(want), "{err}");
        assert!(!r.dir.join("reports/r.txt.stamp").exists());
    }
}

#[test]
fn evidence_run_refuses_a_report_that_git_tracks_before_it_starts_the_program() {
    let r = pr(
        "standard",
        "reports = [\"out/*\"]\n",
        &[("tests/test_valves.py", PY_TEST)],
    );
    r.write("out/r.txt", LINE_REPORT);
    r.commit("report");
    let (code, out, err) = run_sh(&r, "touch ran");
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("git tracks"), "{err}");
    assert!(!r.dir.join("ran").exists(), "the program started");
}

#[test]
fn evidence_run_json_is_the_last_line_when_the_program_ends_no_line() {
    let r = line_pr("standard");
    // The program writes a text with no end of line, then the report.
    let script = format!("printf 'no end of line'; {}", write_report("reports/r.txt"));
    let (code, out, err) = r.run(&["evidence", "run", "--json", "--", "sh", "-c", &script]);
    assert_eq!(code, 0, "{out}{err}");
    let last = out.lines().last().unwrap();
    assert!(last.starts_with("{\"stamped\":1,"), "{out:?}");
    assert!(last.ends_with('}'), "{out:?}");
    assert!(!last.contains("no end of line"), "{out:?}");
}

/// A change in the state of `finish`: the folder of the change is still there, the
/// test is on the branch, and one report with a plain stamp that says "reused".
fn finish_with_a_reused_report(rules: &str) -> Repo {
    let r = Repo::with_config(&config_with("standard", rules, REPORTS));
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", VALVES);
    r.write("src/valves.py", "x = 1\n");
    r.write(
        &format!("{FOLDER}/intent.md"),
        "---\nstatus: accepted\nclass: higher-risk\n---\n# Dose\n\n## Intent\n\nFlush the line.\n",
    );
    r.write(
        &format!("{FOLDER}/plan.md"),
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
    );
    r.write(
        &format!("{FOLDER}/spec.md"),
        &format!("---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- ADD {TAG}: The controller SHALL flush the line.\n"),
    );
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write("tests/test_valves.py", PY_TEST);
    r.commit("test");
    r.write(
        "reports/junit.xml",
        &junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", "")],
        ),
    );
    age_tracked(&r);
    set_time(&r, "reports/junit.xml", 10);
    set_time(&r, "tests/test_valves.py", 20);
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(err.contains("reused file tests/test_valves.py"), "{err}");
    r
}

#[test]
fn finish_prints_sd622_as_a_warning_and_goes_on() {
    let r = finish_with_a_reused_report("");
    let (code, out, err) = r.run(&["finish", "dose", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        err.contains("warning SD622") && err.contains("reused file tests/test_valves.py"),
        "{err}"
    );
}

#[test]
fn finish_stops_on_sd622_where_a_rule_makes_it_an_error() {
    let r = finish_with_a_reused_report("SD622 = \"error\"\n");
    let (code, out, err) = r.run(&["finish", "dose", "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("step 5"), "{err}");
    assert!(err.contains("evidence run"), "{err}");
    assert!(out.contains("SD622"), "{out}");
    assert!(r.dir.join(FOLDER).exists());
}

// SD623: a `covers:` tag above a group (design 0.8.2, D106, #152).

/// A test file with a tag above the group `Valves`, and a second tag above the
/// first test of the group. The group holds 2 tests.
const GROUP_AND_TEST_TAG: &str = "// covers: requirements/valves#flush\ndescribe('Valves', () => {\n  // covers: requirements/valves#flush\n  it('closes on timeout', () => {\n    expect(1).toBe(1);\n  });\n  it('opens on demand', () => {\n    expect(1).toBe(1);\n  });\n});\n";

/// The report of the 2 cases of the group, both passed.
fn group_cases() -> String {
    junit(
        "runner",
        &[
            ("tests/valves.test.ts", "Valves > closes on timeout", ""),
            ("tests/valves.test.ts", "Valves > opens on demand", ""),
        ],
    )
}

/// A pull request with a test file and the report of `group_cases`, stamped.
fn group_pr(profile: &str, rules: &str, text: &str) -> Repo {
    let r = pr_with(profile, rules, REPORTS, &[("tests/valves.test.ts", text)]);
    r.write("reports/r.xml", &group_cases());
    stamp(&r);
    r
}

#[test]
fn a_tag_above_a_group_gives_sd623_on_the_line_of_the_tag() {
    for profile in ["standard", "strict"] {
        let r = group_pr(profile, "", GROUP_AND_TEST_TAG);
        let (code, out) = check(&r, &[]);
        let found = lines(&out, "SD623");
        assert_eq!(found.len(), 1, "{profile}: {out}");
        assert!(
            found[0].starts_with("tests/valves.test.ts:1: warning SD623 tag-above-group: "),
            "{}",
            found[0]
        );
        // The message names the head of the group and the fix. The other tag
        // proves the requirement, so no other code speaks of it.
        assert!(
            found[0].contains("the tag stands above the group `describe('Valves'` and binds no test case; put the tag above each test of the group, or add one tag with case:\"<name>\" for each case of a test that a loop declares"),
            "{}",
            found[0]
        );
        assert!(!has(&out, "SD616") && !has(&out, "SD617"), "{out}");
        // A warning does not fail the run.
        assert_eq!(code, 0, "{profile}: {out}");
    }
}

#[test]
fn a_requirement_whose_only_tag_is_the_group_tag_gives_sd616_with_the_reason_group_and_sd623() {
    // `close` is an active requirement of the tree, and not of a change.
    let only = GROUP_AND_TEST_TAG
        .replace("valves#flush", "valves#close")
        .replacen("  // covers: requirements/valves#close\n", "", 1);
    let r = group_pr("standard", "", &only);
    let (_, out) = check(&r, &["--all"]);
    let unproven = lines(&out, "SD616");
    assert_eq!(unproven.len(), 1, "{out}");
    assert!(unproven[0].contains("stands above a group"), "{out}");
    let found = lines(&out, "SD623");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].starts_with("tests/valves.test.ts:1:"),
        "{}",
        found[0]
    );
    // A requirement of the change with only the group tag: SD617 and SD623.
    let only = GROUP_AND_TEST_TAG.replacen("  // covers: requirements/valves#flush\n", "", 1);
    let r = group_pr("standard", "", &only);
    let (_, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD617").len(), 1, "{out}");
    assert_eq!(lines(&out, "SD623").len(), 1, "{out}");
}

#[test]
fn a_tag_above_a_test_gives_no_sd623() {
    let text = "// covers: requirements/valves#flush\nit('closes on timeout', () => {\n  expect(1).toBe(1);\n});\n";
    let r = pr("strict", REPORTS, &[("tests/valves.test.ts", text)]);
    r.write(
        "reports/r.xml",
        &junit(
            "runner",
            &[("tests/valves.test.ts", "closes on timeout", "")],
        ),
    );
    stamp(&r);
    let (_, out) = check(&r, &[]);
    assert!(!has(&out, "SD623"), "{out}");
    // A tag above no test is SD617, not SD623.
    let text = "// covers: requirements/valves#flush\nimport { it } from 'vitest'\n";
    let r = pr("strict", REPORTS, &[("tests/valves.test.ts", text)]);
    r.write("reports/r.xml", &group_cases());
    stamp(&r);
    let (_, out) = check(&r, &[]);
    assert!(!has(&out, "SD623"), "{out}");
}

#[test]
fn sd623_needs_the_reports_and_is_off_in_lite() {
    // Without `--reports`, no report is read, and no tag is bound.
    let r = group_pr("standard", "", GROUP_AND_TEST_TAG);
    let (_, out, err) = r.run(&["check", "--base", "main", "--all"]);
    assert!(!has(&format!("{out}{err}"), "SD623"), "{out}{err}");
    // `lite` gives no SD623.
    let r = group_pr("lite", "", GROUP_AND_TEST_TAG);
    let (code, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD623"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_rule_makes_sd623_an_error_or_turns_it_off() {
    let r = group_pr("standard", "SD623 = \"error\"\n", GROUP_AND_TEST_TAG);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD623");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains(": error SD623 "), "{}", found[0]);
    assert_eq!(code, 1, "{out}");
    // The group `reports` turns it on in `lite`, and off in `standard`.
    let r = group_pr("lite", "reports = \"warning\"\n", GROUP_AND_TEST_TAG);
    let (_, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD623").len(), 1, "{out}");
    let r = group_pr("standard", "SD623 = \"off\"\n", GROUP_AND_TEST_TAG);
    let (_, out) = check(&r, &[]);
    assert!(!has(&out, "SD623"), "{out}");
}

/// A change in the state of `finish`: the test file has a tag above a class and a
/// tag above its test, and the report is fresh.
fn finish_with_a_group_tag(rules: &str) -> Repo {
    let r = Repo::with_config(&config_with("standard", rules, REPORTS));
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", VALVES);
    r.write("src/valves.py", "x = 1\n");
    r.write(
        &format!("{FOLDER}/intent.md"),
        "---\nstatus: accepted\nclass: higher-risk\n---\n# Dose\n\n## Intent\n\nFlush the line.\n",
    );
    r.write(
        &format!("{FOLDER}/plan.md"),
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
    );
    r.write(
        &format!("{FOLDER}/spec.md"),
        &format!("---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- ADD {TAG}: The controller SHALL flush the line.\n"),
    );
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.write(
        "tests/test_valves.py",
        "# covers: requirements/valves#flush\nclass TestValves:\n    # covers: requirements/valves#flush\n    def test_closes_on_timeout(self):\n        assert True\n",
    );
    r.commit("test");
    r.write("reports/junit.xml", LINE_REPORT);
    stamp(&r);
    r
}

#[test]
fn finish_prints_sd623_as_a_warning_and_goes_on() {
    let r = finish_with_a_group_tag("");
    let (code, out, err) = r.run(&["finish", "dose", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(
        all.contains("warning SD623 tag-above-group: tests/test_valves.py:1: the tag stands above the group `class TestValves`"),
        "{all}"
    );
}

#[test]
fn finish_stops_on_sd623_where_a_rule_makes_it_an_error() {
    let r = finish_with_a_group_tag("SD623 = \"error\"\n");
    let (code, out, err) = r.run(&["finish", "dose", "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(format!("{out}{err}").contains("SD623"), "{out}{err}");
    assert!(r.dir.join(FOLDER).exists());
}

// SD626: a test file with a `covers:` tag that no report names.

/// The tags of a shell test: the file has no test that a report can name.
const SH_TAGS: &str = "#!/bin/sh\n# covers: requirements/valves#close\n# covers: requirements/valves#flush\nset -e\ntest 1 = 1\n";

/// The pytest file that proves `close` and `flush`, and that the report names.
const PY_PROOF: &str = "# covers: requirements/valves#flush\n# covers: requirements/valves#close\ndef test_closes_on_timeout():\n    assert True\n";

/// The report of the pytest file only.
fn py_report() -> String {
    junit(
        "pytest",
        &[("tests.test_valves", "test_closes_on_timeout", "")],
    )
}

/// A pull request with the pytest file and the shell test. The report `name`
/// holds `text`, and it is stamped.
fn shell_pr_with_report(profile: &str, rules: &str, name: &str, text: &str) -> Repo {
    let r = pr_with(
        profile,
        rules,
        REPORTS,
        &[
            ("tests/test_valves.py", PY_PROOF),
            ("tests/valve.sh", SH_TAGS),
        ],
    );
    r.write(&format!("reports/{name}"), text);
    stamp(&r);
    r
}

/// Like `shell_pr_with_report`, with the report of the pytest file only.
fn shell_pr(profile: &str, rules: &str) -> Repo {
    shell_pr_with_report(profile, rules, "junit.xml", &py_report())
}

#[test]
fn a_tag_file_that_no_report_names_gives_one_sd626_with_its_requirements() {
    for profile in ["standard", "strict"] {
        let r = shell_pr(profile, "");
        for extra in [&[][..], &["--all"][..]] {
            let (code, out) = check(&r, extra);
            let found = lines(&out, "SD626");
            assert_eq!(found.len(), 1, "{profile} {extra:?}: {out}");
            assert!(
                found[0].starts_with("tests/valve.sh:2: warning SD626 tag-file-without-report: "),
                "{}",
                found[0]
            );
            assert!(
                found[0].contains("`requirements/valves#close`, `requirements/valves#flush`"),
                "{}",
                found[0]
            );
            assert!(
                found[0].contains("make the tests of the file write a report")
                    && found[0].contains("verified-by"),
                "{}",
                found[0]
            );
            // The other tags prove the requirements, so no other code speaks.
            assert!(!has(&out, "SD616") && !has(&out, "SD617"), "{out}");
            assert_eq!(code, 0, "{profile} {extra:?}: {out}");
        }
    }
}

#[test]
fn a_tag_file_that_a_report_names_gives_no_sd626() {
    // A case with the path of the file as its `classname`.
    let both = junit(
        "runner",
        &[
            ("tests.test_valves", "test_closes_on_timeout", ""),
            ("tests/valve.sh", "valve", ""),
        ],
    );
    let r = shell_pr_with_report("standard", "", "junit.xml", &both);
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD626"), "{out}");
    // A case of the line format, with the path of the file.
    let lines_report = "spec-dna-report 1\npass\ttests/test_valves.py\ttest_closes_on_timeout\npass\ttests/valve.sh\tvalve\n";
    let r = shell_pr_with_report("standard", "", "r.txt", lines_report);
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD626"), "{out}");
    // A case with a `file` of a built file and the path of the tag file as its
    // `classname`: the `classname` names the tag file too.
    let built = "<?xml version=\"1.0\"?><testsuites><testsuite name=\"s\" tests=\"2\"><testcase classname=\"tests.test_valves\" name=\"test_closes_on_timeout\"/><testcase classname=\"tests/valve.sh\" name=\"check\" file=\"dist/tests/valve.js\"/></testsuite></testsuites>";
    let r = shell_pr_with_report("standard", "", "junit.xml", built);
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD626"), "{out}");
    // A case with the base name of the file as its `classname`.
    let base = junit(
        "runner",
        &[
            ("tests.test_valves", "test_closes_on_timeout", ""),
            ("valve.sh", "check", ""),
        ],
    );
    let r = shell_pr_with_report("standard", "", "junit.xml", &base);
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD626"), "{out}");
    // A case with one word as its `classname`: the word is the stem of the file.
    let word = junit(
        "runner",
        &[
            ("tests.test_valves", "test_closes_on_timeout", ""),
            ("valve", "check", ""),
        ],
    );
    let r = shell_pr_with_report("standard", "", "junit.xml", &word);
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD626"), "{out}");
    // A file that a report names, where no case binds to the tag: SD616 or SD617
    // say it, and SD626 does not double them.
    let r = pr(
        "standard",
        REPORTS,
        &[(
            "tests/valve.sh",
            "#!/bin/sh\n# covers: requirements/valves#close\ntrue\n",
        )],
    );
    r.write(
        "reports/junit.xml",
        &junit("runner", &[("tests/valve.sh", "valve", "")]),
    );
    stamp(&r);
    let (_, out) = check(&r, &["--all"]);
    assert_eq!(lines(&out, "SD616").len(), 1, "{out}");
    assert!(!has(&out, "SD626"), "{out}");
}

#[test]
fn a_tag_file_whose_tag_binds_a_case_gives_no_sd626() {
    // The case has a title as its `classname`, so it names no file. It binds
    // the test under the tag by its name, so the tag is not unbound.
    let text = "// covers: requirements/valves#close\nit('closes on timeout', () => {\n  expect(1).toBe(1);\n});\n";
    let r = pr("standard", REPORTS, &[("tests/valves.test.ts", text)]);
    r.write(
        "reports/r.xml",
        &junit("runner", &[("closes on timeout", "closes on timeout", "")]),
    );
    stamp(&r);
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD626"), "{out}");
    // The same file, with a report that holds no case of its test: SD626.
    let r = pr("standard", REPORTS, &[("tests/valves.test.ts", text)]);
    r.write(
        "reports/r.xml",
        &junit("runner", &[("another test", "another test", "")]),
    );
    stamp(&r);
    let (_, out) = check(&r, &["--all"]);
    assert_eq!(lines(&out, "SD626").len(), 1, "{out}");
}

/// The document `valves` where `close` and, with `both`, `flush` have a
/// `verified-by`.
fn guarded_valves(both: bool) -> String {
    let by = " <!-- verified-by: tests/test_other.py -->";
    format!(
        "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **close**: The controller SHALL close the valve in 5 seconds.{by}\n- **open**: The controller SHALL open the valve in 5 seconds.\n- **flush**: The controller SHALL flush the line.{}\n",
        if both { by } else { "" }
    )
}

#[test]
fn a_tag_file_with_a_verified_by_requirement_gives_no_sd626_for_it() {
    // Both requirements have a `verified-by`: the file has nothing to prove.
    let r = shell_pr("standard", "");
    r.write("docs/requirements/valves.md", &guarded_valves(true));
    r.commit("verified");
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD626"), "{out}");
    // Only `close` has one: the message names `flush` alone.
    let r = shell_pr("standard", "");
    r.write("docs/requirements/valves.md", &guarded_valves(false));
    r.commit("verified");
    let (_, out) = check(&r, &["--all"]);
    let found = lines(&out, "SD626");
    assert_eq!(found.len(), 1, "{out}");
    assert!(
        found[0].contains("`requirements/valves#flush`")
            && !found[0].contains("requirements/valves#close"),
        "{}",
        found[0]
    );
}

#[test]
fn a_tag_file_needs_the_reports_and_a_fresh_report_for_sd626() {
    // Without `--reports`, no report is read.
    let r = shell_pr("standard", "");
    let (_, out, err) = r.run(&["check", "--base", "main", "--all"]);
    assert!(!has(&format!("{out}{err}"), "SD626"), "{out}{err}");
    // With no stamp, no report is fresh: SD613 says so, and SD626 is silent.
    let r = pr("standard", REPORTS, &[("tests/valve.sh", SH_TAGS)]);
    r.write("reports/junit.xml", &py_report());
    let (_, out) = check(&r, &["--all"]);
    assert!(has(&out, "SD613"), "{out}");
    assert!(!has(&out, "SD626"), "{out}");
    // With no key, nothing reads the reports.
    let r = pr("standard", "", &[("tests/valve.sh", SH_TAGS)]);
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD626"), "{out}");
}

#[test]
fn a_rule_turns_the_tag_file_code_on_off_or_into_an_error() {
    // `lite` gives no SD626, and the group `reports` turns it on there.
    let r = shell_pr("lite", "");
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD626"), "{out}");
    let r = shell_pr("lite", "reports = \"warning\"\n");
    let (_, out) = check(&r, &["--all"]);
    assert_eq!(lines(&out, "SD626").len(), 1, "{out}");
    let r = shell_pr("standard", "SD626 = \"off\"\n");
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD626"), "{out}");
    let r = shell_pr("standard", "SD626 = \"error\"\n");
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD626");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains(": error SD626 "), "{}", found[0]);
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_tag_file_is_new_in_the_diff_mode_only_where_the_diff_touches_it() {
    // The branch `next` starts after the pull request, so the base has the
    // shell test. A Markdown file is no part of the code tree: the stamp holds.
    let r = shell_pr("standard", "");
    r.git(&["checkout", "-q", "-b", "next"]);
    r.write(
        "docs/requirements/valves.md",
        &format!("{VALVES}{FLUSH}\nA note.\n"),
    );
    r.commit("notes");
    let run = |extra: &[&str]| {
        let mut args = vec!["check", "--reports", "--base", "feature"];
        args.extend(extra);
        let (code, out, err) = r.run(&args);
        (code, format!("{out}{err}"))
    };
    let (_, out) = run(&[]);
    assert!(!has(&out, "SD626"), "{out}");
    assert!(out.contains("0 new warnings"), "{out}");
    assert!(out.contains("1 warning in total"), "{out}");
    let (_, out) = run(&["--all"]);
    assert_eq!(lines(&out, "SD626").len(), 1, "{out}");
    // A commit that touches the shell test makes the finding new.
    r.write("tests/valve.sh", &format!("{SH_TAGS}true\n"));
    r.commit("touch");
    stamp(&r);
    let (_, out) = run(&[]);
    assert_eq!(lines(&out, "SD626").len(), 1, "{out}");
}

#[test]
fn a_tag_file_is_in_the_json_of_check() {
    let r = shell_pr("standard", "");
    let (_, out, err) = r.run(&["check", "--reports", "--base", "main", "--json"]);
    assert!(out.contains("\"SD626\""), "{out}{err}");
}

/// A change in the state of `finish`, with the test files `tests`. The report is
/// stamped. The test file `tests/test_valves.py` holds the proof.
fn finish_with_tests(rules: &str, tests: &[(&str, &str)]) -> Repo {
    let r = Repo::with_config(&config_with("standard", rules, REPORTS));
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", VALVES);
    r.write("src/valves.py", "x = 1\n");
    // A shell test of the base that the change does not touch.
    r.write(
        "tests/old.sh",
        "#!/bin/sh\n# covers: requirements/valves#close\ntrue\n",
    );
    r.write(
        &format!("{FOLDER}/intent.md"),
        "---\nstatus: accepted\nclass: higher-risk\n---\n# Dose\n\n## Intent\n\nFlush the line.\n",
    );
    r.write(
        &format!("{FOLDER}/plan.md"),
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/valves.py`\n- `tests/test_valves.py`\n- `tests/valve.sh`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
    );
    r.write(
        &format!("{FOLDER}/spec.md"),
        &format!("---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- ADD {TAG}: The controller SHALL flush the line.\n"),
    );
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    for (path, text) in tests {
        r.write(path, text);
    }
    r.commit("test");
    r.write("reports/junit.xml", LINE_REPORT);
    stamp(&r);
    r
}

#[test]
fn a_tag_file_prints_sd626_as_a_note_at_finish_and_goes_on() {
    let r = finish_with_tests(
        "",
        &[
            (
                "tests/test_valves.py",
                "# covers: requirements/valves#flush\ndef test_closes_on_timeout():\n    assert True\n",
            ),
            (
                "tests/valve.sh",
                "#!/bin/sh\n# covers: requirements/valves#flush\ntrue\n",
            ),
        ],
    );
    let (code, out, err) = r.run(&["finish", "dose", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(
        all.contains("warning SD626 tag-file-without-report: tests/valve.sh:2: no case of a fresh report names the test file"),
        "{all}"
    );
    // The note also names a file that the change does not touch.
    assert!(
        all.contains("warning SD626 tag-file-without-report: tests/old.sh:2: no case of a fresh report names the test file"),
        "{all}"
    );
}

#[test]
fn a_tag_file_is_new_where_a_change_of_the_configuration_turns_the_reports_on() {
    // The base has the shell test and no key. The branch adds the key alone, so
    // the diff touches no test file. The finding is new, because the change of
    // `spec-dna.toml` makes it.
    let base = config("standard", "");
    let r = Repo::with_config(&base);
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", VALVES);
    r.write("src/valves.py", "x = 1\n");
    r.write("tests/test_valves.py", PY_PROOF);
    r.write("tests/valve.sh", SH_TAGS);
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    let toml = r.read("spec-dna.toml");
    assert!(toml.contains("[evidence]\n"), "{toml}");
    r.write(
        "spec-dna.toml",
        &toml.replace("[evidence]\n", &format!("[evidence]\n{REPORTS}")),
    );
    r.commit("key");
    r.write("reports/junit.xml", &py_report());
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD626").len(), 1, "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_tag_file_with_a_case_tag_and_a_report_that_names_the_file_binds_and_gives_no_sd626() {
    // The way out of SD626 for a shell test: the report holds a case with the
    // path of the file, and the tag names the case.
    let tags = "#!/bin/sh\n# covers: requirements/valves#close case:\"valve\"\nset -e\ntrue\n";
    let r = pr_with(
        "standard",
        "",
        REPORTS,
        &[("tests/test_valves.py", PY_PROOF), ("tests/valve.sh", tags)],
    );
    r.write("reports/junit.xml", &py_report());
    r.write(
        "reports/lines.txt",
        "spec-dna-report 1\npass\ttests/valve.sh\tvalve\n",
    );
    stamp(&r);
    let (_, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD626"), "{out}");
    let (_, out, err) = r.run(&["show", "requirements/valves#close", "--reports"]);
    assert!(
        format!("{out}{err}").contains("tests/valve.sh:2 [passed valve]"),
        "{out}{err}"
    );
}

#[test]
fn finish_stops_on_sd626_where_a_rule_makes_it_an_error() {
    let r = finish_with_tests(
        "SD626 = \"error\"\n",
        &[
            (
                "tests/test_valves.py",
                "# covers: requirements/valves#flush\ndef test_closes_on_timeout():\n    assert True\n",
            ),
            (
                "tests/valve.sh",
                "#!/bin/sh\n# covers: requirements/valves#flush\ntrue\n",
            ),
        ],
    );
    let (code, out, err) = r.run(&["finish", "dose", "--dry-run"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(format!("{out}{err}").contains("SD626"), "{out}{err}");
    assert!(r.dir.join(FOLDER).exists());
}

/// A project with the pytest file and the shell test in the base, and the
/// configuration `base_config`. The branch `feature` starts at the base.
fn shell_base(base_config: &str) -> Repo {
    let r = Repo::with_config(base_config);
    r.write(".gitignore", "reports/\n");
    r.write("docs/requirements/valves.md", VALVES);
    r.write("src/valves.py", "x = 1\n");
    r.write("tests/test_valves.py", PY_PROOF);
    r.write("tests/valve.sh", SH_TAGS);
    r.commit_base_of_0_7_1("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r
}

#[test]
fn a_tag_file_is_new_where_a_change_of_the_configuration_raises_it_to_an_error() {
    // The branch edits `spec-dna.toml` only, and the shell test is untouched.
    let r = shell_base(&config("standard", REPORTS));
    let toml = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &toml.replace("SD608 = \"off\"\n", "SD608 = \"off\"\nSD626 = \"error\"\n"),
    );
    r.commit("rule");
    r.write("reports/junit.xml", &py_report());
    stamp(&r);
    let (code, out) = check(&r, &[]);
    let found = lines(&out, "SD626");
    assert_eq!(found.len(), 1, "{out}");
    assert!(found[0].contains(": error SD626 "), "{}", found[0]);
    assert!(out.contains("1 new error"), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_tag_file_is_not_new_where_a_change_of_the_configuration_ends_tree_exclude() {
    // The base keeps the shell test out of the code tree. The branch removes
    // that key only. The file gets a finding, and the finding is not new.
    let base = config(
        "standard",
        &format!("{REPORTS}tree-exclude = [\"**/*.md\", \"tests/valve.sh\"]\n"),
    );
    let r = shell_base(&base);
    let toml = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &toml.replace("tree-exclude = [\"**/*.md\", \"tests/valve.sh\"]\n", ""),
    );
    r.commit("tree");
    r.write("reports/junit.xml", &py_report());
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert!(!has(&out, "SD626"), "{out}");
    assert!(out.contains("0 new errors and 0 new warnings"), "{out}");
    assert_eq!(code, 0, "{out}");
    let (_, out) = check(&r, &["--all"]);
    assert_eq!(lines(&out, "SD626").len(), 1, "{out}");
}

#[test]
fn a_tag_file_out_of_the_tree_gives_no_sd626_and_no_sd616_where_another_tag_proves() {
    let evidence = format!("{REPORTS}tree-exclude = [\"**/*.md\", \"tests/valve.sh\"]\n");
    let r = pr(
        "standard",
        &evidence,
        &[
            ("tests/test_valves.py", PY_PROOF),
            ("tests/valve.sh", SH_TAGS),
        ],
    );
    r.write("reports/junit.xml", &py_report());
    stamp(&r);
    let (code, out) = check(&r, &["--all"]);
    assert!(!has(&out, "SD626") && !has(&out, "SD616"), "{out}");
    assert_eq!(code, 0, "{out}");
}

// Draft documents and the reports (design 0.9.0, D129): the reports do not
// check a requirement of a draft document, so a note gives the count.

const DRAFT_NOTE: &str =
    "note: 2 covered requirement(s) are in draft documents; the reports do not check them";

/// 2 documents with the status `status`, and tests with 3 full tags that name
/// 2 requirements: `close` has 2 tags. With `partial`, the tests have one
/// partial tag for `open` and no full tag.
fn drafts(profile: &str, status: &str, partial: bool) -> Repo {
    let r = draft_project(&config(profile, REPORTS), status, partial);
    r.write(
        "reports/junit.xml",
        &junit("pytest", &[("tests.test_valves", "test_closes", "")]),
    );
    stamp(&r);
    r
}

/// The project of `drafts` with the configuration `config`, and no report.
fn draft_project(config: &str, status: &str, partial: bool) -> Repo {
    let r = Repo::with_config(config);
    r.write(".gitignore", "reports/\n");
    r.write(
        "docs/requirements/valves.md",
        &VALVES.replace("status: active", &format!("status: {status}")),
    );
    r.write(
        "docs/requirements/pumps.md",
        &format!("---\nstatus: {status}\n---\n# Pumps\n\n## Requirements\n\n- **start**: The controller SHALL start the pump.\n"),
    );
    let tags = if partial {
        "# covers: partial requirements/valves#open\ndef test_opens():\n    assert True\n"
    } else {
        "# covers: requirements/valves#close\ndef test_closes():\n    assert True\n\n# covers: requirements/valves#close\ndef test_closes_again():\n    assert True\n\n# covers: requirements/pumps#start\ndef test_starts():\n    assert True\n"
    };
    r.write("tests/test_valves.py", tags);
    r.commit_base_of_0_7_1("base");
    r
}

#[test]
fn check_with_reports_counts_the_covered_requirements_of_draft_documents() {
    for profile in ["standard", "strict"] {
        let r = drafts(profile, "draft", false);
        let (_, out, err) = r.run(&["check", "--reports", "--all"]);
        let notes: Vec<&str> = err
            .lines()
            .filter(|l| l.contains("draft documents"))
            .collect();
        assert_eq!(notes, [DRAFT_NOTE], "{profile}: {out}{err}");
        let (_, out, err) = r.run(&["check", "--reports", "--all", "--json"]);
        let at = |s: &str| out.find(s).unwrap_or_else(|| panic!("{s}: {out}{err}"));
        let (binds, field, docs) = (
            at("\"binds\":"),
            at("\"draft_covered\":2"),
            at("\"documents\":["),
        );
        assert!(binds < field && field < docs, "{out}");
        assert!(err.contains(DRAFT_NOTE), "{err}");
    }
}

#[test]
fn check_with_reports_gives_no_draft_note_for_the_guards() {
    // An active document, and a partial tag in a draft document.
    for (status, partial) in [("active", false), ("draft", true)] {
        let r = drafts("standard", status, partial);
        let (_, out, err) = r.run(&["check", "--reports", "--all"]);
        assert!(!err.contains("draft documents"), "{status}: {out}{err}");
        let (_, out, err) = r.run(&["check", "--reports", "--all", "--json"]);
        assert!(!out.contains("draft_covered"), "{status}: {out}{err}");
    }
    // `check` with no `--reports` reads no report.
    let r = drafts("standard", "draft", false);
    let (_, out, err) = r.run(&["check", "--all"]);
    assert!(!err.contains("draft documents"), "{out}{err}");
    let (_, out, err) = r.run(&["check", "--all", "--json"]);
    assert!(!out.contains("draft_covered"), "{out}{err}");
    // In `lite`, the codes of the reports are off, so the reports are not read.
    let r = drafts("lite", "draft", false);
    let (_, out, err) = r.run(&["check", "--reports", "--all"]);
    assert!(!err.contains("draft documents"), "{out}{err}");
    let (_, out, err) = r.run(&["check", "--reports", "--all", "--json"]);
    assert!(!out.contains("draft_covered"), "{out}{err}");
}

// With no key, no report can check a requirement of a draft document, so the
// note stays (rule 7 of the change `wrapper-and-notes`).

#[test]
fn check_with_reports_and_no_key_counts_the_covered_requirements_of_drafts() {
    // The last case: only the codes of the group `reports` are on, so no other
    // check reads the `covers:` tags.
    for (profile, rules) in [
        ("standard", ""),
        ("strict", ""),
        ("standard", "evidence = \"off\"\nproof = \"off\"\n"),
        ("standard", "reports = \"off\"\n"),
    ] {
        for evidence in ["", "reports = []\n"] {
            let config = config_with(profile, rules, evidence);
            let r = draft_project(&config, "draft", false);
            let what = format!("{profile} {rules:?} {evidence:?}");
            let (_, out, err) = r.run(&["check", "--reports", "--all"]);
            let notes: Vec<&str> = err
                .lines()
                .filter(|l| l.contains("draft documents"))
                .collect();
            assert_eq!(notes, [DRAFT_NOTE], "{what}: {out}{err}");
            let (_, out, err) = r.run(&["check", "--reports", "--all", "--json"]);
            assert!(out.contains("\"draft_covered\":2"), "{what}: {out}{err}");
            assert!(!out.contains("\"binds\""), "{what}: {out}");
            // `check` with no `--reports` does not change.
            let (_, out, err) = r.run(&["check", "--all"]);
            assert!(!err.contains("draft documents"), "{what}: {out}{err}");
            let (_, out, err) = r.run(&["check", "--all", "--json"]);
            assert!(!out.contains("draft_covered"), "{what}: {out}{err}");
        }
    }
}

#[test]
fn check_with_reports_and_no_key_gives_no_draft_note_where_the_codes_are_off() {
    for (profile, rules) in [
        ("lite", ""),
        ("standard", "reports = \"off\"\nproof = \"off\"\n"),
    ] {
        let r = draft_project(&config_with(profile, rules, ""), "draft", false);
        let (_, out, err) = r.run(&["check", "--reports", "--all"]);
        assert!(!err.contains("draft documents"), "{profile}: {out}{err}");
        let (_, out, err) = r.run(&["check", "--reports", "--all", "--json"]);
        assert!(!out.contains("draft_covered"), "{profile}: {out}{err}");
    }
}

// A stamp is never written through a link

/// The stamp of a report goes to `<report>.stamp`. A link at that path, to a
/// file outside the repository or to nothing, is a refusal that names the link.
/// The link stays, and nothing outside changes. The link is untracked: a tracked
/// stamp has its own refusal (SD615).
#[cfg(unix)]
mod stamp_links {
    use super::*;
    use common::outside::Outside;

    fn good_report() -> String {
        junit(
            "pytest",
            &[("tests.test_valves", "test_closes_on_timeout", "")],
        )
    }

    fn linked_repo(out: &Outside) -> Repo {
        let r = pr("strict", REPORTS, &[("tests/test_valves.py", PY_TEST)]);
        std::fs::create_dir_all(r.dir.join("reports")).unwrap();
        out.link_file(&r.dir.join("reports/out.xml.stamp"));
        r
    }

    fn assert_link_refused(r: &Repo, err: &str, tail: &str) {
        assert!(
            err.contains("`reports/out.xml.stamp` is, or goes through, the symbolic link `reports/out.xml.stamp`"),
            "{err}"
        );
        assert!(err.contains(tail), "{err}");
        let meta = std::fs::symlink_metadata(r.dir.join("reports/out.xml.stamp")).unwrap();
        assert!(meta.file_type().is_symlink(), "the link stays");
    }

    #[test]
    fn evidence_stamp_does_not_write_through_a_link() {
        for victim in [Some("victim\n"), None] {
            let out = Outside::new(victim);
            let r = linked_repo(&out);
            r.write("reports/out.xml", &good_report());
            let (code, o, err) = r.run(&["evidence", "stamp"]);
            assert_eq!(code, 1, "{o}{err}");
            assert_link_refused(
                &r,
                &err,
                "evidence stamp does not write or move through a link, so nothing got a stamp",
            );
            out.assert_untouched("evidence stamp");
        }
    }

    #[test]
    fn evidence_run_does_not_write_through_a_link() {
        for victim in [Some("victim\n"), None] {
            let out = Outside::new(victim);
            let r = linked_repo(&out);
            let src = std::env::temp_dir().join(format!(
                "spec-dna-report-src-{}-{}.xml",
                std::process::id(),
                victim.is_some()
            ));
            std::fs::write(&src, good_report()).unwrap();
            let (code, o, err) = r.run(&[
                "evidence",
                "run",
                "--",
                "sh",
                "-c",
                "cp \"$0\" reports/out.xml",
                &src.display().to_string(),
            ]);
            let _ = std::fs::remove_file(&src);
            assert_eq!(code, 1, "{o}{err}");
            assert_link_refused(
                &r,
                &err,
                "so no report got a stamp; the program ran, and each old stamp stays",
            );
            assert!(r.dir.join("reports/out.xml").is_file(), "the program ran");
            out.assert_untouched("evidence run");
        }
    }
}

#[test]
fn a_tag_file_is_new_where_a_change_of_the_scope_changes_what_the_reports_read() {
    // The base and the branch both have the key `reports` and a scope. The branch
    // changes the `paths` of the scope only, so the diff touches no test file.
    // The finding is new, as for a change of the key `reports` (ADR 0060).
    let scope = |paths: &str| {
        format!("{REPORTS}\n[[evidence.scope]]\nreports = [\"reports/*\"]\npaths = {paths}\n")
    };
    let r = shell_base(&config("standard", &scope("[\"src/**\", \"tests/**\"]")));
    let toml = r.read("spec-dna.toml");
    assert!(toml.contains("\"tests/**\"]"), "{toml}");
    r.write(
        "spec-dna.toml",
        &toml.replace("\"tests/**\"]", "\"tests/**\", \"lib/**\"]"),
    );
    r.commit("scope");
    r.write("reports/junit.xml", &py_report());
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD626").len(), 1, "{out}");
    assert_eq!(code, 0, "{out}");
    // A branch that keeps the scope has the finding in the base: it is not new.
    let same = shell_base(&config("standard", &scope("[\"src/**\", \"tests/**\"]")));
    same.write("src/valves.py", "x = 2\n");
    same.commit("edit");
    same.write("reports/junit.xml", &py_report());
    stamp(&same);
    let (_, out) = check(&same, &[]);
    assert_eq!(lines(&out, "SD626").len(), 0, "{out}");
}

#[test]
fn a_tag_file_is_new_where_the_branch_swaps_2_scope_tables() {
    // The tables stay the same and only their order changes, so no report gets
    // another scope. The compare reads the list, so the finding is new (a limit).
    let one = "[[evidence.scope]]\nreports = [\"reports/*\"]\npaths = [\"src/**\", \"tests/**\"]\n";
    let two = "[[evidence.scope]]\nreports = [\"other/*\"]\npaths = [\"lib/**\"]\n";
    let r = shell_base(&config("standard", &format!("{REPORTS}\n{one}\n{two}")));
    let toml = r.read("spec-dna.toml");
    assert!(toml.contains(&format!("{one}\n{two}")), "{toml}");
    r.write(
        "spec-dna.toml",
        &toml.replace(&format!("{one}\n{two}"), &format!("{two}\n{one}")),
    );
    r.commit("swap");
    r.write("reports/junit.xml", &py_report());
    stamp(&r);
    let (code, out) = check(&r, &[]);
    assert_eq!(lines(&out, "SD626").len(), 1, "{out}");
    assert_eq!(code, 0, "{out}");
}
