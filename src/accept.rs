//! `spec-dna accept <slug>` and `spec-dna accept <slug> --brief` (design 0.8.0,
//! D3 item 5). The first form writes the skeleton of the acceptance record in
//! the folder of the change, or adds one acceptor to the record that is there.
//! The second form writes no file: it prints the brief, one text that is a
//! function of the committed state of the repository.
//!
//! Both forms refuse (exit code 1) while an edit that `HEAD` does not have is in
//! the index or in the working tree. The edit can be in the folder of the change,
//! except `acceptance.toml`, or in `spec-dna.toml`. They also refuse while a code
//! path that `scope` matches has such an edit, or is untracked (a deleted file is
//! an edit).
//! The brief and its compare then read the same committed files, and the brief
//! is a function of the committed state. `finish` and `check` read the same
//! files, so they find no stale record for a file that `accept` ignored. The
//! command works in each profile: a project that never runs it sees no change.
//!
//! The command does no check of the person: an agent or a person can run it,
//! and a person can write the same file by hand (ADR 0006).

use crate::change::{self, Change};
use crate::config::Config;
use crate::evidence::{self, Evidence, Proof};
use crate::json::Obj;
use crate::lifecycle::{self, Diff};
use crate::model::{Corpus, Res};
use crate::record::{self, ProofCases, ProofEntry, Record};
use crate::repo::{self, Fatal, Repo, Snapshot};
use crate::tree;
use crate::{VERSION, report};
use std::collections::HashSet;

/// The options of `accept`.
pub struct Opts<'a> {
    /// `--brief`: print the brief, and write no file.
    pub brief: bool,
    /// `--follow-up`: the follow-up of a note (D73).
    pub follow_up: bool,
    /// `--role`, once or more than once. Empty: the roles of `[owners]` that
    /// match a role path, or `acceptor` when none matches (D72 item 4).
    pub roles: &'a [String],
    /// `--session`. `None` or empty: `unknown`.
    pub session: Option<&'a str>,
    /// `--base`.
    pub base: Option<&'a str>,
    pub json: bool,
    pub use_cache: bool,
}

/// The items that the spec and the plan declare for the acceptor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Declared {
    /// The pins of the invariants of the spec, as `<doc-id>#<key>@<hash>` (D6).
    /// With no `[change] invariants`, the list is empty.
    pub invariants: Vec<String>,
    /// The deviations of the plan: id, kind and text (D7). The text has each run
    /// of white space as one space.
    pub deviations: Vec<(String, String, String)>,
}

/// The items of `Invariants` and `Deviations` that the files of a change declare
/// (design 0.8.0, D6 and D7). The function reads only the text of the spec and
/// the plan and the key `[change] invariants`, with no git data and no other
/// document. It applies no rule of the pin. Only
/// [`crate::acceptance::declared_for`] calls it. That function applies the
/// rule, so `accept`, the brief, the compare of the brief of SD928, the answers
/// (SD938) and `finish` read the same items. An item that is not valid gives no
/// entry: SD936 and SD939 report it.
pub fn declared(cfg: &Config, ch: &Change, corpus: &Corpus) -> Declared {
    Declared {
        invariants: if cfg.change_invariants {
            ch.invariants(corpus).iter().map(|p| p.text()).collect()
        } else {
            Vec::new()
        },
        deviations: ch
            .deviations(corpus)
            .into_iter()
            .map(|d| (d.id, d.kind, d.text))
            .collect(),
    }
}

/// The roles of the entry: the roles that `--role` names, sorted with no
/// duplicate, else each role of `[owners]` that matches a role path of the change
/// (`matched`, D72 item 4 and D70 item 7), else `acceptor`.
fn entry_roles(given: &[String], matched: Vec<String>) -> Vec<String> {
    let mut roles: Vec<String> = if given.is_empty() {
        matched
    } else {
        given.to_vec()
    };
    roles.sort();
    roles.dedup();
    if roles.is_empty() {
        roles.push(record::DEFAULT_ROLE.to_string());
    }
    roles
}

/// The text of the 3 files of a change, as a tree holds them.
pub struct Texts<'a> {
    pub intent: &'a str,
    pub spec: Option<&'a str>,
    pub plan: &'a str,
}

/// The computed fields of a record that the brief names: `scope`, `paths` and
/// `tree` (D3 item 4).
pub struct Composed<'a> {
    pub scope: &'a [String],
    pub paths: &'a [String],
    pub tree: &'a str,
}

/// The brief of a change for a role (D3 item 5): one function of the 3 files, of
/// the computed fields and of what the files declare. `accept --brief` and the
/// compare of SD928 (item 8) both call it, so the text of an entry and the
/// recomputed text are the same function.
///
/// `format` is the number of the format of the brief: `record::BRIEF_FORMAT` for
/// a record of format 2, and `record::BRIEF_FORMAT_1` for an entry of a record
/// of format 1. `entry_roles` are the roles of the entry, sorted.
#[allow(clippy::too_many_arguments)]
pub fn brief_text(
    cfg: &Config,
    slug: &str,
    format: u32,
    entry_roles: &[String],
    texts: &Texts,
    fields: &Composed,
    decl: &Declared,
) -> String {
    let invariants: Vec<String> = decl.invariants.clone();
    let deviations: Vec<String> = decl
        .deviations
        .iter()
        .map(|(id, kind, text)| format!("{id} ({kind}): {text}"))
        .collect();
    let roles = crate::acceptance::matched_roles(cfg, fields.paths);
    record::brief(&record::Brief {
        slug,
        format,
        entry_roles,
        intent: texts.intent,
        spec: texts.spec,
        plan: texts.plan,
        scope: fields.scope,
        paths: fields.paths,
        tree: fields.tree,
        invariants: &invariants,
        deviations: &deviations,
        roles: &roles,
        max_bytes: cfg.max_record_bytes,
    })
}

/// The scope of a change: the patterns of the plan and the globs of
/// `[change] shared-paths`. [`Change::scope_patterns`] gives the patterns: the
/// items of `Files` and the `Files:` of the tasks, as SD913 reads them, without
/// a word or a bare name. The scope is sorted, with no duplicate, so the order
/// of the plan does not change the record. The scope is a function of the plan
/// text alone: no file on the disk changes it. A `shared-paths` glob always
/// stays.
pub fn scope_of(cfg: &Config, ch: &Change, corpus: &Corpus) -> Vec<String> {
    let mut scope = ch.scope_patterns(corpus);
    scope.extend(cfg.shared_paths.iter().cloned());
    scope.sort();
    scope.dedup();
    scope
}

