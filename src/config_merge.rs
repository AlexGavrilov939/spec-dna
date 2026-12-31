//! The edits of `spec-dna.toml` for `init --reconfigure` (ADR 0061). `init`
//! renders the new text as a whole. This module compares the old text and the
//! new text as tables, and it applies the edits of `config_text` to the old
//! text, key by key. Each byte outside a changed key stays. If an edit is not
//! possible, or the result is not the table of the new text, the function gives
//! `None`, and `init` writes the new text as a whole.

use crate::config_text::{
    Seg, append_tables, at, delete_key, delete_table, insert_keys, k, key_text, line_ending,
    render_value, set_value,
};
use toml::de::{DeTable, DeValue};
use toml::{Spanned, Table, Value};

/// The old text with the edits that give the table of `new_text`, or `None`.
pub fn merge(old_text: &str, new_text: &str) -> Option<String> {
    let old: Table = old_text.parse().ok()?;
    let new: Table = new_text.parse().ok()?;
    if old == new {
        return Some(old_text.to_string());
    }
    let mut text = old_text.to_string();
    let mut tail = String::new();
    walk(&mut text, &mut tail, new_text, &[], &old, &new)?;
    if !tail.is_empty() {
        append_tables(&mut text, &tail, line_ending(old_text));
    }
    (text.parse::<Table>().ok()? == new).then_some(text)
}

fn sub<'a>(path: &[Seg<'a>], seg: Seg<'a>) -> Vec<Seg<'a>> {
    let mut p = path.to_vec();
    p.push(seg);
    p
}

/// The edits for the keys of one table.
fn walk<'a>(
    text: &mut String,
    tail: &mut String,
    src: &str,
    path: &[Seg<'a>],
    old: &'a Table,
    new: &'a Table,
) -> Option<()> {
    for (key, value) in old.iter().filter(|(key, _)| !new.contains_key(*key)) {
        let p = sub(path, k(key));
        let done = match value {
            Value::Table(_) => delete_table(text, &p).or_else(|_| delete_key(text, &p)),
            _ => delete_key(text, &p),
        };
        *text = done.ok()?;
    }
    // The order of the new text, so a new key gets the place that `init` gives it.
    let order = key_order(src, path);
    let mut entries: Vec<(&String, &Value)> = new.iter().collect();
    entries.sort_by_key(|(key, _)| order.iter().position(|o| o == *key).unwrap_or(usize::MAX));
    for (key, value) in entries {
        let p = sub(path, k(key));
        match old.get(key) {
            None => add(text, tail, src, path, key, value)?,
            Some(o) if o == value => {}
            Some(o) => change(text, tail, src, &p, o, value)?,
        }
    }
    Some(())
}

fn is_tables(items: &[Value]) -> bool {
    !items.is_empty() && items.iter().all(Value::is_table)
}

/// The edit of one key whose value differs.
fn change<'a>(
    text: &mut String,
    tail: &mut String,
    src: &str,
    path: &[Seg<'a>],
    old: &'a Value,
    new: &'a Value,
) -> Option<()> {
    let (saved, saved_tail) = (text.clone(), tail.len());
    let nested = match (old, new) {
        (Value::Table(o), Value::Table(n)) => walk(text, tail, src, path, o, n),
        (Value::Array(o), Value::Array(n)) if is_tables(o) && o.len() == n.len() => {
            o.iter().zip(n).enumerate().try_for_each(|(i, (o, n))| {
                if o == n {
                    return Some(());
                }
                let (Value::Table(o), Value::Table(n)) = (o, n) else {
                    return None;
                };
                walk(text, tail, src, &sub(path, at(i)), o, n)
            })
        }
        _ => None,
    };
    if nested.is_some() {
        return Some(());
    }
    // A form that the key edits cannot reach (an inline table that gets a new
    // key): the whole value is written again, if its form allows it.
    *text = saved;
    tail.truncate(saved_tail);
    // An inline table keeps the order of the new text.
    let raw = inline_text(src, path).filter(|_| new.is_table());
    *text = match raw {
        Some(raw) => set_inline(text, path, &raw)?,
        None => set_value(text, path, new).ok()?,
    };
    Some(())
}

/// A key that the old text lacks: a table goes at the end of the file, with a
/// header. Another value goes into its table.
fn add(
    text: &mut String,
    tail: &mut String,
    src: &str,
    path: &[Seg],
    key: &str,
    value: &Value,
) -> Option<()> {
    let names: Option<Vec<&str>> = path
        .iter()
        .chain(&[k(key)])
        .map(|s| match s {
            Seg::Key(n) => Some(*n),
            Seg::At(_) => None,
        })
        .collect();
    match (value, names) {
        (Value::Table(t), Some(names)) => match table_text(src, &names) {
            Some(own) => {
                if !tail.is_empty() {
                    tail.push('\n');
                }
                tail.push_str(&own);
            }
            None => block(tail, &names, t, false),
        },
        (Value::Array(items), Some(names)) if is_tables(items) => {
            for item in items {
                block(tail, &names, item.as_table()?, true);
            }
        }
        _ => {
            let mut at = path.to_vec();
            at.push(k(key));
            let raw = inline_text(src, &at).filter(|_| value.is_table());
            *text = match raw {
                Some(raw) => insert_raw(text, path, key, &raw, value)?,
                None => insert_keys(text, path, &[(key, value.clone())]).ok()?,
            };
        }
    }
    Some(())
}

