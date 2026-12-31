//! Generated agent adapters (ADR 0003, amendment of 2026-11-08): one line in
//! each root instruction file (`AGENTS.md`, `CLAUDE.md`) and one skill. Each
//! adapter contains the generator version and a hash of its normalized text.
//! Thus `check` can report a manual edit or an old version. The line never
//! imports another file, so it adds only its own bytes to the prefix of each
//! agent request.

use crate::config::Profile;
use crate::diag::{Code, Diag};
use crate::hash::{hash_normalized, hex};
use crate::layer::Graph;
use crate::model::DocType;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const AGENTS: &str = "AGENTS.md";
pub const CLAUDE: &str = "CLAUDE.md";
pub const SKILL: &str = ".claude/skills/spec-dna/SKILL.md";
/// The copy of the adapter skill in the neutral folder (ADR 0038). It is a file
/// of the tool only with `[harness] agents-skills = true`, so it is not in
/// `PATHS`.
pub const SKILL_COPY: &str = ".agents/skills/spec-dna/SKILL.md";
pub const PATHS: [&str; 3] = [AGENTS, CLAUDE, SKILL];

/// The sentence of the approval rule (Q5). The line of `lite` and the body of
/// each skill (`harness_text::APPROVAL_RULE`) both use it, so they state the
/// same words. The line of `standard` and `strict` has a short form (ADR 0053). A macro, because `concat!` needs a literal.
macro_rules! approval_sentence {
    () => {
        "An agent writes an approval commit only when the owner says so explicitly in the chat."
    };
}
pub(crate) use approval_sentence;

/// The text of the line of `standard` and `strict` (ADR 0053, "The agent
/// text"). The whole line, with its marker, has 400 bytes or fewer (D6), and
/// each request carries it. It names the search for a task or a question, the
/// read of a rule marked `not the text`, `context` before an edit, `check`
/// before a commit, the command that prints a skill, and a short form of the
/// approval rule of the owner (ADR 0018). It names no discipline: `skill list`
/// names them, and the discipline block of the adapter skill keeps their rules.
const LINE_BODY: &str = "Start each task or question with 2-3 searches: `spec-dna context --query \"<2-4 words>\"`. Before you answer on the subject of a rule marked `not the text`, run `spec-dna show <id>`. Before an edit: `spec-dna context <files>`. Before a commit: `spec-dna check`. Skills: `spec-dna skill show <name>`. Approval commits only on the owner's word in the chat.";

/// The line of `lite`: the line that 0.9.3 wrote (ADR 0046). Never change this
/// constant: a change of `lite` needs a decision of the owner.
const V093_LINE_BODY: &str = concat!(
    "If a task edits code or docs, run `spec-dna context <files>` once. Before a commit, run `spec-dna check`. Rules: test first (tdd), cause first (debug), proof before done (verify), review is data (review), isolated work (execute). Detail: `spec-dna skill show <name>`. ",
    approval_sentence!()
);

/// The skill description of `standard` and `strict` (ADR 0046). An agent loads
/// the description of each skill into every request, so it must stay short.
const SKILL_DESCRIPTION: &str = "Finds and checks the specs for a task or a question. Use it at the start of each task, before an edit, and before a commit.";

/// The skill description of `lite`: the description that 0.9.3 wrote (ADR
/// 0046). Never change this constant: a change of `lite` needs a decision of the
/// owner.
const V093_SKILL_DESCRIPTION: &str = "Loads and checks the specs for a task. Use it before you change code or docs, and before a commit.";

/// The skill body. The agent reads it once per session, and every later
/// request carries it, so each line must change what the agent does.
const SKILL_BODY: &str = "# spec-dna

1. At the start of each task, also for a question, run 2 or 3 searches before a text search: `spec-dna context --query \"<words>\"`. Write 2 to 4 words in each search, not the whole question. Use identifiers from the code and terms in the language of the documents. Read a section with `spec-dna show <id>#<anchor>`. Before an edit, run `spec-dna context <file>...` once. Give all the files that you plan to change (or a document id). The output gives the sections in priority order: rules, the entry, the sections that cite the files, their decisions. Each section has an id. A rule or top file with the line `not the text` is only a short entry. Before you answer or edit on its subject, read it with `spec-dna show <id>`.
2. Read a listed section with `spec-dna show <id>#<anchor>` only if the task needs it. Before you read a long code file, run `spec-dna outline <file>`, and read only the line range that you need.
3. Before you edit a document, run `spec-dna show --conventions <type>` once for its type. Follow the project conventions that it prints. `context` serves them first when a target is a document of that type.
4. Keep the documents true in the same change. Write a requirement as `- **<key>**: <sentence>`. Use a lowercase slug key, an EARS pattern and an uppercase BCP 14 keyword. Cite it as `<doc-id>#<key>`. To link a test to a requirement, write `covers: <doc-id>#<key>` in the test.
5. For a new document, run `spec-dna new <type> <id>`. The folder of a layer gives the type, so write no `type:` line there. A top file has no id (`spec-dna new terms`), and a change has a folder (`spec-dna new intent <slug>`). Then replace each placeholder. Types of this project: {types}.
6. Do not change the text of an accepted decision outside its amendment and live sections (`show --conventions decision` names them. The default is `## Amendments`).
    - Update a live section, such as a progress section, in place when your change makes it stale.
    - Amend the decision if its outcome stays. Add the detail, the limit, the fix after an incident or the new code path under `## Amendments` of the same file. A task that says \"amend the decision\" means this.
    - Supersede the decision if its outcome changes. Write a new decision with `supersedes: [<old id>]`. Set the status of the old decision to `superseded`.
