//! The body of an approved artifact (ADR 0057, SD943). `body` gives the lines
//! that the check compares: the text of an intent, a spec or a plan without
//! its front matter and without the edits that are part of doing the work.
//! `first_change` gives the first line that 2 bodies do not share.

use crate::change;
use crate::frontmatter;
use crate::parse::{self, ItemSection};

/// The sections that the builder writes while it does the work (ADR 0057).
const FREE_SECTIONS: [&str; 2] = ["Deviations", "Lessons"];

/// The way out of SD943 and of the stop of `finish`, for the approval of the
/// branch (ADR 0057).
const WAY_OUT: &str = "set the artifact to `draft` in a commit and approve it again with an approval commit, or put the text back";

/// The same for `approval = "base"`, which counts no approval commit of the
/// branch: the new approval comes in a later pull request.
const WAY_OUT_BASE: &str = "set the artifact to `draft` in a pull request, merge it, and approve it again in a later pull request, or put the text back";

/// The way out for a project and a walk of the branch that counts approval
/// commits (`branch`).
pub fn way_out_for(branch: bool) -> &'static str {
    if branch { WAY_OUT } else { WAY_OUT_BASE }
}

/// The way out that the configuration of the project gives.
pub fn way_out(config: &crate::config::Config) -> &'static str {
    way_out_for(config.change_approval == crate::config::Approval::Branch)
}

/// The most characters of the differing part of a line that the message of
/// SD943 shows (ADR 0058).
pub const SHOWN: usize = 200;

/// The characters of a changed line that the message shows before the first
/// character that differs, and after the last one (ADR 0058).
const CONTEXT: usize = 40;

/// The lines of a body, each with its line in the file (from 1).
#[derive(Debug, PartialEq, Eq)]
pub struct Body {
    pub lines: Vec<(u32, String)>,
    /// The items that a command reads, each with its line and its form: the
    /// section, the text with no work label and no link destination, and the
    /// `Files:` and `Verify:` of a task as the reader of tasks gives them. A
    /// blank line or a line break changes no line of `lines`, but it can change
    /// what the parser reads, and so it changes this list.
    pub read: Vec<(u32, String)>,
    /// Each task of `lines`: its first line, the item as it is in the file, from
    /// the start of its first line, and the text that the parser gives for it.
    /// `first_change` reads them to name the line of a task that changed.
    tasks: Vec<(u32, String, String)>,
    /// The labels of `[change] free-task-fields`.
    free: Vec<String>,
}

