//! `spec-dna context --query` with no target (ADR 0046) and the cap of the
//! rules in `context <target>` (ADR 0045, "The rules in `context`").

mod common;

use common::{Repo, VERSION};

const ROOTS: &str = "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";

/// The layers of the default graph that these tests use, and the layer
/// `summaries`, which the default graph does not have.
const LAYERS: &str = "[layers.foundation]\ntypes = [\"product\", \"system\", \"terms\"]\nfiles = [\"product.md\", \"system.md\", \"terms.md\"]\n\n[layers.rules]\ntypes = [\"rule\"]\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.procedures]\ntypes = [\"procedure\"]\n\n[layers.research]\ntypes = [\"research\"]\ncontext = \"on-request\"\n\n[layers.incidents]\ntypes = [\"incident\"]\ncontext = \"on-request\"\n\n[layers.summaries]\ntypes = [\"summary\"]\n\n";

fn repo() -> Repo {
    Repo::with_config(&format!("{LAYERS}{ROOTS}"))
}

/// A document with front matter, a title and sections of level 2.
fn doc(front: &str, title: &str, sections: &[(&str, &str)]) -> String {
    let mut out = String::new();
    if !front.is_empty() {
        out.push_str(&format!("---\n{front}---\n"));
    }
    out.push_str(&format!("# {title}\n"));
    for (heading, body) in sections {
        out.push_str(&format!("\n## {heading}\n\n{body}\n"));
    }
    out
}

fn run(r: &Repo, args: &[&str]) -> (i32, String, String) {
    r.commit("x");
    r.run(args)
}

fn ok(r: &Repo, args: &[&str]) -> String {
    let (code, out, err) = run(r, args);
    assert_eq!(code, 0, "{args:?}: {out}{err}");
    out
}

fn search(r: &Repo, query: &str) -> String {
    ok(r, &["context", "--query", query])
}

/// The lines of one part, from its comment to the next comment.
fn part<'a>(out: &'a str, name: &str) -> Vec<&'a str> {
    out.lines()
        .skip_while(|l| *l != format!("<!-- {name} -->"))
        .skip(1)
        .take_while(|l| !l.starts_with("<!--") && !l.is_empty())
        .collect()
}

/// The ids of the items of one part, with their anchors.
fn ids(out: &str, name: &str) -> Vec<String> {
    part(out, name)
        .iter()
        .filter_map(|l| l.strip_prefix("- `"))
        .filter_map(|l| l.split_once('`').map(|x| x.0.to_string()))
        .collect()
}

const ALWAYS: &str = "rules for each target";
const SUMMARIES: &str = "summaries";
const DOCUMENTS: &str = "documents";
const COLD: &str = "research and on-request documents";

/// A project with 1 rule, 1 top file and 1 document of each part.
fn project() -> Repo {
    let r = repo();
    r.write(
        "docs/rules/naming.md",
        &doc(
            "status: active\n",
            "Naming",
            &[("Names", "A name is short."), ("Files", "One file each.")],
        ),
    );
    r.write(
        "docs/terms.md",
        &doc(
            "applies-to: [\"**\"]\n",
            "Terms",
            &[("Words", "A zone is one bed.")],
        ),
    );
    r.write(
        "docs/rules/pumps-only.md",
        &doc(
            "status: active\napplies-to: [\"src/pumps/**\"]\n",
            "Pumps only",
            &[("Pumps", "A pump stops.")],
        ),
    );
    r.write(
        "docs/summaries/valves.md",
        &doc("", "Valve summary", &[("Now", "The valve closes.")]),
    );
    r.write(
        "docs/requirements/valves.md",
        &doc(
            "status: active\n",
            "Valve control",
            &[
                ("Purpose", "Water each bed."),
                (
                    "Requirements",
                    "- **close**: The controller SHALL close each valve after 10 minutes.",
                ),
            ],
        ),
    );
    r.write(
        "docs/research/valves.md",
        &doc(
            "",
            "Field notes",
            &[("Findings", "A valve can stick in frost.")],
        ),
    );
    r
}

