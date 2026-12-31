//! `init`, `adopt --system` and `upgrade` for the system model (ADR 0063).
//! `find` lists the candidates of the model, `model_source` and `files` give
//! the files that `init` writes, and `adopt` is the command `adopt --system`.
//! The detection reads the listing of `init` only and changes no file.

use crate::config::{ChangePolicy, Config, Profile};
use crate::config_text::{self, k};
use crate::init::{self, Change, ReadText};
use crate::json::{self, Value};
use crate::repo::{Fatal, Repo, Snapshot};
use std::collections::BTreeSet;
use std::io::{BufRead, Write};

/// The version of LikeC4 that this release pins (ADR 0063).
pub const PIN: &str = "1.62.0";
/// The default folder of the sources.
pub const DEFAULT_MODEL: &str = "docs/system";
/// The script of the build line, for a project with no `Makefile`.
pub const SCRIPT: &str = "scripts/system-build.sh";
const IGNORE: &str = "/.spec-dna/system.json*";
const MANIFESTS: &str = "package.json Cargo.toml go.mod pyproject.toml pom.xml build.gradle";
const COMPOSE: &str = "docker-compose.yml docker-compose.yaml compose.yml compose.yaml";
const SKIPPED: &str = "node_modules target vendor .git";
/// The words that LikeC4 1.62.0 does not take as a name: a run of `likec4
/// validate` on each word of its grammar, and on `this` and `it`.
const RESERVED: &str = "and autoLayout border BottomTop color deploymentNode description descriptionFile dynamic dynamicPredicateGroup exclude extend extends false from global head icon iconColor iconPosition icons iconSize import include includeAncestors instanceOf is it kind LeftRight likec4lib line link metadata multiple navigateTo not notation notes of opacity or order padding predicate predicateGroup rank rgb rgba RightLeft shape size sizing specification style styleGroup summary tag tail technology textSize this title TopBottom true variant view views where with";

fn listed(words: &str, w: &str) -> bool {
    words.split(' ').any(|x| x == w)
}

/// One candidate of the model: a directory (`id` is its path), a service of a
/// compose file (`id` is its name) or the Dockerfile of the root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub id: String,
    pub dir: bool,
}

impl Candidate {
    fn title(&self) -> &str {
        self.id.rsplit('/').next().unwrap_or(&self.id)
    }
}

/// The candidates in the listing `files` (paths from the root). `read` gives the
/// text of a file.
pub fn find(files: &[String], read: &dyn Fn(&str) -> Option<String>) -> Vec<Candidate> {
    let (mut dirs, mut services, mut root_image) = (BTreeSet::new(), Vec::new(), false);
    for f in files {
        let (dir, name) = f.rsplit_once('/').unwrap_or(("", f));
        let parts: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
        if parts.len() > 3
            || parts
                .iter()
                .any(|s| listed(SKIPPED, s) || s.starts_with('.'))
        {
            continue;
        }
        let image = name == "Dockerfile";
        if (listed(MANIFESTS, name) || name.ends_with(".csproj") || image) && !parts.is_empty() {
            dirs.insert(dir.to_string());
        } else if image {
            root_image = true;
        }
        if listed(COMPOSE, name)
            && let Some(text) = read(f)
        {
            services.extend(compose_services(&text));
        }
    }
    let mut out: Vec<Candidate> = dirs
        .into_iter()
        .map(|id| Candidate { id, dir: true })
        .collect();
    for id in services
        .into_iter()
        .chain(root_image.then(|| "Dockerfile".to_string()))
    {
        if !out.iter().any(|c| c.id == id) {
            out.push(Candidate { id, dir: false });
        }
    }
    out
}

/// The names of the keys below the top key `services` of a compose file. This
/// is a scan of lines, not a YAML reader.
fn compose_services(text: &str) -> Vec<String> {
    let (mut on, mut indent, mut out) = (false, None, Vec::new());
    for line in text.lines() {
        let body = line.split(" #").next().unwrap_or(line).trim_end();
        if body.trim().is_empty() || body.trim_start().starts_with('#') {
            continue;
        }
        let pad = body.len() - body.trim_start().len();
        if pad == 0 {
            on = body == "services:";
        } else if on && *indent.get_or_insert(pad) == pad {
            let key = body.trim().split_once(':').map_or("", |(k, _)| k);
            let key = key.trim_matches(['\'', '"']);
            if !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
            {
                out.push(key.to_string());
            }
        }
    }
    out
}