7. Before you finish, run `spec-dna check` once (or the project target that runs it). Fix each error, and each SD606 or SD607 warning (a document cites code that your change removed). For an accepted decision, name the new path or identifier in its amendment section. The output gives the fix of each code. Run `check` again only after a fix. Other warnings need no change.
8. Do not split, move or shorten a document in a task for a size warning (SD701, SD703 or SD704 as a warning). For the error SD702, do one of these actions: put your new text into a new document and link it, or move whole sections with one `spec-dna mv <doc-id>#<section>... <to>`. Then the old ids stay as aliases. For a new error SD704, the document must fit its hard budget: move whole sections, or run `spec-dna mv <doc-id> --split`.
9. Do not edit `spec-dna.toml`. A configuration change is a change of its own, by the project owner. `check` reports a change of `spec-dna.toml` together with other files as SD503.

{disciplines}

{replace_rule}";

/// The skill body of `lite`: the body that 0.7.1 and 0.8.0 wrote (D76). The
/// golden file `tests/golden/harness/skills-0.7.1/spec-dna.md` holds the file
/// of `lite`. Never change this constant: a change of `lite` needs a decision
/// of the owner.
const V071_SKILL_BODY: &str = "# spec-dna

1. If the task changes code or docs, run `spec-dna context <file>...` once. Give all the files that you plan to change (or a document id). Do not run it for a question without edits. The output gives the sections in priority order: rules, the entry, the sections that cite the files, their decisions. Each section has an id.
2. Read a listed section with `spec-dna show <id>#<anchor>` only if the task needs it.
3. Before you edit a document, run `spec-dna show --conventions <type>` once for its type. Follow the project conventions that it prints. `context` serves them first when a target is a document of that type.
4. Keep the documents true in the same change. Write a requirement as `- **<key>**: <sentence>`. Use a lowercase slug key, an EARS pattern and an uppercase BCP 14 keyword. Cite it as `<doc-id>#<key>`. To link a test to a requirement, write `covers: <doc-id>#<key>` in the test.
5. For a new document, run `spec-dna new <type> <id>`. The folder of a layer gives the type, so write no `type:` line there. A top file has no id (`spec-dna new terms`), and a change has a folder (`spec-dna new intent <slug>`). Then replace each placeholder. Types of this project: {types}.
6. Do not change the text of an accepted decision outside its amendment and live sections (`show --conventions decision` names them. The default is `## Amendments`).
    - Update a live section, such as a progress section, in place when your change makes it stale.
    - Amend the decision if its outcome stays. Add the detail, the limit, the fix after an incident or the new code path under `## Amendments` of the same file. A task that says \"amend the decision\" means this.
    - Supersede the decision if its outcome changes. Write a new decision with `supersedes: [<old id>]`. Set the status of the old decision to `superseded`.
7. Before you finish, run `spec-dna check` once (or the project target that runs it). Fix each error, and each SD606 or SD607 warning (a document cites code that your change removed). For an accepted decision, name the new path or identifier in its amendment section. The output gives the fix of each code. Run `check` again only after a fix. Other warnings need no change.
8. Do not split, move or shorten a document in a task for a size warning (SD701, SD703, SD704). For a size error (SD702), do one of these actions: put your new text into a new document and link it, or move whole sections with one `spec-dna mv <doc-id>#<section>... <to>`. Then the old ids stay as aliases.
9. Do not edit `spec-dna.toml`. A configuration change is a change of its own, by the project owner. `check` reports a change of `spec-dna.toml` together with other files as SD503.

{disciplines}

{replace_rule}";

/// The block of the 5 disciplines (D3). Each rule is one line of 140 bytes or
/// fewer, and it names the skill that holds the detail. The block has 700
/// bytes or fewer (D6). A rule works when its skill is off, because
/// `spec-dna skill show <name>` prints the detail.
pub const DISCIPLINES: &str = "## Disciplines

Each rule names the skill with the detail. Run `spec-dna skill show <name>` to read it, also when the skill is off.

- Test first: write a test that fails before the code (`tdd`).
- Cause first: find the cause of a failure before the fix. After 3 failed fixes, stop and ask (`debug`).
- Proof before done: run the proof and read its output before you say \"done\" (`verify`).
- Review is data: check each review comment against the code before you act on it (`review`).
- Isolated work: do each change in its own git worktree or branch (`execute`).";

/// The rule for a project that also has another workflow plugin (D5).
const REPLACE_RULE: &str = "A spec-dna skill replaces a general skill of the same stage. For `write-plan` it replaces `writing-plans`.";

/// The text of the line of a profile, with no marker.
fn line_body(profile: Profile) -> &'static str {
    match profile {
        Profile::Lite => V093_LINE_BODY,
        Profile::Standard | Profile::Strict => LINE_BODY,
    }
}

/// The skill description of a profile.
fn skill_description(profile: Profile) -> &'static str {
    match profile {
        Profile::Lite => V093_SKILL_DESCRIPTION,
        Profile::Standard | Profile::Strict => SKILL_DESCRIPTION,
    }
}

/// The profile of the form of a generated line: only the line of `lite` has the
/// list `Rules:`. The line of `standard` and `strict` is the same text.
fn line_profile(line: &str) -> Profile {
    if line.contains("Rules: ") {
        Profile::Lite
    } else {
        Profile::Standard
    }
}

/// A line body with its marker. The marker follows the text with no space, so
/// that a version up to `99.99.99` fits in 400 bytes.
fn marked(body: &str, version: &str) -> String {
    format!(
        "{body}<!-- spec-dna v{version} h:{} -->",
        hex(&hash_normalized(body))
    )
}