#[test]
fn the_output_has_4_parts_and_no_section_text() {
    let out = search(&project(), "close the valve");
    assert!(
        out.starts_with(&format!(
            "<!-- spec-dna context {VERSION}: search (query: close valve); "
        )),
        "{out}"
    );
    // Part 1: the rule with no `applies-to` and the top file with `**`, with
    // their headings. The query does not matter, and the narrow rule is out.
    assert_eq!(ids(&out, ALWAYS), ["terms", "rules/naming"], "{out}");
    let always = part(&out, ALWAYS).join("\n");
    assert!(always.contains("sections: Names; Files"), "{out}");
    assert!(always.contains("sections: Words"), "{out}");
    assert!(always.contains("` rule, "), "{out}");
    assert!(always.contains(" chars: Naming"), "{out}");
    assert_eq!(ids(&out, SUMMARIES), ["summaries/valves#now"], "{out}");
    assert_eq!(
        ids(&out, DOCUMENTS),
        ["requirements/valves#requirements"],
        "{out}"
    );
    assert_eq!(ids(&out, COLD), ["research/valves#findings"], "{out}");
    // No section text.
    for text in [
        "SHALL close",
        "frost",
        "A name is short",
        "The valve closes",
    ] {
        assert!(!out.contains(text), "{text}: {out}");
    }
    let order: Vec<usize> = [ALWAYS, SUMMARIES, DOCUMENTS, COLD]
        .iter()
        .map(|p| out.find(&format!("<!-- {p} -->")).unwrap())
        .collect();
    assert!(order.is_sorted(), "{out}");
}

#[test]
fn the_same_input_gives_the_same_output() {
    let r = project();
    let a = search(&r, "close the valve");
    assert_eq!(a, search(&r, "close the valve"));
}

#[test]
fn each_part_has_its_limit_and_ties_go_by_id() {
    let r = repo();
    for i in 0..12 {
        r.write(
            &format!("docs/procedures/p{i:02}.md"),
            &doc(
                "status: active\n",
                &format!("Step {i:02}"),
                &[("Run", "Flush the drain.")],
            ),
        );
    }
    for i in 0..5 {
        r.write(
            &format!("docs/summaries/s{i}.md"),
            &doc("", &format!("Area {i}"), &[("Now", "Flush the drain.")]),
        );
        r.write(
            &format!("docs/research/r{i}.md"),
            &doc("", &format!("Note {i}"), &[("Seen", "Flush the drain.")]),
        );
    }
    let out = search(&r, "flush drain");
    assert_eq!(ids(&out, SUMMARIES).len(), 3, "{out}");
    assert_eq!(ids(&out, DOCUMENTS).len(), 10, "{out}");
    assert_eq!(ids(&out, COLD).len(), 3, "{out}");
    assert_eq!(ids(&out, DOCUMENTS)[0], "procedures/p00#run", "{out}");
    assert_eq!(ids(&out, DOCUMENTS)[9], "procedures/p09#run", "{out}");
    // The limits are the design, so nothing "did not fit".
    assert!(!out.contains("did not fit"), "{out}");
}

#[test]
fn a_layer_on_request_is_in_the_last_part() {
    let r = repo();
    r.write(
        "docs/incidents/2026-01-01-flood.md",
        &doc("status: open\n", "Flood", &[("Cause", "The valve stuck.")]),
    );
    r.write(
        "docs/procedures/flush.md",
        &doc("status: active\n", "Flush", &[("Run", "Open the valve.")]),
    );
    let out = search(&r, "valve");
    assert_eq!(ids(&out, DOCUMENTS), ["procedures/flush#run"], "{out}");
    assert_eq!(
        ids(&out, COLD),
        ["incidents/2026-01-01-flood#cause"],
        "{out}"
    );
}

#[test]
fn a_query_with_no_match_still_lists_the_rules() {
    let r = project();
    for query in ["zebra", "the a of"] {
        let out = search(&r, query);
        assert_eq!(ids(&out, ALWAYS), ["terms", "rules/naming"], "{out}");
        assert!(
            out.contains("<!-- no document matches the query -->"),
            "{out}"
        );
        for p in [SUMMARIES, DOCUMENTS, COLD] {
            assert!(!out.contains(&format!("<!-- {p} -->")), "{out}");
        }
    }
}

