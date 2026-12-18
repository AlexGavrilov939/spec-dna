//! Integration tests of `spec-dna stats --order` (ADR 0045, "`stats --order`";
//! rules 1 to 3 of the change `existing-projects`). Each test builds a small
//! project with the default layer graph in a temporary repository.

mod common;

use common::Repo;

const MIXED: &str = "profile = \"standard\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";

const LAYERS: &str = "[layers.foundation]\ntypes = [\"product\", \"system\", \"terms\"]\nfiles = [\"product.md\", \"system.md\", \"terms.md\"]\n\n[layers.requirements]\ntypes = [\"requirements\"]\n\n[layers.summaries]\ntypes = [\"summary\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";

/// A budget of 100 soft and 200 hard characters for requirements and
/// decisions.
const SMALL: &str = "[budgets.requirements]\nsoft = 100\nhard = 200\n\n[budgets.decision]\nsoft = 100\nhard = 200\n";

fn filler(n: usize) -> String {
    "word ".repeat(n)
}

fn requirements(status: &str, items: &str) -> String {
    format!("---\nstatus: {status}\n---\n# Pumps\n\n## Requirements\n\n{items}")
}

/// A rule whose text has the word `marker`, which no other document has.
fn rule(front: &str, marker: &str) -> String {
    format!("---\nstatus: active\n{front}---\n# A rule\n\nEach valve has a label {marker}.\n")
}

/// A top file whose text has the word `marker`.
fn top(front: &str, marker: &str) -> String {
    format!("---\nstatus: active\n{front}---\n# A top file\n\nThe product moves water {marker}.\n")
}

fn order(r: &Repo, extra: &[&str]) -> String {
    let mut args = vec!["stats", "--order"];
    args.extend_from_slice(extra);
    let (code, out, err) = r.run(&args);
    assert_eq!(code, 0, "{args:?}: {out}{err}");
    out
}

/// The line of the output that starts with `head`.
fn line<'a>(out: &'a str, head: &str) -> &'a str {
    out.lines()
        .find(|l| l.starts_with(head))
        .unwrap_or_else(|| panic!("no line `{head}` in: {out}"))
}

