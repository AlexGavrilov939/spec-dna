//! Tests of the type change of a document in force (ADR 0048, "The type
//! change"), of the budget after a change of type (ADR 0047, "A change of
//! type"), of `mv <doc> --type` and of issue #283. The fixtures use example
//! names only.

mod common;

use common::*;

const PROFILES: [&str; 3] = ["lite", "standard", "strict"];

const PRIME: &str = "# Prime\n\n## Steps\n\nOpen the inlet, then start the pump. See [flush](flush.md) and [bus](../interfaces/bus.md).\n";
const FLUSH: &str = "# Flush\n\n## Steps\n\nOpen the outlet. See [prime](prime.md#steps).\n";
const BUS: &str =
    "# Bus\n\n## Requirements\n\n- **frame**: The bus SHALL send one frame for each reading.\n";
const PUMP: &str =
    "# Pump\n\n## Requirements\n\n- **stop**: The controller SHALL stop the pump at 90 percent.\n";
const VALVE: &str = "# Valve\n\n## Rules\n\n- **shut**: Each valve SHALL shut on a power loss.\n";
const PUMP_KIND: &str = "# Pump kind\n\n## Decision Outcome\n\nUse a diaphragm pump.\n";

/// The documents of the base: (id, status, body).
const DOCS: [(&str, &str, &str); 6] = [
    ("procedures/prime", "active", PRIME),
    ("procedures/flush", "active", FLUSH),
    ("interfaces/bus", "active", BUS),
    ("requirements/pump", "active", PUMP),
    ("rules/valve", "active", VALVE),
    ("decisions/pump-kind", "accepted", PUMP_KIND),
];

fn config(profile: &str, extra: &str) -> String {
    let policy = if profile == "lite" {
        "two-class"
    } else {
        "three-class"
    };
    format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"{policy}\"\n\n[rules]\nSD608 = \"off\"\n{extra}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
    )
}

fn doc(status: &str, body: &str) -> String {
    format!("---\nstatus: {status}\n---\n{body}")
}

/// A project with `DOCS` and `more` on `main`, on the branch `work`.
fn project(profile: &str, extra: &str, more: &[(&str, &str)]) -> Repo {
    let r = Repo::with_config(&config(profile, extra));
    for (id, status, body) in DOCS {
        r.write(&format!("docs/{id}.md"), &doc(status, body));
    }
    for (path, text) in more {
        r.write(path, text);
    }
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "work"]);
    r
}

/// Commits the head and runs `check --base main`.
fn gate(r: &Repo) -> (i32, String) {
    r.commit("change");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert!(code == 0 || code == 1, "exit code {code}: {out}{err}");
    (code, out)
}

fn lines<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines()
        .filter(|l| l.contains(&format!(" {code} ")))
        .collect()
}

/// The error lines of a run, without the codes of the change checks: a move of
/// requirements into a high-risk layer gives them in `strict` (ADR 0048).
fn errors(out: &str) -> Vec<&str> {
    out.lines()
        .filter(|l| l.contains(": error "))
        .filter(|l| !l.contains(" SD917 ") && !l.contains(" SD921 "))
        .collect()
}

fn mv_type(r: &Repo, id: &str, ty: &str) -> (i32, String, String) {
    r.run(&["mv", id, "--type", ty])
}

fn assert_mv_type(r: &Repo, id: &str, ty: &str) -> String {
    let (code, out, err) = mv_type(r, id, ty);
    assert_eq!(code, 0, "mv {id} --type {ty}: {out}{err}");
    out
}

fn assert_accepted(label: &str, r: &Repo) {
    let (_, out) = gate(r);
    assert!(
        lines(&out, "SD205").is_empty() && lines(&out, "SD202").is_empty(),
        "{label}: {out}"
    );
    assert!(errors(&out).is_empty(), "{label}: {out}");
}

fn exists(r: &Repo, path: &str) -> bool {
    r.dir.join(path).exists()
}

fn status_of_tree(r: &Repo) -> String {
    r.git_out(&["status", "--porcelain"])
}

