//! `spec-dna outline` gives the map of a code file: each definition with its
//! line range (design 0.8.1, item 22). Line rules find the definitions, so a
//! range is not exact for each form of code. The command reads no document and
//! no `spec-dna.toml`.
//!
//! A scan of each file first removes the comments and the text of the strings,
//! so a rule does not read them. A definition ends before the next definition
//! of the same or a lower depth. Thus each line that is not blank is in a range
//! of depth 0.
//!
//! Shell and YAML have simple line rules with no scan: the text of a string is
//! not read, but a heredoc of shell is skipped. A `<<` in a string of the same
//! line starts no heredoc, and a string on many lines is not seen. The items of YAML are keys, and
//! their text is the key only, never its value.

use crate::cite;
use crate::json::{self, Obj};
use std::io::Read;
use std::path::Path;

/// The maximum count of items that the output gives for one file.
const MAX_ITEMS: usize = 300;
/// The maximum count of characters of the text of an item.
const MAX_TEXT: usize = 120;
/// The maximum count of characters that the scan reads ahead to find the end
/// of a literal.
const MAX_LITERAL: usize = 500;

/// A family of languages with one line rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    Rust,
    Python,
    Go,
    /// JavaScript and TypeScript.
    Script,
    Java,
    /// Shell: functions. A heredoc is skipped.
    Shell,
    /// YAML: top-level keys, and the jobs below the key `jobs`.
    Yaml,
}

/// Returns the family and the language of a path, by its extension.
fn family(path: &str) -> Option<(Family, &'static str)> {
    let ext = Path::new(path).extension()?.to_str()?;
    Some(match ext {
        "rs" => (Family::Rust, "rust"),
        "py" => (Family::Python, "python"),
        "go" => (Family::Go, "go"),
        "js" | "mjs" | "cjs" | "jsx" => (Family::Script, "javascript"),
        "ts" | "tsx" => (Family::Script, "typescript"),
        "java" => (Family::Java, "java"),
        "sh" | "bash" | "zsh" => (Family::Shell, "shell"),
        "yml" | "yaml" => (Family::Yaml, "yaml"),
        _ => return None,
    })
}

/// One definition, or the header: the lines before the first definition. The
/// line numbers start at 1.
#[derive(Debug)]
struct Item {
    start: usize,
    end: usize,
    depth: u8,
    kind: &'static str,
    name: Option<String>,
    text: Option<String>,
}

/// The outline of one file. A file with a note has no language and no item.
#[derive(Debug)]
pub struct Outline {
    path: String,
    language: Option<&'static str>,
    lines: usize,
    items: Vec<Item>,
    note: Option<String>,
}

fn note(path: &str, lines: usize, reason: &str) -> Outline {
    Outline {
        path: path.to_string(),
        language: None,
        lines,
        items: Vec::new(),
        note: Some(format!("{reason}; read it by ranges")),
    }
}

/// Returns the outline of the file at `full`. The output names it `path`.
pub fn file(full: &Path, path: &str) -> std::io::Result<Outline> {
    let mut input = std::fs::File::open(full)?;
    if input.metadata()?.len() > cite::MAX_SOURCE {
        return Ok(note(path, count_lines(input)?, "file above 4 MiB"));
    }
    let mut bytes = Vec::new();
    input.read_to_end(&mut bytes)?;
    Ok(match cite::source_text(&bytes) {
        None => note(path, count_lines(bytes.as_slice())?, "binary file"),
        Some(text) => of_text(path, &text),
    })
}

/// Counts the lines as `str::lines` does, and keeps no line.
fn count_lines(mut input: impl Read) -> std::io::Result<usize> {
    let mut buf = [0u8; 8192];
    let (mut count, mut last) = (0, b'\n');
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            return Ok(count + usize::from(last != b'\n'));
        }
        count += buf[..n].iter().filter(|b| **b == b'\n').count();
        last = buf[n - 1];
    }
}

fn of_text(path: &str, text: &str) -> Outline {
    match family(path) {
        None => note(
            path,
            text.lines().count(),
            "no outline rule for this file type",
        ),
        Some((family, language)) => Outline {
            path: path.to_string(),
            language: Some(language),
            lines: text.lines().count(),
            items: items(family, text),
            note: None,
        },
    }
}

/// A text of a file or of a path for the text output: a tab is a space, and
/// each other control character is an escape, such as `\n` or `\u{1b}`. Thus
/// a file cannot control the terminal or add a line.
fn printable(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\t' => out.push(' '),
            c if c.is_control() => out.extend(c.escape_default()),
            c => out.push(c),
        }
    }
    out
}

/// The text output of item 22 of the design.
pub fn render_text(files: &[Outline]) -> String {
    let mut out = String::new();
    for f in files {
        let path = printable(&f.path);
        let Some(language) = f.language else {
            let note = f.note.as_deref().unwrap_or_default();
            out.push_str(&format!("{path}: {} lines; {note}\n", f.lines));
            continue;
        };
        out.push_str(&format!("{path}: {language}, {} lines\n", f.lines));
        for i in f.items.iter().take(MAX_ITEMS) {
            let indent = if i.depth == 0 { "" } else { "  " };
            let text = printable(i.text.as_deref().unwrap_or("(header)"));
            out.push_str(&format!("{indent}{}-{} {text}\n", i.start, i.end));
        }
        if f.items.len() > MAX_ITEMS {
            out.push_str(&format!("{} more items\n", f.items.len() - MAX_ITEMS));
        }
    }
    out
}

/// The JSON output of item 22 of the design.
pub fn render_json(files: &[Outline]) -> String {
    let files = files.iter().map(|f| {
        let items = f.items.iter().take(MAX_ITEMS).map(|i| {
            Obj::new()
                .num("start", i.start)
                .num("end", i.end)
                .num("depth", i.depth)
                .str("kind", i.kind)
                .opt_str("name", i.name.as_deref())
                .opt_str("text", i.text.as_deref())
                .end()
        });
        Obj::new()
            .str("path", &f.path)
            .opt_str("language", f.language)
            .num("lines", f.lines)
            .raw("items", &json::array(items))
            .num("more", f.items.len().saturating_sub(MAX_ITEMS))
            .opt_str("note", f.note.as_deref())
            .end()
    });
    let mut out = Obj::new().raw("files", &json::array(files)).end();
    out.push('\n');
    out
}

/// One line of a file, after the scan.
struct Line<'a> {
    raw: &'a str,
    /// The line with no comment and no text of a string.
    code: String,
    /// The line starts in a comment or in a string.
    inside: bool,
    /// The line holds a comment and no code. A blank line in a block comment
    /// is such a line.
    comment: bool,
    /// The count of open brackets at the start of the line.
    open: usize,
    /// The line belongs to the definition directly below it: a comment, an
    /// attribute or a decorator.
    attached: bool,
}

impl Line<'_> {
    /// A line of code that does not start in a comment or in a string.
    fn significant(&self) -> bool {
        !self.inside && !self.comment && !self.raw.trim().is_empty()
    }

    fn indent(&self) -> usize {
        self.raw.chars().take_while(|c| c.is_whitespace()).count()
    }
}

/// Where the scan is at the end of a line.
enum State {
    Code,
    /// In `/* */`, with the count of open comments.
    Comment(usize),
    Text(Quoted),
}

/// A string that is open.
struct Quoted {
    close: String,
    /// `\` takes the next character.
    escapes: bool,
    /// The string can go on to the next line.
    many_lines: bool,
    /// `${` starts code in the string, as in a template of JavaScript.
    template: bool,
}

impl Quoted {
    fn new(close: &str, escapes: bool, many_lines: bool) -> Quoted {
        Quoted {
            close: close.to_string(),
            escapes,
            many_lines,
            template: false,
        }
    }

    /// A template string of JavaScript and TypeScript.
    fn template() -> Quoted {
        Quoted {
            template: true,
            ..Quoted::new("`", true, true)
        }
    }
}

/// A character of an identifier. JavaScript and Java also take `$`.
fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn starts_at(chars: &[char], at: usize, s: &str) -> bool {
    let mut rest = chars[at.min(chars.len())..].iter();
    s.chars().all(|c| rest.next() == Some(&c))
}

