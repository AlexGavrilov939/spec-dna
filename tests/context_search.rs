//! `spec-dna context --query` with no target (ADR 0046) and the share of the
//! rules in `context <target>` (ADR 0045, amendment of 2026-12-16).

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
const INACTIVE: &str = "inactive documents";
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
    for i in 0..20 {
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
    // The scores are equal, so the list takes the floor of 10 and the 5 more.
    assert_eq!(ids(&out, DOCUMENTS).len(), 15, "{out}");
    assert_eq!(ids(&out, COLD).len(), 3, "{out}");
    assert_eq!(ids(&out, DOCUMENTS)[0], "procedures/p00#run", "{out}");
    assert_eq!(ids(&out, DOCUMENTS)[9], "procedures/p09#run", "{out}");
    assert_eq!(ids(&out, DOCUMENTS)[14], "procedures/p14#run", "{out}");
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
    // The lines of the first list are never cut (ADR 0046, amendment of
    // 2026-12-16), so a budget below their size is not kept. The output at
    // budget 0 has the first list and the notes only. The text below the first
    // line is the test: the first line has the budget in it.
    let below = |out: &str| out.lines().skip(1).collect::<Vec<_>>().join("\n");
    let floor = below(&ok(
        &r,
        &["context", "--query", "flush drain", "--budget", "0"],
    ))
    .chars()
    .count();
    for budget in [300usize, 500, 900, 1200, 1600, 3000, 8000] {
        let (code, out, err) = r.run(&[
            "context",
            "--query",
            "flush drain",
            "--budget",
            &budget.to_string(),
        ]);
        assert_eq!(code, 0, "{out}{err}");
        // The full text of the 6 rules is between 1,500 and 4,000 characters, so
        // the first list is over the share (ADR 0053) up to a budget of 3,000,
        // and each of its items has a read line. At 8,000 the first list has
        // none. The floor includes the read lines.
        let reads = out.matches("  not the text: read it with").count();
        assert!(reads == 6 || reads == 0, "{budget}: {out}");
        if budget <= 3000 {
            assert_eq!(reads, 6, "{budget}: {out}");
        }
        if budget >= 8000 {
            assert_eq!(reads, 0, "{budget}: {out}");
        }
        assert!(
            out.chars().count() <= budget || below(&out).chars().count() <= floor,
            "{budget}: {} {floor} {out}",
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
fn an_inactive_document_has_its_own_part_unless_include_inactive_is_set() {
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
    // An inactive document has a part of its own.
    assert_eq!(
        ids(&out, INACTIVE),
        ["procedures/old#run", "rules/old#run"],
        "{out}"
    );
    assert!(ids(&out, ALWAYS).is_empty(), "{out}");
    let all = ok(&r, &["context", "--query", "flush", "--include-inactive"]);
    assert_eq!(ids(&all, DOCUMENTS).len(), 3, "{all}");
    assert!(!all.contains(&format!("<!-- {INACTIVE} -->")), "{all}");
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

/// A decision with a status, one section, and a front matter.
fn decision(front: &str, title: &str, body: &str) -> String {
    doc(front, title, &[("Decision Outcome", body)])
}

fn with_decisions() -> Repo {
    Repo::with_config(&format!(
        "[layers.decisions]\ntypes = [\"decision\"]\n\n{LAYERS}{ROOTS}"
    ))
}

#[test]
fn an_inactive_decision_is_listed_after_the_documents_with_its_status_and_successor() {
    let r = with_decisions();
    r.write(
        "docs/decisions/old-drain.md",
        &decision(
            "status: superseded\n",
            "Old drain choice",
            "Flush the drain by hand.",
        ),
    );
    r.write(
        "docs/decisions/new-drain.md",
        &decision(
            "status: accepted\nsupersedes: [decisions/old-drain]\n",
            "New drain choice",
            "Flush the drain by timer.",
        ),
    );
    r.write(
        "docs/decisions/no-drain.md",
        &decision(
            "status: rejected\n",
            "Rejected drain choice",
            "Flush the drain never.",
        ),
    );
    r.write(
        "docs/procedures/flush.md",
        &doc("status: active\n", "Flush", &[("Run", "Flush the drain.")]),
    );
    // An inactive research document goes to the inactive part too.
    r.write(
        "docs/research/old-notes.md",
        &doc(
            "status: retired\n",
            "Old notes",
            &[("Seen", "Flush the drain.")],
        ),
    );
    let out = search(&r, "flush drain");
    let mut active = ids(&out, DOCUMENTS);
    active.sort();
    assert_eq!(
        active,
        [
            "decisions/new-drain#decision-outcome",
            "procedures/flush#run"
        ],
        "{out}"
    );
    let mut inactive = ids(&out, INACTIVE);
    inactive.sort();
    assert_eq!(
        inactive,
        [
            "decisions/no-drain#decision-outcome",
            "decisions/old-drain#decision-outcome",
            "research/old-notes#seen"
        ],
        "{out}"
    );
    assert!(ids(&out, COLD).is_empty(), "{out}");
    let lines = part(&out, INACTIVE).join("\n");
    assert!(
        lines.contains("Old drain choice [superseded; successor: `decisions/new-drain`]"),
        "{out}"
    );
    assert!(lines.contains("Rejected drain choice [rejected]"), "{out}");
    let at = |p: &str| out.find(&format!("<!-- {p} -->")).unwrap();
    assert!(at(DOCUMENTS) < at(INACTIVE), "{out}");
    // No section text.
    assert!(!out.contains("by hand"), "{out}");
}

#[test]
fn at_most_3_inactive_documents_are_listed_best_first_and_ties_go_by_id() {
    let r = repo();
    for i in 0..4 {
        r.write(
            &format!("docs/procedures/e{i}.md"),
            &doc(
                "status: retired\n",
                &format!("Step {i}"),
                &[("Run", "Flush the drain.")],
            ),
        );
    }
    r.write(
        "docs/procedures/e9.md",
        &doc(
            "status: rejected\n",
            "Flush drain",
            &[("Run", "Flush the drain.")],
        ),
    );
    let out = search(&r, "flush drain");
    assert_eq!(
        ids(&out, INACTIVE),
        [
            "procedures/e9#run",
            "procedures/e0#run",
            "procedures/e1#run"
        ],
        "{out}"
    );
    assert!(ids(&out, DOCUMENTS).is_empty(), "{out}");
    assert!(!out.contains("no document matches"), "{out}");
}

#[test]
fn an_active_document_never_loses_its_place_to_an_inactive_one() {
    let r = repo();
    for i in 0..10 {
        r.write(
            &format!("docs/procedures/a{i}.md"),
            &doc(
                "status: active\n",
                &format!("Step {i}"),
                &[("Run", "Flush the drain.")],
            ),
        );
    }
    // The inactive documents have a better score: the title has the words.
    for i in 0..4 {
        r.write(
            &format!("docs/procedures/e{i}.md"),
            &doc(
                "status: retired\n",
                "Flush drain",
                &[("Run", "Flush the drain.")],
            ),
        );
    }
    let out = search(&r, "flush drain");
    let active = ids(&out, DOCUMENTS);
    assert_eq!(active.len(), 10, "{out}");
    assert!(
        active.iter().all(|id| id.starts_with("procedures/a")),
        "{out}"
    );
    assert_eq!(ids(&out, INACTIVE).len(), 3, "{out}");
}

#[test]
fn the_json_has_status_and_successors_on_the_inactive_item_only() {
    let r = with_decisions();
    r.write(
        "docs/procedures/flush.md",
        &doc("status: active\n", "Flush", &[("Run", "Flush the drain.")]),
    );
    r.write(
        "docs/procedures/old.md",
        &doc(
            "status: rejected\n",
            "Old flush",
            &[("Run", "Flush the drain.")],
        ),
    );
    r.write(
        "docs/decisions/old-drain.md",
        &decision(
            "status: superseded\n",
            "Old drain choice",
            "Flush the drain by hand.",
        ),
    );
    r.write(
        "docs/decisions/new-drain.md",
        &decision(
            "status: accepted\nsupersedes: [decisions/old-drain]\n",
            "New drain choice",
            "Flush the drain by timer.",
        ),
    );
    for args in [
        &["context", "--query", "drain", "--json"][..],
        &[
            "context",
            "--query",
            "drain",
            "--json",
            "--include-inactive",
        ][..],
    ] {
        let out = ok(&r, args);
        // The 2 inactive items have both fields, after `chars`. No active
        // item has one.
        assert_eq!(out.matches("\"status\":").count(), 2, "{args:?} {out}");
        assert_eq!(out.matches("\"successors\":").count(), 2, "{args:?} {out}");
        let item = |id: &str| {
            let at = out
                .find(&format!("{{\"id\":\"{id}\""))
                .unwrap_or_else(|| panic!("{args:?} {out}"));
            let end = out[at..].find('}').unwrap();
            &out[at..at + end]
        };
        assert!(
            item("procedures/old").ends_with(",\"status\":\"rejected\",\"successors\":[]"),
            "{args:?} {out}"
        );
        assert!(
            item("decisions/old-drain")
                .ends_with(",\"status\":\"superseded\",\"successors\":[\"decisions/new-drain\"]"),
            "{args:?} {out}"
        );
        for id in ["procedures/flush", "decisions/new-drain"] {
            let it = item(id);
            assert!(
                !it.contains("\"status\"") && !it.contains("\"successors\""),
                "{args:?} {out}"
            );
        }
        assert!(!out.contains("inactive"), "{out}");
    }
    // With no `--include-inactive`, the active items come before the inactive
    // ones.
    let out = ok(&r, &["context", "--query", "drain", "--json"]);
    let at = |id: &str| {
        out.find(&format!("{{\"id\":\"{id}\""))
            .unwrap_or_else(|| panic!("{out}"))
    };
    let last_active = at("procedures/flush").max(at("decisions/new-drain"));
    let first_inactive = at("procedures/old").min(at("decisions/old-drain"));
    assert!(last_active < first_inactive, "{out}");
    assert!(out.ends_with("],\"on_request\":[]}\n"), "{out}");
}

/// `n` documents of one score, and `m` of a lower one: only a word of the
/// query is in the body of the second ones.
fn flat(r: &Repo, n: usize, m: usize) {
    for i in 0..n {
        r.write(
            &format!("docs/procedures/a{i:02}.md"),
            &doc(
                "status: active\n",
                "Flush drain",
                &[("Run", "Flush the drain.")],
            ),
        );
    }
    for i in 0..m {
        r.write(
            &format!("docs/procedures/b{i:02}.md"),
            &doc(
                "status: active\n",
                &format!("Step {i}"),
                &[("Run", "Check the drain.")],
            ),
        );
    }
}

#[test]
fn the_documents_after_the_10th_need_a_score_close_to_the_10th() {
    // 12 documents with the score of the 10th: all 12 are in the list.
    let r = repo();
    flat(&r, 12, 0);
    assert_eq!(ids(&search(&r, "flush drain"), DOCUMENTS).len(), 12);
    // 20 of them: the list stops at 15.
    let r = repo();
    flat(&r, 20, 0);
    let out = search(&r, "flush drain");
    assert_eq!(ids(&out, DOCUMENTS).len(), 15, "{out}");
    // 12 of them and 5 with a lower score: the list stops inside the 11th to
    // the 15th, at the first document that is not close to the 10th.
    let r = repo();
    flat(&r, 12, 5);
    let out = search(&r, "flush drain");
    let found = ids(&out, DOCUMENTS);
    assert_eq!(found.len(), 12, "{out}");
    assert!(
        found.iter().all(|id| id.starts_with("procedures/a")),
        "{out}"
    );
    // 10 of them and 5 with a lower score: the floor of 10 only.
    let r = repo();
    flat(&r, 10, 5);
    let out = search(&r, "flush drain");
    let found = ids(&out, DOCUMENTS);
    assert_eq!(found.len(), 10, "{out}");
    assert!(
        found.iter().all(|id| id.starts_with("procedures/a")),
        "{out}"
    );
    // 5 of them and 12 with a lower score: the 10th has the lower score, so
    // the 11th to the 15th are close to it.
    let r = repo();
    flat(&r, 5, 12);
    let out = search(&r, "flush drain");
    assert_eq!(ids(&out, DOCUMENTS).len(), 15, "{out}");
}

#[test]
fn a_stub_is_no_inactive_document() {
    let r = repo();
    r.write(
        "docs/procedures/flush.md",
        &doc("status: active\n", "Flush", &[("Run", "Flush the drain.")]),
    );
    r.write(
        "docs/procedures/stub.md",
        "---\nmoved-to: procedures/flush\n---\n# Flush the drain\n\nMoved to flush: flush the drain.\n",
    );
    let out = search(&r, "flush drain");
    assert_eq!(ids(&out, DOCUMENTS), ["procedures/flush#run"], "{out}");
    assert!(!out.contains("stub"), "{out}");
    assert!(!out.contains(&format!("<!-- {INACTIVE} -->")), "{out}");
    let all = ok(&r, &["context", "--query", "drain", "--include-inactive"]);
    assert!(!all.contains("procedures/stub"), "{all}");
}

#[test]
fn no_document_matches_only_when_the_4_parts_are_empty() {
    let r = repo();
    r.write(
        "docs/procedures/old.md",
        &doc("status: retired\n", "Old", &[("Run", "Flush the drain.")]),
    );
    // Only an inactive document matches: the result is not empty.
    let out = search(&r, "flush");
    assert_eq!(ids(&out, INACTIVE), ["procedures/old#run"], "{out}");
    assert!(!out.contains("no document matches"), "{out}");
    // Nothing matches.
    let out = search(&r, "zebra");
    assert!(
        out.contains("<!-- no document matches the query -->"),
        "{out}"
    );
    assert!(!out.contains(&format!("<!-- {INACTIVE} -->")), "{out}");
}

#[test]
fn an_inactive_document_of_another_area_is_counted_by_the_group() {
    let r = Repo::with_config(&format!(
        "areas = [\"pumps\", \"valves\"]\n[groups]\nops = [\"pumps\"]\nfarm = [\"valves\"]\n{LAYERS}{ROOTS}"
    ));
    for (area, status) in [("pumps", "retired"), ("valves", "rejected")] {
        r.write(
            &format!("docs/requirements/{area}/flow.md"),
            &doc(
                &format!("status: {status}\n"),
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
        ids(&out, INACTIVE),
        ["requirements/pumps/flow#requirements"],
        "{out}"
    );
    assert!(
        out.contains("<!-- group ops: 1 document of another area not served;"),
        "{out}"
    );
    assert!(!out.contains("valves/flow"), "{out}");
}

#[test]
fn the_inactive_part_goes_last_in_the_budget_and_pays_its_comment_with_its_first_line() {
    let r = repo();
    for i in 0..3 {
        r.write(
            &format!("docs/procedures/a{i}.md"),
            &doc(
                "status: active\n",
                &format!("Flush number {i}"),
                &[("Run", "Flush the drain.")],
            ),
        );
        r.write(
            &format!("docs/procedures/e{i}.md"),
            &doc(
                "status: retired\n",
                &format!("Old flush {i}"),
                &[("Run", "Flush the drain.")],
            ),
        );
    }
    r.commit("x");
    let mut seen = false;
    for budget in (300usize..1200).step_by(7) {
        let (code, out, err) = r.run(&[
            "context",
            "--query",
            "flush drain",
            "--budget",
            &budget.to_string(),
        ]);
        assert_eq!(code, 0, "{out}{err}");
        assert!(out.chars().count() <= budget, "{budget}: {out}");
        let active = ids(&out, DOCUMENTS).len();
        let inactive_n = ids(&out, INACTIVE).len();
        // The lines drop from the end: an inactive line needs all active ones.
        assert!(inactive_n == 0 || active == 3, "{budget}: {out}");
        // A comment with no line under it is not possible.
        assert_eq!(
            out.contains(&format!("<!-- {INACTIVE} -->")),
            inactive_n > 0,
            "{budget}: {out}"
        );
        seen |= inactive_n > 0 && inactive_n < 3;
    }
    assert!(seen, "no budget cut the inactive part");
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
        // The message names the search.
        assert!(
            err.contains("`--query \"<words>\"` searches with no target"),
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

// The share of the rules and top files (ADR 0045, amendment of 2026-12-16). The
// tests of the short entries are in `context_short.rs`. Here the rules are long,
// so the first tier is over its share, and the tests count what the tier uses.
// The value of the share is not here: each test reads it from `stats --order`.

/// A rule with `n` sections of about `size` characters each.
fn long_rule(title: &str, n: usize, size: usize) -> String {
    let mut out = format!("---\nstatus: active\n---\n# {title}\n");
    for i in 0..n {
        out.push_str(&format!("\n## Part {i}\n\n{}.\n", "word ".repeat(size / 5)));
    }
    out
}

/// The characters that the first tier takes in a text output: the header and
/// the text of a section in full, the line of a stub, the id line of a short
/// entry, its read line and its line of headings (ADR 0053 added the read line,
/// so the helper counts it).
fn rule_cost(out: &str) -> usize {
    let mut total = 0;
    let mut in_rule = false;
    for line in out.lines() {
        if line.starts_with("<!--") {
            in_rule = line.starts_with("<!-- rules/");
        }
        let line_of_rules = line.starts_with("- `rules/")
            || line.starts_with("  not the text: ")
            || line.starts_with("  sections: ");
        if in_rule && !line.is_empty() || line_of_rules {
            total += line.chars().count() + 1;
        }
    }
    total
}

/// The characters of the id lines and the read lines of the short entries and
/// of the stub lines of the rules: the lines that no share cuts.
fn id_cost(out: &str) -> usize {
    out.lines()
        .filter(|l| l.starts_with("- `rules/") || l.starts_with("  not the text: "))
        .map(|l| l.chars().count() + 1)
        .sum()
}

fn count(out: &str, start: &str) -> usize {
    out.lines().filter(|l| l.starts_with(start)).count()
}

/// The share of the rules and top files of the project, in characters, at the
/// budget of its configuration.
fn share_of(r: &Repo) -> usize {
    r.commit("x");
    let (code, out, err) = r.run(&["stats", "--order", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    let at = out.find("\"share\":").expect("a key share") + "\"share\":".len();
    out[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

/// A project whose `context.budget` is `budget`.
fn repo_with_budget(budget: usize) -> Repo {
    Repo::with_config(&format!("[context]\nbudget = {budget}\n{LAYERS}{ROOTS}"))
}

/// The tier uses its share, but its id lines. They are never cut, so they can
/// be over the share. A few characters are for the end of a line.
fn assert_inside_the_share(out: &str, share: usize) {
    let cost = rule_cost(out);
    assert!(
        cost <= share.max(id_cost(out)) + 10,
        "{cost} is over the share {share}\n{out}"
    );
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
fn long_rules_are_short_entries_inside_their_share_at_each_budget() {
    for budget in [2000usize, 4000, 8000] {
        let r = repo_with_budget(budget);
        with_target(&r);
        r.write("docs/rules/long.md", &long_rule("Long", 12, 600));
        let share = share_of(&r);
        let out = ok(&r, &["context", "requirements/valves"]);
        assert_inside_the_share(&out, share);
        assert!(out.contains("SHALL close"), "{budget}: {out}");
        // A short entry: the id line and the headings. No section in full and
        // no stub line of the rule.
        assert!(out.contains("- `rules/long` rule, "), "{budget}: {out}");
        assert!(
            out.contains("  sections: Part 0; Part 1; "),
            "{budget}: {out}"
        );
        assert!(out.contains("; Part 11\n"), "{budget}: {out}");
        assert_eq!(count(&out, "<!-- rules/long"), 0, "{budget}: {out}");
        assert_eq!(count(&out, "- `rules/long#"), 0, "{budget}: {out}");
    }
}

#[test]
fn the_share_counts_the_id_line_the_headings_and_the_text_together() {
    let r = repo_with_budget(6000);
    with_target(&r);
    // 30 sections: the line of headings has 12 of them and `and 18 more`.
    r.write("docs/rules/many.md", &long_rule("Many", 30, 200));
    let share = share_of(&r);
    let out = ok(&r, &["context", "requirements/valves"]);
    assert_inside_the_share(&out, share);
    assert!(out.contains("; Part 11; and 18 more\n"), "{out}");
    assert_eq!(count(&out, "- `rules/many`"), 1, "{out}");
    assert_eq!(count(&out, "<!-- rules/many"), 0, "{out}");
}

#[test]
fn each_rule_document_keeps_a_line() {
    let r = repo();
    with_target(&r);
    r.write("docs/rules/aaa.md", &long_rule("First", 40, 400));
    r.write("docs/rules/bbb.md", &long_rule("Second", 40, 400));
    r.write("docs/rules/ccc.md", &long_rule("Third", 3, 400));
    let share = share_of(&r);
    for args in [
        &["context", "requirements/valves"][..],
        &["context", "requirements/valves", "--query", "valve"],
    ] {
        let out = ok(&r, args);
        for name in ["aaa", "bbb", "ccc"] {
            assert!(out.contains(&format!("rules/{name}")), "{name}: {out}");
        }
        assert_inside_the_share(&out, share);
    }
}

#[test]
fn a_code_path_has_the_same_share() {
    let r = repo_with_budget(4000);
    r.write("src/valve.py", "def close():\n    pass\n");
    r.write("docs/rules/long.md", &long_rule("Long", 12, 600));
    let share = share_of(&r);
    let out = ok(&r, &["context", "src/valve.py"]);
    assert!(out.contains("- `rules/long` rule, "), "{out}");
    assert_inside_the_share(&out, share);
    // ADR 0053 changed this part. The query `word` matches the sections of the
    // rule, so its short entry serves the ones that the share holds, best first.
    // It is still a short entry with its id line, and the share holds.
    let query = ok(&r, &["context", "src/valve.py", "--query", "word"]);
    assert!(query.contains("- `rules/long` rule, "), "{query}");
    let served = count(&query, "<!-- rules/long#part-");
    assert!((1..12).contains(&served), "{served}: {query}");
    assert_inside_the_share(&query, share);
    // A query that matches no section of the rule gives the entry of before.
    let none = ok(&r, &["context", "src/valve.py", "--query", "zebra"]);
    assert_eq!(count(&none, "<!-- rules/long"), 0, "{none}");
    assert_inside_the_share(&none, share);
}

#[test]
fn rules_inside_the_share_are_in_full() {
    let r = repo();
    with_target(&r);
    // About 600 characters: far under a quarter of the default budget.
    r.write("docs/rules/short.md", &long_rule("Short", 3, 100));
    let out = ok(&r, &["context", "requirements/valves"]);
    assert_eq!(count(&out, "- `rules/short"), 0, "{out}");
    assert_eq!(count(&out, "<!-- rules/short"), 4, "{out}");
    assert!(!out.contains("rules and top files in short"), "{out}");
}

/// The characters that a text output of `context` uses, from its first line.
fn used_of(out: &str) -> usize {
    let first = out.lines().next().unwrap();
    let at = first.find(" of ").expect("a first line with `N of M`");
    first[..at].rsplit(' ').next().unwrap().parse().unwrap()
}

#[test]
fn the_share_reads_the_budget_that_the_started_change_leaves() {
    // A rule of a size between 2 shares: the share of the whole budget, and
    // the share of the budget that the started change leaves. The test reads
    // both from `stats --order`, so it holds for each value of the share.
    let rule = |size: usize| {
        format!(
            "---\nstatus: active\n---\n# Long\n\n## Part\n\n{}\n",
            "word ".repeat(size / 5)
        )
    };
    let r = Repo::with_config(ROOTS);
    r.write("src/valve.py", "def close():\n    pass\n");
    r.write("docs/rules/long.md", &rule(1000));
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
    let with = ok(&r, &["context", "src/valve.py"]);
    assert!(with.contains("<!-- started change: close -->"), "{with}");
    let without = ok(&r, &["context", "src/other.py"]);
    let change = used_of(&with) - used_of(&without);
    assert!(change > 1000, "{change}\n{with}");
    let share_all = share_of(&r);
    // The share of the budget that the change leaves: the same project with
    // that budget and no change.
    let other = repo_with_budget(8000 - change);
    other.write("docs/rules/long.md", &rule(1000));
    let share_left = share_of(&other);
    assert!(share_left < share_all, "{share_left} {share_all}");
    // The full text of the rule is in the middle of the 2 shares. It is the
    // text of 1,000 characters, and what the first probe adds to it.
    let aim = (share_all + share_left) / 2;
    let probe = used_of(&ok(&r, &["context", "src/other.py", "--budget", "64000"]));
    r.write("docs/rules/long.md", &rule(1000 + aim - probe));
    let full = used_of(&ok(&r, &["context", "src/other.py", "--budget", "64000"]));
    assert!(full.abs_diff(aim) < 20, "{full} {aim}");
    // A path that the change does not name: the share of the whole budget, and
    // the rule is in full.
    let out = ok(&r, &["context", "src/other.py"]);
    assert_eq!(count(&out, "<!-- rules/long#part"), 1, "{out}");
    assert_eq!(count(&out, "- `rules/long`"), 0, "{out}");
    // A path that it names: the share of what the change leaves, and the rule
    // is a short entry.
    let out = ok(&r, &["context", "src/valve.py"]);
    assert_eq!(count(&out, "<!-- rules/long#part"), 0, "{out}");
    assert_eq!(count(&out, "- `rules/long` rule, "), 1, "{out}");
    assert!(out.contains("<!-- started change: close -->"), "{out}");
    assert_inside_the_share(&out, share_left);
}

#[test]
fn the_first_list_of_a_search_is_never_cut() {
    let r = repo();
    for i in 0..120 {
        r.write(
            &format!("docs/rules/r{i:03}.md"),
            &doc(
                "status: active\n",
                &format!("Rule {i:03}"),
                &[("Names", "A name is short."), ("Files", "One file each.")],
            ),
        );
    }
    r.write(
        "docs/procedures/flush.md",
        &doc("status: active\n", "Flush", &[("Run", "Open the valve.")]),
    );
    r.commit("x");
    for budget in ["1000", "300", "0"] {
        let out = ok(&r, &["context", "--query", "valve", "--budget", budget]);
        assert_eq!(ids(&out, ALWAYS).len(), 120, "{budget}: {out}");
        let json = ok(
            &r,
            &["context", "--query", "valve", "--budget", budget, "--json"],
        );
        assert_eq!(
            json.matches("{\"id\":\"rules/r").count(),
            120,
            "{budget}: {json}"
        );
        // The lines are over the budget: the budget does not cut them. Each of
        // them has its read line, because the first list is over the share (ADR
        // 0053), and the read lines are never cut either.
        let budget: usize = budget.parse().unwrap();
        assert!(out.chars().count() > budget.max(1000), "{budget}: {out}");
        assert_eq!(
            out.matches("  not the text: read it with").count(),
            120,
            "{out}"
        );
        assert!(!json.contains("not the text"), "{budget}: {json}");
    }
}

// --- the read line and the rules that match (ADR 0053) -----------------------

/// About `n` characters of words that no query of these tests matches.
fn filler(n: usize) -> String {
    "word ".repeat(n / 5).trim_end().to_string()
}

/// A rule with 2 long sections, so its full text is over the share. `alpha` is
/// the start of its first section.
fn big_rule(title: &str, alpha: &str) -> String {
    doc(
        "status: active\n",
        title,
        &[
            ("Alpha", &format!("{alpha} {}", filler(2400))),
            ("Beta", &filler(2400)),
        ],
    )
}

/// A project whose first list is over the share: 3 rules of about 5,000
/// characters. The rule `rules/zed` has the word `zebra` in its section
/// `Alpha`.
fn over_the_share() -> Repo {
    let r = repo();
    r.write("docs/rules/aaa.md", &big_rule("Rule Aaa", "first"));
    r.write("docs/rules/bbb.md", &big_rule("Rule Bbb", "second"));
    r.write("docs/rules/zed.md", &big_rule("Rule Zed", "zebra zebra"));
    r
}

/// The read line of a short entry (ADR 0053), with its end of line.
fn read_line(id: &str) -> String {
    format!("  not the text: read it with `spec-dna show {id}`\n")
}

const MATCH: &str = "rules and top files that match the query";

/// The lines of the part of the sections that match: from its comment up to the
/// next list.
fn match_part(out: &str) -> String {
    let at = out
        .find(&format!("<!-- {MATCH} -->\n"))
        .unwrap_or_else(|| panic!("no part {MATCH}: {out}"));
    let rest = &out[at..];
    let end = [SUMMARIES, DOCUMENTS, INACTIVE, COLD]
        .iter()
        .filter_map(|n| rest.find(&format!("<!-- {n} -->")))
        .min()
        .unwrap_or(rest.len());
    rest[..end].to_string()
}

#[test]
fn a_search_over_the_share_has_the_read_line_on_each_item_of_the_first_list() {
    let r = over_the_share();
    let out = search(&r, "zebra");
    let lines: Vec<&str> = out.lines().collect();
    for id in ["rules/aaa", "rules/bbb", "rules/zed"] {
        let at = lines
            .iter()
            .position(|l| l.starts_with(&format!("- `{id}` ")))
            .unwrap_or_else(|| panic!("{id}: {out}"));
        // The read line is after the id line and before the line of headings.
        assert_eq!(lines[at + 1], read_line(id).trim_end(), "{out}");
        assert!(lines[at + 2].starts_with("  sections: "), "{out}");
        assert_eq!(read_line(id).chars().count(), 46 + id.chars().count());
    }
    assert_eq!(out.matches("not the text").count(), 3, "{out}");
    // `--json` has no key for it.
    let json = ok(&r, &["context", "--query", "zebra", "--json"]);
    assert!(!json.contains("not the text"), "{json}");
}

#[test]
fn a_search_has_the_same_tree_inside_the_share_and_over_it() {
    let r = over_the_share();
    r.commit("x");
    // The tree is the same. At a budget of 64,000 the share is far over its full
    // text, so the output is the output of before ADR 0053.
    for args in [
        vec!["context", "--query", "zebra", "--budget", "64000"],
        vec!["context", "--query", "zebra", "--budget", "64000", "--json"],
    ] {
        let out = ok(&r, &args);
        assert!(!out.contains("not the text"), "{out}");
        assert!(!out.contains(MATCH), "{out}");
        assert!(!out.contains("\"matched\""), "{out}");
    }
    let inside = ok(&r, &["context", "--query", "zebra", "--budget", "64000"]);
    assert!(
        inside.contains("<!-- documents -->") || inside.contains("<!-- rules for each target -->")
    );
    // At the default budget, the share is under the full text.
    let over = ok(&r, &["context", "--query", "zebra"]);
    assert_eq!(over.matches("not the text").count(), 3, "{over}");
    assert!(over.contains(MATCH), "{over}");
    // The lists keep their items, with and without the read lines.
    for name in [ALWAYS, DOCUMENTS] {
        assert_eq!(ids(&inside, name), ids(&over, name), "{name}");
    }
}

#[test]
fn the_first_list_is_short_when_its_full_text_is_over_the_share_of_the_search_budget() {
    let r = over_the_share();
    r.commit("x");
    // The full text of the first list is the characters of `stats --order` when
    // the tier is in full.
    let (code, stats, err) = r.run(&["stats", "--order", "--json", "--budget", "64000"]);
    let _ = (code, err);
    let _ = stats;
    let at = |budget: usize| {
        ok(
            &r,
            &[
                "context",
                "--query",
                "zebra",
                "--budget",
                &budget.to_string(),
            ],
        )
    };
    // Find the budget where the read lines go. It is twice the full text.
    let (mut low, mut high) = (100usize, 64000usize);
    assert!(at(low).contains("not the text"));
    assert!(!at(high).contains("not the text"));
    while high - low > 1 {
        let mid = (low + high) / 2;
        if at(mid).contains("not the text") {
            low = mid;
        } else {
            high = mid;
        }
    }
    // `high` is the least budget with no read line: its share, `high / 2`, is
    // the full text of the first list.
    let full = high / 2;
    assert!(full > 4000 && full < 32000, "{full}");
    assert!(at(2 * full - 2).contains("not the text"));
    assert!(!at(2 * full).contains("not the text"));
}

#[test]
fn a_rule_that_the_list_documents_would_hold_gets_its_best_section_in_the_new_part() {
    let r = over_the_share();
    r.write(
        "docs/procedures/zebra.md",
        &doc("status: active\n", "Zebra", &[("Run", "A zebra crosses.")]),
    );
    let out = search(&r, "zebra");
    // The part is after the first list and before `documents`.
    let at = |needle: &str| {
        out.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {out}"))
    };
    assert!(
        at("- `rules/zed` rule") < at(&format!("<!-- {MATCH} -->")),
        "{out}"
    );
    assert!(
        at(&format!("<!-- {MATCH} -->")) < at("<!-- documents -->"),
        "{out}"
    );
    let part = match_part(&out);
    // Its best section is `Alpha`, with the header line, the text, an empty
    // line, and the tier `rule`.
    assert!(
        part.starts_with(&format!("<!-- {MATCH} -->\n<!-- rules/zed#alpha h:")),
        "{part}"
    );
    assert!(
        part.contains(" rule/active rule -->\n## Alpha\n\nzebra zebra word"),
        "{part}"
    );
    assert!(part.ends_with("\n\n"), "{part}");
    // The rule that does not match has no section, and the list `documents`
    // is what it was.
    assert_eq!(part.matches("<!-- rules/").count(), 1, "{part}");
    assert_eq!(ids(&out, DOCUMENTS), ["procedures/zebra#run"], "{out}");
    // The line of the first list has no anchor.
    assert!(out.contains("- `rules/zed` rule, "), "{out}");
    // The note of an empty search is not there when a rule matches, also with
    // no other document.
    let only = search(&over_the_share(), "zebra");
    assert!(!only.contains("no document matches the query"), "{only}");
}

#[test]
fn a_top_file_that_matches_has_the_tier_applies() {
    let r = over_the_share();
    r.write(
        "docs/terms.md",
        &doc(
            "applies-to: [\"**\"]\n",
            "Terms",
            &[("Words", &format!("quokka {}", filler(2400)))],
        ),
    );
    let out = search(&r, "quokka");
    let part = match_part(&out);
    assert!(part.contains("<!-- terms#words h:"), "{part}");
    assert!(
        part.contains(" terms applies -->\n## Words\n\nquokka word"),
        "{part}"
    );
}

/// `n` procedures that the query `flush drain` matches with one score: the
/// same title and the same text.
fn same_score(r: &Repo, n: usize) {
    for i in 0..n {
        r.write(
            &format!("docs/procedures/p{i:02}.md"),
            &doc(
                "status: active\n",
                "Flush drain",
                &[("Run", "Flush the drain.")],
            ),
        );
    }
}

/// A rule over the share whose section `Run` has the text of the procedures of
/// `same_score`. Its title has `extra` more words, which lower the score of its
/// title section a little. The score of the rule is the score of its best
/// section, and its title section has the best score.
fn flush_rule(extra: usize) -> String {
    doc(
        "status: active\n",
        &format!("Flush drain {}", "pipe ".repeat(extra)),
        &[("Run", "Flush the drain."), ("Other", &filler(5000))],
    )
}

#[test]
fn a_first_list_document_matches_in_the_first_10_or_in_the_first_15_near_the_10th() {
    // The rule has the score of each procedure, and its id is after theirs. So
    // `n` procedures are before it.
    let matches = |n: usize| -> bool {
        let r = repo();
        same_score(&r, n);
        r.write("docs/rules/flush.md", &flush_rule(0));
        let out = search(&r, "flush drain");
        out.contains("<!-- rules/flush#run h:")
    };
    // At most 9 before it: it is one of the first 10.
    assert!(matches(0));
    assert!(matches(9));
    // 10 to 14 before it, with the score of the 10th: it is one of the first 15.
    assert!(matches(10));
    assert!(matches(14));
    // 15 before it: the list `documents` has 15 items, and it would be the 16th.
    assert!(!matches(15));
    assert!(!matches(20));
}

#[test]
fn a_first_list_document_after_the_10th_needs_90_percent_of_the_10th() {
    // 10 procedures have the best score. A rule with the same text and more
    // words in its title has a lower score. A few words keep it over 90% of the
    // 10th. Many words bring it under.
    let run = |extra: usize| -> (bool, Vec<String>) {
        let r = repo();
        same_score(&r, 10);
        r.write("docs/rules/flush.md", &flush_rule(extra));
        let out = search(&r, "flush drain");
        (
            out.contains("<!-- rules/flush#run h:"),
            ids(&out, DOCUMENTS),
        )
    };
    let (near, list_near) = run(3);
    let (far, list_far) = run(30);
    assert!(near);
    assert!(!far);
    // The first list takes no place of the list `documents`: its 10 items are
    // the same in both searches.
    assert_eq!(list_near.len(), 10);
    assert_eq!(list_near, list_far);
}

#[test]
fn the_documents_list_is_the_same_with_and_without_the_new_part() {
    let build = || {
        let r = repo();
        same_score(&r, 12);
        r.write("docs/rules/flush.md", &flush_rule(0));
        r
    };
    let r = build();
    let over = ok(&r, &["context", "--query", "flush drain"]);
    let inside = ok(
        &r,
        &["context", "--query", "flush drain", "--budget", "64000"],
    );
    assert!(over.contains("<!-- rules/flush#run h:"), "{over}");
    assert!(!inside.contains("<!-- rules/flush#run h:"), "{inside}");
    assert_eq!(ids(&over, DOCUMENTS), ids(&inside, DOCUMENTS));
    assert_eq!(ids(&over, DOCUMENTS).len(), 12);
}

#[test]
fn a_rule_with_a_match_in_its_title_section_only_has_its_title_section() {
    let r = repo();
    // The word is in the title and in the text below the title. No other
    // section has it.
    r.write(
        "docs/rules/quokka.md",
        &format!(
            "---\nstatus: active\n---\n# Quokka rule\n\nA quokka is small.\n\n## Alpha\n\n{}\n\n## Beta\n\n{}\n",
            filler(2400),
            filler(2400)
        ),
    );
    let out = search(&r, "quokka");
    let part = match_part(&out);
    assert!(part.contains("<!-- rules/quokka#quokka-rule h:"), "{part}");
    assert!(
        part.contains("# Quokka rule\n\nA quokka is small.\n\n"),
        "{part}"
    );
    assert!(!part.contains("## Alpha"), "{part}");
}

#[test]
fn the_new_part_takes_the_room_that_is_left_and_the_headings_go_first() {
    let r = repo();
    // 2 rules over the share. `big` has a best section of about 1,500
    // characters, and `small` a section of about 150.
    let section_of = |n: usize, hits: usize| format!("{} {}", "quokka ".repeat(hits), filler(n));
    r.write(
        "docs/rules/big.md",
        &doc(
            "status: active\n",
            "Big",
            &[("Alpha", &section_of(1500, 6)), ("Beta", &filler(4000))],
        ),
    );
    r.write(
        "docs/rules/small.md",
        &doc(
            "status: active\n",
            "Small",
            &[("Alpha", &section_of(150, 1)), ("Beta", &filler(4000))],
        ),
    );
    r.commit("x");
    let at = |budget: usize| {
        let b = budget.to_string();
        let (code, out, err) = r.run(&["context", "--query", "quokka", "--budget", &b]);
        assert_eq!(code, 0, "{out}{err}");
        out
    };
    let full = at(8000);
    assert!(full.contains("<!-- rules/big#alpha h:"), "{full}");
    assert!(full.contains("<!-- rules/small#alpha h:"), "{full}");
    // The best document comes first.
    assert!(
        full.find("<!-- rules/big#alpha").unwrap() < full.find("<!-- rules/small#alpha").unwrap(),
        "{full}"
    );
    // Step 1: the lines. Step 2: the sections, each while it fits. Step 3: the
    // lines of headings. At each budget the lines of the first list and their
    // read lines are there.
    let (mut small_only, mut headings_only, mut no_room) = (false, false, false);
    for budget in (0..=900).step_by(20) {
        let out = at(budget);
        assert_eq!(out.matches("not the text").count(), 2, "{budget}: {out}");
        assert_eq!(ids(&out, ALWAYS).len(), 2, "{budget}: {out}");
        let (small, big) = (
            out.contains("<!-- rules/small#alpha h:"),
            out.contains("<!-- rules/big#alpha h:"),
        );
        // A section is a whole one, or it is not there.
        if big {
            assert!(out.contains(&"quokka ".repeat(6)), "{budget}: {out}");
        }
        // A section that does not fit is not there, and a later one can fit.
        small_only |= small && !big;
        // The note counts the lines of headings that did not fit, and no
        // section.
        let gone = 2 - out.matches("  sections: ").count();
        if gone > 0 {
            let note =
                format!("<!-- {gone} more lines did not fit; raise --budget to see them -->");
            assert!(out.contains(&note), "{budget}: {out}");
            no_room = true;
        } else {
            assert!(!out.contains("did not fit"), "{budget}: {out}");
            // The lines of headings take the room that the sections leave.
            headings_only |= !small && !big;
        }
    }
    assert!(small_only && headings_only && no_room);
    // With more room, the best section comes first.
    let more = at(8000);
    assert!(
        more.find("<!-- rules/big#alpha").unwrap() < more.find("<!-- rules/small#alpha").unwrap(),
        "{more}"
    );
}

#[test]
fn the_json_has_the_key_matched_after_always_and_only_with_a_section() {
    let r = over_the_share();
    let json = ok(&r, &["context", "--query", "zebra", "--json"]);
    let at = |key: &str| {
        json.find(&format!("\"{key}\":"))
            .unwrap_or_else(|| panic!("{key}: {json}"))
    };
    assert!(at("always") < at("matched"), "{json}");
    assert!(at("matched") < at("summaries"), "{json}");
    let part = &json[at("matched")..at("summaries")];
    for key in [
        "\"id\":\"rules/zed#alpha\"",
        "\"hash\":",
        "\"chars\":",
        "\"text\":\"## Alpha\\n\\nzebra zebra word",
    ] {
        assert!(part.contains(key), "{key}: {part}");
    }
    assert_eq!(part.matches("{\"id\"").count(), 1, "{part}");
    // A search that matches no rule, and a first list inside its share, have no
    // key.
    for args in [
        vec!["context", "--query", "nothingmatches", "--json"],
        vec!["context", "--query", "zebra", "--budget", "64000", "--json"],
    ] {
        let json = ok(&r, &args);
        assert!(!json.contains("\"matched\""), "{args:?}: {json}");
    }
    // The key `always` still has its 4 keys: the read line is no key.
    assert!(json.contains("\"headings\":[\"Alpha\",\"Beta\"]"), "{json}");
}

// --- the text for agents (ADR 0046) ---

const STANDARD_LINE: &str = "Start each task or question with 2-3 searches: `spec-dna context --query \"<2-4 words>\"`. Before you answer on the subject of a rule marked `not the text`, run `spec-dna show <id>`. Before an edit: `spec-dna context <files>`. Before a commit: `spec-dna check`. Skills: `spec-dna skill show <name>`. Approval commits only on the owner's word in the chat.";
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
            skill.contains("1. At the start of each task, also for a question, run 2 or 3 searches before a text search: `spec-dna context --query \"<words>\"`."),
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

/// The first `n` distinct words that the limit tests use. A word has 6 letters.
/// No word is the prefix of another word, so no word matches another word.
fn words(n: usize) -> Vec<String> {
    let letters = [
        "b", "d", "f", "g", "k", "l", "m", "n", "p", "r", "s", "t", "v", "z",
    ];
    let vowels = ["a", "e", "i", "o", "u"];
    let mut out = Vec::new();
    'all: for a in letters {
        for b in letters {
            for c in letters {
                for v in vowels {
                    out.push(format!("{a}{v}{b}{v}{c}x"));
                    if out.len() == n {
                        break 'all;
                    }
                }
            }
        }
    }
    out
}

/// The query of the golden tests: 30 words, of which 8 are in the project.
const QUERY_30: &str = "close valve water bed pump stop frost name file zone stick minute controller flush drain restart backoff limit gate summary field notes finding purpose requirement rule step area seen rank";

/// Compares the output with the golden file. The file has `VERSION` in place of
/// the version of the binary. `UPDATE_GOLDEN=1` writes the file.
fn golden(name: &str, actual: &str) {
    let actual = actual.replace(VERSION, "VERSION");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing golden {name}; run with UPDATE_GOLDEN=1"));
    assert_eq!(actual, expected, "golden {name} differs");
}

/// A query of 30 terms is below the limit of 40. The output uses all 30 terms
/// and has no note. The golden files hold this output.
#[test]
fn a_query_of_30_terms_keeps_all_30_terms_and_has_no_note() {
    let r = project();
    let words: Vec<&str> = QUERY_30.split(' ').collect();
    assert_eq!(words.len(), 30);
    for (name, args) in [
        ("search-30.txt", vec!["context", "--query", QUERY_30]),
        (
            "search-30.json",
            vec!["context", "--query", QUERY_30, "--json"],
        ),
        (
            "target-30.txt",
            vec!["context", "requirements/valves", "--query", QUERY_30],
        ),
        (
            "target-30.json",
            vec![
                "context",
                "requirements/valves",
                "--query",
                QUERY_30,
                "--json",
            ],
        ),
    ] {
        let out = ok(&r, &args);
        // All 30 words are terms, and the output has no note of the limit.
        let terms = if args.contains(&"--json") {
            format!("\"query\":[\"{}\"]", words.join("\",\""))
        } else {
            format!("(query: {})", words.join(" "))
        };
        assert!(out.contains(&terms), "{out}");
        assert!(!out.contains("ignored_terms"), "{out}");
        assert!(!out.contains("were not used"), "{out}");
        golden(&format!("context-{name}"), &out);
    }
}

/// The terms of the query that the output shows: the header of the text form,
/// or the key `query` of the JSON form.
fn shown_terms(out: &str, as_json: bool) -> Vec<String> {
    if as_json {
        let at = out.find("\"query\":[").unwrap() + "\"query\":[".len();
        let list = &out[at..at + out[at..].find(']').unwrap()];
        return list
            .split(',')
            .map(|w| w.trim_matches('"').into())
            .collect();
    }
    let at = out.find("(query: ").unwrap() + "(query: ".len();
    out[at..at + out[at..].find(')').unwrap()]
        .split(' ')
        .map(String::from)
        .collect()
}

/// Runs the query as a search and as a request with a target, in the text form
/// and in the JSON form. The second part of each pair is the JSON form.
fn limit_outputs(r: &Repo, query: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for target in [None, Some("requirements/valves")] {
        for json in [false, true] {
            let mut args = vec!["context"];
            args.extend(target);
            args.extend(["--query", query]);
            if json {
                args.push("--json");
            }
            out.push((ok(r, &args), json));
        }
    }
    out
}

#[test]
fn a_query_of_40_terms_is_not_limited() {
    let r = project();
    // 40 terms with function words and repeats between them: the limit counts
    // the terms that are left.
    let list = words(40);
    let mut query = String::new();
    for w in &list {
        query.push_str(&format!("the {w} a {w} "));
    }
    for (out, json) in limit_outputs(&r, &query) {
        assert_eq!(shown_terms(&out, json), list, "{out}");
        assert!(!out.contains("ignored_terms"), "{out}");
        assert!(!out.contains("were not used"), "{out}");
        assert!(!out.contains("was not used"), "{out}");
    }
}

#[test]
fn a_query_of_41_terms_notes_1_ignored_term() {
    let r = project();
    let list = words(41);
    for (out, json) in limit_outputs(&r, &list.join(" ")) {
        assert_eq!(shown_terms(&out, json), list[..40], "{out}");
        if json {
            assert!(out.contains("\"ignored_terms\":1,"), "{out}");
        } else {
            assert_eq!(
                out.matches("<!-- 1 more term of the query was not used (limit 40) -->\n")
                    .count(),
                1,
                "{out}"
            );
        }
    }
}

#[test]
fn a_query_of_500_terms_finishes_and_keeps_the_first_40_terms() {
    let r = project();
    let list = words(500);
    for (out, json) in limit_outputs(&r, &list.join(" ")) {
        assert_eq!(shown_terms(&out, json), list[..40], "{out}");
        if json {
            assert!(out.contains("\"ignored_terms\":460,"), "{out}");
        } else {
            assert_eq!(
                out.matches("<!-- 460 more terms of the query were not used (limit 40) -->\n")
                    .count(),
                1,
                "{out}"
            );
        }
    }
}

#[test]
fn the_limit_keeps_the_terms_that_a_section_has_if_they_are_in_the_first_40() {
    let r = project();
    // The word that the valve requirement has is the 40th term. The same word
    // as the 41st term has no effect.
    let mut list = words(39);
    list.push("valve".into());
    let found = |query: &[String]| ids(&search(&r, &query.join(" ")), DOCUMENTS);
    assert_eq!(found(&list), ["requirements/valves#requirements"]);
    list.rotate_right(1);
    list.push("valve".into());
    // `valve` is now the first term, and a repeat later does not change it.
    assert_eq!(found(&list), ["requirements/valves#requirements"]);
    let mut late = words(40);
    late.push("valve".into());
    assert!(found(&late).is_empty(), "{late:?}");
}

/// The most characters that the header of a search can have above the budget:
/// 40 terms of at most 40 characters and `...`, each with 1 space, and 300
/// characters for the rest of the header line and the notes.
const HEADER_BOUND: usize = 40 * (40 + 3 + 1) + 300;

#[test]
fn the_header_of_a_search_echoes_at_most_40_characters_of_each_term() {
    let r = project();
    // 40 distinct words of 35 characters: the header shows them in full.
    let long: Vec<String> = (0..40)
        .map(|i| format!("q{i:02}{}", "z".repeat(32)))
        .collect();
    assert!(long.iter().all(|w| w.chars().count() == 35));
    let out = ok(
        &r,
        &["context", "--query", &long.join(" "), "--budget", "300"],
    );
    let n = out.chars().count();
    assert!(
        n <= 300 + HEADER_BOUND,
        "{n} is above the budget plus the bound {HEADER_BOUND}: {out}"
    );
    assert_eq!(shown_terms(&out, false), long, "{out}");
    // Words of 100 characters: the header cuts each term to 40 characters.
    let huge: Vec<String> = (0..40)
        .map(|i| format!("q{i:02}{}", "z".repeat(98)))
        .collect();
    let out = ok(
        &r,
        &["context", "--query", &huge.join(" "), "--budget", "300"],
    );
    assert!(out.chars().count() <= 300 + HEADER_BOUND, "{out}");
    let cut: Vec<String> = huge.iter().map(|w| format!("{}...", &w[..40])).collect();
    assert_eq!(shown_terms(&out, false), cut, "{out}");
    // The same holds for a request with a target.
    let out = ok(
        &r,
        &["context", "requirements/valves", "--query", &huge.join(" ")],
    );
    assert_eq!(shown_terms(&out, false), cut, "{out}");
}

#[test]
fn one_word_of_100000_characters_gives_a_small_output() {
    let r = project();
    // Linux refuses 1 argument of more than 131,072 bytes, so the word stays under it.
    let word = "a".repeat(100_000);
    let query = format!("{word} valve");
    for args in [
        vec!["context", "--query", &query, "--budget", "500"],
        vec!["context", "--query", &query, "--budget", "500", "--json"],
        vec!["context", "requirements/valves", "--query", &query],
    ] {
        let out = ok(&r, &args);
        assert!(out.len() < 4_000, "{args:?}: {} bytes", out.len());
    }
    // The term is cut to 64 characters for the match, and to 40 in the header.
    let out = ok(&r, &["context", "--query", &word, "--budget", "500"]);
    assert_eq!(
        shown_terms(&out, false),
        [format!("{}...", "a".repeat(40))],
        "{out}"
    );
    let out = ok(&r, &["context", "--query", &word, "--json"]);
    assert_eq!(shown_terms(&out, true), ["a".repeat(64)], "{out}");
}

#[test]
fn a_term_of_64_characters_or_less_is_not_cut() {
    let r = project();
    // 2 words with the same first 64 characters are 1 term.
    let (a, b) = (
        format!("{}x", "k".repeat(64)),
        format!("{}y", "k".repeat(64)),
    );
    let out = ok(&r, &["context", "--query", &format!("{a} {b}"), "--json"]);
    assert_eq!(shown_terms(&out, true), ["k".repeat(64)], "{out}");
    // A normal query is the same with a budget that has room.
    let out = ok(&r, &["context", "--query", QUERY_30, "--budget", "8000"]);
    assert_eq!(
        shown_terms(&out, false),
        QUERY_30.split(' ').collect::<Vec<_>>(),
        "{out}"
    );
}

// A query with no term: the note says that nothing was ranked.

/// The text of the note and of the `--json` key `note`.
const NO_TERMS: &str = "the query has no terms, so nothing was ranked";

/// The queries that have no term after the tokenizer: empty, only spaces, only
/// function words, and only words of 1 letter.
const NO_TERM_QUERIES: [&str; 4] = ["", "   ", "the a of", "a i"];

#[test]
fn a_search_with_no_term_notes_that_nothing_was_ranked() {
    let r = project();
    for query in NO_TERM_QUERIES {
        let out = search(&r, query);
        assert_eq!(
            out.matches(&format!("<!-- {NO_TERMS} -->\n")).count(),
            1,
            "[{query}] {out}"
        );
        // The note is a comment line, as the other notes. The first list is still
        // there, with its own note.
        assert!(
            out.contains("<!-- no document matches the query -->"),
            "{out}"
        );
        assert_eq!(ids(&out, ALWAYS), ["terms", "rules/naming"], "{out}");
        let json = ok(&r, &["context", "--query", query, "--json"]);
        assert!(json.contains(&format!("\"note\":\"{NO_TERMS}\"")), "{json}");
        assert!(json.contains("\"query\":[],\"note\":"), "{json}");
        // The budget counts the note: `used` is the characters of the body.
        let body = out.split_once('\n').unwrap().1;
        assert!(
            out.contains(&format!("{} of 8000", body.chars().count())),
            "{out}"
        );
    }
}

#[test]
fn a_query_with_a_term_has_no_note_that_nothing_was_ranked() {
    let r = project();
    for query in ["valve", "the valve", "zebra"] {
        assert!(!search(&r, query).contains("no terms"));
        let json = ok(&r, &["context", "--query", query, "--json"]);
        assert!(!json.contains("\"note\""), "{json}");
    }
    // A search with no `--query` is a mistake, and a target with no `--query`
    // has no note.
    let out = ok(&r, &["context", "requirements/valves"]);
    assert!(!out.contains("no terms"), "{out}");
}

#[test]
fn a_target_with_a_query_of_no_term_gives_the_output_of_no_query() {
    // A request with a document target takes a query with no term as no query,
    // so it has no note. The digests of `tests/context_layers.rs` pin this
    // output too. A request with `--path` has no note either.
    let r = project();
    let args = ["context", "requirements/valves"];
    let plain = ok(&r, &args);
    let plain_json = ok(&r, &[args.as_slice(), &["--json"]].concat());
    for query in NO_TERM_QUERIES {
        let text = ok(&r, &[args.as_slice(), &["--query", query]].concat());
        assert_eq!(text, plain, "[{query}]");
        let json = ok(
            &r,
            &[args.as_slice(), &["--query", query, "--json"]].concat(),
        );
        assert_eq!(json, plain_json, "[{query}]");
        let path = ok(
            &r,
            &["context", "--path", "src/pumps/a.py", "--query", query],
        );
        assert!(!path.contains("no terms"), "[{query}] {path}");
    }
}

// --- an exact key or id finds its document first (change exact-query-key) ----

/// 14 documents that talk about a public release, and one requirement with
/// the key `no-public-release`. A document with the id `procedures/zz-9` has
/// no word of its id.
fn embargo_repo() -> Repo {
    let r = repo();
    for i in 1..=14 {
        r.write(
            &format!("docs/requirements/notes-{i:02}.md"),
            &doc(
                "status: active\n",
                &format!("Release notes {i}"),
                &[(
                    "Requirements",
                    &format!(
                        "- **notes-{i}**: The team SHALL write the notes of each public release, and a public release SHALL list its changes."
                    ),
                )],
            ),
        );
    }
    r.write(
        "docs/requirements/embargo.md",
        &doc(
            "status: active\n",
            "Embargo",
            &[(
                "Requirements",
                "- **no-public-release**: The build SHALL NOT leave the lab before the owner signs.",
            )],
        ),
    );
    r.write(
        "docs/procedures/zz-9.md",
        &doc(
            "status: active\n",
            "Closing",
            &[("Steps", "Shut the door.")],
        ),
    );
    r
}

#[test]
fn the_key_of_a_requirement_finds_its_document_first() {
    let r = embargo_repo();
    let out = search(&r, "no-public-release");
    let docs = ids(&out, DOCUMENTS);
    assert_eq!(docs[0], "requirements/embargo#requirements", "{out}");
    // The words rank the other documents as before.
    assert!(docs[1].starts_with("requirements/notes-"), "{out}");
    assert!(!out.contains("the query has no terms"), "{out}");
    // The line of the first line shows the words only.
    assert!(out.contains("(query: public release)"), "{out}");
}

#[test]
fn a_piece_with_punctuation_or_in_a_sentence_is_exact() {
    let r = embargo_repo();
    for q in [
        "\"no-public-release\",",
        "(no-public-release).",
        "what says `no-public-release`?",
    ] {
        let out = search(&r, q);
        assert_eq!(
            ids(&out, DOCUMENTS)[0],
            "requirements/embargo#requirements",
            "{q}: {out}"
        );
    }
}

#[test]
fn a_part_of_a_key_or_another_case_is_not_exact() {
    let r = embargo_repo();
    for q in ["No-Public-Release", "no-public", "public-release"] {
        let out = search(&r, q);
        assert_ne!(
            ids(&out, DOCUMENTS)[0],
            "requirements/embargo#requirements",
            "{q}: {out}"
        );
    }
}

#[test]
fn the_id_of_a_document_finds_it_first_also_with_no_matching_word() {
    let r = embargo_repo();
    let out = search(&r, "procedures/zz-9");
    assert_eq!(ids(&out, DOCUMENTS)[0], "procedures/zz-9", "{out}");
    assert!(!out.contains("no document matches the query"), "{out}");
    // A query with no exact piece and no matching word keeps its note.
    let none = search(&r, "procedures/zz");
    assert!(none.contains("no document matches the query"), "{none}");
}

#[test]
fn a_key_of_stop_words_has_no_note_of_no_terms() {
    let r = repo();
    r.write(
        "docs/requirements/use.md",
        &doc(
            "status: active\n",
            "Use",
            &[(
                "Requirements",
                "- **no-use**: The system SHALL NOT be used.",
            )],
        ),
    );
    let out = search(&r, "no-use");
    assert_eq!(
        ids(&out, DOCUMENTS),
        ["requirements/use#requirements"],
        "{out}"
    );
    assert!(!out.contains("the query has no terms"), "{out}");
}

#[test]
fn exact_pieces_add_at_most_5_documents_that_no_word_matches_to_a_list() {
    let r = repo();
    for i in 1..=12 {
        r.write(
            &format!("docs/procedures/qq-{i:02}.md"),
            &doc(
                "status: active\n",
                "Closing",
                &[("Steps", "Shut the door.")],
            ),
        );
    }
    let q = (1..=12)
        .map(|i| format!("procedures/qq-{i:02}"))
        .collect::<Vec<_>>()
        .join(" ");
    let out = search(&r, &q);
    let docs = ids(&out, DOCUMENTS);
    // The words match no document, so the exact documents are all additions,
    // and the id breaks the tie.
    assert_eq!(docs.len(), 5, "{out}");
    assert_eq!(docs[0], "procedures/qq-01", "{out}");
    assert_eq!(docs[4], "procedures/qq-05", "{out}");
}

#[test]
fn the_json_search_lists_the_exact_document_first() {
    let r = embargo_repo();
    let out = ok(&r, &["context", "--query", "no-public-release", "--json"]);
    let at = out.find("\"documents\":[").expect("documents");
    assert!(
        out[at..].starts_with("\"documents\":[{\"id\":\"requirements/embargo\""),
        "{out}"
    );
}

#[test]
fn an_exact_key_does_not_change_the_rank_of_a_request_with_a_target() {
    let r = repo();
    let filler = "word ".repeat(100);
    r.write(
        "docs/requirements/gate.md",
        &doc(
            "status: active\n",
            "Gate",
            &[
                (
                    "Notes",
                    &format!("- **notes-key**: The gate SHALL log each public release, each public release, each public release. NOTESMARK {filler}"),
                ),
                (
                    "Embargo",
                    &format!("- **no-public-release**: The gate SHALL hold a public release. EMBARGOMARK {filler}"),
                ),
            ],
        ),
    );
    // A budget for one section in full: the best section of the rank is in full.
    let out = ok(
        &r,
        &[
            "context",
            "requirements/gate",
            "--query",
            "no-public-release",
            "--budget",
            "1000",
        ],
    );
    // The words rank the sections of a request with a target, as in 0.10.0.
    assert!(out.contains("NOTESMARK"), "{out}");
    assert!(!out.contains("EMBARGOMARK"), "{out}");
}

#[test]
fn an_exact_id_does_not_change_the_rank_of_the_words_in_a_request_with_a_target() {
    let r = repo();
    let filler = "word ".repeat(100);
    r.write(
        "docs/requirements/gate.md",
        &doc(
            "status: active\n",
            "Gate",
            &[
                ("Alpha", &format!("The gate opens. ALPHAMARK {filler}")),
                ("Beta", &format!("The gate closes. BETAMARK {filler}")),
                (
                    "Gamma retries",
                    &format!("The gate retries each failure. GAMMAMARK {filler}"),
                ),
            ],
        ),
    );
    for q in ["retries", "requirements/gate retries"] {
        let out = ok(
            &r,
            &[
                "context",
                "requirements/gate",
                "--query",
                q,
                "--budget",
                "1200",
            ],
        );
        assert!(out.contains("GAMMAMARK"), "{q}: {out}");
        assert!(!out.contains("ALPHAMARK"), "{q}: {out}");
    }
}

#[test]
fn a_key_in_the_title_section_boosts_that_section_only() {
    let r = repo();
    let filler = "word ".repeat(100);
    r.write(
        "docs/requirements/gate.md",
        &format!(
            "---\nstatus: active\n---\n# Gate\n\n- **title-key**: The gate SHALL hold.\n\n## Alpha\n\nALPHAMARK {filler}\n\n## Gamma retries\n\nGAMMAMARK {filler}\n"
        ),
    );
    let out = ok(
        &r,
        &[
            "context",
            "requirements/gate",
            "--query",
            "title-key retries",
            "--budget",
            "1200",
        ],
    );
    assert!(out.contains("GAMMAMARK"), "{out}");
    assert!(!out.contains("ALPHAMARK"), "{out}");
}

#[test]
fn two_keys_of_one_document_both_count_and_the_item_names_the_key_section() {
    let r = repo();
    r.write(
        "docs/requirements/gate.md",
        &doc(
            "status: active\n",
            "Gate",
            &[
                ("Alpha", "- **aa-one**: The gate SHALL open."),
                ("Beta", "- **bb-two**: The gate SHALL close."),
            ],
        ),
    );
    let out = search(&r, "requirements/gate bb-two");
    assert_eq!(ids(&out, DOCUMENTS), ["requirements/gate#beta"], "{out}");
}

#[test]
fn an_exact_document_takes_a_place_of_the_floor_and_lets_no_weak_rule_in() {
    let r = repo();
    for i in 1..=18 {
        r.write(
            &format!("docs/requirements/n-{i:02}.md"),
            &doc(
                "status: active\n",
                &format!("Pump {i}"),
                &[(
                    "Requirements",
                    "- **pump-launch**: The pump SHALL start the pump.",
                )],
            ),
        );
    }
    let filler = "word ".repeat(1000);
    r.write(
        "docs/rules/weak.md",
        &doc(
            "status: active\n",
            "Weak",
            &[("Long", &format!("The pump is here once. {filler}"))],
        ),
    );
    let plain = search(&r, "start the pump");
    let exact = search(&r, "requirements/n-12 start the pump");
    assert!(!plain.contains("The pump is here once."), "{plain}");
    assert!(!exact.contains("The pump is here once."), "{exact}");
    assert_eq!(
        ids(&exact, DOCUMENTS)[0],
        "requirements/n-12#requirements",
        "{exact}"
    );
}

#[test]
fn an_exact_document_of_the_first_list_is_found_and_has_no_note_of_no_match() {
    let r = repo();
    r.write(
        "docs/rules/zz-9.md",
        &doc(
            "status: active\n",
            "Closing",
            &[("Steps", "Shut the door.")],
        ),
    );
    let out = search(&r, "rules/zz-9");
    assert!(
        ids(&out, ALWAYS).contains(&"rules/zz-9".to_string()),
        "{out}"
    );
    assert!(!out.contains("no document matches the query"), "{out}");
}

#[test]
fn exact_documents_go_over_the_limit_of_a_list_by_at_most_5() {
    let r = repo();
    for i in 1..=5 {
        r.write(
            &format!("docs/requirements/old-{i}.md"),
            &doc(
                "status: retired\n",
                &format!("Old {i}"),
                &[("Requirements", "- **old-key**: The gate SHALL hold.")],
            ),
        );
    }
    let out = search(&r, "old-key");
    // The words list 3 of them. The others are additions.
    assert_eq!(ids(&out, INACTIVE).len(), 5, "{out}");
}

#[test]
fn an_exact_key_in_a_rule_of_the_first_list_serves_its_section_first() {
    let r = repo();
    for i in 1..=14 {
        r.write(
            &format!("docs/requirements/notes-{i:02}.md"),
            &doc(
                "status: active\n",
                &format!("Notes {i}"),
                &[("Notes", "Public release notes of the product.")],
            ),
        );
    }
    r.write(
        "docs/rules/zz.md",
        &doc(
            "status: active\n",
            "Embargo",
            &[(
                "Requirements",
                "- **no-public-release**: The team SHALL NOT make a public release before the date.",
            )],
        ),
    );
    let out = search(&r, "no-public-release");
    assert_eq!(ids(&out, ALWAYS)[0], "rules/zz#requirements", "{out}");
    assert!(!out.contains("the query has no terms"), "{out}");
    // A first list over its share has the section of the key as a match.
    let filler = "word ".repeat(1500);
    r.write(
        "docs/rules/yy.md",
        &doc("status: active\n", "Long", &[("Long", &filler)]),
    );
    let out = search(&r, "no-public-release");
    assert_eq!(ids(&out, ALWAYS)[0], "rules/zz#requirements", "{out}");
    assert!(out.contains("SHALL NOT make a public release"), "{out}");
}

#[test]
fn a_piece_that_is_an_id_and_a_key_of_one_document_gives_both() {
    let r = repo();
    r.write(
        "docs/pump-seal.md",
        &doc(
            "type: requirements\nstatus: active\n",
            "Pump seal",
            &[
                (
                    "Notes",
                    "The pump seal and the pump seal ring: pump seal, pump seal.",
                ),
                ("Ring", "- **pump-seal**: The ring SHALL hold."),
            ],
        ),
    );
    let out = search(&r, "pump-seal");
    assert_eq!(ids(&out, DOCUMENTS), ["pump-seal#ring"], "{out}");
}

#[test]
fn a_key_that_7_documents_give_keeps_the_target_in_full_in_a_request_with_a_target() {
    let r = repo();
    r.write("src/client.rs", "fn call() {}\n");
    for i in 1..=7 {
        let text = format!(
            "- **call-timeout**: The `src/client.rs` caller SHALL time out. MARK{i} {}",
            "word ".repeat(600)
        );
        r.write(
            &format!("docs/requirements/d{i}.md"),
            &doc(
                "status: active\n",
                &format!("Caller {i}"),
                &[("Requirements", &text)],
            ),
        );
    }
    let out = ok(
        &r,
        &[
            "context",
            "requirements/d7",
            "--path",
            "src/client.rs",
            "--query",
            "call-timeout",
        ],
    );
    assert!(
        out.contains("<!-- requirements/d7#requirements h:"),
        "{out}"
    );
    assert!(out.contains("MARK7"), "{out}");
}

#[test]
fn exact_documents_of_one_list_are_ranked_by_the_words() {
    let r = repo();
    for year in 2021..=2024 {
        let extra = if year == 2024 { " voucher voucher" } else { "" };
        r.write(
            &format!("docs/requirements/pay-{year}.md"),
            &doc(
                "status: retired\n",
                &format!("Pay {year}"),
                &[(
                    "Requirements",
                    &format!("- **refund-window**: The shop SHALL refund in 30 days.{extra}"),
                )],
            ),
        );
    }
    let out = search(&r, "voucher refund-window");
    let inactive = ids(&out, INACTIVE);
    // The list of 0.10.0 has 3 documents. The 4th is an addition, and the best
    // document by the words is first.
    assert_eq!(inactive.len(), 4, "{out}");
    assert_eq!(inactive[0], "requirements/pay-2024#requirements", "{out}");
}

#[test]
fn many_documents_that_share_a_key_do_not_take_the_text_of_a_matching_rule() {
    let r = repo();
    for i in 1..=12 {
        r.write(
            &format!("docs/requirements/c-{i:02}.md"),
            &doc(
                "status: active\n",
                &format!("Caller {i}"),
                &[(
                    "Requirements",
                    "- **call-timeout**: The caller SHALL time out.",
                )],
            ),
        );
    }
    let filler = "word ".repeat(1500);
    r.write(
        "docs/rules/limits.md",
        &doc(
            "status: active\n",
            "Limits",
            &[
                (
                    "Call limit",
                    "The call timeout limit is 30 seconds for each call.",
                ),
                ("Long", &filler),
            ],
        ),
    );
    let plain = search(&r, "what is the call timeout limit");
    let exact = search(&r, "what is the call-timeout limit");
    // The rule is over its share, and its section that matches is the text of
    // the part below the lists, with and without the exact key.
    assert!(
        plain.contains("The call timeout limit is 30 seconds"),
        "{plain}"
    );
    assert!(
        exact.contains("The call timeout limit is 30 seconds"),
        "{exact}"
    );
}

#[test]
fn rules_that_share_a_key_keep_the_order_of_the_words_in_the_sections_that_match() {
    let r = repo();
    let filler = "word ".repeat(300);
    for i in 1..=6 {
        let extra = if i == 6 { " voucher voucher" } else { "" };
        r.write(
            &format!("docs/rules/r{i}.md"),
            &doc(
                "status: active\n",
                &format!("Rule {i}"),
                &[(
                    "Refund",
                    &format!(
                        "- **refund-window**: The shop SHALL refund in {i} days.{extra} {filler}"
                    ),
                )],
            ),
        );
    }
    let out = search(&r, "refund-window voucher");
    let best = out.find("rules/r6#refund h:").expect("section of r6");
    let other = out.find("rules/r1#refund h:").expect("section of r1");
    assert!(best < other, "{out}");
}

#[test]
fn the_section_of_an_exact_key_does_not_replace_the_best_section_of_a_rule() {
    let r = repo();
    let filler = "word ".repeat(1700);
    r.write(
        "docs/rules/refunds.md",
        &doc(
            "status: active\n",
            "Refunds",
            &[
                (
                    "Voucher",
                    "- **v-1**: The voucher limit SHALL be 30 euro. VOUCHERMARK",
                ),
                (
                    "Window",
                    &format!("- **refund-window**: The shop SHALL refund. {filler}"),
                ),
            ],
        ),
    );
    let plain = search(&r, "refund voucher limit");
    let exact = search(&r, "refund-window voucher limit");
    assert!(plain.contains("VOUCHERMARK"), "{plain}");
    assert!(exact.contains("VOUCHERMARK"), "{exact}");
}

#[test]
fn a_key_that_15_documents_share_lists_each_of_them() {
    let r = repo();
    for i in 1..=15 {
        r.write(
            &format!("docs/requirements/c-{i:02}.md"),
            &doc(
                "status: active\n",
                &format!("Caller {i}"),
                &[(
                    "Requirements",
                    "- **call-timeout**: The caller SHALL time out.",
                )],
            ),
        );
    }
    let out = search(&r, "call-timeout");
    assert_eq!(ids(&out, DOCUMENTS).len(), 15, "{out}");
}

#[test]
fn an_exact_document_does_not_remove_a_document_that_the_words_list() {
    let r = repo();
    for i in 1..=9 {
        r.write(
            &format!("docs/requirements/s-{i}.md"),
            &doc(
                "status: active\n",
                "Seal pressure",
                &[(
                    "Requirements",
                    "- **s-key**: The seal pressure SHALL hold the seal pressure.",
                )],
            ),
        );
    }
    for i in 1..=5 {
        r.write(
            &format!("docs/requirements/w-{i}.md"),
            &doc(
                "status: active\n",
                &format!("Lid {i}"),
                &[(
                    "Requirements",
                    "- **w-key**: The seal SHALL hold for a day and the lid SHALL close.",
                )],
            ),
        );
    }
    r.write(
        "docs/procedures/zz-9.md",
        &doc(
            "status: active\n",
            "Closing",
            &[("Steps", "Shut the door.")],
        ),
    );
    let plain = ids(&search(&r, "seal pressure"), DOCUMENTS);
    let out = search(&r, "procedures/zz-9 seal pressure");
    let exact = ids(&out, DOCUMENTS);
    assert_eq!(exact.len(), plain.len() + 1, "{out}");
    assert_eq!(exact[0], "procedures/zz-9", "{out}");
}

#[test]
fn exact_documents_of_the_first_list_are_in_the_order_of_the_words() {
    let r = repo();
    r.write(
        "docs/rules/a.md",
        &doc(
            "status: active\n",
            "Rule a",
            &[("S", "- **aa-key**: It SHALL hold. voucher voucher")],
        ),
    );
    r.write(
        "docs/rules/b.md",
        &doc(
            "status: active\n",
            "Rule b",
            &[("S", "- **bb-key**: It SHALL hold.")],
        ),
    );
    let out = search(&r, "bb-key aa-key voucher");
    let first = ids(&out, ALWAYS);
    assert_eq!(first[0], "rules/a#s", "{out}");
    assert_eq!(first[1], "rules/b#s", "{out}");
}

#[test]
fn a_section_of_an_exact_key_does_not_take_the_room_of_the_lines_of_headings() {
    let r = repo();
    for i in 0..20 {
        let sections: Vec<(String, String)> = [
            "Errors",
            "Naming of files",
            "Tests first",
            "Review steps",
            "Exceptions",
            "Examples",
        ]
        .iter()
        .map(|h| (format!("{h} {i}"), "A short text. ".repeat(8)))
        .collect();
        let refs: Vec<(&str, &str)> = sections
            .iter()
            .map(|(h, b)| (h.as_str(), b.as_str()))
            .collect();
        r.write(
            &format!("docs/rules/r{i}.md"),
            &doc("status: active\n", &format!("Rule {i}"), &refs),
        );
    }
    r.write(
        "docs/rules/release.md",
        &doc(
            "status: active\n",
            "Shipping",
            &[
                ("Public release", "A public release needs a public note."),
                (
                    "Ship list",
                    &format!(
                        "- **no-public-release**: The team SHALL ask.\n\n{}",
                        "Each step has an owner and a date. ".repeat(130)
                    ),
                ),
            ],
        ),
    );
    let plain = search(&r, "public release");
    let exact = search(&r, "no-public-release");
    let lines = |o: &str| o.lines().filter(|l| l.starts_with("  sections: ")).count();
    assert_eq!(lines(&plain), 21, "{plain}");
    assert_eq!(lines(&exact), 21, "{exact}");
    assert!(!exact.contains("did not fit"), "{exact}");
}