/// Runs `accept`. Exit codes: 0 written or printed, 1 a refusal, 2 usage, 3
/// pin or configuration, 4 git or file error, 5 no folder for the slug.
pub fn run(repo: &Repo, slug: &str, o: &Opts) -> Result<u8, Fatal> {
    if !crate::finish::valid_slug(slug) {
        return Err(Fatal::Usage(format!(
            "`{slug}` is not the name of a change; give the folder name of the change, with no `/`"
        )));
    }
    if let Some(role) = o.roles.iter().find(|r| !record::valid_role(r)) {
        return Err(Fatal::Usage(format!(
            "`--role {role}` is not a role name; use lowercase letters, digits and `-`, start with a letter, and write at most 40 characters"
        )));
    }
    let cfg = repo.load_config()?;
    if cfg.pin != VERSION {
        return Err(crate::pin_mismatch(&cfg));
    }
    let intent_dirs = lifecycle::intent_dirs(&cfg);
    if intent_dirs.is_empty() {
        return Err(Fatal::Config(
            "spec-dna.toml has no layer of the type `intent`, so there is no change to accept; see `spec-dna layer add`".into(),
        ));
    }
    let folder = intent_dirs
        .iter()
        .map(|d| format!("{d}/{slug}"))
        .find(|f| repo.root.join(f).is_dir())
        .ok_or_else(|| {
            Fatal::NotFound(format!(
                "no folder `<intent folder>/{slug}` for the change `{slug}`"
            ))
        })?;
    let dirty = refuse_uncommitted(repo, &folder)?;

    // The trees: the working tree, and the lifecycle base if git names it.
    let base_rev = lifecycle::merge_base_of(&repo.git, o.base, cfg.change_base.as_deref())
        .map_err(Fatal::Config)?;
    let head_snap = Snapshot::worktree(repo, &repo::root_paths(&cfg), true)?;
    let base_snap = base_rev
        .as_deref()
        .map(|r| Snapshot::at(repo, r))
        .transpose()?;
    let mut snaps: Vec<&Snapshot> = vec![&head_snap];
    snaps.extend(base_snap.as_ref());
    let mut loaded = repo::load(repo, &cfg, &snaps, o.use_cache, false)?;
    let base = base_snap.is_some().then(|| loaded.corpora.remove(1));
    let mut head = loaded.corpora.remove(0);
    let changes = change::collect(&head);
    let ch = changes.iter().find(|c| c.dir == folder).ok_or_else(|| {
        Fatal::NotFound(format!(
            "the folder `{folder}` has no `intent.md`, `spec.md` or `plan.md`"
        ))
    })?;
    let (Some(plan), Some(intent)) = (&ch.plan, &ch.intent) else {
        let missing = if ch.plan.is_none() {
            "plan.md"
        } else {
            "intent.md"
        };
        return Err(Fatal::Refused(format!(
            "the change `{slug}` has no `{missing}`; `accept` needs the intent and the plan of the change"
        )));
    };
    let path_of = |a: &change::Artifact| head.docs[a.doc as usize].path.clone();
    let (intent_path, plan_path) = (path_of(intent), path_of(plan));
    let spec_path = ch.spec.as_ref().map(path_of);

    // The acceptor edits neither the plan nor the spec, so an item that is not
    // valid is a refusal before any write and before the brief (D88).
    // The codes follow the configuration of the need, as `finish` and `next` read
    // them: a branch cannot turn a code off with its own `spec-dna.toml`.
    let need = match base_rev.as_deref() {
        Some(r) => crate::acceptance::need_config(&cfg, &repo.git, r).map_err(Fatal::Io)?,
        None => crate::acceptance::need_config_of_head(&cfg),
    };
    let sections =
        crate::acceptance::sections_of(need.gate(), &repo.git, base_rev.as_deref(), ch, &head)
            .map_err(Fatal::Io)?;
    if let Some(d) = crate::acceptance::section_stop(need.gate(), &sections) {
        return Err(Fatal::Refused(format!(
            "`{}` has an item that is not valid ({} at line {}: {}); the acceptor does not edit the plan or the spec: the builder fixes the item and commits, then run accept again",
            d.path,
            d.code.code(),
            d.line,
            d.message
        )));
    }

    // The scope, the paths and the tree (D3 item 4).
    let scope = scope_of(&cfg, ch, &head);
    let is_code = |p: &str| tree::is_code_path(&cfg, p, &intent_dirs);
    refuse_dirty_code(&dirty, &scope, &is_code)?;
    let diff = base_rev
        .as_deref()
        .map(|r| Diff::read(&repo.git, r, false))
        .transpose()
        .map_err(Fatal::Io)?;
    let mut changed: Vec<String> = diff
        .as_ref()
        .map(|d| d.files.iter().map(|f| f.0.clone()).collect())
        .unwrap_or_default();
    // The paths of the diff, for step 3 of `paths`. `changed` can hold the paths
    // since the plan after step 2.
    let in_diff = changed.clone();
    let mut since_plan: Option<Vec<String>> = None;
    let mut paths = record::select_paths(&scope, &changed, &is_code);
    if paths.is_empty() {
        // The code merged before this pull request: take the code paths that
        // changed since the commit that added the plan. The diff starts at the
        // first parent of that commit, so a squash commit that holds the plan
        // and the code gives its code (Q8). A root commit has no parent: the
        // diff then starts at the empty tree. With the plan in the base, the
        // commit comes from the base (change `finish-merged-work`, rule 1).
        if let Some(added) = repo
            .git
            .plan_anchor(base_rev.as_deref(), &plan_path)
            .map_err(Fatal::Io)?
        {
            let from = crate::acceptance::before_anchor(&repo.git, &added).map_err(Fatal::Io)?;
            let since = Diff::read(&repo.git, &from, false).map_err(Fatal::Io)?;
            changed = since.files.iter().map(|f| f.0.clone()).collect();
            paths = record::select_paths(&scope, &changed, &is_code);
            since_plan = Some(changed.clone());
        }
    }
    // Steps 3 and 4 of `paths`: with no code path, the document paths of the
    // diff, then the document paths since the plan. A document that `finish`
    // writes stays out, so the record is not stale after `finish`.
    let mut documents = false;
    if paths.is_empty() {
        let written = finish_written(ch, &head);
        let is_doc =
            |p: &str| tree::is_document_path(&cfg, p, &intent_dirs) && !written.contains(p);
        paths = record::select_paths(&scope, &in_diff, &is_doc);
        if paths.is_empty()
            && let Some(since) = &since_plan
        {
            paths = record::select_paths(&scope, since, &is_doc);
        }
        documents = !paths.is_empty();
    }
    if documents {
        let is_doc = |p: &str| tree::is_document_path(&cfg, p, &intent_dirs);
        refuse_dirty(&dirty, &scope, &is_doc, "document")?;
    }
    // A follow-up checks the same rule after it knows its kind: a base follow-up
    // reads the diff of the branch, and a note follow-up reads `changed`.
    if !o.follow_up {
        refuse_uncovered(ch, &head, &scope, &changed, &is_code)?;
    }
    if o.follow_up {
        let plan_scope = crate::acceptance::PlanScope::of(ch, &head);
        let ctx = FollowCtx {
            diff: diff.as_ref(),
            plan: &plan_scope,
            known_stale: None,
            known_edited: None,
            repo,
            cfg: &cfg,
            slug,
            folder: &folder,
            base_rev: base_rev.as_deref(),
            scope: &scope,
            changed: &changed,
            is_code: &is_code,
        };
        return run_follow_up(&ctx, o);
    }
    let entries = tree::entries_for(&repo.git, &paths).map_err(Fatal::Io)?;
    let tree_hash = record::tree_hash(&entries, &paths);
    // The record and the brief hold no entry of `paths` in `scope` (ADR 0054).
    let stored = record::stored_scope(&scope, &paths);
    let decl = crate::acceptance::declared_for(&cfg, &repo.git, base_rev.as_deref(), ch, &head)
        .map_err(Fatal::Io)?;
    // The roles of `[owners]` read the role paths of the change, in the union of the
    // head table and the base table (D70 items 6 and 7).
    let matched = if o.roles.is_empty() {
        let nc = match base_rev.as_deref() {
            Some(r) => crate::acceptance::need_config(&cfg, &repo.git, r).map_err(Fatal::Io)?,
            None => crate::acceptance::need_config_of_head(&cfg),
        };
        let none = Diff::default();
        let diff_ref = diff.as_ref().unwrap_or(&none);
        let other_scopes: Vec<Vec<String>> = changes
            .iter()
            .filter(|c| c.dir != folder && diff_ref.under(&c.dir).next().is_some())
            .map(|c| scope_of(&cfg, c, &head))
            .collect();
        crate::acceptance::change_roles(
            &nc,
            &crate::acceptance::RoleInput {
                cfg: &cfg,
                git: &repo.git,
                diff: diff_ref,
                scope: &scope,
                other_scopes: &other_scopes,
                plan_path: &plan_path,
                base_rev: base_rev.as_deref(),
            },
        )
        .map_err(Fatal::Io)?
    } else {
        Vec::new()
    };
    let roles = entry_roles(o.roles, matched);

    // The proof states: the reports bind to the tags as `finish` binds them. The
    // brief reads them too, to count the proof entries in its warning (ADR 0056,
    // amendment of 2026-12-27). A failure of the reports gives `--brief` no proof
    // entry to count, and `accept` the same error as before.
    let proofs = match proof_states(
        repo,
        &cfg,
        &mut head,
        ch,
        base.as_ref(),
        diff.as_ref(),
        &changes,
    ) {
        Ok(p) => p,
        Err(_) if o.brief => Vec::new(),
        Err(e) => return Err(e),
    };

    if o.brief {
        let read = |p: &str| -> Result<String, Fatal> {
            let got = repo
                .git
                .read_at(&[("HEAD".to_string(), p.to_string())])
                .map_err(Fatal::Io)?;
            match got.into_iter().next().flatten() {
                Some(b) => Ok(String::from_utf8_lossy(&b).into_owned()),
                None => Err(Fatal::Refused(format!(
                    "`{p}` is not in `HEAD`; commit the work, then accept"
                ))),
            }
        };
        let intent_text = read(&intent_path)?;
        let spec_text = spec_path.as_deref().map(read).transpose()?;
        let plan_text = read(&plan_path)?;
        let text = brief_text(
            &cfg,
            slug,
            record::BRIEF_FORMAT,
            &roles,
            &Texts {
                intent: &intent_text,
                spec: spec_text.as_deref(),
                plan: &plan_text,
            },
            &Composed {
                scope: &stored,
                paths: &paths,
                tree: &tree_hash,
            },
            &decl,
        );
        // The skeleton that `accept` would write for the first entry.
        let skeleton = record::skeleton(&record::Skeleton {
            slug,
            scope: &stored,
            paths: &paths,
            tree: &tree_hash,
            roles: &roles,
            session: &record::session_value(o.session),
            proofs: &proofs,
            invariants: &decl.invariants,
            deviations: &decl.deviations,
        });
        let warning = room_warning(
            (skeleton.len(), cfg.max_record_bytes),
            record::text_parts(&skeleton),
            (paths.len(), decl.invariants.len(), decl.deviations.len()),
        );
        if let Some(w) = &warning {
            eprintln!("{w}");
        }
        if o.json {
            let obj = Obj::new()
                .str("slug", slug)
                .strs("roles", &roles)
                .str("brief", &record::brief_hash(&text).unwrap_or_default())
                .str("text", &text);
            let obj = match &warning {
                Some(w) => obj.str("warning", w),
                None => obj,
            };
            println!("{}", obj.end());
        } else {
            print!("{text}");
        }
        return Ok(0);
    }

    let record_path = format!("{folder}/{}", record::FILE_NAME);
    let full = repo.root.join(&record_path);
    let session = record::session_value(o.session);
    // A link is no record, and `accept` never reads through it: the check
    // looks at the path itself, and the read has a size limit.
    let existing = match crate::git::read_limited(&full, crate::acceptance::READ_LIMIT) {
        crate::git::Limited::Absent => None,
        crate::git::Limited::Bytes(b) => Some(String::from_utf8_lossy(&b).into_owned()),
        other => {
            return Err(Fatal::Refused(crate::acceptance::unreadable_message(
                &record_path,
                &other,
            )));
        }
    };
    let (text, number, created) = if let Some(old) = existing {
        let r = Record::parse(&old).map_err(|e| {
            Fatal::Refused(format!(
                "`{record_path}` is not a record that `accept` can read: {e}; fix it, or delete it and accept again"
            ))
        })?;
        if r.change != slug {
            return Err(Fatal::Refused(format!(
                "`{record_path}` is the record of the change `{}`, not of `{slug}`; delete it and accept again",
                r.change
            )));
        }
        // A new entry has the roles of format 2, so it cannot join a record of the
        // pre-release (D72 item 3).
        if r.format != record::FORMAT {
            return Err(Fatal::Refused(format!(
                "`{record_path}` has `format = {}`, and `accept` writes `format = {}`; {}",
                r.format,
                record::FORMAT,
                record::FORMAT_1_MESSAGE
            )));
        }
        // The function that SD929, `next` and `finish` use decides first, so
        // no 2 places use 2 rules. The compare of `paths` stays: `paths` also
        // differs when a path left the diff.
        let plan = crate::acceptance::PlanScope::of(ch, &head);
        let why = crate::acceptance::stale_reasons(
            &cfg,
            &repo.git,
            &r,
            diff.as_ref(),
            &plan,
            base_rev.as_deref(),
        )
        .map_err(Fatal::Io)?;
        // Rule 5 of the change `finish-merged-work`: a new entry binds the exact
        // tree. A record that only the relief of merged work keeps fresh is
        // good for `finish`, and gets no new entry.
        if why.is_empty() {
            let listed = tree::entries_for(&repo.git, &r.paths).map_err(Fatal::Io)?;
            if !tree::matches(r.last_tree(), &record::tree_hash(&listed, &r.paths)) {
                return Err(Fatal::Refused(format!(
                    "`{record_path}` is fresh for `finish`: the base only added lines to a path that it lists. Its `tree` is not the tree of the repository now, so a new entry needs a new record: delete the record and accept again"
                )));
            }
        }
        // A record of 0.9.3 holds the entries of `paths` in `scope`: the brief of a
        // new acceptor would not be the brief that SD928 makes from it.
        if !why.is_empty() || r.paths != paths || r.scope != stored {
            let why = if why.is_empty() {
                "its `scope`, `paths` or `tree` differ from the repository now".to_string()
            } else {
                why.join("; ")
            };
            return Err(Fatal::Refused(format!(
                "the code that `{record_path}` lists changed since the record: {why}; delete the record and accept again"
            )));
        }
        if !tree::matches(r.last_tree(), &tree_hash) {
            return Err(Fatal::Refused(format!(
                "the code that `{record_path}` lists changed since the record: its `tree` differs from the repository now; delete the record and accept again"
            )));
        }
        let n = r.acceptors.len() + 1;
        let text = record::add_acceptor(&old, &roles, &session);
        // The reader of a record refuses a text over the limit, so the size check
        // comes before the check of the new entry.
        if text.len() > cfg.max_record_bytes {
            return Err(Fatal::Refused(oversize_message(
                &record_path,
                (text.len(), cfg.max_record_bytes),
                record::text_parts(&text),
                (paths.len(), decl.invariants.len(), decl.deviations.len()),
            )));
        }
        // The new text must read, and the new entry must be the last acceptor,
        // with the printed number as its position. The entries before it stay.
        // A text that `add_acceptor` cannot place (a line of a multi-line value
        // that looks like a table header) is a refusal.
        let placed = Record::parse(&text).is_ok_and(|t| {
            t.acceptors.len() == n
                && t.acceptors[..n - 1] == r.acceptors[..]
                && t.acceptors[n - 1].roles == roles
                && t.acceptors[n - 1].session == session
        });
        if !placed {
            return Err(Fatal::Refused(format!(
                "`accept` cannot add an `[[acceptor]]` entry to `{record_path}` as entry {n}; add the entry by hand after the last `[[acceptor]]` table, or delete the record and accept again"
            )));
        }
        // A note for each requirement whose proof differs from the record (SD944).
        // It stops nothing, and it comes before the write.
        if drift_on(&cfg) {
            for (_, m) in proof_drift(&r, &proofs, &record_path) {
                eprintln!("note: {m}");
            }
        }
        (text, n, false)
    } else {
        let text = record::skeleton(&record::Skeleton {
            slug,
            scope: &stored,
            paths: &paths,
            tree: &tree_hash,
            roles: &roles,
            session: &session,
            proofs: &proofs,
            invariants: &decl.invariants,
            deviations: &decl.deviations,
        });
        (text, 1, true)
    };
    // A record over the size limit is never valid, and the acceptor must not
    // shorten `paths`, the invariants or the deviations. Refuse before any write.
    if text.len() > cfg.max_record_bytes {
        return Err(Fatal::Refused(oversize_message(
            &record_path,
            (text.len(), cfg.max_record_bytes),
            record::text_parts(&text),
            (paths.len(), decl.invariants.len(), decl.deviations.len()),
        )));
    }
    crate::mv::write_checked(repo, "accept", &record_path, &text)?;
    if o.json {
        println!(
            "{}",
            Obj::new()
                .str("slug", slug)
                .str("path", &record_path)
                .num("acceptor", number)
                .strs("roles", &roles)
                .str("session", &session)
                .bool("created", created)
                .end()
        );
    } else {
        println!("wrote {record_path}");
        println!("acceptor: {number}");
        println!(
            "next: copy the hash of the last line of your brief into `brief` of your entry, replace each `pending` value, then commit the record alone"
        );
    }
    Ok(0)
}