#[test]
fn mv_type_moves_the_file_adds_the_heading_and_keeps_the_old_id() {
    for profile in PROFILES {
        let r = project(profile, "", &[]);
        assert_mv_type(&r, "procedures/prime", "rule");
        assert!(!exists(&r, "docs/procedures/prime.md"), "{profile}");
        let text = r.read("docs/rules/prime.md");
        assert!(text.contains("\n## Rules\n"), "{text}");
        assert!(text.contains("aliases:\n  - procedures/prime\n"), "{text}");
        assert!(text.contains("status: active\n"), "{text}");
        // The relative links follow the file, both ways.
        assert!(text.contains("[flush](../procedures/flush.md)"), "{text}");
        assert!(text.contains("[bus](../interfaces/bus.md)"), "{text}");
        let flush = r.read("docs/procedures/flush.md");
        assert!(
            flush.contains("[prime](../rules/prime.md#steps)"),
            "{flush}"
        );
        assert_accepted(profile, &r);
        // The old id resolves.
        let (code, out, err) = r.run(&["show", "procedures/prime"]);
        assert_eq!(code, 0, "{out}{err}");
    }
}

#[test]
fn mv_type_takes_each_allowed_direction() {
    for profile in PROFILES {
        for (id, ty, to) in [
            ("procedures/prime", "rule", "docs/rules/prime.md"),
            (
                "procedures/prime",
                "requirements",
                "docs/requirements/prime.md",
            ),
            ("procedures/prime", "interface", "docs/interfaces/prime.md"),
            ("requirements/pump", "rule", "docs/rules/pump.md"),
            ("requirements/pump", "interface", "docs/interfaces/pump.md"),
        ] {
            let r = project(profile, "", &[]);
            assert_mv_type(&r, id, ty);
            assert!(exists(&r, to), "{profile} {id} {ty}: no {to}");
            assert_accepted(&format!("{profile} {id} to {ty}"), &r);
        }
    }
}

#[test]
fn mv_type_keeps_the_file_when_the_place_gives_no_type() {
    let more = [(
        "docs/howto/drain.md",
        "---\ntype: procedure\nstatus: active\n---\n# Drain\n\nOpen the drain.\n",
    )];
    for profile in PROFILES {
        let r = project(profile, "", &more);
        assert_mv_type(&r, "howto/drain", "rule");
        let text = r.read("docs/howto/drain.md");
        assert!(text.contains("type: rule\n"), "{text}");
        assert!(!text.contains("aliases"), "{text}");
        assert_accepted(profile, &r);
    }
}

#[test]
fn a_hand_edit_that_meets_the_conditions_passes() {
    for profile in PROFILES {
        let r = project(profile, "", &[]);
        r.write(
            "docs/procedures/prime.md",
            &format!("---\ntype: rule\nstatus: active\n---\n{PRIME}\n## Rules\n"),
        );
        assert_accepted(profile, &r);
    }
}

/// `text` of `docs/procedures/prime.md` after `mv --type rule`, by hand.
fn hand_edit(r: &Repo, from: &str, to: &str) {
    let text = format!("---\ntype: rule\nstatus: active\n---\n{PRIME}\n## Rules\n");
    assert!(text.contains(from), "{from}");
    r.write("docs/procedures/prime.md", &text.replacen(from, to, 1));
}

#[test]
fn a_type_change_that_changes_more_gives_sd205() {
    for (label, from, to) in [
        ("text", "Open the inlet", "Open the outlet"),
        ("link destination", "(flush.md)", "(other.md)"),
        ("link title", "(flush.md)", "(flush.md \"title\")"),
        ("link anchor", "(flush.md)", "(flush.md#steps)"),
        ("angle bracket", "(flush.md)", "(<flush.md>)"),
        ("another spelling", "(flush.md)", "(./flush.md)"),
        ("status", "status: active", "status: deprecated"),
        (
            "heading with a comment",
            "## Rules\n",
            "## Rules <!-- x -->\n",
        ),
        ("another heading", "## Rules\n", "## Rules\n\n## More\n"),
    ] {
        let r = project(
            "standard",
            "",
            &[("docs/procedures/other.md", &doc("active", FLUSH))],
        );
        hand_edit(&r, from, to);
        let (code, out) = gate(&r);
        assert_eq!(lines(&out, "SD205").len(), 1, "{label}: {out}");
        assert_eq!(code, 1, "{label}: {out}");
    }
}

