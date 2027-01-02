//! Integration tests of the key `[system] tracked` and of `spec-dna system build
//! --check` (ADR 0064, change 1). The spec of the change is the list of rules:
//! each test names its rule. A fake LikeC4 (a shell script) stands in for the
//! program, so no test needs Node. One test runs the real LikeC4 when
//! `SPEC_DNA_TEST_LIKEC4` names its executable.

#![cfg(unix)]

mod common;

use common::*;
use std::path::PathBuf;

const TABLE: &str = "[system]\nlikec4 = \"1.62.0\"\ntracked = true\n";
const MODEL: &str = "model {\n  shop = system 'Shop'\n}\n";
const EXPORT: &str = ".spec-dna/system.json";
const PREFIX: &str = "spec-dna: system build --check:";

/// 3 elements with all kinds of fields, 1 relation, and a view.
const BODY: &str = r#"{"projectId":"default","elements":{"shop":{"id":"shop","kind":"system","title":"Shop","description":"The shop","metadata":{"paths":["src/**"]}},"shop.api":{"id":"shop.api","kind":"container","title":"API","metadata":{"paths":"src/api/**","owner":"team-a"}},"shop.db":{"id":"shop.db","kind":"container","title":"DB","metadata":{"paths":"src/db/**"}}},"relations":{"r1":{"id":"r1","source":{"model":"shop.api"},"target":{"model":"shop.db"},"title":"reads"}},"views":{"index":{"id":"index","nodes":[]}}}"#;

/// The fake LikeC4. It logs its arguments. `validate` exits with the code of
/// `$FAKE_VALIDATE`, and `export json ... -o <file> <model>` exits with the
/// code of `$FAKE_EXPORT`, or else writes `body.json` to `<file>`.
const FAKE: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$*" >> "$here/log"
case "$1" in
    validate)
        echo "validate-stdout"
        echo "validate-stderr" >&2
        exit "${FAKE_VALIDATE:-0}" ;;
    export)
        if [ "${FAKE_EXPORT:-0}" != 0 ]; then echo "export-stderr" >&2; exit "$FAKE_EXPORT"; fi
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

/// A committed tree with one source, and the fake LikeC4 (outside the tree).
fn tree(system: &str) -> Tree {
    let repo = Repo::with_config(&config(system));
    repo.write("docs/system/model.c4", MODEL);
    repo.write("src/a.rs", "fn a() {}\n");
    repo.commit("base");
    let home = Repo::empty();
    home.write("body.json", BODY);
    let fake = stub_bin(&home.dir, "likec4", FAKE);
    Tree { repo, home, fake }
}

impl Tree {
    fn run(&self, args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
        let mut set = vec![("SPEC_DNA_LIKEC4", self.fake.to_str().unwrap())];
        set.extend(env);
        self.repo.run_env(args, &set, &[])
    }

    fn build(&self) -> (i32, String, String) {
        self.run(&["system", "build"], &[])
    }

    fn check(&self, args: &[&str]) -> (i32, String, String) {
        self.check_env(args, &[])
    }

    fn check_env(&self, args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
        let mut all = vec!["system", "build", "--check"];
        all.extend(args);
        self.run(&all, env)
    }

    /// Builds with the body `body`, and puts the body `BODY` back.
    fn build_with(&self, body: &str) {
        self.set_body(body);
        let (code, out, err) = self.build();
        assert_eq!(code, 0, "{out}{err}");
        self.set_body(BODY);
    }

    fn set_body(&self, body: &str) {
        std::fs::write(self.home.dir.join("body.json"), body).unwrap();
    }

