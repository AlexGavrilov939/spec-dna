//! Tests of the forms of a link destination that `mv`, `mv --type` and
//! `adopt` follow when a document moves: a destination in angle brackets, a
//! percent-encoded one, an anchor, a title, a reference definition and an
//! image, in a document that is no locked text and in the locked text of an
//! accepted decision. A form must give the same result as the plain link
//! `[x](../procedures/prime.md)`. The fixtures use example names only.

mod common;

use common::*;

const CONFIG: &str = "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\n\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";

/// The old path of the moved document, as the other documents write it.
const OLD: &str = "../procedures/prime.md";

/// A place of the destination in a text of a form.
const HOLE: &str = "{D}";

/// The texts of the forms. `{D}` is the destination, with the anchor.
const FORMS: &[(&str, &str, &str)] = &[
    ("link", "See [x]({D}).\n", ""),
    ("anchor", "See [x]({D}).\n", "#steps"),
    ("title", "See [x]({D} \"t\").\n", ""),
    ("single-title", "See [x]({D} 'title').\n", ""),
    ("anchor-title", "See [x]({D} \"t\").\n", "#steps"),
    ("reference", "See [x][r].\n\n[r]: {D}\n", ""),
    ("reference-title", "See [x][r].\n\n[r]: {D} \"t\"\n", ""),
    ("reference-anchor", "See [x][r].\n\n[r]: {D}\n", "#steps"),
    ("image", "See ![i]({D}).\n", ""),
];

/// How a destination is written.
#[derive(Clone, Copy, Debug)]
enum Style {
    Plain,
    Angle,
    /// `%6d`: a lower-case escape of a letter.
    EscLower,
    /// `%6D`: an upper-case escape of a letter.
    EscUpper,
    /// `%2F` for each slash.
    SlashUpper,
    /// `%2f` for each slash.
    SlashLower,
    /// Angle brackets and `%6D`.
    AngleEsc,
}

const STYLES: &[Style] = &[
    Style::Plain,
    Style::Angle,
    Style::EscLower,
    Style::EscUpper,
    Style::SlashUpper,
    Style::SlashLower,
    Style::AngleEsc,
];

/// The destination of `path` in a style, `old` for the text before the move.
/// A new path has no letter that needs an escape, so the escape of a letter
/// goes away and the slash style stays.
fn dest(style: Style, path: &str, anchor: &str, old: bool) -> String {
    let body = match style {
        Style::Plain | Style::Angle => path.to_string(),
        Style::EscLower if old => path.replace('m', "%6d"),
        Style::EscUpper | Style::AngleEsc if old => path.replace('m', "%6D"),
        Style::EscLower | Style::EscUpper | Style::AngleEsc => path.to_string(),
        Style::SlashUpper => path.replace('/', "%2F"),
        Style::SlashLower => path.replace('/', "%2f"),
    };
    match style {
        Style::Angle | Style::AngleEsc => format!("<{body}{anchor}>"),
        _ => format!("{body}{anchor}"),
    }
}

fn text_of(form: usize, style: Style, path: &str, old: bool) -> String {
    let (_, template, anchor) = FORMS[form];
    template.replace(HOLE, &dest(style, path, anchor, old))
}

/// The label of each document of the matrix and its number.
fn name(form: usize, style: usize) -> String {
    format!("{}-{style}", FORMS[form].0)
}

const PRIME: &str = "---\nstatus: active\n---\n# Prime\n\n## Steps\n\nOpen the inlet. See [note](<../notes/by.md#top> \"t\") and [other](../procedures/other.md).\n";
const OTHER: &str = "---\nstatus: active\n---\n# Other\n\n## Steps\n\nOpen the outlet.\n";
const BYSTANDER: &str = "# Bystander\n\n## Top\n\nSee [a](<../procedures/other.md>), [b](../procedures/%6fther.md#steps), [c](<https://example.org/a b>) and [d](<../img/a b.png> \"t\").\n";

