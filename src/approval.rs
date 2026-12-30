//! The approval in the branch (ADR 0012, design 0.7.0, D11 to D17). With
//! `[change] approval = "branch"`, SD910 reads the commits of `base..HEAD`
//! from the oldest, and a commit of an approver can approve an artifact
//! before the work that needs it.
//!
//! `Branch::read` walks the commits once. For each artifact (`intent.md`,
//! `spec.md` and `plan.md` of a change) it keeps the list of the commits that
//! changed its `status`, and for each of them whether it is an approval
//! commit (D11). The queries then answer for a commit of the walk: does an
//! approval of the artifact come before it? The order is the order of the
//! ancestry, never the date of a commit.
//!
//! An approval of the branch holds only while the artifact keeps its approval
//! status at the head (ADR 0019, reason 9). A later commit, or the working
//! tree, that sets it back takes the approval away from the work that used it,
//! and from the work between the step back and a new approval commit. An
//! approval of the base tree is not read so: SD401 reports its step back.
//!
//! The rule fails closed (D13). A shallow clone with an incomplete range and
//! a merge commit that is not neutral stop it: the branch then gives no
//! approval, and SD910 reports as in 0.6. A working tree that differs from
//! `HEAD` counts as one more commit, after the last one, with no author.

use crate::change;
use crate::config::Config;
use crate::frontmatter;
use crate::git::{BranchCommit, BranchWalk, Git, PathChange};
use crate::lifecycle::intent_dirs;
use crate::model::Corpus;
use crate::parse::{ParsedDoc, parse};
use crate::record;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The reason of an SD910 finding (D17). Each message names one of the 9.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// 1: no approval in the base tree.
    NoBase,
    /// 2: no approval commit before the work.
    NoCommit,
    /// 3: the author of the approval commit is not an approver.
    Author,
    /// 4: the commit changes more than the `status` line.
    MoreThanStatus,
    /// 5: the clone is shallow and the history is not complete.
    Shallow,
    /// 6: a merge commit stops the rule.
    Merge,
    /// 7: the change was added and finished in this branch (D16).
    Born,
    /// 8: the path is not in the `Files` of the plan at the approval commit.
    Scope,
    /// 9: a later commit set the artifact back after its approval.
    TookBack,
}

impl Reason {
    /// The number of the reason, from 1 to 9.
    pub fn number(self) -> u8 {
        match self {
            Reason::NoBase => 1,
            Reason::NoCommit => 2,
            Reason::Author => 3,
            Reason::MoreThanStatus => 4,
            Reason::Shallow => 5,
            Reason::Merge => 6,
            Reason::Born => 7,
            Reason::Scope => 8,
            Reason::TookBack => 9,
        }
    }

    /// The end of a message: the number of the reason, what it means and its
    /// fix. `commit` is the commit that the reason names, if it has one.
    /// `back` is the artifact and the status of reason 9.
    pub fn sentence(self, commit: Option<&str>, back: Option<&(String, String)>) -> String {
        let sha = commit.map_or(String::new(), |c| c[..c.len().min(12)].to_string());
        let n = self.number();
        match self {
            Reason::NoBase => format!(
                "reason {n}: the base tree has no approval; get the approval into the base first"
            ),
            Reason::NoCommit => format!(
                "reason {n}: no approval commit of an approver comes before this work in the branch; commit the approval alone (the `status` line only, by an approver) before the work"
            ),
            Reason::Author => format!(
                "reason {n}: the author of the approval commit {sha} is not in `[change] approvers`; ask an approver to commit the approval"
            ),
            Reason::MoreThanStatus => format!(
                "reason {n}: the commit {sha} changes more than the `status` line, so it is no approval commit; split it, so that the approval commit changes the `status` line alone"
            ),
            Reason::Shallow => format!(
                "reason {n}: shallow clone, so the history of the branch is not complete and no approval commit counts; fetch the full history (`fetch-depth: 0`)"
            ),
            Reason::Merge => format!(
                "reason {n}: the merge commit {sha} merges another branch, so no approval commit of the branch counts; rebase the branch, or merge only the base into it"
            ),
            Reason::Born => format!(
                "reason {n}: the artifacts and their approvals must merge in a pull request first, and `finish` follows in a later one"
            ),
            Reason::Scope => format!(
                "reason {n}: the path is not in the `Files` of the plan at the approval commit {sha}; put it in `Files` before the approval commit, or move the edit to a change of its own"
            ),
            Reason::TookBack => {
                let (path, status) = back.map_or(("the artifact", "its first status"), |(p, s)| {
                    (p.as_str(), s.as_str())
                });
                // The working tree has no commit: it sets the status itself. A
                // hook that runs `check` rejects the commit of the step back, so
                // the message names the way for that commit (design 0.7.1, B6).
                let (who, way) = if commit.is_some() {
                    (format!("the commit {sha}"), "")
                } else {
                    (
                        "the working tree".to_string(),
                        "; if this is the commit of the step back, a hook that runs `spec-dna check` rejects it: skip only that hook for this commit, name the skip in its body, and make the approval commit next",
                    )
                };
                format!(
                    "reason {n}: {who} set `{path}` back to `{status}` after its approval; approve it again with an approval commit before the work, or take the work out of the branch{way}"
                )
            }
        }
    }
}

/// A reason, with the commit that it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fail {
    pub reason: Reason,
    pub commit: Option<String>,
    /// For reason 9: the artifact and the status that it was set back to.
    back: Option<(String, String)>,
}

impl Fail {
    pub fn new(reason: Reason) -> Fail {
        Fail {
            reason,
            commit: None,
            back: None,
        }
    }

    fn at(reason: Reason, commit: &str) -> Fail {
        Fail {
            reason,
            commit: Some(commit.to_string()),
            back: None,
        }
    }

    /// Reason 9: `commit` (or the working tree, with `None`) set `path` back
    /// to `status`.
    fn took_back(commit: Option<&str>, path: &str, status: &str) -> Fail {
        Fail {
            reason: Reason::TookBack,
            commit: commit.map(str::to_string),
            back: Some((path.to_string(), status.to_string())),
        }
    }

    /// The end of a message (`Reason::sentence`).
    pub fn sentence(&self) -> String {
        self.reason
            .sentence(self.commit.as_deref(), self.back.as_ref())
    }
}

/// An approval commit that cleared a gate (`check --json`, `approvals`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approval {
    /// The full id of the commit.
    pub commit: String,
    /// The artifact that it approved.
    pub path: String,
    /// The e-mail of its author, as the commit stores it.
    pub author: String,
    /// The place of the commit in the walk, from 0.
    pub order: usize,
    /// For a plan: its `Files` at the approval commit (D11).
    scope: Vec<String>,
    /// For an intent: the value of its `implements` at the approval commit
    /// (ADR 0040, rule 12). `None` if the field is absent or empty.
    pub implements: Option<String>,
}

/// Where an approval is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The base tree.
    Base,
    /// An approval commit of the branch.
    Branch(Approval),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Intent,
    Spec,
    Plan,
}

impl Kind {
    /// The status that an approval commit sets.
    fn wanted(self) -> &'static str {
        match self {
            Kind::Intent => "accepted",
            _ => "approved",
        }
    }
}

/// A change of the `status` of an artifact by a commit.
#[derive(Clone, Debug)]
struct Entry {
    /// The index of the commit in the walk. The working tree has the index
    /// after the last commit.
    idx: usize,
    status: String,
    how: How,
}

#[derive(Clone, Debug)]
enum How {
    Approved(Approval),
    Unapproved(Fail),
}

/// The commits of `base..HEAD` (or of `base..<commit>` for a `Git` with a commit
/// as its head, [`Git::at_commit`]) and the changes of the status of each
/// artifact.
pub struct Branch {
    /// Set if the branch gives no approval (D13).
    stop: Option<Fail>,
    /// The number of commits. The index `n` stands for the working tree.
    n: usize,
    /// The ids of the commits of the walk, the oldest first.
    commits: Vec<String>,
    entries: HashMap<String, Vec<Entry>>,
    /// For each path, the indexes of the commits that changed it.
    touches: HashMap<String, Vec<usize>>,
    /// The status of each artifact in the base tree.
    base: HashMap<String, String>,
    /// The `Files` of each plan that the base tree approves, by the path of the
    /// plan (ADR 0054).
    base_files: HashMap<String, Vec<String>>,
    /// The status of each artifact at the head: the working tree, or the index
    /// with `--staged`. An artifact that the head does not have is not here.
    head: HashMap<String, String>,
    /// Set if a merge commit that merges another branch stops the walk
    /// (reason 6): the walk of the first-parent line of the branch. SD943 reads
    /// the approved text from it (ADR 0057), and nothing else does.
    first_parent: Option<Box<Branch>>,
}

impl Branch {
    /// Walks `base_rev..HEAD`, or `base_rev..<commit>` for a `Git` with a commit
    /// as its head. `base` is the lifecycle tree, and `head` the tree of the
    /// working tree (or of the index, or of that commit). It never fails: a
    /// history that git cannot read stops the rule (D13).
    pub fn read(
        config: &Config,
        git: &Git,
        base_rev: &str,
        base: &Corpus,
        head: &Corpus,
    ) -> Branch {
        let mut b = Branch::empty(base, head);
        let walk = match git.branch_walk(base_rev, git.head_rev()) {
            Ok(w) => w,
            Err(_) => {
                b.stop = Some(Fail::new(Reason::Shallow));
                return b;
            }
        };
        b.n = walk.commits.len();
        b.commits = walk.commits.iter().map(|c| c.commit.clone()).collect();
        if let Some(f) = walk_stop(git, base_rev, &walk) {
            if f.reason == Reason::Merge {
                let tip = git.branch_tip(base_rev);
                b.first_parent = first_parent_line(&walk, &tip).and_then(|line| {
                    let mut fp = Branch::empty(base, head);
                    fp.n = line.len();
                    fp.commits = line.iter().map(|c| c.commit.clone()).collect();
                    fp.fill(config, git, &line, head, true);
                    fp.stop.is_none().then(|| Box::new(fp))
                });
            }
            b.stop = Some(f);
            return b;
        }
        let line: Vec<&BranchCommit> = walk.commits.iter().collect();
        b.fill(config, git, &line, head, false);
        b
    }

