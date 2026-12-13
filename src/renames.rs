//! The renames of the diff and the match of 2 texts (ADR 0047, "The
//! comparison"; ADR 0048). SD205 uses them for a type change, the budget check
//! for the size of the base and the test for an edit, and SD405 can use them
//! for the links of a locked text.
//!
//! The renames come from the 2 trees, not from the similarity match of git:
//!
//! 1. a document of the base that the head holds at another path, under its id
//!    or an alias;
//! 2. a section or a requirement of the base whose id the head resolves in
//!    another document, by the alias that the move wrote, and that left its
//!    old place: the old document has no such anchor or requirement, or only
//!    the pointer of a moved section;
//! 3. a file that is no document, if the head does not hold it at its old path
//!    and holds the same bytes at exactly 1 new path;
//! 4. a folder whose files all move by these rules to the same places under 1
//!    new folder;
//! 5. the document itself: when it moves, each relative link that resolves in
//!    the base names the same file from the new folder (`Renames::dest`).

use crate::config::Config;
use crate::hash::Hash;
use crate::model::{Corpus, Doc, DocType, amendment_chunks, canonical, canonical_ref, join};
use crate::mv::{new_dest, parent, relative};
use crate::repo::{Entry, Fatal, Repo, Snapshot};
use crate::split::{is_pointer, subtree};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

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
    /// of the working tree, or a text in memory) is no rename. `head_text`
    /// reads a document of the head.
    pub fn read(
        base: &Corpus,
        head: &Corpus,
        base_files: &Snapshot,
        head_files: &Snapshot,
        head_text: &dyn Fn(&str) -> Option<String>,
    ) -> Renames {
        let mut r = Renames::default();
        r.documents(base, head);
        r.files(base, head, base_files, head_files);
        r.folders(base, head);
        r.anchors(base, head, head_text);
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
    /// does not have, puts into another document. One diff can hold more than
    /// 1 move: the document moves and then its section, or the section moves 2
    /// times. Thus each step reads the names that the holder of the step before
    /// has, until no alias leads further. An alias alone is no move: the
    /// section or requirement must also leave each place before the last one.
    fn anchors(
        &mut self,
        base: &Corpus,
        head: &Corpus,
        head_text: &dyn Fn(&str) -> Option<String>,
    ) {
        let mut texts: HashMap<usize, Option<String>> = HashMap::new();
        // True if the head document `i` no longer holds the section `anchor`:
        // it has no such anchor, or its section is only the pointer of a move.
        // `base_hash` is the hash of the section in the base document at the
        // same place: a pointer that the base has already is no move.
        let mut left = |i: usize, anchor: &str, base_hash: Option<Hash>| -> bool {
            let d = &head.docs[i];
            if !d.has_anchor(anchor) {
                return true;
            }
            let chunks = &d.parsed.chunks;
            let Some(first) = chunks.iter().position(|c| c.anchor == anchor) else {
                return false;
            };
            if base_hash == Some(chunks[first].frozen) {
                return false;
            }
            let text = texts.entry(i).or_insert_with(|| head_text(&d.path));
            let span = chunks[first].start as usize..chunks[subtree(chunks, first)].end as usize;
            text.as_deref()
                .and_then(|t| t.get(span))
                .is_some_and(|s| is_pointer(s.split_once('\n').map_or("", |x| x.1).trim()))
        };
        let new_alias = |name: &str| -> Option<String> {
            let key = canonical_ref(name);
            (!base.frag_aliases.contains_key(&key) && !base.req_aliases.contains_key(&key))
                .then_some(key)
        };
        // The names of a head document: an alias of a move has one of them.
        let names = |i: usize| {
            let d = &head.docs[i];
            std::iter::once(d.id.as_str())
                .chain(d.aliases.iter().map(String::as_str))
                .filter(|n| !n.contains('#'))
        };
        for d in &base.docs {
            let image = self.paths.get(&d.path).unwrap_or(&d.path).clone();
            let first: Vec<&str> = std::iter::once(d.id.as_str())
                .chain(
                    head.by_path
                        .get(&image)
                        .into_iter()
                        .flat_map(|&i| names(i as usize)),
                )
                .collect();
            for ch in &d.parsed.chunks {
                if ch.anchor.is_empty() {
                    continue;
                }
                let mut seen: Vec<usize> = Vec::new();
                let mut from = first.clone();
                // The move keeps the anchor in the new document.
                while let Some(h) = from.iter().find_map(|n| {
                    let key = new_alias(&format!("{n}#{}", ch.anchor))?;
                    match head.frag_aliases.get(&key).map(Vec::as_slice) {
                        Some([h]) => Some(*h as usize),
                        _ => None,
                    }
                    .filter(|h| !seen.contains(h))
                }) {
                    seen.push(h);
                    from = names(h).collect();
                }
                if let Some((&h, between)) = seen.split_last() {
                    let h = &head.docs[h];
                    let gone = head
                        .by_path
                        .get(&image)
                        .is_none_or(|&i| left(i as usize, &ch.anchor, Some(ch.frozen)))
                        && between.iter().all(|&i| left(i, &ch.anchor, None));
                    if gone && h.path != image && h.has_anchor(&ch.anchor) {
                        self.anchors.insert(
                            (d.path.clone(), ch.anchor.clone()),
                            (h.path.clone(), ch.anchor.clone()),
                        );
                    }
                }
            }
            // An alias of a requirement moves with its line, so 1 step is
            // enough. An alias of the holder's own requirement is a claim.
            for &i in &d.reqs {
                let key = &d.parsed.reqs[i].key;
                let stays = head
                    .by_path
                    .get(&image)
                    .is_some_and(|&i| head.docs[i as usize].req(key).is_some());
                let at = first.iter().find_map(|n| {
                    let alias = new_alias(&format!("{n}#{key}"))?;
                    match head.req_aliases.get(&alias).map(Vec::as_slice) {
                        Some([at]) => Some(*at),
                        _ => None,
                    }
                });
                if let Some((h, r)) = at
                    && !stays
                {
                    let h = &head.docs[h as usize];
                    if h.path != image {
                        self.anchors.insert(
                            (d.path.clone(), key.clone()),
                            (h.path.clone(), h.parsed.reqs[r].key.clone()),
                        );
                    }
                }
            }
        }
    }

    /// True if the diff renames nothing.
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

/// The sections of a decision that are locked text: each one that is no
/// amendment, history or live section of the root `root`, with its first line
/// and its text.
pub fn locked_sections<'a>(config: &Config, root: usize, text: &'a str) -> Vec<(u32, &'a str)> {
    let parsed = crate::parse::parse(text);
    let ty = DocType::Decision as usize;
    let r = &config.roots[root];
    let mut open = Vec::new();
    for names in [
        &r.amendment_sections[ty],
        &r.history_sections[ty],
        &r.live_sections[ty],
    ] {
        open.extend(amendment_chunks(&parsed.chunks, names));
    }
    parsed
        .chunks
        .iter()
        .enumerate()
        .filter(|(i, _)| !open.contains(i))
        .filter_map(|(_, ch)| Some((ch.line, text.get(ch.start as usize..ch.end as usize)?)))
        .collect()
}

