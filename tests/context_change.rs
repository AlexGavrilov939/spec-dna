//! Integration tests of the tier `change` of `context` (ADR 0037). For a
//! request with a code path, no document target and no `--query`, `context`
//! serves the intent, the spec and the plan of each started change that names
//! the path. A plan names a path in `Files` or in the label `Files:` of a task,
//! as SD913 reads them. A valid delta line names the path of the document that
//! its id resolves to. Each other request keeps its output.
//!
//! The guards hold the output of the base as literal text, so a change that
//! moves both sides of a comparison still fails them.

mod common;

use common::*;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const CONFIG: &str = "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";

const VALVES: &str = "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **close**: The controller SHALL close the valve in 5 seconds.\n";

/// The words of a section: `n` characters or a little more, with no heading.
fn fill(tag: &str, n: usize) -> String {
    let mut s = String::new();
    while s.len() < n {
        s.push_str(&format!("The {tag} text states what the edit must do. "));
    }
    s.trim_end().to_string()
}

/// How a started change names paths.
struct Spec<'a> {
    /// The status of the intent.
    status: &'a str,
    /// The items of `Files`, as the lines of the section.
    files: &'a str,
    /// The text of the section `Order`.
    order: &'a str,
    /// The lines of the section `Delta`.
    delta: &'a str,
    /// The size of the text of each section.
    size: usize,
    /// The line `areas:` of the intent, or an empty text.
    areas: &'a str,
}

impl Spec<'_> {
    fn files(files: &str) -> Spec<'_> {
        Spec {
            status: "accepted",
            files,
            order: "- [ ] t1: Do it. Verify: a test.",
            delta: "None.",
            size: 560,
            areas: "",
        }
    }
}

/// Writes the 3 documents of a change: 4 sections in the intent, 6 in the spec
/// and 5 in the plan, 15 in all.
fn change(r: &Repo, slug: &str, s: &Spec) {
    let f = |tag: &str| fill(tag, s.size);
    r.write(
        &format!("docs/intent/{slug}/intent.md"),
        &format!(
            "---\nstatus: {}\n{}---\n# Intent of {slug}\n\n## Intent\n\n{}\n\n## Why now\n\n{}\n\n## Out of scope\n\n{}\n",
            s.status,
            s.areas,
            f("intent"),
            f("reason"),
            f("scope"),
        ),
    );
    r.write(
        &format!("docs/intent/{slug}/spec.md"),
        &format!(
            "---\nstatus: approved\n---\n# Spec of {slug}\n\n## Delta\n\n{}\n\n## Interfaces\n\n{}\n\n## Decisions\n\n{}\n\n## Concerns\n\n{}\n\n## Open questions\n\n{}\n",
            s.delta,
            f("interface"),
            f("decision"),
            f("concern"),
            f("question"),
        ),
    );
    r.write(
        &format!("docs/intent/{slug}/plan.md"),
        &format!(
            "---\nstatus: approved\n---\n# Plan of {slug}\n\n## Files\n\n{}\n\n## Order\n\n{}\n\n## Risks\n\n{}\n\n## Proof\n\n{}\n",
            s.files,
            s.order,
            f("risk"),
            f("proof"),
        ),
    );
}

/// A project with the code file `src/x.rs` and one requirements document. The
/// tree is committed after the change documents are written (`ready`).
fn project() -> Repo {
    let r = Repo::with_config(CONFIG);
    r.write("src/x.rs", "fn x() {}\n");
    r.write("src/other.rs", "fn other() {}\n");
    r.write("docs/requirements/valves.md", VALVES);
    r
}

fn ready(r: &Repo) {
    r.commit("fixture");
}

fn ok(r: &Repo, args: &[&str]) -> String {
    let (code, out, err) = r.run(args);
    assert_eq!(code, 0, "{args:?}: {out}{err}");
    out
}

/// The ids in the headers of the sections that the output serves in full.
fn full_ids(out: &str) -> Vec<String> {
    out.lines()
        .filter(|l| l.starts_with("<!-- ") && l.contains(" h:"))
        .map(|l| l.split(' ').nth(1).unwrap().to_string())
        .collect()
}

/// The ids of the stub lines.
fn stub_ids(out: &str) -> Vec<String> {
    out.lines()
        .filter(|l| l.starts_with("- `") && l.contains(" chars ("))
        .map(|l| l.split('`').nth(1).unwrap().to_string())
        .collect()
}

