//! The run of `init --reconfigure` in a scratch copy of the base tree, for SD503
//! (ADR 0061). The copy holds the tracked files of the base commit and the
//! `spec-dna.toml` of the head. The run is a process of this binary, so `check`
//! and `init` use one code path. The copy is in the temporary folder of the
//! system, and it is removed when the value is dropped. Nothing is written in
//! the repository.

use crate::repo::Repo;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The git variables that a git hook sets. A command of the copy must not read them.
const GIT_ENV: [&str; 5] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_PREFIX",
    "GIT_OBJECT_DIRECTORY",
];

/// The scratch copy after the run.
pub struct Generated {
    dir: PathBuf,
}

impl Drop for Generated {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn first_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("no message")
        .trim()
        .to_string()
}

/// Runs `program` in `dir`. The error is the first line of its message.
fn run(program: &Path, dir: &Path, args: &[&str], env: &[(&str, &Path)]) -> Result<(), String> {
    let mut c = Command::new(program);
    c.args(args)
        .envs(env.iter().copied())
        .current_dir(dir)
        .stdin(Stdio::null())
        .env("LC_ALL", "C");
    for v in GIT_ENV {
        c.env_remove(v);
    }
    let out = c
        .output()
        .map_err(|e| format!("cannot run {}: {e}", program.display()))?;
    if out.status.success() {
        return Ok(());
    }
    let msg = if out.stderr.is_empty() {
        &out.stdout
    } else {
        &out.stderr
    };
    Err(first_line(msg))
}

impl Generated {
    /// Makes the copy of `base`, puts `head_config` in it and runs
    /// `init --reconfigure --non-interactive`. The error says why there is no result.
    pub fn new(repo: &Repo, base: &str, head_config: &str) -> Result<Generated, String> {
        let commit = repo
            .git
            .commit(base)
            .ok_or_else(|| format!("git cannot read the base `{base}`"))?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir =
            std::env::temp_dir().join(format!("spec-dna-generated-{}-{stamp}", std::process::id()));
        // The value owns the folder from here: an error removes it.
        let copy = Generated { dir };
        let git = Path::new("git");
        let root = repo.root.to_string_lossy().into_owned();
        let to = copy.dir.to_string_lossy().into_owned();
        run(
            git,
            &repo.root,
            &["clone", "-q", "--shared", "--no-checkout", &root, &to],
            &[],
        )?;
        run(
            git,
            &copy.dir,
            &[
                "-c",
                "core.hooksPath=/dev/null",
                "checkout",
                "-q",
                "--detach",
                &commit,
            ],
            &[],
        )?;
        // The old harness of the run is the harness of the base.
        let old = copy.dir.join(".git").join("spec-dna-base.toml");
        let _ = std::fs::copy(copy.dir.join(crate::config::FILE_NAME), &old);
        std::fs::write(copy.dir.join(crate::config::FILE_NAME), head_config)
            .map_err(|e| format!("cannot write the configuration: {e}"))?;
        let exe = std::env::current_exe().map_err(|e| format!("no path of the binary: {e}"))?;
        run(
            &exe,
            &copy.dir,
            &["init", "--reconfigure", "--non-interactive", "--no-cache"],
            &[(crate::init::OLD_CONFIG_ENV, &old)],
        )
        .map_err(|e| format!("`init --reconfigure` stopped: {e}"))?;
        Ok(copy)
    }

    /// The bytes of a file after the run, or `None` if the run left no file.
    pub fn state(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(self.dir.join(path)).ok()
    }
}

/// A text with `\r\n` read as `\n`, so a working tree with CRLF compares equal.
pub fn same_bytes(a: &Option<Vec<u8>>, b: &Option<Vec<u8>>) -> bool {
    let norm = |v: &Vec<u8>| {
        let mut out = Vec::with_capacity(v.len());
        for (i, c) in v.iter().enumerate() {
            if !(*c == b'\r' && v.get(i + 1) == Some(&b'\n')) {
                out.push(*c);
            }
        }
        out
    };
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => norm(a) == norm(b),
        _ => false,
    }
}
