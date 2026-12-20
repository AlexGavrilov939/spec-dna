//! Keeps the reference pages true to the binary and its sources.
//!
//! - `docs/commands.md` holds the usage lines of `spec-dna --help`. To write
//!   them again, run `UPDATE_GOLDEN=1 cargo test --test reference`.
//! - `docs/diagnostics.md` has a row for each code of `src/diag.rs`, and no
//!   row for another code.
//! - `docs/config.md` names each key of the schema of `spec-dna.toml`.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

const START: &str = "<!-- usage: start -->\n\n```text\n";
const END: &str = "```\n\n<!-- usage: end -->";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The usage lines of `--help`: the lines of the part `Commands:` that start
/// with 4 spaces and a command name. A description has 8 spaces.
fn usage_lines() -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_spec-dna"))
        .arg("--help")
        .output()
        .expect("the binary runs");
    let help = String::from_utf8(out.stdout).expect("the help is UTF-8");
    let mut lines = String::new();
    let commands = help
        .lines()
        .skip_while(|line| *line != "Commands:")
        .take_while(|line| *line != "Options:");
    for line in commands {
        if let Some(usage) = line.strip_prefix("    ")
            && usage.starts_with(|c: char| c.is_ascii_lowercase())
        {
            lines.push_str(usage);
            lines.push('\n');
        }
    }
    assert!(lines.lines().count() > 40, "the form of --help changed");
    lines
}

#[test]
fn the_commands_page_holds_the_usage_lines_of_the_help() {
    let page = read("docs/commands.md");
    let from = page.find(START).expect("the start of the usage block") + START.len();
    let to = from + page[from..].find(END).expect("the end of the usage block");
    let want = usage_lines();
    if page[from..to] == want {
        return;
    }
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        let new = format!("{}{want}{}", &page[..from], &page[to..]);
        std::fs::write(root().join("docs/commands.md"), new).expect("the page is written");
        return;
    }
    let fix = "run `UPDATE_GOLDEN=1 cargo test --test reference`";
    panic!("docs/commands.md: the usage lines differ from `spec-dna --help`; {fix}");
}

/// The codes that `src/diag.rs` defines, one line `<Name> = "SD123", ...` each.
fn defined_codes() -> BTreeSet<String> {
    read("src/diag.rs")
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.trim().split_once(" = \"")?;
            let code = rest.split_once('"')?.0;
            let is_code = code.len() == 5
                && code.starts_with("SD")
                && code[2..].bytes().all(|b| b.is_ascii_digit());
            (is_code && name.chars().all(|c| c.is_ascii_alphanumeric())).then(|| code.to_string())
        })
        .collect()
}

#[test]
fn the_diagnostics_page_has_one_row_for_each_code() {
    let codes = defined_codes();
    assert!(codes.len() > 100, "the form of src/diag.rs changed");
    let rows: BTreeSet<String> = read("docs/diagnostics.md")
        .lines()
        // A row of a group, such as `| SD905, SD906 |`, is no row of one code.
        .filter_map(|line| line.strip_prefix("| SD")?.split_once(" |"))
        .filter(|(digits, _)| digits.len() == 3 && digits.bytes().all(|b| b.is_ascii_digit()))
        .map(|(digits, _)| format!("SD{digits}"))
        .collect();
    let missing: Vec<&String> = codes.difference(&rows).collect();
    let extra: Vec<&String> = rows.difference(&codes).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "docs/diagnostics.md: codes with no row: {missing:?}; rows with no code: {extra:?}"
    );
}

/// Reads one JSON value at `at`. Each member of an object named `properties` is
/// a key of `spec-dna.toml`, and the function adds its name to `keys`.
fn walk(text: &[u8], at: &mut usize, parent: &str, keys: &mut BTreeSet<String>) {
    skip_space(text, at);
    match text[*at] {
        b'{' => {
            *at += 1;
            loop {
                skip_space(text, at);
                match text[*at] {
                    b'}' => break,
                    b',' => *at += 1,
                    _ => {
                        let name = string(text, at);
                        skip_space(text, at);
                        assert_eq!(text[*at], b':');
                        *at += 1;
                        if parent == "properties" {
                            keys.insert(name.clone());
                        }
                        // A key with the name `properties` is no list of keys.
                        let child = if parent == "properties" { "" } else { &name };
                        walk(text, at, child, keys);
                    }
                }
            }
            *at += 1;
        }
        b'[' => {
            *at += 1;
            loop {
                skip_space(text, at);
                match text[*at] {
                    b']' => break,
                    b',' => *at += 1,
                    _ => walk(text, at, "", keys),
                }
            }
            *at += 1;
        }
        b'"' => {
            string(text, at);
        }
        _ => {
            while !matches!(text[*at], b',' | b'}' | b']') {
                *at += 1;
            }
        }
    }
}

fn skip_space(text: &[u8], at: &mut usize) {
    while text[*at].is_ascii_whitespace() {
        *at += 1;
    }
}

/// The raw text of the string at `at`, with no decoding: a key has no escape.
fn string(text: &[u8], at: &mut usize) -> String {
    assert_eq!(text[*at], b'"');
    let start = *at + 1;
    let mut end = start;
    while text[end] != b'"' {
        end += if text[end] == b'\\' { 2 } else { 1 };
    }
    *at = end + 1;
    String::from_utf8_lossy(&text[start..end]).into_owned()
}

/// True if `word` is in `text` with no letter, digit, `-` or `_` beside it.
fn has_word(text: &str, word: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    text.match_indices(word).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(part)
            && !text[at + word.len()..].chars().next().is_some_and(part)
    })
}

#[test]
fn the_configuration_page_names_each_key_of_the_schema() {
    let schema = read("schema/spec-dna.schema.json");
    let mut keys = BTreeSet::new();
    walk(schema.as_bytes(), &mut 0, "", &mut keys);
    assert!(keys.len() > 100, "the form of the schema changed");
    // The code of the page: the fenced blocks and the code spans.
    let page = read("docs/config.md");
    let mut code = String::new();
    let mut fenced = false;
    for line in page.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if fenced {
            code.push_str(line);
            code.push('\n');
        } else {
            for span in line.split('`').skip(1).step_by(2) {
                code.push_str(span);
                code.push('\n');
            }
        }
    }
    let missing: Vec<&String> = keys.iter().filter(|key| !has_word(&code, key)).collect();
    assert!(
        missing.is_empty(),
        "docs/config.md does not name these keys of the schema: {missing:?}"
    );
}
