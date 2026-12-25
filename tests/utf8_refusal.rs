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

// --- A run that finds more than one file that is no UTF-8. ---

/// A document that is no UTF-8 and that links to `link`.
fn bad_doc(title: &str, link: &str) -> Vec<u8> {
    let mut b = format!("# {title} ").into_bytes();
    b.extend_from_slice(b"\xff\xfe\n\n## Text\n\nSee [it](");
    b.extend_from_slice(link.as_bytes());
    b.extend_from_slice(b").\n");
    b
}

/// A run that stops with `code`, and that changes no file. The message names
/// each path of `paths` once, in this order, and names no path of `not`.
fn stops_on_all(r: &Repo, args: &[&str], code: i32, paths: &[&str], not: &[&str]) -> String {
    let before = tree_bytes(&r.dir);
    let status = r.git_out(&["status", "--porcelain"]);
    let commits = r.git_out(&["rev-list", "--count", "HEAD"]);
    let (got, out, err) = r.run(args);
    let said = format!("{out}{err}");
    assert_eq!(got, code, "{args:?}: {said}");
    assert_eq!(r.git_out(&["rev-list", "--count", "HEAD"]), commits);
    let mut from = 0;
    for path in paths {
        let at = said[from..]
            .find(path)
            .unwrap_or_else(|| panic!("{args:?}: `{path}` is not named in this order: {said}"));
        from += at + path.len();
        assert_eq!(said.matches(path).count(), 1, "{args:?}: {path}: {said}");
    }
    for path in not {
        assert!(!said.contains(path), "{args:?}: `{path}` is named: {said}");
    }
    assert!(!said.contains('\u{fffd}'), "{said}");
    assert_eq!(tree_bytes(&r.dir), before, "{args:?}");
    assert_eq!(r.git_out(&["status", "--porcelain"]), status, "{args:?}");
    assert_eq!(staged(r), "");
    said
}

const FIRST: &str = "docs/coding-rules.md";
const SECOND: &str = "docs/notes/second.md";
const FREE: &str = "docs/notes/unrelated.md";

/// A file that no command of these tests reads.
fn unrelated() -> (&'static str, Vec<u8>) {
    (FREE, b"# Free \xff\n\n## Text\n\nA line.\n".to_vec())
}

#[test]
fn mv_of_a_document_names_each_file_that_is_no_utf8_and_that_it_reads() {
    let second = bad_doc("Second", "../procedures/deploy-rules.md#steps");
    let free = unrelated();
    let r = project(&[(SECOND, &second), (free.0, &free.1)]);
    let said = stops_on_all(
        &r,
        &["mv", "procedures/deploy-rules", "procedures/deep/deploy2"],
        4,
        &[FIRST, SECOND],
        &[FREE],
    );
    assert!(said.contains("2 files are not valid UTF-8"), "{said}");
}

#[test]
fn mv_of_a_section_names_each_file_that_is_no_utf8_and_that_it_reads() {
    // The destination, and a document with a link to the moved section.
    let second = bad_doc("Second", "../procedures/deploy-rules.md#steps");
    let free = unrelated();
    let r = project(&[(SECOND, &second), (free.0, &free.1)]);
    stops_on_all(
        &r,
        &["mv", "procedures/deploy-rules#steps", "coding-rules"],
        4,
        &[FIRST, SECOND],
        &[FREE],
    );
}

#[test]
fn mv_with_a_type_names_each_file_that_is_no_utf8_and_that_it_reads() {
    let second = bad_doc("Second", "../procedures/deploy-rules.md");
    let free = unrelated();
    let r = project(&[(SECOND, &second), (free.0, &free.1)]);
    stops_on_all(
        &r,
        &["mv", "procedures/deploy-rules", "--type", "rule"],
        4,
        &[FIRST, SECOND],
        &[FREE],
    );
}

#[test]
fn mv_with_a_split_names_each_file_that_is_no_utf8_and_that_it_reads() {
    // The document, and a document with a link to one of its sections.
    let second = bad_doc("Second", "../coding-rules.md#style");
    let free = unrelated();
    let r = project(&[(SECOND, &second), (free.0, &free.1)]);
    stops_on_all(
        &r,
        &["mv", "coding-rules", "--split"],
        4,
        &[FIRST, SECOND],
        &[FREE],
    );
}

