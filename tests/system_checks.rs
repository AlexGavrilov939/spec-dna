//! Integration tests of the checks SD651 to SD655 (ADR 0063, change 2). The
//! spec of the change is the list of rules: each test names its rule. A fake
//! LikeC4 (a shell script) writes the export of a synthetic model, so no test
//! needs Node.

#![cfg(unix)]

mod common;

use common::*;
use std::path::PathBuf;

const TABLE: &str = "[system]\nlikec4 = \"1.62.0\"\n";
const MODEL: &str = "model {\n  shop = system 'Shop'\n}\n";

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

/// An element of the export. `paths` is the JSON text of the value of the
/// metadata `paths`, or `None` for an element with no metadata.
fn el(id: &str, paths: Option<&str>) -> String {
    let meta = match paths {
        Some(p) => format!(",\"metadata\":{{\"paths\":{p},\"owner\":\"team\"}}"),
        None => String::new(),
    };
    format!("\"{id}\":{{\"id\":\"{id}\",\"kind\":\"container\",\"title\":\"T {id}\"{meta}}}")
}

fn body(elements: &[String]) -> String {
    let rel = "\"r1\":{\"id\":\"r1\",\"source\":{\"model\":\"shop.api\"},\"target\":{\"model\":\"shop.web\"},\"title\":\"calls\"}";
    format!(
        "{{\"projectId\":\"default\",\"elements\":{{{}}},\"relations\":{{{rel}}}}}",
        elements.join(",")
    )
}

/// The model of most tests. `tools` is a top element, like `shop`.
fn model() -> String {
    body(&[
        el("shop", None),
        el("shop.api", Some("[\"src/api/**\"]")),
        el("shop.web", Some("\"src/web\"")),
        el("shop.core", Some("[\"src/core\"]")),
        el("tools", Some("[\"tools/**\",\"build.rs\"]")),
    ])
}

struct Tree {
    repo: Repo,
    fake: PathBuf,
}

fn config(profile: &str, system: &str) -> String {
    format!("profile = \"{profile}\"\n\n{system}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n")
}

/// A committed tree of code files and one source of the model, with the fake
/// LikeC4 (not committed). It has no export yet.
fn bare(profile: &str, system: &str, body: &str) -> Tree {
    let repo = Repo::with_config(&config(profile, system));
    repo.write("docs/system/model.c4", MODEL);
    for p in [
        "src/api/a.rs",
        "src/api/b.rs",
        "src/web/w.ts",
        "src/core/c.go",
        "tools/t.py",
        "build.rs",
    ] {
        repo.write(p, "x\n");
    }
    repo.write("README.md", "# Read me\n");
    repo.write(".gitignore", "/.spec-dna/system.json*\n/fake/\n");
    repo.commit("base");
    repo.write("fake/body.json", body);
    let fake = stub_bin(&repo.dir.join("fake"), "likec4", FAKE);
    Tree { repo, fake }
}

/// Like `bare`, then `system build`.
fn built(profile: &str, system: &str, body: &str) -> Tree {
    let t = bare(profile, system, body);
    t.build();
    t
}

fn std_tree() -> Tree {
    built("standard", TABLE, &model())
}

impl Tree {
    fn build(&self) {
        let env = [("SPEC_DNA_LIKEC4", self.fake.to_str().unwrap())];
        let (code, out, err) = self.repo.run_env(&["system", "build"], &env, &[]);
        assert_eq!(code, 0, "{out}{err}");
    }

    /// Runs `check` with `args`: the exit code and the text of both streams.
    fn check(&self, args: &[&str]) -> (i32, String) {
        let mut all = vec!["check"];
        all.extend(args);
        let (code, out, err) = self.repo.run(&all);
        (code, format!("{out}{err}"))
    }

    /// The lines of a `check` run that give a code of the system model.
    fn lines(&self, args: &[&str]) -> Vec<String> {
        let (_, out) = self.check(args);
        out.lines()
            .filter(|l| l.contains(" SD65"))
            .map(str::to_string)
            .collect()
    }

    fn lines_of(&self, code: &str) -> Vec<String> {
        let mark = format!(" {code} ");
        self.lines(&[])
            .into_iter()
            .filter(|l| l.contains(&mark))
            .collect()
    }

    /// The codes of the lines of a run, in the order of the output.
    fn codes(&self) -> Vec<String> {
        let code = |l: &String| l.split_whitespace().nth(2).unwrap_or("").to_string();
        self.lines(&[]).iter().map(code).collect()
    }

    /// Adds a code file that no element owns, and builds again.
    fn add_unowned(&self) {
        self.repo.write("lib/x.go", "x\n");
        self.repo.commit("unowned");
        self.build();
    }

    fn export_path(&self) -> PathBuf {
        self.repo.dir.join(".spec-dna/system.json")
    }
}

/// The text of the field `key` of one finding of `check --json`.
fn field(obj: &str, key: &str) -> String {
    let at = obj
        .find(&format!("\"{key}\":\""))
        .unwrap_or_else(|| panic!("{key} in {obj}"));
    let rest = &obj[at + key.len() + 4..];
    rest[..rest.find('"').unwrap()].to_string()
}

/// The objects of the codes of the system model in the text of `check --json`.
fn json_findings(out: &str) -> Vec<String> {
    out.split("{\"code\":\"SD65")
        .skip(1)
        .map(|p| format!("{{\"code\":\"SD65{}", &p[..p.find("\"fix\":").unwrap()]))
        .collect()
}

// Rule 1: they run only with the table.

