//! Integration tests of the layer graph and the areas in `spec-dna init`
//! (questions 2 and 3), and of the layout of a new project: one mixed root
//! with no `default-type`. The helpers are small copies of the ones in
//! tests/layer_cmd.rs. The neutral domains are irrigation and library.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const BIN: &str = env!("CARGO_BIN_EXE_spec-dna");
static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Repo {
    dir: PathBuf,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.org",
        ])
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

impl Repo {
    fn empty() -> Repo {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("spec-dna-graph-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        Repo { dir }
    }

    fn write(&self, path: &str, text: &str) {
        let p = self.dir.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.dir.join(path)).unwrap()
    }

    fn exists(&self, path: &str) -> bool {
        self.dir.join(path).exists()
    }

    fn commit(&self, msg: &str) {
        git(&self.dir, &["add", "-A"]);
        git(&self.dir, &["commit", "-q", "--allow-empty", "-m", msg]);
    }

    fn run(&self, args: &[&str]) -> (i32, String, String) {
        let out = Command::new(BIN)
            .args(args)
            .current_dir(&self.dir)
            .output()
            .expect("binary runs");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    /// Runs `init` with an answers file. The harness is off unless the
    /// answers say otherwise, so that the output is short.
    fn init_with(&self, answers: &str, args: &[&str]) -> (i32, String, String) {
        let file = PathBuf::from(format!("{}-answers.toml", self.dir.display()));
        let text = if answers.contains("harness") {
            answers.to_string()
        } else {
            format!("harness = \"none\"\n{answers}")
        };
        fs::write(&file, text).unwrap();
        let mut a = vec!["init", "--answers", file.to_str().unwrap()];
        a.extend_from_slice(args);
        let out = self.run(&a);
        let _ = fs::remove_file(&file);
        out
    }

    /// The names of the layers in `spec-dna.toml`, in file order.
    fn layers(&self) -> Vec<String> {
        self.read("spec-dna.toml")
            .lines()
            .filter_map(|l| l.strip_prefix("[layers.")?.strip_suffix(']'))
            .map(str::to_string)
            .collect()
    }
}

/// The text of `spec-dna.toml` before its first table, for the top keys.
fn top_keys(cfg: &str) -> &str {
    cfg.split("\n[").next().unwrap()
}

const SMALL: [&str; 7] = [
    "foundation",
    "pending",
    "rules",
    "requirements",
    "decisions",
    "intent",
    "incidents",
];

/// The default graph of `init` in `standard` and `strict`: the layer
/// `summaries` comes last (design 0.8.0, D50). Slice S8a changed this list
/// on purpose: it had 10 layers before.
const DEFAULT: [&str; 11] = [
    "foundation",
    "rules",
    "requirements",
    "interfaces",
    "decisions",
    "procedures",
    "research",
    "intent",
    "incidents",
    "pending",
    "summaries",
];

/// The default graph of `init` in `lite`: the roll-up is off there, so the
/// graph has no layer `summaries`.
const DEFAULT_LITE: [&str; 10] = [
    "foundation",
    "rules",
    "requirements",
    "interfaces",
    "decisions",
    "procedures",
    "research",
    "intent",
    "incidents",
    "pending",
];

/// `n` plain documents in a folder that detection reads as a root of
/// requirements.
fn specs(r: &Repo, folder: &str, n: usize) {
    for i in 0..n {
        r.write(
            &format!("docs/specs/{folder}zone-{i:02}.md"),
            &format!("# Zone {i}\n\n## Requirements\n\n- **open-{i}**: The controller SHALL open valve {i}.\n"),
        );
    }
}

#[test]
fn a_new_project_gets_the_small_graph_and_a_root_without_a_default_type() {
    let r = Repo::empty();
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.layers(), SMALL);
    let cfg = r.read("spec-dna.toml");
    assert!(
        cfg.ends_with("[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"),
        "{cfg}"
    );
    assert!(!cfg.contains("default-type"), "{cfg}");
    assert!(!cfg.contains("status ="), "{cfg}");
    assert!(!cfg.contains("areas"), "{cfg}");
    assert!(
        top_keys(&cfg).contains(&format!("spec-dna = \"{}\"", env!("CARGO_PKG_VERSION"))),
        "{cfg}"
    );
    // `check` exits 0 on the result, and the adapters stay small.
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    let bytes = prefix_bytes(&r.run(&["init"]).1);
    // The line has 400 bytes or fewer (D6), and the skill description has 111.
    assert!(bytes <= 401 + 140, "{bytes} bytes");
    // The preview names the questions with the numbers of the design.
    let (_, out, _) = r.run(&["init", "--reconfigure", "--dry-run", "--non-interactive"]);
    for n in 1..=14 {
        assert!(out.contains(&format!("\n  {n}. ")), "question {n}:\n{out}");
    }
}

/// The bytes that the adapters add to the prefix of each request, from the
/// output of `init`.
fn prefix_bytes(out: &str) -> usize {
    out.lines()
        .find_map(|l| l.strip_prefix("per-request prefix: "))
        .and_then(|l| l.split(' ').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("no prefix line:\n{out}"))
}