/// What starts at `at` in code: a string, as its first characters and the
/// string that stays open, or `None`.
fn open_quote(family: Family, chars: &[char], at: usize) -> Option<(usize, Quoted)> {
    if family == Family::Python {
        // A prefix such as `r` or `f` is code before the quote. `\` also
        // keeps a quote of a raw string open.
        let quote = Some(chars[at]).filter(|c| matches!(c, '"' | '\''))?;
        let triple = quote.to_string().repeat(3);
        return Some(if starts_at(chars, at, &triple) {
            (3, Quoted::new(&triple, true, true))
        } else {
            (1, Quoted::new(&quote.to_string(), true, false))
        });
    }
    if family == Family::Java {
        if starts_at(chars, at, "\"\"\"") {
            return Some((3, Quoted::new("\"\"\"", true, true)));
        }
        return Some(chars[at])
            .filter(|c| matches!(c, '"' | '\''))
            .map(|quote| (1, Quoted::new(&quote.to_string(), true, false)));
    }
    if family == Family::Script {
        return match chars[at] {
            quote @ ('"' | '\'') => Some((1, Quoted::new(&quote.to_string(), true, false))),
            '`' => Some((1, Quoted::template())),
            _ => None,
        };
    }
    if family == Family::Go {
        // A `'` starts a rune, and a backtick starts a raw string.
        return match chars[at] {
            quote @ ('"' | '\'') => Some((1, Quoted::new(&quote.to_string(), true, false))),
            '`' => Some((1, Quoted::new("`", false, true))),
            _ => None,
        };
    }
    if chars[at] == 'r' {
        // `r"`, `r#"`, `br"` and `cr"` start a raw string.
        let before = |n: usize| at.checked_sub(n).map(|i| chars[i]);
        let prefix = match before(1) {
            Some('b' | 'c') => 2,
            _ => 1,
        };
        let hashes = chars[at + 1..].iter().take_while(|c| **c == '#').count();
        if before(prefix).is_some_and(is_ident) || chars.get(at + 1 + hashes) != Some(&'"') {
            return None;
        }
        let close = format!("\"{}", "#".repeat(hashes));
        return Some((hashes + 2, Quoted::new(&close, false, true)));
    }
    (chars[at] == '"').then(|| (1, Quoted::new("\"", true, true)))
}

/// The length of the character literal at `at`, which starts with `'`, or
/// `None` for a lifetime or a label.
fn char_literal(chars: &[char], at: usize) -> Option<usize> {
    if chars.get(at + 1) == Some(&'\\') {
        // The longest escape is `'\u{10FFFF}'`.
        let mut rest = chars.iter().skip(at + 3).take(MAX_LITERAL);
        let close = rest.position(|c| *c == '\'')?;
        return Some(close + 4);
    }
    (chars.get(at + 2) == Some(&'\'')).then_some(3)
}

/// The length of the regular expression literal of JavaScript at `at`, which
/// starts with `/`, or `None` for a division. A literal starts where a value
/// can start, and it ends on the same line. `<` and `>` after the `/` are
/// left out, so a tag of JSX starts no literal.
fn regex_literal(chars: &[char], at: usize, code: &str) -> Option<usize> {
    let before = code.trim_end();
    let value_can_start = match before.chars().next_back() {
        None => true,
        Some(c) if "(,=:[!&|?{};+-*%^~>".contains(c) => true,
        Some(_) => before.ends_with("return") || before.ends_with("typeof"),
    };
    if !value_can_start || chars.get(at + 1) == Some(&'>') {
        return None;
    }
    let (mut next, mut class) = (at + 1, false);
    // The limit keeps the time of a long line with many `/` small.
    while let Some(&c) = chars.get(next).filter(|_| next - at < MAX_LITERAL) {
        match c {
            '\\' => next += 1,
            '[' => class = true,
            ']' => class = false,
            '/' if !class => return Some(next + 1 - at),
            _ => {}
        }
        next += 1;
    }
    None
}

/// Splits a text into its lines, and removes the comments and the text of the
/// strings from the code of each line.
fn scan<'a>(family: Family, text: &'a str) -> Vec<Line<'a>> {
    let mut state = State::Code;
    let mut out = Vec::new();
    // The count of open brackets. It goes up and down with each character of
    // code, so no step reads a line again: a minified file has 1 long line.
    let mut level: i64 = 0;
    // For each `${` that is open: the count of open brackets before it.
    let mut templates: Vec<i64> = Vec::new();
    let (line_comment, block_comments) = match family {
        Family::Python | Family::Shell | Family::Yaml => ("#", false),
        Family::Rust | Family::Go | Family::Script | Family::Java => ("//", true),
    };
    for raw in text.lines() {
        let chars: Vec<char> = raw.chars().collect();
        let inside = !matches!(state, State::Code) || !templates.is_empty();
        let mut comment = matches!(state, State::Comment(_));
        let mut text_seen = false;
        let open = level.max(0) as usize;
        let mut code = String::new();
        let mut at = 0;
        while at < chars.len() {
            let c = chars[at];
            match &mut state {
                State::Comment(nested) => {
                    if starts_at(&chars, at, "*/") {
                        *nested -= 1;
                        if *nested == 0 {
                            state = State::Code;
                        }
                        at += 2;
                    } else if family == Family::Rust && starts_at(&chars, at, "/*") {
                        *nested += 1;
                        at += 2;
                    } else {
                        at += 1;
                    }
                }
                State::Text(quoted) => {
                    text_seen = true;
                    if quoted.escapes && c == '\\' {
                        at += 2;
                    } else if quoted.template && starts_at(&chars, at, "${") {
                        templates.push(level);
                        level += 1;
                        code.push_str("${");
                        state = State::Code;
                        at += 2;
                    } else if starts_at(&chars, at, &quoted.close) {
                        at += quoted.close.chars().count();
                        code.push_str(&quoted.close);
                        state = State::Code;
                    } else {
                        at += 1;
                    }
                }
                State::Code => {
                    if starts_at(&chars, at, line_comment) {
                        comment = true;
                        break;
                    } else if block_comments && starts_at(&chars, at, "/*") {
                        comment = true;
                        code.push(' ');
                        state = State::Comment(1);
                        at += 2;
                    } else if c == '}' && templates.last() == Some(&(level - 1)) {
                        templates.pop();
                        level -= 1;
                        code.push('}');
                        state = State::Text(Quoted::template());
                        at += 1;
                    } else if let Some(len) = (family == Family::Script && c == '/')
                        .then(|| regex_literal(&chars, at, &code))
                        .flatten()
                    {
                        code.push_str("''");
                        at += len;
                    } else if let Some((len, quoted)) = open_quote(family, &chars, at) {
                        code.extend(&chars[at..at + len]);
                        state = State::Text(quoted);
                        at += len;
                    } else if let Some(len) = (family == Family::Rust && c == '\'')
                        .then(|| char_literal(&chars, at))
                        .flatten()
                    {
                        code.push_str("''");
                        at += len;
                    } else {
                        level += bracket(c);
                        code.push(c);
                        at += 1;
                    }
                }
            }
        }
        // A string of 1 line ends with the line, unless `\` continues it.
        if matches!(&state, State::Text(q) if !q.many_lines) && !raw.ends_with('\\') {
            state = State::Code;
        }
        let comment = comment && !text_seen && code.trim().is_empty();
        level = level.max(0);
        out.push(Line {
            raw,
            code,
            inside,
            comment,
            open,
            attached: false,
        });
    }
    out
}

/// The change of the count of open brackets by a character of code.
fn bracket(c: char) -> i64 {
    match c {
        '(' | '[' | '{' => 1,
        ')' | ']' | '}' => -1,
        _ => 0,
    }
}

/// The change of the count of open brackets in a text of code.
fn brackets(code: &str) -> i64 {
    #[cfg(test)]
    tests::SUMMED.with(|n| n.set(n.get() + code.len()));
    code.chars().map(bracket).sum()
}

/// The code after the bracket group that starts `code`, or the count of the
/// brackets that stay open at the end.
fn after_group(code: &str) -> Result<&str, i64> {
    let mut open = 0;
    for (at, c) in code.char_indices() {
        open += bracket(c);
        if open == 0 {
            return Ok(&code[at + c.len_utf8()..]);
        }
    }
    Err(open)
}

