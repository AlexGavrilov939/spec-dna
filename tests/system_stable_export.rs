//! Integration tests of the stable export (ADR 0065, change 1). The spec of
//! the change is the list of rules: each test names its rule. A fake LikeC4
//! (a shell script) writes relation ids that depend on the name of the folder,
//! as LikeC4 1.62.0 does, so no test needs Node. One test runs the real LikeC4
//! when `SPEC_DNA_TEST_LIKEC4` names its executable.

#![cfg(unix)]

mod common;

use common::*;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const TABLE: &str = "[system]\nlikec4 = \"1.62.0\"\ntracked = true\n";
const MODEL: &str = "model {\n  shop = system 'Shop'\n}\n";
const EXPORT: &str = ".spec-dna/system.json";
const STAMP: &str = ".spec-dna/system.json.stamp";

const READS: &str =
    r#"{"source":{"model":"shop.api"},"target":{"model":"shop.db"},"title":"reads"}"#;
const WRITES: &str =
    r#"{"source":{"model":"shop.api"},"target":{"model":"shop.db"},"title":"writes"}"#;
const DEPLOYED: &str =
    r#"{"title":"x","source":{"deployment":"env.a"},"target":{"deployment":"env.b"}}"#;

/// A body of LikeC4 with 4 relations. `ZZ` is the tag of the folder: the fake
/// LikeC4 replaces it with the name of the folder and a hyphen. The relations
/// `ZZa` and `ZZb` have the same text. `ZZd` is a relation of the deployment.
/// The views name the relations in 3 lists, and 1 list has ids of both kinds.
const TEMPLATE: &str = r#"{"projectId":"default","elements":{"shop":{"id":"shop","kind":"system","title":"Shop","metadata":{"paths":["src/**"]}},"shop.api":{"id":"shop.api","kind":"container","title":"API","metadata":{"paths":"src/api/**"}},"shop.db":{"id":"shop.db","kind":"container","title":"DB","metadata":{"paths":"src/db/**"}}},"relations":{"ZZa":{"id":"ZZa","source":{"model":"shop.api"},"target":{"model":"shop.db"},"title":"reads"},"ZZb":{"source":{"model":"shop.api"},"target":{"model":"shop.db"},"id":"ZZb","title":"reads"},"ZZc":{"id":"ZZc","source":{"model":"shop.api"},"target":{"model":"shop.db"},"title":"writes"}},"views":{"index":{"id":"index","nodes":[],"edges":[]},"dyn":{"id":"dyn","edges":[{"id":"step-01","relations":["ZZa","ZZb"]},{"id":"step-02","relations":["ZZc","ZZa"]}],"hash":"h1"},"dep":{"id":"dep","edges":[{"id":"e1","relations":["ZZa","ZZd"]}],"hash":"h2"}},"deployments":{"elements":{},"relations":{"ZZd":{"title":"x","source":{"deployment":"env.a"},"target":{"deployment":"env.b"},"id":"ZZd"}}}}"#;

/// The fake LikeC4. It logs its arguments. `export json ... -o <file> <model>`
/// writes `body.json` to `<file>`, and it gives each `ZZ` the name of the
/// folder where it runs, as the real LikeC4 gives ids that depend on the folder.
const FAKE: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$*" >> "$here/log"
case "$1" in
    validate) exit 0 ;;
    export)
        tag=$(basename "$(pwd -P)")
        sed "s/ZZ/$tag-/g" "$here/body.json" > "$5"
        exit 0 ;;
esac
exit 9
"#;

fn config(system: &str) -> String {
    format!("profile = \"standard\"\n\n{system}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n")
}

struct Tree {
    repo: Repo,
    /// The folder of the fake LikeC4: it is outside the tree.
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
    home.write("body.json", TEMPLATE);
    let fake = stub_bin(&home.dir, "likec4", FAKE);
    Tree { repo, home, fake }
}

impl Tree {
    fn run(&self, args: &[&str]) -> (i32, String, String) {
        self.repo.run_env(
            args,
            &[("SPEC_DNA_LIKEC4", self.fake.to_str().unwrap())],
            &[],
        )
    }

    fn build(&self) -> (i32, String, String) {
        self.run(&["system", "build"])
    }

