//! `spec-dna approve <slug> intent|spec|plan|acceptance` (owner review of 0.7.0,
//! item 2, and design 0.8.0, D3 item 10). It is a command for a person. It sets
//! the `status` line of one artifact of a change and commits that file alone, so
//! the commit is an approval commit of the branch rule (ADR 0012, D11): the file
//! is the same as in HEAD except the `status` line. With `acceptance`, it adds the
//! e-mail of its author to `acknowledged-by` of the acceptance record and commits
//! that file alone (`approve_acceptance`).
//!
//! A run that gives no approval says why and ends with a code that is not 0
//! (0.9.1): git writes to the screen of the person, a detached `HEAD` is
//! refused, and a commit that a hook changed is no success.
//!
//! The command makes no check of the person: an agent can run it too. The
//! hook `protect-approvals` of the harness denies a call of an agent, and the
//! code host stays the control (ADR 0018).

use crate::change::{self, Artifact, Change};
use crate::config::{Approval, Config};
use crate::json::Obj;
use crate::lifecycle;
use crate::model::Class;
use crate::repo::{self, Fatal, Repo, Snapshot};
use crate::{VERSION, frontmatter};

/// The artifacts that a person approves, with their approval value.
const ARTIFACTS: [(&str, &str); 3] = [
    ("intent", "accepted"),
    ("spec", "approved"),
    ("plan", "approved"),
];

/// The approval value of an artifact name, or `None` for another name.
fn approval_value(artifact: &str) -> Option<&'static str> {
    ARTIFACTS.iter().find(|a| a.0 == artifact).map(|a| a.1)
}

/// Runs `approve`. Exit codes: 0 the command made a commit, 1 a refusal or a
/// commit that gives no approval, 2 usage, 3 configuration, 4 git or file error,
/// 5 no folder or no file. Each other end says that no approval commit was made,
/// why, and what to do: a person must never read a failure as an approval.
pub fn run(
    repo: &Repo,
    slug: &str,
    artifact: &str,
    base: Option<&str>,
    json: bool,
) -> Result<u8, Fatal> {
    if artifact == "acceptance" {
        approve_acceptance(repo, slug, base, json)
    } else {
        approve_artifact(repo, slug, artifact, base, json)
    }
}

/// The start of the message when `HEAD` holds commits that the command did not
/// make alone: it cannot say that no approval commit exists.
const NOT_CONFIRMED: &str = "the approval is not confirmed";

/// The error of a run of `approve` with the words that no approval was made.
/// `main` calls it for each error of the command, also for one that comes before
/// [`run`], so no path leaves the words out.
pub fn no_commit(f: Fatal) -> Fatal {
    let say = |m: String| {
        if m.starts_with(NOT_CONFIRMED) {
            m
        } else {
            format!("no approval commit was made: {m}")
        }
    };
    match f {
        Fatal::Usage(m) => Fatal::Usage(say(m)),
        Fatal::Config(m) => Fatal::Config(say(m)),
        Fatal::Io(m) => Fatal::Io(say(m)),
        Fatal::NotFound(m) => Fatal::NotFound(say(m)),
        Fatal::Refused(m) => Fatal::Refused(say(m)),
    }
}

/// The checkout where the command runs, for a message.
fn checkout(repo: &Repo, branch: &str) -> String {
    format!("branch `{branch}`, {}", repo::shown(&repo.root))
}

/// Step 1 and the branch: the configuration, and the branch of `HEAD`. A commit
/// on a detached `HEAD` is on no branch, so the command refuses there.
fn open(repo: &Repo, slug: &str) -> Result<(Config, String), Fatal> {
    if !crate::finish::valid_slug(slug) {
        return Err(Fatal::Usage(format!(
            "`{slug}` is not the name of a change; give the folder name of the change, with no `/`"
        )));
    }
    let cfg = repo.load_config()?;
    if cfg.pin != VERSION {
        return Err(crate::pin_mismatch(&cfg));
    }
    if lifecycle::intent_dirs(&cfg).is_empty() {
        return Err(Fatal::Config(
            "spec-dna.toml has no layer of the type `intent`, so there is no change to approve; see `spec-dna layer add`".into(),
        ));
    }
    let Some(branch) = repo.git.current_branch() else {
        return Err(Fatal::Refused(format!(
            "HEAD is detached in {}, so a commit here is on no branch; switch to the branch of the change (`git switch <branch>`), or end the rebase first, then run the command again",
            repo::shown(&repo.root)
        )));
    };
    Ok((cfg, branch))
}