/// A link of a locked text that a plan of a command leaves as it was, because
/// its new destination is no rename (ADR 0048).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptLink {
    /// The path of the decision after the plan.
    pub path: String,
    pub id: String,
    /// The line of the destination, for the note of a report.
    pub line: u32,
    /// The destination that stays.
    pub dest: String,
    /// The line and the target, as the parser reads them, of each reference of
    /// the file that keeps its old target. A reference definition has its own
    /// line, so these lines are not `line`.
    pub refs: Vec<(u32, String)>,
}

impl KeptLink {
    /// The note of a report.
    pub fn note(&self) -> String {
        format!(
            "kept the link `{}` in the locked text of the decision `{}` ({}:{}): the new place is no rename of the diff, so SD405 does not allow another destination",
            self.dest, self.id, self.path, self.line
        )
    }
}

impl Renames {
    /// The first line of the locked text of the head decision `h` whose links
    /// or words differ from the base decision `b` (`difference`), or `None`.
    pub fn locked_difference(
        &self,
        config: &Config,
        base: &Corpus,
        (b, base_text): (&Doc, &str),
        (h, head_text): (&Doc, &str),
    ) -> Option<u32> {
        let before = locked_sections(config, b.root, base_text);
        let after = locked_sections(config, h.root, head_text);
        for (i, (line, text)) in after.iter().enumerate() {
            let Some((_, was)) = before.get(i) else {
                return Some(*line);
            };
            if let Some(n) = self.difference(base, (&b.path, was), (&h.path, text)) {
                return Some(line + u32::try_from(n).unwrap_or(1) - 1);
            }
        }
        (before.len() > after.len()).then(|| after.last().map_or(1, |s| s.0))
    }

