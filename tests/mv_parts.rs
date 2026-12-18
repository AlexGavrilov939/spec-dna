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

// --- Round 3: footnotes, a label that is defined twice, a label that the
// reader folds, a label that the target has, the line of a refusal. ---

fn answers_file(r: &Repo, text: &str) -> String {
    let file = r.dir.join(".git/answers.toml");
    std::fs::write(&file, text).unwrap();
    file.display().to_string()
}

/// A project with the source `docs/procedures/long.md`, and the 2 files that
/// its links name.
fn long_project(body: &str) -> Repo {
    project(
        "standard",
        "",
        &[
            ("docs/procedures/long.md", &doc(body)),
            ("docs/procedures/a.md", &doc("# A\n\n## Steps\n\nDo it.\n")),
            ("docs/procedures/b.md", &doc("# B\n\n## Steps\n\nDo it.\n")),
        ],
    )
}

const FOOTNOTES: &str =
    "# Long\n\n## One\n\nA claim[^1].\n\n## Two\n\n[^1]: Source [a](a.md).\n    More text.\n";

fn has_footnote(text: &str) -> bool {
    text.contains("\n[^1]: Source [a]")
}

#[test]
fn a_split_copies_the_footnote_definition_that_a_part_needs() {
    let r = long_project(FOOTNOTES);
    let (code, out, err) = r.run(&["mv", "procedures/long", "--split"]);
    assert_eq!(code, 0, "{out}{err}");
    for part in ["long-one", "long-two"] {
        let text = r.read(&format!("docs/procedures/{part}.md"));
        assert!(has_footnote(&text), "{part}: {text}");
        assert!(text.contains("    More text."), "{part}: {text}");
    }
    assert_clean(&r, "footnote split");
}

#[test]
fn a_section_move_copies_the_footnote_definition_in_both_directions() {
    // The use moves: the new document needs the definition, with its link.
    let r = long_project(FOOTNOTES);
    let (code, out, err) = r.run(&["mv", "procedures/long#one", "notes/one"]);
    assert_eq!(code, 0, "{out}{err}");
    let moved = r.read("docs/notes/one.md");
    assert!(
        moved.contains("\n[^1]: Source [a](../procedures/a.md).\n    More text."),
        "{moved}"
    );
    assert_clean(&r, "footnote move");
    // The definition moves: the text that stays needs it back.
    let r = long_project(FOOTNOTES);
    let (code, out, err) = r.run(&["mv", "procedures/long#two", "notes/two"]);
    assert_eq!(code, 0, "{out}{err}");
    let stays = r.read("docs/procedures/long.md");
    assert!(has_footnote(&stays), "{stays}");
    assert_clean(&r, "footnote move back");
}