#[test]
fn the_output_stays_inside_the_budget() {
    let r = repo();
    for i in 0..6 {
        r.write(
            &format!("docs/rules/r{i}.md"),
            &doc(
                "status: active\n",
                &format!("Rule {i}"),
                &[
                    ("A long heading about the first part", "Text."),
                    ("A long heading about the second part", "Text."),
                ],
            ),
        );
    }
    for i in 0..10 {
        r.write(
            &format!("docs/procedures/p{i}.md"),
            &doc(
                "status: active\n",
                &format!("Flush number {i}"),
                &[("Run", "Flush the drain.")],
            ),
        );
    }
    r.commit("x");
    for budget in [300usize, 500, 900, 1200, 1600, 3000, 8000] {
        let (code, out, err) = r.run(&[
            "context",
            "--query",
            "flush drain",
            "--budget",
            &budget.to_string(),
        ]);
        assert_eq!(code, 0, "{out}{err}");
        assert!(
            out.chars().count() <= budget,
            "{budget}: {} {out}",
            out.chars().count()
        );
        if budget < 1600 {
            assert!(out.contains(" did not fit; raise --budget"), "{out}");
        }
    }
    // The headings go first: the items of the matches stay.
    let out = ok(
        &r,
        &["context", "--query", "flush drain", "--budget", "1600"],
    );
    assert_eq!(ids(&out, ALWAYS).len(), 6, "{out}");
    assert!(!ids(&out, DOCUMENTS).is_empty(), "{out}");
    let full = ok(&r, &["context", "--query", "flush drain"]);
    assert_eq!(full.matches("  sections: ").count(), 6, "{full}");
}

#[test]
fn the_budget_of_the_configuration_applies() {
    let r = Repo::with_config(&format!("[context]\nbudget = 700\n{LAYERS}{ROOTS}"));
    for i in 0..10 {
        r.write(
            &format!("docs/procedures/p{i}.md"),
            &doc(
                "status: active\n",
                &format!("Flush number {i}"),
                &[("Run", "Flush the drain.")],
            ),
        );
    }
    let out = search(&r, "flush");
    assert!(out.contains(" of 700 characters"), "{out}");
    assert!(out.chars().count() <= 700, "{out}");
}

#[test]
fn an_inactive_document_needs_include_inactive() {
    let r = repo();
    r.write(
        "docs/procedures/old.md",
        &doc("status: retired\n", "Old flush", &[("Run", "Flush it.")]),
    );
    r.write(
        "docs/rules/old.md",
        &doc("status: retired\n", "Old rule", &[("Run", "Flush it.")]),
    );
    r.write(
        "docs/procedures/new.md",
        &doc("status: active\n", "New flush", &[("Run", "Flush it.")]),
    );
    let out = search(&r, "flush");
    assert_eq!(ids(&out, DOCUMENTS), ["procedures/new#run"], "{out}");
    assert!(ids(&out, ALWAYS).is_empty(), "{out}");
    let all = ok(&r, &["context", "--query", "flush", "--include-inactive"]);
    assert_eq!(ids(&all, DOCUMENTS).len(), 3, "{all}");
    assert!(all.contains("[retired]"), "{all}");
    // An inactive rule is not a rule for each target.
    assert!(ids(&all, ALWAYS).is_empty(), "{all}");
}

#[test]
fn a_group_leaves_out_other_areas_and_counts_them() {
    let r = Repo::with_config(&format!(
        "areas = [\"pumps\", \"valves\"]\n[groups]\nops = [\"pumps\"]\nfarm = [\"valves\"]\n{LAYERS}{ROOTS}"
    ));
    for area in ["pumps", "valves"] {
        r.write(
            &format!("docs/requirements/{area}/flow.md"),
            &doc(
                "status: active\n",
                "Flow",
                &[(
                    "Requirements",
                    "- **flow**: The system SHALL keep the flow.",
                )],
            ),
        );
    }
    let out = ok(&r, &["context", "--query", "flow", "--group", "ops"]);
    assert_eq!(
        ids(&out, DOCUMENTS),
        ["requirements/pumps/flow#requirements"],
        "{out}"
    );
    assert!(
        out.contains("<!-- group ops: 1 document of another area not served;"),
        "{out}"
    );
    let (code, _, err) = run(&r, &["context", "--query", "flow", "--group", "none"]);
    assert_eq!(code, 2, "{err}");
}

