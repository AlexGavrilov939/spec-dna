//! The renames of the diff and the match of 2 texts (ADR 0047, "The
//! comparison"; ADR 0048). SD205 uses them for a type change, the budget check
//! for the size of the base, and SD405 can use them for the links of a locked
//! text.
//!
//! The renames come from the 2 trees, not from the similarity match of git:
//!
//! 1. a document of the base that the head holds at another path, under its id
//!    or an alias;
//! 2. a section or a requirement of the base whose id the head resolves in
//!    another document, by the alias that the move wrote;
//! 3. a file that is no document, if the head does not hold it at its old path
//!    and holds the same bytes at exactly 1 new path;
//! 4. a folder whose files all move by these rules to the same places under 1
//!    new folder;
//! 5. the document itself: when it moves, each relative link that resolves in
//!    the base names the same file from the new folder (`Renames::dest`).

use crate::model::{Corpus, canonical, canonical_ref, join};
use crate::mv::{new_dest, parent, relative};
use crate::repo::{Repo, Snapshot};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// The renames of one diff. All paths are from the repository root.
#[derive(Debug, Default)]
pub struct Renames {
    /// Each renamed document, file and folder: the old path to the new path.
    paths: HashMap<String, String>,
    /// Each moved section and requirement: (old path, old anchor) to (new
    /// path, new anchor).
    anchors: HashMap<(String, String), (String, String)>,
}

/// Where the placeholder of a link destination is in the text that `split_links`
/// returns.
const DEST: char = '\u{1}';

/// The text with each link destination that `mv` can rewrite replaced by
/// `DEST`, and the destinations in the order of the text.
fn split_links(text: &str) -> (String, Vec<String>) {
    let text = text.replace(DEST, "\u{fffd}");
    let dests = RefCell::new(Vec::new());
    let out = crate::split::map_links(&text, &|d| {
        dests.borrow_mut().push(d.to_string());
        Some(DEST.to_string())
    });
    (out, dests.into_inner())
}

/// The words of a text in NFC, each with its line. The words joined with one
/// space are the normal form of the hash (`hash::normalize`).
fn words(text: &str) -> Vec<(usize, String)> {
    crate::hash::nfc(text)
        .lines()
        .enumerate()
        .flat_map(|(i, l)| l.split_whitespace().map(move |w| (i + 1, w.to_string())))
        .collect()
}

impl Renames {
    /// The renames from `base` to `head`. The corpora give the documents and
    /// the files of the 2 trees. The snapshots give the blob id of a file that
    /// is no document: a head file with no blob id (an untracked or edited file
    /// of the working tree, or a text in memory) is no rename.
    pub fn read(
        base: &Corpus,
        head: &Corpus,
        base_files: &Snapshot,
        head_files: &Snapshot,
    ) -> Renames {
        let mut r = Renames::default();
        r.documents(base, head);
        r.files(base, head, base_files, head_files);
        r.folders(base, head);
        r.anchors(base, head);
        r
    }

    fn documents(&mut self, base: &Corpus, head: &Corpus) {
        for b in &base.docs {
            if let Some([i]) = head.lookup.get(&canonical(&b.id)).map(Vec::as_slice) {
                let h = &head.docs[*i as usize];
                if h.path != b.path {
                    self.paths.insert(b.path.clone(), h.path.clone());
                }
            }
        }
    }

    fn files(
        &mut self,
        base: &Corpus,
        head: &Corpus,
        base_files: &Snapshot,
        head_files: &Snapshot,
    ) {
        let gone: Vec<&String> = base
            .files
            .iter()
            .filter(|p| !head.files.contains(*p) && !base.by_path.contains_key(*p))
            .collect();
        if gone.is_empty() {
            return;
        }
        let blob = |s: &Snapshot, p: &str| s.blob_of(p).and_then(|e| e.blob.clone());
        let mut new: HashMap<String, Vec<&String>> = HashMap::new();
        for p in head.files.iter().filter(|p| !base.files.contains(*p)) {
            if let Some(id) = blob(head_files, p) {
                new.entry(id).or_default().push(p);
            }
        }
        for old in gone {
            if let Some(id) = blob(base_files, old)
                && let Some([at]) = new.get(&id).map(Vec::as_slice)
            {
                self.paths.insert(old.clone(), (*at).clone());
            }
        }
    }