    /// The text that a command can write for an accepted decision: `planned`,
    /// with each destination of the locked text that is neither the base one
    /// nor the one of a rename put back. `kept` gets each of them.
    pub fn keep_locked_links(
        &self,
        config: &Config,
        base: &Corpus,
        (b, base_text): (&Doc, &str),
        (to, planned): (&str, &str),
        kept: &mut Vec<KeptLink>,
    ) -> String {
        let before = locked_sections(config, b.root, base_text);
        let after = locked_sections(config, b.root, planned);
        if before.len() != after.len() {
            return planned.to_string();
        }
        let mut out = planned.to_string();
        let first = kept.len();
        // From the last section, so that the offsets stay valid.
        for ((_, was), (line, now)) in before.iter().zip(&after).rev() {
            let (_, old) = split_links(was);
            let (_, new) = split_links(now);
            if old.len() != new.len() {
                continue;
            }
            let back: Vec<Option<&String>> = old
                .iter()
                .zip(&new)
                .map(|(o, n)| {
                    let rename = o == n || self.dest(base, &b.path, to, o).as_ref() == Some(n);
                    (!rename).then_some(o)
                })
                .collect();
            if back.iter().all(Option::is_none) {
                continue;
            }
            let at = Cell::new(0);
            let lines = RefCell::new(Vec::new());
            let text = crate::split::map_links(now, &|d| {
                let n = at.get();
                at.set(n + 1);
                let old = back.get(n).copied().flatten()?;
                lines.borrow_mut().push((d.to_string(), old.clone()));
                Some(old.clone())
            });
            let mut from = 0;
            for (planned_dest, dest) in lines.into_inner() {
                let found = now[from..].find(&planned_dest).map_or(from, |i| from + i);
                from = found + planned_dest.len();
                kept.push(KeptLink {
                    path: to.to_string(),
                    id: b.id.clone(),
                    line: line + u32::try_from(now[..found].matches('\n').count()).unwrap_or(0),
                    dest,
                    refs: Vec::new(),
                });
            }
            let start = now.as_ptr() as usize - planned.as_ptr() as usize;
            out.replace_range(start..start + now.len(), &text);
        }
        if kept.len() > first {
            let was = crate::parse::parse(planned).refs;
            let is = crate::parse::parse(&out).refs;
            let back: Vec<(u32, String)> = was
                .iter()
                .zip(&is)
                .filter(|(w, i)| w.target != i.target)
                .map(|(_, i)| (i.line, i.target.clone()))
                .collect();
            for k in &mut kept[first..] {
                k.refs.clone_from(&back);
            }
        }
        kept.sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));
        out
    }
}

