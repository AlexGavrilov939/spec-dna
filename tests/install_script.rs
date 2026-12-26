//! Runs `install.sh` against a local release: a folder with an asset and
//! `SHA256SUMS`, read through a `file://` URL. The job `install` of
//! `.github/workflows/ci.yml` runs the script against the latest release.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sha2::{Digest, Sha256};

const VERSION: &str = "9.9.9";
const BINARY: &str = "#!/bin/sh\necho spec-dna 9.9.9\n";

struct Release {
    root: PathBuf,
}

impl Release {
    /// A release with the asset of `target`. `os` and `arch` are the answers of
    /// a fake `uname`, and `libc` is the answer of a fake `ldd`.
    fn new(name: &str, target: &str, os: &str, arch: &str, libc: &str) -> Release {
        let root =
            std::env::temp_dir().join(format!("spec-dna-install-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for d in ["release", "fake", "home"] {
            fs::create_dir_all(root.join(d)).unwrap();
        }
        let r = Release { root };
        let asset = format!("spec-dna-{VERSION}-{target}");
        fs::write(r.root.join("release").join(&asset), BINARY).unwrap();
        let sum: String = Sha256::digest(BINARY.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        r.sums(&format!(
            "{}  spec-dna-{VERSION}-other\n{sum}  {asset}\n",
            "0".repeat(64)
        ));
        r.fake(
            "uname",
            &format!("case $1 in -s) echo {os} ;; -m) echo {arch} ;; esac"),
        );
        r.fake("ldd", &format!("echo '{libc}'"));
        r
    }

    fn fake(&self, name: &str, body: &str) {
        let p = self.root.join("fake").join(name);
        fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn sums(&self, text: &str) {
        fs::write(self.root.join("release/SHA256SUMS"), text).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("install.sh");
        let path = format!(
            "{}:{}",
            self.root.join("fake").display(),
            std::env::var("PATH").unwrap()
        );
        Command::new("sh")
            .arg(script)
            .args(args)
            .env("PATH", path)
            .env("HOME", self.root.join("home"))
            .env_remove("XDG_DATA_HOME")
            .env_remove("SPEC_DNA_VERSIONS")
            .env(
                "SPEC_DNA_BASE_URL",
                format!("file://{}", self.root.join("release").display()),
            )
            .output()
            .expect("sh runs")
    }

    fn installed(&self) -> PathBuf {
        self.root.join("home/.local/bin/spec-dna")
    }
}

impl Drop for Release {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn linux(name: &str) -> Release {
    Release::new(
        name,
        "x86_64-unknown-linux-gnu",
        "Linux",
        "x86_64",
        "ldd (GNU libc) 2.39",
    )
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn it_installs_into_the_home_folder_and_says_what_it_did() {
    let r = linux("default");
    let out = r.run(&["--version", VERSION]);
    let all = text(&out);
    assert!(out.status.success(), "{all}");
    let ran = Command::new(r.installed()).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&ran.stdout), "spec-dna 9.9.9\n");
    for part in [
        "spec-dna 9.9.9 (x86_64-unknown-linux-gnu)",
        "SHA-256 agrees with SHA256SUMS",
        &r.installed().display().to_string(),
        "is not on your PATH",
        "gh attestation verify",
    ] {
        assert!(all.contains(part), "no `{part}` in:\n{all}");
    }
}

#[test]
fn it_takes_a_folder_and_a_version_with_v() {
    let r = linux("folder");
    let dir = r.root.join("a folder with spaces");
    let out = r.run(&["--version", "v9.9.9", "--dir", dir.to_str().unwrap()]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(dir.join("spec-dna").is_file());
    assert!(!r.installed().exists());
}

#[test]
fn a_wrong_sum_installs_nothing() {
    let r = linux("sum");
    r.sums(&format!(
        "{}  spec-dna-{VERSION}-x86_64-unknown-linux-gnu\n",
        "0".repeat(64)
    ));
    fs::create_dir_all(r.installed().parent().unwrap()).unwrap();
    fs::write(r.installed(), "the old binary").unwrap();
    let out = r.run(&["--version", VERSION]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("does not agree"), "{}", text(&out));
    assert_eq!(fs::read_to_string(r.installed()).unwrap(), "the old binary");
}

#[test]
fn an_asset_with_no_line_in_the_sums_installs_nothing() {
    let r = linux("line");
    r.sums("");
    let out = r.run(&["--version", VERSION]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("SHA256SUMS"), "{}", text(&out));
    assert!(!r.installed().exists());
}

#[test]
fn it_selects_the_target_of_the_platform() {
    for (name, target, os, arch, libc) in [
        ("mac-arm", "aarch64-apple-darwin", "Darwin", "arm64", ""),
        (
            "linux-arm",
            "aarch64-unknown-linux-gnu",
            "Linux",
            "aarch64",
            "ldd (GNU libc) 2.39",
        ),
        (
            "musl",
            "x86_64-unknown-linux-musl",
            "Linux",
            "x86_64",
            "musl libc (x86_64)",
        ),
    ] {
        let r = Release::new(name, target, os, arch, libc);
        let out = r.run(&["--version", VERSION]);
        assert!(out.status.success(), "{name}: {}", text(&out));
        assert!(text(&out).contains(target), "{name}: {}", text(&out));
    }
}

#[test]
fn an_unknown_platform_or_option_stops_before_a_download() {
    let r = Release::new("bsd", "none", "FreeBSD", "x86_64", "");
    let out = r.run(&["--version", VERSION]);
    assert!(!out.status.success());
    assert!(
        text(&out).contains("no binary for FreeBSD"),
        "{}",
        text(&out)
    );
    let out = linux("option").run(&["--sudo"]);
    assert!(!out.status.success());
    assert!(text(&out).contains("unknown option"), "{}", text(&out));
}

/// A `--dir` that holds a folder `spec-dna` would take the binary into that
/// folder.
#[test]
fn a_folder_in_the_place_of_the_binary_stops_the_install() {
    let r = linux("in-the-place");
    fs::create_dir_all(r.installed()).unwrap();
    let out = r.run(&["--version", VERSION]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("is a folder"), "{}", text(&out));
    assert_eq!(fs::read_dir(r.installed()).unwrap().count(), 0);
}

/// A binary of the wrong target does not start. The old binary stays.
#[test]
fn a_binary_that_does_not_start_installs_nothing() {
    let r = linux("no-start");
    let asset = format!("spec-dna-{VERSION}-x86_64-unknown-linux-gnu");
    let broken = "#!/no/such/loader\n";
    fs::write(r.root.join("release").join(&asset), broken).unwrap();
    let sum: String = Sha256::digest(broken.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    r.sums(&format!("{sum}  {asset}\n"));
    fs::create_dir_all(r.installed().parent().unwrap()).unwrap();
    fs::write(r.installed(), "the old binary").unwrap();
    let out = r.run(&["--version", VERSION]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("does not start"), "{}", text(&out));
    assert_eq!(fs::read_to_string(r.installed()).unwrap(), "the old binary");
    let left = fs::read_dir(r.installed().parent().unwrap()).unwrap();
    assert_eq!(left.count(), 1);
}

#[test]
fn a_folder_with_a_space_and_an_end_slash_gives_a_command_to_copy() {
    let r = linux("slash");
    let dir = r.root.join("a b");
    let given = format!("{}/", dir.display());
    let out = r.run(&["--version", VERSION, "--dir", &given]);
    let all = text(&out);
    assert!(out.status.success(), "{all}");
    assert!(
        all.contains(&format!(
            "gh attestation verify '{}/spec-dna'",
            dir.display()
        )),
        "{all}"
    );
    assert!(!all.contains("//spec-dna"), "{all}");
}

#[test]
fn a_mirror_needs_a_version() {
    let r = linux("mirror");
    let out = r.run(&[]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("give --version"), "{}", text(&out));
}

/// The folder of the versions that the script uses with no variable set.
fn versions(r: &Release) -> PathBuf {
    r.root.join("home/.local/share/spec-dna/versions")
}

/// Puts a binary that says `spec-dna <version>` where an install goes.
fn old_binary(r: &Release, version: &str) {
    let dir = r.root.join("home/.local/bin");
    fs::create_dir_all(&dir).unwrap();
    let p = dir.join("spec-dna");
    fs::write(&p, format!("#!/bin/sh\necho spec-dna {version}\n")).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn it_keeps_the_version_that_it_replaces_in_the_folder_of_the_versions() {
    let r = linux("keep");
    old_binary(&r, "9.8.7");
    let out = r.run(&["--version", VERSION]);
    let all = text(&out);
    assert!(out.status.success(), "{all}");
    let kept = versions(&r).join("9.8.7/bin/spec-dna");
    let ran = Command::new(&kept).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&ran.stdout), "spec-dna 9.8.7\n");
    assert!(all.contains(&kept.display().to_string()), "{all}");
    // The installed binary is the new one.
    let now = Command::new(r.installed()).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&now.stdout), "spec-dna 9.9.9\n");
}

#[test]
fn it_keeps_nothing_for_a_first_install_or_the_same_version() {
    let r = linux("keep-none");
    let out = r.run(&["--version", VERSION]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(!versions(&r).exists());
    // The second run replaces 9.9.9 with 9.9.9.
    let out = r.run(&["--version", VERSION]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(!versions(&r).exists());
    assert!(!text(&out).contains("kept"), "{}", text(&out));
}

#[test]
fn it_does_not_overwrite_a_copy_that_exists() {
    let r = linux("keep-exists");
    old_binary(&r, "9.8.7");
    let copy = versions(&r).join("9.8.7/bin/spec-dna");
    fs::create_dir_all(copy.parent().unwrap()).unwrap();
    fs::write(&copy, "mine").unwrap();
    let out = r.run(&["--version", VERSION]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(fs::read_to_string(&copy).unwrap(), "mine");
}

#[test]
fn a_folder_of_the_versions_that_it_cannot_write_does_not_stop_the_install() {
    let r = linux("keep-fail");
    old_binary(&r, "9.8.7");
    // A file where the folder of the versions should be.
    let share = r.root.join("home/.local/share");
    fs::create_dir_all(&share).unwrap();
    fs::write(share.join("spec-dna"), "a file").unwrap();
    let out = r.run(&["--version", VERSION]);
    assert!(out.status.success(), "{:?} {}", out.status, text(&out));
    let now = Command::new(r.installed()).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&now.stdout), "spec-dna 9.9.9\n");
}
