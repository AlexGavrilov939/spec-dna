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
    dots:
        build: ././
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
    for bad in ["odd", "dots", "outside", "none", "elsewhere"] {
        assert!(!d.contains(&format!("{bad} = container")), "{d}");
    }
}

#[test]
fn rule_2_a_service_with_an_unknown_alias_or_extends_gives_no_candidate_and_no_comment() {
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
        // The service `lonely` has the root as its build context, and it is a container.
        note("lonely", "db"),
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

// Change `system-draft-services` (ADR 0065, section 3). The rules of its spec: 1 the merge
// key, 2 the root service, 3 the name, 5 no other change.

/// The draft of a tree with a compose file and the extra files `extra`.
fn compose_draft(compose: &str, extra: &[(&str, &str)]) -> String {
    let mut files = vec![(COMPOSE, compose)];
    files.extend_from_slice(extra);
    tree(&files).draft()
}

/// The relation comments of a draft, with the text `depends_on in docker-compose.yml` cut.
fn relations(draft: &str) -> Vec<String> {
    draft
        .lines()
        .filter_map(|l| l.trim().strip_prefix("// shop."))
        .filter_map(|l| l.strip_suffix(" 'depends_on in docker-compose.yml'"))
        .map(str::to_string)
        .collect()
}

#[test]
fn rule_1_a_merge_key_gives_the_keys_of_the_anchor_and_a_key_of_the_service_wins() {
    let compose = "\
x-base: &base
    build:
        context: ./web
    image: base-image
    depends_on:
        - db
services:
    web:
        <<: *base
    admin:
        <<: *base
        build: ./admin
    worker:
        <<: *base
        build: ./worker
        depends_on: []
    db:
        image: postgres:16
";
    let extra = [("web/x", "x\n"), ("admin/x", "x\n"), ("worker/x", "x\n")];
    let d = compose_draft(compose, &extra);
    // The key `x-base` is no service. The directories come first, then the image services.
    assert_eq!(ids(&d), ["admin", "web", "worker", "db"], "{d}");
    assert!(has(&d, "                paths 'web/**'"), "{d}");
    // `depends_on` comes from the anchor, except for the service that has its own list.
    assert_eq!(relations(&d), ["admin -> shop.db", "web -> shop.db"], "{d}");
}

#[test]
fn rule_1_a_merge_key_can_give_only_an_image() {
    let compose = "\
x-img: &img
    image: redis:7
services:
    cache:
        <<: *img
    plain:
        restart: always
";
    let d = compose_draft(compose, &[]);
    assert_eq!(ids(&d), ["cache"], "{d}");
    assert!(has(&d, "        // image: redis:7"), "{d}");
}

#[test]
fn rule_1_the_image_of_the_service_wins_and_an_own_image_that_is_not_read_still_wins() {
    let compose = "\
x-img: &img
    image: base:1
x-build: &build
    build: ./a
x-first: &first
    image: first:1
x-second: &second
    image: second:1
services:
    own:
        <<: *img
        image: own:1
    blank:
        <<: *img
        image:
    plain:
        <<: *build
        build:
    both:
        <<: [*first, *second]
    inherits:
        <<: *img
";
    let d = compose_draft(compose, &[("a/x", "x\n")]);
    assert_eq!(ids(&d), ["both", "inherits", "own"], "{d}");
    assert!(has(&d, "        // image: own:1"), "{d}");
    assert!(has(&d, "        // image: first:1"), "{d}");
    assert!(has(&d, "        // image: base:1"), "{d}");
    assert!(!d.contains("second:1"), "{d}");
}

#[test]
fn rule_1_a_list_of_aliases_gives_the_first_alias_the_win() {
    // Each service has its own pair, so the first alias of each pair shows in the relations.
    let compose = "\
x-a: &a
    build: ./a
    depends_on: [db1]
x-b: &b
    build: ./b
    depends_on: [db2]
x-c: &c
    build: ./c
    depends_on: [db3]
x-d: &d
    build: ./d
    depends_on: [db4]
services:
    one:
        <<: [*a, *b]
    two:
        <<: [ *c , *d ]
    db1:
        image: i1
    db2:
        image: i2
    db3:
        image: i3
    db4:
        image: i4
";
    let d = compose_draft(
        compose,
        &[
            ("a/x", "x\n"),
            ("b/x", "x\n"),
            ("c/x", "x\n"),
            ("d/x", "x\n"),
        ],
    );
    assert_eq!(ids(&d), ["a", "c", "db1", "db2", "db3", "db4"], "{d}");
    assert_eq!(relations(&d), ["a -> shop.db1", "c -> shop.db3"], "{d}");
}

#[test]
fn rule_1_a_block_list_of_aliases_is_read_as_a_flow_list_is() {
    // The second service has the list at the indent of its key.
    let compose = "\
x-a: &a
    build: ./a
    depends_on: [db1]
x-b: &b
    build: ./b
    depends_on: [db2]
x-c: &c
    build: ./c
    depends_on: [db3]
x-d: &d
    build: ./d
    depends_on: [db4]
services:
    one:
        <<:
            - *a
            - *b
    two:
        <<:
        - *c
        - *d
    db1:
        image: i1
    db2:
        image: i2
    db3:
        image: i3
    db4:
        image: i4
";
    let d = compose_draft(
        compose,
        &[
            ("a/x", "x\n"),
            ("b/x", "x\n"),
            ("c/x", "x\n"),
            ("d/x", "x\n"),
        ],
    );
    assert_eq!(relations(&d), ["a -> shop.db1", "c -> shop.db3"], "{d}");
}

#[test]
fn rule_1_a_service_line_with_an_anchor_is_a_service_and_the_mapping_of_the_anchor() {
    let compose = "\
services:
    web: &web
        build: ./web
        depends_on: [db]
    admin:
        <<: *web
        build: ./admin
    db:
        image: postgres:16
";
    let d = compose_draft(compose, &[("web/x", "x\n"), ("admin/x", "x\n")]);
    // The service `web` has the directory `web`, and `admin` has its own.
    assert_eq!(ids(&d), ["admin", "web", "db"], "{d}");
    assert_eq!(relations(&d), ["admin -> shop.db", "web -> shop.db"], "{d}");
    let src = tree(&[(COMPOSE, compose), ("web/x", "x\n"), ("admin/x", "x\n")]);
    let (_, json, _) = src.repo.run(&["adopt", "--system", "--json"]);
    assert!(
        json.contains("\"sources\":[\"docker-compose.yml\"]"),
        "{json}"
    );
}

#[test]
fn rule_1_an_anchored_service_that_is_a_root_service_gives_a_container() {
    let compose = "\
services:
    app: &app
        build: .
    worker:
        <<: *app
        command: run
";
    let d = compose_draft(compose, &[]);
    assert_eq!(ids(&d), ["app", "worker"], "{d}");
    let note = "        // build context: the root of the repository\n";
    assert_eq!(d.matches(note).count(), 2, "{d}");
    assert!(!d.contains("paths '"), "{d}");
}

#[test]
fn rule_1_an_anchor_on_another_key_is_no_service_and_a_line_with_more_than_an_anchor_is_not_read() {
    let compose = "\
x-web: &web
    build: ./web
volumes:
    data: &data
        build: ./data
services:
    api:
        <<: *web
    flow: &flow {build: ./flow}
    scalar: &scalar hello
    both: &both
    bad: &bad text
        build: ./bad
    named: &named
        image: redis:7
";
    let files = [
        ("web/x", "x\n"),
        ("data/x", "x\n"),
        ("flow/x", "x\n"),
        ("bad/x", "x\n"),
    ];
    let d = compose_draft(compose, &files);
    // `x-web` and `data` are no service. `api` gets the directory `web`. The flow map and
    // the scalar give nothing, `both` has no keys, and `bad` has a scalar with keys below it.
    assert_eq!(ids(&d), ["web", "named"], "{d}");
}

#[test]
fn rule_1_a_merge_in_an_anchor_is_read_to_a_depth_of_4_and_a_key_of_a_mapping_wins() {
    let compose = "\
x-l4: &l4
    build: ./deep
x-l3: &l3
    <<: *l4
x-l2: &l2
    <<: *l3
x-l1: &l1
    <<: *l2
x-m5: &m5
    build: ./too-deep
x-m4: &m4
    <<: *m5
x-m3: &m3
    <<: *m4
x-m2: &m2
    <<: *m3
x-m1: &m1
    <<: *m2
x-base: &base
    build: ./base
    image: base-image
x-mid: &mid
    <<: *base
    build: ./mid
services:
    ok:
        <<: *l1
    bad:
        <<: *m1
    web:
        <<: *mid
";
    let extra = [
        ("deep/x", "x\n"),
        ("too-deep/x", "x\n"),
        ("base/x", "x\n"),
        ("mid/x", "x\n"),
    ];
    let d = compose_draft(compose, &extra);
    // The service `ok` has 4 anchors in its chain, and the service `bad` has 5.
    assert_eq!(ids(&d), ["deep", "mid"], "{d}");
}

#[test]
fn rule_1_an_alias_that_the_reader_cannot_follow_gives_the_service_nothing() {
    let compose = "\
x-list: &list
    - a
x-self: &self
    <<: *self
    build: ./loop
x-ok: &ok
    build: ./partial
services:
    unknown:
        <<: *nothing
        build: ./unknown
    scalar:
        <<: *list
        build: ./scalar
    looped:
        <<: *self
    late:
        <<: *later
    partial:
        <<: [*ok, *missing]
    twice:
        <<: *ok
        <<: *ok
    ext:
        extends:
            file: base.yml
            service: base
        build: ./ext
    extra:
        <<: *ok
        extends:
            service: fine
    fine:
        build: ./fine
x-later: &later
    build: ./late
";
    let dirs = [
        "loop", "partial", "unknown", "scalar", "late", "ext", "fine",
    ];
    let files: Vec<(String, &str)> = dirs.iter().map(|d| (format!("{d}/x"), "x\n")).collect();
    let extra: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), *t)).collect();
    let d = compose_draft(compose, &extra);
    assert_eq!(ids(&d), ["fine"], "{d}");
}

