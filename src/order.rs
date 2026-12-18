//! `spec-dna stats --order` (ADR 0045, "`stats --order`"): how ordered a
//! corpus is. It reads one tree and gives 5 numbers: the budget debt, the
//! documents that have no budget, the documents that `context` serves to each
//! target, the share of active requirements that a summary pins, and the
//! requirement lines that `check` does not read. It has no threshold. Each
//! number comes from the code that `check`, `context` and the roll-up use.

use std::collections::HashSet;

use crate::config::Config;
use crate::context::{PerRequest, Places, ReadDoc, always_served, per_request};
use crate::evidence::needs_evidence;
use crate::json::{self, Obj};
use crate::model::{Corpus, Doc, DocType};
use crate::rollup::{self, Item, Resolved};

/// A document over its hard budget.
struct Debt {
    path: String,
    ty: DocType,
    chars: u32,
    hard: u32,
}

impl Debt {
    fn over(&self) -> u64 {
        u64::from(self.chars - self.hard)
    }
}

/// A document that has no budget.
struct Unbudgeted {
    path: String,
    /// The name of the type, or `none` for a document with no valid type.
    ty: &'static str,
    chars: u32,
}

/// How many documents `no budget` names in the short form.
const LARGEST: usize = 3;

/// True if no debt can apply to the document: its type has no hard budget, or
/// it has no valid type (SD303), so no budget applies (ADR 0047). A stub and a
/// generated index are out, as in `over_hard`.
fn has_no_budget(cfg: &Config, d: &Doc) -> bool {
    d.moved_to.is_none()
        && d.generated.is_none()
        && (d.type_failed || cfg.budgets[d.ty as usize].1 == 0)
}

/// The order of one tree.
pub struct Order {
    /// By type, then by path.
    debt: Vec<Debt>,
    /// The documents of a type with no hard budget, the largest first, then by
    /// path.
    no_budget: Vec<Unbudgeted>,
    /// The path and the body characters of each document that `context` serves
    /// to each target.
    served: Vec<(String, u64)>,
    /// The characters that one request carries for them, and their form.
    per_request: PerRequest,
    /// The number of active requirements.
    requirements: usize,
    /// The ids of the active requirements that no summary pins.
    unpinned: Vec<String>,
    /// The path, the line and the token of each requirement line that `check`
    /// does not read.
    unread: Vec<(String, u32, String)>,
}

/// The hard budget of a document that is over it: the budget debt of the
/// project (ADR 0047).
pub(crate) fn over_hard(cfg: &Config, d: &Doc) -> Option<u32> {
    let (_, hard) = cfg.budgets[d.ty as usize];
    (hard > 0 && d.parsed.body_chars > hard && !d.is_exempt_from_budgets()).then_some(hard)
}

/// The characters that one request carries for the rules and top files that
/// `context` serves to each target, and their form, at `context.budget`. It runs
/// no request.
pub fn each_request(cfg: &Config, c: &Corpus, read: ReadDoc) -> PerRequest {
    per_request(c, &Places::new(c, cfg), cfg.context_budget, read)
}

