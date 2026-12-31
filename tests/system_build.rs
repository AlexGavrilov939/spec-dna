//! Integration tests of the table `[system]` and of `spec-dna system build`
//! (ADR 0063, change 1). The spec of the change is the list of rules: each test
//! names its rule. A fake LikeC4 (a shell script) stands in for the program, so
//! no test needs Node. One test runs the real LikeC4 when
//! `SPEC_DNA_TEST_LIKEC4` names its executable.

#![cfg(unix)]

mod common;

use common::*;
use std::path::PathBuf;

const TABLE: &str = "[system]\nlikec4 = \"1.62.0\"\n";
const BODY: &str = r#"{"projectId":"default","elements":{"shop":{"id":"shop"},"shop.api":{"id":"shop.api"},"shop.db":{"id":"shop.db"}},"relations":{}}"#;
const MODEL: &str = "model {\n  shop = system 'Shop'\n}\n";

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
    fake: PathBuf,
}

/// A committed tree with one source and the fake LikeC4 (not committed).
fn tree(system: &str) -> Tree {
    let repo = Repo::with_config(&config(system));
    repo.write("docs/system/model.c4", MODEL);
    repo.write(
        "docs/system/notes.md",
        "---\ntype: product\nstatus: active\n---\n# Notes\n",
    );
    repo.write("src/a.rs", "fn a() {}\n");
    repo.commit("base");
    repo.write("fake/body.json", BODY);
    let fake = stub_bin(&repo.dir.join("fake"), "likec4", FAKE);
    Tree { repo, fake }
}

impl Tree {
    fn build(&self, args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
        let mut all = vec!["system", "build"];
        all.extend(args);
        let mut set = vec![("SPEC_DNA_LIKEC4", self.fake.to_str().unwrap())];
        set.extend(env);
        self.repo.run_env(&all, &set, &[])
    }

    fn ok(&self) -> String {
        let (code, out, err) = self.build(&[], &[]);
        assert_eq!(code, 0, "{out}{err}");
        out
    }

