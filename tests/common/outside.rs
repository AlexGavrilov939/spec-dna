//! A folder outside the repository, for the tests that prove that a command
//! writes through no symbolic link. The folder holds the file `keep.txt`, and
//! the file `victim.txt` (or the name that the test gives) when the test asks
//! for it. `link_file` and `link_dir` put a link to them into a repository.
//! `assert_untouched` fails if a name, the bytes or the modification time of a
//! file or of a folder below the folder changed. The folder itself counts too.
//! A command that writes through a link and puts the old text back changes the
//! time of the file. A command that makes an empty folder, or makes a
//! temporary file and removes it, changes the name or the time of a folder. So
//! the test sees each case. The names are example names only.

#![cfg(unix)]
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::SystemTime;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

pub struct Outside {
    pub dir: PathBuf,
    pub victim: PathBuf,
    before: Vec<(String, Vec<u8>, SystemTime)>,
}

impl Drop for Outside {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Outside {
    /// A new folder. `victim` is the text of `victim.txt`, or `None` for no such
    /// file (the target of a link that points to nothing).
    pub fn new(victim: Option<&str>) -> Outside {
        Outside::named("victim.txt", victim)
    }

    /// Like `new`, with the file `name` in place of `victim.txt`.
    pub fn named(name: &str, victim: Option<&str>) -> Outside {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("spec-dna-outside-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("keep.txt"), "kept\n").unwrap();
        let victim_path = dir.join(name);
        if let Some(text) = victim {
            std::fs::write(&victim_path, text).unwrap();
        }
        let mut o = Outside {
            dir,
            victim: victim_path,
            before: Vec::new(),
        };
        o.before = o.snapshot();
        o
    }

    /// The link `at` points to `victim.txt`. The parent folder is made.
    pub fn link_file(&self, at: &Path) {
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&self.victim, at).unwrap();
    }

    /// The link `at` points to the folder.
    pub fn link_dir(&self, at: &Path) {
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&self.dir, at).unwrap();
    }

    fn snapshot(&self) -> Vec<(String, Vec<u8>, SystemTime)> {
        let mut out = Vec::new();
        walk(&self.dir, &self.dir, &mut out);
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Fails if anything below the folder changed since `new`.
    pub fn assert_untouched(&self, what: &str) {
        let now = self.snapshot();
        let names =
            |v: &[(String, Vec<u8>, SystemTime)]| v.iter().map(|e| e.0.clone()).collect::<Vec<_>>();
        assert_eq!(
            names(&self.before),
            names(&now),
            "{what}: a file or a folder was made or removed outside the repository"
        );
        for (a, b) in self.before.iter().zip(&now) {
            assert_eq!(a.1, b.1, "{what}: `{}` changed outside the repository", a.0);
            assert_eq!(
                a.2, b.2,
                "{what}: `{}` was written outside the repository",
                a.0
            );
        }
    }
}

/// Records `dir` and each file and folder below it. The name of a folder ends
/// with `/`, and the name of `base` is `./`. A folder has no bytes. Its time
/// changes when a name is added to it or removed from it.
fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>, SystemTime)>) {
    let meta = std::fs::symlink_metadata(dir).unwrap();
    let name = match dir.strip_prefix(base).unwrap().display().to_string() {
        n if n.is_empty() => "./".to_string(),
        n => format!("{n}/"),
    };
    out.push((name, Vec::new(), meta.modified().unwrap()));
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        let meta = std::fs::symlink_metadata(&p).unwrap();
        if meta.is_dir() {
            walk(base, &p, out);
        } else {
            let name = p.strip_prefix(base).unwrap().display().to_string();
            let bytes = std::fs::read(&p).unwrap_or_default();
            out.push((name, bytes, meta.modified().unwrap()));
        }
    }
}
