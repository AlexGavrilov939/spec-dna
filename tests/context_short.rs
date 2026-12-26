//! `spec-dna context <target>` and `context --path`: the share of the rules and
//! top files, and the short entries (ADR 0045, amendment of 2026-12-16;
//! rules 3 and 14 of the change `existing-projects`).
//!
//! The first tier is the rules and top files that apply to each request. If
//! its full text fits in the share, `context` serves it as before. If not,
//! each document is a short entry: its id line, its headings and its title
//! section. No document of the tier drops out of the output.
//!
//! No test here writes the value of the share. A test that needs it reads it
//! from `spec-dna stats --order --json` (`always_served.per_request.share`),
//! and it makes its fixture far from that value: a fixture that fits is far
//! under 1/4 of the budget, and a fixture that does not fit is far over 1/2.

mod common;

use common::{Repo, VERSION, tree_bytes};
use std::path::Path;

const ROOTS: &str = "[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";

/// The comment line above the short entries.
const MARK: &str = "<!-- rules and top files in short; read the rest with `spec-dna show <id>` -->";

fn repo(extra: &str) -> Repo {
    Repo::with_config(&format!("{extra}{ROOTS}"))
}

/// About `n` characters of words.
fn filler(n: usize) -> String {
    "word ".repeat(n / 5).trim_end().to_string()
}

/// A section of `level` with a heading and a text.
fn section(level: usize, heading: &str, text: &str) -> String {
    format!("\n{} {heading}\n\n{text}\n", "#".repeat(level))
}

/// An active rule. `intro` is the text below the title, or empty. `body` is
/// the sections.
fn rule(title: &str, intro: &str, body: &str) -> String {
    let intro = if intro.is_empty() {
        String::new()
    } else {
        format!("\n{intro}\n")
    };
    format!("---\nstatus: active\n---\n# {title}\n{intro}{body}")
}

/// A rule of about 5,000 characters, with no text below its title. Its full
/// text is over the share at each budget of these tests.
fn big_rule(title: &str) -> String {
    rule(
        title,
        "",
        &(section(2, "Alpha", &filler(2500)) + &section(2, "Beta", &filler(2500))),
    )
}

/// A top file that applies to each request.
fn top_file(title: &str, body: &str) -> String {
    format!("---\napplies-to: [\"**\"]\n---\n# {title}\n{body}")
}

/// A requirements document with `n` sections that the query `valve` matches.
fn target(n: usize) -> String {
    let mut out = String::from("---\nstatus: active\n---\n# Valve control\n");
    out.push_str(&section(
        2,
        "Requirements",
        "- **close**: The controller SHALL close each valve after 10 minutes.",
    ));
    for i in 0..n {
        out.push_str(&section(
            2,
            &format!("Step {i:02}"),
            &format!("The valve closes after {i} minutes. {}", filler(120)),
        ));
    }
    out
}

/// A started change that names `src/valve.py`. Its intent has `notes`
/// sections of about 500 characters each, so the tier `change` is large.
fn put_change(r: &Repo, notes: usize) {
    r.write("src/valve.py", "def close():\n    pass\n");
    let mut intent =
        String::from("---\nstatus: accepted\n---\n# Close\n\n## Problem\n\nWater runs.\n");
    for i in 0..notes {
        intent.push_str(&section(2, &format!("Note {i}"), &filler(500)));
    }
    r.write("docs/intent/close/intent.md", &intent);
    r.write(
        "docs/intent/close/plan.md",
        "---\nstatus: approved\n---\n# Close plan\n\n## Files\n\n- `src/valve.py`\n\n## Order\n\n- [ ] A step.\n",
    );
}

/// Runs `spec-dna context` with `args`. The exit code must be 0.
fn ctx(r: &Repo, args: &[&str]) -> String {
    let mut all = vec!["context"];
    all.extend_from_slice(args);
    let (code, out, err) = r.run(&all);
    assert_eq!(code, 0, "{all:?}: {out}{err}");
    out
}