/// The objects of `units` of a `--json` output, as text.
fn units(json: &str) -> Vec<&str> {
    json.split("{\"id\":\"").skip(1).collect()
}

fn number(json: &str, key: &str) -> u32 {
    json.split(&format!("\"{key}\":"))
        .nth(1)
        .and_then(|s| s.split([',', '}']).next())
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("no number `{key}` in {json}"))
}

const NOTE: &str = "<!-- started change: alpha-change -->";

// A path in `Files` of the plan of a started change.

#[test]
fn a_path_in_files_names_the_change() {
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/x.rs` The code."));
    ready(&r);
    let out = ok(&r, &["context", "--path", "src/x.rs"]);
    assert!(out.contains(NOTE), "{out}");
    // The tier serves the spec, then the plan, then the intent, each in heading
    // order: the delta and the files come first.
    let ids = full_ids(&out);
    assert!(ids[0].starts_with("intent/alpha-change/spec#"), "{out}");
    assert_eq!(ids[1], "intent/alpha-change/spec#delta", "{out}");
    assert!(ids.contains(&"intent/alpha-change/plan#files".to_string()));
    // The order of the whole tier, with the stub lines, is in `--json`.
    let json = ok(&r, &["context", "--path", "src/x.rs", "--json"]);
    let order: Vec<&str> = units(&json)
        .into_iter()
        .map(|u| u.split('"').next().unwrap())
        .collect();
    let first = |id: &str| order.iter().position(|i| i.starts_with(id)).unwrap();
    assert!(first("intent/alpha-change/spec#") < first("intent/alpha-change/plan#"));
    assert!(first("intent/alpha-change/plan#") < first("intent/alpha-change/intent#"));
    assert!(out.contains(" spec/approved change -->"), "{out}");
    // The documents leave the count of the documents that `context` holds back.
    assert!(!out.contains("on-request, not served"), "{out}");
}

#[test]
fn the_note_comes_before_the_line_of_the_omitted_sections() {
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    ready(&r);
    let out = ok(&r, &["context", "--path", "src/x.rs", "--budget", "4000"]);
    let note = out.find(NOTE).expect("the note");
    let omitted = out
        .find("more sections did not fit")
        .expect("omitted sections");
    assert!(note < omitted, "{out}");
}

#[test]
fn the_line_of_no_citation_reads_only_the_sections_outside_the_tier() {
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    ready(&r);
    let out = ok(&r, &["context", "--path", "src/x.rs"]);
    assert!(out.contains(NOTE), "{out}");
    assert!(
        out.contains("<!-- no document cites or applies to src/x.rs;"),
        "{out}"
    );
}

#[test]
fn json_has_the_key_changes_and_the_tier_name() {
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    ready(&r);
    let out = ok(&r, &["context", "--path", "src/x.rs", "--json"]);
    let key = out.find("\"changes\":[\"alpha-change\"]").expect("changes");
    assert!(key < out.find("\"units\":").unwrap(), "{out}");
    // The key comes after `omitted`, and with no `summary_by` it comes right
    // after it.
    assert!(out.find("\"omitted\":").unwrap() < key, "{out}");
    let tiers: Vec<&str> = units(&out)
        .into_iter()
        .filter(|u| u.contains("\"tier\":\"change\""))
        .collect();
    assert!(!tiers.is_empty(), "{out}");
    assert_eq!(tiers.len(), units(&out).len(), "{out}");
    assert!(tiers[0].starts_with("intent/alpha-change/spec#"), "{out}");
}

// A path that a delta line names.

#[test]
fn a_path_that_a_valid_delta_line_names() {
    let r = project();
    let mut s = Spec::files("- none");
    s.delta = "- ADD requirements/valves#open: The controller SHALL open the valve in 5 seconds.";
    change(&r, "alpha-change", &s);
    ready(&r);
    let out = ok(&r, &["context", "--path", "docs/requirements/valves.md"]);
    assert!(out.contains(NOTE), "{out}");
    assert!(
        full_ids(&out).contains(&"intent/alpha-change/spec#delta".to_string()),
        "{out}"
    );
    // Another path is not named.
    let out = ok(&r, &["context", "--path", "src/x.rs"]);
    assert!(!out.contains("started change"), "{out}");
}

#[test]
fn guard_a_delta_line_that_is_not_valid_names_no_path() {
    let r = project();
    let mut s = Spec::files("- none");
    s.delta = "- ADD requirements/valves: no key and no sentence.";
    change(&r, "alpha-change", &s);
    ready(&r);
    let out = ok(&r, &["context", "--path", "docs/requirements/valves.md"]);
    assert!(!out.contains("started change"), "{out}");
}

#[test]
fn guard_a_delta_line_names_the_document_of_its_id_only() {
    let r = project();
    let mut s = Spec::files("- none");
    s.delta = "- ADD requirements/nothing#open: The controller SHALL open the valve.";
    change(&r, "alpha-change", &s);
    ready(&r);
    let out = ok(&r, &["context", "--path", "docs/requirements/valves.md"]);
    assert!(!out.contains("started change"), "{out}");
}

// The match of SD913 for `Files`: a file, a folder, a glob and the label of a
// task.

#[test]
fn a_folder_and_a_glob_in_files_name_each_file_below() {
    let r = project();
    r.write("lib/a/b.rs", "fn b() {}\n");
    r.write("src/deep/c.rs", "fn c() {}\n");
    change(&r, "alpha-change", &Spec::files("- `lib/`"));
    change(&r, "bravo-change", &Spec::files("- `src/**/c.rs`"));
    ready(&r);
    let out = ok(&r, &["context", "--path", "lib/a/b.rs"]);
    assert!(out.contains(NOTE), "{out}");
    let out = ok(&r, &["context", "--path", "src/deep/c.rs"]);
    assert!(
        out.contains("<!-- started change: bravo-change -->"),
        "{out}"
    );
    // A folder with no final `/` does not name the files below it, and the glob
    // does not name another file.
    let out = ok(&r, &["context", "--path", "src/x.rs"]);
    assert!(!out.contains("started change"), "{out}");
}

#[test]
fn the_label_files_of_a_task_names_a_path() {
    let r = project();
    let mut s = Spec::files("- `src/other.rs`");
    s.order = "- [ ] t1: Do it. Files: `lib/y.rs`, src/x.rs. Verify: a test.";
    change(&r, "alpha-change", &s);
    ready(&r);
    for path in ["lib/y.rs", "src/x.rs", "src/other.rs"] {
        let out = ok(&r, &["context", "--path", path]);
        assert!(out.contains(NOTE), "{path}: {out}");
    }
}

#[test]
fn with_several_changes_the_note_names_each_slug_in_order() {
    let r = project();
    change(&r, "bravo-change", &Spec::files("- `src/x.rs`"));
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    change(&r, "carol-change", &Spec::files("- `src/other.rs`"));
    ready(&r);
    let out = ok(&r, &["context", "--path", "src/x.rs"]);
    assert!(
        out.contains("<!-- started change: alpha-change, bravo-change -->"),
        "{out}"
    );
    let json = ok(&r, &["context", "--path", "src/x.rs", "--json"]);
    assert!(
        json.contains("\"changes\":[\"alpha-change\",\"bravo-change\"]"),
        "{json}"
    );
}

#[test]
fn the_group_holds_back_a_change_of_another_area() {
    let r = Repo::with_config(
        "areas = [\"valves\", \"sensors\"]\n\n[groups]\noperations = [\"valves\"]\nreporting = [\"sensors\"]\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n",
    );
    r.write("src/x.rs", "fn x() {}\n");
    let mut s = Spec::files("- `src/x.rs`");
    s.areas = "areas: [sensors]\n";
    change(&r, "alpha-change", &s);
    ready(&r);
    // A request with no group names the change, and so does the group of its
    // area.
    for args in [
        &["context", "--path", "src/x.rs"][..],
        &["context", "--path", "src/x.rs", "--group", "reporting"][..],
    ] {
        let out = ok(&r, args);
        assert!(out.contains(NOTE), "{args:?}: {out}");
    }
    // The group of another area names no change.
    let out = ok(
        &r,
        &["context", "--path", "src/x.rs", "--group", "operations"],
    );
    assert!(!out.contains("started change"), "{out}");
    assert!(!out.contains("(change)"), "{out}");
}

// The sizes.

#[test]
fn the_tier_stays_in_a_half_of_the_budget() {
    for budget in [4000u32, 8000, 20000] {
        for count in [1usize, 3] {
            let r = project();
            for slug in ["alpha-change", "bravo-change", "carol-change"]
                .iter()
                .take(count)
            {
                change(&r, slug, &Spec::files("- `src/x.rs`"));
            }
            ready(&r);
            let b = budget.to_string();
            let json = ok(
                &r,
                &["context", "--path", "src/x.rs", "--budget", &b, "--json"],
            );
            let used = number(&json, "used");
            assert_eq!(number(&json, "budget"), budget);
            // The project has no other section for the path, so the tier uses
            // all the room that the output uses.
            assert!(used > 0, "{count} at {budget}: the tier serves nothing");
            assert!(used <= budget / 2, "{count} at {budget}: used {used}");
            let slugs = json.split("\"changes\":[").nth(1).unwrap();
            let slugs = slugs.split(']').next().unwrap();
            assert_eq!(slugs.matches('"').count() / 2, count, "{json}");
            let text = ok(&r, &["context", "--path", "src/x.rs", "--budget", &b]);
            assert!(text.contains("<!-- started change: "), "{text}");
        }
    }
}

#[test]
fn one_change_at_8000_lists_each_section_and_serves_the_first_in_full() {
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    ready(&r);
    let out = ok(&r, &["context", "--path", "src/x.rs"]);
    let full = full_ids(&out);
    let stubs = stub_ids(&out);
    assert_eq!(full.len() + stubs.len(), 15, "{out}");
    assert!(full.len() >= 5, "{out}");
    assert!(!stubs.is_empty(), "{out}");
    assert!(!out.contains("more sections did not fit"), "{out}");
}

#[test]
fn one_change_at_4000_lists_fewer_sections() {
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    ready(&r);
    let out = ok(&r, &["context", "--path", "src/x.rs", "--budget", "4000"]);
    let (full, stubs) = (full_ids(&out).len(), stub_ids(&out).len());
    assert!(full >= 1, "{out}");
    assert!(full + stubs < 15, "{out}");
    assert!(out.contains("more sections did not fit"), "{out}");
}

#[test]
fn three_changes_at_8000_name_each_change_and_list_the_first_slugs() {
    let r = project();
    for slug in ["alpha-change", "bravo-change", "carol-change"] {
        change(&r, slug, &Spec::files("- `src/x.rs`"));
    }
    ready(&r);
    let out = ok(&r, &["context", "--path", "src/x.rs"]);
    assert!(
        out.contains("<!-- started change: alpha-change, bravo-change, carol-change -->"),
        "{out}"
    );
    let ids: Vec<String> = full_ids(&out).into_iter().chain(stub_ids(&out)).collect();
    assert!(ids.len() < 45, "{out}");
    assert!(ids.iter().any(|i| i.starts_with("intent/alpha-change/")));
    // The slugs come in order: a later change has a section only after the
    // sections of the first one.
    assert!(
        !ids.iter().any(|i| i.starts_with("intent/carol-change/")),
        "{out}"
    );
}

#[test]
fn the_other_sections_get_the_budget_that_the_tier_leaves() {
    let r = project();
    r.write(
        "docs/rules/valves.md",
        &format!(
            "---\ntype: rule\nstatus: active\napplies-to: [\"src/**\"]\n---\n# Valve rules\n\n## Rules\n\n- **close**: The controller SHALL close each valve after 10 minutes.\n\n{}\n",
            fill("rule", 1500)
        ),
    );
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    ready(&r);
    let json = ok(&r, &["context", "--path", "src/x.rs", "--json"]);
    let used = number(&json, "used");
    assert!(used <= 8000, "used {used}");
    let out = ok(&r, &["context", "--path", "src/x.rs"]);
    let ids = full_ids(&out);
    // The rule is in full, and the tier comes after it in the output.
    let rule = ids
        .iter()
        .position(|i| i.starts_with("rules/valves"))
        .expect("the rule");
    let tier = ids
        .iter()
        .position(|i| i.starts_with("intent/"))
        .expect("the tier");
    assert!(rule < tier, "{out}");
    assert!(!out.contains("on-request, not served"), "{out}");
}

#[test]
fn the_output_stays_in_the_budget_when_other_sections_fill_it() {
    // 20 rules of 1,500 characters apply to the path. Alone, they fill each
    // budget of the loop, so the tier must take its room from them.
    for budget in [4000u32, 8000, 20000] {
        for count in [1usize, 3] {
            let r = project();
            for n in 0..20 {
                r.write(
                    &format!("docs/rules/valves-{n:02}.md"),
                    &format!(
                        "---\ntype: rule\nstatus: active\napplies-to: [\"src/**\"]\n---\n# Valve rules {n}\n\n## Rules\n\n- **close**: The controller SHALL close each valve after {n} minutes.\n\n{}\n",
                        fill("rule", 1500)
                    ),
                );
            }
            for slug in ["alpha-change", "bravo-change", "carol-change"]
                .iter()
                .take(count)
            {
                change(&r, slug, &Spec::files("- `src/x.rs`"));
            }
            ready(&r);
            let b = budget.to_string();
            let json = ok(
                &r,
                &["context", "--path", "src/x.rs", "--budget", &b, "--json"],
            );
            let used = number(&json, "used");
            assert!(used <= budget, "{count} at {budget}: used {used}");
            // The 20 rules are over the share: they are short entries.
            assert!(json.contains("\"short\":["), "{count} at {budget}");
            assert!(json.contains("\"tier\":\"change\""), "{count} at {budget}");
            // The tier is last in the output: no other unit comes after it.
            let tiers: Vec<bool> = units(&json)
                .into_iter()
                .map(|u| u.contains("\"tier\":\"change\""))
                .collect();
            let first = tiers.iter().position(|&t| t).unwrap();
            assert!(tiers[first..].iter().all(|&t| t), "{count} at {budget}");
        }
    }
}

// The guards: each request that no started change names keeps the bytes of the
// base.

fn head(extra: &str) -> String {
    format!("<!-- spec-dna context {VERSION}: {extra} -->\n\n")
}

#[test]
fn guard_a_path_that_no_started_change_names() {
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    ready(&r);
    let out = ok(&r, &["context", "--path", "src/other.rs"]);
    let want = format!(
        "{}<!-- no document cites or applies to src/other.rs; to search by words, add --query \"<the task>\" -->\n",
        head(
            "src/other.rs; 0 sections in full, 0 listed; 0 of 8000 characters; about 25 tokens (estimated)"
        )
    );
    assert_eq!(out, want);
    let json = ok(&r, &["context", "--path", "src/other.rs", "--json"]);
    assert!(!json.contains("\"changes\""), "{json}");
}

#[test]
fn guard_a_change_with_a_draft_intent() {
    let r = project();
    let mut s = Spec::files("- `src/x.rs`");
    s.status = "draft";
    change(&r, "alpha-change", &s);
    ready(&r);
    let out = ok(&r, &["context", "--path", "src/x.rs"]);
    let want = format!(
        "{}<!-- no document cites or applies to src/x.rs; to search by words, add --query \"<the task>\" -->\n<!-- on-request, not served: intent 1; name a document as target to serve it -->\n",
        head(
            "src/x.rs; 0 sections in full, 0 listed; 0 of 8000 characters; about 45 tokens (estimated)"
        )
    );
    assert_eq!(out, want);
}

#[test]
fn guard_a_request_with_a_query() {
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    ready(&r);
    let out = ok(&r, &["context", "--path", "src/x.rs", "--query", "alpha"]);
    let want = format!(
        "{}<!-- no document cites or applies to src/x.rs; to search by words, add --query \"<the task>\" -->\n<!-- on-request, not served: intent 1; name a document as target to serve it -->\n",
        head(
            "src/x.rs (query: alpha); 0 sections in full, 0 listed; 0 of 8000 characters; about 45 tokens (estimated)"
        )
    );
    assert_eq!(out, want);
    let json = ok(
        &r,
        &[
            "context", "--path", "src/x.rs", "--query", "alpha", "--json",
        ],
    );
    assert!(!json.contains("\"changes\""), "{json}");
}

#[test]
fn guard_a_request_with_a_document_target() {
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    ready(&r);
    let out = ok(
        &r,
        &["context", "requirements/valves", "--path", "src/x.rs"],
    );
    let want = format!(
        "<!-- spec-dna context {VERSION}: requirements/valves, src/x.rs; 2 sections in full, 0 listed; 259 of 8000 characters; about 86 tokens (estimated) -->\n\n<!-- requirements/valves#requirements h:1baaf4beeec55310 requirements/active entry -->\n## Requirements\n\n- **close**: The controller SHALL close the valve in 5 seconds.\n\n<!-- requirements/valves#valves h:678c75294fdea71f requirements/active entry -->\n# Valves\n\n<!-- on-request, not served: intent 1; name a document as target to serve it -->\n"
    );
    assert_eq!(out, want);
    let json = ok(
        &r,
        &[
            "context",
            "requirements/valves",
            "--path",
            "src/x.rs",
            "--json",
        ],
    );
    assert!(!json.contains("\"changes\""), "{json}");
}

#[test]
fn a_positional_code_file_is_a_code_path() {
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    ready(&r);
    let out = ok(&r, &["context", "src/x.rs"]);
    assert!(out.contains(NOTE), "{out}");
}

#[test]
fn a_positional_new_file_is_a_code_path_as_with_path() {
    // `src/new.rs` and `new.rs` exist nowhere: an agent asks for the context
    // before it adds the file. The output equals the output of `--path`.
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/new.rs`"));
    ready(&r);
    for target in ["src/new.rs", "./src/new.rs", "src/deep/new.rs"] {
        let want = ok(&r, &["context", "--path", target]);
        let out = ok(&r, &["context", target]);
        assert_eq!(out, want, "{target}");
    }
    let out = ok(&r, &["context", "src/new.rs"]);
    assert!(out.contains(NOTE), "{out}");
    // `--json` and a file with an extension and no `/`.
    let want = ok(&r, &["context", "--path", "src/new.rs", "--json"]);
    assert_eq!(ok(&r, &["context", "src/new.rs", "--json"]), want);
    let want = ok(&r, &["context", "--path", "new.rs"]);
    assert_eq!(ok(&r, &["context", "new.rs"]), want);
}

