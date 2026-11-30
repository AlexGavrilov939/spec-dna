//! The command `outline` from end to end: its output, its path rule and its
//! exit codes (design 0.8.1, item 22).

mod common;

use common::{BIN, Repo, VERSION};
use std::process::Command;

/// The file `src/valve.rs` of the design.
const VALVE: &str = "use std::time::Duration;

/// A valve of the line.
pub struct Valve {
    open: bool,
}

impl Valve {
    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn close(&mut self, wait: Duration) {
        std::thread::sleep(wait);
        self.open = false;
    }
}

fn main() {}
";

const VALVE_TEXT: &str = "src/valve.rs: rust, 19 lines\n\
    1-1 (header)\n\
    3-6 pub struct Valve\n\
    8-17 impl Valve\n\
    \x20 9-11 pub fn open(&mut self)\n\
    \x20 13-16 pub fn close(&mut self, wait: Duration)\n\
    19-19 fn main() {}\n";

const VALVE_JSON: &str = "{\"files\":[{\"path\":\"src/valve.rs\",\"language\":\"rust\",\"lines\":19,\"items\":[{\"start\":1,\"end\":1,\"depth\":0,\"kind\":\"header\",\"name\":null,\"text\":null},{\"start\":3,\"end\":6,\"depth\":0,\"kind\":\"struct\",\"name\":\"Valve\",\"text\":\"pub struct Valve\"},{\"start\":8,\"end\":17,\"depth\":0,\"kind\":\"impl\",\"name\":\"Valve\",\"text\":\"impl Valve\"},{\"start\":9,\"end\":11,\"depth\":1,\"kind\":\"fn\",\"name\":\"open\",\"text\":\"pub fn open(&mut self)\"},{\"start\":13,\"end\":16,\"depth\":1,\"kind\":\"fn\",\"name\":\"close\",\"text\":\"pub fn close(&mut self, wait: Duration)\"},{\"start\":19,\"end\":19,\"depth\":0,\"kind\":\"fn\",\"name\":\"main\",\"text\":\"fn main() {}\"}],\"more\":0,\"note\":null}]}\n";

/// A git repository with the file of the design and no `spec-dna.toml`.
fn valve_repo() -> Repo {
    let r = Repo::new();
    r.write("src/valve.rs", VALVE);
    r
}

/// Asserts exit code 0 and returns stdout.
fn ok(r: &Repo, args: &[&str]) -> String {
    let (code, out, err) = r.run(args);
    assert_eq!(code, 0, "{args:?}: {err}");
    out
}

#[test]
fn the_file_of_the_design_gives_its_text_and_its_json() {
    let r = valve_repo();
    assert_eq!(ok(&r, &["outline", "src/valve.rs"]), VALVE_TEXT);
    assert_eq!(ok(&r, &["outline", "src/valve.rs", "--json"]), VALVE_JSON);
    // A file that git tracks gives the same result.
    r.commit("valve");
    assert_eq!(ok(&r, &["outline", "src/valve.rs"]), VALVE_TEXT);
}

#[test]
fn an_absolute_path_below_the_root_gives_the_same_result() {
    let r = valve_repo();
    // The path of the test folder can go through a link, as `/var` of macOS.
    let given = r.dir.join("src/valve.rs");
    let real = given.canonicalize().unwrap();
    for path in [
        given.to_str().unwrap(),
        real.to_str().unwrap(),
        "./src/valve.rs",
    ] {
        assert_eq!(ok(&r, &["outline", path]), VALVE_TEXT, "{path}");
        assert_eq!(ok(&r, &["outline", "--json", path]), VALVE_JSON, "{path}");
    }
    // A relative path starts at the root, also in a subfolder.
    let out = Command::new(BIN)
        .args(["outline", "src/valve.rs"])
        .current_dir(r.dir.join("src"))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), VALVE_TEXT);
}

#[test]
fn a_path_that_names_no_file_of_the_repository_gives_5() {
    let r = valve_repo();
    let other = Repo::empty();
    other.write("valve.rs", VALVE);
    let outside = other.dir.join("valve.rs");
    let name = other.dir.file_name().unwrap().to_str().unwrap();
    let sibling = format!("../{name}/valve.rs");
    let dots = r.dir.join("src/../src/valve.rs");
    for path in [
        "src/../src/valve.rs",
        &sibling,
        dots.to_str().unwrap(),
        outside.to_str().unwrap(),
        "src/missing.rs",
        "src",
        "",
    ] {
        // No output also when a good path comes first.
        let (code, out, err) = r.run(&["outline", "src/valve.rs", path]);
        assert_eq!(code, 5, "{path}: {err}");
        assert_eq!(out, "", "{path}");
        assert!(err.contains("names no file of the repository"), "{err}");
    }
}