#[test]
fn a_changed_requirement_in_a_type_change_gives_sd205() {
    let r = project("standard", "", &[]);
    r.write(
        "docs/requirements/pump.md",
        &format!(
            "---\ntype: interface\nstatus: active\n---\n{}",
            PUMP.replacen("90", "95", 1)
        ),
    );
    let (_, out) = gate(&r);
    assert_eq!(lines(&out, "SD205").len(), 1, "{out}");
}

const REFUSED: [(&str, &str); 6] = [
    ("rules/valve", "requirements"),
    ("rules/valve", "procedure"),
    ("interfaces/bus", "rule"),
    ("requirements/pump", "procedure"),
    ("decisions/pump-kind", "requirements"),
    ("decisions/pump-kind", "rule"),
];

#[test]
fn another_direction_gives_sd205_by_hand_and_mv_type_writes_nothing() {
    for (id, ty) in REFUSED {
        for profile in ["standard", "strict"] {
            let r = project(profile, "", &[]);
            let before = r.read(&format!("docs/{id}.md"));
            let (code, out, err) = mv_type(&r, id, ty);
            assert_eq!(code, 1, "{profile} {id} {ty}: {out}{err}");
            assert_eq!(status_of_tree(&r), "", "{profile} {id} {ty}: {out}{err}");
            r.write(
                &format!("docs/{id}.md"),
                &before.replacen("---\n", &format!("---\ntype: {ty}\n"), 1),
            );
            let (_, out) = gate(&r);
            assert_eq!(lines(&out, "SD205").len(), 1, "{profile} {id} {ty}: {out}");
        }
    }
}