#[test]
fn rule_1_a_tree_with_no_table_gives_no_code_of_the_system_model() {
    let t = bare("standard", "", &model());
    let (code, out) = t.check(&[]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD65"), "{out}");
    let (code, all) = t.check(&["--all"]);
    assert_eq!(code, 0, "{all}");
    assert!(!all.contains("SD65"), "{all}");
}

#[test]
fn rule_1_a_tree_with_the_table_and_no_export_gives_sd651() {
    let t = bare("standard", TABLE, &model());
    let lines = t.lines(&[]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("warning SD651 system-export-stale"),
        "{lines:?}"
    );
    assert!(
        lines[0].contains("`.spec-dna/system.json` is missing"),
        "{lines:?}"
    );
    assert!(lines[0].contains("spec-dna system build"), "{lines:?}");
}

#[test]
fn rule_1_the_checks_run_without_an_option_and_never_start_likec4() {
    let t = std_tree();
    // A fake that cannot run: `check` must not start it.
    t.repo.write("fake/likec4", "#!/bin/sh\nexit 9\n");
    let env = [("SPEC_DNA_LIKEC4", t.fake.to_str().unwrap())];
    let (code, out, _) = t.repo.run_env(&["check"], &env, &[]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn rule_1_a_table_with_all_codes_off_gives_nothing_and_reads_nothing() {
    let t = bare(
        "standard",
        &format!("{TABLE}\n[rules]\nsystem = \"off\"\n"),
        &model(),
    );
    assert!(t.lines(&[]).is_empty());
}

// Rule 2: the severity, the profiles and the rules.

#[test]
fn rule_2_each_code_is_a_warning_in_standard_and_strict_and_off_in_lite() {
    for (profile, want) in [("standard", true), ("strict", true), ("lite", false)] {
        let t = bare(profile, TABLE, &model());
        let lines = t.lines(&[]);
        assert_eq!(lines.len(), usize::from(want), "{profile}: {lines:?}");
        if want {
            assert!(lines[0].contains("warning SD651"), "{profile}: {lines:?}");
        }
        let t = built(profile, TABLE, &model());
        t.add_unowned();
        let lines = t.lines(&[]);
        assert_eq!(lines.len(), usize::from(want), "{profile}: {lines:?}");
        if want {
            assert!(lines[0].contains("warning SD653"), "{profile}: {lines:?}");
        }
    }
}

#[test]
fn rule_2_the_group_rule_turns_the_codes_on_in_lite() {
    let table = format!("{TABLE}\n[rules]\nsystem = \"warning\"\n");
    let t = bare("lite", &table, &model());
    assert_eq!(t.codes(), ["SD651"]);
    t.build();
    t.add_unowned();
    assert_eq!(t.codes(), ["SD653"]);
}

#[test]
fn rule_2_a_rule_that_makes_a_code_an_error_makes_check_exit_with_1() {
    for rule in ["SD651 = \"error\"", "system = \"error\""] {
        let t = bare("standard", &format!("{TABLE}\n[rules]\n{rule}\n"), &model());
        let (code, out) = t.check(&[]);
        assert_eq!(code, 1, "{rule}: {out}");
        assert!(
            out.contains("error SD651 system-export-stale"),
            "{rule}: {out}"
        );
    }
    let table = format!("{TABLE}\n[rules]\nSD653 = \"error\"\n");
    let t = built("standard", &table, &model());
    t.add_unowned();
    let (code, out) = t.check(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("error SD653 system-unowned-code"), "{out}");
}

#[test]
fn rule_2_a_rule_for_one_code_turns_off_only_that_code() {
    let table = format!("{TABLE}\n[rules]\nSD653 = \"off\"\n");
    let t = built("standard", &table, &model());
    t.add_unowned();
    assert!(t.lines(&[]).is_empty(), "{:?}", t.lines(&[]));
    let t = bare("standard", &table, &model());
    assert_eq!(t.codes(), ["SD651"]);
}

#[test]
fn rule_2_a_bad_rule_key_names_the_group_system() {
    let t = bare(
        "standard",
        &format!("{TABLE}\n[rules]\nsystm = \"off\"\n"),
        &model(),
    );
    let (code, out) = t.check(&[]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("changes, system)"), "{out}");
    // As for each code, a rule key is a group or a code: the name of a code is no key.
    let key = "system-export-stale = \"error\"";
    let t = bare("standard", &format!("{TABLE}\n[rules]\n{key}\n"), &model());
    let (code, out) = t.check(&[]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("not a rule group"), "{out}");
}

#[test]
fn rule_2_sd652_sd654_and_sd655_follow_the_profiles_too() {
    let els = [
        el("a", Some("[\"src\",\"tools\",\"build.rs\"]")),
        el("b", Some("[\"src/web\"]")),
        el("c", Some("[\"nothing\"]")),
    ];
    for (profile, want) in [("standard", true), ("strict", true), ("lite", false)] {
        let t = built(profile, TABLE, &body(&els));
        let codes = t.codes();
        let expect: &[&str] = if want { &["SD654", "SD655"] } else { &[] };
        assert_eq!(codes, expect, "{profile}");
        assert!(
            t.lines(&[]).iter().all(|l| l.contains("warning")),
            "{profile}"
        );
        t.repo.write(".spec-dna/system.json.stamp", "bad\n");
        let expect: &[&str] = if want { &["SD652"] } else { &[] };
        assert_eq!(t.codes(), expect, "{profile}");
    }
}

// Rule 3: always new.

#[test]
fn rule_3_each_finding_is_new_with_a_base_and_with_none() {
    let t = bare("standard", TABLE, &model());
    t.repo.git(&["branch", "base"]);
    for args in [&["--base", "base"][..], &[][..]] {
        let (code, out) = t.check(args);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("SD651"), "{args:?}: {out}");
        assert!(out.contains("1 new warning "), "{args:?}: {out}");
    }
    t.add_unowned();
    let (_, out) = t.check(&["--base", "base"]);
    assert!(out.contains("SD653"), "{out}");
    assert!(out.contains("1 new warning "), "{out}");
    let (_, json) = t.check(&["--base", "base", "--json"]);
    assert!(
        json.contains("\"code\":\"SD653\"") && json.contains("\"new\":true"),
        "{json}"
    );
}

#[test]
fn rule_3_an_error_is_new_against_a_base_that_has_the_same_finding() {
    let table = format!("{TABLE}\n[rules]\nsystem = \"error\"\n");
    let t = bare("standard", &table, &model());
    t.repo.git(&["branch", "base"]);
    let (code, out) = t.check(&["--base", "base"]);
    assert_eq!(code, 1, "{out}");
}

// Rule 4: the causes of SD651 and SD652.

#[test]
fn rule_4_a_fresh_export_gives_neither_sd651_nor_sd652() {
    let t = std_tree();
    let codes = t.codes();
    assert!(
        !codes.iter().any(|c| c == "SD651" || c == "SD652"),
        "{codes:?}"
    );
}

#[test]
fn rule_4_a_missing_stamp_gives_sd651() {
    let t = std_tree();
    std::fs::remove_file(t.repo.dir.join(".spec-dna/system.json.stamp")).unwrap();
    let lines = t.lines(&[]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("SD651") && lines[0].contains("has no stamp"),
        "{lines:?}"
    );
}

#[test]
fn rule_4_a_deleted_export_gives_sd651_and_nothing_else() {
    let t = std_tree();
    std::fs::remove_file(t.export_path()).unwrap();
    let lines = t.lines(&[]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("SD651") && lines[0].contains("is missing"),
        "{lines:?}"
    );
}

#[test]
fn rule_4_a_bad_stamp_gives_sd652_on_the_stamp_and_no_sd651() {
    let t = std_tree();
    t.repo.write(".spec-dna/system.json.stamp", "not a stamp\n");
    let lines = t.lines(&[]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with(".spec-dna/system.json.stamp:1: warning SD652"),
        "{lines:?}"
    );
    assert!(lines[0].contains("the stamp"), "{lines:?}");
}

#[test]
fn rule_4_an_export_edited_by_hand_gives_one_finding() {
    let t = std_tree();
    // Valid JSON with other bytes: SD651.
    let edited = format!("{}\n", t.repo.read(".spec-dna/system.json"));
    t.repo.write(".spec-dna/system.json", &edited);
    let lines = t.lines(&[]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("SD651") && lines[0].contains("bytes of the export"),
        "{lines:?}"
    );
    // Not JSON, and other bytes than the stamp says: SD652 only.
    t.repo.write(".spec-dna/system.json", "{ not json");
    let lines = t.lines(&[]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("warning SD652 system-export-unreadable"),
        "{lines:?}"
    );
    assert!(
        lines[0].starts_with(".spec-dna/system.json:1:"),
        "{lines:?}"
    );
}

#[test]
fn rule_4_an_export_with_no_elements_object_gives_sd652() {
    let t = std_tree();
    for text in ["{\"projectId\":\"x\"}", "{\"elements\":[]}", "[1]", ""] {
        t.repo.write(".spec-dna/system.json", text);
        let lines = t.lines(&[]);
        assert_eq!(lines.len(), 1, "{text}: {lines:?}");
        assert!(lines[0].contains("SD652"), "{text}: {lines:?}");
    }
}

#[test]
fn rule_4_an_element_with_no_string_id_or_kind_gives_sd652() {
    let bad = [
        "\"a\":{\"kind\":\"system\"}",
        "\"a\":{\"id\":\"a\"}",
        "\"a\":{\"id\":5,\"kind\":\"system\"}",
        "\"a\":{\"id\":\"a\",\"kind\":null}",
        "\"a\":7",
    ];
    for e in bad {
        let t = built("standard", TABLE, &body(&[e.to_string()]));
        let lines = t.lines(&[]);
        assert_eq!(lines.len(), 1, "{e}: {lines:?}");
        assert!(
            lines[0].contains("SD652") && lines[0].contains("element `a`"),
            "{e}: {lines:?}"
        );
    }
}

#[test]
fn rule_4_a_stamp_for_another_pin_gives_sd651() {
    let t = std_tree();
    t.repo.write(
        "spec-dna.toml",
        &format!(
            "spec-dna = \"{VERSION}\"\n{}",
            config("standard", "[system]\nlikec4 = \"1.63.0\"\n")
        ),
    );
    let lines = t.lines(&[]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("SD651"), "{lines:?}");
    assert!(
        lines[0].contains("1.62.0") && lines[0].contains("1.63.0"),
        "{lines:?}"
    );
}

#[test]
fn rule_4_with_no_pin_the_version_is_not_compared() {
    let t = std_tree();
    t.add_unowned();
    t.repo.write(
        "spec-dna.toml",
        &format!(
            "spec-dna = \"{VERSION}\"\n{}",
            config("standard", "[system]\n")
        ),
    );
    assert_eq!(t.codes(), ["SD653"]);
}

#[test]
fn rule_4_a_source_edited_after_the_build_gives_sd651() {
    let t = std_tree();
    t.add_unowned();
    t.repo
        .write("docs/system/model.c4", &format!("{MODEL}// edit\n"));
    let lines = t.lines(&[]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("SD651") && lines[0].contains("a source of `docs/system`"),
        "{lines:?}"
    );
    t.build();
    assert_eq!(t.codes(), ["SD653"]);
    // A file that is no source does not make the export stale.
    t.repo.write("docs/system/notes.txt", "x\n");
    assert_eq!(t.codes(), ["SD653"]);
}

#[test]
fn rule_4_an_export_that_cannot_be_read_or_is_too_big_gives_sd652() {
    let t = std_tree();
    std::fs::remove_file(t.export_path()).unwrap();
    std::fs::create_dir(t.export_path()).unwrap();
    let lines = t.lines(&[]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("SD652") && lines[0].contains("cannot be read"),
        "{lines:?}"
    );
    std::fs::remove_dir(t.export_path()).unwrap();
    std::fs::write(t.export_path(), vec![b' '; (64 << 20) + 1]).unwrap();
    let lines = t.lines(&[]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("SD652") && lines[0].contains("above 64 MiB"),
        "{lines:?}"
    );
}

#[test]
fn rule_4_a_link_to_an_export_is_read_as_the_file() {
    let t = std_tree();
    // `system build` rewrites the ids of the relations, so the linked file holds
    // the bytes that the build wrote, not the body of the fake LikeC4.
    t.repo
        .write("fake/linked.json", &t.repo.read(".spec-dna/system.json"));
    std::fs::remove_file(t.export_path()).unwrap();
    std::os::unix::fs::symlink("../fake/linked.json", t.export_path()).unwrap();
    assert!(t.lines(&[]).is_empty(), "{:?}", t.lines(&[]));
}

// Rule 5: SD653 to SD655 need a fresh export.

#[test]
fn rule_5_a_stale_export_gives_no_sd653_sd654_or_sd655() {
    let both = body(&[
        el("a", Some("[\"src/api\"]")),
        el("b", Some("[\"src/api\"]")),
        el("c", Some("[\"nothing/**\"]")),
    ]);
    let t = built("standard", TABLE, &both);
    let codes = t.codes();
    assert!(
        codes.contains(&"SD654".to_string()) && codes.contains(&"SD655".to_string()),
        "{codes:?}"
    );
    t.repo
        .write("docs/system/model.c4", &format!("{MODEL}// edit\n"));
    assert_eq!(t.codes(), ["SD651"]);
    t.repo.write(".spec-dna/system.json.stamp", "bad\n");
    assert_eq!(t.codes(), ["SD652"]);
}

// Rule 6: the owner of a path.

#[test]
fn rule_6_the_model_of_the_tests_leaves_no_code_file_unowned() {
    let t = std_tree();
    assert!(t.lines(&[]).is_empty(), "{:?}", t.lines(&[]));
}

#[test]
fn rule_6_a_value_of_another_type_is_ignored() {
    let b = body(&[
        el("shop", Some("5")),
        el("shop.api", Some("[1,\"src/api/**\",true,null]")),
        el("shop.web", Some("true")),
        el("shop.core", Some("{\"x\":1}")),
        el("tools", Some("\"tools\"")),
    ]);
    let t = built("standard", TABLE, &b);
    let lines = t.lines(&[]);
    // `src/web`, `src/core` and `build.rs` have no owner. No element with a value
    // of another type is reported as an element with a glob that matches nothing.
    assert!(!lines.iter().any(|l| l.contains("SD655")), "{lines:?}");
    let src = lines
        .iter()
        .find(|l| l.contains("SD653") && l.contains("`src`"))
        .unwrap();
    assert!(
        src.contains("2 code files") && src.contains("src/core/c.go"),
        "{src}"
    );
    assert!(
        src.contains("src/web/w.ts") && !src.contains("src/api"),
        "{src}"
    );
}

#[test]
fn rule_6_a_leading_dot_slash_is_not_special() {
    let b = body(&[
        el("shop", Some("[\"./src/**\"]")),
        el("tools", Some("[\"/tools/**\",\"\",\"src/../src\"]")),
    ]);
    let t = built("standard", TABLE, &b);
    let lines = t.lines(&[]);
    assert_eq!(
        lines.iter().filter(|l| l.contains("SD655")).count(),
        2,
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("SD653") && l.contains("`src`")),
        "{lines:?}"
    );
}

#[test]
fn rule_6_the_name_of_a_folder_owns_each_file_below_it() {
    let b = body(&[el("shop", Some("[\"src\",\"tools\",\"build.rs\"]"))]);
    let t = built("standard", TABLE, &b);
    assert!(t.lines(&[]).is_empty(), "{:?}", t.lines(&[]));
}

#[test]
fn rule_6_the_quick_tests_of_a_glob_never_hide_an_owner() {
    let globs = r#"["**/c/*.go","*.py","a?c/x.rs","docs/**","src/*/z.rs"]"#;
    let base = el(
        "base",
        Some("[\"src/api\",\"src/web\",\"src/core\",\"tools\",\"build.rs\"]"),
    );
    let t = bare("standard", TABLE, &body(&[base, el("y", Some(globs))]));
    let owned = [
        "a/c/f.go",
        "c/f.go",
        "top.py",
        "abc/x.rs",
        "docs/q.rs",
        "src/q/z.rs",
    ];
    let free = [
        "c/f.rs",
        "a/c/d/f.go",
        "ac/x.rs",
        "doc/a.rs",
        "src/q/r/z.rs",
        "x.sh",
    ];
    for p in owned.iter().chain(&free) {
        t.repo.write(p, "x\n");
    }
    t.repo.commit("more");
    t.build();
    let (_, json) = t.check(&["--json"]);
    let found = json_findings(&json);
    let mut tops: Vec<String> = found.iter().map(|f| field(f, "target")).collect();
    tops.sort();
    assert_eq!(tops, [".", "a", "ac", "c", "doc", "src"], "{found:?}");
    assert!(
        found.iter().all(|f| field(f, "code") == "SD653"),
        "{found:?}"
    );
    for f in found
        .iter()
        .filter(|f| ["a", "c", "src"].contains(&field(f, "target").as_str()))
    {
        let own = owned.iter().any(|o| f.contains(&format!("`{o}`")));
        assert!(!own, "{f}");
    }
}

// Rule 7: SD653.

#[test]
fn rule_7_one_finding_for_each_top_directory_with_the_count_and_3_paths() {
    let t = std_tree();
    for n in ["e", "c", "a", "d", "b"] {
        t.repo.write(&format!("lib/{n}.go"), "x\n");
    }
    t.repo.write("lib/deep/z.rs", "x\n");
    t.repo.write("main.go", "x\n");
    t.repo.write("util.py", "x\n");
    t.repo.write("lib/data.json", "x\n");
    t.repo.git(&["add", "-A"]);
    t.repo.commit("more");
    t.build();
    let lines = t.lines_of("SD653");
    assert_eq!(lines.len(), 2, "{lines:?}");
    let all = lines.join("\n");
    assert!(
        all.contains("spec-dna.toml:1: warning SD653 system-unowned-code"),
        "{all}"
    );
    let lib = lines.iter().find(|l| l.contains("`lib`")).unwrap();
    assert!(lib.contains("6 code files"), "{lib}");
    assert!(
        lib.contains("`lib/a.go`, `lib/b.go`, `lib/c.go`") && lib.contains("3 more"),
        "{lib}"
    );
    assert!(
        !lib.contains("lib/d.go") && !lib.contains("data.json"),
        "{lib}"
    );
    let root = lines.iter().find(|l| !l.contains("`lib`")).unwrap();
    assert!(
        root.contains("2 code files") && root.contains("root of the repository"),
        "{root}"
    );
    assert!(
        root.contains("`main.go`, `util.py`") && !root.contains("more"),
        "{root}"
    );
}

#[test]
fn rule_7_a_file_that_is_no_code_file_is_not_counted() {
    let t = std_tree();
    for p in [
        "docs/a.md",
        "data.json",
        "Makefile",
        "x.txt",
        "a.rs.bak",
        ".rs",
        "lib/README",
    ] {
        t.repo.write(p, "x\n");
    }
    t.repo.git(&["add", "-A"]);
    t.repo.commit("more");
    t.build();
    assert!(t.lines(&[]).is_empty(), "{:?}", t.lines(&[]));
}

#[test]
fn rule_7_the_extension_list_is_fixed_and_not_case_sensitive() {
    let t = std_tree();
    let ext = "rs go py js mjs cjs ts tsx jsx java kt kts swift c cc cpp cxx h hpp cs rb php scala ex exs erl hrl clj hs ml mli lua sh bash zsh sql proto vue svelte dart zig nim";
    let mut n = 0;
    for e in ext.split(' ') {
        t.repo.write(&format!("lib/f{n}.{e}"), "x\n");
        n += 1;
    }
    t.repo.write("lib/upper.RS", "x\n");
    t.repo.git(&["add", "-A"]);
    t.repo.commit("more");
    t.build();
    let lines = t.lines_of("SD653");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains(&format!("{} code files", n + 1)),
        "{lines:?}"
    );
}