/// What `accept --follow-up` reads from the run of `accept`.
pub struct FollowCtx<'a> {
    pub repo: &'a Repo,
    pub cfg: &'a Config,
    pub slug: &'a str,
    pub folder: &'a str,
    pub base_rev: Option<&'a str>,
    pub scope: &'a [String],
    pub changed: &'a [String],
    pub is_code: &'a dyn Fn(&str) -> bool,
    /// The diff of the working tree against the lifecycle base, and the plan of the
    /// change: B2 reads them, as SD929 does (D137).
    pub diff: Option<&'a Diff>,
    pub plan: &'a crate::acceptance::PlanScope,
    /// What `next` and `status` have read already for the same record item: a
    /// record with its reasons of SD929, and the list of [`refused_paths`]. The
    /// check [`follow_up_check`] reuses the reasons only for an equal record, and
    /// the list as it is. `accept` has none of them and reads again.
    pub known_stale: Option<(&'a Record, &'a [String])>,
    pub known_edited: Option<&'a [String]>,
}

/// The refusal of a follow-up that names a full run.
fn full_run(slug: &str, why: String) -> Fatal {
    Fatal::Refused(format!(
        "{why}; a follow-up cannot check this: delete the record, commit, and accept again with a full run (`spec-dna accept {slug} --brief`)"
    ))
}