/// The project: for each form and style, a research document and an accepted
/// decision with that form as its only link to the moved document.
fn project(commit_to: &str) -> Repo {
    let r = Repo::with_config(CONFIG);
    r.write("docs/procedures/prime.md", PRIME);
    r.write("docs/procedures/other.md", OTHER);
    r.write("docs/img/a b.png", "png");
    r.write(
        "docs/notes/by.md",
        &format!("---\ntype: research\n---\n{BYSTANDER}"),
    );
    for form in 0..FORMS.len() {
        for (s, style) in STYLES.iter().enumerate() {
            let body = text_of(form, *style, OLD, true);
            let n = name(form, s);
            r.write(
                &format!("docs/notes/{n}.md"),
                &format!("---\ntype: research\n---\n# Note {n}\n\n## Text\n\n{body}"),
            );
            r.write(
                &format!("docs/decisions/{n}.md"),
                &format!("---\nstatus: accepted\n---\n# Kind {n}\n\n## Decision Outcome\n\nUse it.\n\n{body}"),
            );
        }
    }
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["switch", "-q", "-c", commit_to]);
    r
}

/// Each form is as the plain link is: the new destination in the same style.
/// `moved` is the new path of the destination, as the other documents write
/// it.
fn assert_followed(r: &Repo, moved: &str) {
    let mut wrong = Vec::new();
    for form in 0..FORMS.len() {
        for (s, style) in STYLES.iter().enumerate() {
            let n = name(form, s);
            let want = text_of(form, *style, moved, false);
            for dir in ["notes", "decisions"] {
                let path = format!("docs/{dir}/{n}.md");
                let text = r.read(&path);
                if !text.ends_with(&want) {
                    wrong.push(format!(
                        "{path}: want `{}`, got `{}`",
                        want.trim(),
                        text.trim()
                    ));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} forms not followed:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    // A link that does not name the moved document keeps its bytes.
    assert_eq!(
        r.read("docs/notes/by.md"),
        format!("---\ntype: research\n---\n{BYSTANDER}")
    );
}

/// The result passes `check`: no error, and no link to a path that is gone.
fn assert_clean(r: &Repo) {
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("no longer exists"), "{out}");
    assert!(!out.contains("SD102"), "{out}");
    r.commit("change");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD405"), "{out}");
}

fn answers(r: &Repo, text: &str) -> String {
    let path = r.dir.join(".git/answers.toml");
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

#[test]
fn mv_follows_each_form_of_a_destination() {
    let r = project("work");
    let (code, out, err) = r.run(&["mv", "procedures/prime", "procedures/deep/prime2"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_followed(&r, "../procedures/deep/prime2.md");
    // The moved document follows its own links: one level down, with the
    // angle brackets, the anchor and the title.
    let moved = r.read("docs/procedures/deep/prime2.md");
    assert!(
        moved.contains("[note](<../../notes/by.md#top> \"t\") and [other](../other.md)"),
        "{moved}"
    );
    assert_clean(&r);
}

#[test]
fn mv_type_follows_each_form_of_a_destination() {
    let r = project("work");
    let (code, out, err) = r.run(&["mv", "procedures/prime", "--type", "rule"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_followed(&r, "../rules/prime.md");
    assert_clean(&r);
}

#[test]
fn adopt_follows_each_form_of_a_destination() {
    let r = project("adopt");
    let file = answers(&r, "[types]\n\"procedures/prime\" = \"rule\"\n");
    let (code, out, err) = r.run(&["adopt", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    assert_followed(&r, "../rules/prime.md");
    assert_clean(&r);
}

#[test]
fn a_dry_run_of_adopt_names_no_kept_link_for_a_form_that_follows() {
    let r = project("adopt");
    let file = answers(&r, "[types]\n\"procedures/prime\" = \"rule\"\n");
    let (code, out, err) = r.run(&["adopt", "--dry-run", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("kept the link"), "{out}");
}

#[test]
fn a_moved_document_with_a_space_or_a_letter_beyond_ascii_keeps_the_style() {
    let r = Repo::with_config(CONFIG);
    let doc = "---\nstatus: active\n---\n# Doc\n\n## Steps\n\nOpen.\n";
    r.write("docs/procedures/two words.md", doc);
    r.write("docs/procedures/r\u{e9}sum\u{e9}.md", doc);
    r.write("docs/procedures/na\u{ef}ve.md", doc);
    let links = [
        (
            "angle",
            "See [x](<../procedures/two words.md#steps> \"t\").\n",
        ),
        ("space", "See [x](../procedures/two%20words.md).\n"),
        (
            "space-anchor",
            "See [x](../procedures/two%20words.md#steps).\n",
        ),
        ("upper", "See [x](../procedures/r%C3%A9sum%C3%A9.md).\n"),
        ("lower", "See [x](<../procedures/na%c3%afve.md>).\n"),
    ];
    for (n, text) in links {
        r.write(
            &format!("docs/notes/{n}.md"),
            &format!("---\ntype: research\n---\n# Note\n\n## Text\n\n{text}"),
        );
        // The same link in the locked text of an accepted decision.
        r.write(
            &format!("docs/decisions/{n}.md"),
            &format!(
                "---\nstatus: accepted\n---\n# Kind {n}\n\n## Decision Outcome\n\nUse it.\n\n{text}"
            ),
        );
    }
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["switch", "-q", "-c", "work"]);
    for from in ["two words", "r\u{e9}sum\u{e9}", "na\u{ef}ve"] {
        let (code, out, err) = r.run(&["mv", &format!("procedures/{from}"), "--type", "rule"]);
        assert_eq!(code, 0, "{from}: {out}{err}");
    }
    let got = |n: &str| r.read(&format!("docs/notes/{n}.md"));
    for n in ["angle", "space", "space-anchor", "upper", "lower"] {
        let (note, decision) = (got(n), r.read(&format!("docs/decisions/{n}.md")));
        let link = |t: &str| t.rsplit("See ").next().unwrap().to_string();
        assert_eq!(link(&note), link(&decision), "{n}");
    }
    assert!(
        got("angle").ends_with("See [x](<../rules/two words.md#steps> \"t\").\n"),
        "{}",
        got("angle")
    );
    assert!(
        got("space").ends_with("See [x](../rules/two%20words.md).\n"),
        "{}",
        got("space")
    );
    assert!(
        got("space-anchor").ends_with("See [x](../rules/two%20words.md#steps).\n"),
        "{}",
        got("space-anchor")
    );
    assert!(
        got("upper").ends_with("See [x](../rules/r%C3%A9sum%C3%A9.md).\n"),
        "{}",
        got("upper")
    );
    assert!(
        got("lower").ends_with("See [x](<../rules/na%c3%afve.md>).\n"),
        "{}",
        got("lower")
    );
    assert_clean(&r);
}

const PUMP: &str = "---\nstatus: active\n---\n# Pump\n\n## Requirements\n\n- **stop**: The controller SHALL stop the pump at 90 percent.\n\n## Limits\n\nThe tank holds 10 units.\n\n## Service\n\nA person checks the seal each month.\n";

#[test]
fn a_section_move_follows_the_anchor_forms_too() {
    let r = Repo::with_config(CONFIG);
    r.write("docs/requirements/pump.md", PUMP);
    let links = [
        ("plain", "See [x](../requirements/pump.md#limits).\n"),
        (
            "angle",
            "See [x](<../requirements/pump.md#limits> \"t\").\n",
        ),
        ("esc", "See [x](..%2Frequirements%2Fpump.md#limits).\n"),
        ("esc-anchor", "See [x](../requirements/pump.md#%6cimits).\n"),
        (
            "ref",
            "See [x][r].\n\n[r]: <../requirements/pump.md#limits>\n",
        ),
    ];
    for (n, text) in links {
        r.write(
            &format!("docs/notes/{n}.md"),
            &format!("---\ntype: research\n---\n# Note {n}\n\n## Text\n\n{text}"),
        );
        r.write(
            &format!("docs/decisions/{n}.md"),
            &format!(
                "---\nstatus: accepted\n---\n# Kind {n}\n\n## Decision Outcome\n\nUse it.\n\n{text}"
            ),
        );
    }
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["switch", "-q", "-c", "work"]);
    let (code, out, err) = r.run(&["mv", "requirements/pump#limits", "research/tank"]);
    assert_eq!(code, 0, "{out}{err}");
    let want = [
        ("plain", "See [x](../research/tank.md#limits).\n"),
        ("angle", "See [x](<../research/tank.md#limits> \"t\").\n"),
        ("esc", "See [x](..%2Fresearch%2Ftank.md#limits).\n"),
        ("esc-anchor", "See [x](../research/tank.md#limits).\n"),
        ("ref", "See [x][r].\n\n[r]: <../research/tank.md#limits>\n"),
    ];
    let mut wrong = Vec::new();
    for (n, text) in want {
        for dir in ["notes", "decisions"] {
            let got = r.read(&format!("docs/{dir}/{n}.md"));
            if !got.ends_with(text) {
                wrong.push(format!("docs/{dir}/{n}.md: {got}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_clean(&r);
}

// --- A name with parentheses, fences and code spans, and a BOM. ---

/// The forms of a link to the document `procedures/a(1)`, each in a research
/// document and in an accepted decision. `{P}` is the new path of the target
/// without `.md`, and `{E}` the same with `%28` and `%29`. Each form is the only link of its document.
const PARENS: &[(&str, &str, &str)] = &[
    (
        "inline",
        "See [a](../procedures/a(1).md).\n",
        "See [a]({P}.md).\n",
    ),
    (
        "inline-anchor",
        "See [a](../procedures/a(1).md#steps \"t\").\n",
        "See [a]({P}.md#steps \"t\").\n",
    ),
    (
        "angle",
        "See [a](<../procedures/a(1).md>).\n",
        "See [a](<{P}.md>).\n",
    ),
    (
        "escape",
        "See [a](../procedures/a%281%29.md).\n",
        "See [a]({E}.md).\n",
    ),
    (
        "definition",
        "See [r].\n\n[r]: ../procedures/a(1).md\n",
        "See [r].\n\n[r]: {P}.md\n",
    ),
    (
        "definition-angle",
        "See [r].\n\n[r]: <../procedures/a(1).md> \"t\"\n",
        "See [r].\n\n[r]: <{P}.md> \"t\"\n",
    ),
];

fn parens_project(branch: &str) -> Repo {
    let r = Repo::with_config(CONFIG);
    r.write(
        "docs/procedures/a(1).md",
        "---\nstatus: active\n---\n# A\n\n## Steps\n\nOpen the inlet.\n",
    );
    for (n, text, _) in PARENS {
        r.write(
            &format!("docs/notes/{n}.md"),
            &format!("---\ntype: research\n---\n# Note {n}\n\n## Text\n\n{text}"),
        );
        r.write(
            &format!("docs/decisions/{n}.md"),
            &format!(
                "---\nstatus: accepted\n---\n# Kind {n}\n\n## Decision Outcome\n\nUse it.\n\n{text}"
            ),
        );
    }
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["switch", "-q", "-c", branch]);
    r
}

/// `new` is the new path without `.md`, as the other documents write it, and
/// `esc` its form with `%28` and `%29`.
fn assert_parens(r: &Repo, new: &str, esc: &str) {
    let mut wrong = Vec::new();
    for (n, _, want) in PARENS {
        let want = want.replace("{P}", new).replace("{E}", esc);
        for dir in ["notes", "decisions"] {
            let got = r.read(&format!("docs/{dir}/{n}.md"));
            if !got.ends_with(&want) {
                wrong.push(format!("docs/{dir}/{n}.md: want `{want}` in `{got}`"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_clean(r);
}

#[test]
fn mv_follows_a_name_with_parentheses_in_each_form() {
    let r = parens_project("work");
    let (code, out, err) = r.run(&["mv", "procedures/a(1)", "procedures/deep/moved"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_parens(&r, "../procedures/deep/moved", "../procedures/deep/moved");
}

#[test]
fn mv_type_and_adopt_follow_a_name_with_parentheses_in_each_form() {
    let r = parens_project("work");
    let (code, out, err) = r.run(&["mv", "procedures/a(1)", "--type", "rule"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_parens(&r, "../rules/a(1)", "../rules/a%281%29");
    let r = parens_project("adopt");
    let file = answers(&r, "[types]\n\"procedures/a(1)\" = \"rule\"\n");
    let (code, out, err) = r.run(&["adopt", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    assert_parens(&r, "../rules/a(1)", "../rules/a%281%29");
}

fn prime_project(body: &str) -> Repo {
    let r = Repo::with_config(CONFIG);
    r.write(
        "docs/procedures/prime.md",
        "---\nstatus: active\n---\n# Prime\n\n## Steps\n\nOpen the inlet.\n",
    );
    r.write(
        "docs/notes/n.md",
        &format!("---\ntype: research\n---\n# Note\n\n## Text\n\n{body}"),
    );
    r.write(
        "docs/decisions/d.md",
        &format!("---\nstatus: accepted\n---\n# Kind\n\n## Decision Outcome\n\nUse it.\n\n{body}"),
    );
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["switch", "-q", "-c", "work"]);
    r
}

/// Moves `procedures/prime` with `mv`, `mv --type` and `adopt`. The body of
/// each document has `{P}` for the destination of the target (without `.md`)
/// that must follow the move, and `{O}` for one that must stay as it is (a
/// text that `check` reads as code). After the move, the body has the new
/// destination, and `check` passes.
fn follows_in(body: &str) {
    let old = "../procedures/prime";
    let runs: [(&[&str], &str); 3] = [
        (
            &["mv", "procedures/prime", "procedures/prime2"],
            "../procedures/prime2",
        ),
        (
            &["mv", "procedures/prime", "--type", "rule"],
            "../rules/prime",
        ),
        (&["adopt"], "../rules/prime"),
    ];
    for (args, new) in runs {
        let r = prime_project(&body.replace("{P}", old).replace("{O}", old));
        let file = answers(&r, "[types]\n\"procedures/prime\" = \"rule\"\n");
        let mut all: Vec<&str> = args.to_vec();
        if args[0] == "adopt" {
            all.extend(["--answers", &file]);
        }
        let (code, out, err) = r.run(&all);
        assert_eq!(code, 0, "{all:?}: {out}{err}");
        let want = body.replace("{P}", new).replace("{O}", old);
        for p in ["docs/notes/n.md", "docs/decisions/d.md"] {
            let got = r.read(p);
            assert!(
                got.ends_with(&want),
                "{all:?} {p}: want `{want}` in `{got}`"
            );
        }
        assert_clean(&r);
    }
}

#[test]
fn a_longer_fence_is_not_closed_by_a_shorter_one() {
    // The links in the block stay. The link after the block follows the move.
    follows_in(
        "````text\n[a]({O}.md)\n```\n[b]({O}.md)\n````\n\n~~~~\n[c]({O}.md)\n~~~\n[d]({O}.md)\n~~~~\n\nSee [e]({P}.md).\n",
    );
}

#[test]
fn a_link_that_check_reads_as_code_stays() {
    // Inline code, an indented block and an HTML block are no links for
    // `check`, so no move follows them or lists them.
    follows_in(
        "A `[a]({O}.md)` and ``[b]({O}.md)`` and `` ` [c]({O}.md)`` text.\n\n    [d]({O}.md)\n\n<div>[e]({O}.md)</div>\n\nSee [f]({P}.md) and `x`.\n",
    );
}
