//! The code tree (design 0.8.0, D1, items 1 to 3). One hash covers the code
//! as it was when a test ran. A test report binds to this hash by its stamp.
//!
//! The input is each entry of the git index. A tracked file that differs from
//! the index gives the mode and the object id of the file on disk. A tracked
//! file that is deleted on disk does not count, and an untracked file does not
//! count. On a clean checkout, the entries equal the output of
//! `git ls-tree -r HEAD`.
//!
//! The code paths exclude these paths: each path that `[evidence] tree-exclude`
//! matches, each path in a folder of the `intent` layer, each path under
//! `.spec-dna/`, each tool file (`init::is_tool_file`), and each report with its
//! stamp. Thus a change of documents, of a record or of `finish` never changes
//! the tree.
//!
//! A tracked file that differs from the index gives the mode and the object id
//! of what is on disk. A regular file gives the id of its content. A
//! symbolic link gives the id of its text (the path that it names) with the
//! mode `120000`. A submodule keeps the entry of the git index: the tree does
//! not read the files inside it. A path is bytes, so a name that is not UTF-8 stays whole.

use crate::config::Config;
use crate::git::Git;
use crate::glob;
use crate::hash::{self, Hash};
use crate::repo::Repo;
use std::collections::HashSet;

/// The first line of the hashed text. A change of the form needs a new number.
const HEADER: &str = "spec-dna-tree 1\n";

/// One code entry: the mode, the object id and the path as bytes.
pub type Entry = (String, String, Vec<u8>);

/// The suffix of a stamp file.
pub const STAMP_SUFFIX: &str = ".stamp";

/// True if `path` is a report file or its stamp: it matches a glob of
/// `[evidence] reports`, or it is such a file with the suffix of a stamp.
pub fn is_report_path(config: &Config, path: &str) -> bool {
    let is = |p: &str| config.evidence_reports.iter().any(|g| glob::matches(g, p));
    is(path) || path.strip_suffix(STAMP_SUFFIX).is_some_and(is)
}

/// True if `path` is a path of the code tree.
pub fn is_code_path(config: &Config, path: &str, intent_dirs: &[String]) -> bool {
    if path == ".spec-dna" || path.starts_with(".spec-dna/") {
        return false;
    }
    if intent_dirs.iter().any(|d| {
        path.strip_prefix(d.as_str())
            .is_some_and(|r| r.starts_with('/'))
    }) {
        return false;
    }
    if config
        .evidence_tree_exclude
        .iter()
        .any(|g| glob::matches(g, path))
    {
        return false;
    }
    !(crate::init::is_tool_file(config, path) || is_report_path(config, path))
}

/// True if `path` is a document path: the code tree leaves it out only because a
/// glob of `[evidence] tree-exclude` matches it. A path under `.spec-dna/`, a path
/// in a folder of the `intent` layer, a tool file and a report are no document
/// paths: the code tree leaves them out for another reason too. A path of the
/// code tree is no document path.
pub fn is_document_path(config: &Config, path: &str, intent_dirs: &[String]) -> bool {
    if path == ".spec-dna" || path.starts_with(".spec-dna/") {
        return false;
    }
    if intent_dirs.iter().any(|d| {
        path.strip_prefix(d.as_str())
            .is_some_and(|r| r.starts_with('/'))
    }) {
        return false;
    }
    config
        .evidence_tree_exclude
        .iter()
        .any(|g| glob::matches(g, path))
        && !(crate::init::is_tool_file(config, path) || is_report_path(config, path))
}

/// Hashes the entries of the code tree. The entries need not be in order: the
/// function sorts them by the bytes of the path. The result is the first 8
/// bytes of SHA-256 as 16 hexadecimal digits, the form of `hash.rs`.
pub fn hash_entries(entries: &[Entry]) -> String {
    hash_text(HEADER, entries)
}

/// The hash of the text: `head`, then one line for each entry, in the order of
/// the bytes of the paths.
fn hash_text(head: &str, entries: &[Entry]) -> String {
    let mut sorted: Vec<&Entry> = entries.iter().collect();
    sorted.sort_by(|a, b| a.2.cmp(&b.2));
    let mut text: Vec<u8> = head.as_bytes().to_vec();
    for (mode, oid, path) in sorted {
        text.extend_from_slice(format!("{mode} {oid}\t").as_bytes());
        text.extend_from_slice(path);
        text.push(b'\n');
    }
    let h: Hash = hash::hash_bytes(&text);
    hash::hex(&h)
}