/// Reads the record for a follow-up: its text, the record, and its path. It
/// refuses a record that does not read, that is not a record of this change, or
/// that says `rejected`.
fn follow_up_record(c: &FollowCtx) -> Result<(String, Record, String), Fatal> {
    let record_path = format!("{}/{}", c.folder, record::FILE_NAME);
    let text = match crate::git::read_limited(
        &c.repo.root.join(&record_path),
        crate::acceptance::READ_LIMIT,
    ) {
        crate::git::Limited::Bytes(b) => String::from_utf8_lossy(&b).into_owned(),
        crate::git::Limited::Absent => {
            // The file does not exist, so there is nothing to delete (D80 item 5).
            return Err(Fatal::Refused(format!(
                "the change `{slug}` has no record; run `spec-dna accept {slug} --brief` for a full run",
                slug = c.slug
            )));
        }
        other => {
            return Err(Fatal::Refused(crate::acceptance::unreadable_message(
                &record_path,
                &other,
            )));
        }
    };
    let rec = Record::parse(&text)
        .map_err(|e| full_run(c.slug, format!("`{record_path}` does not read ({e})")))?;
    if rec.change != c.slug || rec.format != record::FORMAT {
        return Err(full_run(
            c.slug,
            format!(
                "`{record_path}` is not a record of format {} for `{}`",
                record::FORMAT,
                c.slug
            ),
        ));
    }
    if rec.result == "rejected" {
        return Err(full_run(c.slug, format!("`{record_path}` says `rejected`")));
    }
    Ok((text, rec, record_path))
}

/// What a follow-up needs once the checks pass.
struct Prepared<'a> {
    chain: crate::acceptance::Chain<'a>,
    /// The number of finished follow-ups.
    m: usize,
    /// The numbers of the open notes.
    open: Vec<usize>,
    last_tree: String,
    fix: crate::acceptance::Fix,
}

/// What a base follow-up needs once the checks pass (D137).
struct PreparedBase<'a> {
    chain: crate::acceptance::Chain<'a>,
    /// The number of finished follow-ups.
    m: usize,
    /// The tree of the last link, and the last link itself: a commit of the branch.
    last_tree: String,
    from: crate::acceptance::Source,
    fix: crate::acceptance::Fix,
    /// The tie of the paths of the fix to the commands of the plan (D140).
    tie: change::Tie,
}

/// The kind of a follow-up, with what it needs once the checks pass.
enum Picked<'a> {
    Note(Prepared<'a>),
    Base(PreparedBase<'a>),
}

/// The checks that both forms of `accept --follow-up` make. It selects the kind
/// (D137): a base follow-up when the conditions B1 to B7 are true, else a note
/// follow-up with the rules of 0.9.1. Each refusal names a full run.
fn prepare_follow_up<'a>(
    c: &FollowCtx<'a>,
    rec: &'a Record,
    record_path: &str,
    brief: bool,
) -> Result<Picked<'a>, Fatal> {
    use crate::acceptance::{lone_base_reason, lone_no_commit_reason, stale_reasons};
    let Some(base_rev) = c.base_rev else {
        return Err(Fatal::Refused(
            "no lifecycle base is known, so the fix cannot be compared with the record; give `--base`".into(),
        ));
    };
    // B2: the one reason of SD929 is a cause of the base. The function that SD929
    // uses decides, so no 2 places use 2 rules.
    // An entry that the agent has not finished (its `brief` is `pending`) holds the
    // tree now, so B2 reads the record without it.
    let mut finished = rec.clone();
    if finished
        .follow_ups
        .last()
        .is_some_and(|u| u.brief == record::PENDING)
    {
        finished.follow_ups.pop();
    }
    let why = match c.known_stale {
        Some((known, why)) if *known == finished => why.to_vec(),
        _ => stale_reasons(
            c.cfg,
            &c.repo.git,
            &finished,
            c.diff,
            c.plan,
            Some(base_rev),
        )
        .map_err(Fatal::Io)?,
    };
    if lone_base_reason(&why) {
        return prepare_base_follow_up(c, rec, record_path, brief, base_rev).map(Picked::Base);
    }
    if lone_no_commit_reason(&why) {
        return Err(full_run(c.slug, crate::acceptance::no_commit_why(&why[0])));
    }
    // A record that only the relief of merged work keeps fresh needs no follow-up.
    if why.is_empty() {
        let listed = tree::entries_for(&c.repo.git, &rec.paths).map_err(Fatal::Io)?;
        if !tree::matches(
            finished.last_tree(),
            &record::tree_hash(&listed, &rec.paths),
        ) {
            return Err(Fatal::Refused(format!(
                "`{record_path}` is fresh for `finish`: the base only added lines to a path that it lists, so it needs no follow-up"
            )));
        }
    }
    let both = why
        .iter()
        .find_map(|w| crate::acceptance::both_changed_cause(w));
    prepare_note_follow_up(c, rec, record_path, brief, both).map(Picked::Note)
}

/// The number of finished follow-ups. A follow-up that the agent has not finished
/// (its `brief` is `pending`) is not a link. The brief ignores it; a new entry
/// needs it finished.
fn finished_follow_ups(rec: &Record, record_path: &str, brief: bool) -> Result<usize, Fatal> {
    let unfinished = rec
        .follow_ups
        .last()
        .is_some_and(|u| u.brief == record::PENDING);
    if unfinished && !brief {
        return Err(Fatal::Refused(format!(
            "`{record_path}` has a follow-up with the value `pending`; fill it in and commit it, or delete the entry"
        )));
    }
    Ok(rec.follow_ups.len() - usize::from(unfinished))
}

/// The checks of a base follow-up: the conditions B3 to B7 of D137, after B2 (the
/// cause) holds. Each refusal names a full run.
fn prepare_base_follow_up<'a>(
    c: &FollowCtx<'a>,
    rec: &'a Record,
    record_path: &str,
    brief: bool,
    base_rev: &'a str,
) -> Result<PreparedBase<'a>, Fatal> {
    use crate::acceptance::{Chain, Pos, Source};
    let full = |why: String| full_run(c.slug, why);
    let m = finished_follow_ups(rec, record_path, brief)?;
    // B6 (D141): at most 3 base follow-ups in the chain.
    let bases = rec.follow_ups[..m].iter().filter(|u| u.is_base()).count();
    if bases >= record::MAX_BASE_FOLLOW_UPS {
        return Err(full(format!(
            "`{record_path}` has {bases} base follow-ups, and a chain has at most {}",
            record::MAX_BASE_FOLLOW_UPS
        )));
    }
    // B7: a code path in scope that `paths` does not list. A base follow-up reads
    // the diff of the branch, as SD929 does, and not the paths since the plan: a
    // later base commit to another path of `scope` is no refusal.
    let in_diff: Vec<String> = c
        .diff
        .map(|d| d.files.iter().map(|f| f.0.clone()).collect())
        .unwrap_or_default();
    for p in record::select_paths(c.scope, &in_diff, c.is_code) {
        if !rec.paths.contains(&p) {
            return Err(full(format!(
                "the diff of the change has the code path `{p}`, which `scope` matches and `paths` does not list"
            )));
        }
    }
    // B7, the same rule for a bare name in `Files`: it reads the same diff.
    refuse_uncovered_in(&c.plan.files, c.scope, &in_diff, c.is_code)?;
    let chain = Chain::load(c.cfg, &c.repo.git, base_rev, c.folder, rec).map_err(Fatal::Refused)?;
    let positions = chain.follow_positions();
    let (last_pos, last_tree) = if m == 0 {
        (chain.record_pos(), rec.tree.clone())
    } else {
        (positions[m - 1], rec.follow_ups[m - 1].tree.clone())
    };
    // B3: the last link is a commit of the branch.
    match last_pos {
        Pos::Base => {
            return Err(full(
                "the last link of the chain is a commit of the base, and a base follow-up needs a commit of the branch"
                    .into(),
            ));
        }
        Pos::Head => {
            return Err(Fatal::Refused(format!(
                "the last link of the chain is not committed; commit `{record_path}`, then run the follow-up"
            )));
        }
        Pos::Commit(_) => {}
    }
    let from = chain.source(last_pos);
    let fix = chain.fix(&from, &Source::Head).map_err(Fatal::Io)?;
    if fix.paths.is_empty() {
        return Err(full(
            "the diff of the fix is empty: no code path of `paths` changed since the last link"
                .into(),
        ));
    }
    // B5.
    if let Some(p) = fix.binary.first() {
        return Err(full(format!(
            "the diff of the fix has the binary file `{p}`, and the budget measures text"
        )));
    }
    // B4: rule C2 of D138.
    if let Some(p) = chain
        .not_a_base_path(&from, &Source::Head, &fix.paths)
        .map_err(Fatal::Io)?
    {
        return Err(full(format!(
            "`{p}` has another entry than the base at the last link or in the tree now, so the fix is no diff of the base"
        )));
    }
    // B6 (D141): one budget for the notes and the base together.
    let len = chain.chain_diff_len(&Source::Head).map_err(Fatal::Io)?;
    if len > record::MAX_CHAIN_DIFF {
        return Err(full(format!(
            "the diff of the chain has {len} bytes, more than {} bytes for the whole chain",
            record::MAX_CHAIN_DIFF
        )));
    }
    let tie = chain.tie(&Source::Head, &fix.paths).map_err(Fatal::Io)?;
    Ok(PreparedBase {
        chain,
        m,
        last_tree,
        from,
        fix,
        tie,
    })
}

