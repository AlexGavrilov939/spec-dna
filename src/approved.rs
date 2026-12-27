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

/// The lines of a body, each with its line in the file (from 1).
#[derive(Debug, PartialEq, Eq)]
pub struct Body {
    pub lines: Vec<(u32, String)>,
}

/// The body of `text` in the form that SD943 compares:
///
/// - no front matter, so a field is no text;
/// - no end of line, no space at the end of a line and no blank line;
/// - the task box of an item of `Order` is never ticked, and the labels `Skip:`
///   and `Actual:` of a task are cut with their values;
/// - no section `Deviations` and no section `Lessons`, up to the next heading of
///   level 1 or 2;
/// - no destination of a link, as `spec-dna mv` rewrites it.
pub fn body(text: &str) -> Body {
    let start = frontmatter::split(text).map_or(0, |(_, off)| off);
    let parsed = parse::parse(text);
    let mut tasks: Vec<_> = parsed
        .items
        .iter()
        .filter(|i| i.section == ItemSection::Order && i.task.is_some())
        .collect();
    tasks.sort_by_key(|i| i.range.start);
    let mut lines: Vec<(u32, String)> = Vec::new();
    let mut offset = start;
    let first = 1 + text[..start].matches('\n').count() as u32;
    let (mut skip_to, mut free, mut fence) = (0, false, None::<(char, usize)>);
    for (n, raw) in (first..).zip(text[start..].split_inclusive('\n')) {
        let from = offset;
        offset += raw.len();
        if from < skip_to {
            continue;
        }
        let line = raw.trim_end();
        fence = match (fence, fence_line(line)) {
            (None, Some((c, n, _))) => Some((c, n)),
            (Some((c, n)), Some((d, m, true))) if c == d && m >= n => None,
            (other, _) => other,
        };
        if fence.is_none() {
            if let Some((level, title)) = heading(line)
                && level <= 2
            {
                free = FREE_SECTIONS
                    .iter()
                    .any(|s| level == 2 && title.eq_ignore_ascii_case(s));
                if free {
                    continue;
                }
            }
            if free {
                continue;
            }
            if let Some(item) = tasks
                .iter()
                .find(|i| (from..offset).contains(&(i.range.start as usize)))
            {
                skip_to = item.range.end as usize;
                let whole = &text[from..skip_to];
                lines.push((n, task_form(whole, &item.text)));
                continue;
            }
        } else if free {
            continue;
        }
        lines.push((n, line.to_string()));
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
    Body {
        lines: cut
            .into_iter()
            .enumerate()
            .map(|(i, l)| (if same { lines[i].0 } else { 1 }, l.trim_end()))
            .filter(|(_, l)| !l.is_empty())
            .map(|(n, l)| (n, l.to_string()))
            .collect(),
    }
}

/// A line that opens or closes a fenced code block: the character of the fence
/// (a backtick or a tilde), its length, and whether nothing follows it. A fence
/// can be indented, and it can follow the marker of a list item (`- ` or `1. `).
/// The text after a backtick fence of an opening line holds no backtick, so
/// inline code that starts a line is no fence.
fn fence_line(line: &str) -> Option<(char, usize, bool)> {
    let mut s = line.trim_start();
    loop {
        let rest = s
            .strip_prefix(['-', '*', '+', '>'])
            .or_else(|| {
                let digits = s.trim_start_matches(|c: char| c.is_ascii_digit());
                (digits.len() < s.len() && digits.len() + 9 > s.len())
                    .then(|| digits.strip_prefix(['.', ')']))
                    .flatten()
            })
            .filter(|r| r.is_empty() || r.starts_with(char::is_whitespace));
        match rest {
            Some(r) => s = r.trim_start(),
            None => break,
        }
    }
    let c = s.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let n = s.chars().take_while(|x| *x == c).count();
    if n < 3 {
        return None;
    }
    let after = &s[n..];
    if c == '`' && after.contains('`') {
        return None;
    }
    Some((c, n, after.trim().is_empty()))
}

/// An ATX heading: its level and its title.
fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.chars().take_while(|&c| c == '#').count();
    let rest = line[level..].strip_prefix(' ')?;
    (1..=6)
        .contains(&level)
        .then(|| (level, rest.trim().trim_end_matches('#').trim_end()))
}

/// The form of a task: the box is open, the work labels are cut, and the
/// spaces are single. `whole` is the item as it is in the file, from the start
/// of its first line, and `text` is the text that the parser gives for it.
fn task_form(whole: &str, text: &str) -> String {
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
    let cut = change::without_work_labels(text);
    let joined = format!("{cut} {after}");
    let words: Vec<&str> = joined.split_whitespace().collect();
    format!("{indent}{marker} [ ] {}", words.join(" "))
}

/// The first place where `head` differs from `approved`: the line of `head`
/// (or of the last line, if the head lost lines) and the text of the line that
/// changed. The text is the line of the head that is new, or the line of the
/// approved text that the head lost. `None` if the bodies are the same.
pub fn first_change(approved: &Body, head: &Body) -> Option<(u32, String)> {
    let mut i = 0;
    while i < approved.lines.len() && i < head.lines.len() && approved.lines[i].1 == head.lines[i].1
    {
        i += 1;
    }
    if i == approved.lines.len() && i == head.lines.len() {
        return None;
    }
    match head.lines.get(i) {
        // A line that the head has and the approved text does not.
        Some((n, l)) => Some((*n, l.clone())),
        // The head ends: it lost the line of the approved text.
        None => Some((
            head.lines.last().map_or(1, |l| l.0),
            format!(
                "(a line of the approved text is gone) {}",
                approved.lines[i].1
            ),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
