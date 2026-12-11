//! Tests of `spec-dna import` on a project that `spec-dna init` configured
//! (the documented path). The tree is the output of `init --non-interactive`
//! for the files of a tool. The import runs until it has nothing to change,
//! with a commit after each run, and `check` then gives no new error against
//! the commit of `init`. One case differs (rule 14 of the change
//! `in-force-ended`): an unfinished feature of Spec Kit changes 2 documents in
//! force into documents of a change, and `check` reports SD205 for them.

mod common;

use common::import as fx;
use common::*;

/// The result of `import_until_done`: the commit before the last run that
/// wrote, and the output of that run.
struct Done {
    runs: usize,
    before_last: String,
    last_out: String,
}

/// Runs `import <source> <args>` and commits, until the output says that
/// nothing changes.
fn import_until_done(repo: &Repo, source: &str, args: &[&str]) -> Done {
    let mut done = Done {
        runs: 0,
        before_last: String::new(),
        last_out: String::new(),
    };
    for _ in 0..4 {
        let mut a = vec!["import", source];
        a.extend_from_slice(args);
        let before = repo.git_out(&["rev-parse", "HEAD"]);
        let (code, out, err) = repo.run(&a);
        assert_eq!(code, 0, "{out}{err}");
        if out.trim() == "spec-dna import: nothing to change" {
            return done;
        }
        done.runs += 1;
        done.before_last = before;
        done.last_out = out;
        repo.commit("import");
    }
    panic!("the import does not end");
}

/// `check` against a base gives no new error. The configuration is a change
/// of its own, so the base is the commit before the last run.
fn no_new_error(repo: &Repo, base: &str) {
    let (code, out, err) = repo.run(&["check", "--base", base]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("0 new errors"), "{out}");
}

/// The notes of `import` about SD205, with or without the indent of the
/// report.
fn sd205_notes(out: &str) -> Vec<&str> {
    out.lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with("note: ") && l.contains("SD205"))
        .collect()
}

/// The 2 documents of the unfinished feature that `import` changes into a
/// change: the id, the path before the run and the path after it.
const BECOME_A_CHANGE: [(&str, &str, &str); 2] = [
    (
        "003-album-export/spec",
        "specs/003-album-export/spec.md",
        "docs/intent/album-export/intent.md",
    ),
    (
        "003-album-export/tasks",
        "specs/003-album-export/tasks.md",
        "docs/intent/album-export/plan.md",
    ),
];

#[test]
fn speckit_after_init_reports_sd205_for_the_2_documents_that_become_a_change() {
    let (repo, _) = fx::speckit_after_init();
    let done = import_until_done(&repo, "speckit", &[]);
    // The first run adds the root for the types that no root holds.
    assert_eq!(done.runs, 2);
    assert!(repo.read("spec-dna.toml").contains("path = \"docs\""));
    assert!(repo.dir.join("docs/rules/constitution.md").exists());
    assert!(repo.dir.join("specs/photo-albums.md").exists());
    assert!(repo.dir.join("docs/intent/album-export/spec.md").exists());

    // SD205 for exactly these 2 documents, and no other new error.
    let (code, out, err) = repo.run(&["check", "--base", &done.before_last]);
    assert_eq!(code, 1, "{out}{err}");
    let errors: Vec<&str> = out.lines().filter(|l| l.contains(": error ")).collect();
    assert_eq!(errors.len(), 2, "{out}");
    assert!(out.contains(" 2 new errors"), "{out}");
    for (id, _, _) in BECOME_A_CHANGE {
        let want = format!(": error SD205 in-force-ended: `{id}` is in force in the base");
        assert_eq!(
            errors.iter().filter(|l| l.contains(&want)).count(),
            1,
            "{id}: {out}"
        );
    }

    // 1 note for each document, with the path, the code and the way to pass.
    let notes = sd205_notes(&done.last_out);
    assert_eq!(notes.len(), 2, "{}", done.last_out);
    for (id, before, after) in BECOME_A_CHANGE {
        let named: Vec<&&str> = notes
            .iter()
            .filter(|n| n.contains(before) || n.contains(after))
            .collect();
        assert_eq!(named.len(), 1, "{id}: {}", done.last_out);
        assert!(named[0].contains("SD205 = \"warning\""), "{}", named[0]);
    }
}

