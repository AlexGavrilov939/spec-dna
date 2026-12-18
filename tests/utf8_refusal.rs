//! Tests that a command that reads a document as text and writes it back does
//! not turn a byte that is no UTF-8 into the replacement character U+FFFD. The
//! command stops, changes no file, and names the file. The fixtures use
//! example names only.

mod common;

use common::*;

const CONFIG: &str = "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\n\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";

/// A document with a Latin-1 byte (`\xe8`) in its title, and a link to a
/// procedure.
const LATIN: &[u8] = b"# R\xe8gles de code\n\n## Style\n\nUse the names.\nSee [deploy](procedures/deploy-rules.md).\n";
const DEPLOY: &str = "---\nstatus: active\n---\n# Deploy rules\n\n## Steps\n\nOpen the inlet.\n";

fn project(extra: &[(&str, &[u8])]) -> Repo {
    project_with("", extra)
}

/// The project, with `more` at the end of the table of the root.
fn project_with(more: &str, extra: &[(&str, &[u8])]) -> Repo {
    let r = Repo::with_config(&format!("{CONFIG}{more}"));
    r.write("docs/procedures/deploy-rules.md", DEPLOY);
    std::fs::write(r.dir.join("docs/coding-rules.md"), LATIN).unwrap();
    for (path, bytes) in extra {
        let full = r.dir.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, bytes).unwrap();
    }
    r.commit("base");
    r
}

fn answers(r: &Repo, text: &str) -> String {
    let path = r.dir.join(".git/answers.toml");
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

fn staged(r: &Repo) -> String {
    r.git_out(&["diff", "--cached", "--name-status"])
}

/// A run of `adopt` that stops: exit code 1, no change of the tree, no staged
/// file, and a message that names each path of `bad`.
fn adopt_stops(r: &Repo, args: &[&str], bad: &[&str]) -> String {
    let before = tree_bytes(&r.dir);
    let head = r.git_out(&["rev-parse", "HEAD"]);
    let mut all = vec!["adopt"];
    all.extend(args);
    let (code, out, err) = r.run(&all);
    let said = format!("{out}{err}");
    assert_eq!(code, 1, "{args:?}: {said}");
    for path in bad {
        assert!(said.contains(&format!("`{path}`")), "{path}: {said}");
    }
    assert!(said.contains("not valid UTF-8"), "{said}");
    assert!(!said.contains('\u{fffd}'), "{said}");
    assert_eq!(tree_bytes(&r.dir), before, "{args:?}");
    assert_eq!(staged(r), "");
    assert_eq!(r.git_out(&["rev-parse", "HEAD"]), head);
    said
}

#[test]
fn adopt_stops_on_a_document_that_is_no_utf8_when_a_link_to_a_moved_file_would_change_it() {
    let r = project(&[]);
    let file = answers(&r, "[types]\n\"procedures/deploy-rules\" = \"rule\"\n");
    adopt_stops(&r, &["--answers", &file], &["docs/coding-rules.md"]);
    adopt_stops(
        &r,
        &["--dry-run", "--answers", &file],
        &["docs/coding-rules.md"],
    );
}

#[test]
fn adopt_stops_on_a_document_that_is_no_utf8_when_the_answer_types_it() {
    let r = project(&[]);
    let file = answers(&r, "[types]\n\"docs/coding-rules.md\" = \"rule\"\n");
    adopt_stops(&r, &["--answers", &file], &["docs/coding-rules.md"]);
    adopt_stops(
        &r,
        &["--dry-run", "--answers", &file],
        &["docs/coding-rules.md"],
    );
}

#[test]
fn adopt_stops_with_no_answers_and_names_each_file_that_is_no_utf8() {
    let r = project(&[(
        "docs/notes/second.md",
        b"# Second \xff\xfe\n\n## Text\n\nA line.\n",
    )]);
    let both = ["docs/coding-rules.md", "docs/notes/second.md"];
    adopt_stops(&r, &["--dry-run"], &both);
    adopt_stops(&r, &["--dry-run", "--json"], &both);
    let file = answers(&r, "[types]\n\"procedures/deploy-rules\" = \"rule\"\n");
    adopt_stops(&r, &["--answers", &file], &both);
}

// --- The commands that read a document as text and write it back. ---

/// The files that the run wrote and that are no copy of a file of the tree
/// before: a path and a reason. A file that is no UTF-8 must stay as it was,
/// also at a new path, and a written file has no U+FFFD that the tree before
/// did not have.
fn damage(before: &[(String, Vec<u8>)], after: &[(String, Vec<u8>)]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, bytes) in before {
        if std::str::from_utf8(bytes).is_err() && !after.iter().any(|(_, b)| b == bytes) {
            found.push(format!("{path}: the bytes are gone"));
        }
    }
    for (path, bytes) in after {
        if before.iter().any(|(_, b)| b == bytes) {
            continue;
        }
        let text = String::from_utf8_lossy(bytes);
        let had = before
            .iter()
            .find(|(p, _)| p == path)
            .is_some_and(|(_, b)| String::from_utf8_lossy(b).contains('\u{fffd}'));
        if text.contains('\u{fffd}') && !had {
            found.push(format!("{path}: has U+FFFD"));
        }
    }
    found
}

/// Runs `args` in `r`, and asserts that no file got U+FFFD for a byte that is
/// no UTF-8. It returns the exit code and the output.
fn keeps_bytes(r: &Repo, args: &[&str]) -> (i32, String) {
    let before = tree_bytes(&r.dir);
    let (code, out, err) = r.run(args);
    let found = damage(&before, &tree_bytes(&r.dir));
    assert!(
        found.is_empty(),
        "{args:?} (exit {code}): {found:?}\n{out}{err}"
    );
    (code, format!("{out}{err}"))
}