/// The code after the attributes that start a line. `Err` gives the count of
/// the brackets that an attribute leaves open.
fn after_attributes(family: Family, mut code: &str) -> Result<&str, i64> {
    loop {
        code = code.trim_start();
        let group = match family {
            Family::Rust => code
                .strip_prefix("#!")
                .or_else(|| code.strip_prefix('#'))
                .filter(|rest| rest.starts_with('[')),
            // A decorator: `@`, a dotted name and an optional bracket group.
            // `@interface` of Java is a definition.
            Family::Java if after_word(code, "@interface").is_some() => None,
            Family::Python | Family::Script | Family::Java => code
                .strip_prefix('@')
                .map(|rest| rest.trim_start_matches(|c| is_ident(c) || c == '.')),
            Family::Go | Family::Shell | Family::Yaml => None,
        };
        match group {
            Some(rest) if rest.starts_with(['(', '[']) => code = after_group(rest)?,
            Some(rest) => code = rest,
            None => return Ok(code),
        }
    }
}

/// Marks the lines that belong to the definition below them. The time is
/// linear in the length of the file.
fn attach(family: Family, lines: &mut [Line]) {
    // For each count of lines: the change of the count of open brackets over
    // these lines of the file.
    let mut level = vec![0i64];
    for line in lines.iter() {
        level.push(level[level.len() - 1] + brackets(&line.code));
    }
    // For each of these counts: the smallest value at this count or a later
    // one. It tells if a bracket closes, with no scan of the lines.
    let mut low = level.clone();
    for at in (0..lines.len()).rev() {
        low[at] = low[at].min(low[at + 1]);
    }
    let mut at = 0;
    while at < lines.len() {
        let mut next = at + 1;
        let line = &lines[at];
        if line.comment {
            lines[at].attached = true;
        } else if line.significant() {
            match after_attributes(family, &line.code) {
                Ok(rest) => {
                    lines[at].attached = rest.is_empty() && !line.code.trim().is_empty();
                }
                Err(open) => {
                    // An attribute on more than 1 line. If it has no end, it
                    // attaches no line, so it cannot hide the rest of the file.
                    // The scan for an end runs only if there is one, and the
                    // next step starts after it.
                    let end = level[next] - open;
                    if low.get(next + 1).is_some_and(|&low| low <= end) {
                        while level[next] > end {
                            next += 1;
                        }
                        lines[at..next].iter_mut().for_each(|l| l.attached = true);
                    }
                }
            }
        }
        at = next;
    }
}

/// The kind and the name of a definition.
type Start = (&'static str, Option<String>);

/// The code after the word `word`, if `code` starts with it.
fn after_word<'a>(code: &'a str, word: &str) -> Option<&'a str> {
    code.strip_prefix(word)
        .filter(|rest| !rest.starts_with(is_ident))
        .map(str::trim_start)
}

/// The identifier that starts a text, and the text after it.
fn ident(code: &str) -> Option<(&str, &str)> {
    let end = code.find(|c| !is_ident(c)).unwrap_or(code.len());
    let first = code.chars().next()?;
    (end > 0 && !first.is_numeric()).then(|| code.split_at(end))
}

fn rust_start(mut code: &str) -> Option<Start> {
    // The modifiers before the word of the definition.
    loop {
        if let Some(rest) = after_word(code, "pub") {
            code = match rest.strip_prefix('(') {
                Some(scope) => scope.split_once(')')?.1.trim_start(),
                None => rest,
            };
        } else if let Some(rest) = ["async", "unsafe", "default", "auto"]
            .iter()
            .find_map(|w| after_word(code, w))
        {
            code = rest;
        } else if let Some(rest) = after_word(code, "extern") {
            code = rest.trim_start_matches('"').trim_start();
            if !["fn", "unsafe"]
                .iter()
                .any(|w| after_word(code, w).is_some())
            {
                return None;
            }
        } else if let Some(rest) = after_word(code, "const").filter(|rest| {
            ["fn", "unsafe", "async", "extern"]
                .iter()
                .any(|w| after_word(rest, w).is_some())
        }) {
            code = rest;
        } else {
            break;
        }
    }
    for kind in ["fn", "struct", "enum", "union", "trait", "mod", "type"] {
        if let Some(rest) = after_word(code, kind) {
            let (name, _) = ident(rest.strip_prefix("r#").unwrap_or(rest))?;
            return Some((kind, Some(name.to_string())));
        }
    }
    for kind in ["const", "static"] {
        if let Some(rest) = after_word(code, kind) {
            let (name, rest) = ident(after_word(rest, "mut").unwrap_or(rest))?;
            return rest
                .trim_start()
                .starts_with(':')
                .then(|| (kind, Some(name.to_string())));
        }
    }
    if let Some(rest) = code.strip_prefix("macro_rules!") {
        let (name, _) = ident(rest.trim_start())?;
        return Some(("macro_rules", Some(name.to_string())));
    }
    let rest = code
        .strip_prefix("impl")
        .filter(|r| !r.starts_with(is_ident))?;
    Some(("impl", impl_type(rest)))
}

/// The name of the type of an `impl` block: the type after `for`, else the
/// type after the generic parameters.
fn impl_type(mut code: &str) -> Option<String> {
    code = code.trim_start();
    if code.starts_with('<') {
        let mut open = 0;
        let mut last = ' ';
        let end = code.char_indices().find_map(|(at, c)| {
            match c {
                '<' => open += 1,
                // The `>` of `->` closes no parameter list.
                '>' if last != '-' => open -= 1,
                _ => {}
            }
            last = c;
            (open == 0).then_some(at + 1)
        })?;
        code = &code[end..];
    }
    let code = code.split('{').next().unwrap_or(code);
    let code = code.split(" where ").next().unwrap_or(code);
    let mut code = code.split_once(" for ").map_or(code, |(_, t)| t).trim();
    // A reference, with its lifetime, `mut` and `dyn` come before the path.
    while let Some(rest) = code
        .strip_prefix('&')
        .or_else(|| {
            code.strip_prefix('\'')
                .map(|r| r.trim_start_matches(is_ident))
        })
        .or_else(|| after_word(code, "mut"))
        .or_else(|| after_word(code, "dyn"))
    {
        code = rest.trim_start();
    }
    let path = code.split(|c| !is_ident(c) && c != ':').next()?;
    let name = path.rsplit("::").next()?;
    (!name.is_empty()).then(|| name.to_string())
}

/// A definition of Python: `def`, `async def` or `class`.
fn python_start(code: &str) -> Option<Start> {
    let (kind, rest) = match after_word(code, "class") {
        Some(rest) => ("class", rest),
        None => {
            let code = after_word(code, "async").unwrap_or(code);
            ("def", after_word(code, "def")?)
        }
    };
    let (name, _) = ident(rest)?;
    Some((kind, Some(name.to_string())))
}

/// A definition of Go. A block such as `var (` has no name.
fn go_start(code: &str) -> Option<Start> {
    let (kind, rest) = ["func", "type", "var", "const"]
        .iter()
        .find_map(|&kind| Some((kind, after_word(code, kind)?)))?;
    // The receiver of a method comes before its name.
    let rest = match kind {
        "func" if rest.starts_with('(') => after_group(rest).ok()?.trim_start(),
        _ => rest,
    };
    Some((kind, ident(rest).map(|(name, _)| name.to_string())))
}

/// A definition of JavaScript or TypeScript of depth 0.
fn script_start(mut code: &str) -> Option<Start> {
    for word in ["export", "default", "declare", "abstract", "async"] {
        code = after_word(code, word).unwrap_or(code);
    }
    // `const enum` is an enum.
    if let Some(rest) = after_word(code, "const").filter(|r| after_word(r, "enum").is_some()) {
        code = rest;
    }
    let named = |rest: &str| ident(rest).map(|(name, _)| name.to_string());
    if let Some(rest) = after_word(code, "function") {
        let rest = rest.strip_prefix('*').map_or(rest, str::trim_start);
        return Some(("function", named(rest)));
    }
    if let Some(rest) = after_word(code, "class") {
        let name = named(rest).filter(|n| n != "extends" && n != "implements");
        return Some(("class", name));
    }
    for kind in ["interface", "enum"] {
        if let Some(rest) = after_word(code, kind) {
            return Some((kind, Some(named(rest)?)));
        }
    }
    // The other words need a name and then `=`, `<` or a type.
    for (kind, follows) in [
        ("type", ['=', '<']),
        ("const", ['=', ':']),
        ("let", ['=', ':']),
        ("var", ['=', ':']),
    ] {
        if let Some(rest) = after_word(code, kind) {
            let (name, rest) = ident(rest)?;
            let rest = rest.trim_start();
            return rest
                .starts_with(follows)
                .then(|| (kind, Some(name.to_string())));
        }
    }
    None
}

