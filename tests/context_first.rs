//! `spec-dna context --path`: the section that the request selects in a short
//! entry comes before the other text of the first tier (rules of the change
//! `target-section-first`; ADR 0055, amendment of 2026-12-26).
//!
//! The fixtures are synthetic: top files with `applies-to: ["**"]`, and one
//! section that cites `src/pump.py`. A top file of about 5,000 characters is
//! over the share of the first tier at the default budget of 8000, so it is a
//! short entry.

mod common;

use common::Repo;

const ROOTS: &str = "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";
const TOP_FRONT: &str = "---\napplies-to: [\"**\"]\n---\n";
const CITING: &str = "The code in `src/pump.py` keeps the housing closed.";

/// About `n` characters of words.
fn filler(n: usize) -> String {
    "word ".repeat(n / 5).trim_end().to_string()
}

fn section(level: usize, heading: &str, text: &str) -> String {
    format!("\n{} {heading}\n\n{text}\n", "#".repeat(level))
}

/// A top file of about `5,000 + n` characters. Its section `Housing` cites
/// `src/pump.py` and has `n` characters of words.
fn housing_file(title: &str, n: usize) -> String {
    format!(
        "{TOP_FRONT}# {title}\n\nThe words.\n{}{}{}",
        section(2, "Alpha", &filler(2500)),
        section(2, "Beta", &filler(2500)),
        section(2, "Housing", &format!("{CITING} {}", filler(n))),
    )
}

/// A small top file that fits in the share by itself.
fn small_file(title: &str, n: usize) -> String {
    format!(
        "{TOP_FRONT}# {title}\n\nThe {title} words.\n{}",
        section(2, "Words", &filler(n))
    )
}

/// 1 top file, with a section `Housing` of about `n` characters.
fn one(n: usize) -> Repo {
    let r = Repo::with_config(ROOTS);
    r.write("src/pump.py", "def pump():\n    pass\n");
    r.write("docs/terms.md", &housing_file("Terms", n));
    r.commit("x");
    r
}

/// 3 top files: the first has the section `Housing`, the 2 others are small
/// and fit in the share when the first is a short entry.
fn three(n: usize) -> Repo {
    let r = Repo::with_config(ROOTS);
    r.write("src/pump.py", "def pump():\n    pass\n");
    r.write("docs/terms.md", &housing_file("Terms", n));
    r.write("docs/product.md", &small_file("Product", 1100));
    r.write("docs/system.md", &small_file("System", 1100));
    r.commit("x");
    r
}

fn ctx(r: &Repo, args: &[&str]) -> String {
    let mut all = vec!["context"];
    all.extend_from_slice(args);
    let (code, out, err) = r.run(&all);
    assert_eq!(code, 0, "{all:?}: {out}{err}");
    out
}

/// `true` when the output has the section with its text: a header line.
fn full_in(out: &str, id: &str) -> bool {
    out.lines().any(|l| l.starts_with(&format!("<!-- {id} h:")))
}

/// `true` when the output has only a stub line for the section.
fn stub_in(out: &str, id: &str) -> bool {
    out.lines().any(|l| l.starts_with(&format!("- `{id}` h:")))
}

/// The characters that a text output uses, from its first line.
fn used_of(out: &str) -> usize {
    let first = out.lines().next().unwrap();
    let at = first.find(" of ").expect("a first line with `N of M`");
    first[..at].rsplit(' ').next().unwrap().parse().unwrap()
}

/// The ids of the short entries: ``- `<id>` <type>, <chars> chars: <title>``.
fn short_ids(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| {
            let (id, rest) = l.strip_prefix("- `")?.split_once("` ")?;
            (!id.contains('#') && rest.contains(" chars: ") && !rest.contains(" h:"))
                .then(|| id.to_string())
        })
        .collect()
}

#[test]
fn one_top_file_serves_the_cited_section_in_full_at_the_default_budget() {
    // The section is 7,700 characters: the room that the entry leaves is too
    // small for it, and the room that the share of the entry takes is enough.
    let r = one(7700);
    let out = ctx(&r, &["--path", "src/pump.py"]);
    assert!(full_in(&out, "terms#housing"), "{out}");
    assert!(!stub_in(&out, "terms#housing"), "{out}");
    assert_eq!(out.matches(CITING).count(), 1, "{out}");
    assert!(used_of(&out) <= 8000, "{out}");
    // The id line of the document stays.
    assert_eq!(short_ids(&out), ["terms"], "{out}");
    // A budget of 12000 serves the section in full, as before.
    let wide = ctx(&r, &["--path", "src/pump.py", "--budget", "12000"]);
    assert!(full_in(&wide, "terms#housing"), "{wide}");
}

