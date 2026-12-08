//! This module accesses git through the commands of the git CLI (ADR 0002, git
//! access decision). Every command runs with `GIT_OPTIONAL_LOCKS=0`, so that a
//! read never writes the index of the repository. No command uses the network.
//!
//! This module uses only `std`. `tests/git_lifecycle.rs` compiles it as a
//! module of its own, because the crate has no library.
//!
//! A shallow clone has fewer commits than the full repository. For a path, the
//! oldest commit that the clone has (the boundary commit) shows each of its
//! files as added. Thus `last_touch` in a shallow clone gives a date that is
//! the same as the date of the full repository or later. A shallow clone can
//! hide a stale change, but it never reports a false one. `deleted_intents`
//! and `added_intents` can miss a commit that the clone does not have. They
//! never give an entry that the full repository does not have.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Git {
    root: PathBuf,
    /// True for `check --staged`: the head tree is the git index, not the
    /// working tree. The readers of the head tree then use `--cached` and
    /// never read untracked files.
    staged: bool,
    /// The commit that is the head tree, for `classify --head`. With it, the
    /// readers of the head tree read this commit and not the working tree, and
    /// `HEAD` is no part of the reads (see [`Git::at_commit`]).
    head: Option<String>,
    /// The reads of [`Git::plan_anchor`] and [`Git::base_line_from`] on a base
    /// commit. The history of a commit does not change, so the clones of one
    /// repository share them.
    memo: Arc<Mutex<Memo>>,
}

#[derive(Default)]
struct Memo {
    /// The anchor of a plan on the base line, by base commit and plan path.
    anchors: HashMap<(String, String), Anchor>,
    /// The base line from an anchor, by anchor commit and base commit.
    lines: HashMap<(String, String), PathLog>,
}

/// Each commit with the paths that it changes.
type PathLog = Vec<(String, Vec<String>)>;

/// A tree entry: path, object id, and whether it is a submodule.
pub type Entry = (String, String, bool);

/// The commit that added a plan ([`Git::plan_anchor`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub commit: String,
    /// Its first parent, or `None` for a root commit.
    pub parent: Option<String>,
    /// True if the commit is a commit of the first-parent line of the base,
    /// because the tree of the base has the plan.
    pub on_base: bool,
}

/// One hunk of a diff with no context line: `@@ -a,b +c,d @@`. For a side with
/// 0 lines, git gives the line before the place of the change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub old_start: u64,
    pub old_len: u64,
    pub new_start: u64,
    pub new_len: u64,
    /// The lines that the hunk removes and adds, with no `-` or `+`.
    pub texts: Vec<String>,
}

impl Hunk {
    /// The first line of the old side that the hunk changes, or, for an insert,
    /// the line before which it inserts. The hunk takes the place of the
    /// `old_len` lines from this line.
    pub fn old_first(&self) -> u64 {
        self.old_start + u64::from(self.old_len == 0)
    }

    /// The same for the new side.
    pub fn new_first(&self) -> u64 {
        self.new_start + u64::from(self.new_len == 0)
    }
}

/// The diff of one path between 2 commits ([`Git::line_diffs`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineDiff {
    /// A text file that both sides have, with its hunks. A change of the mode
    /// alone gives no hunk.
    Lines(Vec<Hunk>),
    /// One side has no file at the path, or the type of the file changed.
    AddedOrDeleted,
    Binary,
    /// No hunk of the path reads: git writes its name in quotes, or a header
    /// has a form that this module does not know.
    Unnamed,
}

/// True if git writes `path` as it is in the header of a diff, with
/// `core.quotePath` off.
fn plain_name(path: &str) -> bool {
    !path
        .bytes()
        .any(|b| b < 0x20 || b == 0x7f || b == b'"' || b == b'\\')
}

/// The range `a[,b]` of one side of a hunk header. With no `,b`, b is 1.
fn hunk_side(text: &str) -> Option<(u64, u64)> {
    match text.split_once(',') {
        Some((a, b)) => Some((a.parse().ok()?, b.parse().ok()?)),
        None => Some((text.parse().ok()?, 1)),
    }
}

/// The hunk of a header line `@@ -a,b +c,d @@ <text>`.
fn hunk_header(line: &str) -> Option<Hunk> {
    let rest = line.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_once(" +")?;
    let (new, _) = rest.split_once(" @@")?;
    let (old_start, old_len) = hunk_side(old)?;
    let (new_start, new_len) = hunk_side(new)?;
    Some(Hunk {
        old_start,
        old_len,
        new_start,
        new_len,
        texts: Vec::new(),
    })
}

/// Reads the output of `git diff -U0 --no-renames` for `paths`. A path that the
/// output does not name has no entry. A section of another path is skipped. A
/// line of the content starts with `+`, `-` or `\`, so it is no header.
fn read_line_diffs(text: &str, paths: &[String]) -> HashMap<String, LineDiff> {
    // Git adds a tab after a name with a space in the `---` and `+++` lines
    // only, not in the `diff --git` line.
    let headers: HashMap<String, &String> = paths
        .iter()
        .map(|p| (format!("diff --git a/{p} b/{p}"), p))
        .collect();
    let mut out: HashMap<String, LineDiff> = HashMap::new();
    let mut at: Option<&String> = None;
    for line in text.split('\n') {
        if line.starts_with("diff --git ") {
            at = headers.get(line).copied();
            if let Some(p) = at {
                // 2 sections of one path: the type of the file changed.
                match out.get_mut(p) {
                    Some(entry) => *entry = LineDiff::AddedOrDeleted,
                    None => {
                        out.insert(p.clone(), LineDiff::Lines(Vec::new()));
                    }
                }
            }
            continue;
        }
        let Some(entry) = at.and_then(|p| out.get_mut(p)) else {
            continue;
        };
        if line.starts_with("new file mode ") || line.starts_with("deleted file mode ") {
            *entry = LineDiff::AddedOrDeleted;
        } else if line.starts_with("Binary files ") {
            if *entry != LineDiff::AddedOrDeleted {
                *entry = LineDiff::Binary;
            }
        } else if let LineDiff::Lines(hunks) = entry {
            if line.starts_with("@@ ") {
                match hunk_header(line) {
                    Some(h) => hunks.push(h),
                    None => *entry = LineDiff::Unnamed,
                }
            } else if let Some(h) = hunks.last_mut()
                && let Some(text) = line.strip_prefix(['-', '+'])
            {
                // The lines `---` and `+++` come before the first hunk.
                h.texts.push(text.to_string());
            }
        }
    }
    out
}

/// The kind of a change of one path in a diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathChange {
    Added,
    Modified,
    Deleted,
}

/// The added and the deleted lines of one path of a diff (`Git::diff_lines`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PathLines {
    pub added: u64,
    pub deleted: u64,
}

/// The lines of a file that git has not seen: 0 for a binary file (a NUL byte
/// in the first 8000 bytes, as git reads it), else the number of line feeds,
/// plus 1 if the last line has none.
fn text_lines(bytes: &[u8]) -> u64 {
    if bytes[..bytes.len().min(8000)].contains(&0) {
        return 0;
    }
    let feeds = bytes.iter().filter(|b| **b == b'\n').count() as u64;
    feeds + u64::from(bytes.last().is_some_and(|b| *b != b'\n'))
}

/// A commit that deleted an `intent.md` (`Git::deleted_intents`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeletedIntent {
    /// The deleting commit. It has at most 1 parent.
    pub commit: String,
    /// Its parent, or `None` for a root commit.
    pub parent: Option<String>,
    /// The committer date of the commit, in seconds.
    pub time: i64,
    /// The deleted file, from the repository root.
    pub path: String,
}

/// A touch of an `intent.md`, a `spec.md` or a `plan.md` by a commit
/// (`Git::artifact_touches`). A rename is a touch of the new path with the old
/// path in `from`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactTouch {
    pub commit: String,
    /// The parents of the commit. The list has at most 1 item, because a merge
    /// commit gives no touch.
    pub parents: Vec<String>,
    /// The committer date of the commit, in seconds.
    pub time: i64,
    /// The file, from the repository root.
    pub path: String,
    pub kind: PathChange,
    /// The old path, if the commit renamed the file (`kind` is `Modified`).
    pub from: Option<String>,
}

/// A commit of the range `<base>..<head>` (`Git::branch_walk`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchCommit {
    pub commit: String,
    /// The parents of the commit, first parent first. A root commit has none.
    /// A merge commit has 2 or more.
    pub parents: Vec<String>,
    /// The e-mail of the author (`%ae`), as the commit stores it. The mailmap
    /// does not change it, so a `.mailmap` file of the branch makes no
    /// approver.
    pub author_email: String,
    /// The paths that the commit changed against its parent, with the kind of
    /// each change. A root commit adds all its files. A merge commit lists only
    /// the paths that differ from each parent, all with the kind `Modified`.
    /// The diff has no rename detection, so a move is a deletion and an
    /// addition.
    pub paths: Vec<(String, PathChange)>,
}

/// The commits of a branch (`Git::branch_walk`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchWalk {
    /// The commits of `<base>..<head>`, the oldest first. A parent comes
    /// before each of its children. The order is the order of the ancestry,
    /// not of the commit dates.
    pub commits: Vec<BranchCommit>,
    /// The merge base of `base` and `head`, or `None` if the history that
    /// the repository has shows none.
    pub merge_base: Option<String>,
    /// True if the repository is a shallow clone. The history is complete
    /// only if `merge_base` is `Some`: a grafted boundary commit has no
    /// parents, like a root commit. With `shallow` and no `merge_base`, the
    /// walk is not a proof, so a rule that needs the order of the commits
    /// stops (design 0.7.0, D13).
    pub shallow: bool,
}

/// True if `token` is the status of a record of `diff-tree --name-status`:
/// capital letters only, one for each parent. A commit id has digits and small
/// letters, so it is no status.
fn is_status(token: &[u8]) -> bool {
    !token.is_empty() && token.iter().all(|b| b"ACDMRTUXB".contains(b))
}

#[derive(Default)]
pub struct Status {
    /// Tracked files whose working-tree content differs from the index.
    pub modified: HashSet<String>,
    /// Tracked files deleted from the working tree.
    pub deleted: HashSet<String>,
    /// Untracked files that git does not ignore.
    pub untracked: Vec<String>,
}

/// The result of a read with a size limit ([`Git::head_file_checked`], [`read_limited`]).
#[derive(Debug, PartialEq, Eq)]
pub enum Limited {
    /// There is no file.
    Absent,
    /// The bytes of a regular file of at most the limit.
    Bytes(Vec<u8>),
    /// The path is a link, a folder or another file that is not a regular file.
    NotRegular,
    /// A regular file of more than the limit.
    TooBig,
}

/// Reads a regular file with a size limit. It looks at the path with `symlink_metadata`
/// first, so it never follows a link, and it reads at most `limit` bytes.
pub fn read_limited(full: &Path, limit: usize) -> Limited {
    use std::io::Read;
    let Ok(meta) = std::fs::symlink_metadata(full) else {
        return Limited::Absent;
    };
    if !meta.file_type().is_file() {
        return Limited::NotRegular;
    }
    if meta.len() > limit as u64 {
        return Limited::TooBig;
    }
    let Ok(file) = std::fs::File::open(full) else {
        return Limited::Absent;
    };
    // One byte more than the limit shows a file that grew after the check.
    let mut bytes = Vec::new();
    if file.take(limit as u64 + 1).read_to_end(&mut bytes).is_err() {
        return Limited::Absent;
    }
    if bytes.len() > limit {
        return Limited::TooBig;
    }
    Limited::Bytes(bytes)
}

impl Git {
    pub fn new(root: &Path) -> Git {
        Git {
            root: root.to_path_buf(),
            staged: false,
            head: None,
            memo: Arc::default(),
        }
    }

    /// The same repository, with the git index as its head tree.
    pub fn staged(&self) -> Git {
        Git {
            root: self.root.clone(),
            staged: true,
            head: None,
            memo: self.memo.clone(),
        }
    }

    /// The same repository, with the commit `rev` as its head tree (`classify
    /// --head`, ADR 0040, amendment of 2026-12-07). `rev` is a commit id. These
    /// readers then read `rev`, not the working tree and `HEAD`:
    ///
    /// - the paths, the lines and the renames of the diff against a base
    ///   ([`Git::diff_paths`], [`Git::diff_lines`], [`Git::renamed_paths`]), with no
    ///   untracked file;
    /// - the files of the head tree ([`Git::head_file`], [`Git::head_file_checked`],
    ///   [`Git::head_is_symlink`]);
    /// - the tip of the branch and the lists of its commits ([`Git::branch_tip`],
    ///   [`Git::branch_subjects`], [`Git::first_parent_commits`]), and the history
    ///   readers that start at `HEAD` ([`Git::plan_anchor`] with no plan in the
    ///   base, [`Git::commits_changing`], [`Git::deleted_intents`],
    ///   [`Git::artifact_touches`]).
    ///
    /// The readers of the floor that name a revision or a range read it as given:
    /// [`Git::read_at`], [`Git::file_log`], [`Git::added_intents`],
    /// [`Git::ls_tree`] and [`Git::branch_walk`]. The caller of the walk of the
    /// branch passes [`Git::head_rev`]. The readers of the working tree and of the
    /// index ([`Git::status`], [`Git::ls_files`]) are no part of the floor with a
    /// head commit, because the caller reads the tree with [`Git::ls_tree`].
    pub fn at_commit(&self, rev: &str) -> Git {
        Git {
            root: self.root.clone(),
            staged: false,
            head: Some(rev.to_string()),
            memo: self.memo.clone(),
        }
    }

    /// The revision that names the head tree: the commit of [`Git::at_commit`], or
    /// `HEAD`.
    pub fn head_rev(&self) -> &str {
        self.head.as_deref().unwrap_or("HEAD")
    }

    /// True if the head tree is a commit that [`Git::at_commit`] set.
    pub fn head_is_commit(&self) -> bool {
        self.head.is_some()
    }

    /// Returns the paths that the index has as intent-to-add (`git add -N`).
    /// The index lists them with the empty blob, but a commit leaves them out.
    pub fn intent_to_add(&self) -> Result<HashSet<String>, String> {
        let out = self.run(&["diff-files", "--name-status", "--diff-filter=A", "-z"])?;
        let mut recs = out.split(|b| *b == 0).filter(|r| !r.is_empty());
        let mut paths = HashSet::new();
        while let (Some(_status), Some(path)) = (recs.next(), recs.next()) {
            paths.insert(String::from_utf8_lossy(path).into_owned());
        }
        Ok(paths)
    }

    /// Returns the first path that has an unmerged entry in the git index, or
    /// `None`.
    pub fn first_unmerged(&self) -> Result<Option<String>, String> {
        let out = self.run(&["ls-files", "-u", "-z"])?;
        Ok(out
            .split(|b| *b == 0)
            .find(|r| !r.is_empty())
            .and_then(|rec| {
                String::from_utf8_lossy(rec)
                    .split_once('\t')
                    .map(|(_, p)| p.to_string())
            }))
    }

    fn cmd(&self, args: &[&str]) -> Command {
        let mut c = Command::new("git");
        c.arg("-C").arg(&self.root).args(args);
        c.env("GIT_OPTIONAL_LOCKS", "0")
            .env("LC_ALL", "C")
            .stdin(Stdio::null());
        c
    }

