//! Integration tests of the gate, the context and the agent text of the system
//! model (ADR 0063, change 3). The spec of the change is the list of rules: each
//! test names its rule. A fake LikeC4 (a shell script) writes the export of a
//! synthetic model, so no test needs Node.

#![cfg(unix)]

mod common;

use common::*;
use std::path::PathBuf;

const TABLE: &str = "[system]\nlikec4 = \"1.62.0\"\n";
const MODEL: &str = "model {\n  shop = system 'Shop'\n}\n";
const SENTENCE: &str = "The architecture is in the LikeC4 model in `docs/system`: read it through `spec-dna context` or the LikeC4 MCP server, and change it only inside a change.";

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

/// An element of the export, with its kind, its title and the JSON text of the
/// metadata `paths` (or none).
fn el(id: &str, kind: &str, title: &str, paths: Option<&str>) -> String {
    let meta = match paths {
        Some(p) => format!(",\"metadata\":{{\"paths\":{p}}}"),
        None => String::new(),
    };
    format!("\"{id}\":{{\"id\":\"{id}\",\"kind\":\"{kind}\",\"title\":\"{title}\"{meta}}}")
}

/// A relation, with an id that the list gives.
fn rel(n: usize, from: &str, to: &str, title: &str) -> String {
    format!(
        "\"r{n}\":{{\"id\":\"r{n}\",\"source\":{{\"model\":\"{from}\"}},\"target\":{{\"model\":\"{to}\"}},\"title\":\"{title}\"}}"
    )
}

fn body(elements: &[String], relations: &[String]) -> String {
    format!(
        "{{\"projectId\":\"default\",\"elements\":{{{}}},\"relations\":{{{}}}}}",
        elements.join(","),
        relations.join(",")
    )
}

/// The model of most tests.
fn model() -> String {
    let mut els = vec![
        el("shop", "system", "Shop", None),
        el("shop.api", "container", "Api", Some("[\"src/api/**\"]")),
        el(
            "shop.api.handler",
            "component",
            "Handler",
            Some("[\"src/api/handler/**\"]"),
        ),
        el("shop.web", "container", "Web", Some("\"src/web\"")),
        el("shop.web.ui", "component", "Ui", Some("[\"src/mix/**\"]")),
        el("shop.db", "container", "Db", Some("[\"src/db/**\"]")),
        el("shop.core", "container", "Core", Some("[\"src/core\"]")),
        el(
            "tools",
            "system",
            "Tools",
            Some("[\"tools/**\",\"src/mix/**\"]"),
        ),
        el("alpha", "system", "Alpha", None),
        el("alpha.x", "container", "X", Some("[\"src/tie/**\"]")),
        el("beta", "system", "Beta", None),
        el("beta.y", "container", "Y", Some("[\"src/tie/**\"]")),
        el(
            "hub",
            "system",
            "Hub \\\"core\\\" --> end",
            Some("[\"hub/**\"]"),
        ),
    ];
    let mut rels = vec![
        rel(1, "shop.api.handler", "shop.db", "reads"),
        rel(2, "shop.api.handler", "shop.db", "writes"),
        rel(3, "shop.web", "shop.api.handler", "calls"),
        rel(4, "shop.api.handler", "shop.core", "uses"),
        rel(5, "shop.api.handler", "shop.api.handler", "loops"),
    ];
    // The hub uses 12 elements and is used by 11.
    for i in 1..=12 {
        els.push(el(&format!("t{i:02}"), "system", "T", None));
        rels.push(rel(10 + i, "hub", &format!("t{i:02}"), "out"));
    }
    for i in 1..=11 {
        els.push(el(&format!("s{i:02}"), "system", "S", None));
        rels.push(rel(40 + i, &format!("s{i:02}"), "hub", "in"));
    }
    body(&els, &rels)
}

struct Tree {
    repo: Repo,
    fake: PathBuf,
}

fn config(profile: &str, system: &str) -> String {
    format!("profile = \"{profile}\"\n\n{system}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n")
}

const CODE: [&str; 12] = [
    "src/api/a.rs",
    "src/api/handler/h.rs",
    "src/web/w.ts",
    "src/web/ui.ts",
    "src/db/d.go",
    "src/core/c.go",
    "src/mix/m.rs",
    "src/tie/t.rs",
    "src/none/n.rs",
    "tools/t.py",
    "hub/h.rs",
    "build.rs",
];