/// `map_links` on the sections of the accepted decision `d` that are no locked
/// text. A destination that `f` changes in the locked text stays, and `kept`
/// gets it.
pub fn map_open_links(
    config: &Config,
    d: &Doc,
    text: &str,
    f: &dyn Fn(&str) -> Option<String>,
    kept: &mut Vec<KeptLink>,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (line, section) in locked_sections(config, d.root, text) {
        let start = section.as_ptr() as usize - text.as_ptr() as usize;
        out.push_str(&crate::split::map_links(&text[done..start], f));
        let found = RefCell::new(Vec::new());
        crate::split::map_links(section, &|dest| {
            if f(dest).is_some_and(|new| new != dest) {
                found.borrow_mut().push(dest.to_string());
            }
            None
        });
        let mut from = 0;
        for dest in found.into_inner() {
            let at = section[from..].find(&dest).map_or(from, |i| from + i);
            from = at + dest.len();
            kept.push(KeptLink {
                path: d.path.clone(),
                id: d.id.clone(),
                line: line + u32::try_from(section[..at].matches('\n').count()).unwrap_or(0),
                dest,
                refs: Vec::new(),
            });
        }
        out.push_str(section);
        done = start + section.len();
    }
    out.push_str(&crate::split::map_links(&text[done..], f));
    out
}

/// Puts back each link of a locked text that a plan writes and that is no
/// rename (`Renames::keep_locked_links`). `before` is the tree before the plan,
/// `files` has each file of that tree with its path after the plan, `read`
/// reads the bytes of the tree before the plan, and `writes` has each text that
/// the plan writes, by its path after the plan. A decision whose text is then
/// the text of its file again leaves `writes`.
pub fn keep_in_plan(
    config: &Config,
    before: &Corpus,
    read: &ReadBytes,
    files: &[(String, String)],
    writes: &mut BTreeMap<String, String>,
) -> Result<Vec<KeptLink>, Fatal> {
    let mut kept = Vec::new();
    let to: HashMap<&str, &str> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let end = |p: &str| to.get(p).copied().unwrap_or(p).to_string();
    let decisions: Vec<(&Doc, String)> = before
        .docs
        .iter()
        .filter(|d| d.ty == DocType::Decision && d.status_str() == "accepted")
        .map(|d| (d, end(&d.path)))
        .filter(|(_, at)| writes.contains_key(at))
        .collect();
    if decisions.is_empty() {
        return Ok(kept);
    }
    let mut docs: Vec<_> = before
        .docs
        .iter()
        .map(|d| {
            let at = end(&d.path);
            let parsed = match writes.get(&at) {
                Some(t) => Arc::new(crate::parse::parse(t)),
                None => d.parsed.clone(),
            };
            (at, parsed)
        })
        .collect();
    // The documents that the plan adds, and the files of the tree after it.
    let mut paths: BTreeSet<String> = files.iter().map(|f| f.1.clone()).collect();
    let have: HashSet<&str> = docs.iter().map(|d| d.0.as_str()).collect();
    let added: Vec<_> = writes
        .iter()
        .filter(|(p, _)| {
            !have.contains(p.as_str())
                && crate::model::is_doc_path(p)
                && config.root_of(p).is_some_and(|r| !config.is_excluded(r, p))
        })
        .map(|(p, t)| (p.clone(), Arc::new(crate::parse::parse(t))))
        .collect();
    drop(have);
    docs.extend(added);
    paths.extend(writes.keys().cloned());
    let after = Corpus::build(config, paths.into_iter().collect(), docs);
    // A moved file has its bytes, or the text that the plan writes at its new
    // path.
    let from: HashMap<&str, &str> = files
        .iter()
        .map(|(a, b)| (b.as_str(), a.as_str()))
        .collect();
    let of_new = |paths: &[String]| -> Result<HashMap<String, Vec<u8>>, Fatal> {
        let old: Vec<String> = paths
            .iter()
            .filter_map(|p| Some((*from.get(p.as_str())?).to_string()))
            .collect();
        let mut bytes = read(&old)?;
        Ok(paths
            .iter()
            .filter_map(|p| {
                let old = from.get(p.as_str()).and_then(|f| bytes.remove(*f));
                let new = writes.get(p).map(|t| t.as_bytes().to_vec());
                Some((p.clone(), new.or(old)?))
            })
            .collect())
    };
    let (base_files, head_files) = plan_snapshots(before, &after, read, &of_new)?;
    let head_text = |p: &str| {
        let bytes = of_new(&[p.to_string()]).ok()?.remove(p)?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    };
    let renames = Renames::read(before, &after, &base_files, &head_files, &head_text);
    let paths: Vec<String> = decisions.iter().map(|(d, _)| d.path.clone()).collect();
    let originals = read(&paths)?;
    for (d, at) in decisions {
        let Some(bytes) = originals.get(&d.path) else {
            continue;
        };
        let original = String::from_utf8_lossy(bytes);
        let text = renames.keep_locked_links(
            config,
            before,
            (d, &original),
            (&at, &writes[&at]),
            &mut kept,
        );
        if at == d.path && text == original {
            writes.remove(&at);
        } else {
            writes.insert(at, text);
        }
    }
    Ok(kept)
}

