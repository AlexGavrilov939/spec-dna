//! Tests of `spec-dna adopt --system` (ADR 0064, change `system-draft`). Each
//! test names its rule of the spec. The trees are synthetic. One test runs the
//! real LikeC4 when `SPEC_DNA_TEST_LIKEC4` names its executable.

mod common;

use common::*;
use std::collections::BTreeMap;
use std::path::Path;

/// A committed tree in a folder named `shop`, so the id of the system is `shop`.
/// `spec-dna.toml` has the pin and a root, and the text `config` between them.
struct Tree {
    _outer: Repo,
    repo: Repo,
}

fn config_text(table: &str) -> String {
    format!("spec-dna = \"{VERSION}\"\n{table}{ROOTS}")
}

fn tree_in(folder: &str, files: &[(&str, &str)], config: &str) -> Tree {
    let outer = Repo::empty();
    let dir = outer.dir.join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    let repo = Repo { dir };
    repo.write("spec-dna.toml", &config_text(config));
    for (path, text) in files {
        repo.write(path, text);
    }
    repo.commit("base");
    // `repo` removes its own folder, and `outer` removes the rest.
    Tree {
        _outer: outer,
        repo,
    }
}

fn tree_with(files: &[(&str, &str)], config: &str) -> Tree {
    tree_in("shop", files, config)
}

fn tree(files: &[(&str, &str)]) -> Tree {
    tree_with(files, "")
}

/// Every file of the tree outside `.git`, with its bytes.
fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .to_string();
            if rel == ".git" {
                continue;
            }
            if std::fs::symlink_metadata(&path).unwrap().is_dir() {
                walk(root, &path, out);
            } else {
                out.insert(rel, std::fs::read(&path).unwrap_or_default());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

impl Tree {
    /// The draft of `adopt --system`. It asserts exit code 0.
    fn draft(&self) -> String {
        let (code, out, err) = self.repo.run(&["adopt", "--system"]);
        assert_eq!(code, 0, "{out}{err}");
        out
    }
}

/// The roots that each `spec-dna.toml` of the tests needs.
const ROOTS: &str = "\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";
const COMPOSE: &str = "docker-compose.yml";

fn ids(draft: &str) -> Vec<String> {
    draft
        .lines()
        .filter(|l| l.contains(" = container "))
        .map(|l| l.trim().split(' ').next().unwrap().to_string())
        .collect()
}

fn has(draft: &str, line: &str) -> bool {
    draft.lines().any(|l| l == line)
}

/// The 3 parts of the examples: a package, a Go module and a Dockerfile.
const PARTS: [(&str, &str); 3] = [
    ("web/package.json", "{\"name\": \"web\"}\n"),
    ("api/go.mod", "module shop/api\n"),
    ("worker/Dockerfile", "FROM scratch\n"),
];

#[test]
fn rule_1_write_with_no_system_and_each_other_option_is_a_usage_error() {
    let t = tree(&PARTS);
    let before = snapshot(&t.repo.dir);
    for args in [
        &["adopt", "--write"][..],
        &["check", "--write"],
        &["status", "--system"],
        &["adopt", "--system", "--dry-run"],
        &["adopt", "--system", "--answers", "a.toml"],
        &["adopt", "--system", "--non-interactive"],
        &["adopt", "--system", "--root", "x"],
        &["adopt", "--system", "--base", "main"],
        &["adopt", "--system", "extra"],
    ] {
        let (code, out, err) = t.repo.run(args);
        assert_eq!(code, 2, "{args:?}: {out}{err}");
        assert!(out.is_empty(), "{args:?}: {out}");
    }
    assert_eq!(snapshot(&t.repo.dir), before);
}

#[test]
fn rule_1_the_option_no_cache_is_allowed_as_for_each_command() {
    let t = tree(&PARTS);
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--no-cache"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(out, t.draft());
}

#[test]
fn rule_1_the_run_changes_no_file_and_needs_no_table_system() {
    let t = tree(&PARTS);
    let before = snapshot(&t.repo.dir);
    let status = t.repo.git_out(&["status", "--porcelain"]);
    let (code, out, err) = t.repo.run(&["adopt", "--system"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(snapshot(&t.repo.dir), before);
    assert_eq!(t.repo.git_out(&["status", "--porcelain"]), status);
}

#[test]
fn rule_1_a_tree_with_no_configuration_or_another_pin_gives_exit_code_3() {
    let t = tree(&PARTS);
    std::fs::remove_file(t.repo.dir.join("spec-dna.toml")).unwrap();
    let (code, _, err) = t.repo.run(&["adopt", "--system"]);
    assert_eq!(code, 3, "{err}");
    t.repo
        .write("spec-dna.toml", &config_text("").replace(VERSION, "0.1.0"));
    let (code, out, err) = t.repo.run(&["adopt", "--system"]);
    assert_eq!(code, 3, "{out}{err}");
}

#[test]
fn rule_1_a_folder_that_git_ignores_is_no_candidate_and_an_untracked_folder_is() {
    let t = tree(&[
        (".gitignore", "node_modules/\nbuild/\n"),
        ("web/package.json", "{}\n"),
        ("node_modules/left/package.json", "{}\n"),
        ("build/Dockerfile", "FROM scratch\n"),
    ]);
    t.repo
        .write("later/Cargo.toml", "[package]\nname = \"later\"\n");
    let d = t.draft();
    assert_eq!(ids(&d), ["later", "web"], "{d}");
}

#[test]
fn rule_2_each_manifest_kind_and_the_dockerfile_make_a_candidate() {
    let kinds = [
        "package.json",
        "Cargo.toml",
        "go.mod",
        "pyproject.toml",
        "pom.xml",
        "build.gradle",
        "build.gradle.kts",
        "composer.json",
        "Gemfile",
        "Dockerfile",
    ];
    let files: Vec<(String, &str)> = kinds
        .iter()
        .enumerate()
        .map(|(i, k)| (format!("part{i}/{k}"), "x\n"))
        .collect();
    let refs: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), *t)).collect();
    let d = tree(&refs).draft();
    let want: Vec<String> = (0..kinds.len()).map(|i| format!("part{i}")).collect();
    assert_eq!(ids(&d), want, "{d}");
    for i in 0..kinds.len() {
        assert!(
            has(&d, &format!("                paths 'part{i}/**'")),
            "{d}"
        );
    }
}

