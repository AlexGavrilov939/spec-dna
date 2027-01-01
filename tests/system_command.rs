//! Integration tests of the key `[system] command` (ADR 0064, change 2). The
//! spec of the change is the list of rules: each test names its rule. A fake
//! LikeC4 (a shell script) stands in for the program, so no test needs Node.
//! One test runs the real `npx` against a `devEngines` that it refuses.

#![cfg(unix)]

mod common;

use common::*;
use std::path::{Path, PathBuf};

const BODY: &str = r#"{"projectId":"default","elements":{"shop":{"id":"shop","kind":"system","title":"Shop"},"shop.api":{"id":"shop.api","kind":"container","title":"API"},"shop.db":{"id":"shop.db","kind":"container","title":"DB"}},"relations":{"r1":{"id":"r1","source":{"model":"shop.api"},"target":{"model":"shop.db"},"title":"reads"}}}"#;
const MODEL: &str = "model {\n  shop = system 'Shop'\n}\n";
const PIN: &str = "likec4 = \"1.62.0\"\n";

/// The text that `npx` prints when the project pins another Node version.
const EBAD: &str = "npm error code EBADDEVENGINES";

/// The script of a fake LikeC4 that logs `<name> <command>` for each start in
/// `log`. `validate` exits with 0. `export json --skip-layout -o <file> <model>`
/// writes `BODY` to `<file>`.
fn fake_script(name: &str, log: &Path) -> String {
    format!(
        "#!/bin/sh\necho \"{name} $1 $(pwd -P)\" >> '{log}'\ncase \"$1\" in\n    validate) exit 0 ;;\n    export) printf '%s' '{BODY}' > \"$5\"; exit 0 ;;\nesac\nexit 9\n",
        log = log.display()
    )
}

/// The script of a fake `npx` that runs the fake LikeC4 after its 2 arguments.
/// It logs the start as `npx`.
fn fake_npx(log: &Path, ok: &Path) -> String {
    format!(
        "#!/bin/sh\necho \"npx $2\" >> '{log}'\nshift 2\nexec '{ok}' \"$@\"\n",
        log = log.display(),
        ok = ok.display()
    )
}

/// A fake `npx` that prints `text` to the standard error (or to the standard
/// output), fails the command `fail_on`, and succeeds with the other one.
fn failing_npx(text: &str, to_stdout: bool, fail_on: &str) -> String {
    let redirect = if to_stdout { "" } else { " >&2" };
    format!(
        "#!/bin/sh\nshift 2\nif [ \"$1\" = {fail_on} ]; then echo 'first line'{redirect}; echo '{text}'{redirect}; exit 1; fi\nif [ \"$1\" = export ]; then printf '%s' '{BODY}' > \"$5\"; fi\nexit 0\n"
    )
}

fn config(system: &str) -> String {
    format!("profile = \"standard\"\n\n{system}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n")
}

struct Tree {
    repo: Repo,
    /// A folder outside the tree: the fake programs and their log are there.
    home: Repo,
}

/// A committed tree with one source. `system` is the text of the table.
fn tree_with(system: &str) -> Tree {
    tree_in(Repo::empty(), system)
}

/// Like `tree_with`, with the folder `home` outside the tree.
fn tree_in(home: Repo, system: &str) -> Tree {
    let repo = Repo::with_config(&config(system));
    repo.write("docs/system/model.c4", MODEL);
    repo.write("src/a.rs", "fn a() {}\n");
    repo.commit("base");
    Tree { repo, home }
}

/// A fake LikeC4 called `name` in the folder `dir` of `home`. It logs to
/// `home/log`.
fn fake_in(home: &Path, dir: &str, name: &str) -> PathBuf {
    stub_bin(&home.join(dir), name, &fake_script(name, &home.join("log")))
}

/// The folder of a fake `npx` in `home`. It runs a fake LikeC4 `npx-ok`.
fn npx_in(home: &Path) -> PathBuf {
    let ok = fake_in(home, "npxbin", "npx-ok");
    let dir = home.join("npxbin");
    stub_bin(&dir, "npx", &fake_npx(&home.join("log"), &ok));
    dir
}

/// A tree with the table `[system]`, the pin and the lines `extra`.
fn tree(extra: &str) -> Tree {
    tree_with(&format!("[system]\n{PIN}{extra}"))
}