#[test]
fn index_names_each_entry_that_is_no_utf8() {
    let r = project(&[
        ("docs/procedures/latin.md", LATIN),
        (
            "docs/procedures/other.md",
            b"# Other \xff\n\n## Text\n\nA line.\n",
        ),
        (FREE, b"# Free \xff\n\n## Text\n\nA line.\n"),
    ]);
    stops_on_all(
        &r,
        &["index", "docs/procedures"],
        4,
        &["docs/procedures/latin.md", "docs/procedures/other.md"],
        &[FREE, FIRST],
    );
}

#[test]
fn index_with_replace_names_the_old_file_each_entry_and_each_linking_document() {
    let second = bad_doc("Second", "../procedures/README.md#steps");
    let r = project(&[
        (
            "docs/procedures/README.md",
            b"# Procedures \xe8\n\n## Steps\n\nA line.\n",
        ),
        ("docs/procedures/latin.md", LATIN),
        (SECOND, &second),
        unrelated_pair(),
    ]);
    stops_on_all(
        &r,
        &["index", "docs/procedures", "--replace"],
        4,
        &[
            SECOND,
            "docs/procedures/README.md",
            "docs/procedures/latin.md",
        ],
        &[FREE],
    );
}

/// The unrelated file, for a list of files.
fn unrelated_pair() -> (&'static str, &'static [u8]) {
    (FREE, b"# Free \xff\n\n## Text\n\nA line.\n")
}

#[test]
fn history_names_each_file_that_is_no_utf8_and_that_it_reads() {
    let second = bad_doc("Second", "../coding-rules.md#iteration-log");
    let r = project_with(
        "history-sections = { research = [\"Iteration log\"] }\n",
        &[
            (
                FIRST,
                b"# R\xe8gles\n\n## Style\n\nUse the names.\n\n## Iteration log\n\nA note.\n",
            ),
            (SECOND, &second),
            unrelated_pair(),
        ],
    );
    stops_on_all(
        &r,
        &["history", "coding-rules"],
        4,
        &[FIRST, SECOND],
        &[FREE],
    );
}

/// The project of Spec Kit or OpenSpec of `tests/common/import.rs`, with
/// `bad` appended to the bytes of each file of `files`, in 1 commit.
fn import_project(repo: Repo, files: &[&str], extra: &[(&str, &str)]) -> Repo {
    for (path, text) in extra {
        repo.write(path, text);
    }
    for path in files {
        let full = repo.dir.join(path);
        let mut bytes = std::fs::read(&full).unwrap();
        bytes.extend_from_slice(b"\nA bad byte: \xff\n");
        std::fs::write(full, bytes).unwrap();
    }
    repo.commit("bad bytes");
    repo
}

const SK_1: &str = "specs/001-photo-albums/spec.md";
const SK_3: &str = "specs/003-album-export/spec.md";
const OS_AUTH: &str = "openspec/specs/auth/spec.md";
const OS_BILLING: &str = "openspec/specs/billing/spec.md";

#[test]
fn import_speckit_names_each_source_that_is_no_utf8() {
    use common::import as fx;
    let r = import_project(fx::speckit(), &[SK_3, SK_1], &[]);
    let said = stops_on_all(&r, &["import", "speckit"], 1, &[SK_1, SK_3], &[]);
    assert!(said.contains("2 files are not valid UTF-8"), "{said}");
    // The old message for 1 file.
    let r = import_project(fx::speckit(), &[SK_3], &[]);
    let said = stops_on_all(&r, &["import", "speckit"], 1, &[SK_3], &[SK_1]);
    assert!(
        said.contains(&format!("`{SK_3}` is not valid UTF-8")),
        "{said}"
    );
}

#[test]
fn import_speckit_names_each_document_that_it_rewrites_and_that_is_no_utf8() {
    use common::import as fx;
    let link = "The first feature has [its own spec](../../specs/001-photo-albums/spec.md).\n";
    let doc = |title: &str| format!("---\nstatus: active\n---\n# {title}\n\n## Text\n\n{link}");
    let all = [
        "docs/requirements/core.md",
        "docs/requirements/zeta.md",
        "docs/requirements/alpha.md",
    ];
    let r = import_project(
        fx::speckit(),
        &all,
        &[
            ("docs/requirements/zeta.md", &doc("Zeta")),
            ("docs/requirements/alpha.md", &doc("Alpha")),
        ],
    );
    stops_on_all(&r, &["import", "speckit"], 1, &all_sorted(&all), &[]);
}

fn all_sorted<'a>(all: &[&'a str]) -> Vec<&'a str> {
    let mut v = all.to_vec();
    v.sort();
    v
}