#[test]
fn rule_2_a_file_of_another_name_and_a_manifest_in_the_root_are_no_candidate() {
    let t = tree(&[
        ("package.json", "{\"name\": \"shop\"}\n"),
        ("Cargo.toml", "[package]\nname = \"shop\"\n"),
        ("Dockerfile", "FROM scratch\n"),
        ("docs/readme.md", "# x\n"),
        ("tools/Dockerfile.dev", "x\n"),
        ("src/package.json.bak", "x\n"),
    ]);
    let d = t.draft();
    assert!(ids(&d).is_empty(), "{d}");
    assert!(!d.contains("paths"), "{d}");
}

#[test]
fn rule_2_a_directory_below_a_candidate_is_listed_in_a_comment_and_is_no_element() {
    let t = tree(&[
        ("web/package.json", "{}\n"),
        ("web/admin/package.json", "{}\n"),
        ("web/admin/deep/Dockerfile", "x\n"),
        ("api/go.mod", "x\n"),
    ]);
    let d = t.draft();
    assert_eq!(ids(&d), ["api", "web"], "{d}");
    assert!(has(&d, "// web/admin is inside web"), "{d}");
    assert!(has(&d, "// web/admin/deep is inside web"), "{d}");
    assert!(!d.contains("admin = container"), "{d}");
}

#[test]
fn rule_2_a_compose_file_gives_a_candidate_for_each_build_context_and_image() {
    let compose = "\
services:
    web:
        build: ./frontend
        ports:
            - \"80:80\"
    api:
        build:
            context: ./backend/
            dockerfile: Dockerfile.prod
    db:
        image: postgres:16 # the database
    cache:
        image: redis:7
        build: ./cache-image
    both:
        image: \"busybox\"
    odd:
        build: ${SRC}/odd
    root:
        build: .
    outside:
        build: ../elsewhere
    none:
        restart: always
volumes:
    data:
";
    let t = tree(&[
        (COMPOSE, compose),
        ("frontend/index.html", "x\n"),
        ("backend/main.py", "x\n"),
        ("cache-image/conf", "x\n"),
        ("elsewhere/x", "x\n"),
    ]);
    let d = t.draft();
    // The directories first, in the order of their paths, then the services.
    assert_eq!(
        ids(&d),
        ["backend", "cache_image", "frontend", "both", "db"],
        "{d}"
    );
    assert!(has(&d, "                paths 'backend/**'"), "{d}");
    assert!(has(&d, "                paths 'frontend/**'"), "{d}");
    assert!(has(&d, "        // image: postgres:16"), "{d}");
    assert!(has(&d, "        // image: busybox"), "{d}");
    assert!(has(&d, "        db = container 'db'"), "{d}");
    // A service with a build context that the command does not read is no candidate.
    for bad in ["odd", "root", "outside", "none", "elsewhere"] {
        assert!(!d.contains(&format!("{bad} = container")), "{d}");
    }
}