/// The generated line of a root instruction file for a profile.
pub fn line(profile: Profile) -> String {
    line_for(profile, VERSION)
}

/// The generated line of a profile and a version.
fn line_for(profile: Profile, version: &str) -> String {
    marked(line_body(profile), version)
}

/// The document types of a project for the skill: the types that a layer of
/// the graph has. If the `types` list of the file is not empty, only the
/// types of that list. `init` and `check` both use it, so they agree on the text.
pub fn project_types(graph: &Graph, types: &[DocType]) -> Vec<DocType> {
    DocType::ALL
        .into_iter()
        .filter(|t| graph.layer_of_type(*t).is_some() && (types.is_empty() || types.contains(t)))
        .collect()
}

/// The text of the skill body of a profile, with its placeholders.
fn skill_template(profile: Profile) -> &'static str {
    match profile {
        Profile::Lite => V071_SKILL_BODY,
        Profile::Standard | Profile::Strict => SKILL_BODY,
    }
}

/// The paragraph that ends the skill body of a project with the table
/// `[system]` (ADR 0063). The line of the instruction files has no room for it:
/// it has 400 bytes or fewer (ADR 0053). `model` is `[system] model`.
fn system_paragraph(model: &str) -> String {
    format!(
        "The architecture is in the LikeC4 model in `{model}`: read it through `spec-dna context` or the LikeC4 MCP server, and change it only inside a change."
    )
}

/// The model folder of a project with the table `[system]`, for the skill.
pub fn system_model(cfg: &crate::config::Config) -> Option<&str> {
    cfg.system.as_ref().map(|s| s.model.as_str())
}

/// The text of the skill body for a project. `types` are the types of the
/// project ([`project_types`]). An empty list allows every type. With the table
/// `[system]` (`system` is its model folder), the body ends with a paragraph.
fn skill_body(types: &[DocType], profile: Profile, system: Option<&str>) -> String {
    let names: Vec<&str> = DocType::ALL
        .into_iter()
        .filter(|t| types.is_empty() || types.contains(t))
        .map(DocType::name)
        .collect();
    let body = skill_template(profile)
        .replace("{types}", &names.join(", "))
        .replace("{disciplines}", DISCIPLINES)
        .replace("{replace_rule}", REPLACE_RULE);
    match system {
        Some(model) => format!("{body}\n\n{}", system_paragraph(model)),
        None => body,
    }
}

/// The skill block, between begin and end markers.
fn block(name: &str, types: &[DocType], profile: Profile, system: Option<&str>) -> String {
    let body = skill_body(types, profile, system);
    format!(
        "<!-- spec-dna:begin {name} v{VERSION} h:{} -->\n{body}\n<!-- spec-dna:end {name} -->\n",
        hex(&hash_normalized(&body))
    )
}

/// The skill file of a project with the document types `types`, the profile
/// `profile` and the model folder `system` of its table `[system]`.
pub fn skill_file_for(types: &[DocType], profile: Profile, system: Option<&str>) -> String {
    format!(
        "---\nname: spec-dna\ndescription: {}\n---\n\n{}",
        skill_description(profile),
        block("skill", types, profile, system)
    )
}

/// The bytes that the skill adds to each request of an agent that lists its
/// skills as `- <name>: <description>` lines.
pub fn skill_prefix_bytes(profile: Profile) -> usize {
    format!("- spec-dna: {}\n", skill_description(profile)).len()
}

/// `Some(true)` if the text has the `skill` block and a person edited it,
/// `Some(false)` if the block is whole, and `None` if the text has no such block
/// (a file of the project). The hash of the block covers its body.
pub fn skill_block_edited(text: &str) -> Option<bool> {
    let (_, _, _, hash, body) = find_block(text, "skill")?;
    Some(hex(&hash_normalized(body)) != hash)
}

/// Finds a generated block (the skill, or the multi-line block of an older
/// version). Returns (start, end, version, recorded hash, body).
fn find_block<'a>(text: &'a str, name: &str) -> Option<(usize, usize, &'a str, &'a str, &'a str)> {
    let begin = format!("<!-- spec-dna:begin {name} ");
    let start = text.find(&begin)?;
    let header_end = start + text[start..].find("-->")? + 3;
    let header = &text[start + begin.len()..header_end - 3];
    let mut it = header.split_whitespace();
    let version = it.next()?.strip_prefix('v')?;
    let hash = it.next()?.strip_prefix("h:")?;
    let end_marker = format!("<!-- spec-dna:end {name} -->");
    let body_start = header_end + text[header_end..].find('\n').map_or(0, |i| i + 1);
    let end_rel = text[body_start..].find(&end_marker)?;
    let body = &text[body_start..body_start + end_rel];
    let mut end = body_start + end_rel + end_marker.len();
    if text[end..].starts_with('\n') {
        end += 1;
    }
    Some((start, end, version, hash, body))
}

/// Finds the generated line: a line that ends with the exact marker
/// `<!-- spec-dna v<version> h:<16 hex digits> -->`. Prose that quotes the
/// marker form does not match. Returns (start, end with the line break,
/// version, recorded hash, text before the marker).
fn find_line(text: &str) -> Option<(usize, usize, &str, &str, &str)> {
    const OPEN: &str = "<!-- spec-dna v";
    let mut start = 0;
    for l in text.split_inclusive('\n') {
        let end = start + l.len();
        let body = l.trim_end_matches(['\n', '\r']);
        if let Some(m) = body.rfind(OPEN)
            && let Some(inner) = body[m + OPEN.len()..].strip_suffix(" -->")
            && let Some((version, hash)) = inner.split_once(" h:")
            && !version.is_empty()
            && version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
            && hash.len() == 16
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some((start, end, version, hash, body[..m].trim_end()));
        }
        start = end;
    }
    None
}