/// The first number after `"key":`.
fn num(json: &str, key: &str) -> usize {
    let pat = format!("\"{key}\":");
    let at = json
        .find(&pat)
        .unwrap_or_else(|| panic!("no key {key} in: {json}"))
        + pat.len();
    json[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or_else(|_| panic!("no number after {key} in: {json}"))
}

/// The characters that a text output uses, from its first line.
fn used_of_text(out: &str) -> usize {
    let first = out.lines().next().unwrap();
    let at = first.find(" of ").expect("a first line with `N of M`");
    first[..at].rsplit(' ').next().unwrap().parse().unwrap()
}

/// The part of a `--json` output from the key `short` to the key `units`, or
/// `None` when there is no key `short`.
fn short_part(json: &str) -> Option<&str> {
    let at = json.find("\"short\":[")?;
    let end = json[at..].find(",\"units\":").expect("the key units") + at;
    Some(&json[at..end])
}

/// The ids of the items of the key `short`, in order.
fn short_ids_json(json: &str) -> Vec<String> {
    let Some(part) = short_part(json) else {
        return Vec::new();
    };
    part.split("{\"id\":\"")
        .skip(1)
        .filter_map(|s| {
            let (id, rest) = s.split_once('"')?;
            // The id of a title section follows `"title_section":{` and has `#`.
            rest.starts_with(",\"type\":\"").then(|| id.to_string())
        })
        .collect()
}

/// The id lines of the short entries in a text output: ``- `<id>` <type>,
/// <chars> chars: <title>``. The id has no `#`, as the id of a stub line has.
fn id_lines(out: &str) -> Vec<&str> {
    out.lines()
        .filter(|l| {
            l.strip_prefix("- `")
                .and_then(|r| r.split_once("` "))
                .is_some_and(|(id, rest)| {
                    !id.contains('#') && rest.contains(" chars: ") && !rest.contains(" h:")
                })
        })
        .collect()
}

fn ids(out: &str) -> Vec<String> {
    id_lines(out)
        .iter()
        .map(|l| l["- `".len()..].split('`').next().unwrap().to_string())
        .collect()
}

/// `true` when the text output has a line for the document: a header of one of
/// its sections, an id line or a stub line.
fn in_text(out: &str, id: &str) -> bool {
    out.lines().any(|l| {
        l.starts_with(&format!("<!-- {id}#"))
            || l.starts_with(&format!("- `{id}`"))
            || l.starts_with(&format!("- `{id}#"))
    })
}

/// `true` when the `--json` output has a unit or a short entry of the document.
fn in_json(json: &str, id: &str) -> bool {
    json.contains(&format!("\"doc\":\"{id}\"")) || json.contains(&format!("{{\"id\":\"{id}\","))
}

/// The share, the characters and the mode of the line `each request`.
fn per_request(r: &Repo) -> (usize, usize, String) {
    let (code, out, err) = r.run(&["stats", "--order", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    let at = out
        .find("\"per_request\":{")
        .unwrap_or_else(|| panic!("no key per_request: {out}"));
    let part = &out[at..];
    let mode_at = part.find("\"mode\":\"").expect("a key mode") + "\"mode\":\"".len();
    let mode = part[mode_at..].split('"').next().unwrap().to_string();
    (num(part, "characters"), num(part, "share"), mode)
}

fn share(r: &Repo) -> usize {
    per_request(r).1
}

// --- the first tier inside the share ------------------------------------------

/// The files of the fixture that the golden file `context-short/fits.txt` was
/// recorded on. The fixture is synthetic: 3 rules and top files, 2 requirements
/// documents and a source file. Its first tier has under 300 characters.
fn fits_repo() -> Repo {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/context-short/fits");
    let r = repo("");
    for (path, bytes) in tree_bytes(&dir) {
        r.write(&path, std::str::from_utf8(&bytes).unwrap());
    }
    r.commit("x");
    r
}

/// The 8 calls of the golden file: a target, a target with `--query`, `--path`
/// and a search, each in text and with `--json`.
const FITS_CALLS: [&[&str]; 8] = [
    &["requirements/valves"],
    &["requirements/valves", "--json"],
    &["requirements/valves", "--query", "close valve"],
    &["requirements/valves", "--query", "close valve", "--json"],
    &["--path", "src/pumps/pump.py"],
    &["--path", "src/pumps/pump.py", "--json"],
    &["--query", "close valve"],
    &["--query", "close valve", "--json"],
];

/// The golden file is the record of the 8 outputs of the binary of 70fa9f70,
/// the commit before the share. No test rewrites it: `UPDATE_GOLDEN` has no
/// effect here, because a record of the new binary would prove nothing. To
/// record it again, build 70fa9f70, make a repository from the fixture folder
/// with the configuration of `repo("")`, commit it, run the 8 calls of
/// `FITS_CALLS` and write the blocks as this test joins them. Do it only if the
/// fixture changes.
#[test]
fn a_tier_inside_the_share_gives_the_output_of_the_base() {
    let r = fits_repo();
    let mut blocks = Vec::new();
    for args in FITS_CALLS {
        let out = ctx(&r, args);
        blocks.push(format!("$ spec-dna context {}\n{out}", args.join(" ")));
    }
    let actual = blocks.join("\n").replace(VERSION, "VERSION");
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/context-short/fits.txt");
    let expected = std::fs::read_to_string(&path).expect("the golden file fits.txt");
    assert_eq!(actual, expected, "the output of the base changed");
    // The fixture is far inside the share, so the tier is in full.
    let (_, share, mode) = per_request(&r);
    assert!(share > 0 && mode == "full", "{share} {mode}");
}

// --- a tier over the share, with no query that matches a rule ------------------

/// The read line of a short entry (ADR 0053), with its end of line.
fn read_line(id: &str) -> String {
    format!("  not the text: read it with `spec-dna show {id}`\n")
}

/// The text without the read lines, and the number of read lines that it had.
/// A read line counts only if it has the exact form, follows an id line, and
/// names the id of that line.
fn strip_read_lines(text: &str) -> (String, usize) {
    let mut out = String::new();
    let mut removed = 0;
    let mut last_id: Option<String> = None;
    for line in text.split_inclusive('\n') {
        if let Some(id) = &last_id
            && line == read_line(id)
        {
            removed += 1;
            last_id = None;
            continue;
        }
        last_id = line
            .strip_prefix("- `")
            .and_then(|r| r.split_once("` "))
            .filter(|(id, rest)| !id.contains('#') && rest.contains(" chars: "))
            .map(|(id, _)| id.to_string());
        out.push_str(line);
    }
    (out, removed)
}

/// The text with the number of `used` and the estimate of the tokens replaced
/// by `N` and `T`, in the first line of a text output and in a `--json` output.
fn mask_used(text: &str) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let mut line = line.to_string();
        if line.starts_with("<!-- spec-dna context ")
            && let Some(at) = line.find(" characters; about ")
        {
            let (head, tail) = line.split_at(at);
            let of = head.rfind(" of ").expect("`N of M` in the first line");
            let used_at = head[..of].rfind(' ').expect("a space before `N of M`") + 1;
            let words = tail.trim_start_matches(" characters; about ");
            let rest = words.trim_start_matches(|c: char| c.is_ascii_digit());
            line = format!(
                "{}N{} characters; about T{rest}",
                &head[..used_at],
                &head[of..]
            );
        }
        for key in ["\"estimated_tokens\":", "\"used\":"] {
            if let Some(at) = line.find(key) {
                let from = at + key.len();
                let digits = line[from..]
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .count();
                line.replace_range(from..from + digits, "N");
            }
        }
        out.push_str(&line);
    }
    out
}

/// The files of the fixture that the golden file `context-short/over.txt` was
/// recorded on. The fixture is synthetic: a top file and 3 rules, each with a
/// full text over the share, 2 requirements documents, a procedure and a source
/// file. Its first tier is over the share at the default budget, and the room
/// of the share and of the budget holds the read lines.
fn over_repo() -> Repo {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/context-short/over");
    let r = repo("");
    for (path, bytes) in tree_bytes(&dir) {
        r.write(&path, std::str::from_utf8(&bytes).unwrap());
    }
    r.commit("x");
    r
}

/// The 8 calls of the golden file `over.txt`: a target, a target with
/// `--query`, `--path` with `--query` and a search, each in text and with
/// `--json`. The query matches no rule and no top file.
const OVER_CALLS: [&[&str]; 8] = [
    &["requirements/valves"],
    &["requirements/valves", "--json"],
    &["requirements/valves", "--query", "close valve"],
    &["requirements/valves", "--query", "close valve", "--json"],
    &["--path", "src/pumps/pump.py", "--query", "close valve"],
    &[
        "--path",
        "src/pumps/pump.py",
        "--query",
        "close valve",
        "--json",
    ],
    &["--query", "close valve"],
    &["--query", "close valve", "--json"],
];

/// The blocks of a record: the lines `$ spec-dna context ...` and the output.
fn blocks(record: &str) -> Vec<&str> {
    let mut at: Vec<usize> = record
        .match_indices("$ spec-dna context ")
        .map(|m| m.0)
        .collect();
    at.push(record.len());
    at.windows(2).map(|w| &record[w[0]..w[1]]).collect()
}

/// The `used` of a block of the record: the header line is the line of the
/// command, and the next line starts a text output or is the whole `--json`.
fn used_of_block(block: &str) -> usize {
    let body = block.split_once('\n').unwrap().1;
    if body.starts_with('{') {
        num(body, "used")
    } else {
        used_of_text(body)
    }
}

/// The golden file is the record of the 8 outputs of the binary of 72e5c702,
/// the commit before the read line. No test rewrites it: `UPDATE_GOLDEN` has no
/// effect here, because a record of the new binary would prove nothing. To
/// record it again, build 72e5c702, make a repository from the fixture folder
/// with the configuration of `repo("")`, commit it, run the 8 calls of
/// `OVER_CALLS` and write the blocks as this test joins them. Do it only if the
/// fixture changes.
#[test]
fn a_tier_over_the_share_with_no_match_changes_only_the_read_lines_used_and_tokens() {
    let r = over_repo();
    let mut record = Vec::new();
    for args in OVER_CALLS {
        let out = ctx(&r, args);
        record.push(format!("$ spec-dna context {}\n{out}", args.join(" ")));
    }
    let actual = record.join("\n").replace(VERSION, "VERSION");
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/context-short/over.txt");
    let expected = std::fs::read_to_string(&path).expect("the golden file over.txt");
    let (stripped, removed) = strip_read_lines(&actual);
    // 4 documents of the first tier, in each of the 4 text outputs. The 4
    // outputs of `--json` have no read line.
    assert_eq!(removed, 16, "{actual}");
    assert_eq!(mask_used(&stripped), mask_used(&expected));
    // `used` counts the read lines, and nothing else changed: the 4 ids are
    // `terms`, `rules/logging`, `rules/naming` and `rules/review`.
    let lines: usize = ["terms", "rules/logging", "rules/naming", "rules/review"]
        .iter()
        .map(|id| read_line(id).chars().count())
        .sum();
    assert_eq!(lines, 4 * 46 + 5 + 13 + 12 + 12);
    let (old, new) = (blocks(&expected), blocks(&actual));
    assert_eq!(old.len(), 8);
    assert_eq!(new.len(), 8);
    for (o, n) in old.iter().zip(&new) {
        assert_eq!(used_of_block(n), used_of_block(o) + lines, "{n}");
    }
    // The fixture is over the share, so the tier has short entries.
    assert_eq!(per_request(&r).2, "short");
}

// --- the short entries --------------------------------------------------------

#[test]
fn a_tier_over_the_share_gives_short_entries_after_the_conventions() {
    let r = repo("[conventions]\nrequirements = [\"CONVENTIONS.md#style\"]\n\n");
    r.write(
        "CONVENTIONS.md",
        "# Conventions\n\n## Style\n\nUse short words in a title.\n",
    );
    r.write("docs/requirements/valves.md", &target(0));
    r.write(
        "docs/terms.md",
        &top_file(
            "Terms",
            &(section(2, "Words", &filler(2500)) + &section(2, "Zones", &filler(2500))),
        ),
    );
    for name in ["a", "b", "c"] {
        r.write(
            &format!("docs/rules/{name}.md"),
            &big_rule(&format!("Rule {}", name.to_uppercase())),
        );
    }
    r.commit("x");
    let out = ctx(&r, &["requirements/valves"]);
    // One id line for each document, in the order of the layers: the top file
    // first.
    assert_eq!(
        ids(&out),
        ["terms", "rules/a", "rules/b", "rules/c"],
        "{out}"
    );
    // The comment is there once, after the conventions and before the other
    // sections, and the id lines come right after it.
    assert_eq!(out.matches(MARK).count(), 1, "{out}");
    let at = |needle: &str| {
        out.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {out}"))
    };
    assert!(at("<!-- CONVENTIONS.md#style") < at(MARK), "{out}");
    assert!(at(MARK) < at("<!-- requirements/valves#"), "{out}");
    let lines: Vec<&str> = out.lines().collect();
    let mark = lines.iter().position(|l| *l == MARK).unwrap();
    assert!(lines[mark + 1].starts_with("- `terms` terms, "), "{out}");
    // These rules have no header and no stub line: they have a short entry
    // and no other section.
    for gone in ["<!-- rules/", "<!-- terms", "- `rules/a#", "- `terms#"] {
        assert!(!out.contains(gone), "{gone}: {out}");
    }
    assert!(out.contains("Use short words in a title."), "{out}");
    let json = ctx(&r, &["requirements/valves", "--json"]);
    assert_eq!(
        short_ids_json(&json),
        ["terms", "rules/a", "rules/b", "rules/c"],
        "{json}"
    );
    let units = &json[json.find(",\"units\":").unwrap()..];
    assert!(!units.contains("\"doc\":\"rules/"), "{json}");
    assert!(!units.contains("\"doc\":\"terms\""), "{json}");
    assert!(units.contains("\"doc\":\"requirements/valves\""), "{json}");
}

/// A 40-character name of a heading, with the text `tag` in front.
fn name40(tag: &str) -> String {
    format!("{:-<40}", format!("{tag} "))
}

#[test]
fn the_heading_line_has_the_top_level_at_most_12_cut_to_40() {
    let r = repo("");
    // 20 headings of level 2, each with a heading of level 3 below it.
    let mut twenty = String::new();
    for i in 0..20 {
        twenty.push_str(&section(2, &format!("H{i:02}"), &filler(150)));
        twenty.push_str(&section(3, &format!("Sub{i:02}"), &filler(150)));
    }
    r.write("docs/rules/a.md", &rule("Rule A", "", &twenty));
    // A heading of 60 characters is cut to 40, with `...` after it.
    let long = "abcdefghij".repeat(6);
    r.write(
        "docs/rules/b.md",
        &rule(
            "Rule B",
            "",
            &(section(2, &long, &filler(2500)) + &section(2, "Other", &filler(2500))),
        ),
    );
    // 12 headings: all of them, and no `and`.
    let mut twelve = String::new();
    for i in 0..12 {
        twelve.push_str(&section(2, &format!("M{i:02}"), &filler(400)));
    }
    r.write("docs/rules/c.md", &rule("Rule C", "", &twelve));
    // No heading of level 2: the headings of level 3 are the top level.
    r.write(
        "docs/rules/d.md",
        &rule(
            "Rule D",
            "",
            &(section(3, "Deep one", &filler(2500)) + &section(3, "Deep two", &filler(2500))),
        ),
    );
    // No heading at all: the line of headings is not in the output.
    r.write("docs/rules/e.md", &rule("Rule E", &filler(5000), ""));
    r.write("docs/requirements/valves.md", &target(0));
    r.commit("x");
    let out = ctx(&r, &["requirements/valves"]);
    assert_eq!(
        ids(&out),
        ["rules/a", "rules/b", "rules/c", "rules/d", "rules/e"],
        "{out}"
    );
    let lines: Vec<&str> = out.lines().collect();
    // The line after the read line of a document. The read line is the line
    // after its id line (ADR 0053).
    let after = |id: &str| {
        let at = lines
            .iter()
            .position(|l| l.starts_with(&format!("- `{id}` ")))
            .unwrap_or_else(|| panic!("no id line of {id}: {out}"));
        assert_eq!(lines[at + 1], read_line(id).trim_end(), "{out}");
        lines[at + 2]
    };
    let twelve_names: Vec<String> = (0..12).map(|i| format!("H{i:02}")).collect();
    assert_eq!(
        after("rules/a"),
        format!("  sections: {}; and 8 more", twelve_names.join("; ")),
        "{out}"
    );
    assert_eq!(
        after("rules/b"),
        format!("  sections: {}...; Other", &long[..40]),
        "{out}"
    );
    let all_twelve: Vec<String> = (0..12).map(|i| format!("M{i:02}")).collect();
    assert_eq!(
        after("rules/c"),
        format!("  sections: {}", all_twelve.join("; ")),
        "{out}"
    );
    assert_eq!(after("rules/d"), "  sections: Deep one; Deep two", "{out}");
    assert!(!after("rules/e").starts_with("  sections:"), "{out}");
    assert!(!out.contains("Sub"), "{out}");
    // The key `headings` is not cut, and `more` counts the others.
    let json = ctx(&r, &["requirements/valves", "--json"]);
    let a = json
        .split("{\"id\":\"rules/a\"")
        .nth(1)
        .unwrap()
        .split("{\"id\":\"rules/b\"")
        .next()
        .unwrap();
    let listed = twelve_names
        .iter()
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(",");
    assert!(
        a.contains(&format!("\"headings\":[{listed}],\"more\":8,")),
        "{a}"
    );
    assert!(json.contains(&format!("\"headings\":[\"{long}\",\"Other\"],\"more\":0,")));
    assert!(json.contains("\"headings\":[],\"more\":0,"), "{json}");
    // A heading of exactly 40 characters is not cut.
    let r = repo("");
    let name = name40("Exact");
    r.write(
        "docs/rules/a.md",
        &rule(
            "Rule A",
            "",
            &(section(2, &name, &filler(2500)) + &section(2, "Other", &filler(2500))),
        ),
    );
    r.commit("x");
    let out = ctx(&r, &["--path", "src/x.py"]);
    assert!(
        out.contains(&format!("  sections: {name}; Other\n")),
        "{out}"
    );
}

#[test]
fn the_title_section_is_served_with_its_header_or_is_absent() {
    let r = repo("");
    let intro = "The intro of the first rule.";
    let sections = section(2, "Alpha", &filler(2500)) + &section(2, "Beta", &filler(2500));
    r.write("docs/rules/x.md", &rule("Xray", intro, &sections));
    // No text below the title: no title section.
    r.write("docs/rules/y.md", &rule("Yoke", "", &sections));
    // No heading of level 1: no title section.
    r.write(
        "docs/rules/z.md",
        &format!("---\nstatus: active\n---\n{sections}"),
    );
    r.commit("x");
    let out = ctx(&r, &["--path", "src/x.py"]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(ids(&out).len(), 3, "{out}");
    // The header line of the section, then its text with its heading.
    let at = lines
        .iter()
        .position(|l| l.starts_with("<!-- rules/x#xray h:"))
        .unwrap_or_else(|| panic!("no header of the title section: {out}"));
    assert_eq!(lines[at + 1], "# Xray", "{out}");
    assert_eq!(lines[at + 3], intro, "{out}");
    assert_eq!(out.matches("<!-- rules/").count(), 1, "{out}");
    let json = ctx(&r, &["--path", "src/x.py", "--json"]);
    let text = format!("# Xray\\n\\n{intro}");
    assert!(
        json.contains("\"title_section\":{\"id\":\"rules/x#xray\",\"hash\":\""),
        "{json}"
    );
    assert!(json.contains(&format!("\"text\":\"{text}\"}}")), "{json}");
    // `chars` is the size of a section as `units` gives it: the text and the
    // blank line after it.
    let at = json.find("\"title_section\":{").unwrap();
    let chars = num(&json[at..], "chars");
    let len = "# Xray\n\n".len() + intro.len();
    assert!((len..=len + 2).contains(&chars), "{chars} {len}: {json}");
    assert_eq!(json.matches("\"title_section\":null").count(), 2, "{json}");
    assert_eq!(json.matches("\"title_section\":{").count(), 1, "{json}");
}

#[test]
fn a_title_over_80_characters_is_cut_in_text_not_in_json() {
    let r = repo("");
    let long = "abcdefghij".repeat(10);
    r.write("docs/rules/a.md", &big_rule(&long));
    // A title of 80 characters is not cut.
    let exact = "klmnopqrst".repeat(8);
    r.write("docs/rules/b.md", &big_rule(&exact));
    r.commit("x");
    let out = ctx(&r, &["--path", "src/x.py"]);
    let a = id_lines(&out)[0];
    assert!(a.ends_with(&format!(": {}...", &long[..80])), "{a}");
    assert!(!out.contains(&long[..81]), "{out}");
    let b = id_lines(&out)[1];
    assert!(b.ends_with(&format!(": {exact}")), "{b}");
    let json = ctx(&r, &["--path", "src/x.py", "--json"]);
    assert!(json.contains(&format!("\"title\":\"{long}\"")), "{json}");
    assert!(json.contains(&format!("\"title\":\"{exact}\"")), "{json}");
}

/// `n` rules with 2 sections of about `size` characters each.
fn put_rules(r: &Repo, n: usize, size: usize) {
    for i in 0..n {
        r.write(
            &format!("docs/rules/r{i:02}.md"),
            &rule(
                &format!("Rule {i:02}"),
                "",
                &(section(2, "Alpha", &filler(size)) + &section(2, "Beta", &filler(size))),
            ),
        );
    }
}

#[test]
fn the_steps_fill_headings_then_title_sections_then_full_text_first_fit() {
    // The room that the steps 3 to 5 share is the share, less the lines of the
    // step 1. The test sets the size of
    // its fixture from the share, so it holds for each value of the share.
    let r = repo("[context]\nbudget = 2500\n");
    let mut a = String::new();
    for i in 0..14 {
        a.push_str(&section(
            2,
            &name40(&format!("Heading A{i:02}")),
            &filler(150),
        ));
    }
    // A: a line of headings of about 520 characters, a title section of about
    // 350, a long full text.
    let intro_a = format!("intro-a {}", filler(270));
    r.write("docs/rules/a.md", &rule("Rule A", &intro_a, &a));
    // B: a line of headings of about 140 characters, a short title section.
    let mut b = String::new();
    for i in 0..6 {
        b.push_str(&section(
            2,
            &format!("Heading of rule B {i:02}"),
            &format!("body-b {}", filler(150)),
        ));
    }
    r.write("docs/rules/b.md", &rule("Rule B", "intro-b is short.", &b));
    // The fillers have only a long title section: no line of headings, and
    // none of the 3 steps takes it. Their id lines set the room that is left.
    let filler_rule = |i: usize| rule(&format!("Z{i:02}"), &filler(1500), "");
    r.write("docs/rules/z00.md", &filler_rule(0));
    r.commit("x");
    let room = |r: &Repo| {
        let json = ctx(r, &["--path", "src/none.py", "--budget", "0", "--json"]);
        share(r) as i64 - num(&json, "used") as i64
    };
    let mut n = 1;
    while room(&r) > 420 {
        r.write(&format!("docs/rules/z{n:02}.md"), &filler_rule(n));
        r.commit("x");
        n += 1;
    }
    // After the id lines and the read lines, the share has 300 to 420
    // characters. A filler adds its id line and its read line, about 110
    // characters, so the loop can stop at 310 and not at 370 (ADR 0053).
    let left = room(&r);
    assert!((300..=450).contains(&left), "{left}");
    let out = ctx(&r, &["--path", "src/none.py"]);
    let mut want = vec!["rules/a".to_string(), "rules/b".to_string()];
    want.extend((0..n).map(|i| format!("rules/z{i:02}")));
    assert_eq!(ids(&out), want, "{out}");
    // Step 3: the line of headings of A does not fit, and the later line of B
    // fits.
    assert_eq!(out.matches("\n  sections: ").count(), 1, "{out}");
    assert!(out.contains("  sections: Heading of rule B 00; "), "{out}");
    // Step 4: the title section of A does not fit, and the later one of B
    // fits. The title section of A would fit before the line of B, so the
    // steps go one after the other, not document by document.
    assert!(!out.contains("intro-a"), "{out}");
    assert!(out.contains("<!-- rules/b#rule-b h:"), "{out}");
    assert!(out.contains("intro-b is short."), "{out}");
    assert_eq!(out.matches("<!-- rules/").count(), 1, "{out}");
    // Step 5: no full text fits.
    assert!(!out.contains("body-b"), "{out}");
    assert!(!out.contains("<!-- rules/a#"), "{out}");
}

#[test]
fn the_id_lines_are_never_cut() {
    let r = repo("");
    put_rules(&r, 120, 100);
    r.commit("x");
    for budget in [0usize, 300, 8000] {
        let b = budget.to_string();
        let out = ctx(&r, &["--path", "src/x.py", "--budget", &b]);
        assert_eq!(ids(&out).len(), 120, "{budget}: {out}");
        let json = ctx(&r, &["--path", "src/x.py", "--budget", &b, "--json"]);
        assert_eq!(short_ids_json(&json).len(), 120, "{budget}: {json}");
        if budget < 1000 {
            // The id lines are over the budget, and `used` says so.
            assert!(num(&json, "used") > budget, "{budget}: {json}");
            assert!(used_of_text(&out) > budget, "{budget}: {out}");
        }
    }
}

/// A project with `n` rules and the documents of the 4 forms of a request:
/// the target `requirements/valves` with 40 sections that match the query
/// `valve`, a source file that a document cites, and a source file that a
/// started change names.
fn drop_repo(n: usize) -> Repo {
    let r = repo("");
    put_rules(&r, n, 150);
    r.write("docs/requirements/valves.md", &target(40));
    r.write(
        "docs/requirements/cites.md",
        "---\nstatus: active\n---\n# Cites\n\n## Requirements\n\n- **a**: The file `src/cited.py` SHALL close the valve.\n",
    );
    r.write("src/cited.py", "def close():\n    pass\n");
    put_change(&r, 6);
    r.commit("x");
    r
}

#[test]
fn no_document_of_the_first_tier_drops_out() {
    let forms: [&[&str]; 4] = [
        &["requirements/valves"],
        &["requirements/valves", "--query", "valve"],
        &["--path", "src/cited.py"],
        &["--path", "src/valve.py"],
    ];
    for n in [1usize, 3, 40] {
        let r = drop_repo(n);
        for budget in [0usize, 300, 2000, 8000, 64000] {
            let b = budget.to_string();
            for form in forms {
                let mut args = form.to_vec();
                args.extend(["--budget", b.as_str()]);
                let text = ctx(&r, &args);
                args.push("--json");
                let json = ctx(&r, &args);
                for i in 0..n {
                    let id = format!("rules/r{i:02}");
                    assert!(in_text(&text, &id), "{n} {budget} {form:?}: {id}\n{text}");
                    assert!(in_json(&json, &id), "{n} {budget} {form:?}: {id}\n{json}");
                }
            }
        }
    }
}

#[test]
fn a_rule_with_no_line_makes_the_tier_pack_first_in_full() {
    // At 70fa9f70 this query filled the budget with the sections of the
    // target, and the rule got no line. The rule has about 88 characters, so
    // it is far inside the share. The tier is in full, and it packs again
    // before all other sections.
    let r = repo("");
    let first = "Short text of the first part.";
    let second = "Other text of the second part.";
    r.write(
        "docs/rules/tiny.md",
        &rule(
            "Tiny",
            "",
            &(section(2, "One", first) + &section(2, "Two", second)),
        ),
    );
    // 40 sections that match the query.
    let mut valves = String::from("---\nstatus: active\n---\n# Valves\n");
    for i in 0..40 {
        let text = format!(
            "The valve closes after a delay of {i} minutes. {}",
            "water bed zone ".repeat(8)
        );
        valves.push_str(&section(2, &format!("Part {i}"), &text));
    }
    r.write("docs/requirements/valves.md", &valves);
    r.commit("x");
    let args = [
        "requirements/valves",
        "--query",
        "valve water",
        "--budget",
        "2000",
    ];
    let out = ctx(&r, &args);
    for text in [first, second] {
        assert!(out.contains(text), "{text}: {out}");
    }
    assert!(out.contains("<!-- rules/tiny#one h:"), "{out}");
    assert!(!out.contains(MARK), "{out}");
    // The sections of the target still get the room that is left.
    assert!(out.contains("<!-- requirements/valves#"), "{out}");
    let mut json_args = args.to_vec();
    json_args.push("--json");
    let json = ctx(&r, &json_args);
    assert!(json.contains("\"doc\":\"rules/tiny\""), "{json}");
    assert!(short_part(&json).is_none(), "{json}");
}

#[test]
fn the_share_is_the_part_of_the_budget_that_the_change_leaves() {
    let tiny = rule("Tiny", "", &section(2, "One", "Short text."));
    let r = repo("");
    r.write("docs/rules/tiny.md", &tiny);
    put_change(&r, 14);
    r.commit("x");
    let share_all = share(&r);
    // The characters that the tier `change` takes, and what it leaves.
    let with = ctx(&r, &["--path", "src/valve.py", "--json"]);
    let without = ctx(&r, &["--path", "src/other.py", "--json"]);
    let budget = num(&with, "budget");
    let taken = num(&with, "used") - num(&without, "used");
    assert!(taken > 1000, "{taken}");
    let left = budget - taken;
    // The share of a budget of `left` characters has no tier `change`.
    let r2 = repo(&format!("[context]\nbudget = {left}\n"));
    r2.write("docs/rules/tiny.md", &tiny);
    r2.commit("x");
    let share_left = share(&r2);
    assert!(share_left < share_all, "{share_left} {share_all}");
    // A rule of a full text in the middle of the 2 shares.
    let aim = (share_all + share_left) / 2;
    let big = |n: usize| rule("Big", "", &section(2, "Part", &filler(n)));
    r.write("docs/rules/big.md", &big(1000));
    r.commit("x");
    let probe = num(
        &ctx(
            &r,
            &["--path", "src/other.py", "--budget", "64000", "--json"],
        ),
        "used",
    );
    let size = (1000 + aim).saturating_sub(probe);
    r.write("docs/rules/big.md", &big(size));
    r.commit("x");
    let full = num(
        &ctx(
            &r,
            &["--path", "src/other.py", "--budget", "64000", "--json"],
        ),
        "used",
    );
    assert!(full.abs_diff(aim) < 20, "{full} {aim}");
    // With no change, the tier fits in the share: it is in full.
    assert_eq!(per_request(&r).2, "full");
    let plain = ctx(&r, &["--path", "src/other.py"]);
    assert!(!plain.contains(MARK), "{plain}");
    let plain_json = ctx(&r, &["--path", "src/other.py", "--json"]);
    assert!(short_part(&plain_json).is_none(), "{plain_json}");
    // With the change, the share is the part of what the change leaves, and
    // the tier does not fit in it.
    let changed = ctx(&r, &["--path", "src/valve.py"]);
    assert!(changed.contains(MARK), "{changed}");
    let changed_json = ctx(&r, &["--path", "src/valve.py", "--json"]);
    assert!(
        short_ids_json(&changed_json).contains(&"rules/big".to_string()),
        "{changed_json}"
    );
    // It is the same short entries as for a budget of what the change leaves.
    let l = left.to_string();
    let smaller = ctx(&r, &["--path", "src/other.py", "--budget", &l, "--json"]);
    assert_eq!(short_part(&changed_json), short_part(&smaller));
    assert!(short_part(&smaller).is_some(), "{smaller}");
}

#[test]
fn the_json_key_short_only_with_short_entries() {
    let r = repo("");
    // A: a title section and 3 headings. B: small, so it is in full. C: no
    // title section.
    r.write(
        "docs/rules/a.md",
        &rule(
            "Alpha",
            "The intro of A.",
            &(section(2, "One", &filler(2000))
                + &section(2, "Two", &filler(2000))
                + &section(2, "Three", &filler(2000))),
        ),
    );
    r.write(
        "docs/rules/b.md",
        &rule("Bravo", "", &section(2, "Only", "Short text of B.")),
    );
    r.write("docs/rules/c.md", &big_rule("Charlie"));
    put_change(&r, 14);
    r.commit("x");
    let json = ctx(&r, &["--path", "src/x.py", "--json"]);
    // The key comes before `units`. Documents in full are in `units`.
    let part = short_part(&json).unwrap_or_else(|| panic!("{json}"));
    assert_eq!(short_ids_json(&json), ["rules/a", "rules/c"], "{json}");
    let units = &json[json.find(",\"units\":").unwrap()..];
    assert!(units.contains("\"doc\":\"rules/b\""), "{json}");
    assert!(!units.contains("\"doc\":\"rules/a\""), "{json}");
    assert!(!units.contains("\"doc\":\"rules/c\""), "{json}");
    assert!(!part.contains("\"rules/b\""), "{json}");
    // The keys of an item, in order.
    let a = part
        .split("{\"id\":\"rules/a\"")
        .nth(1)
        .unwrap()
        .split("{\"id\":\"rules/c\"")
        .next()
        .unwrap();
    let at = |key: &str| {
        a.find(&format!("\"{key}\":"))
            .unwrap_or_else(|| panic!("{key}: {a}"))
    };
    let keys = [
        "type",
        "title",
        "chars",
        "headings",
        "more",
        "title_section",
    ];
    for pair in keys.windows(2) {
        assert!(at(pair[0]) < at(pair[1]), "{pair:?}: {a}");
    }
    assert!(
        a.starts_with(",\"type\":\"rule\",\"title\":\"Alpha\",\"chars\":"),
        "{a}"
    );
    assert!(
        a.contains("\"headings\":[\"One\",\"Two\",\"Three\"],\"more\":0,"),
        "{a}"
    );
    let ts = &a[at("title_section")..];
    for pair in [["id", "hash"], ["hash", "chars"], ["chars", "text"]] {
        let p = |k: &str| ts.find(&format!("\"{k}\":")).unwrap();
        assert!(p(pair[0]) < p(pair[1]), "{pair:?}: {ts}");
    }
    assert!(ts.contains("\"id\":\"rules/a#alpha\""), "{ts}");
    assert!(
        ts.contains("\"text\":\"# Alpha\\n\\nThe intro of A.\""),
        "{ts}"
    );
    // A title section that does not exist is `null`.
    assert!(part.contains("\"title\":\"Charlie\""), "{part}");
    assert!(part.ends_with("\"title_section\":null}]"), "{part}");
    // The counts are those of `units`: the short entries and their sections
    // are in none of them.
    assert_eq!(
        num(&json, "full"),
        units.matches("\"mode\":\"full\"").count()
    );
    assert_eq!(
        num(&json, "stubs"),
        units.matches("\"mode\":\"stub\"").count()
    );
    assert_eq!(num(&json, "stubs"), 0, "{json}");
    assert_eq!(num(&json, "omitted"), 0, "{json}");
    // The place: after `omitted` and `changes`, before `units`.
    let with_change = ctx(&r, &["--path", "src/valve.py", "--json"]);
    let place = |key: &str| {
        with_change
            .find(&format!("\"{key}\":"))
            .unwrap_or_else(|| panic!("{key}: {with_change}"))
    };
    assert!(place("omitted") < place("changes"), "{with_change}");
    assert!(place("changes") < place("short"), "{with_change}");
    assert!(place("short") < place("units"), "{with_change}");
    // A request with no short entry has no key.
    let fits = fits_repo();
    for args in FITS_CALLS {
        if args.contains(&"--json") {
            assert!(!ctx(&fits, args).contains("\"short\""), "{args:?}");
        }
    }
}

#[test]
fn an_entry_and_a_summary_tier_document_keep_their_rules() {
    let r = repo("");
    for name in ["a", "b", "c"] {
        r.write(
            &format!("docs/rules/{name}.md"),
            &big_rule(&format!("Rule {}", name.to_uppercase())),
        );
    }
    // A product document with `rests-on` is in the tier `summary` of a request
    // that reaches a requirements document. It is over the share too.
    r.write(
        "docs/product.md",
        &format!(
            "---\nrests-on: []\napplies-to: [\"**\"]\n---\n# Product\n\nThe product waters beds.\n{}",
            section(2, "Scope", &filler(5000))
        ),
    );
    r.write("docs/requirements/valves.md", &target(0));
    r.commit("x");
    // A rule that a target names is an entry: it is not a short entry, and its
    // sections are served as before.
    let out = ctx(&r, &["rules/a"]);
    assert!(!ids(&out).contains(&"rules/a".to_string()), "{out}");
    assert!(ids(&out).contains(&"rules/b".to_string()), "{out}");
    assert!(
        out.lines()
            .any(|l| l.starts_with("<!-- rules/a#") && l.ends_with(" entry -->")),
        "{out}"
    );
    let json = ctx(&r, &["rules/a", "--json"]);
    assert!(
        !short_ids_json(&json).contains(&"rules/a".to_string()),
        "{json}"
    );
    assert!(json.contains("\"doc\":\"rules/a\""), "{json}");
    // The document of the tier `summary` has its own sections and no short
    // entry.
    let out = ctx(&r, &["requirements/valves"]);
    assert_eq!(ids(&out), ["rules/a", "rules/b", "rules/c"], "{out}");
    assert!(
        out.lines()
            // The roll-up of this fixture has no current pin, so `stale` can be there.
            .any(|l| l.starts_with("<!-- product#") && l.contains(" product summary")),
        "{out}"
    );
    let json = ctx(&r, &["requirements/valves", "--json"]);
    assert_eq!(
        short_ids_json(&json),
        ["rules/a", "rules/b", "rules/c"],
        "{json}"
    );
    assert!(json.contains("\"doc\":\"product\""), "{json}");
}

#[test]
fn a_query_that_matches_no_rule_does_not_change_the_short_entries() {
    // ADR 0053 changed this test. A rule with a section that matches the query
    // now serves it in its short entry, so the queries that match are in the
    // tests of "the sections that match" below. A query that matches no rule
    // keeps the short entries of the request with no query.
    let r = repo("");
    for name in ["a", "b", "c"] {
        let text = format!("zebra {}", filler(2500));
        r.write(
            &format!("docs/rules/{name}.md"),
            &rule(
                &format!("Rule {}", name.to_uppercase()),
                "",
                &(section(2, "Alpha", &text) + &section(2, "Beta", &text)),
            ),
        );
    }
    r.write("docs/requirements/valves.md", &target(5));
    r.commit("x");
    let plain = ctx(&r, &["requirements/valves", "--json"]);
    let base = short_part(&plain).unwrap_or_else(|| panic!("{plain}"));
    // A query with no term, and a query with terms that no rule has.
    for query in ["valve", "the of", "valve minutes"] {
        let json = ctx(&r, &["requirements/valves", "--query", query, "--json"]);
        assert_eq!(short_part(&json), Some(base), "{query}");
        let out = ctx(&r, &["requirements/valves", "--query", query]);
        let body: Vec<&str> = out.lines().skip(1).collect();
        assert!(!body.iter().any(|l| l.contains("zebra")), "{query}: {out}");
        assert!(!out.contains("<!-- rules/"), "{query}: {out}");
        assert_eq!(ids(&out), ["rules/a", "rules/b", "rules/c"], "{out}");
    }
}

// --- the read line (ADR 0053) -------------------------------------------------

#[test]
fn the_read_line_follows_each_id_line_in_the_exact_form() {
    let r = repo("");
    for name in ["a", "b", "c"] {
        r.write(
            &format!("docs/rules/{name}.md"),
            &big_rule(&format!("Rule {}", name.to_uppercase())),
        );
    }
    r.write("docs/requirements/valves.md", &target(0));
    r.commit("x");
    for args in [
        vec!["requirements/valves"],
        vec!["--path", "src/x.py"],
        vec!["requirements/valves", "--query", "valve"],
    ] {
        let out = ctx(&r, &args);
        let lines: Vec<&str> = out.lines().collect();
        for id in ["rules/a", "rules/b", "rules/c"] {
            let at = lines
                .iter()
                .position(|l| l.starts_with(&format!("- `{id}` ")))
                .unwrap_or_else(|| panic!("{id}: {out}"));
            let want = read_line(id);
            assert_eq!(
                lines[at + 1],
                want.trim_end_matches('\n'),
                "{args:?}: {out}"
            );
            // 46 characters with the end of line, and the characters of the id.
            assert_eq!(want.chars().count(), 46 + id.chars().count());
        }
        assert_eq!(out.matches("not the text").count(), 3, "{out}");
        // `--json` has no key for it.
        let mut json_args = args.clone();
        json_args.push("--json");
        let json = ctx(&r, &json_args);
        assert!(!json.contains("not the text"), "{json}");
        assert!(!json.contains("\"read\""), "{json}");
    }
}

#[test]
fn a_short_entry_inside_the_share_has_no_read_line() {
    // A tier inside the share is in full. Its documents have no short entry, and
    // a document with no section is the one entry that it has: an id line only.
    let r = repo("");
    r.write("docs/rules/small.md", &plain_rule("Small", 40, ""));
    r.write("docs/rules/empty.md", "---\nstatus: active\n---\n");
    r.write("docs/requirements/valves.md", &target(1));
    r.commit("x");
    for args in [
        vec!["requirements/valves"],
        vec!["--path", "src/x.py"],
        vec!["requirements/valves", "--query", "valve"],
    ] {
        let out = ctx(&r, &args);
        assert!(out.contains("- `rules/empty` rule, "), "{out}");
        assert!(out.contains("<!-- rules/small#"), "{out}");
        assert!(!out.contains("not the text"), "{args:?}: {out}");
    }
    // Over the share, the document with no section has its read line too.
    r.write("docs/rules/big.md", &big_rule("Big"));
    r.commit("x");
    let out = ctx(&r, &["requirements/valves"]);
    assert!(out.contains(&read_line("rules/empty")), "{out}");
    assert!(out.contains(&read_line("rules/big")), "{out}");
}

#[test]
fn the_read_lines_are_never_cut_and_used_counts_them() {
    let r = repo("");
    put_rules(&r, 120, 100);
    r.commit("x");
    for budget in [0usize, 300, 8000] {
        let b = budget.to_string();
        let out = ctx(&r, &["--path", "src/x.py", "--budget", &b]);
        assert_eq!(ids(&out).len(), 120, "{budget}: {out}");
        let (plain, removed) = strip_read_lines(&out);
        assert_eq!(removed, 120, "{budget}: {out}");
        // Each short entry has its read line: the characters of the 120 lines.
        let lines: usize = (0..120)
            .map(|i| read_line(&format!("rules/r{i:02}")).chars().count())
            .sum();
        assert_eq!(out.chars().count() - plain.chars().count(), lines);
        let json = ctx(&r, &["--path", "src/x.py", "--budget", &b, "--json"]);
        let ids_cost: usize = id_lines(&out).iter().map(|l| l.chars().count() + 1).sum();
        if budget < 1000 {
            // The lines are over the budget, and `used` counts them.
            assert!(num(&json, "used") >= ids_cost + lines, "{budget}: {json}");
        }
    }
}

#[test]
fn the_read_line_goes_with_an_id_line_that_drops() {
    // The rules `r0` to `r2` are named as a whole by `[conventions]`. A big
    // rule puts the tier over its share, so each short entry has a read line.
    // At some budgets a section of a convention is in the output, and then the
    // id line of its rule goes. The read line goes with it.
    let r = three_named_rules();
    r.write("docs/rules/zbig.md", &big_rule("Big"));
    r.commit("x");
    let mut dropped = 0;
    for budget in (0..=900).step_by(30) {
        let b = budget.to_string();
        let out = ctx(&r, &["requirements/valves", "--budget", &b]);
        let (_, removed) = strip_read_lines(&out);
        assert_eq!(removed, ids(&out).len(), "{budget}: {out}");
        assert_eq!(
            out.matches("not the text").count(),
            removed,
            "{budget}: {out}"
        );
        for doc in ["rules/r0", "rules/r1", "rules/r2"] {
            let has_id = ids(&out).contains(&doc.to_string());
            assert_eq!(
                out.contains(&read_line(doc)),
                has_id,
                "{budget} {doc}: {out}"
            );
            assert!(in_text(&out, doc), "{budget} {doc}: {out}");
            dropped += usize::from(!has_id);
        }
        // `--json` has the same short entries and no read line.
        let json = ctx(&r, &["requirements/valves", "--budget", &b, "--json"]);
        assert_eq!(short_ids_json(&json), ids(&out), "{budget}: {json}");
    }
    assert!(dropped > 0, "no budget dropped an id line");
}

#[test]
fn per_request_counts_the_read_lines() {
    let r = repo("");
    for name in ["a", "b", "c"] {
        r.write(
            &format!("docs/rules/{name}.md"),
            &big_rule(&format!("Rule {}", name.to_uppercase())),
        );
    }
    r.commit("x");
    let (characters, share, mode) = per_request(&r);
    assert_eq!(mode, "short");
    // A request that reaches no other document serves the tier alone: the
    // characters of `stats --order` are its `used`.
    let json = ctx(&r, &["--path", "src/none.py", "--json"]);
    assert_eq!(characters, num(&json, "used"), "{json}");
    let out = ctx(&r, &["--path", "src/none.py"]);
    let (_, removed) = strip_read_lines(&out);
    assert_eq!(removed, 3);
    let lines: usize = ["a", "b", "c"]
        .iter()
        .map(|n| read_line(&format!("rules/{n}")).chars().count())
        .sum();
    // The id lines, the read lines and the parts that the share holds.
    assert!(characters > lines, "{characters} {lines}");
    assert!(characters <= share.max(lines + 600), "{characters} {share}");
}

// --- the sections that match the query (ADR 0053) -----------------------------

/// A rule with sections that the query `zebra` matches. Each section has
/// `n` repeats of `zebra` and about 1,500 characters. The text of a section is
/// `filler`, so the other words match no query of these tests.
fn zebra_rule(title: &str, sections: &[(&str, usize)]) -> String {
    let body: String = sections
        .iter()
        .map(|(heading, n)| {
            section(
                2,
                heading,
                &format!("{} {}", "zebra ".repeat(*n), filler(1500)),
            )
        })
        .collect();
    rule(title, "", &body)
}

/// A project with 3 rules that no query of these tests matches, over the share,
/// and the target `requirements/valves`.
fn matching_repo() -> Repo {
    let r = repo("");
    for name in ["a", "b", "c"] {
        r.write(
            &format!("docs/rules/{name}.md"),
            &big_rule(&format!("Rule {}", name.to_uppercase())),
        );
    }
    r.write("docs/requirements/valves.md", &target(0));
    r
}

/// The ids of the sections in the headers of a text output, in order.
fn section_ids(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| l.strip_prefix("<!-- "))
        .filter_map(|l| l.split_once(" h:"))
        .map(|(id, _)| id.to_string())
        .collect()
}

/// The ids of the sections of `matched` in the item of `doc` of the key
/// `short`, or `None` if the item has no such key.
fn matched_ids(json: &str, doc: &str) -> Option<Vec<String>> {
    let part = short_part(json)?;
    // The items of `short` start with `{"id":"<id>","type":"`. The sections of
    // `title_section` and `matched` start with `{"id":"<id>","hash":"`.
    let mut starts: Vec<(usize, &str)> = Vec::new();
    for (at, _) in part.match_indices("{\"id\":\"") {
        let rest = &part[at + "{\"id\":\"".len()..];
        let (id, tail) = rest.split_once('"')?;
        if tail.starts_with(",\"type\":\"") {
            starts.push((at, id));
        }
    }
    let k = starts.iter().position(|(_, id)| *id == doc)?;
    let end = starts.get(k + 1).map_or(part.len(), |s| s.0);
    let item = &part[starts[k].0..end];
    let m = item.find("\"matched\":[")?;
    Some(
        item[m..]
            .split("{\"id\":\"")
            .skip(1)
            .filter_map(|s| s.split_once('"').map(|(id, _)| id.to_string()))
            .collect(),
    )
}

#[test]
fn a_large_matching_rule_shows_its_sections_by_score_and_comes_first() {
    let r = matching_repo();
    // `z` is the last rule in the order of the layers. Its sections: the best
    // match, a weaker match, and no match.
    r.write(
        "docs/rules/z.md",
        &zebra_rule("Rule Z", &[("Gamma", 0), ("Beta", 1), ("Alpha", 4)]),
    );
    r.commit("x");
    let plain = ctx(&r, &["requirements/valves"]);
    assert_eq!(ids(&plain), ["rules/a", "rules/b", "rules/c", "rules/z"]);
    let out = ctx(&r, &["requirements/valves", "--query", "zebra"]);
    // The rule that matches comes first, with its read line. The other short
    // entries follow in the order of the layers.
    assert_eq!(
        ids(&out),
        ["rules/z", "rules/a", "rules/b", "rules/c"],
        "{out}"
    );
    assert!(out.contains(&read_line("rules/z")), "{out}");
    // Its sections that match, by score: Alpha has more matches than Beta. The
    // section Gamma has no match, so it is not there.
    let sections = section_ids(&out);
    let alpha = sections
        .iter()
        .position(|s| s == "rules/z#alpha")
        .unwrap_or_else(|| panic!("{out}"));
    let beta = sections
        .iter()
        .position(|s| s == "rules/z#beta")
        .unwrap_or_else(|| panic!("{out}"));
    assert!(alpha < beta, "{out}");
    assert!(!sections.contains(&"rules/z#gamma".to_string()), "{out}");
    // They are inside its entry: after its id line, before the next entry.
    let at = |needle: &str| {
        out.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {out}"))
    };
    assert!(at("- `rules/z` rule") < at("<!-- rules/z#alpha"), "{out}");
    assert!(at("<!-- rules/z#beta") < at("- `rules/a` rule"), "{out}");
    // Each has its header line and its text, and an empty line.
    assert!(
        out.contains("## Alpha\n\nzebra zebra zebra zebra  word"),
        "{out}"
    );
    let json = ctx(&r, &["requirements/valves", "--query", "zebra", "--json"]);
    assert_eq!(
        short_ids_json(&json),
        ["rules/z", "rules/a", "rules/b", "rules/c"]
    );
    assert_eq!(
        matched_ids(&json, "rules/z"),
        Some(vec![
            "rules/z#alpha".to_string(),
            "rules/z#beta".to_string()
        ]),
        "{json}"
    );
    for other in ["rules/a", "rules/b", "rules/c"] {
        assert_eq!(matched_ids(&json, other), None, "{other}: {json}");
    }
    // `used` counts each section with its header line. The counts `sections in
    // full` and `listed` of the first line do not count them.
    let none = ctx(&r, &["requirements/valves", "--query", "nothingmatches"]);
    let counts = |text: &str| {
        let first = text.lines().next().unwrap();
        let at = first.find("); ").unwrap() + 3;
        first[at..].split("; ").next().unwrap().to_string()
    };
    assert_eq!(counts(&out), counts(&none), "{out}");
    let section_chars: usize = ["rules/z#alpha", "rules/z#beta"]
        .iter()
        .map(|id| {
            let at = out.find(&format!("<!-- {id} h:")).unwrap();
            // The text of a section has no empty line, so the section ends at
            // the next header or the next id line.
            let rest = &out[at + 1..];
            let end = ["\n\n<!--", "\n\n- `"]
                .iter()
                .filter_map(|m| rest.find(m))
                .min()
                .unwrap();
            rest[..end].chars().count()
        })
        .sum();
    assert!(
        used_of_text(&out) >= used_of_text(&none) + section_chars,
        "{out}"
    );
}

#[test]
fn the_documents_that_match_pack_in_the_order_of_their_best_score() {
    let r = matching_repo();
    // 2 rules with a section of the same size that the query matches. The
    // better match is later in the order of the layers, and the share has room
    // for 1 of the 2 sections after the lines.
    r.write(
        "docs/rules/y.md",
        &zebra_rule("Rule Y", &[("Alpha", 1), ("Beta", 0), ("Gamma", 0)]),
    );
    r.write(
        "docs/rules/z.md",
        &zebra_rule("Rule Z", &[("Alpha", 6), ("Beta", 0), ("Gamma", 0)]),
    );
    r.commit("x");
    let out = ctx(
        &r,
        &[
            "requirements/valves",
            "--query",
            "zebra",
            "--budget",
            "5000",
        ],
    );
    let order = ids(&out);
    assert_eq!(order[0], "rules/z", "{out}");
    assert!(
        section_ids(&out).contains(&"rules/z#alpha".to_string()),
        "{out}"
    );
    // A tie in the score keeps the order of the layers.
    let json = ctx(
        &r,
        &[
            "requirements/valves",
            "--query",
            "zebra",
            "--budget",
            "5000",
            "--json",
        ],
    );
    assert!(
        short_ids_json(&json).starts_with(&["rules/z".to_string()]),
        "{json}"
    );
}

#[test]
fn a_section_that_does_not_fit_is_not_there_and_a_later_one_can_fit() {
    let r = matching_repo();
    // The best section is large and does not fit in the share. The weaker
    // section is small, and it fits.
    let huge = format!("zebra zebra zebra zebra {}", filler(9000));
    let small = "zebra stays small.";
    r.write(
        "docs/rules/z.md",
        &rule(
            "Rule Z",
            "",
            &(section(2, "Huge", &huge) + &section(2, "Small", small)),
        ),
    );
    r.commit("x");
    let out = ctx(&r, &["requirements/valves", "--query", "zebra"]);
    assert!(out.contains(small), "{out}");
    assert!(
        section_ids(&out).contains(&"rules/z#small".to_string()),
        "{out}"
    );
    assert!(
        !section_ids(&out).contains(&"rules/z#huge".to_string()),
        "{out}"
    );
}

#[test]
fn the_sections_that_match_stay_inside_the_share() {
    let r = matching_repo();
    // 6 sections of 1,500 characters that match: the share holds some of them.
    r.write(
        "docs/rules/z.md",
        &zebra_rule(
            "Rule Z",
            &[
                ("A1", 3),
                ("A2", 3),
                ("A3", 3),
                ("A4", 3),
                ("A5", 3),
                ("A6", 3),
            ],
        ),
    );
    r.commit("x");
    let share = share(&r);
    let out = ctx(&r, &["--path", "src/none.py", "--query", "zebra"]);
    let json = ctx(&r, &["--path", "src/none.py", "--query", "zebra", "--json"]);
    let shown = section_ids(&out).len();
    assert!((1..6).contains(&shown), "{shown}: {out}");
    // The tier uses the share, and its id lines and read lines can pass it.
    let lines: usize = id_lines(&out)
        .iter()
        .map(|l| l.chars().count() + 1)
        .sum::<usize>()
        + out.matches("not the text").count() * 60;
    assert!(num(&json, "used") <= share.max(lines) + 100, "{json}");
}

#[test]
fn a_section_that_a_convention_names_is_not_a_match() {
    let r = repo("[conventions]\nrequirements = [\"docs/rules/z.md#alpha\"]\n\n");
    for name in ["a", "b", "c"] {
        r.write(
            &format!("docs/rules/{name}.md"),
            &big_rule(&format!("Rule {}", name.to_uppercase())),
        );
    }
    // The only section that matches is the section of the convention. Without
    // it, the rule is still over the share.
    r.write(
        "docs/rules/z.md",
        &(zebra_rule("Rule Z", &[("Alpha", 4)])
            + &section(2, "Beta", &filler(2500))
            + &section(2, "Gamma", &filler(2500))),
    );
    r.write("docs/requirements/valves.md", &target(0));
    r.commit("x");
    let out = ctx(&r, &["requirements/valves", "--query", "zebra"]);
    // The section is in the output once, as a convention, and the rule is
    // where it was in the order of the layers.
    let count = section_ids(&out)
        .iter()
        .filter(|s| *s == "rules/z#alpha")
        .count();
    assert_eq!(count, 1, "{out}");
    assert!(
        out.contains("rules/z#alpha h:") && out.contains(" convention -->"),
        "{out}"
    );
    assert_eq!(
        ids(&out).last().map(String::as_str),
        Some("rules/z"),
        "{out}"
    );
    let json = ctx(&r, &["requirements/valves", "--query", "zebra", "--json"]);
    assert_eq!(matched_ids(&json, "rules/z"), None, "{json}");
}

#[test]
fn no_query_means_that_no_document_matches() {
    let r = matching_repo();
    r.write(
        "docs/rules/z.md",
        &zebra_rule("Rule Z", &[("Alpha", 4), ("Beta", 1), ("Gamma", 0)]),
    );
    r.commit("x");
    // With no query, and with a query that has no term (words of a function
    // list only), nothing matches: the output is the output of before.
    let plain = ctx(&r, &["requirements/valves"]);
    let words = ctx(&r, &["requirements/valves", "--query", "the of a"]);
    assert_eq!(
        ids(&plain),
        ["rules/a", "rules/b", "rules/c", "rules/z"],
        "{plain}"
    );
    assert_eq!(ids(&words), ids(&plain), "{words}");
    assert!(!plain.contains("zebra"), "{plain}");
    assert!(!words.contains("zebra"), "{words}");
    for args in [
        vec!["requirements/valves", "--json"],
        vec!["requirements/valves", "--query", "the of a", "--json"],
    ] {
        let json = ctx(&r, &args);
        assert!(!json.contains("\"matched\""), "{args:?}: {json}");
    }
}

#[test]
fn the_key_matched_is_there_only_for_an_entry_with_a_match() {
    let r = matching_repo();
    r.write(
        "docs/rules/z.md",
        &zebra_rule("Rule Z", &[("Alpha", 4), ("Beta", 1), ("Gamma", 0)]),
    );
    r.commit("x");
    let json = ctx(&r, &["requirements/valves", "--query", "zebra", "--json"]);
    assert_eq!(json.matches("\"matched\":[").count(), 1, "{json}");
    let part = short_part(&json).unwrap();
    // The key is after `title_section` in the item.
    let at = part.find("\"title_section\":").unwrap();
    assert!(part.find("\"matched\":[").unwrap() > at, "{part}");
    // The id, hash, chars and text of a section.
    let m = &part[part.find("\"matched\":[").unwrap()..];
    for key in ["\"id\":", "\"hash\":", "\"chars\":", "\"text\":"] {
        assert!(m.contains(key), "{key}: {m}");
    }
    // A request with a code path has the same form.
    let json = ctx(&r, &["--path", "src/none.py", "--query", "zebra", "--json"]);
    assert_eq!(json.matches("\"matched\":[").count(), 1, "{json}");
}

#[test]
fn a_matching_rule_that_fits_in_the_room_of_the_share_is_in_full() {
    let r = matching_repo();
    // 4 sections of about 250 characters: the full text fits after the lines.
    r.write(
        "docs/rules/z.md",
        &rule(
            "Rule Z",
            "",
            &(section(2, "Alpha", &format!("zebra {}", filler(200)))
                + &section(2, "Beta", &filler(200))),
        ),
    );
    r.commit("x");
    // No query: the rule is a short entry or in full by step 5, as before.
    let out = ctx(&r, &["requirements/valves", "--query", "zebra"]);
    assert!(!ids(&out).contains(&"rules/z".to_string()), "{out}");
    assert!(
        section_ids(&out).contains(&"rules/z#alpha".to_string()),
        "{out}"
    );
    assert!(
        section_ids(&out).contains(&"rules/z#beta".to_string()),
        "{out}"
    );
    assert!(!out.contains(&read_line("rules/z")), "{out}");
    let json = ctx(&r, &["requirements/valves", "--query", "zebra", "--json"]);
    assert!(
        !short_ids_json(&json).contains(&"rules/z".to_string()),
        "{json}"
    );
    assert!(json.contains("\"doc\":\"rules/z\""), "{json}");
}

#[test]
fn zero_always_served_documents_give_no_block() {
    let r = repo("");
    r.write("docs/requirements/valves.md", &target(2));
    // A rule that no request of these tests reaches.
    r.write(
        "docs/rules/pumps-only.md",
        &format!(
            "---\nstatus: active\napplies-to: [\"src/pumps/**\"]\n---\n# Pumps only\n{}",
            section(2, "Pumps", &filler(6000))
        ),
    );
    r.commit("x");
    for budget in ["0", "300", "8000"] {
        for args in [
            vec!["requirements/valves"],
            vec!["--path", "src/x.py"],
            vec!["requirements/valves", "--query", "valve"],
        ] {
            let mut all = args.clone();
            all.extend(["--budget", budget]);
            let out = ctx(&r, &all);
            assert!(!out.contains(MARK), "{all:?}: {out}");
            all.push("--json");
            let json = ctx(&r, &all);
            assert!(!json.contains("\"short\""), "{all:?}: {json}");
        }
    }
}

// A document that `[conventions]` names as a whole, and the markup of a title.

/// A project in which `[conventions]` names `rules/style` for `requirements`
/// documents, and the target is a requirements document.
fn convention_repo() -> Repo {
    let r = repo("[conventions]\nrequirements = [\"rules/style\"]\n\n");
    r.write(
        "docs/rules/style.md",
        "---\nstatus: active\n---\n# Style\n\nKeep names short.\n\n## Names\n\nA name has no unit.\n",
    );
    r.write(
        "docs/requirements/valves.md",
        "---\nstatus: active\n---\n# Valves\n\n## Requirements\n\n- **close**: The controller SHALL close the valve.\n",
    );
    r.commit("base");
    r
}

/// The headers of the sections in a text output, as `<id> h:<hash>`.
fn headers(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| l.strip_prefix("<!-- "))
        .filter(|l| l.contains(" h:"))
        .map(|l| l.split(" h:").next().unwrap().to_string())
        .collect()
}