/// In `lite`, SD205 is a warning, so no error is new and `mv` writes a change
/// that the table does not have. `check` then shows the warning.
#[test]
fn mv_type_in_lite_writes_a_direction_that_sd205_only_warns_about() {
    let r = project("lite", "", &[]);
    assert_mv_type(&r, "rules/valve", "requirements");
    let (code, out) = gate(&r);
    assert_eq!(lines(&out, "SD205").len(), 1, "{out}");
    assert!(out.contains("warning SD205"), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn mv_type_refuses_a_decision_in_each_profile() {
    for profile in PROFILES {
        let r = project(profile, "", &[]);
        let (code, out, err) = mv_type(&r, "decisions/pump-kind", "requirements");
        assert_eq!(code, 1, "{profile}: {out}{err}");
        assert!(err.contains("decisions/pump-kind"), "{err}");
        assert_eq!(status_of_tree(&r), "", "{profile}");
    }
}

#[test]
fn mv_type_refuses_a_bold_key_that_is_no_slug() {
    let more = [(
        "docs/procedures/drain.md",
        "---\nstatus: active\n---\n# Drain\n\n- **OpenIt**: The drain SHALL open.\n",
    )];
    let r = project("standard", "", &more);
    let (code, out, err) = mv_type(&r, "procedures/drain", "rule");
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("SD203"), "{err}");
    assert_eq!(status_of_tree(&r), "");
}

/// A section alias that names no section already does not stop the command.
#[test]
fn mv_type_passes_beside_a_stale_section_alias() {
    let more = [(
        "docs/requirements/tank.md",
        "---\nstatus: active\naliases:\n  - requirements/pump#gone\n---\n# Tank\n\n## Requirements\n\n- **full**: The tank SHALL close the inlet.\n",
    )];
    let r = project("standard", "", &more);
    assert_mv_type(&r, "procedures/prime", "rule");
}

#[test]
fn mv_type_usage_errors() {
    let r = project("standard", "", &[]);
    for args in [
        &["mv", "procedures/prime", "--type", "procedure"][..],
        &["mv", "procedures/prime", "--type", "nothing"][..],
        &["mv", "procedures/prime", "--type", "rule", "--stub"][..],
        &["mv", "procedures/prime"][..],
        &["mv", "procedures/prime#steps", "--type", "rule"][..],
    ] {
        let (code, out, err) = r.run(args);
        assert_eq!(code, 2, "{args:?}: {out}{err}");
    }
    let (code, out, err) = r.run(&["mv", "procedures/none", "--type", "rule"]);
    assert_eq!(code, 5, "{out}{err}");
    assert_eq!(status_of_tree(&r), "");
}

#[test]
fn mv_type_reports_json() {
    let r = project("standard", "", &[]);
    let (code, out, err) = r.run(&["mv", "procedures/prime", "--type", "rule", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("\"kind\":\"type\""), "{out}");
    assert!(out.contains("\"to\":\"rules/prime\""), "{out}");
    assert!(out.contains("\"type\":\"rule\""), "{out}");
    assert!(
        out.contains("\"lines\":[\"type: procedure -> rule\""),
        "{out}"
    );
}

/// `check` of the working tree and of the index, before a commit.
#[test]
fn the_working_tree_and_the_index_accept_the_type_change() {
    let r = project("standard", "", &[]);
    assert_mv_type(&r, "procedures/prime", "rule");
    for args in [
        &["check", "--base", "main"][..],
        &["check"][..],
        &["check", "--staged"][..],
    ] {
        r.git(&["add", "-A", "-N"]);
        if args.contains(&"--staged") {
            r.git(&["add", "-A"]);
        }
        let (code, out, err) = r.run(args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        assert!(lines(&out, "SD205").is_empty(), "{args:?}: {out}");
    }
}

/// The links that `mv` writes for a moved section and a moved requirement are
/// renames of the diff.
#[test]
fn a_type_change_accepts_the_links_of_a_section_move() {
    let big = "# Tank\n\n## Notes\n\nThe tank.\n\n## Requirements\n\n- **full**: The tank SHALL close the inlet.\n- **empty**: The tank SHALL stop the pump.\n";
    let tank = doc("active", big);
    let fill = doc(
        "active",
        "# Fill\n\nSee [notes](../requirements/tank.md#notes) and [full](../requirements/tank.md#full).\n",
    );
    let more = [
        ("docs/requirements/tank.md", tank.as_str()),
        ("docs/procedures/fill.md", fill.as_str()),
    ];
    for profile in PROFILES {
        let r = project(profile, "", &more);
        for source in ["requirements/tank#notes", "requirements/tank#full"] {
            let (code, out, err) = r.run(&["mv", source, "requirements/tank-part"]);
            assert_eq!(code, 0, "{profile} {source}: {out}{err}");
        }
        let text = r.read("docs/procedures/fill.md");
        assert!(text.contains("tank-part.md#notes"), "{text}");
        assert!(text.contains("tank-part.md#full"), "{text}");
        assert_mv_type(&r, "procedures/fill", "rule");
        assert_accepted(profile, &r);
    }
}

// --- the budget after a change of type ---

/// A body of `chars` characters or a few more, under the heading `Notes`.
fn long_body(title: &str, chars: usize) -> String {
    let line = "The pump moves water to the tank of the field.\n";
    format!(
        "# {title}\n\n## Notes\n\n{}",
        line.repeat(chars / line.len() + 1)
    )
}

/// Issue #283: a `research` document of 60,000 characters moves into the rules
/// folder, with `type: rule`, `status: active`, the old id as an alias and a
/// heading `Rules`. It compares like a new document.
#[test]
fn a_research_document_that_becomes_a_rule_gives_sd702() {
    let body = long_body("Study", 60_000);
    let research = format!("---\n---\n{body}");
    for profile in ["standard", "strict"] {
        let r = project(profile, "", &[("docs/research/study.md", &research)]);
        r.git(&["mv", "docs/research/study.md", "docs/rules/study.md"]);
        r.write(
            "docs/rules/study.md",
            &format!(
                "---\ntype: rule\nstatus: active\naliases:\n  - research/study\n---\n{body}\n## Rules\n"
            ),
        );
        let (code, out) = gate(&r);
        assert_eq!(lines(&out, "SD702").len(), 1, "{profile}: {out}");
        assert_eq!(code, 1, "{profile}: {out}");
    }
}

/// The alias of a section of a debt document does not make a retyped document a
/// part of a split.
#[test]
fn a_section_alias_of_a_debt_document_does_not_hide_the_new_rule() {
    let debt = doc("active", &long_body("Big", 30_000));
    let body = long_body("Study", 60_000);
    let research = format!("---\n---\n{body}");
    let r = project(
        "standard",
        "",
        &[
            ("docs/research/study.md", &research),
            ("docs/requirements/big.md", &debt),
        ],
    );
    r.write(
        "docs/research/study.md",
        &format!(
            "---\ntype: rule\nstatus: active\naliases:\n  - requirements/big#notes\n---\n{body}\n## Rules\n"
        ),
    );
    let (_, out) = gate(&r);
    assert_eq!(lines(&out, "SD702").len(), 1, "{out}");
}

#[test]
fn mv_type_refuses_a_research_document_over_the_budget() {
    let research = format!("---\n---\n{}", long_body("Study", 60_000));
    for profile in ["standard", "strict"] {
        let r = project(profile, "", &[("docs/research/study.md", &research)]);
        let (code, out, err) = mv_type(&r, "research/study", "rule");
        assert_eq!(code, 1, "{out}{err}");
        assert!(err.contains("SD702"), "{err}");
        assert_eq!(status_of_tree(&r), "");
    }
}

/// A procedure of 7,000 characters is over the budget of a rule. After a type
/// change that SD205 accepts, it is debt (SD704, not new), also with
/// `growth = 0`.
#[test]
fn an_accepted_type_change_over_the_budget_is_debt() {
    let big = doc("active", &long_body("Drain", 7_000));
    let more = [("docs/procedures/drain.md", big.as_str())];
    for profile in PROFILES {
        for extra in ["", "\n[budgets]\ngrowth = 0\n"] {
            let r = project(profile, extra, &more);
            assert_mv_type(&r, "procedures/drain", "rule");
            let (code, out) = gate(&r);
            assert!(lines(&out, "SD205").is_empty(), "{out}");
            for c in ["SD702", "SD703", "SD704"] {
                assert!(lines(&out, c).is_empty(), "{profile} {c}: {out}");
            }
            assert_eq!(code, 0, "{profile}: {out}");
            let (_, out, _) = r.run(&["check", "--all"]);
            assert_eq!(lines(&out, "SD704").len(), 1, "{profile}: {out}");
        }
    }
}

/// The growth of a link that `mv` rewrites is no growth, also with
/// `growth = 0`.
#[test]
fn a_rewritten_link_of_a_moved_document_is_no_growth() {
    let big = doc(
        "active",
        &format!("{}\nSee [flush](flush.md).\n", long_body("Drain", 7_000)),
    );
    let more = [("docs/procedures/drain.md", big.as_str())];
    let r = project("standard", "\n[budgets]\ngrowth = 0\n", &more);
    assert_mv_type(&r, "procedures/drain", "rule");
    let (code, out) = gate(&r);
    assert!(lines(&out, "SD702").is_empty(), "{out}");
    assert_eq!(code, 0, "{out}");
}

/// Under the budget without the heading and over it with the heading: the
/// comparison leaves the heading out, so there is no SD702.
#[test]
fn the_added_heading_does_not_cross_the_budget() {
    let line = "The pump moves water.\n";
    let mut body = "# Drain\n\n".to_string();
    while body.chars().count() + line.len() <= 6_000 {
        body.push_str(line);
    }
    let fill = 5_996 - body.chars().count().min(5_996);
    body.push_str(&"x".repeat(fill));
    body.push('\n');
    let big = doc("active", &body);
    let more = [("docs/procedures/drain.md", big.as_str())];
    let r = project("standard", "", &more);
    assert_mv_type(&r, "procedures/drain", "rule");
    let (code, out) = gate(&r);
    assert!(lines(&out, "SD702").is_empty(), "{out}");
    assert_eq!(code, 0, "{out}");
}

/// The text added beside the type change counts: it is a change of the body
/// (SD205), and the document then compares like a new one.
#[test]
fn a_type_change_that_sd205_refuses_compares_like_a_new_document() {
    let body = long_body("Drain", 7_000);
    let more = [("docs/procedures/drain.md", doc("active", &body))];
    let more: Vec<(&str, &str)> = more.iter().map(|(p, t)| (*p, t.as_str())).collect();
    let r = project("standard", "", &more);
    r.write(
        "docs/procedures/drain.md",
        &format!("---\ntype: rule\nstatus: active\n---\n{body}More.\n\n## Rules\n"),
    );
    let (_, out) = gate(&r);
    assert_eq!(lines(&out, "SD205").len(), 1, "{out}");
    assert_eq!(lines(&out, "SD702").len(), 1, "{out}");
}

/// A document that moves by hand with its links as `mv` writes them passes: the
/// renames of the diff include the move of the document and of a file that is
/// no document.
#[test]
fn a_type_change_accepts_the_renames_of_the_diff() {
    let body = "# Drain\n\nSee [the list](drain.txt) and [flush](flush.md#steps).\n";
    let more = [
        ("docs/procedures/drain.md", doc("active", body)),
        ("docs/procedures/drain.txt", "a list\n".to_string()),
    ];
    let more: Vec<(&str, &str)> = more.iter().map(|(p, t)| (*p, t.as_str())).collect();
    for profile in PROFILES {
        let r = project(profile, "", &more);
        r.git(&["mv", "docs/procedures/drain.txt", "docs/rules/drain.txt"]);
        r.git(&["mv", "docs/procedures/drain.md", "docs/rules/drain.md"]);
        r.write(
            "docs/rules/drain.md",
            "---\nstatus: active\naliases:\n  - procedures/drain\n---\n# Drain\n\n## Rules\n\nSee [the list](drain.txt) and [flush](../procedures/flush.md#steps).\n",
        );
        assert_accepted(profile, &r);
    }
}

// A root of one type (ADR 0048, "The command"): the file moves to another root.

/// 1 mixed root and 2 roots of the type `procedure`. `status` gives each file
/// with no status, and the first root maps the word `live`.
const ROOTS: &str = "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[[roots]]\npath = \"docs/procedures\"\ntype = \"procedure\"\nstatus = \"active\"\nstatus-map = { live = \"active\" }\n\n[[roots]]\npath = \"docs/runbooks\"\ntype = \"procedure\"\nstatus = \"active\"\n";

fn rooted(profile: &str, roots: &str, files: &[(&str, &str)]) -> Repo {
    let policy = if profile == "lite" {
        "two-class"
    } else {
        "three-class"
    };
    let r = Repo::with_config(&format!(
        "profile = \"{profile}\"\n\n[change]\npolicy = \"{policy}\"\n\n[rules]\nSD608 = \"off\"\n\n{roots}"
    ));
    for (path, text) in files {
        r.write(path, text);
    }
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "work"]);
    r
}

fn two_roots(profile: &str) -> Repo {
    rooted(
        profile,
        ROOTS,
        &[
            (
                "docs/procedures/release.md",
                "# Release\n\n## Steps\n\nOpen the valve. See [prime](prime.md).\n",
            ),
            (
                "docs/procedures/prime.md",
                "---\nstatus: live\n---\n# Prime\n\n## Steps\n\nStart the pump.\n",
            ),
            (
                "docs/runbooks/release.md",
                "# Night release\n\n## Steps\n\nClose the valve. See [release](../procedures/release.md).\n",
            ),
            (
                "docs/notes/intro.md",
                "---\ntype: research\n---\n# Intro\n\nSee [prime](../procedures/prime.md#steps).\n",
            ),
        ],
    )
}

fn assert_resolves(r: &Repo, name: &str) {
    let (code, out, err) = r.run(&["show", name]);
    assert_eq!(code, 0, "{name}: {out}{err}");
}

/// The gate after the change: no new error. A move of the files must not make
/// an error of the tree new either.
fn assert_no_new_error(label: &str, r: &Repo) {
    let (code, out) = gate(r);
    assert_eq!(code, 0, "{label}: {out}");
    assert!(
        lines(&out, "SD205").is_empty() && lines(&out, "SD202").is_empty(),
        "{label}: {out}"
    );
}

#[test]
fn a_file_of_a_root_of_one_type_moves_to_the_mixed_root() {
    for profile in PROFILES {
        let r = two_roots(profile);
        let out = assert_mv_type(&r, "docs/procedures/prime.md", "rule");
        assert!(exists(&r, "docs/rules/prime.md"), "{profile}: {out}");
        assert!(!exists(&r, "docs/procedures/prime.md"), "{profile}: {out}");
        let text = r.read("docs/rules/prime.md");
        // The word `live` of the old root gives the status `active`, and the
        // new root does not read it.
        assert!(text.contains("status: active\n"), "{text}");
        assert!(!text.contains("live"), "{text}");
        assert!(text.contains("aliases:\n  - prime\n"), "{text}");
        assert!(
            r.read("docs/notes/intro.md")
                .contains("(../rules/prime.md#steps)")
        );
        assert!(
            r.read("docs/procedures/release.md")
                .contains("[prime](../rules/prime.md)")
        );
        assert_no_new_error(profile, &r);
        assert_resolves(&r, "prime");
        assert_resolves(&r, "rules/prime");
    }
}

#[test]
fn two_files_of_one_name_in_2_roots_get_2_paths() {
    // 2 `README.md` files have 2 ids: each takes the name of its root.
    let r = rooted(
        "standard",
        ROOTS,
        &[
            (
                "docs/procedures/README.md",
                "# Field\n\n## Steps\n\nOpen the valve. See [night](../runbooks/README.md).\n",
            ),
            (
                "docs/runbooks/README.md",
                "# Night\n\n## Steps\n\nClose the valve.\n",
            ),
        ],
    );
    assert_mv_type(&r, "procedures", "rule");
    assert_mv_type(&r, "runbooks", "rule");
    let first = r.read("docs/rules/procedures/README.md");
    // The status of the old root gets a line.
    assert!(first.contains("status: active\n"), "{first}");
    // A README keeps the name of its root, and the 2 moves keep the link
    // between the 2 files.
    assert!(first.contains("[night](../runbooks/README.md)"), "{first}");
    assert!(exists(&r, "docs/rules/runbooks/README.md"));
    assert_no_new_error("readme", &r);
    for name in [
        "procedures",
        "runbooks",
        "rules/procedures",
        "rules/runbooks",
    ] {
        assert_resolves(&r, name);
    }
}

#[test]
fn a_file_whose_id_names_2_documents_keeps_no_alias() {
    // `release` names 2 documents (SD201), so no alias can keep it.
    let r = two_roots("standard");
    let out = assert_mv_type(&r, "docs/procedures/release.md", "rule");
    assert!(out.contains("not kept as an alias"), "{out}");
    let moved = r.read("docs/rules/procedures/release.md");
    assert!(
        moved.contains("[prime](../../procedures/prime.md)"),
        "{moved}"
    );
    assert!(!moved.contains("aliases:"), "{moved}");
    assert_no_new_error("release", &r);
    assert_resolves(&r, "rules/procedures/release");
    // The id names the other document now.
    assert_resolves(&r, "release");
}

#[test]
fn a_file_at_the_second_path_stops_the_move() {
    let r = two_roots("standard");
    r.write(
        "docs/rules/procedures/release.md",
        "# Old release\n\n## Rules\n\nWait.\n",
    );
    r.commit("taken");
    let (code, out, err) = mv_type(&r, "docs/procedures/release.md", "rule");
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("docs/rules/procedures/release.md"), "{err}");
    assert_eq!(status_of_tree(&r), "");
}

