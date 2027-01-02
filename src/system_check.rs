//! The checks SD651 to SD655 of the system model (ADR 0063). They run only with
//! the table `[system]`. The base has no export, so each finding is new.

use crate::config::{Config, System};
use crate::diag::{Code, Diag};
use crate::glob;
use crate::repo::{Fatal, Repo};
use crate::system::{self, Export, Matcher, Model};
use std::collections::BTreeMap;
use std::path::Path;

/// The extensions of a code file (rule 7 of the change `system-checks`).
const CODE_EXTENSIONS: &[&str] = &[
    "rs", "go", "py", "js", "mjs", "cjs", "ts", "tsx", "jsx", "java", "kt", "kts", "swift", "c",
    "cc", "cpp", "cxx", "h", "hpp", "cs", "rb", "php", "scala", "ex", "exs", "erl", "hrl", "clj",
    "hs", "ml", "mli", "lua", "sh", "bash", "zsh", "sql", "proto", "vue", "svelte", "dart", "zig",
    "nim",
];

fn is_code_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty() && CODE_EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(ext))
    })
}

/// A finding at `[path, doc, target]`, or `None` if its code is off.
fn finding(config: &Config, code: Code, at: [&str; 3], message: String) -> Option<Diag> {
    let severity = config.severity(code, config.root_of(at[0]))?;
    let [path, doc, target] = at.map(str::to_string);
    Some(Diag {
        path,
        line: 1,
        code,
        doc,
        target,
        message,
        severity,
    })
}

/// The diagnostics of SD651 to SD655. With no table, or with each code off, it
/// reads nothing.
pub fn diags(repo: &Repo, config: &Config) -> Result<Vec<Diag>, Fatal> {
    let Some(sys) = &config.system else {
        return Ok(Vec::new());
    };
    if Code::SYSTEM_CODES.iter().all(|c| config.is_off(*c)) {
        return Ok(Vec::new());
    }
    let one = |code, path: &str, message| finding(config, code, [path, path, ""], message);
    let found = match system::load_export(repo, config).map_err(Fatal::Io)? {
        Export::Stale(why) => one(Code::SystemExportStale, &sys.export, why)
            .into_iter()
            .collect(),
        Export::Unreadable(path, why) => {
            let message = format!("`{path}` is unreadable: {why}; run `spec-dna system build`");
            one(Code::SystemExportUnreadable, &path, message)
                .into_iter()
                .collect()
        }
        Export::Fresh(model) => owner_findings(repo, config, sys, &model)?,
    };
    Ok(found)
}

/// What one pass over the tracked files finds.
#[derive(Default)]
struct Pass {
    /// For each element: does a tracked file match its globs?
    matched: Vec<bool>,
    /// For a pair of elements that share a parent: the count of files and the first.
    shared: BTreeMap<(usize, usize), (usize, String)>,
    /// For a top directory: the count of unowned code files and the first 3.
    unowned: BTreeMap<String, (usize, Vec<String>)>,
}

fn parent(id: &str) -> &str {
    id.rsplit_once('.').map_or("", |(p, _)| p)
}

impl Pass {
    fn note_owners(&mut self, m: &Matcher, owners: &[usize], path: &str) {
        for (n, &a) in owners.iter().enumerate() {
            self.matched[a] = true;
            for &b in &owners[n + 1..] {
                if parent(m.ids[a]) == parent(m.ids[b]) {
                    self.shared.entry((a, b)).or_insert((0, path.to_string())).0 += 1;
                }
            }
        }
    }

    fn note_unowned(&mut self, path: &str) {
        let top = path.split_once('/').map_or(".", |(d, _)| d);
        let entry = self.unowned.entry(top.to_string()).or_default();
        entry.0 += 1;
        if entry.1.len() < 3 {
            entry.1.push(path.to_string());
        }
    }
}

