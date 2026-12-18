//! Tests of the parts that `mv` and `adopt` move: a reference whose definition
//! stays in another section, the anchor of a section that has a twin, the line
//! end of a document, a note that starts with a BOM and the wording of a pointer.
//! The fixtures use example names only.

mod common;

use common::*;

fn config(profile: &str, extra: &str) -> String {
    format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"three-class\"\n\n[rules]\nSD608 = \"off\"\n{extra}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
    )
}

fn doc(body: &str) -> String {
    format!("---\nstatus: active\n---\n{body}")
}

fn project(profile: &str, extra: &str, files: &[(&str, &str)]) -> Repo {
    let r = Repo::with_config(&config(profile, extra));
    for (path, text) in files {
        r.write(path, text);
    }
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["switch", "-q", "-c", "work"]);
    r
}

/// `check --all` and the gate against `main` give no error.
fn assert_clean(r: &Repo, label: &str) {
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{label}: {out}{err}");
    r.commit("change");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 0, "{label}: {out}{err}");
}

/// A text with a reference `[x][label]` and no line `[label]: `.
fn undefined(text: &str, label: &str) -> bool {
    text.contains(&format!("][{label}]")) && !text.contains(&format!("\n[{label}]: "))
}

fn no_bare_lf(label: &str, text: &str) {
    assert_eq!(
        text.matches('\n').count(),
        text.matches("\r\n").count(),
        "{label}: a line with a bare LF: {text:?}"
    );
}

// --- B: a reference whose definition is in another section. ---

/// `## Prime` uses the label `k`; `## Checks` holds its definition.
const SPLIT_SOURCE: &str = "# Long\n\n## Prime\n\nOpen the inlet. Use [other][k].\n\n## Checks\n\nRead the gauge.\n\n[k]: other.md \"The other\"\n";

fn other() -> (&'static str, String) {
    (
        "docs/procedures/other.md",
        doc("# Other\n\n## Steps\n\nDo it.\n"),
    )
}