    /// A folder of the base that is no folder of the head, whose files all
    /// move to the same places under 1 folder that the base does not have.
    fn folders(&mut self, base: &Corpus, head: &Corpus) {
        let mut found: Vec<(String, String)> = Vec::new();
        for dir in base.dirs.iter().filter(|d| !head.dirs.contains(*d)) {
            let prefix = format!("{dir}/");
            let mut to: Option<String> = None;
            let mut all = true;
            for f in base.files.iter().filter(|f| f.starts_with(&prefix)) {
                let rest = &f[prefix.len()..];
                let new_dir = self
                    .paths
                    .get(f)
                    .and_then(|n| n.strip_suffix(rest))
                    .and_then(|n| n.strip_suffix('/'));
                match (new_dir, &to) {
                    (Some(n), None) => to = Some(n.to_string()),
                    (Some(n), Some(t)) if n == t => {}
                    _ => {
                        all = false;
                        break;
                    }
                }
            }
            if let Some(to) = to
                && all
                && !base.dirs.contains(&to)
            {
                found.push((dir.clone(), to));
            }
        }
        self.paths.extend(found);
    }

    /// The sections and requirements that an alias of the head, which the base
    /// does not have, puts into another document.
    fn anchors(&mut self, base: &Corpus, head: &Corpus) {
        for d in &base.docs {
            let image = self.paths.get(&d.path).unwrap_or(&d.path).clone();
            let new_alias = |name: &str| -> Option<String> {
                let key = canonical_ref(name);
                (!base.frag_aliases.contains_key(&key) && !base.req_aliases.contains_key(&key))
                    .then_some(key)
            };
            for ch in &d.parsed.chunks {
                if ch.anchor.is_empty() {
                    continue;
                }
                if let Some(key) = new_alias(&format!("{}#{}", d.id, ch.anchor))
                    && let Some([h]) = head.frag_aliases.get(&key).map(Vec::as_slice)
                {
                    // The move keeps the anchor in the new document.
                    let h = &head.docs[*h as usize];
                    let t = &h.path;
                    if *t != image && h.has_anchor(&ch.anchor) {
                        self.anchors.insert(
                            (d.path.clone(), ch.anchor.clone()),
                            (t.clone(), ch.anchor.clone()),
                        );
                    }
                }
            }
            for &i in &d.reqs {
                let key = &d.parsed.reqs[i].key;
                if let Some(name) = new_alias(&format!("{}#{key}", d.id))
                    && let Some([(h, r)]) = head.req_aliases.get(&name).map(Vec::as_slice)
                {
                    let h = &head.docs[*h as usize];
                    if h.path != image {
                        self.anchors.insert(
                            (d.path.clone(), key.clone()),
                            (h.path.clone(), h.parsed.reqs[*r].key.clone()),
                        );
                    }
                }
            }
        }
    }