#[test]
fn rule_2_a_service_with_a_merge_key_or_extends_gives_no_candidate_and_no_comment() {
    let compose = "\
services:
    base:
        image: busybox
    merged:
        <<: *base
        image: postgres:16
    other:
        extends:
            file: base.yml
            service: base
        image: redis:7
    web:
        build: ./web
        depends_on: [merged, other]
";
    let d = tree(&[(COMPOSE, compose), ("web/x", "x\n")]).draft();
    assert_eq!(ids(&d), ["web", "base"], "{d}");
    assert!(!d.contains("->"), "{d}");
}

#[test]
fn rule_2_a_compose_file_with_a_build_context_that_has_no_file_gives_no_candidate() {
    let t = tree(&[(COMPOSE, "services:\n  web:\n    build: ./missing\n")]);
    assert!(ids(&t.draft()).is_empty());
}

#[test]
fn rule_2_only_a_compose_file_of_the_root_is_read() {
    let t = tree(&[
        ("deploy/compose.yaml", "services:\n  db:\n    image: x\n"),
        ("compose.yml", "services:\n  cache:\n    image: y\n"),
    ]);
    assert_eq!(ids(&t.draft()), ["cache"]);
    for name in ["compose.yaml", "compose.yml", "docker-compose.yaml"] {
        let t = tree(&[(name, "services:\n  db:\n    image: x\n")]);
        assert_eq!(ids(&t.draft()), ["db"], "{name}");
    }
}

#[test]
fn rule_2_a_compose_build_context_and_a_manifest_of_one_directory_make_one_candidate() {
    let t = tree(&[
        (COMPOSE, "services:\n  app:\n    build: ./web\n"),
        ("web/package.json", "{}\n"),
    ]);
    let (code, out, _) = t.repo.run(&["adopt", "--system", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(ids(&t.draft()), ["web"]);
    assert!(
        out.contains("\"sources\":[\"docker-compose.yml\",\"web/package.json\"]"),
        "{out}"
    );
}

#[test]
fn rule_3_the_draft_has_the_comment_the_specification_the_model_and_2_views() {
    let d = tree(&PARTS).draft();
    let want = "\
// Draft of the system model. `spec-dna adopt --system` wrote it.
// A person must edit it: check each title, each path and each description.
// The draft draws no relation. Comments in the model list what the command found.

specification {
    element system
    element container
}

model {
    shop = system 'shop' {
        api = container 'api' {
            metadata {
                paths 'api/**'
            }
        }
        web = container 'web' {
            metadata {
                paths 'web/**'
            }
        }
        worker = container 'worker' {
            metadata {
                paths 'worker/**'
            }
        }
    }
}

views {
    view index {
        include *
    }
    view containers of shop {
        include *
    }
}
";
    assert_eq!(d, want);
}

#[test]
fn rule_3_a_tree_with_no_candidate_gives_a_draft_with_an_empty_system() {
    let d = tree(&[("README.md", "# x\n")]).draft();
    assert!(has(&d, "    shop = system 'shop'"), "{d}");
    assert!(has(&d, "    view containers of shop {"), "{d}");
    assert!(ids(&d).is_empty(), "{d}");
}

#[test]
fn rule_4_the_ids_are_lower_case_ascii_and_start_with_a_letter() {
    let dirs = [
        "3d", "my-app", "v1.2", "kärnan", "Big_API", "---", "_x", "a b",
    ];
    let files: Vec<(String, &str)> = dirs
        .iter()
        .map(|d| (format!("{d}/package.json"), "{}\n"))
        .collect();
    let refs: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), *t)).collect();
    let d = tree(&refs).draft();
    let mut got = ids(&d);
    got.sort();
    assert_eq!(
        got,
        [
            "a_b", "app", "app_3d", "big_api", "k_rnan", "my_app", "v1_2", "x"
        ],
        "{d}"
    );
    // The title is the name as written.
    for title in [
        "3d", "my-app", "v1.2", "kärnan", "Big_API", "---", "_x", "a b",
    ] {
        assert!(
            d.contains(&format!(" = container '{title}'")),
            "{title}: {d}"
        );
    }
}

/// Each lower case word of the grammar of LikeC4 1.62.0 (its bundle), and the names that
/// its validator refuses (`this it self super likec4lib global`). The gated test makes
/// each one the name of a directory, so a word that the list of the code lacks fails it.
const WORDS: &str = "actor add agent alt amber and any api app as auto autolayout blue border bottom bottomtop break browser bucket catch center color component container crow cylinder dark dashed database db default deployment deploymentnode description descriptionfile diagram diamond diff document dot dotted dynamic dynamicpredicategroup element element_kind else end exclude extend extends external false finally fixed folder from gap global gray green group head height horizontal icon iconcolor iconposition icons iconsize if import in include includeancestors indigo inherited instance instanceof is it kind large left leftright lg light likec4lib line linecolor link loop max md medium metadata min mixed mobile mode model multiple muted navigateto node none normal not notation notes null odiamond odot of only onormal opacity open opt or order ortho padding par parallel per person predicate predicategroup primary queue rank rectangle red relation relations relationship relationships remove rgb rgba right rightleft routing same secondary sequence service shape shop sink size sizing sky slate sm small solid source specification spline start storage style stylegroup summary system tag tags tail target technology text textsize this this it self super likec4lib global title top topbottom true try user variant vee vertical view views web when where width with workeradd xl xlarge xs xsmall";