#[test]
fn a_mistyped_document_id_with_a_slash_still_gives_the_error() {
    // The first segment of the target is the first segment of a document id
    // (`requirements`), and the target has no extension: it is a mistake, not a
    // new file. A target of another folder, or with an extension, is a path.
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    ready(&r);
    for target in [
        "requirements/valvez",
        "requirements/valves-nope",
        "requirements/val",
        "./requirements/nope",
    ] {
        let (code, out, err) = r.run(&["context", target]);
        assert_eq!(code, 5, "{target}: {out}{err}");
        assert!(
            err.contains("names no document, section or tracked file"),
            "{target}: {err}"
        );
    }
    for target in [
        "docs/new-file.md",
        "requirements/new-file.md",
        "src/brand/new",
        "no/such-doc",
    ] {
        let want = ok(&r, &["context", "--path", target]);
        assert_eq!(ok(&r, &["context", target]), want, "{target}");
    }
}

#[test]
fn a_mistyped_id_in_another_shape_and_a_path_outside_the_root_give_the_error() {
    // The case of the folder does not count; a `.` segment and an empty segment
    // do not hide the folder; a dot in a name with no letter after it is no
    // extension; an absolute path and a `..` segment leave the repository, as
    // they did in 0.8.1.
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    ready(&r);
    for target in [
        "REQUIREMENTS/valvez",
        "Requirements/nope",
        ".//requirements/nope",
        "requirements/valves-v1.2",
        "/etc/hosts",
        "/new.rs",
        "../x.rs",
        "src/../requirements/nope",
    ] {
        let (code, out, err) = r.run(&["context", target]);
        assert_eq!(code, 5, "{target}: {out}{err}");
        assert!(
            err.contains("names no document, section or tracked file"),
            "{target}: {err}"
        );
    }
    // A `.` segment or an empty segment in a new path is the same path.
    let want = ok(&r, &["context", "--path", "src/new.rs"]);
    for target in [".//src/new.rs", "src//new.rs", "./src/./new.rs"] {
        assert_eq!(ok(&r, &["context", target]), want, "{target}");
    }
}

#[test]
fn guard_a_target_that_is_no_path_still_gives_the_error() {
    let r = project();
    change(&r, "alpha-change", &Spec::files("- `src/x.rs`"));
    ready(&r);
    // A bare word has no `/` and no extension. A section of a document that
    // exists is no code path, also with a `/` in its id.
    for target in ["nothing", "Makefile", "requirements/valves#nosuch"] {
        let (code, out, err) = r.run(&["context", target]);
        assert_ne!(code, 0, "{target}: {out}{err}");
        assert!(
            err.contains(&format!(
                "`{target}` names no document, section or tracked file"
            )),
            "{target}: {err}"
        );
    }
}