#[test]
fn rule_7_the_ignore_globs_skip_a_code_file() {
    for (ignore, left) in [
        ("[\"lib/**\"]", None),
        ("[\"lib\"]", None),
        ("[\"./lib\", \"vendor/**\"]", None),
        ("[\"lib/*.go\"]", Some("1 code file in `lib`: `lib/b.rs`;")),
        ("[\"other/**\"]", Some("2 code files in `lib`")),
    ] {
        let table = format!("[system]\nlikec4 = \"1.62.0\"\nignore = {ignore}\n");
        let t = bare("standard", &table, &model());
        t.repo.write("lib/a.go", "x\n");
        t.repo.write("lib/b.rs", "x\n");
        t.repo.git(&["add", "-A"]);
        t.repo.commit("more");
        t.build();
        let lines = t.lines_of("SD653");
        assert_eq!(
            lines.len(),
            usize::from(left.is_some()),
            "{ignore}: {lines:?}"
        );
        if let Some(text) = left {
            assert!(lines[0].contains(text), "{ignore}: {lines:?}");
        }
    }
}

#[test]
fn rule_7_a_file_at_the_root_forms_the_group_dot() {
    let t = std_tree();
    t.repo.write("main.go", "x\n");
    t.repo.git(&["add", "-A"]);
    t.repo.commit("more");
    t.build();
    let (_, json) = t.check(&["--json"]);
    let found = json_findings(&json);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(field(&found[0], "target"), ".");
    assert_eq!(field(&found[0], "path"), "spec-dna.toml");
    assert!(found[0].contains("\"line\":1"), "{}", found[0]);
    assert!(
        found[0].contains("1 code file ") && !found[0].contains("1 code files"),
        "{}",
        found[0]
    );
}