const REQUIREMENTS_ROOT: &str = "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[[roots]]\npath = \"specs\"\ntype = \"requirements\"\nstatus = \"active\"\nlegacy-keys = [\"R-{n}\"]\n";

const TANK: &str =
    "# Tank\n\n## Requirements\n\n- **R-1**: The controller SHALL stop the pump at 90 percent.\n";

#[test]
fn a_root_without_the_legacy_keys_of_the_old_root_is_refused() {
    let r = rooted("standard", REQUIREMENTS_ROOT, &[("specs/tank.md", TANK)]);
    let (code, out, err) = mv_type(&r, "tank", "rule");
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("legacy-keys"), "{err}");
    assert!(err.contains("R-1"), "{err}");
    assert_eq!(status_of_tree(&r), "");

    let roots = REQUIREMENTS_ROOT.replace(
        "type = \"mixed\"\n",
        "type = \"mixed\"\nlegacy-keys = [\"R-{n}\"]\n",
    );
    let r = rooted("standard", &roots, &[("specs/tank.md", TANK)]);
    assert_mv_type(&r, "tank", "rule");
    assert!(exists(&r, "docs/rules/tank.md"));
    assert_no_new_error("tank", &r);
    assert_resolves(&r, "tank#R-1");
}

#[test]
fn a_root_of_the_new_type_takes_the_file_without_a_mixed_root() {
    let roots = "[[roots]]\npath = \"docs/procedures\"\ntype = \"procedure\"\nstatus = \"active\"\n\n[[roots]]\npath = \"docs/rules\"\ntype = \"rule\"\n";
    let r = rooted(
        "standard",
        roots,
        &[(
            "docs/procedures/prime.md",
            "# Prime\n\n## Steps\n\nStart the pump.\n",
        )],
    );
    assert_mv_type(&r, "prime", "rule");
    let text = r.read("docs/rules/prime.md");
    assert!(text.contains("status: active\n"), "{text}");
    assert!(!text.contains("type:"), "{text}");
    assert_no_new_error("prime", &r);
    assert_resolves(&r, "prime");
}