/// Removes the generated line and the blank line before it.
pub fn remove_line(text: &str) -> String {
    match find_line(text) {
        Some((start, end, ..)) => {
            let start = if text[..start].ends_with("\n\n") {
                start - 1
            } else {
                start
            };
            format!("{}{}", &text[..start], &text[end..])
        }
        None => text.to_string(),
    }
}

/// The 5 disciplines of D3: the skill, the item in the `Rules:` list of the
/// line, and the start of the rule in the block `Disciplines` of the skill.
const DISCIPLINE_ITEMS: [(&str, &str, &str); 5] = [
    ("tdd", "test first (tdd)", "- Test first:"),
    ("debug", "cause first (debug)", "- Cause first:"),
    (
        "verify",
        "proof before done (verify)",
        "- Proof before done:",
    ),
    ("review", "review is data (review)", "- Review is data:"),
    ("execute", "isolated work (execute)", "- Isolated work:"),
];

/// The line of a profile without the discipline of `skill`, with its own
/// marker. The `eval run --ab` arm `without` uses it. For a skill with no
/// discipline, it is the line of `line()`.
pub fn line_without(skill: &str, profile: Profile) -> String {
    line_without_for(skill, profile, VERSION)
}

/// The line without the discipline of `skill`, for a profile and a version. In
/// `lite`, the skill goes from the list `Rules:`. The line of `standard` and
/// `strict` names no discipline (ADR 0053), so it stays as it is: the arm
/// `without` changes only the discipline block and the skill folder.
fn line_without_for(skill: &str, profile: Profile, version: &str) -> String {
    let full = line_body(profile);
    let body = match DISCIPLINE_ITEMS.iter().find(|d| d.0 == skill) {
        Some((_, item, _)) if profile == Profile::Lite => {
            body_without(full, "Rules: ", ". Detail:", item)
        }
        _ => full.to_string(),
    };
    marked(&body, version)
}

/// The text of a line without one item of its list `<start>a, b, c<end>`. If
/// the list has no other item, the sentence goes too.
fn body_without(body: &str, start: &str, end: &str, item: &str) -> String {
    let (Some(a), Some(b)) = (body.find(start), body.find(end)) else {
        return body.to_string();
    };
    let kept: Vec<&str> = body[a + start.len()..b]
        .split(", ")
        .filter(|i| *i != item)
        .collect();
    if kept.is_empty() {
        let next = body[b..]
            .find(". ")
            .map_or(body.len(), |i| b + i + ". ".len());
        format!("{}{}", &body[..a], &body[next..])
    } else {
        format!("{}{start}{}{}", &body[..a], kept.join(", "), &body[b..])
    }
}

/// The text of a generated file without the name of the skill `skill`: the
/// discipline in the generated line of a root instruction file, and in the
/// block `Disciplines` of the adapter skill, and the rule for `write-plan`
/// (`REPLACE_RULE`). A text with none of them stays as it is. The marker of
/// each changed text holds the new hash.
pub fn without_skill(text: &str, skill: &str) -> String {
    let mut out = text.to_string();
    if let Some((start, end, _, _, body)) = find_line(&out) {
        let line = format!("{}\n", line_without(skill, line_profile(body)));
        out = format!("{}{line}{}", &out[..start], &out[end..]);
    }
    if let Some((start, end, _, _, body)) = find_block(&out, "skill") {
        let mut new = body.to_string();
        if let Some((_, _, bullet)) = DISCIPLINE_ITEMS.iter().find(|d| d.0 == skill) {
            new = new
                .lines()
                .filter(|l| !l.starts_with(bullet))
                .collect::<Vec<_>>()
                .join("\n");
            new.push('\n');
        }
        if skill == "write-plan" {
            new = new.replace(&format!("\n\n{REPLACE_RULE}"), "");
        }
        if new != body {
            let new = new.trim_end_matches('\n');
            let block = format!(
                "<!-- spec-dna:begin skill v{VERSION} h:{} -->\n{new}\n<!-- spec-dna:end skill -->\n",
                hex(&hash_normalized(new))
            );
            out = format!("{}{block}{}", &out[..start], &out[end..]);
        }
    }
    out
}

/// The generated lines of a root instruction file: the line of the adapter
/// and the line of the harness, each with its marker. A line that only quotes
/// the marker form is no generated line, because the marker ends the line.
pub fn generated_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| {
            (l.contains("<!-- spec-dna v") || l.contains("<!-- spec-dna harness v"))
                && l.ends_with(" -->")
        })
        .map(str::to_string)
        .collect()
}

/// Returns true if the text has content that spec-dna did not generate.
pub fn has_own_text(text: &str) -> bool {
    !remove_line(&remove_old_blocks(text)).trim().is_empty()
}

/// Replaces the `claude` block of an older version, which imported
/// `AGENTS.md`. If `keep_import` is true (`AGENTS.md` has text of its own),
/// the import stays as a plain line, so that the agent still reads that text.
/// Otherwise, it removes the block.
pub fn migrate_claude(text: &str, keep_import: bool) -> String {
    match find_block(text, "claude") {
        Some((s, e, ..)) if keep_import => format!("{}@AGENTS.md\n{}", &text[..s], &text[e..]),
        Some(_) => remove_old_blocks(text),
        None => text.to_string(),
    }
}

/// Removes the blocks of older versions: a multi-line `agents` block and the
/// `claude` block with an `@AGENTS.md` import.
fn remove_old_blocks(text: &str) -> String {
    let mut t = text.to_string();
    for name in ["agents", "claude"] {
        if let Some((s, e, ..)) = find_block(&t, name) {
            let s = if t[..s].ends_with("\n\n") { s - 1 } else { s };
            t = format!("{}{}", &t[..s], &t[e..]);
        }
    }
    t
}