/// The message of an absent folder or file, with the checkout.
fn elsewhere(repo: &Repo, branch: &str, what: String) -> Fatal {
    Fatal::NotFound(format!(
        "{what}; this is the checkout of {}: run the command in the checkout of the branch that has the change",
        checkout(repo, branch)
    ))
}

/// The text in `HEAD` and in the working tree of a file whose index is the file
/// of `HEAD` and whose working tree differs. A run that a signal ended leaves
/// such a file: it wrote its edit, and git made no commit.
fn unstaged_edit(repo: &Repo, path: &str) -> Result<Option<(String, String)>, Fatal> {
    if !repo.git.index_is_head(path).map_err(Fatal::Io)? {
        return Ok(None);
    }
    let head = repo
        .git
        .read_at(&[("HEAD".to_string(), path.to_string())])
        .map_err(Fatal::Io)?
        .into_iter()
        .next()
        .flatten();
    let work = std::fs::read(repo.root.join(path)).ok();
    let (Some(head), Some(work)) = (head, work) else {
        return Ok(None);
    };
    if same_text(&head, &work) {
        return Ok(None);
    }
    Ok(String::from_utf8(head)
        .ok()
        .zip(String::from_utf8(work).ok()))
}

/// True if the 2 texts are the same, with CRLF and LF as one line end.
fn same_text(a: &[u8], b: &[u8]) -> bool {
    crate::record::to_lf(a) == crate::record::to_lf(b)
}

/// True if git would store the 2 texts as one file at the path: the line ends
/// and the clean filters of the path apply.
fn stored_as_one(repo: &Repo, path: &str, a: &str, b: &str) -> Result<bool, Fatal> {
    let id = |t: &str| repo.git.stored_id(path, t.as_bytes()).map_err(Fatal::Io);
    Ok(a == b || id(a)? == id(b)?)
}

/// Writes the file of `HEAD` back over the edit of an ended run, and says so.
/// The caller has passed each check that can refuse, so no edit of a person is
/// lost with no commit.
fn start_again(repo: &Repo, path: &str) -> Result<(), Fatal> {
    eprintln!(
        "note: `{path}` held the edit of an earlier `approve` that made no commit; the command starts again from the text of HEAD"
    );
    repo.git.restore_from_index(path).map_err(Fatal::Io)
}