#[test]
fn a_rule_that_a_convention_names_as_a_whole_is_in_the_output_at_each_budget() {
    let r = convention_repo();
    for budget in 0..=120 {
        let out = ctx(
            &r,
            &["requirements/valves", "--budget", &budget.to_string()],
        );
        assert!(in_text(&out, "rules/style"), "{budget}: {out}");
        let json = ctx(
            &r,
            &[
                "requirements/valves",
                "--budget",
                &budget.to_string(),
                "--json",
            ],
        );
        assert!(in_json(&json, "rules/style"), "{budget}: {json}");
    }
}

#[test]
fn a_rule_that_a_convention_names_is_in_the_output_once_when_it_fits() {
    let r = convention_repo();
    let out = ctx(&r, &["requirements/valves"]);
    let heads = headers(&out);
    for id in ["rules/style#style", "rules/style#names"] {
        assert_eq!(
            heads.iter().filter(|h| h.starts_with(id)).count(),
            1,
            "{out}"
        );
    }
    assert!(ids(&out).is_empty(), "{out}");
}

#[test]
fn rules_and_a_top_file_that_conventions_name_are_never_dropped_or_printed_twice() {
    let r = repo("[conventions]\nrequirements = [\"rules/r1\", \"rules/r3\", \"terms\"]\n\n");
    for i in 0..5 {
        r.write(
            &format!("docs/rules/r{i}.md"),
            &rule(
                &format!("Rule {i}"),
                "Keep it short.",
                &section(2, "Names", &filler(200)),
            ),
        );
    }
    r.write("docs/terms.md", &top_file("Terms", "\nA word is a word.\n"));
    r.write("docs/requirements/valves.md", &target(3));
    r.commit("base");
    for budget in (0..=400).step_by(7) {
        for query in [None, Some("valve")] {
            let b = budget.to_string();
            let mut args = vec!["requirements/valves", "--budget", &b];
            if let Some(q) = query {
                args.extend(["--query", q]);
            }
            let out = ctx(&r, &args);
            for doc in [
                "rules/r0", "rules/r1", "rules/r2", "rules/r3", "rules/r4", "terms",
            ] {
                assert!(in_text(&out, doc), "{budget} {query:?} {doc}: {out}");
            }
            let heads = headers(&out);
            let mut sorted = heads.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(heads.len(), sorted.len(), "{budget} {query:?}: {out}");
        }
    }
}