    /// A walk with no commit.
    fn empty(base: &Corpus, head: &Corpus) -> Branch {
        Branch {
            stop: None,
            n: 0,
            commits: Vec::new(),
            entries: HashMap::new(),
            touches: HashMap::new(),
            base: statuses(base),
            base_files: approved_files(base),
            head: statuses(head),
            first_parent: None,
        }
    }

    /// Reads the commits of the list `commits`, the oldest first, into the
    /// entries and the touches. The working tree is one more commit. With
    /// `merges`, a merge commit gives the status of each artifact too (a merge can
    /// bring a step back to `draft`): this is the first-parent line of SD943.
    fn fill(
        &mut self,
        config: &Config,
        git: &Git,
        commits: &[&BranchCommit],
        head: &Corpus,
        merges: bool,
    ) {
        let b = self;
        let dirs = intent_dirs(config);
        let approvers: HashSet<String> = config
            .change_approvers
            .iter()
            .map(|a| a.to_lowercase())
            .collect();
        // The texts that the walk needs, read in one batch: each artifact at
        // each commit that changed it, and, for a commit that could be an
        // approval commit, the artifact at its parent.
        let mut specs: Vec<(String, String)> = Vec::new();
        for c in commits {
            if c.parents.len() > 1 {
                continue;
            }
            for (p, k) in &c.paths {
                if kind_of(&dirs, p).is_some() && *k != PathChange::Deleted {
                    specs.push((c.commit.clone(), p.clone()));
                    if c.paths.len() == 1 && c.parents.len() == 1 && *k == PathChange::Modified {
                        specs.push((c.parents[0].clone(), p.clone()));
                    }
                }
            }
        }
        let texts = match git.read_at(&specs) {
            Ok(t) => t,
            Err(_) => {
                b.stop = Some(Fail::new(Reason::Shallow));
                return;
            }
        };
        // A text that git cannot give (a partial clone without the blob) makes
        // the walk a guess, so the rule stops.
        if texts.iter().any(Option::is_none) {
            b.stop = Some(Fail::new(Reason::Shallow));
            return;
        }
        // The status of each artifact at each merge commit of the line.
        let mut paths: Vec<String> = b.head.keys().cloned().collect();
        paths.sort();
        let merge_specs: Vec<(String, String)> = commits
            .iter()
            .filter(|c| merges && c.parents.len() > 1)
            .flat_map(|c| paths.iter().map(|p| (c.commit.clone(), p.clone())))
            .collect();
        let Ok(merge_texts) = git.read_at(&merge_specs) else {
            b.stop = Some(Fail::new(Reason::Shallow));
            return;
        };
        let merge_status: HashMap<(&str, &str), String> = merge_specs
            .iter()
            .zip(&merge_texts)
            .filter_map(|((c, p), t)| {
                let status = status_of(&String::from_utf8_lossy(t.as_ref()?))?;
                Some(((c.as_str(), p.as_str()), status))
            })
            .collect();
        let text_at: HashMap<(&str, &str), &Vec<u8>> = specs
            .iter()
            .zip(&texts)
            .filter_map(|((c, p), t)| t.as_ref().map(|t| ((c.as_str(), p.as_str()), t)))
            .collect();
        for (i, c) in commits.iter().enumerate() {
            // A neutral merge brings the base, or the commits that the walk
            // lists on their own. The paths that differ from each of its
            // parents are the work of the merge itself (a new file, a fix of
            // a conflict): they count as touched at this commit. The status of
            // an artifact in a merge commit sets no approval.
            if c.parents.len() > 1 {
                for (p, _) in &c.paths {
                    b.touches.entry(p.clone()).or_default().push(i);
                }
                for p in &paths {
                    let key = (c.commit.as_str(), p.as_str());
                    let (Some(status), Some(kind)) = (merge_status.get(&key), kind_of(&dirs, p))
                    else {
                        continue;
                    };
                    if b.status_of(p, i) == Some(status.as_str()) {
                        continue;
                    }
                    // No approval commit: a merge sets no approval.
                    let how = if status != kind.wanted() {
                        b.step_back(p, i, Some(c.commit.as_str()), status)
                    } else {
                        How::Unapproved(Fail::new(Reason::NoCommit))
                    };
                    b.entries.entry(p.clone()).or_default().push(Entry {
                        idx: i,
                        status: status.clone(),
                        how,
                    });
                }
                continue;
            }
            let author_ok = approvers.contains(&c.author_email.to_lowercase());
            for (p, k) in &c.paths {
                b.touches.entry(p.clone()).or_default().push(i);
                let Some(kind) = kind_of(&dirs, p) else {
                    continue;
                };
                // `finish` deletes the folder. It does not take the approval
                // of the artifact away.
                if *k == PathChange::Deleted {
                    continue;
                }
                let Some(new) = text_at.get(&(c.commit.as_str(), p.as_str())) else {
                    continue;
                };
                let new = String::from_utf8_lossy(new);
                let status = status_of(&new).unwrap_or_default();
                if b.status_of(p, i) == Some(status.as_str()) {
                    continue;
                }
                let status_only = c.paths.len() == 1
                    && c.parents.len() == 1
                    && *k == PathChange::Modified
                    && text_at
                        .get(&(c.parents[0].as_str(), p.as_str()))
                        .is_some_and(|old| {
                            only_status_differs(&String::from_utf8_lossy(old), &new)
                        });
                let how = if status != kind.wanted() {
                    b.step_back(p, i, Some(c.commit.as_str()), &status)
                } else if !author_ok {
                    How::Unapproved(Fail::at(Reason::Author, &c.commit))
                } else if !status_only {
                    How::Unapproved(Fail::at(Reason::MoreThanStatus, &c.commit))
                } else {
                    let scope = if kind == Kind::Plan {
                        plan_files(config, p, &new)
                    } else {
                        Vec::new()
                    };
                    How::Approved(Approval {
                        commit: c.commit.clone(),
                        path: p.clone(),
                        author: c.author_email.clone(),
                        order: i,
                        scope,
                        implements: (kind == Kind::Intent)
                            .then(|| implements_of(&new))
                            .flatten(),
                    })
                };
                b.entries.entry(p.clone()).or_default().push(Entry {
                    idx: i,
                    status,
                    how,
                });
            }
        }
        // The working tree is one more commit, after the last. It has no
        // author, so it never approves. With a commit as the head of the `Git`
        // (`classify --head`), no edit that no commit holds counts.
        let n = b.n;
        let tree = if git.head_is_commit() {
            Vec::new()
        } else {
            git.diff_paths("HEAD", true).unwrap_or_default()
        };
        for (p, k) in tree {
            b.touches.entry(p.clone()).or_default().push(n);
            let Some(kind) = kind_of(&dirs, &p) else {
                continue;
            };
            if k == PathChange::Deleted {
                continue;
            }
            let Some(doc) = head.docs.iter().find(|d| d.path == p) else {
                continue;
            };
            let status = doc.status_str().to_string();
            if b.status_of(&p, n) != Some(status.as_str()) {
                let how = if status != kind.wanted() {
                    b.step_back(&p, n, None, &status)
                } else {
                    How::Unapproved(Fail::new(Reason::NoCommit))
                };
                b.entries.entry(p).or_default().push(Entry {
                    idx: n,
                    status,
                    how,
                });
            }
        }
    }

    /// The `how` of a change to a status that is not the approval status, at
    /// the index `i` (reason 9). It is a step back when an approval commit of
    /// the branch held the artifact before, or when an earlier step back has
    /// not been approved again. Else no approval commit set the status.
    fn step_back(&self, path: &str, i: usize, commit: Option<&str>, status: &str) -> How {
        match self.entry_before(path, i).map(|e| &e.how) {
            Some(How::Approved(_)) => How::Unapproved(Fail::took_back(commit, path, status)),
            Some(How::Unapproved(f)) if f.reason == Reason::TookBack => How::Unapproved(f.clone()),
            _ => How::Unapproved(Fail::new(Reason::NoCommit)),
        }
    }

    /// The place of a commit in the walk, from 0, or `None` if the walk does not
    /// list it.
    pub fn position(&self, commit: &str) -> Option<usize> {
        self.commits.iter().position(|c| c == commit)
    }

    /// The place in the walk of the newest approval commit of the artifact `path`:
    /// a commit that set the approval status, by an approver, changing the `status`
    /// line alone (D11). `None` if no such commit exists. The stop rule of the
    /// acceptance counts the rejected records that come after it (design 0.8.0,
    /// D74 item 4).
    pub fn last_approval(&self, path: &str) -> Option<usize> {
        self.entries
            .get(path)?
            .iter()
            .filter_map(|e| match &e.how {
                How::Approved(a) => Some(a.order),
                How::Unapproved(_) => None,
            })
            .max()
    }

    /// The indexes of the commits that changed `path`, the oldest first. A path
    /// that no commit changed has the index of the working tree only.
    pub fn touched_at(&self, path: &str) -> Vec<usize> {
        self.touches_of(path)
    }

    /// The commit at the index `i` of the walk, or `None` for the working tree.
    pub fn commit_at(&self, i: usize) -> Option<&str> {
        self.commits.get(i).map(String::as_str)
    }

    /// Where the approval of the artifact `path` is before the commit `i`: the
    /// base tree, or an approval commit of the branch that the head still holds.
    pub fn approval_before(&self, path: &str, i: usize) -> Result<Source, Fail> {
        self.need(path, "approved", i)
    }

    /// True if [`Branch::approved_text_at`] can answer: the walk runs, or a merge
    /// commit stops it and the first-parent line of the branch runs (ADR 0057).
    pub fn has_text_walk(&self) -> bool {
        self.stop.is_none() || self.first_parent.is_some()
    }

    /// The reason that stops the rule, or `None`.
    pub fn stopped(&self) -> Option<&Fail> {
        self.stop.as_ref()
    }