/// The checks of a note follow-up (design 0.8.0, D73 item 2), as in 0.9.1.
/// `both` names the paths that the base and the branch both changed: it is the
/// reason of the 2 refusals that such a path causes.
fn prepare_note_follow_up<'a>(
    c: &FollowCtx<'a>,
    rec: &'a Record,
    record_path: &str,
    brief: bool,
    both: Option<String>,
) -> Result<Prepared<'a>, Fatal> {
    use crate::acceptance::{Chain, Source};
    let full = |why: String| full_run(c.slug, why);
    let Some(base_rev) = c.base_rev else {
        return Err(Fatal::Refused(
            "no lifecycle base is known, so the fix cannot be compared with the record; give `--base`".into(),
        ));
    };
    // A follow-up that the agent has not finished (its `brief` is `pending`) is not
    // a link. The brief ignores it; a new entry needs it finished.
    let unfinished = rec
        .follow_ups
        .last()
        .is_some_and(|u| u.brief == record::PENDING);
    let m = rec.follow_ups.len() - usize::from(unfinished);
    if unfinished && !brief {
        return Err(Fatal::Refused(format!(
            "`{record_path}` has a follow-up with the value `pending`; fill it in and commit it, or delete the entry"
        )));
    }
    let open = rec.open_notes(m);
    if open.is_empty() {
        return Err(full(
            both.unwrap_or_else(|| format!("`{record_path}` has no open note")),
        ));
    }
    // A new code path in scope: a follow-up binds the same `paths` as the record.
    for p in record::select_paths(c.scope, c.changed, c.is_code) {
        if !rec.paths.contains(&p) {
            return Err(full(format!(
                "the diff of the change has the code path `{p}`, which `scope` matches and `paths` does not list"
            )));
        }
    }
    let chain = Chain::load(c.cfg, &c.repo.git, base_rev, c.folder, rec).map_err(Fatal::Refused)?;
    let positions = chain.follow_positions();
    let (last_pos, last_tree) = if m == 0 {
        (chain.record_pos(), rec.tree.clone())
    } else {
        (positions[m - 1], rec.follow_ups[m - 1].tree.clone())
    };
    let from = chain.source(last_pos);
    if from == Source::Head {
        return Err(Fatal::Refused(format!(
            "the last link of the chain is not committed; commit `{record_path}`, then run the follow-up"
        )));
    }
    let fix = chain.fix(&from, &Source::Head).map_err(Fatal::Io)?;
    if fix.paths.is_empty() {
        return Err(full(
            "the diff of the fix is empty: no code path of `paths` changed since the last link"
                .into(),
        ));
    }
    let open_paths: Vec<&str> = open
        .iter()
        .map(|n| rec.findings[n - 1].path.as_str())
        .collect();
    if !fix.paths.iter().any(|p| open_paths.contains(&p.as_str())) {
        return Err(full(both.unwrap_or_else(|| {
            "the diff of the fix changes no path of an open note".into()
        })));
    }
    if let Some(p) = fix.binary.first() {
        return Err(full(format!(
            "the diff of the fix has the binary file `{p}`, and the budget measures text"
        )));
    }
    let len = chain.chain_diff_len(&Source::Head).map_err(Fatal::Io)?;
    if len > record::MAX_CHAIN_DIFF {
        return Err(full(format!(
            "the diff of the chain has {len} bytes, more than {} bytes for the whole chain",
            record::MAX_CHAIN_DIFF
        )));
    }
    Ok(Prepared {
        chain,
        m,
        open,
        last_tree,
        fix,
    })
}

/// What [`follow_up_check`] finds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FollowCheck {
    /// `accept --follow-up` gives a note follow-up and does not refuse.
    Callable,
    /// `accept --follow-up` gives a base follow-up and does not refuse (D137). The
    /// tie names the commands of its proof (D140).
    Base(change::Tie),
    /// An edit that `HEAD` does not have: the agent commits the work first. The
    /// paths are those of [`refused_paths`].
    Uncommitted(Vec<String>),
    /// The command refuses, and names a full run. The text is its message.
    Refused(String),
}

/// True if `accept <slug> --follow-up --brief` would not refuse, with the reason
/// when it does (design 0.8.0, D73 item 10). `next` names the follow-up only when
/// the command does not refuse, and else a full run. It makes the checks of the
/// command: the dirty tree and the chain.
pub fn follow_up_check(c: &FollowCtx) -> Result<FollowCheck, Fatal> {
    let edited = match c.known_edited {
        Some(known) => known.to_vec(),
        None => refused_paths(c.repo, c.folder, c.scope, c.is_code)?,
    };
    if !edited.is_empty() {
        return Ok(FollowCheck::Uncommitted(edited));
    }
    let (_, rec, record_path) = match follow_up_record(c) {
        Ok(r) => r,
        Err(Fatal::Refused(m)) => return Ok(FollowCheck::Refused(m)),
        Err(e) => return Err(e),
    };
    match prepare_follow_up(c, &rec, &record_path, true) {
        Ok(Picked::Note(_)) => Ok(FollowCheck::Callable),
        Ok(Picked::Base(b)) => Ok(FollowCheck::Base(b.tie)),
        Err(Fatal::Refused(m)) => Ok(FollowCheck::Refused(m)),
        Err(e) => Err(e),
    }
}