    /// True if the diff renames nothing.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_empty(&self) -> bool {
        self.paths.is_empty() && self.anchors.is_empty()
    }

    /// The new path of a renamed document, file or folder.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn path(&self, old: &str) -> Option<&str> {
        self.paths.get(old).map(String::as_str)
    }

    /// The new place of a moved section or requirement: (new path, anchor).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn anchor(&self, old_path: &str, anchor: &str) -> Option<(&str, &str)> {
        self.anchors
            .get(&(old_path.to_string(), anchor.to_string()))
            .map(|(p, a)| (p.as_str(), a.as_str()))
    }

    /// The destination that `mv` writes for the link destination `dest` of the
    /// base document at `from`, in the document that the head holds at `to`.
    /// `None` if `mv` keeps the destination.
    pub fn dest(&self, base: &Corpus, from: &str, to: &str, dest: &str) -> Option<String> {
        if let Some((path, frag)) = dest.split_once('#')
            && !(dest.starts_with('<') || path.starts_with("//") || path.contains("://"))
            && !path.starts_with("mailto:")
        {
            let file = if path.is_empty() {
                Some(from.to_string())
            } else if let Some(abs) = path.strip_prefix('/') {
                join("", abs)
            } else {
                join(parent(from), path)
            };
            if let Some((target, anchor)) =
                file.and_then(|f| self.anchors.get(&(f, frag.to_string())))
            {
                let new = if target == to {
                    format!("#{anchor}")
                } else if path.starts_with('/') {
                    format!("/{target}#{anchor}")
                } else {
                    format!("{}#{anchor}", relative(parent(to), target))
                };
                return (new != dest).then_some(new);
            }
        }
        let new = new_dest(dest, parent(from), parent(to), &self.paths, base);
        (new != dest).then_some(new)
    }

    /// `text` of the base document at `from`, with each link destination as
    /// `mv` writes it for the document that the head holds at `to`. It does not
    /// change code blocks, as `mv` does not.
    pub fn rewrite(&self, base: &Corpus, from: &str, to: &str, text: &str) -> String {
        crate::split::map_links(text, &|d| self.dest(base, from, to, d))
    }

    /// Compares a text of the base document at `from` with a text of the head
    /// document at `to`. They match when each link destination is the base
    /// destination or the destination that `mv` writes for a rename, and the
    /// rest is the same in the normal form of the hash (white space joined).
    /// `None` if they match. Else the line (1 is the first line of
    /// `head_text`) of the first difference: of the first link that differs,
    /// or of the first word that differs. The function does not use
    /// `strip_link_destinations`: a title, an angle-bracket destination and the
    /// rest of a reference line count.
    pub fn difference(
        &self,
        base: &Corpus,
        (from, base_text): (&str, &str),
        (to, head_text): (&str, &str),
    ) -> Option<usize> {
        let (b_text, b_dests) = split_links(base_text);
        let (h_text, h_dests) = split_links(head_text);
        let (b_words, h_words) = (words(&b_text), words(&h_text));
        let mut dest = 0;
        for (n, (line, word)) in h_words.iter().enumerate() {
            if b_words.get(n).is_none_or(|(_, w)| w != word) {
                return Some(*line);
            }
            for _ in word.matches(DEST) {
                let same = b_dests
                    .get(dest)
                    .zip(h_dests.get(dest))
                    .is_some_and(|(b, h)| {
                        b == h || self.dest(base, from, to, b).as_ref() == Some(h)
                    });
                if !same {
                    return Some(*line);
                }
                dest += 1;
            }
        }
        (b_words.len() > h_words.len()).then(|| h_words.last().map_or(1, |w| w.0))
    }
}

/// `text` without the heading lines that a type change adds: for each group of
/// required headings of `groups`, the first ATX heading of that group whose
/// line holds nothing but the heading, with the blank line after it that the
/// insertion added. `groups` has the groups that the base does not have.
pub fn without_headings(text: &str, groups: &[Vec<String>]) -> String {
    let parsed = crate::parse::parse(text);
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let mut seen: HashSet<usize> = HashSet::new();
    for group in groups {
        for (i, ch) in parsed.chunks.iter().enumerate() {
            let is = group
                .iter()
                .any(|s| crate::model::same_heading(&ch.heading, s));
            let start = ch.start as usize;
            if ch.level == 0 || !is || seen.contains(&i) {
                continue;
            }
            let line_end = text[start..]
                .find('\n')
                .map_or(text.len(), |n| start + n + 1);
            if !plain_heading(&text[start..line_end], ch.level, &ch.heading) {
                continue;
            }
            seen.insert(i);
            cuts.push(heading_span(text, start, line_end));
            break;
        }
    }
    cuts.sort_by_key(|c| std::cmp::Reverse(c.0));
    let mut out = text.to_string();
    for (a, b) in cuts {
        out.replace_range(a..b, "");
    }
    out
}

/// True if a line is an ATX heading of `level` with nothing but `heading`.
fn plain_heading(line: &str, level: u8, heading: &str) -> bool {
    let line = line.trim();
    let marks = line.len() - line.trim_start_matches('#').len();
    if marks != level as usize {
        return false;
    }
    let rest = line[marks..].trim().trim_end_matches('#').trim();
    crate::model::same_heading(rest, heading)
}