/// A run that stops with exit code 4 and the message of an unreadable file,
/// and that changes no file.
fn stops_on(r: &Repo, args: &[&str], path: &str) {
    let before = tree_bytes(&r.dir);
    let (code, out, err) = r.run(args);
    let said = format!("{out}{err}");
    assert_eq!(code, 4, "{args:?}: {said}");
    assert!(
        said.contains(&format!("{path}: the file is not valid UTF-8")),
        "{args:?}: {said}"
    );
    assert!(!said.contains('\u{fffd}'), "{said}");
    assert_eq!(tree_bytes(&r.dir), before, "{args:?}");
    assert_eq!(staged(r), "");
}

#[test]
fn mv_of_a_document_that_a_document_that_is_no_utf8_links_to_keeps_its_bytes() {
    let r = project(&[]);
    stops_on(
        &r,
        &["mv", "procedures/deploy-rules", "procedures/deep/deploy2"],
        "docs/coding-rules.md",
    );
    stops_on(
        &r,
        &["mv", "procedures/deploy-rules", "--type", "rule"],
        "docs/coding-rules.md",
    );
}

#[test]
fn mv_of_a_document_that_is_no_utf8_keeps_its_bytes() {
    let r = project(&[]);
    for args in [
        vec!["mv", "coding-rules", "notes/coding-rules"],
        vec!["mv", "coding-rules", "--type", "rule"],
        vec!["mv", "coding-rules", "--split"],
        vec!["mv", "coding-rules#style", "procedures/deploy-rules"],
        vec!["mv", "procedures/deploy-rules#steps", "coding-rules"],
    ] {
        stops_on(&r, &args, "docs/coding-rules.md");
    }
}

#[test]
fn index_stops_on_an_entry_that_is_no_utf8_and_history_on_a_document() {
    // The title of the entry would have U+FFFD in the new file.
    let r = project(&[("docs/procedures/latin.md", LATIN)]);
    stops_on(
        &r,
        &["index", "docs/procedures"],
        "docs/procedures/latin.md",
    );
    assert!(!r.dir.join("docs/procedures/README.md").exists());
    // The index of a folder with no such document is written.
    let r2 = project(&[]);
    let (code, out, err) = r2.run(&["index", "docs/procedures"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r2.dir.join("docs/procedures/README.md").exists());
    let r = project_with(
        "history-sections = { research = [\"Iteration log\"] }\n",
        &[(
            "docs/coding-rules.md",
            b"# R\xe8gles\n\n## Style\n\nUse the names.\n\n## Iteration log\n\nA note.\n",
        )],
    );
    stops_on(&r, &["history", "coding-rules"], "docs/coding-rules.md");
}

#[test]
fn upgrade_and_refresh_keep_the_bytes_of_a_file_that_is_no_utf8() {
    let r = project(&[("AGENTS.md", b"# Agents\n\nRead the rules \xe8.\n")]);
    let (code, out) = keeps_bytes(&r, &["upgrade"]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("AGENTS.md: the file is not UTF-8"), "{out}");
    let (code, out) = keeps_bytes(&r, &["refresh", "--all"]);
    assert_eq!(code, 0, "{out}");
}

// --- A file with a byte order mark (BOM). ---

const BOM_DOC: &str = "\u{feff}---\nstatus: active\n---\n# Bom\n\n## Notes\n\nOpen the outlet.\n";

fn bom_project() -> Repo {
    let r = Repo::with_config(CONFIG);
    r.write("docs/procedures/deploy-rules.md", DEPLOY);
    r.write("docs/procedures/bom.md", BOM_DOC);
    r.write(
        "docs/notes/bomlink.md",
        "\u{feff}---\ntype: research\n---\n# Link\n\n## Text\n\nSee [d](../procedures/deploy-rules.md).\n",
    );
    r
}

/// A run that stops with exit code 4 and names the BOM, and that changes no
/// file.
fn stops_on_bom(r: &Repo, args: &[&str], path: &str) {
    r.commit("base");
    let before = tree_bytes(&r.dir);
    let (code, out, err) = r.run(args);
    let said = format!("{out}{err}");
    assert_eq!(code, 4, "{args:?}: {said}");
    assert!(
        said.contains(&format!("{path}: the file starts with a byte order mark")),
        "{args:?}: {said}"
    );
    assert_eq!(tree_bytes(&r.dir), before, "{args:?}");
    assert_eq!(staged(r), "");
}

#[test]
fn mv_stops_on_a_document_with_a_bom_that_it_must_edit() {
    for (args, path) in [
        (
            vec!["mv", "procedures/bom", "procedures/deep/bom2"],
            "docs/procedures/bom.md",
        ),
        (
            vec!["mv", "procedures/bom", "--type", "rule"],
            "docs/procedures/bom.md",
        ),
        // The destination of a section move.
        (
            vec!["mv", "procedures/deploy-rules#steps", "procedures/bom"],
            "docs/procedures/bom.md",
        ),
        // A document that links to the moved document and must change.
        (
            vec!["mv", "procedures/deploy-rules", "procedures/deep/d2"],
            "docs/notes/bomlink.md",
        ),
    ] {
        let r = bom_project();
        stops_on_bom(&r, &args, path);
    }
}

#[test]
fn mv_moves_a_document_beside_a_document_with_a_bom_that_it_does_not_edit() {
    let r = bom_project();
    // The BOM file has no link to this document, so the move does not edit it.
    r.write(
        "docs/procedures/free.md",
        "---\nstatus: active\n---\n# Free\n\n## Steps\n\nOpen.\n",
    );
    r.commit("base");
    let (code, out, err) = r.run(&["mv", "procedures/free", "procedures/deep/free2"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(r.read("docs/procedures/bom.md"), BOM_DOC);
}