#[test]
fn adopt_split_copies_the_footnote_definition_that_a_part_needs() {
    let budgets = "\n[budgets]\nrequirements = { soft = 100, hard = 200 }\n";
    let fill = "The pump controller reads the level of the tank at each step. ".repeat(4);
    let source = format!(
        "# Tank\n\n## Filling\n\n- **fill-stop**: The controller SHALL stop the pump at 90 percent.\n\nA claim[^1].\n\n{fill}\n\n## Draining\n\n- **drain-stop**: The controller SHALL close the drain at 10 percent.\n\n{fill}\n\n[^1]: Source [prime](../procedures/prime.md).\n"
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
    let file = answers_file(
        &r,
        "[split]\n\"requirements/tank\" = \"split\"\n[budgets]\nhold = true\n",
    );
    let (code, out, err) = r.run(&["adopt", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    let part = r.read("docs/requirements/tank-filling.md");
    assert!(
        part.contains("\n[^1]: Source [prime](../procedures/prime.md)."),
        "{part}"
    );
}

#[test]
fn a_label_that_the_reader_folds_is_the_same_label() {
    // (use, definition): the reader folds case (also `ß` and `ς`), trims and
    // collapses white space.
    let pairs = [
        ("Straße", "STRASSE"),
        ("ΣΑΣ", "σας"),
        ("a  b", "A\tB"),
        ("  gate ", "GATE"),
    ];
    for (used, defined) in pairs {
        let source = format!(
            "# Long\n\n## One\n\nUse [{used}][].\n\n## Two\n\nText.\n\n[{defined}]: a.md\n"
        );
        for how in ["split", "move"] {
            let r = long_project(&source);
            let args: Vec<&str> = if how == "split" {
                vec!["mv", "procedures/long", "--split"]
            } else {
                vec!["mv", "procedures/long#one", "notes/one"]
            };
            let (code, out, err) = r.run(&args);
            assert_eq!(code, 0, "{used}/{defined} {how}: {out}{err}");
            let part = r.read(if how == "split" {
                "docs/procedures/long-one.md"
            } else {
                "docs/notes/one.md"
            });
            assert!(part.contains("a.md"), "{used}/{defined} {how}: {part}");
            assert!(
                part.contains(&format!(
                    "]: {}a.md",
                    if how == "split" { "" } else { "../procedures/" }
                )),
                "{used}/{defined} {how}: {part}"
            );
        }
    }
}

#[test]
fn a_copied_definition_has_the_line_end_of_a_crlf_document() {
    let crlf = |s: &str| {
        doc(s)
            .replace(
                "---\nstatus: active\n---\n",
                "---\r\nstatus: active\r\n---\r\n",
            )
            .replace('\n', "\r\n")
            .replace("---\r\r\n", "---\r\n")
    };
    let source = "# Long\n\n## One\n\nUse [a][k] and a claim[^1].\n\n## Two\n\nText.\n\n[k]: a.md\n\n[^1]: Source.\n";
    let text = crlf(source);
    for how in ["split", "move", "adopt"] {
        let (files, args): (Vec<&str>, Vec<&str>) = match how {
            "split" => (
                vec![
                    "docs/procedures/long-one.md",
                    "docs/procedures/long-two.md",
                    "docs/procedures/long.md",
                ],
                vec!["mv", "procedures/long", "--split"],
            ),
            "move" => (
                vec!["docs/notes/one.md", "docs/procedures/long.md"],
                vec!["mv", "procedures/long#one", "notes/one"],
            ),
            _ => (
                vec![
                    "docs/requirements/tank-filling.md",
                    "docs/requirements/tank.md",
                ],
                vec![],
            ),
        };
        let r = if how == "adopt" {
            let budgets = "\n[budgets]\nrequirements = { soft = 100, hard = 200 }\n";
            let fill = "The pump controller reads the level of the tank at each step. ".repeat(4);
            let body = format!(
                "# Tank\n\n## Filling\n\n- **fill-stop**: The controller SHALL stop the pump at 90 percent.\n\nUse [a][k] and a claim[^1]. {fill}\n\n## Draining\n\n- **drain-stop**: The controller SHALL close the drain at 10 percent.\n\n{fill}\n\n[k]: ../procedures/a.md\n\n[^1]: Source.\n"
            );
            project(
                "standard",
                budgets,
                &[
                    ("docs/requirements/tank.md", &crlf(&body)),
                    ("docs/procedures/a.md", &doc("# A\n\n## Steps\n\nDo it.\n")),
                ],
            )
        } else {
            project(
                "standard",
                "",
                &[
                    ("docs/procedures/long.md", &text),
                    ("docs/procedures/a.md", &doc("# A\n\n## Steps\n\nDo it.\n")),
                ],
            )
        };
        let (code, out, err) = if how == "adopt" {
            let file = answers_file(
                &r,
                "[split]\n\"requirements/tank\" = \"split\"\n[budgets]\nhold = true\n",
            );
            r.run(&["adopt", "--answers", &file])
        } else {
            r.run(&args)
        };
        assert_eq!(code, 0, "{how}: {out}{err}");
        for f in files {
            let t = r.read(f);
            no_bare_lf(&format!("{how} {f}"), &t);
            if f.ends_with("one.md") || f.ends_with("filling.md") {
                assert!(t.contains("\r\n[k]: "), "{how} {f}: {t:?}");
                assert!(t.contains("\r\n[^1]: "), "{how} {f}: {t:?}");
            }
        }
    }
}

#[test]
fn a_target_that_has_the_label_with_another_destination_stops_the_move() {
    let source = "# Long\n\n## One\n\nUse [x][1].\n\n## Two\n\nText.\n\n[1]: b.md\n";
    let make = |target: &str| {
        project(
            "standard",
            "",
            &[
                ("docs/procedures/long.md", &doc(source)),
                ("docs/procedures/a.md", &doc("# A\n\n## Steps\n\nDo it.\n")),
                ("docs/procedures/b.md", &doc("# B\n\n## Steps\n\nDo it.\n")),
                (
                    "docs/notes/c.md",
                    &format!("---\ntype: research\n---\n{target}"),
                ),
            ],
        )
    };
    let r = make("# C\n\n## Text\n\nOld.\n\n[1]: ../procedures/a.md\n");
    let (code, out, err) = r.run(&["mv", "procedures/long#one", "notes/c"]);
    let text = format!("{out}{err}");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("[1]"), "{text}");
    assert!(
        text.contains("docs/notes/c.md") && text.contains("docs/procedures/long.md"),
        "{text}"
    );
    assert!(text.contains("nothing changed"), "{text}");
    assert_eq!(r.git_out(&["status", "--porcelain"]), "");
    // The same destination: nothing is copied, and the move passes.
    let r = make("# C\n\n## Text\n\nOld.\n\n[1]: ../procedures/b.md\n");
    let (code, out, err) = r.run(&["mv", "procedures/long#one", "notes/c"]);
    assert_eq!(code, 0, "{out}{err}");
    let target = r.read("docs/notes/c.md");
    assert_eq!(target.matches("[1]: ").count(), 1, "{target}");
}

// --- The line of a refusal is the line of the source document. ---

#[test]
fn a_refusal_names_the_line_of_the_source_document() {
    // The link has an HTML entity in its destination, so no command can write it.
    // It is on line 7 of the source, after the front matter and 3 more lines.
    let note = "---\nstatus: active\n---\n# Guide\n\n## Steps\n\nSee [x](b&amp;c.md).\n";
    let at = "docs/procedures/guide.md:8";
    let files = [
        ("docs/procedures/guide.md", note),
        (
            "docs/procedures/b&c.md",
            "---\nstatus: active\n---\n# BC\n\n## Steps\n\nDo it.\n",
        ),
    ];
    for args in [
        vec!["mv", "procedures/guide", "notes/guide"],
        vec!["mv", "procedures/guide", "--type", "rule"],
    ] {
        let r = project("standard", "", &files);
        let (code, out, err) = r.run(&args);
        let text = format!("{out}{err}");
        assert_eq!(code, 1, "{args:?}: {text}");
        assert!(text.contains(at), "{args:?}: {text}");
        assert_eq!(r.git_out(&["status", "--porcelain"]), "");
    }
    // A section that moves: the link is in the second section of `long.md`.
    let long = "# Long\n\n## One\n\nText.\n\n## Two\n\nTwo is here.\n\nSee [x](b&amp;c.md).\n";
    let r = project(
        "standard",
        "",
        &[
            ("docs/procedures/long.md", &doc(long)),
            (
                "docs/procedures/b&c.md",
                &doc("# BC\n\n## Steps\n\nDo it.\n"),
            ),
        ],
    );
    let (code, out, err) = r.run(&["mv", "procedures/long#two", "notes/two"]);
    let text = format!("{out}{err}");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("docs/procedures/long.md:14"), "{text}");
    // `--split`: the link names a moved anchor with an entity.
    let long = "# Long\n\n## One\n\nText. See [t](long.md#t&#119;o).\n\n## Two\n\nTwo is here.\n";
    let r = project("standard", "", &[("docs/procedures/long.md", &doc(long))]);
    let (code, out, err) = r.run(&["mv", "procedures/long", "--split"]);
    let text = format!("{out}{err}");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("docs/procedures/long.md:8"), "{text}");
}