impl Tree {
    fn log_path(&self) -> PathBuf {
        self.home.dir.join("log")
    }

    fn fake(&self, dir: &str, name: &str) -> PathBuf {
        fake_in(&self.home.dir, dir, name)
    }

    fn npx_dir(&self) -> PathBuf {
        npx_in(&self.home.dir)
    }

    fn log(&self) -> Vec<String> {
        std::fs::read_to_string(self.log_path())
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn reset_log(&self) {
        let _ = std::fs::remove_file(self.log_path());
    }

    /// The names in the log, in order: one for each start of a program.
    fn names(&self) -> Vec<String> {
        let words = |l: &String| l.split(' ').take(2).collect::<Vec<_>>().join(" ");
        self.log().iter().map(words).collect()
    }

    /// Runs the binary with the variable `SPEC_DNA_LIKEC4` removed, unless `env`
    /// sets it, and with `PATH` that starts with `path`.
    fn run(&self, args: &[&str], env: Option<&Path>, path: Option<&Path>) -> (i32, String, String) {
        let mut set: Vec<(&str, String)> = Vec::new();
        if let Some(e) = env {
            set.push(("SPEC_DNA_LIKEC4", e.to_str().unwrap().to_string()));
        }
        if let Some(p) = path {
            set.push(("PATH", path_with(p)));
        }
        let set: Vec<(&str, &str)> = set.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let remove: &[&str] = if env.is_some() {
            &[]
        } else {
            &["SPEC_DNA_LIKEC4"]
        };
        self.repo.run_env(args, &set, remove)
    }

    fn build(&self, env: Option<&Path>, path: Option<&Path>) -> (i32, String, String) {
        self.run(&["system", "build"], env, path)
    }

    fn stamp(&self, key: &str) -> String {
        let text = self.repo.read(".spec-dna/system.json.stamp");
        let found = text
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{key} ")));
        found
            .unwrap_or_else(|| panic!("no `{key}` in {text}"))
            .into()
    }
}

/// Runs the binary with `cwd` as its working directory. The environment is
/// that of `Repo::run_env`.
fn run_at(repo: &Repo, cwd: &Path, args: &[&str]) -> (i32, String, String) {
    let out = std::process::Command::new(BIN)
        .args(args)
        .current_dir(cwd)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "user.useConfigOnly")
        .env("GIT_CONFIG_VALUE_0", "true")
        .env("SPEC_DNA_VERSIONS", repo.dir.join(".no-versions"))
        .env_remove("SPEC_DNA_DISPATCHED")
        .env_remove("SPEC_DNA_LIKEC4")
        .output()
        .expect("binary runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn rule_1_a_bad_key_is_an_error_with_exit_code_3() {
    let cases = [
        ("command = 1", "`system.command` must be a string"),
        ("command = true", "`system.command` must be a string"),
        ("command = [\"a\"]", "`system.command` must be a string"),
        ("command = \"\"", "`system.command`"),
        ("command = \"a\\nb\"", "`system.command`"),
        ("command = \"a\\rb\"", "`system.command`"),
        ("command = \"a\\u0000b\"", "`system.command`"),
    ];
    for (line, message) in cases {
        let t = tree(&format!("{line}\n"));
        let (code, out, err) = t.build(None, None);
        assert_eq!(code, 3, "{line}: {out}{err}");
        assert!(err.contains(message), "{line}: {err}");
        assert!(t.log().is_empty(), "{line}");
        // The other commands read the same table.
        let (code, _, err) = t.repo.run(&["check"]);
        assert_eq!(code, 3, "{line}: {err}");
        assert!(err.contains(message), "{line}: {err}");
    }
}

#[test]
fn rule_1_a_good_key_is_read_by_check_and_needs_the_pin_for_a_build() {
    let t = tree("command = \"tools/likec4\"\n");
    assert_eq!(t.repo.run(&["check"]).0, 0);
    let t = tree_with("[system]\ncommand = \"likec4\"\n");
    assert_eq!(t.repo.run(&["check"]).0, 0);
    let (code, _, err) = t.build(None, None);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("`[system] likec4`"), "{err}");
}

