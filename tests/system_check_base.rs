//! Integration tests of `spec-dna system build --check --base <rev>` (ADR 0065,
//! part 2). The spec of the change `system-check-base` is the list of rules:
//! each test names its rule. A fake LikeC4 (a shell script) that logs each
//! start stands in for the program, so no test needs Node. One test runs the
//! real LikeC4 when `SPEC_DNA_TEST_LIKEC4` names its executable.

#![cfg(unix)]

mod common;

use common::*;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

const TABLE: &str = "[system]\nlikec4 = \"1.62.0\"\ntracked = true\n";
const MODEL: &str = "model {\n  shop = system 'Shop'\n}\n";
const VIEWS: &str = "views {\n  view index {\n    include *\n  }\n}\n";
const EXPORT: &str = ".spec-dna/system.json";
const STAMP: &str = ".spec-dna/system.json.stamp";
const NOTE: &str = "spec-dna: note: system build --check: ";
const REFUSED: &str = "spec-dna: system build --check:";

/// 3 elements, 1 relation and a view.
const BODY: &str = r#"{"projectId":"default","elements":{"shop":{"id":"shop","kind":"system","title":"Shop","description":"The shop","metadata":{"paths":["src/**"]}},"shop.api":{"id":"shop.api","kind":"container","title":"API","metadata":{"paths":"src/api/**","owner":"team-a"}},"shop.db":{"id":"shop.db","kind":"container","title":"DB","metadata":{"paths":"src/db/**"}}},"relations":{"r1":{"id":"r1","source":{"model":"shop.api"},"target":{"model":"shop.db"},"title":"reads"}},"views":{"index":{"id":"index","nodes":[]}}}"#;

/// The fake LikeC4. It logs its arguments. `export json ... -o <file> <model>`
/// writes `body.json` to `<file>`.
const FAKE: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$*" >> "$here/log"
case "$1" in
    validate) exit 0 ;;
    export)
        cat "$here/body.json" > "$5"
        exit 0 ;;
esac
exit 9
"#;

fn config(system: &str) -> String {
    format!("profile = \"standard\"\n\n{system}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n")
}

struct Tree {
    repo: Repo,
    /// The folder of the fake LikeC4: it is outside the tree, so its log is no file of the tree.
    home: Repo,
    fake: PathBuf,
}