#[test]
fn rule_4_a_reserved_word_and_a_duplicate_get_another_id() {
    let d = tree(&[
        ("view/go.mod", "x\n"),
        ("metadata/go.mod", "x\n"),
        ("a/api/go.mod", "x\n"),
        ("b/api/go.mod", "x\n"),
        ("c/API/go.mod", "x\n"),
    ])
    .draft();
    assert_eq!(
        ids(&d),
        ["api", "api_2", "api_3", "metadata_", "view_"],
        "{d}"
    );
    assert!(has(&d, "                paths 'a/api/**'"), "{d}");
    assert!(has(&d, "                paths 'b/api/**'"), "{d}");
}

#[test]
fn rule_4_the_id_of_the_system_follows_the_folder_of_the_repository() {
    for (folder, want) in [("my-shop", "my_shop"), ("view", "view_"), ("2x", "app_2x")] {
        let outer = Repo::empty();
        let dir = outer.dir.join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        let repo = Repo { dir };
        repo.write("spec-dna.toml", &config_text(""));
        repo.commit("base");
        let (code, out, err) = repo.run(&["adopt", "--system"]);
        assert_eq!(code, 0, "{out}{err}");
        assert!(
            has(&out, &format!("    {want} = system '{folder}'")),
            "{folder}: {out}"
        );
        assert!(
            has(&out, &format!("    view containers of {want} {{")),
            "{out}"
        );
    }
}

#[cfg(unix)]
#[test]
fn rule_4_a_name_with_a_quote_a_glob_character_or_a_control_character() {
    // A directory with a quote, a backslash or a glob character gives no candidate,
    // and no other name changes.
    let t = tree(&[
        ("it's/go.mod", "x\n"),
        ("a*b/go.mod", "x\n"),
        ("a[1]/go.mod", "x\n"),
        ("fine/go.mod", "x\n"),
    ]);
    let d = t.draft();
    assert_eq!(ids(&d), ["fine"], "{d}");
}

#[test]
fn rule_5_a_depends_on_of_the_compose_file_gives_a_comment_in_each_form() {
    let compose = "\
services:
    web:
        build: ./web
        depends_on:
            - api
            - cache
    api:
        build: ./backend
        depends_on:
            db:
                condition: service_healthy
            cache: {condition: service_started}
    worker:
        build: ./worker
        depends_on: [api, \"db\"]
    jobs:
        build: ./jobs
        depends_on:
        - db
    db:
        image: postgres:16
    cache:
        image: redis:7
    lonely:
        build: .
        depends_on: [db]
";
    let t = tree(&[
        (COMPOSE, compose),
        ("web/x", "x\n"),
        ("backend/x", "x\n"),
        ("worker/x", "x\n"),
        ("jobs/x", "x\n"),
    ]);
    let d = t.draft();
    let comments: Vec<&str> = d
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("// shop."))
        .collect();
    let note = |a: &str, b: &str| format!("// shop.{a} -> shop.{b} 'depends_on in {COMPOSE}'");
    let mut want = vec![
        note("backend", "cache"),
        note("backend", "db"),
        note("jobs", "db"),
        note("web", "backend"),
        note("web", "cache"),
        note("worker", "backend"),
        note("worker", "db"),
    ];
    // `web` depends on the service `api`, whose element is `backend`.
    want.sort();
    let mut got: Vec<String> = comments.iter().map(|s| s.to_string()).collect();
    got.sort();
    assert_eq!(got, want, "{d}");
}

#[test]
fn rule_5_a_package_dependency_on_the_name_of_another_candidate_gives_a_comment() {
    let t = tree(&[
        (
            "web/package.json",
            "{\"name\": \"web\", \"dependencies\": {\"@shop/ui\": \"1\", \"left-pad\": \"1\"}}\n",
        ),
        (
            "admin/package.json",
            "{\"name\": \"admin\", \"devDependencies\": {\"@shop/ui\": \"1\", \"admin\": \"1\"}}\n",
        ),
        ("ui/package.json", "{\"name\": \"@shop/ui\"}\n"),
        (
            "bad/package.json",
            "{\"name\": 1, \"dependencies\": [\"@shop/ui\"]\n",
        ),
        (
            "peer/package.json",
            "{\"name\": \"peer\", \"peerDependencies\": {\"@shop/ui\": \"1\"}}\n",
        ),
    ]);
    let d = t.draft();
    let got: Vec<&str> = d
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("// shop."))
        .collect();
    assert_eq!(
        got,
        [
            "// shop.admin -> shop.ui 'dependency in admin/package.json'",
            "// shop.web -> shop.ui 'dependency in web/package.json'",
        ],
        "{d}"
    );
    assert_eq!(ids(&d).len(), 5, "{d}");
}