#[test]
fn a_title_with_markup_and_no_text_below_it_has_no_title_section() {
    for title in [
        "Title with `code`",
        "Title with a [link](https://example.org/a)",
        "Title with **bold** words",
        "Title with closing hashes ##",
    ] {
        let r = repo("");
        r.write(
            "docs/rules/marked.md",
            &rule(
                title,
                "",
                &(section(2, "Alpha", &filler(2500)) + &section(2, "Beta", &filler(2500))),
            ),
        );
        r.write("docs/requirements/valves.md", &target(1));
        r.commit("base");
        let json = ctx(&r, &["requirements/valves", "--json"]);
        let part = short_part(&json).unwrap_or_else(|| panic!("no short entry: {json}"));
        assert!(part.contains("\"title_section\":null"), "{title}: {part}");
        let out = ctx(&r, &["requirements/valves"]);
        assert!(!out.contains("<!-- rules/marked#title"), "{title}: {out}");
    }
}

// A rule that has an id line has no section of its own in the output.

/// A rule file with a title of `title` characters `H`, then `words` words, and
/// the extra text `more`.
fn plain_rule(title: &str, words: usize, more: &str) -> String {
    format!(
        "---\nstatus: active\n---\n# {title}\n\n{}{more}",
        "word ".repeat(words)
    )
}