/// The span of a heading line with the blank lines that an insertion of the
/// heading added.
fn heading_span(text: &str, start: usize, line_end: usize) -> (usize, usize) {
    let blank = |s: &str| s.trim().is_empty();
    let next_end = text[line_end..]
        .find('\n')
        .map_or(text.len(), |n| line_end + n + 1);
    let next_blank = line_end < text.len() && blank(&text[line_end..next_end]);
    let prev = text[..start].strip_suffix('\n');
    let prev_blank = prev.is_some_and(|p| blank(&p[p.rfind('\n').map_or(0, |n| n + 1)..]));
    if next_blank && (prev_blank || prev.is_none()) {
        return (start, next_end);
    }
    // The last line of the text: the blank line before it goes with it.
    if line_end == text.len() && prev_blank {
        return (start - 1, line_end);
    }
    (start, line_end)
}

/// The texts of `paths` of a tree. A path that the tree does not have, or that
/// cannot be read, is not in the result. The working tree reads from disk. One
/// call starts one git program at most.
pub fn texts(repo: &Repo, tree: &Snapshot, paths: &[String]) -> HashMap<String, String> {
    let lossy = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    if tree.worktree {
        return paths
            .iter()
            .filter_map(|p| {
                let bytes = std::fs::read(repo.root.join(p)).ok()?;
                Some((p.clone(), lossy(bytes)))
            })
            .collect();
    }
    tree.read(repo, paths)
        .map(|m| m.into_iter().map(|(p, b)| (p, lossy(b))).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::repo::Entry;

    fn corpus(files: &[(&str, &str)]) -> (Corpus, Snapshot) {
        let cfg = Config::parse(&format!(
            "spec-dna = \"{}\"\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\ndefault-type = \"research\"\n",
            crate::adapters::VERSION
        ))
        .unwrap();
        let docs = files
            .iter()
            .filter(|(p, _)| crate::model::is_doc_path(p))
            .map(|(p, t)| (p.to_string(), std::sync::Arc::new(crate::parse::parse(t))))
            .collect();
        let c = Corpus::build(
            &cfg,
            files.iter().map(|(p, _)| p.to_string()).collect(),
            docs,
        );
        let mut entries: Vec<Entry> = files
            .iter()
            .map(|(p, t)| Entry {
                path: p.to_string(),
                blob: Some(crate::hash::hex(&crate::hash::hash_bytes(t.as_bytes()))),
            })
            .collect();
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        let snap = Snapshot {
            files: entries,
            ..Snapshot::default()
        };
        (c, snap)
    }

    fn renames(base: &[(&str, &str)], head: &[(&str, &str)]) -> (Corpus, Renames) {
        let (b, bs) = corpus(base);
        let (h, hs) = corpus(head);
        let r = Renames::read(&b, &h, &bs, &hs);
        (b, r)
    }

    #[test]
    fn a_moved_document_is_a_rename_by_its_alias() {
        let (b, r) = renames(
            &[("docs/a/x.md", "# X\n"), ("docs/a/y.md", "[x](x.md)\n")],
            &[
                ("docs/b/x.md", "---\naliases: [a/x]\n---\n# X\n"),
                ("docs/a/y.md", "[x](../b/x.md)\n"),
            ],
        );
        assert_eq!(r.path("docs/a/x.md"), Some("docs/b/x.md"));
        assert_eq!(
            r.dest(&b, "docs/a/y.md", "docs/a/y.md", "x.md#k"),
            Some("../b/x.md#k".to_string())
        );
        assert_eq!(r.dest(&b, "docs/a/y.md", "docs/a/y.md", "#k"), None);
    }

    #[test]
    fn a_moved_section_and_requirement_are_renames_by_their_aliases() {
        let base =
            "# A\n\n## Old part\n\nText.\n\n## Requirements\n\n- **stop**: The pump SHALL stop.\n";
        let (b, r) = renames(
            &[("docs/a.md", base), ("docs/c.md", "# C\n")],
            &[
                ("docs/a.md", "# A\n\n## Old part\n\nSee [B](b.md).\n"),
                (
                    "docs/b.md",
                    "---\ntype: requirements\nstatus: active\naliases: [a#old-part]\n---\n# B\n\n## Old part\n\nText.\n\n## Requirements\n\n- **halt**: The pump SHALL stop. <!-- aliases: a#stop -->\n",
                ),
                ("docs/c.md", "# C\n"),
            ],
        );
        assert_eq!(
            r.anchor("docs/a.md", "old-part"),
            Some(("docs/b.md", "old-part"))
        );
        // A requirement needs a base type with requirements.
        assert_eq!(r.anchor("docs/a.md", "stop"), None);
        assert_eq!(
            r.dest(&b, "docs/c.md", "docs/c.md", "a.md#old-part"),
            Some("b.md#old-part".to_string())
        );
        assert_eq!(
            r.dest(&b, "docs/a.md", "docs/a.md", "#old-part"),
            Some("b.md#old-part".to_string())
        );
        assert_eq!(r.dest(&b, "docs/c.md", "docs/c.md", "a.md"), None);

        let req = "---\ntype: requirements\nstatus: active\n---\n# A\n\n## Requirements\n\n- **stop**: The pump SHALL stop.\n";
        let (_, r) = renames(
            &[("docs/a.md", req)],
            &[
                (
                    "docs/a.md",
                    "---\ntype: requirements\nstatus: active\n---\n# A\n",
                ),
                (
                    "docs/b.md",
                    "---\ntype: requirements\nstatus: active\n---\n# B\n\n- **halt**: The pump SHALL stop. <!-- aliases: a#stop -->\n",
                ),
            ],
        );
        assert_eq!(r.anchor("docs/a.md", "stop"), Some(("docs/b.md", "halt")));
    }

    #[test]
    fn an_alias_that_the_base_has_is_no_rename() {
        let files = [
            ("docs/a.md", "# A\n\n## Old\n\nText.\n"),
            ("docs/b.md", "---\naliases: [a#old]\n---\n# B\n\n## Old\n"),
        ];
        let (_, r) = renames(&files, &files);
        assert!(r.is_empty());
    }

    #[test]
    fn a_file_is_a_rename_only_with_the_same_bytes_at_1_new_path() {
        let base = [("docs/img/p.png", "png"), ("docs/img/q.png", "q")];
        // Moved, the same bytes.
        let (_, r) = renames(&base, &[("docs/art/p.png", "png"), ("docs/img/q.png", "q")]);
        assert_eq!(r.path("docs/img/p.png"), Some("docs/art/p.png"));
        // Edited in the same diff.
        let (_, r) = renames(
            &base,
            &[("docs/art/p.png", "png2"), ("docs/img/q.png", "q")],
        );
        assert_eq!(r.path("docs/img/p.png"), None);
        // At 2 new paths.
        let (_, r) = renames(
            &base,
            &[
                ("docs/art/p.png", "png"),
                ("docs/art2/p.png", "png"),
                ("docs/img/q.png", "q"),
            ],
        );
        assert_eq!(r.path("docs/img/p.png"), None);
        // Still at its old path.
        let (_, r) = renames(
            &base,
            &[
                ("docs/img/p.png", "png"),
                ("docs/art/p.png", "png"),
                ("docs/img/q.png", "q"),
            ],
        );
        assert!(r.is_empty());
    }

    #[test]
    fn a_folder_whose_files_all_move_is_a_rename() {
        let base = [
            ("docs/a/x.md", "# X\n"),
            ("docs/a/img/p.png", "png"),
            ("docs/y.md", "[img](a/img/)\n"),
        ];
        let (b, r) = renames(
            &base,
            &[
                ("docs/b/x.md", "---\naliases: [a/x]\n---\n# X\n"),
                ("docs/b/img/p.png", "png"),
                ("docs/y.md", "[img](b/img/)\n"),
            ],
        );
        assert_eq!(r.path("docs/a"), Some("docs/b"));
        assert_eq!(r.path("docs/a/img"), Some("docs/b/img"));
        assert_eq!(
            r.dest(&b, "docs/y.md", "docs/y.md", "a/img/"),
            Some("b/img/".to_string())
        );
        // One file of the folder stays: the folder is no rename.
        let (_, r) = renames(
            &base,
            &[
                ("docs/a/x.md", "# X\n"),
                ("docs/b/img/p.png", "png"),
                ("docs/y.md", "[img](a/img/)\n"),
            ],
        );
        assert_eq!(r.path("docs/a"), None);
        assert_eq!(r.path("docs/a/img"), Some("docs/b/img"));
    }

    #[test]
    fn a_moved_document_keeps_the_files_of_its_relative_links() {
        let (b, r) = renames(
            &[("docs/a/x.md", "# X\n"), ("docs/a/y.md", "# Y\n")],
            &[
                ("docs/c/d/x.md", "---\naliases: [a/x]\n---\n# X\n"),
                ("docs/a/y.md", "# Y\n"),
            ],
        );
        let (from, to) = ("docs/a/x.md", "docs/c/d/x.md");
        assert_eq!(
            r.rewrite(
                &b,
                from,
                to,
                "[y](y.md#k) [self](#top) [ext](https://x.y/z#a)\n"
            ),
            "[y](../../a/y.md#k) [self](#top) [ext](https://x.y/z#a)\n"
        );
    }

    #[test]
    fn texts_match_by_the_renames_and_the_white_space_only() {
        let (b, r) = renames(
            &[("docs/a/x.md", "# X\n"), ("docs/a/y.md", "# Y\n")],
            &[
                ("docs/b/x.md", "---\naliases: [a/x]\n---\n# X\n"),
                ("docs/a/y.md", "# Y\n"),
            ],
        );
        let at = "docs/a/y.md";
        let base = "See [x](x.md \"T\")\nand [ref].\n\n[ref]: x.md \"R\"\n```\n[x](x.md)\n```\n";
        let same = |head: &str| r.difference(&b, (at, base), (at, head));
        assert_eq!(same(base), None);
        // White space and the destinations of a rename.
        assert_eq!(
            same(
                "See [x](../b/x.md \"T\") and\n[ref].\n\n[ref]: ../b/x.md \"R\"\n```\n[x](x.md)\n```\n"
            ),
            None
        );
        // A title, the rest of a reference line, a code block, a text.
        assert_eq!(same(&base.replacen("\"T\"", "\"T2\"", 1)), Some(1));
        assert_eq!(same(&base.replacen("\"R\"", "\"R2\"", 1)), Some(4));
        assert_eq!(
            same(&base.replacen("\n[x](x.md)", "\n[x](../b/x.md)", 1)),
            Some(6)
        );
        assert_eq!(same(&base.replacen("and", "or", 1)), Some(2));
        // Another destination, and a destination that `mv` writes otherwise.
        assert_eq!(same(&base.replacen("(x.md ", "(y.md ", 1)), Some(1));
        assert_eq!(same(&base.replacen("(x.md ", "(./x.md ", 1)), Some(1));
        assert_eq!(
            same(&base.replacen("[ref]: x.md", "[ref]: <x.md>", 1)),
            Some(4)
        );
        // Text that the base has more or less.
        assert_eq!(same(&format!("{base}more\n")), Some(8));
        assert!(same("See\n").is_some());
    }

    #[test]
    fn an_added_heading_leaves_the_text() {
        let groups = vec![vec!["Rules".to_string()]];
        assert_eq!(
            without_headings("# T\n\n## Rules\n\nBody\n", &groups),
            "# T\n\nBody\n"
        );
        assert_eq!(
            without_headings("# T\n## Rules\nBody\n", &groups),
            "# T\nBody\n"
        );
        assert_eq!(without_headings("# T\n\n## Rules\n", &groups), "# T\n");
        for kept in [
            "# T\n\n## Rules <!-- x -->\n\nBody\n",
            "# T\n\nRules\n-----\n\nBody\n",
            "# T\n\n```\n## Rules\n```\n",
        ] {
            assert_eq!(without_headings(kept, &groups), kept, "{kept}");
        }
        // One heading for each group.
        assert_eq!(
            without_headings("## Rules\n\n## Rules\n", &groups),
            "## Rules\n"
        );
    }
}