    /// Like `run`, and git never fetches an absent object from a remote. A
    /// reader of history that uses rename detection needs this in a partial
    /// clone.
    fn run_offline(&self, args: &[&str]) -> Result<Vec<u8>, String> {
        let out = self
            .cmd(args)
            .env("GIT_NO_LAZY_FETCH", "1")
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| format!("cannot run git: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "git {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(out.stdout)
    }

    fn run(&self, args: &[&str]) -> Result<Vec<u8>, String> {
        let out = self
            .cmd(args)
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| format!("cannot run git: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "git {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(out.stdout)
    }

    /// Returns the paths that differ between a commit and the working tree
    /// (tracked files), each with `true` if the commit does not have it. With
    /// `untracked`, it also returns the untracked files that git does not
    /// ignore, as new paths.
    pub fn changed_since(&self, rev: &str, untracked: bool) -> Result<Vec<(String, bool)>, String> {
        Ok(self
            .diff_paths(rev, untracked)?
            .into_iter()
            .map(|(p, k)| (p, k == PathChange::Added))
            .collect())
    }

    /// Like `changed_since`, with the kind of each change. A deleted file is
    /// in the result. The diff has no rename detection, so a move is a deletion
    /// and an addition. With a head commit ([`Git::at_commit`]), the diff is the
    /// commit against `rev`, and no untracked file counts.
    pub fn diff_paths(
        &self,
        rev: &str,
        untracked: bool,
    ) -> Result<Vec<(String, PathChange)>, String> {
        let untracked = untracked && !self.staged && self.head.is_none();
        let mut args = vec!["diff"];
        if self.staged {
            args.push("--cached");
        }
        args.extend([
            "--name-status",
            "-z",
            "--no-renames",
            "--ignore-submodules=all",
            rev,
        ]);
        args.extend(self.head.as_deref());
        args.push("--");
        let out = self.run(&args)?;
        let mut v = Vec::new();
        let mut recs = out.split(|b| *b == 0).filter(|r| !r.is_empty());
        while let (Some(status), Some(path)) = (recs.next(), recs.next()) {
            let kind = match status.first() {
                Some(b'A') => PathChange::Added,
                Some(b'D') => PathChange::Deleted,
                _ => PathChange::Modified,
            };
            v.push((String::from_utf8_lossy(path).into_owned(), kind));
        }
        if untracked {
            let out = self.run(&["ls-files", "--others", "--exclude-standard", "-z"])?;
            for rec in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
                v.push((String::from_utf8_lossy(rec).into_owned(), PathChange::Added));
            }
        }
        Ok(v)
    }

    /// The added and the deleted lines of each path of the diff between a commit
    /// and the working tree (or the git index, for a `staged` `Git`), from
    /// `git diff --numstat`. The paths are the paths of [`Git::diff_paths`]: no
    /// rename detection, so a move is a deletion and an addition. A binary file
    /// has 0 and 0. With `untracked`, each untracked file that git does not
    /// ignore adds its lines (ADR 0040, rule 4). With a head commit
    /// ([`Git::at_commit`]), the lines are those of the commit against `rev`, and
    /// no untracked file counts.
    pub fn diff_lines(
        &self,
        rev: &str,
        untracked: bool,
    ) -> Result<Vec<(String, PathLines)>, String> {
        let untracked = untracked && !self.staged && self.head.is_none();
        let mut args = vec!["diff"];
        if self.staged {
            args.push("--cached");
        }
        args.extend([
            "--numstat",
            "-z",
            "--no-renames",
            "--ignore-submodules=all",
            rev,
        ]);
        args.extend(self.head.as_deref());
        args.push("--");
        let out = self.run(&args)?;
        let mut v = Vec::new();
        for rec in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            // `<added> TAB <deleted> TAB <path>`. A binary file has `-` twice.
            let rec = String::from_utf8_lossy(rec);
            let mut parts = rec.splitn(3, '\t');
            let (Some(added), Some(deleted), Some(path)) =
                (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let lines = PathLines {
                added: added.parse().unwrap_or(0),
                deleted: deleted.parse().unwrap_or(0),
            };
            v.push((path.to_string(), lines));
        }
        if untracked {
            let out = self.run(&["ls-files", "--others", "--exclude-standard", "-z"])?;
            for rec in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
                let path = String::from_utf8_lossy(rec).into_owned();
                let added = std::fs::read(self.root.join(&path)).map_or(0, |b| text_lines(&b));
                v.push((path, PathLines { added, deleted: 0 }));
            }
        }
        Ok(v)
    }

    /// Returns the new paths of the renames between a commit and the working
    /// tree (or the git index, for a `staged` `Git`), with the rename
    /// detection of git. Only a tracked path can be the target of a rename, so
    /// an untracked file is never in the result. With a head commit
    /// ([`Git::at_commit`]), the renames are those of the commit against `rev`.
    pub fn renamed_paths(&self, rev: &str) -> Result<Vec<String>, String> {
        let mut args = vec!["diff"];
        if self.staged {
            args.push("--cached");
        }
        args.extend(["--name-status", "-z", "-M", "--ignore-submodules=all", rev]);
        args.extend(self.head.as_deref());
        args.push("--");
        let out = self.run(&args)?;
        let mut v = Vec::new();
        let mut recs = out.split(|b| *b == 0).filter(|r| !r.is_empty());
        while let (Some(status), Some(_)) = (recs.next(), recs.next()) {
            // A rename or a copy has the old path, then the new path.
            match status.first() {
                Some(b'R') => {
                    if let Some(new) = recs.next() {
                        v.push(String::from_utf8_lossy(new).into_owned());
                    }
                }
                Some(b'C') => {
                    recs.next();
                }
                _ => {}
            }
        }
        Ok(v)
    }

    /// Returns the paths and blob ids of the git index (stage 0, or the first
    /// stage of a conflicted path).
    pub fn ls_files(&self) -> Result<Vec<Entry>, String> {
        let out = self.run(&["ls-files", "-s", "-z"])?;
        let mut v: Vec<Entry> = Vec::new();
        for rec in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let rec = String::from_utf8_lossy(rec);
            let Some((meta, path)) = rec.split_once('\t') else {
                continue;
            };
            let mut it = meta.split(' ');
            let (mode, oid) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
            if v.last().is_some_and(|l| l.0 == path) {
                continue;
            }
            v.push((path.to_string(), oid.to_string(), mode == "160000"));
        }
        Ok(v)
    }

    /// Returns the entries of the git index as (mode, object id, path): the
    /// first stage of a path, with the full mode (`100644`, `100755`,
    /// `120000` or `160000`). The path is the bytes that git writes, so a name
    /// that is not UTF-8 stays whole. The code tree reads it (design 0.8.0, D1).
    pub fn index_entries(&self) -> Result<Vec<(String, String, Vec<u8>)>, String> {
        let out = self.run(&["ls-files", "-s", "-z"])?;
        let mut v: Vec<(String, String, Vec<u8>)> = Vec::new();
        for rec in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let Some(tab) = rec.iter().position(|b| *b == b'\t') else {
                continue;
            };
            // The text before the tab is `<mode> <object id> <stage>`: ASCII.
            let meta = String::from_utf8_lossy(&rec[..tab]);
            let path = &rec[tab + 1..];
            let mut it = meta.split(' ');
            let (mode, oid) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
            let stage: u8 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            // A conflicted path has the stages 1 to 3, one entry each: keep the
            // first. The paths are in order, so the entries of one path are
            // adjacent.
            if stage != 0 && v.last().is_some_and(|l| l.2 == path) {
                continue;
            }
            v.push((mode.to_string(), oid.to_string(), path.to_vec()));
        }
        Ok(v)
    }

    /// Returns the object ids that git would give to the files `paths` of the
    /// working tree. The command is `git hash-object --stdin-paths`, with the
    /// filters of the repository, so the id is the one that `git add` writes. The result has
    /// one id for each path, in order. A path is bytes. A path with a line feed
    /// is hashed alone, because `--stdin-paths` reads one path for each line.
    pub fn hash_files(&self, paths: &[Vec<u8>]) -> Result<Vec<String>, String> {
        let (plain, odd): (Vec<usize>, Vec<usize>) =
            (0..paths.len()).partition(|&i| !paths[i].contains(&b'\n'));
        let mut out = vec![String::new(); paths.len()];
        if !plain.is_empty() {
            let mut input: Vec<u8> = Vec::new();
            for &i in &plain {
                input.extend_from_slice(&paths[i]);
                input.push(b'\n');
            }
            let got = self.run_with_bytes(&["hash-object", "--stdin-paths"], input)?;
            let ids: Vec<String> = String::from_utf8_lossy(&got)
                .lines()
                .map(str::to_string)
                .collect();
            if ids.len() != plain.len() {
                return Err("git hash-object gave an unexpected number of ids".to_string());
            }
            for (i, id) in plain.iter().zip(ids) {
                out[*i] = id;
            }
        }
        for i in odd {
            let name = std::str::from_utf8(&paths[i]).map_err(|_| {
                format!(
                    "cannot hash the file `{}`: its name has a line feed and is not UTF-8",
                    String::from_utf8_lossy(&paths[i])
                )
            })?;
            let got = self.run(&["hash-object", "--", name])?;
            out[i] = String::from_utf8_lossy(&got).trim().to_string();
        }
        Ok(out)
    }

    /// Returns the object id that git gives to `bytes` as a blob, with no
    /// filter (`git hash-object --stdin`). The text of a symbolic link is such
    /// a blob.
    pub fn hash_blob(&self, bytes: Vec<u8>) -> Result<String, String> {
        let got = self.run_with_bytes(&["hash-object", "--stdin"], bytes)?;
        Ok(String::from_utf8_lossy(&got).trim().to_string())
    }

    /// Returns the id of the empty tree in the object format of this repository:
    /// SHA-1 or SHA-256. Git computes it from an empty input and writes no
    /// object. `git diff` accepts the id with no stored object.
    pub fn empty_tree(&self) -> Result<String, String> {
        let got = self.run_with_bytes(&["hash-object", "-t", "tree", "--stdin"], Vec::new())?;
        Ok(String::from_utf8_lossy(&got).trim().to_string())
    }

    /// Returns the files of the working tree under `specs` (git pathspecs):
    /// the tracked files, and the untracked files that git does not ignore.
    /// The paths are from the repository root, sorted, with no duplicate. A
    /// tracked file that is deleted in the working tree is also listed, so a
    /// reader must skip a path that is absent. `eval run` uses it.
    pub fn list_worktree(&self, specs: &[String]) -> Result<Vec<String>, String> {
        let mut args = vec![
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
        ];
        args.extend(specs.iter().map(String::as_str));
        let out = self.run(&args)?;
        let mut paths: Vec<String> = out
            .split(|b| *b == 0)
            .filter(|r| !r.is_empty())
            .map(|r| String::from_utf8_lossy(r).into_owned())
            .collect();
        paths.sort();
        paths.dedup();
        Ok(paths)
    }

    /// Returns the working-tree changes in `paths`. If `paths` is empty, it
    /// returns the changes in the whole tree. With `untracked`, it also lists
    /// the untracked files that git does not ignore.
    pub fn status(&self, paths: &[String], untracked: bool) -> Result<Status, String> {
        let mut args = vec![
            "status",
            "--porcelain=v2",
            "-z",
            if untracked {
                "--untracked-files=all"
            } else {
                "--untracked-files=no"
            },
            "--no-renames",
            "--ignore-submodules=all",
            "--",
        ];
        args.extend(paths.iter().map(String::as_str));
        let out = self.run(&args)?;
        let mut st = Status::default();
        let mut recs = out.split(|b| *b == 0).filter(|r| !r.is_empty());
        while let Some(rec) = recs.next() {
            let rec = String::from_utf8_lossy(rec);
            let kind = rec.as_bytes()[0];
            match kind {
                b'1' | b'2' | b'u' => {
                    let fields = match kind {
                        b'1' => 8,
                        b'2' => 9,
                        _ => 10,
                    };
                    let mut it = rec.splitn(fields + 1, ' ');
                    let xy = it.nth(1).unwrap_or("..");
                    let path = it.last().unwrap_or("").to_string();
                    if kind == b'2' {
                        recs.next(); // skip the original path of a rename
                    }
                    let y = xy.as_bytes().get(1).copied().unwrap_or(b'.');
                    if kind == b'u' || y == b'M' || y == b'T' || y == b'A' {
                        st.modified.insert(path);
                    } else if y == b'D' {
                        st.deleted.insert(path);
                    }
                }
                b'?' => st.untracked.push(rec[2..].to_string()),
                _ => {}
            }
        }
        Ok(st)
    }