#[test]
fn rule_2_a_service_with_the_root_as_its_build_context_is_a_container_with_no_paths() {
    let compose = "\
services:
    app:
        build: .
        depends_on: [db]
    web:
        build: ./web
        depends_on:
            - app
    db:
        image: postgres:16
    tool:
        build:
            context: ./
    gen:
        build:
            context: .
        image: gen:1
    empty:
        build:
    dots:
        build: ././
";
    let d = compose_draft(compose, &[("web/x", "x\n"), ("README.md", "x\n")]);
    assert_eq!(ids(&d), ["web", "app", "db", "gen", "tool"], "{d}");
    let note = "        // build context: the root of the repository\n";
    for id in ["app", "gen", "tool"] {
        let at = format!("{note}        {id} = container '{id}'\n");
        assert!(d.contains(&at), "{id}: {d}");
    }
    assert_eq!(d.matches(note).count(), 3, "{d}");
    // Only the directory `web` has paths. The root is no directory candidate.
    assert_eq!(d.matches("paths '").count(), 1, "{d}");
    assert!(has(&d, "                paths 'web/**'"), "{d}");
    // The relations of the root service stay, in both directions.
    assert_eq!(relations(&d), ["app -> shop.db", "web -> shop.app"], "{d}");
    // The JSON has the candidate with no path.
    let t = tree(&[(COMPOSE, compose), ("web/x", "x\n")]);
    let (code, json, _) = t.repo.run(&["adopt", "--system", "--json"]);
    assert_eq!(code, 0, "{json}");
    assert!(
        json.contains("\"id\":\"app\",\"path\":null,\"sources\""),
        "{json}"
    );
}