#[test]
fn rule_7_a_file_that_git_does_not_track_is_not_counted() {
    let t = std_tree();
    t.repo.write("lib/untracked.go", "x\n");
    assert!(t.lines(&[]).is_empty(), "{:?}", t.lines(&[]));
}

// Rule 8: SD654.

fn shared(els: &[String]) -> Vec<String> {
    built("standard", TABLE, &body(els)).lines_of("SD654")
}

#[test]
fn rule_8_2_siblings_that_own_the_same_files_give_one_finding_for_the_pair() {
    let els = [
        el("shop", Some("[\"src\",\"tools\",\"build.rs\"]")),
        el("shop.api", Some("[\"src/api/**\"]")),
        el("shop.web", Some("[\"src/api/**\",\"src/web\"]")),
    ];
    let lines = shared(&els);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let l = &lines[0];
    assert!(l.contains("warning SD654 system-path-shared"), "{l}");
    assert!(
        l.contains("`shop.api`") && l.contains("`shop.web`") && l.contains("the parent `shop`"),
        "{l}"
    );
    assert!(
        l.contains("own 2 files;") && l.contains("first is `src/api/a.rs`"),
        "{l}"
    );
}

#[test]
fn rule_8_a_parent_and_its_child_never_conflict() {
    let els = [
        el("shop", Some("[\"src\",\"tools\",\"build.rs\"]")),
        el("shop.api", Some("[\"src/api\"]")),
        el("shop.api.h", Some("[\"src/api/a.rs\"]")),
    ];
    assert!(shared(&els).is_empty());
}