#[test]
fn three_top_files_serve_the_cited_section_in_full_and_the_others_in_short() {
    let r = three(6000);
    let out = ctx(&r, &["--path", "src/pump.py"]);
    assert!(full_in(&out, "terms#housing"), "{out}");
    assert_eq!(out.matches(CITING).count(), 1, "{out}");
    assert!(used_of(&out) <= 8000, "{out}");
    // Each document of the first tier is in the output: a short entry, or its
    // sections in full.
    let ids = short_ids(&out);
    for id in ["terms", "product", "system"] {
        let in_full = out.lines().any(|l| l.starts_with(&format!("<!-- {id}#")));
        assert!(in_full || ids.contains(&id.to_string()), "{id}: {out}");
    }
    assert!(ids.contains(&"terms".to_string()), "{out}");
}

#[test]
fn a_section_that_does_not_fit_even_alone_stays_a_stub_and_the_entry_keeps_its_text() {
    // 7,800 characters: with no other text of the first tier, the line of the
    // entry and the section are still over the budget.
    let r = one(7800);
    let out = ctx(&r, &["--path", "src/pump.py"]);
    assert!(stub_in(&out, "terms#housing"), "{out}");
    assert!(!full_in(&out, "terms#housing"), "{out}");
    // The title section stays in the entry, as in 0.10.1.
    assert!(out.contains("The words."), "{out}");
    assert!(out.contains("<!-- terms#terms h:"), "{out}");
    assert!(out.contains("sections: Alpha; Beta; Housing"), "{out}");
}

#[test]
fn a_selected_section_that_fits_already_leaves_the_output_as_it_was() {
    let r = three(1500);
    let out = ctx(&r, &["--path", "src/pump.py"]);
    assert!(full_in(&out, "terms#housing"), "{out}");
    // The small top files keep their own text: nothing gave room.
    assert!(out.contains("The Product words."), "{out}");
    assert!(out.contains("The System words."), "{out}");
}

#[test]
fn a_request_with_no_selected_section_keeps_the_text_of_the_first_tier() {
    let r = three(6000);
    let out = ctx(&r, &["--path", "src/other.py"]);
    // No section cites the path: the 2 small top files are in full, and the
    // large one is a short entry.
    assert!(!out.contains(CITING), "{out}");
    assert!(full_in(&out, "product#words"), "{out}");
    assert!(full_in(&out, "system#words"), "{out}");
}

#[test]
fn the_sections_of_the_other_tiers_keep_the_room_that_they_had() {
    let r = three(5000);
    // A requirements document that cites the path: its sections are in the
    // plan of the other tiers.
    r.write(
        "docs/requirements/pump.md",
        &format!(
            "---\nstatus: active\n---\n# Pump\n\n## Requirements\n\n- **close**: The pump SHALL close. See `src/pump.py`.\n\n## Notes\n\n{CITING} {}\n",
            filler(1500)
        ),
    );
    r.commit("y");
    let out = ctx(&r, &["--path", "src/pump.py"]);
    assert!(full_in(&out, "requirements/pump#notes"), "{out}");
    assert!(full_in(&out, "terms#housing"), "{out}");
    assert!(used_of(&out) <= 8000, "{out}");
}

#[test]
fn a_first_tier_that_fits_in_its_share_has_no_short_entry() {
    // At 30000 the first tier fits in its share: no short entry, and the output
    // has the section as any other section.
    let r = three(6000);
    let out = ctx(&r, &["--path", "src/pump.py", "--budget", "30000"]);
    assert!(full_in(&out, "terms#housing"), "{out}");
    assert!(full_in(&out, "product#words"), "{out}");
    assert!(short_ids(&out).is_empty(), "{out}");
}

#[test]
fn the_json_output_counts_the_section_once() {
    let r = three(6000);
    let json = ctx(&r, &["--path", "src/pump.py", "--json"]);
    assert_eq!(json.matches(CITING).count(), 1, "{json}");
    let text = ctx(&r, &["--path", "src/pump.py"]);
    assert!(
        json.contains(&format!("\"used\":{}", used_of(&text))),
        "{json}"
    );
}