#[test]
fn rule_5_a_cargo_path_dependency_on_another_candidate_gives_a_comment() {
    let t = tree(&[
        (
            "crates/cli/Cargo.toml",
            "[package]\nname = \"cli\"\n\n[dependencies]\ncore = { path = \"../core\", version = \"1\" }\nserde = \"1\"\nother = { path = \"../../vendor/x\" }\n\n[dev-dependencies.util]\npath = \"../util\"\n",
        ),
        ("crates/core/Cargo.toml", "[package]\nname = \"core\"\n"),
        ("crates/util/Cargo.toml", "[package]\nname = \"util\"\n"),
        ("vendor/x/Cargo.toml", "[package]\nname = \"x\"\n"),
        (
            "crates/core/tests/Cargo.toml",
            "[dependencies]\ncli = { path = \"../../cli\" }\n",
        ),
        (
            "tool/Cargo.toml",
            "[package]\nname = \"tool\"\npath = \"../core\"\n[dependencies]\nself = { path = \".\" }\n",
        ),
    ]);
    let d = t.draft();
    let got: Vec<&str> = d
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("// shop."))
        .collect();
    assert_eq!(
        got,
        [
            "// shop.cli -> shop.core 'path dependency in crates/cli/Cargo.toml'",
            "// shop.cli -> shop.util 'path dependency in crates/cli/Cargo.toml'",
            "// shop.cli -> shop.x 'path dependency in crates/cli/Cargo.toml'",
        ],
        "{d}"
    );
}

#[test]
fn rule_5_no_other_source_gives_a_relation_and_the_draft_draws_none() {
    let t = tree(&[
        ("a/go.mod", "module a\nrequire b v1\nreplace b => ../b\n"),
        ("b/go.mod", "module b\n"),
        (
            "c/pyproject.toml",
            "[project]\ndependencies = [\"b @ file:../b\"]\n",
        ),
        (
            "d/pom.xml",
            "<dependency><artifactId>b</artifactId></dependency>\n",
        ),
        ("e/Gemfile", "gem 'b', path: '../b'\n"),
        ("f/Dockerfile", "FROM b\nCOPY --from=b /x /x\n"),
    ]);
    let d = t.draft();
    assert!(!d.contains("->"), "{d}");
    assert!(
        !d.lines().any(|l| l.trim_start().starts_with("// shop.")),
        "{d}"
    );
    // The same holds for a tree with relations: no line outside a comment has an arrow.
    let t = tree(&[(
        COMPOSE,
        "services:\n  a:\n    image: x\n    depends_on: [b]\n  b:\n    image: y\n",
    )]);
    let d = t.draft();
    assert!(d.contains("// shop.a -> shop.b"), "{d}");
    for line in d.lines().filter(|l| l.contains("->")) {
        assert!(line.trim_start().starts_with("//"), "{line}");
    }
}

#[test]
fn rule_5_a_dependency_of_a_nested_candidate_is_no_relation_of_an_element() {
    let t = tree(&[
        ("web/package.json", "{\"name\": \"web\"}\n"),
        (
            "web/admin/package.json",
            "{\"name\": \"admin\", \"dependencies\": {\"ui\": \"1\"}}\n",
        ),
        ("ui/package.json", "{\"name\": \"ui\"}\n"),
    ]);
    let d = t.draft();
    assert!(
        !d.lines().any(|l| l.trim_start().starts_with("// shop.")),
        "{d}"
    );
}

#[test]
fn rule_6_write_makes_the_one_file_and_prints_the_lines_to_add() {
    let t = tree(&PARTS);
    let want = t.draft();
    let before = snapshot(&t.repo.dir);
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--write"]);
    assert_eq!(code, 0, "{out}{err}");
    let mut after = snapshot(&t.repo.dir);
    let file = after.remove("docs/system/model.c4").expect("the file");
    assert_eq!(after, before);
    assert_eq!(String::from_utf8(file).unwrap(), out);
    assert_eq!(out, want);
    assert!(err.contains("docs/system/model.c4"), "{err}");
    assert!(
        err.contains("[system]") && err.contains("likec4 = \"1.62.0\""),
        "{err}"
    );
    assert!(err.contains("spec-dna system build"), "{err}");
    // No temporary file stays.
    assert!(!snapshot(&t.repo.dir).keys().any(|k| k.ends_with(".tmp")));
    // `spec-dna.toml` is the same.
    assert_eq!(t.repo.read("spec-dna.toml"), config_text(""));
}