/// A line that lists the candidates, for the question.
pub fn listing(found: &[Candidate]) -> String {
    if found.is_empty() {
        return "no candidate".to_string();
    }
    found
        .iter()
        .map(|c| c.id.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The candidates that an answer keeps: an empty answer keeps all, `none` keeps
/// none, and else each word is the id of a candidate.
pub fn pick(answer: &[String], found: &[Candidate]) -> Result<Vec<Candidate>, String> {
    match answer {
        [] => Ok(found.to_vec()),
        [one] if one == "none" => Ok(Vec::new()),
        _ => answer
            .iter()
            .map(|w| {
                found.iter().find(|c| &c.id == w).cloned().ok_or_else(|| {
                    format!(
                        "`{w}` is no candidate of the system model; use {}",
                        listing(found)
                    )
                })
            })
            .collect(),
    }
}

/// A name of LikeC4 for a title: ASCII letters, digits, `-` and `_`, with a
/// letter or `_` first, and not a reserved word.
fn element_name(title: &str) -> String {
    let flat: String = title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let mut s = flat
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if !s.chars().any(|c| c.is_ascii_alphabetic()) {
        s = format!("app-{s}").trim_end_matches('-').to_string();
    } else if !s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        s.insert(0, '_');
    }
    if listed(RESERVED, &s) {
        s.push('_');
    }
    s
}

/// A name that no sibling in `used` has.
fn unique(name: String, used: &mut Vec<String>) -> String {
    let mut out = name.clone();
    let mut n = 1;
    while used.contains(&out) {
        n += 1;
        out = format!("{name}-{n}");
    }
    used.push(out.clone());
    out
}

/// A string of LikeC4 with the title: no quote, no backslash, no control character.
fn quoted(title: &str, name: &str) -> String {
    let t: String = title
        .chars()
        .filter(|c| !matches!(c, '\'' | '"' | '\\') && !c.is_control())
        .collect();
    format!("'{}'", if t.trim().is_empty() { name } else { t.trim() })
}

/// The glob of a directory, or `None` if the name has a character of a glob.
fn glob_of(c: &Candidate) -> Option<String> {
    let bad = |ch: char| "'\"\\*?[]{}!".contains(ch) || ch.is_control();
    (c.dir && !c.id.chars().any(bad)).then(|| format!("{}/**", c.id))
}

/// The candidate that holds the directory `i`: the longest directory inside which it is.
fn parent_of(all: &[Candidate], i: usize) -> Option<usize> {
    let c = &all[i];
    (0..all.len())
        .filter(|&j| j != i && c.dir && all[j].dir && c.id.starts_with(&format!("{}/", all[j].id)))
        .max_by_key(|&j| all[j].id.len())
}

fn emit(out: &mut String, all: &[Candidate], parent: Option<usize>, level: usize) {
    let (kind, pad, mut used) = (
        if parent.is_some() {
            "component"
        } else {
            "container"
        },
        "  ".repeat(level),
        Vec::new(),
    );
    for i in (0..all.len()).filter(|&i| parent_of(all, i) == parent) {
        let c = &all[i];
        let name = unique(element_name(c.title()), &mut used);
        out.push_str(&format!(
            "{pad}{name} = {kind} {}",
            quoted(c.title(), &name)
        ));
        let (glob, kids) = (
            glob_of(c),
            (0..all.len()).any(|j| parent_of(all, j) == Some(i)),
        );
        if glob.is_none() && !kids {
            out.push('\n');
            continue;
        }
        out.push_str(" {\n");
        if let Some(g) = glob {
            out.push_str(&format!(
                "{pad}  metadata {{\n{pad}    paths '{g}'\n{pad}  }}\n"
            ));
        }
        emit(out, all, Some(i), level + 1);
        out.push_str(&format!("{pad}}}\n"));
    }
}

/// The source `model.c4`: `root` is the name of the root folder. With `script`,
/// the system element owns the script of the build line, so SD653 does not report it.
pub fn model_source(root: &str, kept: &[Candidate], script: bool) -> String {
    let name = element_name(root);
    let mut out = String::from(
        "specification {\n  element system\n  element container\n  element component\n}\n\nmodel {\n",
    );
    out.push_str(&format!("  {name} = system {}", quoted(root, &name)));
    if kept.is_empty() && !script {
        out.push('\n');
    } else {
        out.push_str(" {\n");
        if script {
            out.push_str(&format!(
                "    metadata {{\n      paths '{SCRIPT}'\n    }}\n"
            ));
        }
        emit(&mut out, kept, None, 2);
        out.push_str("  }\n");
    }
    out.push_str("}\n\nviews {\n  view index {\n    include *\n  }\n}\n");
    out
}

fn has_target(text: &str) -> bool {
    text.lines().any(|l| {
        !l.starts_with(['\t', ' ', '#', '.'])
            && l.split_once(':').is_some_and(|(left, right)| {
                !right.starts_with('=') && left.split_whitespace().any(|w| w == "system")
            })
    })
}

/// A `Makefile` with the target `system`, and the name in the first `.PHONY` line.
fn with_target(text: &str) -> String {
    let mut done = false;
    let mut out: String = text
        .split_inclusive('\n')
        .map(|l| {
            let body = l.trim_end_matches(['\r', '\n']);
            if !done && body.starts_with(".PHONY:") && !body.contains('#') && !body.ends_with('\\')
            {
                done = true;
                return format!("{} system{}", body.trim_end(), &l[body.len()..]);
            }
            l.to_string()
        })
        .collect();
    config_text::append_tables(
        &mut out,
        "system:\n\tspec-dna system build\n",
        config_text::line_ending(text),
    );
    out
}

/// The text of `.mcp.json`, or the reason to keep the file.
fn mcp(old: Option<String>) -> Result<String, &'static str> {
    let text = |s: &str| Value::Str(s.to_string());
    let server = Value::Obj(vec![
        ("command".into(), text("npx")),
        (
            "args".into(),
            Value::Arr(vec![text("-y"), text(&format!("@likec4/mcp@{PIN}"))]),
        ),
        (
            "env".into(),
            Value::Obj(vec![(
                "LIKEC4_WORKSPACE".into(),
                text("${workspaceFolder}"),
            )]),
        ),
    ]);
    let entry = ("likec4".to_string(), server);
    let mut top = match old {
        None => Vec::new(),
        Some(t) => match json::parse(&t) {
            Ok(Value::Obj(top)) => top,
            Ok(_) => return Err("it is not a JSON object"),
            Err(_) => return Err("it is not valid JSON"),
        },
    };
    match top.iter_mut().find(|(k, _)| k == "mcpServers") {
        None => top.push(("mcpServers".into(), Value::Obj(vec![entry]))),
        Some((_, Value::Obj(servers))) if servers.iter().any(|(k, _)| k == "likec4") => {
            return Err("it has a server `likec4`");
        }
        Some((_, Value::Obj(servers))) => servers.push(entry),
        Some(_) => return Err("`mcpServers` is not an object"),
    }
    Ok(json::pretty(&Value::Obj(top)))
}