#[test]
fn import_speckit_names_a_source_and_a_document_together() {
    use common::import as fx;
    let r = import_project(fx::speckit(), &[SK_1, "docs/requirements/core.md"], &[]);
    stops_on_all(
        &r,
        &["import", "speckit"],
        1,
        &["docs/requirements/core.md", SK_1],
        &[SK_3],
    );
}

#[test]
fn import_openspec_names_each_source_that_is_no_utf8() {
    use common::import as fx;
    let r = import_project(fx::openspec(), &[OS_BILLING, OS_AUTH], &[]);
    let said = stops_on_all(&r, &["import", "openspec"], 1, &[OS_AUTH, OS_BILLING], &[]);
    assert!(said.contains("2 files are not valid UTF-8"), "{said}");
    // The old message for 1 file.
    let r = import_project(fx::openspec(), &[OS_BILLING], &[]);
    let said = stops_on_all(&r, &["import", "openspec"], 1, &[OS_BILLING], &[OS_AUTH]);
    assert!(
        said.contains(&format!("`{OS_BILLING}` is not valid UTF-8")),
        "{said}"
    );
}

#[test]
fn import_openspec_names_each_document_that_it_rewrites_and_that_is_no_utf8() {
    use common::import as fx;
    let link = "The sign-in rules are in [the auth spec](../../openspec/specs/auth/spec.md).\n";
    let doc = |title: &str| format!("---\nstatus: active\n---\n# {title}\n\n## Text\n\n{link}");
    let all = ["docs/requirements/zeta.md", "docs/requirements/alpha.md"];
    let r = import_project(
        fx::openspec(),
        &all,
        &[
            ("docs/requirements/zeta.md", &doc("Zeta")),
            ("docs/requirements/alpha.md", &doc("Alpha")),
        ],
    );
    stops_on_all(&r, &["import", "openspec"], 1, &all_sorted(&all), &[]);
}

/// The fixture of 0.5 with `\xff` at the end of each file of `files`.
fn upgrade_project(files: &[&str]) -> Repo {
    let r = Repo::from_fixture("v05", &[]);
    for path in files {
        let full = r.dir.join(path);
        let mut bytes = std::fs::read(&full).unwrap();
        bytes.extend_from_slice(b"\nA bad byte: \xff\n");
        std::fs::write(full, bytes).unwrap();
    }
    r.commit("bad bytes");
    r
}

#[test]
fn upgrade_with_a_layout_names_each_document_that_it_writes_and_that_is_no_utf8() {
    // Both documents move and need an edit. A third one moves too, and it is
    // valid UTF-8.
    let both = [
        "docs/changes/new-sensors/index.md",
        "docs/changes/add-drip-lines.md",
    ];
    let r = upgrade_project(&both);
    for args in [
        &["upgrade", "--layout"][..],
        &["upgrade", "--layout", "--dry-run"],
    ] {
        let said = stops_on_all(
            &r,
            args,
            3,
            &[
                "docs/changes/add-drip-lines.md",
                "docs/changes/new-sensors/index.md",
            ],
            &["docs/changes/planning/add-pump-timer.md"],
        );
        assert!(said.contains("2 files are not UTF-8"), "{said}");
    }
    // The old message for 1 file.
    let r = upgrade_project(&[both[0]]);
    let said = stops_on_all(
        &r,
        &["upgrade", "--layout"],
        3,
        &[both[0]],
        &["docs/changes/add-drip-lines.md"],
    );
    assert!(
        said.contains(&format!("{}: the file is not UTF-8", both[0])),
        "{said}"
    );
}

#[test]
fn upgrade_names_an_adapter_file_and_a_document_together() {
    let r = upgrade_project(&["docs/changes/add-drip-lines.md", "AGENTS.md", "CLAUDE.md"]);
    for args in [
        &["upgrade", "--layout"][..],
        &["upgrade", "--layout", "--dry-run"],
    ] {
        let said = stops_on_all(
            &r,
            args,
            3,
            &["AGENTS.md", "CLAUDE.md", "docs/changes/add-drip-lines.md"],
            &["docs/changes/new-sensors/index.md"],
        );
        assert!(said.contains("3 files are not UTF-8"), "{said}");
    }
}

#[test]
fn mv_with_a_split_keeps_the_stop_for_a_document_with_no_section() {
    // The document has no level 2 section, so the plan stops before it reads
    // a document that links to it. The message is the old one, with exit code 1.
    let second = bad_doc("Second", "../procedures/flat.md#flat");
    let r = project(&[
        (SECOND, &second),
        (
            "docs/procedures/flat.md",
            b"---\nstatus: active\n---\n# Flat\n\nOpen the inlet.\n",
        ),
    ]);
    let said = stops_on_all(
        &r,
        &["mv", "procedures/flat", "--split"],
        1,
        &[],
        &[SECOND, FIRST],
    );
    assert!(said.contains("no level 2"), "{said}");
}

