//! Tests of the budget debt (ADR 0047): the comparison with the base through
//! the renames of the diff, the key `budgets.amendment-growth`, SD704 as a new
//! error by an explicit entry, and `mv <doc> --split`. The fixtures use example
//! names only.

mod common;

use common::*;

const PROFILES: [&str; 3] = ["lite", "standard", "strict"];

const SOFT: usize = 400;
const HARD: usize = 600;

/// The head of `spec-dna.toml`: small budgets, `growth = 0` and `rules`.
struct Cfg {
    profile: &'static str,
    budgets: &'static str,
    rules: &'static str,
    root: &'static str,
}

impl Default for Cfg {
    fn default() -> Cfg {
        Cfg {
            profile: "standard",
            budgets: "growth = 0\n",
            rules: "",
            root: "",
        }
    }
}

fn profile(profile: &'static str) -> Cfg {
    Cfg {
        profile,
        ..Cfg::default()
    }
}

impl Cfg {
    fn toml(&self) -> String {
        let policy = if self.profile == "lite" {
            "two-class"
        } else {
            "three-class"
        };
        let mut types = String::new();
        for ty in ["procedure", "rule", "requirements", "decision", "research"] {
            types.push_str(&format!("[budgets.{ty}]\nsoft = {SOFT}\nhard = {HARD}\n"));
        }
        format!(
            "profile = \"{}\"\n\n[change]\npolicy = \"{policy}\"\n\n[budgets]\n{}{types}\n[rules]\nSD608 = \"off\"\n{}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n{}",
            self.profile, self.budgets, self.rules, self.root
        )
    }
}

/// `n` characters of plain sentences, in lines.
fn fill(n: usize) -> String {
    const LINE: &str = "The inlet has a filter.\n";
    LINE.repeat(n.div_ceil(LINE.len()))[..n - 1].to_string() + "\n"
}

fn doc(status: &str, body: &str) -> String {
    format!("---\nstatus: {status}\n---\n{body}")
}

/// A procedure with `chars` characters of text, and `extra` after them.
fn procedure(chars: usize, extra: &str) -> String {
    doc(
        "active",
        &format!("# Long\n\n## Steps\n\n{}{extra}", fill(chars)),
    )
}

const OTHER: &str = "# Other\n\n## Steps\n\nOpen the outlet.\n";

fn project(cfg: &Cfg, files: &[(&str, &str)]) -> Repo {
    let r = Repo::with_config(&cfg.toml());
    for (path, text) in files {
        r.write(path, text);
    }
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["checkout", "-q", "-b", "work"]);
    r
}

/// Commits the head and runs `check --base main`, which reports the new
/// findings.
fn gate(r: &Repo) -> (i32, String) {
    r.commit("change");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert!(code == 0 || code == 1, "exit code {code}: {out}{err}");
    (code, out)
}

/// Every finding of the committed head, new or not.
fn all(r: &Repo) -> String {
    r.run(&["check", "--all", "--base", "main"]).1
}

fn lines<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines()
        .filter(|l| l.contains(&format!(" {code} ")))
        .collect()
}

/// The budget findings that are new: SD702 to SD704, SD706 and SD707.
fn budget(out: &str) -> Vec<&str> {
    out.lines()
        .filter(|l| {
            ["SD702", "SD703", "SD704", "SD706", "SD707"]
                .iter()
                .any(|c| l.contains(&format!(" {c} ")))
        })
        .collect()
}

fn assert_no_new(label: &str, r: &Repo) {
    let (code, out) = gate(r);
    assert!(budget(&out).is_empty(), "{label}: {out}");
    assert_eq!(code, 0, "{label}: {out}");
}

fn assert_new(label: &str, r: &Repo, severity: &str, code: &str) {
    let (_, out) = gate(r);
    let found = lines(&out, code);
    assert!(
        found.iter().any(|l| l.contains(&format!(" {severity} "))),
        "{label}: no new {severity} {code}: {out}"
    );
}

fn mv(r: &Repo, args: &[&str]) -> String {
    let mut all = vec!["mv"];
    all.extend(args);
    let (code, out, err) = r.run(&all);
    assert_eq!(code, 0, "mv {args:?}: {out}{err}");
    out
}

fn exists(r: &Repo, path: &str) -> bool {
    r.dir.join(path).exists()
}