#[test]
fn rule_8_elements_with_other_parents_never_conflict() {
    let els = [
        el("shop", Some("[\"src\",\"tools\",\"build.rs\"]")),
        el("shop.api", Some("[\"src/api\"]")),
        el("shop.api.h", Some("[\"src/api/a.rs\"]")),
        el("other.deep", Some("[\"src/api/b.rs\"]")),
        el("third.deep", Some("[\"src/api/b.rs\"]")),
    ];
    // The parents are none, `shop`, `shop.api`, `other` and `third`.
    assert!(shared(&els).is_empty(), "{:?}", shared(&els));
}

#[test]
fn rule_8_2_top_elements_have_the_parent_none() {
    let els = [
        el("a", Some("[\"src\",\"build.rs\"]")),
        el("b", Some("[\"src/web\"]")),
        el("c", Some("[\"tools\"]")),
    ];
    let lines = shared(&els);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("`a`") && lines[0].contains("`b`") && lines[0].contains("no parent"),
        "{lines:?}"
    );
    assert!(
        lines[0].contains("own 1 file;") && lines[0].contains("`src/web/w.ts`"),
        "{lines:?}"
    );
}

#[test]
fn rule_8_3_siblings_give_3_pairs_in_the_order_of_the_ids() {
    let els = [
        el("s", None),
        el("s.c", Some("[\"src\",\"tools\",\"build.rs\"]")),
        el("s.a", Some("[\"src/web\"]")),
        el("s.b", Some("[\"src/web\"]")),
    ];
    let t = built("standard", TABLE, &body(&els));
    let (_, json) = t.check(&["--json"]);
    let found: Vec<String> = json_findings(&json)
        .into_iter()
        .filter(|f| f.contains("SD654"))
        .collect();
    let pairs: Vec<(String, String)> = found
        .iter()
        .map(|f| (field(f, "doc"), field(f, "target")))
        .collect();
    let want = [("s.a", "s.b"), ("s.a", "s.c"), ("s.b", "s.c")];
    let mut got = pairs.clone();
    got.sort();
    let want: Vec<(String, String)> = want
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    assert_eq!(got, want, "{pairs:?}");
}

// Rule 9: SD655.

#[test]
fn rule_9_a_glob_that_matches_no_tracked_file_gives_sd655() {
    let els = [
        el("shop", Some("[\"src\",\"tools\",\"build.rs\"]")),
        el("shop.nothing", Some("[\"nothing/**\",\"nope.rs\"]")),
        el("shop.empty", Some("[]")),
        el("shop.none", None),
        el("shop.ok", Some("[\"nothing/**\",\"src/web/*.ts\"]")),
    ];
    let t = built("standard", TABLE, &body(&els));
    t.repo.write("nothing/x.rs", "x\n");
    let lines = t.lines_of("SD655");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("spec-dna.toml:1: warning SD655 system-glob-empty"),
        "{lines:?}"
    );
    assert!(
        lines[0].contains("`shop.nothing`") && lines[0].contains("`nothing/**`"),
        "{lines:?}"
    );
}

#[test]
fn rule_9_all_tracked_files_count_not_only_code_files() {
    let els = [
        el("shop", Some("[\"src\",\"tools\",\"build.rs\"]")),
        el("shop.docs", Some("[\"README.md\"]")),
    ];
    let t = built("standard", TABLE, &body(&els));
    assert!(t.lines(&[]).is_empty(), "{:?}", t.lines(&[]));
}

// Rule 10: the output.

