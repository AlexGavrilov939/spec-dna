//! Tests of the dispatch to the binary of the pin (D104, ADR 0036 and its
//! amendment of 2026-12-07). A command on a tree whose pin is 0.8.0 or later and
//! older than this binary runs the file `<versions>/<pin>/bin/spec-dna` when it
//! exists. The tests use the fixed pins 0.8.0 and 0.8.2, so they run at each
//! version of the binary after 0.8.2.
//!
//! Each test sets `SPEC_DNA_VERSIONS` to a temporary folder, so no test reads
//! the data folder of the person. Each test also sets or removes
//! `SPEC_DNA_DISPATCHED`, so an inherited value cannot change a result. The
//! script that stands for the older binary prints its arguments and
//! `$SPEC_DNA_DISPATCHED`, writes a marker file and exits with 7. A marker file
//! proves that a script did not run: an exit code alone does not.

#![cfg(unix)]

mod common;

use common::*;
use std::path::{Path, PathBuf};

/// The version of this binary as 3 numbers.
fn parts() -> (u64, u64, u64) {
    let mut n = VERSION.split('.').map(|p| p.parse::<u64>().unwrap());
    (n.next().unwrap(), n.next().unwrap(), n.next().unwrap())
}

/// A pin from 0.8.0 that is older than each binary after 0.8.2 (rule 1 of the
/// change `dispatch-any-pin`). The tests run at each version of the binary.
const PIN: &str = "0.8.2";

/// The oldest pin that the dispatch serves.
const FLOOR_PIN: &str = "0.8.0";

/// A newer pin of the minor line.
fn newer_pin() -> String {
    let (a, b, c) = parts();
    format!("{a}.{b}.{}", c + 1)
}

/// The folders of 1 test: the versions folder, and the place of the marker
/// that a script writes. Both are removed on drop.
struct Lab {
    versions: Repo,
    marker: PathBuf,
}

impl Lab {
    fn new() -> Lab {
        let versions = Repo::empty();
        let marker = versions.dir.join("ran.marker");
        // The versions folder is a sub folder, so the marker is not inside it.
        let dir = versions.dir.join("versions");
        std::fs::create_dir_all(&dir).unwrap();
        Lab { versions, marker }
    }

    /// The value of `SPEC_DNA_VERSIONS`.
    fn dir(&self) -> PathBuf {
        self.versions.dir.join("versions")
    }

    /// Installs the script that stands for the binary of `pin`, and returns
    /// its path.
    fn install(&self, pin: &str) -> PathBuf {
        let script = format!(
            "#!/bin/sh\necho \"args: $*\"\necho \"dispatched: $SPEC_DNA_DISPATCHED\"\ntouch '{}'\nexit 7\n",
            self.marker.display()
        );
        stub_bin(&self.dir().join(pin).join("bin"), "spec-dna", &script)
    }

    fn ran(&self) -> bool {
        self.marker.exists()
    }

    /// Runs the binary under test in `r` with this versions folder.
    fn run(&self, r: &Repo, args: &[&str]) -> (i32, String, String) {
        let dir = self.dir();
        r.run_env(
            args,
            &[("SPEC_DNA_VERSIONS", dir.to_str().unwrap())],
            &["SPEC_DNA_DISPATCHED"],
        )
    }
}

fn config(pin: &str) -> String {
    format!("spec-dna = \"{pin}\"\n[[roots]]\npath = \"docs\"\n")
}

/// A repository with 1 commit that pins `pin`.
fn pinned(pin: &str) -> Repo {
    let r = Repo::new();
    r.write("spec-dna.toml", &config(pin));
    r.write("docs/a.md", "# A\n\nA text.\n");
    r.commit("base");
    r
}

fn canonical(p: &Path) -> String {
    p.canonicalize().unwrap().display().to_string()
}

/// The text that the message of exit code 3 has for an older pin.
const KEEP_2: &str = "docs/quickstart.md#keep-2-versions";