/// The scope of a report (ADR 0060): the union of the `paths` of each table
/// `[[evidence.scope]]` whose `reports` glob matches the report.
pub struct Scope {
    /// The positions of the tables in the file, from 1.
    pub tables: Vec<usize>,
    /// The scope globs, with no `/` at the ends, sorted, with no duplicate.
    pub globs: Vec<String>,
    /// The hash of the globs: the line `scope` of a stamp.
    pub id: String,
}

/// The scope of the report `path`, or `None` if no table matches it.
pub fn scope_of(config: &Config, path: &str) -> Option<Scope> {
    let mut tables = Vec::new();
    let mut globs: Vec<String> = Vec::new();
    for (i, t) in config.evidence_scopes.iter().enumerate() {
        if t.reports.iter().any(|g| glob::matches(g, path)) {
            tables.push(i + 1);
            globs.extend(t.paths.iter().map(|g| g.trim_matches('/').to_string()));
        }
    }
    if tables.is_empty() {
        return None;
    }
    globs.sort();
    globs.dedup();
    let mut text = String::from("spec-dna-scope 1\n");
    for g in &globs {
        text.push_str(g);
        text.push('\n');
    }
    let id = hash::hex(&hash::hash_bytes(text.as_bytes()));
    Some(Scope { tables, globs, id })
}

impl Scope {
    /// The entries of the code tree that a scope glob matches.
    pub fn entries(&self, all: &[Entry]) -> Vec<Entry> {
        all.iter()
            .filter(|e| {
                let text = String::from_utf8_lossy(&e.2);
                self.globs.iter().any(|g| glob::matches(g, &text))
            })
            .cloned()
            .collect()
    }

    /// The hash of the scope entries and of the scope id (ADR 0060).
    pub fn hash(&self, matched: &[Entry]) -> String {
        hash_text(
            &format!("spec-dna-tree-scope 1\nscope {}\n", self.id),
            matched,
        )
    }
}

/// The path of a file on disk from the bytes of its name in the index.
#[cfg(unix)]
fn disk_path(root: &std::path::Path, bytes: &[u8]) -> std::path::PathBuf {
    use std::os::unix::ffi::OsStrExt;
    root.join(std::ffi::OsStr::from_bytes(bytes))
}

#[cfg(not(unix))]
fn disk_path(root: &std::path::Path, bytes: &[u8]) -> std::path::PathBuf {
    root.join(String::from_utf8_lossy(bytes).as_ref())
}

/// The text of a symbolic link as bytes.
#[cfg(unix)]
fn link_text(target: &std::path::Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    target.as_os_str().as_bytes().to_vec()
}

#[cfg(not(unix))]
fn link_text(target: &std::path::Path) -> Vec<u8> {
    target.to_string_lossy().replace('\\', "/").into_bytes()
}

/// Returns the entries of the code tree of the working tree.
pub fn entries(repo: &Repo, config: &Config) -> Result<Vec<Entry>, String> {
    entries_of(&repo.git, config)
}

/// Returns the entries of the code tree that a `Git` reads: the working tree, or
/// the git index for a `staged` `Git` (`check --staged`). The index gives the
/// mode and the object id of each code path as they are, so a file on disk that
/// differs from the index does not count.
pub fn entries_of(git: &Git, config: &Config) -> Result<Vec<Entry>, String> {
    let intent = crate::lifecycle::intent_dirs(config);
    read_entries(git, &|text| is_code_path(config, text, &intent))
}

/// Returns the entries of the `paths` of a record (design of the change
/// `trial-leftovers`, rule 3): the same reader as [`entries_of`], with the paths
/// of the record as the filter in place of the code tree. A code path gets the
/// same entry as from [`entries_of`]. A document path gets its entry with no
/// filter of the code tree. A path that the index does not have gives no entry,
/// and `record::tree_hash` reads that as `absent`. One function reads the entries
/// for each place that hashes `paths`.
pub fn entries_for(git: &Git, paths: &[String]) -> Result<Vec<Entry>, String> {
    let wanted: HashSet<&str> = paths.iter().map(String::as_str).collect();
    read_entries(git, &|text| wanted.contains(text))
}