#[test]
fn rule_6_write_uses_the_folder_of_the_table_system() {
    let t = tree_with(&PARTS, "[system]\nmodel = \"arch/c4\"\n");
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--write"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(t.repo.read("arch/c4/model.c4"), out);
    assert!(!t.repo.dir.join("docs").exists());
}

#[test]
fn rule_6_write_is_refused_when_the_folder_has_a_source_that_git_sees() {
    for (path, tracked) in [
        ("docs/system/old.c4", true),
        ("docs/system/deep/x.likec4", true),
        ("docs/system/new.c4", false),
    ] {
        let t = tree(&PARTS);
        t.repo.write(path, "model {}\n");
        if tracked {
            t.repo.commit("source");
        }
        let before = snapshot(&t.repo.dir);
        let (code, out, err) = t.repo.run(&["adopt", "--system", "--write"]);
        assert_eq!(code, 1, "{path}: {out}{err}");
        assert!(out.is_empty(), "{out}");
        assert!(err.contains(path), "{err}");
        assert_eq!(snapshot(&t.repo.dir), before, "{path}");
    }
}

#[test]
fn rule_6_write_never_replaces_a_file_also_one_that_git_ignores() {
    let t = tree(&[
        ("web/package.json", "{}\n"),
        (".gitignore", "docs/system/\n"),
    ]);
    t.repo.write("docs/system/model.c4", "// mine\n");
    let before = snapshot(&t.repo.dir);
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--write"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("docs/system/model.c4"), "{err}");
    assert_eq!(snapshot(&t.repo.dir), before);
    // An ignored source of another name does not stop the write.
    std::fs::remove_file(t.repo.dir.join("docs/system/model.c4")).unwrap();
    t.repo.write("docs/system/other.c4", "// ignored\n");
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--write"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(t.repo.read("docs/system/model.c4"), out);
}

#[test]
fn rule_6_a_second_write_is_refused() {
    let t = tree(&PARTS);
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--write"]);
    assert_eq!(code, 0, "{out}{err}");
    let before = snapshot(&t.repo.dir);
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--write"]);
    assert_eq!(code, 1, "{out}{err}");
    assert_eq!(snapshot(&t.repo.dir), before);
}

#[cfg(unix)]
#[test]
fn rule_6_a_link_in_the_path_and_a_path_outside_the_repository_are_refused() {
    let t = tree(&PARTS);
    let outside = Repo::empty();
    std::fs::create_dir_all(t.repo.dir.join("docs")).unwrap();
    std::os::unix::fs::symlink(&outside.dir, t.repo.dir.join("docs/system")).unwrap();
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--write"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("link"), "{err}");
    assert!(snapshot(&outside.dir).is_empty());
    // A link at the file of the draft.
    std::fs::remove_file(t.repo.dir.join("docs/system")).unwrap();
    std::fs::create_dir_all(t.repo.dir.join("docs/system")).unwrap();
    std::os::unix::fs::symlink(
        outside.dir.join("x"),
        t.repo.dir.join("docs/system/model.c4"),
    )
    .unwrap();
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--write"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(snapshot(&outside.dir).is_empty());
    // A model folder that leaves the repository.
    let t = tree_with(&PARTS, "[system]\nmodel = \"../out\"\n");
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--write"]);
    assert!(code == 1 || code == 3, "{out}{err}");
    assert!(!t._outer.dir.join("out").exists());
}

#[test]
fn rule_6_a_model_folder_inside_git_is_refused_with_exit_code_3() {
    for model in [".git", ".git/x"] {
        let t = tree_with(&PARTS, &format!("[system]\nmodel = \"{model}\"\n"));
        let before = snapshot(&t.repo.dir);
        let (code, out, err) = t.repo.run(&["adopt", "--system", "--write"]);
        assert_eq!(code, 3, "{model}: {out}{err}");
        assert!(err.contains(".git"), "{err}");
        assert_eq!(snapshot(&t.repo.dir), before);
        assert!(!t.repo.dir.join(".git/model.c4").exists());
    }
}