    fn set_body(&self, body: &str) {
        std::fs::write(self.home.dir.join("body.json"), body).unwrap();
    }

    /// The tag that the fake LikeC4 gives in this tree.
    fn tag(&self) -> String {
        format!("{}-", self.repo.dir.file_name().unwrap().to_string_lossy())
    }

    /// The first 16 digits of the hash of `bytes`, as the stamp writes them.
    fn stamp_of(&self, bytes: &str) -> String {
        hex16(bytes.as_bytes())
    }
}

fn hex16(bytes: &[u8]) -> String {
    Sha256::digest(bytes)[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The id of rule 1. A text that is alone has no number.
fn id_of(text: &str, number: Option<usize>) -> String {
    let input = match number {
        Some(n) => format!("{text}\n{n}"),
        None => text.to_string(),
    };
    format!("r{}", hex16(input.as_bytes()))
}

/// The ids that rule 1 gives to `ZZa` to `ZZd` of the template.
fn new_ids() -> [String; 4] {
    [
        id_of(READS, Some(0)),
        id_of(READS, Some(1)),
        id_of(WRITES, None),
        id_of(DEPLOYED, None),
    ]
}

/// The body with the tag `tag` in place of each `ZZ`: the export of LikeC4.
fn with_tag(body: &str, tag: &str) -> String {
    body.replace("ZZ", tag)
}

/// The body with the ids of rule 1: the export that `system build` writes.
fn with_new_ids(body: &str, tag: &str) -> String {
    let mut out = with_tag(body, tag);
    for (letter, new) in ["a", "b", "c", "d"].iter().zip(new_ids()) {
        out = out.replace(&format!("\"{tag}{letter}\""), &format!("\"{new}\""));
    }
    out
}

fn is_new_id(s: &str) -> bool {
    s.len() == 17 && s.starts_with('r') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

#[test]
fn rule_1_and_2_the_build_replaces_the_ids_in_the_keys_the_fields_and_the_edges_only() {
    let t = tree(TABLE);
    let (code, out, err) = t.build();
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let want = with_new_ids(TEMPLATE, &t.tag());
    assert_eq!(t.repo.read(EXPORT), want);
    // The 2 relations of the same text have ids of their own.
    assert!(want.contains(&new_ids()[0]) && want.contains(&new_ids()[1]));
    assert!(new_ids().iter().all(|i| is_new_id(i)));
    assert!(!want.contains(&t.tag()), "an old id stays");
    // The stamp is the stamp of the bytes that the build wrote.
    let stamp = t.repo.read(STAMP);
    let line = format!("export {}\n", t.stamp_of(&want));
    assert!(stamp.ends_with(&line), "{stamp}");
    assert_eq!(t.temps(), Vec::<String>::new());
}

impl Tree {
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
}

#[test]
fn rule_3_a_build_in_another_folder_gives_the_same_export_and_the_same_stamp() {
    let (a, b) = (tree(TABLE), tree(TABLE));
    assert_ne!(a.tag(), b.tag());
    for t in [&a, &b] {
        let (code, out, err) = t.build();
        assert_eq!((code, err.as_str()), (0, ""), "{out}");
    }
    assert_eq!(a.repo.read(EXPORT), b.repo.read(EXPORT));
    assert_eq!(a.repo.read(STAMP), b.repo.read(STAMP));
    // A second build in the same folder gives the same bytes.
    let (first, stamp) = (a.repo.read(EXPORT), a.repo.read(STAMP));
    assert_eq!(a.build().0, 0);
    assert_eq!((a.repo.read(EXPORT), a.repo.read(STAMP)), (first, stamp));
}

#[test]
fn rule_1_a_relation_that_changes_gets_another_id_and_the_others_keep_theirs() {
    let t = tree(TABLE);
    assert_eq!(t.build().0, 0);
    let first = t.repo.read(EXPORT);
    t.set_body(&TEMPLATE.replace(r#""title":"writes""#, r#""title":"stores""#));
    assert_eq!(t.build().0, 0);
    let second = t.repo.read(EXPORT);
    let ids = new_ids();
    assert!(second.contains(&ids[0]) && second.contains(&ids[1]) && second.contains(&ids[3]));
    assert!(first.contains(&ids[2]) && !second.contains(&ids[2]));
}

#[test]
fn rule_4_an_id_in_another_place_keeps_the_export_of_likec4_and_warns_once() {
    // A value, a key and a value in a list, each equal to an id of a relation.
    let cases = [
        (
            r#""shop":{"id":"shop","kind":"system","title":"Shop","#,
            r#""shop":{"id":"shop","kind":"system","title":"Shop","owner":"ZZa","#,
        ),
        (r#""views":{"#, r#""globals":{"ZZb":1},"views":{"#),
        (r#""hash":"h1""#, r#""hash":"h1","tags":["x","ZZc"]"#),
        (r#""id":"e1""#, r#""id":"ZZd""#),
    ];
    for (from, to) in cases {
        let t = tree(TABLE);
        assert!(TEMPLATE.contains(from), "{from}");
        t.set_body(&TEMPLATE.replace(from, to));
        let (code, out, err) = t.build();
        assert_eq!(code, 0, "{from}: {out}{err}");
        let raw = with_tag(&TEMPLATE.replace(from, to), &t.tag());
        assert_eq!(t.repo.read(EXPORT), raw, "{from}");
        assert_eq!(err.lines().count(), 1, "{from}: {err}");
        assert!(err.starts_with("spec-dna: warning: "), "{from}: {err}");
        assert!(err.contains(&t.tag()), "{from}: {err}");
        // The stamp is the stamp of the bytes that the build wrote.
        let line = format!("export {}\n", t.stamp_of(&raw));
        assert!(t.repo.read(STAMP).ends_with(&line), "{from}");
        // The check reads no id, so the export is fresh.
        let (code, out, err) = t.run(&["system", "build", "--check"]);
        assert_eq!((code, err.as_str()), (0, ""), "{from}: {out}");
    }
}

#[test]
fn rule_4_an_escaped_spelling_of_an_id_is_the_same_id() {
    let t = tree(TABLE);
    // `\u0073` is the letter s, the first letter of the tag: the token is the id `<tag>a`.
    let tag = t.tag();
    let escaped = format!("\\u0073{}a", &tag[1..]);
    let body =
        with_tag(TEMPLATE, &tag).replace(r#""hash":"h1""#, &format!(r#""hash":"{escaped}""#));
    t.set_body(&body);
    let (code, out, err) = t.build();
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.starts_with("spec-dna: warning: "), "{err}");
}

#[test]
fn rule_5_an_old_export_stays_fresh_and_the_next_build_rewrites_it() {
    let t = tree(TABLE);
    assert_eq!(t.build().0, 0);
    let (new_export, new_stamp) = (t.repo.read(EXPORT), t.repo.read(STAMP));
    // The export of 0.12.1: the ids of another folder, and a stamp of these bytes.
    let old = with_tag(TEMPLATE, "elsewhere-");
    let sources: Vec<&str> = new_stamp
        .lines()
        .filter(|l| !l.starts_with("export"))
        .collect();
    let stamp = format!("{}\nexport {}\n", sources.join("\n"), t.stamp_of(&old));
    t.repo.write(EXPORT, &old);
    t.repo.write(STAMP, &stamp);
    t.repo.commit("old export");
    let (code, out, err) = t.run(&["system", "build", "--check"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.contains("3 elements") && out.contains("3 relations"),
        "{out}"
    );
    let (code, out, err) = t.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD651") && !out.contains("SD652"), "{out}");
    // The check changed no file.
    assert_eq!((t.repo.read(EXPORT), t.repo.read(STAMP)), (old, stamp));
    // The build rewrites the pair, and a second build gives the same bytes.
    let (code, out, err) = t.build();
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(
        (t.repo.read(EXPORT), t.repo.read(STAMP)),
        (new_export, new_stamp)
    );
    assert_eq!(t.build().0, 0);
    assert_eq!(t.repo.read(EXPORT), with_new_ids(TEMPLATE, &t.tag()));
    let (code, out, err) = t.run(&["system", "build", "--check"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
}

#[test]
fn rule_5_the_json_of_the_check_does_not_read_the_ids() {
    let t = tree(TABLE);
    assert_eq!(t.build().0, 0);
    let new = t.run(&["system", "build", "--check", "--json"]);
    assert_eq!(new.0, 0, "{}{}", new.1, new.2);
    let old = with_tag(TEMPLATE, "elsewhere-");
    let stamp = t.repo.read(STAMP);
    let sources: Vec<&str> = stamp.lines().filter(|l| !l.starts_with("export")).collect();
    t.repo.write(EXPORT, &old);
    t.repo.write(
        STAMP,
        &format!("{}\nexport {}\n", sources.join("\n"), t.stamp_of(&old)),
    );
    assert_eq!(t.run(&["system", "build", "--check", "--json"]), new);
}

#[test]
fn rule_6_upgrade_names_an_export_with_an_old_id_in_one_line_and_changes_no_file() {
    let old = with_tag(TEMPLATE, "elsewhere-");
    let fresh = with_new_ids(TEMPLATE, "elsewhere-");
    let project = |table: &str, export: Option<&str>| {
        let r = Repo::from_fixture("v0104", &[]);
        let text = r.read("spec-dna.toml");
        r.write("spec-dna.toml", &format!("{text}\n{table}\n"));
        if let Some(body) = export {
            r.write(EXPORT, body);
        }
        r.commit("with the table");
        r
    };
    let lines = |err: &str| -> Vec<String> {
        err.lines()
            .filter(|l| l.contains(EXPORT))
            .map(str::to_string)
            .collect()
    };
    let ask = |r: &Repo| r.run(&["upgrade", "--dry-run"]);
    // An old id: 1 line, and a second run gives the same line.
    let r = project(TABLE, Some(&old));
    let before = tree_bytes(&r.dir);
    let (code, out, err) = ask(&r);
    assert_eq!(code, 0, "{out}{err}");
    let found = lines(&err);
    assert_eq!(found.len(), 1, "{err}");
    assert!(found[0].starts_with("spec-dna: "), "{}", found[0]);
    assert!(
        found[0].contains("system build") && found[0].contains("relation"),
        "{}",
        found[0]
    );
    assert!(
        !out.contains(EXPORT),
        "the line is on the standard error: {out}"
    );
    let again = ask(&r);
    assert_eq!(lines(&again.2), found);
    assert!(tree_bytes(&r.dir) == before, "a run changed a file");
    // The line is there with `--json`, and the output stays JSON.
    let (code, out, err) = r.run(&["upgrade", "--dry-run", "--json"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.starts_with('{') && !out.contains(EXPORT), "{out}");
    assert_eq!(lines(&err), found);
    // The ids of rule 1, a table with no `tracked`, no export and no table: no line.
    let cases = [
        ("new ids", project(TABLE, Some(&fresh))),
        (
            "not tracked",
            project("[system]\nlikec4 = \"1.62.0\"\n", Some(&old)),
        ),
        ("no export", project(TABLE, None)),
        ("no table", project("", Some(&old))),
    ];
    for (why, r) in cases {
        let (code, out, err) = ask(&r);
        assert_eq!(code, 0, "{why}: {out}{err}");
        assert_eq!(lines(&err), Vec::<String>::new(), "{why}");
    }
}

#[test]
fn rule_7_a_tree_with_no_table_and_an_export_with_no_relation_keep_their_bytes() {
    let t = tree("");
    let (code, out, err) = t.build();
    assert_eq!((code, out.as_str()), (3, ""), "{err}");
    assert!(err.contains("[system] likec4"), "{err}");
    assert!(!t.repo.dir.join(EXPORT).exists());
    let (code, out, err) = t.run(&["check", "--all"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    // An export with no relation is written as LikeC4 wrote it, in both forms.
    for body in [
        r#"{"elements":{"shop":{"id":"shop","kind":"system","title":"Shop"}},"views":{}}"#,
        r#"{"elements":{"shop":{"id":"shop","kind":"system","title":"Shop"}},"relations":{},"deployments":{"relations":{}}}"#,
    ] {
        let t = tree(TABLE);
        t.set_body(body);
        let (code, out, err) = t.build();
        assert_eq!((code, err.as_str()), (0, ""), "{out}");
        assert_eq!(t.repo.read(EXPORT), body);
    }
}

/// The model of the real test: relations with the same text in 2 files, a
/// dynamic view, a deployment, and a file in a sub folder.
const REAL_FILES: [(&str, &str); 3] = [
    (
        "docs/system/model.c4",
        "specification {
    element system
    element container
    element component
    deploymentNode node
}

model {
    shop = system 'Shop' {
        metadata {
            paths 'src/**'
        }
        api = container 'API' {
            metadata {
                paths 'src/api/**'
            }
            handler = component 'Handler'
        }
        db = container 'Database' {
            metadata {
                paths 'src/db/**'
            }
        }
    }
    shop.api -> shop.db 'reads'
}
",
    ),
    (
        "docs/system/more.c4",
        "model {
    shop.api -> shop.db 'reads'
    shop.api.handler -> shop.db 'reads'
    shop.api.handler -> shop.db 'writes'
}
",
    ),
    (
        "docs/system/sub/views.c4",
        "deployment {
    env = node 'Prod' {
        vm = node 'VM' {
            instanceOf shop.api
            store = instanceOf shop.db
        }
    }
    env.vm.store -> env.vm.api 'pings'
}

views {
    view index {
        include *
    }
    dynamic view flow {
        shop.api -> shop.db 'first'
        shop.api -> shop.db 'second'
    }
    deployment view prod {
        include env.**
    }
}
",
    ),
];

#[test]
fn rule_3_the_real_likec4_gives_the_same_bytes_in_5_places() {
    let Some(real) = std::env::var_os("SPEC_DNA_TEST_LIKEC4") else {
        eprintln!("skipped: SPEC_DNA_TEST_LIKEC4 names no LikeC4 executable");
        return;
    };
    let real = real.to_str().unwrap().to_string();
    let outer = Repo::empty();
    let make = |dir: &Path| {
        std::fs::create_dir_all(dir).unwrap();
        git(dir, &["init", "-q", "-b", "main"]);
        let repo = Repo {
            dir: dir.to_path_buf(),
        };
        repo.write(
            "spec-dna.toml",
            &format!("spec-dna = \"{VERSION}\"\n{}", config(TABLE)),
        );
        for (path, text) in REAL_FILES {
            repo.write(path, text);
        }
        repo.write("src/a.rs", "fn a() {}\n");
        repo.commit("base");
        repo
    };
    let build = |r: &Repo| {
        let (code, out, err) = r.run_env(&["system", "build"], &[("SPEC_DNA_LIKEC4", &real)], &[]);
        assert_eq!((code, err.as_str()), (0, ""), "{}: {out}", r.dir.display());
        (r.read(EXPORT), r.read(STAMP))
    };
    let base = make(&outer.dir.join("a"));
    let want = build(&base);
    // The export has the new ids in the keys of both objects of relations.
    let export = json_keys(&want.0);
    assert_eq!(export.len(), 5, "{export:?}");
    assert!(export.iter().all(|k| is_new_id(k)), "{export:?}");
    // A folder that is deeper, with a space, with another name.
    let places = [
        outer.dir.join("x/y/z/w/v"),
        outer.dir.join("with space"),
        outer.dir.join("other-name"),
    ];
    for place in places {
        let r = make(&place);
        assert!(build(&r) == want, "{}", place.display());
    }
    // A symbolic link to a folder above the root of the repository.
    let real_dir = outer.dir.join("real");
    let project = make(&real_dir.join("proj"));
    let link = outer.dir.join("link");
    std::os::unix::fs::symlink(&real_dir, &link).unwrap();
    let through = Repo {
        dir: link.join("proj"),
    };
    assert!(build(&through) == want, "a link");
    assert!(project.dir.join(EXPORT).exists());
    // A git worktree of the repository.
    let tree_dir = outer.dir.join("wt");
    git(
        &base.dir,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "other",
            tree_dir.to_str().unwrap(),
        ],
    );
    let wt = Repo {
        dir: tree_dir.clone(),
    };
    assert!(build(&wt) == want, "a worktree");
    assert!(wt.dir.join(EXPORT).exists());
}

/// The keys of the form `"r` and 16 digits `":{` of an export: the keys of the
/// objects of relations.
fn json_keys(text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for part in text
        .split("\":{")
        .collect::<Vec<_>>()
        .split_last()
        .map_or(&[][..], |(_, r)| r)
    {
        let key = part.rsplit('"').next().unwrap_or("");
        if is_new_id(key) {
            keys.push(key.to_string());
        }
    }
    keys
}