/// The words before the name of a member of a class.
const MEMBER_MODIFIERS: [&str; 11] = [
    "public",
    "private",
    "protected",
    "static",
    "readonly",
    "abstract",
    "override",
    "declare",
    "async",
    "accessor",
    "get",
];

/// A method, `get`, `set` or a field with a modifier in a class.
fn script_member(mut code: &str) -> Option<Start> {
    let (mut modified, mut accessor) = (false, None);
    loop {
        if let Some(rest) = code.strip_prefix('*') {
            code = rest.trim_start();
            continue;
        }
        // A modifier comes before a name. In `get()`, `get` is the name.
        let found = MEMBER_MODIFIERS.iter().chain(&["set"]).find_map(|&word| {
            let rest = after_word(code, word)?;
            rest.starts_with(|c| is_ident(c) || "#[*\"'".contains(c))
                .then_some((word, rest))
        });
        let Some((word, rest)) = found else {
            break;
        };
        modified = true;
        if word == "get" || word == "set" {
            accessor = Some(word);
        }
        code = rest;
    }
    let (name, rest) = if code.starts_with('[') {
        let rest = after_group(code).ok()?;
        (&code[..code.len() - rest.len()], rest)
    } else {
        let private = usize::from(code.starts_with('#'));
        let (name, _) = ident(&code[private..])?;
        code.split_at(private + name.len())
    };
    // A statement is no member.
    let statements = [
        "if", "for", "while", "switch", "catch", "return", "new", "await",
    ];
    if statements.contains(&name) {
        return None;
    }
    let rest = rest.trim_start();
    let rest = rest.strip_prefix(['?', '!']).unwrap_or(rest).trim_start();
    if rest.starts_with(['(', '<']) {
        return Some((accessor.unwrap_or("method"), Some(name.to_string())));
    }
    let field = rest.is_empty() || rest.starts_with(['=', ':', ';']);
    (modified && field).then(|| ("field", Some(name.to_string())))
}

/// The words before the type or the name in a definition of Java.
const JAVA_MODIFIERS: [&str; 14] = [
    "public",
    "protected",
    "private",
    "abstract",
    "final",
    "static",
    "sealed",
    "non-sealed",
    "strictfp",
    "synchronized",
    "native",
    "default",
    "transient",
    "volatile",
];

/// The code after the modifiers of Java.
fn after_java_modifiers(mut code: &str) -> &str {
    while let Some(rest) = JAVA_MODIFIERS.iter().find_map(|w| after_word(code, w)) {
        code = rest;
    }
    code
}

fn java_start(code: &str) -> Option<Start> {
    let code = after_java_modifiers(code);
    let (kind, rest) = [
        ("class", "class"),
        ("interface", "interface"),
        ("@interface", "interface"),
        ("enum", "enum"),
        ("record", "record"),
    ]
    .iter()
    .find_map(|&(word, kind)| Some((kind, after_word(code, word)?)))?;
    let (name, _) = ident(rest)?;
    Some((kind, Some(name.to_string())))
}

/// A method or a constructor of the type `owner`: a name and `(`.
fn java_member(code: &str, owner: Option<&str>) -> Option<Start> {
    let (head, _) = code.split_once('(')?;
    // `=` before `(` is a field with a value.
    if head.contains(['=', ';', '{', '}']) {
        return None;
    }
    let head = after_java_modifiers(head.trim());
    let start = head.rfind(|c| !is_ident(c)).map_or(0, |at| {
        at + head[at..].chars().next().map_or(1, char::len_utf8)
    });
    let (before, name) = head.split_at(start);
    let before = before.trim_end();
    if name.is_empty() {
        return None;
    }
    // The rest before the name is the generic parameters and the result type.
    let words: Vec<&str> = before.split_whitespace().collect();
    let no_member = [
        "new",
        "return",
        "throw",
        "else",
        "class",
        "interface",
        "enum",
        "record",
    ];
    if words.iter().any(|w| no_member.contains(w)) {
        return None;
    }
    if before.is_empty() {
        // A constant of an enum, such as `OPEN(1)`, has another name.
        return (owner == Some(name)).then(|| ("constructor", Some(name.to_string())));
    }
    // A `.` before the name is a call.
    before
        .ends_with(|c| is_ident(c) || c == '>' || c == ']')
        .then(|| ("method", Some(name.to_string())))
}

/// A definition of depth 0 that a line starts.
fn top_start(family: Family, code: &str) -> Option<Start> {
    match family {
        Family::Rust => rust_start(code),
        Family::Python => python_start(code),
        Family::Go => go_start(code),
        Family::Script => script_start(code),
        Family::Java => java_start(code),
        Family::Shell | Family::Yaml => None,
    }
}

/// A member of the container `container` that a line starts.
fn member_start(family: Family, code: &str, owner: Option<&str>) -> Option<Start> {
    match family {
        Family::Rust => rust_start(code),
        Family::Python => python_start(code).filter(|(kind, _)| *kind == "def"),
        Family::Go => None,
        Family::Script => script_member(code),
        Family::Java => java_member(code, owner),
        Family::Shell | Family::Yaml => None,
    }
}

/// True if the definition of `kind` on this line can have members.
fn is_container(family: Family, kind: &str, code: &str) -> bool {
    match family {
        Family::Rust => {
            matches!(kind, "impl" | "trait" | "mod") && !code.trim_end().ends_with([';', '}'])
        }
        Family::Python => kind == "class",
        Family::Go | Family::Shell | Family::Yaml => false,
        Family::Script => kind == "class" && !code.trim_end().ends_with([';', '}']),
        // Each definition of depth 0 of Java is a type.
        Family::Java => !code.trim_end().ends_with([';', '}']),
    }
}

/// True if a line with no indent closes the container above it.
fn closes(family: Family, line: &Line) -> bool {
    match family {
        Family::Rust | Family::Script | Family::Java => {
            line.code.starts_with('}') && !line.code.trim_end().ends_with('{')
        }
        // Each other line with no indent is outside the class, unless a
        // bracket is open, as in a list of base classes.
        Family::Python => line.open == 0,
        Family::Go | Family::Shell | Family::Yaml => false,
    }
}

/// A line that starts a definition.
struct Def {
    at: usize,
    depth: u8,
    kind: &'static str,
    name: Option<String>,
    /// The text of the item, if it is not the line of the definition.
    text: Option<String>,
}

/// The definition that line `at` starts, with the rule `rule`.
fn definition(
    family: Family,
    lines: &[Line],
    at: usize,
    depth: u8,
    rule: impl Fn(&str) -> Option<Start>,
) -> Option<Def> {
    let line = &lines[at];
    if !line.significant() || line.attached {
        return None;
    }
    let (kind, name) = rule(after_attributes(family, &line.code).ok()?)?;
    Some(Def {
        at,
        depth,
        kind,
        name,
        text: None,
    })
}

/// The definitions of a file, in the order of their lines.
fn definitions(family: Family, lines: &[Line]) -> Vec<Def> {
    let top: Vec<Def> = (0..lines.len())
        .filter(|&at| lines[at].indent() == 0)
        .filter_map(|at| definition(family, lines, at, 0, |c| top_start(family, c)))
        .collect();
    let mut members = Vec::new();
    for (n, container) in top.iter().enumerate() {
        if !is_container(family, container.kind, &lines[container.at].code) {
            continue;
        }
        let first = container.at + 1;
        let next = top.get(n + 1).map_or(lines.len(), |d| d.at);
        let end = (first..next)
            .find(|&at| {
                let line = &lines[at];
                line.significant() && line.indent() == 0 && closes(family, line)
            })
            .unwrap_or(next);
        // One indent level is the smallest indent in the container.
        let level = (first..end)
            .filter(|&at| lines[at].significant())
            .map(|at| lines[at].indent())
            .filter(|&n| n > 0)
            .min();
        members.extend(
            (first..end)
                .filter(|&at| Some(lines[at].indent()) == level)
                .filter_map(|at| {
                    definition(family, lines, at, 1, |c| {
                        member_start(family, c, container.name.as_deref())
                    })
                }),
        );
    }
    let mut all = top;
    all.extend(members);
    all.sort_by_key(|d| d.at);
    all
}