/// The snapshots of the 2 trees of a plan in memory, for `Renames::read`: the
/// blob id of each file that is no document and that the plan takes from its
/// path, and of each new path. `before` and `after` read the bytes of the files
/// of one tree.
pub fn plan_snapshots(
    base: &Corpus,
    head: &Corpus,
    before: &ReadBytes,
    after: &ReadBytes,
) -> Result<(Snapshot, Snapshot), Fatal> {
    let mut gone: Vec<String> = base
        .files
        .iter()
        .filter(|p| !head.files.contains(*p) && !base.by_path.contains_key(*p))
        .cloned()
        .collect();
    gone.sort();
    if gone.is_empty() {
        return Ok((Snapshot::empty(), Snapshot::empty()));
    }
    let mut new: Vec<String> = head
        .files
        .iter()
        .filter(|p| !base.files.contains(*p))
        .cloned()
        .collect();
    new.sort();
    let snapshot = |paths: &[String], bytes: HashMap<String, Vec<u8>>| Snapshot {
        files: paths
            .iter()
            .map(|p| Entry {
                path: p.clone(),
                blob: bytes
                    .get(p)
                    .map(|b| crate::hash::hex(&crate::hash::hash_bytes(b))),
            })
            .collect(),
        ..Snapshot::default()
    };
    Ok((
        snapshot(&gone, before(&gone)?),
        snapshot(&new, after(&new)?),
    ))
}

/// Reads the bytes of files of one tree of a plan.
pub type ReadBytes<'a> = dyn Fn(&[String]) -> Result<HashMap<String, Vec<u8>>, Fatal> + 'a;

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
        let text = |p: &str| head.iter().find(|f| f.0 == p).map(|f| f.1.to_string());
        let r = Renames::read(&b, &h, &bs, &hs, &text);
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
                (
                    "docs/a.md",
                    "# A\n\n## Old part\n\nThis section moved to [B](b.md#old-part).\n",
                ),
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
    fn an_alias_of_a_section_or_requirement_that_stays_is_no_rename() {
        let req = |body: &str| format!("---\ntype: requirements\nstatus: active\n{body}");
        let item = "- **stop**: The pump SHALL stop.";
        let a = req(&format!("---\n# A\n\n## Old\n\nText.\n\n{item}\n"));
        let claim = req(&format!(
            "aliases: [a#old]\n---\n# B\n\n## Old\n\nOther.\n\n{item} <!-- aliases: a#stop -->\n"
        ));
        let (_, r) = renames(
            &[("docs/a.md", &a)],
            &[("docs/a.md", &a), ("docs/b.md", &claim)],
        );
        assert!(r.is_empty(), "{r:?}");
        // A pointer that the base has already is no new move.
        let pointer = "# A\n\n## Old\n\nThis section moved to [C](c.md#old).\n";
        let claim = "---\naliases: [z#old]\n---\n# B\n\n## Old\n";
        let a = format!("---\naliases: [z]\n---\n{pointer}");
        let (_, r) = renames(
            &[("docs/a.md", &a)],
            &[("docs/a.md", &a), ("docs/b.md", claim)],
        );
        assert!(r.is_empty(), "{r:?}");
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