    pub fn ls_tree(&self, rev: &str) -> Result<Vec<Entry>, String> {
        let out = self.run(&["ls-tree", "-r", "-z", "--full-tree", rev])?;
        let mut v = Vec::new();
        for rec in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let rec = String::from_utf8_lossy(rec);
            let Some((meta, path)) = rec.split_once('\t') else {
                continue;
            };
            let mut it = meta.split(' ');
            let (_mode, ty, oid) = (it.next(), it.next().unwrap_or(""), it.next().unwrap_or(""));
            v.push((path.to_string(), oid.to_string(), ty == "commit"));
        }
        Ok(v)
    }

    /// Returns the commit id of a revision, or `None` if the revision does not
    /// name a commit.
    pub fn commit(&self, rev: &str) -> Option<String> {
        let spec = format!("{rev}^{{commit}}");
        let out = self
            .run(&["rev-parse", "--verify", "--quiet", &spec])
            .ok()?;
        let s = String::from_utf8_lossy(&out).trim().to_string();
        (!s.is_empty()).then_some(s)
    }

    pub fn merge_base(&self, a: &str, b: &str) -> Option<String> {
        let out = self.run(&["merge-base", a, b]).ok()?;
        let s = String::from_utf8_lossy(&out).trim().to_string();
        (!s.is_empty()).then_some(s)
    }

    /// Returns the commit that `refs/remotes/origin/HEAD` names, or `None`.
    /// It reads only this ref, with no guess of a branch, so that the result is
    /// the same for every checkout. `git remote set-head origin <branch>` sets
    /// the ref. For a repository with no remote, `[change] base` names a local
    /// branch (`local_branch`).
    pub fn remote_head(&self) -> Option<String> {
        self.commit("refs/remotes/origin/HEAD")
    }

    /// Returns the commit of the local branch `name`, or `None` if the
    /// repository has no such branch. A tag, a remote branch or a commit id
    /// of the same name is not a local branch. The lookup is for the exact
    /// ref, so a revision form such as `main@{1}` (the reflog, which differs
    /// in each clone) names no branch.
    pub fn local_branch(&self, name: &str) -> Option<String> {
        let out = self
            .run(&[
                "show-ref",
                "--verify",
                "--hash",
                &format!("refs/heads/{name}"),
            ])
            .ok()?;
        let s = String::from_utf8_lossy(&out).trim().to_string();
        (!s.is_empty()).then_some(s)
    }

    /// Returns the committer date of a commit, in seconds. It never reads the
    /// clock.
    pub fn commit_time(&self, rev: &str) -> Result<i64, String> {
        let out = self.run(&["log", "-1", "--format=%ct", rev, "--"])?;
        String::from_utf8_lossy(&out)
            .trim()
            .parse()
            .map_err(|_| format!("`{rev}` has no committer date"))
    }

    /// Returns true if the repository is a shallow clone.
    pub fn is_shallow(&self) -> bool {
        self.run(&["rev-parse", "--is-shallow-repository"])
            .is_ok_and(|o| String::from_utf8_lossy(&o).trim() == "true")
    }

    /// Returns the value of `user.email` of the git configuration of the
    /// repository (the local file, then the global and system files), or
    /// `None` if the key is not set or its value is empty. It never builds a
    /// name from the user and the host.
    pub fn user_email(&self) -> Option<String> {
        let out = self.run(&["config", "--get", "user.email"]).ok()?;
        let s = String::from_utf8_lossy(&out).trim().to_string();
        (!s.is_empty()).then_some(s)
    }

    /// True if the tree of `HEAD` has the file `path`. A repository with no
    /// commit gives `false`.
    pub fn exists_in_head(&self, path: &str) -> bool {
        self.cmd(&["cat-file", "-e", &format!("HEAD:{path}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// True if `path` is tracked, HEAD has it, and its text is the same in
    /// HEAD, in the index and in the working tree. A repository with no
    /// commit gives `false`.
    pub fn is_clean_in_head(&self, path: &str) -> Result<bool, String> {
        let in_head = self
            .cmd(&["cat-file", "-e", &format!("HEAD:{path}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| format!("cannot run git: {e}"))?
            .success();
        if !in_head {
            return Ok(false);
        }
        let spec = format!(":(literal){path}");
        let out = self.run(&[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--ignore-submodules=all",
            "--",
            &spec,
        ])?;
        Ok(out.is_empty())
    }

    /// The e-mail of the author of the next commit (`git var
    /// GIT_AUTHOR_IDENT`): the environment variables `GIT_AUTHOR_*` count.
    pub fn author_email(&self) -> Result<String, String> {
        let out = self.run(&["var", "GIT_AUTHOR_IDENT"]).map_err(|_| {
            "git has no author identity: set `user.email` and `user.name` in the git config (`git config user.email <e-mail>`), or set `GIT_AUTHOR_EMAIL` and `GIT_AUTHOR_NAME`".to_string()
        })?;
        let ident = String::from_utf8_lossy(&out);
        let start = ident.rfind('<').ok_or("git gave no author e-mail")?;
        let end = ident[start..]
            .find('>')
            .ok_or("git gave no author e-mail")?;
        Ok(ident[start + 1..start + end].to_string())
    }

    /// Commits the file `path` alone (`git commit --only`). Other staged
    /// changes stay staged and out of the commit. The command passes no
    /// `--no-verify` and no `--no-gpg-sign`, so the hooks and the signing of
    /// the person apply.
    ///
    /// The command is the act of a person, so a prompt must show: git gets the
    /// standard error of this process for its output and its errors, and the
    /// standard input when that is a terminal. The error is the exit status of
    /// git, whose own text is already on the screen.
    pub fn commit_file(&self, message: &str, path: &str) -> Result<(), String> {
        let spec = format!(":(literal){path}");
        let mut c = self.cmd(&["commit", "--only", "--quiet", "-m", message, "--", &spec]);
        if std::io::stdin().is_terminal() {
            c.stdin(Stdio::inherit());
        }
        let status = c
            .stdout(Stdio::from(std::io::stderr()))
            .stderr(Stdio::inherit())
            .status()
            .map_err(|e| format!("cannot run git: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(status.to_string())
        }
    }

    /// The short name of the branch of `HEAD`, or `None` for a detached `HEAD`.
    pub fn current_branch(&self) -> Option<String> {
        let out = self
            .run(&["symbolic-ref", "--quiet", "--short", "HEAD"])
            .ok()?;
        let name = String::from_utf8_lossy(&out).trim().to_string();
        (!name.is_empty()).then_some(name)
    }

    /// The id of `HEAD` and the ids of its parents.
    pub fn head_and_parents(&self) -> Result<(String, Vec<String>), String> {
        let out = self.run(&["rev-list", "--parents", "-n", "1", "HEAD"])?;
        let line = String::from_utf8_lossy(&out);
        let mut ids = line.split_whitespace().map(str::to_string);
        let head = ids.next().ok_or("git gave no commit for HEAD")?;
        Ok((head, ids.collect()))
    }

    /// The paths that `HEAD` changes against its parent.
    pub fn head_paths(&self) -> Result<Vec<String>, String> {
        let out = self.run(&[
            "diff-tree",
            "--no-commit-id",
            "--name-only",
            "--no-renames",
            "-r",
            "-z",
            "HEAD",
        ])?;
        Ok(out
            .split(|b| *b == 0)
            .filter(|p| !p.is_empty())
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .collect())
    }

    /// True if the index has the file of `HEAD` for the literal path.
    pub fn index_is_head(&self, path: &str) -> Result<bool, String> {
        let spec = format!(":(literal){path}");
        Ok(self
            .cmd(&["diff", "--cached", "--quiet", "--", &spec])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| format!("cannot run git: {e}"))?
            .success())
    }

    /// The object id that git would store for `bytes` at the literal path: the
    /// line ends and the clean filters of the path apply, as for `git add`.
    pub fn stored_id(&self, path: &str, bytes: &[u8]) -> Result<String, String> {
        let arg = format!("--path={path}");
        let mut child = self
            .cmd(&["hash-object", &arg, "--stdin"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run git: {e}"))?;
        let mut stdin = child.stdin.take().ok_or("git has no standard input")?;
        let write = std::thread::scope(|s| {
            let write = s.spawn(move || stdin.write_all(bytes));
            let out = child.wait_with_output();
            (write.join(), out)
        });
        let (Ok(Ok(())), Ok(out)) = write else {
            return Err("git hash-object failed".to_string());
        };
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    /// The object id of the literal path in `HEAD`, or `None`.
    pub fn id_in_head(&self, path: &str) -> Option<String> {
        let spec = format!("HEAD:{path}");
        let out = self
            .run(&["rev-parse", "--verify", "--quiet", &spec])
            .ok()?;
        Some(String::from_utf8_lossy(&out).trim().to_string())
    }

    /// Writes the file of the index back to the working tree, with the line
    /// ends and the filters of the path.
    pub fn restore_from_index(&self, path: &str) -> Result<(), String> {
        let spec = format!(":(literal){path}");
        self.run(&["checkout", "--quiet", "--", &spec]).map(|_| ())
    }

    /// The folder of the hooks, as git names it.
    pub fn hooks_dir(&self) -> Option<String> {
        let out = self.run(&["rev-parse", "--git-path", "hooks"]).ok()?;
        Some(String::from_utf8_lossy(&out).trim().to_string())
    }

    /// True if `commit.gpgsign` is on: git signs each commit.
    pub fn signs_commits(&self) -> bool {
        self.run(&["config", "--type=bool", "commit.gpgsign"])
            .is_ok_and(|v| v.starts_with(b"true"))
    }

    /// Returns true if `ancestor` is `descendant` or one of its ancestors. An
    /// unknown revision gives false.
    pub fn is_ancestor(&self, ancestor: &str, descendant: &str) -> bool {
        self.cmd(&["merge-base", "--is-ancestor", ancestor, descendant])
            .env("GIT_NO_LAZY_FETCH", "1")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// Walks the commits of `<base>..<head>` from the oldest (design 0.7.0,
    /// D11 and D13). Each commit has its parents, the e-mail of its author and
    /// the paths that it changed. A merge commit is in the list, so the caller
    /// can apply the stops of D13. The command reads only the history that the
    /// repository has: it never fetches. `base` and `head` are revisions, such
    /// as a commit id.
    ///
    /// The walk runs a fixed number of git processes, whatever the number of
    /// commits (ADR 0019): `log` gives the commits with their parents and
    /// e-mails, and one `diff-tree --stdin` gives the paths of all commits.
    /// `merge-base` and `rev-parse --is-shallow-repository` are the other 2.
    ///
    /// The walk never parses a path and a commit header from one stream
    /// without a rule. A file name can hold any byte but NUL, so a name can
    /// look like a header. `log -z` gives 3 NUL-separated fields for each
    /// commit: the id, the parents and the e-mail. `diff-tree --stdin -z` gets
    /// the ids from the walk, one for each line, and gives for each commit its
    /// id, then the records of its paths: a status, then a path. A record is
    /// read by its place. A token that is in the place of a status is a status
    /// (letters only) or a commit id of the walk, and the token after a status
    /// is always a path, so no name is read as a header. A commit with no
    /// path, such as an empty commit, has no header in the output. For a merge
    /// commit the paths are the ones that differ from each parent: the work
    /// that the merge itself does (a conflict fix, or a new file), not the
    /// changes that it takes from a parent.
    pub fn branch_walk(&self, base: &str, head: &str) -> Result<BranchWalk, String> {
        let range = format!("{base}..{head}");
        let listed = self.run_offline(&[
            "log",
            "--reverse",
            "--topo-order",
            "-z",
            "--format=%H%x00%P%x00%ae",
            &range,
            "--",
        ])?;
        let mut commits: Vec<BranchCommit> = Vec::new();
        let mut fields = listed.split(|b| *b == 0);
        // The email of the author is as the commit stores it. `-z` ends each
        // record with NUL, so the last field is empty.
        while let (Some(id), Some(parents), Some(email)) =
            (fields.next(), fields.next(), fields.next())
        {
            if id.is_empty() {
                return Err("git gave an empty commit id".to_string());
            }
            commits.push(BranchCommit {
                commit: String::from_utf8_lossy(id).into_owned(),
                parents: String::from_utf8_lossy(parents)
                    .split(' ')
                    .filter(|p| !p.is_empty())
                    .map(str::to_string)
                    .collect(),
                author_email: String::from_utf8_lossy(email).into_owned(),
                paths: Vec::new(),
            });
        }
        self.batch_paths(&mut commits)?;
        Ok(BranchWalk {
            commits,
            merge_base: self.merge_base(base, head),
            shallow: self.is_shallow(),
        })
    }

    /// Fills the paths of the commits with one `git diff-tree --stdin`. A
    /// single commit is compared with its parent (a root commit with the empty
    /// tree), so the kinds have the direction of the commit. A merge commit
    /// lists the paths that differ from each parent (`-c`), all with the kind
    /// `Modified`. The diff has no rename detection.
    fn batch_paths(&self, commits: &mut [BranchCommit]) -> Result<(), String> {
        if commits.is_empty() {
            return Ok(());
        }
        let ids: String = commits.iter().map(|c| format!("{}\n", c.commit)).collect();
        let out = self.run_with_input(
            &[
                "diff-tree",
                "--stdin",
                "-r",
                "-z",
                "--root",
                "--no-renames",
                "--name-status",
                "-c",
            ],
            ids,
        )?;
        let index: HashMap<&str, usize> = commits
            .iter()
            .enumerate()
            .map(|(i, c)| (c.commit.as_str(), i))
            .collect();
        let mut found: Vec<Vec<(String, PathChange)>> = vec![Vec::new(); commits.len()];
        let mut at: Option<usize> = None;
        let mut tokens = out.split(|b| *b == 0).filter(|t| !t.is_empty());
        while let Some(token) = tokens.next() {
            if is_status(token) {
                // The token after a status is a path, whatever its text.
                let (Some(i), Some(path)) = (at, tokens.next()) else {
                    return Err("git gave a path with no commit".to_string());
                };
                let kind = match token.first() {
                    _ if commits[i].parents.len() > 1 => PathChange::Modified,
                    Some(b'A') => PathChange::Added,
                    Some(b'D') => PathChange::Deleted,
                    _ => PathChange::Modified,
                };
                found[i].push((String::from_utf8_lossy(path).into_owned(), kind));
            } else if let Some(i) = std::str::from_utf8(token).ok().and_then(|t| index.get(t)) {
                at = Some(*i);
            } else {
                return Err("git gave a record that is no commit and no status".to_string());
            }
        }
        for (c, paths) in commits.iter_mut().zip(found) {
            c.paths = paths;
        }
        Ok(())
    }

    /// The paths that a commit changed, from one process for the commit. The
    /// batched walk must give the same result (test oracle).
    #[cfg(test)]
    fn commit_paths_each(&self, c: &BranchCommit) -> Result<Vec<(String, PathChange)>, String> {
        // The `--` ends the revisions. The form of 0.7.0 part A had none, so
        // a file named like a commit id of the branch stopped the walk.
        let mut args: Vec<&str> = vec!["diff-tree", "-r", "-z", "--no-commit-id"];
        match c.parents.as_slice() {
            [] => args.extend(["--root", "--name-status", "--no-renames", &c.commit]),
            [parent] => args.extend(["--name-status", "--no-renames", parent, &c.commit]),
            _ => args.extend(["-c", "--name-only", &c.commit]),
        }
        args.push("--");
        let out = self.run_offline(&args)?;
        let mut recs = out.split(|b| *b == 0).filter(|r| !r.is_empty());
        let mut paths = Vec::new();
        if c.parents.len() > 1 {
            for path in recs {
                paths.push((
                    String::from_utf8_lossy(path).into_owned(),
                    PathChange::Modified,
                ));
            }
            return Ok(paths);
        }
        while let (Some(status), Some(path)) = (recs.next(), recs.next()) {
            let kind = match status.first() {
                Some(b'A') => PathChange::Added,
                Some(b'D') => PathChange::Deleted,
                _ => PathChange::Modified,
            };
            paths.push((String::from_utf8_lossy(path).into_owned(), kind));
        }
        Ok(paths)
    }

    /// Returns, for each file under `specs` that a commit touched, the newest
    /// committer date (seconds) of such a commit. It reads the history of
    /// `rev` once. A spec is a path or a glob from the repository root. A
    /// folder covers all files under it. A touch is an addition, a change, a
    /// deletion or a rename of the file. Without a spec it returns an empty
    /// map and runs no git command.
    ///
    /// The maximum of the dates is the answer, not the first line: the
    /// committer dates of a history are not always in order. In a shallow
    /// clone, the boundary commit shows its files as added, so each date is
    /// the same as in the full repository or later (see the top of this file).
    pub fn last_touch(&self, rev: &str, specs: &[String]) -> Result<HashMap<String, i64>, String> {
        let mut touched = HashMap::new();
        let pathspecs = glob_pathspecs(specs);
        if pathspecs.is_empty() {
            return Ok(touched);
        }
        let mut args = vec![
            "-c".to_string(),
            "log.showRoot=true".to_string(),
            "log".to_string(),
            "--no-renames".to_string(),
            "--format=%x01%ct".to_string(),
            "--name-only".to_string(),
            "-z".to_string(),
            rev.to_string(),
            "--".to_string(),
        ];
        args.extend(pathspecs);
        let out = self.run(&args.iter().map(String::as_str).collect::<Vec<_>>())?;
        // The output is `\x01<seconds> NUL LF <path> NUL <path> NUL ...` for
        // each commit.
        let mut when: Option<i64> = None;
        let mut first = false;
        for rec in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let rec = String::from_utf8_lossy(rec);
            if let Some(ts) = rec.strip_prefix('\x01') {
                when = ts.trim().parse().ok();
                first = true;
                continue;
            }
            let path = if first {
                rec.strip_prefix('\n').unwrap_or(&rec)
            } else {
                &rec
            };
            first = false;
            if let Some(t) = when
                && !path.is_empty()
            {
                let e = touched.entry(path.to_string()).or_insert(t);
                *e = (*e).max(t);
            }
        }
        Ok(touched)
    }

    /// Returns the committer date of the oldest commit in the history of
    /// `rev` that added each of the literal paths. The order is the order of
    /// the ancestry, not of the dates (`--topo-order`). A path that no commit
    /// added is absent from the map. A path can be added again after a
    /// deletion, and then the oldest add counts. A shallow clone shows the
    /// files of its boundary commit as added.
    pub fn first_added(&self, rev: &str, paths: &[String]) -> Result<HashMap<String, i64>, String> {
        let mut added: HashMap<String, i64> = HashMap::new();
        for group in paths.chunks(500) {
            let specs: Vec<String> = group.iter().map(|p| format!(":(literal){p}")).collect();
            let mut args = vec![
                "-c",
                "log.showRoot=true",
                "log",
                "--topo-order",
                "--no-renames",
                "--diff-filter=A",
                "--format=%x01%ct",
                "--name-only",
                "-z",
                rev,
                "--",
            ];
            args.extend(specs.iter().map(String::as_str));
            let out = self.run(&args)?;
            // The output is `\x01<seconds> NUL LF <path> NUL <path> NUL ...`
            // for each commit, the newest first. A later line is an older
            // commit, so it overwrites the earlier one.
            let mut when: Option<i64> = None;
            let mut first = false;
            for rec in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
                let rec = String::from_utf8_lossy(rec);
                if let Some(ts) = rec.strip_prefix('\x01') {
                    when = ts.trim().parse().ok();
                    first = true;
                    continue;
                }
                let path = if first {
                    rec.strip_prefix('\n').unwrap_or(&rec)
                } else {
                    &rec
                };
                first = false;
                if let Some(t) = when
                    && !path.is_empty()
                {
                    added.insert(path.to_string(), t);
                }
            }
        }
        Ok(added)
    }

    /// Returns the newest commit that is an ancestor of `rev` (or `rev` itself)
    /// and added the literal path (`git log -1 --diff-filter=A <rev> --
    /// <path>`). `None` if no such commit exists, or in a shallow clone. A path
    /// that a later commit deleted and a commit added again gives the newest
    /// add.
    pub fn added_at(&self, rev: &str, path: &str) -> Result<Option<String>, String> {
        if self.is_shallow() {
            return Ok(None);
        }
        let spec = format!(":(literal){path}");
        let out = self.run(&[
            "-c",
            "log.showRoot=true",
            "log",
            "-1",
            "--no-renames",
            "--diff-filter=A",
            "--format=%H",
            rev,
            "--",
            &spec,
        ])?;
        let id = String::from_utf8_lossy(&out).trim().to_string();
        Ok((!id.is_empty()).then_some(id))
    }

    /// True if the tree of the commit `rev` has the file `path`.
    fn has_file(&self, rev: &str, path: &str) -> bool {
        self.cmd(&["cat-file", "-e", &format!("{rev}:{path}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// The commit that added the plan at the literal path `plan_path` (change
    /// `finish-merged-work`, rule 1). When the tree of `base` has the plan, it
    /// is the newest commit of the first-parent line of `base` that adds it, so
    /// no commit of the branch moves it. Else it is the newest commit of the head
    /// that adds it. `None` if no commit adds the path, and in a shallow clone,
    /// where the boundary commit shows each file as added. `base` is a commit
    /// id: a second call for the same base and path runs no git command.
    pub fn plan_anchor(
        &self,
        base: Option<&str>,
        plan_path: &str,
    ) -> Result<Option<Anchor>, String> {
        let key = base.map(|b| (b.to_string(), plan_path.to_string()));
        if let Some(key) = &key
            && let Ok(memo) = self.memo.lock()
            && let Some(found) = memo.anchors.get(key)
        {
            return Ok(Some(found.clone()));
        }
        if self.is_shallow() {
            return Ok(None);
        }
        let on_base = base.filter(|b| self.has_file(b, plan_path));
        let spec = format!(":(literal){plan_path}");
        let mut args = vec![
            "-c",
            "log.showRoot=true",
            "-c",
            "log.diffMerges=separate",
            "log",
            "-1",
            "--no-renames",
            "--diff-filter=A",
            "--format=%H %P",
        ];
        match on_base {
            Some(b) => args.extend(["-m", "--first-parent", b]),
            None => args.push(self.head_rev()),
        }
        args.extend(["--", &spec]);
        let out = self.run(&args)?;
        let line = String::from_utf8_lossy(&out).trim().to_string();
        let mut ids = line.split_whitespace().map(str::to_string);
        let found = ids.next().map(|commit| Anchor {
            commit,
            parent: ids.next(),
            on_base: on_base.is_some(),
        });
        // Only the anchor of the base line: the other one depends on the head.
        if let (Some(key), Some(anchor), Ok(mut memo)) =
            (key, found.as_ref().filter(|a| a.on_base), self.memo.lock())
        {
            memo.anchors.insert(key, anchor.clone());
        }
        Ok(found)
    }

    /// The commits of the first-parent line of `base` from the commit of
    /// `anchor` to `base`, newest first. Each has the paths that it changes
    /// against its first parent, so a squash commit and a merge commit of one
    /// pull request each hold the whole diff of the pull request. It runs one
    /// git command. `anchor` must be a commit of that line
    /// ([`Anchor::on_base`]).
    pub fn base_line_from(
        &self,
        anchor: &Anchor,
        base: &str,
    ) -> Result<Vec<(String, Vec<String>)>, String> {
        let key = (anchor.commit.clone(), base.to_string());
        if let Ok(memo) = self.memo.lock()
            && let Some(found) = memo.lines.get(&key)
        {
            return Ok(found.clone());
        }
        let mut args = vec![
            "-c",
            "log.showRoot=true",
            "-c",
            "log.diffMerges=separate",
            "log",
            "-m",
            "--first-parent",
            "--no-renames",
            "--name-only",
            "--format=%x01%H",
            "-z",
            base,
        ];
        if let Some(parent) = &anchor.parent {
            args.extend(["--not", parent]);
        }
        let found = parse_path_log(&self.run(&args)?);
        if let Ok(mut memo) = self.memo.lock() {
            memo.lines.insert(key, found.clone());
        }
        Ok(found)
    }

    /// The commits of `from..<head>`, with no merge commit, that change one of
    /// the literal paths, newest first. It runs one git command.
    pub fn commits_changing(&self, from: &str, paths: &[String]) -> Result<Vec<String>, String> {
        let range = format!("{from}..{}", self.head_rev());
        let specs: Vec<String> = paths.iter().map(|p| format!(":(literal){p}")).collect();
        let mut args = vec!["log", "--no-merges", "--format=%H", &range, "--"];
        args.extend(specs.iter().map(String::as_str));
        Ok(String::from_utf8_lossy(&self.run(&args)?)
            .lines()
            .map(str::to_string)
            .collect())
    }

    /// The diff of each of `paths` between the commits `from` and `to`, with no
    /// context line (change `finish-merged-work`, rule 4). Each option that can
    /// change a hunk is set on the command line, so the git config of the user
    /// does not change the result. The user config itself stays in force,
    /// because it can hold `safe.directory`. One git command reads all paths. A
    /// path that does not differ has no entry.
    pub fn line_diffs(
        &self,
        from: &str,
        to: &str,
        paths: &[String],
    ) -> Result<HashMap<String, LineDiff>, String> {
        let (plain, quoted): (Vec<String>, Vec<String>) =
            paths.iter().cloned().partition(|p| plain_name(p));
        let mut out: HashMap<String, LineDiff> =
            quoted.into_iter().map(|p| (p, LineDiff::Unnamed)).collect();
        if plain.is_empty() {
            return Ok(out);
        }
        let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
        let attributes = format!("core.attributesFile={null}");
        let order = format!("-O{null}");
        let mut args: Vec<&str> = vec![
            "-c",
            "core.quotePath=false",
            "-c",
            &attributes,
            "-c",
            "core.whitespace=",
            "-c",
            "diff.noprefix=false",
            "-c",
            "diff.mnemonicPrefix=false",
            "-c",
            "diff.relative=false",
            "-c",
            "diff.suppressBlankEmpty=false",
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--color-moved=no",
            "--no-renames",
            "--diff-algorithm=myers",
            "--indent-heuristic",
            "--inter-hunk-context=0",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            "--submodule=short",
            "--ignore-submodules=none",
            "-U0",
            &order,
            from,
            to,
            "--",
        ];
        let specs: Vec<String> = plain.iter().map(|p| format!(":(literal){p}")).collect();
        args.extend(specs.iter().map(String::as_str));
        let done = self
            .cmd(&args)
            .env_remove("GIT_DIFF_OPTS")
            .env_remove("GIT_EXTERNAL_DIFF")
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| format!("cannot run git: {e}"))?;
        if !done.status.success() {
            return Err(format!(
                "git diff failed: {}",
                String::from_utf8_lossy(&done.stderr).trim()
            ));
        }
        out.extend(read_line_diffs(
            &String::from_utf8_lossy(&done.stdout),
            &plain,
        ));
        Ok(out)
    }

    /// The tip of the branch that the lifecycle base `base` starts (design 0.8.0,
    /// D3 item 8). It is `HEAD`, with one case: on the test merge that a code host
    /// makes for a pull request, `HEAD` is a merge commit with 2 parents. Its
    /// first parent is the base, and its second parent is the tip of the branch.
    /// The merge commit is no commit of the branch. In every other case the tip is
    /// `HEAD`. Examples are a merge of the base into the branch, an octopus
    /// merge, and a merge whose first parent is not the base. The result is `HEAD`
    /// or a full commit id. It is the one source of the range of the branch. With
    /// a head commit ([`Git::at_commit`]), that commit takes the place of `HEAD`,
    /// so a merge commit with `base` as its first parent gives its second parent.
    pub fn branch_tip(&self, base: &str) -> String {
        let head = || self.head_rev().to_string();
        let Ok(out) = self.run(&["rev-list", "--no-walk", "--parents", self.head_rev()]) else {
            return head();
        };
        let line = String::from_utf8_lossy(&out).trim().to_string();
        let ids: Vec<&str> = line.split_whitespace().collect();
        // The head, then its parents.
        let [_, first, second] = ids[..] else {
            return head();
        };
        let Ok(base_id) = self.run(&["rev-parse", "--verify", "-q", &format!("{base}^{{commit}}")])
        else {
            return head();
        };
        if String::from_utf8_lossy(&base_id).trim() == first {
            second.to_string()
        } else {
            head()
        }
    }

    /// The commits of the branch on the first-parent line, the oldest first:
    /// the output of `git rev-list --reverse --first-parent <base>..<tip>`, with
    /// `<tip>` from [`Git::branch_tip`]. On a test merge the range does not hold
    /// the merge commit. The acceptance record reads its entries in this order.
    pub fn first_parent_commits(&self, base: &str) -> Result<Vec<String>, String> {
        let range = format!("{base}..{}", self.branch_tip(base));
        let out = self.run(&["rev-list", "--reverse", "--first-parent", &range])?;
        Ok(String::from_utf8_lossy(&out)
            .lines()
            .map(str::to_string)
            .collect())
    }

    /// The subjects of the commits of the branch, newest first: the first line of
    /// the message of each commit of `<base>..<tip>`, with `<tip>` from
    /// [`Git::branch_tip`]. The read is one `git log`, and the range holds no test
    /// merge. An empty subject stays in the list as an empty text.
    pub fn branch_subjects(&self, base: &str) -> Result<Vec<String>, String> {
        let range = format!("{base}..{}", self.branch_tip(base));
        // `%B` is the whole message, so the first line is the subject and a
        // subject of 2 lines is not joined. A NUL ends each message.
        let out = self.run(&["log", "--format=%B%x00", &range, "--"])?;
        let mut messages: Vec<&[u8]> = out.split(|b| *b == 0).collect();
        // The text after the last NUL belongs to no commit.
        messages.pop();
        Ok(messages
            .into_iter()
            .map(|m| {
                String::from_utf8_lossy(m)
                    .trim_start_matches('\n')
                    .lines()
                    .next()
                    .unwrap_or("")
                    .to_string()
            })
            .collect())
    }

    /// True if a shallow clone cuts the history of the branch ([`Git::first_parent_commits`]): the repository
    /// is shallow, and the oldest commit of the range has no parent that the
    /// repository has. A real root commit of a shallow repository gives the same
    /// answer, which is the stricter one.
    pub fn range_is_cut(&self, base: &str) -> bool {
        if !self.is_shallow() {
            return false;
        }
        // A base that the clone does not have gives an error: the history is cut.
        let Ok(commits) = self.first_parent_commits(base) else {
            return true;
        };
        commits.first().is_some_and(|oldest| {
            self.run(&["rev-parse", "--verify", "-q", &format!("{oldest}^")])
                .is_err()
        })
    }

    /// The entries of the tree of the commit `rev` for `paths`, as (mode, object id,
    /// path as bytes). A path that the tree does not have, and a folder, are not
    /// listed. It has the form of the entries of the code tree, so
    /// `record::tree_hash` can hash it (design 0.8.0, D73 item 5).
    pub fn tree_entries_at(
        &self,
        rev: &str,
        paths: &[String],
    ) -> Result<Vec<(String, String, Vec<u8>)>, String> {
        let mut out: Vec<(String, String, Vec<u8>)> = Vec::new();
        for chunk in paths.chunks(100) {
            let mut args: Vec<&str> = vec!["ls-tree", "-r", "-z", "--full-tree", rev, "--"];
            args.extend(chunk.iter().map(String::as_str));
            let text = self.run(&args)?;
            for rec in text.split(|b| *b == 0).filter(|r| !r.is_empty()) {
                let Some(tab) = rec.iter().position(|b| *b == b'\t') else {
                    continue;
                };
                let meta = String::from_utf8_lossy(&rec[..tab]);
                let path = &rec[tab + 1..];
                // `ls-tree -r` lists the files below a folder that a path names.
                if !chunk.iter().any(|p| p.as_bytes() == path) {
                    continue;
                }
                let mut it = meta.split(' ');
                let (mode, _ty, oid) = (
                    it.next().unwrap_or(""),
                    it.next().unwrap_or(""),
                    it.next().unwrap_or(""),
                );
                out.push((mode.to_string(), oid.to_string(), path.to_vec()));
            }
        }
        Ok(out)
    }

    /// The command `git diff` of the follow-up (design 0.8.0, D73 item 8): the same
    /// options in each configuration of the user. The 2 sides are `from`, a commit,
    /// and `to`: a commit, or `None` for the head tree (the index for a `staged`
    /// `Git`, else the working tree). The paths are literal. `extra` is added after
    /// the fixed options.
    fn follow_diff_run(
        &self,
        from: &str,
        to: Option<&str>,
        paths: &[String],
        extra: &[&str],
    ) -> Result<Vec<u8>, String> {
        let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
        let order = format!("-O{null}");
        let mut args: Vec<String> = [
            "-c",
            "core.quotePath=true",
            "-c",
            "core.abbrev=auto",
            "-c",
            "core.fileMode=true",
            "-c",
            "core.whitespace=",
            "-c",
            "diff.noprefix=false",
            "-c",
            "diff.mnemonicPrefix=false",
            "-c",
            "diff.relative=false",
            "-c",
            "diff.suppressBlankEmpty=false",
            "-c",
            "diff.renames=false",
            "-c",
            "diff.algorithm=myers",
            "-c",
            "diff.context=3",
            "-c",
            "diff.interHunkContext=0",
            "-c",
            "diff.wsErrorHighlight=none",
            "-c",
            "diff.ignoreSubmodules=none",
            "-c",
            "diff.indentHeuristic=true",
            "-c",
            "diff.orderFile=",
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--color-moved=no",
            "--full-index",
            "--no-renames",
            "--diff-algorithm=myers",
            "--indent-heuristic",
            "--inter-hunk-context=0",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            "-U3",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        args.push(order);
        args.extend(extra.iter().map(|s| s.to_string()));
        match to {
            Some(t) => {
                args.push(from.to_string());
                args.push(t.to_string());
            }
            None => {
                if self.staged {
                    args.push("--cached".to_string());
                }
                args.push(from.to_string());
            }
        }
        args.push("--".to_string());
        args.extend(paths.iter().map(|p| format!(":(literal){p}")));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = self
            .cmd(&refs)
            .env("GIT_CONFIG_GLOBAL", null)
            .env("GIT_CONFIG_SYSTEM", null)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| format!("cannot run git: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "git diff failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(out.stdout)
    }

    /// The text of the diff of `paths` between `from` and `to` with the fixed
    /// options of the follow-up ([`Git::follow_diff_run`]).
    pub fn follow_diff(
        &self,
        from: &str,
        to: Option<&str>,
        paths: &[String],
    ) -> Result<Vec<u8>, String> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        self.follow_diff_run(from, to, paths, &[])
    }

    /// The paths of `paths` that the diff between `from` and `to` shows as binary
    /// files: `git diff --numstat` prints `-` for them.
    pub fn follow_binary_paths(
        &self,
        from: &str,
        to: Option<&str>,
        paths: &[String],
    ) -> Result<Vec<String>, String> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let out = self.follow_diff_run(from, to, paths, &["--numstat", "-z"])?;
        let mut found = Vec::new();
        // `-z` with `--numstat`: `<added>\t<deleted>\t<path>\0`.
        for rec in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let text = String::from_utf8_lossy(rec);
            let mut it = text.splitn(3, '\t');
            if it.next() == Some("-")
                && it.next() == Some("-")
                && let Some(p) = it.next()
            {
                found.push(p.to_string());
            }
        }
        Ok(found)
    }

    /// The ignore rule of git for a path, as `<source>:<line>:<pattern>`, or
    /// `None` if no rule ignores it (`git check-ignore -v`). A tracked file is
    /// never ignored.
    pub fn ignore_rule(&self, path: &str) -> Option<String> {
        let out = self
            .cmd(&["check-ignore", "-v", "--", path])
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let rule = text.lines().next()?.split('\t').next()?.trim();
        (!rule.is_empty()).then(|| rule.to_string())
    }

    /// The root of the repository.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// True if the head tree is the git index (`check --staged`).
    pub fn is_staged(&self) -> bool {
        self.staged
    }

    /// Returns the commits (id and committer date) that touched a path, the
    /// newest first. A touch is an addition, a change or a deletion of the
    /// file. The path is a literal path from the repository root.
    pub fn file_log(&self, rev: &str, path: &str) -> Result<Vec<(String, i64)>, String> {
        let spec = format!(":(literal){path}");
        let out = self.run(&[
            "-c",
            "log.showRoot=true",
            "log",
            "--no-renames",
            "--format=%H %ct",
            rev,
            "--",
            &spec,
        ])?;
        Ok(String::from_utf8_lossy(&out)
            .lines()
            .filter_map(|l| {
                let (id, t) = l.split_once(' ')?;
                Some((id.to_string(), t.parse().ok()?))
            })
            .collect())
    }

    /// Returns the folders (without `/intent.md`) under `dir` whose
    /// `intent.md` a commit of `<base>..<head>` adds, and that are in neither
    /// the tree of `base` nor the tree of `head`. Such a change was added and
    /// finished (or removed) in the branch. `dir` is the folder of the
    /// `intent` layer, from the repository root, with no final `/`. The
    /// result is sorted.
    pub fn added_intents(&self, base: &str, head: &str, dir: &str) -> Result<Vec<String>, String> {
        let range = format!("{base}..{head}");
        let spec = intent_glob(dir);
        let out = self.run(&[
            "log",
            "--no-renames",
            "--diff-filter=A",
            "--name-only",
            "--format=",
            "-z",
            &range,
            "--",
            &spec,
        ])?;
        let mut folders: Vec<String> = String::from_utf8_lossy(&out)
            .split('\0')
            .map(|p| p.trim_start_matches('\n'))
            .filter_map(|p| p.strip_suffix("/intent.md"))
            .map(str::to_string)
            .collect();
        folders.sort();
        folders.dedup();
        if folders.is_empty() {
            return Ok(folders);
        }
        let mut present: HashSet<String> = HashSet::new();
        for rev in [base, head] {
            present.extend(self.files_under(rev, dir)?);
        }
        folders.retain(|f| !present.contains(&format!("{f}/intent.md")));
        Ok(folders)
    }

    /// Lists the files under `dir` in the tree of a commit.
    fn files_under(&self, rev: &str, dir: &str) -> Result<Vec<String>, String> {
        let mut args = vec!["ls-tree", "-r", "-z", "--full-tree", rev];
        if !dir.is_empty() {
            args.push("--");
            args.push(dir);
        }
        let out = self.run(&args)?;
        let mut v = Vec::new();
        for rec in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let rec = String::from_utf8_lossy(rec);
            if let Some((_, path)) = rec.split_once('\t') {
                v.push(path.to_string());
            }
        }
        Ok(v)
    }

    /// Returns the commits of the history of `HEAD` that deleted an
    /// `intent.md` under `dir` (the folder of the `intent` layer, from the
    /// repository root, with no final `/`), the newest first. With `since`,
    /// only the commits of `<since>..HEAD`. A move inside `dir` is not a
    /// deletion. A move out of `dir` reads as one (see `moved_out`). The
    /// command `git log` follows every parent and shows no merge commit: a squash, a merge
    /// commit and a rebase merge each give one entry for a deleted file. An
    /// entry is the non-merge commit that deleted the file. Its parent gives
    /// the status of the intent before the deletion.
    pub fn deleted_intents(
        &self,
        dir: &str,
        since: Option<&str>,
    ) -> Result<Vec<DeletedIntent>, String> {
        self.walk_deleted(dir, since, false)
    }

    /// Like `deleted_intents`, with the first-parent line of `HEAD` only. A
    /// merge commit shows its diff against its first parent, so the entry of a
    /// merge commit or of a squash commit is the commit that reached the
    /// default branch. A rebase merge has one entry, the commit that deleted
    /// the file. The `parent` of an entry is its first parent.
    pub fn deleted_intents_first_parent(&self, dir: &str) -> Result<Vec<DeletedIntent>, String> {
        self.walk_deleted(dir, None, true)
    }

    fn walk_deleted(
        &self,
        dir: &str,
        since: Option<&str>,
        first_parent: bool,
    ) -> Result<Vec<DeletedIntent>, String> {
        let head = self.head_rev();
        let range = since.map_or(head.to_string(), |s| format!("{s}..{head}"));
        let spec = intent_glob(dir);
        let mut args = vec![
            "log",
            "-M",
            "--diff-filter=D",
            "--name-only",
            "--format=%x01%H %P|%ct",
            "-z",
        ];
        if first_parent {
            args.extend(["-m", "--first-parent"]);
        }
        args.extend([range.as_str(), "--", spec.as_str()]);
        let out = self.run(&args)?;
        let mut found = Vec::new();
        let mut head: Option<(String, Vec<String>, i64)> = None;
        let mut first = false;
        for rec in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let rec = String::from_utf8_lossy(rec);
            if let Some(h) = rec.strip_prefix('\x01') {
                head = parse_commit_header(h);
                first = true;
                continue;
            }
            let path = if first {
                rec.strip_prefix('\n').unwrap_or(&rec)
            } else {
                &rec
            };
            first = false;
            let Some((commit, parents, time)) = &head else {
                continue;
            };
            // A merge commit has no diff here, and the check keeps a
            // guard against a git that shows one. The first-parent walk
            // wants the merge commits.
            if (!first_parent && parents.len() > 1) || !path.ends_with("/intent.md") {
                continue;
            }
            found.push(DeletedIntent {
                commit: commit.clone(),
                parent: parents.first().cloned(),
                time: *time,
                path: path.to_string(),
            });
        }
        Ok(found)
    }

    /// Tells for each entry of a walk of deleted intents if the commit moved
    /// the file instead. `dir` is the folder of the `intent` layer, as for
    /// `deleted_intents`. The result has one item for each entry, in order.
    ///
    /// An entry is a move out only if all 3 conditions are true (design 0.7.0,
    /// D31):
    ///
    /// 1. The deleted file is the source of a rename in the diff of the
    ///    commit against its (first) parent. The diff has no pathspec, so the
    ///    new path can be anywhere.
    /// 2. The rename is `R100`: the new file is the same text. Else the front
    ///    matter `aliases` of the new file, in the tree of the commit, holds
    ///    the old id of the intent. `spec-dna mv` and `upgrade` write it.
    ///    `finish` never does. Git can pair a deletion with a new file of the
    ///    same commit that copies much of its text, so condition 1 alone is not
    ///    enough (design 0.6.1, D10).
    /// 3. The same diff has no other record that deletes or renames a file of
    ///    the change folder (the folder of the `intent.md`). A commit of
    ///    `finish` removes the other files of the folder, and a `git mv` of the
    ///    whole folder renames them: in both cases the folder leaves the
    ///    layer, so the change ended.
    ///
    /// The code reads the records of the one `git diff-tree` that it runs for
    /// each entry. The old id is the path with no `.md`, from a root. A root
    /// is the folder `dir` or one of its parents, so the code tries each of
    /// them.
    pub fn moved_out(&self, dir: &str, entries: &[DeletedIntent]) -> Result<Vec<bool>, String> {
        let mut result = vec![false; entries.len()];
        let mut wanted: Vec<(usize, (String, String))> = Vec::new();
        for (i, e) in entries.iter().enumerate() {
            let Some(parent) = &e.parent else { continue };
            let out = self.run_offline(&[
                "diff-tree",
                "-r",
                "-M",
                "--name-status",
                "-z",
                parent,
                &e.commit,
            ])?;
            let records = diff_records(&out);
            let Some(rename) = records
                .iter()
                .find(|r| r.status.starts_with('R') && r.old == e.path)
            else {
                continue;
            };
            if folder_leaves(&records, &e.path) {
                continue;
            }
            let to = rename.new.clone().unwrap_or_default();
            if rename.status == "R100" {
                result[i] = true;
            } else {
                wanted.push((i, (e.commit.clone(), to)));
            }
        }
        let specs: Vec<(String, String)> = wanted.iter().map(|(_, s)| s.clone()).collect();
        let texts = self.read_at(&specs)?;
        for ((i, _), text) in wanted.iter().zip(texts) {
            let Some(text) = text else { continue };
            let ids = old_ids(&entries[*i].path, dir);
            result[*i] = front_matter_aliases(&String::from_utf8_lossy(&text))
                .iter()
                .any(|a| ids.contains(a));
        }
        Ok(result)
    }

    /// Returns each touch of an `intent.md`, `spec.md` or `plan.md` that is
    /// one level under `dir` (the folder of the `intent` layer, from the
    /// repository root, with no final `/`), in the history of `HEAD`. The
    /// order is the topological order, the newest first: a parent never comes
    /// before its child. It is not the order of the committer dates, which a
    /// history does not keep in order. A commit that touches 2 files gives 2
    /// entries, one after the other. A merge commit gives no entry. A rename of the
    /// folder inside `dir` is a touch of the new path, with the old path in
    /// `from`. A move out of `dir` reads as a deletion (see `moved_out`).
    pub fn artifact_touches(&self, dir: &str) -> Result<Vec<ArtifactTouch>, String> {
        let specs: Vec<String> = ["intent.md", "spec.md", "plan.md"]
            .iter()
            .map(|n| artifact_glob(dir, n))
            .collect();
        let mut args = vec![
            "-c",
            "log.showRoot=true",
            "log",
            "--topo-order",
            "-M",
            "--name-status",
            "--format=%x01%H %P|%ct",
            "-z",
            self.head_rev(),
            "--",
        ];
        args.extend(specs.iter().map(String::as_str));
        let out = self.run_offline(&args)?;
        let mut found = Vec::new();
        let mut head: Option<(String, Vec<String>, i64)> = None;
        // After a header come the records of a status and one path, or of a
        // status of a rename and 2 paths. The first record after a header
        // starts with a line feed.
        let mut status: Option<char> = None;
        let mut old: Option<String> = None;
        for rec in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let rec = String::from_utf8_lossy(rec);
            if let Some(h) = rec.strip_prefix('\x01') {
                head = parse_commit_header(h);
                status = None;
                old = None;
                continue;
            }
            let rec = rec.strip_prefix('\n').unwrap_or(&rec);
            let Some(st) = status else {
                status = rec.chars().next();
                continue;
            };
            if st == 'R' && old.is_none() {
                old = Some(rec.to_string());
                continue;
            }
            status = None;
            let Some((commit, parents, time)) = &head else {
                continue;
            };
            let kind = match st {
                'A' => PathChange::Added,
                'D' => PathChange::Deleted,
                _ => PathChange::Modified,
            };
            found.push(ArtifactTouch {
                commit: commit.clone(),
                parents: parents.clone(),
                time: *time,
                path: rec.to_string(),
                kind,
                from: old.take(),
            });
        }
        Ok(found)
    }

    /// Returns, for each commit, the paths that it changes against its first
    /// parent. A merge commit shows the whole diff of its branch. A commit
    /// that git does not have is an error. It runs one git command.
    pub fn first_parent_paths(
        &self,
        commits: &[String],
    ) -> Result<HashMap<String, Vec<String>>, String> {
        let mut out = HashMap::new();
        if commits.is_empty() {
            return Ok(out);
        }
        let input: String = commits.iter().map(|c| format!("{c}\n")).collect();
        let text = self.run_with_input(
            &[
                "-c",
                "log.showRoot=true",
                "log",
                "--no-walk=unsorted",
                "--stdin",
                "-m",
                "--first-parent",
                "--no-renames",
                "--name-only",
                "--format=%x01%H",
                "-z",
            ],
            input,
        )?;
        for (id, paths) in parse_path_log(&text) {
            out.insert(id, paths);
        }
        Ok(out)
    }

    /// Reads files of commits with one `git cat-file --batch` process. Each
    /// spec is a commit and a path from the repository root. The result has one
    /// item for each spec, in the same order: `None` if the commit has no such
    /// file, or the path is not a file.
    pub fn read_at(&self, specs: &[(String, String)]) -> Result<Vec<Option<Vec<u8>>>, String> {
        let mut out: Vec<Option<Vec<u8>>> = Vec::with_capacity(specs.len());
        if specs.is_empty() {
            return Ok(out);
        }
        // In a partial clone, an absent blob is `None`: no command here
        // fetches it.
        let mut child = self
            .cmd(&["cat-file", "--batch"])
            .env("GIT_NO_LAZY_FETCH", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot run git cat-file: {e}"))?;
        let mut stdin = child.stdin.take().unwrap();
        // A name with a line feed cannot go on a line. It reads as absent.
        let input: String = specs
            .iter()
            .map(|(rev, path)| {
                if path.contains('\n') {
                    "missing:\n".to_string()
                } else {
                    format!("{rev}:{path}\n")
                }
            })
            .collect();
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
        let mut r = BufReader::new(child.stdout.take().unwrap());
        let mut header = String::new();
        for _ in specs {
            header.clear();
            if r.read_line(&mut header).map_err(|e| e.to_string())? == 0 {
                out.push(None);
                continue;
            }
            let line = header.trim_end();
            let parts: Vec<&str> = line.split(' ').collect();
            let body = if line.ends_with(" missing") || parts.len() != 3 {
                None
            } else {
                Some(
                    parts[2]
                        .parse::<usize>()
                        .map_err(|_| "bad cat-file header".to_string())?,
                )
            };
            let Some(size) = body else {
                out.push(None);
                continue;
            };
            let mut buf = vec![0u8; size + 1];
            r.read_exact(&mut buf).map_err(|e| e.to_string())?;
            buf.pop();
            out.push((parts[1] == "blob").then_some(buf));
        }
        let _ = writer.join();
        let _ = child.wait();
        Ok(out)
    }

    /// Reads a file of the head tree: the git index for a `staged` `Git`, else
    /// the file of the working tree. `None` if the file is absent or is not a
    /// file. The path is from the repository root.
    pub fn head_file(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        if self.staged {
            // The spec `:<path>` names the entry of the index (stage 0).
            let got = self.read_at(&[(String::new(), path.to_string())])?;
            return Ok(got.into_iter().next().flatten());
        }
        if let Some(rev) = &self.head {
            let got = self.read_at(&[(rev.clone(), path.to_string())])?;
            return Ok(got.into_iter().next().flatten());
        }
        Ok(std::fs::read(self.root.join(path)).ok())
    }

    /// Like [`Git::head_file`], for a file with a size limit from the caller. It
    /// gives `None` for an absent file, for anything that is not a regular file
    /// (a link, a folder, a device), and for a file of more than `limit` bytes.
    /// [`Git::head_file_checked`] separates the cases.
    pub fn head_file_limited(&self, path: &str, limit: usize) -> Result<Option<Vec<u8>>, String> {
        Ok(match self.head_file_checked(path, limit)? {
            Limited::Bytes(b) => Some(b),
            _ => None,
        })
    }

    /// Reads a head file with a size limit: the file of the working tree, or the index
    /// entry for a `staged` `Git`. It reads at most `limit` bytes and never
    /// follows a link, so a link to a huge file costs nothing. For a `staged`
    /// `Git`, the mode and the size of the blob come before the read.
    pub fn head_file_checked(&self, path: &str, limit: usize) -> Result<Limited, String> {
        if self.staged {
            let entry = self.run(&["ls-files", "-s", "-z", "--", path])?;
            if entry.is_empty() {
                return Ok(Limited::Absent);
            }
            // One entry whose path is `path` (a folder lists its files), and a
            // regular mode.
            let mut want = format!("\t{path}").into_bytes();
            want.push(0);
            let regular = entry.starts_with(b"100644 ") || entry.starts_with(b"100755 ");
            if !regular || !entry.ends_with(&want) || entry.iter().filter(|b| **b == 0).count() != 1
            {
                return Ok(Limited::NotRegular);
            }
            let size = self.run(&["cat-file", "-s", &format!(":{path}")])?;
            let size: usize = String::from_utf8_lossy(&size)
                .trim()
                .parse()
                .map_err(|_| format!("bad size of `{path}` from git"))?;
            if size > limit {
                return Ok(Limited::TooBig);
            }
            return Ok(match self.head_file(path)? {
                Some(b) => Limited::Bytes(b),
                None => Limited::Absent,
            });
        }
        if let Some(rev) = &self.head {
            return self.commit_file_checked(rev, path, limit);
        }
        Ok(read_limited(&self.root.join(path), limit))
    }

    /// The file `path` of the commit `rev`, with a size limit, as
    /// [`Git::head_file_checked`] reads the index: the mode and the size come
    /// before the read.
    fn commit_file_checked(&self, rev: &str, path: &str, limit: usize) -> Result<Limited, String> {
        let entry = self.run(&["ls-tree", "-z", rev, "--", path])?;
        if entry.is_empty() {
            return Ok(Limited::Absent);
        }
        // One entry whose path is `path` (a folder lists its entries), a blob, and
        // a regular mode.
        let mut want = format!("\t{path}").into_bytes();
        want.push(0);
        let regular = entry.starts_with(b"100644 blob ") || entry.starts_with(b"100755 blob ");
        if !regular || !entry.ends_with(&want) || entry.iter().filter(|b| **b == 0).count() != 1 {
            return Ok(Limited::NotRegular);
        }
        let size = self.run(&["cat-file", "-s", &format!("{rev}:{path}")])?;
        let size: usize = String::from_utf8_lossy(&size)
            .trim()
            .parse()
            .map_err(|_| format!("bad size of `{path}` from git"))?;
        if size > limit {
            return Ok(Limited::TooBig);
        }
        Ok(match self.head_file(path)? {
            Some(b) => Limited::Bytes(b),
            None => Limited::Absent,
        })
    }

    /// True if the head entry of `path` is a symbolic link: the file of the
    /// working tree, or the entry of the git index (mode 120000) for a
    /// `staged` `Git`. The path is from the repository root. A path that is
    /// absent gives `false`. The 2 modes give one answer for a link, where
    /// `head_file` gives the target in the working tree and the link text in
    /// the index (ADR 0019).
    pub fn head_is_symlink(&self, path: &str) -> bool {
        if self.staged {
            return self
                .run(&["ls-files", "-s", "-z", "--", path])
                .is_ok_and(|out| out.starts_with(b"120000 "));
        }
        if let Some(rev) = &self.head {
            return self
                .run(&["ls-tree", "-z", rev, "--", path])
                .is_ok_and(|out| out.starts_with(b"120000 "));
        }
        std::fs::symlink_metadata(self.root.join(path)).is_ok_and(|m| m.file_type().is_symlink())
    }

    /// Runs a git command with `input` on its standard input.
    fn run_with_input(&self, args: &[&str], input: String) -> Result<Vec<u8>, String> {
        self.run_with_bytes(args, input.into_bytes())
    }

    /// Like `run_with_input`, for input that is bytes and not text.
    fn run_with_bytes(&self, args: &[&str], input: Vec<u8>) -> Result<Vec<u8>, String> {
        let mut child = self
            .cmd(args)
            .env("GIT_NO_LAZY_FETCH", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run git: {e}"))?;
        let mut stdin = child.stdin.take().unwrap();
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(&input);
        });
        let out = child
            .wait_with_output()
            .map_err(|e| format!("cannot run git: {e}"))?;
        let _ = writer.join();
        if !out.status.success() {
            return Err(format!(
                "git {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(out.stdout)
    }

    /// Reads the messages of commits with one `git cat-file --batch` process.
    /// The result has one item for each id, in order. A commit that git cannot
    /// read gives `None`. The message is the text after the first empty line of
    /// the commit object, so a signature or a merge tag in the header does not
    /// matter.
    pub fn commit_messages(&self, ids: &[String]) -> Result<Vec<Option<String>>, String> {
        let objects = self.read_blobs(ids)?;
        Ok(ids
            .iter()
            .map(|id| {
                let raw = objects.get(id)?;
                let at = raw.windows(2).position(|w| w == b"\n\n")?;
                Some(String::from_utf8_lossy(&raw[at + 2..]).into_owned())
            })
            .collect())
    }

    /// Reads blobs with one `git cat-file --batch` process.
    pub fn read_blobs(&self, ids: &[String]) -> Result<HashMap<String, Vec<u8>>, String> {
        let mut out = HashMap::new();
        if ids.is_empty() {
            return Ok(out);
        }
        let mut child = self
            .cmd(&["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot run git cat-file: {e}"))?;
        let mut stdin = child.stdin.take().unwrap();
        let input: String = ids.iter().map(|i| format!("{i}\n")).collect();
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
        let mut r = BufReader::new(child.stdout.take().unwrap());
        let mut header = String::new();
        for _ in ids {
            header.clear();
            if r.read_line(&mut header).map_err(|e| e.to_string())? == 0 {
                break;
            }
            let parts: Vec<&str> = header.trim_end().split(' ').collect();
            if parts.len() != 3 {
                continue; // "<id> missing"
            }
            let size: usize = parts[2]
                .parse()
                .map_err(|_| "bad cat-file header".to_string())?;
            let mut buf = vec![0u8; size + 1];
            r.read_exact(&mut buf).map_err(|e| e.to_string())?;
            buf.pop();
            out.insert(parts[0].to_string(), buf);
        }
        let _ = writer.join();
        let _ = child.wait();
        Ok(out)
    }

    /// Returns the tracked files of the whole tree that differ from the git
    /// index in the working tree: (modified, deleted). `git diff-files` does
    /// not refresh the index, so it never writes it. A file with a new
    /// modification time but the same content can be in `modified`.
    pub fn diff_files(&self) -> Result<(HashSet<String>, HashSet<String>), String> {
        let out = self.run(&[
            "diff-files",
            "--name-status",
            "-z",
            "--no-renames",
            "--ignore-submodules=all",
        ])?;
        let (mut modified, mut deleted) = (HashSet::new(), HashSet::new());
        let mut recs = out.split(|b| *b == 0).filter(|r| !r.is_empty());
        while let (Some(status), Some(path)) = (recs.next(), recs.next()) {
            let path = String::from_utf8_lossy(path).into_owned();
            if status.first() == Some(&b'D') {
                deleted.insert(path);
            } else {
                modified.insert(path);
            }
        }
        Ok((modified, deleted))
    }

    /// Reads the blobs of at most `max` bytes. A larger blob is not read. In a
    /// partial clone, git does not fetch an absent blob, so it is not in the
    /// result.
    pub fn read_small_blobs(
        &self,
        ids: &[String],
        max: u64,
    ) -> Result<HashMap<String, Vec<u8>>, String> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let input: String = ids.iter().map(|i| format!("{i}\n")).collect();
        let mut child = self
            .cmd(&["cat-file", "--batch-check"])
            .env("GIT_NO_LAZY_FETCH", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot run git cat-file: {e}"))?;
        let mut stdin = child.stdin.take().unwrap();
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
        let mut text = String::new();
        child
            .stdout
            .take()
            .unwrap()
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
        let _ = writer.join();
        let _ = child.wait();
        let small: Vec<String> = text
            .lines()
            .filter_map(|l| {
                let p: Vec<&str> = l.split(' ').collect();
                (p.len() == 3 && p[1] == "blob" && p[2].parse::<u64>().is_ok_and(|n| n <= max))
                    .then(|| p[0].to_string())
            })
            .collect();
        self.read_blobs(&small)
    }

    /// Returns the words that occur as whole words in the working tree, outside
    /// of Markdown files. It searches tracked files, and with `untracked` also
    /// the untracked files that git does not ignore. Binary files do not count.
    pub fn grep_words(&self, words: &[String], untracked: bool) -> Result<HashSet<String>, String> {
        let mut found = HashSet::new();
        if words.is_empty() {
            return Ok(found);
        }
        // The flags override the grep settings of the user's git config.
        let mut args: Vec<&str> = vec![
            "grep",
            "-I",
            "-w",
            "-F",
            "-o",
            "-h",
            "--no-color",
            "--no-line-number",
            "--no-column",
        ];
        if self.staged {
            args.push("--cached");
        } else if untracked {
            args.push("--untracked");
        }
        for w in words {
            args.push("-e");
            args.push(w);
        }
        args.extend([
            "--",
            ".",
            ":(exclude,glob)**/*.md",
            ":(exclude,glob)**/*.markdown",
        ]);
        let out = self
            .cmd(&args)
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| format!("cannot run git: {e}"))?;
        // `git grep` exits with 1 when nothing matches.
        match out.status.code() {
            Some(0) | Some(1) => {}
            _ => {
                return Err(format!(
                    "git grep failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
        }
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            found.insert(line.to_string());
        }
        Ok(found)
    }

    /// Returns each line that contains `text`, as (path, line number, line).
    /// Without `rev`, it searches the working tree: tracked files, and with
    /// `untracked` also the untracked files that git does not ignore. With
    /// `rev`, it searches that commit. Binary files do not count.
    /// `globs` limits the search to the paths that match one of them (git
    /// `glob` pathspecs: `*` stays in one segment, `**` crosses segments).
    pub fn grep_lines(
        &self,
        text: &str,
        rev: Option<&str>,
        untracked: bool,
        globs: &[String],
    ) -> Result<Vec<(String, u32, String)>, String> {
        let mut args: Vec<&str> = vec![
            "grep",
            "-I",
            "-F",
            "-z",
            "-n",
            "--no-color",
            "--no-column",
            "-e",
            text,
        ];
        if self.staged && rev.is_none() {
            args.push("--cached");
        } else if untracked && rev.is_none() {
            args.push("--untracked");
        }
        if let Some(r) = rev {
            args.push(r);
        }
        args.push("--");
        // A glob that git does not accept as a pathspec (with `..`, or empty
        // after the slashes) turns the limit off. The caller filters the
        // paths.
        let specs: Vec<String> = globs
            .iter()
            .map(|g| g.trim_matches('/'))
            .map(|g| format!(":(glob){g}"))
            .collect();
        let limit = globs.iter().all(|g| {
            let g = g.trim_matches('/');
            !g.is_empty() && !g.split('/').any(|s| s == ".." || s == ".")
        });
        if limit {
            args.extend(specs.iter().map(String::as_str));
        }
        let out = self
            .cmd(&args)
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| format!("cannot run git: {e}"))?;
        // `git grep` exits with 1 when nothing matches.
        match out.status.code() {
            Some(0) | Some(1) => {}
            _ => {
                return Err(format!(
                    "git grep failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
        }
        // Each record is `path NUL line NUL text LF`. With a revision, the
        // path starts with `<rev>:`.
        let prefix = rev.map(|r| format!("{r}:")).unwrap_or_default();
        let mut found = Vec::new();
        let stdout = String::from_utf8_lossy(&out.stdout);
        for rec in stdout.split_terminator('\n') {
            let mut parts = rec.splitn(3, '\0');
            let (Some(path), Some(line), Some(body)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let path = path.strip_prefix(prefix.as_str()).unwrap_or(path);
            if let Ok(n) = line.parse() {
                found.push((path.to_string(), n, body.to_string()));
            }
        }
        Ok(found)
    }

    /// Returns the default branch: the branch of `origin/HEAD`, or a local
    /// `main` or `master`, or the current branch, or `main`. It reads local
    /// refs only, without the network.
    pub fn default_branch(&self) -> String {
        let out = |args: &[&str]| {
            self.run(args)
                .ok()
                .map(|o| String::from_utf8_lossy(&o).trim().to_string())
                .filter(|s| !s.is_empty())
        };
        if let Some(b) = out(&[
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ]) {
            return b.strip_prefix("origin/").unwrap_or(&b).to_string();
        }
        for b in ["main", "master"] {
            if out(&[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("refs/heads/{b}"),
            ])
            .is_some()
            {
                return b.to_string();
            }
        }
        out(&["symbolic-ref", "--quiet", "--short", "HEAD"]).unwrap_or_else(|| "main".to_string())
    }

    /// The paths that make the working tree not clean (D151): a staged change,
    /// an unstaged change, and an untracked file that git does not ignore.
    /// An untracked folder is one path. The list is in the order of git.
    pub fn unclean_paths(&self) -> Result<Vec<String>, String> {
        let out = self.run(&["status", "--porcelain", "-z", "--untracked-files=normal"])?;
        let mut paths = Vec::new();
        let mut recs = out.split(|b| *b == 0).filter(|r| !r.is_empty());
        while let Some(rec) = recs.next() {
            let rec = String::from_utf8_lossy(rec);
            let (xy, path) = rec.split_at(rec.len().min(2));
            paths.push(path.trim_start().to_string());
            // A rename or a copy is followed by its source path.
            if xy.contains(['R', 'C']) {
                recs.next();
            }
        }
        Ok(paths)
    }

    pub fn mv(&self, from: &str, to: &str) -> Result<(), String> {
        self.run(&["mv", "--", from, to]).map(|_| ())
    }

    /// Stages the paths with `git add -A`: a new file, an edit and a deletion.
    /// Each path is a literal path of the repository (no glob). It writes the
    /// git index and it makes no commit.
    pub fn add_paths(&self, paths: &[String]) -> Result<(), String> {
        if paths.is_empty() {
            return Ok(());
        }
        let specs: Vec<String> = paths.iter().map(|p| format!(":(literal){p}")).collect();
        let mut args = vec!["add", "-A", "--"];
        args.extend(specs.iter().map(String::as_str));
        self.run(&args).map(|_| ())
    }

    /// Returns true if an ignore rule of git matches the path. A tracked
    /// file is never ignored.
    pub fn is_ignored(&self, path: &str) -> bool {
        self.cmd(&["check-ignore", "-q", "--", path])
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    pub fn is_tracked(&self, path: &str) -> bool {
        self.run(&["ls-files", "--error-unmatch", "--", path])
            .is_ok()
    }
}

/// One record of `git diff-tree -r -M --name-status -z`.
struct DiffRecord {
    /// The status, such as `D`, `A`, `M` or `R100`.
    status: String,
    /// The path, or the old path of a rename.
    old: String,
    /// The new path of a rename or a copy.
    new: Option<String>,
}

/// Reads the output of `git log -m --first-parent --name-only -z
/// --format=%x01%H`: the commits in the order of the output, each with its
/// paths. A header record starts with `\x01`. A path record follows it. The
/// first path record starts with the line feed that git writes after the
/// message, and so does a header after a commit with no path.
fn parse_path_log(text: &[u8]) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut first = false;
    for rec in text.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let rec = String::from_utf8_lossy(rec);
        let rec: &str = if first || rec.starts_with("\n\x01") {
            rec.strip_prefix('\n').unwrap_or(&rec)
        } else {
            &rec
        };
        if let Some(h) = rec.strip_prefix('\x01') {
            out.push((h.trim().to_string(), Vec::new()));
            first = true;
            continue;
        }
        first = false;
        if let Some((_, paths)) = out.last_mut()
            && !rec.is_empty()
        {
            paths.push(rec.to_string());
        }
    }
    out
}

/// Reads the records of the output of `git diff-tree -r -M --name-status -z`.
fn diff_records(out: &[u8]) -> Vec<DiffRecord> {
    let mut recs = out
        .split(|b| *b == 0)
        .filter(|r| !r.is_empty())
        .map(String::from_utf8_lossy);
    let mut found = Vec::new();
    while let Some(status) = recs.next() {
        let Some(old) = recs.next() else { break };
        let new = if status.starts_with(['R', 'C']) {
            let Some(n) = recs.next() else { break };
            Some(n.into_owned())
        } else {
            None
        };
        found.push(DiffRecord {
            status: status.into_owned(),
            old: old.into_owned(),
            new,
        });
    }
    found
}

/// True if the diff deletes or renames a file of the folder of `intent`
/// (the path of an `intent.md`) other than `intent` itself.
fn folder_leaves(records: &[DiffRecord], intent: &str) -> bool {
    let folder = intent.rsplit_once('/').map_or("", |(d, _)| d);
    let prefix = format!("{folder}/");
    records.iter().any(|r| {
        r.old != intent
            && (r.status.starts_with('D') || r.status.starts_with('R'))
            && (folder.is_empty() || r.old.starts_with(&prefix))
    })
}

/// The ids that the file `path` had before a move: the path with no `.md`,
/// from the repository root and from each folder that holds `dir`.
fn old_ids(path: &str, dir: &str) -> Vec<String> {
    let stem = path.strip_suffix(".md").unwrap_or(path);
    let mut ids = vec![stem.to_string()];
    for (i, _) in dir.trim_matches('/').match_indices('/') {
        if let Some(rest) = stem.get(i + 1..) {
            ids.push(rest.to_string());
        }
    }
    ids
}

/// Reads the list `aliases` of the front matter of a document. It reads the
/// block list and the inline list of the YAML subset of the front matter. A
/// text with no front matter gives no alias.
fn front_matter_aliases(text: &str) -> Vec<String> {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return Vec::new();
    }
    let unquote = |v: &str| v.trim().trim_matches(|c| c == '"' || c == '\'').to_string();
    let mut found = Vec::new();
    let mut in_list = false;
    for line in lines {
        let line = line.trim_end();
        if line == "---" {
            break;
        }
        if let Some(rest) = line.strip_prefix("aliases:") {
            let rest = rest.trim();
            if let Some(inner) = rest.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
                found.extend(inner.split(',').map(unquote).filter(|a| !a.is_empty()));
                in_list = false;
            } else {
                in_list = rest.is_empty();
            }
        } else if in_list {
            match line.trim_start().strip_prefix("- ") {
                Some(item) => found.push(unquote(item)),
                None if line.starts_with([' ', '\t']) || line.is_empty() => {}
                None => in_list = false,
            }
        }
    }
    found
}

/// Reads `<id> <parents>|<seconds>` of a commit header.
fn parse_commit_header(h: &str) -> Option<(String, Vec<String>, i64)> {
    let (ids, time) = h.trim().rsplit_once('|')?;
    let mut parts = ids.split(' ').filter(|p| !p.is_empty());
    let commit = parts.next()?.to_string();
    let parents = parts.map(str::to_string).collect();
    Some((commit, parents, time.trim().parse().ok()?))
}

/// Escapes the characters that a git `glob` pathspec reads as magic.
fn glob_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '*' | '?' | '[' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The pathspec of the `intent.md` files one level under `dir`.
fn intent_glob(dir: &str) -> String {
    let dir = dir.trim_matches('/');
    if dir.is_empty() {
        ":(glob)*/intent.md".to_string()
    } else {
        format!(":(glob){}/*/intent.md", glob_escape(dir))
    }
}

/// The pathspec of the files with the name `name` one level under `dir`.
fn artifact_glob(dir: &str, name: &str) -> String {
    let dir = dir.trim_matches('/');
    if dir.is_empty() {
        format!(":(glob)*/{name}")
    } else {
        format!(":(glob){}/*/{name}", glob_escape(dir))
    }
}

/// Turns paths and globs of the repository root into git pathspecs. A value
/// that git does not accept (empty, or with a `.` or `..` segment) is left out.
pub fn glob_pathspecs(specs: &[String]) -> Vec<String> {
    specs
        .iter()
        .map(|g| g.trim_matches('/'))
        .filter(|g| !g.is_empty() && !g.split('/').any(|s| s == ".." || s == "."))
        // `crate::glob`, which reads the globs of the configuration, has only
        // `*`, `**` and `?`. A path with none of them is a literal path (a
        // folder covers the files under it). In a git `glob` pathspec, `[` and
        // `\` are also magic, so they are escaped.
        .map(|g| {
            if !g.contains(['*', '?']) {
                return format!(":(literal){g}");
            }
            let g: String = g
                .chars()
                .flat_map(|c| match c {
                    '[' | '\\' => vec!['\\', c],
                    _ => vec![c],
                })
                .collect();
            format!(":(glob){g}")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    /// A throw-away repository on branch `main`. The tests of this module
    /// have no helper of `tests/common/mod.rs`, so they use `std` only.
    struct Tmp {
        dir: PathBuf,
    }

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn git_in(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "commit.gpgsign=false", "-c", "user.name=Test"])
            // A merge needs a committer e-mail. A runner with no host name that
            // git can turn into one gives "Committer identity unknown".
            .args(["-c", "user.email=test@example.test"])
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_DATE", "2024-01-01T00:00:00+00:00")
            .env("GIT_COMMITTER_DATE", "2024-01-01T00:00:00+00:00")
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    impl Tmp {
        fn new() -> Tmp {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let dir =
                std::env::temp_dir().join(format!("spec-dna-gitmod-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            git_in(&dir, &["init", "-q", "-b", "main"]);
            Tmp { dir }
        }

        fn git(&self, args: &[&str]) -> String {
            git_in(&self.dir, args)
        }

        fn write(&self, path: &str, text: &str) {
            let p = self.dir.join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }

        /// Commits all files with the given author e-mail. The date is the
        /// same for each commit, so only the ancestry gives the order.
        fn commit(&self, email: &str, msg: &str) -> String {
            self.git(&["add", "-A"]);
            self.git(&[
                "-c",
                &format!("user.email={email}"),
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                msg,
            ]);
            self.git(&["rev-parse", "HEAD"])
        }

        fn walk(&self, base: &str) -> BranchWalk {
            Git::new(&self.dir).branch_walk(base, "HEAD").unwrap()
        }
    }

    /// Adds a file with a name that is not UTF-8 to the index (unix only).
    #[cfg(unix)]
    fn add_odd_name(t: &Tmp) {
        use std::ffi::{OsStr, OsString};
        use std::os::unix::ffi::OsStrExt;
        let out = Command::new("git")
            .arg("-C")
            .arg(&t.dir)
            .args(["hash-object", "-w", "--stdin"])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let oid = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let mut spec = OsString::from(format!("100644,{oid},"));
        spec.push(OsStr::from_bytes(b"odd\xffname.txt"));
        let status = Command::new("git")
            .arg("-C")
            .arg(&t.dir)
            .args(["update-index", "--add", "--cacheinfo"])
            .arg(spec)
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[test]
    fn a_hunk_header_gives_the_2_ranges_and_an_absent_count_is_1() {
        let h = |a, b, c, d| {
            Some(Hunk {
                old_start: a,
                old_len: b,
                new_start: c,
                new_len: d,
                texts: Vec::new(),
            })
        };
        assert_eq!(hunk_header("@@ -3 +3 @@"), h(3, 1, 3, 1));
        assert_eq!(hunk_header("@@ -6,0 +7,2 @@ k6 = 1"), h(6, 0, 7, 2));
        assert_eq!(hunk_header("@@ -7,2 +6,0 @@ @@ text"), h(7, 2, 6, 0));
        assert_eq!(hunk_header("@@ -a +1 @@"), None);
        // For a side with no line, git gives the line before the place.
        let insert = h(6, 0, 7, 2).unwrap();
        assert_eq!((insert.old_first(), insert.new_first()), (7, 7));
        let delete = h(7, 2, 6, 0).unwrap();
        assert_eq!((delete.old_first(), delete.new_first()), (7, 7));
    }

    #[test]
    fn the_header_reader_gives_the_kind_of_each_path() {
        let paths: Vec<String> = ["a b.txt", "new", "bin", "mode", "type", "same"]
            .map(str::to_string)
            .to_vec();
        let text = "diff --git a/a b.txt b/a b.txt\nindex 1..2 100644\n--- a/a b.txt\t\n+++ b/a b.txt\t\n@@ -1 +1 @@\n-x\n+diff --git a/same b/same\ndiff --git a/new b/new\nnew file mode 100644\n@@ -0,0 +1 @@\n+x\ndiff --git a/bin b/bin\nBinary files a/bin and b/bin differ\ndiff --git a/mode b/mode\nold mode 100644\nnew mode 100755\ndiff --git a/type b/type\ndeleted file mode 100644\ndiff --git a/type b/type\nnew file mode 120000\n";
        let got = read_line_diffs(text, &paths);
        let one = Hunk {
            old_start: 1,
            old_len: 1,
            new_start: 1,
            new_len: 1,
            texts: vec!["x".to_string(), "diff --git a/same b/same".to_string()],
        };
        assert_eq!(got.get("a b.txt"), Some(&LineDiff::Lines(vec![one])));
        assert_eq!(got.get("new"), Some(&LineDiff::AddedOrDeleted));
        assert_eq!(got.get("bin"), Some(&LineDiff::Binary));
        assert_eq!(got.get("mode"), Some(&LineDiff::Lines(Vec::new())));
        assert_eq!(got.get("type"), Some(&LineDiff::AddedOrDeleted));
        // A line of the content that looks like a header starts with `+`.
        assert_eq!(got.get("same"), None);
        assert!(plain_name("a b/ü.txt"));
        assert!(!plain_name("a\"b") && !plain_name("a\\b") && !plain_name("a\nb"));
    }

    /// The config of the repository does not change the hunks.
    #[test]
    fn the_line_diffs_ignore_the_diff_config() {
        let t = Tmp::new();
        t.write("a b.txt", "1\n2\n3\n4\n5\n6\n7\n8\n");
        t.write("ü.txt", "1\n");
        let from = t.commit("test@example.org", "one");
        t.write("a b.txt", "1\nx\n3\n4\n5\n6\ny\n8\n");
        t.write("ü.txt", "2\n");
        let to = t.commit("test@example.org", "two");
        for (key, value) in [
            ("diff.context", "7"),
            ("diff.interHunkContext", "9"),
            ("diff.noprefix", "true"),
            ("diff.algorithm", "histogram"),
        ] {
            t.git(&["config", key, value]);
        }
        let paths = vec!["a b.txt".to_string(), "ü.txt".to_string()];
        let got = Git::new(&t.dir).line_diffs(&from, &to, &paths).unwrap();
        let Some(LineDiff::Lines(a)) = got.get("a b.txt") else {
            panic!("{got:?}");
        };
        let ranges: Vec<(u64, u64)> = a.iter().map(|h| (h.old_start, h.old_len)).collect();
        assert_eq!(ranges, [(2, 1), (7, 1)]);
        assert!(matches!(got.get("ü.txt"), Some(LineDiff::Lines(h)) if h.len() == 1));
    }

    fn lines_of(v: &[(String, PathLines)], path: &str) -> Option<(u64, u64)> {
        v.iter()
            .find(|(p, _)| p == path)
            .map(|(_, l)| (l.added, l.deleted))
    }

    #[test]
    fn the_lines_of_a_diff_come_from_numstat() {
        let t = Tmp::new();
        t.write("a.txt", "1\n2\n3\n");
        t.write("gone.txt", "x\ny\n");
        t.write("moved.txt", "same\ntext\nhere\n");
        t.write("bin.dat", "\0\u{1}\u{2}");
        t.write("odd name\twith tab.txt", "q\n");
        t.write("same.txt", "unchanged\n");
        let base = t.commit("base@example.test", "base");
        // A change of one line, a deletion, a move with the same text, a binary
        // file with new bytes, a name with a tab, and a new tracked file.
        t.write("a.txt", "1\ntwo\n3\n4\n");
        fs::remove_file(t.dir.join("gone.txt")).unwrap();
        fs::rename(t.dir.join("moved.txt"), t.dir.join("moved-here.txt")).unwrap();
        t.write("bin.dat", "\0\u{9}\u{9}\u{9}");
        t.write("odd name\twith tab.txt", "q\nr\n");
        t.write("new.txt", "n1\nn2");
        t.git(&["add", "new.txt"]);
        // An untracked file with 3 lines (no final line feed), an empty one, and
        // a binary one.
        t.write("fresh.txt", "a\nb\nc");
        t.write("empty.txt", "");
        t.write("fresh.bin", "\0\0\0");
        let git = Git::new(&t.dir);
        let v = git.diff_lines(&base, true).unwrap();
        assert_eq!(lines_of(&v, "a.txt"), Some((2, 1)));
        assert_eq!(lines_of(&v, "gone.txt"), Some((0, 2)));
        // No rename detection: a deletion, and an untracked file.
        assert_eq!(lines_of(&v, "moved.txt"), Some((0, 3)));
        assert_eq!(lines_of(&v, "moved-here.txt"), Some((3, 0)));
        assert_eq!(lines_of(&v, "bin.dat"), Some((0, 0)));
        assert_eq!(lines_of(&v, "odd name\twith tab.txt"), Some((1, 0)));
        assert_eq!(lines_of(&v, "new.txt"), Some((2, 0)));
        assert_eq!(lines_of(&v, "fresh.txt"), Some((3, 0)));
        assert_eq!(lines_of(&v, "empty.txt"), Some((0, 0)));
        assert_eq!(lines_of(&v, "fresh.bin"), Some((0, 0)));
        assert_eq!(lines_of(&v, "same.txt"), None);
        // The paths are the paths of `diff_paths`.
        let mut want: Vec<String> = git
            .diff_paths(&base, true)
            .unwrap()
            .into_iter()
            .map(|(p, _)| p)
            .collect();
        let mut got: Vec<String> = v.iter().map(|(p, _)| p.clone()).collect();
        want.sort();
        got.sort();
        assert_eq!(got, want);
        // Without `untracked`, the untracked files are not in the result.
        let v = git.diff_lines(&base, false).unwrap();
        assert_eq!(lines_of(&v, "fresh.txt"), None);
        assert_eq!(lines_of(&v, "new.txt"), Some((2, 0)));
    }

    #[test]
    fn the_lines_of_the_index_ignore_the_working_tree() {
        let t = Tmp::new();
        t.write("a.txt", "1\n2\n");
        let base = t.commit("base@example.test", "base");
        t.write("a.txt", "1\n2\n3\n");
        t.git(&["add", "a.txt"]);
        // A later edit of the working tree and an untracked file are not in the index.
        t.write("a.txt", "1\n2\n3\n4\n5\n");
        t.write("fresh.txt", "a\nb\n");
        let git = Git::new(&t.dir);
        let v = git.diff_lines(&base, true).unwrap();
        assert_eq!(lines_of(&v, "a.txt"), Some((3, 0)));
        let v = git.staged().diff_lines(&base, true).unwrap();
        assert_eq!(lines_of(&v, "a.txt"), Some((1, 0)));
        assert_eq!(lines_of(&v, "fresh.txt"), None);
    }

    #[test]
    fn the_lines_of_a_text_count_the_last_line_with_no_line_feed() {
        assert_eq!(text_lines(b""), 0);
        assert_eq!(text_lines(b"a"), 1);
        assert_eq!(text_lines(b"a\n"), 1);
        assert_eq!(text_lines(b"a\nb"), 2);
        assert_eq!(text_lines(b"\n\n"), 2);
        assert_eq!(text_lines(b"a\0b\n"), 0);
    }

    #[test]
    fn the_batched_walk_gives_the_paths_of_each_commit() {
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        let base = t.commit("base@example.test", "base");
        // A branch with its own root commit, so that the range lists it.
        t.git(&["checkout", "-q", "--orphan", "work"]);
        t.git(&["rm", "-q", "-r", "-f", "."]);
        // Names that look like the records of the output of git: an id, a
        // status letter, and a name with a space and a line feed.
        t.write(&base, "x\n");
        t.write("M", "x\n");
        t.write("MM", "x\n");
        t.write("sp ace.txt", "x\n");
        t.write("line\nfeed.txt", "x\n");
        #[cfg(unix)]
        add_odd_name(&t);
        let root = t.commit("root@example.test", "root");
        // A modify, an add, a delete and a rename.
        t.write("M", "y\n");
        t.write("new.txt", "n\n");
        t.git(&["rm", "-q", "MM"]);
        t.git(&["mv", "sp ace.txt", "moved name.txt"]);
        let edit = t.commit("edit@example.test", "edit");
        // An empty commit has no path.
        let empty = t.commit("empty@example.test", "empty");
        // A neutral merge of a branch that adds one file, and a merge that adds
        // a file of its own.
        t.git(&["checkout", "-q", "-b", "side", &base]);
        t.write("side.txt", "s\n");
        t.commit("side@example.test", "side");
        t.git(&["checkout", "-q", "work"]);
        t.git(&[
            "merge",
            "-q",
            "--no-ff",
            "--allow-unrelated-histories",
            "-m",
            "merge side",
            "side",
        ]);
        t.git(&["checkout", "-q", "-b", "side2", &edit]);
        t.write("side2.txt", "s\n");
        t.commit("side2@example.test", "side2");
        t.git(&["checkout", "-q", "work"]);
        t.git(&[
            "merge",
            "-q",
            "--no-ff",
            "--no-commit",
            "-m",
            "merge side2",
            "side2",
        ]);
        t.write("merge-work.txt", "w\n");
        t.git(&["add", "-A"]);
        t.git(&["commit", "-q", "--no-edit"]);
        t.write("last.txt", "l\n");
        t.commit("last@example.test", "last");
        let g = Git::new(&t.dir);
        let w = g.branch_walk(&base, "HEAD").unwrap();
        assert!(w.commits.len() >= 8, "{}", w.commits.len());
        assert!(w.commits.iter().any(|c| c.commit == root));
        assert!(w.commits.iter().any(|c| c.commit == empty));
        assert!(w.commits.iter().any(|c| c.parents.len() > 1));
        // Each commit has the paths of the form with one process for each
        // commit, with the same kinds and the same order.
        for c in &w.commits {
            let old = g.commit_paths_each(c).unwrap();
            assert_eq!(c.paths, old, "commit {} ({})", c.commit, c.author_email);
        }
        let by = |id: &str| w.commits.iter().find(|c| c.commit == id).unwrap();
        assert!(by(&empty).paths.is_empty());
        let edit_paths: Vec<(&str, PathChange)> = by(&edit)
            .paths
            .iter()
            .map(|(p, k)| (p.as_str(), *k))
            .collect();
        assert!(edit_paths.contains(&("MM", PathChange::Deleted)));
        assert!(edit_paths.contains(&("new.txt", PathChange::Added)));
        assert!(edit_paths.contains(&("M", PathChange::Modified)));
        // The rename is a deletion and an addition.
        assert!(edit_paths.contains(&("sp ace.txt", PathChange::Deleted)));
        assert!(edit_paths.contains(&("moved name.txt", PathChange::Added)));
        // The names that look like a header are paths of the root commit.
        let root_paths: Vec<&str> = by(&root).paths.iter().map(|(p, _)| p.as_str()).collect();
        assert!(root_paths.contains(&base.as_str()));
        assert!(root_paths.contains(&"line\nfeed.txt"));
        assert!(by(&root).paths.iter().all(|(_, k)| *k == PathChange::Added));
        // The merge of its own work lists that file, with the kind `Modified`.
        let merge = w
            .commits
            .iter()
            .find(|c| c.paths.iter().any(|(p, _)| p == "merge-work.txt"))
            .unwrap();
        assert!(merge.parents.len() > 1);
        assert!(merge.paths.iter().all(|(_, k)| *k == PathChange::Modified));
    }

    #[test]
    fn the_walk_goes_from_the_oldest_with_email_parents_and_paths() {
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        let base = t.commit("base@example.test", "base");
        t.write("b.txt", "b\n");
        t.write("a.txt", "a2\n");
        let c1 = t.commit("One@Example.test", "one");
        t.git(&["rm", "-q", "b.txt"]);
        let c2 = t.commit("two@example.test", "two");
        let c3 = t.commit("three@example.test", "empty");
        let w = t.walk(&base);
        let ids: Vec<&str> = w.commits.iter().map(|c| c.commit.as_str()).collect();
        assert_eq!(ids, [c1.as_str(), c2.as_str(), c3.as_str()]);
        // The e-mail has the case of the commit.
        assert_eq!(w.commits[0].author_email, "One@Example.test");
        assert_eq!(w.commits[0].parents, std::slice::from_ref(&base));
        assert_eq!(w.commits[1].parents, std::slice::from_ref(&c1));
        assert_eq!(
            w.commits[0].paths,
            [
                ("a.txt".to_string(), PathChange::Modified),
                ("b.txt".to_string(), PathChange::Added)
            ]
        );
        assert_eq!(
            w.commits[1].paths,
            [("b.txt".to_string(), PathChange::Deleted)]
        );
        // A commit with no change has no path, and it does not hide the next.
        assert!(w.commits[2].paths.is_empty());
        assert_eq!(w.merge_base, Some(base));
        assert!(!w.shallow);
    }

    #[test]
    fn the_walk_of_the_base_itself_is_empty() {
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        let base = t.commit("base@example.test", "base");
        let w = t.walk(&base);
        assert!(w.commits.is_empty());
        assert_eq!(w.merge_base, Some(base));
    }

    #[test]
    fn a_root_commit_adds_its_files_and_has_no_parent() {
        // 2 histories that share no commit: the merge base is `None`, and the
        // root commit of the head shows all its files as added.
        let other = Tmp::new();
        other.write("o.txt", "o\n");
        other.commit("other@example.test", "other");
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        t.write("b.txt", "b\n");
        let root = t.commit("root@example.test", "root");
        t.git(&["fetch", "-q", other.dir.to_str().unwrap(), "HEAD:other"]);
        let w = t.walk("other");
        assert_eq!(w.merge_base, None);
        assert_eq!(w.commits.len(), 1);
        assert_eq!(w.commits[0].commit, root);
        assert!(w.commits[0].parents.is_empty());
        assert_eq!(
            w.commits[0].paths,
            [
                ("a.txt".to_string(), PathChange::Added),
                ("b.txt".to_string(), PathChange::Added)
            ]
        );
    }

    #[test]
    fn a_merge_commit_is_listed_with_its_parents_and_the_paths_that_it_changes_itself() {
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        let base = t.commit("base@example.test", "base");
        t.git(&["checkout", "-q", "-b", "side"]);
        t.write("side.txt", "s\n");
        let side = t.commit("side@example.test", "side");
        t.git(&["checkout", "-q", "main"]);
        t.write("main.txt", "m\n");
        let main = t.commit("main@example.test", "main");
        t.git(&["checkout", "-q", "-b", "work", &base]);
        t.write("work.txt", "w\n");
        let work = t.commit("work@example.test", "work");
        t.git(&[
            "-c",
            "user.email=merger@example.test",
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "merge",
            "side",
        ]);
        let merge = t.git(&["rev-parse", "HEAD"]);
        let w = t.walk(&main);
        // The branch has `work`, `side` and the merge. A parent comes before
        // its child.
        let pos = |id: &str| w.commits.iter().position(|c| c.commit == id).unwrap();
        assert_eq!(w.commits.len(), 3);
        assert!(pos(&work) < pos(&merge) && pos(&side) < pos(&merge));
        assert_eq!(pos(&merge), 2);
        let m = &w.commits[2];
        assert_eq!(m.parents, [work, side]);
        assert_eq!(m.author_email, "merger@example.test");
        // A clean merge changes no path itself: each file of the result is in
        // a parent. The files of `side` are in the walk by their own commit.
        assert!(m.paths.is_empty(), "{:?}", m.paths);
    }

    #[test]
    fn a_merge_commit_lists_a_path_that_differs_from_each_parent() {
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        let base = t.commit("base@example.test", "base");
        t.git(&["checkout", "-q", "-b", "side"]);
        t.write("side.txt", "s\n");
        t.commit("side@example.test", "side");
        t.git(&["checkout", "-q", "-b", "work", &base]);
        t.write("work.txt", "w\n");
        t.commit("work@example.test", "work");
        t.git(&["merge", "-q", "--no-commit", "--no-ff", "side"]);
        // The merge adds a file, and edits a file that both parents have.
        t.write("inside.txt", "new\n");
        t.write("a.txt", "a merged\n");
        t.git(&["add", "-A"]);
        t.git(&[
            "-c",
            "user.email=merger@example.test",
            "commit",
            "-q",
            "-m",
            "merge",
        ]);
        let w = t.walk(&base);
        let m = w.commits.last().unwrap();
        assert_eq!(m.parents.len(), 2);
        let mut paths: Vec<&str> = m.paths.iter().map(|(p, _)| p.as_str()).collect();
        paths.sort_unstable();
        assert_eq!(paths, ["a.txt", "inside.txt"]);
    }

    #[test]
    fn a_path_cannot_forge_a_commit_header() {
        // A file name can hold the bytes `\x01` and `\x02`, and a line feed.
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        let base = t.commit("base@example.test", "base");
        t.write("b.txt", "b\n");
        let c1 = t.commit("real@example.test", "one");
        let forged = format!("\u{1}{c1} {base}\u{2}owner@example.test");
        for name in [forged.as_str(), "\u{1}only", "line\nfeed.txt", "\u{2}x"] {
            t.write(name, "x\n");
        }
        let c2 = t.commit("bot@example.test", "two");
        let w = t.walk(&base);
        let ids: Vec<&str> = w.commits.iter().map(|c| c.commit.as_str()).collect();
        assert_eq!(ids, [c1.as_str(), c2.as_str()]);
        assert_eq!(w.commits[0].author_email, "real@example.test");
        assert_eq!(w.commits[1].author_email, "bot@example.test");
        assert_eq!(w.commits[1].parents, std::slice::from_ref(&c1));
        let mut paths: Vec<&str> = w.commits[1].paths.iter().map(|(p, _)| p.as_str()).collect();
        paths.sort_unstable();
        let mut want = vec![forged.as_str(), "\u{1}only", "line\nfeed.txt", "\u{2}x"];
        want.sort_unstable();
        assert_eq!(paths, want);
        assert!(
            w.commits[1]
                .paths
                .iter()
                .all(|(_, k)| *k == PathChange::Added)
        );
        assert_eq!(
            w.commits[0].paths,
            [("b.txt".to_string(), PathChange::Added)]
        );
    }

    #[test]
    fn the_mailmap_does_not_change_the_author_email() {
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        let base = t.commit("base@example.test", "base");
        t.write(
            ".mailmap",
            "Owner <owner@example.test> <stranger@example.test>\n",
        );
        t.commit("stranger@example.test", "map");
        let w = t.walk(&base);
        assert_eq!(w.commits[0].author_email, "stranger@example.test");
    }

    /// A base commit on `main`, then a feature branch of 2 commits.
    /// Returns the base id and the ids of the 2 branch commits.
    fn feature_branch(t: &Tmp) -> (String, String, String) {
        t.write("a.txt", "a\n");
        let base = t.commit("base@example.test", "base");
        t.git(&["checkout", "-q", "-b", "feature"]);
        t.write("f1.txt", "1\n");
        let f1 = t.commit("dev@example.test", "feature 1");
        t.write("f2.txt", "2\n");
        let f2 = t.commit("dev@example.test", "feature 2");
        (base, f1, f2)
    }

    /// The test merge that a code host makes: a detached `HEAD` on `main`, and
    /// a merge commit of the branch (the first parent is `main`).
    fn test_merge(t: &Tmp) -> String {
        t.git(&["checkout", "-q", "main"]);
        t.write("other.txt", "main moves on\n");
        let main = t.commit("base@example.test", "main moves on");
        t.git(&["checkout", "-q", "--detach", "main"]);
        t.git(&[
            "-c",
            "user.email=ci@example.test",
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "test merge",
            "feature",
        ]);
        main
    }

    #[test]
    fn the_branch_tip_is_head_for_a_plain_branch() {
        let t = Tmp::new();
        let (base, f1, f2) = feature_branch(&t);
        let g = Git::new(&t.dir);
        assert_eq!(g.branch_tip(&base), "HEAD");
        assert_eq!(g.first_parent_commits(&base).unwrap(), [f1, f2]);
    }

    #[test]
    fn the_branch_tip_of_a_test_merge_is_its_second_parent() {
        let t = Tmp::new();
        let (_, f1, f2) = feature_branch(&t);
        let main = test_merge(&t);
        let g = Git::new(&t.dir);
        // The lifecycle base of a test merge is the first parent.
        assert_eq!(g.branch_tip(&main), f2);
        // The branch commits, and not the merge commit.
        assert_eq!(g.first_parent_commits(&main).unwrap(), [f1, f2]);
    }

    #[test]
    fn main_merged_into_the_branch_keeps_head_as_the_tip() {
        let t = Tmp::new();
        let (base, f1, f2) = feature_branch(&t);
        t.git(&["checkout", "-q", "main"]);
        t.write("other.txt", "main moves on\n");
        let main = t.commit("base@example.test", "main moves on");
        t.git(&["checkout", "-q", "feature"]);
        t.git(&[
            "-c",
            "user.email=dev@example.test",
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "merge main",
            "main",
        ]);
        let g = Git::new(&t.dir);
        // The first parent of `HEAD` is the branch, not the base: `HEAD` is the tip.
        assert_eq!(g.branch_tip(&main), "HEAD");
        let commits = g.first_parent_commits(&main).unwrap();
        assert_eq!(commits.len(), 3, "{commits:?} {base} {f1} {f2}");
        assert_eq!(commits[..2], [f1, f2]);
    }

    #[test]
    fn an_octopus_merge_and_a_merge_of_another_branch_keep_head_as_the_tip() {
        let t = Tmp::new();
        let (base, _, _) = feature_branch(&t);
        t.git(&["checkout", "-q", "-b", "other", &base]);
        t.write("o.txt", "o\n");
        t.commit("dev@example.test", "other");
        t.git(&["checkout", "-q", "-b", "third", &base]);
        t.write("t.txt", "t\n");
        t.commit("dev@example.test", "third");
        t.git(&["checkout", "-q", "--detach", "main"]);
        t.git(&[
            "-c",
            "user.email=ci@example.test",
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "octopus",
            "feature",
            "other",
            "third",
        ]);
        let g = Git::new(&t.dir);
        assert_eq!(g.branch_tip(&base), "HEAD");
        // A 2-parent merge whose first parent is not the base.
        t.git(&["checkout", "-q", "other"]);
        t.git(&[
            "-c",
            "user.email=dev@example.test",
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "merge feature",
            "third",
        ]);
        assert_eq!(g.branch_tip(&base), "HEAD");
    }

    #[test]
    fn a_shallow_clone_of_a_test_merge_cuts_the_range_at_depth_1_and_2() {
        let t = Tmp::new();
        feature_branch(&t);
        test_merge(&t);
        let url = format!("file://{}", t.dir.display());
        let first = t.git(&["rev-parse", "HEAD^1"]);
        for depth in ["1", "2"] {
            let clone = std::env::temp_dir()
                .join(format!("spec-dna-gitmod-{}-tm{depth}", std::process::id()));
            let _ = fs::remove_dir_all(&clone);
            let _guard = Tmp { dir: clone.clone() };
            let work = Tmp::new();
            // The clone of a detached `HEAD` is the test merge.
            git_in(
                &work.dir,
                &[
                    "clone",
                    "-q",
                    "--depth",
                    depth,
                    &url,
                    clone.to_str().unwrap(),
                ],
            );
            let g = Git::new(&clone);
            assert!(g.is_shallow(), "depth {depth}");
            assert!(g.range_is_cut(&first), "depth {depth}");
        }
    }

    #[test]
    fn a_shallow_clone_reports_it_and_has_no_merge_base_below_the_boundary() {
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        let first = t.commit("base@example.test", "base");
        t.write("b.txt", "b\n");
        t.commit("one@example.test", "one");
        t.write("c.txt", "c\n");
        t.commit("two@example.test", "two");
        t.git(&["checkout", "-q", "-b", "work", &first]);
        t.write("w.txt", "w\n");
        t.commit("work@example.test", "work 1");
        t.write("w2.txt", "w\n");
        t.commit("work@example.test", "work 2");
        // `--depth` needs a URL, not a path.
        let url = format!("file://{}", t.dir.display());
        let clone =
            std::env::temp_dir().join(format!("spec-dna-gitmod-{}-clone", std::process::id()));
        let _ = fs::remove_dir_all(&clone);
        let tmp = Tmp::new();
        git_in(
            &tmp.dir,
            &[
                "clone",
                "-q",
                "--depth",
                "1",
                "--branch",
                "main",
                &url,
                clone.to_str().unwrap(),
            ],
        );
        let _guard = Tmp { dir: clone.clone() };
        git_in(&clone, &["fetch", "-q", "--depth", "1", &url, "work:work"]);
        let g = Git::new(&clone);
        assert!(g.is_shallow());
        let w = g.branch_walk("main", "work").unwrap();
        // Both tips are boundary commits. They share no visible ancestor.
        assert!(w.shallow);
        assert_eq!(w.merge_base, None);
        // The boundary commit of the head has no parent in the listing.
        assert!(w.commits.iter().any(|c| c.parents.is_empty()));
    }

    #[cfg(unix)]
    #[test]
    fn head_is_symlink_gives_one_answer_in_both_modes() {
        let t = Tmp::new();
        t.write("real.txt", "a\n");
        std::os::unix::fs::symlink("real.txt", t.dir.join("link.txt")).unwrap();
        t.commit("a@example.test", "base");
        let g = Git::new(&t.dir);
        for g in [g.staged(), g] {
            assert!(g.head_is_symlink("link.txt"));
            assert!(!g.head_is_symlink("real.txt"));
            assert!(!g.head_is_symlink("absent.txt"));
        }
    }

    #[test]
    fn user_email_reads_the_config_and_trims_it() {
        let t = Tmp::new();
        t.git(&["config", "user.email", "  owner@example.test "]);
        let g = Git::new(&t.dir);
        assert_eq!(g.user_email().as_deref(), Some("owner@example.test"));
        // An empty value is no e-mail.
        t.git(&["config", "user.email", ""]);
        assert_eq!(g.user_email(), None);
    }

    #[test]
    fn is_ancestor_answers_for_a_commit_and_an_unknown_revision() {
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        let a = t.commit("a@example.test", "a");
        let b = t.commit("b@example.test", "b");
        let g = Git::new(&t.dir);
        assert!(g.is_ancestor(&a, &b));
        assert!(g.is_ancestor(&a, &a));
        assert!(!g.is_ancestor(&b, &a));
        assert!(!g.is_ancestor("nope", &a));
    }

    #[test]
    fn commit_messages_come_from_one_process_in_the_order_of_the_ids() {
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        let one = t.commit("a@example.test", "one\n\nHours: 2\n\nlast paragraph");
        t.write("a.txt", "b\n");
        let two = t.commit("a@example.test", "two");
        let none = "0".repeat(40);
        let got = Git::new(&t.dir)
            .commit_messages(&[two.clone(), none, one.clone(), two])
            .unwrap();
        assert_eq!(got[0].as_deref(), Some("two\n"));
        assert_eq!(got[1], None);
        assert_eq!(
            got[2].as_deref(),
            Some("one\n\nHours: 2\n\nlast paragraph\n")
        );
        assert_eq!(got[3], got[0]);
        assert!(Git::new(&t.dir).commit_messages(&[]).unwrap().is_empty());
    }

    #[test]
    fn a_commit_message_follows_a_multi_line_header() {
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        t.commit("a@example.test", "base");
        // A merge commit has 2 parents and a header of 4 lines.
        t.git(&["checkout", "-q", "-b", "side"]);
        t.write("b.txt", "b\n");
        t.commit("a@example.test", "side");
        t.git(&["checkout", "-q", "main"]);
        t.write("c.txt", "c\n");
        t.commit("a@example.test", "main");
        t.git(&[
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "merge side\n\nHours: 1",
            "side",
        ]);
        let merge = t.git(&["rev-parse", "HEAD"]);
        let got = Git::new(&t.dir).commit_messages(&[merge]).unwrap();
        assert_eq!(got[0].as_deref(), Some("merge side\n\nHours: 1\n"));
    }

    /// A bounded read gives a regular file only: no link, no folder, no file over
    /// the limit, and it never reads the target of a link.
    #[cfg(unix)]
    #[test]
    fn a_bounded_read_gives_a_small_regular_file_and_never_follows_a_link() {
        use std::os::unix::fs::symlink;
        let t = Tmp::new();
        t.write("small.txt", "format = 1\n");
        t.write("big.txt", &"x".repeat(100));
        t.write("sub/inner.txt", "inner\n");
        // A sparse file: its size is big, and it takes no disk.
        let sparse = t.dir.join("sparse.bin");
        fs::File::create(&sparse)
            .unwrap()
            .set_len(3_000_000_000)
            .unwrap();
        symlink("small.txt", t.dir.join("link-small")).unwrap();
        symlink(&sparse, t.dir.join("link-sparse")).unwrap();
        symlink("sub", t.dir.join("link-dir")).unwrap();
        symlink("no-such-file", t.dir.join("link-dangling")).unwrap();
        for staged in [false, true] {
            let g = if staged {
                t.git(&[
                    "add",
                    "--",
                    "small.txt",
                    "big.txt",
                    "sub",
                    "link-small",
                    "link-dir",
                ]);
                t.git(&["add", "--", "link-sparse", "link-dangling"]);
                Git::new(&t.dir).staged()
            } else {
                Git::new(&t.dir)
            };
            let read = |p: &str| g.head_file_limited(p, 64).unwrap();
            assert_eq!(read("small.txt").as_deref(), Some(&b"format = 1\n"[..]));
            assert_eq!(read("big.txt"), None, "over the limit, staged {staged}");
            for link in ["link-small", "link-sparse", "link-dir", "link-dangling"] {
                assert_eq!(read(link), None, "{link}, staged {staged}");
            }
            assert_eq!(read("sub"), None, "a folder, staged {staged}");
            assert_eq!(read("absent.txt"), None);
        }
    }

    #[test]
    fn the_subjects_of_the_branch_are_the_first_lines_of_base_to_tip() {
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        let base = t.commit("a@example.test", "base commit");
        t.git(&["checkout", "-q", "-b", "feature"]);
        t.write("a.txt", "b\n");
        t.commit(
            "a@example.test",
            "feat: build dose-limit\n\nA body line that is no subject.",
        );
        t.write("a.txt", "c\n");
        t.commit("a@example.test", "fix: a first line\nsecond line of it");
        let g = Git::new(&t.dir);
        // Newest first, the first line of each message, and no commit of the base.
        assert_eq!(
            g.branch_subjects(&base).unwrap(),
            ["fix: a first line", "feat: build dose-limit"]
        );
        // A branch with no commit has none.
        assert!(g.branch_subjects("HEAD").unwrap().is_empty());
    }

    /// A repository whose `rev` is older than `HEAD`, and whose working tree
    /// differs from both. The base has `a.txt` and `old.txt`. `rev` edits
    /// `a.txt`, adds `b.txt` and `link`, and renames `old.txt`. The commit after
    /// `rev` adds `d.txt`. The working tree edits `a.txt` again and holds the
    /// untracked file `u.txt`. It returns the ids of the base and of `rev`.
    #[cfg(unix)]
    fn commit_head_fixture(t: &Tmp) -> (String, String) {
        t.write("a.txt", "1\n");
        t.write("old.txt", "one\ntwo\nthree\nfour\nfive\nsix\n");
        let base = t.commit("a@example.test", "base commit");
        t.git(&["checkout", "-q", "-b", "feature"]);
        t.write("a.txt", "1\n2\n");
        t.write("b.txt", "b\n");
        std::os::unix::fs::symlink("a.txt", t.dir.join("link")).unwrap();
        t.git(&["mv", "old.txt", "moved.txt"]);
        let rev = t.commit("a@example.test", "feat: the commit of the head");
        t.write("d.txt", "d\n");
        t.commit("a@example.test", "chore: a later commit");
        t.write("a.txt", "1\n2\n3\n3\n");
        t.write("u.txt", "u\n");
        (base, rev)
    }

    #[cfg(unix)]
    #[test]
    fn a_git_with_a_commit_as_head_reads_the_diff_of_that_commit() {
        let t = Tmp::new();
        let (base, rev) = commit_head_fixture(&t);
        let plain = Git::new(&t.dir);
        let g = plain.at_commit(&rev);
        // The paths of `rev` against the base. The later commit, the edit of the
        // working tree and the untracked file are not in the list.
        let paths = g.diff_paths(&base, true).unwrap();
        let names: Vec<&str> = paths.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, ["a.txt", "b.txt", "link", "moved.txt", "old.txt"]);
        assert_eq!(paths[1].1, PathChange::Added);
        assert_eq!(paths[4].1, PathChange::Deleted);
        // The plain `Git` still reads the working tree and `HEAD`.
        let all = plain.diff_paths(&base, true).unwrap();
        assert!(all.iter().any(|(p, _)| p == "u.txt"));
        assert!(all.iter().any(|(p, _)| p == "d.txt"));
        // The lines of `rev`: the add of `a.txt` is 1 line, and a move is a
        // deletion and an addition with the lines of both.
        let lines = g.diff_lines(&base, true).unwrap();
        let of = |p: &str| lines.iter().find(|(n, _)| n == p).unwrap().1;
        assert_eq!(
            of("a.txt"),
            PathLines {
                added: 1,
                deleted: 0
            }
        );
        assert_eq!(of("moved.txt").added, 6);
        assert_eq!(of("old.txt").deleted, 6);
        assert!(lines.iter().all(|(p, _)| p != "u.txt" && p != "d.txt"));
        // Only the renames of `rev` count.
        assert_eq!(g.renamed_paths(&base).unwrap(), ["moved.txt"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_git_with_a_commit_as_head_reads_the_files_of_that_commit() {
        let t = Tmp::new();
        let (_, rev) = commit_head_fixture(&t);
        let g = Git::new(&t.dir).at_commit(&rev);
        assert_eq!(g.head_file("a.txt").unwrap().unwrap(), b"1\n2\n");
        assert_eq!(g.head_file("d.txt").unwrap(), None);
        assert_eq!(g.head_file("u.txt").unwrap(), None);
        assert_eq!(
            g.head_file_checked("a.txt", 64).unwrap(),
            Limited::Bytes(b"1\n2\n".to_vec())
        );
        assert_eq!(g.head_file_checked("a.txt", 2).unwrap(), Limited::TooBig);
        assert_eq!(g.head_file_checked("d.txt", 64).unwrap(), Limited::Absent);
        assert_eq!(
            g.head_file_checked("link", 64).unwrap(),
            Limited::NotRegular
        );
        assert_eq!(g.head_file_limited("link", 64).unwrap(), None);
        assert!(g.head_is_symlink("link"));
        assert!(!g.head_is_symlink("a.txt"));
        assert!(!g.head_is_symlink("d.txt"));
    }

    #[cfg(unix)]
    #[test]
    fn a_git_with_a_commit_as_head_has_the_branch_of_that_commit() {
        let t = Tmp::new();
        let (base, rev) = commit_head_fixture(&t);
        let g = Git::new(&t.dir).at_commit(&rev);
        assert_eq!(g.head_rev(), rev);
        assert_eq!(Git::new(&t.dir).head_rev(), "HEAD");
        // The tip is the commit, and the subjects stop at it.
        assert_eq!(g.branch_tip(&base), rev);
        assert_eq!(
            g.branch_subjects(&base).unwrap(),
            ["feat: the commit of the head"]
        );
        assert_eq!(g.first_parent_commits(&base).unwrap(), [rev]);
    }

    #[test]
    fn a_git_with_a_merge_commit_as_head_has_the_second_parent_as_its_tip() {
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        let base = t.commit("a@example.test", "base commit");
        t.git(&["checkout", "-q", "-b", "feature"]);
        t.write("b.txt", "b\n");
        let tip = t.commit("a@example.test", "feat: the branch");
        t.git(&["checkout", "-q", "-b", "merged", &base]);
        t.git(&[
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "Merge pull request",
            "feature",
        ]);
        let merge = t.git(&["rev-parse", "HEAD"]);
        // `HEAD` leaves the merge, so only the head of the `Git` names it.
        t.git(&["checkout", "-q", "feature"]);
        let g = Git::new(&t.dir).at_commit(&merge);
        assert_eq!(g.branch_tip(&base), tip);
        assert_eq!(g.branch_subjects(&base).unwrap(), ["feat: the branch"]);
        assert_eq!(
            g.diff_paths(&base, true).unwrap(),
            [("b.txt".to_string(), PathChange::Added)]
        );
    }

    #[test]
    fn the_subjects_of_a_test_merge_do_not_hold_the_merge_commit() {
        let t = Tmp::new();
        t.write("a.txt", "a\n");
        let base = t.commit("a@example.test", "base commit");
        t.git(&["checkout", "-q", "-b", "feature"]);
        t.write("b.txt", "b\n");
        t.commit("a@example.test", "feat: the branch");
        t.git(&["checkout", "-q", "-b", "test-merge", &base]);
        t.git(&[
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "Merge pull request",
            "feature",
        ]);
        let g = Git::new(&t.dir);
        assert_eq!(g.branch_subjects(&base).unwrap(), ["feat: the branch"]);
    }
}