fn three_named_rules() -> Repo {
    let r = repo("[conventions]\nrequirements = [\"rules/r0\", \"rules/r1\", \"rules/r2\"]\n\n");
    r.write("docs/rules/r0.md", &plain_rule(&"H".repeat(38), 35, ""));
    r.write(
        "docs/rules/r1.md",
        &plain_rule(
            &"H".repeat(24),
            39,
            &format!("\n\n## {}\n\n{}", "S".repeat(41), "w ".repeat(19)),
        ),
    );
    r.write("docs/rules/r2.md", &plain_rule("HHHHH", 39, ""));
    r.write(
        "docs/requirements/valves.md",
        "---\nstatus: active\n---\n# V\n\n## Requirements\n\n- **close**: The controller SHALL close.\n",
    );
    r.commit("base");
    r
}

/// The documents with an id line in a text output that also have a section
/// header in it.
fn id_and_section(out: &str) -> Vec<String> {
    ids(out)
        .into_iter()
        .filter(|id| {
            out.lines().any(|l| {
                l.starts_with(&format!("<!-- {id}#")) || l.starts_with(&format!("- `{id}#"))
            })
        })
        .collect()
}

#[test]
fn a_rule_with_an_id_line_has_no_section_of_its_own_in_the_output() {
    let r = three_named_rules();
    for budget in [300, 250, 350, 400] {
        let b = budget.to_string();
        let out = ctx(&r, &["requirements/valves", "--budget", &b]);
        assert!(id_and_section(&out).is_empty(), "{budget}: {out}");
        for doc in ["rules/r0", "rules/r1", "rules/r2"] {
            assert!(in_text(&out, doc), "{budget} {doc}: {out}");
        }
        let json = ctx(&r, &["requirements/valves", "--budget", &b, "--json"]);
        for id in short_ids_json(&json) {
            assert!(
                !json.contains(&format!("\"doc\":\"{id}\"")),
                "{budget} {id}: {json}"
            );
        }
    }
}