#[cfg(unix)]
#[test]
fn a_link_that_leaves_the_repository_gives_5() {
    use std::os::unix::fs::symlink;
    let r = valve_repo();
    let other = Repo::empty();
    other.write("code/valve.rs", VALVE);
    // A link to a file and a link to a folder, both outside the repository.
    symlink(other.dir.join("code/valve.rs"), r.dir.join("away.rs")).unwrap();
    symlink(other.dir.join("code"), r.dir.join("away")).unwrap();
    let absolute = r.dir.join("away/valve.rs");
    for path in ["away.rs", "away/valve.rs", absolute.to_str().unwrap()] {
        let (code, out, err) = r.run(&["outline", "src/valve.rs", path]);
        assert_eq!((code, out.as_str()), (5, ""), "{path}: {err}");
        assert!(err.contains("names no file of the repository"), "{err}");
    }
    // A link that stays in the repository gives its outline, with its name.
    symlink("src/valve.rs", r.dir.join("near.rs")).unwrap();
    symlink("src", r.dir.join("near")).unwrap();
    for path in ["near.rs", "near/valve.rs"] {
        assert_eq!(
            ok(&r, &["outline", path]),
            VALVE_TEXT.replace("src/valve.rs", path),
            "{path}"
        );
    }
}

/// A control character of a file or of its name must not reach a terminal.
/// A Windows file name cannot hold a line end.
#[cfg(unix)]
#[test]
fn the_text_output_prints_no_control_character() {
    let r = Repo::new();
    let name = "a\n9-9 b.rs";
    r.write(name, "const X:\tu8 = 1; // \u{1b}[31m\r\u{7}\u{9b}x\n");
    r.write("c\u{1b}.txt", "one\n");
    assert_eq!(
        ok(&r, &["outline", name, "c\u{1b}.txt"]),
        "a\\n9-9 b.rs: rust, 1 lines\n\
        1-1 const X: u8 = 1; // \\u{1b}[31m\\r\\u{7}\\u{9b}x\n\
        c\\u{1b}.txt: 1 lines; no outline rule for this file type; read it by ranges\n"
    );
    // The JSON output keeps each character, with the escapes of JSON.
    let json = ok(&r, &["outline", name, "--json"]);
    assert!(json.contains("\"path\":\"a\\n9-9 b.rs\""), "{json}");
    assert!(
        json.contains("\"text\":\"const X:\\tu8 = 1; // \\u001b[31m\\r\\u0007\u{9b}x\""),
        "{json}"
    );
}