/// Checks the adapters that are in a tree. `files` contains (path, text).
/// `types`, `profile` and `system` (the model folder) come from the configuration.
pub fn check_for(
    files: &[(&str, String)],
    types: &[DocType],
    profile: Profile,
    system: Option<&str>,
) -> Vec<Diag> {
    let mut out = Vec::new();
    for (path, text) in files {
        let at = |pos: usize| text[..pos].matches('\n').count() as u32 + 1;
        let d = |code: Code, line: u32, target: &str, message: String| Diag {
            path: path.to_string(),
            line,
            code,
            doc: path.to_string(),
            target: target.to_string(),
            message,
            severity: code.severity(),
        };
        // The adapter copy has the bytes of the adapter skill (rule 15). The
        // caller gives it only with `agents-skills = true`.
        if *path == SKILL || *path == SKILL_COPY {
            let Some((start, _, version, hash, b)) = find_block(text, "skill") else {
                continue;
            };
            if hex(&hash_normalized(b)) != hash {
                out.push(d(
                    Code::AdapterModified,
                    at(start),
                    "skill",
                    "the generated `skill` block was edited by hand".into(),
                ));
            } else if text.as_str() != skill_file_for(types, profile, system) {
                out.push(d(Code::AdapterOutdated, at(start), "skill", format!("the `skill` adapter (v{version}) differs from what spec-dna {VERSION} generates for the profile `{}`", profile.name())));
            }
            continue;
        }
        for name in ["agents", "claude"] {
            if let Some((start, _, version, ..)) = find_block(text, name) {
                out.push(d(Code::AdapterOutdated, at(start), name, format!("the `{name}` block of spec-dna {version} is replaced by one line in spec-dna {VERSION}")));
            }
        }
        let Some((start, end, version, hash, b)) = find_line(text) else {
            continue;
        };
        if hex(&hash_normalized(b)) != hash {
            out.push(d(
                Code::AdapterModified,
                at(start),
                "line",
                "the generated spec-dna line was edited by hand".into(),
            ));
        } else if text[start..end].trim_end() != line(profile) {
            out.push(d(
                Code::AdapterOutdated,
                at(start),
                "line",
                format!(
                    "the spec-dna line (v{version}) differs from what spec-dna {VERSION} generates for the profile `{}`",
                    profile.name()
                ),
            ));
        }
    }
    out
}

/// Puts the generated line of a profile into the text of a root instruction
/// file. It replaces the current line or an old block. Otherwise, it adds the
/// line at the end, after a blank line.
pub fn upsert_line(text: &str, profile: Profile) -> String {
    let t = remove_old_blocks(text);
    let new = line(profile);
    if let Some((start, end, ..)) = find_line(&t) {
        return format!("{}{new}\n{}", &t[..start], &t[end..]);
    }
    if t.trim().is_empty() {
        return format!("{new}\n");
    }
    let sep = if t.ends_with("\n\n") {
        ""
    } else if t.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    format!("{t}{sep}{new}\n")
}

/// Returns true if `CLAUDE.md` imports `AGENTS.md` outside of a generated
/// block.
pub fn imports_agents(text: &str) -> bool {
    remove_old_blocks(text)
        .lines()
        .any(|l| l.trim() == "@AGENTS.md")
}

#[cfg(test)]
mod tests {
    use super::*;

    const STD: Profile = Profile::Standard;
    const LITE: Profile = Profile::Lite;

    /// The adapter skill of a project of `standard`.
    fn skill_file(types: &[DocType]) -> String {
        skill_file_for(types, Profile::Standard, None)
    }

    /// The check of a project of `standard`.
    fn check(files: &[(&str, String)], types: &[DocType]) -> Vec<Diag> {
        check_for(files, types, Profile::Standard, None)
    }