/// The text of an item: its start line with no indent and no final `{`.
fn item_text(line: &str) -> String {
    let line = line.trim();
    let line = line.strip_suffix('{').unwrap_or(line).trim_end();
    line.chars().take(MAX_TEXT).collect()
}

fn items(family: Family, text: &str) -> Vec<Item> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let (lines, defs) = match family {
        Family::Shell => {
            let lines = shell_lines(text);
            let defs = shell_defs(&lines);
            (lines, defs)
        }
        Family::Yaml => {
            let mut lines = plain_lines(text, false);
            attach_yaml(&mut lines);
            let defs = yaml_defs(&lines);
            (lines, defs)
        }
        _ => {
            let mut lines = scan(family, text);
            attach(family, &mut lines);
            let defs = definitions(family, &lines);
            (lines, defs)
        }
    };
    // The first line of each definition, with the lines that belong to it.
    let leads: Vec<usize> = defs
        .iter()
        .enumerate()
        .map(|(n, d)| {
            let floor = n.checked_sub(1).map_or(0, |p| defs[p].at + 1);
            let above = lines[floor..d.at].iter().rev();
            d.at - above.take_while(|l| l.attached).count()
        })
        .collect();
    let mut out = Vec::new();
    let header = &lines[..leads.first().copied().unwrap_or(lines.len())];
    if let Some(last) = header.iter().rposition(|l| !l.raw.trim().is_empty()) {
        out.push(Item {
            start: 1,
            end: last + 1,
            depth: 0,
            kind: "header",
            name: None,
            text: None,
        });
    }
    for (n, d) in defs.iter().enumerate() {
        let mut next = (n + 1..defs.len())
            .find(|&m| defs[m].depth <= d.depth)
            .map_or(lines.len(), |m| leads[m]);
        if d.depth == 1 {
            // A member also ends before the first line of code with a smaller
            // indent, such as the line that closes its container.
            let indent = lines[d.at].indent();
            next = (d.at + 1..next)
                .find(|&at| {
                    let line = &lines[at];
                    // In Python, a line in open brackets has a free indent.
                    let free = family == Family::Python && line.open > 0;
                    !free && line.significant() && line.indent() < indent
                })
                .unwrap_or(next);
        }
        let end = (d.at + 1..next)
            .rfind(|&at| !lines[at].raw.trim().is_empty())
            .unwrap_or(d.at);
        out.push(Item {
            start: leads[n] + 1,
            end: end + 1,
            depth: d.depth,
            kind: d.kind,
            name: d.name.clone(),
            text: Some(d.text.clone().unwrap_or_else(|| item_text(lines[d.at].raw))),
        });
    }
    out
}

// Shell and YAML: lines with no scan.

/// The maximum count of lines that the rule of shell reads ahead to find the end
/// of a heredoc. A heredoc with no end in this range is no heredoc.
const MAX_HEREDOC: usize = 2000;

/// The lines of a file that has no quote and no bracket rule. A line that holds
/// only a comment belongs to the definition below it, but a `#!` line at the
/// start of a script does not.
fn plain_lines(text: &str, shebang: bool) -> Vec<Line<'_>> {
    text.lines()
        .enumerate()
        .map(|(at, raw)| {
            let comment = raw.trim_start().starts_with('#');
            Line {
                raw,
                code: raw.to_string(),
                inside: false,
                comment,
                open: 0,
                attached: comment && !(shebang && at == 0 && raw.starts_with("#!")),
            }
        })
        .collect()
}

/// Marks a comment line of YAML as part of the key below it only if both have the
/// same indent. A comment out of a block, such as a key that a person turned off
/// at the end of a mapping, belongs to the block above.
fn attach_yaml(lines: &mut [Line]) {
    let mut below = None;
    for line in lines.iter_mut().rev() {
        if line.raw.trim().is_empty() {
            below = None;
        } else if line.comment {
            line.attached = below == Some(line.indent());
        } else {
            below = Some(line.indent());
        }
    }
}

/// The lines of a shell script. The lines of a heredoc, with its end line, start
/// in a string, so no rule reads them.
fn shell_lines(text: &str) -> Vec<Line<'_>> {
    let mut lines = plain_lines(text, true);
    // A heredoc that has no end can make each search read the rest of the file, so
    // the searches share a budget of 4 reads for each line, and 2,000 more.
    let mut budget = lines.len() * 4 + MAX_HEREDOC;
    let mut at = 0;
    while at < lines.len() {
        match heredoc_end(&lines, at, &mut budget) {
            Some(end) => {
                for line in &mut lines[at + 1..=end] {
                    line.inside = true;
                    line.comment = false;
                    line.attached = false;
                }
                at = end + 1;
            }
            None => at += 1,
        }
    }
    lines
}

/// True if the end of `text` is in a string that starts in `text`: a `'` string,
/// or a `"` string in which `\` takes the next character. Only the line is read,
/// so a string on many lines is not seen.
fn in_quotes(text: &str) -> bool {
    let mut open: Option<char> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (open, c) {
            (None, '\'' | '"') => open = Some(c),
            (Some(q), _) if c == q => open = None,
            (None | Some('"'), '\\') => {
                chars.next();
            }
            _ => {}
        }
    }
    open.is_some()
}

/// The line that ends the heredoc that line `at` starts, if it starts one. The
/// operator is `<<` or `<<-`, then a word, or a word in quotes. A word that
/// starts with a digit is no heredoc (`$((1<<3))`). `budget` is the count of lines
/// that the searches of the file can still read.
fn heredoc_end(lines: &[Line], at: usize, budget: &mut usize) -> Option<usize> {
    let line = lines[at].raw;
    if lines[at].comment || !line.contains("<<") {
        return None;
    }
    let mut from = 0;
    while let Some(i) = line[from..].find("<<") {
        let rest = &line[from + i + 2..];
        let before = &line[..from + i];
        from += i + 2;
        if in_quotes(before) {
            // An operator in a string of the same line is text.
            continue;
        }
        if rest.starts_with('<') {
            // A here-string.
            from += 1;
            continue;
        }
        let (tabs, rest) = match rest.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, rest),
        };
        let rest = rest.trim_start_matches([' ', '\t']);
        let word = match rest.chars().next() {
            Some(q @ ('\'' | '"')) => rest[1..].split(q).next().filter(|w| !w.is_empty()),
            Some(c) if c.is_alphabetic() || c == '_' || c == '\\' => {
                let rest = rest.trim_start_matches('\\');
                let end = rest
                    .find(|c: char| c.is_whitespace() || ";|&()<>".contains(c))
                    .unwrap_or(rest.len());
                Some(&rest[..end]).filter(|w| !w.is_empty())
            }
            _ => None,
        };
        let Some(word) = word else { continue };
        for (n, next) in lines.iter().enumerate().skip(at + 1).take(MAX_HEREDOC) {
            // The reads of all searches have one budget, so the work stays linear.
            *budget = budget.checked_sub(1)?;
            let l = next.raw;
            if (if tabs { l.trim_start_matches('\t') } else { l }) == word {
                return Some(n);
            }
        }
        return None;
    }
    None
}