#[test]
fn rule_1_init_reconfigure_keeps_the_key() {
    for table in [
        "[system]\nlikec4 = \"1.62.0\"\ncommand = \"tools/likec4\"\n",
        "system = { likec4 = \"1.62.0\", command = \"tools/likec4\" }\n",
        "system.likec4 = \"1.62.0\"\nsystem.command = \"tools/likec4\"\n",
    ] {
        let t = tree_with(table);
        let (code, out, err) = t.repo.run(&["init", "--reconfigure", "--non-interactive"]);
        assert_eq!(code, 0, "{table}: {out}{err}");
        let text = t.repo.read("spec-dna.toml");
        assert!(text.contains("\"tools/likec4\""), "{table}: {text}");
        let (code, _, err) = t.repo.run(&["check"]);
        assert_eq!(code, 0, "{table}: {err}");
    }
}

#[test]
fn rule_2_the_variable_beats_the_key_and_the_key_beats_npx() {
    let home = Repo::empty();
    let key = fake_in(&home.dir, "key", "key-prog");
    let t = tree_in(
        home,
        &format!("[system]\n{PIN}command = '{}'\n", key.display()),
    );
    let env = t.fake("env", "env-prog");
    let npx = t.npx_dir();
    // The variable, the key and `npx` all exist.
    let (code, out, err) = t.build(Some(&env), Some(&npx));
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(t.names(), ["env-prog validate", "env-prog export"]);
    // The key and `npx` exist.
    t.reset_log();
    let (code, out, err) = t.build(None, Some(&npx));
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(t.names(), ["key-prog validate", "key-prog export"]);
    assert!(key.exists());
    // The stamp holds the version of the table, whichever program runs.
    assert_eq!(t.stamp("likec4"), "1.62.0");
    // Only `npx` exists.
    let t = tree("");
    let npx = t.npx_dir();
    let (code, out, err) = t.build(None, Some(&npx));
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        t.names(),
        [
            "npx likec4@1.62.0",
            "npx-ok validate",
            "npx likec4@1.62.0",
            "npx-ok export"
        ]
    );
    assert_eq!(t.stamp("likec4"), "1.62.0");
}

#[test]
fn rule_2_the_check_uses_the_same_order() {
    let home = Repo::empty();
    let key = fake_in(&home.dir, "key", "key-prog");
    let t = tree_in(
        home,
        &format!("[system]\n{PIN}command = '{}'\n", key.display()),
    );
    let env = t.fake("env", "env-prog");
    let npx = t.npx_dir();
    let (code, out, err) = t.build(Some(&env), Some(&npx));
    assert_eq!(code, 0, "{out}{err}");
    assert!(key.exists());
    let check = |env: Option<&Path>| t.run(&["system", "build", "--check"], env, Some(&npx));
    for (env, expected) in [(Some(env.as_path()), "env-prog"), (None, "key-prog")] {
        t.reset_log();
        let (code, out, err) = check(env);
        assert_eq!(code, 0, "{out}{err}");
        let (v, e) = (format!("{expected} validate"), format!("{expected} export"));
        assert_eq!(t.names(), [v, e]);
    }
    // With no key, `--check` starts `npx`.
    let t = tree("");
    let npx = t.npx_dir();
    assert_eq!(t.build(None, Some(&npx)).0, 0);
    t.reset_log();
    let (code, out, err) = t.run(&["system", "build", "--check"], None, Some(&npx));
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        t.names(),
        [
            "npx likec4@1.62.0",
            "npx-ok validate",
            "npx likec4@1.62.0",
            "npx-ok export"
        ]
    );
}

