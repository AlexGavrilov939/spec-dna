//! Integration tests of `init`, `adopt --system` and `upgrade` for the system
//! model (ADR 0063, change 4). The spec of the change is the list of rules:
//! each test names its rule. The prompt itself needs a terminal, so the unit
//! tests of `src/system_init.rs` cover it, and these tests answer with the
//! answers file (`system`, `system-candidates`) or with the lines of the
//! standard input (`adopt --system`). A fake LikeC4 (a shell script) stands in
//! for the program. One test runs the real LikeC4 when `SPEC_DNA_TEST_LIKEC4`
//! names its executable.

#![cfg(unix)]

mod common;

use common::*;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const TABLE: &str = "[system]\nlikec4 = \"1.62.0\"\n";
const IGNORE: &str = "/.spec-dna/system.json*";
const GOLDEN_MODEL: &str = include_str!("golden/system/model.c4");
const GOLDEN_MCP: &str = include_str!("golden/system/mcp.json");

/// The fake LikeC4: `validate` exits with 0, and `export json ... -o <file>
/// <model>` copies `body.json` to `<file>`.
const FAKE: &str = r#"#!/bin/sh
here=$(dirname "$0")
case "$1" in
    validate) exit 0 ;;
    export) cat "$here/body.json" > "$5"; exit 0 ;;
esac
exit 9
"#;

/// A git repository in a folder with the name `name`, inside a folder of the
/// test. The parent drops after the repository.
struct Proj {
    repo: Repo,
    parent: Repo,
}

fn proj(name: &str) -> Proj {
    let parent = Repo::empty();
    let dir = parent.dir.join(name);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    Proj {
        repo: Repo { dir },
        parent,
    }
}

impl Proj {
    fn w(&self, path: &str, text: &str) {
        self.repo.write(path, text);
    }

    fn r(&self, path: &str) -> String {
        self.repo.read(path)
    }

    fn has(&self, path: &str) -> bool {
        self.repo.dir.join(path).exists()
    }

    fn commit(&self) {
        self.repo.commit("step");
    }

    fn clean(&self) -> bool {
        self.repo
            .git_out(&["status", "--porcelain"])
            .trim()
            .is_empty()
    }

    fn run(&self, args: &[&str]) -> (i32, String, String) {
        self.repo.run(args)
    }

    /// `init --answers` with `harness = "none"` and the given lines.
    fn init(&self, answers: &str, args: &[&str]) -> (i32, String, String) {
        let file = self.parent.dir.join("answers.toml");
        fs::write(&file, format!("harness = \"none\"\n{answers}")).unwrap();
        let mut all = vec!["init", "--answers", file.to_str().unwrap()];
        all.extend(args);
        self.repo.run(&all)
    }

    /// `init` with the answer yes, and a commit of the result.
    fn init_yes(&self) -> String {
        let (code, out, err) = self.init("system = true\n", &[]);
        assert_eq!(code, 0, "{out}{err}");
        self.commit();
        out
    }

    /// A project with spec-dna and no table `[system]`, committed.
    fn base(&self, answers: &str) {
        let (code, out, err) = self.init(answers, &[]);
        assert_eq!(code, 0, "{out}{err}");
        self.commit();
    }

    /// `adopt` with the lines of the standard input.
    fn adopt(&self, args: &[&str], stdin: &str) -> (i32, String, String) {
        let mut cmd = Command::new(BIN);
        cmd.arg("adopt")
            .args(args)
            .current_dir(&self.repo.dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("SPEC_DNA_VERSIONS", self.repo.dir.join(".no-versions"))
            .env_remove("SPEC_DNA_DISPATCHED")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }
}

/// The layout "one root folder with two candidates".
fn two(p: &Proj) {
    p.w("api/package.json", "{}\n");
    p.w("api/src/index.js", "export const a = 1;\n");
    p.w("worker/Cargo.toml", "[package]\nname = \"w\"\n");
    p.w("worker/src/main.rs", "fn main() {}\n");
    p.w("README.md", "# App\n");
    p.commit();
}

/// The files that `init` writes for the model, apart from `spec-dna.toml`.
const FILES: [&str; 4] = [
    "docs/system/model.c4",
    "scripts/system-build.sh",
    ".gitignore",
    ".mcp.json",
];

fn model_of(p: &Proj) -> String {
    p.r("docs/system/model.c4")
}

/// The names of the elements of a generated model, with their kind.
fn elements(model: &str) -> Vec<String> {
    model
        .lines()
        .filter_map(|l| {
            let t = l.trim();
            let (name, rest) = t.split_once(" = ")?;
            let kind = rest.split_whitespace().next()?;
            ["system", "container", "component"]
                .contains(&kind)
                .then(|| format!("{kind} {name}"))
        })
        .collect()
}

/// The diagnostic codes that `check` prints.
fn codes(p: &Proj) -> Vec<String> {
    let (_, out, err) = p.run(&["check"]);
    let mut v: Vec<String> = format!("{out}{err}")
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| {
            w.len() == 5 && w.starts_with("SD") && w[2..].bytes().all(|b| b.is_ascii_digit())
        })
        .map(str::to_string)
        .collect();
    v.sort();
    v.dedup();
    v
}