#[test]
fn the_json_output_has_the_4_lists() {
    let r = repo();
    r.write(
        "docs/rules/naming.md",
        &doc("status: active\n", "Naming", &[("Names", "Short.")]),
    );
    r.write(
        "docs/procedures/flush.md",
        &doc("status: active\n", "Flush", &[("Run", "Flush the drain.")]),
    );
    let out = ok(&r, &["context", "--query", "drain", "--json"]);
    let text = search(&r, "drain");
    let used: usize = text.lines().skip(1).map(|l| l.chars().count() + 1).sum();
    let expected_tail = [
        format!("\"version\":\"{VERSION}\",\"entries\":[],\"paths\":[],"),
        format!("\"query\":[\"drain\"],\"budget\":8000,\"used\":{used},"),
        "\"always\":[{\"id\":\"rules/naming\",\"type\":\"rule\",".to_string(),
        "\"title\":\"Naming\",\"chars\":".to_string(),
    ]
    .concat();
    assert!(out.starts_with("{\"estimated_tokens\":"), "{out}");
    assert!(out.contains(&expected_tail), "{out}\nwant {expected_tail}");
    assert!(out.contains(",\"headings\":[\"Names\"]}]"), "{out}");
    assert!(out.contains(",\"summaries\":[],"), "{out}");
    let first_match = [
        ",\"documents\":[{\"id\":\"procedures/flush\",\"type\":\"procedure\",",
        "\"title\":\"Flush\",\"anchor\":\"run\",\"chars\":",
    ]
    .concat();
    assert!(out.contains(&first_match), "{out}");
    assert!(out.ends_with(",\"on_request\":[]}\n"), "{out}");
    for key in ["units", "full", "stubs", "omitted"] {
        assert!(!out.contains(&format!("\"{key}\":")), "{key}: {out}");
    }
    assert_eq!(out, ok(&r, &["context", "--query", "drain", "--json"]));
}

#[test]
fn the_anchor_is_the_best_section_below_the_title() {
    let r = repo();
    r.write(
        "docs/procedures/flush.md",
        &doc(
            "status: active\n",
            "Flush the drain",
            &[("Before", "Stop the pump."), ("Run", "Flush the drain.")],
        ),
    );
    r.write(
        "docs/procedures/seed.md",
        &doc("status: active\n", "Seed", &[]),
    );
    let out = search(&r, "flush drain seed");
    let mut found = ids(&out, DOCUMENTS);
    found.sort();
    assert_eq!(found, ["procedures/flush#run", "procedures/seed"], "{out}");
}

#[test]
fn the_usage_errors_stay() {
    let r = project();
    r.commit("x");
    for args in [
        &["context"][..],
        &["context", "--include-inactive"],
        &["context", "--budget", "100"],
        &["context", "--group", "ops"],
        &["context", "--json"],
    ] {
        let (code, _, err) = r.run(args);
        assert_eq!(code, 2, "{args:?}: {err}");
        assert!(
            err.contains("`context` needs a target id, path, or --path"),
            "{args:?}: {err}"
        );
    }
    for args in [
        &["context", "--query"][..],
        &["context", "--query", "a", "--budget", "x"],
    ] {
        let (code, _, err) = r.run(args);
        assert_eq!(code, 2, "{args:?}: {err}");
    }
}

#[test]
fn a_query_with_a_target_keeps_its_form() {
    let r = project();
    let out = ok(&r, &["context", "requirements/valves", "--query", "valve"]);
    assert!(out.contains("sections in full"), "{out}");
    assert!(out.contains("SHALL close"), "{out}");
    assert!(!out.contains("search (query"), "{out}");
    let path = ok(&r, &["context", "--path", "src/x.py", "--query", "valve"]);
    assert!(path.contains("sections in full"), "{path}");
}

#[test]
fn a_word_with_a_letter_outside_ascii_matches_its_forms() {
    let r = repo();
    r.write(
        "docs/procedures/valve.md",
        &doc("status: active\n", "Полив", &[("Шаги", "Закрыть клапана.")]),
    );
    let out = search(&r, "клапаны");
    assert_eq!(ids(&out, DOCUMENTS).len(), 1, "{out}");
}

#[test]
fn a_word_of_the_title_lifts_the_document() {
    let r = repo();
    r.write(
        "docs/procedures/a.md",
        &doc(
            "status: active\n",
            "Weekly steps",
            &[("Run", "Check the drain.")],
        ),
    );
    r.write(
        "docs/procedures/b.md",
        &doc(
            "status: active\n",
            "Drain care",
            &[("Run", "Check the drain.")],
        ),
    );
    let out = search(&r, "drain");
    assert_eq!(
        ids(&out, DOCUMENTS)[0].split('#').next(),
        Some("procedures/b"),
        "{out}"
    );
}

// The cap of the rules (ADR 0045, "The rules in `context`").

/// A rule with `n` sections of about `size` characters each.
fn long_rule(title: &str, n: usize, size: usize) -> String {
    let mut out = format!("---\nstatus: active\n---\n# {title}\n");
    for i in 0..n {
        out.push_str(&format!("\n## Part {i}\n\n{}.\n", "word ".repeat(size / 5)));
    }
    out
}