// --- The debt and `growth = 0` ---

#[test]
fn a_document_in_debt_cannot_grow_with_growth_0() {
    for p in PROFILES {
        let files = [("docs/procedures/long.md", procedure(800, ""))];
        let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (*a, b.as_str())).collect();
        let r = project(&profile(p), &files);
        r.write("docs/procedures/long.md", &procedure(800, "Shut it.\n"));
        let severity = if p == "lite" { "warning" } else { "error" };
        assert_new(p, &r, severity, "SD702");

        let r = project(&profile(p), &files);
        r.write("docs/procedures/long.md", &procedure(700, ""));
        assert_no_new(p, &r);
        assert!(all(&r).contains(" SD704 "), "{p}");
    }
}

// --- The renames of the diff ---

#[test]
fn a_mv_of_a_linked_document_makes_no_budget_finding_new() {
    for p in PROFILES {
        let long = procedure(
            800,
            "\nSee [other](other.md) and [again][o].\n\n[o]: other.md\n",
        );
        let r = project(
            &profile(p),
            &[
                ("docs/procedures/long.md", &long),
                ("docs/procedures/other.md", &doc("active", OTHER)),
            ],
        );
        mv(
            &r,
            &["procedures/other", "procedures/pumps/other-procedure"],
        );
        let text = r.read("docs/procedures/long.md");
        assert!(text.len() > long.len(), "{text}");
        assert_no_new(p, &r);
    }
}

#[test]
fn a_link_that_a_person_writes_in_another_way_counts() {
    let long = procedure(800, "\nSee [other](other.md).\n");
    let r = project(
        &Cfg::default(),
        &[
            ("docs/procedures/long.md", &long),
            ("docs/procedures/other.md", &doc("active", OTHER)),
        ],
    );
    r.write(
        "docs/procedures/long.md",
        &long.replace("(other.md)", "(./../procedures/other.md)"),
    );
    assert_new("hand edit", &r, "error", "SD702");
}

#[test]
fn a_document_in_debt_that_moves_keeps_its_links_at_no_cost() {
    for p in PROFILES {
        let long = procedure(800, "\nSee [other](other.md).\n");
        let r = project(
            &profile(p),
            &[
                ("docs/procedures/long.md", &long),
                ("docs/procedures/other.md", &doc("active", OTHER)),
            ],
        );
        mv(&r, &["procedures/long", "procedures/pumps/long"]);
        assert!(
            r.read("docs/procedures/pumps/long.md")
                .contains("(../other.md)")
        );
        assert_no_new(p, &r);
    }
}

#[test]
fn a_rename_of_a_linked_file_is_no_growth() {
    let long = procedure(800, "\n![pump](p.png)\n");
    let r = project(
        &Cfg::default(),
        &[
            ("docs/procedures/long.md", &long),
            ("docs/procedures/p.png", "png"),
        ],
    );
    std::fs::create_dir_all(r.dir.join("docs/art")).unwrap();
    r.git(&["mv", "docs/procedures/p.png", "docs/art/pump-drawing.png"]);
    r.write(
        "docs/procedures/long.md",
        &long.replace("(p.png)", "(../art/pump-drawing.png)"),
    );
    assert_no_new("file rename", &r);
}

/// `mv --split` of a document that a document in debt links: the links to a
/// section and to a requirement follow them.
#[test]
fn a_split_of_a_linked_document_makes_no_budget_finding_new() {
    for p in PROFILES {
        let long = procedure(
            800,
            "\nSee [limits](../requirements/pump.md#limits) and [halt](../requirements/pump.md#halt).\n",
        );
        let pump = doc(
            "active",
            "# Pump\n\n## Limits\n\n- **halt**: The pump SHALL halt at 90 percent.\n",
        );
        let r = project(
            &profile(p),
            &[
                ("docs/procedures/long.md", &long),
                ("docs/requirements/pump.md", &pump),
            ],
        );
        mv(&r, &["requirements/pump", "--split"]);
        let text = r.read("docs/procedures/long.md");
        assert!(
            text.contains("(../requirements/pump-limits.md#limits)")
                && text.contains("(../requirements/pump-limits.md#halt)"),
            "{text}"
        );
        assert_no_new(p, &r);
    }
}