/// The e-mails that a new base entry lists in `carried`: the entries of
/// `acknowledged-by` that the walk of the head counts (D139). It is the list of the
/// walk, so a written value gains nothing: rule W computes the list again. With
/// `approval = "base"`, with no base, and when the walk cannot run (a shallow
/// clone), no entry is carried and the list is empty.
fn carried_now(c: &FollowCtx, rec: &Record) -> Vec<String> {
    let Some(base) = c.base_rev else {
        return Vec::new();
    };
    let branch = crate::acceptance::need_config(c.cfg, &c.repo.git, base)
        .is_ok_and(|nc| nc.approval_branch(c.cfg));
    if !branch {
        return Vec::new();
    }
    let path = format!("{}/{}", c.folder, record::FILE_NAME);
    let Ok(walk) = crate::approval::ack_walk(&c.repo.git, base, &path) else {
        return Vec::new();
    };
    if walk.stop.is_some() {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    for e in &rec.acknowledged_by {
        let low = e.to_lowercase();
        if walk.counted.contains(&low) && !out.iter().any(|o| o.to_lowercase() == low) {
            out.push(e.clone());
        }
    }
    out
}

/// `accept <slug> --follow-up [--brief]` (design 0.8.0, D73). The brief form prints
/// the follow-up brief, and the other form adds a `[[follow-up]]` entry to the
/// record. Both refuse (exit code 1), with a message that names a full run, when
/// the fix is not a fix that a follow-up can check. The kind of the follow-up is
/// `base` when the conditions of D137 are true, else `note`.
fn run_follow_up(c: &FollowCtx, o: &Opts) -> Result<u8, Fatal> {
    use crate::acceptance::Source;
    let (text, rec, record_path) = follow_up_record(c)?;
    let picked = prepare_follow_up(c, &rec, &record_path, o.brief)?;
    if matches!(picked, Picked::Note(_)) {
        refuse_uncovered_in(&c.plan.files, c.scope, c.changed, c.is_code)?;
    }
    // The brief, the number of the finished follow-ups, the kind, and `carried` of a
    // base entry.
    let (brief, m, kind, carried) = match &picked {
        Picked::Note(p) => (
            p.chain
                .brief(p.m, &p.last_tree, &Source::Head, &p.fix)
                .map_err(Fatal::Io)?,
            p.m,
            record::KIND_NOTE,
            None,
        ),
        Picked::Base(p) => (
            p.chain
                .base_brief((&p.from, &p.last_tree), &Source::Head, &p.fix, true)
                .map_err(Fatal::Io)?,
            p.m,
            record::KIND_BASE,
            // The brief never shows `carried`, so the brief form runs no walk.
            Some(if o.brief {
                Vec::new()
            } else {
                carried_now(c, &rec)
            }),
        ),
    };
    if o.brief {
        if o.json {
            println!(
                "{}",
                Obj::new()
                    .str("slug", c.slug)
                    .str(
                        "brief",
                        &record::follow_up_brief_hash(&brief).unwrap_or_default()
                    )
                    .str("text", &brief)
                    .str("kind", kind)
                    .end()
            );
        } else {
            print!("{brief}");
        }
        return Ok(0);
    }
    let session = record::session_value(o.session);
    let new = match &picked {
        Picked::Note(p) => record::add_follow_up(&text, &session, &p.fix.to_tree, &p.open),
        Picked::Base(p) => record::add_base_follow_up(
            &text,
            &session,
            &p.fix.to_tree,
            carried.as_deref().unwrap_or_default(),
        ),
    };
    if new.len() > c.cfg.max_record_bytes {
        return Err(Fatal::Refused(format!(
            "the record `{record_path}` would have {} bytes, and a record has at most {} bytes{}",
            new.len(),
            c.cfg.max_record_bytes,
            raise_note(c.cfg.max_record_bytes)
        )));
    }
    crate::mv::write_checked(c.repo, "accept", &record_path, &new)?;
    if o.json {
        let mut json = Obj::new()
            .str("slug", c.slug)
            .str("path", &record_path)
            .num("follow_up", m + 1)
            .str("session", &session)
            .str("kind", kind);
        if let Some(list) = &carried {
            json = json.strs("carried", list);
        }
        println!("{}", json.end());
    } else {
        println!("wrote {record_path}");
        println!("follow-up: {}", m + 1);
        if carried.is_some() {
            println!(
                "next: copy the hash of the last line of the follow-up brief into `brief` of the entry, write `result` and `text`, change no other key, then commit the record alone"
            );
        } else {
            println!(
                "next: copy the hash of the last line of the follow-up brief into `brief` of the entry, keep in `closes` each note that the diff fixes, write `result` and `text`, then commit the record alone"
            );
        }
    }
    Ok(0)
}

/// The end of a refusal over `limit`: the key that can raise it, while `limit`
/// is under the ceiling (ADR 0054). Else an empty text.
fn raise_note(limit: usize) -> String {
    if limit < record::MAX_BYTES {
        format!(
            "; `[change] max-record-bytes` can raise the limit to {} bytes, in a change of its own",
            record::MAX_BYTES
        )
    } else {
        String::new()
    }
}

/// The largest part of the text of a record, for a message: its name, its
/// size, and the fix for that part. `counts` is the number of paths, of
/// invariants and of deviations.
fn largest_part(
    parts: record::TextParts,
    counts: (usize, usize, usize),
) -> (String, usize, String) {
    let all = [
        ("paths", parts.paths),
        ("invariants", parts.invariants),
        ("deviations", parts.deviations),
        ("other", parts.other),
    ];
    let (name, part) = all.into_iter().max_by_key(|p| p.1).unwrap_or(("paths", 0));
    let fix = match name {
        "invariants" => format!(
            "the cause is the invariants: `Invariants` of the spec lists {} items, and the answers are in the entries. List fewer rules, shorten the answers, or split the change into smaller changes, each with its own folder",
            counts.1
        ),
        "deviations" => format!(
            "the cause is the deviations: `Deviations` of the plan lists {} items. Shorten the text of each item, list fewer items, or split the change into smaller changes, each with its own folder",
            counts.2
        ),
        "other" => "the cause is the other lines: `scope`, the proof entries, the entries of the acceptors, the attempts and the findings. Shorten the text of the attempts and the findings, or split the change into smaller changes, each with its own folder".to_string(),
        _ => format!(
            "the cause is too many paths: `paths` lists {} code paths. Split the change into smaller changes, each with its own folder, and accept each one",
            counts.0
        ),
    };
    let named = match name {
        "other" => "the other lines".to_string(),
        n => n.to_string(),
    };
    (named, part, fix)
}

/// The refusal for a record over `[change] max-record-bytes`. It names the
/// largest part of the text that `accept` would write: the line `paths`, the
/// invariants, the deviations, or all other lines, with its size, and the fix
/// for that part. `size` is the bytes of the text and the limit. `counts` is
/// the number of paths, of invariants and of deviations.
fn oversize_message(
    record_path: &str,
    size: (usize, usize),
    parts: record::TextParts,
    counts: (usize, usize, usize),
) -> String {
    let (bytes, limit) = size;
    let head = format!(
        "the record `{record_path}` would have {bytes} bytes, and a record has at most {limit} bytes"
    );
    let (named, part, fix) = largest_part(parts, counts);
    format!(
        "{head}; the largest part is {named} ({part} bytes); {fix}{}",
        raise_note(limit)
    )
}

/// The warning of `accept --brief`: the skeleton of the record, with its proof
/// entries, leaves under a quarter of `[change] max-record-bytes` for the
/// answers of the acceptor (ADR 0056). `None` when a
/// quarter or more is left. `size` is the bytes of the skeleton and the limit.
fn room_warning(
    size: (usize, usize),
    parts: record::TextParts,
    counts: (usize, usize, usize),
) -> Option<String> {
    let (bytes, limit) = size;
    let left = limit.saturating_sub(bytes);
    if left * 4 >= limit {
        return None;
    }
    let (named, part, _) = largest_part(parts, counts);
    let key = if limit < record::MAX_BYTES {
        format!(
            "`[change] max-record-bytes` can raise the limit to {} bytes, in a change of its own",
            record::MAX_BYTES
        )
    } else {
        format!(
            "`[change] max-record-bytes` is at its ceiling of {} bytes, so the change needs to be smaller",
            record::MAX_BYTES
        )
    };
    Some(format!(
        "warning: the skeleton of the record has {bytes} bytes, and a record has at most {limit} bytes, so {left} bytes are left for the answers of the acceptor, under a quarter of the limit; the largest part is {named} ({part} bytes); {key}"
    ))
}

/// The paths of the documents that `finish` writes, which steps 3 and 4 of
/// `paths` leave out (rule 2 of the change `trial-leftovers`): the document of
/// each line of the delta of the spec, each roll-up document and each generated
/// index. A line whose document is not in the tree yet adds no path: such a
/// document is not in the diff before `finish`. A new kind of write in
/// `finish` needs an entry here.
fn finish_written(ch: &Change, head: &Corpus) -> HashSet<String> {
    let mut out: HashSet<String> = HashSet::new();
    for line in ch.delta(head) {
        if let Ok(d) = &line.parsed
            && let Res::Found(i, None, _) = head.resolve(&d.id)
        {
            out.insert(head.docs[i as usize].path.clone());
        }
    }
    for d in &head.docs {
        if d.generated.is_some() || crate::rollup::is_rollup(d) {
            out.insert(d.path.clone());
        }
    }
    out
}

/// The words that tell the user how to write a `Files` pattern that the scope of
/// a record cannot hold ([`uncovered_path`]).
pub fn scope_way(p: &str) -> String {
    if p.trim().contains(char::is_whitespace) {
        let glob = p.split_whitespace().collect::<Vec<_>>().join("*");
        format!(
            "a path of `Files` has no space; write the glob `{glob}` instead (a `*` matches the space), or add the path to `[change] shared-paths`"
        )
    } else {
        "write the path with a `/` or a `.` in `Files` of the plan (the form `./Makefile` works), or add it to `[change] shared-paths`".to_string()
    }
}

/// The cause of a pattern that the scope cannot hold.
pub fn scope_cause(p: &str) -> &'static str {
    if p.trim().contains(char::is_whitespace) {
        "has a space"
    } else {
        "has no `/`, no `.` and no `*`"
    }
}

/// The patterns of `files` (every code span of `Files`, [`Change::files`]) that
/// the scope of a record cannot hold: a word, a bare name such as `Makefile`,
/// or a path with a space ([`change::is_scope_pattern`]).
pub fn dropped_patterns(files: &[String]) -> Vec<String> {
    files
        .iter()
        .filter(|p| !change::is_scope_pattern(p))
        .cloned()
        .collect()
}

/// The first changed code path that `Files` covers only through a pattern that
/// the scope of a record cannot hold, and that `scope` does not cover. It
/// returns the path and that pattern. This is the one rule of the refusal of
/// `accept` and of SD929, so a second place cannot let such a path pass.
pub fn uncovered_path(
    files: &[String],
    scope: &[String],
    changed: &[String],
    is_code: &dyn Fn(&str) -> bool,
) -> Option<(String, String)> {
    let dropped = dropped_patterns(files);
    let p = changed
        .iter()
        .find(|p| is_code(p) && change::in_scope(&dropped, p) && !change::in_scope(scope, p))?;
    // The dropped pattern that covers the file names the cause.
    let pattern = dropped
        .iter()
        .find(|d| change::in_scope(std::slice::from_ref(d), p))
        .cloned()
        .unwrap_or_default();
    Some((p.clone(), pattern))
}