/// The characters that the sections of rules take in a text output: the
/// header and the text of a section in full, and the line of a stub.
fn rule_cost(out: &str) -> usize {
    let mut total = 0;
    let mut in_rule = false;
    for line in out.lines() {
        if line.starts_with("<!--") {
            in_rule = line.starts_with("<!-- rules/");
        }
        let stub = line.starts_with("- `rules/");
        if in_rule && !line.is_empty() || stub {
            total += line.chars().count() + 1;
        }
    }
    total
}

fn count(out: &str, start: &str) -> usize {
    out.lines().filter(|l| l.starts_with(start)).count()
}

fn with_target(r: &Repo) {
    r.write(
        "docs/requirements/valves.md",
        &doc(
            "status: active\n",
            "Valve control",
            &[(
                "Requirements",
                "- **close**: The controller SHALL close each valve after 10 minutes.",
            )],
        ),
    );
}

#[test]
fn long_rules_take_half_of_the_budget_at_most() {
    let r = repo();
    with_target(&r);
    r.write("docs/rules/long.md", &long_rule("Long", 12, 600));
    for budget in [2000usize, 4000, 8000] {
        let out = ok(
            &r,
            &[
                "context",
                "requirements/valves",
                "--budget",
                &budget.to_string(),
            ],
        );
        assert!(
            rule_cost(&out) <= budget / 2,
            "{budget}: {}\n{out}",
            rule_cost(&out)
        );
        assert!(out.contains("SHALL close"), "{out}");
    }
    let out = ok(&r, &["context", "requirements/valves"]);
    // Some rule sections are in full, and each other one is a stub by id.
    assert!(count(&out, "<!-- rules/long") >= 3, "{out}");
    for i in 0..12 {
        let id = format!("rules/long#part-{i}");
        assert!(
            out.contains(&format!("<!-- {id} h:")) || out.contains(&format!("- `{id}` h:")),
            "{id}: {out}"
        );
    }
}

#[test]
fn the_cap_counts_stubs_and_full_sections_together() {
    let r = repo();
    with_target(&r);
    r.write("docs/rules/many.md", &long_rule("Many", 30, 200));
    let out = ok(&r, &["context", "requirements/valves", "--budget", "6000"]);
    assert!(rule_cost(&out) <= 3000, "{}\n{out}", rule_cost(&out));
    let stubs = count(&out, "- `rules/many");
    let full = count(&out, "<!-- rules/many");
    assert!(stubs > 5 && full > 2, "{full} {stubs}\n{out}");
}

#[test]
fn each_rule_document_keeps_a_line() {
    let r = repo();
    with_target(&r);
    r.write("docs/rules/aaa.md", &long_rule("First", 40, 400));
    r.write("docs/rules/bbb.md", &long_rule("Second", 40, 400));
    r.write("docs/rules/ccc.md", &long_rule("Third", 3, 400));
    for args in [
        &["context", "requirements/valves"][..],
        &["context", "requirements/valves", "--query", "valve"],
    ] {
        let out = ok(&r, args);
        for name in ["aaa", "bbb", "ccc"] {
            assert!(out.contains(&format!("rules/{name}#")), "{name}: {out}");
        }
        assert!(rule_cost(&out) <= 4000, "{}\n{out}", rule_cost(&out));
    }
}

#[test]
fn a_code_path_has_the_same_cap() {
    let r = repo();
    r.write("src/valve.py", "def close():\n    pass\n");
    r.write("docs/rules/long.md", &long_rule("Long", 12, 600));
    let out = ok(&r, &["context", "src/valve.py", "--budget", "4000"]);
    assert!(rule_cost(&out) <= 2000, "{}\n{out}", rule_cost(&out));
    let query = ok(
        &r,
        &[
            "context",
            "src/valve.py",
            "--budget",
            "4000",
            "--query",
            "word",
        ],
    );
    assert!(rule_cost(&query) <= 2000, "{}\n{query}", rule_cost(&query));
}

#[test]
fn rules_inside_the_cap_are_in_full() {
    let r = repo();
    with_target(&r);
    r.write("docs/rules/short.md", &long_rule("Short", 5, 300));
    let out = ok(&r, &["context", "requirements/valves"]);
    assert_eq!(count(&out, "- `rules/short"), 0, "{out}");
    assert_eq!(count(&out, "<!-- rules/short"), 6, "{out}");
}