/// Writes `new` to `path` and commits the file alone. A failure puts `old` back.
/// A commit that is not exactly this one file with this text gives no approval,
/// so the command does not report it as one. It returns the id of the commit.
fn commit_one(
    repo: &Repo,
    branch: &str,
    path: &str,
    new: &str,
    old: &str,
    message: &str,
) -> Result<String, Fatal> {
    let (before, _) = repo.git.head_and_parents().map_err(Fatal::Io)?;
    crate::mv::write_checked(repo, "approve", path, new)?;
    eprintln!(
        "spec-dna: committing `{path}`; if nothing more appears, a commit hook or the signing of git waits for input"
    );
    if let Err(status) = repo.git.commit_file(message, path) {
        let _ = crate::mv::write_checked(repo, "approve", path, old);
        let hooks = repo.git.hooks_dir().unwrap_or_else(|| ".git/hooks".into());
        let mut m = format!(
            "git commit failed ({status}). Read the output of git above; if there is none, a commit hook ended with no text: see the hooks in `{hooks}`"
        );
        if repo.git.signs_commits() {
            m.push_str(". git signs each commit here (`commit.gpgsign`), so a signing key that has no terminal fails: run the command in a terminal of your own, or set `GPG_TTY=$(tty)`");
        }
        return Err(Fatal::Io(m));
    }
    let (id, parents) = repo.git.head_and_parents().map_err(Fatal::Io)?;
    let short = id.get(..12).unwrap_or(&id);
    if id == before {
        // The hook took the commit away, and the index can keep the new text.
        // Step 3 proved that the index had the text of `HEAD` before the run, so
        // the reset loses no staged edit.
        let wrote = crate::mv::write_checked(repo, "approve", path, old).is_ok();
        let said = match (wrote, repo.git.reset_index_to_head(path)) {
            (true, Ok(())) => format!(
                "; spec-dna restored `{path}` in the index and in the working tree to the text of `HEAD`"
            ),
            (_, Err(e)) => {
                let first = e.lines().next().unwrap_or("");
                format!(
                    "; spec-dna could not restore `{path}` in the index ({first}): run `git restore --staged -- '{path}'`"
                )
            }
            (false, Ok(())) => format!(
                "; spec-dna restored `{path}` in the index, but could not write the old text to the working tree: run `git restore -- '{path}'`"
            ),
        };
        return Err(Fatal::Refused(format!(
            "git ended with success and made no commit ({}); see the hooks of this repository{said}",
            checkout(repo, branch)
        )));
    }
    if parents != [before.clone()] {
        return Err(Fatal::Refused(format!(
            "{NOT_CONFIRMED}: `HEAD` ({}) is not one commit on the old `HEAD`, so a commit hook made another commit; read the commits with `git log {}..HEAD`, see with `spec-dna check` whether the approval stands, and fix the hook",
            short,
            before.get(..12).unwrap_or(&before)
        )));
    }
    let committed = repo
        .git
        .read_at(&[("HEAD".to_string(), path.to_string())])
        .map_err(Fatal::Io)?
        .into_iter()
        .next()
        .flatten();
    let why = if repo.git.head_paths().map_err(Fatal::Io)? != [path] {
        Some("it changes more than that file")
    } else if committed.is_some_and(|b| same_text(&b, new.as_bytes()))
        || repo.git.id_in_head(path)
            == Some(
                repo.git
                    .stored_id(path, new.as_bytes())
                    .map_err(Fatal::Io)?,
            )
    {
        // A clean filter of the path can store other bytes than the command
        // wrote: the id that git gives for those bytes then matches.
        None
    } else {
        Some("its file is not the text that the command wrote")
    };
    if let Some(why) = why {
        return Err(Fatal::Refused(format!(
            "the commit {short} gives no approval: a commit hook changed it ({why}). Read it with `git show {short}`, undo it with `git reset --soft HEAD~1` and then `git restore --staged --worktree --source=HEAD -- {path}`, fix the hook, and run the command again"
        )));
    }
    Ok(id)
}