/// The node at `path` in the parsed text.
fn node<'d, 'a>(root: &'d DeTable<'a>, path: &[Seg]) -> Option<&'d Spanned<DeValue<'a>>> {
    let mut cur: Option<&'d Spanned<DeValue<'a>>> = None;
    for seg in path {
        let next = match (*seg, cur) {
            (Seg::Key(name), None) => find(root, name),
            (Seg::Key(name), Some(c)) => match c.get_ref() {
                DeValue::Table(t) => find(t, name),
                _ => None,
            },
            (Seg::At(i), Some(c)) => match c.get_ref() {
                DeValue::Array(items) => items.get(i),
                _ => None,
            },
            (Seg::At(_), None) => None,
        };
        cur = Some(next?);
    }
    cur
}

fn find<'d, 'a>(table: &'d DeTable<'a>, name: &str) -> Option<&'d Spanned<DeValue<'a>>> {
    table
        .iter()
        .find(|(key, _)| key.get_ref().as_ref() == name)
        .map(|(_, value)| value)
}

/// The names of the keys of the table at `path`, in the order of the text.
fn key_order(text: &str, path: &[Seg]) -> Vec<String> {
    let Ok(doc) = DeTable::parse(text) else {
        return Vec::new();
    };
    let table = if path.is_empty() {
        Some(doc.get_ref())
    } else {
        node(doc.get_ref(), path).and_then(|v| match v.get_ref() {
            DeValue::Table(t) => Some(t),
            _ => None,
        })
    };
    let mut keys: Vec<(usize, String)> = table
        .map(|t| {
            t.iter()
                .map(|(key, _)| (key.span().start, key.get_ref().to_string()))
                .collect()
        })
        .unwrap_or_default();
    keys.sort();
    keys.into_iter().map(|key| key.1).collect()
}

/// The text of the inline table at `path`, as it stands in `text`.
fn inline_text(text: &str, path: &[Seg]) -> Option<String> {
    let doc = DeTable::parse(text).ok()?;
    let t = &text[node(doc.get_ref(), path)?.span()];
    t.starts_with('{').then(|| t.to_string())
}

/// Replaces the inline table at `path` with the text `raw`, which is an inline
/// table too. `merge` checks the result.
fn set_inline(text: &str, path: &[Seg], raw: &str) -> Option<String> {
    let doc = DeTable::parse(text).ok()?;
    let span = node(doc.get_ref(), path)?.span();
    if !text[span.clone()].starts_with('{') || raw.contains('\n') {
        return None;
    }
    Some(format!("{}{raw}{}", &text[..span.start], &text[span.end..]))
}

/// Adds the key with the inline table `raw` (the text that `init` rendered).
fn insert_raw(text: &str, path: &[Seg], key: &str, raw: &str, value: &Value) -> Option<String> {
    let out = insert_keys(text, path, &[(key, value.clone())]).ok()?;
    let mut at = path.to_vec();
    at.push(k(key));
    set_inline(&out, &at, raw)
}