/// Issue #252: `mv` makes the links of a decision longer, and it pushes the
/// decision over its hard budget.
#[test]
fn issue_252_a_mv_does_not_push_a_decision_over_its_budget() {
    for p in PROFILES {
        let head = "# Kind\n\n## Decision Outcome\n\nSee [other](../procedures/other.md).\n\n";
        let text = doc(
            "accepted",
            &format!("{head}{}", fill(HARD - 3 - head.len())),
        );
        let r = project(
            &profile(p),
            &[
                ("docs/decisions/kind.md", &text),
                ("docs/procedures/other.md", &doc("active", OTHER)),
            ],
        );
        mv(
            &r,
            &["procedures/other", "procedures/pumps/other-procedure"],
        );
        assert_no_new(p, &r);
        assert!(all(&r).contains(" SD704 "), "{p}: it is over now");
    }
}

#[test]
fn a_mv_does_not_grow_an_area_over_its_budget() {
    let budgets = "growth = 0\n[budgets.area]\nsoft = 100\nhard = 200\n";
    let req = "# Stop\n\n## Requirements\n\n- **stop**: The controller SHALL stop the pump.\n\nSee [other](../../procedures/other.md).\n";
    let req2 = "# Start\n\n## Requirements\n\n- **start**: The controller SHALL start the pump.\n\nSee [other](../../procedures/other.md).\n";
    for p in ["standard", "strict"] {
        let r = project(
            &Cfg {
                profile: p,
                budgets,
                ..Cfg::default()
            },
            &[
                ("docs/requirements/pumps/stop.md", &doc("active", req)),
                ("docs/requirements/pumps/start.md", &doc("active", req2)),
                ("docs/procedures/other.md", &doc("active", OTHER)),
            ],
        );
        assert!(all(&r).contains(" SD70"), "{p}: {}", all(&r));
        mv(
            &r,
            &["procedures/other", "procedures/pumps/other-procedure"],
        );
        assert_no_new(p, &r);
    }
}

// --- `budgets.amendment-growth` ---

const AMENDMENT: &str = "growth = 0\namendment-growth = 200\n";

/// An accepted decision with `chars` characters of outcome, and `extra`.
fn decision(chars: usize, extra: &str) -> String {
    doc(
        "accepted",
        &format!(
            "# Kind\n\n## Decision Outcome\n\n{}\n## Status\n\nIn use.\n{extra}",
            fill(chars)
        ),
    )
}

/// An amendment section of about `chars` characters, with a fenced block that
/// no budget counts.
fn amendment(chars: usize) -> String {
    format!(
        "\n## Amendments\n\n{}\n```text\n{}```\n",
        fill(chars),
        fill(500)
    )
}

fn amended(cfg: &Cfg, base: &str, head: &str) -> Repo {
    let r = project(cfg, &[("docs/decisions/kind.md", base)]);
    r.write("docs/decisions/kind.md", head);
    r
}

#[test]
fn an_amendment_within_the_key_is_no_growth_of_a_decision_in_debt() {
    for p in PROFILES {
        let cfg = Cfg {
            profile: p,
            budgets: AMENDMENT,
            ..Cfg::default()
        };
        let r = amended(&cfg, &decision(800, ""), &decision(800, &amendment(150)));
        assert_no_new(p, &r);

        // A second amendment has the allowance again.
        let r = amended(
            &cfg,
            &decision(800, &amendment(150)),
            &decision(800, &(amendment(150) + "\n### Later\n\n" + &fill(150))),
        );
        assert_no_new(&format!("{p} second"), &r);

        let severity = if p == "lite" { "warning" } else { "error" };
        let r = amended(&cfg, &decision(800, ""), &decision(800, &amendment(300)));
        assert_new(&format!("{p} over the key"), &r, severity, "SD702");
    }
}

#[test]
fn with_no_key_an_amendment_counts_against_growth() {
    let r = amended(
        &Cfg::default(),
        &decision(800, ""),
        &decision(800, &amendment(150)),
    );
    assert_new("no key", &r, "error", "SD702");
}

#[test]
fn the_growth_of_other_text_counts_with_the_key() {
    let cfg = Cfg {
        budgets: AMENDMENT,
        ..Cfg::default()
    };
    let base = decision(800, "");
    let head = decision(800, &amendment(150)).replace("In use.", "In use now.");
    let r = amended(&cfg, &base, &head);
    assert_new("live section", &r, "error", "SD702");

    // A proposed decision has no allowance.
    let base = base.replace("status: accepted", "status: proposed");
    let head = base.clone() + &amendment(150);
    let r = amended(&cfg, &base, &head);
    assert_new("proposed", &r, "error", "SD702");
}