// --- rule 1: the prompt ---

#[test]
fn rule_1_no_yes_writes_none_of_the_files() {
    let p = proj("shop");
    two(&p);
    let (code, out, err) = p.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    for f in FILES {
        assert!(!p.has(f), "{f}");
    }
    assert!(!p.r("spec-dna.toml").contains("[system]"));
    assert!(
        !out.contains("LikeC4") && !out.contains("model.c4"),
        "{out}"
    );
    // The key `false` is the same.
    let q = proj("shop");
    two(&q);
    let (code, out, err) = q.init("system = false\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!q.has("docs/system/model.c4") && !q.r("spec-dna.toml").contains("[system]"));
}

#[test]
fn rule_1_a_dry_run_with_no_yes_names_no_model() {
    let p = proj("shop");
    two(&p);
    let (code, out, err) = p.run(&["init", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        !out.contains("LikeC4") && !out.contains("model.c4") && !out.contains("[system]"),
        "{out}"
    );
}

#[test]
fn rule_1_lite_and_the_policy_none_refuse_the_key() {
    for answers in [
        "profile = \"lite\"\nsystem = true\n",
        "change-policy = \"none\"\nsystem = true\n",
    ] {
        let p = proj("shop");
        two(&p);
        let (code, out, err) = p.init(answers, &[]);
        assert_eq!(code, 2, "{answers}: {out}{err}");
        assert!(err.contains("`system`"), "{err}");
        assert!(!p.has("spec-dna.toml") && !p.has("docs/system/model.c4"));
    }
}

#[test]
fn rule_1_a_name_that_is_no_candidate_is_an_error() {
    let p = proj("shop");
    two(&p);
    let (code, out, err) = p.init("system = true\nsystem-candidates = [\"nope\"]\n", &[]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("nope"), "{err}");
    assert!(!p.has("spec-dna.toml"));
}

// --- rule 2: the candidates ---

#[test]
fn rule_2_each_manifest_a_dockerfile_and_a_service_is_a_candidate() {
    let p = proj("shop");
    for (dir, file) in [
        ("m1", "package.json"),
        ("m2", "Cargo.toml"),
        ("m3", "go.mod"),
        ("m4", "pyproject.toml"),
        ("m5", "pom.xml"),
        ("m6", "build.gradle"),
        ("m7", "app.csproj"),
        ("img", "Dockerfile"),
    ] {
        p.w(&format!("{dir}/{file}"), "x\n");
    }
    p.w(
        "docker-compose.yml",
        "# services:\nname: x\nservices:\n  web:\n    image: a\n    ports:\n      - \"1:1\"\n  db:\n    image: b # note\n  'cache':\n    image: c\nvolumes:\n  data: {}\n",
    );
    p.commit();
    p.init_yes();
    let m = elements(&model_of(&p));
    let want = [
        "system shop",
        "container m1",
        "container m2",
        "container m3",
        "container m4",
        "container m5",
        "container m6",
        "container m7",
        "container img",
        "container web",
        "container db",
        "container cache",
    ];
    for w in want {
        assert!(m.contains(&w.to_string()), "{w}: {m:?}");
    }
    assert!(!m.iter().any(|e| e.contains("data")), "{m:?}");
    // A service has no `paths`, and a directory has.
    let text = model_of(&p);
    assert!(
        text.contains("paths 'm1/**'") && !text.contains("paths 'web"),
        "{text}"
    );
}

#[test]
fn rule_2_the_depth_and_the_skipped_folders_limit_the_list() {
    let p = proj("shop");
    for path in [
        "package.json",
        "a/b/c/package.json",
        "a/b/c/d/package.json",
        "node_modules/x/package.json",
        "vendor/v/go.mod",
        "target/t/Cargo.toml",
        ".hidden/h/package.json",
        "ok/node_modules/y/package.json",
    ] {
        p.w(path, "x\n");
    }
    p.commit();
    p.init_yes();
    let m = elements(&model_of(&p));
    assert_eq!(m, ["system shop", "container c"], "{m:?}");
    assert!(model_of(&p).contains("paths 'a/b/c/**'"));
}

#[test]
fn rule_2_a_directory_inside_a_candidate_is_its_component() {
    let p = proj("shop");
    p.w("svc/package.json", "x\n");
    p.w("svc/inner/Cargo.toml", "x\n");
    p.w("svc/inner/deep/go.mod", "x\n");
    p.commit();
    p.init_yes();
    let text = model_of(&p);
    assert_eq!(
        elements(&text),
        [
            "system shop",
            "container svc",
            "component inner",
            "component deep"
        ]
    );
    assert!(text.contains("paths 'svc/inner/deep/**'"), "{text}");
}

#[test]
fn rule_2_a_service_with_the_name_of_a_directory_is_one_candidate() {
    let p = proj("shop");
    p.w("api/Dockerfile", "FROM x\n");
    p.w(
        "compose.yaml",
        "services:\n  api:\n    build: api\n  queue:\n    image: q\n",
    );
    p.commit();
    p.init_yes();
    assert_eq!(
        elements(&model_of(&p)),
        ["system shop", "container api", "container queue"]
    );
    assert!(model_of(&p).contains("paths 'api/**'"));
}

#[test]
fn rule_2_a_dockerfile_of_the_root_has_no_paths() {
    let p = proj("shop");
    p.w("Dockerfile", "FROM x\n");
    p.commit();
    p.init_yes();
    let text = model_of(&p);
    assert_eq!(elements(&text), ["system shop", "container Dockerfile"]);
    // Only the system element has paths: the script of the build line.
    assert_eq!(text.matches("paths").count(), 1, "{text}");
    assert!(text.contains("paths 'scripts/system-build.sh'"), "{text}");
}

#[test]
fn rule_2_the_names_of_the_answers_choose_the_candidates() {
    let p = proj("shop");
    two(&p);
    let (code, out, err) = p.init("system = true\nsystem-candidates = [\"worker\"]\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(elements(&model_of(&p)), ["system shop", "container worker"]);
    // An empty list keeps none: the model has the system element only.
    let q = proj("shop");
    two(&q);
    let (code, out, err) = q.init("system = true\nsystem-candidates = []\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(elements(&model_of(&q)), ["system shop"]);
    assert!(q.has("spec-dna.toml") && q.r("spec-dna.toml").contains(TABLE));
}

#[test]
fn rule_2_the_listing_ignores_a_file_that_git_does_not_see() {
    let p = proj("shop");
    two(&p);
    p.w(".gitignore", "ignored/\n");
    p.w("ignored/package.json", "x\n");
    p.commit();
    p.init_yes();
    assert_eq!(
        elements(&model_of(&p)),
        ["system shop", "container api", "container worker"]
    );
}

// --- rule 3: the source ---

#[test]
fn rule_3_the_source_of_two_candidates_is_the_golden_file() {
    let p = proj("shop-app");
    two(&p);
    p.init_yes();
    assert_eq!(model_of(&p), GOLDEN_MODEL.replace("{NAME}", "shop-app"));
}

#[test]
fn rule_3_odd_names_become_valid_unique_names_and_the_title_stays() {
    let p = proj("1 my.root");
    for d in [
        "my.app",
        "1app",
        "app app",
        "Ünïcode",
        "view",
        "system",
        "element",
        "a/api",
        "b/api",
    ] {
        p.w(&format!("{d}/package.json"), "x\n");
    }
    p.commit();
    p.init_yes();
    let text = model_of(&p);
    let m = elements(&text);
    for w in [
        "system _1-my-root",
        "container my-app",
        "container _1app",
        "container app-app",
        "container n-code",
        "container view_",
        "container system",
        "container element",
        "container api",
        "container api-2",
    ] {
        assert!(m.contains(&w.to_string()), "{w}: {m:?}");
    }
    for title in [
        "'1 my.root'",
        "'my.app'",
        "'Ünïcode'",
        "'app app'",
        "'view'",
    ] {
        assert!(text.contains(title), "{title}: {text}");
    }
}

#[test]
fn rule_3_an_existing_model_stays_and_the_other_files_are_written() {
    let p = proj("shop");
    two(&p);
    p.w("docs/system/model.c4", "model { mine = system 'Mine' }\n");
    p.commit();
    let (code, out, err) = p.init("system = true\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        p.r("docs/system/model.c4"),
        "model { mine = system 'Mine' }\n"
    );
    assert!(out.contains("kept docs/system/model.c4"), "{out}");
    assert!(!out.contains("wrote docs/system/model.c4"), "{out}");
    assert!(p.has("scripts/system-build.sh") && p.has(".mcp.json"));
    assert!(p.r("spec-dna.toml").contains(TABLE));
}

// --- rule 4: the table ---

#[test]
fn rule_4_a_new_project_gets_the_table_and_the_glob() {
    let p = proj("shop");
    two(&p);
    p.init_yes();
    let toml = p.r("spec-dna.toml");
    assert_eq!(toml.matches("[system]").count(), 1, "{toml}");
    assert!(toml.contains(&format!("\n{TABLE}")), "{toml}");
    assert!(toml.contains("\"docs/system/**\""), "{toml}");
}

#[test]
fn rule_4_a_new_project_keeps_its_detected_globs() {
    let p = proj("shop");
    let plain = proj("shop");
    for q in [&p, &plain] {
        two(q);
        q.w("web/jest.config.ts", "export default {};\n");
        q.commit();
    }
    let (code, out, err) = plain.init("", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = p.init("system = true\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let globs = |t: &str| -> Vec<String> {
        let line = t.lines().find(|l| l.starts_with("watch-paths")).unwrap();
        line.split('#')
            .next()
            .unwrap()
            .split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_string)
            .collect()
    };
    let old = globs(&plain.r("spec-dna.toml"));
    assert!(!old.is_empty(), "the detection finds the runner file");
    let mut want = old;
    want.push("docs/system/**".to_string());
    assert_eq!(globs(&p.r("spec-dna.toml")), want);
}

#[test]
fn rule_4_a_reconfigure_adds_the_table_and_keeps_an_existing_one() {
    let p = proj("shop");
    two(&p);
    p.base("");
    let (code, out, err) = p.init("system = true\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(p.r("spec-dna.toml").contains(TABLE));
    assert!(p.has("docs/system/model.c4"));
    p.commit();
    // The table exists: a second run keeps it, writes no model and changes nothing.
    let (code, out, err) = p.init("system = true\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(p.clean(), "{}", p.repo.git_out(&["status", "--porcelain"]));
    assert!(out.contains("everything is up to date"), "{out}");
}

#[test]
fn rule_4_an_existing_table_stays_as_it_is() {
    let p = proj("shop");
    two(&p);
    p.base("");
    let toml = p.r("spec-dna.toml");
    p.w(
        "spec-dna.toml",
        &format!("{toml}\n[system]\nmodel = \"arch\"\nlikec4 = \"1.60.0\"\n"),
    );
    p.commit();
    let (code, out, err) = p.init("system = true\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    let after = p.r("spec-dna.toml");
    assert!(
        after.contains("model = \"arch\"") && after.contains("likec4 = \"1.60.0\""),
        "{after}"
    );
    assert_eq!(after.matches("[system]").count(), 1);
    assert!(!p.has("docs/system/model.c4") && !p.has("arch/model.c4"));
}

// --- rule 5: the build line ---

#[test]
fn rule_5_a_makefile_gets_a_target_and_the_phony_name() {
    let p = proj("shop");
    two(&p);
    p.w("Makefile", ".PHONY: all test\nall:\n\techo all\n");
    p.commit();
    p.init_yes();
    assert_eq!(
        p.r("Makefile"),
        ".PHONY: all test system\nall:\n\techo all\n\nsystem:\n\tspec-dna system build\n"
    );
    assert!(!p.has("scripts/system-build.sh"));
}

#[test]
fn rule_5_a_makefile_with_no_phony_line_gets_the_target_only() {
    let p = proj("shop");
    two(&p);
    p.w("Makefile", "all:\n\techo all");
    p.commit();
    p.init_yes();
    assert_eq!(
        p.r("Makefile"),
        "all:\n\techo all\n\nsystem:\n\tspec-dna system build\n"
    );
}

#[test]
fn rule_5_a_phony_line_with_a_comment_stays() {
    let p = proj("shop");
    two(&p);
    p.w("Makefile", ".PHONY: all # keep\nall:\n\techo all\n");
    p.commit();
    p.init_yes();
    assert_eq!(
        p.r("Makefile"),
        ".PHONY: all # keep\nall:\n\techo all\n\nsystem:\n\tspec-dna system build\n"
    );
}

#[test]
fn rule_5_a_makefile_with_a_target_system_stays() {
    let p = proj("shop");
    two(&p);
    let text = "system:\n\tmake -C arch\n";
    p.w("Makefile", text);
    p.commit();
    let out = p.init_yes();
    assert_eq!(p.r("Makefile"), text);
    assert!(!p.has("scripts/system-build.sh"));
    assert!(out.contains("kept Makefile"), "{out}");
}

#[test]
fn rule_5_no_makefile_gives_the_script() {
    let p = proj("shop");
    two(&p);
    p.init_yes();
    assert_eq!(
        p.r("scripts/system-build.sh"),
        "#!/bin/sh\nset -eu\nexec spec-dna system build \"$@\"\n"
    );
    let mode = fs::metadata(p.repo.dir.join("scripts/system-build.sh"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o755);
    assert!(!p.has("Makefile"));
}

#[test]
fn rule_5_an_existing_script_stays() {
    let p = proj("shop");
    two(&p);
    p.w("scripts/system-build.sh", "#!/bin/sh\necho mine\n");
    p.commit();
    let out = p.init_yes();
    assert_eq!(p.r("scripts/system-build.sh"), "#!/bin/sh\necho mine\n");
    assert!(out.contains("kept scripts/system-build.sh"), "{out}");
}

// --- rule 6: the ignore line ---

#[test]
fn rule_6_the_gitignore_gets_the_line_once() {
    let p = proj("shop");
    two(&p);
    p.init_yes();
    assert_eq!(p.r(".gitignore"), format!("{IGNORE}\n"));
    // A file with no final line break keeps its text.
    let q = proj("shop");
    two(&q);
    q.w(".gitignore", "target/\nnode_modules");
    q.commit();
    q.init_yes();
    assert_eq!(
        q.r(".gitignore"),
        format!("target/\nnode_modules\n{IGNORE}\n")
    );
    // A file that has the line stays.
    let r = proj("shop");
    two(&r);
    r.w(".gitignore", &format!("a\n{IGNORE}\nb\n"));
    r.commit();
    let out = r.init_yes();
    assert_eq!(r.r(".gitignore"), format!("a\n{IGNORE}\nb\n"));
    assert!(out.contains("kept .gitignore"), "{out}");
}

// --- rule 7: the MCP server ---

#[test]
fn rule_7_the_server_is_created_from_the_golden_file() {
    let p = proj("shop");
    two(&p);
    p.init_yes();
    assert_eq!(p.r(".mcp.json"), GOLDEN_MCP);
}

#[test]
fn rule_7_another_server_stays() {
    let p = proj("shop");
    two(&p);
    p.w(
        ".mcp.json",
        "{\"mcpServers\":{\"docs\":{\"command\":\"x\"}},\"other\":[1,2]}",
    );
    p.commit();
    p.init_yes();
    let text = p.r(".mcp.json");
    let docs = text.find("\"docs\"").unwrap();
    let likec4 = text.find("\"likec4\"").unwrap();
    assert!(
        docs < likec4 && text.contains("\"other\"") && text.contains("@likec4/mcp@1.62.0"),
        "{text}"
    );
    assert!(text.ends_with("}\n"));
}

#[test]
fn rule_7_a_file_that_it_cannot_use_stays() {
    for (text, why) in [
        (
            "{\"mcpServers\":{\"likec4\":{\"command\":\"mine\"}}}\n",
            "likec4",
        ),
        ("{not json\n", "JSON"),
        ("[1]\n", "JSON"),
        ("{\"mcpServers\":3}\n", "mcpServers"),
    ] {
        let p = proj("shop");
        two(&p);
        p.w(".mcp.json", text);
        p.commit();
        let out = p.init_yes();
        assert_eq!(p.r(".mcp.json"), text);
        assert!(
            out.contains("kept .mcp.json") && out.contains(why),
            "{why}: {out}"
        );
        assert!(p.has("docs/system/model.c4"));
    }
}

// --- rule 8: the report ---

#[test]
fn rule_8_the_report_names_each_file_and_the_commit_line() {
    let p = proj("shop");
    two(&p);
    let (code, out, err) = p.init("system = true\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    for f in FILES {
        assert!(out.contains(&format!("wrote {f}")), "{f}: {out}");
    }
    assert!(out.contains("to commit: git add"), "{out}");
}

#[test]
fn rule_8_a_dry_run_prints_the_plan_and_writes_nothing() {
    let p = proj("shop");
    two(&p);
    let (code, out, err) = p.init("system = true\n", &["--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    for f in FILES {
        assert!(out.contains(f), "{f}: {out}");
        assert!(!p.has(f), "{f}");
    }
    assert!(out.contains("dry run: nothing written"), "{out}");
    assert!(!p.has("spec-dna.toml"));
    assert!(
        out.contains("paths 'api/**'") && out.contains("paths 'worker/**'"),
        "{out}"
    );
}

#[test]
fn rule_8_a_second_run_changes_nothing() {
    let p = proj("shop");
    two(&p);
    p.init_yes();
    let (code, out, err) = p.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(p.clean(), "{}", p.repo.git_out(&["status", "--porcelain"]));
    // A reconfigure writes the file in its own form, and a second one keeps it.
    let (code, out, err) = p.init("system = true\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    p.commit();
    let (code, out, err) = p.init("system = true\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(p.clean(), "{}", p.repo.git_out(&["status", "--porcelain"]));
    assert!(out.contains("everything is up to date"), "{out}");
}

#[test]
fn rule_8_a_reconfigure_with_a_yes_says_that_sd503_reports_it() {
    let p = proj("shop");
    two(&p);
    p.base("");
    let (code, out, err) = p.init("system = true\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("SD503"), "{out}");
    // A new project has no such note.
    let q = proj("shop");
    two(&q);
    let (_, out, _) = q.init("system = true\n", &[]);
    assert!(!out.contains("SD503"), "{out}");
}

#[test]
fn rule_8_init_edits_no_document() {
    let p = proj("shop");
    two(&p);
    p.w("docs/system.md", "# System\n\nThe prose stays.\n");
    p.commit();
    p.init_yes();
    assert_eq!(p.r("docs/system.md"), "# System\n\nThe prose stays.\n");
    assert_eq!(p.r("README.md"), "# App\n");
}

// --- rule 9: adopt --system ---

const ASK_ALL: &str = "\ny\n";

#[test]
fn rule_9_adopt_writes_the_same_files_as_init() {
    let p = proj("shop-app");
    two(&p);
    let q = proj("shop-app");
    two(&q);
    q.init_yes();
    p.base("");
    let (code, out, err) = p.adopt(&["--system"], ASK_ALL);
    assert_eq!(code, 0, "{out}{err}");
    for f in FILES {
        assert!(out.contains(&format!("wrote {f}")), "{f}: {out}");
        assert_eq!(p.r(f), q.r(f), "{f}");
    }
    assert!(
        out.contains("wrote spec-dna.toml") && out.contains("to commit: git add"),
        "{out}"
    );
    assert!(p.r("spec-dna.toml").contains(TABLE));
    assert!(p.r("spec-dna.toml").contains("\"docs/system/**\""));
}

#[test]
fn rule_9_adopt_keeps_each_other_byte_of_the_configuration() {
    let p = proj("shop");
    two(&p);
    p.base("");
    let old = p.r("spec-dna.toml");
    let (code, out, err) = p.adopt(&["--system"], ASK_ALL);
    assert_eq!(code, 0, "{out}{err}");
    let new = p.r("spec-dna.toml");
    // The table comes at the end after an empty line. One line changes: the
    // list `watch-paths`, and it gets the glob of the model folder.
    let body = new.strip_suffix(&format!("\n{TABLE}")).expect(&new);
    let (old_lines, new_lines): (Vec<&str>, Vec<&str>) =
        (old.lines().collect(), body.lines().collect());
    assert_eq!(old_lines.len(), new_lines.len(), "{new}");
    let changed: Vec<(&&str, &&str)> = old_lines
        .iter()
        .zip(&new_lines)
        .filter(|(a, b)| a != b)
        .collect();
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(
        changed[0].0.starts_with("watch-paths") && changed[0].1.contains("\"docs/system/**\""),
        "{changed:?}"
    );
}

#[test]
fn rule_9_adopt_asks_which_candidates_to_keep() {
    let p = proj("shop");
    two(&p);
    p.base("");
    let (code, out, err) = p.adopt(&["--system"], "worker\ny\n");
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(elements(&model_of(&p)), ["system shop", "container worker"]);
    assert!(out.contains("api") && out.contains("worker"), "{out}");
}

#[test]
fn rule_9_adopt_without_a_yes_writes_nothing() {
    for stdin in ["", "\n", "\nn\n", "\nno\n"] {
        let p = proj("shop");
        two(&p);
        p.base("");
        let (code, out, err) = p.adopt(&["--system"], stdin);
        assert_eq!(code, 0, "{stdin:?}: {out}{err}");
        assert!(
            p.clean(),
            "{stdin:?}: {}",
            p.repo.git_out(&["status", "--porcelain"])
        );
        assert!(out.contains("nothing written"), "{out}");
    }
}

#[test]
fn rule_9_adopt_dry_run_writes_nothing_and_asks_nothing() {
    let p = proj("shop");
    two(&p);
    p.base("");
    let (code, out, err) = p.adopt(&["--system", "--dry-run"], "");
    assert_eq!(code, 0, "{out}{err}");
    assert!(p.clean());
    for f in FILES {
        assert!(out.contains(f), "{f}: {out}");
    }
    assert!(out.contains("dry run, nothing written"), "{out}");
}

#[test]
fn rule_9_adopt_takes_no_other_option() {
    let p = proj("shop");
    two(&p);
    p.base("");
    let file = p.parent.dir.join("a.toml");
    fs::write(&file, "").unwrap();
    for args in [
        vec!["--system", "--answers", file.to_str().unwrap()],
        vec!["--system", "--json", "--dry-run"],
    ] {
        let (code, out, err) = p.adopt(&args, "");
        assert_eq!(code, 2, "{args:?}: {out}{err}");
        assert!(err.contains("--system"), "{err}");
        assert!(p.clean());
    }
}

#[test]
fn rule_9_adopt_with_the_table_changes_nothing() {
    let p = proj("shop");
    two(&p);
    p.init_yes();
    let (code, out, err) = p.adopt(&["--system"], ASK_ALL);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("[system]") && out.contains("nothing to change"),
        "{out}"
    );
    assert!(p.clean());
}

#[test]
fn rule_9_adopt_in_lite_and_with_the_policy_none_adds_no_glob() {
    for answers in ["profile = \"lite\"\n", "change-policy = \"none\"\n"] {
        let p = proj("shop");
        two(&p);
        p.base(answers);
        let (code, out, err) = p.adopt(&["--system"], ASK_ALL);
        assert_eq!(code, 0, "{answers}: {out}{err}");
        let toml = p.r("spec-dna.toml");
        assert!(
            toml.contains(TABLE) && !toml.contains("docs/system/**"),
            "{toml}"
        );
        assert!(p.has("docs/system/model.c4"));
    }
}

#[test]
fn rule_9_adopt_updates_the_skill_so_that_check_stays_quiet() {
    let p = proj("shop");
    two(&p);
    p.base("");
    let before = codes(&p);
    let (code, out, err) = p.adopt(&["--system"], ASK_ALL);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        p.r(".claude/skills/spec-dna/SKILL.md")
            .contains("LikeC4 model in `docs/system`")
    );
    // SD503 reports the edit of `spec-dna.toml` with the other files (rule 8).
    assert!(codes(&p).contains(&"SD503".to_string()));
    p.commit();
    let after = codes(&p);
    assert!(!after.contains(&"SD502".to_string()), "{after:?}");
    assert!(
        after.iter().all(|c| before.contains(c) || c == "SD651"),
        "{before:?} -> {after:?}"
    );
}

// --- rule 10: upgrade ---

const NOTE: &str = "note: system model: not set (spec-dna adopt --system adds it)";

fn notes_of(p: &Proj) -> Vec<String> {
    let (code, out, err) = p.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    out.lines()
        .filter(|l| l.starts_with("note:"))
        .map(str::to_string)
        .collect()
}

#[test]
fn rule_10_standard_and_strict_get_the_line_last_and_twice() {
    for answers in ["profile = \"standard\"\n", "profile = \"strict\"\n"] {
        let p = proj("shop");
        two(&p);
        p.base(answers);
        let first = notes_of(&p);
        assert_eq!(
            first.last().map(String::as_str),
            Some(NOTE),
            "{answers}: {first:?}"
        );
        assert_eq!(
            first.iter().filter(|n| n.contains("system model")).count(),
            1
        );
        let (_, json, _) = p.run(&["upgrade", "--json"]);
        assert!(
            json.contains("system model: not set (spec-dna adopt --system adds it)"),
            "{json}"
        );
        assert!(p.clean());
        assert_eq!(notes_of(&p), first);
    }
}

#[test]
fn rule_10_lite_none_and_the_table_get_no_line() {
    for answers in [
        "profile = \"lite\"\n",
        "change-policy = \"none\"\n",
        "system = true\n",
    ] {
        let p = proj("shop");
        two(&p);
        p.base(answers);
        let notes = notes_of(&p);
        assert!(
            notes.iter().all(|n| !n.contains("system model")),
            "{answers}: {notes:?}"
        );
    }
}

#[test]
fn rule_10_the_line_adds_no_diagnostic_and_no_file() {
    let p = proj("shop");
    two(&p);
    p.base("");
    let before = codes(&p);
    let _ = notes_of(&p);
    assert!(p.clean());
    assert_eq!(codes(&p), before);
}

// --- rule 11: check ---

/// The export that the fake LikeC4 writes for the layout `two`.
fn body(root: &str) -> String {
    let el = |id: &str, kind: &str, paths: &str| {
        format!("\"{id}\":{{\"id\":\"{id}\",\"kind\":\"{kind}\",\"title\":\"{id}\"{paths}}}")
    };
    let meta = |g: &str| format!(",\"metadata\":{{\"paths\":\"{g}\"}}");
    format!(
        "{{\"projectId\":\"default\",\"elements\":{{{},{},{}}},\"relations\":{{}}}}",
        el(root, "system", &meta("scripts/system-build.sh")),
        el(&format!("{root}.api"), "container", &meta("api/**")),
        el(&format!("{root}.worker"), "container", &meta("worker/**")),
    )
}

#[test]
fn rule_11_check_gives_at_most_sd651_before_the_build_and_none_after() {
    let base = proj("shop");
    two(&base);
    base.base("");
    let plain = codes(&base);
    let p = proj("shop");
    two(&p);
    p.init_yes();
    let before = codes(&p);
    assert!(
        before.iter().all(|c| plain.contains(c) || c == "SD651"),
        "{plain:?} -> {before:?}"
    );
    let fake_dir = p.parent.dir.join("fake");
    fs::create_dir_all(&fake_dir).unwrap();
    fs::write(fake_dir.join("body.json"), body("shop")).unwrap();
    let fake = stub_bin(&fake_dir, "likec4", FAKE);
    let (code, out, err) = p.repo.run_env(
        &["system", "build"],
        &[("SPEC_DNA_LIKEC4", fake.to_str().unwrap())],
        &[],
    );
    assert_eq!(code, 0, "{out}{err}");
    let after = codes(&p);
    assert!(
        after.iter().all(|c| plain.contains(c)),
        "{plain:?} -> {after:?}"
    );
    assert!(p.clean(), "{}", p.repo.git_out(&["status", "--porcelain"]));
}

// --- rule 12: the real LikeC4 ---

fn real_run(root: &str, dirs: &[&str], real: &Path) {
    let p = proj(root);
    for d in dirs {
        p.w(&format!("{d}/package.json"), "{}\n");
        p.w(&format!("{d}/index.js"), "export const a = 1;\n");
    }
    p.w("README.md", "# App\n");
    p.commit();
    let plain = proj(root);
    for d in dirs {
        plain.w(&format!("{d}/package.json"), "{}\n");
        plain.w(&format!("{d}/index.js"), "export const a = 1;\n");
    }
    plain.w("README.md", "# App\n");
    plain.commit();
    plain.base("");
    let base_codes = codes(&plain);
    p.init_yes();
    let model = p.repo.dir.join("docs/system");
    let v = Command::new(real)
        .arg("validate")
        .arg(&model)
        .output()
        .unwrap();
    assert!(
        v.status.success(),
        "{root}: {}{}\n{}",
        String::from_utf8_lossy(&v.stdout),
        String::from_utf8_lossy(&v.stderr),
        p.r("docs/system/model.c4")
    );
    let (code, out, err) = p.repo.run_env(
        &["system", "build"],
        &[("SPEC_DNA_LIKEC4", real.to_str().unwrap())],
        &[],
    );
    assert_eq!(code, 0, "{root}: {out}{err}");
    let after = codes(&p);
    assert!(
        after.iter().all(|c| base_codes.contains(c)),
        "{root}: {base_codes:?} -> {after:?}"
    );
}

#[test]
fn rule_12_the_real_likec4_accepts_the_generated_source() {
    let Some(real) = std::env::var_os("SPEC_DNA_TEST_LIKEC4") else {
        eprintln!("skipped: SPEC_DNA_TEST_LIKEC4 names no LikeC4 executable");
        return;
    };
    let real = PathBuf::from(real);
    real_run("shop", &["api"], &real);
    real_run(
        "odd-five",
        &[
            "my.app",
            "1app",
            "app app",
            "Ünïcode",
            "view",
            "system",
            "element",
            "include",
            "a/api",
            "b/api",
        ],
        &real,
    );
    real_run("1 my.root", &["api", "worker"], &real);
}