#[test]
fn a_title_of_2_lines_a_comment_or_a_rule_line_has_no_title_section() {
    let body = section(2, "Alpha", &filler(2500)) + &section(2, "Beta", &filler(2500));
    for (name, below) in [
        ("setext", ""),
        ("comment", "\n<!-- x -->\n"),
        ("rule line", "\n---\n"),
    ] {
        let r = repo("");
        let head = if name == "setext" {
            "---\nstatus: active\n---\nT one\nT two\n===\n".to_string()
        } else {
            format!("---\nstatus: active\n---\n# T one\n{below}")
        };
        r.write("docs/rules/marked.md", &format!("{head}{body}"));
        r.write("docs/rules/other.md", &big_rule("Other"));
        r.write("docs/requirements/valves.md", &target(1));
        r.commit("base");
        let json = ctx(&r, &["requirements/valves", "--json"]);
        let part = short_part(&json).unwrap_or_else(|| panic!("no short entry: {json}"));
        assert!(part.contains("\"id\":\"rules/marked\""), "{name}: {part}");
        assert!(!part.contains("\"title_section\":{"), "{name}: {part}");
        let out = ctx(&r, &["requirements/valves"]);
        assert!(!out.contains("<!-- rules/marked#"), "{name}: {out}");
    }
}

