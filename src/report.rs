//! Test reports as evidence (design 0.8.0, D1). This module holds the 2
//! readers of a report: a subset of JUnit XML, and the line format. It also
//! holds the stamp that binds a report to the code tree, and the read of all
//! reports of a project.
//!
//! The XML reader is code of spec-dna with no dependency. It reads UTF-8 only.
//! It never loads an external entity, because a DTD is an error.
//!
//! A report counts as proof only when all these are true: it is readable, the
//! git index does not hold it, it has a stamp, and the stamp names the current
//! code tree and the bytes of the report (`read`).

use crate::config::Config;
use crate::diag::{Code, Diag, Severity};
use crate::glob;
use crate::hash;
use crate::repo::{Fatal, Repo};
use crate::tree;
use std::collections::BTreeSet;
use std::path::Path;

/// The largest report that spec-dna reads.
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;

/// The first line of the line format.
pub const LINES_HEADER: &str = "spec-dna-report 1";

/// The first line of a stamp that spec-dna writes (version 2, design 0.8.2).
pub const STAMP_HEADER: &str = "spec-dna-stamp 2";

/// The first line of a stamp of 0.8.1. 0.8.2 reads it as a plain stamp.
pub const STAMP_HEADER_V1: &str = "spec-dna-stamp 1";

/// The most bytes of the `command` of a stamp of the kind `run`.
pub const COMMAND_MAX: usize = 1024;

/// The result of one test case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Fail,
    Skip,
}

/// One test case of a report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    /// The name of the case, as the runner writes it.
    pub name: String,
    /// The `classname` of a JUnit case.
    pub classname: Option<String>,
    /// The path of the test file, if the runner writes it.
    pub file: Option<String>,
    pub outcome: Outcome,
    /// The report file that holds the case (empty after a plain `parse`).
    pub report: String,
}

/// The format of a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Junit,
    Lines,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Format::Junit => "junit",
            Format::Lines => "lines",
        }
    }
}

/// Detects the format from the first bytes, and reads the cases.
pub fn parse(bytes: &[u8]) -> Result<(Format, Vec<Case>), String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| "the report is not UTF-8 text; spec-dna reads UTF-8 only".to_string())?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let head = text.trim_start();
    if head.is_empty() {
        return Err(
            "the report is empty: the file has no bytes, or white space only; a report is JUnit XML or the line format"
                .to_string(),
        );
    }
    if head.starts_with(LINES_HEADER) {
        Ok((Format::Lines, parse_lines(text)?))
    } else if head.starts_with('<') {
        Ok((Format::Junit, parse_junit(text)?))
    } else {
        Err(format!(
            "unknown format: a report is JUnit XML (it starts with `<`) or the line format (its first line is `{LINES_HEADER}`)"
        ))
    }
}

/// Reads the line format: the header line, then `<pass|fail|skip>`, a tab, a
/// path or `-`, a tab and the name of the case. A blank line and a line that
/// starts with `#` do not count.
fn parse_lines(text: &str) -> Result<Vec<Case>, String> {
    let mut out = Vec::new();
    let mut first = true;
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim_end_matches('\r');
        if first {
            if line.trim() != LINES_HEADER {
                return Err(format!("line 1 must be `{LINES_HEADER}`"));
            }
            first = false;
            continue;
        }
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(3, '\t');
        let (Some(status), Some(path), Some(name)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(format!(
                "line {}: expected `<pass|fail|skip>`, a tab, a path or `-`, a tab and a name",
                i + 1
            ));
        };
        let outcome = match status {
            "pass" => Outcome::Pass,
            "fail" => Outcome::Fail,
            "skip" => Outcome::Skip,
            other => {
                return Err(format!(
                    "line {}: `{other}` is not `pass`, `fail` or `skip`",
                    i + 1
                ));
            }
        };
        if name.is_empty() {
            return Err(format!("line {}: the name of the case is empty", i + 1));
        }
        out.push(Case {
            name: name.to_string(),
            classname: None,
            file: (path != "-" && !path.is_empty()).then(|| path.to_string()),
            outcome,
            report: String::new(),
        });
    }
    if first {
        return Err(format!(
            "the report is empty; line 1 must be `{LINES_HEADER}`"
        ));
    }
    Ok(out)
}

/// An XML attribute list: the pairs of name and decoded value.
type Attrs = Vec<(String, String)>;

fn attr<'a>(attrs: &'a Attrs, name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