/// Refuses when the plan lists a pattern that the scope of a record cannot
/// hold, and the record would then leave a changed code file out. The patterns
/// are the words and the bare names of `Files` (`Makefile`): the scope is a
/// function of the plan text, and it keeps only a pattern with a `/`, a `.` or
/// a `*` ([`change::is_scope_pattern`]). The acceptor cannot fix such a record:
/// it has an empty `scope` or a code file that no pattern covers.
fn refuse_uncovered(
    ch: &Change,
    corpus: &Corpus,
    scope: &[String],
    changed: &[String],
    is_code: &dyn Fn(&str) -> bool,
) -> Result<(), Fatal> {
    refuse_uncovered_in(&ch.files(corpus), scope, changed, is_code)
}

/// [`refuse_uncovered`] for the code spans `files` of the section `Files`.
fn refuse_uncovered_in(
    files: &[String],
    scope: &[String],
    changed: &[String],
    is_code: &dyn Fn(&str) -> bool,
) -> Result<(), Fatal> {
    let dropped = dropped_patterns(files);
    if dropped.is_empty() {
        return Ok(());
    }
    if scope.is_empty() {
        return Err(Fatal::Refused(format!(
            "the scope of the record is empty: the patterns of `Files` of the plan cannot be in the record ({}); {}",
            dropped
                .iter()
                .map(|p| format!("`{p}` {}", scope_cause(p)))
                .collect::<Vec<_>>()
                .join(", "),
            scope_way(&dropped[0])
        )));
    }
    if let Some((p, pattern)) = uncovered_path(files, scope, changed, is_code) {
        return Err(Fatal::Refused(format!(
            "the changed file `{p}` is in `Files` of the plan only as `{pattern}`, which {}, so the scope of the record does not cover it; {}",
            scope_cause(&pattern),
            scope_way(&pattern)
        )));
    }
    Ok(())
}

/// Refuses while the folder of the change (except the record) or
/// `spec-dna.toml` has an edit that `HEAD` does not have, in the index or in
/// the working tree. An untracked file of the folder counts as an edit. It
/// returns each path that has such an edit, or is untracked. The caller reads
/// the code paths among them ([`refuse_dirty_code`]).
fn refuse_uncommitted(repo: &Repo, folder: &str) -> Result<Vec<String>, Fatal> {
    if repo.head_commit().is_none() {
        return Err(Fatal::Refused(
            "the repository has no commit; commit the work, then accept".to_string(),
        ));
    }
    let (all, dirty) = edited_paths(repo, folder)?;
    if dirty.is_empty() {
        return Ok(all);
    }
    Err(Fatal::Refused(format!(
        "{} has an edit that HEAD does not have: {}; commit the work, then accept",
        if dirty.iter().all(|p| p == crate::config::FILE_NAME) {
            "`spec-dna.toml`".to_string()
        } else {
            format!("the folder `{folder}` or `spec-dna.toml`")
        },
        dirty
            .iter()
            .map(|p| format!("`{p}`"))
            .collect::<Vec<_>>()
            .join(", ")
    )))
}

/// The paths that `accept` reads for its refusal: each path with an edit that
/// `HEAD` does not have, in the index or in the working tree, and among them the
/// paths of the folder (except the record) and `spec-dna.toml`.
fn edited_paths(repo: &Repo, folder: &str) -> Result<(Vec<String>, Vec<String>), Fatal> {
    let prefix = format!("{folder}/");
    let record = format!("{prefix}{}", record::FILE_NAME);
    let mut all: Vec<String> = Vec::new();
    let mut dirty: Vec<String> = Vec::new();
    let worktree = repo.git.diff_paths("HEAD", true).map_err(Fatal::Io)?;
    let index = repo
        .git
        .staged()
        .diff_paths("HEAD", false)
        .map_err(Fatal::Io)?;
    for (p, _) in worktree.into_iter().chain(index) {
        let counts = (p.starts_with(&prefix) && p != record) || p == crate::config::FILE_NAME;
        if counts && !dirty.contains(&p) {
            dirty.push(p.clone());
        }
        if !all.contains(&p) {
            all.push(p);
        }
    }
    Ok((all, dirty))
}

/// The paths for which `accept` refuses: the edits of the folder of the change
/// (except the record) and of `spec-dna.toml`, and the code paths that `scope`
/// matches and that have an edit or are untracked. They are the same paths as in
/// the refusals of [`refuse_uncommitted`] and [`refuse_dirty_code`]. The list is
/// empty when `accept` does not refuse for them, and with no commit in the
/// repository (`next` needs a base, so it has one). `next` reads it before it
/// prints the prompt line of the acceptor (design 0.8.0, D80 item 4).
pub fn refused_paths(
    repo: &Repo,
    folder: &str,
    scope: &[String],
    is_code: &dyn Fn(&str) -> bool,
) -> Result<Vec<String>, Fatal> {
    if repo.head_commit().is_none() {
        return Ok(Vec::new());
    }
    let (all, mut paths) = edited_paths(repo, folder)?;
    for p in record::select_paths(scope, &all, is_code) {
        if !paths.contains(&p) {
            paths.push(p);
        }
    }
    paths.sort();
    Ok(paths)
}

/// Refuses while a code path that `scope` matches is in `dirty`: it has an edit
/// that `HEAD` does not have, or it is untracked. The hash of `paths` reads
/// the files of the working tree, and the compare of `finish` and `check`
/// reads the committed files, so the 2 must not differ.
fn refuse_dirty_code(
    dirty: &[String],
    scope: &[String],
    is_code: &dyn Fn(&str) -> bool,
) -> Result<(), Fatal> {
    refuse_dirty(dirty, scope, is_code, "code")
}

/// The refusal of [`refuse_dirty_code`] for the paths of one kind: `kind` is
/// `code` or `document` (rule 4 of the change `trial-leftovers`: a record of
/// document paths binds their files, as a record of code paths binds the code).
fn refuse_dirty(
    dirty: &[String],
    scope: &[String],
    is_kind: &dyn Fn(&str) -> bool,
    kind: &str,
) -> Result<(), Fatal> {
    let found = record::select_paths(scope, dirty, is_kind);
    if found.is_empty() {
        return Ok(());
    }
    Err(Fatal::Refused(format!(
        "the {kind} {} that `scope` matches {} an edit that HEAD does not have, or {} untracked: {}; commit or remove {}, then accept",
        if found.len() == 1 { "path" } else { "paths" },
        if found.len() == 1 { "has" } else { "have" },
        if found.len() == 1 { "is" } else { "are" },
        found
            .iter()
            .map(|p| format!("`{p}`"))
            .collect::<Vec<_>>()
            .join(", "),
        if found.len() == 1 { "it" } else { "them" },
    )))
}

/// The proof entries of the change: the reports bind to the tags as `finish`
/// binds them. `head` gets the evidence of the tags.
fn proof_states(
    repo: &Repo,
    cfg: &Config,
    head: &mut Corpus,
    ch: &Change,
    base: Option<&Corpus>,
    diff: Option<&Diff>,
    changes: &[Change],
) -> Result<Vec<ProofEntry>, Fatal> {
    head.covers = evidence::load(repo, cfg, None, true)?;
    let reads = if reports_on(cfg) {
        let reads = report::read(repo, cfg)?;
        evidence::bind_covers(&repo.root, &mut head.covers, &reads);
        Some(reads)
    } else {
        None
    };
    let cases = reads.as_ref().map_or(&[][..], |r| &r.cases[..]);
    Ok(proof_entries(cfg, ch, head, base, diff, changes, cases))
}

/// True if the commands read the test reports for the proof: `[evidence] reports`
/// has a key, and a code that reads the reports is on: a code of the group
/// `reports` other than SD944, or SD620 (group `proof`).
pub fn reports_on(cfg: &Config) -> bool {
    !cfg.evidence_reports.is_empty()
        && (evidence::report_codes_on(cfg) || !cfg.is_off(crate::diag::Code::ProofNotReliable))
}

/// True if the reports are read and SD944 is on for the project or for a root:
/// `finish` and a second `accept` then compare the proof entries of the record.
/// `check` reads the severity of the root of the record.
pub fn drift_on(cfg: &Config) -> bool {
    reports_on(cfg) && !cfg.is_off(crate::diag::Code::ProofDrifted)
}