    fn log(&self) -> Vec<String> {
        std::fs::read_to_string(self.repo.dir.join("fake/log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The value of a line of the stamp.
    fn stamp(&self, key: &str) -> String {
        let text = self.repo.read(".spec-dna/system.json.stamp");
        let line = text
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{key} ")));
        line.unwrap_or_else(|| panic!("no `{key}` in {text}"))
            .to_string()
    }

    /// The names in `.spec-dna/` that a build left as a temporary file.
    fn temps(&self) -> Vec<String> {
        let dir = self.repo.dir.join(".spec-dna");
        let Ok(read) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let names = read.map(|e| e.unwrap().file_name().to_string_lossy().into_owned());
        names
            .filter(|n| n.contains("system-") || n.ends_with(".tmp"))
            .collect()
    }

    fn write_old(&self) {
        self.repo.write(".spec-dna/system.json", "old export");
        self.repo.write(".spec-dna/system.json.stamp", "old stamp");
    }

    fn assert_old(&self) {
        assert_eq!(self.repo.read(".spec-dna/system.json"), "old export");
        assert_eq!(self.repo.read(".spec-dna/system.json.stamp"), "old stamp");
        assert_eq!(self.temps(), Vec::<String>::new());
    }
}

#[test]
fn rule_1_the_defaults_name_the_folder_and_the_export() {
    let t = tree(TABLE);
    t.ok();
    assert_eq!(t.log()[0], "validate docs/system");
    assert_eq!(t.repo.read(".spec-dna/system.json"), BODY);
    let table = "[system]\nlikec4 = \"2.0.0-rc.1\"\nmodel = \"./arch/\"\nexport = \"out/m.json\"\nignore = [\"a/**\"]\n";
    let t = tree(table);
    t.repo.write("arch/x.c4", MODEL);
    t.ok();
    assert_eq!(t.log()[0], "validate arch");
    assert_eq!(t.repo.read("out/m.json"), BODY);
    assert!(t.repo.dir.join("out/m.json.stamp").exists());
}

#[test]
fn rule_1_a_bad_table_is_an_error_with_exit_code_3() {
    let cases = [
        ("bogus = 1", "unknown key `system.bogus`"),
        ("model = 3", "`system.model` must be a string"),
        ("likec4 = 1", "`system.likec4` must be a string"),
        ("export = true", "`system.export` must be a string"),
        (
            "ignore = \"x\"",
            "`system.ignore` must be an array of strings",
        ),
        ("ignore = [1]", "`system.ignore` must hold strings"),
        ("likec4 = \"latest\"", "`system.likec4`"),
        ("likec4 = \"1 2\"", "`system.likec4`"),
        ("likec4 = \"1.0@x\"", "`system.likec4`"),
        ("likec4 = \"\"", "`system.likec4`"),
        ("export = \"../x.json\"", "`system.export`"),
        ("export = \"/tmp/x.json\"", "`system.export`"),
        ("model = \"a/../b\"", "`system.model`"),
        ("model = \"\"", "`system.model`"),
        ("ignore = [\"/abs\"]", "`system.ignore`"),
        ("ignore = [\"a\", \"a\"]", "`system.ignore`"),
        ("ignore = [\"../x\"]", "`system.ignore`"),
        ("ignore = [\"\"]", "`system.ignore`"),
    ];
    for (line, message) in cases {
        let extra = if line.starts_with("likec4") {
            ""
        } else {
            "likec4 = \"1.62.0\"\n"
        };
        let t = tree(&format!("[system]\n{extra}{line}\n"));
        let (code, out, err) = t.build(&[], &[]);
        assert_eq!(code, 3, "{line}: {out}{err}");
        assert!(err.contains(message), "{line}: {err}");
        assert!(t.log().is_empty(), "{line}");
        // The other commands read the same table.
        let (code, _, err) = t.repo.run(&["check"]);
        assert_eq!(code, 3, "{line}: {err}");
    }
    let t = tree("[system]\nlikec4 = \"1.62.0\"\nignore = [\"a/**\", \"b/*.rs\"]\n");
    assert_eq!(t.repo.run(&["check"]).0, 0);
    assert_eq!(tree("[system]\n").repo.run(&["check"]).0, 0);
}

#[test]
fn rule_2_no_table_gives_the_output_of_a_tree_with_no_system_model() {
    let t = tree("");
    let (code, out, err) = t.repo.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(err, "");
    let (code, out, err) = t.build(&[], &[]);
    assert_eq!((code, out.as_str()), (3, ""));
    assert!(err.contains("`[system] likec4`"), "{err}");
    assert!(!t.repo.dir.join(".spec-dna").exists());
}

#[test]
fn rule_3_no_likec4_stops_with_exit_code_3_before_any_run() {
    let t = tree("[system]\nmodel = \"docs/system\"\n");
    t.write_old();
    let (code, out, err) = t.build(&[], &[]);
    assert_eq!((code, out.as_str()), (3, ""));
    assert!(err.contains("`[system] likec4`"), "{err}");
    assert!(t.log().is_empty());
    t.assert_old();
}

#[test]
fn rule_3_a_failed_validate_keeps_the_old_export_and_stamp() {
    let t = tree(TABLE);
    t.write_old();
    let (code, out, err) = t.build(&[], &[("FAKE_VALIDATE", "1")]);
    assert_eq!(code, 1, "{out}{err}");
    assert_eq!(out, "");
    assert!(
        err.contains("validate-stdout") && err.contains("validate-stderr"),
        "{err}"
    );
    assert!(
        err.contains("validate") && err.contains("exited with code 1"),
        "{err}"
    );
    assert_eq!(t.log(), ["validate docs/system"]);
    t.assert_old();
}

#[test]
fn rule_3_a_failed_export_keeps_the_old_export_and_stamp() {
    let t = tree(TABLE);
    t.write_old();
    let (code, out, err) = t.build(&[], &[("FAKE_EXPORT", "1")]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("export-stderr"), "{err}");
    assert_eq!(t.log().len(), 2);
    t.assert_old();
}

#[test]
fn rule_3_the_steps_run_in_order_with_the_arguments_of_the_adr() {
    let t = tree(TABLE);
    let out = t.ok();
    let log = t.log();
    assert_eq!(log.len(), 2, "{log:?}");
    assert_eq!(log[0], "validate docs/system");
    let root = std::fs::canonicalize(&t.repo.dir).unwrap();
    let tmp = format!("{}/.spec-dna/.spec-dna-system-", root.display());
    let args = log[1]
        .strip_prefix("export json --skip-layout -o ")
        .unwrap();
    let (file, model) = args.rsplit_once(' ').unwrap();
    assert!(file.starts_with(&tmp) && file.ends_with(".json"), "{file}");
    assert_eq!(model, "docs/system");
    // The output of the fake never reaches the standard output.
    assert!(!out.contains("-stdout"), "{out}");
    assert_eq!(t.temps(), Vec::<String>::new());
    assert_eq!(t.repo.read(".spec-dna/system.json"), BODY);
}

#[test]
fn rule_3_an_export_with_no_elements_object_is_refused() {
    for body in [
        "{\"nodes\":{}}",
        "{\"elements\":[]}",
        "{\"elements\":null}",
        "not json",
        "",
        "[1]",
    ] {
        let t = tree(TABLE);
        t.write_old();
        t.repo.write("fake/body.json", body);
        let (code, out, err) = t.build(&[], &[]);
        assert_eq!(code, 1, "{body}: {out}{err}");
        assert!(err.contains("the export of LikeC4"), "{body}: {err}");
        t.assert_old();
    }
}

#[test]
fn rule_3_an_export_path_that_goes_through_a_link_is_refused() {
    let t = tree(TABLE);
    let outside = Repo::empty();
    std::os::unix::fs::symlink(&outside.dir, t.repo.dir.join(".spec-dna")).unwrap();
    let (code, out, err) = t.build(&[], &[]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("nothing changed"), "{err}");
    assert!(t.log().is_empty());
    assert_eq!(std::fs::read_dir(&outside.dir).unwrap().count(), 0);
}

#[test]
fn rule_4_a_command_that_cannot_start_gives_exit_code_4() {
    let t = tree(TABLE);
    t.write_old();
    let (code, out, err) = t.build(&[], &[("SPEC_DNA_LIKEC4", "/nonexistent/likec4")]);
    assert_eq!((code, out.as_str()), (4, ""), "{err}");
    assert!(err.contains("cannot start `/nonexistent/likec4`"), "{err}");
    t.assert_old();
}

#[test]
fn rule_4_without_the_variable_the_command_is_npx_with_the_pin() {
    let t = tree(TABLE);
    let bin = t.repo.dir.join("npxbin");
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> {0}/npx.log\nshift 2\nexec {1} \"$@\"\n",
        t.repo.dir.display(),
        t.fake.display()
    );
    stub_bin(&bin, "npx", &script);
    let path = path_with(&bin);
    let (code, out, err) = t.repo.run_env(
        &["system", "build"],
        &[("PATH", &path)],
        &["SPEC_DNA_LIKEC4"],
    );
    assert_eq!(code, 0, "{out}{err}");
    let log = std::fs::read_to_string(t.repo.dir.join("npx.log")).unwrap();
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines[0], "--yes likec4@1.62.0 validate docs/system");
    assert!(
        lines[1].starts_with("--yes likec4@1.62.0 export json --skip-layout -o "),
        "{log}"
    );
    // An npx that is absent is a command that cannot start. The run needs
    // `git` on the path, and it must not find a real `npx`.
    let usr = |p: &str| std::path::Path::new(p).exists();
    if !usr("/usr/bin/git") || usr("/usr/bin/npx") {
        return;
    }
    let empty = t.repo.dir.join("emptybin");
    std::fs::create_dir_all(&empty).unwrap();
    let both = std::env::join_paths([empty.as_path(), std::path::Path::new("/usr/bin")]).unwrap();
    let both = both.to_str().unwrap();
    let (code, _, err) = t.repo.run_env(
        &["system", "build"],
        &[("PATH", both)],
        &["SPEC_DNA_LIKEC4"],
    );
    assert_eq!(code, 4, "{err}");
    assert!(
        err.contains("cannot start `npx --yes likec4@1.62.0`"),
        "{err}"
    );
}

#[test]
fn rule_5_the_stamp_holds_the_sources_the_version_and_the_export() {
    let t = tree(TABLE);
    t.ok();
    let text = t.repo.read(".spec-dna/system.json.stamp");
    let keys: Vec<&str> = text.lines().map(|l| l.split(' ').next().unwrap()).collect();
    assert_eq!(
        keys,
        ["spec-dna-system-stamp", "sources", "likec4", "export"]
    );
    assert_eq!(t.stamp("likec4"), "1.62.0");
    for key in ["sources", "export"] {
        let v = t.stamp(key);
        assert!(
            v.len() == 16 && v.bytes().all(|b| b.is_ascii_hexdigit()),
            "{v}"
        );
    }
    // The first 8 bytes of SHA-256 over the bytes of the export, and over the
    // text `spec-dna-system 1\n<path> <hash of the bytes>\n` of the one source.
    assert_eq!(t.stamp("export"), "37587d835e9973f6");
    assert_eq!(t.stamp("sources"), "89e3f2b4986811d7");
    let first = t.stamp("export");
    t.repo.write("fake/body.json", &format!("{BODY}\n"));
    t.ok();
    assert_ne!(t.stamp("export"), first);
}

#[test]
fn rule_5_the_hash_of_the_sources_follows_the_sources_only() {
    let t = tree(TABLE);
    t.ok();
    let h0 = t.stamp("sources");
    // Another file, in the folder or outside it, leaves the hash as it was.
    t.repo.write(
        "docs/system/notes.md",
        "---\ntype: product\nstatus: active\n---\n# Other notes\n",
    );
    t.repo.write("docs/system/model.c4.bak", "x");
    t.repo.write("src/a.rs", "fn b() {}\n");
    t.repo.write("docs/other.c4", "x");
    t.ok();
    assert_eq!(t.stamp("sources"), h0);
    // A source changes it: `.c4`, `.likec4` and `likec4.config.json`.
    let mut seen = vec![h0];
    for (path, text) in [
        (
            "docs/system/model.c4",
            "model {\n  shop = system 'Shop 2'\n}\n",
        ),
        ("docs/system/sub/more.likec4", "model {}\n"),
        ("docs/system/likec4.config.json", "{\"name\":\"x\"}\n"),
        ("docs/system/likec4.config.json", "{\"name\":\"y\"}\n"),
    ] {
        t.repo.write(path, text);
        t.ok();
        let h = t.stamp("sources");
        assert!(!seen.contains(&h), "{path}");
        seen.push(h);
    }
    // A commit of the same sources leaves the hash as it was.
    let h = seen.last().unwrap().clone();
    t.repo.write(".gitignore", "/.spec-dna/system.json*\n");
    t.repo.commit("sources");
    t.ok();
    assert_eq!(t.stamp("sources"), h);
}

#[test]
fn rule_5_an_untracked_source_counts_and_an_ignored_one_does_not() {
    let t = tree(TABLE);
    t.repo
        .write(".gitignore", "/.spec-dna/system.json*\ndocs/system/skip/\n");
    t.repo.commit("ignore");
    t.ok();
    let h0 = t.stamp("sources");
    t.repo.write("docs/system/skip/hidden.c4", "model {}\n");
    t.ok();
    assert_eq!(t.stamp("sources"), h0);
    t.repo.write("docs/system/new.c4", "model {}\n");
    t.ok();
    assert_ne!(t.stamp("sources"), h0);
    // A tracked source that is deleted is no source.
    t.repo.git(&["add", "docs/system/new.c4"]);
    t.repo.commit("new");
    t.ok();
    let h1 = t.stamp("sources");
    std::fs::remove_file(t.repo.dir.join("docs/system/new.c4")).unwrap();
    t.ok();
    assert_ne!(t.stamp("sources"), h1);
    assert_eq!(t.stamp("sources"), h0);
}

#[test]
fn rule_6_the_output_is_one_line_or_one_json_object() {
    let t = tree(TABLE);
    let out = t.ok();
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.starts_with("wrote .spec-dna/system.json (3 elements) and .spec-dna/system.json.stamp: likec4 1.62.0, sources "), "{out}");
    let (code, out, err) = t.build(&["--json", "--no-cache"], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.lines().count(), 1, "{out}");
    let want = format!(
        "{{\"export\":\".spec-dna/system.json\",\"stamp\":\".spec-dna/system.json.stamp\",\"likec4\":\"1.62.0\",\"sources\":\"{}\",\"export_hash\":\"{}\",\"elements\":3}}\n",
        t.stamp("sources"),
        t.stamp("export")
    );
    assert_eq!(out, want);
}