/// The name of the function that a line of shell with no indent starts: `name()`
/// or `function name`, with a body that starts on the line or on the next line.
fn shell_function(line: &str) -> Option<String> {
    let name_end = |s: &str| {
        s.find(|c: char| !(c.is_ascii_alphanumeric() || "_.:+@-".contains(c)))
            .unwrap_or(s.len())
    };
    let keyword = line
        .strip_prefix("function")
        .filter(|r| r.starts_with([' ', '\t']))
        .map(str::trim_start);
    let source = keyword.unwrap_or(line);
    let (name, tail) = source.split_at(name_end(source));
    if name.is_empty() {
        return None;
    }
    let tail = tail.trim_start();
    let tail = match tail.strip_prefix('(') {
        Some(t) => t.trim_start().strip_prefix(')')?.trim_start(),
        None if keyword.is_some() => tail,
        None => return None,
    };
    (tail.is_empty() || tail.starts_with(['{', '(', '#'])).then(|| name.to_string())
}

/// The functions of a shell script: the lines with no indent. A function in a
/// block has an indent, so it is no item.
fn shell_defs(lines: &[Line]) -> Vec<Def> {
    (0..lines.len())
        .filter(|&at| lines[at].significant() && lines[at].indent() == 0)
        .filter_map(|at| {
            let name = shell_function(lines[at].raw)?;
            Some(Def {
                at,
                depth: 0,
                kind: "function",
                name: Some(name),
                text: None,
            })
        })
        .collect()
}

/// The key that a line of YAML starts, and the text of the line up to its
/// colon. `line` has no indent. A sequence item, a document mark, a directive
/// and a complex key are no key.
fn yaml_key(line: &str) -> Option<(String, &str)> {
    let first = line.chars().next()?;
    let only = |m: &str| line.strip_prefix(m).is_some_and(|r| r.trim().is_empty());
    if only("-") || only("---") || only("...") || line.starts_with("- ") || line.starts_with("-\t")
    {
        return None;
    }
    // After the colon: the end of the line, or a space.
    let ends = |at: usize| line[at..].chars().next().is_none_or(char::is_whitespace);
    let (name, colon) = match first {
        '"' | '\'' => {
            let mut chars = line.char_indices().skip(1);
            let close = loop {
                let (i, c) = chars.next()?;
                if first == '"' && c == '\\' {
                    chars.next();
                } else if c == first {
                    // A doubled single quote is a quote of the text.
                    if first == '\'' && line[i + 1..].starts_with('\'') {
                        chars.next();
                    } else {
                        break i;
                    }
                }
            };
            let after = line[close + 1..].trim_start();
            let colon = line.len() - after.len();
            after.starts_with(':').then_some(())?;
            (line[1..close].to_string(), colon)
        }
        '#' | '?' | '%' | '&' | '*' | '!' | '|' | '>' | '[' | '{' | '@' | '`' | ',' | ':' => {
            return None;
        }
        _ => {
            let colon = line
                .char_indices()
                .find(|&(i, c)| c == ':' && ends(i + 1))
                .map(|(i, _)| i)?;
            let name = line[..colon].trim_end();
            if name.contains(" #") {
                return None;
            }
            (name.to_string(), colon)
        }
    };
    ends(colon + 1).then(|| (name, &line[..colon + 1]))
}