#[test]
fn a_title_of_2_lines_with_text_below_it_has_a_title_section() {
    let r = repo("");
    let body = section(2, "Alpha", &filler(2500)) + &section(2, "Beta", &filler(2500));
    r.write(
        "docs/rules/marked.md",
        &format!("---\nstatus: active\n---\nT one\nT two\n===\n\nA text.\n{body}"),
    );
    r.write("docs/rules/other.md", &big_rule("Other"));
    r.write("docs/requirements/valves.md", &target(1));
    r.commit("base");
    let json = ctx(&r, &["requirements/valves", "--json"]);
    let part = short_part(&json).unwrap_or_else(|| panic!("no short entry: {json}"));
    assert!(part.contains("\"title_section\":{"), "{part}");
}

// --- the read line quotes an id that needs it (ADR 0053, amendment of 2026-12-17)

/// Ids of the fixture `quoting_repo`, each with the read line that it must
/// have. An id of only `A-Za-z0-9._/#:@+-` has the line of before.
const QUOTED: [(&str, &str); 6] = [
    (
        "rules/plain-1.0",
        "  not the text: read it with `spec-dna show rules/plain-1.0`\n",
    ),
    (
        "rules/a b",
        "  not the text: read it with `spec-dna show 'rules/a b'`\n",
    ),
    (
        "rules/a`b",
        "  not the text: read it with ``spec-dna show 'rules/a`b'``\n",
    ),
    (
        "rules/a``b",
        "  not the text: read it with ```spec-dna show 'rules/a``b'```\n",
    ),
    (
        "rules/a'b",
        "  not the text: read it with `spec-dna show 'rules/a'\\''b'`\n",
    ),
    (
        "rules/a$b",
        "  not the text: read it with `spec-dna show 'rules/a$b'`\n",
    ),
];

/// A repository with a rule of about 5,000 characters for each id of `ids`, so
/// the first tier is over the share, and a requirements document.
fn quoting_repo(ids: &[&str]) -> Repo {
    let r = repo("");
    for id in ids {
        r.write(&format!("docs/{id}.md"), &big_rule("Big"));
    }
    r.write("docs/requirements/valves.md", &target(1));
    r.commit("x");
    r
}

/// The 2 forms that have the read line: a target and a search.
const READ_FORMS: [&[&str]; 2] = [&["requirements/valves"], &["--query", "zebra"]];

#[test]
fn the_read_line_quotes_an_id_that_needs_it() {
    let ids: Vec<&str> = QUOTED.iter().map(|q| q.0).collect();
    let r = quoting_repo(&ids);
    for args in READ_FORMS {
        let out = ctx(&r, args);
        for (id, line) in QUOTED {
            assert!(out.contains(line), "{args:?} {id}: {out}");
        }
        let n = out.matches("  not the text: read it with ").count();
        assert_eq!(n, QUOTED.len(), "{args:?}: {out}");
    }
}

/// The text of the code span of a read line: the command, with no backticks
/// around it. The span has 1 backtick more than the longest run in the id.
fn command_of(line: &str) -> String {
    let span = line
        .strip_prefix("  not the text: read it with ")
        .and_then(|l| l.strip_suffix('\n'))
        .expect("a read line");
    let n = span.chars().take_while(|&c| c == '`').count();
    assert!(n >= 1, "{span}");
    assert!(span.ends_with(&"`".repeat(n)), "{span}");
    let inner = &span[n..span.len() - n];
    assert!(!inner.starts_with('`') && !inner.ends_with('`'), "{span}");
    inner.to_string()
}

#[test]
fn a_shell_runs_the_command_of_each_read_line_and_gets_the_document() {
    let ids: Vec<&str> = QUOTED.iter().map(|q| q.0).collect();
    let r = quoting_repo(&ids);
    let bin_dir = Path::new(common::BIN).parent().unwrap();
    let path = format!(
        "{}:{}",
        bin_dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    for args in READ_FORMS {
        let out = ctx(&r, args);
        for (id, line) in QUOTED {
            // The line is in the output: the other test proves its exact text.
            assert!(out.contains(line), "{args:?} {id}: {out}");
            let cmd = command_of(line);
            let got = std::process::Command::new("sh")
                .arg("-c")
                .arg(&cmd)
                .current_dir(&r.dir)
                .env("PATH", &path)
                .env("SPEC_DNA_VERSIONS", r.dir.join(".no-versions"))
                .env_remove("SPEC_DNA_DISPATCHED")
                .output()
                .expect("sh runs");
            let err = String::from_utf8_lossy(&got.stderr);
            assert!(got.status.success(), "{args:?} {id}: {cmd}: {err}");
            let (_, want, _) = r.run(&["show", id]);
            assert!(!want.is_empty(), "{id}");
            assert_eq!(String::from_utf8_lossy(&got.stdout), want, "{id}: {cmd}");
        }
    }
}

#[test]
fn the_cost_of_a_quoted_read_line_is_in_used() {
    let plain = [
        "rules/p1", "rules/p2", "rules/p3", "rules/p4", "rules/p5", "rules/p6",
    ];
    let quoted: Vec<&str> = QUOTED.iter().map(|q| q.0).collect();
    let (a, b) = (quoting_repo(&plain), quoting_repo(&quoted));
    for args in READ_FORMS {
        let slack = |r: &Repo| {
            let out = ctx(r, args);
            let body = out.split_once('\n').unwrap().1;
            (body.chars().count() as i64) - (used_of_text(&out) as i64)
        };
        assert_eq!(slack(&a), slack(&b), "{args:?}");
    }
}

#[test]
fn an_id_that_show_cannot_find_keeps_its_unquoted_read_line() {
    // `#` and `@` with hex digits at the end. The other 2 shapes, `:` with no `/`
    // before it and `-` at the start, have a unit test of `read_line`: a top
    // file of the fixture cannot have such an id.
    let ids = ["rules/a#b", "rules/x@abcdef12"];
    let r = repo("");
    let big = top_file(
        "Big",
        &(section(2, "Alpha", &filler(2500)) + &section(2, "Beta", &filler(2500))),
    );
    for id in ids {
        r.write(&format!("docs/{id}.md"), &big);
    }
    r.write("docs/requirements/valves.md", &target(1));
    r.commit("x");
    for args in READ_FORMS {
        let out = ctx(&r, args);
        for id in ids {
            assert!(out.contains(&read_line(id)), "{args:?} {id}: {out}");
        }
    }
}

// --- the empty line of a short entry (ADR 0053, amendment of 2026-12-17) -------

/// The text between the line `MARK` and the header of the target, with the
/// hash of each header line replaced by `H`.
fn short_block(out: &str) -> String {
    let at = out.find(MARK).expect("the line above the short entries");
    let end = out.find("<!-- requirements/valves#").expect("the target");
    let mut block = String::new();
    for line in out[at..end].split_inclusive('\n') {
        match line.find(" h:") {
            Some(i) if line.starts_with("<!--") => {
                block.push_str(&line[..i]);
                block.push_str(" h:H");
                block.push_str(&line[i + " h:".len() + 16..]);
            }
            _ => block.push_str(line),
        }
    }
    block
}

/// The first tier of the tests of the empty line: 3 rules, each over the share
/// with its sections. `Intro` has text below its title, `Match` has a section
/// with the word `zebra`, and `Plain` has neither.
fn empty_line_repo() -> Repo {
    let r = repo("");
    r.write(
        "docs/rules/b-intro.md",
        &rule(
            "Intro",
            "The intro text.",
            &section(2, "Detail", &filler(2500)),
        ),
    );
    r.write(
        "docs/rules/c-match.md",
        &rule(
            "Match",
            "",
            &(section(2, "Alpha", &filler(2500)) + &section(2, "Zebra", "The zebra graze here.")),
        ),
    );
    r.write(
        "docs/rules/d-plain.md",
        &rule("Plain", "", &section(2, "Beta", &filler(2500))),
    );
    r.write("docs/requirements/valves.md", &target(0));
    r.commit("x");
    r
}

#[test]
fn only_a_short_entry_with_no_section_has_an_empty_line_after_its_lines() {
    let r = empty_line_repo();
    // A budget that leaves room for a title section, and not for a full text.
    let budget = ["--budget", "1200"];
    let mut args = vec!["requirements/valves"];
    args.extend(budget);
    let out = short_block(&ctx(&r, &args));
    let lines: Vec<&str> = out.lines().collect();
    // The entry of `Intro`: its lines, then its title section. The empty line
    // is the end of the section, so it is only 1.
    let intro = lines
        .iter()
        .position(|l| l.starts_with("- `rules/b-intro`"))
        .expect("the entry of Intro");
    assert!(lines[intro + 1].starts_with("  not the text:"), "{out}");
    assert_eq!(lines[intro + 2], "  sections: Detail", "{out}");
    assert!(
        lines[intro + 3].starts_with("<!-- rules/b-intro#intro h:H "),
        "{out}"
    );
    assert_eq!(
        &lines[intro + 4..intro + 7],
        ["# Intro", "", "The intro text."]
    );
    assert_eq!(lines[intro + 7], "", "{out}");
    // The entry of `Match`: no section, so 1 empty line right after its lines.
    let plain = lines
        .iter()
        .position(|l| l.starts_with("- `rules/c-match`"))
        .expect("the entry of Match");
    assert_eq!(plain, intro + 8, "{out}");
    assert_eq!(lines[plain + 2], "  sections: Alpha; Zebra", "{out}");
    assert_eq!(lines[plain + 3], "", "{out}");
    assert!(lines[plain + 4].starts_with("- `rules/d-plain`"), "{out}");
    assert_eq!(lines[plain + 6], "  sections: Beta", "{out}");
    assert_eq!(lines[plain + 7], "", "{out}");
    assert_eq!(lines.len(), plain + 8, "{out}");
}

#[test]
fn a_short_entry_with_sections_that_match_has_no_empty_line_before_them() {
    let r = empty_line_repo();
    let out = short_block(&ctx(
        &r,
        &[
            "requirements/valves",
            "--budget",
            "1200",
            "--query",
            "zebra",
        ],
    ));
    let lines: Vec<&str> = out.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.starts_with("- `rules/c-match`"))
        .expect("the entry of Match");
    assert_eq!(lines[at + 2], "  sections: Alpha; Zebra", "{out}");
    // The section follows the lines with no empty line, and an empty line ends it.
    assert!(
        lines[at + 3].starts_with("<!-- rules/c-match#zebra h:H "),
        "{out}"
    );
    assert_eq!(
        &lines[at + 4..at + 8],
        ["## Zebra", "", "The zebra graze here.", ""],
        "{out}"
    );
    // The next entry, which has no section, has its own empty line after it.
    assert!(lines[at + 8].starts_with("- `rules/b-intro`"), "{out}");
}