#[test]
fn rule_10_json_gives_the_fields_of_each_finding() {
    let els = [
        el("a", Some("[\"src\",\"tools\",\"build.rs\"]")),
        el("b", Some("[\"src/web\"]")),
        el("c", Some("[\"nothing\"]")),
    ];
    let t = built("standard", TABLE, &body(&els));
    t.add_unowned();
    let (code, json) = t.check(&["--json"]);
    assert_eq!(code, 0, "{json}");
    assert_eq!(json.matches("\"fix\":\"").count(), 3, "{json}");
    let found = json_findings(&json);
    let codes: Vec<String> = found.iter().map(|f| field(f, "code")).collect();
    assert_eq!(codes.len(), 3, "{found:?}");
    for f in &found {
        assert_eq!(field(f, "severity"), "warning");
        assert!(f.contains("\"new\":true"), "{f}");
    }
    let by = |c: &str| {
        found
            .iter()
            .find(|f| field(f, "code") == c)
            .unwrap()
            .clone()
    };
    let (s653, s654, s655) = (by("SD653"), by("SD654"), by("SD655"));
    assert_eq!(field(&s653, "name"), "system-unowned-code");
    assert_eq!(
        (field(&s653, "path"), field(&s653, "target")),
        ("spec-dna.toml".into(), "lib".into())
    );
    assert_eq!(field(&s654, "name"), "system-path-shared");
    assert_eq!(
        (field(&s654, "doc"), field(&s654, "target")),
        ("a".into(), "b".into())
    );
    assert_eq!(field(&s655, "name"), "system-glob-empty");
    assert_eq!(
        (field(&s655, "doc"), field(&s655, "path")),
        ("c".into(), "spec-dna.toml".into())
    );
    // The 3 codes print in the order of the code: they share the path and the line.
    assert_eq!(codes, ["SD653", "SD654", "SD655"]);
    let (_, json) = bare("standard", TABLE, &model()).check(&["--json"]);
    let stale = json_findings(&json);
    assert_eq!(field(&stale[0], "name"), "system-export-stale");
    assert!(
        field(&stale[0], "path") == ".spec-dna/system.json",
        "{stale:?}"
    );
}

#[test]
fn rule_10_json_of_sd652_names_the_stamp() {
    let t = std_tree();
    t.repo.write(".spec-dna/system.json.stamp", "bad\n");
    let (code, json) = t.check(&["--json"]);
    assert_eq!(code, 0, "{json}");
    let found = json_findings(&json);
    assert_eq!(found.len(), 1, "{found:?}");
    let f = &found[0];
    assert_eq!(field(f, "name"), "system-export-unreadable");
    assert_eq!(field(f, "severity"), "warning");
    assert_eq!(field(f, "path"), ".spec-dna/system.json.stamp");
    assert!(
        f.contains("\"new\":true") && f.contains("the stamp is bad"),
        "{f}"
    );
}

#[test]
fn rule_10_the_text_of_the_fix_says_what_to_run() {
    let (_, json) = bare("standard", TABLE, &model()).check(&["--json"]);
    assert!(json.contains("spec-dna system build"), "{json}");
}

#[test]
fn rule_10_a_run_is_the_same_each_time() {
    let els = [
        el("a", Some("[\"src\",\"build.rs\"]")),
        el("b", Some("[\"src\"]")),
        el("c", Some("[\"x\"]")),
    ];
    let t = built("standard", TABLE, &body(&els));
    let first = t.check(&["--all"]);
    for _ in 0..3 {
        assert_eq!(t.check(&["--all"]), first);
    }
}

// Change `system-unowned` (ADR 0064, section 4).

/// A tree with the table `[system]`, the extra text `extra` (for example the
/// table `[evals]`) and the committed files `files`, with a fresh export. The
/// model owns none of the files.
fn with_files(extra: &str, files: &[&str]) -> Tree {
    let table = format!("{TABLE}{extra}");
    let t = bare("standard", &table, &model());
    for p in files {
        t.repo.write(p, "x\n");
    }
    t.repo.git(&["add", "-A"]);
    t.repo.commit("more");
    t.build();
    t
}

/// The top directories that the findings of SD653 name, in the order of the output.
fn tops(t: &Tree) -> Vec<String> {
    t.lines_of("SD653")
        .iter()
        .map(|l| match l.split_once(" code file") {
            Some((_, rest)) if rest.contains("at the root of the repository") => ".".to_string(),
            Some((_, rest)) => rest.split('`').nth(1).unwrap_or("?").to_string(),
            None => "?".to_string(),
        })
        .collect()
}

const EVALS: &str = "\n[evals]\ndir = \"evals\"\n";

#[test]
fn rule_1_the_folder_of_the_evals_is_no_code_with_the_table_evals() {
    let t = with_files(
        EVALS,
        &[
            "evals/x.py",
            "evals/check.sh",
            "evals/deep/y.go",
            "other/x.py",
        ],
    );
    let lines = t.lines_of("SD653");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("1 code file in `other`: `other/x.py`;"),
        "{lines:?}"
    );
}

#[test]
fn rule_1_with_no_table_evals_the_folder_evals_is_a_folder_like_any_other() {
    let t = with_files("", &["evals/x.py", "evals/check.sh", "other/x.py"]);
    assert_eq!(tops(&t), ["evals", "other"], "{:?}", t.lines_of("SD653"));
    let lines = t.lines_of("SD653");
    assert!(lines[0].contains("2 code files in `evals`"), "{lines:?}");
}

#[test]
fn rule_1_the_prefix_is_a_folder_boundary_from_the_root() {
    let t = with_files(
        EVALS,
        &[
            "evals2/x.py",
            "evals.py",
            "evalsx/y.go",
            "lib/evals/z.rs",
            "evals/skipped.py",
        ],
    );
    let lines = t.lines_of("SD653");
    assert_eq!(tops(&t), [".", "evals2", "evalsx", "lib"], "{lines:?}");
    assert!(lines.iter().all(|l| !l.contains("skipped")), "{lines:?}");
}

#[test]
fn rule_1_the_key_dir_names_the_folder_and_the_default_is_no_other_folder() {
    for dir in ["gen", "./gen/", "gen/out"] {
        let extra = format!("\n[evals]\ndir = \"{dir}\"\n");
        let t = with_files(
            &extra,
            &["gen/out/a.py", "gen/b.py", "evals/c.py", "other/d.py"],
        );
        let lines = t.lines_of("SD653");
        let want: &[&str] = if dir == "gen/out" {
            &["evals", "gen", "other"]
        } else {
            &["evals", "other"]
        };
        assert_eq!(tops(&t), want, "{dir}: {lines:?}");
        assert!(
            lines.iter().all(|l| !l.contains("a.py")),
            "{dir}: {lines:?}"
        );
    }
}