/// The reader of the entries: the index, then the file on disk where it differs
/// from the index. `keep_path` says which paths count.
fn read_entries(git: &Git, keep_path: &dyn Fn(&str) -> bool) -> Result<Vec<Entry>, String> {
    let index = git.index_entries()?;
    if git.is_staged() {
        return Ok(index
            .into_iter()
            .filter(|(_, _, path)| keep_path(&String::from_utf8_lossy(path)))
            .collect());
    }
    let root = git.root();
    let (modified, deleted) = git.diff_files()?;
    let mut keep: Vec<Entry> = Vec::new();
    let mut rehash: Vec<usize> = Vec::new();
    let mut links: Vec<(usize, Vec<u8>)> = Vec::new();
    for (mode, oid, path) in index {
        // The diff lists a path as text. A name that is not UTF-8 has the same
        // text in both lists, and no glob matches the replaced bytes by chance.
        let text = String::from_utf8_lossy(&path);
        if !keep_path(&text) || deleted.contains(text.as_ref()) {
            continue;
        }
        if modified.contains(text.as_ref()) && mode != "160000" {
            let on_disk = disk_path(root, &path);
            // What is on disk now decides, also when its kind changed. A path
            // that is neither a file nor a link (a folder) keeps the entry of
            // the index.
            match std::fs::symlink_metadata(&on_disk) {
                Ok(m) if m.file_type().is_symlink() => {
                    if let Ok(target) = std::fs::read_link(&on_disk) {
                        links.push((keep.len(), link_text(&target)));
                    }
                }
                Ok(m) if m.is_file() => rehash.push(keep.len()),
                _ => {}
            }
        }
        keep.push((mode, oid, path));
    }
    if !rehash.is_empty() {
        let paths: Vec<Vec<u8>> = rehash.iter().map(|&i| keep[i].2.clone()).collect();
        let ids = git.hash_files(&paths)?;
        for (&i, id) in rehash.iter().zip(ids) {
            keep[i].1 = id;
            if let Some(m) = disk_mode(&disk_path(root, &keep[i].2)) {
                keep[i].0 = m.to_string();
            }
        }
    }
    for (i, text) in links {
        keep[i].1 = git.hash_blob(text)?;
        keep[i].0 = "120000".to_string();
    }
    Ok(keep)
}

/// The newest file of the code tree, with its modification time (design 0.8.2,
/// D103, R2). A submodule is no file, so it does not count. A file that cannot
/// be read does not count. A file is newer only when its time is later, so of
/// 2 files with the same time the first path of the order of the bytes wins.
pub fn newest(
    root: &std::path::Path,
    entries: &[Entry],
) -> Option<(String, std::time::SystemTime)> {
    let mut sorted: Vec<&Entry> = entries.iter().filter(|e| e.0 != "160000").collect();
    sorted.sort_by(|a, b| a.2.cmp(&b.2));
    let mut best: Option<(String, std::time::SystemTime)> = None;
    for (_, _, path) in sorted {
        let Ok(at) = std::fs::symlink_metadata(disk_path(root, path)).and_then(|m| m.modified())
        else {
            continue;
        };
        if best.as_ref().is_none_or(|(_, t)| at > *t) {
            best = Some((String::from_utf8_lossy(path).into_owned(), at));
        }
    }
    best
}

/// The git mode of a regular file on disk: `100755` with an execute bit,
/// else `100644`. `None` where the platform has no such bit.
#[cfg(unix)]
fn disk_mode(path: &std::path::Path) -> Option<&'static str> {
    use std::os::unix::fs::PermissionsExt;
    let m = std::fs::metadata(path).ok()?;
    Some(if m.permissions().mode() & 0o111 != 0 {
        "100755"
    } else {
        "100644"
    })
}

#[cfg(not(unix))]
fn disk_mode(_path: &std::path::Path) -> Option<&'static str> {
    None
}

/// The hash of the code tree of the working tree, and the paths of the code
/// tree (the tracked test files are among them).
pub fn compute(repo: &Repo, config: &Config) -> Result<(String, Vec<String>), String> {
    let entries = entries(repo, config)?;
    let paths: Vec<String> = entries
        .iter()
        .map(|e| String::from_utf8_lossy(&e.2).into_owned())
        .collect();
    Ok((hash_entries(&entries), paths))
}

/// The hash of the code tree of the commit `rev`: the hash over the code
/// entries of `git ls-tree -r <rev>`, with the rules of [`compute`]. A working
/// tree with no edit of code has the same hash as its `HEAD`.
pub fn hash_at(repo: &Repo, config: &Config, rev: &str) -> Result<String, String> {
    let intent = crate::lifecycle::intent_dirs(config);
    let paths: Vec<String> = repo
        .git
        .ls_tree(rev)?
        .into_iter()
        .map(|e| e.0)
        .filter(|p| is_code_path(config, p, &intent))
        .collect();
    Ok(hash_entries(&repo.git.tree_entries_at(rev, &paths)?))
}