// --- the sections that a request selects (rules of `short-entry-sections`) -----

/// A document of about 5,000 characters, so its full text is over the share.
/// Its small section `Housing` has `housing`, a text that can cite a path.
fn pumpish(front: &str, housing: &str) -> String {
    format!(
        "{front}# Pump\n\nThe pump words.\n{}{}{}",
        section(2, "Alpha", &filler(2500)),
        section(2, "Beta", &filler(2500)),
        section(2, "Housing", housing),
    )
}

const TOP_FRONT: &str = "---\napplies-to: [\"**\"]\n---\n";
const RULE_FRONT: &str = "---\nstatus: active\n---\n";

/// A top file and a rule: the path of the file, its front matter and its id.
const PUMPISH: [(&str, &str, &str); 2] = [
    ("docs/terms.md", TOP_FRONT, "terms"),
    ("docs/rules/pump.md", RULE_FRONT, "rules/pump"),
];

const CITING: &str = "The code in `src/pump.py` keeps the housing closed.";

fn pumpish_repo(path: &str, front: &str, housing: &str) -> Repo {
    let r = repo("");
    r.write("src/pump.py", "def pump():\n    pass\n");
    r.write(path, &pumpish(front, housing));
    r.commit("x");
    r
}

#[test]
fn a_section_that_cites_the_path_stays_out_of_the_short_entry() {
    for (path, front, id) in PUMPISH {
        let r = pumpish_repo(path, front, CITING);
        let out = ctx(&r, &["--path", "src/pump.py"]);
        // The document is a short entry with its title section, and the section
        // that cites the path is in the output with its text.
        assert_eq!(ids(&out), [id], "{id}: {out}");
        assert_eq!(
            section_ids(&out),
            [format!("{id}#pump"), format!("{id}#housing")],
            "{id}: {out}"
        );
        assert_eq!(out.matches(CITING).count(), 1, "{id}: {out}");
        // The first line counts the section.
        assert!(out.contains("1 sections in full"), "{id}: {out}");
        let json = ctx(&r, &["--path", "src/pump.py", "--json"]);
        assert!(json.contains(&format!("\"doc\":\"{id}\"")), "{id}: {json}");
        assert!(short_ids_json(&json).contains(&id.to_string()), "{json}");
    }
}

#[test]
fn a_section_that_does_not_cite_the_path_is_not_selected() {
    for (path, front, id) in PUMPISH {
        let r = pumpish_repo(path, front, CITING);
        let out = ctx(&r, &["--path", "src/other.py"]);
        assert_eq!(ids(&out), [id], "{id}: {out}");
        assert_eq!(section_ids(&out), [format!("{id}#pump")], "{id}: {out}");
        assert!(!out.contains(CITING), "{id}: {out}");
    }
}

#[test]
fn a_selected_section_is_never_cut_and_the_entry_stays_at_budget_0() {
    for (path, front, id) in PUMPISH {
        let r = pumpish_repo(path, front, CITING);
        let out = ctx(&r, &["--path", "src/pump.py", "--budget", "0"]);
        assert_eq!(ids(&out), [id], "{id}: {out}");
        // The section is a stub line or absent, and never a part of its text.
        assert!(!out.contains("keeps the housing"), "{id}: {out}");
    }
}

#[test]
fn the_title_section_is_served_once_when_it_cites_the_path() {
    let r = repo("");
    r.write("src/pump.py", "def pump():\n    pass\n");
    let text = format!(
        "{TOP_FRONT}# Terms\n\nThe words of `src/pump.py`.\n{}{}",
        section(2, "Alpha", &filler(2500)),
        section(2, "Beta", &filler(2500)),
    );
    r.write("docs/terms.md", &text);
    r.commit("x");
    let out = ctx(&r, &["--path", "src/pump.py"]);
    assert_eq!(ids(&out), ["terms"], "{out}");
    assert_eq!(
        out.matches("The words of `src/pump.py`.").count(),
        1,
        "{out}"
    );
}

#[test]
fn a_section_that_matches_the_query_and_cites_the_path_is_served_once() {
    for (path, front, id) in PUMPISH {
        let r = pumpish_repo(path, front, CITING);
        let out = ctx(&r, &["--path", "src/pump.py", "--query", "housing closed"]);
        assert_eq!(out.matches(CITING).count(), 1, "{id}: {out}");
        let json = ctx(
            &r,
            &[
                "--path",
                "src/pump.py",
                "--query",
                "housing closed",
                "--json",
            ],
        );
        assert_eq!(json.matches(CITING).count(), 1, "{id}: {json}");
    }
}

#[test]
fn a_depends_on_entry_with_a_section_selects_it_and_one_with_no_section_does_not() {
    for (path, front, id) in PUMPISH {
        let r = repo("");
        r.write(path, &pumpish(front, "The housing stays closed."));
        let valves = |dep: &str| {
            format!(
                "---\nstatus: active\ndepends-on: [{dep}]\n---\n# Valve control\n\n## Requirements\n\n- **close**: The controller SHALL close each valve.\n"
            )
        };
        r.write(
            "docs/requirements/valves.md",
            &valves(&format!("{id}#housing")),
        );
        r.commit("x");
        let out = ctx(&r, &["requirements/valves"]);
        assert_eq!(ids(&out), [id], "{id}: {out}");
        assert_eq!(
            out.matches("The housing stays closed.").count(),
            1,
            "{id}: {out}"
        );
        // A `depends-on` entry with no section selects no section.
        r.write("docs/requirements/valves.md", &valves(id));
        r.commit("y");
        let out = ctx(&r, &["requirements/valves"]);
        assert_eq!(ids(&out), [id], "{id}: {out}");
        assert!(!out.contains("The housing stays closed."), "{id}: {out}");
    }
}

#[test]
fn a_selected_section_packs_after_the_target_and_does_not_take_its_room() {
    for (path, front, id) in PUMPISH {
        let big = format!("{CITING} {}", filler(1500));
        let r = pumpish_repo(path, front, &big);
        r.write(
            "docs/requirements/valve.md",
            &format!(
                "---\nstatus: active\n---\n# Valve\n\n## Requirements\n\n- **close**: The controller SHALL close each valve. {}\n",
                filler(3000)
            ),
        );
        r.commit("y");
        let out = ctx(
            &r,
            &[
                "requirements/valve",
                "--path",
                "src/pump.py",
                "--budget",
                "3800",
            ],
        );
        // The section of the target is in full, as in 0.10.0. The selected
        // section is in full only if the budget leaves room for it.
        assert!(out.contains(&filler(3000)), "{id}: {out}");
        assert_eq!(ids(&out), [id], "{id}: {out}");
    }
}

#[test]
fn a_section_that_cites_only_a_directory_of_the_path_is_selected() {
    let r = repo("");
    r.write("src/pump/a.py", "def a():\n    pass\n");
    r.write(
        "docs/terms.md",
        &pumpish(
            TOP_FRONT,
            "The code in `src/pump/` keeps the housing closed.",
        ),
    );
    r.commit("x");
    let out = ctx(&r, &["--path", "src/pump/a.py"]);
    assert_eq!(ids(&out), ["terms"], "{out}");
    assert!(out.contains("keeps the housing closed."), "{out}");
}

#[test]
fn a_target_that_fills_the_budget_stays_in_full_with_a_depends_on_section() {
    for (path, front, id) in PUMPISH {
        let r = pumpish_repo(path, front, CITING);
        r.write(
            "docs/requirements/valve.md",
            &format!(
                "---\nstatus: active\ndepends-on: [\"{id}#housing\"]\n---\n# Valve\n\n## Requirements\n\n- **close**: The controller SHALL close each valve. {}\n",
                filler(7400)
            ),
        );
        r.commit("y");
        let out = ctx(&r, &["requirements/valve"]);
        // 0.10.0 serves the section of the target in full, and it still does.
        assert!(out.contains(&filler(7400)), "{id}: {out}");
    }
}

#[test]
fn a_selected_section_with_a_query_does_not_take_the_room_of_the_target() {
    for (path, front, id) in PUMPISH {
        let housing = format!("The seal seal seal in `src/pump.py`. {}", filler(4000));
        let r = pumpish_repo(path, front, &housing);
        r.write(
            "docs/requirements/valve.md",
            &format!(
                "---\nstatus: active\n---\n# Valve\n\n## Requirements\n\n- **close**: The seal SHALL close. {}\n",
                filler(3000)
            ),
        );
        r.commit("y");
        let out = ctx(
            &r,
            &[
                "requirements/valve",
                "--path",
                "src/pump.py",
                "--query",
                "seal",
            ],
        );
        assert!(out.contains(&filler(3000)), "{id}: {out}");
    }
}

#[test]
fn a_tier_in_full_and_a_query_rank_the_target_as_before() {
    let r = repo("");
    r.write("src/pump.py", "def pump():\n    pass\n");
    r.write(
        "docs/rules/r.md",
        "---\nstatus: active\napplies-to: [\"**\"]\n---\n# R\n\n## One\n\nThe alpha of `src/pump.py` holds.\n\n## Two\n\nThe beta of the thing holds.\n",
    );
    r.write(
        "docs/requirements/valve.md",
        &format!(
            "---\nstatus: active\n---\n# Valve\n\n## Requirements\n\n### Requirement: First\n\n- **q1**: The alpha SHALL close. {}\n\n### Requirement: Second\n\n- **q2**: The beta SHALL close. {}\n",
            filler(4500),
            filler(4500)
        ),
    );
    r.commit("y");
    let out = ctx(
        &r,
        &[
            "requirements/valve",
            "--path",
            "src/pump.py",
            "--query",
            "alpha beta",
        ],
    );
    // The first tier is in full, so the output is the output of 0.10.0.
    assert!(out.contains("The alpha SHALL close."), "{out}");
    assert!(!out.contains("The beta SHALL close."), "{out}");
}

#[test]
fn a_narrative_section_of_a_rule_with_requirements_is_selected_by_a_citation() {
    let r = repo("");
    r.write("src/pump.py", "def pump():\n    pass\n");
    r.write(
        "docs/rules/pump.md",
        &format!(
            "---\nstatus: active\n---\n# Pump\n\nThe pump words.\n\n## Requirements\n\n- **hold**: The pump SHALL hold. {}\n\n## Why housing\n\n{CITING}\n",
            filler(7000)
        ),
    );
    r.commit("x");
    let out = ctx(&r, &["--path", "src/pump.py"]);
    assert!(out.contains(CITING), "{out}");
    assert!(ids(&out).contains(&"rules/pump".to_string()), "{out}");
}