/// A committed tree of code files and one source of the model, with the fake
/// LikeC4 (not committed). It has no export yet.
fn bare(profile: &str, system: &str, body: &str) -> Tree {
    let repo = Repo::with_config(&config(profile, system));
    repo.write("docs/system/model.c4", MODEL);
    for p in CODE {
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

/// A tree with the same files and no table `[system]`.
fn no_table() -> Tree {
    bare("standard", "", &model())
}

impl Tree {
    fn build(&self) {
        let env = [("SPEC_DNA_LIKEC4", self.fake.to_str().unwrap())];
        let (code, out, err) = self.repo.run_env(&["system", "build"], &env, &[]);
        assert_eq!(code, 0, "{out}{err}");
    }

    /// Runs `args`: the exit code, stdout and stderr.
    fn run(&self, args: &[&str]) -> (i32, String, String) {
        self.repo.run(args)
    }

    /// `context` of the paths with `--path`, with `extra` options: the exit
    /// code and stdout. It asserts that stderr is empty.
    fn ctx(&self, paths: &[&str], extra: &[&str]) -> (i32, String) {
        let mut args = vec!["context"];
        for p in paths {
            args.extend(["--path", p]);
        }
        args.extend(extra);
        let (code, out, err) = self.repo.run(&args);
        assert_eq!(err, "", "{args:?}");
        (code, out)
    }

    /// The lines of the output of `context` that are system lines.
    fn system_lines(&self, paths: &[&str]) -> Vec<String> {
        let (code, out) = self.ctx(paths, &[]);
        assert_eq!(code, 0, "{out}");
        out.lines()
            .filter(|l| l.starts_with("<!-- system:"))
            .map(str::to_string)
            .collect()
    }

    fn export_path(&self) -> PathBuf {
        self.repo.dir.join(".spec-dna/system.json")
    }

    fn skill(&self) -> String {
        self.repo.read(".claude/skills/spec-dna/SKILL.md")
    }

    fn init(&self) -> String {
        let (code, out, err) = self.repo.run(&["init", "--non-interactive"]);
        assert_eq!(code, 0, "{out}{err}");
        out
    }

    /// The lines of `check --all` that give SD501 or SD502.
    /// It commits the tree first, because `check` reads the adapters of the head.
    fn adapter_findings(&self) -> Vec<String> {
        self.repo.commit("snapshot");
        let (_, out, err) = self.repo.run(&["check", "--all"]);
        format!("{out}{err}")
            .lines()
            .filter(|l| l.contains(" SD501 ") || l.contains(" SD502 "))
            .map(str::to_string)
            .collect()
    }
}

// Rule 1: the line of `context`.

#[test]
fn rule_1_a_file_with_an_owner_gets_one_line_with_the_parent_and_both_directions() {
    let t = std_tree();
    assert_eq!(
        t.system_lines(&["src/api/handler/h.rs"]),
        [
            r#"<!-- system: shop.api.handler (component "Handler"); parent shop.api; uses shop.core, shop.db; used by shop.web -->"#
        ]
    );
}

#[test]
fn rule_1_the_line_comes_before_the_started_change_and_the_head_comes_first() {
    let t = std_tree();
    let (_, out) = t.ctx(&["src/api/handler/h.rs"], &[]);
    assert!(out.starts_with("<!-- spec-dna context "), "{out}");
    assert!(out.contains("\n<!-- system: shop.api.handler"), "{out}");
}

#[test]
fn rule_1_a_top_element_has_no_parent_and_a_part_with_no_item_is_absent() {
    let t = std_tree();
    assert_eq!(
        t.system_lines(&["tools/t.py"]),
        [r#"<!-- system: tools (system "Tools") -->"#]
    );
}

#[test]
fn rule_1_a_parent_that_owns_the_path_of_its_child_gives_the_child() {
    let t = std_tree();
    assert_eq!(
        t.system_lines(&["src/api/a.rs"]),
        [r#"<!-- system: shop.api (container "Api"); parent shop -->"#]
    );
    assert!(
        t.system_lines(&["src/api/handler/h.rs"])[0].starts_with("<!-- system: shop.api.handler ")
    );
}

#[test]
fn rule_1_the_deepest_owner_wins_when_the_parents_differ() {
    let t = std_tree();
    let l = t.system_lines(&["src/mix/m.rs"]);
    assert_eq!(l.len(), 1);
    assert!(l[0].starts_with("<!-- system: shop.web.ui (component \"Ui\"); parent shop.web -->"));
}

#[test]
fn rule_1_the_first_id_in_order_wins_a_tie() {
    let t = std_tree();
    let l = t.system_lines(&["src/tie/t.rs"]);
    assert!(l[0].starts_with("<!-- system: alpha.x (container \"X\"); parent alpha -->"));
}

#[test]
fn rule_1_a_list_has_10_ids_at_most_then_the_count_of_the_others() {
    let t = std_tree();
    let l = t.system_lines(&["hub/h.rs"]);
    assert_eq!(
        l,
        [
            "<!-- system: hub (system \"Hub 'core' -> end\"); uses t01, t02, t03, t04, t05, t06, t07, t08, t09, t10, ... and 2 more; used by s01, s02, s03, s04, s05, s06, s07, s08, s09, s10, ... and 1 more -->"
        ]
    );
}

#[test]
fn rule_1_the_title_of_a_relation_is_not_shown() {
    let t = std_tree();
    let l = t.system_lines(&["src/api/handler/h.rs"]);
    for w in ["reads", "writes", "calls", "loops"] {
        assert!(!l[0].contains(w), "{}", l[0]);
    }
}

#[test]
fn rule_1_a_file_that_no_element_owns_gives_no_line() {
    let t = std_tree();
    let (code, out) = t.ctx(&["src/none/n.rs"], &[]);
    assert_eq!(code, 0);
    assert!(!out.contains("system:"), "{out}");
}

#[test]
fn rule_1_a_positional_file_gives_the_same_line_as_path() {
    let t = std_tree();
    let (code, out, err) = t.run(&["context", "src/api/handler/h.rs"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(
        out.contains("\n<!-- system: shop.api.handler (component"),
        "{out}"
    );
}

#[test]
fn rule_1_a_file_that_does_not_exist_yet_gets_the_line_of_its_owner() {
    let t = std_tree();
    let l = t.system_lines(&["src/db/new_file.go"]);
    assert!(l[0].starts_with(
        "<!-- system: shop.db (container \"Db\"); parent shop; used by shop.api.handler"
    ));
}

// Rule 2: several paths.

#[test]
fn rule_2_with_several_paths_each_line_starts_with_its_path() {
    let t = std_tree();
    let l = t.system_lines(&["tools/t.py", "src/none/n.rs", "src/db/d.go"]);
    assert_eq!(l.len(), 2, "{l:?}");
    assert!(l[0].starts_with("<!-- system: tools/t.py: tools (system \"Tools\") -->"));
    assert!(l[1].starts_with("<!-- system: src/db/d.go: shop.db "));
}

#[test]
fn rule_2_a_path_that_is_twice_in_the_request_gives_one_line_with_no_path() {
    let t = std_tree();
    let l = t.system_lines(&["tools/t.py", "tools/t.py"]);
    assert_eq!(l, [r#"<!-- system: tools (system "Tools") -->"#]);
}

#[test]
fn rule_2_one_path_with_an_owner_and_one_without_still_name_the_path() {
    let t = std_tree();
    let l = t.system_lines(&["tools/t.py", "src/none/n.rs"]);
    assert_eq!(
        l,
        [r#"<!-- system: tools/t.py: tools (system "Tools") -->"#]
    );
}

// Rule 3: when there is no line.

#[test]
fn rule_3_a_request_with_no_code_path_gives_no_line_and_reads_no_model() {
    let t = std_tree();
    let (code, out, err) = t.run(&["context", "--query", "shop"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(!out.contains("system:"), "{out}");
}

#[test]
fn rule_3_a_stale_export_gives_the_output_of_a_tree_with_no_table() {
    let t = std_tree();
    t.repo
        .write("docs/system/model.c4", "model {\n  other = system 'O'\n}\n");
    let (code, stale) = t.ctx(&["src/api/handler/h.rs"], &[]);
    assert_eq!(code, 0);
    let (_, none) = no_table().ctx(&["src/api/handler/h.rs"], &[]);
    assert_eq!(stale, none);
    assert!(!stale.contains("system:"));
}

#[test]
fn rule_3_a_missing_export_gives_no_line() {
    let t = bare("standard", TABLE, &model());
    let (code, out) = t.ctx(&["src/api/handler/h.rs"], &[]);
    assert_eq!(code, 0);
    assert!(!out.contains("system:"), "{out}");
}

#[test]
fn rule_3_an_unreadable_export_gives_no_line_and_no_error() {
    let t = std_tree();
    std::fs::write(t.export_path(), "not json").unwrap();
    let (code, out) = t.ctx(&["src/api/handler/h.rs"], &[]);
    assert_eq!(code, 0);
    let (_, none) = no_table().ctx(&["src/api/handler/h.rs"], &[]);
    assert_eq!(out, none);
}

#[test]
fn rule_3_a_tree_with_no_table_gives_no_line_and_no_key() {
    let t = no_table();
    for extra in [&[][..], &["--json"][..]] {
        let (code, out) = t.ctx(&["src/api/handler/h.rs"], extra);
        assert_eq!(code, 0);
        assert!(!out.contains("system"), "{out}");
    }
}

// Rule 4: `--json`.

#[test]
fn rule_4_the_json_has_one_object_for_each_line() {
    let t = std_tree();
    let (code, out) = t.ctx(&["src/api/handler/h.rs"], &["--json"]);
    assert_eq!(code, 0);
    let want = r#""system":[{"path":"src/api/handler/h.rs","id":"shop.api.handler","kind":"component","title":"Handler","parent":"shop.api","uses":["shop.core","shop.db"],"used_by":["shop.web"]}]"#;
    assert!(out.contains(want), "{out}");
    assert!(!out.contains("system:"), "the text line is not in the JSON");
}

#[test]
fn rule_4_a_top_element_has_a_null_parent_and_the_counts_of_a_long_list() {
    let t = std_tree();
    let (_, out) = t.ctx(&["hub/h.rs"], &["--json"]);
    assert!(out.contains(r#""parent":null"#), "{out}");
    assert!(out.contains(r#""title":"Hub \"core\" --> end""#), "{out}");
    assert!(out.contains(r#""uses_more":2"#), "{out}");
    assert!(out.contains(r#""used_by_more":1"#), "{out}");
    assert!(
        out.contains(r#""uses":["t01","t02","t03","t04","t05","t06","t07","t08","t09","t10"]"#)
    );
}

#[test]
fn rule_4_a_path_with_no_owner_gives_no_key() {
    let t = std_tree();
    let (_, out) = t.ctx(&["src/none/n.rs"], &["--json"]);
    assert!(!out.contains("\"system\""), "{out}");
}

#[test]
fn rule_4_the_key_comes_after_the_paths_and_the_json_stays_valid_in_shape() {
    let t = std_tree();
    let (_, out) = t.ctx(&["tools/t.py", "src/db/d.go"], &["--json"]);
    let at = out.find("\"system\":[").unwrap();
    assert!(at > out.find("\"paths\"").unwrap() && at < out.find("\"units\"").unwrap());
    assert_eq!(out.matches("\"path\":\"").count(), 2, "{out}");
}

// Rule 5: the glob of the gate.

fn reconfigure(t: &Tree) -> String {
    let (code, out, err) = t.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    t.repo.read("spec-dna.toml")
}

fn change_tree(profile: &str, key: &str) -> Tree {
    let cfg = format!("{TABLE}\n[change]\npolicy = \"three-class\"\n{key}");
    bare(profile, &cfg, &model())
}

#[test]
fn rule_5_reconfigure_adds_the_model_glob_when_the_key_is_absent() {
    let t = change_tree("standard", "");
    let toml = reconfigure(&t);
    assert!(
        toml.contains("watch-paths = [\"docs/system/**\"]"),
        "{toml}"
    );
}

#[test]
fn rule_5_reconfigure_appends_the_glob_and_keeps_the_order() {
    let t = change_tree("standard", "watch-paths = [\"z/**\", \"ci/**\"]\n");
    let toml = reconfigure(&t);
    assert!(
        toml.contains("watch-paths = [\"z/**\", \"ci/**\", \"docs/system/**\"]"),
        "{toml}"
    );
}

#[test]
fn rule_5_a_glob_that_covers_the_folder_stays_as_it_is() {
    for g in ["docs/**", "**", "docs/system/**", "**/*.c4"] {
        let t = change_tree("standard", &format!("watch-paths = [\"ci/**\", \"{g}\"]\n"));
        let toml = reconfigure(&t);
        assert!(
            toml.contains(&format!("watch-paths = [\"ci/**\", \"{g}\"]")),
            "{g}: {toml}"
        );
    }
}

#[test]
fn rule_5_a_glob_that_misses_a_nested_source_does_not_cover_the_folder() {
    let t = change_tree("standard", "watch-paths = [\"docs/system/*.c4\"]\n");
    let toml = reconfigure(&t);
    assert!(
        toml.contains("watch-paths = [\"docs/system/*.c4\", \"docs/system/**\"]"),
        "{toml}"
    );
}

#[test]
fn rule_5_a_second_run_changes_nothing() {
    let t = change_tree("standard", "watch-paths = [\"ci/**\"]\n");
    let first = reconfigure(&t);
    let second = reconfigure(&t);
    assert_eq!(first, second);
    assert_eq!(first.matches("docs/system/**").count(), 1, "{first}");
}

#[test]
fn rule_5_a_model_folder_with_another_name_gives_its_glob() {
    let cfg = "[system]\nlikec4 = \"1.62.0\"\nmodel = \"arch/c4\"\n\n[change]\npolicy = \"three-class\"\n";
    let t = bare("standard", cfg, &model());
    let toml = reconfigure(&t);
    assert!(toml.contains("watch-paths = [\"arch/c4/**\"]"), "{toml}");
}

#[test]
fn rule_5_the_glob_makes_a_source_edit_a_higher_risk_proposal() {
    let t = change_tree("standard", "");
    reconfigure(&t);
    t.repo.commit("reconfigure");
    t.repo.git(&["checkout", "-q", "-b", "feature"]);
    t.repo
        .write("docs/system/model.c4", "model {\n  shop = system 'S2'\n}\n");
    t.repo.commit("edit the model");
    let (_, out, err) = t.run(&["classify", "--base", "main", "--json"]);
    let all = format!("{out}{err}");
    assert!(
        all.contains("\"row\":\"watch\"") && all.contains("docs/system/**"),
        "{all}"
    );
}

#[test]
fn rule_5_lite_gets_no_glob() {
    let t = change_tree("lite", "");
    let toml = reconfigure(&t);
    assert!(!toml.contains("docs/system"), "{toml}");
}

#[test]
fn rule_5_a_tree_with_no_table_gets_no_glob() {
    let t = bare("standard", "[change]\npolicy = \"three-class\"\n", &model());
    let toml = reconfigure(&t);
    assert!(!toml.contains("docs/system"), "{toml}");
}

// Rule 6: `init` with no `--reconfigure` and `upgrade` write no key.

#[test]
fn rule_6_init_with_no_reconfigure_never_edits_the_configuration() {
    let t = change_tree("standard", "");
    let before = t.repo.read("spec-dna.toml");
    t.init();
    assert_eq!(t.repo.read("spec-dna.toml"), before);
}

#[test]
fn rule_6_upgrade_never_edits_the_configuration() {
    let t = change_tree("standard", "");
    let before = t.repo.read("spec-dna.toml");
    let (code, out, err) = t.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(t.repo.read("spec-dna.toml"), before);
}

// Rules 7 and 8: the agent text.

#[test]
fn rule_7_init_writes_the_paragraph_at_the_end_of_the_skill_body() {
    let t = std_tree();
    t.init();
    let skill = t.skill();
    assert!(
        skill.contains(&format!("\n\n{SENTENCE}\n<!-- spec-dna:end skill -->")),
        "{skill}"
    );
    assert_eq!(skill.matches(SENTENCE).count(), 1);
}

#[test]
fn rule_7_a_tree_with_no_table_has_no_paragraph() {
    let t = no_table();
    t.init();
    assert!(!t.skill().contains("LikeC4"));
    for p in ["AGENTS.md", "CLAUDE.md"] {
        if let Ok(text) = std::fs::read_to_string(t.repo.dir.join(p)) {
            assert!(!text.contains("LikeC4"), "{p}");
        }
    }
}

#[test]
fn rule_7_the_line_of_the_instruction_files_has_no_paragraph() {
    let t = std_tree();
    t.init();
    for p in ["AGENTS.md", "CLAUDE.md"] {
        if let Ok(text) = std::fs::read_to_string(t.repo.dir.join(p)) {
            assert!(!text.contains("LikeC4"), "{p}");
            assert!(text.lines().all(|l| l.len() <= 400), "{p}");
        }
    }
}

#[test]
fn rule_7_the_paragraph_names_the_model_folder() {
    let cfg = "[system]\nlikec4 = \"1.62.0\"\nmodel = \"arch/c4\"\n";
    let t = bare("standard", cfg, &model());
    t.init();
    assert!(t.skill().contains("LikeC4 model in `arch/c4`:"));
}

#[test]
fn rule_7_each_profile_has_the_paragraph_and_a_valid_hash() {
    for profile in ["lite", "standard", "strict"] {
        let t = built(profile, TABLE, &model());
        t.init();
        assert!(t.skill().contains(SENTENCE), "{profile}");
        assert_eq!(t.adapter_findings(), Vec::<String>::new(), "{profile}");
    }
}

#[test]
fn rule_7_the_skill_of_a_tree_with_the_table_is_the_golden_file() {
    let t = std_tree();
    t.init();
    let got = t.skill().replace(VERSION, "{VERSION}");
    let path = format!(
        "{}/tests/golden/harness/skill-system.md",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("SPEC_DNA_BLESS").is_some() {
        std::fs::write(&path, &got).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap();
    assert_eq!(got, want);
    assert_eq!(md_lint(&got), [], "the golden file breaks a markdown rule");
}

#[test]
fn rule_7_a_second_init_changes_nothing() {
    let t = std_tree();
    t.init();
    let first = t.skill();
    let out = t.init();
    assert!(out.contains("everything is up to date"), "{out}");
    assert_eq!(t.skill(), first);
}

#[test]
fn rule_7_the_neutral_copy_has_the_bytes_of_the_skill() {
    let cfg = format!("{TABLE}\n[harness]\nlevel = \"none\"\nagents-skills = true\n");
    let t = built("standard", &cfg, &model());
    t.init();
    let copy = t.repo.read(".agents/skills/spec-dna/SKILL.md");
    assert_eq!(copy, t.skill());
    assert!(copy.contains(SENTENCE));
    assert_eq!(t.adapter_findings(), Vec::<String>::new());
}

#[test]
fn rule_8_upgrade_writes_the_paragraph_and_a_second_upgrade_changes_nothing() {
    let t = std_tree();
    let (code, out, err) = t.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(t.skill().contains(SENTENCE), "{out}");
    t.repo.commit("upgrade");
    let first = t.skill();
    let (code, out, err) = t.run(&["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(t.skill(), first);
    assert!(t.repo.git_out(&["status", "--short"]).trim().is_empty());
    assert_eq!(t.adapter_findings(), Vec::<String>::new());
}

#[test]
fn rule_8_a_skill_with_no_paragraph_in_a_project_with_the_table_gives_sd502() {
    let t = no_table();
    t.init();
    t.repo.commit("init");
    let cfg = config("standard", TABLE);
    t.repo
        .write("spec-dna.toml", &format!("spec-dna = \"{VERSION}\"\n{cfg}"));
    let found = t.adapter_findings();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains(" SD502 "), "{found:?}");
    t.init();
    assert_eq!(t.adapter_findings(), Vec::<String>::new());
}

#[test]
fn rule_8_a_hand_edit_of_the_paragraph_still_gives_sd501() {
    let t = std_tree();
    t.init();
    let edited = t.skill().replace("only inside a change", "anywhere");
    t.repo.write(".claude/skills/spec-dna/SKILL.md", &edited);
    let found = t.adapter_findings();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains(" SD501 "), "{found:?}");
}

#[test]
fn rule_8_a_tree_with_no_table_keeps_a_skill_that_has_no_paragraph() {
    let t = no_table();
    t.init();
    assert_eq!(t.adapter_findings(), Vec::<String>::new());
    let out = t.init();
    assert!(out.contains("everything is up to date"), "{out}");
}