    /// The status of an artifact in the base tree.
    pub fn base_status(&self, path: &str) -> Option<&str> {
        self.base.get(path).map(String::as_str)
    }

    /// The status of an artifact after the commits before the index `i`.
    fn status_of(&self, path: &str, i: usize) -> Option<&str> {
        match self.entry_before(path, i) {
            Some(e) => Some(e.status.as_str()),
            None => self.base_status(path),
        }
    }

    /// The last change of the status of an artifact before the index `i`.
    fn entry_before(&self, path: &str, i: usize) -> Option<&Entry> {
        self.entries.get(path)?.iter().rev().find(|e| e.idx < i)
    }

    /// The indexes of the commits that changed a path. A path that no commit
    /// changed has the working tree only, so the rule reads the state at the
    /// end.
    fn touches_of(&self, path: &str) -> Vec<usize> {
        self.touches
            .get(path)
            .cloned()
            .unwrap_or_else(|| vec![self.n])
    }

    /// Is the artifact `need_path` at the status `status` before the commit `i`,
    /// and who approved it?
    fn need(&self, need_path: &str, status: &str, i: usize) -> Result<Source, Fail> {
        match self.entry_before(need_path, i) {
            Some(e) if e.status == status => match &e.how {
                How::Approved(a) => self.at_head(need_path, status, a),
                How::Unapproved(f) => Err(f.clone()),
            },
            // A step back that follows an approval commit of the branch.
            Some(Entry {
                how: How::Unapproved(f),
                ..
            }) if f.reason == Reason::TookBack => Err(f.clone()),
            Some(_) => Err(self.why_not(need_path, status, i)),
            None if self.base_status(need_path) == Some(status) => Ok(Source::Base),
            None => Err(self.why_not(need_path, status, i)),
        }
    }

    /// The head rule: an approval commit holds while the artifact keeps the
    /// status at the head. An artifact that the head does not have (`finish`
    /// deleted its folder) keeps its approval. The reason names the first
    /// change of the status after the approval commit.
    fn at_head(&self, path: &str, status: &str, a: &Approval) -> Result<Source, Fail> {
        match self.head.get(path) {
            Some(now) if now != status => Err(self
                .entries
                .get(path)
                .and_then(|v| v.iter().find(|e| e.idx > a.order))
                .and_then(|e| match &e.how {
                    How::Unapproved(f) if f.reason == Reason::TookBack => Some(f.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| Fail::took_back(None, path, now))),
            _ => Ok(Source::Branch(a.clone())),
        }
    }

    /// The reason that the status is not approved before the commit `i`: the
    /// newest commit up to `i` that set the status and is no approval commit,
    /// or else no approval commit at all.
    fn why_not(&self, path: &str, status: &str, i: usize) -> Fail {
        self.entries
            .get(path)
            .and_then(|v| {
                v.iter().rev().find_map(|e| match &e.how {
                    How::Unapproved(f) if e.idx <= i && e.status == status => Some(f.clone()),
                    _ => None,
                })
            })
            .filter(|f| matches!(f.reason, Reason::Author | Reason::MoreThanStatus))
            .unwrap_or_else(|| Fail::new(Reason::NoCommit))
    }

    /// SD910 for `spec.md` or `plan.md`: at each commit that leaves the
    /// artifact not `draft`, the artifact `need_path` must have the status
    /// `status` (D11 and the draft rule). It returns the approval commits that
    /// the gates used.
    pub fn artifact(
        &self,
        path: &str,
        need_path: &str,
        status: &str,
    ) -> Result<Vec<Approval>, Fail> {
        let mut used = Vec::new();
        for i in self.touches_of(path) {
            if self.status_of(path, i + 1) == Some("draft") {
                continue;
            }
            if let Source::Branch(a) = self.need(need_path, status, i)? {
                used.push(a);
            }
        }
        Ok(used)
    }

    /// SD910 for code: at each commit that changes `path`, the plan
    /// `plan_path` must be `approved`, and `path` must be in its `Files` at the
    /// approval commit. A plan of the base tree has the scope of the head, as
    /// in 0.6. When an approval commit of the branch holds and its `Files` do
    /// not have `path`, a plan that the base tree approves and that has `path`
    /// in its `Files` in the base tree clears the commit (ADR 0054). Reason 8
    /// applies only when neither has it.
    pub fn code(&self, plan_path: &str, path: &str) -> Result<Vec<Approval>, Fail> {
        let mut used = Vec::new();
        for i in self.touches_of(path) {
            if let Source::Branch(a) = self.need(plan_path, "approved", i)? {
                if change::in_scope(&a.scope, path) {
                    used.push(a);
                } else if !self.base_has(plan_path, path) {
                    return Err(Fail::at(Reason::Scope, &a.commit));
                }
            }
        }
        Ok(used)
    }

    /// True if the base tree approves the plan `plan_path`, and its `Files` in
    /// the base tree have `path`.
    fn base_has(&self, plan_path: &str, path: &str) -> bool {
        self.base_files
            .get(plan_path)
            .is_some_and(|files| change::in_scope(files, path))
    }

    /// Where the approval of the intent at `path` is, for the field `implements`
    /// (ADR 0040, rule 12): the newest approval commit that set `accepted` and
    /// that the head still holds, or the base tree if the branch did not change
    /// the status. The approval commit holds the value of the field at that
    /// commit ([`Approval::implements`]).
    pub fn intent_approval(&self, path: &str) -> Result<Source, Fail> {
        self.need(path, "accepted", self.n)
    }

    /// Where the text that the approval of `path` approved is, for SD943 (ADR
    /// 0057). `Some(Some(commit))`: the newest approval commit of the branch,
    /// when it set `status`. `Some(None)`: the base tree, when the branch did not
    /// change the status and the base tree holds `status`. `None`: no approved
    /// text, as when a step back or a commit that is no approval commit set the
    /// status last.
    pub fn approved_text_at(&self, path: &str, status: &str) -> Option<Option<&str>> {
        if let Some(line) = &self.first_parent {
            return line.approved_text_at(path, status);
        }
        match self.entries.get(path).and_then(|v| v.last()) {
            Some(Entry {
                how: How::Approved(a),
                status: s,
                ..
            }) if s == status => Some(Some(a.commit.as_str())),
            // An entry that no approval commit made leaves the base tree as the
            // approved text, if the base tree has the status.
            _ => (self.base_status(path) == Some(status)).then_some(None),
        }
    }

    /// The rule of the last approval (D11): the artifact has the status
    /// `status`, which differs from the base tree. An approval commit must have
    /// set it. A status that only the working tree (or the index) sets gives
    /// `None`: no commit holds it yet, and the approver has to run `check` (and
    /// the hook of `init`) before the approval commit.
    pub fn last(&self, path: &str, status: &str) -> Result<Option<Approval>, Fail> {
        match self.entries.get(path).and_then(|v| v.last()) {
            Some(e) if e.status == status && e.idx == self.n => Ok(None),
            Some(e) if e.status == status => match &e.how {
                How::Approved(a) => Ok(Some(a.clone())),
                How::Unapproved(f) => Err(f.clone()),
            },
            _ => Err(Fail::new(Reason::NoCommit)),
        }
    }
}

/// The commits of the first-parent line of the branch, the oldest first: the
/// tip of the branch (`tip`, the id that [`Git::branch_tip`] gives, or else the
/// last commit of the walk), its first parent, and so on, to the last commit that the
/// walk lists. A commit that only a merged branch brings is not in the line. It
/// is `None` for an empty walk.
fn first_parent_line<'a>(walk: &'a BranchWalk, tip: &str) -> Option<Vec<&'a BranchCommit>> {
    let by_id: HashMap<&str, &BranchCommit> = walk
        .commits
        .iter()
        .map(|c| (c.commit.as_str(), c))
        .collect();
    let mut line = Vec::new();
    let mut next = by_id.get(tip).copied().or(walk.commits.last());
    while let Some(c) = next {
        line.push(c);
        next = c
            .parents
            .first()
            .and_then(|p| by_id.get(p.as_str()).copied());
    }
    line.reverse();
    (!line.is_empty()).then_some(line)
}

/// The stops of D13 for a walk of the commits of `base_rev..HEAD`, or `None`. The
/// first stop is an incomplete history of a shallow clone. The second is a merge
/// commit that merges another branch: it is neutral if the branch took the base
/// (each parent after the first is in the history of the base), or if its first
/// parent is the base (the test merge of a code host).
fn walk_stop(git: &Git, base_rev: &str, walk: &BranchWalk) -> Option<Fail> {
    if walk.shallow
        && (walk.merge_base.is_none() || walk.commits.iter().any(|c| c.parents.is_empty()))
    {
        return Some(Fail::new(Reason::Shallow));
    }
    walk.commits
        .iter()
        .find(|c| {
            c.parents.len() > 1
                && c.parents[0] != base_rev
                && !c.parents[1..].iter().all(|p| git.is_ancestor(p, base_rev))
        })
        .map(|c| Fail::at(Reason::Merge, &c.commit))
}

// The acknowledgement of the acceptance record (design 0.8.0, D3 item 10).

/// What the walk of the commits finds about the record of one change with
/// `[change] approval = "branch"`. It is independent of the walk of the status
/// of the artifacts ([`Branch`]): the record is no artifact, and it has no status.
#[derive(Clone, Debug, Default)]
pub struct AckWalk {
    /// Set if the walk cannot run (D13). Then no entry counts.
    pub stop: Option<Fail>,
    /// The entries of `acknowledged-by` that count, in lower case. An entry counts
    /// when its commit added it, its author has that e-mail, the commit changes
    /// the `acknowledged-by` line of the record alone, and no later commit changes
    /// the record, except a commit that only adds or fills a base follow-up (rule W
    /// of D139). The commit of `finish` moves the same bytes to the archive, so
    /// it is no later change. The entries of the record in the base tree count: the
    /// pull request that added them walked them.
    pub counted: Vec<String>,
    /// The commits of the current life of the record that change the record and
    /// another path, each with the first other path. The commit is empty for the
    /// staged changes of `check --staged`. A life ends at a commit that deletes the
    /// record with no move to the archive, so an earlier commit gives no finding (D80
    /// item 1).
    pub mixed: Vec<(String, String)>,
    /// The carries that rule W of D139 refuses because `carried` lists an e-mail
    /// that did not count. Only the last commit of the record is here: a later
    /// commit of the record clears the list, as it clears the counted entries.
    pub bad_carry: Vec<BadCarry>,
    /// The carries that rule W kept and that still count: the number of the base
    /// follow-up (from 1) and the entries that it carried, in lower case. An entry
    /// that a later commit took out of `counted` is not here, so `finish` names
    /// only the acknowledgement that the carry still holds.
    pub carried: Vec<(usize, Vec<String>)>,
}