#[test]
fn rule_4_a_character_that_is_not_an_ascii_letter_or_digit_ends_a_word_of_the_id() {
    let dirs = ["éa", "aé", "日本", "a.b..c", "a é b", "a-b"];
    let files: Vec<(String, &str)> = dirs
        .iter()
        .map(|d| (format!("{d}/go.mod"), "x\n"))
        .collect();
    let refs: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), *t)).collect();
    let d = tree(&refs).draft();
    let mut got = ids(&d);
    got.sort();
    // `éa` and `aé` both give `a`, and `a-b` and `a é b` both give `a_b`.
    assert_eq!(got, ["a", "a_2", "a_b", "a_b_2", "a_b_c", "app"], "{d}");
}

#[test]
fn rule_5_a_comment_at_the_end_of_a_path_line_of_a_cargo_file_is_no_part_of_the_path() {
    let t = tree(&[
        (
            "cli/Cargo.toml",
            "[dependencies]\ncore = { path = \"../core\" } # shared\nutil = { path = \"../util\" }\n# old = { path = \"../old\" }\n",
        ),
        ("core/Cargo.toml", "[package]\n"),
        ("util/Cargo.toml", "[package]\n"),
        ("old/Cargo.toml", "[package]\n"),
    ]);
    let d = t.draft();
    let got: Vec<&str> = d
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("// shop."))
        .collect();
    assert_eq!(
        got,
        [
            "// shop.cli -> shop.core 'path dependency in cli/Cargo.toml'",
            "// shop.cli -> shop.util 'path dependency in cli/Cargo.toml'",
        ],
        "{d}"
    );
}

#[test]
fn rule_2_an_image_with_no_value_gives_no_candidate() {
    let compose = "services:\n  a:\n    image:\n  b:\n    image: null\n  c:\n    image: ~\n  d:\n    image: x\n";
    assert_eq!(ids(&tree(&[(COMPOSE, compose)]).draft()), ["d"]);
}

#[test]
fn rule_7_json_has_the_keys_model_draft_written_and_candidates() {
    let t = tree(&PARTS);
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--json"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let draft = t.draft();
    let mut quoted = String::new();
    for c in draft.chars() {
        match c {
            '\n' => quoted.push_str("\\n"),
            '"' => quoted.push_str("\\\""),
            c => quoted.push(c),
        }
    }
    let want = format!(
        "{{\"model\":\"docs/system\",\"draft\":\"{quoted}\",\"written\":false,\"candidates\":[{{\"id\":\"api\",\"path\":\"api\",\"sources\":[\"api/go.mod\"]}},{{\"id\":\"web\",\"path\":\"web\",\"sources\":[\"web/package.json\"]}},{{\"id\":\"worker\",\"path\":\"worker\",\"sources\":[\"worker/Dockerfile\"]}}]}}\n"
    );
    assert_eq!(out, want);
}

#[test]
fn rule_7_json_gives_null_for_a_service_with_no_directory_and_written_true_after_a_write() {
    let t = tree(&[(COMPOSE, "services:\n  db:\n    image: postgres:16\n")]);
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--write", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("\"written\":true"), "{out}");
    assert!(
        out.contains(
            "\"candidates\":[{\"id\":\"db\",\"path\":null,\"sources\":[\"docker-compose.yml\"]}]"
        ),
        "{out}"
    );
    assert!(t.repo.dir.join("docs/system/model.c4").is_file());
    // A refused write prints no object.
    let (code, out, _) = t.repo.run(&["adopt", "--system", "--write", "--json"]);
    assert_eq!(code, 1);
    assert!(out.is_empty(), "{out}");
}

#[test]
fn rule_7_the_notes_go_to_the_standard_error_and_the_draft_to_the_standard_output() {
    let t = tree(&PARTS);
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--write"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("// Draft of the system model."), "{out}");
    assert!(!out.contains("spec-dna system build"), "{out}");
    assert!(err.contains("spec-dna system build"), "{err}");
}