/// The drift of the proof (SD944): one text for each requirement whose entry in
/// the record has another count or hash than the cases that the tree binds now
/// (`now`, from [`proof_entries`]). The entry of the old form lists names, and
/// it has no compare. Each text starts with the requirement. `path` is the
/// record that the text tells the user to delete.
pub fn proof_drift(rec: &Record, now: &[ProofEntry], path: &str) -> Vec<(String, String)> {
    let word = |n: i64| if n == 1 { "case" } else { "cases" };
    let mut out = Vec::new();
    for p in &rec.proofs {
        let ProofCases::Digest { count, hash } = &p.cases else {
            continue;
        };
        let Some(ProofCases::Digest { count: n, hash: h }) = now
            .iter()
            .find(|e| e.requirement == p.requirement)
            .map(|e| &e.cases)
        else {
            continue;
        };
        if (count, hash) == (n, h) {
            continue;
        }
        let tail = if count == n {
            "; the counts are equal, and the hash of the names differs"
        } else {
            ""
        };
        out.push((
            p.requirement.clone(),
            format!(
                "the proof of `{}` changed since the record: the record has {count} bound {} that passed, and the tree binds {n} now{tail}. The test reports hold the names. To record the cases of now, delete `{path}`, commit, and run `spec-dna accept {} --brief` again; a second `accept` keeps the old proof entries. Ignore this if the change of the cases is meant",
                p.requirement,
                word(*count),
                rec.change
            ),
        ));
    }
    out
}

/// SD944 for each record of the new form that the diff adds or changes in the
/// folder of a change. The head must have the report binds. An archive file of a
/// finished change is no record of a folder, so it gets no finding.
pub fn proof_drift_diags(
    repo: &Repo,
    cfg: &Config,
    head: &Corpus,
    base: Option<&Corpus>,
    diff: &Diff,
    cases: &[report::Case],
) -> Result<Vec<crate::diag::Diag>, Fatal> {
    let dirs = lifecycle::intent_dirs(cfg);
    let changes = change::collect(head);
    let mut out = Vec::new();
    for (path, kind) in &diff.files {
        let Some((dir, _)) = crate::acceptance::record_folder(path, &dirs) else {
            continue;
        };
        let Some(ch) = changes.iter().find(|c| c.dir == dir) else {
            continue;
        };
        if *kind == crate::git::PathChange::Deleted {
            continue;
        }
        let bytes = match repo
            .git
            .head_file_checked(path, crate::acceptance::READ_LIMIT)
            .map_err(Fatal::Io)?
        {
            crate::git::Limited::Bytes(b) => b,
            _ => continue,
        };
        let Ok(rec) = Record::parse(&String::from_utf8_lossy(&bytes)) else {
            continue;
        };
        if !rec
            .proofs
            .iter()
            .any(|p| matches!(p.cases, ProofCases::Digest { .. }))
        {
            continue;
        }
        let now = proof_entries(cfg, ch, head, base, Some(diff), &changes, cases);
        for (requirement, message) in proof_drift(&rec, &now, path) {
            out.push(crate::diag::Diag {
                path: path.clone(),
                line: 1,
                code: crate::diag::Code::ProofDrifted,
                doc: path.clone(),
                target: requirement,
                message,
                severity: crate::diag::Code::ProofDrifted.severity(),
            });
        }
    }
    Ok(out)
}

/// One `[[proof]]` entry for each requirement of the set of SD916: with a delta,
/// the targets of its `ADD` and `CHANGE` lines; with no delta, the requirements
/// whose hash differs from the base in a document that the scope accepts.
///
/// `finish` applies the delta after the acceptance, so a target of an `ADD`
/// line is often not in the tree yet. Its state then comes from the tags of the
/// test files that name it: a tag that a bound case proves is `passed-once` or
/// `reliable`, a tag with no proof is `tagged`, and no tag is `none`. The
/// `verified-by` and the debt of a requirement that is not in the tree cannot be
/// read, so they give no state.
pub fn proof_entries(
    cfg: &Config,
    ch: &Change,
    head: &Corpus,
    base: Option<&Corpus>,
    diff: Option<&Diff>,
    changes: &[Change],
    cases: &[report::Case],
) -> Vec<ProofEntry> {
    let runs = cfg.evidence_reliable_runs as usize;
    let (ev, _) = Evidence::build(head);
    // (document id, key) of each requirement of the set.
    let mut wanted: Vec<(String, String)> = Vec::new();
    let lines = ch.delta(head);
    if lines.is_empty() {
        if let Some(base) = base {
            let files = ch.files(head);
            let others_touched = changes
                .iter()
                .filter(|c| c.dir != ch.dir)
                .any(|c| diff.is_some_and(|d| d.under(&c.dir).next().is_some()));
            for r in lifecycle::requirement_changes(base, head, lifecycle::requirement_doc) {
                if r.kind != lifecycle::ReqChangeKind::Removed
                    && (!others_touched || change::in_scope(&files, &r.path))
                {
                    wanted.push((r.doc, r.key));
                }
            }
        }
    } else {
        for line in &lines {
            if let Ok(d) = &line.parsed
                && d.verb != change::Verb::Remove
            {
                wanted.push((d.id.clone(), d.key.clone()));
            }
        }
    }
    let mut out: Vec<ProofEntry> = Vec::new();
    for (id, key) in wanted {
        let target = format!("{id}#{key}");
        let found = match head.resolve(&id) {
            Res::Found(di, None, _) => head.docs[di as usize].req(&key).map(|ri| (di, ri)),
            _ => None,
        };
        let (name, state, names) = match found {
            Some((di, ri)) => {
                let doc = &head.docs[di as usize];
                // Each bound case that passed in a report, of each full tag.
                let mut at = Vec::new();
                let mut seen = HashSet::new();
                for b in ev.binds.get(&(di, ri)).into_iter().flatten() {
                    b.places.passed.add_to(&mut at, &mut seen);
                }
                let names = evidence::names_at(cases, at);
                (
                    format!("{}#{key}", doc.id),
                    ev.state(di, doc, ri, runs),
                    names,
                )
            }
            None => {
                let want = change::same_target(head, &target);
                let mut tagged = false;
                let mut proofs: Vec<Proof> = Vec::new();
                let mut at = Vec::new();
                let mut seen = HashSet::new();
                for cv in &head.covers {
                    if !cv.partial && change::same_target(head, &cv.target) == want {
                        tagged = true;
                        proofs.extend(cv.proof.clone());
                        if let Some(b) = &cv.bind {
                            b.places.passed.add_to(&mut at, &mut seen);
                        }
                    }
                }
                let names = evidence::names_at(cases, at);
                (
                    target,
                    evidence::state_of(false, tagged, false, &proofs, runs),
                    names,
                )
            }
        };
        out.push(ProofEntry {
            requirement: name,
            state: state.name().to_string(),
            cases: ProofCases::digest_of(&names),
        });
    }
    out.sort_by(|a, b| a.requirement.cmp(&b.requirement));
    out.dedup_by(|a, b| a.requirement == b.requirement);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(paths: usize, other: usize) -> record::TextParts {
        record::TextParts {
            paths,
            invariants: 0,
            deviations: 0,
            other,
        }
    }

    #[test]
    fn a_quarter_of_the_limit_is_enough_room_and_one_byte_less_is_not() {
        let at = |bytes: usize| room_warning((bytes, 16_384), parts(bytes - 100, 100), (3, 0, 0));
        assert_eq!(at(12_288), None);
        let w = at(12_289).expect("a warning");
        assert!(
            w.starts_with("warning: the skeleton of the record has 12289 bytes"),
            "{w}"
        );
        assert!(w.contains("4095 bytes are left"), "{w}");
        assert!(w.contains("the largest part is paths (12189 bytes)"), "{w}");
    }

    #[test]
    fn a_limit_that_four_does_not_divide_has_the_exact_edge() {
        // 20,001 bytes: 5,000 left is under 5,000.25, so it is under a quarter.
        let at = |left: usize| room_warning((20_001 - left, 20_001), parts(1, 1), (1, 0, 0));
        assert!(at(5_000).is_some());
        assert!(at(5_001).is_none());
    }

    #[test]
    fn the_warning_names_the_key_and_its_ceiling() {
        let w = room_warning((16_000, 16_384), parts(1, 1), (1, 0, 0)).unwrap();
        assert!(
            w.contains("`[change] max-record-bytes` can raise the limit to 65536 bytes"),
            "{w}"
        );
        let top = room_warning((60_000, 65_536), parts(1, 1), (1, 0, 0)).unwrap();
        assert!(
            top.contains("`[change] max-record-bytes` is at its ceiling of 65536 bytes"),
            "{top}"
        );
    }

    #[test]
    fn a_skeleton_over_the_limit_has_no_bytes_left() {
        let w = room_warning((17_000, 16_384), parts(1, 1), (1, 0, 0)).unwrap();
        assert!(w.contains("so 0 bytes are left"), "{w}");
    }
}