    fn log(&self) -> Vec<String> {
        std::fs::read_to_string(self.home.dir.join("log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The names in `.spec-dna/` that a run left as a temporary file.
    fn temps(&self) -> Vec<String> {
        let Ok(read) = std::fs::read_dir(self.repo.dir.join(".spec-dna")) else {
            return Vec::new();
        };
        let names = read.map(|e| e.unwrap().file_name().to_string_lossy().into_owned());
        names
            .filter(|n| n.contains("system-") || n.ends_with(".tmp"))
            .collect()
    }

    /// Runs `--check` and asserts a difference: exit code 1, nothing on the
    /// standard output, 1 line on the standard error, no temporary file and no
    /// change of the tree. It returns the line.
    fn differs(&self, why: &str) -> String {
        let before = tree_bytes(&self.repo.dir);
        let (code, out, err) = self.check(&[]);
        assert_eq!((code, out.as_str()), (1, ""), "{why}: {err}");
        assert_eq!(err.lines().count(), 1, "{why}: {err}");
        assert!(err.starts_with(PREFIX), "{why}: {err}");
        assert_eq!(self.temps(), Vec::<String>::new(), "{why}");
        assert!(
            tree_bytes(&self.repo.dir) == before,
            "{why}: the tree changed"
        );
        err
    }

    /// Runs `--check` and asserts that it is equal, with no change of the tree.
    fn equal(&self, why: &str) -> String {
        let before = tree_bytes(&self.repo.dir);
        let (code, out, err) = self.check(&[]);
        assert_eq!((code, err.as_str()), (0, ""), "{why}: {out}");
        assert_eq!(out.lines().count(), 1, "{why}: {out}");
        assert_eq!(self.temps(), Vec::<String>::new(), "{why}");
        assert!(
            tree_bytes(&self.repo.dir) == before,
            "{why}: the tree changed"
        );
        out
    }
}

/// `BODY` with the text `from` replaced by `to`.
fn edit(from: &str, to: &str) -> String {
    assert!(BODY.contains(from), "{from}");
    BODY.replacen(from, to, 1)
}

#[test]
fn rule_1_the_key_must_be_a_boolean() {
    for value in ["\"yes\"", "1", "[true]", "\"true\""] {
        let t = tree(&format!(
            "[system]\nlikec4 = \"1.62.0\"\ntracked = {value}\n"
        ));
        for args in [
            &["system", "build"][..],
            &["system", "build", "--check"],
            &["check"],
        ] {
            let (code, out, err) = t.run(args, &[]);
            assert_eq!((code, out.as_str()), (3, ""), "{value} {args:?}: {err}");
            assert!(
                err.contains("`system.tracked` must be a boolean"),
                "{value}: {err}"
            );
        }
        assert!(t.log().is_empty(), "{value}");
    }
    for value in ["true", "false"] {
        let t = tree(&format!(
            "[system]\nlikec4 = \"1.62.0\"\ntracked = {value}\n"
        ));
        assert_eq!(t.repo.run(&["check"]).0, 0, "{value}");
    }
}

#[test]
fn rule_2_an_export_that_git_tracks_is_refused_without_the_key() {
    for table in [
        "[system]\nlikec4 = \"1.62.0\"\n",
        "[system]\nlikec4 = \"1.62.0\"\ntracked = false\n",
    ] {
        let t = tree(table);
        assert_eq!(t.build().0, 0);
        t.repo.commit("export");
        let before = tree_bytes(&t.repo.dir);
        t.set_body(&edit("The shop", "The store"));
        let (code, out, err) = t.build();
        assert_eq!((code, out.as_str()), (3, ""), "{table}: {err}");
        assert!(
            err.contains("`.spec-dna/system.json` is a file that git tracks"),
            "{err}"
        );
        assert_eq!(t.log().len(), 2, "LikeC4 ran again: {table}");
        assert!(tree_bytes(&t.repo.dir) == before, "{table}");
    }
}

#[test]
fn rule_2_the_warning_that_git_does_not_ignore_stays_without_the_key() {
    for table in [
        "[system]\nlikec4 = \"1.62.0\"\n",
        "[system]\nlikec4 = \"1.62.0\"\ntracked = false\n",
    ] {
        let t = tree(table);
        let (code, _, err) = t.build();
        assert_eq!(code, 0, "{err}");
        assert!(
            err.contains(
                "warning: git does not ignore `.spec-dna/system.json` and `.spec-dna/system.json.stamp`"
            ),
            "{err}"
        );
        t.repo.write(".gitignore", "/.spec-dna/system.json*\n");
        let (code, _, err) = t.build();
        assert_eq!((code, err.as_str()), (0, ""), "{table}");
    }
}

#[test]
fn rule_3_a_tracked_build_replaces_the_tracked_files_and_does_not_warn() {
    let t = tree(TABLE);
    let (code, out, err) = t.build();
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    t.repo.commit("export");
    let tracked = t.repo.git_out(&["ls-files", ".spec-dna"]);
    assert_eq!(
        tracked,
        ".spec-dna/system.json\n.spec-dna/system.json.stamp"
    );
    let old = t.repo.read(EXPORT);
    t.set_body(&edit("The shop", "The store"));
    let (code, out, err) = t.build();
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let new = t.repo.read(EXPORT);
    assert!(new != old && new.contains("The store"), "{new}");
    // The stamp holds the new export, so `check` is clean.
    let (code, out, err) = t.repo.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD651"), "{out}");
    assert_eq!(t.temps(), Vec::<String>::new());
}

#[test]
fn rule_3_a_tracked_build_warns_if_git_ignores_a_file() {
    let t = tree(TABLE);
    t.repo.write(".gitignore", "/.spec-dna/system.json*\n");
    let (code, out, err) = t.build();
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(err.lines().count(), 2, "{err}");
    for file in [".spec-dna/system.json", ".spec-dna/system.json.stamp"] {
        let line = err.lines().find(|l| l.contains(&format!("`{file}`")));
        let line = line.unwrap_or_else(|| panic!("no warning for {file}: {err}"));
        assert!(line.starts_with("spec-dna: warning: git ignores"), "{line}");
        assert!(line.contains("a clone has no such file"), "{line}");
    }
    assert!(!err.contains("does not ignore"), "{err}");
    // A rule for the stamp alone warns for the stamp alone.
    t.repo.write(".gitignore", "*.stamp\n");
    let (code, _, err) = t.build();
    assert_eq!(code, 0, "{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.contains("`.spec-dna/system.json.stamp`"), "{err}");
    // A file that git tracks is no file that git ignores.
    t.repo.git(&["add", "-f", ".spec-dna/system.json.stamp"]);
    let (code, _, err) = t.build();
    assert_eq!((code, err.as_str()), (0, ""));
}

#[test]
fn rule_3_init_reconfigure_keeps_the_key() {
    for table in [
        "[system]\nmodel = \"docs/system\"\nlikec4 = \"1.62.0\"\ntracked = true\n",
        "system = { likec4 = \"1.62.0\", tracked = true }\n",
        "system.likec4 = \"1.62.0\"\nsystem.tracked = true\n",
    ] {
        let t = tree(table);
        let (code, out, err) = t.repo.run(&["init", "--reconfigure", "--non-interactive"]);
        assert_eq!(code, 0, "{table}: {out}{err}");
        let text = t.repo.read("spec-dna.toml");
        assert!(text.contains("tracked = true"), "{table}: {text}");
        let (code, out, err) = t.build();
        assert_eq!((code, err.as_str()), (0, ""), "{table}: {out}");
        t.repo.commit("export");
        assert_eq!(t.build().0, 0, "{table}: a tracked export is replaced");
    }
}

/// Puts the programs `node` and `npx` that log each start before the real
/// `PATH`. It returns the value of `PATH` and the log.
fn spy_path(t: &Tree) -> (String, PathBuf) {
    let bin = t.home.dir.join("spy");
    let log = t.home.dir.join("spy.log");
    let script = format!("#!/bin/sh\necho \"$0\" >> {}\n", log.display());
    for name in ["node", "npx", "likec4"] {
        stub_bin(&bin, name, &script);
    }
    (path_with(&bin), log)
}

fn clone_of(t: &Tree) -> Repo {
    let copy = Repo::empty();
    let from = t.repo.dir.to_str().unwrap();
    git(
        &t.repo.dir,
        &["clone", "-q", from, copy.dir.to_str().unwrap()],
    );
    copy
}

#[test]
fn rule_4_a_clone_gives_the_check_result_of_the_tree_and_starts_no_program() {
    let t = tree(TABLE);
    // A file of code that no element owns, and an element that no file matches.
    t.repo.write("tools/gen.rs", "fn gen() {}\n");
    t.set_body(&edit("\"src/db/**\"", "\"nothing/**\""));
    assert_eq!(t.build().0, 0);
    t.repo.commit("export");
    let (path, spy) = spy_path(&t);
    let run = |dir: &Repo| {
        dir.run_env(
            &["check", "--all"],
            &[("PATH", &path)],
            &["SPEC_DNA_LIKEC4"],
        )
    };
    let (code, out, err) = run(&t.repo);
    assert!(
        out.contains("SD65"),
        "the tree has a finding of SD653 to SD655: {out}{err}"
    );
    let copy = clone_of(&t);
    assert!(copy.dir.join(EXPORT).exists());
    let got = run(&copy);
    assert_eq!(
        (code, out.as_str(), err.as_str()),
        (got.0, got.1.as_str(), got.2.as_str())
    );
    assert!(!out.contains("SD651") && !out.contains("SD652"), "{out}");
    assert!(!spy.exists(), "a program started");
    // The same clone of an export that git ignores has SD651.
    let u = tree("[system]\nlikec4 = \"1.62.0\"\n");
    u.repo.write(".gitignore", "/.spec-dna/system.json*\n");
    assert_eq!(u.build().0, 0);
    u.repo.commit("sources");
    let (_, out, _) = run(&clone_of(&u));
    assert!(out.contains("SD651"), "{out}");
    // `--check` works in the clone.
    let fake = clone_of(&t);
    let (code, out, err) = fake.run_env(
        &["system", "build", "--check"],
        &[("SPEC_DNA_LIKEC4", t.fake.to_str().unwrap())],
        &[],
    );
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
}

#[test]
fn rule_5_an_equal_export_gives_exit_code_0_and_changes_no_file() {
    let t = tree(TABLE);
    assert_eq!(t.build().0, 0);
    let out = t.equal("equal");
    assert!(
        out.contains(EXPORT) && out.contains("1.62.0") && out.contains("3 elements"),
        "{out}"
    );
    assert!(out.contains("1 relations"), "{out}");
    let log = t.log();
    assert_eq!(log.len(), 4, "{log:?}");
    assert_eq!(log[2], "validate docs/system");
    let tmp = "/.spec-dna/.spec-dna-system-";
    let args = log[3]
        .strip_prefix("export json --skip-layout -o ")
        .unwrap();
    let (file, model) = args.rsplit_once(' ').unwrap();
    assert!(file.contains(tmp) && file.ends_with(".json"), "{file}");
    assert_eq!(model, "docs/system");
    // The option needs no `tracked`.
    let t = tree("[system]\nlikec4 = \"1.62.0\"\n");
    assert_eq!(t.build().0, 0);
    t.equal("untracked");
}

#[test]
fn rule_5_no_likec4_stops_with_exit_code_3_before_any_run() {
    let t = tree("[system]\ntracked = true\n");
    let before = tree_bytes(&t.repo.dir);
    let (code, out, err) = t.check(&[]);
    assert_eq!((code, out.as_str()), (3, ""));
    assert!(err.contains("`[system] likec4`"), "{err}");
    assert!(t.log().is_empty());
    assert!(tree_bytes(&t.repo.dir) == before);
    let t = tree("");
    assert_eq!(t.check(&[]).0, 3);
}

/// A case: its name, an edit of the tree, and a word of the message.
type Case = (&'static str, fn(&Tree), &'static str);

#[test]
fn rule_5_a_stale_or_unreadable_export_stops_before_likec4_starts() {
    let cases: [Case; 6] = [
        (
            "no export",
            |t| std::fs::remove_file(t.repo.dir.join(EXPORT)).unwrap(),
            "is missing",
        ),
        (
            "no stamp",
            |t| std::fs::remove_file(t.repo.dir.join(format!("{EXPORT}.stamp"))).unwrap(),
            "has no stamp",
        ),
        (
            "a source changed",
            |t| t.repo.write("docs/system/model.c4", "model {}\n"),
            "sources",
        ),
        (
            "an edit by hand",
            |t| t.repo.write(EXPORT, &format!("{}\n", t.repo.read(EXPORT))),
            "changed after its stamp",
        ),
        (
            "not JSON",
            |t| t.repo.write(EXPORT, "not json"),
            "unreadable",
        ),
        (
            "a bad stamp",
            |t| t.repo.write(&format!("{EXPORT}.stamp"), "bad"),
            "unreadable",
        ),
    ];
    for (why, edit, word) in cases {
        let t = tree(TABLE);
        assert_eq!(t.build().0, 0);
        edit(&t);
        let logged = t.log().len();
        let line = t.differs(why);
        assert!(line.contains(word), "{why}: {line}");
        assert!(line.contains("spec-dna system build"), "{why}: {line}");
        assert_eq!(t.log().len(), logged, "{why}: LikeC4 started");
    }
    // A stamp of another version of LikeC4.
    let t = tree(TABLE);
    assert_eq!(t.build().0, 0);
    t.repo.write(
        "spec-dna.toml",
        &t.repo.read("spec-dna.toml").replace("1.62.0", "1.63.0"),
    );
    let line = t.differs("version");
    assert!(line.contains("names LikeC4 1.62.0"), "{line}");
}

#[test]
fn rule_5_a_failed_run_of_likec4_gives_the_exit_code_of_system_build() {
    let t = tree(TABLE);
    assert_eq!(t.build().0, 0);
    let before = tree_bytes(&t.repo.dir);
    let cases = [
        ("FAKE_VALIDATE", "1", 1, "validate-stderr"),
        ("FAKE_EXPORT", "1", 1, "export-stderr"),
        ("SPEC_DNA_LIKEC4", "/nonexistent/likec4", 4, "cannot start"),
    ];
    for (name, value, want, text) in cases {
        let (code, out, err) = t.check_env(&[], &[(name, value)]);
        assert_eq!((code, out.as_str()), (want, ""), "{name}: {err}");
        assert!(err.contains(text), "{name}: {err}");
        assert_eq!(t.temps(), Vec::<String>::new(), "{name}");
        assert!(tree_bytes(&t.repo.dir) == before, "{name}");
    }
    assert_eq!(t.log().len(), 2 + 1 + 2, "{:?}", t.log());
    // An export that is no export gives the message of the build.
    for body in ["not json", "{\"nodes\":{}}", ""] {
        t.set_body(body);
        let (code, _, err) = t.check(&[]);
        assert_eq!(code, 1, "{body}: {err}");
        assert!(err.contains("the export of LikeC4"), "{body}: {err}");
        assert_eq!(t.temps(), Vec::<String>::new(), "{body}");
    }
    assert!(tree_bytes(&t.repo.dir) == before);
}

#[test]
fn rule_5_a_folder_that_is_not_writable_gives_exit_code_4() {
    use std::os::unix::fs::PermissionsExt;
    let t = tree(TABLE);
    assert_eq!(t.build().0, 0);
    let dir = t.repo.dir.join(".spec-dna");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let writable = std::fs::write(dir.join("probe"), b"").is_ok();
    let (code, out, err) = t.check(&[]);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    if writable {
        eprintln!("skipped: the process can write in a folder with no write mode");
        return;
    }
    assert_eq!((code, out.as_str()), (4, ""), "{err}");
    assert!(
        err.contains("cannot write in the folder of `.spec-dna/system.json`"),
        "{err}"
    );
    assert_eq!(t.log().len(), 2, "LikeC4 started");
    assert_eq!(t.temps(), Vec::<String>::new());
}

#[test]
fn rule_6_the_first_difference_is_named() {
    let (a, b) = (
        "\"shop.db\":{\"id\":\"shop.db\",\"kind\":\"container\",\"title\":\"DB\",\"metadata\":{\"paths\":\"src/db/**\"}}",
        "",
    );
    let no_db = BODY.replacen(&format!(",{a}"), b, 1);
    let cache = edit(
        ",\"shop.db\"",
        ",\"shop.cache\":{\"id\":\"shop.cache\",\"kind\":\"container\",\"title\":\"Cache\"},\"shop.db\"",
    );
    let two_ids = edit("\"title\":\"API\"", "\"title\":\"Api\"").replacen(
        "\"title\":\"Shop\"",
        "\"title\":\"Store\"",
        1,
    );
    let relation_2 = edit(
        "}},\"views\"",
        "},\"r2\":{\"id\":\"r2\",\"source\":{\"model\":\"shop\"},\"target\":{\"model\":\"shop.db\"},\"title\":\"x\"}},\"views\"",
    );
    let cases: Vec<(&str, String, Vec<&str>)> = vec![
        (
            "an element is missing in LikeC4",
            no_db,
            vec!["`shop.db`", "only in the export on disk"],
        ),
        (
            "an element is new in LikeC4",
            cache,
            vec!["`shop.cache`", "only in the run of LikeC4"],
        ),
        (
            "a description",
            edit("The shop", "The store"),
            vec!["`shop`", "`description`"],
        ),
        (
            "a field that 1 side lacks",
            edit("\"description\":\"The shop\",", ""),
            vec!["`shop`", "`description`"],
        ),
        (
            "a key of the metadata",
            edit("team-a", "team-b"),
            vec!["`shop.api`", "`metadata`"],
        ),
        (
            "a path",
            edit("\"src/db/**\"", "\"src/db2/**\""),
            vec!["`shop.db`", "`metadata`"],
        ),
        (
            "the first field in order",
            edit(
                "\"kind\":\"container\",\"title\":\"DB\"",
                "\"kind\":\"component\",\"title\":\"Database\"",
            ),
            vec!["`shop.db`", "`kind`"],
        ),
        ("the first id in order", two_ids, vec!["`shop`", "`title`"]),
        (
            "a title of a relation",
            edit("reads", "writes"),
            vec!["relation 1", "reads", "writes"],
        ),
        (
            "a target of a relation",
            edit(
                "\"target\":{\"model\":\"shop.db\"}",
                "\"target\":{\"model\":\"shop\"}",
            ),
            vec!["relation 1"],
        ),
        (
            "a count of relations",
            relation_2,
            vec!["has 1 relations", "gives 2"],
        ),
    ];
    for (why, body, words) in cases {
        let t = tree(TABLE);
        assert_eq!(t.build().0, 0);
        t.set_body(&body);
        let line = t.differs(why);
        for word in words {
            assert!(line.contains(word), "{why}: {word}: {line}");
        }
    }
}

#[test]
fn rule_6_an_export_that_was_edited_by_hand_and_stamped_again_is_named() {
    // The export of a model that the sources do not give, with a stamp that is true for it.
    let t = tree(TABLE);
    t.build_with(&edit("\"title\":\"DB\"", "\"title\":\"Database\""));
    let (code, out, err) = t.repo.run(&["check", "--all"]);
    assert!(
        !out.contains("SD651") && !err.contains("SD651"),
        "{out}{err}"
    );
    assert_eq!(code, 0, "{out}{err}");
    let line = t.differs("edit by hand");
    assert!(
        line.contains("`shop.db`") && line.contains("`title`"),
        "{line}"
    );
    // A build puts it right.
    assert_eq!(t.build().0, 0);
    t.equal("built again");
}

#[test]
fn rule_6_only_the_ids_of_relations_the_views_and_other_parts_differ() {
    let t = tree(TABLE);
    assert_eq!(t.build().0, 0);
    let views = edit(
        "\"nodes\":[]",
        "\"nodes\":[{\"id\":\"shop\"}],\"edges\":[{\"id\":\"e1\"}]",
    );
    let other_order = "{\"views\":{},\"relations\":{\"rel-9\":{\"title\":\"reads\",\"target\":{\"model\":\"shop.db\"},\"source\":{\"model\":\"shop.api\"},\"id\":\"rel-9\"}},\"elements\":{\"shop.db\":{\"metadata\":{\"paths\":\"src/db/**\"},\"title\":\"DB\",\"kind\":\"container\",\"id\":\"shop.db\"},\"shop.api\":{\"id\":\"shop.api\",\"kind\":\"container\",\"title\":\"API\",\"metadata\":{\"owner\":\"team-a\",\"paths\":\"src/api/**\"}},\"shop\":{\"id\":\"shop\",\"kind\":\"system\",\"title\":\"Shop\",\"description\":\"The shop\",\"metadata\":{\"paths\":[\"src/**\"]}}},\"projectId\":\"other\"}";
    let cases = [
        (
            "an id of a relation",
            edit("\"r1\"", "\"r9\"").replacen("\"id\":\"r1\"", "\"id\":\"r9\"", 1),
        ),
        ("a view", views),
        ("the project", edit("\"default\"", "\"other\"")),
        (
            "the layout of the text",
            format!("{}\n", BODY.replace(',', ", ")),
        ),
        ("the order of the keys", other_order.to_string()),
    ];
    for (why, body) in cases {
        t.set_body(&body);
        t.equal(why);
    }
    // Two relations with the same ends are compared as sorted triples.
    let two = edit(
        "}},\"views\"",
        "},\"r2\":{\"id\":\"r2\",\"source\":{\"model\":\"shop.api\"},\"target\":{\"model\":\"shop.db\"},\"title\":\"a\"}},\"views\"",
    );
    t.build_with(&two);
    t.set_body(&two.replace("\"r1\"", "\"rz\"").replace("\"r2\"", "\"r0\""));
    t.equal("2 relations");
}

#[test]
fn rule_7_the_json_object_has_the_keys_in_order() {
    let t = tree(TABLE);
    assert_eq!(t.build().0, 0);
    let (code, out, err) = t.check(&["--json"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "{\"ok\":true,\"export\":\".spec-dna/system.json\",\"likec4\":\"1.62.0\",\"elements\":3,\"relations\":1,\"difference\":null}\n"
    );
    // `--no-cache` is an option of each command.
    assert_eq!(t.check(&["--json", "--no-cache"]).1, out);
    // A difference: the object on the standard output, and the line on the standard error.
    t.set_body(&edit("reads", "writes"));
    let (code, out, err) = t.check(&["--json"]);
    assert_eq!(code, 1, "{err}");
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(
        out.starts_with("{\"ok\":false,\"export\":\".spec-dna/system.json\",\"likec4\":\"1.62.0\",\"elements\":3,\"relations\":1,\"difference\":\"the relation 1 "),
        "{out}"
    );
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.starts_with(PREFIX), "{err}");
    // A stale export has no counts.
    t.repo.write("docs/system/model.c4", "model {}\n");
    let (code, out, _) = t.check(&["--json"]);
    assert_eq!(code, 1);
    assert!(
        out.starts_with("{\"ok\":false,\"export\":\".spec-dna/system.json\",\"likec4\":\"1.62.0\",\"elements\":null,\"relations\":null,\"difference\":\""),
        "{out}"
    );
    // A stop of another kind gives no object.
    let (code, out, _) = t.check_env(&["--json"], &[("FAKE_VALIDATE", "1")]);
    assert_eq!(code, 1);
    assert_ne!(out, "");
    let t = tree("[system]\ntracked = true\n");
    assert_eq!(
        t.check(&["--json"]),
        (3, String::new(), t.check(&["--json"]).2)
    );
}

#[test]
fn rule_7_the_option_check_takes_no_other_option_than_json() {
    let t = tree(TABLE);
    assert_eq!(t.build().0, 0);
    let before = tree_bytes(&t.repo.dir);
    let logged = t.log().len();
    for args in [
        &["system", "build", "--check", "--all"][..],
        &["system", "build", "--check", "--base", "main"],
        &["system", "build", "--check", "--dry-run"],
        &["system", "build", "--check", "extra"],
        &["system", "--check"],
        &["check", "--check"],
        &["status", "--check"],
        &["context", "--check", "src/a.rs"],
    ] {
        let (code, out, err) = t.run(args, &[]);
        assert_eq!((code, out.as_str()), (2, ""), "{args:?}: {err}");
    }
    assert_eq!(t.log().len(), logged);
    assert!(tree_bytes(&t.repo.dir) == before);
    let (code, out, _) = t.repo.run(&["system", "build", "--help"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("usage: spec-dna system build [--json] [--check]"),
        "{out}"
    );
    assert!(out.contains("system build --check"), "{out}");
}

#[test]
fn rule_8_a_stamp_of_a_copy_in_another_folder_gives_exit_code_0() {
    let a = tree(TABLE);
    assert_eq!(a.build().0, 0);
    // Another folder: LikeC4 gives other ids of relations for the same sources,
    // and `system build` gives them the same ids (ADR 0065).
    let b = tree(TABLE);
    b.set_body(&edit("\"r1\"", "\"r7\"").replacen("\"id\":\"r1\"", "\"id\":\"r7\"", 1));
    assert_eq!(b.build().0, 0);
    assert!(a.repo.read(EXPORT) == b.repo.read(EXPORT));
    b.equal("own build");
    for file in [EXPORT.to_string(), format!("{EXPORT}.stamp")] {
        b.repo.write(&file, &a.repo.read(&file));
    }
    b.equal("stamp of the other folder");
}

#[test]
fn rule_8_the_real_likec4_gives_exit_code_0_in_2_folders_of_another_depth() {
    let Some(real) = std::env::var_os("SPEC_DNA_TEST_LIKEC4") else {
        eprintln!("skipped: SPEC_DNA_TEST_LIKEC4 names no LikeC4 executable");
        return;
    };
    let real = real.to_str().unwrap().to_string();
    let setup = |dir: &std::path::Path| {
        git(dir, &["init", "-q", "-b", "main"]);
        let repo = Repo {
            dir: dir.to_path_buf(),
        };
        repo.write(
            "spec-dna.toml",
            &format!("spec-dna = \"{VERSION}\"\n{}", config(TABLE)),
        );
        repo.write("docs/system/model.c4", REAL_MODEL);
        repo.commit("base");
        repo
    };
    let outer = Repo::empty();
    let shallow = outer.dir.join("a");
    let deep = outer.dir.join("x/y/z/w/v");
    std::fs::create_dir_all(&shallow).unwrap();
    std::fs::create_dir_all(&deep).unwrap();
    // Each `Repo` of a folder below `outer` is removed with `outer`.
    let (a, b) = (setup(&shallow), setup(&deep));
    let run = |r: &Repo, args: &[&str]| r.run_env(args, &[("SPEC_DNA_LIKEC4", &real)], &[]);
    for r in [&a, &b] {
        let (code, out, err) = run(r, &["system", "build"]);
        assert_eq!(code, 0, "{out}{err}");
    }
    // `system build` gives the relations ids that depend only on the model, so
    // the 2 exports are equal (LikeC4 1.62.0, ADR 0065).
    assert!(a.read(EXPORT) == b.read(EXPORT), "the exports differ");
    for r in [&a, &b] {
        let (code, out, err) = run(r, &["system", "build", "--check"]);
        assert_eq!((code, err.as_str()), (0, ""), "{out}");
        assert!(
            out.contains("4 elements") && out.contains("1 relations"),
            "{out}"
        );
    }
    // The export of the shallow folder is true for the deep folder, and the other way.
    for (from, to) in [(&a, &b), (&b, &a)] {
        let saved = (to.read(EXPORT), to.read(&format!("{EXPORT}.stamp")));
        for file in [EXPORT.to_string(), format!("{EXPORT}.stamp")] {
            to.write(&file, &from.read(&file));
        }
        let (code, out, err) = run(to, &["system", "build", "--check", "--json"]);
        assert_eq!(code, 0, "{out}{err}");
        assert!(out.starts_with("{\"ok\":true,"), "{out}");
        to.write(EXPORT, &saved.0);
        to.write(&format!("{EXPORT}.stamp"), &saved.1);
    }
    // A change of the model is a difference.
    a.write(
        "docs/system/model.c4",
        &REAL_MODEL.replace("'Database'", "'Store'"),
    );
    let (code, _, err) = run(&a, &["system", "build", "--check"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("sources"), "{err}");
    // An export that a person edited after the build.
    let (code, _, err) = run(&a, &["system", "build"]);
    assert_eq!(code, 0, "{err}");
    let hand = a.read(EXPORT).replace("\"Store\"", "\"Database\"");
    a.write(EXPORT, &hand);
    let (code, _, err) = run(&a, &["system", "build", "--check"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.starts_with(PREFIX), "{err}");
}

/// The model of the probe: 4 elements, 1 relation and 2 views.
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