/// The files that `init` writes for the model, and the notes of each file that it keeps.
pub fn files(
    root: &str,
    model: &str,
    kept: &[Candidate],
    read: &ReadText,
) -> (Vec<Change>, Vec<String>) {
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    let mut put = |path: &str, text: String, note: &str| {
        out.push(Change {
            path: path.to_string(),
            created: read(path).is_none(),
            remove: false,
            text,
            note: note.to_string(),
        });
    };
    let mut keep = |path: &str, why: &str| notes.push(format!("kept {path}: {why}"));
    let path = format!("{model}/model.c4");
    if read(&path).is_some() {
        keep(&path, "the file exists");
    } else {
        put(
            &path,
            model_source(root, kept, read("Makefile").is_none()),
            "the first source of the model",
        );
    }
    match (read("Makefile"), read(SCRIPT)) {
        (Some(t), _) if has_target(&t) => keep("Makefile", "it has a target `system`"),
        (Some(t), _) => put("Makefile", with_target(&t), "the target `system`"),
        (None, Some(_)) => keep(SCRIPT, "the file exists"),
        (None, None) => put(
            SCRIPT,
            "#!/bin/sh\nset -eu\nexec spec-dna system build \"$@\"\n".into(),
            "the build line",
        ),
    }
    match read(".gitignore") {
        Some(t) if t.lines().any(|l| l.trim() == IGNORE) => keep(".gitignore", "it has the line"),
        old => {
            let mut t = old.unwrap_or_default();
            let eol = config_text::line_ending(&t);
            if !t.is_empty() && !t.ends_with('\n') {
                t.push_str(eol);
            }
            put(
                ".gitignore",
                format!("{t}{IGNORE}{eol}"),
                "the export of the model is no source",
            );
        }
    }
    match mcp(read(".mcp.json")) {
        Ok(text) => put(".mcp.json", text, "the LikeC4 MCP server"),
        Err(why) => keep(".mcp.json", why),
    }
    (out, notes)
}

/// Sets the mode of the script of the build line to 0755 (Unix only).
pub fn make_executable(path: &std::path::Path) -> Result<(), Fatal> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| Fatal::Io(format!("{}: {e}", path.display())))?;
    }
    let _ = path;
    Ok(())
}

/// The note that a change of `spec-dna.toml` with other files gets from SD503.
pub const SD503_NOTE: &str = "SD503 reports a change that edits spec-dna.toml and other files: commit the other files first, and spec-dna.toml in a change of its own";

/// The note of `upgrade` for a project with a change policy and no table `[system]`.
pub fn upgrade_note(cfg: &Config) -> Option<String> {
    (cfg.system.is_none()
        && cfg.profile != Profile::Lite
        && cfg.change_policy != ChangePolicy::None)
        .then(|| "system model: not set (spec-dna adopt --system adds it)".to_string())
}