/// Reads the order of a tree.
pub fn measure(cfg: &Config, c: &Corpus, read: ReadDoc) -> Order {
    // The documents that the hard budget of `check` reads (SD702 to SD704).
    let mut debt: Vec<Debt> = c
        .docs
        .iter()
        .filter_map(|d| {
            over_hard(cfg, d).map(|hard| Debt {
                path: d.path.clone(),
                ty: d.ty,
                chars: d.parsed.body_chars,
                hard,
            })
        })
        .collect();
    debt.sort_by(|a, b| (a.ty as usize, &a.path).cmp(&(b.ty as usize, &b.path)));

    // The documents that the debt cannot reach, so that a small debt does not
    // look calm.
    let mut no_budget: Vec<Unbudgeted> = c
        .docs
        .iter()
        .filter(|d| has_no_budget(cfg, d))
        .map(|d| Unbudgeted {
            path: d.path.clone(),
            ty: if d.type_failed { "none" } else { d.ty.name() },
            chars: d.parsed.body_chars,
        })
        .collect();
    no_budget.sort_by(|a, b| b.chars.cmp(&a.chars).then_with(|| a.path.cmp(&b.path)));

    let places = Places::new(c, cfg);
    let per_request = per_request(c, &places, cfg.context_budget, read);
    let served = always_served(c, &places)
        .into_iter()
        .map(|d| {
            let d = &c.docs[d as usize];
            (d.path.clone(), u64::from(d.parsed.body_chars))
        })
        .collect();

    // A stale pin still pins: `check` reports the stale text.
    let pinned: HashSet<Item> = c
        .docs
        .iter()
        .filter(|d| d.ty == DocType::Summary && rollup::is_rollup(d))
        .flat_map(|d| d.rests_on.iter().flatten())
        .filter_map(|(text, _)| rollup::parse_pin(text).ok())
        .filter_map(|pin| match rollup::resolve(c, &pin) {
            Resolved::Item(item) => Some(item),
            _ => None,
        })
        .collect();
    let mut requirements = 0;
    let mut unpinned = Vec::new();
    for (i, d) in c.docs.iter().enumerate() {
        if !needs_evidence(d) {
            continue;
        }
        for &r in &d.reqs {
            requirements += 1;
            let item = Item::Req(i as u32, r);
            if !pinned.contains(&item) {
                unpinned.push(item.id(c));
            }
        }
    }
    unpinned.sort();

    let mut unread: Vec<(String, u32, String)> = c
        .docs
        .iter()
        .flat_map(|d| {
            d.unread
                .iter()
                .map(|(line, token)| (d.path.clone(), *line, token.clone()))
        })
        .collect();
    unread.sort();

    Order {
        debt,
        no_budget,
        served,
        per_request,
        requirements,
        unpinned,
        unread,
    }
}

/// `1 document`, `2 documents`.
fn documents(n: usize) -> String {
    format!("{n} document{}", if n == 1 { "" } else { "s" })
}

impl Order {
    /// Each type that has debt, with its number of documents and its
    /// characters over the hard budget, in the order of the types.
    fn debt_by_type(&self) -> Vec<(DocType, usize, u64)> {
        let mut out: Vec<(DocType, usize, u64)> = Vec::new();
        for d in &self.debt {
            match out.last_mut() {
                Some(t) if t.0 == d.ty => {
                    t.1 += 1;
                    t.2 += d.over();
                }
                _ => out.push((d.ty, 1, d.over())),
            }
        }
        out
    }

    fn debt_over(&self) -> u64 {
        self.debt.iter().map(Debt::over).sum()
    }

    fn no_budget_chars(&self) -> u64 {
        self.no_budget.iter().map(|d| u64::from(d.chars)).sum()
    }

    fn served_chars(&self) -> u64 {
        self.served.iter().map(|s| s.1).sum()
    }

    fn pinned(&self) -> usize {
        self.requirements - self.unpinned.len()
    }

    /// The share of pinned requirements in percent with 1 decimal, or `None`
    /// with no active requirement.
    fn percent(&self) -> Option<String> {
        (self.requirements > 0).then(|| {
            format!(
                "{:.1}",
                100.0 * self.pinned() as f64 / self.requirements as f64
            )
        })
    }