#[test]
fn an_empty_project_gives_zeros_and_no_share() {
    let r = Repo::with_config(MIXED);
    r.commit("base");
    assert_eq!(
        order(&r, &[]),
        concat!(
            "budget debt: 0 documents, 0 characters over the hard budget\n",
            "no budget: 0 documents\n",
            "always served: 0 documents, 0 characters\n",
            "  each request: 0 characters, in full\n",
            "coverage: n/a (no active requirement)\n",
            "unread requirement lines: 0\n",
        )
    );
    // The share is a number that the test does not write.
    let json = order(&r, &["--json"]);
    let at = json.find("\"share\":").expect("a key share") + "\"share\":".len();
    let share: String = json[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    assert!(share.parse::<usize>().unwrap() > 0, "{json}");
    assert_eq!(
        json,
        format!(
            concat!(
                r#"{{"budget_debt":{{"documents":0,"over":0,"types":[]}},"#,
                r#""no_budget":{{"documents":0,"characters":0,"largest":[]}},"#,
                r#""always_served":{{"documents":0,"characters":0,"#,
                r#""per_request":{{"characters":0,"share":{},"mode":"full"}}}},"#,
                r#""coverage":{{"pinned":0,"requirements":0,"percent":null}},"#,
                r#""unread_requirements":{{"lines":0}}}}"#,
                "\n",
            ),
            share
        )
    );
}

/// The `characters` and the `hard` budget of each document that `check --all`
/// reports over its hard budget (SD702 and SD704).
fn check_debt(r: &Repo) -> Vec<(String, u64, u64)> {
    let (_, out, err) = r.run(&["check", "--all"]);
    let mut found = Vec::new();
    for l in format!("{out}{err}").lines() {
        if !(l.contains(" SD702 ") || l.contains(" SD704 ")) || !l.contains("over the hard") {
            continue;
        }
        let path = l.split(':').next().unwrap().to_string();
        let head = l
            .split(" characters, over the hard budget of ")
            .collect::<Vec<_>>();
        let chars = head[0].rsplit(' ').next().unwrap().parse().unwrap();
        let hard = head[1].split(' ').next().unwrap().parse().unwrap();
        found.push((path, chars, hard));
    }
    found.sort();
    found
}

#[test]
fn budget_debt_is_the_documents_over_the_hard_budget_by_type() {
    let r = Repo::with_config(&format!("{MIXED}\n{SMALL}"));
    let item = format!("- **flow**: The pump SHALL move water. {}\n", filler(60));
    r.write("docs/requirements/pumps.md", &requirements("active", &item));
    r.write(
        "docs/requirements/small.md",
        &requirements("active", "- **a**: The pump SHALL stop.\n"),
    );
    r.write(
        "docs/decisions/0001-pumps.md",
        &format!("---\nstatus: proposed\n---\n# Pumps\n\n## Context\n\n{}\n\n## Decision\n\nUse 2 pumps.\n", filler(80)),
    );
    r.commit("base");
    let found = check_debt(&r);
    assert_eq!(found.len(), 2, "{found:?}");
    let over: u64 = found.iter().map(|(_, c, h)| c - h).sum();

    let out = order(&r, &[]);
    assert_eq!(
        line(&out, "budget debt:"),
        format!("budget debt: 2 documents, {over} characters over the hard budget"),
    );
    let of = |path: &str| {
        let (_, c, h) = found.iter().find(|(p, _, _)| p == path).unwrap();
        (*c, *h, c - h)
    };
    let (dc, dh, dover) = of("docs/decisions/0001-pumps.md");
    let (rc, rh, rover) = of("docs/requirements/pumps.md");
    assert!(
        out.contains(&format!(
            "\n  requirements: 1 document, {rover} characters\n"
        )),
        "{out}"
    );
    assert!(
        out.contains(&format!("\n  decision: 1 document, {dover} characters\n")),
        "{out}"
    );
    assert!(!out.contains("docs/"), "no item without --list: {out}");

    let listed = order(&r, &["--list"]);
    for want in [
        format!(
            "\n    docs/requirements/pumps.md: {rc} characters, {rover} over the hard budget of {rh}\n"
        ),
        format!(
            "\n    docs/decisions/0001-pumps.md: {dc} characters, {dover} over the hard budget of {dh}\n"
        ),
    ] {
        assert!(listed.contains(&want), "no {want:?} in: {listed}");
    }

    let json = order(&r, &["--json"]);
    assert!(
        json.starts_with(&format!(
            "{{\"budget_debt\":{{\"documents\":2,\"over\":{over},\"types\":["
        )),
        "{json}"
    );
    assert!(
        json.contains(&format!(
            "{{\"type\":\"requirements\",\"documents\":1,\"over\":{rover}}}"
        )),
        "{json}"
    );
    let listed = order(&r, &["--list", "--json"]);
    assert!(
        listed.contains(&format!(
            "{{\"path\":\"docs/requirements/pumps.md\",\"type\":\"requirements\",\"characters\":{rc},\"hard\":{rh},\"over\":{rover}}}"
        )),
        "{listed}"
    );
}

#[test]
fn it_reads_the_working_tree_and_writes_nothing() {
    let r = Repo::with_config(&format!("{MIXED}\n{SMALL}"));
    r.commit("base");
    let item = format!("- **flow**: The pump SHALL move water. {}\n", filler(60));
    r.write("docs/requirements/pumps.md", &requirements("active", &item));
    let before = r.git_out(&["status", "--porcelain", "-uall"]);
    let out = order(&r, &[]);
    assert!(
        line(&out, "budget debt:").starts_with("budget debt: 1 document, "),
        "{out}"
    );
    assert_eq!(r.git_out(&["status", "--porcelain", "-uall"]), before);
}

/// The paths that `--list` names under `always served`.
fn served(r: &Repo) -> Vec<String> {
    let out = order(r, &["--list"]);
    out.lines()
        .skip_while(|l| !l.starts_with("always served:"))
        .skip(1)
        .take_while(|l| l.starts_with("  "))
        // The line `each request` is not an item.
        .filter(|l| !l.starts_with("  each request: "))
        .map(|l| l.trim().split(':').next().unwrap().to_string())
        .collect()
}

#[test]
fn always_served_is_what_the_first_tier_of_context_gives_to_each_target() {
    let r = Repo::with_config(MIXED);
    r.write("docs/rules/plain.md", &rule("", "mplain"));
    r.write(
        "docs/rules/star.md",
        &rule("applies-to: [\"**\"]\n", "mstar"),
    );
    r.write(
        "docs/rules/scoped.md",
        &rule("applies-to: [\"src/**\"]\n", "mscoped"),
    );
    r.write(
        "docs/rules/retired.md",
        "---\nstatus: retired\n---\n# Old\n\nAn old text mretired.\n",
    );
    r.write(
        "docs/product.md",
        &top("applies-to: [\"**\"]\n", "mproduct"),
    );
    r.write("docs/system.md", &top("", "msystem"));
    r.write(
        "docs/terms.md",
        &top("applies-to: [\"src/**\"]\n", "mterms"),
    );
    r.write(
        "docs/requirements/pumps.md",
        &requirements("active", "- **a**: The pump SHALL stop.\n"),
    );
    r.write("lib/other.txt", "text\n");
    r.commit("base");

    // The order of the layers: `foundation` and `rules` have the level 0, and
    // `foundation` comes first in the graph.
    assert_eq!(
        served(&r),
        [
            "docs/product.md",
            "docs/rules/plain.md",
            "docs/rules/star.md"
        ]
    );
    let out = order(&r, &[]);
    assert!(
        line(&out, "always served:").starts_with("always served: 3 documents, "),
        "{out}"
    );

    // A code path and a document that no scoped `applies-to` matches.
    for target in ["lib/other.txt", "requirements/pumps"] {
        let (code, ctx, err) = r.run(&["context", target, "--budget", "100000"]);
        assert_eq!(code, 0, "{ctx}{err}");
        for marker in ["mproduct", "mplain", "mstar"] {
            assert!(ctx.contains(marker), "{target}: no {marker}: {ctx}");
        }
        for marker in ["msystem", "mterms", "mscoped", "mretired"] {
            assert!(!ctx.contains(marker), "{target}: {marker}: {ctx}");
        }
    }
}

#[test]
fn the_characters_of_the_served_documents_are_their_body_characters() {
    let r = Repo::with_config(MIXED);
    r.write("docs/rules/plain.md", &rule("", "mfirst"));
    r.commit("base");
    let one = order(&r, &["--list"]);
    let chars: u64 = one
        .lines()
        .find(|l| l.starts_with("  docs/rules/plain.md: "))
        .and_then(|l| l.split(' ').nth(3))
        .unwrap_or_else(|| panic!("{one}"))
        .parse()
        .unwrap();
    assert!(chars > 10, "{one}");
    assert_eq!(
        line(&one, "always served:"),
        format!("always served: 1 document, {chars} characters")
    );
    assert!(order(&r, &["--list", "--json"]).contains(&format!(
        "\"always_served\":{{\"documents\":1,\"characters\":{chars},\"per_request\":{{"
    )),);
    assert!(
        order(&r, &["--list", "--json"]).contains(&format!(
            "\"mode\":\"full\"}},\"items\":[{{\"path\":\"docs/rules/plain.md\",\"characters\":{chars}}}]}}"
        )),
    );
}

#[test]
fn a_document_of_an_on_request_layer_is_not_always_served() {
    let r = Repo::with_config(
        "profile = \"standard\"\n\n[layers.rules]\ntypes = [\"rule\"]\ncontext = \"on-request\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n",
    );
    r.write("docs/rules/plain.md", &rule("", "mfirst"));
    r.commit("base");
    assert_eq!(served(&r), Vec::<String>::new());
}

#[test]
fn coverage_is_the_share_of_active_requirements_that_a_summary_pins() {
    let r = Repo::with_config(&format!("profile = \"standard\"\n\n{LAYERS}"));
    r.write(
        "docs/requirements/valves/closing.md",
        &requirements(
            "active",
            "- **close**: The valve SHALL close.\n- **angle**: The valve SHALL NOT open more.\n",
        ),
    );
    r.write(
        "docs/requirements/zones/zones.md",
        &requirements(
            "active",
            "- **count**: The controller SHALL support 8 zones.\n",
        ),
    );
    r.write(
        "docs/requirements/zones/later.md",
        &requirements("draft", "- **later**: The controller SHALL wait.\n"),
    );
    let (code, out, err) = r.run(&["new", "summary", "valves"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("base");
    let out = order(&r, &["--list"]);
    assert_eq!(
        line(&out, "coverage:"),
        "coverage: 2 of 3 active requirements pinned by a summary (66.7 percent)"
    );
    assert!(
        out.contains("\n  not pinned: requirements/zones/zones#count\n"),
        "{out}"
    );
    assert!(!out.contains("not pinned: requirements/valves"), "{out}");
    let json = order(&r, &["--list", "--json"]);
    assert!(
        json.contains("\"coverage\":{\"pinned\":2,\"requirements\":3,\"percent\":66.7,\"unpinned\":[\"requirements/zones/zones#count\"]}"),
        "{json}"
    );

    // A stale pin still pins: `check` reports the stale text.
    let text = r.read("docs/requirements/valves/closing.md");
    r.write(
        "docs/requirements/valves/closing.md",
        &text.replace("SHALL close.", "SHALL close fast."),
    );
    assert_eq!(
        line(&order(&r, &[]), "coverage:"),
        "coverage: 2 of 3 active requirements pinned by a summary (66.7 percent)"
    );
}

const LEGACY: &str = "profile = \"standard\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\nlegacy-keys = [\"R-{n}\"]\n";

/// The count that the SD806 message of the document `path` gives.
fn sd806_count(r: &Repo, path: &str) -> u64 {
    let (_, out, err) = r.run(&["check", "--all"]);
    let text = format!("{out}{err}");
    let l = text
        .lines()
        .find(|l| l.starts_with(path) && l.contains(" SD806 "))
        .unwrap_or_else(|| panic!("no SD806 for {path}: {text}"));
    l.split(" SD806 ")
        .nth(1)
        .unwrap()
        .split(' ')
        .find_map(|w| w.parse().ok())
        .unwrap()
}

#[test]
fn unread_requirement_lines_are_the_lines_of_the_sd806_warning() {
    let r = Repo::with_config(LEGACY);
    // Some requirements are read, and 2 lines are not.
    r.write(
        "docs/requirements/some.md",
        "---\nstatus: active\n---\n# Some\n\n## Requirements\n\n- **R-1**: The pump SHALL stop.\n- R-2 The pump SHALL start.\n\n| Id | Text |\n| --- | --- |\n| R-3 | The pump SHALL wait. |\n",
    );
    r.commit("base");
    assert_eq!(sd806_count(&r, "docs/requirements/some.md"), 2);
    let out = order(&r, &["--list"]);
    assert_eq!(
        line(&out, "unread requirement lines:"),
        "unread requirement lines: 2"
    );
    assert!(
        out.contains("\n  docs/requirements/some.md:9: R-2\n"),
        "{out}"
    );
    assert!(
        out.contains("\n  docs/requirements/some.md:13: R-3\n"),
        "{out}"
    );
    let json = order(&r, &["--list", "--json"]);
    assert!(
        json.contains("\"unread_requirements\":{\"lines\":2,\"items\":[{\"path\":\"docs/requirements/some.md\",\"line\":9,\"token\":\"R-2\"}"),
        "{json}"
    );
}

#[test]
fn a_document_with_no_read_requirement_counts_each_line_with_a_key() {
    let r = Repo::with_config(LEGACY);
    // 3 tokens on 2 lines: the unit of `stats` is the line.
    r.write(
        "docs/requirements/none.md",
        "---\nstatus: active\n---\n# None\n\n## Requirements\n\nR-1 and R-2 hold.\n\nR-3 holds.\n",
    );
    r.commit("base");
    assert_eq!(sd806_count(&r, "docs/requirements/none.md"), 3);
    assert_eq!(
        line(&order(&r, &[]), "unread requirement lines:"),
        "unread requirement lines: 2"
    );
}

#[test]
fn a_type_change_to_rule_makes_the_prose_keys_of_a_procedure_count() {
    let r = Repo::with_config(LEGACY);
    // A procedure is not read for requirements. Its prose names the keys of
    // other documents. After the change to `rule`, the document has no
    // requirement of its own, so each line with a key counts (SD806).
    r.write(
        "docs/procedures/deploy.md",
        "---\nstatus: active\n---\n# Deploy\n\nStep one follows R-7 of the pump spec.\n\nStep two waits, because R-12 needs a dry valve.\n",
    );
    r.commit("base");
    let (_, out, err) = r.run(&["check", "--all"]);
    assert!(!format!("{out}{err}").contains(" SD806 "), "{out}{err}");
    assert_eq!(
        line(&order(&r, &[]), "unread requirement lines:"),
        "unread requirement lines: 0"
    );
    let (code, out, err) = r.run(&["mv", "docs/procedures/deploy.md", "--type", "rule"]);
    assert_eq!(code, 0, "{out}{err}");
    r.commit("retype");
    assert_eq!(sd806_count(&r, "docs/rules/deploy.md"), 2);
    assert_eq!(
        line(&order(&r, &[]), "unread requirement lines:"),
        "unread requirement lines: 2"
    );
}

#[test]
fn a_usage_error_is_exit_code_2_and_comes_before_the_configuration() {
    let r = Repo::with_config("this is not a configuration = [\n");
    for args in [
        &["stats"][..],
        &["stats", "--order", "--sdlc"],
        &["stats", "--order", "--group", "a"],
        &["stats", "--order", "--since", "HEAD"],
        &["stats", "--order", "--base", "HEAD"],
        &["stats", "--order", "extra"],
        &["stats", "--sdlc", "--list"],
        &["stats", "--list"],
        &["check", "--order"],
        &["log", "--order"],
        &["check", "--list"],
    ] {
        let (code, out, err) = r.run(args);
        assert_eq!(code, 2, "{args:?}: {out}{err}");
        assert_eq!(out, "", "{args:?}");
    }
    let (_, _, err) = r.run(&["stats"]);
    assert!(err.contains("--sdlc") && err.contains("--order"), "{err}");
}

#[test]
fn a_bad_configuration_is_exit_code_3_and_a_git_error_is_exit_code_4() {
    let r = Repo::with_config("this is not a configuration = [\n");
    let (code, _, err) = r.run(&["stats", "--order"]);
    assert_eq!(code, 3, "{err}");

    let r = Repo::with_config(MIXED);
    r.commit("base");
    r.write(".git/index", "not an index");
    let (code, out, err) = r.run(&["stats", "--order"]);
    assert_eq!(code, 4, "{out}{err}");
}

#[test]
fn the_help_lists_the_order_form() {
    let r = Repo::new();
    let (code, out, _) = r.run(&["--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("stats --order [--list] [--json]"), "{out}");
    let (code, out, _) = r.run(&["stats", "--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("stats --order [--list] [--json]"), "{out}");
    assert!(out.contains("unread requirement lines"), "{out}");
}

/// A research document whose body has about `n` words.
fn research(n: usize) -> String {
    format!("# Notes\n\n{}\n", filler(n))
}

/// The paths and the sizes that the `no budget` line names.
fn named(out: &str) -> Vec<(String, u64)> {
    let l = line(out, "no budget:");
    let Some((_, names)) = l.split_once("; largest: ") else {
        return Vec::new();
    };
    names
        .split(", ")
        .map(|n| {
            let (path, chars) = n.trim_end_matches(')').split_once(" (").unwrap();
            (path.to_string(), chars.parse().unwrap())
        })
        .collect()
}

#[test]
fn a_document_of_a_type_with_no_budget_shows_on_its_own_line() {
    // The soft budget of an area is 400 characters here.
    let r = Repo::with_config(&format!(
        "{MIXED}\n[budgets.area]\nsoft = 400\nhard = 800\n"
    ));
    r.write("docs/research/big.md", &research(200));
    r.write("docs/research/small.md", &research(10));
    r.commit("base");
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "no error for a research document: {out}{err}");

    let out = order(&r, &[]);
    assert_eq!(
        line(&out, "budget debt:"),
        "budget debt: 0 documents, 0 characters over the hard budget"
    );
    let names = named(&out);
    assert_eq!(
        names.iter().map(|n| n.0.as_str()).collect::<Vec<_>>(),
        ["docs/research/big.md", "docs/research/small.md"],
        "{out}"
    );
    assert!(names[0].1 >= 1000 && names[1].1 < 100, "{out}");
    assert_eq!(
        line(&out, "no budget:"),
        format!(
            "no budget: 2 documents, {} characters; largest: docs/research/big.md ({}), docs/research/small.md ({})",
            names[0].1 + names[1].1,
            names[0].1,
            names[1].1
        )
    );
    // The line comes right after the debt line, and the short form names no
    // document in a list.
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[1].starts_with("no budget:"), "{out}");
    // 5 lines and the line `each request`, which `always served` has also
    // with no document.
    assert_eq!(lines.len(), 6, "{out}");
}

#[test]
fn the_line_names_the_3_largest_documents_and_counts_all() {
    let r = Repo::with_config(MIXED);
    for (name, n) in [("a", 10), ("b", 30), ("c", 20), ("d", 40)] {
        r.write(&format!("docs/research/{name}.md"), &research(n));
    }
    r.commit("base");
    let out = order(&r, &[]);
    let names = named(&out);
    assert_eq!(
        names.iter().map(|n| n.0.as_str()).collect::<Vec<_>>(),
        [
            "docs/research/d.md",
            "docs/research/b.md",
            "docs/research/c.md"
        ],
        "{out}"
    );
    assert!(
        line(&out, "no budget:").starts_with("no budget: 4 documents, "),
        "{out}"
    );
    assert!(!out.contains("docs/research/a.md"), "{out}");
}

#[test]
fn equal_documents_come_in_the_order_of_their_paths() {
    let r = Repo::with_config(MIXED);
    for name in ["c", "a", "b"] {
        r.write(&format!("docs/research/{name}.md"), &research(10));
    }
    r.commit("base");
    let out = order(&r, &[]);
    let paths: Vec<String> = named(&out).into_iter().map(|n| n.0).collect();
    assert_eq!(
        paths,
        [
            "docs/research/a.md",
            "docs/research/b.md",
            "docs/research/c.md"
        ],
        "{out}"
    );
}

#[test]
fn a_corpus_with_no_such_document_says_so() {
    let r = Repo::with_config(&format!("{MIXED}\n{SMALL}"));
    let item = format!("- **flow**: The pump SHALL move water. {}\n", filler(60));
    r.write("docs/requirements/pumps.md", &requirements("active", &item));
    r.commit("base");
    let out = order(&r, &["--list"]);
    assert_eq!(line(&out, "no budget:"), "no budget: 0 documents");
    let json = order(&r, &["--json"]);
    assert!(
        json.contains("\"no_budget\":{\"documents\":0,\"characters\":0,\"largest\":[]}"),
        "{json}"
    );
}

#[test]
fn a_stub_a_generated_index_and_a_type_with_a_budget_are_not_counted() {
    let r = Repo::with_config(MIXED);
    r.write("docs/research/big.md", &research(100));
    r.write(
        "docs/research/moved.md",
        &format!(
            "---\nmoved-to: research/big\n---\n# Moved\n\n{}\n",
            filler(300)
        ),
    );
    r.commit("base");
    let (code, out, err) = r.run(&["index", "docs/research"]);
    assert_eq!(code, 0, "{out}{err}");
    let index = r.read("docs/research/README.md");
    assert!(index.contains("generated: spec-dna index"), "{index}");
    r.write(
        "docs/rules/plain.md",
        "---\nstatus: active\n---\n# A rule\n\nEach valve has a label.\n",
    );
    let out = order(&r, &[]);
    let names = named(&out);
    assert_eq!(
        names.iter().map(|n| n.0.as_str()).collect::<Vec<_>>(),
        ["docs/research/big.md"],
        "{out}"
    );
    assert!(
        line(&out, "no budget:").starts_with("no budget: 1 document, "),
        "{out}"
    );
}

#[test]
fn a_budget_in_the_configuration_takes_a_type_out_of_the_line() {
    let r = Repo::with_config(&format!(
        "{MIXED}\n[budgets.research]\nsoft = 100\nhard = 200\n"
    ));
    r.write("docs/research/big.md", &research(200));
    r.commit("base");
    let out = order(&r, &[]);
    assert_eq!(line(&out, "no budget:"), "no budget: 0 documents");
    assert!(
        line(&out, "budget debt:").starts_with("budget debt: 1 document, "),
        "{out}"
    );
}

#[test]
fn list_names_each_document_that_has_no_budget_largest_first() {
    let r = Repo::with_config(&format!(
        "{MIXED}\n[budgets.area]\nsoft = 400\nhard = 800\n"
    ));
    r.write("docs/research/big.md", &research(200));
    r.write("docs/research/mid.md", &research(60));
    r.write("docs/research/small.md", &research(10));
    r.commit("base");
    let out = order(&r, &["--list"]);
    let names = named(&out);
    assert_eq!(names.len(), 3, "{out}");
    let listed: Vec<&str> = out
        .lines()
        .skip_while(|l| !l.starts_with("no budget:"))
        .skip(1)
        .take_while(|l| l.starts_with("  "))
        .collect();
    let expected: Vec<String> = names
        .iter()
        .map(|(path, chars)| format!("  {path}: {chars} characters"))
        .collect();
    assert_eq!(listed, expected, "{out}");
    assert!(!out.contains("over the size"), "{out}");

    let json = order(&r, &["--list", "--json"]);
    let items: Vec<String> = names
        .iter()
        .map(|(path, chars)| {
            format!("{{\"path\":\"{path}\",\"type\":\"research\",\"characters\":{chars}}}")
        })
        .collect();
    assert!(
        json.contains(&format!("\"items\":[{}]}}", items.join(","))),
        "{json}"
    );
    assert!(!json.contains("reference"), "{json}");
    // Without --list, no item.
    let out = order(&r, &[]);
    assert_eq!(out.lines().count(), 6, "{out}");
    assert!(!order(&r, &["--json"]).contains("\"items\""));
}

#[test]
fn list_has_one_item_for_each_document_and_largest_keeps_3() {
    let r = Repo::with_config(MIXED);
    for (name, n) in [("a", 10), ("b", 30), ("c", 20), ("d", 40)] {
        r.write(&format!("docs/research/{name}.md"), &research(n));
    }
    r.commit("base");
    let out = order(&r, &["--list"]);
    let listed: Vec<&str> = out
        .lines()
        .skip_while(|l| !l.starts_with("no budget:"))
        .skip(1)
        .take_while(|l| l.starts_with("  "))
        .collect();
    assert_eq!(listed.len(), 4, "{out}");
    assert!(listed[0].starts_with("  docs/research/d.md: "), "{out}");
    assert!(listed[3].starts_with("  docs/research/a.md: "), "{out}");
    let json = order(&r, &["--list", "--json"]);
    let at = json.find("\"no_budget\"").unwrap();
    let end = json.find("\"always_served\"").unwrap();
    let part = &json[at..end];
    assert!(
        part.starts_with("\"no_budget\":{\"documents\":4,"),
        "{json}"
    );
    let (largest, items) = part.split_once("\"items\":").unwrap();
    assert_eq!(largest.matches("\"path\":").count(), 3, "{json}");
    assert_eq!(items.matches("\"path\":").count(), 4, "{json}");
}

#[test]
fn list_names_a_small_document_that_has_no_budget() {
    // The area budget and the hard budgets of the types do not matter.
    let r = Repo::with_config(MIXED);
    r.write("docs/research/big.md", &research(6000));
    r.write("docs/research/mid.md", &research(3000));
    r.commit("base");
    let out = order(&r, &["--list"]);
    assert!(out.contains("\n  docs/research/big.md: "), "{out}");
    assert!(out.contains("\n  docs/research/mid.md: "), "{out}");
}

#[test]
fn the_json_key_comes_after_the_debt_and_the_old_keys_stay() {
    let r = Repo::with_config(MIXED);
    r.write("docs/research/big.md", &research(10));
    r.commit("base");
    let json = order(&r, &["--json"]);
    let at = |k: &str| {
        json.find(&format!("\"{k}\":"))
            .unwrap_or_else(|| panic!("{json}"))
    };
    assert!(
        at("budget_debt") < at("no_budget")
            && at("no_budget") < at("always_served")
            && at("always_served") < at("coverage")
            && at("coverage") < at("unread_requirements"),
        "{json}"
    );
    assert!(
        json.contains("\"no_budget\":{\"documents\":1,\"characters\":"),
        "{json}"
    );
}

#[test]
fn a_large_document_with_no_budget_gives_no_exit_code_and_no_finding() {
    let r = Repo::with_config(MIXED);
    r.write("docs/research/big.md", &research(20000));
    r.commit("base");
    let (code, out, err) = r.run(&["stats", "--order", "--list"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(err.is_empty(), "{err}");
}

#[test]
fn a_large_document_with_no_valid_type_is_on_the_line_too() {
    // A mixed root with no rule for the place of the file: SD303, no type.
    let r = Repo::with_config(MIXED);
    r.write("docs/notes/big.md", &research(2000));
    r.commit("base");
    let (_, out, err) = r.run(&["check", "--all"]);
    assert!(format!("{out}{err}").contains("SD303"), "{out}{err}");
    let out = order(&r, &[]);
    let names = named(&out);
    assert_eq!(names.len(), 1, "{out}");
    assert_eq!(names[0].0, "docs/notes/big.md", "{out}");
    assert!(names[0].1 > 5000, "{out}");
    let json = order(&r, &["--json"]);
    assert!(
        json.contains(
            "\"largest\":[{\"path\":\"docs/notes/big.md\",\"type\":\"none\",\"characters\":"
        ),
        "{json}"
    );
}

// The line `each request` and the key `per_request` (ADR 0045, amendment of
// 2026-12-16). The tests never write the value of the share: they read it from
// the output, and their fixtures are far from it. A fixture that fits is under
// 300 characters. A fixture that does not fit is over 15,000.

/// The first number after `"key":` in a text.
fn number_after(text: &str, key: &str) -> usize {
    let pat = format!("\"{key}\":");
    let at = text
        .find(&pat)
        .unwrap_or_else(|| panic!("no key {key}: {text}"))
        + pat.len();
    text[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

/// A rule of about `n` characters.
fn big_rule(n: usize) -> String {
    format!(
        "---\nstatus: active\n---\n# A big rule\n\n## Part\n\n{}\n",
        "word ".repeat(n / 5)
    )
}

/// 2 rules and a top file of under 100 characters each, and a document that
/// no rule names.
fn fits() -> Repo {
    let r = Repo::with_config(MIXED);
    r.write("docs/rules/plain.md", &rule("", "mplain"));
    r.write(
        "docs/rules/star.md",
        &rule("applies-to: [\"**\"]\n", "mstar"),
    );
    r.write(
        "docs/product.md",
        &top("applies-to: [\"**\"]\n", "mproduct"),
    );
    r.write(
        "docs/requirements/pumps.md",
        &requirements("active", "- **a**: The pump SHALL stop.\n"),
    );
    r.commit("base");
    r
}

/// 3 rules of about 5,000 characters each.
fn long() -> Repo {
    let r = Repo::with_config(MIXED);
    for name in ["a", "b", "c"] {
        r.write(&format!("docs/rules/{name}.md"), &big_rule(5000));
    }
    r.write(
        "docs/requirements/pumps.md",
        &requirements("active", "- **a**: The pump SHALL stop.\n"),
    );
    r.commit("base");
    r
}

#[test]
fn the_line_each_request_and_the_key_per_request() {
    for (r, words, mode) in [
        (fits(), "in full", "full"),
        (long(), "short entries", "short"),
    ] {
        let out = order(&r, &[]);
        let lines: Vec<&str> = out.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.starts_with("always served: "))
            .unwrap();
        // The new line comes right after its line, and the old lines stay.
        let each = lines[at + 1];
        assert!(each.starts_with("  each request: "), "{out}");
        assert!(each.ends_with(&format!(" characters, {words}")), "{out}");
        assert!(lines[at + 2].starts_with("coverage: "), "{out}");
        let chars: usize = each["  each request: ".len()..]
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let (docs, all) = {
            let rest = &lines[at]["always served: ".len()..];
            let docs: usize = rest.split(' ').next().unwrap().parse().unwrap();
            let all: usize = rest
                .split(", ")
                .nth(1)
                .unwrap()
                .split(' ')
                .next()
                .unwrap()
                .parse()
                .unwrap();
            (docs, all)
        };
        // The key is in the object of `always_served`, after `characters`.
        let json = order(&r, &["--json"]);
        let share = number_after(&json[json.find("\"per_request\"").unwrap()..], "share");
        assert!(share > 0, "{json}");
        assert!(
            json.contains(&format!(
                "\"always_served\":{{\"documents\":{docs},\"characters\":{all},\"per_request\":{{\"characters\":{chars},\"share\":{share},\"mode\":\"{mode}\"}}}},\"coverage\":"
            )),
            "{json}"
        );
        // With `--list`, `items` comes after `per_request`.
        let listed = order(&r, &["--list", "--json"]);
        assert!(
            listed.contains(&format!("\"mode\":\"{mode}\"}},\"items\":[{{\"path\":")),
            "{listed}"
        );
        let text = order(&r, &["--list"]);
        let list: Vec<&str> = text.lines().collect();
        let at = list
            .iter()
            .position(|l| l.starts_with("always served: "))
            .unwrap();
        assert!(list[at + 1].starts_with("  each request: "), "{text}");
        assert!(
            list[at + 2..]
                .iter()
                .take_while(|l| l.starts_with("  "))
                .all(|l| l.contains(".md: ")),
            "{text}"
        );
    }
}

/// The characters that a text output of `context` uses, from its first line.
fn used_of_text(out: &str) -> usize {
    let first = out.lines().next().unwrap();
    let at = first.find(" of ").unwrap();
    first[..at].rsplit(' ').next().unwrap().parse().unwrap()
}

#[test]
fn each_request_counts_the_read_lines_of_the_short_entries() {
    // Over the share, each short entry has a read line (ADR 0053), and the line
    // `each request` counts it. Inside the share, there is no short entry and no
    // read line.
    let read_chars = |out: &str| -> (usize, usize) {
        let lines: Vec<&str> = out
            .lines()
            .filter(|l| l.starts_with("  not the text: read it with `spec-dna show "))
            .collect();
        (
            lines.len(),
            lines.iter().map(|l| l.chars().count() + 1).sum(),
        )
    };
    for (with, short) in [(long(), true), (fits(), false)] {
        let json = order(&with, &["--json"]);
        let wanted = number_after(&json[json.find("\"per_request\"").unwrap()..], "characters");
        let (code, out, err) = with.run(&["context", "requirements/pumps"]);
        assert_eq!(code, 0, "{out}{err}");
        let (n, chars) = read_chars(&out);
        if short {
            // The 3 rules of `long`: each read line has 46 characters and the
            // characters of the id.
            assert_eq!(n, 3, "{out}");
            assert!(wanted > chars && chars >= 3 * 46, "{wanted} {chars}");
        } else {
            assert_eq!(n, 0, "{out}");
        }
    }
}

#[test]
fn per_request_equals_what_context_adds() {
    for (with, words) in [(fits(), "in full"), (long(), "short entries")] {
        // The same project with no rule and no top file.
        let without = Repo::with_config(MIXED);
        without.write(
            "docs/requirements/pumps.md",
            &requirements("active", "- **a**: The pump SHALL stop.\n"),
        );
        without.commit("base");
        let out = order(&with, &[]);
        assert!(out.contains(&format!(" characters, {words}\n")), "{out}");
        let json = order(&with, &["--json"]);
        let wanted = number_after(&json[json.find("\"per_request\"").unwrap()..], "characters");
        assert!(wanted > 0, "{json}");
        // Both forms of `context`, at the same `context.budget`.
        for args in [
            &["context", "requirements/pumps"][..],
            &["context", "requirements/pumps", "--json"],
        ] {
            let (code, a, err) = with.run(args);
            assert_eq!(code, 0, "{a}{err}");
            let (code, b, err) = without.run(args);
            assert_eq!(code, 0, "{b}{err}");
            let (used_a, used_b) = if args.contains(&"--json") {
                (number_after(&a, "used"), number_after(&b, "used"))
            } else {
                (used_of_text(&a), used_of_text(&b))
            };
            assert_eq!(used_a - used_b, wanted, "{args:?}\n{a}\n{b}");
        }
    }
}

#[test]
fn the_share_follows_context_budget() {
    // A rule of about 3,000 characters: over the share of a budget of 2,000,
    // and inside the share of a budget of 64,000.
    let mut seen: Vec<(usize, usize, String, usize)> = Vec::new();
    for budget in [2000usize, 4000, 8000, 16000, 64000] {
        let r = Repo::with_config(&format!(
            "profile = \"standard\"\n\n[context]\nbudget = {budget}\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
        ));
        r.write("docs/rules/a.md", &big_rule(3000));
        r.commit("base");
        let json = order(&r, &["--json"]);
        let part = &json[json.find("\"per_request\"").unwrap()..];
        let mode = part[part.find("\"mode\":\"").unwrap() + 8..]
            .split('"')
            .next()
            .unwrap()
            .to_string();
        seen.push((
            budget,
            number_after(part, "share"),
            mode,
            number_after(part, "characters"),
        ));
    }
    // The share is a constant part of the budget: it grows with it, and a
    // budget of 2 times has a share of 2 times (to a rounding of 1).
    for pair in seen.windows(2) {
        assert!(pair[0].1 < pair[1].1, "{seen:?}");
        if pair[1].0 == 2 * pair[0].0 {
            assert!(pair[1].1.abs_diff(2 * pair[0].1) <= 1, "{seen:?}");
        }
    }
    assert!(seen[0].1 > 0 && seen[0].1 <= seen[0].0, "{seen:?}");
    // The form follows the share: short entries, then in full, once.
    assert_eq!(seen[0].2, "short", "{seen:?}");
    assert_eq!(seen[4].2, "full", "{seen:?}");
    let modes: Vec<&str> = seen.iter().map(|s| s.2.as_str()).collect();
    let first_full = modes.iter().position(|m| *m == "full").unwrap();
    assert!(modes[first_full..].iter().all(|m| *m == "full"), "{seen:?}");
    // In full, the line gives the full text: the same at each such budget.
    let full: Vec<usize> = seen.iter().filter(|s| s.2 == "full").map(|s| s.3).collect();
    assert!(full.windows(2).all(|w| w[0] == w[1]), "{seen:?}");
    assert!(full[0] > 3000 && full[0] < 3500, "{seen:?}");
}