/// The way that the note gives: the rule in a change of its own, the import,
/// then no rule.
#[test]
fn guard_speckit_passes_with_sd205_as_a_warning_in_a_change_of_its_own() {
    let (repo, _) = fx::speckit_after_init();
    // The first run writes only `spec-dna.toml`.
    let (code, out, err) = repo.run(&["import", "speckit"]);
    assert_eq!(code, 0, "{out}{err}");
    repo.commit("import: the configuration");
    let config = repo.read("spec-dna.toml");
    assert!(!config.contains("[rules]"), "{config}");
    repo.write(
        "spec-dna.toml",
        &format!("{config}\n[rules]\nSD205 = \"warning\"\n"),
    );
    repo.commit("SD205 as a warning");
    let before = repo.git_out(&["rev-parse", "HEAD"]);
    let (code, out, err) = repo.run(&["import", "speckit"]);
    assert_eq!(code, 0, "{out}{err}");
    repo.commit("import");
    assert!(repo.dir.join("docs/intent/album-export/spec.md").exists());
    no_new_error(&repo, &before);
    let (_, out, _) = repo.run(&["check", "--base", &before]);
    assert_eq!(out.matches(": warning SD205 ").count(), 2, "{out}");
    // After the merge of the import, the rule goes.
    let merged = repo.git_out(&["rev-parse", "HEAD"]);
    repo.write("spec-dna.toml", &config);
    repo.commit("remove the rule");
    no_new_error(&repo, &merged);
}

#[test]
fn openspec_after_init_ends_and_check_gives_no_new_error() {
    let (repo, init) = fx::openspec_after_init();
    let done = import_until_done(&repo, "openspec", &[]);
    assert_eq!(done.runs, 1);
    assert!(sd205_notes(&done.last_out).is_empty(), "{}", done.last_out);
    // A root of the type takes the spec, and the ids of the old place stay.
    assert!(repo.dir.join("openspec/specs/auth.md").exists());
    assert!(!repo.dir.join("openspec/requirements").exists());
    let (code, out, err) = repo.run(&["show", "auth#password-sign-in"]);
    assert_eq!(code, 0, "{out}{err}");
    no_new_error(&repo, &init);
}

#[test]
fn a_run_after_the_printed_git_rm_changes_nothing() {
    for (source, (repo, _)) in [
        ("speckit", fx::speckit_after_init()),
        ("openspec", fx::openspec_after_init()),
    ] {
        let done = import_until_done(&repo, source, &[]);
        // Run the command that the report prints, as it is.
        let line = done
            .last_out
            .lines()
            .find_map(|l| l.strip_prefix("to remove the sources: "))
            .unwrap_or_else(|| panic!("{source}: no line to remove\n{}", done.last_out));
        let args: Vec<&str> = line.split_whitespace().skip(2).collect();
        let mut git = vec!["rm", "-q"];
        git.extend(args);
        let before_rm = repo.git_out(&["rev-parse", "HEAD"]);
        repo.git(&git);
        repo.commit("remove the sources");
        // The removed sources keep their ids as aliases of the targets.
        let (code, out, err) = repo.run(&["check", "--base", &before_rm]);
        assert_eq!(code, 0, "{source}: {out}{err}");
        assert!(out.contains("0 new errors"), "{source}: {out}");
        let (code, out, err) = repo.run(&["import", source]);
        assert_eq!(code, 0, "{source}: {out}{err}");
        assert_eq!(out.trim(), "spec-dna import: nothing to change", "{source}");
        // The files that stay are still there.
        let kept = if source == "speckit" {
            "specs/003-album-export/plan.md"
        } else {
            "openspec/config.yaml"
        };
        assert!(repo.dir.join(kept).exists(), "{kept}");
    }
}

#[test]
fn a_root_with_the_path_dot_takes_each_type() {
    let repo = Repo::new();
    repo.write(
        "spec-dna.toml",
        &fx::config(false, true).replace("path = \"docs\"", "path = \".\""),
    );
    for (path, text) in fx::speckit_files() {
        if !path.starts_with("docs/") {
            repo.write(path, text);
        }
    }
    repo.commit("project");
    let done = import_until_done(&repo, "speckit", &[]);
    assert!(repo.dir.join("rules/constitution.md").exists());
    assert!(repo.dir.join("requirements/photo-albums.md").exists());
    assert!(repo.dir.join("intent/album-export/plan.md").exists());
    no_new_error(&repo, &done.before_last);
}