#[test]
fn rule_3_a_value_with_a_slash_is_a_path_from_the_root() {
    let t = tree("command = \"tools/likec4\"\n");
    t.repo.write("tools/.keep", "");
    let script = fake_script("rel", &t.log_path());
    stub_bin(&t.repo.dir.join("tools"), "likec4", &script);
    let root = std::fs::canonicalize(&t.repo.dir).unwrap();
    // From the root, and from a folder where the same relative path is no file.
    for cwd in [t.repo.dir.clone(), t.repo.dir.join("docs/system")] {
        t.reset_log();
        let (code, out, err) = run_at(&t.repo, &cwd, &["system", "build"]);
        assert_eq!(code, 0, "{}: {out}{err}", cwd.display());
        // The program starts in the root of the repository.
        let log = t.log();
        assert_eq!(log.len(), 2, "{log:?}");
        assert_eq!(log[0], format!("rel validate {}", root.display()));
        assert_eq!(log[1], format!("rel export {}", root.display()));
    }
    // `./` gives the same path.
    let t = tree("command = \"./tools/likec4\"\n");
    stub_bin(
        &t.repo.dir.join("tools"),
        "likec4",
        &fake_script("dot", &t.log_path()),
    );
    let (code, out, err) = run_at(&t.repo, &t.repo.dir.join("docs"), &["system", "build"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(t.names(), ["dot validate", "dot export"]);
}

#[test]
fn rule_3_an_absolute_path_and_a_bare_name_are_programs() {
    let home = Repo::empty();
    let log = home.dir.join("log");
    let abs = stub_bin(&home.dir.join("abs"), "likec4", &fake_script("abs", &log));
    let t = tree(&format!("command = '{}'\n", abs.display()));
    let (code, out, err) = t.build(None, None);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        std::fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(|l| l.split(' ').take(2).collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>(),
        ["abs validate", "abs export"]
    );
    // A name with no `/` is searched on the path.
    let t = tree("command = \"shop-likec4\"\n");
    let bin = t.home.dir.join("bin");
    stub_bin(&bin, "shop-likec4", &fake_script("named", &t.log_path()));
    let (code, out, err) = t.build(None, Some(&bin));
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(t.names(), ["named validate", "named export"]);
    // A name that the path does not have cannot start.
    let t = tree("command = \"shop-likec4\"\n");
    let (code, out, err) = t.build(None, None);
    assert_eq!((code, out.as_str()), (4, ""), "{err}");
}

#[test]
fn rule_3_the_program_gets_the_arguments_of_likec4() {
    let t = tree("command = \"shop-likec4\"\n");
    let bin = t.home.dir.join("bin");
    let args = t.home.dir.join("args");
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\ncase \"$1\" in export) printf '%s' '{BODY}' > \"$5\" ;; esac\nexit 0\n",
        args.display()
    );
    stub_bin(&bin, "shop-likec4", &script);
    let (code, out, err) = t.build(None, Some(&bin));
    assert_eq!(code, 0, "{out}{err}");
    let text = std::fs::read_to_string(&args).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "validate docs/system");
    let prefix = "export json --skip-layout -o ";
    assert!(lines[1].starts_with(prefix), "{text}");
    let tail = &lines[1][prefix.len()..];
    let (file, model) = tail.split_once(' ').unwrap();
    assert!(Path::new(file).is_absolute(), "{text}");
    assert_eq!(model, "docs/system");
}

#[test]
fn rule_3_the_value_is_no_command_line() {
    // A value with a space is 1 program name. The name `shop` and the name
    // `a` exist on the path, and they must not start.
    for (value, spy_names) in [
        ("shop-likec4 --x", vec!["shop-likec4"]),
        ("a;b", vec!["a", "b"]),
        ("a && b", vec!["a", "b"]),
        ("a | b", vec!["a", "b"]),
        ("$(a)", vec!["a"]),
        ("a b", vec!["a", "b"]),
    ] {
        let t = tree(&format!("command = '{value}'\n"));
        let bin = t.home.dir.join("bin");
        for name in &spy_names {
            stub_bin(&bin, name, &fake_script(name, &t.log_path()));
        }
        let (code, out, err) = t.build(None, Some(&bin));
        assert_eq!((code, out.as_str()), (4, ""), "{value}: {err}");
        assert!(err.contains(&format!("cannot start `{value}`")), "{err}");
        assert!(err.contains("`[system] command`"), "{value}: {err}");
        assert!(t.log().is_empty(), "{value}: {:?}", t.log());
    }
    // A program whose name has a space runs: the value is 1 name.
    let t = tree("command = \"shop likec4\"\n");
    let bin = t.home.dir.join("bin");
    stub_bin(&bin, "shop likec4", &fake_script("spaced", &t.log_path()));
    let (code, out, err) = t.build(None, Some(&bin));
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(t.names(), ["spaced validate", "spaced export"]);
}