#[test]
fn rule_1_the_globs_of_ignore_still_apply_with_the_table_evals() {
    let extra = format!("ignore = [\"vendor\", \"lib/*.go\"]\n{EVALS}");
    let t = with_files(
        &extra,
        &[
            "evals/a.py",
            "vendor/b.py",
            "lib/c.go",
            "lib/d.rs",
            "src/e.py",
        ],
    );
    let lines = t.lines_of("SD653");
    assert_eq!(tops(&t), ["lib", "src"], "{lines:?}");
    assert!(
        lines[0].contains("`lib/d.rs`") && !lines[0].contains("c.go"),
        "{lines:?}"
    );
}

#[test]
fn rule_1_a_file_that_the_model_owns_and_a_file_of_the_evals_give_no_finding() {
    let t = with_files(EVALS, &["evals/check.sh", "src/api/new.rs"]);
    assert!(t.lines(&[]).is_empty(), "{:?}", t.lines(&[]));
}

#[test]
fn rule_1_the_table_evals_changes_nothing_else_in_the_system_codes() {
    // SD654 and SD655 read each tracked file, so the folder of the evals still counts there.
    let els = [
        el("a", Some("[\"evals\"]")),
        el("b", Some("[\"evals\"]")),
        el("c", Some("[\"evals/none/**\"]")),
        el("d", Some("[\"src\", \"tools\", \"build.rs\"]")),
    ];
    let table = format!("{TABLE}{EVALS}");
    let t = bare("standard", &table, &body(&els));
    t.repo.write("evals/x.py", "x\n");
    t.repo.git(&["add", "-A"]);
    t.repo.commit("more");
    t.build();
    assert_eq!(t.codes(), ["SD654", "SD655"], "{:?}", t.lines(&[]));
}

/// The text of the fix of a code in the output of `check`.
fn fix_of(out: &str, code: &str) -> String {
    let mark = format!("{code} fix: ");
    out.lines()
        .find_map(|l| l.strip_prefix(&mark))
        .unwrap_or_else(|| panic!("{code} fix in {out}"))
        .to_string()
}

#[test]
fn rule_2_the_fix_text_of_sd652_names_causes_that_a_run_shows() {
    let t = std_tree();
    // A folder in place of the export: the message names the cause.
    std::fs::remove_file(t.export_path()).unwrap();
    std::fs::create_dir(t.export_path()).unwrap();
    let (_, out) = t.check(&[]);
    assert!(out.contains("it cannot be read: "), "{out}");
    let fix = fix_of(&out, "SD652");
    assert!(!fix.contains("regular file"), "{fix}");
    assert!(!out.contains("regular file"), "{out}");
    // Each cause that a run shows is in the text: the files that cannot be read,
    // the limit of 64 MiB, the stamp, the JSON, the object and the element.
    for cause in [
        "cannot be read",
        "remove that path first",
        "64 MiB",
        "stamp",
        "not valid JSON",
        "`elements`",
        "`id`",
        "`kind`",
        "spec-dna system build",
    ] {
        assert!(fix.contains(cause), "{cause}: {fix}");
    }
    // The export above the limit: the message and the fix text say the same.
    std::fs::remove_dir(t.export_path()).unwrap();
    std::fs::write(t.export_path(), vec![b' '; (64 << 20) + 1]).unwrap();
    let (_, out) = t.check(&[]);
    assert!(out.contains("it is above 64 MiB"), "{out}");
    assert!(fix_of(&out, "SD652").contains("above 64 MiB"), "{out}");
}

#[test]
fn rule_2_the_fix_text_of_sd652_is_the_same_in_the_json() {
    let t = std_tree();
    t.repo.write(".spec-dna/system.json.stamp", "bad\n");
    let (_, out) = t.check(&[]);
    let fix = fix_of(&out, "SD652");
    let (_, json) = t.check(&["--json"]);
    assert!(json.contains("\"fix\":\""), "{json}");
    assert!(!json.contains("regular file"), "{json}");
    assert!(fix.ends_with("run `spec-dna system build`."), "{fix}");
}