/// The body of `text` in the form that SD943 compares:
///
/// - no front matter, so a field is no text, but the `class`, which the gate reads;
/// - no end of line, no space at the end of a line and no blank line;
/// - the task box of an item of `Order` is never ticked, and the labels `Skip:`
///   and `Actual:` of a task, and the labels of `fields` (`[change]
///   free-task-fields`), are cut with their values;
/// - no prose of a section `Deviations` or `Lessons`, up to the next heading of
///   level 1 or 2, and no deviation; a list that a command reads (`Delta`,
///   `Files` and the others), wherever it stands, stays;
/// - no destination of a link, as `spec-dna mv` rewrites it.
pub fn body(text: &str, fields: &[String]) -> Body {
    let start = frontmatter::split(text).map_or(0, |(_, off)| off);
    let parsed = parse::parse(text);
    let mut tasks: Vec<_> = parsed
        .items
        .iter()
        .filter(|i| i.section == ItemSection::Order && i.task.is_some())
        .collect();
    tasks.sort_by_key(|i| i.range.start);
    // The free sections are the chunks of the parser, so a fence, a comment or a
    // heading form is read as the other checks read it. A section ends at the next
    // chunk of level 1 or 2.
    let free: Vec<(usize, usize)> = parsed
        .chunks
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            c.level == 2
                && FREE_SECTIONS
                    .iter()
                    .any(|s| c.heading.eq_ignore_ascii_case(s))
        })
        .map(|(i, c)| {
            let end = parsed.chunks[i + 1..]
                .iter()
                .find(|n| n.level <= 2)
                .map_or(text.len(), |n| n.start as usize);
            (c.start as usize, end)
        })
        .collect();
    // The items that a command reads: each item of a section but `Deviations`,
    // wherever it stands in the file (a list under a `Delta` or a `Files` heading
    // inside a free section, a quote). A line that such an item touches is
    // compared. The prose of a free section, and the deviations, are free (ADR
    // 0057).
    let mut read: Vec<(usize, usize)> = parsed
        .items
        .iter()
        .filter(|i| i.section != ItemSection::Deviations)
        .map(|i| (i.range.start as usize, i.range.end as usize))
        .collect();
    // A heading that names a section of items decides which section the items
    // under it belong to, so it is read too.
    read.extend(
        parsed
            .chunks
            .iter()
            .filter(|c| {
                ItemSection::from_heading(&c.heading)
                    .is_some_and(|s| s != ItemSection::Deviations && (!s.is_new() || c.level == 2))
            })
            .map(|c| (c.start as usize, c.start as usize + 1)),
    );
    // The class is read by the gate, so it is part of the body.
    let mut lines: Vec<(u32, String)> = parsed
        .front_matter
        .as_ref()
        .and_then(|f| f.get("class"))
        .map(|(v, line)| match v {
            frontmatter::Value::Str(c) => (line, format!("class: {}", c.trim())),
            other => (line, format!("class: {other:?}")),
        })
        .into_iter()
        .collect();
    let mut offset = start;
    let first = 1 + text[..start].matches('\n').count() as u32;
    let mut skip_to = 0;
    let mut task_src = Vec::new();
    for (n, raw) in (first..).zip(text[start..].split_inclusive('\n')) {
        let from = offset;
        offset += raw.len();
        let hidden = free.iter().any(|(s, e)| (*s..*e).contains(&from))
            && !read.iter().any(|(s, e)| *s < offset && *e > from);
        if from < skip_to || hidden {
            continue;
        }
        if let Some(item) = tasks
            .iter()
            .find(|i| (from..offset).contains(&(i.range.start as usize)))
        {
            skip_to = item.range.end as usize;
            lines.push((n, task_form(&text[from..skip_to], &item.text, fields)));
            task_src.push((n, text[from..skip_to].to_string(), item.text.clone()));
            continue;
        }
        lines.push((n, raw.trim_end().to_string()));
    }
    // The destinations of the links go from the joined text, with its blank
    // lines, as the reader of links finds a definition only after a blank line,
    // and a definition may go over more than 1 line. If a cut joins lines, the
    // lines of the file are no more known, and each line is the first one. The
    // blank lines go last.
    let joined: Vec<&str> = lines.iter().map(|(_, l)| l.as_str()).collect();
    let stripped = parse::strip_link_destinations(&joined.join("\n"));
    let cut: Vec<&str> = stripped.split('\n').collect();
    let same = cut.len() == lines.len();
    let mut items: Vec<&parse::ListItem> = parsed
        .items
        .iter()
        .filter(|i| i.section != ItemSection::Deviations)
        .collect();
    items.sort_by_key(|i| i.range.start);
    let read = items
        .into_iter()
        .map(|i| (i.line, item_form(i, fields)))
        .collect();
    Body {
        read,
        tasks: task_src,
        free: fields.to_vec(),
        lines: cut
            .into_iter()
            .enumerate()
            .map(|(i, l)| (if same { lines[i].0 } else { 1 }, l.trim_end()))
            .filter(|(_, l)| !l.is_empty())
            .map(|(n, l)| (n, l.to_string()))
            .collect(),
    }
}