#[test]
fn no_path_gives_2_and_a_folder_outside_git_gives_3() {
    let r = valve_repo();
    let (code, _, err) = r.run(&["outline"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("`outline` needs a path"), "{err}");
    let empty = Repo::empty();
    empty.write("src/valve.rs", VALVE);
    let (code, _, err) = empty.run(&["outline", "src/valve.rs"]);
    assert_eq!(code, 3, "{err}");
}

#[test]
fn a_file_with_no_outline_gives_a_note_and_0() {
    let r = Repo::new();
    r.write("notes.txt", "one\ntwo\n");
    r.write("blob.rs", "fn a() {}\n\0\n");
    r.write("big.rs", &"x\n".repeat((2 << 20) + 1));
    let args = ["outline", "notes.txt", "blob.rs", "big.rs"];
    assert_eq!(
        ok(&r, &args),
        "notes.txt: 2 lines; no outline rule for this file type; read it by ranges\n\
        blob.rs: 2 lines; binary file; read it by ranges\n\
        big.rs: 2097153 lines; file above 4 MiB; read it by ranges\n"
    );
    assert_eq!(
        ok(&r, &["outline", "notes.txt", "--json"]),
        "{\"files\":[{\"path\":\"notes.txt\",\"language\":null,\"lines\":2,\"items\":[],\"more\":0,\"note\":\"no outline rule for this file type; read it by ranges\"}]}\n"
    );
}

#[test]
fn more_than_1_file_gives_1_object_in_the_order_of_the_paths() {
    let r = valve_repo();
    r.write("a.py", "def a():\n    pass\n");
    assert_eq!(
        ok(&r, &["outline", "a.py", "src/valve.rs"]),
        format!("a.py: python, 2 lines\n1-2 def a():\n{VALVE_TEXT}")
    );
    let json = ok(&r, &["outline", "a.py", "src/valve.rs", "--json"]);
    assert!(json.starts_with("{\"files\":[{\"path\":\"a.py\""), "{json}");
    assert!(
        json.contains("},{\"path\":\"src/valve.rs\",\"language\":\"rust\""),
        "{json}"
    );
}

#[test]
fn outline_reads_no_configuration() {
    let r = valve_repo();
    let mut outputs = Vec::new();
    for config in [
        format!("spec-dna = \"{VERSION}\"\nprofile = \"lite\"\n"),
        format!("spec-dna = \"{VERSION}\"\nprofile = \"standard\"\n"),
        // A file that no other command can read, with another pin.
        "spec-dna = \"0.1.0\"\n[[[\n".to_string(),
    ] {
        r.write("spec-dna.toml", &config);
        let (code, out, err) = r.run(&["outline", "src/valve.rs"]);
        outputs.push((code, out, err));
    }
    for got in outputs {
        assert_eq!(got, (0, VALVE_TEXT.to_string(), String::new()));
    }
}

#[test]
fn the_help_gives_the_command() {
    let r = Repo::empty();
    let help = ok(&r, &["outline", "--help"]);
    assert!(
        help.starts_with("usage: spec-dna outline <path>... [--json]\n"),
        "{help}"
    );
    assert!(help.contains("shell") && help.contains("YAML"), "{help}");
    assert!(
        ok(&r, &["--help"]).contains("outline <path>... [--json]"),
        "the list of all commands"
    );
}

/// #155: a shell script gives its functions, and the output stays short.
#[test]
fn a_shell_script_gives_its_functions_and_a_long_one_stays_short() {
    let r = Repo::new();
    r.write(
        "run.sh",
        "#!/bin/sh\nset -e\n\nstart() {\n  :\n}\n\nfunction stop {\n  :\n}\n",
    );
    assert_eq!(
        ok(&r, &["outline", "run.sh"]),
        "run.sh: shell, 10 lines\n1-2 (header)\n4-6 start()\n8-10 function stop\n"
    );
    let json = ok(&r, &["outline", "run.sh", "--json"]);
    assert!(json.contains("\"language\":\"shell\""), "{json}");
    assert!(
        json.contains("\"kind\":\"function\",\"name\":\"start\",\"text\":\"start()\""),
        "{json}"
    );
    // 1,000 functions: the output has the cap of 300 items and one more line.
    let long: String = (0..1000).map(|n| format!("f{n}() {{\n  :\n}}\n")).collect();
    r.write("long.sh", &long);
    let out = ok(&r, &["outline", "long.sh"]);
    assert_eq!(out.lines().count(), 1 + 300 + 1, "{out}");
    assert!(out.ends_with("700 more items\n"), "{out}");
    assert!(out.len() < 8_000, "{} bytes", out.len());
}

/// #155: a YAML file gives its top-level keys, and the jobs of a workflow.
#[test]
fn a_yaml_file_gives_its_keys_and_a_long_one_stays_short() {
    let r = Repo::new();
    r.write(
        ".github/workflows/ci.yml",
        "name: CI\non:\n  push:\njobs:\n  build:\n    runs-on: x\n  test:\n    runs-on: x\n",
    );
    assert_eq!(
        ok(&r, &["outline", ".github/workflows/ci.yml"]),
        ".github/workflows/ci.yml: yaml, 8 lines\n1-1 name:\n2-3 on:\n4-8 jobs:\n  5-6 build:\n  7-8 test:\n"
    );
    let json = ok(&r, &["outline", ".github/workflows/ci.yml", "--json"]);
    assert!(json.contains("\"language\":\"yaml\""), "{json}");
    assert!(
        json.contains("\"depth\":1,\"kind\":\"job\",\"name\":\"build\",\"text\":\"build:\""),
        "{json}"
    );
    // 10 keys with 5,000 lines of nested text give 10 lines.
    let mut big = String::new();
    for k in 0..10 {
        big.push_str(&format!("key{k}:\n"));
        for n in 0..500 {
            big.push_str(&format!("  item{n}: value{n}\n"));
        }
    }
    r.write("big.yaml", &big);
    let out = ok(&r, &["outline", "big.yaml"]);
    assert_eq!(out.lines().count(), 1 + 10, "{out}");
    // 1,000 top-level keys give the cap of 300 items.
    let many: String = (0..1000).map(|n| format!("k{n}: {n}\n")).collect();
    r.write("many.yml", &many);
    let out = ok(&r, &["outline", "many.yml"]);
    assert_eq!(out.lines().count(), 1 + 300 + 1, "{out}");
    assert!(out.ends_with("700 more items\n"), "{out}");
}

/// Guard: a file type with no rule still gives the note. The docs use TOML as
/// the example now, because YAML has a rule.
#[test]
fn a_toml_file_has_no_outline_rule() {
    let r = Repo::new();
    r.write("pumps.toml", "a = 1\n");
    assert_eq!(
        ok(&r, &["outline", "pumps.toml"]),
        "pumps.toml: 1 lines; no outline rule for this file type; read it by ranges\n"
    );
}