#[test]
fn rule_7_the_help_of_adopt_names_the_options_of_the_system_run() {
    let (code, out, _) = tree(&PARTS).repo.run(&["adopt", "--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("adopt --system [--write] [--json]"), "{out}");
}

/// A compose file, a Cargo tree and a tree of packages and a Dockerfile.
fn layouts() -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    vec![
        ("parts", PARTS.to_vec()),
        (
            "compose",
            vec![
                (
                    COMPOSE,
                    "services:\n  web:\n    build: ./frontend\n    depends_on: [api]\n  api:\n    build:\n      context: ./backend\n  db:\n    image: postgres:16\n",
                ),
                ("frontend/index.html", "x\n"),
                ("backend/main.py", "x\n"),
            ],
        ),
        (
            "cargo",
            vec![
                (
                    "crates/cli/Cargo.toml",
                    "[dependencies]\ncore = { path = \"../core\" }\n",
                ),
                ("crates/core/Cargo.toml", "[package]\nname = \"core\"\n"),
                ("tools/gen/pyproject.toml", "[project]\n"),
                ("tools/gen/inner/Dockerfile", "x\n"),
            ],
        ),
    ]
}

/// Writes the draft, builds the model with the real LikeC4, and checks the export:
/// each container is an element with its `paths`, and the view `containers` shows it.
fn real_check(real: &str, name: &str, folder: &str, files: &[(&str, &str)]) -> usize {
    let t = tree_in(folder, files, "");
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--write"]);
    assert_eq!(code, 0, "{name}: {out}{err}");
    t.repo.write(
        "spec-dna.toml",
        &config_text("\n[system]\nlikec4 = \"1.62.0\"\n"),
    );
    let (code, out, err) = t
        .repo
        .run_env(&["system", "build"], &[("SPEC_DNA_LIKEC4", real)], &[]);
    assert_eq!(code, 0, "{name}: {out}{err}");
    let export: String = t
        .repo
        .read(".spec-dna/system.json")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let draft = t.repo.read("docs/system/model.c4");
    let system = draft
        .lines()
        .find_map(|l| {
            l.strip_prefix("    ")
                .and_then(|l| l.split_once(" = system "))
        })
        .map(|(id, _)| id.to_string())
        .expect("the system");
    assert!(export.contains(&format!("\"id\":\"{system}\"")), "{name}");
    let got = ids(&draft);
    for id in &got {
        assert!(
            export.contains(&format!("\"id\":\"{system}.{id}\"")),
            "{name}: {id}"
        );
    }
    for line in draft
        .lines()
        .filter(|l| l.trim_start().starts_with("paths "))
    {
        let glob = line.trim().trim_start_matches("paths ").trim_matches('\'');
        assert!(
            export.contains(&format!("\"paths\":\"{glob}\"")),
            "{name}: {glob}"
        );
    }
    let view = &export[export
        .find("\"id\":\"containers\"")
        .expect("the view containers")..];
    for id in &got {
        assert!(
            view.contains(&format!("\"{system}.{id}\"")),
            "{name}: {id} not in the view"
        );
    }
    // Remove the `//` of each relation line, as the draft says: the source stays valid,
    // and each relation is in the export.
    let prefix = format!("// {system}.");
    let mut relations = Vec::new();
    let text: String = draft
        .lines()
        .map(|l| match l.trim_start().strip_prefix("// ") {
            Some(r) if l.trim_start().starts_with(&prefix) => {
                relations.push(r.split(' ').collect::<Vec<_>>());
                format!("    {r}\n")
            }
            _ => format!("{l}\n"),
        })
        .collect();
    t.repo.write("docs/system/model.c4", &text);
    let (code, out, err) = t
        .repo
        .run_env(&["system", "build"], &[("SPEC_DNA_LIKEC4", real)], &[]);
    assert_eq!(code, 0, "{name}: {out}{err}");
    let export: String = t
        .repo
        .read(".spec-dna/system.json")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    for r in &relations {
        let (from, to) = (r[0], r[2]);
        let want = format!("\"source\":{{\"model\":\"{from}\"}},\"target\":{{\"model\":\"{to}\"}}");
        assert!(export.contains(&want), "{name}: {from} -> {to}");
    }
    relations.len()
}

/// The draft of 3 layouts, of a tree with no candidate, of each reserved word as the name
/// of a directory, and of some reserved words as the folder of the repository passes
/// `likec4 validate` and `likec4 export json` of the real LikeC4.
#[test]
fn rule_8_the_real_likec4_reads_the_draft_of_3_layouts_and_of_each_reserved_word() {
    let Some(real) = std::env::var_os("SPEC_DNA_TEST_LIKEC4") else {
        eprintln!("skipped: SPEC_DNA_TEST_LIKEC4 names no LikeC4 executable");
        return;
    };
    let real = real.to_str().unwrap();
    let mut relations = 0;
    for (name, files) in layouts() {
        relations += real_check(real, name, "shop", &files);
    }
    assert!(relations >= 2, "the layouts give {relations} relations");
    let words: Vec<(String, &str)> = WORDS
        .split(' ')
        .map(|w| (format!("{w}/go.mod"), "x\n"))
        .chain(
            [
                "3d", "my-app", "v1.2", "kärnan", "a/api", "b/api", "c/API", "---",
            ]
            .into_iter()
            .map(|p| (format!("{p}/go.mod"), "x\n")),
        )
        .collect();
    let words: Vec<(&str, &str)> = words.iter().map(|(p, t)| (p.as_str(), *t)).collect();
    real_check(real, "names", "shop", &words);
    real_check(real, "empty", "shop", &[("README.md", "# x\n")]);
    for folder in ["view", "metadata", "3d", "my-app.v2", "kärnan"] {
        real_check(real, folder, folder, &PARTS);
    }
}