/// The form of an item that a command reads (see [`Body::read`]).
fn item_form(item: &parse::ListItem, free: &[String]) -> String {
    let one_line = |t: &str| {
        parse::strip_link_destinations(t)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut form = format!("{} ", item.section as u8);
    // A free field also ends the value before it, so the reader of the task
    // gets the text without the field.
    let cut;
    let item = if free.is_empty() {
        item
    } else {
        cut = parse::ListItem {
            text: change::without_work_labels(&item.text, free),
            ..item.clone()
        };
        &cut
    };
    let task = (item.section == ItemSection::Order && item.task.is_some())
        .then(|| change::parse_task(item))
        .flatten();
    match task {
        Some(t) => {
            // The labels come from the text of the file, before the cut of the
            // links, as the reader of tasks takes them.
            form.push_str(&one_line(&change::without_work_labels(&item.text, free)));
            // A link in `Files:` or `Verify:` has the destination that `mv`
            // rewrites, so the cut applies to the values too.
            let cut = |v: &Option<String>| v.as_deref().map(one_line);
            form.push_str(&format!(
                " | files {:?} | verify {:?}",
                cut(&t.files_text),
                cut(&t.verify)
            ));
        }
        None => {
            // A blank line splits an item in paragraphs, and a delta line is one
            // paragraph: the break stays as a mark.
            let marked = item
                .text
                .lines()
                .map(str::trim)
                .collect::<Vec<_>>()
                .split(|l| l.is_empty())
                .filter(|p| !p.is_empty())
                .map(|p| p.join(" "))
                .collect::<Vec<_>>()
                .join(" \u{b6} ");
            form.push_str(&one_line(&marked));
            form.push_str(if item.nested { " (nested)" } else { "" });
        }
    }
    form
}

/// The form of a task: the box is open, the work labels are cut, and the
/// spaces are single. `whole` is the item as it is in the file, from the start
/// of its first line, and `text` is the text that the parser gives for it.
fn task_form(whole: &str, text: &str, free: &[String]) -> String {
    let (before, after) = match whole.find(text).filter(|_| !text.is_empty()) {
        Some(i) => (&whole[..i], &whole[i + text.len()..]),
        None => (whole, ""),
    };
    // The marker before the box, with its indent, is part of the form.
    let marker: String = before
        .split_whitespace()
        .next()
        .map(str::to_string)
        .unwrap_or_default();
    let indent = &before[..before.len() - before.trim_start().len()];
    let cut = change::without_work_labels(text, free);
    let joined = format!("{cut} {after}");
    let words: Vec<&str> = joined.split_whitespace().collect();
    format!("{indent}{marker} [ ] {}", words.join(" "))
}

/// The first place where `head` differs from `approved`: the line of `head`
/// and the text that the message shows (ADR 0058). `None` if the bodies are the
/// same.
///
/// - A line that changed: the line of the head, and the part of it that
///   differs from the approved line ([`window`]). A task is one line of the
///   body, so for a task the line is the first one of its text that differs.
/// - A line that the head added: the line, and its first characters.
/// - A line that the head lost: the line that stands in its place, or the last
///   one of the head, and the approved line.
pub fn first_change(approved: &Body, head: &Body) -> Option<(u32, String)> {
    let (a, h) = (&approved.lines, &head.lines);
    let i = a.iter().zip(h).take_while(|(x, y)| x.1 == y.1).count();
    if i == a.len() && i == h.len() {
        // The same lines: the parser can still read other items from them.
        let k = (0..approved.read.len().max(head.read.len()))
            .find(|&k| approved.read.get(k).map(|r| &r.1) != head.read.get(k).map(|r| &r.1))?;
        return Some(match head.read.get(k) {
            Some((n, f)) => (
                *n,
                format!("(what a command reads from this line changed) {}", clip(f)),
            ),
            None => (
                head.read.last().map_or(1, |r| r.0),
                format!(
                    "(an item that a command reads is gone) {}",
                    clip(&approved.read[k].1)
                ),
            ),
        });
    }
    let same = |x: &[(u32, String)], y: &[(u32, String)]| {
        x.len() == y.len() && x.iter().zip(y).all(|(p, q)| p.1 == q.1)
    };
    // The line where a lost line stood: the line that took its place.
    let gone = |l: &str| {
        let line = h.get(i).map_or_else(|| last_line(head), |x| x.0);
        (
            line,
            format!("(a line of the approved text is gone) {}", clip(l)),
        )
    };
    // A block of lines that the head adds or loses: the rest of the body is the
    // same.
    if h.len() > a.len() && same(&h[h.len() - (a.len() - i)..], &a[i..]) {
        return Some((h[i].0, clip(&h[i].1)));
    }
    if a.len() > h.len() && same(&a[a.len() - (h.len() - i)..], &h[i..]) {
        return Some(gone(&a[i].1));
    }
    // The lines at `i` both exist here: the cases above take a block at the end.
    let (Some(x), Some(y)) = (a.get(i), h.get(i)) else {
        return None;
    };
    let line = match (
        approved.tasks.iter().find(|t| t.0 == x.0),
        head.tasks.iter().find(|t| t.0 == y.0),
    ) {
        (Some(old), Some(new)) => task_line(old, new, &head.free),
        _ => y.0,
    };
    Some((line, window(&x.1, &y.1)))
}

/// The last line of the body of `head`: for a task, its last line of the file.
fn last_line(head: &Body) -> u32 {
    let Some(&(n, _)) = head.lines.last() else {
        return 1;
    };
    match head.tasks.iter().find(|t| t.0 == n) {
        Some((_, whole, _)) => n + whole.trim_end().matches('\n').count() as u32,
        None => n,
    }
}

/// The first line of the task `new` whose text, up to it, is not the start of the
/// form of the task `old`, or is a start that ends in the middle of a line of
/// `old`. If the text of `new` is only a start of `old`, the last line of `new`.
/// A free edit before it does not count, as the forms cut it.
fn task_line(old: &(u32, String, String), new: &(u32, String, String), free: &[String]) -> u32 {
    // The form of the text of the task up to the end of each of its lines.
    let forms = |t: &(u32, String, String)| {
        let whole = t.1.trim_end();
        // The first byte of the text in the item, so that a start of the item
        // keeps the text up to the end of the line.
        let at = whole.find(&t.2).filter(|_| !t.2.is_empty());
        let ends = whole
            .match_indices('\n')
            .map(|(k, _)| k + 1)
            .chain(Some(whole.len()));
        ends.map(|end| {
            let part = at.map_or("", |k| &whole[k..end.max(k).min(k + t.2.len())]);
            parse::strip_link_destinations(&task_form(&whole[..end], part, free))
        })
        .collect::<Vec<_>>()
    };
    let cuts = forms(old);
    let target = cuts.last().cloned().unwrap_or_default();
    let new_forms = forms(new);
    for (j, f) in new_forms.iter().enumerate() {
        let is_start = target.starts_with(f.as_str())
            && target[f.len()..].chars().next().is_none_or(|c| c == ' ');
        // A start of the old form is a start of one of its lines only if the old
        // form has a line that ends there: else a word of this line is gone.
        let at_end = j + 1 == new_forms.len() || cuts.iter().any(|c| c.len() == f.len());
        if !(is_start && at_end) {
            return new.0 + j as u32;
        }
    }
    new.0 + new_forms.len().saturating_sub(1) as u32
}

/// The first `SHOWN` characters of `text`, with `...` if it is longer.
fn clip(text: &str) -> String {
    let mut chars = text.chars();
    let shown: String = chars.by_ref().take(SHOWN).collect();
    if chars.next().is_some() {
        format!("{shown}...")
    } else {
        shown
    }
}

/// The part of `head` that differs from `approved`, with `CONTEXT` characters
/// before it and after it. The cut is at a character, and `...` marks it. A
/// differing part of more than `SHOWN` characters is cut, and no context follows.
fn window(approved: &str, head: &str) -> String {
    let (a, h): (Vec<char>, Vec<char>) = (approved.chars().collect(), head.chars().collect());
    let start = a.iter().zip(&h).take_while(|(x, y)| x == y).count();
    let tail = a[start..]
        .iter()
        .rev()
        .zip(h[start..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let from = start.saturating_sub(CONTEXT);
    let stop = h.len() - tail;
    let (end, cut) = if stop - start > SHOWN {
        (start + SHOWN, true)
    } else {
        ((stop + CONTEXT).min(h.len()), false)
    };
    let part: String = h[from..end].iter().collect();
    let before = if from > 0 { "..." } else { "" };
    let after = if cut || end < h.len() { "..." } else { "" };
    format!("{before}{part}{after}")
}

/// The count of the lines that differ between `approved` and `head`. A line
/// that the head replaces counts once. If the lines are the same as a set, the
/// count is the count of the places where the order differs, and if the lines
/// are the same, it is the count of the items that a command reads and that
/// differ. It is at least 1 when `first_change` gives a place.
pub fn changed_count(approved: &Body, head: &Body) -> usize {
    use std::collections::HashMap;
    let mut seen: HashMap<&str, i64> = HashMap::new();
    for (_, l) in &approved.lines {
        *seen.entry(l.as_str()).or_default() += 1;
    }
    for (_, l) in &head.lines {
        *seen.entry(l.as_str()).or_default() -= 1;
    }
    let gone: i64 = seen.values().filter(|n| **n > 0).sum();
    let added: i64 = seen.values().filter(|n| **n < 0).map(|n| -n).sum();
    let n = gone.max(added) as usize;
    if n > 0 {
        return n;
    }
    let moved = approved
        .lines
        .iter()
        .zip(&head.lines)
        .filter(|(a, h)| a.1 != h.1)
        .count();
    if moved > 0 {
        return moved;
    }
    let len = approved.read.len().max(head.read.len());
    (0..len)
        .filter(|&k| approved.read.get(k).map(|r| &r.1) != head.read.get(k).map(|r| &r.1))
        .count()
        .max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The body with no free field of `[change] free-task-fields`.
    fn body(text: &str) -> Body {
        super::body(text, &[])
    }

    #[test]
    fn the_count_of_changed_lines_counts_a_replaced_line_once() {
        let a = body(PLAN);
        assert_eq!(changed_count(&a, &a), 1, "same body: the floor is 1");
        let b = body(&PLAN.replace("Then this.", "Then that."));
        assert_eq!(changed_count(&a, &b), 1);
        let c = body(&format!("{PLAN}\n## Extra\n\n- One.\n- Two.\n"));
        assert_eq!(changed_count(&a, &c), 3);
        let d = body(&PLAN.replace("## Risks\n\n- None.\n", ""));
        assert_eq!(changed_count(&a, &d), 2);
        let e = body(&PLAN.replace(
            "- [ ] t1: Do it. Files: `a.rs`. Verify: a test.\n- [ ] t2: Then this.\n",
            "- [ ] t2: Then this.\n- [ ] t1: Do it. Files: `a.rs`. Verify: a test.\n",
        ));
        assert_eq!(changed_count(&a, &e), 2, "a swap moves 2 lines");
    }

    const PLAN: &str = "---\nstatus: approved\n---\n# P\n\n## Files\n\n- `a.rs` The file.\n\n## Order\n\nSee [the spec](spec.md).\n\n- [ ] t1: Do it. Files: `a.rs`. Verify: a test.\n- [ ] t2: Then this.\n\n## Risks\n\n- None.\n";

    fn texts(b: &Body) -> Vec<&str> {
        b.lines.iter().map(|l| l.1.as_str()).collect()
    }

    #[test]
    fn the_front_matter_is_not_in_the_body() {
        let b = body(PLAN);
        assert!(!texts(&b).iter().any(|l| l.contains("status")), "{b:?}");
        assert_eq!(b.lines[0], (4, "# P".to_string()));
    }

    #[test]
    fn a_tick_a_skip_and_an_actual_do_not_change_the_body() {
        let a = body(PLAN);
        for edited in [
            PLAN.replace("- [ ] t1", "- [x] t1"),
            PLAN.replace("Verify: a test.", "Verify: a test. Skip: no need."),
            PLAN.replace("Verify: a test.", "Verify: a test. Actual: 2."),
            PLAN.replace("Then this.", "Then this. Actual: 1. Skip: done."),
            PLAN.replace("(spec.md)", "(../x/spec.md)"),
            PLAN.replace("## Risks", "## Risks  "),
            PLAN.replace('\n', "\r\n"),
        ] {
            assert_eq!(first_change(&a, &body(&edited)), None, "{edited}");
        }
    }

    #[test]
    fn an_edit_of_a_task_that_is_no_work_label_changes_the_body() {
        let a = body(PLAN);
        for edited in [
            PLAN.replace("Do it.", "Do that."),
            PLAN.replace("Files: `a.rs`. Verify", "Files: `b.rs`. Verify"),
            PLAN.replace("Verify: a test.", "Verify: nothing."),
            PLAN.replace("- None.", "- None. A risk."),
            PLAN.replace("## Risks", "## Risks\n\nA line."),
        ] {
            assert!(first_change(&a, &body(&edited)).is_some(), "{edited}");
        }
    }

    #[test]
    fn a_label_in_a_code_span_is_text() {
        let a = body(&PLAN.replace("Then this.", "Then `Skip: x`."));
        let b = body(&PLAN.replace("Then this.", "Then `Skip: y`."));
        assert!(first_change(&a, &b).is_some());
    }

    #[test]
    fn the_free_sections_end_at_the_next_heading_of_level_2() {
        let a = body(PLAN);
        let with = format!(
            "{PLAN}\n## Deviations\n\n- d1 (plan): A step.\n\n### A part\n\nText.\n\n## Lessons\n\n- One.\n"
        );
        assert_eq!(first_change(&a, &body(&with)), None);
        let after =
            format!("{PLAN}\n## Deviations\n\n- d1 (plan): A step.\n\n## Notes\n\nA line.\n");
        let (n, line) = first_change(&a, &body(&after)).unwrap();
        assert_eq!(line, "## Notes");
        assert!(n > 17, "{n}");
    }

    #[test]
    fn the_destination_of_a_definition_is_not_text() {
        let t = |d: &str| {
            format!("# T\n\nA line [ref].\n\n[ref]: {d}\n\n- An item.\n\n[two]: <{d}> \"Title\"\n")
        };
        assert_eq!(
            first_change(&body(&t("a.md")), &body(&t("../b/c.md"))),
            None
        );
    }

    #[test]
    fn a_fence_in_a_list_item_is_a_fence() {
        // The close of each form leaves no open fence: a tick and a new free
        // section after the block are free edits.
        let forms = [
            "- ```sh\n  run\n  ```",
            "1. ```sh\n   run\n   ```",
            "   ```sh\nrun\n   ```",
            "````md\n```\n````",
            "~~~\nrun\n~~~",
        ];
        for form in forms {
            let a =
                format!("# T\n\n## Order\n\n{form}\n\n- [ ] t1: Do it.\n\n## Proof\n\n{form}\n");
            let b = a.replace("- [ ] t1", "- [x] t1") + "\n## Deviations\n\n- d1: A step.\n";
            assert_eq!(first_change(&body(&a), &body(&b)), None, "{form}");
        }
    }

    #[test]
    fn inline_code_at_the_start_of_a_line_is_no_fence() {
        let a = "# T\n\n```sh``` is a word.\n\n## Order\n\n- [ ] t1: Do it.\n";
        let b = a.replace("- [ ] t1", "- [x] t1") + "\n## Lessons\n\n- A lesson.\n";
        assert_eq!(first_change(&body(a), &body(&b)), None);
    }

    #[test]
    fn the_parser_decides_fences_and_headings() {
        // Forms that the tool reads as code or as a heading: a tick and a free
        // section after them are free edits, and an edit after a setext heading
        // that ends a free section is a change.
        let forms = [
            "> ```\n> run\n\nText after.",
            "- ```sh\n  run\n  ```",
            "<!--\n```\n-->",
            "    ```\n    run",
        ];
        for form in forms {
            let a = format!("# T\n\n{form}\n\n## Order\n\n- [ ] t1: Do it.\n\n## Risks\n\n- A.\n");
            let b = a.replace("- [ ] t1", "- [x] t1") + "\n## Deviations\n\n- d1: A step.\n";
            assert_eq!(first_change(&body(&a), &body(&b)), None, "{form}");
        }
        let a = "# T\n\n## Deviations\n\n- d1: A step.\n\nRisks\n-----\n\n- A risk.\n";
        let b = a.replace("- A risk.", "- Another risk.");
        assert!(first_change(&body(a), &body(&b)).is_some());
        let c = a.replace("- d1: A step.", "- d1: Another step.");
        assert_eq!(first_change(&body(a), &body(&c)), None);
    }

    #[test]
    fn a_delta_under_a_free_section_is_compared() {
        let a = "# T\n\n## Deviations\n\n### Delta\n\n- ADD requirements/valves#a: The valve SHALL close.\n\n## Risks\n\n- A.\n";
        let b = a.replace("SHALL close", "SHALL open");
        assert!(first_change(&body(a), &body(&b)).is_some());
        // A line with no `Delta` heading is a line of the free section.
        let c = "# T\n\n## Deviations\n\n- ADD requirements/valves#a: The valve SHALL close.\n";
        let d = c.replace("SHALL close", "SHALL open");
        assert_eq!(first_change(&body(c), &body(&d)), None);
    }

    /// What the commands read from a text: each item of a section but `Deviations`,
    /// as `finish` and the other commands see it.
    fn read(text: &str) -> Vec<(u8, String)> {
        let mut v: Vec<(u8, String)> = parse::parse(text)
            .items
            .iter()
            .filter(|i| i.section != ItemSection::Deviations)
            .map(|i| {
                (
                    i.section as u8,
                    i.text.split_whitespace().collect::<Vec<_>>().join(" "),
                )
            })
            .collect();
        v.sort();
        v
    }

    #[test]
    fn each_form_that_hid_a_delta_or_a_files_list_is_compared() {
        let delta = "- ADD requirements/valves#a: The valve SHALL close.";
        let heads = [
            "## Deviations\n\n### Delta\n\n",
            "## Lessons\n\n### Delta\n\n",
            "## **Deviations**\n\n### **Delta**\n\n",
            "Deviations\n----------\n\n#### Delta\n\n",
            "## Deviations\n\n### Files\n\n",
        ];
        let wraps = [("", ""), ("> ", "> ")];
        for head in heads {
            for (first, rest) in wraps {
                let line = |t: &str| format!("{first}{t}\n{rest}- nested\n");
                let a = format!("# T\n\n{head}{}\n## Risks\n\n- A.\n", line(delta));
                let b = a.replace("SHALL close", "SHALL open");
                let b2 = a.replace("- nested", "- nested two");
                for e in [&b, &b2] {
                    if read(&a) != read(e) {
                        assert!(
                            first_change(&body(&a), &body(e)).is_some(),
                            "{head:?} {first:?}"
                        );
                    }
                }
                // A line that no command reads stays free.
                let c = a.replace("## Risks", "Text.\n\n## Risks");
                if read(&a) == read(&c) {
                    assert_eq!(first_change(&body(&a), &body(&c)), None, "{head:?}");
                }
            }
        }
        // The cases that matter, by name.
        let a = format!("# T\n\n## Deviations\n\n### Delta\n\n> {delta}\n");
        let b = a.replace("SHALL close", "SHALL open");
        assert!(first_change(&body(&a), &body(&b)).is_some(), "quote");
        let a = "# T\n\n## Deviations\n\n### Files\n\n- `src/a.rs` A.\n";
        let b = format!("{a}- `src/b.rs` B.\n");
        assert!(first_change(&body(a), &body(&b)).is_some(), "files");
        // The prose of a free section with a bold or a setext heading is free.
        let a = "# T\n\n## **Deviations**\n\n- d1: A step.\n\nLessons\n-------\n\nA lesson.\n";
        let b = a
            .replace("A step", "Another step")
            .replace("A lesson", "More");
        assert_eq!(first_change(&body(a), &body(&b)), None);
    }

    #[test]
    fn a_blank_line_or_a_line_break_that_changes_what_is_read_is_a_change() {
        let d = "- ADD requirements/valves#a: The valve SHALL close.";
        // A blank line ends an HTML block, so a line inside it becomes a delta line.
        let a = format!(
            "# T\n\n## Delta\n\n{d}\n\n<details><summary>x</summary>\n- ADD requirements/valves#b: Evil.\n</details>\n"
        );
        let b = a.replace("</summary>\n", "</summary>\n\n");
        assert_ne!(read(&a), read(&b), "the parser reads a new line");
        assert!(first_change(&body(&a), &body(&b)).is_some(), "html block");
        // A line break inside a task puts a label in the scope.
        let a = "# P\n\n## Order\n\n- [ ] t1: Edit it.\n  - Files: `src/evil.py`\n";
        let b = "# P\n\n## Order\n\n- [ ] t1: Edit it. Files: `src/evil.py`\n";
        assert!(first_change(&body(a), &body(b)).is_some(), "task break");
        // A label in a link title is read by the reader of tasks.
        let a = "# P\n\n## Order\n\n- [ ] t1: Edit [it](x.md).\n";
        let b = "# P\n\n## Order\n\n- [ ] t1: Edit [it](x.md \"y Files: `src/evil.py`\").\n";
        assert!(first_change(&body(a), &body(b)).is_some(), "link title");
        // A heading that goes changes the section of the item under it.
        let a = "# T\n\n## Lessons\n\n### Order\n\n#### Delta\n\n#### Notes\n\n- ADD requirements/v#a: Evil.\n";
        let b = a.replace("#### Notes\n\n", "");
        assert!(first_change(&body(a), &body(&b)).is_some(), "heading");
        // A blank line between 2 paragraphs reads nothing new: it stays free.
        let a = "# T\n\nOne.\nTwo.\n";
        assert_eq!(first_change(&body(a), &body("# T\n\nOne.\n\nTwo.\n")), None);
    }

    #[test]
    fn a_link_in_a_task_label_is_free_and_a_paragraph_break_is_not() {
        let a = "# P\n\n## Order\n\n- [ ] t1: Do it. Files: `a.rs`. Verify: see [the link](../a/x.md).\n";
        let b = a.replace("../a/x.md", "../b/y.md");
        assert_eq!(first_change(&body(a), &body(&b)), None, "mv");
        let a = "# T\n\n## Delta\n\n- ADD requirements/v#a: Text.\n\n  A note.\n";
        let b = a.replace("Text.\n\n  A note.", "Text.\n  A note.");
        assert!(first_change(&body(a), &body(&b)).is_some(), "paragraph");
    }

    #[test]
    fn the_class_is_part_of_the_body() {
        let a = "---\nstatus: accepted\nclass: routine\n---\n# T\n\n## Intent\n\nA.\n";
        let b = a.replace("routine", "higher-risk");
        assert!(first_change(&body(a), &body(&b)).is_some());
        let c = a.replace("status: accepted", "status: accepted\nareas: [x]");
        assert_eq!(first_change(&body(a), &body(&c)), None);
    }

    /// A property of the rule: if the items that a command reads differ between
    /// an approved text and an edited one, SD943 sees a change. The texts are
    /// built at random from forms that hid a line in a free section.
    #[test]
    fn a_change_of_what_a_command_reads_is_never_free() {
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((seed >> 33) as usize) % n
        };
        let heads = [
            "## Delta",
            "## Deviations\n\n### Delta",
            "## Lessons\n\n#### Delta",
            "## **Deviations**\n\n### Delta",
            "Deviations\n----------\n\n### Files",
            "## Files",
            "## Deviations\n\n### Files",
            "## Order",
            "## Deviations\n\n### Order",
            "## Concerns",
            "## Lessons\n\n## Invariants",
            "## Deviations",
            "## Delta\n\n<details><summary>x</summary>",
            "## Lessons\n\n<div>",
        ];
        let marks = ["- ", "* ", "1. ", "> - ", "> * ", "- [ ] ", "  - "];
        for _ in 0..600 {
            let mut parts: Vec<(usize, usize, String)> = Vec::new();
            for _ in 0..(1 + next(4)) {
                parts.push((
                    next(heads.len()),
                    next(marks.len()),
                    format!("t{}", next(6)),
                ));
            }
            let build = |p: &[(usize, usize, String)]| {
                let mut t = String::from("---\nstatus: approved\n---\n# T\n\n");
                for (h, m, x) in p {
                    t.push_str(&format!(
                        "{}\n\n{}ADD requirements/v#{x}: Text {x}.\n\n",
                        heads[*h], marks[*m]
                    ));
                }
                t.push_str("## Risks\n\n- A.\n");
                t
            };
            let a = build(&parts);
            let mut edited = parts.clone();
            match next(4) {
                0 => {
                    let i = next(edited.len());
                    edited[i].2 = format!("u{}", next(6));
                }
                1 => edited.push((next(heads.len()), next(marks.len()), "n".to_string())),
                2 => {
                    edited.remove(next(edited.len()));
                }
                _ => {
                    let i = next(edited.len());
                    edited[i].0 = next(heads.len());
                }
            }
            let mut b = build(&edited);
            // A blank line that goes or comes changes no line of the text, but it
            // can change what the parser reads.
            if next(3) == 0 {
                let at: Vec<usize> = b.match_indices('\n').map(|m| m.0).collect();
                let k = at[next(at.len())];
                if b[k..].starts_with("\n\n") {
                    b.replace_range(k..k + 1, "");
                } else {
                    b.insert(k, '\n');
                }
            }
            if read(&a) != read(&b) {
                assert!(
                    first_change(&body(&a), &body(&b)).is_some(),
                    "a command reads a change that SD943 does not see:\n{a}\n---\n{b}"
                );
            }
        }
    }

    #[test]
    fn a_fence_hides_a_heading() {
        let t = "# T\n\n```\n## Deviations\n```\n\nA line.\n";
        let b = body(t);
        assert!(texts(&b).contains(&"A line."), "{b:?}");
    }

    #[test]
    fn a_line_that_is_gone_is_a_change() {
        let a = body(PLAN);
        let b = body(&PLAN.replace("\n## Risks\n\n- None.\n", ""));
        let (_, line) = first_change(&a, &b).unwrap();
        assert!(line.contains("is gone") || line.contains("None") || !line.is_empty());
        assert!(first_change(&b, &a).is_some());
    }

    #[test]
    fn the_line_of_a_change_is_the_line_of_the_file() {
        let a = body(PLAN);
        let b = body(&PLAN.replace("- None.", "- None. A risk."));
        let (n, line) = first_change(&a, &b).unwrap();
        assert_eq!(line, "- None. A risk.");
        assert_eq!(n, 19);
    }

    #[test]
    fn the_window_keeps_40_characters_of_context_and_cuts_at_characters() {
        // The part that differs: the 1 character `B`.
        let line = |mid: &str| format!("{}{mid}{}", "\u{e9}".repeat(50), "\u{fc}".repeat(50));
        let shown = window(&line("A"), &line("B"));
        assert_eq!(
            shown,
            format!("...{}B{}...", "\u{e9}".repeat(40), "\u{fc}".repeat(40))
        );
        // A line that fits in the window has no mark.
        assert_eq!(window("one two", "one 2 two"), "one 2 two");
        // A part of more than 200 characters is cut, with no context after it.
        let long = "z".repeat(300);
        assert_eq!(window("x", &long), format!("{}...", "z".repeat(200)));
        // A line that lost its end: the context before the cut.
        assert_eq!(window("ab cd", "ab"), "ab");
    }

    #[test]
    fn a_line_in_the_middle_of_a_task_is_named() {
        let plan = |mid: &str| {
            format!(
                "---\nstatus: approved\n---\n# T\n\n## Order\n\n- [ ] t1: Do it.\n  Files: `a.rs`.\n  Verify: {mid}.\n- [ ] t2: Next. Files: `a.rs`. Verify: ok.\n"
            )
        };
        let (n, _) = first_change(&body(&plan("it works")), &body(&plan("it fails"))).unwrap();
        assert_eq!(n, 10);
        // A tick on the first line is free, and does not move the line.
        let ticked = plan("it fails").replace("- [ ] t1", "- [x] t1");
        let (n, _) = first_change(&body(&plan("it works")), &body(&ticked)).unwrap();
        assert_eq!(n, 10);
    }

    #[test]
    fn a_line_that_loses_or_gains_words_at_its_end_is_named_and_not_the_next_line() {
        // The task has 5 lines. The line 9 to 13 of the file are its lines.
        let plan = |lines: [&str; 5]| {
            format!(
                "---\nstatus: approved\n---\n# T\n\n## Order\n\n- [ ] t1: {}\n  {}\n  {}\n  {}\n  {}\n",
                lines[0], lines[1], lines[2], lines[3], lines[4]
            )
        };
        let base = [
            "Check it.",
            "Close the valve.",
            "Open the valve.",
            "Stop the pump.",
            "Start it.",
        ];
        let line = |change: &dyn Fn(&mut [&str; 5])| {
            let mut head = base;
            change(&mut head);
            first_change(&body(&plan(base)), &body(&plan(head))).map(|c| c.0)
        };
        // The first line of the task (the file has it on line 8).
        assert_eq!(line(&|h| h[0] = "Check"), Some(8));
        // A line cut at its end, with more lines after it.
        assert_eq!(line(&|h| h[1] = "Close the"), Some(9));
        assert_eq!(line(&|h| h[2] = "Open"), Some(10));
        assert_eq!(line(&|h| h[3] = "Stop the"), Some(11));
        // The last line cut: the last line of the task.
        assert_eq!(line(&|h| h[4] = "Start"), Some(12));
        // A line that gains words at its end, also words that the next line starts with.
        assert_eq!(line(&|h| h[0] = "Check it. Close"), Some(8));
        assert_eq!(line(&|h| h[1] = "Close the valve. Open the"), Some(9));
        // A middle word is gone.
        assert_eq!(line(&|h| h[2] = "Open valve."), Some(10));
        // A second change further down does not move the line.
        assert_eq!(
            line(&|h| {
                h[1] = "Close the";
                h[3] = "Stop";
            }),
            Some(9)
        );
    }
}