// --- Round 4: a footnote of an existing target, a definition in a quote, many labels. ---

const NOTES_LONG: &str =
    "# Long\n\n## Alpha\n\nAlpha claim[^1].\n\n## Beta\n\nBeta.\n\n[^1]: Source: the 2019 audit.\n";

fn notes_project(long: &str, dest: &str) -> Repo {
    project(
        "standard",
        "",
        &[
            (
                "docs/notes/long.md",
                &format!("---\ntype: research\n---\n{long}"),
            ),
            (
                "docs/notes/dest.md",
                &format!("---\ntype: research\n---\n{dest}"),
            ),
            (
                "docs/notes/t.md",
                "---\ntype: research\n---\n# T\n\n## Text\n\nText.\n",
            ),
        ],
    )
}

fn stops_with(r: &Repo, args: &[&str], label: &str) {
    let (code, out, err) = r.run(args);
    let text = format!("{out}{err}");
    assert_eq!(code, 1, "{args:?}: {text}");
    assert!(text.contains(label), "{args:?}: {text}");
    assert!(
        text.contains("docs/notes/dest.md") && text.contains("docs/notes/long.md"),
        "{args:?}: {text}"
    );
    assert!(text.contains("nothing changed"), "{args:?}: {text}");
    assert!(!text.contains("[?]"), "{text}");
    assert_eq!(r.git_out(&["status", "--porcelain"]), "");
}