/// The fixture of 0.5 with its `[harness]` table, and `\xff` at the end of each
/// file of `files`.
fn upgrade_harness_project(files: &[&str]) -> Repo {
    let r = Repo::from_fixture("v05", &["harness-full"]);
    for path in files {
        let full = r.dir.join(path);
        let mut bytes = std::fs::read(&full).unwrap();
        bytes.extend_from_slice(b"\nA bad byte: \xff\n");
        std::fs::write(full, bytes).unwrap();
    }
    r.commit("bad bytes");
    r
}

#[test]
fn upgrade_of_a_project_with_a_harness_names_an_adapter_file_and_a_document_together() {
    // The 0.5 file has a `[harness]` table. The step of the unmarked roles reads
    // the adapter files, and it must not stop before the plan of the documents.
    let r = upgrade_harness_project(&["docs/changes/add-drip-lines.md", "CLAUDE.md"]);
    for args in [
        &["upgrade", "--layout"][..],
        &["upgrade", "--layout", "--dry-run"],
    ] {
        let said = stops_on_all(
            &r,
            args,
            3,
            &["CLAUDE.md", "docs/changes/add-drip-lines.md"],
            &["docs/changes/new-sensors/index.md"],
        );
        assert!(said.contains("2 files are not UTF-8"), "{said}");
    }
    // An adapter file alone keeps its stop.
    let r = upgrade_harness_project(&["CLAUDE.md"]);
    let said = stops_on_all(&r, &["upgrade", "--layout"], 3, &["CLAUDE.md"], &[]);
    assert!(said.contains("CLAUDE.md: the file is not UTF-8"), "{said}");
}