#[test]
fn an_amendment_can_cross_the_budget_of_a_decision() {
    for p in PROFILES {
        let cfg = Cfg {
            profile: p,
            budgets: AMENDMENT,
            ..Cfg::default()
        };
        let r = amended(&cfg, &decision(500, ""), &decision(500, &amendment(150)));
        assert_no_new(p, &r);
        assert!(all(&r).contains(" SD704 "), "{p}: {}", all(&r));
    }
    let r = amended(
        &Cfg::default(),
        &decision(500, ""),
        &decision(500, &amendment(150)),
    );
    assert_new("no key", &r, "error", "SD702");
}

#[test]
fn an_amendment_within_the_key_gives_no_sd703() {
    let cfg = Cfg {
        budgets: AMENDMENT,
        ..Cfg::default()
    };
    let r = amended(&cfg, &decision(400, ""), &decision(400, &amendment(50)));
    assert_no_new("key", &r);
    let r = amended(
        &Cfg::default(),
        &decision(400, ""),
        &decision(400, &amendment(50)),
    );
    assert_new("no key", &r, "warning", "SD703");
}

// --- SD704 by an explicit entry ---

/// The new findings of an edit of a procedure in debt.
fn edit(cfg: &Cfg, base: &str, head: &str) -> (i32, String) {
    let r = project(cfg, &[("docs/procedures/long.md", base)]);
    r.write("docs/procedures/long.md", head);
    gate(&r)
}

/// The same size, other text.
fn same_size(text: &str) -> String {
    text.replacen("inlet", "outer", 1)
}

#[test]
fn strict_and_the_group_entry_do_not_make_sd704_new() {
    let base = procedure(800, "");
    for rules in ["", "budgets = \"error\"\n"] {
        let cfg = Cfg {
            profile: "strict",
            rules,
            ..Cfg::default()
        };
        let (code, out) = edit(&cfg, &base, &same_size(&base));
        assert!(budget(&out).is_empty(), "{rules}: {out}");
        assert_eq!(code, 0, "{rules}: {out}");
    }
    // A root entry for the group beats the top entry for the code.
    let cfg = Cfg {
        rules: "SD704 = \"error\"\n",
        root: "rules = { budgets = \"error\" }\n",
        ..Cfg::default()
    };
    let (_, out) = edit(&cfg, &base, &same_size(&base));
    assert!(budget(&out).is_empty(), "{out}");
}