#[test]
fn rule_3_a_program_that_cannot_start_names_its_source() {
    // The key with a path, with a name and with a file that is no program.
    for value in ["tools/missing", "/nonexistent/likec4", "no-such-likec4-xyz"] {
        let t = tree(&format!("command = '{value}'\n"));
        t.repo.write(".spec-dna/system.json", "old export");
        t.repo.write(".spec-dna/system.json.stamp", "old stamp");
        let (code, out, err) = t.build(None, None);
        assert_eq!((code, out.as_str()), (4, ""), "{value}: {err}");
        assert!(
            err.contains(&format!("cannot start `{value}`")),
            "{value}: {err}"
        );
        assert!(err.contains("`[system] command`"), "{value}: {err}");
        assert!(!err.contains("SPEC_DNA_LIKEC4"), "{value}: {err}");
        assert_eq!(t.repo.read(".spec-dna/system.json"), "old export");
        assert_eq!(t.repo.read(".spec-dna/system.json.stamp"), "old stamp");
    }
    // A file that is no executable.
    let t = tree("command = \"tools/plain\"\n");
    t.repo.write("tools/plain", "not a program\n");
    let (code, out, err) = t.build(None, None);
    assert_eq!((code, out.as_str()), (4, ""), "{err}");
    assert!(err.contains("`[system] command`"), "{err}");
    // The variable names itself, also when the key exists.
    let (code, out, err) = t.build(Some(Path::new("/nonexistent/likec4")), None);
    assert_eq!((code, out.as_str()), (4, ""), "{err}");
    assert!(
        err.contains("cannot start `/nonexistent/likec4`")
            && err.contains("SPEC_DNA_LIKEC4")
            && !err.contains("[system] command"),
        "{err}"
    );
    // An empty variable is a program that cannot start, as in 0.12.0.
    let (code, _, err) = t
        .repo
        .run_env(&["system", "build"], &[("SPEC_DNA_LIKEC4", "")], &[]);
    assert_eq!(code, 4, "{err}");
    assert!(err.contains("SPEC_DNA_LIKEC4"), "{err}");
}

#[test]
fn rule_3_a_check_that_cannot_start_the_key_exits_with_4() {
    let t = tree("command = \"tools/gone\"\n");
    let ok = t.fake("ok", "ok-prog");
    // Build with the variable, then check with the key only.
    let (code, out, err) = t.build(Some(&ok), None);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = t.run(&["system", "build", "--check"], None, None);
    assert_eq!((code, out.as_str()), (4, ""), "{err}");
    assert!(err.contains("`[system] command`"), "{err}");
}

#[test]
fn rule_4_a_refusal_of_npx_gets_the_message_after_the_output() {
    for (to_stdout, fail_on) in [(false, "validate"), (true, "validate"), (false, "export")] {
        let t = tree("");
        let bin = t.home.dir.join("bin");
        stub_bin(&bin, "npx", &failing_npx(EBAD, to_stdout, fail_on));
        let (code, out, err) = t.build(None, Some(&bin));
        let label = format!("stdout {to_stdout}, {fail_on}");
        assert_eq!(code, 1, "{label}: {out}{err}");
        assert_eq!(out, "", "{label}");
        let at_npx = err.find(EBAD);
        let at_message = err.find("`[system] command`");
        let (Some(a), Some(b)) = (at_npx, at_message) else {
            panic!("{label}: {err}");
        };
        assert!(a < b, "{label}: the message is after the output: {err}");
        assert_eq!(err.matches("`[system] command`").count(), 1, "{err}");
        // The message names the cause and the fix.
        let message = &err[err.find("spec-dna: note:").expect("a note")..];
        assert!(message.contains("`npx`"), "{label}: {err}");
        assert!(message.contains("Node"), "{label}: {err}");
        assert!(err.contains("EBADDEVENGINES"), "{err}");
        // The failed run changed nothing.
        assert!(!t.repo.dir.join(".spec-dna/system.json").exists());
    }
}

#[test]
fn rule_4_the_check_gets_the_same_message() {
    let t = tree("");
    let npx = t.npx_dir();
    assert_eq!(t.build(None, Some(&npx)).0, 0);
    let bin = t.home.dir.join("bin");
    stub_bin(&bin, "npx", &failing_npx(EBAD, false, "validate"));
    let (code, out, err) = t.run(&["system", "build", "--check"], None, Some(&bin));
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains(EBAD) && err.contains("`[system] command`"),
        "{err}"
    );
}