#[test]
fn a_command_on_an_older_pin_runs_the_binary_of_the_pin() {
    let pin = PIN;
    let lab = Lab::new();
    let script = lab.install(pin);
    let r = pinned(pin);
    let (code, out, err) = lab.run(&r, &["check", "--json"]);
    assert_eq!(code, 7, "{out}{err}");
    assert!(lab.ran());
    // The arguments are the same, and the variable is the canonical path.
    assert!(out.contains("args: check --json\n"), "{out}");
    assert!(
        out.contains(&format!("dispatched: {}\n", canonical(&script))),
        "{out}"
    );
    // One line on stderr, with the path of the file.
    let line = format!(
        "spec-dna: spec-dna.toml pins {pin}, and this binary is {VERSION}; it runs {}\n",
        script.display()
    );
    assert!(err.contains(&line), "{err}");
    assert_eq!(err.matches("it runs").count(), 1, "{err}");
}

#[test]
fn classify_runs_the_binary_of_the_pin() {
    // `classify` is a read command (rule 14 of the spec `class-floor`).
    let pin = PIN;
    let lab = Lab::new();
    let script = lab.install(pin);
    let r = pinned(pin);
    let (code, out, err) = lab.run(&r, &["classify", "--json"]);
    assert_eq!(code, 7, "{out}{err}");
    assert!(lab.ran(), "{out}{err}");
    assert!(out.contains("args: classify --json\n"), "{out}");
    assert!(
        out.contains(&format!("dispatched: {}\n", canonical(&script))),
        "{out}"
    );
    // A newer pin: the refusal of 0.8.1 stays, and no script runs.
    let lab = Lab::new();
    lab.install(&newer_pin());
    let r = pinned(&newer_pin());
    let (code, out, err) = lab.run(&r, &["classify"]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(!lab.ran(), "{out}{err}");
}

#[test]
fn each_read_command_on_the_pin_0_8_2_runs_the_binary_of_the_pin() {
    // Rules 1 and 2: the commands that read the pin, also those that only
    // warned in 0.8.1. The binary of 0.9.0 and later runs the binary of 0.8.2.
    let lab = Lab::new();
    let script = lab.install(PIN);
    let r = pinned(PIN);
    for args in [
        &["check", "--json"][..],
        &["status"],
        &["next", "a"],
        &["classify"],
        &["context", "a"],
    ] {
        let (code, out, err) = lab.run(&r, args);
        assert_eq!(code, 7, "{args:?}: {out}{err}");
        // The arguments are the same, and the variable is the canonical path.
        assert!(
            out.contains(&format!("args: {}\n", args.join(" "))),
            "{args:?}: {out}"
        );
        assert!(
            out.contains(&format!("dispatched: {}\n", canonical(&script))),
            "{args:?}: {out}"
        );
        // One line on stderr.
        let line = format!(
            "spec-dna: spec-dna.toml pins {PIN}, and this binary is {VERSION}; it runs {}\n",
            script.display()
        );
        assert!(err.contains(&line), "{args:?}: {err}");
        assert_eq!(err.matches("it runs").count(), 1, "{args:?}: {err}");
    }
}

#[test]
fn the_pin_0_8_0_runs_the_binary_of_the_pin() {
    // 0.8.0 is the floor of the dispatch.
    let lab = Lab::new();
    let script = lab.install(FLOOR_PIN);
    let r = pinned(FLOOR_PIN);
    let (code, out, err) = lab.run(&r, &["check"]);
    assert_eq!(code, 7, "{out}{err}");
    assert!(lab.ran(), "{out}{err}");
    assert!(
        out.contains(&format!("dispatched: {}\n", canonical(&script))),
        "{out}"
    );
    let line = format!(
        "spec-dna: spec-dna.toml pins {FLOOR_PIN}, and this binary is {VERSION}; it runs {}\n",
        script.display()
    );
    assert!(err.contains(&line), "{err}");
}

#[test]
fn check_staged_runs_the_binary_of_the_pin_of_the_index() {
    let pin = PIN;
    let lab = Lab::new();
    lab.install(pin);
    // The index pins the older pin, and the working tree pins this binary.
    let r = pinned(VERSION);
    r.write("spec-dna.toml", &config(pin));
    r.git(&["add", "spec-dna.toml"]);
    r.write("spec-dna.toml", &config(VERSION));
    let (code, out, err) = lab.run(&r, &["check", "--staged"]);
    assert_eq!(code, 7, "{out}{err}");
    assert!(out.contains("args: check --staged\n"), "{out}");
}

#[test]
fn check_staged_runs_no_script_when_the_index_pins_this_binary() {
    // Guard: the working tree pins the older pin, and the index pins this binary.
    let pin = PIN;
    let lab = Lab::new();
    lab.install(pin);
    let r = pinned(VERSION);
    r.write("spec-dna.toml", &config(pin));
    let (code, out, err) = lab.run(&r, &["check", "--staged"]);
    assert!(!lab.ran(), "{out}{err}");
    assert_ne!(code, 7, "{out}{err}");
}

#[test]
fn upgrade_runs_no_script() {
    // Guard: `upgrade` moves the pin to this binary, so it ran itself: the
    // dry run is a plan with exit code 0 and the move of the pin in its text.
    let pin = PIN;
    let lab = Lab::new();
    lab.install(pin);
    let r = pinned(pin);
    let (code, out, err) = lab.run(&r, &["upgrade", "--dry-run"]);
    assert!(!lab.ran(), "{out}{err}");
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("spec-dna = \"{VERSION}\"")), "{out}");
    assert!(!err.contains("it runs"), "{err}");
}