#[test]
fn rule_2_a_root_service_with_no_depends_on_gives_no_relation() {
    let compose = "services:\n  app:\n    build: ./\n    image: app:1\n";
    let d = compose_draft(compose, &[]);
    assert_eq!(ids(&d), ["app"], "{d}");
    assert!(d.contains("        // build context: the root of the repository\n"));
    assert!(!d.contains("->"), "{d}");
    // The root is no candidate for a directory, so the comment of the nested ones is empty.
    assert!(!d.contains("is inside"), "{d}");
}

#[test]
fn rule_2_two_services_that_merge_a_root_build_give_two_containers() {
    let compose = "\
x-base: &base
    build: .
services:
    web:
        <<: *base
    worker:
        <<: *base
        command: run
";
    let d = compose_draft(compose, &[]);
    assert_eq!(ids(&d), ["web", "worker"], "{d}");
    assert_eq!(
        d.matches("        // build context: the root of the repository\n")
            .count(),
        2,
        "{d}"
    );
    assert!(!d.contains("paths '"), "{d}");
}

/// The draft of the tree `PARTS` in the folder `shop` with the remote `origin` at `url`.
fn draft_with_remote(url: &str) -> String {
    let t = tree(&PARTS);
    t.repo.git(&["remote", "add", "origin", url]);
    t.draft()
}