/// The strings in the code spans of one line of a page.
fn spans(line: &str) -> Vec<String> {
    line.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// The extensions that `docs/diagnostics.md` lists for SD653.
fn page_extensions() -> Vec<String> {
    let page = include_str!("../docs/diagnostics.md");
    let line = page
        .lines()
        .find(|l| l.starts_with("- The extensions of a code file"))
        .expect("the line of the extensions on the page");
    spans(line)
}

/// The extensions in the constant `CODE_EXTENSIONS` of the source.
fn source_extensions() -> Vec<String> {
    let src = include_str!("../src/system_check.rs");
    let from = src.find("const CODE_EXTENSIONS").unwrap();
    let list = &src[from..from + src[from..].find("];").unwrap()];
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

#[test]
fn rule_3_the_page_lists_the_extensions_of_the_source() {
    let (mut page, mut source) = (page_extensions(), source_extensions());
    assert!(page.len() > 30, "{page:?}");
    page.sort();
    source.sort();
    assert_eq!(page, source);
}

#[test]
fn rule_3_each_extension_of_the_page_counts_and_another_does_not() {
    let page = page_extensions();
    let mut files: Vec<String> = page
        .iter()
        .enumerate()
        .map(|(n, e)| format!("lib/f{n}.{e}"))
        .collect();
    let other = "txt md json toml yaml yml html css xml lock cfg ini pyc rst r jl pl m mm";
    files.extend(other.split(' ').map(|e| format!("rest/f.{e}")));
    let names: Vec<&str> = files.iter().map(String::as_str).collect();
    let t = with_files("", &names);
    assert_eq!(tops(&t), ["lib"], "{:?}", t.lines_of("SD653"));
    let lines = t.lines_of("SD653");
    assert!(
        lines[0].contains(&format!("{} code files in `lib`", page.len())),
        "{lines:?}"
    );
}

#[test]
fn rule_3_the_names_that_the_page_describes_count_as_it_says() {
    let t = with_files(
        "",
        &[
            "main.go",
            "lib/.sh",
            "lib/Makefile",
            "lib/README",
            "lib/a.rs.bak",
            "lib/a.",
            "lib/x.rs/README",
            "hidden/.hidden.rs",
        ],
    );
    let lines = t.lines_of("SD653");
    assert_eq!(tops(&t), [".", "hidden"], "{lines:?}");
    assert!(lines[0].contains("`main.go`"), "{lines:?}");
    assert!(lines[1].contains("`hidden/.hidden.rs`"), "{lines:?}");
}

// Change `system-draft-services` (ADR 0065, section 3): the runner script.

/// The lines of SD653 for a tree with the key `command` and the tracked files `files`. The
/// model owns none of these files.
fn script_lines(command: &str, files: &[&str]) -> Vec<String> {
    let extra = format!("command = \"{command}\"\n");
    with_files(&extra, files).lines_of("SD653")
}

#[test]
fn rule_4_the_script_of_the_key_command_is_no_code_with_no_owner() {
    let lines = script_lines("scripts/likec4.sh", &["scripts/likec4.sh", "other/x.py"]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("1 code file in `other`: `other/x.py`;"),
        "{lines:?}"
    );
    // With no other file, no finding remains.
    let lines = script_lines("scripts/likec4.sh", &["scripts/likec4.sh"]);
    assert!(lines.is_empty(), "{lines:?}");
}

#[test]
fn rule_4_a_leading_dot_slash_of_the_value_is_ignored() {
    for command in ["./scripts/likec4.sh", "././scripts/likec4.sh"] {
        let lines = script_lines(command, &["scripts/likec4.sh"]);
        assert!(lines.is_empty(), "{command}: {lines:?}");
    }
}

#[test]
fn rule_4_another_shell_file_in_the_same_folder_is_still_reported() {
    let lines = script_lines(
        "scripts/likec4.sh",
        &["scripts/likec4.sh", "scripts/other.sh"],
    );
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("1 code file in `scripts`: `scripts/other.sh`;"),
        "{lines:?}"
    );
}

#[test]
fn rule_4_a_value_with_no_slash_names_no_file() {
    let lines = script_lines("likec4.sh", &["likec4.sh"]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("at the root of the repository: `likec4.sh`"),
        "{lines:?}"
    );
}

#[test]
fn rule_4_a_script_that_no_tracked_file_has_changes_nothing() {
    let lines = script_lines("scripts/missing.sh", &["other/x.py"]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("`other/x.py`"), "{lines:?}");
}

#[test]
fn rule_4_a_script_that_a_path_of_the_model_owns_still_counts_for_its_element() {
    // `tools/**` owns the script, so SD655 does not report the element `tools` as empty
    // even when the script is the only file of the element.
    let extra = "command = \"tools/run.sh\"\n";
    let els = [
        el("shop", None),
        el("tools", Some("[\"tools/run.sh\"]")),
        el("api", Some("[\"src/api/**\"]")),
    ];
    let table = format!("{TABLE}{extra}");
    let t = bare("standard", &table, &body(&els));
    for p in ["tools/run.sh", "other/x.py"] {
        t.repo.write(p, "x\n");
    }
    t.repo.git(&["add", "-A"]);
    t.repo.commit("more");
    t.build();
    assert!(t.lines_of("SD655").is_empty(), "{:?}", t.lines(&[]));
    let lines = t.lines_of("SD653");
    assert!(
        lines.iter().all(|l| !l.contains("tools/run.sh")),
        "{lines:?}"
    );
}

#[test]
fn rule_4_the_path_of_the_value_is_compared_after_a_lexical_cleaning() {
    for command in [
        "scripts/../scripts/likec4.sh",
        "scripts//likec4.sh",
        "scripts/./likec4.sh",
        ".//scripts/likec4.sh",
        "./scripts/x/../likec4.sh",
        "a/../scripts/likec4.sh",
    ] {
        let lines = script_lines(command, &["scripts/likec4.sh"]);
        assert!(lines.is_empty(), "{command}: {lines:?}");
    }
    // A value that names another file, or leaves the root, skips nothing.
    for command in [
        "../scripts/likec4.sh",
        "scripts/../../scripts/likec4.sh",
        "/nowhere/scripts/likec4.sh",
        "scripts/other/../other.sh",
        "./",
    ] {
        let lines = script_lines(command, &["scripts/likec4.sh"]);
        assert_eq!(lines.len(), 1, "{command}: {lines:?}");
    }
}

#[test]
fn rule_4_an_absolute_path_inside_the_root_counts_and_another_does_not() {
    let t = bare("standard", TABLE, &model());
    let script = t.repo.dir.join("scripts/likec4.sh");
    for (command, skipped) in [
        (script.display().to_string(), true),
        (
            format!("{}/../{}", script.parent().unwrap().display(), "other.sh"),
            false,
        ),
        (
            format!("{}//scripts/./likec4.sh", t.repo.dir.display()),
            true,
        ),
    ] {
        let extra = format!("{TABLE}command = \"{command}\"\n");
        let text = format!("spec-dna = \"{VERSION}\"\n{}", config("standard", &extra));
        t.repo.write("spec-dna.toml", &text);
        t.repo.write("scripts/likec4.sh", "x\n");
        t.repo.git(&["add", "-A"]);
        t.repo.commit("script");
        t.build();
        let lines = t.lines_of("SD653");
        assert_eq!(lines.is_empty(), skipped, "{command}: {lines:?}");
    }
}

#[test]
fn rule_4_an_absolute_path_to_a_link_skips_the_file_that_the_link_names_and_not_the_link() {
    let t = bare("standard", TABLE, &model());
    t.repo.write("real/x.sh", "x\n");
    std::fs::create_dir_all(t.repo.dir.join("scripts")).unwrap();
    std::os::unix::fs::symlink("../real/x.sh", t.repo.dir.join("scripts/run.sh")).unwrap();
    let command = t.repo.dir.join("scripts/run.sh").display().to_string();
    let extra = format!("{TABLE}command = \"{command}\"\n");
    let text = format!("spec-dna = \"{VERSION}\"\n{}", config("standard", &extra));
    t.repo.write("spec-dna.toml", &text);
    t.repo.git(&["add", "-A"]);
    t.repo.commit("link");
    t.build();
    // The absolute path is resolved, so the file `real/x.sh` is skipped and the link is not.
    let lines = t.lines_of("SD653");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("`scripts/run.sh`"), "{lines:?}");
    assert!(!lines[0].contains("real/x.sh"), "{lines:?}");
    // A relative path is not resolved: the link itself is skipped.
    let extra = format!("{TABLE}command = \"scripts/run.sh\"\n");
    let text = format!("spec-dna = \"{VERSION}\"\n{}", config("standard", &extra));
    t.repo.write("spec-dna.toml", &text);
    t.repo.commit("relative");
    t.build();
    let lines = t.lines_of("SD653");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("`real/x.sh`"), "{lines:?}");
    assert!(!lines[0].contains("scripts/run.sh"), "{lines:?}");
}