/// The keys of a YAML file with no indent, and the keys one level below `jobs`.
/// The text of an item is the key, so the value of a key never reaches the
/// output.
fn yaml_defs(lines: &[Line]) -> Vec<Def> {
    let top: Vec<(usize, String, String)> = (0..lines.len())
        .filter(|&at| lines[at].significant() && lines[at].indent() == 0)
        .filter_map(|at| {
            let (name, text) = yaml_key(lines[at].raw)?;
            Some((at, name, text.chars().take(MAX_TEXT).collect()))
        })
        .collect();
    let mut defs = Vec::new();
    for (n, (at, name, text)) in top.iter().enumerate() {
        defs.push(Def {
            at: *at,
            depth: 0,
            kind: "key",
            name: Some(name.clone()),
            text: Some(text.clone()),
        });
        if name != "jobs" {
            continue;
        }
        let block = at + 1..top.get(n + 1).map_or(lines.len(), |t| t.0);
        // One indent level is the smallest indent below the key.
        let level = block
            .clone()
            .filter(|&b| lines[b].significant())
            .map(|b| lines[b].indent())
            .filter(|&i| i > 0)
            .min();
        for b in block.filter(|&b| lines[b].significant() && Some(lines[b].indent()) == level) {
            if let Some((job, text)) = yaml_key(lines[b].raw.trim_start()) {
                defs.push(Def {
                    at: b,
                    depth: 1,
                    kind: "job",
                    name: Some(job),
                    text: Some(text.chars().take(MAX_TEXT).collect()),
                });
            }
        }
    }
    defs
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file `src/valve.rs` of item 22 of the design.
    const VALVE: &str = "use std::time::Duration;

/// A valve of the line.
pub struct Valve {
    open: bool,
}

impl Valve {
    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn close(&mut self, wait: Duration) {
        std::thread::sleep(wait);
        self.open = false;
    }
}

fn main() {}
";

    fn text_of(path: &str, text: &str) -> String {
        render_text(&[of_text(path, text)])
    }

    #[test]
    fn an_attribute_on_2_lines_attaches_only_if_it_ends() {
        let ranges = |text: &str| rows(&of_text("a.rs", text));
        assert_eq!(
            ranges("fn a() {}\n#[x(\n)]\nfn b() {}\n"),
            ["1-1 0 fn a", "2-4 0 fn b"]
        );
        assert_eq!(
            ranges("fn a() {}\n#[x(\n\nfn b() {}\n"),
            ["1-2 0 fn a", "4-4 0 fn b"]
        );
    }

    thread_local! {
        /// The bytes of code that `brackets` read in this thread.
        pub(super) static SUMMED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    /// Attribute or decorator lines that never close. The test counts the
    /// work, so it needs no clock.
    #[test]
    fn attributes_that_never_close_cost_linear_work() {
        for (path, line) in [
            ("a.rs", "#[a(\n"),
            ("a.py", "@a(\n"),
            ("a.java", "@A(\n"),
            ("a.ts", "@a(\n"),
        ] {
            let text = line.repeat(2000);
            SUMMED.with(|n| n.set(0));
            of_text(path, &text);
            let read = SUMMED.with(std::cell::Cell::get);
            assert!(
                read <= text.len(),
                "{path}: {read} bytes for {}",
                text.len()
            );
        }
    }

    /// Check of the design: each line that is not blank is in a range of
    /// depth 0.
    fn assert_covered(o: &Outline, text: &str) {
        for (at, line) in text.lines().enumerate() {
            let n = at + 1;
            assert!(
                line.trim().is_empty()
                    || o.items
                        .iter()
                        .any(|i| i.depth == 0 && i.start <= n && n <= i.end),
                "{}: line {n} is in no range of depth 0",
                o.path
            );
        }
    }

    /// Each item as `<start>-<end> <depth> <kind> <name>`.
    fn rows(o: &Outline) -> Vec<String> {
        o.items
            .iter()
            .map(|i| {
                let name = i.name.as_deref().unwrap_or("-");
                format!("{}-{} {} {} {name}", i.start, i.end, i.depth, i.kind)
            })
            .collect()
    }

    /// Compares the outline of the fixture `name` with a golden file, and
    /// makes the check of the design.
    fn assert_golden(name: &str, golden: &str) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let golden = root.join("tests/golden/outline").join(golden);
        assert_outline(name, &std::fs::read_to_string(golden).unwrap());
    }

    /// Compares the outline of the fixture `name` with the text `want`, and makes
    /// the check of the design.
    fn assert_outline(name: &str, want: &str) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = format!("tests/fixtures/outline/{name}");
        let text = std::fs::read_to_string(root.join(&path)).unwrap();
        let o = of_text(&path, &text);
        assert_covered(&o, &text);
        assert_eq!(render_text(&[o]), want);
    }

    #[test]
    fn the_golden_file_of_rust() {
        assert_golden("sample.rs", "rust.txt");
    }

    #[test]
    fn the_golden_file_of_python() {
        assert_golden("sample.py", "python.txt");
    }

    #[test]
    fn the_golden_file_of_go() {
        assert_golden("sample.go", "go.txt");
    }

    #[test]
    fn the_golden_file_of_javascript_and_typescript() {
        assert_golden("sample.ts", "typescript.txt");
    }

    #[test]
    fn each_extension_of_javascript_and_typescript_uses_the_same_rule() {
        let text = "export default class {\n    run() {}\n}\n";
        for (ext, language) in [
            ("js", "javascript"),
            ("mjs", "javascript"),
            ("cjs", "javascript"),
            ("jsx", "javascript"),
            ("ts", "typescript"),
            ("tsx", "typescript"),
        ] {
            let o = of_text(&format!("a.{ext}"), text);
            assert_eq!(o.language, Some(language), "{ext}");
            assert_eq!(rows(&o), ["1-3 0 class -", "2-2 1 method run"], "{ext}");
        }
    }

    #[test]
    fn the_script_rule_reads_the_names_and_the_members() {
        let text = "\
export default async function () {}
export declare const enum Kind {}
export abstract class Base<T> extends Root {
    *items() {}
    async *pages() {}
    static of<T>(value: T) {}
    #hidden?(): void;
    set size(n) {}
    get() {}
    [Symbol.iterator]() {}
    public name?: string;
    declare readonly id: number;
    if (a) {}
    handle = () => {};
    static {
    }
}
const view = <p>don't</p>;
const half = total / 2; /* a note
function notADefinition() {}
*/
let count: number;
const { a } = b;
type: \"x\",
function last() {}
";
        let o = of_text("a.ts", text);
        assert_covered(&o, text);
        assert_eq!(
            rows(&o),
            [
                "1-1 0 function -",
                "2-2 0 enum Kind",
                "3-17 0 class Base",
                "4-4 1 method items",
                "5-5 1 method pages",
                "6-6 1 method of",
                "7-7 1 method #hidden",
                "8-8 1 set size",
                "9-9 1 method get",
                "10-10 1 method [Symbol.iterator]",
                "11-11 1 field name",
                "12-16 1 field id",
                "18-18 0 const view",
                "19-19 0 const half",
                "20-24 0 let count",
                "25-25 0 function last",
            ]
        );
    }

    #[test]
    fn the_golden_file_of_java() {
        assert_golden("Sample.java", "java.txt");
    }

    #[test]
    fn the_java_rule_reads_the_methods_and_the_constructors() {
        let text = "\
public @interface Mark {}
@Mark(\"a\") public abstract class A<T> extends B {
    A() {}
    public A(int n) {}
    abstract Map<String, List<T>> load(String key) throws Exception;
    int[] sizes() { return null; }
    private Map<String, Integer> seen = new HashMap<>();
    static final Runnable TASK = () -> run();
    OPEN(1),
    class Inner {
        void deep() {}
    }
    record Pair(int a, int b) {}
    static {
        System.out.println(\"(\");
    }
}
";
        let o = of_text("A.java", text);
        assert_covered(&o, text);
        assert_eq!(
            rows(&o),
            [
                "1-1 0 interface Mark",
                "2-17 0 class A",
                "3-3 1 constructor A",
                "4-4 1 constructor A",
                "5-5 1 method load",
                "6-16 1 method sizes",
            ]
        );
    }

    #[test]
    fn the_file_of_the_design_gives_the_outline_of_the_design() {
        assert_eq!(
            text_of("src/valve.rs", VALVE),
            "src/valve.rs: rust, 19 lines\n\
            1-1 (header)\n\
            3-6 pub struct Valve\n\
            8-17 impl Valve\n\
            \x20 9-11 pub fn open(&mut self)\n\
            \x20 13-16 pub fn close(&mut self, wait: Duration)\n\
            19-19 fn main() {}\n"
        );
        assert_eq!(
            render_json(&[of_text("src/valve.rs", VALVE)]),
            "{\"files\":[{\"path\":\"src/valve.rs\",\"language\":\"rust\",\"lines\":19,\"items\":[{\"start\":1,\"end\":1,\"depth\":0,\"kind\":\"header\",\"name\":null,\"text\":null},{\"start\":3,\"end\":6,\"depth\":0,\"kind\":\"struct\",\"name\":\"Valve\",\"text\":\"pub struct Valve\"},{\"start\":8,\"end\":17,\"depth\":0,\"kind\":\"impl\",\"name\":\"Valve\",\"text\":\"impl Valve\"},{\"start\":9,\"end\":11,\"depth\":1,\"kind\":\"fn\",\"name\":\"open\",\"text\":\"pub fn open(&mut self)\"},{\"start\":13,\"end\":16,\"depth\":1,\"kind\":\"fn\",\"name\":\"close\",\"text\":\"pub fn close(&mut self, wait: Duration)\"},{\"start\":19,\"end\":19,\"depth\":0,\"kind\":\"fn\",\"name\":\"main\",\"text\":\"fn main() {}\"}],\"more\":0,\"note\":null}]}\n"
        );
    }

    #[test]
    fn each_line_that_is_not_blank_is_in_a_range_of_depth_0() {
        let o = of_text("src/valve.rs", VALVE);
        assert_covered(&o, VALVE);
        // A file with no definition is 1 header.
        assert_eq!(
            text_of("a.rs", "use a::b;\n\n// x\n"),
            "a.rs: rust, 3 lines\n1-3 (header)\n"
        );
        assert_eq!(text_of("a.rs", ""), "a.rs: rust, 0 lines\n");
    }

    #[test]
    fn the_301st_item_gives_the_count_of_more_items() {
        let text: String = (0..301).map(|n| format!("fn f{n}() {{}}\n")).collect();
        let o = of_text("many.rs", &text);
        assert_covered(&o, &text);
        let out = render_text(std::slice::from_ref(&o));
        assert_eq!(out.lines().count(), 302, "{out}");
        assert!(
            out.ends_with("300-300 fn f299() {}\n1 more items\n"),
            "{out}"
        );
        let out = render_json(&[o]);
        assert!(out.contains("\"more\":1,\"note\":null"), "{out}");
        assert!(!out.contains("f300"), "{out}");
    }

    #[test]
    fn the_text_of_an_item_has_at_most_120_characters() {
        let line = format!("fn long(a: &str /* {} */) {{", "é".repeat(200));
        let o = of_text("a.rs", &format!("{line}\n}}\n"));
        let text = o.items[0].text.as_deref().unwrap();
        assert_eq!(text.chars().count(), 120);
        assert!(line.starts_with(text));
    }

    #[test]
    fn the_rust_rule_reads_the_modifiers_and_the_containers() {
        let text = "\
//! A module.

pub(crate) const MAX: u32 = 4;
static mut COUNT: u32 = 0;
pub const fn zero() -> u32 { 0 }
unsafe extern \"C\" fn raw() {}
extern crate core;
macro_rules! give {
    () => {};
}
mod declared;
give! {
    fn not_a_member() {}
}
#[derive(
    Debug,
)]
pub(in crate::a) union Word {
    full: u32,
}
impl<T: Fn() -> u8> std::fmt::Display for &Word<T>
where
    T: Copy,
{
    #[must_use] pub async fn text<'a>(&'a self, q: char) -> &'a str {
        if q == '\"' || q == '\\'' {
            return \"{\";
        }
        \"\"
    }
    type Out = u8;
}
lazy! {
    static NOT_A_MEMBER: u8 = 0;
}
";
        let o = of_text("a.rs", text);
        assert_covered(&o, text);
        assert_eq!(
            rows(&o),
            [
                "1-1 0 header -",
                "3-3 0 const MAX",
                "4-4 0 static COUNT",
                "5-5 0 fn zero",
                "6-7 0 fn raw",
                "8-10 0 macro_rules give",
                "11-14 0 mod declared",
                "15-20 0 union Word",
                "21-35 0 impl Word",
                "25-30 1 fn text",
                "31-31 1 type Out",
            ]
        );
    }

    #[test]
    fn a_comment_or_a_string_starts_no_definition() {
        let text = "\
fn a() {
    let glob = \"**/*.rs\"; // not a block comment
}
/* outer /* nested */
fn in_a_comment() {}
*/
const RAW: &str = r#\"
fn in_a_raw_string() {}
\"#;
const PLAIN: &str = \"
fn in_a_string() {} \\\" /*
\";
fn b() {}
";
        assert_eq!(
            text_of("a.rs", text),
            "a.rs: rust, 13 lines
1-3 fn a()
4-9 const RAW: &str = r#\"
10-12 const PLAIN: &str = \"
13-13 fn b() {}
"
        );
    }

    #[test]
    fn a_member_ends_before_the_line_that_closes_its_container() {
        let text = "\
mod tests {
    fn a() {}

    fn b() {}
    // The last note.
}
use std::fmt;
";
        assert_eq!(
            text_of("a.rs", text),
            "a.rs: rust, 7 lines\n\
            1-7 mod tests\n\
            \x20 2-2 fn a() {}\n\
            \x20 4-5 fn b() {}\n"
        );
    }

    #[test]
    fn the_outline_of_the_shell_fixture() {
        // The text is inline: a path of `tests/golden/` is not in the plan.
        assert_outline(
            "sample.sh",
            "tests/fixtures/outline/sample.sh: shell, 56 lines\n\
            1-7 (header)\n\
            9-17 usage()\n\
            19-21 log ()\n\
            23-29 function start_pump\n\
            31-34 function stop_pump()\n\
            36-45 cleanup()\n\
            47-56 main()\n",
        );
    }

    #[test]
    fn the_outline_of_the_yaml_fixture() {
        assert_outline(
            "sample.yml",
            "tests/fixtures/outline/sample.yml: yaml, 32 lines\n\
            1-3 (header)\n\
            4-4 name:\n\
            5-8 \"on\":\n\
            10-12 env:\n\
            14-28 jobs:\n\
            \x20 15-23 build:\n\
            \x20 24-28 test:\n\
            30-32 permissions:\n",
        );
    }

    #[test]
    fn each_extension_of_shell_and_yaml_has_its_rule() {
        let shell = ("a() {\n  :\n}\n", "1-3 0 function a");
        let yaml = ("a:\n  b: 1\n", "1-2 0 key a");
        for (ext, language, (text, row)) in [
            ("sh", "shell", shell),
            ("bash", "shell", shell),
            ("zsh", "shell", shell),
            ("yml", "yaml", yaml),
            ("yaml", "yaml", yaml),
        ] {
            let o = of_text(&format!("x.{ext}"), text);
            assert_eq!(o.language, Some(language), "{ext}");
            assert_eq!(rows(&o), [row], "{ext}");
        }
    }

    #[test]
    fn the_shell_rule_reads_the_forms_of_a_function() {
        let text = "\
a() { :; }
b () {
    :
}
function c {
    :
}
function d() {
    :
}
function e ( ) { :; }
f()
{
    :
}
g() ( cd /; ls )
h() # a comment
{ :; }
    indented() { :; }
if_it_is_code() { :; }
not a function() {
echo() ; ls
function
x=$(y() { :; })
";
        let o = of_text("a.sh", text);
        assert_covered(&o, text);
        assert_eq!(
            rows(&o),
            [
                "1-1 0 function a",
                "2-4 0 function b",
                "5-7 0 function c",
                "8-10 0 function d",
                "11-11 0 function e",
                "12-15 0 function f",
                "16-16 0 function g",
                "17-19 0 function h",
                "20-24 0 function if_it_is_code",
            ]
        );
    }

    #[test]
    fn a_heredoc_hides_its_body_from_the_shell_rule() {
        let text = "\
a() {
    cat <<EOF
b() {
EOF
    cat <<-'END'
\tc() {
\tEND
    cat <<\"X Y\"
d() {
X Y
}
e() {
    echo $((1<<3))
}
f() {
    cat <<NEVER_CLOSED
g() {
}
";
        let o = of_text("a.sh", text);
        assert_covered(&o, text);
        // The heredoc of `f` has no end, so it hides nothing.
        assert_eq!(
            rows(&o),
            [
                "1-11 0 function a",
                "12-14 0 function e",
                "15-16 0 function f",
                "17-18 0 function g",
            ]
        );
    }

    #[test]
    fn the_yaml_rule_reads_the_top_level_keys() {
        let text = "\
%YAML 1.2
---
a: 1
'b c': 2
\"d\": 3
e:
- x
- y: 1
? f
: 4
\x20g: 5
# a: comment
h : 6
i:j: 7
k: |
    l: 8
---
m: 9
...
- n: 1
";
        let o = of_text("a.yaml", text);
        assert_covered(&o, text);
        assert_eq!(
            rows(&o),
            [
                "1-2 0 header -",
                "3-3 0 key a",
                "4-4 0 key b c",
                "5-5 0 key d",
                "6-11 0 key e",
                "12-13 0 key h",
                "14-14 0 key i:j",
                "15-17 0 key k",
                "18-20 0 key m",
            ]
        );
    }

    #[test]
    fn the_yaml_rule_lists_the_jobs_only_below_the_key_jobs() {
        let text = "\
jobs:
    build:
        steps:
            - run: a
    test: {}
other:
    x: 1
services:
    db: {}
";
        let o = of_text("ci.yml", text);
        assert_eq!(
            rows(&o),
            [
                "1-5 0 key jobs",
                "2-4 1 job build",
                "5-5 1 job test",
                "6-7 0 key other",
                "8-9 0 key services",
            ]
        );
    }

    #[test]
    fn a_yaml_comment_joins_the_key_below_it_only_at_the_same_indent() {
        let text = "\
jobs:
    a:
        x: 1
        # y: 2
    # The comment of b.
    b: {}
# The comment of other.
other: 1
";
        let o = of_text("ci.yml", text);
        assert_covered(&o, text);
        assert_eq!(
            rows(&o),
            [
                "1-6 0 key jobs",
                "2-4 1 job a",
                "5-6 1 job b",
                "7-8 0 key other",
            ]
        );
    }

    #[test]
    fn an_operator_in_a_string_starts_no_heredoc() {
        let text = "\
a() { echo \"use <<EOF here\"; }
b() { echo 'and <<EOF here'; }
c() {
    cat <<EOF
x
EOF
}
d() { echo \"it's\" <<EOF; }
x
EOF
e() { :; }
";
        let o = of_text("a.sh", text);
        assert_covered(&o, text);
        assert_eq!(
            rows(&o),
            [
                "1-1 0 function a",
                "2-2 0 function b",
                "3-7 0 function c",
                "8-10 0 function d",
                "11-11 0 function e",
            ]
        );
    }

    #[test]
    fn heredocs_with_no_end_do_not_hide_the_rest_and_do_not_cost_much() {
        let mut text: String = (0..3000).map(|n| format!("cat <<X{n}\n")).collect();
        text.push_str("f() {\n    :\n}\n");
        let o = of_text("a.sh", &text);
        assert_eq!(rows(&o), ["1-3000 0 header -", "3001-3003 0 function f"]);
    }

    #[test]
    fn the_text_of_a_yaml_item_is_its_key_and_never_its_value() {
        let o = of_text("a.yml", "token: s3cret value\n\"q\": 1\n");
        let text = render_text(&[o]);
        assert_eq!(text, "a.yml: yaml, 2 lines\n1-1 token:\n2-2 \"q\":\n");
        assert!(!text.contains("s3cret"), "{text}");
    }

    #[test]
    fn a_file_with_no_outline_gives_a_note() {
        let dir = std::env::temp_dir().join(format!("spec-dna-outline-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let big = "x\n".repeat((cite::MAX_SOURCE / 2) as usize + 1);
        let cases: [(&str, &[u8], &str); 4] = [
            (
                "a.txt",
                b"one\ntwo",
                "2 lines; no outline rule for this file type",
            ),
            ("nul.rs", b"fn a() {}\n\0\n", "2 lines; binary file"),
            ("big.rs", big.as_bytes(), "2097153 lines; file above 4 MiB"),
            ("none", b"", "0 lines; no outline rule for this file type"),
        ];
        let got: Vec<(String, String, String)> = cases
            .iter()
            .map(|(name, bytes, want)| {
                let full = dir.join(name);
                std::fs::write(&full, bytes).unwrap();
                let o = file(&full, name).unwrap();
                let text = render_text(std::slice::from_ref(&o));
                let want = format!("{name}: {want}; read it by ranges\n");
                (text, render_json(&[o]), want)
            })
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        for (text, json, want) in got {
            assert_eq!(text, want);
            assert!(json.contains("\"language\":null,"), "{json}");
            assert!(
                json.contains("\"items\":[],\"more\":0,\"note\":\""),
                "{json}"
            );
            assert!(json.contains("; read it by ranges\"}"), "{json}");
        }
    }
}