#[test]
fn rule_3_the_name_is_the_last_segment_of_the_url_of_the_remote_origin() {
    for url in [
        "git@example.com:acme/widgets.git",
        "git@example.com:widgets.git",
        "ssh://git@example.com:2222/acme/widgets.git",
        "https://example.com/acme/widgets.git",
        "https://example.com/acme/widgets",
        "https://example.com/acme/widgets.git/",
        "https://example.com/acme/widgets//",
        "https://user:token@example.com/acme/widgets.git",
        "/srv/git/widgets.git",
        "file:///srv/git/widgets.git",
        "../widgets.git",
    ] {
        let d = draft_with_remote(url);
        assert!(has(&d, "    widgets = system 'widgets' {"), "{url}: {d}");
        assert!(has(&d, "    view containers of widgets {"), "{url}: {d}");
        for secret in ["token", "user", "example.com"] {
            assert!(!d.contains(secret), "{url}: {d}");
        }
    }
}

#[test]
fn rule_3_the_name_follows_the_rules_of_the_id_and_the_quote() {
    let d = draft_with_remote("git@example.com:acme/My-Repo.git");
    assert!(has(&d, "    my_repo = system 'My-Repo' {"), "{d}");
    // A name with another character is no name: the next source (the folder) gives it.
    let d = draft_with_remote("git@example.com:acme/it's.git");
    assert!(has(&d, "    shop = system 'shop' {"), "{d}");
    let d = draft_with_remote("git@example.com:acme/view.git");
    assert!(has(&d, "    view_ = system 'view' {"), "{d}");
}

#[test]
fn rule_3_a_url_with_no_name_gives_the_folder_and_prints_no_part_of_the_url() {
    for url in [
        "https://user:token@example.com",
        "https://user:token@example.com/",
        "git@example.com:",
        "https://example.com/acme/.git",
        ".git",
    ] {
        let d = draft_with_remote(url);
        assert!(has(&d, "    shop = system 'shop' {"), "{url}: {d}");
        for secret in ["token", "user", "example.com"] {
            assert!(!d.contains(secret), "{url}: {d}");
        }
    }
}