#[test]
fn upgrade_names_each_adapter_file_that_is_no_utf8() {
    let r = project(&[
        ("AGENTS.md", b"# Agents\n\nRead the rules \xe8.\n"),
        ("CLAUDE.md", b"# Claude\n\nRead the rules \xe8.\n"),
    ]);
    let said = stops_on_all(&r, &["upgrade"], 3, &["AGENTS.md", "CLAUDE.md"], &[]);
    assert!(said.contains("2 files are not UTF-8"), "{said}");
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

// --- `finish` and `refresh` name each file that is no UTF-8. ---

const FINISH_CONFIG: &str = "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\ngate = \"block\"\n\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"requirements\"]\nkeep = \"until-finished\"\n";

/// A requirement document that has a byte that is no UTF-8 (`\xe9`).
fn bad_requirements(title: &str, id: &str) -> Vec<u8> {
    let mut b = format!(
        "---\nstatus: active\n---\n# {title}\n\n## Requirements\n\n- **{id}**: The controller SHALL keep the line open. Calf"
    )
    .into_bytes();
    b.extend_from_slice(b"\xe9.\n");
    b
}

/// A project with a started change `dose` that has 3 delta lines: one for
/// each of `valves` (bad, in the base), `pumps` (bad, new on the branch) and
/// `gauges` (valid, in the base). The branch `feature` holds the change.
fn finish_project() -> Repo {
    let r = Repo::with_config(FINISH_CONFIG);
    std::fs::create_dir_all(r.dir.join("docs/requirements")).unwrap();
    std::fs::write(
        r.dir.join("docs/requirements/valves.md"),
        bad_requirements("Valves", "close"),
    )
    .unwrap();
    r.write(
        "docs/requirements/gauges.md",
        "---\nstatus: active\n---\n# Gauges\n\n## Requirements\n\n- **read**: The controller SHALL read the gauge.\n",
    );
    std::fs::create_dir_all(r.dir.join("docs/notes")).unwrap();
    std::fs::write(r.dir.join(FREE), b"# Free \xff\n\n## Text\n\nA line.\n").unwrap();
    r.write("src/dose.py", "x = 1\n");
    r.write(
        "docs/intent/dose/intent.md",
        "---\nstatus: accepted\nclass: higher-risk\n---\n# Dose\n\n## Intent\n\nThe dose is too high.\n",
    );
    r.write(
        "docs/intent/dose/plan.md",
        "---\nstatus: approved\n---\n# Plan\n\n## Files\n\n- `src/dose.py`\n- `tests/test_dose.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
    );
    r.write(
        "docs/intent/dose/spec.md",
        "---\nstatus: approved\n---\n# Spec\n\n## Delta\n\n- ADD requirements/valves#flush: The controller SHALL flush the line before it closes.\n- ADD requirements/pumps#stop: The pump SHALL stop the flow.\n- ADD requirements/gauges#zero: The controller SHALL zero the gauge.\n",
    );
    r.commit_base_of_0_7_1("base");
    r.git(&["checkout", "-q", "-b", "feature"]);
    std::fs::write(
        r.dir.join("docs/requirements/pumps.md"),
        bad_requirements("Pumps", "start"),
    )
    .unwrap();
    r.write(
        "tests/test_dose.py",
        "# covers: requirements/valves#flush\n# covers: requirements/pumps#stop\n# covers: requirements/gauges#zero\n",
    );
    r.commit("the change");
    r
}

#[test]
fn finish_names_each_file_that_is_no_utf8_and_that_it_reads() {
    let r = finish_project();
    // The delta adds a requirement to each of 3 documents, 2 of them with a
    // byte that is no UTF-8. `finish` reads a document at a time, and it stops
    // on the first bad one today.
    let said = stops_on_all(
        &r,
        &["finish", "dose", "--base", "main"],
        4,
        &["docs/requirements/pumps.md", "docs/requirements/valves.md"],
        &["docs/requirements/gauges.md", FREE],
    );
    assert!(said.contains("2 files are not valid UTF-8"), "{said}");
}

const SUMMARY_LAYERS: &str = "[layers.foundation]\ntypes = [\"product\", \"system\", \"terms\"]\nfiles = [\"product.md\", \"system.md\", \"terms.md\"]\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.summaries]\ntypes = [\"summary\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";

/// A project with 3 roll-up documents: the summaries `tank` and `valves`, and
/// `system`. The files of `tank` and `system` have a byte that is no UTF-8,
/// and each roll-up document has a finding. A document that is no roll-up
/// document has such a byte too.
fn refresh_project() -> Repo {
    let r = Repo::with_config(&format!("profile = \"standard\"\n\n{SUMMARY_LAYERS}"));
    for area in ["tank", "valves"] {
        r.write(
            &format!("docs/requirements/{area}/level.md"),
            &format!(
                "---\nstatus: active\n---\n# Level\n\n## Requirements\n\n- **hold**: The {area} SHALL hold the level.\n"
            ),
        );
        let (code, out, err) = r.run(&["new", "summary", area]);
        assert_eq!(code, 0, "{out}{err}");
    }
    r.write(
        "docs/system.md",
        "---\nrests-on: []\n---\n# System\n\n## Overview\n\nA plant.\n\n## Constraints\n\n- None.\n",
    );
    let (code, out, err) = r.run(&["refresh", "system"]);
    assert_eq!(code, 0, "{out}{err}");
    // A new text of each requirement makes each summary stale, so that
    // `refresh --all` takes each roll-up document.
    for area in ["tank", "valves"] {
        let path = format!("docs/requirements/{area}/level.md");
        let text = r.read(&path);
        r.write(
            &path,
            &text.replace("hold the level", "hold the level to 2 cm"),
        );
    }
    for path in ["docs/summaries/tank.md", "docs/system.md"] {
        let mut bytes = std::fs::read(r.dir.join(path)).unwrap();
        bytes.extend_from_slice(b"\nCaf\xe9.\n");
        std::fs::write(r.dir.join(path), bytes).unwrap();
    }
    std::fs::create_dir_all(r.dir.join("docs/notes")).unwrap();
    std::fs::write(r.dir.join(FREE), b"# Free \xff\n\n## Text\n\nA line.\n").unwrap();
    r.commit("base");
    r
}

#[test]
fn refresh_with_ids_names_each_file_that_is_no_utf8_and_that_it_reads() {
    let r = refresh_project();
    let said = stops_on_all(
        &r,
        &[
            "refresh",
            "summaries/valves",
            "summaries/tank",
            "system",
            "--holds",
        ],
        4,
        &["docs/summaries/tank.md", "docs/system.md"],
        &["docs/summaries/valves.md", FREE],
    );
    assert!(said.contains("2 files are not valid UTF-8"), "{said}");
}

#[test]
fn refresh_all_names_each_file_that_is_no_utf8_and_that_it_reads() {
    let r = refresh_project();
    let said = stops_on_all(
        &r,
        &["refresh", "--all"],
        4,
        &["docs/summaries/tank.md", "docs/system.md"],
        &["docs/summaries/valves.md", FREE],
    );
    assert!(said.contains("2 files are not valid UTF-8"), "{said}");
}