/// The path of the script of `[system] command`, from the root of the repository. A value with
/// no `/` names no file. The parts `.` and the empty parts go, and a part `..` takes the part
/// before it. An absolute path counts only inside the root.
fn script_path(value: &str, root: &Path) -> Option<String> {
    if !value.contains('/') {
        return None;
    }
    // The script is a tracked file, so it usually exists: its real path matches the real root.
    let abs = Path::new(value)
        .canonicalize()
        .unwrap_or_else(|_| value.into());
    let inside = |r: &Path| abs.strip_prefix(r).ok().map(Path::to_owned);
    let rel = if value.starts_with('/') {
        let real = root.canonicalize().ok();
        let rest = inside(root).or_else(|| real.as_deref().and_then(inside))?;
        rest.to_string_lossy().into_owned()
    } else {
        value.to_string()
    };
    let mut parts = Vec::new();
    for part in rel.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// SD653 to SD655, for a fresh export.
fn owner_findings(
    repo: &Repo,
    config: &Config,
    sys: &System,
    model: &Model,
) -> Result<Vec<Diag>, Fatal> {
    if Code::SYSTEM_CODES[2..].iter().all(|c| config.is_off(*c)) {
        return Ok(Vec::new());
    }
    let files = repo.git.ls_files().map_err(Fatal::Io)?;
    let m = model.matcher();
    // The runner script is code that the model may leave out. A value with no `/` is a name.
    let script = sys
        .command
        .as_deref()
        .and_then(|c| script_path(c, &repo.root));
    let mut pass = Pass {
        matched: vec![false; m.ids.len()],
        ..Pass::default()
    };
    for (path, _, submodule) in &files {
        if *submodule {
            continue;
        }
        let owners = m.owners(path);
        pass.note_owners(&m, &owners, path);
        // `init` writes code files (such as `check.sh`) into the folder of the evals.
        let ignored = || {
            config.in_evals_dir(path)
                || script.as_deref() == Some(path.as_str())
                || sys.ignore.iter().any(|g| glob::matches_scope(g, path))
        };
        if owners.is_empty() && is_code_file(path) && !ignored() {
            pass.note_unowned(path);
        }
    }
    let mut out = unowned_findings(config, &pass);
    out.extend(shared_findings(config, &m, &pass));
    out.extend(empty_findings(config, model, &pass));
    Ok(out)
}

fn plural(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

/// The paths of `list` in code spans, with the count of the paths left out.
fn quoted(list: &[String], count: usize) -> String {
    let spans: Vec<String> = list.iter().map(|p| format!("`{p}`")).collect();
    let more = count.saturating_sub(list.len());
    format!(
        "{}{}",
        spans.join(", "),
        if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        }
    )
}

fn unowned_findings(config: &Config, pass: &Pass) -> Vec<Diag> {
    let mut out = Vec::new();
    let file = crate::config::FILE_NAME;
    for (top, (count, first)) in &pass.unowned {
        let place = if top == "." {
            "at the root of the repository".to_string()
        } else {
            format!("in `{top}`")
        };
        let message = format!(
            "no element owns {} {place}: {}; write the paths in the metadata `paths` of an element, or the globs in `[system] ignore`",
            plural(*count, "code file"),
            quoted(first, *count)
        );
        out.extend(finding(
            config,
            Code::SystemUnowned,
            [file, file, top],
            message,
        ));
    }
    out
}

fn shared_findings(config: &Config, m: &Matcher, pass: &Pass) -> Vec<Diag> {
    let mut out = Vec::new();
    for (&(a, b), (count, first)) in &pass.shared {
        let (ida, idb) = (m.ids[a], m.ids[b]);
        let who = match parent(ida) {
            "" => "no parent".to_string(),
            p => format!("the parent `{p}`"),
        };
        let message = format!(
            "the elements `{ida}` and `{idb}` have {who} and both own {}; the first is `{first}`",
            plural(*count, "file")
        );
        out.extend(finding(
            config,
            Code::SystemPathShared,
            [crate::config::FILE_NAME, ida, idb],
            message,
        ));
    }
    out
}

fn empty_findings(config: &Config, model: &Model, pass: &Pass) -> Vec<Diag> {
    let mut out = Vec::new();
    for ((id, el), matched) in model.elements.iter().zip(&pass.matched) {
        if el.paths.is_empty() || *matched {
            continue;
        }
        let message = format!(
            "the element `{id}` has `paths` ({}) that match no tracked file",
            quoted(&el.paths, 0)
        );
        out.extend(finding(
            config,
            Code::SystemGlobEmpty,
            [crate::config::FILE_NAME, id, ""],
            message,
        ));
    }
    out
}