#[test]
fn rule_6_a_file_that_git_does_not_ignore_gives_a_warning_and_no_edit() {
    let t = tree(TABLE);
    let (_, _, err) = t.build(&[], &[]);
    assert!(
        err.contains(
            "warning: git does not ignore `.spec-dna/system.json` and `.spec-dna/system.json.stamp`"
        ),
        "{err}"
    );
    assert!(err.contains("`/.spec-dna/system.json*`"), "{err}");
    assert!(!t.repo.dir.join(".gitignore").exists());
    t.repo.write(".gitignore", "/.spec-dna/system.json*\n");
    let (code, _, err) = t.build(&[], &[]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(t.repo.read(".gitignore"), "/.spec-dna/system.json*\n");
}

#[test]
fn rule_6_the_usage_is_system_build() {
    let t = tree(TABLE);
    for args in [
        &["system"][..],
        &["system", "other"],
        &["system", "build", "extra"],
        &["system", "build", "--bogus"],
    ] {
        let (code, _, err) =
            t.repo
                .run_env(args, &[("SPEC_DNA_LIKEC4", t.fake.to_str().unwrap())], &[]);
        assert_eq!(code, 2, "{args:?}: {err}");
    }
    assert!(t.log().is_empty());
    let (code, out, _) = t.repo.run(&["system", "build", "--help"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("usage: spec-dna system build [--json]"),
        "{out}"
    );
}

/// The model of the probe of the change: 4 elements and their `paths`.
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
            technology 'Rust'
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

#[test]
fn rule_4_the_real_likec4_builds_a_model_of_4_elements() {
    let Some(real) = std::env::var_os("SPEC_DNA_TEST_LIKEC4") else {
        eprintln!("skipped: SPEC_DNA_TEST_LIKEC4 names no LikeC4 executable");
        return;
    };
    let repo = Repo::with_config(&config("[system]\nlikec4 = \"1.62.0\"\n"));
    repo.write("docs/system/model.c4", REAL_MODEL);
    repo.commit("base");
    let (code, out, err) = repo.run_env(
        &["system", "build", "--json"],
        &[("SPEC_DNA_LIKEC4", real.to_str().unwrap())],
        &[],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("\"elements\":4"), "{out}");
    let export = repo.read(".spec-dna/system.json");
    for id in [
        "\"shop\"",
        "\"shop.api\"",
        "\"shop.api.handler\"",
        "\"shop.db\"",
    ] {
        assert!(export.contains(id), "{id}");
    }
    for glob in [
        "src/**",
        "src/api/**",
        "tests/api/**",
        "src/api/handler/**",
        "src/db/**",
    ] {
        assert!(export.contains(&format!("\"{glob}\"")), "{glob}");
    }
    // A model with an error stops at `validate`, and the export stays.
    let before = export;
    repo.write("docs/system/model.c4", "model { x = nothing 'X' }\n");
    let (code, _, err) = repo.run_env(
        &["system", "build"],
        &[("SPEC_DNA_LIKEC4", real.to_str().unwrap())],
        &[],
    );
    assert_eq!(code, 1, "{err}");
    assert_eq!(repo.read(".spec-dna/system.json"), before);
}

const BLOCK: &str = "# The model of the architecture.\n[system]  # LikeC4\nmodel = \"docs/system\"  # the folder\nlikec4 = \"1.62.0\"\n# no check reads it yet\nignore = [\"a/**\"]";

/// The 5 spellings of one table, as TOML allows them.
const SPELLINGS: [&str; 5] = [
    "[system]\nmodel = \"arch\"\nlikec4 = \"1.62.0\"\nexport = \"out/m.json\"\nignore = [\"a/**\"]\n",
    "[ system ]\nmodel = \"arch\"\nlikec4 = \"1.62.0\"\nexport = \"out/m.json\"\nignore = [\"a/**\"]\n",
    "[\"system\"]\nmodel = \"arch\"\nlikec4 = \"1.62.0\"\nexport = \"out/m.json\"\nignore = [\"a/**\"]\n",
    "system = { model = \"arch\", likec4 = \"1.62.0\", export = \"out/m.json\", ignore = [\"a/**\"] }\n",
    "system.model = \"arch\"\nsystem.likec4 = \"1.62.0\"\nsystem.export = \"out/m.json\"\nsystem.ignore = [\"a/**\"]\n",
];

#[test]
fn the_table_survives_init_reconfigure_in_each_spelling() {
    for spelling in SPELLINGS {
        let t = tree(spelling);
        t.repo.write("arch/x.c4", MODEL);
        t.repo.commit("with the table");
        let (code, out, err) = t.repo.run(&["init", "--reconfigure", "--non-interactive"]);
        assert_eq!(code, 0, "{spelling}: {out}{err}");
        let text = t.repo.read("spec-dna.toml");
        assert_eq!(text.matches("[system]").count(), 1, "{spelling}: {text}");
        for line in [
            "model = \"arch\"",
            "likec4 = \"1.62.0\"",
            "export = \"out/m.json\"",
            "ignore = [\"a/**\"]",
        ] {
            assert!(text.contains(line), "{spelling}: {line}: {text}");
        }
        // The table works: the build reads its values.
        let (code, out, err) = t.build(&[], &[]);
        assert_eq!(code, 0, "{spelling}: {out}{err}");
        assert_eq!(t.log()[0], "validate arch", "{spelling}");
        assert!(t.repo.dir.join("out/m.json.stamp").exists(), "{spelling}");
        // A second run changes nothing.
        let (code, out, err) = t.repo.run(&["init", "--reconfigure", "--non-interactive"]);
        assert_eq!(code, 0, "{spelling}: {out}{err}");
        assert_eq!(t.repo.read("spec-dna.toml"), text, "{spelling}");
    }
    // A file with no table gets none.
    let t = tree("");
    t.repo.run(&["init", "--reconfigure", "--non-interactive"]);
    assert!(!t.repo.read("spec-dna.toml").contains("[system]"));
}

#[test]
fn the_table_survives_init_on_a_file_that_exists() {
    let t = tree(BLOCK);
    t.repo.commit("with the table");
    let before = t.repo.read("spec-dna.toml");
    let (code, out, err) = t.repo.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(t.repo.read("spec-dna.toml"), before);
}

#[test]
fn the_table_survives_upgrade() {
    let r = Repo::from_fixture("v0104", &[]);
    let old = r.read("spec-dna.toml");
    r.write("spec-dna.toml", &format!("{old}\n{BLOCK}\n"));
    r.commit("with the table");
    let (code, out, err) = r.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("spec-dna.toml");
    assert!(
        text.contains(&format!("spec-dna = \"{VERSION}\"")),
        "{text}"
    );
    assert_eq!(text.matches(BLOCK).count(), 1, "{text}");
}

#[test]
fn a_failed_write_of_the_stamp_leaves_the_old_pair() {
    let t = tree(TABLE);
    t.repo.write(".spec-dna/system.json", "old export");
    // A folder at the stamp path: the write of the stamp fails.
    t.repo.write(".spec-dna/system.json.stamp/keep", "x");
    let (code, out, err) = t.build(&[], &[]);
    assert_eq!(code, 4, "{out}{err}");
    assert_eq!(t.repo.read(".spec-dna/system.json"), "old export");
    assert_eq!(t.repo.read(".spec-dna/system.json.stamp/keep"), "x");
    assert_eq!(t.temps(), Vec::<String>::new());
    // With no old export, the new one is removed.
    let t = tree(TABLE);
    t.repo.write(".spec-dna/system.json.stamp/keep", "x");
    assert_eq!(t.build(&[], &[]).0, 4);
    assert!(!t.repo.dir.join(".spec-dna/system.json").exists());
    assert_eq!(t.temps(), Vec::<String>::new());
}

#[test]
fn an_export_that_git_tracks_or_that_is_inside_git_is_refused_with_exit_code_3() {
    for export in [
        "docs/system/model.c4",
        "src/a.rs",
        ".git/config",
        ".git/x/y.json",
    ] {
        let t = tree(&format!(
            "[system]\nlikec4 = \"1.62.0\"\nexport = \"{export}\"\n"
        ));
        let read = |t: &Tree| std::fs::read_to_string(t.repo.dir.join(export)).unwrap_or_default();
        let before = read(&t);
        let (code, out, err) = t.build(&[], &[]);
        assert_eq!((code, out.as_str()), (3, ""), "{export}: {err}");
        assert!(t.log().is_empty(), "{export}");
        assert_eq!(read(&t), before, "{export}");
    }
    // A tracked stamp is refused too.
    let t = tree(TABLE);
    t.repo.write(".spec-dna/system.json.stamp", "tracked");
    t.repo.git(&["add", "-f", ".spec-dna/system.json.stamp"]);
    t.repo.commit("tracked stamp");
    let (code, _, err) = t.build(&[], &[]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("git tracks"), "{err}");
    assert!(t.log().is_empty());
}

#[test]
fn a_model_that_is_a_link_or_goes_through_one_is_refused() {
    for (model, link) in [("arch", "arch"), ("via/sub", "via")] {
        let t = tree(&format!(
            "[system]\nlikec4 = \"1.62.0\"\nmodel = \"{model}\"\n"
        ));
        std::fs::create_dir_all(t.repo.dir.join("docs/system/sub")).unwrap();
        std::os::unix::fs::symlink(t.repo.dir.join("docs/system"), t.repo.dir.join(link)).unwrap();
        let (code, out, err) = t.build(&[], &[]);
        assert_eq!(code, 1, "{model}: {out}{err}");
        assert!(err.contains("symbolic link"), "{model}: {err}");
        assert!(t.log().is_empty(), "{model}");
        assert!(!t.repo.dir.join(".spec-dna/system.json").exists());
    }
}