/// The paths that git tracks, and that a report glob matches (a report or a
/// stamp that is in a commit or in the index).
pub fn tracked_reports(repo: &Repo, config: &Config) -> Result<Vec<String>, String> {
    let mut seen = HashSet::new();
    Ok(repo
        .git
        .index_entries()?
        .into_iter()
        .map(|e| String::from_utf8_lossy(&e.2).into_owned())
        .filter(|p| is_report_path(config, p) && seen.insert(p.clone()))
        .collect())
}

/// True if two tree hashes are equal. A hash is 16 hexadecimal digits. The
/// compare ignores the case of the digits. This is the second compare of the
/// pinned hashes (`change::hash_matches` compares a requirement).
pub fn matches(a: &str, b: &str) -> bool {
    a.len() == 16 && a.eq_ignore_ascii_case(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(mode: &str, oid: &str, path: &str) -> Entry {
        (mode.to_string(), oid.to_string(), path.as_bytes().to_vec())
    }

    #[test]
    fn the_hash_ignores_the_order_and_sees_each_field() {
        let a = vec![e("100644", "aa", "src/a.rs"), e("100755", "bb", "b.sh")];
        let b = vec![a[1].clone(), a[0].clone()];
        assert_eq!(hash_entries(&a), hash_entries(&b));
        assert_eq!(hash_entries(&a).len(), 16);
        let mode = vec![e("100755", "aa", "src/a.rs"), a[1].clone()];
        let oid = vec![e("100644", "ab", "src/a.rs"), a[1].clone()];
        let path = vec![e("100644", "aa", "src/c.rs"), a[1].clone()];
        for other in [mode, oid, path] {
            assert_ne!(hash_entries(&a), hash_entries(&other));
        }
    }

    #[test]
    fn the_order_is_the_order_of_the_bytes_of_the_paths() {
        // `-` (0x2d) sorts before `/` (0x2f) in bytes.
        let x = vec![e("100644", "1", "a-b"), e("100644", "2", "a/b")];
        let text = "spec-dna-tree 1\n100644 1\ta-b\n100644 2\ta/b\n";
        let h = hash::hex(&hash::hash_bytes(text.as_bytes()));
        assert_eq!(hash_entries(&x), h);
    }

    #[test]
    fn the_scoped_hash_is_the_hash_of_the_text_of_adr_0060() {
        let c = config(
            "[evidence]\nreports = [\"out/*.xml\"]\n[[evidence.scope]]\nreports = [\"out/a.xml\"]\npaths = [\"src/**/\", \"b.txt\"]\n[[evidence.scope]]\nreports = [\"out/*.xml\"]\npaths = [\"b.txt\"]\n",
        );
        let s = scope_of(&c, "out/a.xml").unwrap();
        assert_eq!(s.tables, [1, 2]);
        assert_eq!(s.globs, ["b.txt", "src/**"]);
        let text = |t: &str| hash::hex(&hash::hash_bytes(t.as_bytes()));
        assert_eq!(s.id, text("spec-dna-scope 1\nb.txt\nsrc/**\n"));
        assert_eq!(scope_of(&c, "out/b.xml").unwrap().tables, [2]);
        assert!(scope_of(&c, "other.xml").is_none());
        let all = vec![
            e("100644", "3", "src/a/b.rs"),
            e("100644", "1", "b.txt"),
            e("100644", "2", "c.txt"),
        ];
        let m = s.entries(&all);
        assert_eq!(m.len(), 2);
        assert_eq!(
            s.hash(&m),
            text(&format!(
                "spec-dna-tree-scope 1\nscope {}\n100644 1\tb.txt\n100644 3\tsrc/a/b.rs\n",
                s.id
            ))
        );
        // An entry outside the scope does not change the hash.
        let mut more = all.clone();
        more.push(e("100644", "9", "docs/x.rs"));
        assert_eq!(s.hash(&s.entries(&more)), s.hash(&m));
    }

    #[test]
    fn matches_compares_16_digits() {
        assert!(matches("3f2a9c1b7e0d4a11", "3F2A9C1B7E0D4A11"));
        assert!(!matches("3f2a9c1b7e0d4a11", "3f2a9c1b7e0d4a12"));
        assert!(!matches("3f2a", "3f2a"));
    }

    fn config(extra: &str) -> Config {
        Config::parse(&format!(
            "spec-dna = \"0.1.0\"\n{extra}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\n"
        ))
        .unwrap()
    }

    #[test]
    fn the_code_paths_leave_out_documents_records_tools_and_reports() {
        let c = config("[evidence]\nreports = [\"out/*.xml\"]\n");
        let intent = crate::lifecycle::intent_dirs(&c);
        assert_eq!(intent, ["docs/intent"]);
        let code = |p: &str| is_code_path(&c, p, &intent);
        assert!(code("src/main.rs"));
        assert!(code("tests/test_a.py"));
        assert!(!code("README.md"));
        assert!(!code("docs/guide.markdown"));
        assert!(!code("docs/intent/dose/plan.md"));
        assert!(!code("docs/intent/dose/notes.txt"));
        assert!(code("docs/intentional.txt"));
        assert!(!code(".spec-dna/accepted/x.toml"));
        assert!(!code("spec-dna.toml"));
        assert!(!code("out/junit.xml"));
        assert!(!code("out/junit.xml.stamp"));
        assert!(code("other/junit.xml"));
        assert!(code("out/junit.xml.bak"));
    }

    #[test]
    fn a_document_path_is_left_out_of_the_code_tree_only_by_tree_exclude() {
        let c = config("[evidence]\nreports = [\"out/*.md\"]\n");
        let intent = crate::lifecycle::intent_dirs(&c);
        let doc = |p: &str| is_document_path(&c, p, &intent);
        assert!(doc("README.md"));
        assert!(doc("docs/guides/setup.md"));
        assert!(doc("docs/guide.markdown"));
        // Another reason also leaves these out: a record, a folder of the intent
        // layer, a tool file and a report.
        assert!(!doc(".spec-dna/accepted/x.md"));
        assert!(!doc("docs/intent/dose/plan.md"));
        assert!(!doc("docs/intent/dose/spec.md"));
        assert!(!doc("out/report.md"));
        assert!(!doc("out/report.md.stamp"));
        assert!(!doc("AGENTS.md"));
        assert!(!doc("CLAUDE.md"));
        assert!(!doc("docs/spec-dna-notes.md"));
        // A code path is no document path.
        assert!(!doc("src/main.rs"));
        assert!(!doc("docs/intentional.txt"));
        // The 2 predicates share no path.
        for p in ["README.md", "src/main.rs", "AGENTS.md", "out/report.md"] {
            assert!(!(doc(p) && is_code_path(&c, p, &intent)), "{p}");
        }
    }

    #[test]
    fn a_list_of_tree_exclude_replaces_the_default() {
        let c = config("[evidence]\ntree-exclude = [\"**/*.txt\"]\n");
        let code = |p: &str| is_code_path(&c, p, &[]);
        assert!(code("README.md"));
        assert!(!code("notes.txt"));
    }

    /// 4 of the 12 paths of `.agents/skills/` (the change `agents-skills`): the adapter
    /// copy and 3 workflow copies.
    const NEUTRAL: [&str; 4] = [
        ".agents/skills/spec-dna/SKILL.md",
        ".agents/skills/spec-dna-review/SKILL.md",
        ".agents/skills/spec-dna-tdd/SKILL.md",
        ".agents/skills/spec-dna-post-mortem/SKILL.md",
    ];

    /// The default of `tree-exclude` leaves out each Markdown file, so a test of the 12
    /// paths needs a list that has no Markdown glob.
    const NO_MD_EXCLUDE: &str = "[evidence]\ntree-exclude = [\"**/*.txt\"]\n";

    #[test]
    fn the_code_tree_leaves_out_the_12_neutral_paths_with_the_key() {
        let c = config(&format!(
            "{NO_MD_EXCLUDE}[harness]\nlevel = \"lean\"\nagents-skills = true\n"
        ));
        let code = |p: &str| is_code_path(&c, p, &[]);
        for p in NEUTRAL {
            assert!(!code(p), "{p}");
        }
        // Only the 12 paths are files of the tool: the other files of the folder
        // are code, as are the files of the Claude Code form that no rule names.
        assert!(code(".agents/skills/mine/SKILL.md"));
        assert!(code(".agents/skills/spec-dna-review/notes.md"));
        assert!(code(".agents/notes.md"));
        assert!(code("src/main.rs"));
    }

    #[test]
    fn the_code_tree_holds_the_12_neutral_paths_with_the_key_false() {
        let c = config(&format!(
            "{NO_MD_EXCLUDE}[harness]\nlevel = \"lean\"\nagents-skills = false\n"
        ));
        for p in NEUTRAL {
            assert!(is_code_path(&c, p, &[]), "{p}");
        }
    }

    #[test]
    fn guard_the_code_tree_holds_the_12_neutral_paths_with_no_key() {
        let c = config(&format!("{NO_MD_EXCLUDE}[harness]\nlevel = \"lean\"\n"));
        for p in NEUTRAL {
            assert!(is_code_path(&c, p, &[]), "{p}");
        }
        let c = config(NO_MD_EXCLUDE);
        for p in NEUTRAL {
            assert!(is_code_path(&c, p, &[]), "{p}");
        }
    }
}