#[test]
fn a_footnote_that_the_target_defines_with_another_text_stops_the_move() {
    // The moved text uses `[^1]`, and the target says another thing for it.
    let dest = "# Dest\n\n## Own\n\nOwn claim[^1].\n\n[^1]: Source: the vendor sheet.\n";
    let r = notes_project(NOTES_LONG, dest);
    stops_with(&r, &["mv", "notes/long#alpha", "notes/dest"], "[^1]");
    // The moved range defines `[^1]` and the target defines it too.
    let long = "# Long\n\n## Alpha\n\nAlpha claim[^1].\n\n[^1]: Source: the 2019 audit.\n\n## Beta\n\nBeta.\n";
    let r = notes_project(long, dest);
    stops_with(&r, &["mv", "notes/long#alpha", "notes/dest"], "[^1]");
}

#[test]
fn a_footnote_that_the_target_defines_with_the_same_text_is_not_copied() {
    let dest = "# Dest\n\n## Own\n\nOwn claim[^1].\n\n[^1]:   Source: the 2019   audit.\n";
    let r = notes_project(NOTES_LONG, dest);
    let (code, out, err) = r.run(&["mv", "notes/long#alpha", "notes/dest"]);
    assert_eq!(code, 0, "{out}{err}");
    let moved = r.read("docs/notes/dest.md");
    assert_eq!(moved.matches("[^1]:").count(), 1, "{moved}");
    assert!(moved.contains("Alpha claim[^1]."), "{moved}");
}