    /// The text of `stats --order`. With `list`, it names each item.
    pub fn text(&self, list: bool) -> String {
        let mut lines = vec![format!(
            "budget debt: {}, {} characters over the hard budget",
            documents(self.debt.len()),
            self.debt_over()
        )];
        for (ty, n, over) in self.debt_by_type() {
            lines.push(format!(
                "  {}: {}, {over} characters",
                ty.name(),
                documents(n)
            ));
            if list {
                lines.extend(self.debt.iter().filter(|d| d.ty == ty).map(|d| {
                    format!(
                        "    {}: {} characters, {} over the hard budget of {}",
                        d.path,
                        d.chars,
                        d.over(),
                        d.hard
                    )
                }));
            }
        }
        lines.push(if self.no_budget.is_empty() {
            "no budget: 0 documents".to_string()
        } else {
            let largest: Vec<String> = self
                .no_budget
                .iter()
                .take(LARGEST)
                .map(|d| format!("{} ({})", d.path, d.chars))
                .collect();
            format!(
                "no budget: {}, {} characters; largest: {}",
                documents(self.no_budget.len()),
                self.no_budget_chars(),
                largest.join(", ")
            )
        });
        if list {
            lines.extend(
                self.no_budget
                    .iter()
                    .map(|d| format!("  {}: {} characters", d.path, d.chars)),
            );
        }
        lines.push(format!(
            "always served: {}, {} characters",
            documents(self.served.len()),
            self.served_chars()
        ));
        lines.push(format!(
            "  each request: {} characters, {}",
            self.per_request.characters,
            if self.per_request.short {
                "short entries"
            } else {
                "in full"
            }
        ));
        if list {
            lines.extend(
                self.served
                    .iter()
                    .map(|(path, chars)| format!("  {path}: {chars} characters")),
            );
        }
        lines.push(match self.percent() {
            Some(p) => format!(
                "coverage: {} of {} active requirements pinned by a summary ({p} percent)",
                self.pinned(),
                self.requirements
            ),
            None => "coverage: n/a (no active requirement)".to_string(),
        });
        if list {
            lines.extend(self.unpinned.iter().map(|id| format!("  not pinned: {id}")));
        }
        lines.push(format!("unread requirement lines: {}", self.unread.len()));
        if list {
            lines.extend(
                self.unread
                    .iter()
                    .map(|(path, line, token)| format!("  {path}:{line}: {token}")),
            );
        }
        lines.join("\n") + "\n"
    }

    /// The `--json` object: one key for each line of the text. With `list`,
    /// each key has the array of its items.
    pub fn json(&self, list: bool) -> String {
        let types = self.debt_by_type().into_iter().map(|(ty, n, over)| {
            Obj::new()
                .str("type", ty.name())
                .num("documents", n)
                .num("over", over)
                .end()
        });
        let mut debt = Obj::new()
            .num("documents", self.debt.len())
            .num("over", self.debt_over())
            .raw("types", &json::array(types));
        let entry = |d: &Unbudgeted| {
            Obj::new()
                .str("path", &d.path)
                .str("type", d.ty)
                .num("characters", d.chars)
                .end()
        };
        let mut no_budget = Obj::new()
            .num("documents", self.no_budget.len())
            .num("characters", self.no_budget_chars())
            .raw(
                "largest",
                &json::array(self.no_budget.iter().take(LARGEST).map(entry)),
            );
        let per_request = Obj::new()
            .num("characters", self.per_request.characters)
            .num("share", self.per_request.share)
            .str(
                "mode",
                if self.per_request.short {
                    "short"
                } else {
                    "full"
                },
            )
            .end();
        let mut served = Obj::new()
            .num("documents", self.served.len())
            .num("characters", self.served_chars())
            .raw("per_request", &per_request);
        let mut coverage = Obj::new()
            .num("pinned", self.pinned())
            .num("requirements", self.requirements)
            .raw("percent", self.percent().as_deref().unwrap_or("null"));
        let mut unread = Obj::new().num("lines", self.unread.len());
        if list {
            let items = self.debt.iter().map(|d| {
                Obj::new()
                    .str("path", &d.path)
                    .str("type", d.ty.name())
                    .num("characters", d.chars)
                    .num("hard", d.hard)
                    .num("over", d.over())
                    .end()
            });
            debt = debt.raw("items", &json::array(items));
            no_budget = no_budget.raw("items", &json::array(self.no_budget.iter().map(entry)));
            let items = self
                .served
                .iter()
                .map(|(path, chars)| Obj::new().str("path", path).num("characters", chars).end());
            served = served.raw("items", &json::array(items));
            coverage = coverage.strs("unpinned", &self.unpinned);
            let items = self.unread.iter().map(|(path, line, token)| {
                Obj::new()
                    .str("path", path)
                    .num("line", line)
                    .str("token", token)
                    .end()
            });
            unread = unread.raw("items", &json::array(items));
        }
        Obj::new()
            .raw("budget_debt", &debt.end())
            .raw("no_budget", &no_budget.end())
            .raw("always_served", &served.end())
            .raw("coverage", &coverage.end())
            .raw("unread_requirements", &unread.end())
            .end()
            + "\n"
    }
}