#[test]
fn a_split_copies_the_definition_that_a_part_needs() {
    for profile in ["standard", "strict"] {
        let (other_path, other_text) = other();
        let r = project(
            profile,
            "",
            &[
                ("docs/procedures/long.md", &doc(SPLIT_SOURCE)),
                (other_path, &other_text),
            ],
        );
        let (code, out, err) = r.run(&["mv", "procedures/long", "--split"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        for part in ["long-prime", "long-checks"] {
            let text = r.read(&format!("docs/procedures/{part}.md"));
            if part == "long-prime" {
                assert!(
                    text.contains("\n[k]: other.md \"The other\"\n"),
                    "{profile}: {text}"
                );
            }
            assert!(!undefined(&text, "k"), "{profile} {part}: {text}");
        }
        assert_clean(&r, profile);
    }
}

#[test]
fn a_section_move_copies_the_definition_in_both_directions() {
    let (other_path, other_text) = other();
    // `## Prime` stays and uses `k`, which `## Checks` defines and takes along.
    // `## Checks` has a use of the label `m`, which `## Prime` defines.
    let source = "# Long\n\n## Prime\n\nOpen the inlet. Use [other][k].\n\n[m]: other.md#steps\n\n## Checks\n\nRead the gauge. Use [steps][m].\n\n[k]: other.md\n";
    let r = project(
        "standard",
        "",
        &[
            ("docs/procedures/long.md", &doc(source)),
            (other_path, &other_text),
        ],
    );
    let (code, out, err) = r.run(&["mv", "procedures/long#checks", "notes/checks"]);
    assert_eq!(code, 0, "{out}{err}");
    let moved = r.read("docs/notes/checks.md");
    assert!(
        moved.contains("\n[m]: ../procedures/other.md#steps\n"),
        "{moved}"
    );
    assert!(!undefined(&moved, "m"), "{moved}");
    let stays = r.read("docs/procedures/long.md");
    assert!(stays.contains("\n[k]: other.md\n"), "{stays}");
    assert!(!undefined(&stays, "k"), "{stays}");
    assert_clean(&r, "section move");
}

#[test]
fn adopt_split_copies_the_definition_that_a_part_needs() {
    let budgets = "\n[budgets]\nrequirements = { soft = 100, hard = 200 }\n";
    let fill = "The pump controller reads the level of the tank at each step. ".repeat(4);
    let source = format!(
        "# Tank\n\n## Filling\n\n- **fill-stop**: The controller SHALL stop the pump at 90 percent.\n\nUse [prime][k].\n\n{fill}\n\n## Draining\n\n- **drain-stop**: The controller SHALL close the drain at 10 percent.\n\n{fill}\n\n[k]: ../procedures/prime.md\n"
    );
    let r = project(
        "standard",
        budgets,
        &[
            ("docs/requirements/tank.md", &doc(&source)),
            (
                "docs/procedures/prime.md",
                &doc("# Prime\n\n## Steps\n\nOpen the valve.\n"),
            ),
        ],
    );
    let file = r.dir.join(".git/answers.toml");
    std::fs::write(
        &file,
        "[split]\n\"requirements/tank\" = \"split\"\n[budgets]\nhold = true\n",
    )
    .unwrap();
    let (code, out, err) = r.run(&["adopt", "--answers", &file.display().to_string()]);
    assert_eq!(code, 0, "{out}{err}");
    let part = r.read("docs/requirements/tank-filling.md");
    assert!(
        part.contains("\n[k]: ../procedures/prime.md\n"),
        "{part}\n{out}"
    );
    assert!(!undefined(&part, "k"), "{part}");
}

// --- C: a section with a twin. ---

#[test]
fn a_split_of_a_document_with_the_same_heading_twice_keeps_each_anchor_true() {
    for profile in ["standard", "strict"] {
        let source = "# Dup\n\nSee [the second](#same-1) and [the first](#same).\n\n## Same\n\nOne. See [the second](#same-1).\n\n## Same\n\nTwo. See [the first](#same).\n";
        let r = project(profile, "", &[("docs/procedures/dup.md", &doc(source))]);
        let (code, out, err) = r.run(&["mv", "procedures/dup", "--split"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        // The second `Same` is the only one of its part: its anchor is `same`.
        let part = r.read("docs/procedures/dup-same-1.md");
        assert!(part.contains("## Same\n"), "{profile}: {part}");
        let dup = r.read("docs/procedures/dup.md");
        assert!(dup.contains("(dup-same-1.md#same)"), "{profile}: {dup}");
        assert!(!dup.contains("#same-1"), "{profile}: {dup}");
        let (code, out, err) = r.run(&["check", "--all"]);
        assert!(
            !out.contains("SD602") && !err.contains("SD602"),
            "{profile}: {out}{err}"
        );
        assert_eq!(code, 0, "{profile}: {out}{err}");
        assert_clean(&r, profile);
    }
}

// --- D: the line end of a document. ---

#[test]
fn mv_type_on_a_crlf_document_writes_crlf_lines() {
    let text =
        "---\r\nstatus: active\r\n---\r\n# Pump flush\r\n\r\n## Steps\r\n\r\nOpen the outlet.\r\n";
    let r = project("standard", "", &[("docs/procedures/flush.md", text)]);
    let (code, out, err) = r.run(&["mv", "procedures/flush", "--type", "rule"]);
    assert_eq!(code, 0, "{out}{err}");
    let moved = r.read("docs/rules/flush.md");
    assert!(moved.contains("aliases:"), "{moved:?}");
    no_bare_lf("mv --type", &moved);
}

#[test]
fn a_move_of_a_crlf_document_writes_crlf_lines() {
    let text =
        "---\r\nstatus: active\r\n---\r\n# Pump flush\r\n\r\n## Steps\r\n\r\nOpen the outlet.\r\n";
    let r = project("standard", "", &[("docs/procedures/flush.md", text)]);
    let (code, out, err) = r.run(&["mv", "procedures/flush", "guides/flush"]);
    assert_eq!(code, 0, "{out}{err}");
    let moved = r.read("docs/guides/flush.md");
    assert!(moved.contains("aliases:"), "{moved:?}");
    no_bare_lf("mv", &moved);
}

#[test]
fn a_split_and_a_section_move_of_a_crlf_document_write_crlf_lines() {
    let source = "# Long\r\n\r\n## Prime\r\n\r\nOpen the inlet.\r\n\r\n## Checks\r\n\r\nRead the gauge.\r\n\r\nM.\r\n";
    let crlf = doc(source).replace(
        "---\nstatus: active\n---\n",
        "---\r\nstatus: active\r\n---\r\n",
    );
    let r = project("standard", "", &[("docs/procedures/long.md", &crlf)]);
    let (code, out, err) = r.run(&["mv", "procedures/long#checks", "notes/checks"]);
    assert_eq!(code, 0, "{out}{err}");
    for p in ["docs/notes/checks.md", "docs/procedures/long.md"] {
        no_bare_lf(&format!("section move {p}"), &r.read(p));
    }
    let r = project("standard", "", &[("docs/procedures/long.md", &crlf)]);
    let (code, out, err) = r.run(&["mv", "procedures/long", "--split"]);
    assert_eq!(code, 0, "{out}{err}");
    for p in [
        "docs/procedures/long.md",
        "docs/procedures/long-prime.md",
        "docs/procedures/long-checks.md",
    ] {
        no_bare_lf(&format!("split {p}"), &r.read(p));
    }
    assert!(
        r.read("docs/procedures/long-checks.md").ends_with("M.\r\n"),
        "{:?}",
        r.read("docs/procedures/long-checks.md")
    );
}

#[test]
fn adopt_split_of_a_crlf_document_writes_crlf_lines() {
    let budgets = "\n[budgets]\nrequirements = { soft = 100, hard = 200 }\n";
    let fill = "The pump controller reads the level of the tank at each step. ".repeat(4);
    let source = format!(
        "---\r\nstatus: active\r\n---\r\n# Tank\r\n\r\n## Filling\r\n\r\n- **fill-stop**: The controller SHALL stop the pump at 90 percent.\r\n\r\n{fill}\r\n\r\n## Draining\r\n\r\n- **drain-stop**: The controller SHALL close the drain at 10 percent.\r\n\r\n{fill}\r\n"
    );
    let r = project(
        "standard",
        budgets,
        &[("docs/requirements/tank.md", &source)],
    );
    let file = r.dir.join(".git/answers.toml");
    std::fs::write(
        &file,
        "[split]\n\"requirements/tank\" = \"split\"\n[budgets]\nhold = true\n",
    )
    .unwrap();
    let (code, out, err) = r.run(&["adopt", "--answers", &file.display().to_string()]);
    assert_eq!(code, 0, "{out}{err}");
    for p in [
        "docs/requirements/tank.md",
        "docs/requirements/tank-filling.md",
        "docs/requirements/tank-draining.md",
    ] {
        no_bare_lf(p, &r.read(p));
    }
}

// --- E: adopt and a note that starts with a BOM. ---

#[test]
fn adopt_stops_on_a_note_with_a_bom_that_it_must_edit() {
    let note = "\u{feff}# Note\n\nSee [prime](../procedures/prime.md).\n";
    let r = project(
        "standard",
        "",
        &[
            (
                "docs/procedures/prime.md",
                &doc("# Prime\n\n## Steps\n\nOpen the valve.\n"),
            ),
            ("docs/notes/note.md", note),
        ],
    );
    let file = r.dir.join(".git/answers.toml");
    std::fs::write(&file, "[types]\n\"procedures/prime\" = \"rule\"\n").unwrap();
    let (code, out, err) = r.run(&["adopt", "--answers", &file.display().to_string()]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        format!("{out}{err}").contains("byte order mark"),
        "{out}{err}"
    );
    assert_eq!(r.git_out(&["status", "--porcelain"]), "");
    assert_eq!(
        std::fs::read(r.dir.join("docs/notes/note.md")).unwrap(),
        note.as_bytes()
    );
}

// --- F: the pointer of a part. ---

#[test]
fn a_part_of_a_split_says_where_it_was_split_from() {
    let source = "# Big\n\n## Prime\n\nOpen the inlet.\n\n## Checks\n\nRead the gauge.\n";
    let r = project(
        "standard",
        "",
        &[(
            "docs/notes/big.md",
            &format!("---\ntype: research\n---\n{source}"),
        )],
    );
    let (code, out, err) = r.run(&["mv", "notes/big", "--split"]);
    assert_eq!(code, 0, "{out}{err}");
    let part = r.read("docs/notes/big-prime.md");
    assert!(
        part.contains("This text was split from [Big](big.md). The rest of the text is there.\n"),
        "{part}"
    );
    assert!(!part.contains("The current text is there"), "{part}");
}