#[test]
fn the_cap_reads_the_budget_that_the_started_change_leaves() {
    let r = Repo::with_config(ROOTS);
    r.write("src/valve.py", "def close():\n    pass\n");
    r.write("docs/rules/long.md", &long_rule("Long", 12, 400));
    r.write(
        "docs/intent/close/intent.md",
        "---\nstatus: accepted\n---\n# Close\n\n## Problem\n\nWater runs.\n",
    );
    r.write(
        "docs/intent/close/plan.md",
        &format!(
            "---\nstatus: approved\n---\n# Close plan\n\n## Files\n\n- `src/valve.py`\n\n## Order\n\n{}\n",
            "- [ ] a step of the plan that is long.\n".repeat(60)
        ),
    );
    let out = ok(&r, &["context", "src/valve.py"]);
    assert!(out.contains("<!-- started change: close -->"), "{out}");
    let change: usize = {
        let mut total = 0;
        let mut inside = false;
        for line in out.lines() {
            if line.starts_with("<!--") {
                inside = line.starts_with("<!-- intent/");
            }
            if inside && !line.is_empty() || line.starts_with("- `intent/") {
                total += line.chars().count() + 1;
            }
        }
        total
    };
    assert!(change > 1000, "{change}\n{out}");
    // The text of the change tier ends with its blank lines, so allow a few.
    assert!(
        rule_cost(&out) <= (8000 - change) / 2 + 20,
        "{} {change}\n{out}",
        rule_cost(&out)
    );
}

// --- the text for agents (ADR 0046) ---

const STANDARD_LINE: &str = "Start each task or question with `spec-dna context --query \"<words>\"`. Before an edit: `spec-dna context <files>`. Before a commit: `spec-dna check`. Skills: tdd, debug, verify, review, execute (`spec-dna skill show <name>`).";
const LITE_LINE: &str = "If a task edits code or docs, run `spec-dna context <files>` once. Before a commit, run `spec-dna check`. Rules: test first (tdd),";
const ADAPTER_SKILL: &str = ".claude/skills/spec-dna/SKILL.md";

/// A project with a configuration of `profile`, after `init` wrote the
/// adapters.
fn initialized(profile: &str) -> Repo {
    let r = Repo::with_config(&format!("profile = \"{profile}\"\n{ROOTS}"));
    r.commit("x");
    let (code, out, err) = r.run(&["init"]);
    assert_eq!(code, 0, "{out}{err}");
    r
}

#[test]
fn init_writes_the_line_the_description_and_step_1_of_the_profile() {
    for profile in ["lite", "standard", "strict"] {
        let r = initialized(profile);
        let (line, other) = if profile == "lite" {
            (LITE_LINE, STANDARD_LINE)
        } else {
            (STANDARD_LINE, LITE_LINE)
        };
        let agents = r.read("AGENTS.md");
        assert!(agents.starts_with(line), "{profile}: {agents}");
        assert!(!agents.contains(other), "{profile}: {agents}");
        let skill = r.read(ADAPTER_SKILL);
        let lite = profile == "lite";
        assert_eq!(
            skill.contains("description: Loads and checks the specs for a task."),
            lite,
            "{profile}: {skill}"
        );
        assert_eq!(
            skill.contains("description: Finds and checks the specs for a task or a question."),
            !lite,
            "{profile}: {skill}"
        );
        assert_eq!(
            skill.contains("1. At the start of each task, also for a question, run `spec-dna context --query \"<words>\"` before a text search."),
            !lite,
            "{profile}: {skill}"
        );
        let (code, out, err) = run(&r, &["check", "--all"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        assert!(!out.contains("SD502"), "{profile}: {out}");
    }
}

#[test]
fn a_change_of_the_profile_gives_sd502_for_the_line_until_init_writes_it_again() {
    let r = initialized("lite");
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{ROOTS}"),
    );
    let (_, out, err) = run(&r, &["check", "--all"]);
    for path in ["AGENTS.md", "CLAUDE.md"] {
        assert!(
            out.lines().any(|l| l.starts_with(&format!("{path}:"))
                && l.contains("SD502")
                && l.contains("for the profile `standard`")),
            "{path}: {out}{err}"
        );
    }
    let (code, out, err) = run(&r, &["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(r.read("AGENTS.md").starts_with(STANDARD_LINE));
    let (code, out, err) = run(&r, &["check", "--all"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("SD502"), "{out}");
}