fn approve_artifact(
    repo: &Repo,
    slug: &str,
    artifact: &str,
    base: Option<&str>,
    json: bool,
) -> Result<u8, Fatal> {
    let Some(approved) = approval_value(artifact) else {
        return Err(Fatal::Usage(format!(
            "`{artifact}` is not an artifact; use intent, spec, plan or acceptance"
        )));
    };
    if base.is_some() {
        return Err(Fatal::Usage(
            "`--base` is an option of `approve <slug> acceptance`".into(),
        ));
    }
    let (cfg, branch) = open(repo, slug)?;
    let change = find_change(repo, &cfg, slug, &branch)?;
    let ty = match artifact {
        "intent" => change.intent.as_ref(),
        "spec" => change.spec.as_ref(),
        _ => change.plan.as_ref(),
    };
    let (path, mut status) = match ty {
        Some(a) => (a.path.clone(), a.status.clone()),
        None => {
            return Err(elsewhere(
                repo,
                &branch,
                format!(
                    "the change `{slug}` has no `{artifact}.md` in `{}`",
                    change.dir
                ),
            ));
        }
    };
    // The file is no link, and its path has no link, so no write leaves the
    // repository. The check comes before the first change.
    crate::mv::refuse_links(repo, "approve", [path.as_str()])?;
    // An ended run: the status line alone, from `draft` to the approval value.
    let mut ended = false;
    if let Some((head, work)) = unstaged_edit(repo, &path)?
        && frontmatter::set_field(&head, "status", "draft").as_deref() == Some(head.as_str())
        && let Some(written) = frontmatter::set_field(&head, "status", approved)
        && stored_as_one(repo, &path, &written, &work)?
    {
        ended = true;
        status = "draft".to_string();
    }
    // Step 3: the file is tracked and has the text of HEAD.
    let clean = ended || repo.git.is_clean_in_head(&path).map_err(Fatal::Io)?;
    if !clean {
        return Err(Fatal::Refused(format!(
            "commit the text of `{path}` first; an approval commit changes the `status` line alone"
        )));
    }
    let author = repo.git.author_email().map_err(Fatal::Io)?;
    // Step 4: the status.
    if status == approved {
        let mut m = format!(
            "`{path}` already has the status `{status}` ({}). Run `spec-dna next {slug}` for the next step",
            checkout(repo, &branch)
        );
        if cfg.change_approval == Approval::Branch {
            m.push_str(&format!(
                ". If `spec-dna check` reports SD910 for this file, no approval commit of an approver set the status: commit `status: draft` of the file alone (skip the commit hook for that commit only, and name the skip in its body), then run `spec-dna approve {slug} {artifact}` again"
            ));
        }
        return Err(Fatal::Refused(m));
    }
    if status != "draft" {
        return Err(Fatal::Refused(format!(
            "`{path}` has the status `{}`; only a `draft` artifact moves to `{approved}`",
            if status.is_empty() { "(none)" } else { &status }
        )));
    }
    // Step 5: the class.
    if artifact == "intent" && change.class_unset {
        return Err(Fatal::Refused(format!(
            "`{path}` has no valid `class` (routine or higher-risk); set the class in a commit of its own first"
        )));
    }
    // Step 6: the earlier artifact.
    check_earlier(&change, artifact)?;
    // Step 7: the author counts.
    if cfg.change_approval == Approval::Branch
        && !cfg
            .change_approvers
            .iter()
            .any(|a| a.eq_ignore_ascii_case(&author))
    {
        return Err(Fatal::Refused(format!(
            "`{author}` is not in `[change] approvers`, so the commit gives no approval; set `user.email` or `GIT_AUTHOR_EMAIL` to an approver"
        )));
    }
    // Step 8: the new text. Only the value of the `status` line changes.
    if ended {
        start_again(repo, &path)?;
    }
    let full = repo.root.join(&path);
    let old = std::fs::read_to_string(&full).map_err(|e| Fatal::Io(format!("{path}: {e}")))?;
    let new = frontmatter::set_field(&old, "status", approved).ok_or_else(|| {
        Fatal::Refused(format!(
            "`{path}` has no `status` line in its front matter that the command can edit"
        ))
    })?;
    // Step 9 and 10: the commit. A failure puts the old text back.
    let message = format!("docs: approve the {artifact} of {slug}");
    let commit = commit_one(repo, &branch, &path, &new, &old, &message)?;
    if json {
        println!(
            "{}",
            result_json(slug, artifact, &path, approved, &commit, &author)
        );
    } else {
        println!(
            "approved {path} in {} (author {author}) on branch `{branch}`",
            commit.get(..12).unwrap_or(&commit)
        );
    }
    Ok(0)
}