#[test]
fn the_number_of_documents_chooses_small_or_default() {
    let r = Repo::empty();
    specs(&r, "", 29);
    r.commit("docs");
    let (code, out, err) = r.run(&["init", "--non-interactive", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("2. layer graph: small (default)"), "{out}");
    let r = Repo::empty();
    specs(&r, "", 30);
    r.commit("docs");
    // The answer wins over the size.
    let (code, out, err) = r.init_with("graph = \"small\"\n", &["--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("2. layer graph: small (changed from default)"),
        "{out}"
    );
    let (code, out, err) = r.init_with("graph = \"huge\"\n", &[]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("use small, default or custom"), "{err}");
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.layers(), DEFAULT);
}

#[test]
fn the_default_graph_is_written_in_the_order_of_the_design() {
    let r = Repo::empty();
    let (code, out, err) = r.init_with("graph = \"default\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.layers(), DEFAULT);
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    // The default graph has a layer for each type, so each type is a type of
    // the project, and `new` writes a procedure into its folder.
    let (code, out, err) = r.run(&["new", "procedure", "flush-lines"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.starts_with("wrote docs/procedures/flush-lines.md"),
        "{out}"
    );
    let (code, out, _) = r.run(&["layer", "list"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("procedures"), "{out}");
}

#[test]
fn init_writes_the_layer_summaries_in_standard_and_strict_and_not_in_lite() {
    for profile in ["standard", "strict"] {
        let r = Repo::empty();
        specs(&r, "", 30);
        r.commit("docs");
        let (code, out, err) = r.init_with(&format!("profile = \"{profile}\"\n"), &[]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        assert_eq!(r.layers(), DEFAULT, "{profile}");
        let cfg = r.read("spec-dna.toml");
        assert!(
            cfg.contains("[layers.summaries]\ntypes = [\"summary\"]\n"),
            "{profile}: {cfg}"
        );
    }
    // `lite` has the roll-up off, so the graph has no such layer.
    let r = Repo::empty();
    specs(&r, "", 30);
    r.commit("docs");
    let (code, out, err) = r.init_with("profile = \"lite\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.layers(), DEFAULT_LITE);
    assert!(!r.read("spec-dna.toml").contains("summaries"));
    // A project of fewer than 30 documents gets the small graph in each
    // profile, with no such layer.
    for profile in ["lite", "standard", "strict"] {
        let r = Repo::empty();
        specs(&r, "", 3);
        r.commit("docs");
        let (code, out, err) = r.init_with(&format!("profile = \"{profile}\"\n"), &[]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        assert_eq!(r.layers(), SMALL, "{profile}");
    }
}

#[test]
fn custom_keeps_the_layers_of_the_current_file() {
    let r = Repo::empty();
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    // A layer of the project, with its own folder and a limit.
    let (code, out, err) = r.run(&[
        "layer",
        "add",
        "pumps",
        "--types",
        "interface",
        "--dir",
        "hardware",
        "--max-docs",
        "12",
        "--moved-from",
        "intent",
    ]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("layers");
    let before = r.layers();
    assert_eq!(before.len(), 8);
    // `--reconfigure` offers `custom`, and it keeps the layers in their order.
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.layers(), before);
    let cfg = r.read("spec-dna.toml");
    assert!(
        cfg.contains(
            "[layers.pumps]\ntypes = [\"interface\"]\ndir = \"hardware\"\nmax-docs = 12\n"
        ),
        "{cfg}"
    );
    assert!(
        cfg.contains("moves-to = [\"rules\", \"requirements\", \"decisions\", \"pumps\"]"),
        "{cfg}"
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    // The preview says that the answer is the default.
    let (_, out, _) = r.run(&["init", "--reconfigure", "--dry-run", "--non-interactive"]);
    assert!(out.contains("2. layer graph: custom (default)"), "{out}");
    // Another answer replaces the layers.
    let (code, out, err) = r.init_with("graph = \"default\"\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    // The file keeps its order of the tables (ADR 0061): the layers are the same.
    let (mut got, mut want) = (r.layers(), DEFAULT.to_vec());
    got.sort();
    want.sort();
    assert_eq!(got, want);
    // A new project has no layers to keep.
    let r = Repo::empty();
    let (code, out, err) = r.init_with("graph = \"custom\"\n", &[]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        err.contains("keeps the layers of the current spec-dna.toml"),
        "{err}"
    );
    assert!(!r.exists("spec-dna.toml"));
}

#[test]
fn a_file_with_no_layers_table_stays_without_it_on_reconfigure() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        &format!(
            "spec-dna = \"{}\"\ntypes = [\"requirements\", \"decision\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"requirements\"\nstatus = \"draft\"\n",
            env!("CARGO_PKG_VERSION")
        ),
    );
    let (code, out, err) = r.init_with("", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert!(!cfg.contains("[layers"), "{cfg}");
    // The key `types` stays, and it narrows the types of the skill.
    assert!(
        top_keys(&cfg).contains("types = [\"requirements\", \"decision\"]"),
        "{cfg}"
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn the_old_types_answer_names_graph() {
    let r = Repo::empty();
    let (code, out, err) = r.init_with("types = [\"requirements\", \"decision\"]\n", &[]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("`types`") && err.contains("`graph`"), "{err}");
    assert!(!r.exists("spec-dna.toml"));
}

#[test]
fn a_root_of_a_type_without_a_layer_gets_the_layer() {
    let r = Repo::empty();
    for i in 0..3 {
        r.write(
            &format!("docs/runbooks/flush-{i}.md"),
            "# Flush\n\n## Steps\n\n1. Open the valve.\n",
        );
    }
    for i in 0..3 {
        r.write(&format!("rfcs/0{i}-drip.md"), "# Drip\n\nA proposal.\n");
    }
    r.write("docs/product-notes.md", "# Notes\n");
    r.commit("docs");
    let (code, out, err) = r.run(&["init", "--non-interactive", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    // The small graph has no layer for `procedure` and `research`: `init`
    // adds them, and keeps both roots. One note names the layers.
    assert!(
        out.contains("note: the small graph has no layer for the type of a root, so `init` adds `[layers.procedures]` with `types = [\"procedure\"]` (for the roots `docs`, `docs/runbooks`), `[layers.research]` with `types = [\"research\"]` (for the root `rfcs`)"),
        "{out}"
    );
    assert!(!out.contains("is not written"), "{out}");
    assert!(
        out.contains("path = \"docs/runbooks\"\ntype = \"procedure\""),
        "{out}"
    );
    assert!(
        out.contains("[layers.procedures]\ntypes = [\"procedure\"]\n"),
        "{out}"
    );
    // The note about proposals comes also in the small graph.
    assert!(
        out.contains("To start an open proposal, run `spec-dna new intent <slug>`"),
        "{out}"
    );
    // The default graph keeps them. A flat folder of proposals is a
    // `research` root, and the note says how to start an open proposal.
    let (code, out, err) = r.init_with("graph = \"default\"\n", &["--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("path = \"docs/runbooks\"\ntype = \"procedure\""),
        "{out}"
    );
    assert!(
        out.contains("path = \"rfcs\"\ntype = \"research\""),
        "{out}"
    );
    assert!(
        out.contains("note: a folder of proposals or changes is a `research` root")
            && out.contains("To start an open proposal, run `spec-dna new intent <slug>`"),
        "{out}"
    );
    // Written, the default graph passes `check`.
    let (code, out, err) = r.init_with("graph = \"default\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("adopt");
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    // `--json` has the notes, and no root has a default type that is not there.
    let (code, out, _) = r.run(&[
        "init",
        "--reconfigure",
        "--dry-run",
        "--non-interactive",
        "--json",
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("\"notes\":["), "{out}");
}

#[test]
fn the_answers_can_leave_no_root_and_init_writes_the_root_of_a_new_project() {
    let r = Repo::empty();
    r.write(
        ".claude/agents/mine.md",
        "---\nname: mine\ndescription: mine\n---\n\nMine.\n",
    );
    r.commit("agent");
    // The agent folder is a root of procedures. The answers drop it, so no
    // detected root is left.
    let (code, out, err) = r.init_with("drop = [\".claude/agents\"]\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains(
            "no detected root fits the small graph: `init` writes the root `docs` of a new project"
        ),
        "{out}"
    );
    let cfg = r.read("spec-dna.toml");
    assert!(
        cfg.ends_with("[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"),
        "{cfg}"
    );
}

/// A repository of plain Markdown with no front matter: a note folder and a
/// decision. A synthetic project.
fn plain_repo() -> Repo {
    let r = Repo::empty();
    r.write("README.md", "# Valves\n");
    for i in 1..=3 {
        r.write(
            &format!("docs/notes/n{i}.md"),
            &format!("# Note {i}\n\nSome text.\n"),
        );
    }
    r.write(
        "docs/decisions/0001-postgres.md",
        "# Use Postgres\n\nWe use it.\n",
    );
    r.commit("docs");
    r
}

#[test]
fn init_leaves_no_sd303_for_the_documents_of_a_root_that_it_wrote() {
    let r = plain_repo();
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("note: the small graph has no layer for the type of a root, so `init` adds `[layers.procedures]`"),
        "{out}"
    );
    let layers = r.layers();
    assert!(
        layers.ends_with(&["procedures".to_string(), "research".to_string()]),
        "{layers:?}"
    );
    let cfg = r.read("spec-dna.toml");
    assert!(
        cfg.contains("[layers.research]\ntypes = [\"research\"]\n"),
        "{cfg}"
    );
    // The root keeps its place and its default type.
    assert!(
        cfg.contains("path = \"docs/notes\"\ntype = \"research\""),
        "{cfg}"
    );
    assert!(cfg.contains("default-type = \"procedure\""), "{cfg}");
    r.commit("init");
    // Only the decision has errors: SD304 and SD305 (no status, no section).
    // They are not about the type.
    let (_, out, err) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD303"), "{out}{err}");
    assert!(out.contains("0001-postgres.md:1: error SD304"), "{out}");
}

#[test]
fn init_adds_the_layer_for_a_repository_with_one_single_type_folder() {
    let r = Repo::empty();
    for i in 1..=3 {
        r.write(
            &format!("docs/notes/n{i}.md"),
            &format!("# Note {i}\n\nSome text.\n"),
        );
    }
    r.commit("docs");
    let (code, out, err) = r.init_with("", &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains(
            "`[layers.research]` with `types = [\"research\"]` (for the root `docs/notes`)"
        ),
        "{out}"
    );
    assert!(r.layers().contains(&"research".to_string()), "{out}");
    r.commit("init");
    let (code, out, err) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD303"), "{out}{err}");
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_second_init_and_reconfigure_add_no_layer_twice() {
    let r = plain_repo();
    let (code, out, err) = r.init_with("", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let first = r.layers();
    let count = |cfg: &str| cfg.matches("[layers.research]").count();
    assert_eq!(count(&r.read("spec-dna.toml")), 1);
    r.commit("init");
    for args in [
        vec!["init", "--non-interactive"],
        vec!["init", "--reconfigure", "--non-interactive"],
    ] {
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        assert_eq!(r.layers(), first, "{args:?}");
        assert_eq!(count(&r.read("spec-dna.toml")), 1, "{args:?}");
        assert!(!out.contains("so `init` adds"), "{args:?}: {out}");
    }
    // The answer `small` again gives the same layers: the added layers
    // come from the roots, they are not stacked on the current file.
    let (code, out, err) = r.init_with("graph = \"small\"\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.layers(), first);
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD303"), "{out}");
}

#[test]
fn a_types_list_grows_with_the_added_layers_and_the_interface_layer_is_high_risk() {
    // A folder of contracts gives the type `interface`. The default graph
    // names its layer `interfaces`, and the default of `high-risk-layers`
    // has that name: the added layer is a high-risk layer, as in `default`.
    let r = Repo::empty();
    for i in 1..=3 {
        r.write(
            &format!("docs/contracts/c{i}.md"),
            &format!("# Call {i}\n\nThe call.\n"),
        );
    }
    r.commit("docs");
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert!(
        cfg.contains("high-risk-layers = [\"interfaces\", \"rules\"]"),
        "{cfg}"
    );
    assert!(r.layers().contains(&"interfaces".to_string()));
    // A file with a `types` list gets the new types, as `layer add` does.
    let cfg = cfg.replacen(
        "profile = \"standard\"",
        "profile = \"standard\"\ntypes = [\"rule\", \"decision\"]",
        1,
    );
    r.write("spec-dna.toml", &cfg);
    r.commit("init");
    let (code, out, _) = r.init_with("graph = \"small\"\n", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("`init` also adds `interface` to the list `types`"),
        "{out}"
    );
    assert!(
        r.read("spec-dna.toml")
            .contains("types = [\"rule\", \"decision\", \"interface\"]"),
        "{}",
        r.read("spec-dna.toml")
    );
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD303"), "{out}");
}

/// The commands of the note for a tree that is past `init`: the parts in
/// backticks that start with `spec-dna layer add` or `printf`.
fn note_commands(out: &str) -> Vec<String> {
    let line = out
        .lines()
        .find(|l| l.starts_with("note: a mixed root of spec-dna.toml"))
        .unwrap_or_else(|| panic!("no note: {out}"));
    line.split('`')
        .skip(1)
        .step_by(2)
        .filter(|p| p.starts_with("spec-dna layer add ") || p.starts_with("printf "))
        .map(str::to_string)
        .collect()
}

impl Repo {
    /// Runs one command of the note as a user copies it: in a shell, in the
    /// directory of the repository.
    fn shell(&self, cmd: &str) {
        let bin_dir = Path::new(BIN).parent().unwrap();
        let path = format!(
            "{}:{}",
            bin_dir.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = Command::new("sh")
            .arg("-c")
            .arg(cmd)
            .env("PATH", path)
            .current_dir(&self.dir)
            .output()
            .expect("sh runs");
        assert!(
            out.status.success(),
            "{cmd}: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn a_tree_past_init_gets_the_commands_that_fix_sd303() {
    // The file that 0.10.0 candidates wrote: a mixed root with no
    // `default-type`, and no root or layer for the folder of notes.
    let r = plain_repo();
    let (code, out, err) = r.init_with("[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("init");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(out.contains("SD303"), "the repro has SD303: {out}");
    let layer = "spec-dna layer add research --types research --context on-request --moves-to decisions,requirements --linked-from decisions,requirements";
    let roots =
        "printf '\\n[[roots]]\\npath = \"docs/notes\"\\ntype = \"research\"\\n' >> spec-dna.toml";
    // `init` with a current file, a dry run of it, and `--reconfigure` all
    // give the 2 commands. The layer takes the name of the default graph.
    for args in [
        vec!["init", "--non-interactive"],
        vec!["init", "--non-interactive", "--dry-run"],
        vec!["init", "--reconfigure", "--non-interactive", "--dry-run"],
    ] {
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        assert_eq!(note_commands(&out), [layer, roots], "{args:?}: {out}");
    }
    // The commands are copy-paste lines: they fix SD303, and the layer is the
    // table that `layer add` writes.
    r.shell(layer);
    r.shell(roots);
    assert!(
        r.read("spec-dna.toml")
            .contains("[layers.research]\ntypes = [\"research\"]\nmoves-to"),
        "{}",
        r.read("spec-dna.toml")
    );
    r.commit("layer");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD303"), "{out}");
    // With the layer and the root in the file, the note is gone.
    let (_, out, _) = r.run(&["init", "--non-interactive"]);
    assert!(!out.contains("layer add research"), "{out}");
    assert!(!out.contains("a mixed root of spec-dna.toml"), "{out}");
}

#[test]
fn the_commands_of_the_note_cover_each_folder_of_a_type_and_leave_no_sd303_or_sd304() {
    // 2 folders of one type under a mixed root with no `default-type`: a
    // layer has one `dir`, so the note gives one root for each folder.
    let r = Repo::empty();
    r.write("README.md", "# Valves\n");
    for folder in ["runbooks", "playbooks"] {
        for i in 1..=3 {
            r.write(
                &format!("docs/{folder}/{folder}-{i}.md"),
                &format!("# Procedure {i}\n\nOpen the valve.\n"),
            );
        }
    }
    r.commit("docs");
    let (code, out, err) = r.init_with(
        "harness = \"lean\"\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n",
        &[],
    );
    assert_eq!(code, 0, "{out}{err}");
    r.commit("init");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert_eq!(out.matches("SD303 type-invalid").count(), 6, "{out}");
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let cmds = note_commands(&out);
    assert_eq!(cmds.len(), 2, "{out}");
    assert!(
        cmds[1].contains("docs/runbooks") && cmds[1].contains("docs/playbooks"),
        "each folder has a root: {}",
        cmds[1]
    );
    for c in &cmds {
        r.shell(c);
    }
    // A new root changes the hook of the harness: `init` writes it.
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("fix");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD303 type-invalid"), "{out}");
    assert!(!out.contains("SD304 status-invalid"), "{out}");
    assert!(out.contains("0 errors"), "{out}");
    // The next run has nothing to say.
    let (_, out, _) = r.run(&["init", "--non-interactive"]);
    assert!(!out.contains("a mixed root of spec-dna.toml"), "{out}");
}

#[test]
fn a_type_with_a_layer_gets_no_note() {
    // The default graph has the layer `procedures`, and the documents name
    // their type: `check --all` is clean, so the note must stay away.
    let r = Repo::empty();
    r.write("README.md", "# Valves\n");
    for i in 1..=3 {
        r.write(
            &format!("docs/runbooks/step-{i}.md"),
            &format!("---\ntype: procedure\nstatus: active\n---\n# Step {i}\n\nOpen the valve.\n"),
        );
    }
    r.commit("docs");
    let (code, out, err) = r.init_with(
        "graph = \"default\"\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n",
        &[],
    );
    assert_eq!(code, 0, "{out}{err}");
    r.commit("init");
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD303 type-invalid"), "{out}");
    for args in [
        vec!["init", "--non-interactive"],
        vec!["init", "--reconfigure", "--non-interactive", "--dry-run"],
    ] {
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        assert!(!out.contains("a mixed root of spec-dna.toml"), "{out}");
    }
}

#[test]
fn the_note_counts_the_folders_of_the_other_types() {
    // A folder of a second type: the note gives the commands of the first
    // type and says how many folders are left. The next run gives the rest.
    let r = Repo::empty();
    r.write("README.md", "# Valves\n");
    for folder in ["runbooks", "playbooks", "notes"] {
        for i in 1..=3 {
            r.write(
                &format!("docs/{folder}/{folder}-{i}.md"),
                &format!("# Item {i}\n\nSome text.\n"),
            );
        }
    }
    r.commit("docs");
    let (code, out, err) = r.init_with("[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("init");
    for round in 0..2 {
        let (code, out, err) = r.run(&["init", "--non-interactive"]);
        assert_eq!(code, 0, "{out}{err}");
        let cmds = note_commands(&out);
        assert_eq!(cmds.len(), 2, "round {round}: {out}");
        // `notes` (research) comes first; the 2 folders of procedures are left.
        assert_eq!(
            out.contains("2 more folder(s) of other types need the same"),
            round == 0,
            "round {round}: {out}"
        );
        for c in &cmds {
            r.shell(c);
        }
        r.commit("fix");
    }
    let (_, out, _) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD303 type-invalid"), "{out}");
    assert!(!out.contains("SD304 status-invalid"), "{out}");
}

#[test]
fn an_added_layer_is_the_table_that_layer_add_writes() {
    let r = plain_repo();
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    let table = |c: &str, name: &str| -> String {
        let head = format!("[layers.{name}]\n");
        let at = c.find(&head).unwrap();
        c[at..].split("\n\n").next().unwrap().trim_end().to_string()
    };
    let added = table(&cfg, "research");
    // The same layer by hand, in a project with the small graph only.
    let r2 = Repo::empty();
    r2.write("docs/product-notes.md", "# Notes\n");
    r2.commit("docs");
    let (code, out, err) = r2.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r2.layers().contains(&"research".to_string()));
    // The default graph gives `research` its context and its edges, so the
    // command names them (they are the options that `init` prints).
    let (code, out, err) = r2.run(&[
        "layer",
        "add",
        "research",
        "--types",
        "research",
        "--context",
        "on-request",
        "--moves-to",
        "decisions,requirements",
        "--linked-from",
        "decisions,requirements",
    ]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(table(&r2.read("spec-dna.toml"), "research"), added);
}

#[test]
fn the_dry_run_shows_the_added_layers_and_writes_nothing() {
    let r = plain_repo();
    let (code, out, err) = r.run(&["init", "--non-interactive", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("note: the small graph has no layer for the type of a root, so `init` adds `[layers.procedures]` with `types = [\"procedure\"]` (for the root `docs`), `[layers.research]` with `types = [\"research\"]` (for the root `docs/notes`). Each layer is the layer of the default graph for its type; edit or remove it in spec-dna.toml"),
        "{out}"
    );
    // 7 layers of the small graph and the 2 new ones.
    assert!(out.contains("-> 9 [layers.*] tables"), "{out}");
    assert!(
        out.contains("[layers.research]\ntypes = [\"research\"]\nmoves-to = [\"decisions\", \"requirements\"]\nlinked-from = [\"decisions\", \"requirements\"]\ncontext = \"on-request\"\n"),
        "{out}"
    );
    assert!(!r.exists("spec-dna.toml"));
    // The default graph has both layers: no note, and no extra table.
    let (code, out, err) = r.init_with("graph = \"default\"\n", &["--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("so `init` adds"), "{out}");
}

/// A project with folders of requirements: the areas.
fn project_with_areas(folders: &[(&str, usize)]) -> Repo {
    let r = Repo::empty();
    for (folder, n) in folders {
        for i in 0..*n {
            r.write(
                &format!("docs/specs/{folder}/note-{i}.md"),
                "# Note\n\n## Requirements\n\n- **open**: The controller SHALL open the valve.\n",
            );
        }
    }
    r.commit("docs");
    r
}

#[test]
fn two_folders_of_specs_are_areas_at_every_graph_size() {
    let r = project_with_areas(&[("valves", 1), ("sensors", 2), ("reports", 1)]);
    for graph in ["small", "default"] {
        let (code, out, err) = r.init_with(&format!("graph = \"{graph}\"\n"), &[]);
        assert_eq!(code, 0, "{graph}: {out}{err}");
        let cfg = r.read("spec-dna.toml");
        assert!(
            top_keys(&cfg).contains("areas = [\"reports\", \"sensors\", \"valves\"]"),
            "{graph}:\n{cfg}"
        );
        // The preview lists the answer.
        let (_, out, _) = r.run(&["init", "--reconfigure", "--dry-run", "--non-interactive"]);
        assert!(
            out.contains("3. areas of requirements: reports, sensors, valves (default)"),
            "{out}"
        );
        let (code, out, _) = r.run(&["check"]);
        assert_eq!(code, 0, "{out}");
        fs::remove_file(r.dir.join("spec-dna.toml")).unwrap();
    }
    // `none` gives one folder, so `areas` is absent. A list of one name is
    // the choice of the user, and it stays.
    for (answer, want) in [
        ("areas = \"none\"\n", None),
        ("areas = []\n", None),
        ("areas = [\"valves\"]\n", Some("areas = [\"valves\"]")),
    ] {
        let (code, out, err) = r.init_with(answer, &[]);
        assert_eq!(code, 0, "{answer}: {out}{err}");
        let cfg = r.read("spec-dna.toml");
        match want {
            Some(w) => assert!(top_keys(&cfg).contains(w), "{answer}:\n{cfg}"),
            None => assert!(!cfg.contains("areas"), "{answer}:\n{cfg}"),
        }
        fs::remove_file(r.dir.join("spec-dna.toml")).unwrap();
    }
    // A bad name is a usage error.
    let (code, out, err) = r.init_with("areas = [\"a/b\"]\n", &[]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("one folder"), "{err}");
    let (code, _, err) = r.init_with("areas = [\"\"]\n", &[]);
    assert_eq!(code, 2, "{err}");
    let (code, _, err) = r.init_with("areas = [\" a\"]\n", &[]);
    assert_eq!(code, 2, "{err}");
    let (code, _, err) = r.init_with("areas = [\"a\", \"a\"]\n", &[]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("listed twice"), "{err}");
}

#[test]
fn one_folder_of_specs_is_no_area() {
    let r = project_with_areas(&[("valves", 3)]);
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!r.read("spec-dna.toml").contains("areas"));
}

#[test]
fn at_most_8_areas_are_proposed_and_the_folders_with_the_most_documents_win() {
    let mut folders: Vec<(String, usize)> = (1..=10).map(|i| (format!("area-{i:02}"), 1)).collect();
    folders[8].1 = 2;
    folders[9].1 = 2;
    let list: Vec<(&str, usize)> = folders.iter().map(|f| (f.0.as_str(), f.1)).collect();
    let r = project_with_areas(&list);
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    let line = top_keys(&cfg)
        .lines()
        .find(|l| l.starts_with("areas = "))
        .unwrap_or_else(|| panic!("{cfg}"));
    assert_eq!(
        line.split('#').next().unwrap().trim(),
        "areas = [\"area-01\", \"area-02\", \"area-03\", \"area-04\", \"area-05\", \"area-06\", \"area-09\", \"area-10\"]"
    );
}

#[test]
fn the_folders_of_the_apps_are_areas_if_the_specs_have_none() {
    let r = Repo::empty();
    r.write("services/billing/package.json", "{}\n");
    r.write("services/orders/package.json", "{}\n");
    r.write("services/orders/src/index.js", "// orders\n");
    r.write("docs/specs/overview.md", "# Overview\n");
    r.commit("apps");
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert!(
        top_keys(&cfg).contains("areas = [\"billing\", \"orders\"]"),
        "{cfg}"
    );
}

#[test]
fn reconfigure_keeps_the_areas_the_groups_and_the_templates() {
    let r = Repo::empty();
    let (code, out, err) = r.init_with("areas = [\"valves\", \"sensors\"]\n", &[]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    r.write(
        "spec-dna.toml",
        &format!(
            "{}\n[groups]\noperations = [\"valves\", \"sensors\"]\n\n[templates]\ndir = \"templates\"\n",
            cfg.trim_end()
        ),
    );
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert!(
        top_keys(&cfg).contains("areas = [\"valves\", \"sensors\"]"),
        "{cfg}"
    );
    assert!(
        cfg.contains("[groups]\noperations = [\"valves\", \"sensors\"]\n"),
        "{cfg}"
    );
    assert!(cfg.contains("[templates]\ndir = \"templates\"\n"), "{cfg}");
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn reconfigure_keeps_a_root_with_no_default_type_and_the_live_sections() {
    let r = Repo::empty();
    r.write(
        "spec-dna.toml",
        &format!(
            "spec-dna = \"{}\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\nlive-sections = {{ decision = [\"Status\"] }}\n\n[[roots]]\npath = \"adr\"\ntype = \"decision\"\nlive-sections = {{ decision = [] }}\n\n[[roots]]\npath = \"log\"\ntype = \"decision\"\nlive-sections = {{ decision = [\"Status\", \"Progress\"] }}\n",
            env!("CARGO_PKG_VERSION")
        ),
    );
    let (code, out, err) = r.init_with("", &["--reconfigure"]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    // The root keeps no `default-type`, and it does not become `research`.
    assert!(
        cfg.contains("[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n"),
        "{cfg}"
    );
    assert!(!cfg.contains("default-type"), "{cfg}");
    // The default `Status` is not written. A choice of the file is.
    assert!(
        !cfg.contains("live-sections = { decision = [\"Status\"] }"),
        "{cfg}"
    );
    assert!(cfg.contains("live-sections = { decision = [] }"), "{cfg}");
    assert!(
        cfg.contains("live-sections = { decision = [\"Status\", \"Progress\"] }"),
        "{cfg}"
    );
}

#[test]
fn a_new_project_follows_the_demo_layout_with_a_layer_added_later() {
    let r = Repo::empty();
    let (code, out, err) = r.init_with("", &[]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("adopt");
    // The place gives the type: the documents have no `type:` line.
    r.write(
        "docs/requirements/loans.md",
        "---\nstatus: draft\n---\n# Loans\n\n## Checkout\n\n- **loan-period**: When a member borrows a book, the library SHALL set the due date 14 days later.\n",
    );
    r.write(
        "docs/interfaces/http.md",
        "---\ntype: interface\nstatus: draft\n---\n# HTTP API\n\nThe rules are in the [loans](../requirements/loans.md) document.\n",
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 1, "{out}");
    // The small graph has no layer for an interface.
    assert!(
        out.contains("docs/interfaces/http.md:1: error SD303 type-invalid: no layer of spec-dna.toml has type `interface`"),
        "{out}"
    );
    // A change of `spec-dna.toml` is a change of its own (SD503): park the
    // documents while the layer is added.
    let parked = PathBuf::from(format!("{}-parked", r.dir.display()));
    fs::rename(r.dir.join("docs"), &parked).unwrap();
    let (code, out, err) = r.run(&[
        "layer",
        "add",
        "interfaces",
        "--types",
        "interface",
        "--moved-from",
        "intent",
    ]);
    assert_eq!(code, 0, "{out}{err}");
    // The skill lists the types of the layers, so `layer add` writes it too
    // (D90): `check` gives no SD502, and `init` has nothing to write.
    assert!(
        out.contains("updated .claude/skills/spec-dna/SKILL.md: it lists the types of the project"),
        "{out}"
    );
    let (code, out, _) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SD502"), "{out}");
    r.commit("build: add the interfaces layer");
    fs::rename(&parked, r.dir.join("docs")).unwrap();
    assert!(
        r.read(".claude/skills/spec-dna/SKILL.md").contains(
            "Types of this project: product, system, terms, roadmap, questions, rule, requirements, interface, decision, incident, intent, spec, plan."
        )
    );
    let (code, out, _) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    let (code, out, _) = r.run(&["show", "requirements/loans#loan-period"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("due date 14 days later"), "{out}");
}

#[test]
fn the_skill_describes_the_places() {
    let r = Repo::empty();
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let skill = r.read(".claude/skills/spec-dna/SKILL.md");
    for want in [
        "The folder of a layer gives the type, so write no `type:` line there.",
        "`spec-dna new terms`",
        "`spec-dna new intent <slug>`",
    ] {
        assert!(skill.contains(want), "{want}\n{skill}");
    }
    // The `--json` preview has a null default type for the new root.
    let r2 = Repo::empty();
    let (_, out, _) = r2.run(&["init", "--dry-run", "--non-interactive", "--json"]);
    assert!(out.contains("\"default_type\":null"), "{out}");
}

#[test]
fn two_folders_that_differ_only_in_case_give_one_area_and_a_note() {
    // The 2 folders are in 2 roots, so a file system that ignores case keeps
    // them apart. `Valves` has the most documents.
    let r = Repo::empty();
    for (folder, n) in [
        ("specs/valves", 2),
        ("specs/sensors", 2),
        ("requirements/Valves", 3),
    ] {
        for i in 0..n {
            r.write(
                &format!("docs/{folder}/note-{i}.md"),
                "---\nstatus: active\n---\n# Note\n\n## Requirements\n\n- **open**: The controller SHALL open the valve.\n",
            );
        }
    }
    r.commit("docs");
    let (code, out, err) = r.run(&["init", "--non-interactive", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("areas = [\"Valves\", \"sensors\"]"), "{out}");
    assert!(
        out.lines().any(|l| l.starts_with("note: ")
            && l.contains("`Valves`")
            && l.contains("`valves`")
            && l.contains("differ only in case")),
        "{out}"
    );
    // The file that `init` writes passes its own reader.
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
}

// --- `[change] shared-paths` (0.7.1, B8) ---

/// The line of `shared-paths` in `spec-dna.toml`, without its comment.
fn shared_paths_line(r: &Repo) -> String {
    let cfg = r.read("spec-dna.toml");
    cfg.lines()
        .find_map(|l| l.strip_prefix("shared-paths = "))
        .map(|l| l.split("  #").next().unwrap().to_string())
        .unwrap_or_else(|| panic!("no `shared-paths`:\n{cfg}"))
}

#[test]
fn a_new_project_shares_the_top_files_of_the_roadmap_and_the_questions() {
    for graph in ["small", "default"] {
        let r = Repo::empty();
        let (code, out, err) = r.init_with(&format!("graph = \"{graph}\"\n"), &[]);
        assert_eq!(code, 0, "{graph}: {out}{err}");
        assert_eq!(
            shared_paths_line(&r),
            "[\"docs/questions.md\", \"docs/roadmap.md\"]",
            "{graph}"
        );
        // The result is a valid configuration, and the paths are the files
        // that `new` writes.
        let (code, out, err) = r.run(&["check"]);
        assert_eq!(code, 0, "{graph}: {out}{err}");
        for ty in ["roadmap", "questions"] {
            let (code, out, err) = r.run(&["new", ty]);
            assert_eq!(code, 0, "{graph} {ty}: {out}{err}");
            assert!(out.starts_with(&format!("wrote docs/{ty}.md")), "{out}");
        }
    }
}

#[test]
fn a_roadmap_file_of_the_repository_is_shared_too() {
    let r = Repo::empty();
    r.write("ROADMAP.md", "# Roadmap\n\nText.\n");
    r.write("notes/Open-Questions.md", "# Open questions\n\nText.\n");
    r.write("notes/roadmap-2.md", "# Other\n\nText.\n");
    r.commit("docs");
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        shared_paths_line(&r),
        "[\"ROADMAP.md\", \"docs/questions.md\", \"docs/roadmap.md\", \"notes/Open-Questions.md\"]"
    );
    let (code, out, err) = r.run(&["check"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn reconfigure_keeps_shared_paths() {
    let r = Repo::empty();
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml").replace(
        "[\"docs/questions.md\", \"docs/roadmap.md\"]",
        "[\"docs/plans/**\"]",
    );
    r.write("spec-dna.toml", &cfg);
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(shared_paths_line(&r), "[\"docs/plans/**\"]");
    // A second run changes nothing.
    let before = r.read("spec-dna.toml");
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(before, r.read("spec-dna.toml"));
}

#[test]
fn a_path_that_the_key_would_reject_is_not_shared() {
    // A folder name with a backslash: `shared-paths` takes only `/`.
    let r = Repo::empty();
    r.write("odd\\dir/roadmap.md", "# Roadmap\n\nText.\n");
    r.write("ROADMAP.md", "# Roadmap\n\nText.\n");
    r.commit("docs");
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let line = shared_paths_line(&r);
    assert!(line.contains("\"ROADMAP.md\""), "{line}");
    assert!(!line.contains('\\'), "{line}");
}

#[test]
fn guard_reconfigure_with_another_graph_gives_no_sd202_and_no_sd205() {
    for profile in ["lite", "standard", "strict"] {
        let r = Repo::empty();
        let (code, out, err) = r.init_with(
            &format!("profile = \"{profile}\"\ngraph = \"small\"\n"),
            &[],
        );
        assert_eq!(code, 0, "{profile}: {out}{err}");
        // A document in force of 3 types, in layers that both graphs have.
        r.write(
            "docs/decisions/pump-kind.md",
            "---\nstatus: accepted\n---\n# Pump kind\n\n## Decision Outcome\n\nUse a diaphragm pump.\n",
        );
        r.write(
            "docs/requirements/pump.md",
            "---\nstatus: active\n---\n# Pump\n\n## Requirements\n\n- **stop**: The pump SHALL stop at 90 percent. <!-- verified-by: src/pump.py -->\n",
        );
        r.write(
            "docs/rules/valve.md",
            "---\nstatus: active\n---\n# Valve\n\n## Rules\n\n- **shut**: Each valve SHALL shut on a power loss. <!-- verified-by: src/pump.py -->\n",
        );
        r.write("src/pump.py", "x = 1\n");
        r.commit("base");
        let before = r.read("spec-dna.toml");
        let (code, out, err) = r.init_with("graph = \"default\"\n", &["--reconfigure"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        // The configuration differs from its text in the base, so `check` reads
        // the base with the configuration of the base too.
        assert_ne!(r.read("spec-dna.toml"), before, "{profile}");
        let (code, out, err) = r.run(&["check", "--base", "main"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        assert!(!out.contains(" SD202 "), "{profile}: {out}");
        assert!(!out.contains(" SD205 "), "{profile}: {out}");
    }
}

// The added layers are the layers of the default graph.

/// The table of one layer in a configuration, without its blank line.
fn layer_table(cfg: &str, name: &str) -> String {
    let head = format!("[layers.{name}]\n");
    let at = cfg
        .find(&head)
        .unwrap_or_else(|| panic!("no {name}: {cfg}"));
    cfg[at..]
        .split("\n\n")
        .next()
        .unwrap()
        .trim_end()
        .to_string()
}

/// The line `key = ...` of a table, or an empty string.
fn table_line(table: &str, key: &str) -> String {
    table
        .lines()
        .find(|l| l.starts_with(&format!("{key} = ")))
        .unwrap_or("")
        .to_string()
}

#[test]
fn an_added_research_layer_has_the_context_and_the_edges_of_the_default_graph() {
    let r = Repo::empty();
    for i in 1..=3 {
        r.write(
            &format!("docs/notes/n{i}.md"),
            &format!("# Note {i}\n\nSome text.\n"),
        );
    }
    r.commit("docs");
    let (code, out, err) = r.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let cfg = r.read("spec-dna.toml");
    assert_eq!(
        layer_table(&cfg, "research"),
        "[layers.research]\ntypes = [\"research\"]\nmoves-to = [\"decisions\", \"requirements\"]\nlinked-from = [\"decisions\", \"requirements\"]\ncontext = \"on-request\""
    );
    // No layer moves to `research`, and the layers of the small graph keep
    // their lists.
    assert_eq!(
        table_line(&layer_table(&cfg, "intent"), "moves-to"),
        "moves-to = [\"rules\", \"requirements\", \"decisions\"]"
    );
}

/// A tree whose mixed root has the `default-type` `interface`, after
/// `init --reconfigure` with the small graph: `init` adds `interfaces`.
fn interface_repo() -> Repo {
    let r = Repo::empty();
    // A mixed root of interfaces: the small graph has no layer for them.
    r.write(
        "spec-dna.toml",
        &format!(
            "spec-dna = \"{}\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"interface\"\n",
            env!("CARGO_PKG_VERSION")
        ),
    );
    r.write(
        "docs/calls.md",
        "---\nstatus: active\n---\n# Calls\n\n## Requirements\n\n- **status**: The interface SHALL return 200 for a valid call.\n",
    );
    r.commit("docs");
    let (code, out, err) = r.init_with(
        "graph = \"small\"\nchange-policy = \"three-class\"\ngate = \"block\"\n",
        &["--reconfigure"],
    );
    assert_eq!(code, 0, "{out}{err}");
    r.commit("init");
    r
}

#[test]
fn the_intent_layer_moves_to_an_added_interface_layer_and_a_delta_to_it_gives_no_sd914() {
    let r = interface_repo();
    let cfg = r.read("spec-dna.toml");
    assert_eq!(
        layer_table(&cfg, "intent")
            .lines()
            .find(|l| l.starts_with("moves-to"))
            .unwrap(),
        "moves-to = [\"rules\", \"requirements\", \"decisions\", \"interfaces\"]"
    );
    assert_eq!(
        layer_table(&cfg, "interfaces"),
        "[layers.interfaces]\ntypes = [\"interface\"]"
    );
    // A delta line for the added layer is valid.
    let (code, out, err) = r.run(&["show", "calls#status", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    let hash = out
        .split("\"hash\":\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .expect("a hash")
        .to_string();
    r.write(
        "docs/intent/dose/intent.md",
        "---\nstatus: draft\n---\n# Dose\n\n## Intent\n\nText.\n",
    );
    r.write(
        "docs/intent/dose/spec.md",
        &format!(
            "---\nstatus: draft\n---\n# Spec\n\n## Delta\n\n- CHANGE calls#status@{hash}: The interface SHALL return 201 for a valid call.\n"
        ),
    );
    let (_, out, err) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD914"), "{out}{err}");
    // The same file without the edge: the layer of the target is out of the
    // `moves-to` list of `intent`, so the line gives SD914.
    let cut = cfg.replace(", \"interfaces\"]", "]");
    assert_ne!(cut, cfg);
    r.write("spec-dna.toml", &cut);
    let (_, out, err) = r.run(&["check", "--all"]);
    assert!(out.contains("SD914"), "{out}{err}");
}

#[test]
fn the_command_of_the_note_writes_the_table_that_init_writes_for_a_new_tree() {
    // For each type: the folder name that detection reads as that type, and
    // the layer that the default graph names for it.
    for (folder, ty, name) in [
        ("notes", "research", "research"),
        ("contracts", "interface", "interfaces"),
        ("runbooks", "procedure", "procedures"),
    ] {
        // The tree that `init` sets up in one step: the folder is a root.
        let fresh = Repo::empty();
        fresh.write("README.md", "# Valves\n");
        for i in 1..=3 {
            fresh.write(
                &format!("docs/{folder}/n{i}.md"),
                &format!("# Item {i}\n\nSome text.\n"),
            );
        }
        fresh.commit("docs");
        let (code, out, err) = fresh.run(&["init", "--non-interactive"]);
        assert_eq!(code, 0, "{folder}: {out}{err}");
        let want = layer_table(&fresh.read("spec-dna.toml"), name);
        assert!(
            want.contains(&format!("types = [\"{ty}\"]")),
            "{folder}: {want}"
        );
        let want_intent = table_line(
            &layer_table(&fresh.read("spec-dna.toml"), "intent"),
            "moves-to",
        );

        // The tree past `init`: a mixed root with no `default-type`.
        let r = Repo::empty();
        r.write("README.md", "# Valves\n");
        for i in 1..=3 {
            r.write(
                &format!("docs/{folder}/n{i}.md"),
                &format!("# Item {i}\n\nSome text.\n"),
            );
        }
        r.commit("docs");
        let (code, out, err) = r.init_with("[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n", &[]);
        assert_eq!(code, 0, "{folder}: {out}{err}");
        r.commit("init");
        let (code, out, err) = r.run(&["init", "--non-interactive"]);
        assert_eq!(code, 0, "{folder}: {out}{err}");
        let line = out
            .lines()
            .find(|l| l.starts_with("note: a mixed root of spec-dna.toml"))
            .unwrap_or_else(|| panic!("{folder}: {out}"));
        let cmd = line
            .split('`')
            .find(|p| p.starts_with("spec-dna layer add "))
            .unwrap_or_else(|| panic!("{folder}: {line}"));
        let args: Vec<&str> = cmd.split(' ').skip(1).collect();
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 0, "{folder}: {cmd}: {out}{err}");
        let cfg = r.read("spec-dna.toml");
        // The command gives the folder with `dir`, and `init` gives the root.
        let got: Vec<String> = layer_table(&cfg, name)
            .lines()
            .filter(|l| !l.starts_with("dir = "))
            .map(str::to_string)
            .collect();
        assert_eq!(got.join("\n"), want, "{folder}: {cmd}");
        assert_eq!(
            table_line(&layer_table(&cfg, "intent"), "moves-to"),
            want_intent,
            "{folder}: {cmd}"
        );
    }
}

#[test]
fn the_incidents_layer_lists_an_added_layer_and_a_link_from_it_gives_no_sd901() {
    let r = interface_repo();
    let cfg = r.read("spec-dna.toml");
    assert_eq!(
        table_line(&layer_table(&cfg, "incidents"), "linked-from"),
        "linked-from = [\"rules\", \"decisions\", \"requirements\", \"intent\", \"interfaces\"]"
    );
    // A link from an interface to an incident.
    r.write(
        "docs/incidents/2026-01-flood.md",
        "---\nstatus: closed\n---\n# Flood\n\nThe valve stayed open.\n",
    );
    r.write(
        "docs/calls.md",
        "---\nstatus: active\n---\n# Calls\n\nSee the [flood](incidents/2026-01-flood.md).\n\n## Requirements\n\n- **status**: The interface SHALL return 200 for a valid call.\n",
    );
    let (_, out, err) = r.run(&["check", "--all"]);
    assert!(!out.contains("SD901"), "{out}{err}");
    // The same file without the edge: the link goes to a layer that is less
    // stable, and the target does not list the layer of the source.
    let cut = cfg.replace(
        "linked-from = [\"rules\", \"decisions\", \"requirements\", \"intent\", \"interfaces\"]",
        "linked-from = [\"rules\", \"decisions\", \"requirements\", \"intent\"]",
    );
    assert_ne!(cut, cfg);
    r.write("spec-dna.toml", &cut);
    let (_, out, err) = r.run(&["check", "--all"]);
    assert!(out.contains("SD901"), "{out}{err}");
}