#[test]
fn an_explicit_entry_makes_an_edit_of_a_document_in_debt_fail() {
    let base = procedure(800, "");
    let top = Cfg {
        rules: "SD704 = \"error\"\n",
        ..Cfg::default()
    };
    let root = Cfg {
        profile: "lite",
        root: "rules = { SD704 = \"error\" }\n",
        ..Cfg::default()
    };
    let room = Cfg {
        rules: "SD704 = \"error\"\n",
        budgets: "growth = 4000\n",
        ..Cfg::default()
    };
    for (label, cfg, head) in [
        ("same size", &top, same_size(&base)),
        ("smaller", &top, procedure(700, "")),
        ("root entry", &root, same_size(&base)),
        ("within growth", &room, procedure(900, "")),
    ] {
        let (code, out) = edit(cfg, &base, &head);
        let found = lines(&out, "SD704");
        assert!(
            found.len() == 1 && found[0].contains(" error "),
            "{label}: {out}"
        );
        assert_eq!(code, 1, "{label}: {out}");
    }
    // Under the budget, the change passes.
    let (code, out) = edit(&top, &base, &procedure(350, ""));
    assert!(budget(&out).is_empty(), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn an_explicit_entry_reads_the_body_text_only() {
    let cfg = Cfg {
        rules: "SD704 = \"error\"\n",
        budgets: AMENDMENT,
        ..Cfg::default()
    };
    // Front matter, and white space.
    let base = procedure(800, "");
    let head = base.replace("status: active", "status: active\nowner: ops");
    let (_, out) = edit(&cfg, &base, &head);
    assert!(budget(&out).is_empty(), "{out}");
    let (_, out) = edit(&cfg, &base, &base.replacen(' ', "\n", 1));
    assert!(budget(&out).is_empty(), "{out}");

    // An amendment within the key.
    let r = amended(&cfg, &decision(800, ""), &decision(800, &amendment(150)));
    assert_no_new("amendment", &r);

    // A link that `mv` rewrites.
    let long = procedure(800, "\nSee [other](other.md).\n");
    let r = project(
        &cfg,
        &[
            ("docs/procedures/long.md", &long),
            ("docs/procedures/other.md", &doc("active", OTHER)),
        ],
    );
    mv(
        &r,
        &["procedures/other", "procedures/pumps/other-procedure"],
    );
    assert_no_new("mv", &r);

    // A document that the change does not touch.
    let r = project(
        &cfg,
        &[
            ("docs/procedures/long.md", &long),
            ("docs/procedures/other.md", &doc("active", OTHER)),
        ],
    );
    r.write(
        "docs/procedures/other.md",
        &doc("active", OTHER).replace("outlet", "drain"),
    );
    assert_no_new("other document", &r);
}

// --- `mv <doc> --split` ---

const TWO_PARTS: &str = "# Long\n\nRead [checks](#checks) first.\n\n## Prime\n\nOpen the inlet. See [other](other.md).\n\n## Checks\n\nRead the gauge. See [prime](#prime).\n";

fn two_parts(cfg: &Cfg) -> Repo {
    project(
        cfg,
        &[
            ("docs/procedures/long.md", &doc("active", TWO_PARTS)),
            (
                "docs/procedures/other.md",
                &doc(
                    "active",
                    "# Other\n\n## Steps\n\nDo [the checks](long.md#checks).\n",
                ),
            ),
        ],
    )
}

#[test]
fn split_proposes_a_part_for_each_level_2_section() {
    for p in PROFILES {
        let r = two_parts(&profile(p));
        let out = mv(&r, &["procedures/long", "--split", "--dry-run"]);
        for want in [
            "procedures/long#prime -> procedures/long-prime",
            "procedures/long#checks -> procedures/long-checks",
        ] {
            assert!(out.contains(want), "{out}");
        }
        assert_eq!(r.git_out(&["status", "--porcelain"]), "", "{p}");

        let done = mv(&r, &["procedures/long", "--split"]);
        assert!(
            done.contains("procedures/long#checks -> procedures/long-checks"),
            "{done}"
        );
        let checks = r.read("docs/procedures/long-checks.md");
        assert!(checks.contains("## Checks"), "{checks}");
        assert!(checks.contains("- procedures/long#checks"), "{checks}");
        // The link between the 2 parts follows both.
        assert!(checks.contains("[prime](long-prime.md#prime)"), "{checks}");
        let long = r.read("docs/procedures/long.md");
        assert!(long.contains("[checks](long-checks.md#checks)"), "{long}");
        assert!(
            long.contains("## Prime\n\nThis section moved to ["),
            "{long}"
        );
        let other = r.read("docs/procedures/other.md");
        assert!(other.contains("(long-checks.md#checks)"), "{other}");
        let (code, out, err) = r.run(&["show", "procedures/long#checks"]);
        assert_eq!(code, 0, "{out}{err}");
        // The source keeps the heading, so the old id reads the pointer.
        assert!(out.contains("This section moved to [Long checks]"), "{out}");
        let (code, out) = gate(&r);
        assert_eq!(code, 0, "{p}: {out}");

        // A second run has no section to move.
        let (code, out, err) = r.run(&["mv", "procedures/long", "--split"]);
        assert_eq!(code, 1, "{out}{err}");
        assert!(err.contains("no level 2 section"), "{err}");
    }
}

#[test]
fn split_of_a_document_in_debt_passes_and_a_large_part_is_new_in_strict() {
    let big = doc(
        "active",
        &format!(
            "# Long\n\n## Prime\n\n{}\n## Checks\n\n{}",
            fill(700),
            fill(100)
        ),
    );
    for p in PROFILES {
        let r = project(&profile(p), &[("docs/procedures/long.md", &big)]);
        mv(&r, &["procedures/long", "--split"]);
        let (code, out) = gate(&r);
        // The part over the budget is a new SD704.
        let found = lines(&out, "SD704");
        assert!(
            found.len() == 1 && found[0].contains("long-prime"),
            "{p}: {out}"
        );
        assert_eq!(code, i32::from(p == "strict"), "{p}: {out}");
    }
}

#[test]
fn split_adds_the_heading_that_the_type_requires() {
    let rule = doc(
        "active",
        "# Valve\n\n## Rules\n\n- **shut**: Each valve SHALL shut on a power loss.\n\n## Limits\n\n- **rate**: Each valve SHALL shut in 2 seconds.\n",
    );
    let r = project(&Cfg::default(), &[("docs/rules/valve.md", &rule)]);
    mv(&r, &["rules/valve", "--split"]);
    let limits = r.read("docs/rules/valve-limits.md");
    assert!(limits.contains("## Rules\n"), "{limits}");
    assert!(limits.contains("aliases: rules/valve#rate"), "{limits}");
    let (code, out, err) = r.run(&["show", "rules/valve#rate"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("Each valve SHALL shut in 2 seconds."), "{out}");
    let (code, out) = gate(&r);
    assert!(lines(&out, "SD205").is_empty(), "{out}");
    assert!(lines(&out, "SD305").is_empty(), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn split_moves_only_the_amendment_and_history_sections_of_a_decision() {
    let head = "# Kind\n\n## Decision Outcome\n\nUse it.\n";
    let text = doc(
        "accepted",
        &format!("{head}\n## Amendments\n\n{}", fill(200)),
    );
    for p in PROFILES {
        let r = project(&profile(p), &[("docs/decisions/kind.md", &text)]);
        let out = mv(&r, &["decisions/kind", "--split"]);
        assert!(!out.contains("#decision-outcome"), "{out}");
        assert!(
            out.contains("decisions/kind#amendments -> research/kind-amendments"),
            "{out}"
        );
        let part = r.read("docs/research/kind-amendments.md");
        assert!(part.contains("## Amendments"), "{part}");
        assert!(
            r.read("docs/decisions/kind.md")
                .starts_with(&doc("accepted", head))
        );
        let (code, out) = gate(&r);
        assert_eq!(code, 0, "{p}: {out}");
    }
    let r = project(
        &Cfg::default(),
        &[("docs/decisions/kind.md", &doc("accepted", head))],
    );
    let (code, _, err) = r.run(&["mv", "decisions/kind", "--split"]);
    assert_eq!(code, 1, "{err}");
    assert_eq!(r.git_out(&["status", "--porcelain"]), "");
}

#[test]
fn split_writes_nothing_when_a_later_part_fails() {
    // The row names a key of the second part and a key that stays.
    let req = "# Pump\n\n- **run**: The pump SHALL run.\n\n## Prime\n\nOpen the inlet.\n\n## Limits\n\n- **stop**: The pump SHALL stop.\n\n## Coverage table\n\n| Key | Test |\n| --- | --- |\n| run, stop | one |\n";
    let cfg = Cfg {
        root: "companion-sections = { requirements = [\"Coverage table\"] }\n",
        ..Cfg::default()
    };
    let r = project(&cfg, &[("docs/requirements/pump.md", &doc("active", req))]);
    let (code, out, err) = r.run(&["mv", "requirements/pump", "--split"]);
    assert_eq!(code, 1, "{out}{err}");
    assert_eq!(r.git_out(&["status", "--porcelain"]), "", "{err}");
    assert!(!exists(&r, "docs/requirements/pump-prime.md"));
}

#[test]
fn split_takes_one_document_and_no_destination() {
    let r = two_parts(&Cfg::default());
    for args in [
        vec!["procedures/long", "procedures/new", "--split"],
        vec!["procedures/long#prime", "--split"],
        vec!["procedures/long", "--split", "--type", "rule"],
        vec!["procedures/long", "--split", "--stub"],
        vec!["procedures/long", "--split", "--json"],
        vec!["procedures/long", "procedures/new", "--dry-run"],
    ] {
        let mut all = vec!["mv"];
        all.extend(args.iter().copied());
        let (code, out, err) = r.run(&all);
        assert_eq!(code, 2, "{args:?}: {out}{err}");
        assert_eq!(r.git_out(&["status", "--porcelain"]), "", "{args:?}");
    }
    let (code, _, err) = r.run(&["mv", "nothing", "--split"]);
    assert_eq!(code, 5, "{err}");
}