/// `approve <slug> acceptance` (design 0.8.0, D3 item 10): with
/// `[change] approval = "branch"`, adds the e-mail of the author to
/// `acknowledged-by` of the record and commits the record alone. An approver
/// acknowledges the text of the record at that commit. An entry counts only when
/// its approval commit changes nothing else and no later commit changes the record
/// (SD932, SD934). The walk of the commits finds the entries that no longer count: the
/// command removes them in a commit of its own first, so the approver acknowledges
/// the new text. With the author already counted, no commit is made.
fn approve_acceptance(
    repo: &Repo,
    slug: &str,
    base: Option<&str>,
    json: bool,
) -> Result<u8, Fatal> {
    let (cfg, branch) = open(repo, slug)?;
    // The mode is the stricter value of the head and the base tree (D70 item 6), the
    // value that SD934 reads: a branch cannot lower `approval` to skip the entry.
    let base_rev = lifecycle::merge_base_of(&repo.git, base, cfg.change_base.as_deref())
        .map_err(Fatal::Config)?;
    let nc = match base_rev.as_deref() {
        Some(r) => crate::acceptance::need_config(&cfg, &repo.git, r).map_err(Fatal::Io)?,
        None => crate::acceptance::need_config_of_head(&cfg),
    };
    if !nc.approval_branch(&cfg) {
        return Err(Fatal::Refused(
            "`approve <slug> acceptance` is a command of `[change] approval = \"branch\"`: with `base`, the merge of the pull request acknowledges the record".into(),
        ));
    }
    let change = find_change(repo, &cfg, slug, &branch)?;
    let path = format!("{}/{}", change.dir, crate::record::FILE_NAME);
    // The record is no link, and its path has no link, so the write stays in the
    // repository. The check comes before the first change.
    crate::mv::refuse_links(repo, "approve", [path.as_str()])?;
    let full = repo.root.join(&path);
    if !full.is_file() {
        return Err(elsewhere(
            repo,
            &branch,
            format!(
                "the change `{slug}` has no `{}` in `{}`",
                crate::record::FILE_NAME,
                change.dir
            ),
        ));
    }
    let author = repo.git.author_email().map_err(Fatal::Io)?;
    // An ended run: the list alone, with no entry but those of `HEAD` and the
    // address of the author. `ended` holds the text of `HEAD`.
    let mut ended: Option<String> = None;
    if let Some((head, work)) = unstaged_edit(repo, &path)? {
        let known = crate::record::ack_entries(&head);
        let list = crate::record::ack_entries(&work);
        if list
            .iter()
            .all(|e| known.contains(e) || e.eq_ignore_ascii_case(&author))
            && let Some(written) = crate::record::set_acknowledged_by(&head, &list)
            && stored_as_one(repo, &path, &written, &work)?
        {
            ended = Some(head);
        }
    }
    if ended.is_none() && !repo.git.is_clean_in_head(&path).map_err(Fatal::Io)? {
        return Err(Fatal::Refused(format!(
            "commit the text of `{path}` first; an approval commit changes the `acknowledged-by` line alone"
        )));
    }
    if !nc
        .approvers(&cfg)
        .iter()
        .any(|a| a.eq_ignore_ascii_case(&author))
    {
        return Err(Fatal::Refused(format!(
            "`{author}` is not in `[change] approvers`, so the commit gives no approval; set `user.email` or `GIT_AUTHOR_EMAIL` to an approver"
        )));
    }
    let mut old = match &ended {
        Some(head) => head.clone(),
        None => std::fs::read_to_string(&full).map_err(|e| Fatal::Io(format!("{path}: {e}")))?,
    };
    if let Err(e) = crate::record::Record::parse(&old) {
        return Err(Fatal::Refused(format!(
            "`{path}` is not a record that `approve` can read: {e}"
        )));
    }
    let listed = crate::record::ack_entries(&old);
    if base_rev.is_none() && listed.iter().any(|e| e.eq_ignore_ascii_case(&author)) {
        return Err(Fatal::Refused(format!(
            "`{author}` is in `acknowledged-by` of `{path}` ({}), and with no base the command cannot tell whether that entry counts; pass `--base <rev>` (the default branch), or run `git remote set-head origin <branch>`, or set `[change] base`",
            checkout(repo, &branch)
        )));
    }
    // The entries that count, from the walk of the commits. With no base, the
    // walk cannot run, and each entry stays as it is.
    let counted: Option<Vec<String>> = match base_rev {
        Some(b) => {
            let walk = crate::approval::ack_walk(&repo.git, &b, &path).map_err(Fatal::Io)?;
            // A walk that cannot run knows no entry that counts. The command makes no
            // commit then: the entry would not count, and SD932 would report it.
            if let Some(f) = &walk.stop {
                return Err(Fatal::Refused(format!(
                    "the walk of the commits cannot run, so the command cannot tell which entries of `{path}` count ({})",
                    f.sentence()
                )));
            }
            Some(walk.counted)
        }
        None => None,
    };
    let is_author = |e: &String| e.eq_ignore_ascii_case(&author);
    let stale: Vec<String> = match &counted {
        Some(c) => listed
            .iter()
            .filter(|e| !c.contains(&e.to_lowercase()))
            .cloned()
            .collect(),
        None => Vec::new(),
    };
    let author_counts = listed.iter().any(is_author) && !stale.iter().any(is_author);
    if author_counts && stale.is_empty() {
        return Err(Fatal::Refused(format!(
            "`{path}` is already acknowledged by `{author}` ({}), and that entry counts. Run `spec-dna next {slug}` for the next step",
            checkout(repo, &branch)
        )));
    }
    if ended.is_some() {
        start_again(repo, &path)?;
        // The working tree can have other line ends than the file of `HEAD`.
        old = std::fs::read_to_string(&full).map_err(|e| Fatal::Io(format!("{path}: {e}")))?;
    }
    let mut text = old.clone();
    let mut commit: Option<String> = None;
    let one_line = || {
        Fatal::Refused(format!(
            "`{path}` has no `acknowledged-by` list on one line that the command can edit; write the list on one line, and commit it"
        ))
    };
    // Step 1: remove each entry that no longer counts, in a commit of its own.
    // A failure of the next commit keeps this one.
    if !stale.is_empty() {
        let kept: Vec<String> = listed
            .iter()
            .filter(|e| !stale.contains(e))
            .cloned()
            .collect();
        let before = std::mem::take(&mut text);
        text = crate::record::set_acknowledged_by(&before, &kept).ok_or_else(one_line)?;
        commit = Some(commit_one(
            repo,
            &branch,
            &path,
            &text,
            &before,
            &format!("docs: clear the stale acknowledgements of the record of {slug}"),
        )?);
    }
    // Step 2: add the author, in the approval commit.
    if !author_counts {
        let mut list: Vec<String> = crate::record::ack_entries(&text);
        list.push(author.clone());
        let before = std::mem::take(&mut text);
        text = crate::record::set_acknowledged_by(&before, &list).ok_or_else(one_line)?;
        commit = Some(commit_one(
            repo,
            &branch,
            &path,
            &text,
            &before,
            &format!("docs: acknowledge the acceptance record of {slug}"),
        )?);
    }
    let commit = commit.expect("a commit was made");
    let short = commit.get(..12).unwrap_or(&commit);
    if json {
        println!(
            "{}",
            result_json(slug, "acceptance", &path, "acknowledged", &commit, &author)
        );
    } else if author_counts {
        println!(
            "removed the stale acknowledgements of {path} in {short}; `{author}` already counts, on branch `{branch}`"
        );
    } else {
        println!("acknowledged {path} in {short} (author {author}) on branch `{branch}`");
    }
    Ok(0)
}