#[test]
fn no_root_that_can_hold_the_type_names_what_to_add() {
    let roots =
        "[[roots]]\npath = \"docs/procedures\"\ntype = \"procedure\"\nstatus = \"active\"\n";
    let r = rooted(
        "standard",
        roots,
        &[(
            "docs/procedures/prime.md",
            "# Prime\n\n## Steps\n\nStart the pump.\n",
        )],
    );
    let (code, out, err) = mv_type(&r, "prime", "rule");
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("type = \"mixed\""), "{err}");
    assert_eq!(status_of_tree(&r), "");
}

/// Issue #283 with a change of spec-dna.toml alone: the root changes the type of
/// a research document. The base type is the one of the base configuration.
#[test]
fn a_type_change_by_the_configuration_compares_like_a_new_document() {
    let roots = |ty: &str| {
        format!(
            "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[[roots]]\npath = \"notes\"\ntype = \"{ty}\"\n"
        )
    };
    let big = doc(
        "active",
        &format!("{}\n## Rules\n", long_body("Study", 60_000)),
    );
    for profile in ["standard", "strict"] {
        let r = rooted(profile, &roots("research"), &[("notes/big.md", &big)]);
        let text = r.read("spec-dna.toml").replace("\"research\"", "\"rule\"");
        r.write("spec-dna.toml", &text);
        r.git(&["add", "-A"]);
        let (code, out, err) = r.run(&["check", "--staged"]);
        assert_eq!(lines(&out, "SD702").len(), 1, "{profile}: {out}{err}");
        assert_eq!(code, 1, "{profile}: {out}");
        let (code, out) = gate(&r);
        assert_eq!(lines(&out, "SD702").len(), 1, "{profile}: {out}");
        assert_eq!(code, 1, "{profile}: {out}");
    }
}