/// The names of a header line: `[a.b]` gives `a`, `b`. A name that is not a
/// bare key, and a line of an array of tables, give `None`.
fn header_names(line: &str) -> Option<Vec<&str>> {
    let t = line.trim();
    let inner = t.strip_prefix('[')?;
    if inner.starts_with('[') {
        return None;
    }
    let names: Vec<&str> = inner.split(']').next()?.split('.').map(str::trim).collect();
    let bare = |n: &&str| {
        !n.is_empty()
            && n.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    names.iter().all(bare).then_some(names)
}

/// The text of the table `names` and its sub-tables in the new text, with the
/// comment lines right above it. `None` if the new text has no such header.
fn table_text(src: &str, names: &[&str]) -> Option<String> {
    let lines: Vec<&str> = src.split_inclusive('\n').collect();
    let inside = |l: &str| header_names(l).is_some_and(|h| h.starts_with(names));
    let first = lines.iter().position(|l| inside(l))?;
    let mut end = first + 1;
    while end < lines.len() && (!lines[end].trim_start().starts_with('[') || inside(lines[end])) {
        end += 1;
    }
    // The comment lines above the next table belong to it.
    while end > first + 1 && lines[end - 1].trim_start().starts_with('#') {
        end -= 1;
    }
    let mut start = first;
    while start > 0 && lines[start - 1].trim_start().starts_with('#') {
        start -= 1;
    }
    let mut out = lines[start..end].concat();
    let kept = out.trim_end().len();
    out.truncate(kept);
    out.push('\n');
    Some(out)
}

/// The text of a table with a header, and then of its sub-tables.
fn block(out: &mut String, names: &[&str], table: &Table, entry: bool) {
    if !out.is_empty() {
        out.push('\n');
    }
    let name: Vec<String> = names.iter().map(|n| key_text(n)).collect();
    let (open, close) = if entry { ("[[", "]]") } else { ("[", "]") };
    out.push_str(&format!("{open}{}{close}\n", name.join(".")));
    for (key, value) in table.iter().filter(|(_, v)| !is_block(v)) {
        out.push_str(&format!("{} = {}\n", key_text(key), render_value(value)));
    }
    for (key, value) in table.iter().filter(|(_, v)| is_block(v)) {
        let mut inner = names.to_vec();
        inner.push(key);
        match value {
            Value::Table(t) => block(out, &inner, t, false),
            Value::Array(items) => items
                .iter()
                .filter_map(Value::as_table)
                .for_each(|t| block(out, &inner, t, true)),
            _ => {}
        }
    }
}

fn is_block(v: &Value) -> bool {
    match v {
        Value::Table(_) => true,
        Value::Array(items) => is_tables(items),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "# the pin\nspec-dna = \"0.10.4\"  # kept\nprofile = \"standard\"\n\n[change]\n# the policy\npolicy = \"three-class\"  # why\napproval = \"branch\"\n\n[harness.roles]\nverifier = { claude-code = \"opus\", effort = \"high\" } # the verifier\nhelper = { claude-code = \"haiku\" }\n\n[[roots]]\npath = \"docs\"  # root\ntype = \"mixed\"\n";

    fn same_table(a: &str, b: &str) {
        assert_eq!(a.parse::<Table>().unwrap(), b.parse::<Table>().unwrap());
    }

    #[test]
    fn an_equal_table_keeps_the_old_text() {
        let new = "spec-dna=\"0.10.4\"\nprofile=\"standard\"\n[change]\npolicy=\"three-class\"\napproval=\"branch\"\n[harness.roles]\nverifier={claude-code=\"opus\",effort=\"high\"}\nhelper={claude-code=\"haiku\"}\n[[roots]]\npath=\"docs\"\ntype=\"mixed\"\n";
        assert_eq!(merge(OLD, new).as_deref(), Some(OLD));
    }

    #[test]
    fn a_changed_value_changes_only_its_bytes() {
        let new = OLD
            .replace("\"standard\"", "\"strict\"")
            .replace("\"opus\"", "\"sonnet\"")
            .replace("# the verifier", "# gone");
        let out = merge(OLD, &new).unwrap();
        let want = OLD
            .replace("\"standard\"", "\"strict\"")
            .replace("\"opus\"", "\"sonnet\"");
        assert_eq!(out, want);
        same_table(&out, &new);
    }

    #[test]
    fn a_removed_key_a_new_key_and_a_new_table_keep_the_rest() {
        let new = "spec-dna = \"0.10.4\"\nprofile = \"standard\"\nexclude = [\"x\"]\n\n[change]\npolicy = \"three-class\"\n\n[harness.roles]\nverifier = { claude-code = \"opus\", effort = \"high\" }\nhelper = { claude-code = \"haiku\" }\n\n[budgets.note]\nsoft = 1\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";
        let out = merge(OLD, new).unwrap();
        assert!(out.contains("# the pin\n") && out.contains("# the policy\n"));
        assert!(out.contains("# the verifier\n") && out.contains("path = \"docs\"  # root\n"));
        assert!(!out.contains("approval"));
        assert!(out.contains("exclude = [\"x\"]\n"));
        assert!(out.ends_with("[budgets.note]\nsoft = 1\n"));
        same_table(&out, new);
    }

    #[test]
    fn an_inline_table_that_gets_a_key_is_written_again() {
        let new = OLD.replace("effort = \"high\"", "effort = \"high\", fallback = [\"a\"]");
        let out = merge(OLD, &new).unwrap();
        same_table(&out, &new);
        assert!(out.contains("# the policy\n"));
    }

    #[test]
    fn crlf_and_no_final_newline_stay() {
        let old = OLD.replace('\n', "\r\n");
        let old = old.trim_end().to_string();
        let new = OLD.replace("\"standard\"", "\"lite\"") + "[evals]\ndir = \"e\"\n";
        let out = merge(&old, &new).unwrap();
        assert!(out.starts_with("# the pin\r\n"));
        assert!(out.contains("profile = \"lite\"\r\n"));
        assert!(out.ends_with("dir = \"e\"\r\n"));
        same_table(&out, &new);
    }

    #[test]
    fn another_number_of_entries_gives_none() {
        let new = format!("{OLD}\n[[roots]]\npath = \"x\"\ntype = \"mixed\"\n");
        assert_eq!(merge(OLD, &new), None);
    }
}