/// The JSON of a result.
fn result_json(
    slug: &str,
    artifact: &str,
    path: &str,
    status: &str,
    commit: &str,
    author: &str,
) -> String {
    Obj::new()
        .str("slug", slug)
        .str("artifact", artifact)
        .str("path", path)
        .str("status", status)
        .str("commit", commit)
        .str("author", author)
        .end()
}

/// The change `slug` in the working tree.
fn find_change(repo: &Repo, cfg: &Config, slug: &str, branch: &str) -> Result<FoundChange, Fatal> {
    let snap = Snapshot::worktree(repo, &repo::root_paths(cfg), true)?;
    let mut loaded = repo::load(repo, cfg, &[&snap], true, false)?;
    let corpus = loaded.corpora.remove(0);
    let ch: Change = change::collect(&corpus)
        .into_iter()
        .find(|c| c.slug == slug)
        .ok_or_else(|| {
            elsewhere(
                repo,
                branch,
                format!("no folder `<intent folder>/{slug}` for the change `{slug}`"),
            )
        })?;
    let located = |a: &Option<Artifact>| {
        a.as_ref().map(|a| ArtifactPath {
            path: corpus.docs[a.doc as usize].path.clone(),
            status: a.status.clone(),
        })
    };
    Ok(FoundChange {
        dir: ch.dir.clone(),
        class: ch.class,
        class_unset: ch.class_unset,
        intent: located(&ch.intent),
        spec: located(&ch.spec),
        plan: located(&ch.plan),
    })
}