/// The carries that rule W kept: the number of the base follow-up (from 1) and the
/// entries that it carried, in lower case.
type Held = Vec<(usize, Vec<String>)>;

/// An e-mail in `carried` of a base follow-up that no acknowledgement backed (D139).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadCarry {
    /// The commit that holds the entry. It is empty for the staged changes of
    /// `check --staged`.
    pub commit: String,
    /// The number of the follow-up entry, from 1.
    pub n: usize,
    /// The e-mail as the entry writes it.
    pub email: String,
}

/// True if the commit with these `paths` takes away the record of the change in
/// `record` for good: it deletes the record, or the archive file of the change, and
/// moves it nowhere. The commit of `finish` (the record out, the archive in) moves
/// the record, and the revert of that commit moves it back, so each continues the life
/// (D80 item 1).
fn ends_life(paths: &[(String, PathChange)], record: &str) -> bool {
    let slug = record.rsplit('/').nth(1).unwrap_or_default();
    let archive = |p: &str| crate::acceptance::archive_number(p, slug).is_some();
    let has = |k: PathChange, f: &dyn Fn(&str) -> bool| paths.iter().any(|(p, c)| *c == k && f(p));
    let record_out = has(PathChange::Deleted, &|p| p == record);
    let archive_out = has(PathChange::Deleted, &archive);
    let record_in = has(PathChange::Added, &|p| p == record);
    let archive_in = has(PathChange::Added, &|p| {
        crate::acceptance::is_archive_path(p)
    });
    (record_out && !archive_in) || (archive_out && !record_in && !record_out)
}

fn lower(list: Vec<String>) -> Vec<String> {
    list.into_iter().map(|e| e.to_lowercase()).collect()
}

/// What rule W of D139 finds for one change of the record.
#[derive(Debug, PartialEq, Eq)]
enum Carry {
    /// W1 to W6 hold: the change keeps the counted entries. The items are the numbers
    /// of the follow-up entries that it adds or fills (from 1).
    Kept(Vec<usize>),
    /// W1 to W5 hold, and W6 fails because an entry of `carried` did not count. Each
    /// item is the number of the follow-up (from 1) and the e-mail.
    Ghost(Vec<(usize, String)>),
    /// A condition fails: the change clears the counted entries, as in 0.9.1.
    Clear,
}

fn sorted_lower(list: &[String]) -> Vec<String> {
    let mut v = lower(list.to_vec());
    v.sort();
    v
}

/// True if `new` is `old` with a fill of the values that `old` still has as `pending`:
/// only `brief`, `session`, `agent`, `result` and `text` can change (W5).
fn is_fill(old: &record::FollowUp, new: &record::FollowUp) -> bool {
    let fill = |before: &str, after: &str| {
        if before == record::PENDING {
            after.to_string()
        } else {
            before.to_string()
        }
    };
    let mut filled = old.clone();
    filled.brief = fill(&old.brief, &new.brief);
    filled.session = fill(&old.session, &new.session);
    filled.agent = fill(&old.agent, &new.agent);
    filled.result = fill(&old.result, &new.result);
    filled.text = fill(&old.text, &new.text);
    filled == *new
}

/// The text before the first `[[follow-up]]` header line, and the text of each entry
/// from its header line up to the next header line (blank lines at the end belong to
/// the entry). `None` if a table other than `[[follow-up]]` follows the first header
/// line: the split does not read such a record.
fn split_follow_ups(text: &str) -> Option<(&str, Vec<&str>)> {
    let mut starts: Vec<usize> = Vec::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        if body == "[[follow-up]]" {
            starts.push(at);
        } else if !starts.is_empty() && body.trim_start().starts_with('[') {
            return None;
        }
        at += line.len();
    }
    let Some(&first) = starts.first() else {
        return Some((text, Vec::new()));
    };
    let ends = starts.iter().skip(1).copied().chain([text.len()]);
    let entries = starts.iter().zip(ends).map(|(&a, b)| &text[a..b]).collect();
    Some((&text[..first], entries))
}

/// The key of a line `<key> = "pending"` of a fillable value (W5), if the line is one.
fn pending_key(line: &str) -> Option<&'static str> {
    let line = line.trim_end_matches('\r');
    ["brief", "session", "agent", "result", "text"]
        .into_iter()
        .find(|k| line.strip_prefix(k) == Some(" = \"pending\""))
}

/// True if the text `new` of the last entry before is the text `old` with a fill: each
/// line of `old` is in `new` as it is, except a line `<key> = "pending"`, which `new`
/// can replace with a line that starts with `<key> = ` and ends the value on the
/// same line. No line is added or taken out. The end of line at the end of the entry
/// is no part of the compare.
fn is_byte_fill(old: &str, new: &str) -> bool {
    let old = old.trim_end_matches(['\r', '\n']);
    let new = new.trim_end_matches(['\r', '\n']);
    let mut lines = new.split('\n');
    for before in old.split('\n') {
        let Some(after) = lines.next() else {
            return false;
        };
        if before == after {
            continue;
        }
        let Some(key) = pending_key(before) else {
            return false;
        };
        let one_line = !after.contains("\"\"\"") && !after.contains("\'\'\'");
        if !(after.starts_with(&format!("{key} = ")) && one_line) {
            return false;
        }
    }
    lines.next().is_none()
}

/// W4 and W5 at the level of the bytes. The text before the first `[[follow-up]]`
/// line is the same in `old` and `new`: a compare of the parsed values cannot see a
/// comment, a space or a changed layout there, and these change the text that an
/// approver read. The one exception is the blank line that `accept --follow-up`
/// writes after the last line of a record that had no entry. Each entry before the
/// last one is the same, the last one is the same or a fill ([`is_byte_fill`]), and
/// at most one entry follows it. The text of an entry that the commit adds is free:
/// it is not what the approver acknowledged, and the parsed rules of W5 check it.
fn follow_up_bytes_kept(old: &str, new: &str) -> bool {
    let (Some((old_head, was)), Some((new_head, now))) =
        (split_follow_ups(old), split_follow_ups(new))
    else {
        return false;
    };
    if now.len() < was.len() || now.len() - was.len() > 1 {
        return false;
    }
    let head_kept = if was.is_empty() {
        let kept = old_head.trim_end_matches(['\r', '\n']);
        new_head
            .strip_prefix(kept)
            .is_some_and(|rest| rest == "\n\n" || rest == "\r\n\r\n")
    } else {
        old_head == new_head
    };
    head_kept
        && was.iter().enumerate().all(|(i, entry)| {
            if i + 1 == was.len() {
                is_byte_fill(entry, now[i])
            } else {
                *entry == now[i]
            }
        })
}

/// Rule W of D139: a change of the record that only adds or fills a base follow-up
/// keeps the counted entries. `counted` is the list before the change, `old` the
/// text before, `new` the text after, and `only_record` is true if the change
/// touches no other path (W1: the callers never give a merge commit). Any doubt
/// gives `Clear`: the rule fails closed.
fn carry_check(counted: &[String], old: Option<&str>, new: &str, only_record: bool) -> Carry {
    // W1, and W2.
    let Some(old) = old.filter(|_| only_record) else {
        return Carry::Clear;
    };
    let (Ok(before), Ok(after)) = (record::Record::parse(old), record::Record::parse(new)) else {
        return Carry::Clear;
    };
    // W3.
    if sorted_lower(&before.acknowledged_by) != sorted_lower(&after.acknowledged_by) {
        return Carry::Clear;
    }
    // W4 and W5 as bytes: nothing outside the follow-up entries changes. The parsed
    // compare below stays as a second guard. A header line that the split does not see
    // (an indented one, or one in a string) makes the counts differ.
    let count = |t: &str| split_follow_ups(t).map(|(_, e)| e.len());
    if count(old) != Some(before.follow_ups.len())
        || count(new) != Some(after.follow_ups.len())
        || !follow_up_bytes_kept(old, new)
    {
        return Carry::Clear;
    }
    // W4.
    let bare = |r: &record::Record| {
        let mut r = r.clone();
        r.follow_ups.clear();
        r.acknowledged_by.clear();
        r
    };
    if bare(&before) != bare(&after) {
        return Carry::Clear;
    }
    // W5.
    let (was, now) = (&before.follow_ups, &after.follow_ups);
    if now.len() < was.len() || now.len() - was.len() > 1 {
        return Carry::Clear;
    }
    let mut touched: Vec<usize> = Vec::new();
    if let Some(last) = was.len().checked_sub(1) {
        if was[..last] != now[..last] {
            return Carry::Clear;
        }
        if was[last] != now[last] {
            if !is_fill(&was[last], &now[last]) {
                return Carry::Clear;
            }
            touched.push(last);
        }
    }
    if now.len() > was.len() {
        touched.push(was.len());
    }
    // A change of the record that adds or fills no entry is no carry.
    if touched.is_empty() || touched.iter().any(|&i| !now[i].is_base()) {
        return Carry::Clear;
    }
    // W6.
    let mut have = sorted_lower(counted);
    have.dedup();
    let mut ghosts = Vec::new();
    let mut exact = true;
    for &i in &touched {
        let Some(listed) = &now[i].carried else {
            exact = false;
            continue;
        };
        let mut set = sorted_lower(listed);
        set.dedup();
        for e in listed {
            if !have.contains(&e.to_lowercase()) {
                ghosts.push((i + 1, e.clone()));
            }
        }
        exact &= set == have;
    }
    if !ghosts.is_empty() {
        Carry::Ghost(ghosts)
    } else if exact {
        Carry::Kept(touched.iter().map(|i| i + 1).collect())
    } else {
        Carry::Clear
    }
}