/// A type change by the configuration that SD205 accepts keeps the debt of the
/// base (SD704, not new).
#[test]
fn an_accepted_type_change_by_the_configuration_is_debt() {
    let roots = |ty: &str| {
        format!(
            "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n\n[[roots]]\npath = \"notes\"\ntype = \"{ty}\"\n"
        )
    };
    let big = doc(
        "active",
        &format!("{}\n## Rules\n", long_body("Drain", 7_000)),
    );
    let r = rooted("standard", &roots("procedure"), &[("notes/drain.md", &big)]);
    let text = r.read("spec-dna.toml").replace("\"procedure\"", "\"rule\"");
    r.write("spec-dna.toml", &text);
    let (code, out) = gate(&r);
    for c in ["SD205", "SD702", "SD703", "SD704"] {
        assert!(lines(&out, c).is_empty(), "{c}: {out}");
    }
    assert_eq!(code, 0, "{out}");
}

/// A change of spec-dna.toml alone that makes a file a document, with a new
/// root or without an `exclude`: the base has no document there.
#[test]
fn a_document_that_only_the_new_configuration_reads_compares_like_a_new_one() {
    const DOCS_ROOT: &str = "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";
    const NOTES: &str = "\n[[roots]]\npath = \"notes\"\ntype = \"rule\"\n";
    let big = doc(
        "active",
        &format!("{}\n## Rules\n", long_body("Study", 60_000)),
    );
    for (label, before) in [
        ("new root", DOCS_ROOT.to_string()),
        (
            "exclude removed",
            format!("{DOCS_ROOT}{NOTES}exclude = [\"big.md\"]\n"),
        ),
    ] {
        let r = rooted("standard", &before, &[("notes/big.md", &big)]);
        let text = r.read("spec-dna.toml");
        let head = match text.split_once("exclude") {
            Some((kept, _)) => kept.to_string(),
            None => format!("{text}{NOTES}"),
        };
        r.write("spec-dna.toml", &head);
        r.git(&["add", "-A"]);
        let (code, out, err) = r.run(&["check", "--staged"]);
        assert_eq!(lines(&out, "SD702").len(), 1, "{label}: {out}{err}");
        assert_eq!(code, 1, "{label}: {out}");
        let (code, out) = gate(&r);
        assert_eq!(lines(&out, "SD702").len(), 1, "{label}: {out}");
        assert_eq!(code, 1, "{label}: {out}");
    }
}