#[test]
fn a_moved_footnote_that_the_target_defines_with_the_same_text_passes() {
    let long = "# Long\n\n## Alpha\n\nAlpha claim[^1].\n\n[^1]: Source: the 2019 audit.\n\n## Beta\n\nBeta.\n";
    let dest = "# Dest\n\n## Own\n\nOwn claim[^1].\n\n[^1]: Source: the 2019 audit.\n";
    let r = notes_project(long, dest);
    let (code, out, err) = r.run(&["mv", "notes/long#alpha", "notes/dest"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.read("docs/notes/dest.md").contains("Alpha claim[^1]."));
}

#[test]
fn a_footnote_with_the_same_text_that_uses_a_label_with_another_nested_definition_stops_the_move() {
    // The text of `[^1]` is the same in both files, but it uses `[^2]`, and the
    // target defines `[^2]` in another way. The moved claim would give the
    // wrong source, so the move stops (it never gives the text of the target).
    let long =
        "# Long\n\n## One\n\nA claim[^1].\n\n## Two\n\nText.\n\n[^1]: See[^2].\n\n[^2]: Deep.\n";
    let dest = "# Dest\n\n## Steps\n\nDo it[^1].\n\n[^1]: See[^2].\n\n[^2]: Other.\n";
    let r = notes_project(long, dest);
    let (code, out, err) = r.run(&["mv", "notes/long#one", "notes/dest"]);
    let text = format!("{out}{err}");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("[^2]"), "{text}");
    assert!(r.read("docs/notes/dest.md").contains("[^2]: Other."));
    assert_eq!(r.git_out(&["status", "--porcelain"]), "");
    // The same nested text passes.
    let dest_same = "# Dest\n\n## Steps\n\nDo it[^1].\n\n[^1]: See[^2].\n\n[^2]: Deep.\n";
    let r = notes_project(long, dest_same);
    let (code, out, err) = r.run(&["mv", "notes/long#one", "notes/dest"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_footnote_label_that_differs_only_in_case_is_the_same_footnote() {
    // The target writes the label of the nested footnote with a capital. The
    // reader folds the case, so this is one footnote and the move passes.
    let long =
        "# Long\n\n## One\n\nA claim[^1].\n\n## Two\n\nText.\n\n[^1]: See[^a].\n\n[^a]: Deep.\n";
    let dest = "# Dest\n\n## Steps\n\nDo it[^1].\n\n[^1]: See[^a].\n\n[^A]: Deep.\n";
    let r = notes_project(long, dest);
    let (code, out, err) = r.run(&["mv", "notes/long#one", "notes/dest"]);
    assert_eq!(code, 0, "{out}{err}");
    // A direct use of the label with another case passes the same way.
    let long = "# Long\n\n## One\n\nA claim[^a].\n\n## Two\n\nText.\n\n[^a]: Deep.\n";
    let dest = "# Dest\n\n## Steps\n\nDo it[^A].\n\n[^A]: Deep.\n";
    let r = notes_project(long, dest);
    let (code, out, err) = r.run(&["mv", "notes/long#one", "notes/dest"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_footnote_with_the_same_text_that_uses_a_link_label_with_another_destination_stops_the_move() {
    let long =
        "# Long\n\n## One\n\nA claim[^1].\n\n## Two\n\nText.\n\n[^1]: See [x][k].\n\n[k]: a.md\n";
    let dest = "# Dest\n\n## Steps\n\nDo it[^1].\n\n[^1]: See [x][k].\n\n[k]: b.md\n";
    let r = notes_project(long, dest);
    let (code, out, err) = r.run(&["mv", "notes/long#one", "notes/dest"]);
    let text = format!("{out}{err}");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("[k]"), "{text}");
    assert_eq!(r.git_out(&["status", "--porcelain"]), "");
}

#[test]
fn a_definition_in_a_quote_is_copied_as_one_unit_without_the_quote_marks() {
    for (label, def, want) in [
        ("next line", "> [k]:\n> t.md\n", "\n[k]:\nt.md\n"),
        (
            "title line",
            "> [k]: t.md\n> \"The title\"\n",
            "\n[k]: t.md\n\"The title\"\n",
        ),
        (
            "next line and title",
            "> [k]:\n> t.md\n> \"The title\"\n",
            "\n[k]:\nt.md\n\"The title\"\n",
        ),
    ] {
        let long =
            format!("# Long\n\nIntro [x][k].\n\n## Alpha\n\nAlpha.\n\n{def}\n## Beta\n\nBeta.\n");
        for args in [
            vec!["mv", "notes/long#alpha", "other/alpha"],
            vec!["mv", "notes/long", "--split"],
        ] {
            let r = notes_project(&long, "# Dest\n\n## Own\n\nOwn.\n");
            let (code, out, err) = r.run(&args);
            assert_eq!(code, 0, "{label} {args:?}: {out}{err}");
            let stays = r.read("docs/notes/long.md");
            assert!(stays.contains(want), "{label} {args:?}: {stays:?}");
            assert!(!stays.contains("> "), "{label} {args:?}: {stays}");
            assert_clean(&r, &format!("{label} {args:?}"));
        }
    }
}

// --- Round 5: a document that only links to the moved text, a label that the
// source defines twice, and the edits that overlap. ---

fn plain(path: &str, body: &str) -> (String, String) {
    (
        path.to_string(),
        format!("---\ntype: research\n---\n{body}"),
    )
}

fn files_project(files: &[(String, String)]) -> Repo {
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    project("standard", "", &refs)
}

/// The bystander keeps its own definitions, and gets no other one.
fn assert_bystander(r: &Repo, path: &str, label: &str) {
    let text = r.read(path);
    assert!(text.contains("\n[k]: valves.md\n"), "{label}: {text}");
    assert!(text.contains("\n[^1]: Valves note.\n"), "{label}: {text}");
    assert!(!text.contains("Long note"), "{label}: {text}");
    assert!(!text.contains("[k]: long.md"), "{label}: {text}");
}

const LONG_K: &str =
    "# Long\n\n## One\n\nUse [a][k].[^1]\n\n## Two\n\nMore.\n\n[k]: long.md\n\n[^1]: Long note.\n";
const VALVES: &str = "# Valves\n\n## Steps\n\nSee [one](long.md#one), [v][k].[^1]\n\n[k]: valves.md\n\n[^1]: Valves note.\n";

#[test]
fn a_document_that_only_links_to_the_moved_text_keeps_its_own_definitions() {
    let files = [
        plain("docs/procedures/long.md", LONG_K),
        plain("docs/procedures/valves.md", VALVES),
    ];
    // A section move.
    let r = files_project(&files);
    let (code, out, err) = r.run(&["mv", "procedures/long#one", "procedures/fresh"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_bystander(&r, "docs/procedures/valves.md", "section move");
    assert!(r.read("docs/procedures/valves.md").contains("fresh.md#one"));
    // `--split`.
    let r = files_project(&files);
    let (code, out, err) = r.run(&["mv", "procedures/long", "--split"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_bystander(&r, "docs/procedures/valves.md", "split");
    // `--type`.
    let r = files_project(&files);
    let (code, out, err) = r.run(&["mv", "procedures/long", "--type", "rule"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_bystander(&r, "docs/procedures/valves.md", "type");
}

#[test]
fn a_text_that_is_no_reference_in_the_source_is_no_use_in_a_document_that_links() {
    let tanks = "# Tanks\n\n## One\n\nUse [s][shared]. A[^1].\n\n## Two\n\nText.\n\n[shared]: ../notes/secret.md\n\n[^1]: Tank note.\n";
    let pumps = "# Pumps\n\nSee [t](tanks.md#one). Text with [s][shared]. And a literal a[^1].\n";
    let files = [
        plain("docs/notes/tanks.md", tanks),
        plain("docs/notes/pumps.md", pumps),
        plain("docs/notes/secret.md", "# Secret\n\n## Text\n\nText.\n"),
    ];
    for args in [
        vec!["mv", "notes/tanks#one", "notes/fresh"],
        vec!["mv", "notes/tanks", "--split"],
    ] {
        let r = files_project(&files);
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        let text = r.read("docs/notes/pumps.md");
        assert!(!text.contains("]: "), "{args:?}: {text}");
        assert!(!text.contains("Tank note"), "{args:?}: {text}");
    }
}

#[test]
fn adopt_with_a_type_change_and_a_split_keeps_the_definitions_of_the_linking_document() {
    let budgets = "\n[budgets]\nresearch = { soft = 100, hard = 200 }\n";
    let fill = "The pump controller reads the level of the tank at each step. ".repeat(4);
    let tanks = format!(
        "# Tanks\n\n## One\n\nUse [s][shared]. {fill}\n\n## Two\n\n{fill}\n\n[shared]: ../procedures/pumps.md\n"
    );
    let pumps = "# Pumps\n\n## Steps\n\nSee [t](../notes/tanks.md#one). Shared [s][shared].\n";
    let r = project(
        "standard",
        budgets,
        &[
            (
                "docs/notes/tanks.md",
                &format!("---\ntype: research\n---\n{tanks}"),
            ),
            ("docs/procedures/pumps.md", &doc(pumps)),
        ],
    );
    let file = answers_file(
        &r,
        "[types]\n\"procedures/pumps\" = \"rule\"\n[split]\n\"notes/tanks\" = \"split\"\n[budgets]\nhold = true\n",
    );
    let (code, out, err) = r.run(&["adopt", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("docs/rules/pumps.md");
    assert!(!text.contains("[shared]:"), "{text}");
    let (code, out, err) = r.run(&["check", "--staged"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_label_that_the_source_defines_twice_stops_the_move() {
    let foot = "# Long\n\n## Alpha\n\nFirst claim.[^1]\n\n[^1]: Source A says so.\n\n## Beta\n\nSecond claim.[^1]\n\n[^1]: Source B says otherwise.\n";
    let link =
        "# Long\n\n## Alpha\n\nUse [x][k].\n\n[k]: a.md\n\n## Beta\n\nUse [y][k].\n\n[k]: b.md\n";
    for (label, body, want) in [("footnote", foot, "[^1]"), ("link", link, "[k]")] {
        for args in [
            vec!["mv", "procedures/long#beta", "procedures/fresh"],
            vec!["mv", "procedures/long", "--split"],
        ] {
            let r = long_project(body);
            let (code, out, err) = r.run(&args);
            let text = format!("{out}{err}");
            assert_eq!(code, 1, "{label} {args:?}: {text}");
            assert!(
                text.contains(&format!(
                    "the label `{want}` is defined 2 times in `docs/procedures/long.md`"
                )),
                "{label} {args:?}: {text}"
            );
            assert!(text.contains("remove one"), "{text}");
            assert_eq!(
                r.git_out(&["status", "--porcelain"]),
                "",
                "{label} {args:?}"
            );
        }
    }
}

#[test]
fn a_duplicate_footnote_with_a_definition_inside_never_panics() {
    // Both definitions are in the moved section, so nothing is copied and
    // nothing is lost. The command ends with exit code 0 or 1, never with a panic.
    let body = "# Long\n\n## One\n\nClaim.[^n] See [x][k].\n\n[^n]: First.\n\n[^n]: Second.\n\n    [k]: a.md\n\n## Two\n\nText.\n";
    let r = long_project(body);
    let (code, out, err) = r.run(&["mv", "procedures/long", "--split"]);
    assert!(code == 0 || code == 1, "{out}{err}");
    assert!(!format!("{out}{err}").contains("panicked"), "{out}{err}");
    if code == 0 {
        let part = r.read("docs/procedures/long-one.md");
        assert!(
            part.contains("First.") && part.contains("Second."),
            "{part}"
        );
    } else {
        assert_eq!(r.git_out(&["status", "--porcelain"]), "");
    }
}

#[test]
fn adopt_split_keeps_the_definitions_of_a_document_that_links_to_the_part() {
    let budgets = "\n[budgets]\nrequirements = { soft = 100, hard = 200 }\n";
    let fill = "The pump controller reads the level of the tank at each step. ".repeat(4);
    let tank = format!(
        "# Tank\n\n## Filling\n\n- **fill-stop**: The controller SHALL stop the pump at 90 percent.\n\nUse [a][k].[^1] {fill}\n\n## Draining\n\n- **drain-stop**: The controller SHALL close the drain at 10 percent.\n\n{fill}\n\n[k]: ../procedures/prime.md\n\n[^1]: Tank note.\n"
    );
    let by = "# By\n\nSee [f](../requirements/tank.md#filling), [v][k].[^1]\n\n[k]: valves.md\n\n[^1]: By note.\n";
    let r = project(
        "standard",
        budgets,
        &[
            ("docs/requirements/tank.md", &doc(&tank)),
            (
                "docs/notes/by.md",
                &format!("---\ntype: research\n---\n{by}"),
            ),
            (
                "docs/notes/valves.md",
                "---\ntype: research\n---\n# V\n\n## T\n\nText.\n",
            ),
            (
                "docs/procedures/prime.md",
                &doc("# Prime\n\n## Steps\n\nGo.\n"),
            ),
        ],
    );
    let file = answers_file(
        &r,
        "[split]\n\"requirements/tank\" = \"split\"\n[budgets]\nhold = true\n",
    );
    let (code, out, err) = r.run(&["adopt", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("docs/notes/by.md");
    assert!(text.contains("\n[k]: valves.md\n"), "{text}");
    assert!(text.contains("\n[^1]: By note.\n"), "{text}");
    assert!(
        !text.contains("Tank note") && !text.contains("prime.md"),
        "{text}"
    );
}

// --- Round 6: a use inside a copied definition, a duplicate that nothing uses,
// a second split. ---

fn has(text: &str, line: &str) -> bool {
    text.contains(&format!("\n{line}\n"))
}

const FN_LINK: &str =
    "# Long\n\n## One\n\nA claim[^1].\n\n## Two\n\nText.\n\n[^1]: Source [x][k].\n\n[k]: a.md\n";
const FN_LINK_STAY: &str =
    "# Long\n\n## One\n\nA claim[^1].\n\n[^1]: Source [x][k].\n\n## Two\n\nText.\n\n[k]: a.md\n";
const FN_NESTED: &str =
    "# Long\n\n## One\n\nA claim[^1].\n\n## Two\n\nText.\n\n[^1]: See[^2].\n\n[^2]: Deep.\n";

#[test]
fn a_reference_inside_a_copied_footnote_gets_its_definition() {
    // The part gets the footnote, and the label that the footnote uses.
    let r = long_project(FN_LINK);
    let (code, out, err) = r.run(&["mv", "procedures/long", "--split"]);
    assert_eq!(code, 0, "{out}{err}");
    let part = r.read("docs/procedures/long-one.md");
    assert!(has(&part, "[^1]: Source [x][k]."), "{part}");
    assert!(has(&part, "[k]: a.md"), "{part}");
    // The text that stays gets both back from the moved range.
    let r = long_project(FN_LINK);
    let (code, out, err) = r.run(&["mv", "procedures/long#two", "research/two"]);
    assert_eq!(code, 0, "{out}{err}");
    let stays = r.read("docs/procedures/long.md");
    assert!(has(&stays, "[^1]: Source [x][k]."), "{stays}");
    assert!(has(&stays, "[k]: a.md"), "{stays}");
    // The footnote stays, and the label that it uses leaves.
    let r = long_project(FN_LINK_STAY);
    let (code, out, err) = r.run(&["mv", "procedures/long#two", "research/two"]);
    assert_eq!(code, 0, "{out}{err}");
    let stays = r.read("docs/procedures/long.md");
    assert!(has(&stays, "[k]: a.md"), "{stays}");
    assert_clean(&r, "footnote stays");
}

#[test]
fn a_footnote_inside_a_copied_footnote_gets_its_definition() {
    let r = long_project(FN_NESTED);
    let (code, out, err) = r.run(&["mv", "procedures/long", "--split"]);
    assert_eq!(code, 0, "{out}{err}");
    let part = r.read("docs/procedures/long-one.md");
    assert!(part.contains("[^1]: See[^2]."), "{part}");
    assert!(part.contains("[^2]: Deep."), "{part}");
    let r = long_project(FN_NESTED);
    let (code, out, err) = r.run(&["mv", "procedures/long#two", "research/two"]);
    assert_eq!(code, 0, "{out}{err}");
    let stays = r.read("docs/procedures/long.md");
    assert!(stays.contains("[^1]: See[^2]."), "{stays}");
    assert!(stays.contains("[^2]: Deep."), "{stays}");
}

#[test]
fn adopt_split_copies_the_definitions_that_a_copied_footnote_uses() {
    let budgets = "\n[budgets]\nrequirements = { soft = 100, hard = 200 }\n";
    let fill = "The pump controller reads the level of the tank at each step. ".repeat(4);
    let source = format!(
        "# Tank\n\n## Filling\n\n- **fill-stop**: The controller SHALL stop the pump at 90 percent.\n\nA claim[^1]. {fill}\n\n## Draining\n\n- **drain-stop**: The controller SHALL close the drain at 10 percent.\n\n{fill}\n\n[^1]: See[^2] and [p][k].\n\n[^2]: Deep.\n\n[k]: ../procedures/prime.md\n"
    );
    let r = project(
        "standard",
        budgets,
        &[
            ("docs/requirements/tank.md", &doc(&source)),
            (
                "docs/procedures/prime.md",
                &doc("# Prime\n\n## Steps\n\nGo.\n"),
            ),
        ],
    );
    let file = answers_file(
        &r,
        "[split]\n\"requirements/tank\" = \"split\"\n[budgets]\nhold = true\n",
    );
    let (code, out, err) = r.run(&["adopt", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    let part = r.read("docs/requirements/tank-filling.md");
    assert!(part.contains("[^2]: Deep."), "{part}");
    assert!(part.contains("[k]: ../procedures/prime.md"), "{part}");
}

const UNUSED_DUP: &str =
    "# Long\n\n## One\n\nUse [x][k].\n\n## Two\n\nText.\n\n[k]: a.md\n[old]: a.md\n[old]: b.md\n";

#[test]
fn a_duplicate_label_that_nothing_uses_does_not_stop_the_move() {
    for args in [
        vec!["mv", "procedures/long#two", "research/two"],
        vec!["mv", "procedures/long", "--split"],
    ] {
        let r = long_project(UNUSED_DUP);
        let (code, out, err) = r.run(&args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        // The text that stays keeps its definition of the label that it uses.
        let one = if args.contains(&"--split") {
            r.read("docs/procedures/long-one.md")
        } else {
            r.read("docs/procedures/long.md")
        };
        assert!(has(&one, "[k]: a.md"), "{args:?}: {one}");
        assert!(!one.contains("[old]"), "{args:?}: {one}");
    }
    let budgets = "\n[budgets]\nrequirements = { soft = 100, hard = 200 }\n";
    let fill = "The pump controller reads the level of the tank at each step. ".repeat(4);
    let source = format!(
        "# Tank\n\n## Filling\n\n- **fill-stop**: The controller SHALL stop the pump at 90 percent.\n\nUse [x][k]. {fill}\n\n## Draining\n\n- **drain-stop**: The controller SHALL close the drain at 10 percent.\n\n{fill}\n\n[k]: ../procedures/prime.md\n[old]: ../procedures/prime.md\n[old]: ../procedures/other.md\n"
    );
    let r = project(
        "standard",
        budgets,
        &[
            ("docs/requirements/tank.md", &doc(&source)),
            (
                "docs/procedures/prime.md",
                &doc("# Prime\n\n## Steps\n\nGo.\n"),
            ),
        ],
    );
    let file = answers_file(
        &r,
        "[split]\n\"requirements/tank\" = \"split\"\n[budgets]\nhold = true\n",
    );
    let (code, out, err) = r.run(&["adopt", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn definitions_with_the_same_text_do_not_stop_the_move() {
    let body = "# Long\n\n## One\n\nUse [x][k] and a claim[^1].\n\n## Two\n\nText.\n\n[k]: a.md\n[k]: a.md\n\n[^1]: Same.\n\n[^1]: Same.\n";
    let r = long_project(body);
    let (code, out, err) = r.run(&["mv", "procedures/long#two", "research/two"]);
    assert_eq!(code, 0, "{out}{err}");
    let stays = r.read("docs/procedures/long.md");
    assert!(has(&stays, "[k]: a.md"), "{stays}");
    assert!(stays.contains("[^1]: Same."), "{stays}");
}

#[test]
fn a_second_split_is_no_move_and_writes_no_file() {
    let body = "# Long\n\nIntro [x][k].\n\n## One\n\nA.\n\n## Two\n\nB.\n\n[k]: a.md\n";
    let r = long_project(body);
    let (code, out, err) = r.run(&["mv", "procedures/long", "--split"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("split");
    let before = r.git_out(&["ls-files"]);
    let (code, out, err) = r.run(&["mv", "procedures/long", "--split"]);
    let text = format!("{out}{err}");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("no level 2"), "{text}");
    assert_eq!(r.git_out(&["status", "--porcelain"]), "");
    assert_eq!(r.git_out(&["ls-files"]), before);
}