#[test]
fn a_newer_pin_runs_no_script() {
    // Guard of Q8: the refusal of 0.8.1 stays, also if the file is installed.
    let pin = newer_pin();
    let lab = Lab::new();
    lab.install(&pin);
    let r = pinned(&pin);
    let (code, out, err) = lab.run(&r, &["check"]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(!lab.ran(), "{out}{err}");
    assert!(!err.contains(KEEP_2), "{err}");
    // The message of 0.9.0 stays: the newer binary on `PATH` runs this pin.
    assert!(err.contains("--locked --force --git"), "{err}");
    assert!(!err.contains("--root"), "{err}");
}

#[test]
fn a_pin_before_0_8_0_runs_no_script() {
    // Guard: 0.8.0 is the floor, also if the file is installed.
    let pin = "0.7.9";
    let lab = Lab::new();
    lab.install(pin);
    let r = pinned(pin);
    let (code, out, err) = lab.run(&r, &["check"]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(!lab.ran(), "{out}{err}");
    assert!(!err.contains(KEEP_2), "{err}");
    // The message of 0.9.0 stays.
    assert!(err.contains("--locked --force --git"), "{err}");
    assert!(!err.contains("--root"), "{err}");
}

#[test]
fn a_tree_binary_runs_no_script() {
    // Guard of the gap of F8: the `Cargo.toml` of the package `spec-dna` has
    // the version of this binary, so `check` still stops.
    let pin = PIN;
    let lab = Lab::new();
    lab.install(pin);
    let r = Repo::new();
    r.write("spec-dna.toml", &config(pin));
    r.write(
        "Cargo.toml",
        &format!("[package]\nname = \"spec-dna\"\nversion = \"{VERSION}\"\nedition = \"2024\"\n"),
    );
    r.write("docs/a.md", "# A\n\nA text.\n");
    r.commit("base");
    let (code, out, err) = lab.run(&r, &["check"]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(!lab.ran(), "{out}{err}");
    // The text of rule 4 is the same when the file exists, and no line names
    // `--force`.
    let file = lab.dir().join(pin).join("bin").join("spec-dna");
    assert!(
        err.contains(&format!("install it as {}", file.display())),
        "{err}"
    );
    assert!(!err.contains("Or install it in"), "{err}");
    assert!(!err.contains("--force"), "{err}");
}

#[test]
fn a_pin_that_is_not_3_numbers_runs_no_script() {
    // Guard: such a pin names no path. The file for `../x` is in the folder
    // that holds the versions folder.
    let lab = Lab::new();
    let outside = lab.versions.dir.join("x").join("bin");
    stub_bin(
        &outside,
        "spec-dna",
        &format!("#!/bin/sh\ntouch '{}'\nexit 7\n", lab.marker.display()),
    );
    for pin in ["../x", "0.8", "0.8.0-rc1"] {
        let r = pinned(pin);
        let (code, out, err) = lab.run(&r, &["check"]);
        assert_eq!(code, 3, "{pin}: {out}{err}");
        assert!(!lab.ran(), "{pin}: {out}{err}");
        assert!(!err.contains(KEEP_2), "{pin}: {err}");
    }
}

#[test]
fn a_binary_that_sees_its_own_path_runs_no_script() {
    // Guard of the loop: the variable is the canonical path of this binary.
    let pin = PIN;
    let lab = Lab::new();
    lab.install(pin);
    let r = pinned(pin);
    let own = canonical(Path::new(BIN));
    let dir = lab.dir();
    let (code, out, err) = r.run_env(
        &["check"],
        &[
            ("SPEC_DNA_VERSIONS", dir.to_str().unwrap()),
            ("SPEC_DNA_DISPATCHED", &own),
        ],
        &[],
    );
    assert_eq!(code, 3, "{out}{err}");
    assert!(!lab.ran(), "{out}{err}");
    // The file exists, and the text of rule 4 is the same.
    let file = lab.dir().join(pin).join("bin").join("spec-dna");
    assert!(
        err.contains(&format!("install it as {}", file.display())),
        "{err}"
    );
    assert!(!err.contains("--force"), "{err}");
}

#[test]
fn a_path_in_the_variable_that_is_not_this_binary_lets_the_script_run() {
    // Guard of a child process: a hook of `git commit` inherits the variable of
    // another binary, and the binary on `PATH` still runs the binary of the pin.
    let pin = PIN;
    let lab = Lab::new();
    let script = lab.install(pin);
    let r = pinned(pin);
    let dir = lab.dir();
    let (code, out, err) = r.run_env(
        &["check"],
        &[
            ("SPEC_DNA_VERSIONS", dir.to_str().unwrap()),
            ("SPEC_DNA_DISPATCHED", "/nonexistent/other/spec-dna"),
        ],
        &[],
    );
    assert_eq!(code, 7, "{out}{err}");
    // The child gets its own path, not the inherited value.
    assert!(
        out.contains(&format!("dispatched: {}\n", canonical(&script))),
        "{out}"
    );
}

#[test]
fn no_file_gives_exit_3_with_the_install_in_the_folder() {
    // Rule 4: the message names the file and `cargo install --root`, and no
    // line that writes the binary on `PATH`.
    let pin = PIN;
    let lab = Lab::new();
    let r = pinned(pin);
    let (code, out, err) = lab.run(&r, &["check"]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(!lab.ran(), "{out}{err}");
    let root = lab.dir().join(pin);
    let want = format!(
        "To use {pin}, install it as {}, and spec-dna runs it for this tree, unless this tree builds the binary of its own version ({KEEP_2})",
        root.join("bin").join("spec-dna").display()
    );
    assert!(err.contains(&want), "{err}");
    let want = format!("--tag v{pin} --root \"{}\" spec-dna", root.display());
    assert!(err.contains(&want), "{err}");
    assert!(err.contains("cargo install --locked --git "), "{err}");
    assert!(!err.contains("--force"), "{err}");
    assert!(!err.contains("Or install it in"), "{err}");
    assert!(
        err.contains(&format!(
            "spec-dna.toml pins version {pin}, but this binary is {VERSION}."
        )),
        "{err}"
    );
}

#[test]
fn a_file_that_cannot_run_stops_with_exit_4() {
    // The file exists, but it has no execute mode: the command does not fall
    // back to the rules of this binary, and the message names the file.
    let pin = PIN;
    let lab = Lab::new();
    let dir = lab.dir().join(pin).join("bin");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("spec-dna"), "#!/bin/sh\nexit 7\n").unwrap();
    let r = pinned(pin);
    let (code, out, err) = lab.run(&r, &["check"]);
    assert_eq!(code, 4, "{out}{err}");
    assert!(
        err.contains(&dir.join("spec-dna").display().to_string()),
        "{err}"
    );
}

#[test]
fn a_command_that_reads_no_pin_runs_no_script() {
    // Guard: `--version`, `hook`, `outline`, `skill show` and `eval records`
    // read no pin.
    let pin = PIN;
    let lab = Lab::new();
    lab.install(pin);
    let r = pinned(pin);
    r.write("empty.jsonl", "");
    for args in [
        vec!["--version"],
        vec!["hook", "subagent-card"],
        vec!["outline", "docs/a.md"],
        vec!["skill", "show", "execute"],
        vec!["eval", "records", "empty.jsonl"],
    ] {
        let (code, out, err) = lab.run(&r, &args);
        assert!(!lab.ran(), "{args:?}: {out}{err}");
        assert_ne!(code, 7, "{args:?}: {out}{err}");
        assert!(!err.contains("it runs"), "{args:?}: {err}");
    }
}

#[test]
fn a_pin_equal_to_this_binary_runs_no_script() {
    // Guard: no cost and no dispatch where the pin is the version of the binary.
    let pin = PIN;
    let lab = Lab::new();
    lab.install(pin);
    let r = pinned(VERSION);
    let (code, out, err) = lab.run(&r, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!lab.ran(), "{out}{err}");
    assert!(!err.contains("it runs"), "{err}");
}

#[test]
fn a_file_that_is_no_program_stops_with_exit_4() {
    // An executable file of 0 bytes, or of text, would start `/bin/sh`, and a
    // check would pass in silence. Each such file stops the command.
    use std::os::unix::fs::PermissionsExt;
    let pin = PIN;
    for (name, bytes) in [("empty", &b""[..]), ("text", &b"hello\nexit 0\n"[..])] {
        let lab = Lab::new();
        let dir = lab.dir().join(pin).join("bin");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("spec-dna");
        std::fs::write(&file, bytes).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        let r = pinned(pin);
        let (code, out, err) = lab.run(&r, &["check"]);
        assert_eq!(code, 4, "{name}: {out}{err}");
        assert!(err.contains(&file.display().to_string()), "{name}: {err}");
        assert!(!err.contains("it runs"), "{name}: {err}");
    }
}

/// The configuration of a project in `lite` that pins `pin`.
fn lite_config(pin: &str) -> String {
    format!("spec-dna = \"{pin}\"\nprofile = \"lite\"\n\n[[roots]]\npath = \"docs\"\n")
}

/// A repository in `lite` with 1 commit that pins `pin`.
fn pinned_lite(pin: &str) -> Repo {
    let r = Repo::new();
    r.write("spec-dna.toml", &lite_config(pin));
    r.write("docs/a.md", "# A\n\nA text.\n");
    r.commit("base");
    r
}

#[test]
fn a_pin_key_in_quotes_runs_the_binary_of_the_pin() {
    // Rule 8: the key is read as TOML reads it, so the 2 spellings are 1 key.
    let pin = PIN;
    for key in ["\"spec-dna\"", "'spec-dna'"] {
        let lab = Lab::new();
        lab.install(pin);
        let r = Repo::new();
        r.write(
            "spec-dna.toml",
            &format!("{key} = \"{pin}\"\n[[roots]]\npath = \"docs\"\n"),
        );
        r.write("docs/a.md", "# A\n\nA text.\n");
        r.commit("base");
        let (code, out, err) = lab.run(&r, &["check"]);
        assert_eq!(code, 7, "{key}: {out}{err}");
        assert!(lab.ran(), "{key}: {out}{err}");
    }
}

#[test]
fn a_configuration_that_is_no_toml_keeps_the_line_scan_of_the_pin() {
    // Guard: the text does not parse, and the key has no quotes. The binary of
    // the pin still runs, as in 0.8.2.
    let pin = PIN;
    let lab = Lab::new();
    lab.install(pin);
    let r = Repo::new();
    r.write("spec-dna.toml", &format!("spec-dna = \"{pin}\"\n[broken\n"));
    r.write("docs/a.md", "# A\n\nA text.\n");
    r.commit("base");
    let (code, out, err) = lab.run(&r, &["check"]);
    assert_eq!(code, 7, "{out}{err}");
    assert!(lab.ran(), "{out}{err}");
}

/// An executable file of 0 bytes at the place of the binary of `pin`.
fn install_empty(lab: &Lab, pin: &str) {
    use std::os::unix::fs::PermissionsExt;
    let dir = lab.dir().join(pin).join("bin");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("spec-dna");
    std::fs::write(&file, b"").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_tree_binary_reads_no_file_of_the_folder_of_the_versions() {
    // Rule 9: the file is no program, but a tree binary does not read it. A
    // gate stops with exit code 3, and a read warns and answers. `log` is a
    // read that warns: `status` and `next` stop (rule 3 of `dispatch-any-pin`).
    let pin = PIN;
    let lab = Lab::new();
    install_empty(&lab, pin);
    let r = Repo::new();
    r.write("spec-dna.toml", &lite_config(pin));
    r.write(
        "Cargo.toml",
        &format!("[package]\nname = \"spec-dna\"\nversion = \"{VERSION}\"\nedition = \"2024\"\n"),
    );
    r.write("docs/a.md", "# A\n\nA text.\n");
    r.commit("base");
    let (code, out, err) = lab.run(&r, &["check"]);
    assert_eq!(code, 3, "{out}{err}");
    // The text of rule 4 is the same when the file exists.
    let file = lab.dir().join(pin).join("bin").join("spec-dna");
    assert!(
        err.contains(&format!("install it as {}", file.display())),
        "{err}"
    );
    assert!(!err.contains("Or install it in"), "{err}");
    assert!(!err.contains("not a program"), "{err}");
    let (code, out, err) = lab.run(&r, &["log"]);
    assert_eq!(code, 0, "{out}{err}");
    let step = "this is a tree binary; it runs no binary of the pin";
    assert!(err.contains(&warning(pin, step)), "{err}");
}

#[test]
fn another_binary_keeps_exit_4_for_a_file_that_is_no_program() {
    // Guard of rule 9: the same file in a repository that is no tree of this
    // binary.
    let pin = PIN;
    let lab = Lab::new();
    install_empty(&lab, pin);
    let r = pinned_lite(pin);
    let (code, out, err) = lab.run(&r, &["check"]);
    assert_eq!(code, 4, "{out}{err}");
    assert!(err.contains("not a program"), "{err}");
}

/// The 2 lines of the warning of rule 7 (D134).
fn warning(pin: &str, step: &str) -> String {
    format!(
        "spec-dna: warning: spec-dna.toml pins {pin}, this binary is {VERSION}; this output follows the rules of {VERSION}\n  {step}\n"
    )
}

#[test]
fn a_read_on_an_older_pin_with_no_binary_names_the_rules_and_the_next_step() {
    // `log` runs the rules of this binary, so the warning says that.
    let pin = PIN;
    let lab = Lab::new();
    let r = pinned_lite(pin);
    let (code, out, err) = lab.run(&r, &["log"]);
    assert_eq!(code, 0, "{out}{err}");
    let file = lab.dir().join(pin).join("bin").join("spec-dna");
    let step = format!("install {pin} for its rules: {}", file.display());
    assert!(err.contains(&warning(pin, &step)), "{err}");
    assert!(!lab.ran(), "{out}{err}");
}

#[test]
fn a_read_on_another_pin_names_the_next_step_of_its_class() {
    // Each class of a pin that no binary of the pin can run.
    let lab = Lab::new();
    let mut cases = vec![
        (
            newer_pin(),
            format!("install spec-dna {} on PATH", newer_pin()),
        ),
        (
            "0.8".to_string(),
            "the pin 0.8 is not a version; run spec-dna upgrade".to_string(),
        ),
    ];
    // A pin before 0.8.0 runs no other binary.
    let step = format!("run spec-dna upgrade to move the pin to {VERSION}");
    cases.push(("0.7.9".to_string(), step));
    for (pin, step) in cases {
        let r = pinned_lite(&pin);
        let (code, out, err) = lab.run(&r, &["log"]);
        assert_eq!(code, 0, "{pin}: {out}{err}");
        assert!(err.contains(&warning(&pin, &step)), "{pin}: {err}");
    }
}

#[test]
fn a_tree_binary_says_that_it_runs_no_binary_of_the_pin() {
    let pin = PIN;
    let lab = Lab::new();
    let r = Repo::new();
    r.write("spec-dna.toml", &lite_config(pin));
    r.write(
        "Cargo.toml",
        &format!("[package]\nname = \"spec-dna\"\nversion = \"{VERSION}\"\nedition = \"2024\"\n"),
    );
    r.write("docs/a.md", "# A\n\nA text.\n");
    r.commit("base");
    let (code, out, err) = lab.run(&r, &["log"]);
    assert_eq!(code, 0, "{out}{err}");
    let step = "this is a tree binary; it runs no binary of the pin";
    assert!(err.contains(&warning(pin, step)), "{err}");
}

/// A tree binary in `lite` that pins `pin`: a `Cargo.toml` of the package
/// `spec-dna` with the version of this binary.
fn tree_binary_lite(pin: &str) -> Repo {
    let r = Repo::new();
    r.write("spec-dna.toml", &lite_config(pin));
    r.write(
        "Cargo.toml",
        &format!("[package]\nname = \"spec-dna\"\nversion = \"{VERSION}\"\nedition = \"2024\"\n"),
    );
    r.write("docs/a.md", "# A\n\nA text.\n");
    r.commit("base");
    r
}

#[test]
fn status_and_next_stop_with_exit_3_when_no_binary_of_the_pin_runs() {
    // Rule 3: `status` and `next` stop as `check` and `classify` do, with the
    // message of a different pin on stderr and nothing on stdout, also with
    // `--json`, in each profile and in a tree binary.
    let lab = Lab::new();
    let file = lab.dir().join(PIN).join("bin").join("spec-dna");
    let trees = [
        ("standard", pinned(PIN)),
        ("lite", pinned_lite(PIN)),
        ("tree binary", tree_binary_lite(PIN)),
    ];
    for (name, r) in &trees {
        for args in [
            &["status"][..],
            &["status", "--json"],
            &["next", "a"],
            &["next", "a", "--json"],
        ] {
            let (code, out, err) = lab.run(r, args);
            assert_eq!(code, 3, "{name} {args:?}: {out}{err}");
            assert_eq!(out, "", "{name} {args:?}");
            assert!(
                err.contains(&format!(
                    "spec-dna.toml pins version {PIN}, but this binary is {VERSION}."
                )),
                "{name} {args:?}: {err}"
            );
            assert!(
                err.contains(&format!("install it as {}", file.display())),
                "{name} {args:?}: {err}"
            );
            assert!(!err.contains("--force"), "{name} {args:?}: {err}");
            assert!(!err.contains("warning:"), "{name} {args:?}: {err}");
        }
    }
    assert!(!lab.ran());
    // A newer pin, a pin before 0.8.0 and a pin that is not 3 numbers stop in
    // the same way, with the message of 0.9.0.
    for pin in [newer_pin().as_str(), "0.7.9", "0.8"] {
        let r = pinned_lite(pin);
        for args in [&["status", "--json"][..], &["next", "a", "--json"]] {
            let (code, out, err) = lab.run(&r, args);
            assert_eq!(code, 3, "{pin} {args:?}: {out}{err}");
            assert_eq!(out, "", "{pin} {args:?}");
            assert!(
                err.contains(&format!("spec-dna.toml pins version {pin}, ")),
                "{pin} {args:?}: {err}"
            );
        }
    }
}

#[test]
fn status_and_next_run_with_the_pin_of_this_binary() {
    // Guard: the stop is for another pin only.
    let lab = Lab::new();
    let r = pinned_lite(VERSION);
    let (code, out, err) = lab.run(&r, &["status"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!err.contains("warning:"), "{err}");
}