    #[test]
    fn generated_line_passes_and_edits_fail() {
        let agents = upsert_line("# Rules\n\nOwn text.\n", STD);
        assert_eq!(agents, format!("# Rules\n\nOwn text.\n\n{}\n", line(STD)));
        assert_eq!(
            upsert_line(&agents, STD),
            agents,
            "regenerating is idempotent"
        );
        let files = vec![
            (AGENTS, agents.clone()),
            (CLAUDE, upsert_line("", STD)),
            (SKILL, skill_file(&[])),
        ];
        assert!(check(&files, &[]).is_empty());

        let edited = agents.replace("Before a commit", "Before a push");
        let d = check(&[(AGENTS, edited)], &[]);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].code, Code::AdapterModified);
        assert_eq!(d[0].line, 5);

        let old = agents.replace(&format!("v{VERSION} "), "v0.0.1 ");
        let d = check(&[(AGENTS, old)], &[]);
        assert_eq!(d[0].code, Code::AdapterOutdated);
    }

    #[test]
    fn old_blocks_become_one_line() {
        let old_agents = format!(
            "# Rules\n\n<!-- spec-dna:begin agents v0.0.9 h:{h} -->\n## Specifications\n\nOld text.\n<!-- spec-dna:end agents -->\n",
            h = hex(&hash_normalized("## Specifications\n\nOld text.\n"))
        );
        let d = check(&[(AGENTS, old_agents.clone())], &[]);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].code, Code::AdapterOutdated);
        assert_eq!(
            upsert_line(&old_agents, STD),
            format!("# Rules\n\n{}\n", line(STD))
        );
        assert!(has_own_text(&old_agents));
        let old_claude =
            "<!-- spec-dna:begin claude v0.0.9 h:0 -->\n@AGENTS.md\n<!-- spec-dna:end claude -->\n";
        assert!(!imports_agents(old_claude));
        // The import stays when AGENTS.md has text of its own.
        assert_eq!(migrate_claude(old_claude, true), "@AGENTS.md\n");
        assert_eq!(migrate_claude(old_claude, false), "");
        assert_eq!(upsert_line(old_claude, STD), format!("{}\n", line(STD)));
    }

    #[test]
    fn prose_that_quotes_the_marker_is_not_the_line() {
        let prose = "# Notes\n\nThe line ends with `<!-- spec-dna v<version> h:<hash> -->`.\n";
        assert!(find_line(prose).is_none());
        assert!(check(&[(AGENTS, prose.to_string())], &[]).is_empty());
        let both = upsert_line(prose, STD);
        assert!(both.starts_with(prose), "{both}");
        assert_eq!(remove_line(&both), prose);
        assert!(!has_own_text(&upsert_line("", STD)));
    }

    #[test]
    fn the_line_and_the_discipline_block_keep_their_limits() {
        // D6: the line has 400 bytes or fewer with its marker, and the block
        // of disciplines has 700 bytes or fewer.
        assert!(DISCIPLINES.len() <= 700, "{} bytes", DISCIPLINES.len());
        let rules: Vec<&str> = DISCIPLINES
            .lines()
            .filter(|l| l.starts_with("- "))
            .collect();
        assert_eq!(rules.len(), 5);
        for r in &rules {
            assert!(r.len() <= 140, "{} bytes: {r}", r.len());
        }
        // The line of `lite` names the 5 skills, the command and the whole
        // approval sentence. The line of `standard` and `strict` names no
        // discipline and has the short form of the approval rule (ADR 0053).
        for p in Profile::ALL {
            let l = line(p);
            assert!(l.len() <= 400, "{}: {} bytes: {l}", p.name(), l.len());
            assert!(l.contains("`spec-dna skill show <name>`"));
            let lite = p == Profile::Lite;
            for w in ["tdd", "debug", "verify", "review", "execute"] {
                assert_eq!(l.contains(w), lite, "{}: {w}", p.name());
            }
            assert_eq!(l.contains(approval_sentence!()), lite, "{}", p.name());
            assert_eq!(
                l.contains("Approval commits only on the owner's word in the chat."),
                !lite
            );
        }
        // The skill body holds the block and the rule of D5.
        let skill = skill_file(&[]);
        assert!(skill.contains(DISCIPLINES));
        assert!(skill.contains(REPLACE_RULE));
        assert!(!skill.contains("{disciplines}") && !skill.contains("{replace_rule}"));
    }

    #[test]
    fn the_line_fits_400_bytes_with_the_version_99_99_99() {
        // The marker has no space before it, so the longest version that the
        // project plans fits in 400 bytes. The line of `lite` has no byte to
        // spare.
        assert_eq!(line_for(LITE, "99.99.99").len(), 400);
        assert_eq!(line_for(STD, "99.99.99").len(), 398);
        assert_eq!(line_for(STD, "0.10.0").len(), 396);
        for p in Profile::ALL {
            let l = line_for(p, "99.99.99");
            let body = line_body(p);
            assert!(l.contains(&format!("{body}<!-- spec-dna v99.99.99 h:")));
            for (skill, ..) in DISCIPLINE_ITEMS {
                let l = line_without_for(skill, p, "99.99.99");
                assert!(l.len() <= 400, "{skill}: {} bytes: {l}", l.len());
            }
            // The functions of the binary use its own version.
            assert_eq!(line(p), line_for(p, VERSION));
            assert_eq!(line_without("tdd", p), line_without_for("tdd", p, VERSION));
            // The text and its hash do not change by one byte.
            assert!(line(p).starts_with(body));
            assert_eq!(
                line_for(p, "1.2.3"),
                format!(
                    "{body}<!-- spec-dna v1.2.3 h:{} -->",
                    hex(&hash_normalized(body))
                )
            );
        }
    }

    #[test]
    fn lite_keeps_each_text_of_0_9_3_and_strict_has_the_texts_of_standard() {
        // The hashes and the description of the files that 0.9.3 wrote.
        assert_eq!(hex(&hash_normalized(line_body(LITE))), "b9b4ed5ebfbbd534");
        assert!(line_body(LITE).starts_with("If a task edits code or docs, run"));
        assert_eq!(
            skill_description(LITE),
            "Loads and checks the specs for a task. Use it before you change code or docs, and before a commit."
        );
        assert_eq!(line(Profile::Strict), line(STD));
        assert_eq!(skill_description(Profile::Strict), skill_description(STD));
        assert_eq!(
            line_body(STD),
            "Start each task or question with 2-3 searches: `spec-dna context --query \"<2-4 words>\"`. Before you answer on the subject of a rule marked `not the text`, run `spec-dna show <id>`. Before an edit: `spec-dna context <files>`. Before a commit: `spec-dna check`. Skills: `spec-dna skill show <name>`. Approval commits only on the owner's word in the chat."
        );
        assert_eq!(line_profile(&line(LITE)), LITE);
        assert_eq!(line_profile(&line(STD)), STD);
    }

    #[test]
    fn the_line_of_another_profile_is_outdated() {
        for (have, want) in [(LITE, STD), (STD, LITE)] {
            let agents = upsert_line("# Rules\n", have);
            assert!(check_for(&[(AGENTS, agents.clone())], &[], have, None).is_empty());
            let d = check_for(&[(AGENTS, agents.clone())], &[], want, None);
            assert_eq!(d.len(), 1);
            assert_eq!(d[0].code, Code::AdapterOutdated);
            let tail = format!("for the profile `{}`", want.name());
            assert!(d[0].message.ends_with(&tail), "{}", d[0].message);
            assert_eq!(upsert_line(&agents, want), upsert_line("# Rules\n", want));
        }
    }

    #[test]
    fn a_line_with_a_space_before_the_marker_still_reads() {
        let old = line(STD).replace("<!--", " <!--");
        assert_ne!(old, line(STD));
        let (_, _, version, hash, body) = find_line(&old).expect("the old form");
        assert_eq!((version, hash, body), (VERSION, hash, LINE_BODY));
        assert_eq!(hash, hex(&hash_normalized(LINE_BODY)));
        // The new form reads the same.
        let new = line(STD);
        let (_, _, _, new_hash, new_body) = find_line(&new).expect("the new form");
        assert_eq!((new_hash, new_body), (hash, LINE_BODY));
        // `check` gives SD502 (outdated) for the old form, and none for the new.
        let d = check(&[(AGENTS, format!("# Rules\n\n{old}\n"))], &[]);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].code, Code::AdapterOutdated);
        assert!(check(&[(AGENTS, format!("# Rules\n\n{}\n", line(STD)))], &[]).is_empty());
        // `init` and `upgrade` write the new form again.
        assert_eq!(
            upsert_line(&format!("# Rules\n\n{old}\n"), STD),
            format!("# Rules\n\n{}\n", line(STD))
        );
    }

    #[test]
    fn detects_an_existing_import() {
        assert!(imports_agents("# X\n@AGENTS.md\n"));
        assert!(!imports_agents("# X\n"));
    }

    #[test]
    fn the_skill_says_when_to_amend_and_when_to_supersede() {
        // An agent read "amend the decision" as a supersede (defect D2 of
        // 0.1.1), and it learned the amendment section only from SD405.
        let skill = skill_file(&[]);
        assert!(
            skill.contains("Amend the decision if its outcome stays"),
            "{skill}"
        );
        assert!(
            skill.contains("under `## Amendments` of the same file"),
            "{skill}"
        );
        assert!(
            skill.contains("Supersede the decision if its outcome changes"),
            "{skill}"
        );
        assert!(
            skill.contains("For an accepted decision, name the new path or identifier in its amendment section."),
            "{skill}"
        );
    }

    #[test]
    fn the_skill_names_live_sections_and_conventions() {
        let skill = skill_file(&[]);
        assert!(
            skill.contains("Update a live section, such as a progress section, in place"),
            "{skill}"
        );
        assert!(
            skill.contains("run `spec-dna show --conventions <type>` once for its type"),
            "{skill}"
        );
    }

    #[test]
    fn the_skill_lists_the_types_of_the_project() {
        let all = skill_file(&[]);
        for t in DocType::ALL {
            assert!(all.contains(t.name()), "{}", t.name());
        }
        assert_eq!(
            skill_file(&DocType::ALL),
            all,
            "all types and no list agree"
        );
        let few = skill_file(&[DocType::Decision, DocType::Requirements]);
        assert!(
            few.contains("Types of this project: requirements, decision."),
            "{few}"
        );
        assert!(!few.contains("procedure, incident"), "{few}");
        // The hash follows the text, so each list has its own valid block.
        let files = vec![(SKILL, few)];
        assert!(check(&files, &[DocType::Decision, DocType::Requirements]).is_empty());
        let d = check(&files, &[]);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].code, Code::AdapterOutdated);
    }

    #[test]
    fn only_step_1_outline_and_rule_8_differ_between_lite_and_the_other_profiles() {
        const SENTENCE: &str = " Before you read a long code file, run `spec-dna outline <file>`, and read only the line range that you need.";
        assert_eq!(SENTENCE.len(), 109);
        let lite = skill_body(&[], LITE, None);
        let standard = skill_body(&[], STD, None);
        assert_eq!(skill_body(&[], Profile::Strict, None), standard);
        assert!(!lite.contains("outline"), "{lite}");
        assert!(!lite.contains("--query"), "{lite}");
        let (a, b): (Vec<&str>, Vec<&str>) = (lite.lines().collect(), standard.lines().collect());
        assert_eq!(a.len(), b.len());
        let changed: Vec<usize> = (0..a.len()).filter(|i| a[*i] != b[*i]).collect();
        let starts: Vec<&str> = changed.iter().map(|i| &b[*i][..3]).collect();
        assert_eq!(starts, ["1. ", "2. ", "8. "]);
        assert_eq!(b[changed[1]], format!("{}{SENTENCE}", a[changed[1]]));
        for w in [
            "At the start of each task, also for a question, run 2 or 3 searches before a text search: `spec-dna context --query \"<words>\"`.",
            "Write 2 to 4 words in each search, not the whole question.",
            "Use identifiers from the code and terms in the language of the documents.",
            "Read a section with `spec-dna show <id>#<anchor>`.",
            "Before an edit, run `spec-dna context <file>...` once.",
        ] {
            assert!(b[changed[0]].contains(w), "{}", b[changed[0]]);
        }
        // SD704 is a warning or an error (ADR 0047), so the rule names both.
        assert!(b[changed[2]].contains("SD704 as a warning"));
        assert!(b[changed[2]].contains("For a new error SD704"));
        // The description is in each request, so no profile names a step there.
        for p in Profile::ALL {
            assert!(!skill_description(p).contains("outline"));
        }
    }

    #[test]
    fn sd502_of_the_skill_names_the_profile_after_a_change_of_the_profile() {
        // D76 item 6: the text of the skill is a function of the profile, so
        // the message says why a file that nobody edited is outdated.
        let files = vec![(SKILL, skill_file_for(&[], Profile::Lite, None))];
        assert!(check_for(&files, &[], Profile::Lite, None).is_empty());
        let d = check_for(&files, &[], Profile::Standard, None);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].code, Code::AdapterOutdated);
        assert!(
            d[0].message.ends_with("for the profile `standard`"),
            "{}",
            d[0].message
        );
    }

    #[test]
    fn prefix_stays_small() {
        // The line in one instruction file plus the skill description. The
        // line has 400 bytes or fewer (D6), and a line feed ends it. The line
        // of `standard` is 38 bytes longer than before the amendment of
        // 2026-12-15 (ADR 0046) and 2 bytes longer after ADR 0053, so each
        // request of `standard` has 23 bytes more than one of `lite`.
        for p in Profile::ALL {
            let bytes = line(p).len() + 1 + skill_prefix_bytes(p);
            assert!(bytes <= 401 + 140, "{}: {bytes} bytes", p.name());
        }
        let total = |p| line_for(p, "0.10.0").len() + 1 + skill_prefix_bytes(p);
        assert_eq!((total(LITE), total(STD)), (509 + 1, 533));
    }

    #[test]
    fn each_discipline_item_is_in_the_line_and_in_the_block() {
        for (skill, item, bullet) in DISCIPLINE_ITEMS {
            assert!(V093_LINE_BODY.contains(item), "{skill}");
            assert!(!LINE_BODY.contains(skill), "{skill}");
            assert!(DISCIPLINES.contains(bullet), "{skill}");
            assert!(DISCIPLINES.contains(&format!("(`{skill}`)")), "{skill}");
        }
    }

    #[test]
    fn the_line_without_a_discipline_loses_one_item_of_lite_and_keeps_a_valid_marker() {
        for p in Profile::ALL {
            for (skill, item, _) in DISCIPLINE_ITEMS {
                let l = line_without(skill, p);
                let (_, _, version, hash, body) = find_line(&l).expect("a generated line");
                assert_eq!(version, VERSION);
                assert_eq!(hash, hex(&hash_normalized(body)));
                assert_eq!(line_profile(&l), line_profile(&line(p)));
                assert!(l.contains("`spec-dna skill show <name>`"), "{l}");
                if p == Profile::Lite {
                    assert!(!l.contains(item), "{skill}: {l}");
                    assert!(!l.contains(skill), "{skill}: {l}");
                } else {
                    // ADR 0053: the line has no discipline, so it stays.
                    assert_eq!(l, line(p), "{skill}");
                }
            }
            // A skill with no discipline keeps the line.
            assert_eq!(line_without("specify", p), line(p));
        }
        assert!(line_without("tdd", LITE).contains("Rules: cause first (debug), proof"));
        assert!(line_without("execute", LITE).contains("review is data (review). Detail:"));
        // The last item of the list: the sentence goes too.
        assert_eq!(
            body_without(
                "Run it. Rules: test first (tdd). Detail: x.",
                "Rules: ",
                ". Detail:",
                "test first (tdd)"
            ),
            "Run it. Detail: x."
        );
        assert_eq!(
            body_without(
                "Run it. Skills: tdd (`show`). Done.",
                "Skills: ",
                " (`show",
                "tdd"
            ),
            "Run it. Done."
        );
    }

    #[test]
    fn a_text_without_a_skill_loses_the_discipline_in_the_line_and_in_the_block() {
        let agents = upsert_line("# Rules\n\nOwn text.\n", STD);
        let lite = upsert_line("# Rules\n\nOwn text.\n", LITE);
        let skill = skill_file(&[]);
        for (name, _, bullet) in DISCIPLINE_ITEMS {
            // Each line keeps the form of its profile.
            let l = without_skill(&lite, name);
            assert!(l.contains(&line_without(name, LITE)), "{l}");
            assert!(without_skill(&agents, name).contains(&line_without(name, STD)));
            let a = without_skill(&agents, name);
            assert!(a.starts_with("# Rules\n\nOwn text.\n\n"), "{a}");
            assert!(!a.contains(name), "{a}");
            assert!(find_line(&a).is_some(), "{a}");
            let k = without_skill(&skill, name);
            assert!(!k.contains(bullet), "{name}");
            assert!(!k.contains(&format!("(`{name}`)")), "{name}");
            let (_, _, _, hash, body) = find_block(&k, "skill").expect("the block");
            assert_eq!(hash, hex(&hash_normalized(body.trim_end_matches('\n'))));
            // Only one bullet goes.
            assert_eq!(k.matches("\n- ").count() + 1, skill.matches("\n- ").count());
        }
        // The rule of `write-plan` goes with its name.
        let k = without_skill(&skill, "write-plan");
        assert!(!k.contains("write-plan"), "{k}");
        assert!(skill.contains("write-plan"));
        // A skill with no discipline and no rule: the text stays.
        assert_eq!(without_skill(&agents, "specify"), agents);
        assert_eq!(without_skill(&skill, "specify"), skill);
        assert_eq!(without_skill("plain text\n", "tdd"), "plain text\n");
    }

    #[test]
    fn the_block_of_the_adapter_copy_tells_an_edit_from_a_file_of_the_project() {
        let text = skill_file(&[DocType::Decision]);
        assert_eq!(skill_block_edited(&text), Some(false));
        let edited = text.replacen("# spec-dna\n", "# spec-dna!\n", 1);
        assert_eq!(skill_block_edited(&edited), Some(true));
        assert_eq!(skill_block_edited("My own skill.\n"), None);
        assert_eq!(skill_block_edited(""), None);
    }
}