/// Decodes the 5 predefined entities and the numeric ones. Any other entity is
/// an error, because the reader has no DTD.
fn decode(raw: &str) -> Result<String, String> {
    if !raw.contains('&') {
        return Ok(raw.to_string());
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 1..];
        let end = tail
            .find(';')
            .ok_or_else(|| "an `&` with no `;`".to_string())?;
        let name = &tail[..end];
        match name {
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "amp" => out.push('&'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                let code = if let Some(h) = name.strip_prefix("#x").or(name.strip_prefix("#X")) {
                    u32::from_str_radix(h, 16).ok()
                } else if let Some(d) = name.strip_prefix('#') {
                    d.parse::<u32>().ok()
                } else {
                    None
                };
                let c = code
                    .and_then(char::from_u32)
                    .ok_or_else(|| format!("the entity `&{name};` is not defined"))?;
                out.push(c);
            }
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// One event of the XML reader.
enum Ev {
    Start(String, Attrs, bool),
    End(String),
}

/// A pull reader of the XML subset. It skips text, comments, CDATA and
/// processing instructions, and it rejects a DTD.
struct Xml<'a> {
    s: &'a str,
    pos: usize,
}

impl<'a> Xml<'a> {
    fn next(&mut self) -> Result<Option<Ev>, String> {
        loop {
            let Some(lt) = self.s[self.pos..].find('<') else {
                return Ok(None);
            };
            self.pos += lt;
            let rest = &self.s[self.pos..];
            if rest.starts_with("<!--") {
                let end = rest
                    .find("-->")
                    .ok_or("a comment is not closed (the file is cut)")?;
                self.pos += end + 3;
            } else if rest.starts_with("<![CDATA[") {
                let end = rest
                    .find("]]>")
                    .ok_or("a CDATA section is not closed (the file is cut)")?;
                self.pos += end + 3;
            } else if rest.starts_with("<?") {
                let end = rest
                    .find("?>")
                    .ok_or("a processing instruction is not closed (the file is cut)")?;
                self.pos += end + 2;
            } else if rest
                .as_bytes()
                .get(..9)
                .is_some_and(|b| b.eq_ignore_ascii_case(b"<!DOCTYPE"))
            {
                return Err("the report has a DTD (`<!DOCTYPE`); spec-dna rejects it".to_string());
            } else if rest.starts_with("<!") {
                return Err("an unknown `<!` construct".to_string());
            } else if let Some(tail) = rest.strip_prefix("</") {
                let end = tail
                    .find('>')
                    .ok_or("an end tag is not closed (the file is cut)")?;
                let name = tail[..end].trim().to_string();
                self.pos += 2 + end + 1;
                return Ok(Some(Ev::End(name)));
            } else {
                return self.start_tag().map(Some);
            }
        }
    }

    fn start_tag(&mut self) -> Result<Ev, String> {
        let bytes = self.s.as_bytes();
        let mut i = self.pos + 1;
        let name_start = i;
        while i < bytes.len() && !matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n' | b'/' | b'>') {
            i += 1;
        }
        let name = self.s[name_start..i].to_string();
        if name.is_empty() {
            return Err("a `<` with no element name".to_string());
        }
        let mut attrs: Attrs = Vec::new();
        loop {
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let Some(&b) = bytes.get(i) else {
                return Err("a start tag is not closed (the file is cut)".to_string());
            };
            if b == b'>' {
                self.pos = i + 1;
                return Ok(Ev::Start(name, attrs, false));
            }
            if b == b'/' {
                if bytes.get(i + 1) != Some(&b'>') {
                    return Err(format!("a `/` in the start tag of `{name}` has no `>`"));
                }
                self.pos = i + 2;
                return Ok(Ev::Start(name, attrs, true));
            }
            let key_start = i;
            while i < bytes.len()
                && !matches!(bytes[i], b'=' | b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/')
            {
                i += 1;
            }
            let key = self.s[key_start..i].to_string();
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if bytes.get(i) != Some(&b'=') {
                return Err(format!("the attribute `{key}` of `{name}` has no value"));
            }
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let quote = match bytes.get(i) {
                Some(&q @ (b'"' | b'\'')) => q,
                _ => return Err(format!("the value of `{key}` has no quote")),
            };
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            if i >= bytes.len() {
                return Err("an attribute value is not closed (the file is cut)".to_string());
            }
            let value = decode(&self.s[val_start..i])?;
            i += 1;
            attrs.push((key, value));
        }
    }
}

/// A `testsuite` that is open: its declared count and the counts that the
/// reader has seen.
struct Suite {
    name: String,
    declared: Option<String>,
    direct: usize,
    nested: usize,
}

/// A `testcase` that is open.
struct Open {
    case: Case,
    failed: bool,
    skipped: bool,
}

/// Reads the JUnit subset: the elements `testsuites`, `testsuite` and
/// `testcase`, the attributes `name`, `classname` and `file`, and the children
/// `failure`, `error`, `skipped`, `flakyFailure`, `flakyError`, `rerunFailure`
/// and `rerunError`. A `testsuite` whose `tests` count is not its number of
/// `testcase` elements is a cut file.
fn parse_junit(text: &str) -> Result<Vec<Case>, String> {
    let mut xml = Xml { s: text, pos: 0 };
    let mut stack: Vec<String> = Vec::new();
    let mut suites: Vec<Suite> = Vec::new();
    let mut open: Option<Open> = None;
    let mut cases: Vec<Case> = Vec::new();
    let mut root_seen = false;
    while let Some(ev) = xml.next()? {
        match ev {
            Ev::Start(name, attrs, empty) => {
                if stack.is_empty() {
                    if root_seen {
                        return Err("more than one root element".to_string());
                    }
                    root_seen = true;
                    if name != "testsuites" && name != "testsuite" {
                        return Err(format!(
                            "the root element is `{name}`, not `testsuites` or `testsuite`"
                        ));
                    }
                }
                match name.as_str() {
                    "testsuite" => suites.push(Suite {
                        name: attr(&attrs, "name").unwrap_or("").to_string(),
                        declared: attr(&attrs, "tests").map(str::to_string),
                        direct: 0,
                        nested: 0,
                    }),
                    "testcase" => {
                        if open.is_some() {
                            return Err("a `testcase` inside a `testcase`: the file is not a report of a runner".to_string());
                        }
                        let case_name = attr(&attrs, "name")
                            .filter(|n| !n.is_empty())
                            .ok_or("a `testcase` has no `name`")?;
                        open = Some(Open {
                            case: Case {
                                name: case_name.to_string(),
                                classname: attr(&attrs, "classname")
                                    .filter(|c| !c.is_empty())
                                    .map(str::to_string),
                                file: attr(&attrs, "file")
                                    .filter(|f| !f.is_empty())
                                    .map(str::to_string),
                                outcome: Outcome::Pass,
                                report: String::new(),
                            },
                            failed: false,
                            skipped: false,
                        });
                        if let Some(s) = suites.last_mut() {
                            s.direct += 1;
                        }
                    }
                    "failure" | "error" | "flakyFailure" | "flakyError" | "rerunFailure"
                    | "rerunError" => {
                        if let Some(o) = open.as_mut() {
                            o.failed = true;
                        }
                    }
                    "skipped" => {
                        if let Some(o) = open.as_mut() {
                            o.skipped = true;
                        }
                    }
                    _ => {}
                }
                if empty {
                    close(&name, &mut suites, &mut open, &mut cases)?;
                } else {
                    stack.push(name);
                }
            }
            Ev::End(name) => {
                match stack.pop() {
                    Some(top) if top == name => {}
                    Some(top) => {
                        return Err(format!(
                            "`</{name}>` closes `<{top}>`: the XML is not well formed"
                        ));
                    }
                    None => return Err(format!("`</{name}>` has no start tag")),
                }
                close(&name, &mut suites, &mut open, &mut cases)?;
            }
        }
    }
    if !stack.is_empty() {
        return Err(format!(
            "the element `{}` is not closed (the file is cut)",
            stack.last().map_or("", String::as_str)
        ));
    }
    if !root_seen {
        return Err("the report has no root element".to_string());
    }
    Ok(cases)
}

/// Handles the end of an element: the end of a case or of a suite.
fn close(
    name: &str,
    suites: &mut Vec<Suite>,
    open: &mut Option<Open>,
    cases: &mut Vec<Case>,
) -> Result<(), String> {
    match name {
        "testcase" => {
            if let Some(mut o) = open.take() {
                o.case.outcome = if o.failed {
                    Outcome::Fail
                } else if o.skipped {
                    Outcome::Skip
                } else {
                    Outcome::Pass
                };
                cases.push(o.case);
            }
        }
        "testsuite" => {
            if let Some(s) = suites.pop() {
                if let Some(d) = &s.declared {
                    let ok = d
                        .trim()
                        .parse::<usize>()
                        .is_ok_and(|n| n == s.direct || n == s.direct + s.nested);
                    if !ok {
                        return Err(format!(
                            "the `testsuite` `{}` declares tests=\"{d}\" and has {} `testcase` element(s): the file is cut or edited",
                            s.name,
                            s.direct + s.nested
                        ));
                    }
                }
                let total = s.direct + s.nested;
                if let Some(parent) = suites.last_mut() {
                    parent.nested += total;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// The kind of a stamp (design 0.8.2, D102 and D103).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `evidence run` wrote it: the exit code of the program and its command.
    Run { exit: i32, command: String },
    /// `evidence stamp` wrote it, or it is a stamp of version 1. `reused` is the
    /// evidence that the report is older than the code tree: `stamp <tree>` or
    /// `file <path>`.
    Plain { reused: Option<String> },
}

/// The stamp of a report: the tree hash, the hash of the report bytes and the
/// kind. A report with a scope (ADR 0060) has the line `scope`: the scope id,
/// and then `tree` is the hash of the scope paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub tree: String,
    pub report: String,
    pub kind: Kind,
    pub scope: Option<String>,
}

/// The hash of the bytes of a report, as 16 hexadecimal digits.
pub fn report_hash(bytes: &[u8]) -> String {
    hash::hex(&hash::hash_bytes(bytes))
}

/// The text of a value that a stamp holds on one line: a control character
/// becomes `?`, and the text is cut to `max` bytes at a character boundary.
fn one_line(text: &str, max: usize) -> String {
    let mut out = String::new();
    for c in text.chars() {
        let c = if c.is_control() { '?' } else { c };
        if out.len() + c.len_utf8() > max {
            break;
        }
        out.push(c);
    }
    out
}

/// The `command` of a stamp: the program and its arguments, with one space
/// between 2 of them.
pub fn command_text(program: &[String]) -> String {
    one_line(&program.join(" "), COMMAND_MAX)
}

fn is_hash(value: &str) -> bool {
    value.len() == 16 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Stamp {
    pub fn render(&self) -> String {
        let mut out = format!(
            "{STAMP_HEADER}\ntree {}\nreport {}\n",
            self.tree, self.report
        );
        if let Some(id) = &self.scope {
            out.push_str(&format!("scope {id}\n"));
        }
        match &self.kind {
            Kind::Run { exit, command } => {
                out.push_str(&format!("kind run\nexit {exit}\ncommand {command}\n"));
            }
            Kind::Plain { reused } => {
                out.push_str("kind plain\n");
                if let Some(r) = reused {
                    out.push_str(&format!("reused {r}\n"));
                }
            }
        }
        out
    }

    pub fn parse(text: &str) -> Result<Stamp, String> {
        let mut lines = text.lines().map(|l| l.trim_end_matches('\r'));
        let v2 = match lines.next() {
            Some(STAMP_HEADER) => true,
            Some(STAMP_HEADER_V1) => false,
            _ => {
                return Err(format!(
                    "line 1 must be `{STAMP_HEADER}` (or `{STAMP_HEADER_V1}`)"
                ));
            }
        };
        let mut tree = None;
        let mut report = None;
        let mut kind = None;
        let mut exit = None;
        let mut command = None;
        let mut reused = None;
        let mut scope = None;
        for line in lines.filter(|l| !l.trim().is_empty()) {
            let (key, value) = line
                .split_once(' ')
                .ok_or_else(|| format!("`{line}` is not `<key> <value>`"))?;
            // Version 1 holds the 2 keys `tree` and `report`, and each other key
            // is unknown. A key of version 2 comes once.
            let slot = match key {
                "tree" => &mut tree,
                "report" => &mut report,
                "kind" if v2 => &mut kind,
                "exit" if v2 => &mut exit,
                "command" if v2 => &mut command,
                "reused" if v2 => &mut reused,
                "scope" if v2 => &mut scope,
                other => return Err(format!("unknown key `{other}`")),
            };
            if v2 && slot.is_some() {
                return Err(format!("the key `{key}` comes more than once"));
            }
            if matches!(key, "tree" | "report" | "scope") && !is_hash(value) {
                return Err(format!("`{value}` is not a hash of 16 hexadecimal digits"));
            }
            *slot = Some(value.to_string());
        }
        let (Some(tree), Some(report)) = (tree, report) else {
            return Err("the stamp needs the lines `tree` and `report`".to_string());
        };
        let kind = match (v2, kind.as_deref()) {
            (false, _) | (true, Some("plain")) => {
                if exit.is_some() || command.is_some() {
                    return Err("a plain stamp has no `exit` and no `command`".to_string());
                }
                if let Some(r) = &reused {
                    let ok = r.strip_prefix("stamp ").is_some_and(is_hash)
                        || r.strip_prefix("file ").is_some_and(|p| !p.is_empty());
                    if !ok {
                        return Err(format!(
                            "`{r}` is not `stamp <hash>` or `file <path>` for the key `reused`"
                        ));
                    }
                }
                Kind::Plain { reused }
            }
            (true, Some("run")) => {
                if reused.is_some() {
                    return Err("a stamp of the kind `run` has no `reused`".to_string());
                }
                let (Some(exit), Some(command)) = (exit, command) else {
                    return Err("a stamp of the kind `run` needs `exit` and `command`".to_string());
                };
                if command.is_empty() {
                    return Err("the key `command` of the stamp is empty".to_string());
                }
                let exit = exit
                    .parse::<i32>()
                    .map_err(|_| format!("`{exit}` is not an integer for the key `exit`"))?;
                Kind::Run { exit, command }
            }
            (true, Some(other)) => {
                return Err(format!(
                    "`{other}` is not `run` or `plain` for the key `kind`"
                ));
            }
            (true, None) => return Err("the stamp needs the line `kind`".to_string()),
        };
        Ok(Stamp {
            tree,
            report,
            kind,
            scope,
        })
    }
}

/// The path of the stamp of a report.
pub fn stamp_path(report: &str) -> String {
    format!("{report}{}", tree::STAMP_SUFFIX)
}

/// Finds the files that `[evidence] reports` matches, from the repository
/// root, on the disk (also the files that git ignores). The result is sorted,
/// with no duplicate, and it has no stamp file. A glob walks the folder of its
/// literal prefix; it follows no link. A folder that does not exist has no
/// file. A folder that exists and that cannot be read is an error: it must not
/// look like a project with no report.
pub fn find(root: &Path, globs: &[String]) -> Result<Vec<String>, String> {
    let mut found: BTreeSet<String> = BTreeSet::new();
    for g in globs {
        let g = g.trim_start_matches("./").trim_matches('/');
        if g.is_empty() {
            continue;
        }
        let segs: Vec<&str> = g.split('/').collect();
        let lit = segs
            .iter()
            .take_while(|s| !glob::is_glob(s))
            .count()
            .min(segs.len());
        if lit == segs.len() {
            let full = root.join(g);
            match std::fs::symlink_metadata(&full) {
                Ok(m) if m.is_file() => {
                    found.insert(g.to_string());
                }
                Err(e)
                    if !matches!(
                        e.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                    ) =>
                {
                    return Err(format!("cannot read the report path `{g}`: {e}"));
                }
                _ => {}
            }
            continue;
        }
        let prefix = segs[..lit].join("/");
        walk(root, &prefix, g, &mut found)?;
    }
    Ok(found
        .into_iter()
        .filter(|p| !p.ends_with(tree::STAMP_SUFFIX))
        .collect())
}

fn walk(root: &Path, rel: &str, pattern: &str, found: &mut BTreeSet<String>) -> Result<(), String> {
    let dir = if rel.is_empty() {
        root.to_path_buf()
    } else {
        root.join(rel)
    };
    let read = match std::fs::read_dir(&dir) {
        Ok(r) => r,
        // No folder, no file. A file where the folder should be is the same.
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(());
        }
        Err(e) => {
            return Err(format!(
                "cannot read the folder `{}` of `[evidence] reports`: {e}",
                if rel.is_empty() { "." } else { rel }
            ));
        }
    };
    for entry in read {
        let entry = entry
            .map_err(|e| format!("cannot read the folder `{rel}` of `[evidence] reports`: {e}"))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let path = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let Ok(ty) = entry.file_type() else {
            continue;
        };
        if ty.is_dir() {
            if name != ".git" {
                walk(root, &path, pattern, found)?;
            }
        } else if ty.is_file() && glob::matches(pattern, &path) {
            found.insert(path);
        }
    }
    Ok(())
}

/// A report that `stamp` or `read` read.
pub struct Loaded {
    pub path: String,
    pub bytes: Vec<u8>,
    pub format: Format,
    pub cases: Vec<Case>,
}

/// Reads one report file: the size limit, then the format.
pub fn load_file(root: &Path, rel: &str) -> Result<Loaded, String> {
    let full = root.join(rel);
    let meta = std::fs::metadata(&full).map_err(|e| format!("cannot read the file: {e}"))?;
    if meta.len() > MAX_BYTES {
        return Err(format!(
            "the file has {} bytes; spec-dna reads at most {MAX_BYTES} bytes (64 MiB)",
            meta.len()
        ));
    }
    let bytes = std::fs::read(&full).map_err(|e| format!("cannot read the file: {e}"))?;
    let (format, mut cases) = parse(&bytes)?;
    for c in &mut cases {
        c.report = rel.to_string();
    }
    Ok(Loaded {
        path: rel.to_string(),
        bytes,
        format,
        cases,
    })
}

/// A finding of the read: the code, the file and the message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub code: Code,
    pub path: String,
    pub message: String,
}

impl Problem {
    /// The diagnostic of the problem, with the severity of the configuration.
    /// `None` if the code is off.
    pub fn diag(&self, config: &Config) -> Option<Diag> {
        let severity: Severity = config.severity(self.code, config.root_of(&self.path))?;
        Some(Diag {
            path: self.path.clone(),
            line: 1,
            code: self.code,
            doc: self.path.clone(),
            target: String::new(),
            message: self.message.clone(),
            severity,
        })
    }
}

/// The result of the read of all reports of a project.
#[derive(Default)]
pub struct Reads {
    /// The hash of the code tree now.
    pub tree: String,
    /// The number of files that `[evidence] reports` matches.
    pub files: usize,
    /// The cases of the reports that are readable, untracked, stamped and
    /// fresh. A case is one entry of a report: a case that runs again has one
    /// entry in each report.
    pub cases: Vec<Case>,
    /// The number of reports that are fresh.
    pub fresh: usize,
    /// The paths of the code tree, and the test files that git does not track
    /// yet: the files that the `file` or the `classname` of a case can name.
    pub paths: Vec<String>,
    /// The test files of the code tree only. A tag in another file binds no case
    /// (design 0.8.1, D85): the stamp does not cover that file.
    pub in_tree: std::collections::HashSet<String>,
    pub problems: Vec<Problem>,
    /// SD622: a plain stamp that holds the line `reused`. The report counts as
    /// fresh, so these findings are no problem of the read, and `diags` leaves
    /// them out (`finish` stops on `diags`).
    pub reused: Vec<Problem>,
}

impl Reads {
    /// The diagnostics of the problems, with the severities of the
    /// configuration. A code that is off gives none.
    pub fn diags(&self, config: &Config) -> Vec<Diag> {
        self.problems
            .iter()
            .filter_map(|p| p.diag(config))
            .collect()
    }

    /// The diagnostics of SD622, with the severity of the configuration.
    pub fn reuse_diags(&self, config: &Config) -> Vec<Diag> {
        self.reused.iter().filter_map(|p| p.diag(config)).collect()
    }
}

/// The end of each message of SD614 for the tree.
const RUN_AGAIN: &str = "Run `spec-dna evidence run -- <test command>`, or run the tests, then `spec-dna evidence stamp`";

/// The text of the tables that give a report its scope: `[[evidence.scope]] #1, #2`.
pub fn tables_text(tables: &[usize]) -> String {
    let list: Vec<String> = tables.iter().map(|n| format!("#{n}")).collect();
    format!("[[evidence.scope]] {}", list.join(", "))
}

/// The count of paths with its noun: `1 path`, `3 paths`.
pub fn paths_text(n: usize) -> String {
    format!("{n} path{}", if n == 1 { "" } else { "s" })
}

/// Why the stamp of the report `f` is stale for the code tree, or `None` if
/// the stamp is fresh. `tree_now` is the hash of the whole code tree. A report
/// with no scope compares the whole tree. A report with a scope compares the kind
/// of the stamp, the scope id and the hash of the scope paths (ADR 0060).
fn stale_scope(
    config: &Config,
    f: &str,
    stamp: &Stamp,
    entries: &[tree::Entry],
    tree_now: &str,
) -> Option<String> {
    let scope = tree::scope_of(config, f);
    match (&stamp.scope, &scope) {
        (None, None) => (!tree::matches(&stamp.tree, tree_now)).then(|| {
            format!(
                "the stamp of `{f}` names the code tree {}, and the code tree now is {tree_now}; the code changed after the tests. {RUN_AGAIN}",
                stamp.tree
            )
        }),
        (Some(_), None) => Some(format!(
            "the stamp of `{f}` is a stamp of a scope, and no `[[evidence.scope]]` gives `{f}` a scope now. {RUN_AGAIN}"
        )),
        (None, Some(sc)) => Some(format!(
            "the stamp of `{f}` is a stamp of the whole code tree, and {} gives `{f}` a scope now. {RUN_AGAIN}",
            tables_text(&sc.tables)
        )),
        (Some(id), Some(sc)) if !id.eq_ignore_ascii_case(&sc.id) => Some(format!(
            "the scope of `{f}` changed after its stamp: the stamp has the scope {id}, and {} gives the scope {} now. {RUN_AGAIN}",
            tables_text(&sc.tables),
            sc.id
        )),
        (Some(_), Some(sc)) => {
            let matched = sc.entries(entries);
            let now = sc.hash(&matched);
            (!tree::matches(&stamp.tree, &now)).then(|| {
                format!(
                    "the stamp of `{f}` names the scoped tree {}, and the scoped tree now is {now} ({} matched by {}); a file of the scope changed after the tests. {RUN_AGAIN}",
                    stamp.tree,
                    paths_text(matched.len()),
                    tables_text(&sc.tables)
                )
            })
        }
    }
}

/// Reads all reports: SD613 (no file, no stamp), SD614 (a stamp of another tree
/// or of other bytes), SD615 (an unreadable report, or a report that git
/// tracks) and SD622 (a fresh report with a plain stamp that holds the line
/// `reused`). With an empty `[evidence] reports`, it reads nothing.
pub fn read(repo: &Repo, config: &Config) -> Result<Reads, Fatal> {
    let mut out = Reads::default();
    if config.evidence_reports.is_empty() {
        return Ok(out);
    }
    let entries = tree::entries(repo, config).map_err(Fatal::Io)?;
    out.tree = tree::hash_entries(&entries);
    let paths: Vec<String> = entries
        .iter()
        .map(|e| String::from_utf8_lossy(&e.2).into_owned())
        .collect();
    out.in_tree = paths
        .iter()
        .filter(|p| config.is_test_file(p))
        .cloned()
        .collect();
    out.paths = paths;
    // A test file that git does not track yet is not in the code tree, but it
    // is a test file: it must name its `classname` as any other test file does.
    // Else a case of a new file would bind to a tag of any file, and a skipped
    // test could count as proven by a passed case of the same name. The tree
    // hash does not change. One more name can only make a bind weak, or show that
    // a case is of another file. (`--reports` does not combine with `--staged`,
    // so the read always sees the working tree.)
    let usable = config.evidence_tests.iter().all(|g| {
        let g = g.trim_matches('/');
        !g.is_empty() && !g.split('/').any(|s| s == ".." || s == ".")
    });
    // A glob that git does not accept as a pathspec turns the limit off. The
    // filter below keeps only the test files.
    let specs: Vec<String> = if usable {
        config
            .evidence_tests
            .iter()
            .map(|g| format!(":(glob){}", g.trim_matches('/')))
            .collect()
    } else {
        Vec::new()
    };
    let known = out.in_tree.clone();
    let intent = crate::lifecycle::intent_dirs(config);
    for p in repo.git.list_worktree(&specs).map_err(Fatal::Io)? {
        if !known.contains(&p)
            && config.is_test_file(&p)
            && tree::is_code_path(config, &p, &intent)
            && repo.root.join(&p).is_file()
        {
            out.paths.push(p);
        }
    }
    let tracked = tree::tracked_reports(repo, config).map_err(Fatal::Io)?;
    for t in &tracked {
        out.problems.push(Problem {
            code: Code::ReportUnreadable,
            path: t.clone(),
            message: format!(
                "git tracks `{t}`, and a committed report or stamp can be a hand-written one; remove it from git (`git rm --cached`) and add it to `.gitignore`"
            ),
        });
    }
    let files = find(&repo.root, &config.evidence_reports).map_err(Fatal::Io)?;
    out.files = files.len();
    if files.is_empty() && tracked.is_empty() {
        out.problems.push(Problem {
            code: Code::ReportMissing,
            path: crate::config::FILE_NAME.to_string(),
            message: format!(
                "no file matches `[evidence] reports` ({}); run `spec-dna evidence run -- <test command>` so that the tests write the report and its stamp, or run the tests, then `spec-dna evidence stamp`",
                config
                    .evidence_reports
                    .iter()
                    .map(|g| format!("`{g}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        });
    }
    for f in files.iter().filter(|f| !tracked.contains(f)) {
        let loaded = match load_file(&repo.root, f) {
            Ok(l) => l,
            Err(why) => {
                out.problems.push(Problem {
                    code: Code::ReportUnreadable,
                    path: f.clone(),
                    message: format!("the report `{f}` is unreadable: {why}"),
                });
                continue;
            }
        };
        let sp = stamp_path(f);
        if tracked.contains(&sp) {
            continue;
        }
        let stamp = match std::fs::read(repo.root.join(&sp)) {
            Ok(b) => match Stamp::parse(&String::from_utf8_lossy(&b)) {
                Ok(s) => s,
                Err(why) => {
                    out.problems.push(Problem {
                        code: Code::ReportUnreadable,
                        path: sp.clone(),
                        message: format!("the stamp `{sp}` is unreadable: {why}"),
                    });
                    continue;
                }
            },
            Err(_) => {
                out.problems.push(Problem {
                    code: Code::ReportMissing,
                    path: f.clone(),
                    message: format!(
                        "the report `{f}` has no stamp; run the tests with `spec-dna evidence run -- <test command>`, or run `spec-dna evidence stamp` after the tests, in the same job"
                    ),
                });
                continue;
            }
        };
        if stamp.report != report_hash(&loaded.bytes) {
            out.problems.push(Problem {
                code: Code::ReportStale,
                path: f.clone(),
                message: format!(
                    "the bytes of the report `{f}` changed after its stamp, for example a commit hook or a second test run wrote it again; run the tests with `spec-dna evidence run -- <test command>`, or run the tests and `spec-dna evidence stamp` in one command line, or in one hook entry"
                ),
            });
            continue;
        }
        if let Some(why) = stale_scope(config, f, &stamp, &entries, &out.tree) {
            out.problems.push(Problem {
                code: Code::ReportStale,
                path: f.clone(),
                message: why,
            });
            continue;
        }
        if let Kind::Plain { reused: Some(why) } = &stamp.kind {
            out.reused.push(Problem {
                code: Code::ReportReused,
                path: f.clone(),
                message: format!(
                    "the stamp of `{f}` says that the report is older than the code tree (reused {why}); the report still counts. Run the tests and the stamp in one step: `spec-dna evidence run -- <test command>`"
                ),
            });
        }
        out.cases.extend(loaded.cases);
        out.fresh += 1;
    }
    Ok(out)
}

/// The counts of a report.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub pass: usize,
    pub fail: usize,
    pub skip: usize,
}

impl Counts {
    pub fn of(cases: &[Case]) -> Counts {
        let mut c = Counts::default();
        for case in cases {
            match case.outcome {
                Outcome::Pass => c.pass += 1,
                Outcome::Fail => c.fail += 1,
                Outcome::Skip => c.skip += 1,
            }
        }
        c
    }
}

/// One report that `evidence stamp` or `evidence run` stamped.
pub struct StampedReport {
    pub path: String,
    pub format: Format,
    pub counts: Counts,
    /// The evidence of reuse that `evidence stamp` found (`stamp <tree>` or
    /// `file <path>`). `evidence run` never gives it.
    pub reused: Option<String>,
    /// The scope of the report (ADR 0060). `None`: the whole code tree.
    pub scope: Option<ScopeNote>,
    /// Warnings for the person who stamps: a scope that matches no path, or a
    /// case whose test file the scope leaves out.
    pub warnings: Vec<String>,
}

/// The scope that a stamped report got: the tables and the number of paths.
pub struct ScopeNote {
    pub tables: Vec<usize>,
    pub paths: usize,
}

/// The stamp of a report for the entries of the code tree: the hash for the
/// line `tree`, the scope id, and the note of the output.
struct Bound {
    tree: String,
    scope: Option<String>,
    note: Option<ScopeNote>,
    warnings: Vec<String>,
    newest: Option<Newest>,
}

/// The newest file of the code tree, with its modification time.
type Newest = (String, std::time::SystemTime);

/// Binds the report `l` to the entries of the code tree: the whole tree, or the
/// scope of the report (ADR 0060).
fn bind_scope(
    root: &Path,
    config: &Config,
    l: &Loaded,
    entries: &[tree::Entry],
    now: &str,
    whole_newest: Option<&Option<Newest>>,
) -> Bound {
    let Some(sc) = tree::scope_of(config, &l.path) else {
        return Bound {
            tree: now.to_string(),
            scope: None,
            note: None,
            warnings: Vec::new(),
            newest: whole_newest.and_then(Clone::clone),
        };
    };
    let matched = sc.entries(entries);
    let mut warnings = Vec::new();
    let tables = tables_text(&sc.tables);
    for g in sc.globs.iter().filter(|g| {
        !entries
            .iter()
            .any(|e| glob::matches(g, &String::from_utf8_lossy(&e.2)))
    }) {
        warnings.push(format!(
            "the glob `{g}` of the scope of `{}` ({tables}) matches no path of the code tree, so it adds nothing to the stamp until a path begins to match",
            l.path
        ));
    }
    let known: BTreeSet<String> = entries
        .iter()
        .map(|e| String::from_utf8_lossy(&e.2).into_owned())
        .collect();
    let inside: BTreeSet<String> = matched
        .iter()
        .map(|e| String::from_utf8_lossy(&e.2).into_owned())
        .collect();
    let out: BTreeSet<&str> = l
        .cases
        .iter()
        .filter_map(|c| c.file.as_deref())
        .map(|f| f.strip_prefix("./").unwrap_or(f))
        .filter(|f| known.contains(*f) && !inside.contains(*f))
        .collect();
    if !out.is_empty() {
        let list: Vec<&str> = out.iter().copied().take(3).collect();
        warnings.push(format!(
            "`{}` has a case of {} of the code tree that the scope ({tables}) does not match, so an edit of {} keeps the stamp fresh{}",
            l.path,
            list.iter().map(|f| format!("`{f}`")).collect::<Vec<_>>().join(", "),
            if out.len() == 1 { "that file" } else { "those files" },
            if out.len() > 3 { format!(" ({} files in all)", out.len()) } else { String::new() }
        ));
    }
    Bound {
        tree: sc.hash(&matched),
        scope: Some(sc.id.clone()),
        note: Some(ScopeNote {
            tables: sc.tables,
            paths: matched.len(),
        }),
        warnings,
        newest: whole_newest.and_then(|_| tree::newest(root, &matched)),
    }
}

/// The result of `evidence stamp`.
pub struct Stamped {
    pub tree: String,
    pub reports: Vec<StampedReport>,
}

/// The modification time of a file, if the platform gives it.
fn mtime(root: &Path, rel: &str) -> Option<std::time::SystemTime> {
    std::fs::metadata(root.join(rel)).ok()?.modified().ok()
}

/// The evidence that a report is older than the code tree (design 0.8.2, D103).
/// R1: the stamp file of the report names another tree and holds the same
/// bytes, and the report is not newer than that stamp file (equal times count).
/// R2: a file of the code tree is strictly newer than the report (equal times
/// are no evidence). R1 comes first. A file system with a coarse clock can give
/// a false R1: a deterministic report that a run wrote in the same tick as the
/// old stamp.
fn reuse_of(root: &Path, loaded: &Loaded, bound: &Bound) -> Option<String> {
    let (tree_now, newest) = (bound.tree.as_str(), bound.newest.as_ref());
    let at = mtime(root, &loaded.path)?;
    let old = std::fs::read(root.join(stamp_path(&loaded.path)))
        .ok()
        .and_then(|b| Stamp::parse(&String::from_utf8_lossy(&b)).ok());
    if let Some(old) = old
        && !tree::matches(&old.tree, tree_now)
        // A stamp of another kind says nothing about this scope (ADR 0060).
        && old.scope.as_deref().map(str::to_ascii_lowercase) == bound.scope
        && old.report == report_hash(&loaded.bytes)
        && mtime(root, &stamp_path(&loaded.path)).is_some_and(|s| at <= s)
    {
        return Some(format!("stamp {}", old.tree));
    }
    newest
        .filter(|(_, t)| at < *t)
        .map(|(path, _)| format!("file {}", one_line(path, COMMAND_MAX)))
}

/// Reads each report of `files` that git does not track. A report that git
/// tracks, or that is unreadable, makes `Fatal::Refused`, and nothing is written.
fn load_reports(repo: &Repo, files: &[String], tracked: &[String]) -> Result<Vec<Loaded>, Fatal> {
    let mut why: Vec<String> = Vec::new();
    for t in tracked {
        why.push(format!("git tracks `{t}`"));
    }
    let mut loaded: Vec<Loaded> = Vec::new();
    for f in files.iter().filter(|f| !tracked.contains(f)) {
        match load_file(&repo.root, f) {
            Ok(l) => loaded.push(l),
            Err(e) => why.push(format!("`{f}`: {e}")),
        }
    }
    if !why.is_empty() {
        return Err(Fatal::Refused(format!(
            "a report is unreadable, so nothing got a stamp: {}",
            why.join("; ")
        )));
    }
    Ok(loaded)
}

/// Stops a stamp that would be written through a symbolic link, or to a path
/// that leaves the repository. It reads only the metadata of the path of each
/// stamp, and it runs before the first stamp is written. `then` ends the
/// refusal: it says what the command did and kept.
fn refuse_stamp_links(
    repo: &Repo,
    command: &str,
    loaded: &[Loaded],
    then: &str,
) -> Result<(), Fatal> {
    let paths: Vec<String> = loaded.iter().map(|l| stamp_path(&l.path)).collect();
    crate::mv::refuse_links_then(repo, command, paths.iter().map(String::as_str), then)
}

/// The message of exit code 3 for `evidence stamp` with no `[evidence] reports`
/// (rule 9 of the change `trial-leftovers`). A project that runs its tests in a
/// wrapper, such as a CI step or a `make` target, can use the guard until the key
/// is set: the guard text is the one of the change guide.
const NO_REPORTS_KEY: &str = "`evidence stamp` needs `[evidence] reports` in spec-dna.toml: set it to the globs of the report files. Until the key is set, a wrapper such as a CI step or a `make` target runs the test command alone, with the guard `grep -q '^reports *= *\\[ *\"' spec-dna.toml` (docs/guides/change.md#turn-the-reports-on-in-2-pull-requests)";

/// `spec-dna evidence stamp`: reads each report, and writes `<report>.stamp`
/// with the tree hash and the hash of the report bytes, as a stamp of the kind
/// `plain`. It adds the line `reused` where it finds evidence that the report is
/// older than the code tree (R1 and R2, D103). A report that is unreadable, or a
/// report that git tracks, stops it before any write. The errors are
/// `Fatal::Config` (no `reports` key, exit code 3), `Fatal::Refused` (no file,
/// or an unreadable file, exit code 1) and `Fatal::Io` (exit code 4).
pub fn stamp(repo: &Repo, config: &Config) -> Result<Stamped, Fatal> {
    if config.evidence_reports.is_empty() {
        return Err(Fatal::Config(NO_REPORTS_KEY.to_string()));
    }
    let files = find(&repo.root, &config.evidence_reports).map_err(Fatal::Io)?;
    if files.is_empty() {
        return Err(Fatal::Refused(format!(
            "no file matches `[evidence] reports` ({}); run the tests first. Nothing got a stamp",
            config
                .evidence_reports
                .iter()
                .map(|g| format!("`{g}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    let tracked = tree::tracked_reports(repo, config).map_err(Fatal::Io)?;
    let loaded = load_reports(repo, &files, &tracked)?;
    let entries = tree::entries(repo, config).map_err(Fatal::Io)?;
    let now = tree::hash_entries(&entries);
    let newest = tree::newest(&repo.root, &entries);
    refuse_stamp_links(repo, "evidence stamp", &loaded, "so nothing got a stamp")?;
    let mut reports = Vec::new();
    for l in &loaded {
        let bound = bind_scope(&repo.root, config, l, &entries, &now, Some(&newest));
        let reused = reuse_of(&repo.root, l, &bound);
        let stamp = Stamp {
            tree: bound.tree,
            report: report_hash(&l.bytes),
            kind: Kind::Plain {
                reused: reused.clone(),
            },
            scope: bound.scope,
        };
        crate::mv::write_file(&repo.root.join(stamp_path(&l.path)), &stamp.render())
            .map_err(|e| Fatal::Io(format!("cannot write the stamp of `{}`: {e}", l.path)))?;
        reports.push(StampedReport {
            path: l.path.clone(),
            format: l.format,
            counts: Counts::of(&l.cases),
            reused,
            scope: bound.note,
            warnings: bound.warnings,
        });
    }
    Ok(Stamped { tree: now, reports })
}

/// What `run` knows of a report file before the program starts, and after.
#[derive(PartialEq, Eq)]
struct Seen {
    len: u64,
    modified: Option<std::time::SystemTime>,
    /// The hash of the bytes. `None` for a file above the size limit.
    hash: Option<String>,
}

/// The state of each file that `[evidence] reports` matches.
fn snapshot(
    root: &Path,
    globs: &[String],
) -> Result<std::collections::BTreeMap<String, Seen>, Fatal> {
    let mut out = std::collections::BTreeMap::new();
    for f in find(root, globs).map_err(Fatal::Io)? {
        let Ok(meta) = std::fs::metadata(root.join(&f)) else {
            continue;
        };
        let hash = if meta.len() <= MAX_BYTES {
            std::fs::read(root.join(&f)).ok().map(|b| report_hash(&b))
        } else {
            None
        };
        out.insert(
            f,
            Seen {
                len: meta.len(),
                modified: meta.modified().ok(),
                hash,
            },
        );
    }
    Ok(out)
}

/// The result of `evidence run`.
pub struct Ran {
    pub tree: String,
    /// The exit code of the program.
    pub exit: i32,
    /// Each report of the run, with its stamp.
    pub reports: Vec<StampedReport>,
    /// Each file that `[evidence] reports` matches and that the run did not write.
    pub kept: Vec<String>,
}

/// The program and its arguments.
fn split_program(program: &[String]) -> Result<(&String, &[String]), Fatal> {
    program
        .split_first()
        .ok_or_else(|| Fatal::Usage("`evidence run` needs a program after `--`".to_string()))
}

/// Starts the program with no shell and with the standard streams of the caller,
/// and waits for its end.
fn start(name: &str, args: &[String]) -> Result<std::process::ExitStatus, Fatal> {
    std::process::Command::new(name)
        .args(args)
        .status()
        .map_err(|e| Fatal::Io(format!("cannot start `{name}`: {e}")))
}

/// `spec-dna evidence run` with an absent or empty `[evidence] reports` (rule 1
/// of the change `wrapper-and-notes`): it runs the program, reads no report and
/// writes no stamp, so a wrapper of the tests keeps its result. It gives the exit
/// code of the program, or `None` where a signal ended the program. A program
/// that cannot start gives `Fatal::Io`.
pub fn run_unstamped(program: &[String]) -> Result<Option<i32>, Fatal> {
    let (name, args) = split_program(program)?;
    Ok(start(name, args)?.code())
}

/// `spec-dna evidence run -- <program> [<arg>...]` (design 0.8.2, D102). It runs
/// the program with no shell and stamps each report that the run wrote, with the
/// kind `run`. A report of the run is a new file, or a file whose bytes or
/// modification time changed. The caller gives a `reports` key that is not
/// empty, and else it calls `run_unstamped`. The errors are `Fatal::Refused`
/// (exit code 1: git tracks a report, the code tree changed during the run, a
/// signal ended the program, no report of the run, or an unreadable report;
/// nothing gets a stamp) and `Fatal::Io` (the program cannot start, or a file
/// error, exit code 4). A program that exits with a code that is not 0 still
/// gives `Ok`: the caller reads `exit`.
pub fn run(repo: &Repo, config: &Config, program: &[String]) -> Result<Ran, Fatal> {
    let (name, args) = split_program(program)?;
    let tracked = tree::tracked_reports(repo, config).map_err(Fatal::Io)?;
    if !tracked.is_empty() {
        let list = tracked
            .iter()
            .map(|t| format!("`{t}`"))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(Fatal::Refused(format!(
            "git tracks {list}, and a committed report or stamp can be a hand-written one; remove it from git (`git rm --cached`) and add it to `.gitignore`. The program did not start"
        )));
    }
    let before_entries = tree::entries(repo, config).map_err(Fatal::Io)?;
    let before_tree = tree::hash_entries(&before_entries);
    let before = snapshot(&repo.root, &config.evidence_reports)?;
    let status = start(name, args)?;
    let after_tree = tree::hash_entries(&tree::entries(repo, config).map_err(Fatal::Io)?);
    if !tree::matches(&before_tree, &after_tree) {
        return Err(Fatal::Refused(format!(
            "the code tree changed during the run (before: {before_tree}, after: {after_tree}), and no tree holds for the whole run. Nothing got a stamp"
        )));
    }
    let Some(exit) = status.code() else {
        return Err(Fatal::Refused(format!(
            "a signal ended `{name}`. Nothing got a stamp"
        )));
    };
    let tracked = tree::tracked_reports(repo, config).map_err(Fatal::Io)?;
    let after = snapshot(&repo.root, &config.evidence_reports)?;
    let mut wrote: Vec<String> = Vec::new();
    let mut kept: Vec<String> = Vec::new();
    for (f, seen) in &after {
        if before.get(f) == Some(seen) {
            kept.push(f.clone());
        } else {
            wrote.push(f.clone());
        }
    }
    if wrote.is_empty() {
        return Err(Fatal::Refused(format!(
            "the run wrote no report that `[evidence] reports` matches ({}). Nothing got a stamp, and each old stamp stays",
            config
                .evidence_reports
                .iter()
                .map(|g| format!("`{g}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    let loaded = load_reports(repo, &wrote, &tracked)?;
    let command = command_text(program);
    refuse_stamp_links(
        repo,
        "evidence run",
        &loaded,
        "so no report got a stamp; the program ran, and each old stamp stays",
    )?;
    let mut reports = Vec::new();
    for l in &loaded {
        let bound = bind_scope(&repo.root, config, l, &before_entries, &before_tree, None);
        let stamp = Stamp {
            tree: bound.tree,
            report: report_hash(&l.bytes),
            kind: Kind::Run {
                exit,
                command: command.clone(),
            },
            scope: bound.scope,
        };
        crate::mv::write_file(&repo.root.join(stamp_path(&l.path)), &stamp.render())
            .map_err(|e| Fatal::Io(format!("cannot write the stamp of `{}`: {e}", l.path)))?;
        reports.push(StampedReport {
            path: l.path.clone(),
            format: l.format,
            counts: Counts::of(&l.cases),
            reused: None,
            scope: bound.note,
            warnings: bound.warnings,
        });
    }
    Ok(Ran {
        tree: before_tree,
        exit,
        reports,
        kept,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cases(text: &str) -> Vec<(String, Outcome)> {
        parse(text.as_bytes())
            .unwrap()
            .1
            .into_iter()
            .map(|c| (c.name, c.outcome))
            .collect()
    }

    #[test]
    fn the_junit_reader_reads_the_outcomes() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<!-- a comment -->
<testsuites>
    <testsuite name="s" tests="6">
        <testcase classname="a.B" name="ok"/>
        <testcase classname="a.B" name="bad"><failure message="x">text</failure></testcase>
        <testcase classname="a.B" name="err"><error/></testcase>
        <testcase classname="a.B" name="skip"><skipped/></testcase>
        <testcase classname="a.B" name="flaky"><flakyFailure message="m"><![CDATA[<x>]]></flakyFailure></testcase>
        <testcase classname="a.B" name="rerun"><rerunError/></testcase>
    </testsuite>
</testsuites>"#;
        assert_eq!(
            cases(xml),
            [
                ("ok".to_string(), Outcome::Pass),
                ("bad".to_string(), Outcome::Fail),
                ("err".to_string(), Outcome::Fail),
                ("skip".to_string(), Outcome::Skip),
                ("flaky".to_string(), Outcome::Fail),
                ("rerun".to_string(), Outcome::Fail),
            ]
        );
    }

    #[test]
    fn a_failure_wins_over_a_skip_in_one_case() {
        let xml = r#"<testsuite tests="1"><testcase name="x"><skipped/><failure/></testcase></testsuite>"#;
        assert_eq!(cases(xml), [("x".to_string(), Outcome::Fail)]);
    }

    #[test]
    fn the_junit_reader_decodes_entities_and_attributes() {
        let xml = r#"<testsuite><testcase name="a &lt;b&gt; &amp; &quot;c&quot; &apos;d&apos; &#65;&#x42;" file='t/x.py' classname="k"/></testsuite>"#;
        let (_, c) = parse(xml.as_bytes()).unwrap();
        assert_eq!(c[0].name, "a <b> & \"c\" 'd' AB");
        assert_eq!(c[0].file.as_deref(), Some("t/x.py"));
        assert_eq!(c[0].classname.as_deref(), Some("k"));
    }

    #[test]
    fn the_junit_reader_rejects_a_bad_file() {
        let bad = |xml: &str| parse(xml.as_bytes()).unwrap_err();
        assert!(bad("<!DOCTYPE x><testsuite/>").contains("DTD"));
        assert!(bad("<!doctype x><testsuite/>").contains("DTD"));
        // A `<!` and text that is not ASCII is an error, not a panic.
        assert!(bad("<!\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}x><testsuite/>").contains("unknown"));
        assert!(bad("<testsuite><testcase name=\"a\"/>").contains("cut"));
        assert!(bad("<testsuite tests=\"2\"><testcase name=\"a\"/></testsuite>").contains("tests"));
        assert!(bad("<testsuite><testcase name=\"a&nbsp;\"/></testsuite>").contains("entity"));
        assert!(bad("<testsuite><testcase/></testsuite>").contains("name"));
        assert!(bad("<html/>").contains("root element"));
        assert!(bad("<testsuite><testcase name=\"a\"></testsuite>").contains("well formed"));
        assert!(
            bad("<testsuite><testcase name=\"a\"/></testsuite><testsuite/>")
                .contains("more than one")
        );
        assert!(bad("<testsuite><testcase name=\"a").contains("cut"));
        assert!(bad("plain text").contains("unknown format"));
        // A file of 0 bytes, white space only, or a byte order mark only is
        // empty. It is no unknown format.
        for empty in ["", " ", "\n\t \r\n", "\u{feff}", "\u{feff}\n"] {
            let why = bad(empty);
            assert!(why.contains("the report is empty"), "{empty:?}: {why}");
            assert!(!why.contains("unknown format"), "{empty:?}: {why}");
        }
        assert!(parse(&[0xff, 0xfe, 0x3c]).unwrap_err().contains("UTF-8"));
    }

    #[test]
    fn a_nested_suite_counts_its_cases() {
        let xml = r#"<testsuites><testsuite name="o" tests="2"><testsuite name="i" tests="1"><testcase name="a"/></testsuite><testcase name="b"/></testsuite></testsuites>"#;
        assert_eq!(cases(xml).len(), 2);
        // The outer count may also be the sum of the nested ones.
        let xml = r#"<testsuite name="o" tests="2"><testsuite name="i" tests="2"><testcase name="a"/><testcase name="b"/></testsuite></testsuite>"#;
        assert_eq!(cases(xml).len(), 2);
    }

    #[test]
    fn the_line_format_reads_a_case_for_each_line() {
        let text = "spec-dna-report 1\n# a comment\npass\ttests/test_valves.py\ttest_closes_on_timeout\n\nfail\t-\tValveTest.flushesFirst\r\nskip\ttests/sensor_test.go\tTestTimeout/no_reply\n";
        let (f, c) = parse(text.as_bytes()).unwrap();
        assert_eq!(f, Format::Lines);
        assert_eq!(c.len(), 3);
        assert_eq!(c[0].file.as_deref(), Some("tests/test_valves.py"));
        assert_eq!(c[1].file, None);
        assert_eq!(c[1].name, "ValveTest.flushesFirst");
        assert_eq!(c[2].outcome, Outcome::Skip);
        assert!(parse(b"spec-dna-report 1\nmaybe\tx\ty\n").is_err());
        assert!(parse(b"spec-dna-report 1\npass\tx\n").is_err());
        assert!(parse(b"spec-dna-report 2\n").is_err());
    }

    #[test]
    fn the_stamp_round_trips_and_rejects_bad_text() {
        let plain = Stamp {
            tree: "3f2a9c1b7e0d4a11".into(),
            report: "9c1b7e0d4a113f2a".into(),
            kind: Kind::Plain { reused: None },
            scope: None,
        };
        assert_eq!(Stamp::parse(&plain.render()).unwrap(), plain);
        let scoped = Stamp {
            scope: Some("0123456789abcdef".into()),
            ..plain.clone()
        };
        assert_eq!(Stamp::parse(&scoped.render()).unwrap(), scoped);
        assert!(scoped.render().contains("\nscope 0123456789abcdef\n"));
        assert!(!plain.render().contains("scope"));
        assert!(Stamp::parse("spec-dna-stamp 1\ntree 3f2a9c1b7e0d4a11\nreport 9c1b7e0d4a113f2a\nscope 0123456789abcdef\n").is_err());
        assert!(Stamp::parse("spec-dna-stamp 1\ntree 3f2a9c1b7e0d4a11\n").is_err());
        assert!(Stamp::parse("spec-dna-stamp 1\ntree xyz\nreport 9c1b7e0d4a113f2a\n").is_err());
        assert!(Stamp::parse("wrong\n").is_err());
    }

    #[test]
    fn a_stamp_of_each_kind_round_trips() {
        let tree = "3f2a9c1b7e0d4a11".to_string();
        let report = "9c1b7e0d4a113f2a".to_string();
        for kind in [
            Kind::Plain {
                reused: Some("stamp 0123456789abcdef".into()),
            },
            Kind::Plain {
                reused: Some("file src/a b.rs".into()),
            },
            Kind::Run {
                exit: 1,
                command: "cargo test --workspace".into(),
            },
            Kind::Run {
                exit: -1,
                command: " x  y ".into(),
            },
        ] {
            let s = Stamp {
                tree: tree.clone(),
                report: report.clone(),
                kind,
                scope: None,
            };
            assert_eq!(Stamp::parse(&s.render()).unwrap(), s, "{}", s.render());
        }
        let run = Stamp {
            tree,
            report,
            kind: Kind::Run {
                exit: 0,
                command: "cargo test".into(),
            },
            scope: None,
        };
        assert_eq!(
            run.render(),
            "spec-dna-stamp 2\ntree 3f2a9c1b7e0d4a11\nreport 9c1b7e0d4a113f2a\nkind run\nexit 0\ncommand cargo test\n"
        );
    }

    #[test]
    fn a_stamp_of_version_1_is_a_plain_stamp_and_a_stamp_of_version_2_needs_its_kind() {
        let t = "tree 3f2a9c1b7e0d4a11\nreport 9c1b7e0d4a113f2a\n";
        let s = Stamp::parse(&format!("spec-dna-stamp 1\n{t}")).unwrap();
        assert_eq!(s.kind, Kind::Plain { reused: None });
        // Version 1 has the 2 keys only.
        assert!(Stamp::parse(&format!("spec-dna-stamp 1\n{t}kind plain\n")).is_err());
        assert!(Stamp::parse(&format!("spec-dna-stamp 1\n{t}reused file a\n")).is_err());
        let bad = [
            // No kind, an unknown kind, a duplicate key.
            format!("spec-dna-stamp 2\n{t}"),
            format!("spec-dna-stamp 2\n{t}kind other\n"),
            format!("spec-dna-stamp 2\n{t}kind plain\nkind plain\n"),
            // A key of the other kind, and a missing key.
            format!("spec-dna-stamp 2\n{t}kind plain\nexit 0\n"),
            format!("spec-dna-stamp 2\n{t}kind plain\ncommand x\n"),
            format!("spec-dna-stamp 2\n{t}kind run\nexit 0\n"),
            format!("spec-dna-stamp 2\n{t}kind run\ncommand x\n"),
            format!("spec-dna-stamp 2\n{t}kind run\nexit 0\ncommand x\nreused file a\n"),
            // A value of another form.
            format!("spec-dna-stamp 2\n{t}kind run\nexit x\ncommand y\n"),
            format!("spec-dna-stamp 2\n{t}kind plain\nreused stamp xyz\n"),
            format!("spec-dna-stamp 2\n{t}kind plain\nreused other a\n"),
            format!("spec-dna-stamp 2\n{t}kind plain\nreused file \n"),
            format!("spec-dna-stamp 2\n{t}kind plain\nextra 1\n"),
        ];
        for text in bad {
            assert!(Stamp::parse(&text).is_err(), "{text}");
        }
    }

    #[test]
    fn the_command_of_a_stamp_is_one_short_line() {
        let program = |parts: &[&str]| parts.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            command_text(&program(&["sh", "-c", "a && b"])),
            "sh -c a && b"
        );
        assert_eq!(command_text(&program(&["x", "a\nb\tc"])), "x a?b?c");
        let long = command_text(&program(&["x", &"\u{e9}".repeat(2000)]));
        assert!(
            long.len() <= COMMAND_MAX && long.len() > COMMAND_MAX - 2,
            "{}",
            long.len()
        );
        assert!(long.is_char_boundary(long.len()));
    }

    #[test]
    fn find_matches_globs_on_the_disk_and_skips_stamps() {
        let dir = std::env::temp_dir().join(format!("spec-dna-report-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("out/deep")).unwrap();
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        for f in [
            "out/a.xml",
            "out/a.xml.stamp",
            "out/deep/b.xml",
            "out/c.txt",
            "plain.xml",
            ".git/d.xml",
        ] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let globs: Vec<String> = [
            "out/*.xml",
            "out/deep/**",
            "plain.xml",
            "missing.xml",
            "**/*.xml",
        ]
        .map(String::from)
        .to_vec();
        let got = find(&dir, &globs).unwrap();
        assert_eq!(got, ["out/a.xml", "out/deep/b.xml", "plain.xml"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_report_over_64_mib_is_not_read() {
        let dir = std::env::temp_dir().join(format!("spec-dna-report-big-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // A sparse file: it holds no byte on the disk.
        let f = std::fs::File::create(dir.join("big.xml")).unwrap();
        f.set_len(MAX_BYTES + 1).unwrap();
        let err = load_file(&dir, "big.xml").err().unwrap();
        assert!(err.contains("64 MiB"), "{err}");
        std::fs::write(dir.join("ok.xml"), "<testsuite/>").unwrap();
        assert!(load_file(&dir, "ok.xml").is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_testcase_in_a_testcase_is_an_error() {
        let xml = r#"<testsuite tests="2"><testcase name="a"><testcase name="b"/></testcase></testsuite>"#;
        let err = parse(xml.as_bytes()).unwrap_err();
        assert!(err.contains("inside"), "{err}");
        // A testcase after a testcase is fine, also with a failure in the first.
        let ok = r#"<testsuite tests="2"><testcase name="a"><failure/></testcase><testcase name="b"/></testsuite>"#;
        assert_eq!(parse(ok.as_bytes()).unwrap().1.len(), 2);
    }
}