/// One change of the record text by a commit (or by the staged changes). `old` is
/// the text before, `only_record` is true if the commit changes no other path, and
/// `author` is the e-mail of the author, if it is known.
fn ack_step(
    counted: &mut Vec<String>,
    old: Option<&str>,
    new: &str,
    only_record: bool,
    author: Option<&str>,
) {
    let ack_only = only_record
        && old.is_some_and(|o| {
            record::ack_line(o).is_some()
                && record::ack_line(new).is_some()
                && record::without_ack(o) == record::without_ack(new)
        });
    if !ack_only {
        // Another change of the record: no entry outlives the text it acknowledged.
        counted.clear();
        return;
    }
    let old_list = lower(record::ack_entries(old.unwrap_or_default()));
    let new_list = lower(record::ack_entries(new));
    counted.retain(|e| new_list.contains(e));
    let added: Vec<&String> = new_list.iter().filter(|e| !old_list.contains(e)).collect();
    if let [one] = added.as_slice()
        && author.is_none_or(|a| a.eq_ignore_ascii_case(one))
        && !counted.contains(one)
    {
        counted.push((*one).clone());
    }
}

/// One change of the record by a commit (or by the staged changes) that is no merge
/// and no deletion: rule W of D139 first, then the rule of 0.9.1 ([`ack_step`]). A
/// change that rule W keeps skips [`ack_step`], and a change that rule W refuses
/// for an e-mail of `carried` that did not count is in `bad`.
fn record_change(
    (counted, bad, held): (&mut Vec<String>, &mut Vec<BadCarry>, &mut Held),
    commit: &str,
    (old, new): (Option<&str>, &str),
    only_record: bool,
    author: Option<&str>,
) {
    // A later change of the record clears the earlier carries, as it clears the
    // entries.
    bad.clear();
    match carry_check(counted, old, new, only_record) {
        Carry::Kept(numbers) => {
            for n in numbers {
                held.retain(|(h, _)| *h != n);
                held.push((n, counted.clone()));
            }
        }
        Carry::Ghost(list) => {
            bad.extend(list.into_iter().map(|(n, email)| BadCarry {
                commit: commit.to_string(),
                n,
                email,
            }));
            ack_step(counted, old, new, only_record, author);
        }
        Carry::Clear => ack_step(counted, old, new, only_record, author),
    }
    prune(held, counted);
}

/// Takes from the carries each entry that no longer counts, and each carry that
/// holds no entry.
fn prune(held: &mut Held, counted: &[String]) {
    for (_, list) in held.iter_mut() {
        list.retain(|e| counted.contains(e));
    }
    held.retain(|(_, list)| !list.is_empty());
}

/// Walks the commits of `base_rev..HEAD` for the record at `record` (a path from
/// the repository root). With a `staged` `Git` the staged changes are one more
/// commit after the last, with the author that `git commit` would use.
pub fn ack_walk(git: &Git, base_rev: &str, record: &str) -> Result<AckWalk, String> {
    let mut out = AckWalk::default();
    let walk = match git.branch_walk(base_rev, "HEAD") {
        Ok(w) => w,
        Err(_) => {
            out.stop = Some(Fail::new(Reason::Shallow));
            return Ok(out);
        }
    };
    if let Some(f) = walk_stop(git, base_rev, &walk) {
        out.stop = Some(f);
        return Ok(out);
    }
    let base_text = git
        .read_at(&[(base_rev.to_string(), record.to_string())])?
        .into_iter()
        .next()
        .flatten();
    let mut counted: Vec<String> = base_text
        .map(|b| lower(record::ack_entries(&String::from_utf8_lossy(&b))))
        .unwrap_or_default();
    // The texts of the record, in one batch.
    let mut specs: Vec<(String, String)> = Vec::new();
    for c in walk.commits.iter().filter(|c| c.parents.len() <= 1) {
        if let Some((_, k)) = c.paths.iter().find(|(p, _)| p == record)
            && *k != PathChange::Deleted
        {
            specs.push((c.commit.clone(), record.to_string()));
            if *k == PathChange::Modified && c.parents.len() == 1 {
                specs.push((c.parents[0].clone(), record.to_string()));
            }
        }
    }
    let texts = match git.read_at(&specs) {
        Ok(t) if t.iter().all(Option::is_some) => t,
        _ => {
            out.stop = Some(Fail::new(Reason::Shallow));
            return Ok(out);
        }
    };
    let text_at: HashMap<(&str, &str), String> = specs
        .iter()
        .zip(&texts)
        .filter_map(|((c, p), t)| {
            t.as_ref().map(|t| {
                (
                    (c.as_str(), p.as_str()),
                    String::from_utf8_lossy(t).into_owned(),
                )
            })
        })
        .collect();
    for c in &walk.commits {
        let Some((_, kind)) = c.paths.iter().find(|(p, _)| p == record) else {
            // A commit that takes the archive file away and holds no record ends
            // the life too: the revert of `finish` with the record deleted (D80 item 2).
            if c.parents.len() <= 1 && ends_life(&c.paths, record) {
                out.mixed.clear();
            }
            continue;
        };
        if c.parents.len() > 1 {
            // A merge commit that carries the record itself (a new file, or a fix of
            // a conflict). The paths of a merge are the paths that differ from each
            // parent, so a path that the merge only takes from the base is not here.
            // The record with another path in one commit is SD932, as in any commit.
            if *kind == PathChange::Deleted {
                if ends_life(&c.paths, record) {
                    out.mixed.clear();
                }
            } else if let Some((p, _)) = c.paths.iter().find(|(p, _)| p != record) {
                out.mixed.push((c.commit.clone(), p.clone()));
            }
            counted.clear();
            out.bad_carry.clear();
            out.carried.clear();
            continue;
        }
        if *kind == PathChange::Deleted {
            // The commit of `finish` deletes the folder and adds the archive file
            // with the same bytes. Any other deletion ends the record, and its life.
            let moved = c
                .paths
                .iter()
                .any(|(p, k)| *k == PathChange::Added && crate::acceptance::is_archive_path(p));
            if !moved {
                counted.clear();
                out.bad_carry.clear();
                out.carried.clear();
            }
            if ends_life(&c.paths, record) {
                out.mixed.clear();
            }
            continue;
        }
        let other = c
            .paths
            .iter()
            .find(|(p, _)| p != record)
            .map(|(p, _)| p.clone());
        if let Some(p) = &other {
            out.mixed.push((c.commit.clone(), p.clone()));
        }
        let new = text_at.get(&(c.commit.as_str(), record));
        let old = (*kind == PathChange::Modified && c.parents.len() == 1)
            .then(|| text_at.get(&(c.parents[0].as_str(), record)))
            .flatten();
        record_change(
            (&mut counted, &mut out.bad_carry, &mut out.carried),
            &c.commit,
            (old.map(String::as_str), new.map_or("", String::as_str)),
            other.is_none(),
            Some(&c.author_email),
        );
    }
    // The staged changes (the hook `check --staged`) are one more commit, with the
    // rules of a commit of the walk: a deletion of the record is no edit, and the
    // commit of `finish` keeps the entries that count.
    if git.is_staged() {
        let paths = git.diff_paths("HEAD", false)?;
        if !paths.iter().any(|(p, _)| p == record) && ends_life(&paths, record) {
            out.mixed.clear();
        }
        if let Some((_, kind)) = paths.iter().find(|(p, _)| p == record) {
            if *kind == PathChange::Deleted {
                let moved = paths
                    .iter()
                    .any(|(p, k)| *k == PathChange::Added && crate::acceptance::is_archive_path(p));
                if !moved {
                    counted.clear();
                    out.bad_carry.clear();
                    out.carried.clear();
                }
                if ends_life(&paths, record) {
                    out.mixed.clear();
                }
            } else if let Some(new) = git.head_file(record)? {
                let other = paths
                    .iter()
                    .find(|(p, _)| p != record)
                    .map(|(p, _)| p.clone());
                if let Some(p) = &other {
                    out.mixed.push((String::new(), p.clone()));
                }
                let old = git
                    .read_at(&[("HEAD".to_string(), record.to_string())])?
                    .into_iter()
                    .next()
                    .flatten()
                    .map(|b| String::from_utf8_lossy(&b).into_owned());
                let author = git.author_email().ok();
                record_change(
                    (&mut counted, &mut out.bad_carry, &mut out.carried),
                    "",
                    (old.as_deref(), &String::from_utf8_lossy(&new)),
                    other.is_none(),
                    author.as_deref(),
                );
            }
        }
    }
    counted.sort();
    counted.dedup();
    out.counted = counted;
    Ok(out)
}

/// The status of each artifact of a tree, by path.
fn statuses(base: &Corpus) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for ch in change::collect(base) {
        for a in [&ch.intent, &ch.spec, &ch.plan].into_iter().flatten() {
            out.insert(base.docs[a.doc as usize].path.clone(), a.status.clone());
        }
    }
    out
}

/// The `Files` of each plan that the tree approves, by the path of the plan.
fn approved_files(tree: &Corpus) -> HashMap<String, Vec<String>> {
    change::collect(tree)
        .into_iter()
        .filter_map(|ch| {
            let a = ch.plan.as_ref().filter(|a| a.status == "approved")?;
            Some((tree.docs[a.doc as usize].path.clone(), ch.files(tree)))
        })
        .collect()
}

/// The kind of an artifact path: `<intent dir>/<slug>/intent.md`, `spec.md` or
/// `plan.md`.
fn kind_of(dirs: &[String], path: &str) -> Option<Kind> {
    dirs.iter().find_map(|d| {
        let rest = path.strip_prefix(d.as_str())?.strip_prefix('/')?;
        let (slug, file) = rest.split_once('/')?;
        if slug.is_empty() {
            return None;
        }
        match file {
            "intent.md" => Some(Kind::Intent),
            "spec.md" => Some(Kind::Spec),
            "plan.md" => Some(Kind::Plan),
            _ => None,
        }
    })
}