/// 3 top files that each have a section that cites `src/pump.py`: `Seal` and
/// `Valve` are small, and `Housing` is not. 0.10.1 serves the 2 small ones in
/// full, with the top files that hold them.
fn two_small_and_one_large() -> Repo {
    let r = Repo::with_config(ROOTS);
    r.write("src/pump.py", "def pump():\n    pass\n");
    let top = |title: &str, name: &str, n: usize, pre: &str| {
        format!(
            "{TOP_FRONT}# {title}\n\nW.\n{pre}{}",
            section(2, name, &format!("{CITING} {}", filler(n)))
        )
    };
    r.write(
        "docs/product.md",
        &top(
            "Product",
            "Housing",
            6400,
            &section(2, "Alpha", &filler(2500)),
        ),
    );
    r.write("docs/system.md", &top("System", "Seal", 1300, ""));
    r.write("docs/terms.md", &top("Terms", "Valve", 1300, ""));
    r.commit("x");
    r
}

#[test]
fn a_cited_section_that_a_whole_document_serves_stays_in_full() {
    // Housing needs more room than 0.10.1 leaves it. A second run would give it
    // the room of 2 cited sections that 0.10.1 serves in full, so the output is
    // the output of 0.10.1: it loses no cited section.
    let r = two_small_and_one_large();
    let out = ctx(&r, &["--path", "src/pump.py"]);
    assert!(full_in(&out, "system#seal"), "{out}");
    assert!(full_in(&out, "terms#valve"), "{out}");
    assert_eq!(out.matches(CITING).count(), 2, "{out}");
}

#[test]
fn a_short_entry_that_a_convention_names_keeps_its_id_line() {
    // `terms#alpha` is a convention. A second run that gives `terms#housing`
    // its room would leave the entry of `terms` with no line.
    let r = Repo::with_config(&format!(
        "{ROOTS}\n[conventions]\nrequirements = [\"terms#alpha\"]\n"
    ));
    r.write("src/pump.py", "def pump():\n    pass\n");
    r.write(
        "docs/terms.md",
        &format!(
            "{TOP_FRONT}# Terms\n\n{}\n{}{}{}",
            filler(1500),
            section(2, "Alpha", &filler(1500)),
            section(2, "Housing", &format!("{CITING} {}", filler(6140))),
            section(2, "Beta", &filler(2000)),
        ),
    );
    r.write(
        "docs/requirements/q.md",
        "---\ndepends-on: [\"terms#housing\"]\n---\n# Q\n\nThe words.\n",
    );
    r.commit("x");
    let out = ctx(&r, &["requirements/q"]);
    assert_eq!(short_ids(&out), ["terms"], "{out}");
    assert!(out.contains("not the text"), "{out}");
}

#[test]
fn a_match_of_the_query_in_a_short_entry_keeps_its_full_text() {
    // `Alpha` matches the query and is in full in 0.10.1. A second run would
    // give its room to the cited section `Housing`, so the output is the output
    // of 0.10.1.
    let r = Repo::with_config(ROOTS);
    r.write("src/pump.py", "def pump():\n    pass\n");
    r.write(
        "docs/product.md",
        &format!(
            "{TOP_FRONT}# Product\n\nW.\n{}{}",
            section(2, "Alpha", &format!("The zebra rule. {}", filler(1500))),
            section(2, "Housing", &format!("{CITING} {}", filler(6400))),
        ),
    );
    r.commit("x");
    let out = ctx(&r, &["--path", "src/pump.py", "--query", "zebra"]);
    assert!(full_in(&out, "product#alpha"), "{out}");
}

#[test]
fn a_cited_section_past_the_limits_of_the_plan_keeps_its_full_text() {
    // 9 rules cite the path. The plan selects the sections of 8 of them, so the
    // section `Seal` of the 9th is not selected. 0.10.1 serves it in the
    // whole text of its rule, and a second run must not take that away.
    let r = Repo::with_config(ROOTS);
    r.write("src/pump.py", "def pump():\n    pass\n");
    r.write(
        "docs/product.md",
        &format!(
            "{TOP_FRONT}# Product\n\nW.\n{}{}",
            section(2, "Alpha", &filler(2500)),
            section(
                2,
                "Housing",
                &format!("{CITING} {CITING} {CITING} {CITING} {}", filler(4000))
            ),
        ),
    );
    for n in 0..9 {
        r.write(
            &format!("docs/rules/r{n:02}.md"),
            &format!(
                "# Rule {n}\n\nW.\n{}{}",
                section(2, "Bulk", &filler(150)),
                section(2, "Seal", CITING),
            ),
        );
    }
    r.commit("x");
    let out = ctx(&r, &["--path", "src/pump.py"]);
    for n in 0..9 {
        assert!(
            out.contains(&format!("rules/r{n:02}#seal")),
            "rule {n}: {out}"
        );
    }
}