#[test]
fn rule_4_no_message_for_another_runner_or_another_output() {
    let plain = "npm error code E404";
    // The runner is the variable or the key: the same text gets no message.
    let t = tree("command = \"shop-likec4\"\n");
    let bin = t.home.dir.join("bin");
    let script = format!("#!/bin/sh\necho '{EBAD}' >&2\nexit 1\n",);
    stub_bin(&bin, "shop-likec4", &script);
    let (code, _, err) = t.build(None, Some(&bin));
    assert_eq!(code, 1, "{err}");
    assert!(err.contains(EBAD), "{err}");
    assert!(!err.contains("refused"), "{err}");
    assert_eq!(err.matches("[system] command").count(), 0, "{err}");
    let env = stub_bin(&t.home.dir.join("env"), "likec4", &script);
    let (code, _, err) = t.build(Some(&env), Some(&bin));
    assert_eq!(code, 1, "{err}");
    assert!(err.contains(EBAD), "{err}");
    assert_eq!(err.matches("[system] command").count(), 0, "{err}");
    // `npx` is the runner, and it fails with another text.
    let t = tree("");
    let bin = t.home.dir.join("bin");
    stub_bin(&bin, "npx", &failing_npx(plain, false, "validate"));
    let (code, _, err) = t.build(None, Some(&bin));
    assert_eq!(code, 1, "{err}");
    assert!(err.contains(plain), "{err}");
    assert_eq!(err.matches("[system] command").count(), 0, "{err}");
    assert!(!err.contains("EBADDEVENGINES"), "{err}");
    // `npx` prints the text and the run succeeds: no message.
    let script = format!(
        "#!/bin/sh\necho '{EBAD}' >&2\nshift 2\nif [ \"$1\" = export ]; then printf '%s' '{BODY}' > \"$5\"; fi\nexit 0\n"
    );
    stub_bin(&bin, "npx", &script);
    let (code, out, err) = t.build(None, Some(&bin));
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(err.matches("[system] command").count(), 0, "{err}");
}

#[test]
fn rule_5_the_message_of_a_failed_start_of_npx_is_that_of_0_12_0() {
    // With no key, the message of a failed start is that of 0.12.0.
    let t = tree("");
    let empty = t.home.dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let usr = Path::new("/usr/bin");
    if !usr.join("git").exists() || usr.join("npx").exists() {
        eprintln!("skipped: /usr/bin has no `git`, or it has an `npx`");
        return;
    }
    let both = std::env::join_paths([empty.as_path(), usr]).unwrap();
    let (code, _, err) = t.repo.run_env(
        &["system", "build"],
        &[("PATH", both.to_str().unwrap())],
        &["SPEC_DNA_LIKEC4"],
    );
    assert_eq!(code, 4, "{err}");
    assert!(
        err.contains("cannot start `npx --yes likec4@1.62.0`"),
        "{err}"
    );
    assert!(err.contains("SPEC_DNA_LIKEC4"), "{err}");
}

/// The real `npx` refuses a project with a `devEngines` that the Node of the
/// machine fails. The refusal needs no network.
#[test]
fn rule_4_the_real_npx_refusal_gets_the_message() {
    let on_path = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join("npx").is_file()))
        .unwrap_or(false);
    if !on_path {
        eprintln!("skipped: `npx` is not on PATH");
        return;
    }
    let t = tree("");
    t.repo.write(
        "package.json",
        r#"{"name":"shop","private":true,"devEngines":{"runtime":{"name":"node","version":"^12.0.0","onFail":"error"}}}"#,
    );
    // Offline, a `npm` that does not read `devEngines` fails at once and loads nothing.
    let (code, out, err) = t.repo.run_env(
        &["system", "build"],
        &[("npm_config_offline", "true")],
        &["SPEC_DNA_LIKEC4"],
    );
    if !err.contains("EBADDEVENGINES") {
        // An old `npm` does not read `devEngines`.
        eprintln!("skipped: this `npx` does not refuse the `devEngines`: {code} {err}");
        return;
    }
    assert_eq!(code, 1, "{out}{err}");
    let (a, b) = (
        err.find("EBADDEVENGINES").unwrap(),
        err.rfind("`[system] command`"),
    );
    let b = b.unwrap_or_else(|| panic!("no message: {err}"));
    assert!(a < b, "{err}");
    assert!(!t.repo.dir.join(".spec-dna/system.json").exists());
}