/// The `status` of the front matter of a document, if it has one.
pub(crate) fn status_of(text: &str) -> Option<String> {
    let (fm, _) = frontmatter::split(text)?;
    let parsed = frontmatter::parse(fm, 2).ok()?;
    match parsed.get("status") {
        Some((frontmatter::Value::Str(s), _)) => Some(s.clone()),
        _ => None,
    }
}

/// The value of the field `implements` of an intent text, or `None` if the
/// field is absent, empty or not a string.
pub fn implements_of(text: &str) -> Option<String> {
    let (fm, _) = frontmatter::split(text)?;
    let parsed = frontmatter::parse(fm, 2).ok()?;
    match parsed.get("implements") {
        Some((frontmatter::Value::Str(s), _)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

/// True if the 2 texts differ in one line only, and that line is the `status`
/// line of the front matter (condition 3 of D11).
pub(crate) fn only_status_differs(old: &str, new: &str) -> bool {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.split('\n').collect(), new.split('\n').collect());
    if a.len() != b.len() {
        return false;
    }
    let Some((fm, _)) = frontmatter::split(new) else {
        return false;
    };
    let Ok(parsed) = frontmatter::parse(fm, 2) else {
        return false;
    };
    let Some((_, line)) = parsed.get("status") else {
        return false;
    };
    let differ: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
    differ == [line as usize - 1] && a[differ[0]].trim_start().starts_with("status:")
}

/// The approval commit of `path` that sets the status it has now, in the commits
/// of `base..HEAD` of `git`, with the text that it approved. It is the newest commit that moves
/// the status into `approved`, and it counts only if it changes the `status` line
/// and nothing else (D11, condition 3). `finish` compares the delta with it (ADR
/// 0057). A commit that adds the file as `approved`, or moves it into `approved`
/// with more changes, is no approval commit, so the history gives nothing. A
/// commit of the base is not read, so after a squash merge, and for a file of an
/// older change with the same name, only the base tree is the reference.
/// The author of the commit is not read: SD910 reason 3 reports it in the pull
/// request. `None` also if git cannot give a text.
pub fn text_at_last_approval(git: &Git, base: &str, path: &str) -> Option<(String, String)> {
    let range = format!("{base}..{}", git.head_rev());
    let log = git.file_log(&range, path).ok()?;
    let specs: Vec<(String, String)> = log
        .iter()
        .flat_map(|(c, _)| {
            [
                (c.clone(), path.to_string()),
                (format!("{c}^"), path.to_string()),
            ]
        })
        .collect();
    let texts = git.read_at(&specs).ok()?;
    let text = |i: usize| {
        texts[i]
            .as_ref()
            .map(|t| String::from_utf8_lossy(t).into_owned())
    };
    for (i, (c, _)) in log.iter().enumerate() {
        // The commit deletes the file, or the status stays as it was.
        let Some(new) = text(2 * i).filter(|t| status_of(t).as_deref() == Some("approved")) else {
            continue;
        };
        let old = text(2 * i + 1);
        if old.as_deref().and_then(status_of).as_deref() == Some("approved") {
            continue;
        }
        return old
            .filter(|old| only_status_differs(old, &new))
            .map(|_| (c.clone(), new));
    }
    None
}

/// The patterns of `Files` of a plan text. The path of the plan decides its
/// type and its change.
fn plan_files(config: &Config, path: &str, text: &str) -> Vec<String> {
    let docs: Vec<(String, Arc<ParsedDoc>)> = vec![(path.to_string(), Arc::new(parse(text)))];
    let corpus = Corpus::build(config, vec![path.to_string()], docs);
    change::collect(&corpus)
        .into_iter()
        .find_map(|c| c.plan.is_some().then(|| c.files(&corpus)))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_only_change_has_one_line_that_is_the_status() {
        let old = "---\nstatus: draft\nclass: routine\n---\n# T\n";
        let new = "---\nstatus: accepted\nclass: routine\n---\n# T\n";
        assert!(only_status_differs(old, new));
        // The status and a text line.
        assert!(!only_status_differs(old, &format!("{new}x\n")));
        assert!(!only_status_differs(
            old,
            "---\nstatus: accepted\nclass: higher-risk\n---\n# T\n"
        ));
        // A line of the body that has the word `status:` is no status line.
        let old = "---\nstatus: draft\n---\n# T\n\nstatus: draft\n";
        let new = "---\nstatus: draft\n---\n# T\n\nstatus: accepted\n";
        assert!(!only_status_differs(old, new));
        assert!(!only_status_differs("a\n", "b\n"));
    }

    fn commit(id: &str, parents: &[&str]) -> BranchCommit {
        BranchCommit {
            commit: id.to_string(),
            parents: parents.iter().map(|p| p.to_string()).collect(),
            author_email: String::new(),
            paths: Vec::new(),
        }
    }

    #[test]
    fn the_first_parent_line_leaves_out_the_merged_branch() {
        // `a` and `b` are on the branch, `s1` and `s2` come with the merge `m`,
        // and `c` follows it. The first parent of `a` is the base, which the
        // walk does not list.
        let walk = BranchWalk {
            commits: vec![
                commit("a", &["base"]),
                commit("s1", &["base"]),
                commit("s2", &["s1"]),
                commit("b", &["a"]),
                commit("m", &["b", "s2"]),
                commit("c", &["m"]),
            ],
            merge_base: Some("base".to_string()),
            shallow: false,
        };
        let line: Vec<&str> = first_parent_line(&walk, "HEAD")
            .unwrap()
            .iter()
            .map(|c| c.commit.as_str())
            .collect();
        assert_eq!(line, ["a", "b", "m", "c"]);
        let empty = BranchWalk {
            commits: Vec::new(),
            merge_base: None,
            shallow: false,
        };
        assert!(first_parent_line(&empty, "HEAD").is_none());
        // The test merge of a code host: the base is its first parent, so the line
        // starts at its second parent.
        let test_merge = BranchWalk {
            commits: vec![commit("a", &["base"]), commit("t", &["base", "a"])],
            merge_base: Some("base".to_string()),
            shallow: false,
        };
        let line = first_parent_line(&test_merge, "a").unwrap();
        assert_eq!(line.len(), 1);
    }

    #[test]
    fn the_kind_of_an_artifact_path() {
        let dirs = vec!["docs/intent".to_string()];
        assert_eq!(kind_of(&dirs, "docs/intent/x/plan.md"), Some(Kind::Plan));
        assert_eq!(
            kind_of(&dirs, "docs/intent/x/intent.md"),
            Some(Kind::Intent)
        );
        assert_eq!(kind_of(&dirs, "docs/intent/x/y/plan.md"), None);
        assert_eq!(kind_of(&dirs, "docs/intent/x/notes.md"), None);
        assert_eq!(kind_of(&dirs, "docs/other/x/plan.md"), None);
        assert_eq!(kind_of(&dirs, "docs/intent/plan.md"), None);
    }

    #[test]
    fn the_implements_of_a_text() {
        assert_eq!(
            implements_of("---\nstatus: accepted\nimplements: adr/0001-store\n---\n# T\n")
                .as_deref(),
            Some("adr/0001-store")
        );
        assert_eq!(
            implements_of("---\nimplements: \"adr/0001-store#outcome\"\n---\n").as_deref(),
            Some("adr/0001-store#outcome")
        );
        for text in [
            "---\nstatus: accepted\n---\n# T\n",
            "---\nimplements:\n---\n",
            "---\nimplements: \"\"\n---\n",
            "---\nimplements: [a, b]\n---\n",
            "# T\n",
        ] {
            assert_eq!(implements_of(text), None, "{text:?}");
        }
    }

    #[test]
    fn the_status_of_a_text() {
        assert_eq!(
            status_of("---\nstatus: approved\n---\n# T\n").as_deref(),
            Some("approved")
        );
        assert_eq!(status_of("---\nclass: routine\n---\n"), None);
        assert_eq!(status_of("# T\n"), None);
    }

    #[test]
    fn reason_9_names_the_commit_or_the_working_tree_and_the_artifact() {
        let f = Fail::took_back(Some("0123456789abcdef"), "docs/a/plan.md", "draft");
        assert_eq!(
            f.sentence(),
            "reason 9: the commit 0123456789ab set `docs/a/plan.md` back to `draft` after its approval; approve it again with an approval commit before the work, or take the work out of the branch"
        );
        let f = Fail::took_back(None, "docs/a/plan.md", "draft");
        assert!(
            f.sentence()
                .starts_with("reason 9: the working tree set `docs/a/plan.md` back to `draft`")
        );
    }

    fn rec_text(ack: &str, extra: &str) -> String {
        format!("format = 2\nacknowledged-by = [{ack}]\n{extra}")
    }

    #[test]
    fn an_entry_counts_only_for_an_approval_commit_of_its_author() {
        let (a, b) = ("\"a@x.test\"", "\"b@x.test\"");
        let mut counted: Vec<String> = Vec::new();
        let old = rec_text("", "");
        // An approval commit of its author.
        ack_step(
            &mut counted,
            Some(&old),
            &rec_text(a, ""),
            true,
            Some("A@X.test"),
        );
        assert_eq!(counted, ["a@x.test"]);
        // A second approver keeps the first entry.
        ack_step(
            &mut counted,
            Some(&rec_text(a, "")),
            &rec_text(&format!("{a}, {b}"), ""),
            true,
            Some("b@x.test"),
        );
        assert_eq!(counted, ["a@x.test", "b@x.test"]);
        // An entry that is not the author does not count, and the others stay.
        let mut c2 = counted.clone();
        ack_step(
            &mut c2,
            Some(&rec_text(&format!("{a}, {b}"), "")),
            &rec_text(&format!("{a}, {b}, \"c@x.test\""), ""),
            true,
            Some("b@x.test"),
        );
        assert_eq!(c2, ["a@x.test", "b@x.test"]);
        // A removal keeps the entries that stay.
        let mut c3 = counted.clone();
        ack_step(
            &mut c3,
            Some(&rec_text(&format!("{a}, {b}"), "")),
            &rec_text(b, ""),
            true,
            Some("b@x.test"),
        );
        assert_eq!(c3, ["b@x.test"]);
        // Another change of the record clears each entry.
        let mut c4 = counted.clone();
        ack_step(
            &mut c4,
            Some(&rec_text(&format!("{a}, {b}"), "")),
            &rec_text(&format!("{a}, {b}"), "x = 1\n"),
            true,
            Some("a@x.test"),
        );
        assert!(c4.is_empty());
        // The commit changes another path too: no approval commit.
        let mut c5: Vec<String> = Vec::new();
        ack_step(
            &mut c5,
            Some(&old),
            &rec_text(a, ""),
            false,
            Some("a@x.test"),
        );
        assert!(c5.is_empty());
        // A new record (no old text) is no approval commit.
        ack_step(&mut c5, None, &rec_text(a, ""), true, Some("a@x.test"));
        assert!(c5.is_empty());
        // The staged changes with no known author: one added entry counts.
        ack_step(&mut c5, Some(&old), &rec_text(a, ""), true, None);
        assert_eq!(c5, ["a@x.test"]);
        // 2 entries added in one commit: none counts.
        let mut c6: Vec<String> = Vec::new();
        ack_step(
            &mut c6,
            Some(&old),
            &rec_text(&format!("{a}, {b}"), ""),
            true,
            Some("a@x.test"),
        );
        assert!(c6.is_empty());
    }

    // Rule W of D139. The text of a record with one deviation and the given
    // `acknowledged-by`, `result` and follow-up entries.
    fn w_text(ack: &str, result: &str, entries: &str) -> String {
        format!(
            "format = 2\nchange = \"c\"\nscope = []\npaths = []\ntree = \"t\"\nresult = \"{result}\"\nacknowledged-by = [{ack}]\n\n[[deviation]]\nid = \"d1\"\nkind = \"plan\"\ntext = \"Moved.\"\nverdict = \"accepted\"\n{entries}"
        )
    }

    fn w_entry(kind: &str, carried: Option<&str>, values: &str) -> String {
        let carried = carried.map_or(String::new(), |c| format!("carried = [{c}]\n"));
        format!(
            "\n[[follow-up]]\nkind = \"{kind}\"\nbrief = \"{values}\"\nsession = \"s\"\nagent = \"unknown\"\ntree = \"t\"\ncloses = []\n{carried}result = \"{values}\"\ntext = \"{values}\"\n"
        )
    }

    fn w_counted() -> Vec<String> {
        vec!["a@x.test".to_string()]
    }

    const W_A: &str = "\"a@x.test\"";

    #[test]
    fn rule_w_keeps_the_entries_for_a_new_or_a_filled_base_entry() {
        let old = w_text(W_A, "accepted", "");
        let pending = w_entry("base", Some(W_A), "pending");
        let done = w_entry("base", Some(W_A), "accepted");
        // A new entry that carries what counted. The compare ignores case and order.
        for listed in [W_A, "\"A@X.test\""] {
            let new = w_text(W_A, "accepted", &w_entry("base", Some(listed), "accepted"));
            assert_eq!(
                carry_check(&w_counted(), Some(&old), &new, true),
                Carry::Kept(vec![1])
            );
        }
        let two = vec!["a@x.test".to_string(), "b@x.test".to_string()];
        let both = "\"b@x.test\", \"a@x.test\"";
        let old2 = w_text("\"a@x.test\", \"b@x.test\"", "accepted", "");
        let new2 = w_text(
            "\"a@x.test\", \"b@x.test\"",
            "accepted",
            &w_entry("base", Some(both), "accepted"),
        );
        assert_eq!(
            carry_check(&two, Some(&old2), &new2, true),
            Carry::Kept(vec![1])
        );
        // The second commit fills the entry of the first.
        let before = w_text(W_A, "accepted", &pending);
        let after = w_text(W_A, "accepted", &done);
        assert_eq!(
            carry_check(&w_counted(), Some(&before), &after, true),
            Carry::Kept(vec![1])
        );
        // The new entry and the fill of the last entry in one commit: W5 allows it.
        let both_new = w_text(W_A, "accepted", &format!("{done}{pending}"));
        assert_eq!(
            carry_check(&w_counted(), Some(&before), &both_new, true),
            Carry::Kept(vec![1, 2])
        );
    }

    #[test]
    fn rule_w_clears_the_entries_when_a_condition_fails() {
        let old = w_text(W_A, "accepted", "");
        let done = w_entry("base", Some(W_A), "accepted");
        let new = w_text(W_A, "accepted", &done);
        let c = w_counted();
        // W1 and W2: another path, no old text, a text that does not read.
        assert_eq!(carry_check(&c, Some(&old), &new, false), Carry::Clear);
        assert_eq!(carry_check(&c, None, &new, true), Carry::Clear);
        assert_eq!(
            carry_check(&c, Some("not toml ["), &new, true),
            Carry::Clear
        );
        assert_eq!(
            carry_check(&c, Some(&old), "not toml [", true),
            Carry::Clear
        );
        // W3: the list changes, by an added entry or by a removed one.
        let added = w_text("\"a@x.test\", \"b@x.test\"", "accepted", &done);
        assert_eq!(carry_check(&c, Some(&old), &added, true), Carry::Clear);
        let removed = w_text("", "accepted", &done);
        assert_eq!(carry_check(&c, Some(&old), &removed, true), Carry::Clear);
        // W4: the top result, or a deviation, changes.
        let top = w_text(W_A, "rejected", &done);
        assert_eq!(carry_check(&c, Some(&old), &top, true), Carry::Clear);
        let verdict = new.replacen("verdict = \"accepted\"", "verdict = \"rejected\"", 1);
        assert_eq!(carry_check(&c, Some(&old), &verdict, true), Carry::Clear);
        // W5: a note entry, 2 new entries, a changed value that was not `pending`,
        // an entry that goes away, and a change that adds no entry.
        let note = w_text(W_A, "accepted", &w_entry("note", None, "accepted"));
        assert_eq!(carry_check(&c, Some(&old), &note, true), Carry::Clear);
        let two_new = w_text(W_A, "accepted", &format!("{done}{done}"));
        assert_eq!(carry_check(&c, Some(&old), &two_new, true), Carry::Clear);
        let changed = w_text(W_A, "accepted", &w_entry("base", Some(W_A), "edited"));
        assert_eq!(carry_check(&c, Some(&new), &changed, true), Carry::Clear);
        assert_eq!(carry_check(&c, Some(&new), &old, true), Carry::Clear);
        let comment = format!("{old}# a comment\n");
        assert_eq!(carry_check(&c, Some(&old), &comment, true), Carry::Clear);
        // W5: an entry before the last one changes, with a new base entry.
        let first = w_entry("base", Some(W_A), "accepted");
        let second = w_entry("base", Some(W_A), "pending");
        let two_before = w_text(W_A, "accepted", &format!("{first}{second}"));
        let edited_first = w_text(
            W_A,
            "accepted",
            &format!("{}{second}{done}", w_entry("base", Some(W_A), "edited")),
        );
        assert_eq!(
            carry_check(&c, Some(&two_before), &edited_first, true),
            Carry::Clear
        );
        // W5: the entry before is a note, and the fill of it is a note too.
        let note_pending = w_text(W_A, "accepted", &w_entry("note", None, "pending"));
        let note_filled = w_text(W_A, "accepted", &w_entry("note", None, "accepted"));
        assert_eq!(
            carry_check(&c, Some(&note_pending), &note_filled, true),
            Carry::Clear
        );
        // W5: a fill that also changes the `tree`, or the `carried`, of the entry.
        let pending = w_text(W_A, "accepted", &w_entry("base", Some(W_A), "pending"));
        let tree = new.replacen("tree = \"t\"\ncloses", "tree = \"u\"\ncloses", 1);
        assert_eq!(carry_check(&c, Some(&pending), &tree, true), Carry::Clear);
        let none = w_text(W_A, "accepted", &w_entry("base", Some(""), "accepted"));
        assert_eq!(carry_check(&c, Some(&pending), &none, true), Carry::Clear);
    }

    #[test]
    fn rule_w_compares_the_bytes_outside_the_follow_up_entries() {
        let c = w_counted();
        let old = w_text(W_A, "accepted", "");
        let done = w_entry("base", Some(W_A), "accepted");
        let kept = Carry::Kept(vec![1]);
        let new = w_text(W_A, "accepted", &done);
        assert_eq!(carry_check(&c, Some(&old), &new, true), kept);
        // A comment, a space or a blank line outside the entries: the parsed records
        // are equal, and the bytes are not.
        let comment = |t: &str| t.replacen("Moved.\"\n", "Moved.\"\n# or no limit\n", 1);
        let spaced =
            |t: &str| t.replacen("verdict = \"accepted\"\n", "verdict = \"accepted\" \n", 1);
        let blank = |t: &str| t.replacen("\n\n[[follow-up]]", "\n\n\n[[follow-up]]", 1);
        let layout = |t: &str| t.replacen("acknowledged-by = [", "acknowledged-by =  [", 1);
        for edit in [comment, spaced, blank, layout] {
            assert_ne!(edit(&new), new);
            assert_eq!(carry_check(&c, Some(&old), &edit(&new), true), Carry::Clear);
            // The same edit in both texts is no change. The blank line is the one
            // edit that the old text, with no entry, cannot hold.
            if edit(&old) != old {
                assert_eq!(carry_check(&c, Some(&edit(&old)), &edit(&new), true), kept);
            }
        }
        // The blank line that the command writes is a CRLF pair in a file with CRLF.
        let crlf = |t: &str| t.replace('\n', "\r\n");
        assert_eq!(carry_check(&c, Some(&crlf(&old)), &crlf(&new), true), kept);
        // A comment in the entry that the commit adds is free.
        let free = w_text(
            W_A,
            "accepted",
            &done.replacen("result = ", "# checked\nresult = ", 1),
        );
        assert_eq!(carry_check(&c, Some(&old), &free, true), kept);
        // A table after the first entry, or a header that the split cannot see.
        let table = format!("{new}\n[[finding]]\nacceptor = 1\n");
        assert_eq!(carry_check(&c, Some(&old), &table, true), Carry::Clear);
        let indented = w_text(
            W_A,
            "accepted",
            &done.replacen("[[follow-up]]", " [[follow-up]]", 1),
        );
        assert_eq!(carry_check(&c, Some(&old), &indented, true), Carry::Clear);
    }

    #[test]
    fn rule_w_reads_a_fill_and_an_entry_before_the_last_as_bytes() {
        let c = w_counted();
        let pending = w_entry("base", Some(W_A), "pending");
        let done = w_entry("base", Some(W_A), "accepted");
        let before = w_text(W_A, "accepted", &pending);
        let after = w_text(W_A, "accepted", &done);
        assert_eq!(
            carry_check(&c, Some(&before), &after, true),
            Carry::Kept(vec![1])
        );
        // A line added to the entry that the commit fills, a comment on the filled
        // line (free: the line is the fill), a value on several lines.
        let added = after.replacen("result = ", "# c\nresult = ", 1);
        assert_eq!(carry_check(&c, Some(&before), &added, true), Carry::Clear);
        let on_line = after.replacen("text = \"accepted\"", "text = \"accepted\" # c", 1);
        assert_eq!(
            carry_check(&c, Some(&before), &on_line, true),
            Carry::Kept(vec![1])
        );
        let multi = after.replacen("text = \"accepted\"", "text = \"\"\"\naccepted\"\"\"", 1);
        assert_eq!(carry_check(&c, Some(&before), &multi, true), Carry::Clear);
        // An entry before the last one differs by a comment only.
        let first = w_entry("base", Some(W_A), "accepted");
        let two = w_text(W_A, "accepted", &format!("{first}{pending}"));
        let commented = two.replacen("agent = ", "# c\nagent = ", 1);
        let three = w_text(W_A, "accepted", &format!("{first}{pending}{done}"));
        let three_c = three.replacen("agent = ", "# c\nagent = ", 1);
        assert_eq!(
            carry_check(&c, Some(&two), &three, true),
            Carry::Kept(vec![3])
        );
        assert_eq!(carry_check(&c, Some(&two), &three_c, true), Carry::Clear);
        assert_eq!(carry_check(&c, Some(&two), &commented, true), Carry::Clear);
    }

    #[test]
    fn rule_w_needs_the_list_of_the_walk_and_names_an_entry_that_did_not_count() {
        let old = w_text(W_A, "accepted", "");
        let c = w_counted();
        let listed =
            |carried: Option<&str>| w_text(W_A, "accepted", &w_entry("base", carried, "accepted"));
        // No key `carried`, or fewer entries than counted: the entries are cleared.
        assert_eq!(
            carry_check(&c, Some(&old), &listed(None), true),
            Carry::Clear
        );
        assert_eq!(
            carry_check(&c, Some(&old), &listed(Some("")), true),
            Carry::Clear
        );
        // An entry that counted, and one that did not.
        let ghost = "\"a@x.test\", \"g@x.test\"";
        assert_eq!(
            carry_check(&c, Some(&old), &listed(Some(ghost)), true),
            Carry::Ghost(vec![(1, "g@x.test".to_string())])
        );
        // A walk that counted nothing: each listed entry is a ghost.
        assert_eq!(
            carry_check(&[], Some(&old), &listed(Some(W_A)), true),
            Carry::Ghost(vec![(1, "a@x.test".to_string())])
        );
        // The list of the head is no list of the walk: more counted than listed.
        let two = vec!["a@x.test".to_string(), "b@x.test".to_string()];
        assert_eq!(
            carry_check(&two, Some(&old), &listed(Some(W_A)), true),
            Carry::Clear
        );
    }

    #[test]
    fn a_change_that_rule_w_keeps_skips_the_rule_of_0_9_1_and_a_ghost_is_named() {
        let old = w_text(W_A, "accepted", "");
        let ghost = w_text(
            W_A,
            "accepted",
            &w_entry("base", Some("\"g@x.test\""), "accepted"),
        );
        let kept = w_text(W_A, "accepted", &w_entry("base", Some(W_A), "accepted"));
        let (mut counted, mut bad, mut held) = (w_counted(), Vec::new(), Vec::new());
        record_change(
            (&mut counted, &mut bad, &mut held),
            "0123456789abcdef",
            (Some(&old), &kept),
            true,
            Some("agent@x.test"),
        );
        assert_eq!(counted, ["a@x.test"]);
        assert!(bad.is_empty());
        assert_eq!(held, [(1, vec!["a@x.test".to_string()])]);
        // The same change with an e-mail that did not count clears the entries.
        record_change(
            (&mut counted, &mut bad, &mut held),
            "0123456789abcdef",
            (Some(&old), &ghost),
            true,
            Some("agent@x.test"),
        );
        assert!(counted.is_empty());
        // The carry that the entries held is gone with the entries.
        assert!(held.is_empty());
        assert_eq!(
            bad,
            [BadCarry {
                commit: "0123456789abcdef".to_string(),
                n: 1,
                email: "g@x.test".to_string()
            }]
        );
        // A later change of the record takes the finding away.
        record_change(
            (&mut counted, &mut bad, &mut held),
            "fedcba9876543210",
            (Some(&ghost), &old),
            true,
            Some("agent@x.test"),
        );
        assert!(bad.is_empty());
    }

    #[test]
    fn each_reason_has_a_number_and_names_it() {
        let all = [
            Reason::NoBase,
            Reason::NoCommit,
            Reason::Author,
            Reason::MoreThanStatus,
            Reason::Shallow,
            Reason::Merge,
            Reason::Born,
            Reason::Scope,
            Reason::TookBack,
        ];
        for (i, r) in all.iter().enumerate() {
            assert_eq!(r.number() as usize, i + 1);
            assert!(
                r.sentence(Some("0123456789abcdef"), None)
                    .starts_with(&format!("reason {}:", i + 1))
            );
        }
    }

    // ---- The walk with a commit as the head of the `Git` ----

    const INTENT: &str = "docs/intent/dose/intent.md";
    const APPROVER: &str = "approver@example.test";

    fn intent_text(status: &str) -> String {
        format!("---\nstatus: {status}\nclass: routine\n---\n# Dose\n\n## Intent\n\nText.\n")
    }

    fn config() -> Config {
        Config::parse(&format!(
            "spec-dna = \"0.1.0\"\n[change]\npolicy = \"three-class\"\napproval = \"branch\"\napprovers = [\"{APPROVER}\"]\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n[layers.decisions]\ntypes = [\"decision\"]\ndir = \"adr\"\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"decisions\"]\nkeep = \"until-finished\"\n"
        ))
        .unwrap()
    }

    fn corpus_of(cfg: &Config, status: &str) -> Corpus {
        let docs = vec![(INTENT.to_string(), Arc::new(parse(&intent_text(status))))];
        Corpus::build(cfg, vec![INTENT.to_string()], docs)
    }

    fn run_git(dir: &std::path::Path, email: &str, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "commit.gpgsign=false", "-c", "user.name=Test"])
            .args(["-c", &format!("user.email={email}")])
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// The walk of a branch that reads a commit as the head of the `Git`, not
    /// `HEAD` and the working tree: the approval commit is the second commit of
    /// 3, and the working tree has an edit that no commit holds.
    #[test]
    fn the_walk_reads_the_commit_that_is_the_head_of_the_git() {
        let dir = std::env::temp_dir().join(format!("spec-dna-approval-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("docs/intent/dose")).unwrap();
        let w = |p: &str, t: &str| std::fs::write(dir.join(p), t).unwrap();
        let git = |email: &str, args: &[&str]| run_git(&dir, email, args);
        git("a@example.test", &["init", "-q", "-b", "main"]);
        w("tracked.txt", "one\n");
        w(INTENT, &intent_text("draft"));
        git("a@example.test", &["add", "-A"]);
        git("a@example.test", &["commit", "-q", "-m", "base"]);
        let base = git("a@example.test", &["rev-parse", "HEAD"]);
        git("a@example.test", &["checkout", "-q", "-b", "feature"]);
        // The approval commit changes the status line alone, by an approver.
        w(INTENT, &intent_text("accepted"));
        git(
            APPROVER,
            &["commit", "-q", "-a", "-m", "approve the intent"],
        );
        let approval = git("a@example.test", &["rev-parse", "HEAD"]);
        w("other.txt", "other\n");
        git("a@example.test", &["add", "-A"]);
        git("a@example.test", &["commit", "-q", "-m", "a later commit"]);
        let later = git("a@example.test", &["rev-parse", "HEAD"]);
        // An edit that no commit holds.
        w("tracked.txt", "two\n");
        let cfg = config();
        let base_corpus = corpus_of(&cfg, "draft");
        let head_corpus = corpus_of(&cfg, "accepted");
        let plain = Git::new(&dir);
        let at = plain.at_commit(&approval);
        let from_head = Branch::read(&cfg, &plain, &base, &base_corpus, &head_corpus);
        let from_commit = Branch::read(&cfg, &at, &base, &base_corpus, &head_corpus);
        // `HEAD` has 2 commits of the branch and the edit of the working tree.
        assert_eq!(from_head.commits, [approval.clone(), later.clone()]);
        assert!(from_head.touches.contains_key("tracked.txt"));
        // The commit has 1 commit of the branch, no later commit, and no edit.
        assert_eq!(from_commit.commits, std::slice::from_ref(&approval));
        assert_eq!(from_commit.position(&later), None);
        assert!(!from_commit.touches.contains_key("tracked.txt"));
        assert!(!from_commit.touches.contains_key("other.txt"));
        // The approval commit holds the status `accepted`.
        let a = match from_commit.intent_approval(INTENT) {
            Ok(Source::Branch(a)) => a,
            other => panic!("{other:?}"),
        };
        assert_eq!(a.commit, approval);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
