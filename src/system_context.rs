//! The system model in the output of `context` (ADR 0063, change 3). For each
//! code path of a request that an element of the model owns, `context` gives
//! 1 comment line and 1 object of `--json`: the element, its parent, and the
//! elements that it uses and that use it. With no table `[system]`, no fresh
//! export, or no owner, there is nothing. The code starts no program and
//! writes no file.

use crate::config::Config;
use crate::json::{self, Obj};
use crate::repo::Repo;
use crate::system::{self, Model};

/// The most ids that a list shows.
const SHOWN: usize = 10;

/// The ids of one side of the relations of an element, and the count of the
/// ids that the list does not show.
struct Ids {
    shown: Vec<String>,
    more: usize,
}

impl Ids {
    fn text(&self) -> String {
        let mut out = self.shown.join(", ");
        if self.more > 0 {
            out.push_str(&format!(", ... and {} more", self.more));
        }
        out
    }
}

/// The element that owns a path of the request.
pub struct Entry {
    path: String,
    /// True if the request has 2 or more different paths: the line names its path.
    named: bool,
    id: String,
    kind: String,
    title: String,
    parent: Option<String>,
    uses: Ids,
    used_by: Ids,
}

/// The entries of the code `paths` of a request, in the order of the paths.
/// It is empty with no table `[system]`, with no path, and with an export that
/// is not fresh and readable.
pub fn entries(repo: &Repo, cfg: &Config, paths: &[String]) -> Vec<Entry> {
    if cfg.system.is_none() || paths.is_empty() {
        return Vec::new();
    }
    let Ok(model) = system::read_model(repo, cfg) else {
        return Vec::new();
    };
    let mut different: Vec<&String> = Vec::new();
    for p in paths {
        if !different.contains(&p) {
            different.push(p);
        }
    }
    let named = different.len() > 1;
    different
        .into_iter()
        .filter_map(|p| entry(&model, p, named))
        .collect()
}

fn entry(model: &Model, path: &str, named: bool) -> Option<Entry> {
    let id = model.owner(path)?;
    let el = &model.elements[id];
    Some(Entry {
        path: path.to_string(),
        named,
        id: id.to_string(),
        kind: el.kind.clone(),
        title: el.title.clone(),
        parent: id.rsplit_once('.').map(|(p, _)| p.to_string()),
        uses: ids(model, id, true),
        used_by: ids(model, id, false),
    })
}

/// The elements that `id` uses (`out`), or that use it: sorted, with no
/// duplicate and no relation of the element to itself.
fn ids(model: &Model, id: &str, out: bool) -> Ids {
    let mut all: Vec<&str> = model
        .relations
        .iter()
        .filter_map(|(source, target, _)| {
            let (me, other) = if out {
                (source, target)
            } else {
                (target, source)
            };
            (me == id && other != id).then_some(other.as_str())
        })
        .collect();
    all.sort_unstable();
    all.dedup();
    let more = all.len().saturating_sub(SHOWN);
    all.truncate(SHOWN);
    Ids {
        shown: all.into_iter().map(str::to_string).collect(),
        more,
    }
}

/// A text that stays in one comment line: no line break, no `-->`, no `"`.
fn clean(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
        .replace("-->", "->")
        .replace('"', "'")
}

/// The comment line of an entry, with its line break.
pub fn line(e: &Entry) -> String {
    let mut out = String::from("<!-- system: ");
    if e.named {
        out.push_str(&format!("{}: ", clean(&e.path)));
    }
    out.push_str(&format!(
        "{} ({} \"{}\")",
        e.id,
        clean(&e.kind),
        clean(&e.title)
    ));
    if let Some(p) = &e.parent {
        out.push_str(&format!("; parent {p}"));
    }
    for (label, list) in [("uses", &e.uses), ("used by", &e.used_by)] {
        if !list.shown.is_empty() {
            out.push_str(&format!("; {label} {}", list.text()));
        }
    }
    out.push_str(" -->\n");
    out
}

/// The array of the key `system` of `--json`.
pub fn json(entries: &[Entry]) -> String {
    json::array(entries.iter().map(|e| {
        let mut o = Obj::new()
            .str("path", &e.path)
            .str("id", &e.id)
            .str("kind", &e.kind)
            .str("title", &e.title)
            .opt_str("parent", e.parent.as_deref())
            .strs("uses", &e.uses.shown)
            .strs("used_by", &e.used_by.shown);
        if e.uses.more > 0 {
            o = o.num("uses_more", e.uses.more);
        }
        if e.used_by.more > 0 {
            o = o.num("used_by_more", e.used_by.more);
        }
        o.end()
    }))
}