/// The text of `spec-dna.toml` with the table `[system]` and, in `standard` and
/// `strict` with a policy, the glob of the model. Each other byte stays.
fn config_with_table(text: &str, cfg: &Config) -> (String, Vec<String>) {
    let (mut t, mut notes) = (text.to_string(), Vec::new());
    let globs = crate::system::watch_with_model(&cfg.watch_paths, DEFAULT_MODEL);
    if cfg.profile != Profile::Lite
        && cfg.change_policy != ChangePolicy::None
        && globs != cfg.watch_paths
    {
        let list = toml::Value::Array(
            globs
                .iter()
                .map(|g| toml::Value::String(g.clone()))
                .collect(),
        );
        let has_key = text.parse::<toml::Table>().ok().is_some_and(|t| {
            t.get("change")
                .and_then(toml::Value::as_table)
                .is_some_and(|c| c.contains_key("watch-paths"))
        });
        let edit = if has_key {
            config_text::set_value(&t, &[k("change"), k("watch-paths")], &list)
        } else {
            config_text::insert_keys(&t, &[k("change")], &[("watch-paths", list)])
        };
        match edit {
            Ok(new) => t = new,
            Err(_) => notes.push(format!("add `{DEFAULT_MODEL}/**` to `[change] watch-paths` by hand: spec-dna cannot edit that form of the key")),
        }
    }
    let table = format!("[system]\nlikec4 = \"{PIN}\"\n");
    config_text::append_tables(&mut t, &table, config_text::line_ending(text));
    (t, notes)
}

fn read_line(input: &mut dyn BufRead) -> Option<String> {
    let mut s = String::new();
    (input.read_line(&mut s).ok()? > 0).then(|| s.trim().to_string())
}

/// `adopt --system`: the plan of the files of `init`, and the write after a yes.
pub fn adopt(repo: &Repo, cfg: &Config, dry_run: bool) -> Result<u8, Fatal> {
    let io = |e: std::io::Error| Fatal::Io(e.to_string());
    if cfg.system.is_some() {
        println!("spec-dna adopt --system: the table [system] exists; nothing to change");
        return Ok(0);
    }
    let snap = Snapshot::worktree(repo, &[], true)?;
    let files_list: Vec<String> = snap.files.iter().map(|e| e.path.clone()).collect();
    let found = find(&files_list, &|p| {
        std::fs::read_to_string(repo.root.join(p)).ok()
    });
    println!("System model candidates: {}", listing(&found));
    let (stdin, mut out) = (std::io::stdin(), std::io::stdout());
    let mut input = stdin.lock();
    let kept = if dry_run {
        found
    } else {
        write!(out, "Candidates to model (names, or none) [all]: ").map_err(io)?;
        out.flush().map_err(io)?;
        let answer: Vec<String> = read_line(&mut input)
            .unwrap_or_default()
            .split([' ', ','])
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect();
        pick(&answer, &found).map_err(Fatal::Usage)?
    };
    let old = std::fs::read_to_string(repo.config_path()).map_err(io)?;
    let (text, mut notes) = config_with_table(&old, cfg);
    let new = Config::parse(&text)
        .map_err(|e| Fatal::Config(format!("the new spec-dna.toml is not valid: {e}")))?;
    let root = repo
        .root
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let model = new
        .system
        .as_ref()
        .map_or(DEFAULT_MODEL, |s| s.model.as_str())
        .to_string();
    let read = init::disk(repo);
    let mut changes = vec![Change {
        path: crate::config::FILE_NAME.into(),
        created: false,
        remove: false,
        text,
        note: "the table [system]".into(),
    }];
    let (mut more, kept_notes) = files(&root, &model, &kept, &read);
    changes.append(&mut more);
    notes.extend(kept_notes);
    notes.push(SD503_NOTE.to_string());
    changes.extend(init::adapters_of(&read, &new)?.1);
    init::refuse_change_links(repo, &changes)?;
    println!("Files to create or change:");
    for c in &changes {
        println!("  {} {} ({})", c.verb(), c.path, c.note);
    }
    for c in &changes {
        print!("\n{}", init::change_diff(repo, c));
    }
    for n in &notes {
        println!("note: {n}");
    }
    if dry_run {
        println!("spec-dna adopt --system: dry run, nothing written");
        return Ok(0);
    }
    write!(out, "Write these files? [y/N]: ").map_err(io)?;
    out.flush().map_err(io)?;
    if !matches!(read_line(&mut input).as_deref(), Some("y" | "Y" | "yes")) {
        println!("spec-dna adopt --system: nothing written");
        return Ok(0);
    }
    let written = init::apply(repo, &changes)?;
    for w in &written {
        println!("wrote {w}");
    }
    println!("to commit: git add {}", written.join(" "));
    Ok(0)
}