#[test]
fn rule_3_the_json_has_only_the_name_of_the_remote() {
    let t = tree(&PARTS);
    t.repo.git(&[
        "remote",
        "add",
        "origin",
        "https://user:token@example.com/acme/widgets.git",
    ]);
    let (code, out, err) = t.repo.run(&["adopt", "--system", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("system 'widgets'"), "{out}");
    assert!(!(out + &err).contains("token"));
}

#[test]
fn rule_3_only_the_remote_origin_counts() {
    let t = tree(&PARTS);
    t.repo.git(&[
        "remote",
        "add",
        "upstream",
        "git@example.com:acme/widgets.git",
    ]);
    assert!(has(&t.draft(), "    shop = system 'shop' {"));
}

#[test]
fn rule_3_a_worktree_gets_the_name_of_the_main_checkout() {
    let t = tree(&PARTS);
    let main = t.draft();
    let wt = t._outer.dir.join("feature-wt");
    t.repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "feature",
        wt.to_str().unwrap(),
    ]);
    let w = Repo { dir: wt };
    let (code, out, err) = w.run(&["adopt", "--system"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(has(&out, "    shop = system 'shop' {"), "{out}");
    assert_eq!(out, main);
    // With a remote, the remote wins in the worktree too.
    t.repo.git(&[
        "remote",
        "add",
        "origin",
        "git@example.com:acme/widgets.git",
    ]);
    let (code, out, err) = w.run(&["adopt", "--system"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(has(&out, "    widgets = system 'widgets' {"), "{out}");
}

#[test]
fn rule_3_a_git_folder_that_is_not_named_dot_git_gives_the_folder_of_the_root() {
    let outer = Repo::empty();
    let dir = outer.dir.join("checkout");
    std::fs::create_dir_all(&dir).unwrap();
    let store = outer.dir.join("store");
    git(
        &dir,
        &[
            "init",
            "-q",
            "-b",
            "main",
            "--separate-git-dir",
            store.to_str().unwrap(),
        ],
    );
    let repo = Repo { dir };
    repo.write("spec-dna.toml", &config_text(""));
    repo.commit("base");
    let (code, out, err) = repo.run(&["adopt", "--system"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(has(&out, "    checkout = system 'checkout'"), "{out}");
}

#[test]
fn rule_5_a_plain_tree_gives_the_text_of_0_12_1() {
    let compose = "\
services:
    web:
        build: ./frontend
        depends_on: [api]
    api:
        build:
            context: ./backend
    db:
        image: postgres:16
    cache:
        image: redis:7
";
    let files = [
        (COMPOSE, compose),
        ("frontend/index.html", "x\n"),
        ("backend/main.py", "x\n"),
    ];
    let t = tree(&files);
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
        backend = container 'backend' {
            metadata {
                paths 'backend/**'
            }
        }
        frontend = container 'frontend' {
            metadata {
                paths 'frontend/**'
            }
        }
        // image: redis:7
        cache = container 'cache'
        // image: postgres:16
        db = container 'db'
    }

    // Relations that the command found. Remove the `//` of a line that is true:
    // shop.frontend -> shop.backend 'depends_on in docker-compose.yml'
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
    assert_eq!(t.draft(), want);
    let before = snapshot(&t.repo.dir);
    let (code, out, _) = t.repo.run(&["adopt", "--system", "--write"]);
    assert_eq!(code, 0);
    assert_eq!(out, want);
    assert_eq!(t.repo.read("docs/system/model.c4"), want);
    let mut after = snapshot(&t.repo.dir);
    after.remove("docs/system/model.c4");
    assert_eq!(before, after);
}

/// A compose file with an anchor, a merge key, a block of `context` in an anchor and a root
/// service, for the real LikeC4.
#[test]
fn rule_8_the_real_likec4_reads_the_draft_of_anchors_a_merge_key_and_a_root_service() {
    let Some(real) = std::env::var_os("SPEC_DNA_TEST_LIKEC4") else {
        eprintln!("skipped: SPEC_DNA_TEST_LIKEC4 names no LikeC4 executable");
        return;
    };
    let compose = "\
x-web: &web
    build:
        context: ./web
    depends_on:
        - db
services:
    web:
        <<: *web
    admin:
        <<: *web
        build: ./admin
    gateway:
        build: .
        depends_on: [web]
    db:
        image: postgres:16
";
    let files = [
        (COMPOSE, compose),
        ("web/index.html", "x\n"),
        ("admin/index.html", "x\n"),
    ];
    let relations = real_check(real.to_str().unwrap(), "anchors", "shop", &files);
    assert_eq!(relations, 3);
}

// The round of the checks of change 3: the work bound, the secrets in a URL, the fetch URL,
// a long list and the names of anchors.

/// The time of `adopt --system` on the tree, and its output.
fn timed(t: &Tree) -> (std::time::Duration, String) {
    let start = std::time::Instant::now();
    let (code, out, err) = t.repo.run(&["adopt", "--system"]);
    assert_eq!(code, 0, "{err}");
    (start.elapsed(), out)
}

/// A compose file with the anchor `a` (an image) and 3 anchors and a service that each merge
/// a list of `k` aliases of the anchor before.
fn wide_compose(k: usize) -> String {
    let list = |prev: &str| vec![format!("*{prev}"); k].join(", ");
    format!(
        "x-a: &a\n    image: busybox\nx-b: &b\n    <<: [{}]\nx-c: &c\n    <<: [{}]\nx-d: &d\n    <<: [{}]\nservices:\n    web:\n        <<: [{}]\n",
        list("a"),
        list("b"),
        list("c"),
        list("d")
    )
}

#[test]
fn rule_1_the_work_for_1_service_is_bounded() {
    // 150 aliases at each of 4 levels: the service gives nothing, and the run is fast.
    let t = tree(&[(COMPOSE, &wide_compose(150))]);
    let (time, out) = timed(&t);
    assert!(ids(&out).is_empty(), "{out}");
    assert!(time.as_secs_f64() < 1.0, "{time:?}");
    // A small file of the same shape gives the service.
    let t = tree(&[(COMPOSE, &wide_compose(3))]);
    assert_eq!(ids(&timed(&t).1), ["web"]);
}

/// A compose file with the anchor `a` of `lines` lines, and `services` services that each
/// merge a list of `aliases` aliases of it.
fn anchor_compose(lines: usize, aliases: usize, services: usize) -> String {
    let filler: String = (1..lines).map(|n| format!("    k{n}: v\n")).collect();
    let list = vec!["*a"; aliases].join(", ");
    let each = format!("    s{{}}:\n        <<: [{list}]\n");
    let all: String = (0..services)
        .map(|n| each.replace("{}", &n.to_string()))
        .collect();
    format!("x-a: &a\n    image: busybox\n{filler}services:\n{all}")
}

#[test]
fn rule_1_a_service_that_reads_10000_lines_gives_a_container_and_1_line_more_gives_nothing() {
    // The count is the lines of the anchor times the aliases, so each pair proves the edge.
    for (lines, aliases, want) in [
        (1, 10_000, 1),
        (1, 10_001, 0),
        (10, 1000, 1),
        (10, 1001, 0),
        (100, 100, 1),
        (100, 101, 0),
        (2500, 4, 1),
        (2501, 4, 0),
    ] {
        let t = tree(&[(COMPOSE, &anchor_compose(lines, aliases, 1))]);
        assert_eq!(
            ids(&timed(&t).1).len(),
            want,
            "{lines} lines, {aliases} aliases"
        );
    }
}

#[test]
fn rule_1_a_large_anchor_that_many_services_merge_many_times_is_fast() {
    // Each service needs more than 10000 lines, so it gives nothing, and the reader stops at
    // the budget. The service `ok` has its own build and is the only container.
    for (lines, aliases, services) in [(1000, 900, 100), (3000, 900, 300), (60_000, 1000, 100)] {
        let compose = format!(
            "{}    ok:\n        build: ./ok\n",
            anchor_compose(lines, aliases, services)
        );
        let t = tree(&[(COMPOSE, &compose), ("ok/x", "x\n")]);
        let (time, out) = timed(&t);
        assert_eq!(ids(&out), ["ok"], "{lines} lines: {out}");
        assert!(time.as_secs_f64() < 2.0, "{lines} lines: {time:?}");
    }
}

#[test]
fn rule_1_an_anchor_that_a_service_merges_again_through_a_chain_counts_each_read() {
    // `b` merges `a` (50 lines) 100 times: a read of `b` costs 1 + 5000 lines. A service that
    // merges `b` 2 times reads 10002 lines and gives nothing. With 1 time it gives a container.
    let filler: String = (1..50).map(|n| format!("    k{n}: v\n")).collect();
    let inner = vec!["*a"; 100].join(", ");
    for (times, want) in [(1, 1), (2, 0)] {
        let outer = vec!["*b"; times].join(", ");
        let compose = format!(
            "x-a: &a\n    image: busybox\n{filler}x-b: &b\n    <<: [{inner}]\nservices:\n    web:\n        <<: [{outer}]\n"
        );
        let t = tree(&[(COMPOSE, &compose)]);
        assert_eq!(ids(&timed(&t).1).len(), want, "{times}");
    }
}

#[test]
fn rule_1_a_list_of_100000_items_is_read_in_linear_time() {
    // The bound is wide, for the slow build of the tests: a read that is quadratic takes
    // minutes.
    let items: String = (0..100_000)
        .map(|n| format!("            - a{n}\n"))
        .collect();
    let compose = format!(
        "services:\n    web:\n        build: ./web\n        depends_on:\n{items}    db:\n        image: pg\n"
    );
    let t = tree(&[(COMPOSE, &compose), ("web/x", "x\n")]);
    let (time, out) = timed(&t);
    assert_eq!(ids(&out), ["web", "db"], "{out}");
    assert!(time.as_secs_f64() < 3.0, "{time:?}");
    // The same with the list at the indent of its key, and with many anchors.
    let items: String = (0..100_000).map(|n| format!("        - a{n}\n")).collect();
    let anchors: String = (0..20_000)
        .map(|n| format!("x-{n}: &n{n}\n    image: i\n"))
        .collect();
    let compose = format!(
        "{anchors}services:\n    web:\n        build: ./web\n        depends_on:\n{items}    db:\n        <<: *n19999\n"
    );
    let t = tree(&[(COMPOSE, &compose), ("web/x", "x\n")]);
    let (time, out) = timed(&t);
    assert_eq!(ids(&out), ["web", "db"], "{out}");
    assert!(time.as_secs_f64() < 3.0, "{time:?}");
}

#[test]
fn rule_1_a_name_of_an_anchor_is_any_text_up_to_a_space_a_comma_or_a_bracket() {
    let compose = "\
x-base: &base.v1
    build: ./web
x-ü: &ü:2
    image: redis:7
x-at: &a@b/c
    depends_on: [db]
services:
    web:
        <<: [*base.v1, *a@b/c]
    cache:
        <<: *ü:2
    db:
        image: pg
";
    let d = compose_draft(compose, &[("web/x", "x\n")]);
    assert_eq!(ids(&d), ["web", "cache", "db"], "{d}");
    assert_eq!(relations(&d), ["web -> shop.db"], "{d}");
}

/// The text of every output of a run that holds a secret: the draft, the JSON, the file.
fn outputs_of(t: &Tree) -> String {
    let (_, json, err) = t.repo.run(&["adopt", "--system", "--json"]);
    let (_, text, err2) = t.repo.run(&["adopt", "--system", "--write"]);
    format!(
        "{json}{err}{text}{err2}{}",
        t.repo.read("docs/system/model.c4")
    )
}

#[test]
fn rule_3_a_query_a_fragment_or_a_form_with_no_path_never_gives_a_secret() {
    for (url, want) in [
        ("https://host/o/widgets.git?private_token=S3CRET", "widgets"),
        ("https://host/o/n.git#S3CRET", "n"),
        ("https://host/o/n?a=b/S3CRET", "n"),
        ("user:S3CRET@host", "shop"),
        ("//user:S3CRET@host", "shop"),
        ("https:user:S3CRET@host", "shop"),
        ("https://user:to/S3CRET@host", "shop"),
        ("user:S3CRET@host:n", "shop"),
        ("ext::ssh -i /k S3CRET@h", "shop"),
        ("https://host/o/N%20S3CRET", "shop"),
        ("https://host/o/S3CRET%2Fn.git", "shop"),
        ("https://host/o/a b", "shop"),
    ] {
        let t = tree(&PARTS);
        t.repo.git(&["remote", "add", "origin", url]);
        let all = outputs_of(&t);
        assert!(
            !all.contains("S3CRET") && !all.to_lowercase().contains("s3cret"),
            "{url}: {all}"
        );
        assert!(all.contains(&format!("system '{want}'")), "{url}: {all}");
    }
}

#[test]
fn rule_3_a_plain_url_still_gives_its_name() {
    for url in [
        "https://user:S3CRET@host/o/n.git",
        "git@host:o/n.git",
        "ssh://host/n",
        "https://host/o/n/",
        "https://host/o/n.git/",
        "host:n",
    ] {
        let t = tree(&PARTS);
        t.repo.git(&["remote", "add", "origin", url]);
        let all = outputs_of(&t);
        assert!(!all.contains("S3CRET"), "{url}: {all}");
        assert!(all.contains("system 'n'"), "{url}: {all}");
    }
}

#[test]
fn rule_3_the_first_url_of_the_remote_origin_gives_the_name() {
    let t = tree(&PARTS);
    t.repo.git(&[
        "remote",
        "add",
        "origin",
        "git@example.com:acme/fetch-repo.git",
    ]);
    t.repo.git(&[
        "remote",
        "set-url",
        "--add",
        "origin",
        "git@example.com:acme/push-repo.git",
    ]);
    let d = t.draft();
    assert!(has(&d, "    fetch_repo = system 'fetch-repo' {"), "{d}");
    assert!(!d.contains("push"), "{d}");
}