/// An artifact of a change with its path from the repository root.
struct ArtifactPath {
    path: String,
    status: String,
}

/// The data of a change that `approve` reads.
struct FoundChange {
    dir: String,
    class: Class,
    class_unset: bool,
    intent: Option<ArtifactPath>,
    spec: Option<ArtifactPath>,
    plan: Option<ArtifactPath>,
}

/// Step 6: the earlier artifact must have its approval value. A spec needs an
/// `accepted` intent. A plan needs an `approved` spec for a higher-risk change,
/// and an `accepted` intent for a routine change.
fn check_earlier(ch: &FoundChange, artifact: &str) -> Result<(), Fatal> {
    let need = |a: &Option<ArtifactPath>, name: &str, value: &str| -> Result<(), Fatal> {
        match a {
            None => Err(Fatal::Refused(format!(
                "the change has no {name}; the {artifact} needs an {value} {name} first"
            ))),
            Some(a) if a.status != value => Err(Fatal::Refused(format!(
                "approve the {name} first: `{}` has the status `{}`, and the {artifact} needs `{value}`",
                a.path,
                if a.status.is_empty() {
                    "(none)"
                } else {
                    &a.status
                }
            ))),
            Some(_) => Ok(()),
        }
    };
    match artifact {
        "spec" => need(&ch.intent, "intent", "accepted"),
        "plan" if ch.class == Class::HigherRisk => need(&ch.spec, "spec", "approved"),
        "plan" => need(&ch.intent, "intent", "accepted"),
        _ => Ok(()),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::path::Path;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "commit.gpgsign=false"])
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
    }

    /// A repository with 1 commit, and a folder outside it. The file `docs/a.md`
    /// of the repository is a link to `<outside>/victim.txt`, which holds
    /// `kept` if `existing` is true.
    fn linked(name: &str, existing: bool) -> (Repo, std::path::PathBuf, std::path::PathBuf) {
        let base =
            std::env::temp_dir().join(format!("spec-dna-approve-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("repo");
        let outside = base.join("outside");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let victim = outside.join("victim.txt");
        if existing {
            std::fs::write(&victim, "kept\n").unwrap();
        }
        git(&root, &["init", "-q", "-b", "main"]);
        std::os::unix::fs::symlink(&victim, root.join("docs/a.md")).unwrap();
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-q", "-m", "base"]);
        (Repo::discover(&root).unwrap(), outside, base)
    }

    /// The write of the new text, and the 2 writes of the old text, are the 3
    /// sites of `commit_one`. A link at the path stops the first, so the 2 others
    /// never run, and nothing outside the repository changes.
    #[test]
    fn commit_one_writes_nothing_through_a_link() {
        for existing in [true, false] {
            let (repo, outside, base) = linked(&format!("one-{existing}"), existing);
            let victim = outside.join("victim.txt");
            let before = std::fs::metadata(&victim).and_then(|m| m.modified()).ok();
            let head = repo.git.head_and_parents().unwrap().0;
            let err = commit_one(&repo, "main", "docs/a.md", "new\n", "old\n", "docs: x")
                .expect_err("a link is a refusal");
            assert!(
                matches!(&err, Fatal::Refused(m) if m.contains("the symbolic link `docs/a.md`")),
                "{}",
                err.message()
            );
            assert_eq!(repo.git.head_and_parents().unwrap().0, head, "no commit");
            if existing {
                assert_eq!(std::fs::read_to_string(&victim).unwrap(), "kept\n");
                assert_eq!(
                    std::fs::metadata(&victim).and_then(|m| m.modified()).ok(),
                    before,
                    "the file outside was not written"
                );
            } else {
                assert!(
                    !victim.exists(),
                    "the link that points to nothing made a file"
                );
            }
            let _ = std::fs::remove_dir_all(&base);
        }
    }
}