/// A committed tree with 2 sources, built with the fake LikeC4 and committed
/// again: the export and the stamp are in the second commit. `files` are more
/// files of the first commit. The text `FAKE` in them is the path of the fake
/// LikeC4. A file with the suffix `.sh` is executable. The log is empty.
fn tree_with(system: &str, ignore: bool, files: &[(&str, &str)]) -> Tree {
    let repo = Repo::with_config(&config(system));
    repo.write("docs/system/model.c4", MODEL);
    repo.write("docs/system/views.c4", VIEWS);
    repo.write("src/a.rs", "fn a() {}\n");
    repo.write("docs/other.md", "# Other\n");
    if ignore {
        repo.write(".gitignore", "/.spec-dna/*\n");
    }
    let home = Repo::empty();
    home.write("body.json", BODY);
    let fake = stub_bin(&home.dir, "likec4", FAKE);
    for (path, text) in files {
        repo.write(path, &text.replace("FAKE", fake.to_str().unwrap()));
        if path.ends_with(".sh") {
            use std::os::unix::fs::PermissionsExt;
            let full = repo.dir.join(path);
            std::fs::set_permissions(&full, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    repo.commit("base");
    let t = Tree { repo, home, fake };
    let (code, out, err) = t.run(&["system", "build"]);
    assert_eq!(code, 0, "{out}{err}");
    t.repo.commit("built");
    std::fs::remove_file(t.home.dir.join("log")).unwrap();
    t
}

fn tree() -> Tree {
    tree_with(TABLE, false, &[])
}

impl Tree {
    fn run(&self, args: &[&str]) -> (i32, String, String) {
        let set = [("SPEC_DNA_LIKEC4", self.fake.to_str().unwrap())];
        self.repo.run_env(args, &set, &[])
    }

    /// Runs without `SPEC_DNA_LIKEC4`, so the key `[system] command` is the program.
    fn run_plain(&self, args: &[&str]) -> (i32, String, String) {
        self.repo.run_env(args, &[], &["SPEC_DNA_LIKEC4"])
    }

    fn check(&self, args: &[&str]) -> (i32, String, String) {
        let mut all = vec!["system", "build", "--check"];
        all.extend(args);
        self.run(&all)
    }

    fn log(&self) -> Vec<String> {
        std::fs::read_to_string(self.home.dir.join("log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Runs `--check --base <rev>` and asserts a skip: exit code 0, 1 line on
    /// the standard output, nothing on the standard error, no start of LikeC4
    /// and no change of the tree. It returns the line.
    fn skips(&self, rev: &str, why: &str) -> String {
        let (logged, before) = (self.log().len(), tree_bytes(&self.repo.dir));
        let (code, out, err) = self.check(&["--base", rev]);
        assert_eq!((code, err.as_str()), (0, ""), "{why}: {out}");
        assert_eq!(out.lines().count(), 1, "{why}: {out}");
        assert!(out.contains("skipped LikeC4"), "{why}: {out}");
        assert_eq!(self.log().len(), logged, "{why}: LikeC4 started");
        assert!(
            tree_bytes(&self.repo.dir) == before,
            "{why}: the tree changed"
        );
        out
    }

    /// Runs `--check --base <rev>` and asserts that the whole check runs: the
    /// first line of the standard error is the note that names `item`, and
    /// LikeC4 started 2 times. It returns the code and the standard error.
    fn runs(&self, rev: &str, item: &str) -> (i32, String) {
        let logged = self.log().len();
        let (code, out, err) = self.check(&["--base", rev]);
        let first = err.lines().next().unwrap_or("");
        let want = format!("{NOTE}{item} differs from");
        assert!(first.starts_with(&want), "{item}: {err}");
        assert!(first.ends_with("; it runs LikeC4"), "{item}: {err}");
        assert!(!out.contains("skipped"), "{item}: {out}");
        assert_eq!(self.log().len(), logged + 2, "{item}: {err}");
        (code, err)
    }

    /// Runs `system build` to write the new export and stamp.
    fn build(&self) {
        let (code, out, err) = self.run(&["system", "build"]);
        assert_eq!(code, 0, "{out}{err}");
    }
}

fn hex16(bytes: &[u8]) -> String {
    Sha256::digest(bytes)[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

const SKIP_JSON: &str = r#"{"ok":true,"export":".spec-dna/system.json","likec4":"1.62.0","elements":3,"relations":1,"difference":null,"skipped":true,"base":"HEAD"}"#;

#[test]
fn rule_1_the_option_needs_the_check() {
    let t = tree();
    let before = tree_bytes(&t.repo.dir);
    for args in [
        &["system", "build", "--base", "HEAD"][..],
        &["system", "build", "--base=HEAD", "--json"],
    ] {
        let (code, out, err) = t.run(args);
        assert_eq!((code, out.as_str()), (2, ""), "{args:?}: {err}");
        assert!(err.contains("--base"), "{err}");
        assert!(err.contains("--check"), "{err}");
    }
    assert!(t.log().is_empty(), "LikeC4 started");
    assert!(tree_bytes(&t.repo.dir) == before, "the tree changed");
    // `--base` needs a value.
    let (code, _, err) = t.check(&["--base"]);
    assert_eq!(code, 2, "{err}");
    // Another option is still refused.
    let (code, _, err) = t.check(&["--all", "--base", "HEAD"]);
    assert_eq!(code, 2, "{err}");
    assert!(t.log().is_empty());
}

#[test]
fn rule_1_without_the_option_the_output_is_the_same_as_before() {
    let t = tree();
    let (code, out, err) = t.check(&[]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        ".spec-dna/system.json is true: LikeC4 1.62.0 gives the same 3 elements and 1 relations\n"
    );
    let (code, out, err) = t.check(&["--json"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        format!(
            "{}\n",
            SKIP_JSON
                .replace(",\"skipped\":true,\"base\":\"HEAD\"", "")
                .as_str()
        )
    );
    assert_eq!(t.log().len(), 4);
}

#[test]
fn rule_2_a_missing_pin_stops_with_exit_code_3() {
    let t = tree();
    let config = t.repo.read("spec-dna.toml");
    t.repo.write(
        "spec-dna.toml",
        &config.replace("likec4 = \"1.62.0\"\n", ""),
    );
    let (code, out, err) = t.check(&["--base", "HEAD"]);
    assert_eq!((code, out.as_str()), (3, ""), "{err}");
    assert!(err.contains("`[system] likec4`"), "{err}");
    assert!(t.log().is_empty());
}

#[test]
fn rule_2_a_stale_export_stops_with_exit_code_1_and_no_skip() {
    let t = tree();
    // A source changed after the build: SD651.
    t.repo
        .write("docs/system/model.c4", &format!("{MODEL}// a\n"));
    let (code, out, err) = t.check(&["--base", "HEAD"]);
    assert_eq!((code, out.as_str()), (1, ""), "{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.starts_with(REFUSED), "{err}");
    assert!(err.contains("source"), "{err}");
    // An export that is missing, and a stamp that is bad.
    let u = tree();
    u.repo.write(STAMP, "bad\n");
    let (code, out, err) = u.check(&["--base", "HEAD", "--json"]);
    assert_eq!(code, 1, "{err}");
    assert!(out.contains("\"ok\":false"), "{out}");
    assert!(
        out.ends_with(",\"skipped\":false,\"base\":\"HEAD\"}\n"),
        "{out}"
    );
    assert_eq!(err.lines().count(), 1, "{err}");
    std::fs::remove_file(u.repo.dir.join(EXPORT)).unwrap();
    let (code, _, err) = u.check(&["--base", "HEAD"]);
    assert_eq!(code, 1, "{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(t.log().is_empty() && u.log().is_empty(), "LikeC4 started");
}

#[test]
fn rule_4_an_equal_tree_skips_likec4() {
    let t = tree();
    let out = t.skips("HEAD", "equal tree");
    assert!(out.contains("`HEAD`"), "{out}");
    assert!(out.contains("files of the model"), "{out}");
    assert!(out.contains("export"), "{out}");
    assert!(out.contains("stamp"), "{out}");
    assert!(out.contains("[system]"), "{out}");
    assert!(out.contains("script"), "{out}");
    assert!(out.contains("only if `HEAD` passed"), "{out}");
    assert!(out.contains("system build --check"), "{out}");
    // The same, with --json: the object of 0.12.1 and 2 more keys.
    let (code, out, err) = t.check(&["--base", "HEAD", "--json"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, format!("{SKIP_JSON}\n"));
    assert!(t.log().is_empty(), "LikeC4 started");
}

#[test]
fn rule_4_a_skip_names_the_rev_as_given() {
    let t = tree();
    let sha = t.repo.git_out(&["rev-parse", "HEAD"]).trim().to_string();
    let out = t.skips(&sha, "a commit id");
    assert!(out.contains(&sha), "{out}");
    t.repo.git(&["tag", "built-tag"]);
    t.skips("built-tag", "a tag");
    t.skips("main", "a branch");
}

#[test]
fn rule_3_the_base_can_be_an_older_commit() {
    let t = tree();
    // A commit after the export that changes no item.
    t.repo.write("docs/other.md", "# Other\n\nMore text.\n");
    t.repo.write("src/a.rs", "fn a() { let _x = 1; }\n");
    t.repo.commit("later");
    t.skips("HEAD~1", "an older commit");
    t.skips("HEAD", "the head");
    // A commit that changes a source, built and committed: the older base differs.
    t.repo
        .write("docs/system/model.c4", &format!("{MODEL}// a\n"));
    t.build();
    t.repo.commit("second model");
    t.skips("HEAD", "the new head");
    let (code, err) = t.runs("HEAD~1", "a file of the model");
    assert_eq!(code, 0, "{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
}

#[test]
fn rule_5_a_source_that_changed_runs_the_whole_check() {
    let t = tree();
    t.repo
        .write("docs/system/model.c4", &format!("{MODEL}// a\n"));
    t.build();
    let (code, err) = t.runs("HEAD", "a file of the model");
    assert_eq!(code, 0, "{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
    // With --json the object has `skipped` false.
    let (code, out, err) = t.check(&["--base", "HEAD", "--json"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        format!(
            "{}\n",
            SKIP_JSON.replace("\"skipped\":true", "\"skipped\":false")
        )
    );
    assert!(err.starts_with(NOTE), "{err}");
}

#[test]
fn rule_5_a_source_that_is_added_runs_the_whole_check() {
    let t = tree();
    t.repo.write("docs/system/more.c4", "model {\n}\n");
    t.build();
    let (code, err) = t.runs("HEAD", "a file of the model");
    assert_eq!(code, 0, "{err}");
}

#[test]
fn rule_5_a_source_that_is_deleted_runs_the_whole_check() {
    let t = tree();
    std::fs::remove_file(t.repo.dir.join("docs/system/views.c4")).unwrap();
    t.build();
    let (code, err) = t.runs("HEAD", "a file of the model");
    assert_eq!(code, 0, "{err}");
}

#[test]
fn rule_5_an_export_with_a_hand_edit_runs_the_whole_check_and_fails() {
    // The hand edit has a stamp that matches the edited export (rule 6).
    let t = tree();
    let edited = t.repo.read(EXPORT).replace("The shop", "The store");
    let stamp = t.repo.read(STAMP);
    let old = stamp.lines().last().unwrap().to_string();
    t.repo.write(EXPORT, &edited);
    let new = format!("export {}", hex16(edited.as_bytes()));
    t.repo.write(STAMP, &stamp.replace(&old, &new));
    let (code, err) = t.runs("HEAD", "the export");
    assert_eq!(code, 1, "{err}");
    assert_eq!(err.lines().count(), 2, "{err}");
    assert!(err.contains(REFUSED), "{err}");
    // The same edit with the old stamp is stale (rule 2), and LikeC4 does not start.
    let u = tree();
    u.repo.write(EXPORT, &edited);
    let (code, _, err) = u.check(&["--base", "HEAD"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.starts_with(REFUSED), "{err}");
    assert!(u.log().is_empty());
}

#[test]
fn rule_5_a_stamp_that_changed_runs_the_whole_check() {
    let t = tree();
    // A blank line after the last line is a stamp that is still valid.
    let stamp = t.repo.read(STAMP);
    t.repo.write(STAMP, &format!("{stamp}\n"));
    let (code, err) = t.runs("HEAD", "the stamp");
    assert_eq!(code, 0, "{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
}

#[test]
fn rule_5_a_key_of_the_table_that_changed_runs_the_whole_check() {
    let t = tree();
    let config = t.repo.read("spec-dna.toml");
    t.repo.write(
        "spec-dna.toml",
        &config.replace(
            "tracked = true\n",
            "tracked = true\nignore = [\"tools/**\"]\n",
        ),
    );
    let (code, err) = t.runs("HEAD", "the table `[system]`");
    assert_eq!(code, 0, "{err}");
    // A change of another table is no item.
    let u = tree();
    let config = u.repo.read("spec-dna.toml");
    u.repo
        .write("spec-dna.toml", &format!("{config}\n# a comment\n"));
    u.skips("HEAD", "a comment in the configuration");
}

const SCRIPT: &str = "#!/bin/sh\nexec FAKE \"$@\"\n";

#[test]
fn rule_3_a_script_is_an_item_if_the_command_has_a_slash() {
    for command in ["scripts/likec4.sh", "./scripts/likec4.sh"] {
        let table = format!("{TABLE}command = \"{command}\"\n");
        let t = tree_with(&table, false, &[("scripts/likec4.sh", SCRIPT)]);
        let (logged, before) = (t.log().len(), tree_bytes(&t.repo.dir));
        let (code, out, err) = t.run_plain(&["system", "build", "--check", "--base", "HEAD"]);
        assert_eq!((code, err.as_str()), (0, ""), "{command}: {out}");
        assert!(out.contains("skipped LikeC4"), "{command}: {out}");
        assert_eq!(t.log().len(), logged, "{command}: LikeC4 started");
        assert!(tree_bytes(&t.repo.dir) == before, "{command}");
        // An edit of the script runs the whole check, and the script is the program.
        t.repo.write(
            "scripts/likec4.sh",
            &format!("{}# edit\n", t.repo.read("scripts/likec4.sh")),
        );
        let (code, out, err) = t.run_plain(&["system", "build", "--check", "--base", "HEAD"]);
        assert_eq!(code, 0, "{command}: {out}{err}");
        assert!(
            err.starts_with(&format!("{NOTE}the script differs from")),
            "{command}: {err}"
        );
        assert_eq!(t.log().len(), logged + 2, "{command}");
    }
}

#[test]
fn rule_3_a_script_that_is_absent_runs_the_whole_check() {
    let table = format!("{TABLE}command = \"scripts/likec4.sh\"\n");
    let t = tree_with(&table, false, &[("scripts/likec4.sh", SCRIPT)]);
    std::fs::remove_file(t.repo.dir.join("scripts/likec4.sh")).unwrap();
    let (code, out, err) = t.run_plain(&["system", "build", "--check", "--base", "HEAD"]);
    assert_eq!((code, out.as_str()), (4, ""), "{err}");
    assert!(
        err.starts_with(&format!("{NOTE}the script differs from")),
        "{err}"
    );
    assert!(t.log().is_empty());
    // A script that is new in the working tree is absent at the base.
    let u = tree_with(
        &format!("{TABLE}command = \"scripts/new.sh\"\n"),
        false,
        &[],
    );
    u.repo.write(
        "scripts/new.sh",
        &SCRIPT.replace("FAKE", u.fake.to_str().unwrap()),
    );
    let (_, _, err) = u.run_plain(&["system", "build", "--check", "--base", "HEAD"]);
    assert!(
        err.starts_with(&format!("{NOTE}the script differs")),
        "{err}"
    );
}

#[test]
fn rule_3_a_command_with_no_slash_is_no_item() {
    let table = format!("{TABLE}command = \"likec4\"\n");
    let t = tree_with(&table, false, &[]);
    let (code, out, err) = t.run_plain(&["system", "build", "--check", "--base", "HEAD"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("skipped LikeC4"), "{out}");
    assert!(t.log().is_empty());
}

#[test]
fn rule_3_a_file_that_is_no_item_does_not_run_likec4() {
    let t = tree();
    t.repo.write("docs/other.md", "# Other\n\nEdited.\n");
    t.repo.write("src/a.rs", "fn a() { let _y = 2; }\n");
    t.repo.write("src/new.rs", "fn b() {}\n");
    t.repo.write("docs/system-notes.md", "# Notes\n");
    t.repo.write("docs/system2/model.c4", "model {\n}\n");
    t.skips("HEAD", "files outside the folder of the model");
}

/// The tree of the tests of rule 3, item 1: a model folder with more files.
const EXTRA: &[(&str, &str)] = &[
    ("docs/system/x.like-c4", "a\n"),
    ("docs/system/.likec4rc", "{}\n"),
    ("docs/system/icon.png", "png\n"),
];

#[test]
fn rule_3_an_edit_of_any_file_of_the_model_runs_likec4() {
    for (path, _) in EXTRA {
        let t = tree_with(TABLE, false, EXTRA);
        t.skips("HEAD", path);
        t.repo.write(path, "edited\n");
        let (code, err) = t.runs("HEAD", "a file of the model");
        assert_eq!(code, 0, "{path}: {err}");
        assert_eq!(err.lines().count(), 1, "{path}: {err}");
    }
}

#[test]
fn rule_3_a_file_that_is_added_or_deleted_in_the_model_runs_likec4() {
    let t = tree_with(TABLE, false, EXTRA);
    t.repo.write("docs/system/notes.md", "# Notes\n");
    let (code, err) = t.runs("HEAD", "a file of the model");
    assert_eq!(code, 0, "{err}");
    std::fs::remove_file(t.repo.dir.join("docs/system/notes.md")).unwrap();
    t.skips("HEAD", "the new file is gone");
    std::fs::remove_file(t.repo.dir.join("docs/system/icon.png")).unwrap();
    let (code, err) = t.runs("HEAD", "a file of the model");
    assert_eq!(code, 0, "{err}");
}

#[test]
fn rule_3_a_file_that_git_ignores_runs_likec4() {
    let t = tree();
    t.repo.write(".gitignore", "*.cache\n");
    t.repo.write("docs/system/junk.cache", "x\n");
    let (code, err) = t.runs("HEAD", "a file of the model");
    assert_eq!(code, 0, "{err}");
}

#[test]
fn rule_3_a_link_in_the_model_folder_runs_likec4() {
    let t = tree();
    std::os::unix::fs::symlink("../../src", t.repo.dir.join("docs/system/linked")).unwrap();
    let (code, err) = t.runs("HEAD", "a file of the model");
    assert_eq!(code, 0, "{err}");
    // A link in the commit differs too, although the tree is equal to it.
    t.repo.commit("link");
    let (code, err) = t.runs("HEAD", "a file of the model");
    assert_eq!(code, 0, "{err}");
}

#[test]
fn rule_3_a_configuration_that_is_not_safe_runs_likec4() {
    for (path, text) in [
        // A key that can make LikeC4 read a file outside the folder.
        (
            "docs/system/likec4.config.json",
            "{\"include\":{\"paths\":[]}}\n",
        ),
        ("docs/system/.likec4.config.json", "{\"include\":1}\n"),
        ("docs/system/LIKEC4.config.JSON", "{\"Include\": 1}\n"),
        ("docs/system/.likec4rc", "{\"include\": 1}\n"),
        (
            "docs/system/likec4.config.json",
            "{\"extends\":\"../../shared/theme.json\"}\n",
        ),
        ("docs/system/.likec4.config.json", "{\"EXTENDS\":\"x\"}\n"),
        (
            "docs/system/.likec4rc",
            "{\"extends\":\"../../shared/theme.json\"}\n",
        ),
        (
            "docs/system/likec4.config.json",
            "{\"shared\":[\"../../shared\"]}\n",
        ),
        ("docs/system/likec4.config.json", "{\"styles\":{}}\n"),
        // A key that is not known may do the same.
        (
            "docs/system/likec4.config.json",
            "{\"name\":\"a\",\"madeUp\":1}\n",
        ),
        // A key with an escape counts as the name that it decodes to.
        (
            "docs/system/likec4.config.json",
            "{\"\\u0069nclude\":{\"paths\":[]}}\n",
        ),
        // The escapes of JSON5 are no JSON.
        ("docs/system/likec4.config.json", "{\"\\x69nclude\":1}\n"),
        // Text that is not valid JSON.
        ("docs/system/likec4.config.json", "{\"name\":\"a\",}\n"),
        ("docs/system/likec4.config.json", "{\"name\":\"a\"\n"),
        ("docs/system/likec4.config.json", "{\"name\":\"a\"} // c\n"),
        ("docs/system/likec4.config.json", "\n"),
        ("docs/system/.likec4rc", "{name: 'a'}\n"),
        // The name `.jsonc` is no safe name, also with safe keys.
        ("docs/system/likec4.config.jsonc", "{\"name\":\"a\"}\n"),
        (
            "docs/system/.likec4.config.jsonc",
            "// c\n{\"name\":\"a\"}\n",
        ),
        // A top level that is no object.
        ("docs/system/likec4.config.json", "[]\n"),
        ("docs/system/likec4.config.json", "\"name\"\n"),
        ("docs/system/.likec4rc", "1\n"),
        ("docs/system/likec4.config.json", "null\n"),
    ] {
        let t = tree_with(TABLE, false, &[(path, text)]);
        let (code, err) = t.runs("HEAD", "a file of the model");
        assert_eq!(code, 0, "{path} {text}: {err}");
        // The same file in the working tree only. The file `likec4.config.json` is
        // a source, so a new one makes the stamp stale (rule 2): it has no such case.
        if !path.ends_with("/likec4.config.json") {
            let u = tree();
            u.repo.write(path, text);
            let (code, err) = u.runs("HEAD", "a file of the model");
            assert_eq!(code, 0, "{path} {text}: {err}");
        }
    }
}

#[test]
fn rule_3_a_configuration_with_only_safe_keys_skips() {
    let all = "{\"$schema\":\"x\",\"name\":\"a\\nb\",\"title\":\"t\",\"contactPerson\":\"p\",\"exclude\":[\"**/drafts/**\"],\"implicitViews\":true}\n";
    for (path, text) in [
        ("docs/system/likec4.config.json", "{\"name\":\"x\"}\n"),
        ("docs/system/.likec4.config.json", "{\"name\":\"x\"}\n"),
        ("docs/system/.likec4rc", "{\"name\":\"x\"}\n"),
        ("docs/system/LIKEC4.config.JSON", "{\"name\":\"x\"}\n"),
        ("docs/system/likec4.config.json", "{}\n"),
        (
            "docs/system/likec4.config.json",
            "{\"name\":\"a\",\"name\":\"b\"}\n",
        ),
        ("docs/system/likec4.config.json", all),
        // A key that is written with an escape, and decodes to a safe name.
        ("docs/system/likec4.config.json", "{\"\\u006eame\":\"x\"}\n"),
    ] {
        let t = tree_with(TABLE, false, &[(path, text)]);
        t.skips("HEAD", path);
    }
}

#[test]
fn rule_3_a_configuration_script_always_runs_likec4() {
    for path in [
        "docs/system/likec4.config.mjs",
        "docs/system/likec4.config.js",
        "docs/system/likec4.config.cjs",
        "docs/system/likec4.config.ts",
        "docs/system/likec4.config.mts",
        "docs/system/.likec4.config.js",
    ] {
        // A script can import a module outside the folder, also with no key `include`.
        let t = tree_with(
            TABLE,
            false,
            &[(path, "export { default } from \"../../shared/conf.mjs\"\n")],
        );
        let (code, err) = t.runs("HEAD", "a file of the model");
        assert_eq!(code, 0, "{path}: {err}");
        // The script is new in the working tree only.
        let u = tree();
        u.repo.write(path, "export default {}\n");
        let (code, err) = u.runs("HEAD", "a file of the model");
        assert_eq!(code, 0, "{path}: {err}");
        // The script is in the commit only.
        let v = tree_with(TABLE, false, &[(path, "export default {}\n")]);
        std::fs::remove_file(v.repo.dir.join(path)).unwrap();
        let (code, err) = v.runs("HEAD", "a file of the model");
        assert_eq!(code, 0, "{path}: {err}");
    }
}

#[test]
fn rule_3_the_executable_bit_of_the_script_is_an_item() {
    use std::os::unix::fs::PermissionsExt;
    let table = format!("{TABLE}command = \"scripts/likec4.sh\"\n");
    let t = tree_with(&table, false, &[("scripts/likec4.sh", SCRIPT)]);
    let script = t.repo.dir.join("scripts/likec4.sh");
    let mode = |m: u32| std::fs::set_permissions(&script, std::fs::Permissions::from_mode(m));
    // Only the bit changes, in the working tree.
    mode(0o644).unwrap();
    let (code, _, err) = t.run_plain(&["system", "build", "--check", "--base", "HEAD"]);
    assert_eq!(code, 4, "{err}");
    assert!(
        err.starts_with(&format!("{NOTE}the script differs from")),
        "{err}"
    );
    // Only the bit changes, in a commit.
    t.repo.commit("remove the bit");
    let (code, _, err) = t.run_plain(&["system", "build", "--check", "--base", "HEAD~1"]);
    assert_eq!(code, 4, "{err}");
    assert!(
        err.starts_with(&format!("{NOTE}the script differs from")),
        "{err}"
    );
    assert!(t.log().is_empty());
    // The same bit in the commit and on the disk skips.
    let (code, out, err) = t.run_plain(&["system", "build", "--check", "--base", "HEAD"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("skipped LikeC4"), "{out}");
}

#[test]
fn rule_3_only_the_owner_bit_of_the_script_counts() {
    use std::os::unix::fs::PermissionsExt;
    let table = format!("{TABLE}command = \"scripts/likec4.sh\"\n");
    let t = tree_with(&table, false, &[("scripts/likec4.sh", SCRIPT)]);
    let script = t.repo.dir.join("scripts/likec4.sh");
    let mode = |m: u32| std::fs::set_permissions(&script, std::fs::Permissions::from_mode(m));
    let args = ["system", "build", "--check", "--base", "HEAD"];
    // Git records only the owner bit: the owner can run the script, the others cannot.
    mode(0o744).unwrap();
    let (code, out, err) = t.run_plain(&args);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("skipped LikeC4"), "{out}");
    // The owner cannot, and the group and the others can.
    mode(0o655).unwrap();
    let (code, _, err) = t.run_plain(&args);
    assert_eq!(code, 4, "{err}");
    assert!(
        err.starts_with(&format!("{NOTE}the script differs from")),
        "{err}"
    );
}

#[test]
fn rule_3_a_path_with_a_backslash_below_the_model_folder_runs_likec4() {
    // LikeC4 takes the name of a file after the last `/` or `\`.
    let config = "{\"include\":{\"paths\":[\"../../shared\"]}}\n";
    for path in [
        "docs/system/x\\likec4.config.json",
        "docs/system/a\\.likec4rc",
        "docs/system/sub\\plain.txt",
    ] {
        let t = tree_with(TABLE, false, &[(path, config)]);
        let (code, err) = t.runs("HEAD", "a file of the model");
        assert_eq!(code, 0, "{path}: {err}");
        // The file is in the working tree only.
        let u = tree();
        u.repo.write(path, config);
        let (code, err) = u.runs("HEAD", "a file of the model");
        assert_eq!(code, 0, "{path}: {err}");
    }
}

#[test]
fn rule_3_an_export_with_a_file_url_never_skips() {
    // LikeC4 writes the absolute path of the folder after `file://`.
    let t = tree();
    let body = BODY.replace("\"The shop\"", "\"file:///work/docs/system/i.svg\"");
    assert!(body.contains("file://"));
    std::fs::write(t.home.dir.join("body.json"), &body).unwrap();
    t.build();
    t.repo.commit("a build with a file url");
    std::fs::remove_file(t.home.dir.join("log")).unwrap();
    let (code, err) = t.runs("HEAD", "the export");
    assert_eq!(code, 0, "{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
}

#[test]
fn rule_3_a_script_that_is_a_link_in_the_commit_never_skips() {
    let table = format!("{TABLE}command = \"scripts/likec4.sh\"\n");
    let t = tree_with(&table, false, &[("scripts/real.sh", SCRIPT)]);
    let link = t.repo.dir.join("scripts/likec4.sh");
    std::os::unix::fs::symlink("real.sh", &link).unwrap();
    t.repo.commit("link");
    let (code, out, err) = t.run_plain(&["system", "build", "--check", "--base", "HEAD"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        err.starts_with(&format!("{NOTE}the script differs from")),
        "{err}"
    );
    assert_eq!(t.log().len(), 2);
}

#[test]
fn rule_5_a_rev_form_that_names_no_commit_is_refused() {
    let t = tree();
    let (code, out, err) = t.check(&["--base", ":/built"]);
    assert_eq!(code, 0, "{err}");
    assert!(!out.contains("skipped"), "{out}");
    assert!(err.contains("spec-dna cannot resolve"), "{err}");
    assert_eq!(t.log().len(), 2);
}

#[test]
fn rule_3_an_untracked_export_is_absent_at_the_base() {
    // With `tracked = false` the export is ignored, so the commit has no export.
    let t = tree_with("[system]\nlikec4 = \"1.62.0\"\n", true, &[]);
    let (code, err) = t.runs("HEAD", "the export");
    assert_eq!(code, 0, "{err}");
}

#[test]
fn rule_5_a_rev_that_git_cannot_read_runs_the_whole_check() {
    let t = tree();
    let (code, out, err) = t.check(&["--base", "no-such-rev"]);
    assert_eq!(code, 0, "{err}");
    assert!(!out.contains("skipped"), "{out}");
    assert!(err.starts_with(NOTE), "{err}");
    assert!(err.contains("`no-such-rev`"), "{err}");
    assert!(err.contains("spec-dna cannot resolve"), "{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
    assert_eq!(t.log().len(), 2);
    // A name that is no commit (the tree of the commit) is the same.
    let (code, _, err) = t.check(&["--base", "HEAD^{tree}", "--json"]);
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("spec-dna cannot resolve"), "{err}");
    assert_eq!(t.log().len(), 4);
}

#[test]
fn rule_5_the_whole_check_keeps_its_exit_codes() {
    let t = tree();
    // The fake LikeC4 writes another body: the whole check fails with 1.
    std::fs::write(
        t.home.dir.join("body.json"),
        BODY.replace("\"reads\"", "\"writes\""),
    )
    .unwrap();
    t.repo.write("docs/other.md", "# Other\n\nEdited.\n");
    let (code, _, err) = t.check(&["--base", "no-such-rev"]);
    assert_eq!(code, 1, "{err}");
    assert_eq!(err.lines().count(), 2, "{err}");
    assert!(err.starts_with(NOTE), "{err}");
    // An equal tree skips, and LikeC4 does not run, so the new body is not seen.
    t.skips("HEAD", "the same tree");
}

#[test]
fn rule_6_the_real_likec4_gives_the_same_exit_codes() {
    let Some(real) = std::env::var_os("SPEC_DNA_TEST_LIKEC4") else {
        eprintln!("skipped: SPEC_DNA_TEST_LIKEC4 names no LikeC4 executable");
        return;
    };
    let real = real.to_str().unwrap().to_string();
    let r = Repo::with_config(&config(TABLE));
    r.write("docs/system/model.c4", REAL_MODEL);
    r.write("src/a.rs", "fn a() {}\n");
    r.commit("base");
    let run = |args: &[&str]| r.run_env(args, &[("SPEC_DNA_LIKEC4", &real)], &[]);
    let (code, out, err) = run(&["system", "build"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("built");
    // The whole check and the skip both give exit code 0.
    let (code, out, err) = run(&["system", "build", "--check"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(!out.contains("skipped"), "{out}");
    let (code, out, err) = run(&["system", "build", "--check", "--base", "HEAD"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("skipped LikeC4"), "{out}");
    // A hand edit of the export, with a stamp that matches it, exits with 1.
    let edited = r.read(EXPORT).replace("\"Database\"", "\"Store\"");
    assert_ne!(edited, r.read(EXPORT));
    let stamp = r.read(STAMP);
    let old = stamp.lines().last().unwrap().to_string();
    r.write(EXPORT, &edited);
    r.write(
        STAMP,
        &stamp.replace(&old, &format!("export {}", hex16(edited.as_bytes()))),
    );
    let (code, _, err) = run(&["system", "build", "--check", "--base", "HEAD"]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.starts_with(&format!("{NOTE}the export differs")),
        "{err}"
    );
    assert!(err.contains(REFUSED), "{err}");
}

#[test]
fn rule_3_the_real_likec4_reads_a_file_outside_the_folder_through_a_configuration() {
    let Some(real) = std::env::var_os("SPEC_DNA_TEST_LIKEC4") else {
        eprintln!("skipped: SPEC_DNA_TEST_LIKEC4 names no LikeC4 executable");
        return;
    };
    let real = real.to_str().unwrap().to_string();
    let shared = "model {\n  extra = system 'Extra'\n}\n";
    let json = "{\"include\": {\"paths\": [\"../../shared\"]}}\n";
    let script = "export { default } from '../../shared/conf.mjs'\n";
    let conf = "export default { include: { paths: ['../../shared'] } }\n";
    let cases: [(&str, &str, Option<&str>); 4] = [
        // LikeC4 takes the name after the last `\`, too.
        ("docs/system/x\\likec4.config.json", json, None),
        ("docs/system/.likec4.config.json", json, None),
        ("docs/system/likec4.config.json", json, None),
        ("docs/system/likec4.config.mjs", script, Some(conf)),
    ];
    for (path, text, module) in cases {
        let r = Repo::with_config(&config(TABLE));
        r.write("docs/system/model.c4", REAL_MODEL);
        r.write(path, text);
        r.write("shared/extra.c4", shared);
        if let Some(m) = module {
            r.write("shared/conf.mjs", m);
        }
        r.commit("base");
        let run = |args: &[&str]| r.run_env(args, &[("SPEC_DNA_LIKEC4", &real)], &[]);
        let (code, out, err) = run(&["system", "build"]);
        assert_eq!(code, 0, "{path}: {out}{err}");
        r.commit("built");
        // The included source changes. No file of the model folder changes.
        r.write("shared/extra.c4", &shared.replace("extra =", "other ="));
        let (code, _, err) = run(&["system", "build", "--check"]);
        assert_eq!(code, 1, "{path}: the whole check must fail: {err}");
        let (code, out, err) = run(&["system", "build", "--check", "--base", "HEAD"]);
        assert_eq!(code, 1, "{path}: {out}{err}");
        assert!(!out.contains("skipped"), "{path}: {out}");
        let note = format!("{NOTE}a file of the model differs");
        assert!(err.starts_with(&note), "{path}: {err}");
    }
}

#[test]
fn rule_3_the_real_likec4_drops_a_configuration_whose_extended_file_is_gone() {
    let Some(real) = std::env::var_os("SPEC_DNA_TEST_LIKEC4") else {
        eprintln!("skipped: SPEC_DNA_TEST_LIKEC4 names no LikeC4 executable");
        return;
    };
    let real = real.to_str().unwrap().to_string();
    let theme_config =
        "{\"extends\": \"../../shared/theme.json\", \"exclude\": [\"**/drafts/**\"]}\n";
    for path in ["docs/system/likec4.config.json", "docs/system/.likec4rc"] {
        let r = Repo::with_config(&config(TABLE));
        r.write("docs/system/model.c4", REAL_MODEL);
        r.write(
            "docs/system/drafts/draft.c4",
            "model {\n  draft = system 'Draft'\n}\n",
        );
        r.write(path, theme_config);
        r.write("shared/theme.json", "{}\n");
        r.commit("base");
        let run = |args: &[&str]| r.run_env(args, &[("SPEC_DNA_LIKEC4", &real)], &[]);
        let (code, out, err) = run(&["system", "build"]);
        assert_eq!(code, 0, "{path}: {out}{err}");
        assert!(
            !r.read(EXPORT).contains("draft"),
            "{path}: exclude did not apply"
        );
        r.commit("built");
        // The theme is renamed: LikeC4 drops the whole configuration, so `exclude` is gone.
        r.git(&["mv", "shared/theme.json", "shared/theme2.json"]);
        let (code, _, err) = run(&["system", "build", "--check"]);
        assert_eq!(code, 1, "{path}: the whole check must fail: {err}");
        assert!(err.contains("draft"), "{path}: {err}");
        let (code, out, err) = run(&["system", "build", "--check", "--base", "HEAD"]);
        assert_eq!(code, 1, "{path}: {out}{err}");
        assert!(!out.contains("skipped"), "{path}: {out}");
        assert!(
            err.starts_with(&format!("{NOTE}a file of the model differs")),
            "{path}: {err}"
        );
        // The same, with the rename in a commit.
        r.commit("rename the theme");
        let (code, out, err) = run(&["system", "build", "--check", "--base", "HEAD~1"]);
        assert_eq!(code, 1, "{path}: {out}{err}");
        assert!(!out.contains("skipped"), "{path}: {out}");
    }
}

#[test]
fn rule_3_the_real_likec4_writes_the_folder_in_the_export_of_an_icon() {
    let Some(real) = std::env::var_os("SPEC_DNA_TEST_LIKEC4") else {
        eprintln!("skipped: SPEC_DNA_TEST_LIKEC4 names no LikeC4 executable");
        return;
    };
    let real = real.to_str().unwrap().to_string();
    let outer = Repo::empty();
    let a = outer.dir.join("a");
    std::fs::create_dir_all(&a).unwrap();
    git(&a, &["init", "-q", "-b", "main"]);
    let r = Repo { dir: a.clone() };
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{}", config(TABLE)),
    );
    r.write(
        "docs/system/model.c4",
        &REAL_MODEL.replace("system 'Shop' {", "system 'Shop' {\n        icon ./i.svg"),
    );
    r.write(
        "docs/system/i.svg",
        "<svg xmlns='http://www.w3.org/2000/svg'/>\n",
    );
    r.commit("base");
    let (code, out, err) = r.run_env(&["system", "build"], &[("SPEC_DNA_LIKEC4", &real)], &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        r.read(EXPORT).contains("file://"),
        "the export has no file url"
    );
    r.commit("built");
    // A clone in another folder: the whole check finds another path.
    let b = outer.dir.join("b");
    full_clone(&a, &b);
    let c = Repo { dir: b.clone() };
    let run = |args: &[&str]| c.run_env(args, &[("SPEC_DNA_LIKEC4", &real)], &[]);
    let (code, _, err) = run(&["system", "build", "--check"]);
    assert_eq!(
        code, 1,
        "the whole check must fail in another folder: {err}"
    );
    let (code, out, err) = run(&["system", "build", "--check", "--base", "HEAD"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(!out.contains("skipped"), "{out}");
    assert!(
        err.starts_with(&format!("{NOTE}the export differs")),
        "{err}"
    );
}

const REAL_MODEL: &str = "specification {
    element system
    element container
    element component
}

model {
    shop = system 'Shop' {
        metadata {
            paths 'src/**'
        }
        api = container 'API' {
            description 'The HTTP API'
            metadata {
                paths ['src/api/**', 'tests/api/**']
                owner 'team-a'
            }
            handler = component 'Handler' {
                metadata {
                    paths 'src/api/handler/**'
                }
            }
        }
        db = container 'Database' {
            metadata {
                paths 'src/db/**'
            }
        }
    }
    shop.api -> shop.db 'reads and writes'
}

views {
    view index {
        include *
    }
    view api of shop.api {
        include *
    }
}
";
