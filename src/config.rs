//! `spec-dna.toml` is the project configuration (ADR 0001, "Layers").
//! docs/config.md describes it. schema/spec-dna.schema.json contains its JSON
//! Schema.

use crate::adapters::VERSION;
use crate::diag::{Code, Severity};
use crate::harness::{Harness, Skill};
use crate::layer::{self, Graph};
use crate::model::DocType;
use crate::release;
use toml::{Table, Value};

pub const FILE_NAME: &str = "spec-dna.toml";

#[derive(Clone, Debug)]
pub struct Config {
    /// The pinned spec-dna version.
    pub pin: String,
    /// True for `check --lint`: the prose lint (SD801 to SD805) runs in each
    /// profile, as a warning, also if a rule turned it off. A rule that sets a
    /// severity for it keeps that severity. This is a flag of one run, not a
    /// key of the file.
    pub force_lint: bool,
    pub exclude: Vec<String>,
    pub roots: Vec<Root>,
    /// Soft and hard budgets in characters, per document type.
    pub budgets: [(u32, u32); DocType::COUNT],
    /// `[budgets.area]`: the soft and the hard budget of an area, in characters
    /// (design 0.8.0, D55). `None`: no table, so no area has a budget. A field
    /// that is 0 turns that budget off.
    pub area_budget: Option<(u32, u32)>,
    pub max_words: u32,
    pub context_budget: u32,
    pub repos: Vec<(String, String)>,
    /// URL prefixes that address this repository. A link under one of them is
    /// internal.
    pub self_urls: Vec<String>,
    /// The git source of spec-dna for `cargo install --git`. The message of a
    /// pin mismatch uses it.
    pub install_source: String,
    /// The table `[spec-dna-sha256]`: the release assets of the pin and their
    /// SHA-256 sums. `None` if there is no table. If the pin is not the
    /// version of the binary, the table holds only the asset of this binary,
    /// if it has one. spec-dna does not validate the table in this case.
    pub sha256: Option<Vec<(String, String)>>,
    /// The profile: the default severity of each diagnostic code.
    pub profile: Profile,
    /// Severity overrides for every root (`[rules]`).
    pub rules: Rules,
    /// Globs of the files where `check` reads `covers:` tags.
    pub evidence_tests: Vec<String>,
    /// `[evidence] reports`: globs of the test report files, from the root.
    /// Empty: the test reports are off (design 0.8.0, D1).
    pub evidence_reports: Vec<String>,
    /// `[[evidence.scope]]`: the paths that the reports of a glob depend on, in
    /// the order of the file (ADR 0060). A report that no table matches has the
    /// whole code tree.
    pub evidence_scopes: Vec<EvidenceScope>,
    /// `[evidence] tree-exclude`: globs of the paths that the code tree leaves
    /// out. The default is `DEFAULT_TREE_EXCLUDE`. A list replaces it.
    pub evidence_tree_exclude: Vec<String>,
    /// `[evidence] reliable-runs`: the passes of one case that the level
    /// `reliable` needs, from 2 to 20 (design 0.8.0, D2).
    pub evidence_reliable_runs: u32,
    /// `[evidence] reliable-for`: the changes whose requirements need the level
    /// `reliable` at `finish`. Not `None` needs `evidence_reports`.
    pub evidence_reliable_for: ReliableFor,
    /// The document types of the project. Empty: every type.
    pub types: Vec<DocType>,
    /// The number of characters that a document over its hard budget in the
    /// base can grow in one change. Growth up to this number gives a warning
    /// (SD703), not an error (SD702).
    pub growth: u32,
    /// `[budgets] amendment-growth`: the number of characters that the
    /// amendment sections of an accepted decision can grow by with no part in a
    /// budget comparison (ADR 0047). `None`: no key, so they count as other
    /// text.
    pub amendment_growth: Option<u32>,
    /// For each type, the sections of project documents that state the
    /// project conventions for documents of that type (`[conventions]`), as
    /// `<doc-id or path>[#<anchor>]`.
    pub conventions: [Vec<String>; DocType::COUNT],
    /// The agent harness (`[harness]`, ADR 0004). `None`: no table.
    pub harness: Option<Harness>,
    /// The layer graph: the table `[layers]`, or the default graph for the
    /// types of the project if the file has no such table (`layers_declared`
    /// is false). The commands read it from the place rule on.
    pub layers: Graph,
    /// True if the file has the table `[layers]`.
    pub layers_declared: bool,
    /// The areas of the project: the folders of `requirements/`.
    #[allow(dead_code)]
    pub areas: Vec<String>,
    /// `[groups]`: a name and its areas, in the order of the name.
    pub groups: Vec<(String, Vec<String>)>,
    /// `[templates] dir`: the folder of the project templates, relative to the
    /// repository root, with no `./` and no final `/`. It is never part of a
    /// root: `is_excluded` is true for each path in it.
    pub templates_dir: String,
    /// `[evals]`. `None`: no table, so there are no evals.
    pub evals: Option<Evals>,
    /// `[system]`. `None`: no table.
    pub system: Option<System>,
    /// The language of the normative text: a BCP 47 tag (`language`). The
    /// default is `en`. A primary subtag other than `en` turns off the checks
    /// that read English word lists (SD801 to SD805 and SD904).
    pub language: String,
    /// `[lint] history-terms`: the phrases that SD903 reports. They replace
    /// the default phrases. `None`: the key is absent, so the default
    /// phrases apply. `Some` with an empty list: no phrase.
    pub history_terms: Option<Vec<String>>,
    /// `[change] policy`. With no `[change]` table it is `None`.
    pub change_policy: ChangePolicy,
    /// `[change] gate`. `None`: the key is absent, so SD910 takes the
    /// severity of the profile.
    pub change_gate: Option<Gate>,
    /// `[change] high-risk-layers`: names of layers of the graph. The default
    /// is `interfaces` and `rules`, without the names that the graph does not
    /// have.
    pub high_risk_layers: Vec<String>,
    /// `[change] high-risk-paths`: globs from the repository root. The
    /// default is none.
    pub high_risk_paths: Vec<String>,
    /// `[change] large-change`: the size of a diff above which the row `size` of
    /// the class floor applies (ADR 0040). `None`: the key is absent, so the row
    /// never applies.
    pub large_change: Option<LargeChange>,
    /// `[change] watch-paths`: globs from the repository root. A path that one
    /// of them matches gives the row `watch` of the class floor (ADR 0040). The
    /// default is none, so the row never applies.
    pub watch_paths: Vec<String>,
    /// `[change] shared-paths`: globs from the repository root. SD913 does not
    /// report a path that one of them matches. The default is none.
    pub shared_paths: Vec<String>,
    /// `[change] free-task-fields`: labels of task fields, such as `State:`,
    /// whose edit SD943 does not report (ADR 0058). The default is none.
    pub free_task_fields: Vec<String>,
    /// `[change] max-fanout`: the most requirement documents that one change
    /// can touch before SD905. The default is `DEFAULT_MAX_FANOUT`.
    pub max_fanout: u32,
    /// `[change] max-task-files`: the most paths that one task of an approved
    /// plan lists before SD924. An integer from 1 to 20. The default is
    /// `DEFAULT_MAX_TASK_FILES` (design 0.7.0, D40).
    pub max_task_files: u32,
    /// `[change] higher-risk-acceptors`: the acceptor entries that a record of a
    /// higher-risk change needs. An integer from 1 to 3. The default is
    /// `DEFAULT_HIGHER_RISK_ACCEPTORS` (design 0.8.0, D3 item 7).
    pub higher_risk_acceptors: u32,
    /// `[change] max-record-bytes`: the most bytes of an acceptance record in the
    /// folder of a change. An integer from `DEFAULT_MAX_RECORD_BYTES` to
    /// `record::MAX_BYTES`. The default is `DEFAULT_MAX_RECORD_BYTES` (ADR 0054).
    pub max_record_bytes: usize,
    /// `[change] acceptance-for`. `None`: the key is absent, so the profile gives
    /// the value ([`Config::acceptance_for`]). `init` writes nothing.
    pub change_acceptance_for: Option<AcceptanceFor>,
    /// `[change] invariants`: the spec declares the rules that the change must
    /// keep true, and SD936 and SD937 read them (design 0.8.0, D6). The default
    /// is false.
    pub change_invariants: bool,
    /// `[change] base`: the name of a local branch that is the base of the
    /// change checks when `--base` and `refs/remotes/origin/HEAD` give none
    /// (design 0.6.1, D35 and D36). `None`: the key is absent.
    pub change_base: Option<String>,
    /// `[change] approval` (design 0.7.0, D15). `Base` is the default: only
    /// the base tree holds approvals. `Branch` also counts the approval
    /// commits of the branch (D11).
    pub change_approval: Approval,
    /// `[change] approvers`: the author e-mails whose approval commits count
    /// with `approval = "branch"` (D11). Each item is trimmed and not empty.
    /// The compare of an e-mail ignores case, so the list keeps the case that
    /// the file has. With `Branch` the list has one item at least.
    pub change_approvers: Vec<String>,
    /// The line of the key `approvers` in the `[change]` table of the text
    /// that `parse` read, for SD926. The value is 1 if the key is absent.
    pub change_approvers_line: u32,
    /// `[owners]`: a glob and the agent roles that must review the change when a
    /// role path matches it (design 0.8.0, D5 and D77). The default is the empty
    /// table, which has no effect.
    pub owners: crate::owners::Owners,
}

/// The author addresses of agents and bots (owner review of 0.7.0, item 1).
/// An entry with a leading `*` matches each address that ends with the rest.
/// Another entry matches the whole address. The compare ignores ASCII case.
pub const AGENT_ADDRESSES: [&str; 2] = ["noreply@anthropic.com", "*[bot]@users.noreply.github.com"];

/// True if `email` is the address of an agent or a bot (`AGENT_ADDRESSES`).
/// The function trims the value first.
pub fn is_agent_address(email: &str) -> bool {
    let email = email.trim().to_ascii_lowercase();
    AGENT_ADDRESSES.iter().any(|entry| {
        let entry = entry.to_ascii_lowercase();
        match entry.strip_prefix('*') {
            // A suffix entry needs at least 1 character before the suffix.
            Some(suffix) => email.len() > suffix.len() && email.ends_with(suffix),
            None => email == entry,
        }
    })
}

/// The default folder of the evals.
pub const DEFAULT_EVALS_DIR: &str = "evals";
pub const DEFAULT_EVALS_MIN_PASS_RATE: f64 = 0.8;
pub const DEFAULT_EVALS_RUNS: u32 = 3;
pub const DEFAULT_EVALS_MAX_TOTAL_USD: f64 = 20.0;
/// The free space, in MiB, that `eval run` needs before each run (D100). A
/// chosen floor, not a measurement.
pub const DEFAULT_EVALS_MIN_FREE_MIB: u64 = 2048;

/// The table `[system]` (ADR 0063). With no table, the command `system build`
/// uses `System::default()`.
#[derive(Clone, Debug, PartialEq)]
pub struct System {
    /// The folder of the LikeC4 sources, with no `./` and no final `/`.
    pub model: String,
    /// The pinned version of LikeC4. `None`: the key is absent.
    pub likec4: Option<String>,
    /// The program that runs LikeC4 (rule 2 of the change `system-command`).
    /// `None`: the key is absent.
    pub command: Option<String>,
    /// The path of the JSON export. The stamp is `<export>.stamp`.
    pub export: String,
    /// Globs of the code that SD653 skips.
    pub ignore: Vec<String>,
    /// True if git tracks the export and the stamp (ADR 0064).
    pub tracked: bool,
}

impl Default for System {
    fn default() -> Self {
        System {
            model: "docs/system".to_string(),
            likec4: None,
            command: None,
            export: ".spec-dna/system.json".to_string(),
            ignore: Vec::new(),
            tracked: false,
        }
    }
}

impl System {
    fn parse(v: &Value) -> Result<System, String> {
        let tbl = v.as_table().ok_or("`system` must be a table")?;
        let mut f = Fields::new(tbl, "system.");
        let d = System::default();
        let model = match f.opt_str("model")? {
            Some(m) => dir_value("system.model", &m, "docs/system")?,
            None => d.model,
        };
        let export = match f.opt_str("export")? {
            Some(e) => dir_value("system.export", &e, ".spec-dna/system.json")
                .map_err(|m| m.replace("write a folder", "write a file"))?,
            None => d.export,
        };
        if export == ".git" || export.starts_with(".git/") {
            return Err(format!(
                "`system.export`: `{export}` is inside `.git`; write a path of the working tree, such as `.spec-dna/system.json`"
            ));
        }
        let likec4 = f.opt_str("likec4")?;
        if let Some(l) = &likec4
            && (!l.starts_with(|c: char| c.is_ascii_digit())
                || !l
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".+-".contains(c)))
        {
            return Err(format!(
                "`system.likec4`: `{l}` is no version; write a version of LikeC4, such as `1.62.0`"
            ));
        }
        let command = f.opt_str("command")?;
        if let Some(c) = &command
            && (c.is_empty() || c.contains(['\n', '\r', '\0']))
        {
            return Err(
                "`system.command`: write the name or the path of one program, with no line break"
                    .to_string(),
            );
        }
        let ignore = globs_value("system", "ignore", &f.opt_strs("ignore")?)?;
        let tracked = match f.take("tracked") {
            None => false,
            Some(Value::Boolean(b)) => *b,
            Some(_) => return Err("`system.tracked` must be a boolean".into()),
        };
        f.done()?;
        Ok(System {
            model,
            likec4,
            command,
            export,
            ignore,
            tracked,
        })
    }
}

/// The table `[evals]` (ADR 0008).
#[derive(Clone, Debug, PartialEq)]
pub struct Evals {
    /// The folder of the evals, relative to the repository root, with no `./`
    /// and no final `/`. It is never part of a root: `is_excluded` is true
    /// for each path in it.
    pub dir: String,
    /// The share of evals that must pass, from 0 to 1.
    pub min_pass_rate: f64,
    /// The runs of an eval that sets no `runs`, from 1 to 100.
    pub runs: u32,
    /// The most that `eval run` can spend, in USD. Above 0.
    pub max_total_usd: f64,
    /// The free space in MiB that the temporary folder and the folder of the
    /// result need before each run. 0 turns the check off.
    pub min_free_mib: u64,
}

impl Evals {
    /// The table with the default value of each key and the folder `dir`. A
    /// new key of the table changes this function only, and not each place
    /// that needs a table.
    pub fn defaults(dir: &str) -> Evals {
        Evals {
            dir: dir.to_string(),
            min_pass_rate: DEFAULT_EVALS_MIN_PASS_RATE,
            runs: DEFAULT_EVALS_RUNS,
            max_total_usd: DEFAULT_EVALS_MAX_TOTAL_USD,
            min_free_mib: DEFAULT_EVALS_MIN_FREE_MIB,
        }
    }

    fn parse(v: &Value, templates_dir: &str) -> Result<Evals, String> {
        let tbl = v.as_table().ok_or("`evals` must be a table")?;
        let mut f = Fields::new(tbl, "evals.");
        let dir = match f.opt_str("dir")? {
            Some(d) => dir_value("evals.dir", &d, "evals")?,
            None => DEFAULT_EVALS_DIR.to_string(),
        };
        if dir == templates_dir
            || dir.starts_with(&format!("{templates_dir}/"))
            || templates_dir.starts_with(&format!("{dir}/"))
        {
            return Err(format!(
                "`evals.dir` and `templates.dir` overlap (`{dir}` and `{templates_dir}`); write 2 folders, none inside the other"
            ));
        }
        let min_pass_rate = match f.take("min-pass-rate") {
            None => DEFAULT_EVALS_MIN_PASS_RATE,
            Some(v) => number(v)
                .filter(|n| (0.0..=1.0).contains(n))
                .ok_or("`evals.min-pass-rate` must be a number from 0 to 1")?,
        };
        let runs = match f.take("runs") {
            None => DEFAULT_EVALS_RUNS,
            Some(Value::Integer(n)) if (1..=100).contains(n) => *n as u32,
            Some(_) => return Err("`evals.runs` must be an integer from 1 to 100".into()),
        };
        let max_total_usd = match f.take("max-total-usd") {
            None => DEFAULT_EVALS_MAX_TOTAL_USD,
            Some(v) => number(v)
                .filter(|n| n.is_finite() && *n > 0.0)
                .ok_or("`evals.max-total-usd` must be a number above 0")?,
        };
        let min_free_mib = match f.take("min-free-mib") {
            None => DEFAULT_EVALS_MIN_FREE_MIB,
            Some(Value::Integer(n)) if *n >= 0 => *n as u64,
            Some(_) => return Err("`evals.min-free-mib` must be an integer of 0 or more".into()),
        };
        f.done()?;
        Ok(Evals {
            dir,
            min_pass_rate,
            runs,
            max_total_usd,
            min_free_mib,
        })
    }
}

/// Returns a TOML integer or float as a number.
fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Integer(n) => Some(*n as f64),
        Value::Float(n) => Some(*n),
        _ => None,
    }
}

/// The gate of the change process (`[change] gate`, design 0.6.0, "Gates").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    Block,
    Warn,
    Off,
}

impl Gate {
    pub fn name(self) -> &'static str {
        match self {
            Gate::Block => "block",
            Gate::Warn => "warn",
            Gate::Off => "off",
        }
    }

    fn from_name(s: &str) -> Option<Gate> {
        [Gate::Block, Gate::Warn, Gate::Off]
            .into_iter()
            .find(|g| g.name() == s)
    }

    /// The severity of SD910 for this gate.
    fn severity(self) -> Option<Severity> {
        match self {
            Gate::Block => Some(Severity::Error),
            Gate::Warn => Some(Severity::Warning),
            Gate::Off => None,
        }
    }
}

/// Where an approval can be (`[change] approval`, design 0.7.0, D15).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Approval {
    /// Only the base tree holds approvals (0.6).
    #[default]
    Base,
    /// The base tree, and the approval commits of the branch (D11).
    Branch,
}

impl Approval {
    pub fn name(self) -> &'static str {
        match self {
            Approval::Base => "base",
            Approval::Branch => "branch",
        }
    }

    fn from_name(s: &str) -> Option<Approval> {
        [Approval::Base, Approval::Branch]
            .into_iter()
            .find(|a| a.name() == s)
    }
}

/// Which changes need an acceptance record (`[change] acceptance-for`, design
/// 0.8.0, D70). The order is the order of the strictness: the need reads the
/// stricter of the head and the base configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AcceptanceFor {
    /// No change needs a record by the key. A matched role of `[owners]` still does.
    None,
    /// Only a `higher-risk` change needs a record.
    HigherRisk,
    /// Each change that has a plan needs a record.
    All,
}

impl AcceptanceFor {
    pub fn name(self) -> &'static str {
        match self {
            AcceptanceFor::None => "none",
            AcceptanceFor::HigherRisk => "higher-risk",
            AcceptanceFor::All => "all",
        }
    }

    fn from_name(s: &str) -> Option<AcceptanceFor> {
        [
            AcceptanceFor::None,
            AcceptanceFor::HigherRisk,
            AcceptanceFor::All,
        ]
        .into_iter()
        .find(|a| a.name() == s)
    }

    /// The value that a profile gives when the file has no key (ADR 0032): `all`
    /// in `strict`, else `higher-risk`. In `lite` the codes are off, so the value
    /// has an effect only with a rule that turns on the group `acceptance`.
    pub fn of_profile(profile: Profile) -> AcceptanceFor {
        match profile {
            Profile::Strict => AcceptanceFor::All,
            Profile::Standard | Profile::Lite => AcceptanceFor::HigherRisk,
        }
    }
}

/// The default of `[change] max-fanout`.
pub const DEFAULT_MAX_FANOUT: u32 = 8;

/// The default of `[change] max-task-files`.
pub const DEFAULT_MAX_TASK_FILES: u32 = 3;

/// The default of `[change] higher-risk-acceptors`.
pub const DEFAULT_HIGHER_RISK_ACCEPTORS: u32 = 1;

/// The default and the minimum of `[change] max-record-bytes`: the limit of a
/// record of 0.9.3 (ADR 0054).
pub const DEFAULT_MAX_RECORD_BYTES: usize = 16_384;

/// The default of `[change] high-risk-layers`. A layer that the graph does
/// not have is dropped.
pub const DEFAULT_HIGH_RISK_LAYERS: [&str; 2] = ["interfaces", "rules"];

/// The largest value of a field of `[change] large-change`.
const LARGE_CHANGE_MAX: i64 = 1_000_000;

/// `[change] large-change`: a diff with more files or more lines has the row
/// `size` of the class floor (ADR 0040). Each value is from 1 to
/// `LARGE_CHANGE_MAX`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LargeChange {
    pub files: u32,
    pub lines: u32,
}

/// Reads the value of `[change] large-change`: an inline table with the 2
/// integer keys `files` and `lines` and no other key.
fn large_change_value(v: &Value) -> Result<LargeChange, String> {
    let bad = || {
        format!(
            "`change.large-change` must be `{{ files = <n>, lines = <n> }}`, with integers from 1 to {LARGE_CHANGE_MAX}"
        )
    };
    let Value::Table(t) = v else {
        return Err(bad());
    };
    if t.len() != 2 {
        return Err(bad());
    }
    let field = |key: &str| match t.get(key) {
        Some(Value::Integer(n)) if (1..=LARGE_CHANGE_MAX).contains(n) => Ok(*n as u32),
        _ => Err(bad()),
    };
    Ok(LargeChange {
        files: field("files")?,
        lines: field("lines")?,
    })
}

/// The values of the table `[change]`.
struct ChangeTable {
    policy: ChangePolicy,
    gate: Option<Gate>,
    high_risk_layers: Vec<String>,
    high_risk_paths: Vec<String>,
    large_change: Option<LargeChange>,
    watch_paths: Vec<String>,
    shared_paths: Vec<String>,
    free_task_fields: Vec<String>,
    max_fanout: u32,
    max_task_files: u32,
    higher_risk_acceptors: u32,
    max_record_bytes: usize,
    acceptance_for: Option<AcceptanceFor>,
    invariants: bool,
    base: Option<String>,
    approval: Approval,
    approvers: Vec<String>,
}

impl ChangeTable {
    /// No table: the policy is `none`.
    fn absent(graph: &Graph) -> ChangeTable {
        ChangeTable {
            policy: ChangePolicy::None,
            gate: None,
            high_risk_layers: default_high_risk_layers(graph),
            high_risk_paths: Vec::new(),
            large_change: None,
            watch_paths: Vec::new(),
            shared_paths: Vec::new(),
            free_task_fields: Vec::new(),
            max_fanout: DEFAULT_MAX_FANOUT,
            max_task_files: DEFAULT_MAX_TASK_FILES,
            higher_risk_acceptors: DEFAULT_HIGHER_RISK_ACCEPTORS,
            max_record_bytes: DEFAULT_MAX_RECORD_BYTES,
            acceptance_for: None,
            invariants: false,
            base: None,
            approval: Approval::Base,
            approvers: Vec::new(),
        }
    }
}

pub(crate) fn default_high_risk_layers(graph: &Graph) -> Vec<String> {
    DEFAULT_HIGH_RISK_LAYERS
        .iter()
        .filter(|n| graph.index(n).is_some())
        .map(|n| n.to_string())
        .collect()
}

impl ChangeTable {
    fn parse(tbl: &Table, graph: &Graph) -> Result<ChangeTable, String> {
        let mut f = Fields::new(tbl, "change.");
        let policy = f.req_str("policy")?;
        let policy = ChangePolicy::from_name(&policy).ok_or_else(|| {
            format!(
                "`change.policy` must be \"three-class\", \"two-class\" or \"none\", not `{policy}`"
            )
        })?;
        let gate = match f.opt_str("gate")? {
            None => None,
            Some(g) => Some(Gate::from_name(&g).ok_or_else(|| {
                format!("`change.gate` must be \"block\", \"warn\" or \"off\", not `{g}`")
            })?),
        };
        let high_risk_layers = match f.take("high-risk-layers") {
            None => default_high_risk_layers(graph),
            Some(_) => {
                let names = f.opt_strs("high-risk-layers")?;
                let mut out: Vec<String> = Vec::new();
                for n in names {
                    if graph.index(&n).is_none() {
                        let have: Vec<&str> =
                            graph.layers().iter().map(|l| l.name.as_str()).collect();
                        return Err(format!(
                            "`change.high-risk-layers`: `{n}` is not a layer of the graph ({})",
                            have.join(", ")
                        ));
                    }
                    if out.contains(&n) {
                        return Err(format!(
                            "`change.high-risk-layers` lists `{n}` more than once"
                        ));
                    }
                    out.push(n);
                }
                out
            }
        };
        let high_risk_paths =
            globs_value("change", "high-risk-paths", &f.opt_strs("high-risk-paths")?)?;
        let large_change = f.take("large-change").map(large_change_value).transpose()?;
        let watch_paths = globs_value("change", "watch-paths", &f.opt_strs("watch-paths")?)?;
        let shared_paths = globs_value("change", "shared-paths", &f.opt_strs("shared-paths")?)?;
        let free_task_fields = free_fields_value(&f.opt_strs("free-task-fields")?)?;
        let max_fanout = f.opt_u32("max-fanout")?.unwrap_or(DEFAULT_MAX_FANOUT);
        let max_task_files = match f.take("max-task-files") {
            None => DEFAULT_MAX_TASK_FILES,
            Some(Value::Integer(n)) if (1..=20).contains(n) => *n as u32,
            Some(_) => {
                return Err("`change.max-task-files` must be an integer from 1 to 20".into());
            }
        };
        let higher_risk_acceptors = match f.take("higher-risk-acceptors") {
            None => DEFAULT_HIGHER_RISK_ACCEPTORS,
            Some(Value::Integer(n)) if (1..=3).contains(n) => *n as u32,
            Some(_) => {
                return Err("`change.higher-risk-acceptors` must be an integer from 1 to 3".into());
            }
        };
        let max_record_bytes = match f.take("max-record-bytes") {
            None => DEFAULT_MAX_RECORD_BYTES,
            Some(Value::Integer(n))
                if (DEFAULT_MAX_RECORD_BYTES as i64..=crate::record::MAX_BYTES as i64)
                    .contains(n) =>
            {
                *n as usize
            }
            Some(_) => {
                return Err(format!(
                    "`change.max-record-bytes` must be an integer from {DEFAULT_MAX_RECORD_BYTES} to {}",
                    crate::record::MAX_BYTES
                ));
            }
        };
        let acceptance_for = match f.opt_str("acceptance-for")? {
            None => None,
            Some(a) => Some(AcceptanceFor::from_name(&a).ok_or_else(|| {
                format!(
                    "`change.acceptance-for` must be \"none\", \"higher-risk\" or \"all\", not `{a}`"
                )
            })?),
        };
        let invariants = match f.take("invariants") {
            None => false,
            Some(Value::Boolean(b)) => *b,
            Some(_) => return Err("`change.invariants` must be a boolean".into()),
        };
        let base = f.opt_str("base")?;
        if let Some(b) = &base {
            branch_name_problem(b).map_or(Ok(()), |why| {
                Err(format!(
                    "`change.base`: `{b}` {why}; write the name of a local branch, such as `main`"
                ))
            })?;
        }
        let approval = match f.opt_str("approval")? {
            None => Approval::Base,
            Some(a) => Approval::from_name(&a).ok_or_else(|| {
                format!("`change.approval` must be \"base\" or \"branch\", not `{a}`")
            })?,
        };
        let mut approvers: Vec<String> = Vec::new();
        for a in f.opt_strs("approvers")? {
            let a = a.trim();
            if a.is_empty() {
                return Err(
                    "`change.approvers`: an item is empty; write an e-mail, such as `owner@example.test`"
                        .into(),
                );
            }
            // A wildcard matches each author, so the condition would be empty
            // (ADR 0012). An item with no `@` is no e-mail.
            if a.contains('*') || !a.contains('@') {
                return Err(format!(
                    "`change.approvers`: `{a}` is not an e-mail; list each e-mail in full, such as `owner@example.test` (a wildcard is not valid)"
                ));
            }
            approvers.push(a.to_string());
        }
        if approval == Approval::Branch && approvers.is_empty() {
            return Err(
                "`change.approval = \"branch\"` needs `change.approvers` with at least one e-mail, such as `approvers = [\"owner@example.test\"]`"
                    .into(),
            );
        }
        f.done()?;
        Ok(ChangeTable {
            policy,
            gate,
            high_risk_layers,
            high_risk_paths,
            large_change,
            watch_paths,
            shared_paths,
            free_task_fields,
            max_fanout,
            max_task_files,
            higher_risk_acceptors,
            max_record_bytes,
            acceptance_for,
            invariants,
            base,
            approval,
            approvers,
        })
    }
}

/// Checks the name of a branch for `[change] base` (design 0.6.1, D35). The
/// name is not empty. It has no space or control character, no `..`, and none
/// of `~ ^ : ? * [ \`. It does not start with `-` or `/`, and it does not end
/// with `/` or `.lock`. Returns the reason, or `None` for a good name.
fn branch_name_problem(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("is empty".to_string());
    }
    if name.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Some("has a space or a control character".to_string());
    }
    if name.contains("..") {
        return Some("has `..`".to_string());
    }
    if let Some(c) = name.chars().find(|c| "~^:?*[\\".contains(*c)) {
        return Some(format!("has the character `{c}`"));
    }
    if name.starts_with(['-', '/']) {
        return Some("starts with `-` or `/`".to_string());
    }
    if name.ends_with('/') || name.ends_with(".lock") {
        return Some("ends with `/` or `.lock`".to_string());
    }
    None
}

/// True if `[change] shared-paths` and `high-risk-paths` accept `glob`.
pub fn is_valid_glob(glob: &str) -> bool {
    globs_value("change", "shared-paths", &[glob.to_string()]).is_ok()
}

/// Checks `[change] high-risk-paths` or `[change] shared-paths` (`key`):
/// globs from the repository root. A glob is not empty, has no `\`, is not
/// absolute, has no `.` or `..` segment, and is listed once. A leading `./` is
/// removed.
fn globs_value(table: &str, key: &str, globs: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for g in globs {
        let bad = |why: &str| {
            Err(format!(
                "`{table}.{key}`: `{g}` {why}; write a glob from the repository root, such as `src/api/**`"
            ))
        };
        let mut v = g.trim();
        while let Some(rest) = v.strip_prefix("./") {
            v = rest;
        }
        if v.trim_matches('/').is_empty() {
            return bad("is empty");
        }
        if v.starts_with('/') || v.contains('\\') {
            return bad("is not a relative path with `/` separators");
        }
        if v.split('/').any(|s| s == "." || s == "..") {
            return bad("has a `.` or `..` segment");
        }
        if out.iter().any(|o| o == v) {
            return bad("is listed more than once");
        }
        out.push(v.to_string());
    }
    Ok(out)
}

/// The task labels that the gate reads. A free edit of one is a way past it.
const GATE_LABELS: [&str; 4] = ["Files:", "Verify:", "Hours:", "By:"];

/// Checks `[change] free-task-fields` (ADR 0058): labels with no white space
/// that end with `:`, each listed once. The labels that the gate reads are not
/// allowed.
fn free_fields_value(fields: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for f in fields {
        let bad = |why: &str| {
            Err(format!(
                "`change.free-task-fields`: `{f}` {why}; write a label such as `State:`"
            ))
        };
        if f.len() < 2 || !f.ends_with(':') || f.contains(char::is_whitespace) {
            return bad("is not a label with no white space that ends with `:`");
        }
        if GATE_LABELS.contains(&f.as_str()) {
            return bad("is read by the gate, so its edit is never free");
        }
        if out.contains(f) {
            return bad("is listed more than once");
        }
        out.push(f.clone());
    }
    Ok(out)
}

/// The change policy (`[change] policy`, design 0.6.0, "Change classes").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangePolicy {
    ThreeClass,
    TwoClass,
    None,
}

impl ChangePolicy {
    pub fn name(self) -> &'static str {
        match self {
            ChangePolicy::ThreeClass => "three-class",
            ChangePolicy::TwoClass => "two-class",
            ChangePolicy::None => "none",
        }
    }

    fn from_name(s: &str) -> Option<ChangePolicy> {
        [
            ChangePolicy::ThreeClass,
            ChangePolicy::TwoClass,
            ChangePolicy::None,
        ]
        .into_iter()
        .find(|p| p.name() == s)
    }
}

/// The default language of the normative text.
pub const DEFAULT_LANGUAGE: &str = "en";

/// Checks the form of a BCP 47 language tag: a primary subtag of 2 or 3
/// letters, then subtags of 1 to 8 letters or digits, separated by `-`. The
/// check does not look at the registry. The grandfathered tags and the
/// private-use tags (`i-...`, `x-...`) are not valid. The schema has the same
/// pattern.
pub fn is_language_tag(s: &str) -> bool {
    let mut parts = s.split('-');
    let primary = parts.next().unwrap_or("");
    (2..=3).contains(&primary.len())
        && primary.bytes().all(|b| b.is_ascii_alphabetic())
        && parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// The default folder of the project templates.
pub const DEFAULT_TEMPLATES_DIR: &str = ".spec-dna/templates";

/// The default growth allowance: about one amendment or a few registry rows.
pub const DEFAULT_GROWTH: u32 = 4_000;

/// The public repository of spec-dna: the install source by default.
pub const DEFAULT_INSTALL_SOURCE: &str = "https://github.com/AlexGavrilov939/spec-dna";

/// Reads `[spec-dna-sha256]`. If the pin is the version of this binary, it
/// validates the table (ADR 0003, amendment "phase 2"). Otherwise it keeps
/// only the sum of the asset of this binary.
pub(crate) fn sha256_table(
    v: Option<&Value>,
    pin: &str,
) -> Result<Option<Vec<(String, String)>>, String> {
    let Some(v) = v else {
        return Ok(None);
    };
    if pin != VERSION {
        return Ok(v.as_table().map(|t| {
            let own = release::own_asset(pin).and_then(|a| {
                t.get(&a)
                    .and_then(Value::as_str)
                    .map(|s| (a, s.to_string()))
            });
            own.into_iter().collect()
        }));
    }
    let tbl = v
        .as_table()
        .ok_or("`spec-dna-sha256` must be a table of release assets and their SHA-256 sums")?;
    let assets = release::assets(pin);
    let mut out = Vec::new();
    for (k, v) in tbl {
        if !assets.contains(k) {
            return Err(format!(
                "`spec-dna-sha256`: `{k}` is not a release asset of spec-dna {pin}; copy the table from spec-dna-pin.toml of release v{pin}"
            ));
        }
        match v.as_str() {
            Some(s)
                if s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) =>
            {
                out.push((k.clone(), s.to_string()))
            }
            _ => {
                return Err(format!(
                    "`spec-dna-sha256`: the sum of `{k}` must be 64 lowercase hexadecimal characters"
                ));
            }
        }
    }
    Ok(Some(out))
}

/// The first version whose model this binary reads (D133). A pin before it is
/// a 0.5 pin, and only `upgrade` reads such a project. It is not `VERSION`:
/// a later 0.6 release still reads the 0.6 model.
pub const MODEL_06: &str = "0.6.0";

/// The oldest pin that `upgrade` accepts (ADR 0009).
pub const PIN_OLDEST: &str = "0.4.0";

/// The last release of the 0.4 line. A project with an older pin moves to it
/// first (ADR 0003, "Pin first").
pub const PIN_FIRST_STEP: &str = "0.4.2";

/// The oldest pin whose binary a newer binary runs (ADR 0036, the amendment of
/// 2026-12-07). A pin before it runs no other binary.
pub const DISPATCH_OLDEST: &str = "0.8.0";

/// A release version: 3 numbers with dots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u64, pub u64, pub u64);

impl Version {
    /// Reads 3 numbers with dots, such as `0.4.2`. A number has digits only,
    /// with no sign and no leading zero, so 2 equal versions are 2 equal
    /// texts. Any other text, such as `0.5` or `0.5.0-rc1`, gives `None`.
    pub fn parse(s: &str) -> Option<Version> {
        let mut parts = s.split('.');
        let mut number = || {
            let p = parts.next()?;
            let digits = !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
            if !digits || (p.len() > 1 && p.starts_with('0')) {
                return None;
            }
            p.parse::<u64>().ok()
        };
        let v = Version(number()?, number()?, number()?);
        parts.next().is_none().then_some(v)
    }
}

/// The class of a pin against the version of the binary (D134). The class
/// decides what `upgrade` does and the last sentence of the pin mismatch
/// message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinClass {
    /// Not 3 numbers with dots.
    Invalid,
    /// Before 0.4.0 (`PIN_OLDEST`).
    BeforeOldest,
    /// From 0.4.0 to before 0.6.0 (`MODEL_06`): the 0.5 reader.
    Model05,
    /// From 0.6.0 to before the binary: the 0.6 parser.
    Model06,
    /// The version of the binary.
    Binary,
    /// After the binary.
    AfterBinary,
}

/// The class of `pin` when the binary is `binary`. A test gives another
/// binary to reach each class.
pub fn pin_class(pin: &str, binary: &str) -> PinClass {
    let (Some(p), Some(b)) = (Version::parse(pin), Version::parse(binary)) else {
        return PinClass::Invalid;
    };
    let limit = |v: &str| Version::parse(v).expect("a constant is a version");
    if p == b {
        PinClass::Binary
    } else if p > b {
        PinClass::AfterBinary
    } else if p < limit(PIN_OLDEST) {
        PinClass::BeforeOldest
    } else if p < limit(MODEL_06) {
        PinClass::Model05
    } else {
        PinClass::Model06
    }
}

/// True if a binary of version `binary` runs the installed binary of the pin
/// `pin` (D104, ADR 0036): the pin and the binary are 3 numbers, the pin is
/// `DISPATCH_OLDEST` or later, and the pin is older than the binary. The same
/// pin, a newer pin, a pin before `DISPATCH_OLDEST` and a pin that is not 3
/// numbers give `false`. The dispatch, the message of exit code 3 and the
/// warning of a read command call this function, so they follow one condition.
pub fn dispatch_pin(pin: &str, binary: &str) -> bool {
    let (Some(p), Some(b)) = (Version::parse(pin), Version::parse(binary)) else {
        return false;
    };
    let floor = Version::parse(DISPATCH_OLDEST).expect("a constant is a version");
    floor <= p && p < b
}

/// The folder of the installed versions (D104), from the environment `get`.
/// `SPEC_DNA_VERSIONS`, when it is set and not empty, is the folder. Else it
/// is `<XDG_DATA_HOME>/spec-dna/versions`, else
/// `<HOME>/.local/share/spec-dna/versions`. With `windows` it is
/// `<LOCALAPPDATA>\spec-dna\versions`. An empty value counts as not set. A
/// value of `XDG_DATA_HOME`, `HOME` or `LOCALAPPDATA` that is not an
/// absolute path counts as not set.
/// A relative value of `SPEC_DNA_VERSIONS` gives no folder: the current folder
/// is a folder of the repository, and a repository must not choose the file
/// that runs. `None`: no folder is known.
pub fn versions_dir_from(
    get: &dyn Fn(&str) -> Option<std::ffi::OsString>,
    windows: bool,
) -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let value = |name: &str| get(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(dir) = value("SPEC_DNA_VERSIONS") {
        return dir.is_absolute().then_some(dir);
    }
    let absolute = |name: &str| value(name).filter(|p| p.is_absolute());
    let base = if windows {
        absolute("LOCALAPPDATA")?
    } else if let Some(xdg) = absolute("XDG_DATA_HOME") {
        xdg
    } else {
        absolute("HOME")?.join(".local").join("share")
    };
    Some(base.join("spec-dna").join("versions"))
}

/// The folder of the installed versions, from the environment of the process.
pub fn versions_dir() -> Option<std::path::PathBuf> {
    versions_dir_from(&|name| std::env::var_os(name), cfg!(windows))
}

/// True if the first bytes of a file start a program that the system can run:
/// a script line `#!`, or the magic bytes of ELF, Mach-O (thin and fat) or PE.
/// An empty file, and a file of text, give `false`: `execvp` would start
/// `/bin/sh` for them.
pub fn looks_like_program(head: &[u8]) -> bool {
    const MAGIC: [[u8; 4]; 9] = [
        *b"\x7fELF",
        // Mach-O: 32 and 64 bits, big and little endian.
        [0xfe, 0xed, 0xfa, 0xce],
        [0xfe, 0xed, 0xfa, 0xcf],
        [0xce, 0xfa, 0xed, 0xfe],
        [0xcf, 0xfa, 0xed, 0xfe],
        // Mach-O fat file: 32 and 64 bit offsets.
        [0xca, 0xfe, 0xba, 0xbe],
        [0xbe, 0xba, 0xfe, 0xca],
        [0xca, 0xfe, 0xba, 0xbf],
        [0xbf, 0xba, 0xfe, 0xca],
    ];
    head.starts_with(b"#!")
        || head.starts_with(b"MZ")
        || head.get(..4).is_some_and(|h| MAGIC.iter().any(|m| m == h))
}

/// The 2 lines of the warning of a read command on a tree whose pin differs
/// from the binary (D134). The first line names the rules that answered. The
/// second names the next step, by the first case that matches. `binary` is the
/// version of the binary. `tree_binary` is true when this binary is a tree
/// binary. `versions` is the folder of the installed versions, if it is known.
pub fn pin_warning(
    pin: &str,
    binary: &str,
    tree_binary: bool,
    versions: Option<&std::path::Path>,
) -> String {
    let step = if tree_binary {
        "this is a tree binary; it runs no binary of the pin".to_string()
    } else {
        match pin_class(pin, binary) {
            PinClass::Invalid => format!("the pin {pin} is not a version; run spec-dna upgrade"),
            PinClass::AfterBinary => format!("install spec-dna {pin} on PATH"),
            // An older pin from 0.8.0: a binary of that pin can run it.
            _ if dispatch_pin(pin, binary) => {
                let place = match versions {
                    Some(dir) => dir
                        .join(pin)
                        .join("bin")
                        .join(program_name())
                        .display()
                        .to_string(),
                    None => format!("<versions>/{pin}/bin/{}", program_name()),
                };
                format!("install {pin} for its rules: {place}")
            }
            // An older pin before 0.8.0: no binary runs it.
            _ => format!("run spec-dna upgrade to move the pin to {binary}"),
        }
    };
    format!(
        "spec-dna: warning: spec-dna.toml pins {pin}, this binary is {binary}; this output follows the rules of {binary}\n  {step}\n"
    )
}

/// The file name of the binary in `<versions>/<pin>/bin/`.
pub fn program_name() -> &'static str {
    if cfg!(windows) {
        "spec-dna.exe"
    } else {
        "spec-dna"
    }
}

/// Reads the key `spec-dna` of a configuration text with a line scan, for a
/// text that does not parse. It looks at the lines before the first table
/// header.
pub fn scan_pin(text: &str) -> Option<String> {
    // A byte order mark is not part of the first key.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            return None;
        }
        let Some(rest) = line.strip_prefix("spec-dna") else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        // A basic string or a literal string: a pin has no escape.
        let rest = rest.trim_start();
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        return rest[1..].split_once(quote).map(|(v, _)| v.to_string());
    }
    None
}

/// Reads the key `spec-dna` of a configuration text as TOML does, so the quoted
/// key `"spec-dna" = "0.8.2"` is the same pin as `spec-dna = "0.8.2"`. A text
/// that is not TOML gives the result of `scan_pin`.
pub fn read_pin(text: &str) -> Option<String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    match text.parse::<toml::Table>() {
        Ok(table) => table.get("spec-dna")?.as_str().map(str::to_string),
        Err(_) => scan_pin(text),
    }
}

/// True if `line` is the pin line `spec-dna = "..."`. It follows the rule of
/// `scan_pin`, so the key `spec-dna-sha256` is not a pin line.
fn is_pin_line(line: &str) -> bool {
    let line = line.trim().trim_start_matches('\u{feff}');
    let Some(rest) = line.strip_prefix("spec-dna") else {
        return false;
    };
    let Some(rest) = rest.trim_start().strip_prefix('=') else {
        return false;
    };
    rest.trim_start().starts_with(['"', '\''])
}

/// True if `old` and `new` differ in the pin line and in no other line
/// (ADR 0013, D19). The pin line is a line before the first table header.
/// Two texts that are equal, or that differ in another way, give `false`.
/// The compare reads `\r\n` as `\n` in both texts (ADR 0019): git reads a
/// working tree with `core.autocrlf` as LF, and TOML has the same meaning for
/// both line ends. A change of the line ends alone has no pin change, so it
/// gives `false`.
pub fn pin_line_only_change(old: &str, new: &str) -> bool {
    fn without_pin(text: &str) -> String {
        let mut in_header = true;
        text.split_inclusive('\n')
            .filter(|line| {
                if line.trim().starts_with('[') {
                    in_header = false;
                }
                !(in_header && is_pin_line(line))
            })
            .collect()
    }
    let (old, new) = (old.replace("\r\n", "\n"), new.replace("\r\n", "\n"));
    old != new && without_pin(&old) == without_pin(&new)
}

/// True if `new` is the edit of `spec-dna upgrade` for a release that needs no
/// other edit (ADR 0019): `old` and `new` differ only in the pin line and in
/// the table `[spec-dna-sha256]`, and the pin of `old` is an earlier version
/// than the pin of `new`. A pin that is not 3 numbers, an equal pin and a pin
/// that moves back give `false`. The compare reads `\r\n` as `\n`.
pub fn pin_upgrade_only_change(old: &str, new: &str) -> bool {
    fn without_pin_and_sums(text: &str) -> String {
        let mut in_header = true;
        let mut in_sums = false;
        let kept: String = text
            .replace("\r\n", "\n")
            .split_inclusive('\n')
            .filter(|line| {
                let t = line.trim();
                if t.starts_with('[') {
                    in_header = false;
                    in_sums = t.starts_with("[spec-dna-sha256]");
                }
                !(in_sums || (in_header && is_pin_line(line)))
            })
            .collect();
        // The table comes last in the file of a release. Its blank line before
        // it is no change of the configuration.
        kept.trim_end().to_string()
    }
    let (Some(from), Some(to)) = (
        scan_pin(old).and_then(|p| Version::parse(&p)),
        scan_pin(new).and_then(|p| Version::parse(&p)),
    ) else {
        return false;
    };
    if from >= to {
        return false;
    }
    let (old, new) = (without_pin_and_sums(old), without_pin_and_sums(new));
    // `upgrade` also adds the 2 lines of the return states and the card agents to
    // `[harness]` of a project with agent files of its own (design 0.8.2, D105).
    let new = without_added_lines(&old, &new);
    if old == new {
        return true;
    }
    // `upgrade` also adds the names of the skills that the release gives
    // (ADR 0025). The list `skills` of `[harness]` on one line may get
    // more names of skills. Nothing else may change.
    let ((old_rest, old_list), (new_rest, new_list)) =
        (without_skills_line(&old), without_skills_line(&new));
    let (Some(old_list), Some(new_list)) = (old_list, new_list) else {
        return false;
    };
    old_rest == new_rest
        && old_list.iter().all(|n| new_list.contains(n))
        && new_list
            .iter()
            .all(|n| old_list.contains(n) || Skill::from_key(n).is_some())
}

/// The 2 lines that `upgrade` adds to the table `[harness]` of a project with
/// agent files of its own (design 0.8.2, D105).
const UPGRADE_LINES: [&str; 2] = ["return-states = []", "card-agents = [\"spec-dna\"]"];

/// `new` without each line of `UPGRADE_LINES` in the table `[harness]` that
/// `old` lacks. A line that `old` has stays, so the removal of a line, a second
/// copy of it and another value of the key are changes.
fn without_added_lines(old: &str, new: &str) -> String {
    let in_harness = |text: &str, wanted: &str| {
        let mut table = String::new();
        text.lines().any(|line| {
            let trimmed = line.trim();
            if trimmed.starts_with('[') {
                table = trimmed.split('#').next().unwrap_or("").trim().to_string();
            }
            table == "[harness]" && trimmed == wanted
        })
    };
    let drop: Vec<&str> = UPGRADE_LINES
        .into_iter()
        .filter(|l| !in_harness(old, l) && in_harness(new, l))
        .collect();
    let mut table = String::new();
    let mut dropped: Vec<&str> = Vec::new();
    new.split_inclusive('\n')
        .filter(|line| {
            let trimmed = line.trim();
            if trimmed.starts_with('[') {
                table = trimmed.split('#').next().unwrap_or("").trim().to_string();
            }
            let hit =
                table == "[harness]" && drop.contains(&trimmed) && !dropped.contains(&trimmed);
            if hit {
                dropped.push(trimmed);
            }
            !hit
        })
        .collect()
}

/// The text of a configuration without the line `skills = [...]` of the table
/// `[harness]`, and the names of that list. The list is `None` if the table
/// has no such line, or if the line is not a list of strings on one line.
fn without_skills_line(text: &str) -> (String, Option<Vec<String>>) {
    let mut table = String::new();
    let mut list = None;
    let mut kept = String::new();
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            table = trimmed.split('#').next().unwrap_or("").trim().to_string();
        }
        let is_key = trimmed
            .strip_prefix("skills")
            .is_some_and(|r| r.trim_start().starts_with('='));
        if table == "[harness]" && is_key {
            let names = line.parse::<Table>().ok().and_then(|t| {
                t.get("skills")?
                    .as_array()?
                    .iter()
                    .map(|v| v.as_str().map(str::to_string))
                    .collect::<Option<Vec<_>>>()
            });
            if names.is_some() {
                list = names;
                continue;
            }
        }
        kept.push_str(line);
    }
    (kept, list)
}

/// True if the text of a `Cargo.toml` is the package `spec-dna` with the
/// version `version` (ADR 0013, the 2 facts of the tree binary). A text that
/// does not parse, or that has no such `[package]`, gives `false`.
pub fn is_tree_manifest(text: &str, version: &str) -> bool {
    let Ok(table) = text.parse::<Table>() else {
        return false;
    };
    let Some(package) = table.get("package").and_then(Value::as_table) else {
        return false;
    };
    package.get("name").and_then(Value::as_str) == Some("spec-dna")
        && package.get("version").and_then(Value::as_str) == Some(version)
}

/// The message of a pin mismatch (ADR 0003). `sums` is `[spec-dna-sha256]`,
/// if the file has the table. The release form needs the public install
/// source and the sum of the asset of this binary. For a pin that a binary
/// runs (`dispatch_pin`), the message names the install as
/// `<versions>/<pin>/bin/spec-dna`, and `cargo install` with `--root`, and no
/// command that writes the binary on `PATH`. The last sentence follows the
/// class of the pin (D134): `upgrade` moves a project that pins 0.4.0 or
/// later, and a project that pins an earlier version moves to 0.4.2 first.
pub fn pin_mismatch_message(pin: &str, source: &str, sums: Option<&[(String, String)]>) -> String {
    mismatch_message(pin, source, sums, VERSION, versions_dir().as_deref())
}

/// `pin_mismatch_message` for a given version of the binary and a given folder
/// of the versions, so a test can reach each class of the pin. `dir` is the
/// folder of the versions, or `None` if no folder is known.
fn mismatch_message(
    pin: &str,
    source: &str,
    sums: Option<&[(String, String)]>,
    binary: &str,
    dir: Option<&std::path::Path>,
) -> String {
    let release = release::own_asset(pin)
        .filter(|_| source == DEFAULT_INSTALL_SOURCE)
        .and_then(|a| sums.and_then(|s| s.iter().find(|(k, _)| *k == a).cloned()));
    let mut m = format!("spec-dna.toml pins version {pin}, but this binary is {binary}.\n");
    if dispatch_pin(pin, binary) {
        // The binary of the pin goes in its own folder, and the text is the same
        // when the file exists. No line writes the binary on `PATH`: without
        // `--root`, `cargo install` writes in the folder of the binary on `PATH`.
        let (root, file) = match dir {
            Some(dir) => {
                let root = dir.join(pin);
                let file = root.join("bin").join(program_name());
                (root.display().to_string(), file.display().to_string())
            }
            None => (
                format!("<versions>/{pin}"),
                format!("<versions>/{pin}/bin/{}", program_name()),
            ),
        };
        let place = format!(
            "install it as {file}, and spec-dna runs it for this tree, unless this tree builds the binary of its own version (docs/quickstart.md#keep-2-versions)"
        );
        let build = format!(
            "cargo install --locked --git {source} --tag v{pin} --root \"{root}\" spec-dna"
        );
        match release {
            Some((asset, sum)) => m.push_str(&format!(
                "  To use {pin}, {place}. Download it and compare its SHA-256 with spec-dna.toml:\n    {source}/releases/download/v{pin}/{asset}\n    SHA-256: {sum}\n  Or build it from source:\n    {build}\n"
            )),
            None => m.push_str(&format!("  To use {pin}, {place}:\n    {build}\n")),
        }
    } else {
        let build = format!("cargo install --locked --force --git {source} --tag v{pin} spec-dna");
        match release {
            Some((asset, sum)) => m.push_str(&format!(
                "  To use {pin}, download it and compare its SHA-256 with spec-dna.toml:\n    {source}/releases/download/v{pin}/{asset}\n    SHA-256: {sum}\n  Or build it from source:\n    {build}\n"
            )),
            None => m.push_str(&format!("  To use {pin}, install it:\n    {build}\n")),
        }
    }
    match pin_class(pin, binary) {
        PinClass::BeforeOldest => m.push_str(&format!(
            "  First move the project to {PIN_FIRST_STEP} with the {PIN_FIRST_STEP} binary and `spec-dna init`, then run `spec-dna upgrade`."
        )),
        PinClass::Model05 | PinClass::Model06 if sums.is_some() => m.push_str(&format!(
            "  To move the project to {binary}, download {DEFAULT_INSTALL_SOURCE}/releases/download/v{binary}/spec-dna-pin.toml to a place outside the repository, for example the folder above it, verify it with `gh attestation verify`, and run `spec-dna upgrade --pin-file ../spec-dna-pin.toml` in the root folder of the repository."
        )),
        PinClass::Model05 | PinClass::Model06 => m.push_str(&format!(
            "  To move the project to {binary}, run `spec-dna upgrade`."
        )),
        // The binary is older than the project: no sentence moves the
        // project to an older version. The pin of the binary is no mismatch.
        PinClass::AfterBinary | PinClass::Binary => {
            m.pop();
        }
        // The sentence of 0.5: the person sets the pin to the binary.
        PinClass::Invalid if sums.is_some() => m.push_str(&format!(
            "  To move the project to {binary}, replace `spec-dna` and `[spec-dna-sha256]` in spec-dna.toml with {DEFAULT_INSTALL_SOURCE}/releases/download/v{binary}/spec-dna-pin.toml and run `spec-dna init`."
        )),
        PinClass::Invalid => m.push_str(&format!(
            "  To move the project to {binary}, set `spec-dna = \"{binary}\"` in spec-dna.toml and run `spec-dna init`."
        )),
    }
    m
}

/// The pin mismatch message for a text that does not parse as a
/// configuration. It reads the install source and the sums from the TOML
/// table, if the text is valid TOML.
pub fn pin_mismatch_of_text(pin: &str, text: &str) -> String {
    let table: Table = text.parse().unwrap_or_default();
    let source = match table.get("install-source") {
        Some(Value::String(s)) if !s.trim().is_empty() && !s.contains(char::is_whitespace) => {
            s.as_str()
        }
        _ => DEFAULT_INSTALL_SOURCE,
    };
    let sums = sha256_table(table.get("spec-dna-sha256"), pin)
        .ok()
        .flatten();
    pin_mismatch_message(pin, source, sums.as_deref())
}

#[derive(Clone, Debug)]
pub struct Root {
    pub path: String,
    /// `None` for a mixed root.
    pub single_type: Option<DocType>,
    /// The type of a document that its front matter and its place give no
    /// type. A root of one type has it. A mixed root has it only if the file
    /// sets `default-type`: with none, such a document gives SD303.
    pub default_type: Option<DocType>,
    pub status: Option<String>,
    pub exclude: Vec<String>,
    pub legacy_ids: Vec<LegacyId>,
    pub legacy_keys: Vec<Pattern>,
    /// Legacy status words, each with the status that it maps to.
    pub status_map: Vec<(String, String)>,
    /// For each type (index `DocType as usize`), the headings of its required
    /// section. A document of that type needs one of them. An empty list means
    /// no required section.
    pub required_sections: [Vec<Vec<String>>; DocType::COUNT],
    /// For each type, the names of its amendment sections. A heading starts an
    /// amendment section if it is a name, or if it starts with a name and a
    /// character that is not a letter or a digit.
    pub amendment_sections: [Vec<String>; DocType::COUNT],
    /// If false, a document over the hard budget gives a warning, not an
    /// error.
    pub enforce_budgets: bool,
    /// The profile of this root, if it differs from the project profile.
    pub profile: Option<Profile>,
    /// Severity overrides for this root. They replace `[rules]`.
    pub rules: Rules,
    /// For each type, the names of its history sections (iteration logs,
    /// discussions, superseded drafts). They match as amendment sections do.
    /// `spec-dna history` moves them into a `research` document. In a
    /// decision, they are not locked text.
    pub history_sections: [Vec<String>; DocType::COUNT],
    /// For each type, the names of the sections that belong to the
    /// requirements, such as a coverage table. When requirements move, their
    /// rows move with them.
    pub companion_sections: [Vec<String>; DocType::COUNT],
    /// For each type, the names of its live sections, such as a
    /// progress section. They match as amendment sections do. In a
    /// decision, they are not locked text, and their text can change in
    /// place.
    pub live_sections: [Vec<String>; DocType::COUNT],
    /// For a root of type `research`: the namespace of its ids, a suffix of
    /// its path that no other research root has. Thus the ids of two
    /// research roots never collide.
    pub namespace: Option<String>,
}

/// The profiles (docs/profiles.md). A profile gives the default severity of
/// each diagnostic code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Lite,
    Standard,
    Strict,
}

impl Profile {
    pub const ALL: [Profile; 3] = [Profile::Lite, Profile::Standard, Profile::Strict];

    pub fn name(self) -> &'static str {
        match self {
            Profile::Lite => "lite",
            Profile::Standard => "standard",
            Profile::Strict => "strict",
        }
    }

    pub fn from_name(s: &str) -> Option<Profile> {
        Profile::ALL.into_iter().find(|p| p.name() == s)
    }

    /// The default severity of a code in this profile. `None` turns the code
    /// off. A code that is not in the table keeps the severity of its
    /// definition in every profile.
    pub fn severity(self, code: Code) -> Option<Severity> {
        use Severity::{Error as E, Warning as W};
        let (lite, standard, strict) = match code.code() {
            "SD101" | "SD102" | "SD103" | "SD104" | "SD105" | "SD106" | "SD201" | "SD202"
            | "SD203" | "SD204" | "SD205" | "SD702" => (Some(W), Some(E), Some(E)),
            "SD701" | "SD703" | "SD704" => (Some(W), Some(W), Some(E)),
            "SD606" | "SD607" | "SD608" => (None, Some(W), Some(E)),
            "SD801" | "SD802" | "SD803" | "SD804" | "SD805" => (None, None, Some(W)),
            "SD901" | "SD902" | "SD903" | "SD904" | "SD907" => (None, Some(W), Some(W)),
            "SD905" => (None, Some(W), Some(W)),
            // A line that names a finished folder (design 0.9.2, D144). A new
            // rule is a warning (ADR 0003). Off in `lite`.
            "SD906" => (None, Some(W), Some(W)),
            "SD910" | "SD914" | "SD915" | "SD916" | "SD919" | "SD920" | "SD922" => {
                (Some(W), Some(E), Some(E))
            }
            "SD911" | "SD913" => (None, Some(W), Some(W)),
            "SD912" => (None, Some(W), Some(E)),
            "SD917" | "SD921" | "SD923" | "SD924" | "SD925" => (None, Some(W), Some(E)),
            "SD918" => (None, Some(W), Some(W)),
            // An edit of an approved body (ADR 0057). A warning in 0.10.3, an
            // error in `standard` and `strict` from 0.11.0 (ADR 0003, amendment of
            // 2026-12-27; ADR 0058). `lite` keeps the warning.
            "SD943" => (Some(W), Some(E), Some(E)),
            "SD507" => (None, None, Some(W)),
            // An advisor model in `[harness.roles]` (ADR 0062). A new rule is a
            // warning (ADR 0003). Off in `lite`.
            "SD508" => (None, Some(W), Some(W)),
            // The test reports (design 0.8.0, D1). Off in `lite`. The codes run
            // only with a `[evidence] reports` key that is not empty.
            "SD613" | "SD614" | "SD615" | "SD617" => (None, Some(E), Some(E)),
            "SD616" | "SD621" => (None, Some(W), Some(E)),
            // A plain stamp that holds the line `reused` (design 0.8.2, D103). A
            // new rule is a warning (ADR 0003), and a touch with no change can
            // give it, so it is a warning in `strict` too.
            "SD622" => (None, Some(W), Some(W)),
            // A `covers:` tag above a group (design 0.8.2, D106). A new rule is a
            // warning (ADR 0003).
            "SD623" => (None, Some(W), Some(W)),
            // A failed bound case (design 0.8.2, `gate-holes`, ADR 0034, the
            // amendment of 2026-11-30). A test that fails is a defect, so it is
            // an error where SD616 is a warning. A rule for the group `reports`
            // or for the code sets it down.
            "SD624" => (None, Some(E), Some(E)),
            // A `covers:` tag in a `draft` document (change `draft-evidence`).
            // The evidence gate skips such a document. A new rule is a warning
            // (ADR 0003), off in `lite`.
            "SD625" => (None, Some(W), Some(W)),
            // A test file with a tag that no report names (0.10.4). A new rule is
            // a warning (ADR 0003).
            "SD626" => (None, Some(W), Some(W)),
            // The proof of a record that the cases of the tree no longer match
            // (0.11.0). It reads the reports. A new rule is a warning (ADR 0003).
            "SD944" => (None, Some(W), Some(W)),
            // The system model (ADR 0063). A new rule is a warning (ADR 0003).
            // Off in `lite`. The codes run only with the table `[system]`.
            "SD651" | "SD652" | "SD653" | "SD654" | "SD655" => (None, Some(W), Some(W)),
            // The proof levels and the proof debt (design 0.8.0, D2). Off in
            // `lite`. SD618 and SD619 run on a marker, and SD620 on the key
            // `reliable-for`.
            "SD618" => (None, Some(W), Some(W)),
            "SD619" => (None, Some(W), Some(E)),
            "SD620" => (None, Some(E), Some(E)),
            // The acceptance record (design 0.8.0, D3). Off in `lite`. The codes
            // need no key: `accept` and `finish` use them where a change has a
            // plan that needs a record.
            "SD927" | "SD928" | "SD929" | "SD930" | "SD931" | "SD932" | "SD933" | "SD934"
            | "SD935" | "SD941" => (None, Some(E), Some(E)),
            // The invariants and the deviations (design 0.8.0, D6 and D7). Off
            // in `lite`. SD936 and SD937 run only with `[change] invariants`
            // (`configured_severity`). The deviations need no key.
            "SD936" | "SD937" | "SD938" | "SD939" | "SD940" => (None, Some(E), Some(E)),
            // A repeated deviation id in a plan that SD939 does not read. It is a
            // new rule, so it is a warning (ADR 0003).
            "SD942" => (None, Some(W), Some(W)),
            // The roll-up (design 0.8.0, D52). Off in `lite`. SD641 and SD642
            // run where a summary or a `system` or `product` document has
            // pins. A stale summary is an error in `standard` and `strict`.
            "SD641" | "SD642" | "SD643" | "SD644" => (None, Some(E), Some(E)),
            "SD645" => (None, Some(W), Some(W)),
            // The roll-up of more sources (design 0.8.1, D84). Off in `lite`.
            // A summary that rests on nothing and a changed note are warnings.
            // As an error, SD646 stops `finish` after a change removes the last
            // requirement of an area, and no edit clears it (ADR 0017).
            "SD646" | "SD647" => (None, Some(W), Some(W)),
            // An `applies-to` of a summary that matches no file (ADR 0035,
            // amendment of 2026-11-29). Off in `lite`, a warning in the 2 others.
            "SD648" => (None, Some(W), Some(W)),
            // A summary with no pin, an empty frontier and no pinning document
            // (design 0.8.2, item 4). A new rule is a warning (ADR 0003).
            "SD649" => (None, Some(W), Some(W)),
            // The budget of an area (design 0.8.0, D55). Off in `lite`. The
            // codes run only with the key `[budgets.area]`.
            "SD705" => (None, Some(W), Some(E)),
            "SD706" => (None, Some(E), Some(E)),
            "SD707" => (None, Some(W), Some(E)),
            _ => return Some(code.severity()),
        };
        match self {
            Profile::Lite => lite,
            Profile::Standard => standard,
            Profile::Strict => strict,
        }
    }
}

/// Severity overrides: a rule group or a diagnostic code, and its severity
/// (`None` is "off").
pub type Rules = Vec<(String, Option<Severity>)>;

/// The rule groups. A rule with a group name sets every code of the group.
pub const GROUPS: [(&str, &[&str]); 14] = [
    ("references", &["SD101", "SD102", "SD104", "SD106"]),
    ("ids", &["SD201", "SD202", "SD203", "SD204", "SD205"]),
    ("budgets", &["SD701", "SD702", "SD703", "SD704"]),
    ("area-budget", &["SD705", "SD706", "SD707"]),
    ("drift", &["SD606", "SD607"]),
    ("evidence", &["SD103", "SD105", "SD608"]),
    (
        "reports",
        &[
            "SD613", "SD614", "SD615", "SD616", "SD617", "SD621", "SD622", "SD623", "SD624",
            "SD626", "SD944",
        ],
    ),
    ("proof", &["SD618", "SD619", "SD620"]),
    (
        "acceptance",
        &[
            "SD927", "SD928", "SD929", "SD930", "SD931", "SD932", "SD933", "SD934", "SD935",
            "SD936", "SD937", "SD938", "SD939", "SD940", "SD941", "SD942",
        ],
    ),
    (
        "rollup",
        &[
            "SD641", "SD642", "SD643", "SD644", "SD645", "SD646", "SD647", "SD648", "SD649",
        ],
    ),
    ("lint", &["SD801", "SD802", "SD803", "SD804", "SD805"]),
    ("layers", &["SD901", "SD902", "SD903", "SD904", "SD907"]),
    (
        "changes",
        &[
            "SD905", "SD906", "SD910", "SD911", "SD912", "SD913", "SD914", "SD915", "SD916",
            "SD917", "SD918", "SD919", "SD920", "SD921", "SD922", "SD923", "SD924", "SD925",
            "SD926",
        ],
    ),
    ("system", &["SD651", "SD652", "SD653", "SD654", "SD655"]),
];

/// True for a code of the group `changes`: SD905, SD906 and SD910 to SD926.
/// Why a glob of `[evidence] reports` is not a path below the repository root,
/// or `None`. A report glob is from the root: it has no absolute path, no drive
/// letter and no `..` segment.
fn report_glob_problem(glob: &str) -> Option<&'static str> {
    let g = glob.trim();
    let bytes = g.as_bytes();
    if g.starts_with('/') || g.starts_with('\\') {
        return Some("it is an absolute path");
    }
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Some("it starts with a drive letter");
    }
    if g.split(['/', '\\']).any(|seg| seg == "..") {
        return Some("it has a `..` segment");
    }
    None
}

fn is_change_code(code: Code) -> bool {
    GROUPS
        .iter()
        .any(|g| g.0 == "changes" && g.1.contains(&code.code()))
}

/// True for a code of the group `acceptance` (design 0.8.0, D3).
pub(crate) fn is_acceptance_code(code: Code) -> bool {
    GROUPS
        .iter()
        .any(|g| g.0 == "acceptance" && g.1.contains(&code.code()))
}

/// Reads a severity value: `"off"` (`None`), `"warning"` or `"error"`.
fn severity_value(v: &Value, key: &str) -> Result<Option<Severity>, String> {
    match v.as_str() {
        Some("warning") => Ok(Some(Severity::Warning)),
        Some("error") => Ok(Some(Severity::Error)),
        Some("off") => Ok(None),
        _ => Err(format!("`{key}` must be \"off\", \"warning\" or \"error\"")),
    }
}

/// Reads a rules table: each key is a group name or a code.
fn rules_table(v: &Value, key: &str) -> Result<Rules, String> {
    let tbl = v
        .as_table()
        .ok_or_else(|| format!("`{key}` must be a table"))?;
    let mut out = Vec::new();
    for (name, sev) in tbl {
        if !GROUPS.iter().any(|g| g.0 == name) && Code::from_code(name).is_none() {
            let groups: Vec<&str> = GROUPS.iter().map(|g| g.0).collect();
            return Err(format!(
                "`{key}.{name}` is not a rule group ({}) or a diagnostic code",
                groups.join(", ")
            ));
        }
        out.push((name.clone(), severity_value(sev, &format!("{key}.{name}"))?));
    }
    Ok(out)
}

/// Where the severity of a code comes from, for a file of a root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    /// A rule of the root or of `[rules]`, by the code or by its group. `None`
    /// turns the code off.
    Rule(Option<Severity>),
    /// No rule: the profile of the root, or else of the project, gives it.
    Default(Profile),
}

/// Returns the override of a code in one rules table. A code rule has priority
/// over a group rule.
fn rule_for(rules: &Rules, code: Code) -> Option<Option<Severity>> {
    if let Some((_, s)) = rules.iter().find(|r| r.0 == code.code()) {
        return Some(*s);
    }
    let group = GROUPS.iter().find(|g| g.1.contains(&code.code()))?.0;
    rules.iter().find(|r| r.0 == group).map(|r| r.1)
}

/// The default required section of a decision: its outcome.
pub const DEFAULT_DECISION_SECTIONS: [&str; 2] = ["Decision Outcome", "Decision"];

/// The default amendment section of a decision.
pub const DEFAULT_AMENDMENT_SECTIONS: [&str; 1] = ["Amendments"];

/// The live sections of a decision by default (design 0.6.0, "Templates").
/// Its text can change in place after the decision has the status `accepted`.
pub const DEFAULT_LIVE_SECTIONS: [&str; 1] = ["Status"];

#[derive(Clone, Debug)]
pub struct LegacyId {
    pub alias: String,
    pub file: Pattern,
}

impl LegacyId {
    /// Returns the alias for a document slug, if the slug matches.
    pub fn alias_for(&self, slug: &str) -> Option<String> {
        let n = self.file.capture(slug)?;
        let n = n.trim_start_matches('0');
        let n = if n.is_empty() { "0" } else { n };
        Some(self.alias.replace("{n}", n))
    }

    /// Returns the prefix of a `PREFIX-{n}` alias. spec-dna uses it to find
    /// bare tokens.
    pub fn token_prefix(&self) -> Option<&str> {
        let p = self.alias.strip_suffix("-{n}")?;
        (!p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()))
        .then_some(p)
    }
}

/// A name pattern: literal text, `{n}` (one or more digits) and `*` (any text).
#[derive(Clone, Debug)]
pub struct Pattern {
    parts: Vec<Part>,
    /// The text of the pattern, as the configuration writes it.
    pub source: String,
}

#[derive(Clone, Debug)]
enum Part {
    Lit(String),
    Num,
    Star,
}

impl Pattern {
    pub fn new(source: &str) -> Result<Self, String> {
        let mut parts = Vec::new();
        let mut lit = String::new();
        let mut rest = source;
        while !rest.is_empty() {
            if let Some(r) = rest.strip_prefix("{n}") {
                if !lit.is_empty() {
                    parts.push(Part::Lit(std::mem::take(&mut lit)));
                }
                parts.push(Part::Num);
                rest = r;
            } else if let Some(r) = rest.strip_prefix('*') {
                if !lit.is_empty() {
                    parts.push(Part::Lit(std::mem::take(&mut lit)));
                }
                parts.push(Part::Star);
                rest = r;
            } else {
                let ch = rest.chars().next().unwrap();
                if ch == '{' || ch == '}' {
                    return Err(format!("pattern `{source}`: only `{{n}}` is a placeholder"));
                }
                lit.push(ch);
                rest = &rest[ch.len_utf8()..];
            }
        }
        if !lit.is_empty() {
            parts.push(Part::Lit(lit));
        }
        Ok(Pattern {
            parts,
            source: source.to_string(),
        })
    }

    pub fn is_match(&self, s: &str) -> bool {
        let mut cap = None;
        match_parts(&self.parts, s, &mut cap)
    }

    /// Returns the digits that the first `{n}` matches.
    pub fn capture(&self, s: &str) -> Option<String> {
        let mut cap = None;
        match_parts(&self.parts, s, &mut cap).then(|| cap.unwrap_or_default())
    }
}

fn match_parts(parts: &[Part], s: &str, cap: &mut Option<String>) -> bool {
    match parts.split_first() {
        None => s.is_empty(),
        Some((Part::Lit(l), rest)) => s
            .strip_prefix(l.as_str())
            .is_some_and(|r| match_parts(rest, r, cap)),
        Some((Part::Num, rest)) => {
            let digits = s.bytes().take_while(u8::is_ascii_digit).count();
            // Try the longest run first, so that `{n}*` keeps all digits.
            for len in (1..=digits).rev() {
                let mut c = cap.clone();
                if c.is_none() {
                    c = Some(s[..len].to_string());
                }
                if match_parts(rest, &s[len..], &mut c) {
                    *cap = c;
                    return true;
                }
            }
            false
        }
        Some((Part::Star, rest)) => s
            .char_indices()
            .map(|(i, _)| i)
            .chain([s.len()])
            .any(|i| match_parts(rest, &s[i..], cap)),
    }
}

/// The message for a type name that is not a type. For a type name of 0.5,
/// it names the new type. `key` is the key that holds the name.
pub(crate) fn unknown_type(key: &str, name: &str) -> String {
    format!(
        "{key}: unknown type `{name}`; {}",
        DocType::unknown_hint(name)
    )
}

/// The budget of a plan in 0.6.1. 0.7.0 gives the type no default budget, but a
/// `[budgets.plan]` table with one field takes the other field from here.
const PLAN_SOFT_0_6: u32 = 6_000;
const PLAN_HARD_0_6: u32 = 12_000;

pub const DEFAULT_BUDGETS: [(u32, u32); DocType::COUNT] = [
    (8_000, 16_000),  // product
    (8_000, 16_000),  // system
    (10_000, 20_000), // terms
    (8_000, 16_000),  // roadmap
    (8_000, 16_000),  // questions
    (3_000, 6_000),   // rule: `context` serves it first, so it stays short
    (10_000, 20_000), // requirements
    (10_000, 20_000), // interface
    (7_000, 14_000),  // decision
    (14_000, 28_000), // procedure
    (6_000, 12_000),  // incident
    (0, 0),           // research: cold material, no budget
    (6_000, 12_000),  // intent
    (10_000, 20_000), // spec
    (0, 0),           // plan: it grows with the size of the change, so it has no default budget
    (3_000, 6_000), // summary: the budget of a rule, because `context` serves it first (design 0.8.0, D50)
];

/// The default required sections of each type: a list of groups. A document
/// needs one heading of each group.
pub fn default_required_sections() -> [Vec<Vec<String>>; DocType::COUNT] {
    let mut out: [Vec<Vec<String>>; DocType::COUNT] = Default::default();
    let group = |h: &[&str]| h.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    out[DocType::Decision as usize] = vec![group(&DEFAULT_DECISION_SECTIONS)];
    out[DocType::Rule as usize] = vec![group(&["Rules"])];
    out[DocType::Incident as usize] = vec![group(&["Summary"]), group(&["Root cause"])];
    out[DocType::Intent as usize] = vec![group(&["Intent", "Problem", "Summary"])];
    out[DocType::Spec as usize] = vec![group(&["Delta"])];
    out[DocType::Plan as usize] = vec![group(&["Files"])];
    out
}

/// The default globs of test files, for `covers:` tags. They cover the usual
/// test directories and file names of common stacks.
pub const DEFAULT_TEST_GLOBS: [&str; 10] = [
    "**/tests/**",
    "**/test/**",
    "**/__tests__/**",
    "**/*_test.*",
    "**/*_tests.*",
    "**/test_*.*",
    "**/*.test.*",
    "**/*.spec.*",
    "**/*Test.*",
    "**/*_spec.*",
];

/// One table `[[evidence.scope]]` (ADR 0060): the globs of the reports, and the
/// globs of the paths of the code tree that those reports depend on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceScope {
    pub reports: Vec<String>,
    pub paths: Vec<String>,
}

/// Why a glob of `[[evidence.scope]] paths` is not a path of the repository, or
/// `None`. It is a report glob that also has no control character and is not
/// empty.
fn scope_path_problem(glob: &str) -> Option<&'static str> {
    if glob.trim_matches('/').is_empty() {
        Some("it is empty")
    } else if glob.contains(char::is_control) {
        Some("it has a control character")
    } else {
        report_glob_problem(glob)
    }
}

/// Reads the value of `[evidence] scope`: an array of tables with the keys
/// `reports` and `paths`, each a non-empty list of valid globs.
fn scope_tables(v: &Value) -> Result<Vec<EvidenceScope>, String> {
    let list = v
        .as_array()
        .filter(|a| a.iter().all(Value::is_table))
        .ok_or("`evidence.scope` must be an array of tables: write `[[evidence.scope]]`")?;
    let mut out = Vec::new();
    for (i, v) in list.iter().enumerate() {
        let prefix = format!("evidence.scope[{}].", i + 1);
        let mut f = Fields::new(
            v.as_table().ok_or("`evidence.scope` has a bad item")?,
            &prefix,
        );
        let reports = f.opt_strs("reports")?;
        let paths = f.opt_strs("paths")?;
        f.done()?;
        for (key, globs) in [("reports", &reports), ("paths", &paths)] {
            if globs.is_empty() {
                return Err(format!("`{prefix}{key}` is required: give at least 1 glob"));
            }
            for g in globs {
                let why = if key == "reports" {
                    report_glob_problem(g)
                } else {
                    scope_path_problem(g)
                };
                if let Some(why) = why {
                    return Err(format!("`{prefix}{key}` has the glob `{g}`: {why}"));
                }
            }
        }
        out.push(EvidenceScope { reports, paths });
    }
    Ok(out)
}

/// The values of `[evidence] reliable-for`: the changes whose requirements need
/// the level `reliable` (design 0.8.0, D2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ReliableFor {
    /// No change needs it. The default.
    #[default]
    None,
    /// A change of the class `higher-risk`.
    HigherRisk,
    /// Each change.
    All,
}

impl ReliableFor {
    pub fn name(self) -> &'static str {
        match self {
            ReliableFor::None => "none",
            ReliableFor::HigherRisk => "higher-risk",
            ReliableFor::All => "all",
        }
    }

    pub fn from_name(s: &str) -> Option<ReliableFor> {
        [ReliableFor::None, ReliableFor::HigherRisk, ReliableFor::All]
            .into_iter()
            .find(|v| v.name() == s)
    }
}

/// The default of `[evidence] reliable-runs`.
pub const DEFAULT_RELIABLE_RUNS: u32 = 3;

/// The default of `[evidence] tree-exclude`: the paths that the code tree
/// leaves out (design 0.8.0, D1). Each Markdown file is a document, so an edit
/// of a document never makes a test report stale.
pub const DEFAULT_TREE_EXCLUDE: [&str; 2] = ["**/*.md", "**/*.markdown"];

/// The line (from 1) of the key `approvers` in the table `[change]` of a
/// configuration text. It is 1 if the text has no such line.
fn approvers_line(text: &str) -> u32 {
    let mut in_change = false;
    for (i, line) in text.lines().enumerate() {
        let t = line.trim_start();
        if t.starts_with('[') {
            let name = t.trim_start_matches('[').split(']').next().unwrap_or("");
            in_change = !t.starts_with("[[") && name.trim() == "change";
        } else if in_change
            && let Some(rest) = t.strip_prefix("approvers")
            && rest.trim_start().starts_with('=')
        {
            return u32::try_from(i + 1).unwrap_or(1);
        }
    }
    1
}

impl Config {
    /// The area of a document path (from the repository root): its first
    /// folder under the folder of the layer of `requirements`, or under a
    /// root of the type `requirements`. A file that is directly in that folder
    /// is in no area.
    pub fn area_of_path<'a>(&self, path: &'a str) -> Option<&'a str> {
        let root = &self.roots[self.root_of(path)?];
        let rel = root.rel(path);
        let rest = if root.single_type == Some(DocType::Requirements) {
            rel
        } else {
            let dir = self
                .layers
                .layer_of_type(DocType::Requirements)
                .and_then(|i| self.layers.layers()[i].dir())?;
            rel.strip_prefix(dir)?.strip_prefix('/')?
        };
        let (area, tail) = rest.split_once('/')?;
        (!area.is_empty() && !tail.is_empty()).then_some(area)
    }

    /// The area of `path` and the name of `areas` that it equals in lowercase
    /// ASCII and not in bytes, if there is one. `new` and `mv` stop for it.
    /// With an empty `areas` there is none.
    pub fn area_case_clash<'a>(&self, path: &'a str) -> Option<(&'a str, &str)> {
        let area = self.area_of_path(path)?;
        self.areas
            .iter()
            .map(String::as_str)
            .find(|a| *a != area && same_area_name(a, area))
            .map(|a| (area, a))
    }

    pub fn parse(text: &str) -> Result<Config, String> {
        let table: Table = text
            .parse()
            .map_err(|e: toml::de::Error| e.to_string().trim().to_string())?;
        let mut t = Fields::new(&table, "");
        let pin = t.req_str("spec-dna")?;
        let exclude = t.opt_strs("exclude")?;
        let mut roots = Vec::new();
        if let Some(v) = t.take("roots") {
            let arr = v
                .as_array()
                .ok_or("`roots` must be an array of tables (`[[roots]]`)")?;
            for (i, item) in arr.iter().enumerate() {
                let tbl = item
                    .as_table()
                    .ok_or("`roots` must be an array of tables (`[[roots]]`)")?;
                roots.push(Root::parse(tbl, &format!("roots[{i}].")).map_err(|e| e.to_string())?);
            }
        }
        if roots.is_empty() {
            return Err("at least one `[[roots]]` table is required".into());
        }
        for (i, a) in roots.iter().enumerate() {
            if roots[..i].iter().any(|b| b.path == a.path) {
                return Err(format!("root `{}` is listed twice", a.path));
            }
        }
        set_namespaces(&mut roots);
        let mut budgets = DEFAULT_BUDGETS;
        let mut growth = DEFAULT_GROWTH;
        let mut amendment_growth = None;
        let mut area_budget = None;
        if let Some(v) = t.take("budgets") {
            let tbl = v.as_table().ok_or("`budgets` must be a table")?;
            let mut b = Fields::new(tbl, "budgets.");
            growth = b.opt_u32("growth")?.unwrap_or(growth);
            amendment_growth = b.opt_u32("amendment-growth")?;
            for name in tbl.keys() {
                if DocType::from_name(name).is_none() && DocType::from_old_name(name).is_some() {
                    return Err(unknown_type(&format!("`budgets.{name}`"), name));
                }
            }
            // The area has its own budget (D55): a missing field is 0, which
            // turns that budget off. No table, no area budget.
            if let Some(v) = b.take("area") {
                let tbl = v.as_table().ok_or("`budgets.area` must be a table")?;
                let mut f = Fields::new(tbl, "budgets.area.");
                let soft = f.opt_u32("soft")?.unwrap_or(0);
                let hard = f.opt_u32("hard")?.unwrap_or(0);
                if hard > 0 && hard < soft {
                    return Err("`budgets.area`: `hard` is below `soft`".to_string());
                }
                f.done()?;
                area_budget = Some((soft, hard));
            }
            for ty in DocType::ALL {
                if let Some(v) = b.take(ty.name()) {
                    let tbl = v
                        .as_table()
                        .ok_or_else(|| format!("`budgets.{}` must be a table", ty.name()))?;
                    let mut f = Fields::new(tbl, &format!("budgets.{}.", ty.name()));
                    let (soft, hard) = budgets[ty as usize];
                    let (soft, hard) = match (ty, f.opt_u32("soft")?, f.opt_u32("hard")?) {
                        // A `plan` table with one field only keeps working as in
                        // 0.6.1: the other field is the old default. The old
                        // default gives way to an explicit value, so it never
                        // makes `hard` lower than `soft`.
                        (DocType::Plan, Some(s), None) => (s, PLAN_HARD_0_6.max(s)),
                        (DocType::Plan, None, Some(h)) => (PLAN_SOFT_0_6.min(h), h),
                        (_, s, h) => (s.unwrap_or(soft), h.unwrap_or(hard)),
                    };
                    if hard < soft {
                        return Err(format!("`budgets.{}`: `hard` is below `soft`", ty.name()));
                    }
                    budgets[ty as usize] = (soft, hard);
                    f.done()?;
                }
            }
            b.done()?;
        }
        let mut max_words = 30;
        let mut history_terms = None;
        if let Some(v) = t.take("lint") {
            let tbl = v.as_table().ok_or("`lint` must be a table")?;
            let mut f = Fields::new(tbl, "lint.");
            max_words = f.opt_u32("max-words")?.unwrap_or(max_words);
            if f.table.contains_key("history-terms") {
                let terms = f.opt_strs("history-terms")?;
                for (i, term) in terms.iter().enumerate() {
                    if term.trim().is_empty() {
                        return Err("`lint.history-terms` has an empty phrase".into());
                    }
                    if terms[..i].contains(term) {
                        return Err(format!(
                            "`lint.history-terms` lists `{term}` more than once"
                        ));
                    }
                }
                history_terms = Some(terms);
            }
            f.done()?;
        }
        // 8,000 characters (about 2,000 tokens): every later request of an
        // agent carries the output again.
        let mut context_budget = 8_000;
        if let Some(v) = t.take("context") {
            let tbl = v.as_table().ok_or("`context` must be a table")?;
            let mut f = Fields::new(tbl, "context.");
            context_budget = f.opt_u32("budget")?.unwrap_or(context_budget);
            f.done()?;
        }
        let mut repos = Vec::new();
        if let Some(v) = t.take("repos") {
            let tbl = v.as_table().ok_or("`repos` must be a table")?;
            for (k, v) in tbl {
                let s = v
                    .as_str()
                    .ok_or_else(|| format!("`repos.{k}` must be a string"))?;
                repos.push((k.clone(), s.to_string()));
            }
        }
        let self_urls = t.opt_strs("self-urls")?;
        for u in &self_urls {
            let scheme = u.starts_with("https://") || u.starts_with("http://");
            // `*` is a whole path segment after the host, never the host.
            let stars_ok = u.match_indices('*').all(|(i, _)| {
                u[..i].ends_with('/')
                    && u[..i].matches('/').count() >= 3
                    && u[i + 1..].starts_with('/')
            });
            if !scheme || !u.ends_with('/') || !stars_ok {
                return Err(format!(
                    "`self-urls`: `{u}` must be an http(s) URL that ends in `/`, with `*` only as a whole path segment"
                ));
            }
        }
        let install_source = match t.take("install-source") {
            None => DEFAULT_INSTALL_SOURCE.to_string(),
            Some(Value::String(s)) if !s.trim().is_empty() && !s.contains(char::is_whitespace) => {
                s.clone()
            }
            Some(_) => {
                return Err(
                    "`install-source` must be a git URL without spaces, such as `file:///srv/git/spec-dna` or `ssh://git@host/team/spec-dna.git`".into(),
                );
            }
        };
        let sha256 = sha256_table(t.take("spec-dna-sha256"), &pin)?;
        let profile = match t.opt_str("profile")? {
            None => Profile::Standard,
            Some(p) => Profile::from_name(&p).ok_or_else(|| {
                format!("`profile` must be \"lite\", \"standard\" or \"strict\", not `{p}`")
            })?,
        };
        let rules = match t.take("rules") {
            Some(v) => rules_table(v, "rules")?,
            None => Vec::new(),
        };
        let mut types = Vec::new();
        for name in t.opt_strs("types")? {
            let ty = DocType::from_name(&name).ok_or_else(|| unknown_type("`types`", &name))?;
            if !types.contains(&ty) {
                types.push(ty);
            }
        }
        let mut evidence_tests = DEFAULT_TEST_GLOBS.map(str::to_string).to_vec();
        let mut evidence_reports: Vec<String> = Vec::new();
        let mut evidence_tree_exclude = DEFAULT_TREE_EXCLUDE.map(str::to_string).to_vec();
        let mut evidence_reliable_runs = DEFAULT_RELIABLE_RUNS;
        let mut evidence_reliable_for = ReliableFor::None;
        let mut evidence_scopes: Vec<EvidenceScope> = Vec::new();
        if let Some(v) = t.take("evidence") {
            let tbl = v.as_table().ok_or("`evidence` must be a table")?;
            let mut f = Fields::new(tbl, "evidence.");
            if f.table.contains_key("tests") {
                evidence_tests = f.opt_strs("tests")?;
            }
            if f.table.contains_key("reports") {
                evidence_reports = f.opt_strs("reports")?;
                for g in &evidence_reports {
                    if let Some(why) = report_glob_problem(g) {
                        return Err(format!(
                            "`evidence.reports` has the glob `{g}`: {why}; a report is a file of the repository"
                        ));
                    }
                }
            }
            if f.table.contains_key("tree-exclude") {
                evidence_tree_exclude = f.opt_strs("tree-exclude")?;
            }
            if let Some(v) = f.take("scope") {
                evidence_scopes = scope_tables(v)?;
            }
            if f.table.contains_key("reliable-runs") {
                let n = f.opt_u32("reliable-runs")?.unwrap_or(DEFAULT_RELIABLE_RUNS);
                if !(2..=20).contains(&n) {
                    return Err(format!(
                        "`evidence.reliable-runs` must be an integer from 2 to 20, not {n}"
                    ));
                }
                evidence_reliable_runs = n;
            }
            if f.table.contains_key("reliable-for") {
                let v = f.opt_str("reliable-for")?.unwrap_or_default();
                evidence_reliable_for = ReliableFor::from_name(&v).ok_or_else(|| {
                    format!(
                        "`evidence.reliable-for` must be \"none\", \"higher-risk\" or \"all\", not \"{v}\""
                    )
                })?;
            }
            f.done()?;
        }
        // The reliable level reads the test reports, so it needs them (D2).
        if evidence_reliable_for != ReliableFor::None && evidence_reports.is_empty() {
            return Err(
                "[evidence] reliable-for needs [evidence] reports: set reports, or set reliable-for = \"none\""
                    .to_string(),
            );
        }
        let mut conventions: [Vec<String>; DocType::COUNT] = Default::default();
        if let Some(v) = t.take("conventions") {
            let tbl = v.as_table().ok_or("`conventions` must be a table")?;
            for (name, list) in tbl {
                let ty = DocType::from_name(name)
                    .ok_or_else(|| unknown_type(&format!("`conventions.{name}`"), name))?;
                let ptrs = list
                    .as_array()
                    .and_then(|a| {
                        a.iter()
                            .map(|p| p.as_str().map(str::to_string))
                            .collect::<Option<Vec<_>>>()
                    })
                    .ok_or_else(|| format!("`conventions.{name}` must be an array of strings"))?;
                if ptrs.iter().any(|p| p.trim().is_empty()) {
                    return Err(format!("`conventions.{name}` has an empty pointer"));
                }
                conventions[ty as usize] = ptrs;
            }
        }
        let harness = match t.take("harness") {
            Some(v) => Some(Harness::parse(v)?),
            None => None,
        };
        let (layers, layers_declared) = match t.take("layers") {
            Some(v) => {
                let tbl = v.as_table().ok_or("`layers` must be a table")?;
                (layer::parse_table(tbl, text)?, true)
            }
            None => (Graph::implied(&types), false),
        };
        let areas = areas_list(&t.opt_strs("areas")?)?;
        let groups = match t.take("groups") {
            Some(v) => groups_table(v, &areas)?,
            None => Vec::new(),
        };
        let templates_dir = match t.take("templates") {
            Some(v) => {
                let tbl = v.as_table().ok_or("`templates` must be a table")?;
                let mut f = Fields::new(tbl, "templates.");
                let dir = f.opt_str("dir")?;
                f.done()?;
                match dir {
                    Some(d) => templates_dir_value(&d)?,
                    None => DEFAULT_TEMPLATES_DIR.to_string(),
                }
            }
            None => DEFAULT_TEMPLATES_DIR.to_string(),
        };
        let evals = match t.take("evals") {
            Some(v) => Some(Evals::parse(v, &templates_dir)?),
            None => None,
        };
        let system = match t.take("system") {
            Some(v) => Some(System::parse(v)?),
            None => None,
        };
        let language = match t.opt_str("language")? {
            None => DEFAULT_LANGUAGE.to_string(),
            Some(l) if is_language_tag(&l) => l,
            Some(l) => {
                return Err(format!(
                    "`language` must be a BCP 47 language tag, such as `en`, `en-GB` or `de`, not `{l}`"
                ));
            }
        };
        let change = match t.take("change") {
            None => ChangeTable::absent(&layers),
            Some(v) => {
                let tbl = v.as_table().ok_or("`change` must be a table")?;
                ChangeTable::parse(tbl, &layers)?
            }
        };
        // D14: the profile `strict` reads the approvals of the base only. The
        // profile of a root does not count here: this is the project profile.
        if profile == Profile::Strict && change.approval == Approval::Branch {
            return Err(
                "`change.approval = \"branch\"` is not valid with `profile = \"strict\"`: the profile `strict` reads the approvals of the base only; set `approval = \"base\"` or change the profile"
                    .into(),
            );
        }
        let owners = match t.take("owners") {
            Some(v) => crate::owners::Owners::parse(v)?,
            None => crate::owners::Owners::default(),
        };
        t.done()?;
        // The hook `protect-tests` reads the globs of the base, so the
        // harness keeps them.
        let harness = harness.map(|mut h| {
            h.tests = evidence_tests.clone();
            // The text of a skill is a function of the profile (design 0.8.0, D76).
            h.profile = profile;
            h
        });
        let mut cfg = Config {
            pin,
            force_lint: false,
            exclude,
            roots,
            budgets,
            area_budget,
            max_words,
            context_budget,
            repos,
            self_urls,
            install_source,
            sha256,
            profile,
            rules,
            evidence_tests,
            evidence_reports,
            evidence_scopes,
            evidence_tree_exclude,
            evidence_reliable_runs,
            evidence_reliable_for,
            types,
            growth,
            amendment_growth,
            conventions,
            harness,
            layers,
            layers_declared,
            areas,
            groups,
            templates_dir,
            evals,
            system,
            language,
            history_terms,
            change_policy: change.policy,
            change_gate: change.gate,
            high_risk_layers: change.high_risk_layers,
            high_risk_paths: change.high_risk_paths,
            large_change: change.large_change,
            watch_paths: change.watch_paths,
            shared_paths: change.shared_paths,
            free_task_fields: change.free_task_fields,
            max_fanout: change.max_fanout,
            max_task_files: change.max_task_files,
            higher_risk_acceptors: change.higher_risk_acceptors,
            max_record_bytes: change.max_record_bytes,
            change_acceptance_for: change.acceptance_for,
            change_invariants: change.invariants,
            change_base: change.base,
            change_approval: change.approval,
            change_approvers: change.approvers,
            change_approvers_line: approvers_line(text),
            owners,
        };
        // The hook `protect-approvals` reads the folders of the `intent`
        // layer, so the harness keeps them.
        let dirs = crate::lifecycle::intent_dirs(&cfg);
        if let Some(h) = cfg.harness.as_mut() {
            h.intent_dirs = dirs;
        }
        Ok(cfg)
    }

    /// `[change] acceptance-for` as the run time reads it: the value of the file,
    /// or the default of the profile when the key is absent (ADR 0032).
    pub fn acceptance_for(&self) -> AcceptanceFor {
        self.change_acceptance_for
            .unwrap_or_else(|| AcceptanceFor::of_profile(self.profile))
    }

    /// True if the primary subtag of `language` is `en`. The word lists of the
    /// prose lint and of SD904 are English.
    pub fn language_is_english(&self) -> bool {
        self.language
            .split('-')
            .next()
            .is_some_and(|p| p.eq_ignore_ascii_case("en"))
    }

    /// Returns the severity of a code for a file of a root. It returns `None`
    /// for a file outside every root, or if the code is off. The order is: the
    /// rules of the root, `[rules]`, the profile of the root, the profile of
    /// the project.
    pub fn severity(&self, code: Code, root: Option<usize>) -> Option<Severity> {
        let found = self.configured_severity(code, root);
        if found.is_none() && self.force_lint && code.is_prose_lint() && root.is_some() {
            return Some(Severity::Warning);
        }
        found
    }

    fn configured_severity(&self, code: Code, root: Option<usize>) -> Option<Severity> {
        // With no change policy, the codes of the groups `changes` and
        // `acceptance` have no meaning. No rule of the file can turn them on.
        if (is_change_code(code) || is_acceptance_code(code))
            && self.change_policy == ChangePolicy::None
        {
            return None;
        }
        // SD936 and SD937 read the section `Invariants`, which only the key
        // `[change] invariants` turns on. No rule of the file can turn them on
        // without it (design 0.8.0, D6).
        if matches!(code.code(), "SD936" | "SD937") && !self.change_invariants {
            return None;
        }
        let profile = match self.setting(code, root) {
            Setting::Rule(s) => return s,
            Setting::Default(profile) => profile,
        };
        // SD910 follows the gate, and the gate follows no profile.
        if code.code() == "SD910"
            && let Some(g) = self.change_gate
        {
            return g.severity();
        }
        profile.severity(code)
    }

    /// Tells a rule for a code from the default of the profile, for a file of
    /// a root. The rules of the root come before `[rules]`, and a rule for the
    /// code before a rule for its group. With no rule, the profile of the root
    /// comes before the one of the project.
    pub fn setting(&self, code: Code, root: Option<usize>) -> Setting {
        let root = root.map(|r| &self.roots[r]);
        root.and_then(|r| rule_for(&r.rules, code))
            .or_else(|| rule_for(&self.rules, code))
            .map_or_else(
                || Setting::Default(root.and_then(|r| r.profile).unwrap_or(self.profile)),
                Setting::Rule,
            )
    }

    /// True if the severity of a code for a file of a root is an error by the
    /// entry of the code itself: the table that gives the code its rule (the
    /// rules of the root, then `[rules]`) holds `<code> = "error"`. A profile
    /// and an entry for the group of the code do not count (ADR 0047, "The
    /// comparison").
    pub fn explicit_error(&self, code: Code, root: Option<usize>) -> bool {
        root.map(|r| &self.roots[r].rules)
            .into_iter()
            .chain([&self.rules])
            .find(|rules| rule_for(rules, code).is_some())
            .is_some_and(|rules| {
                rules
                    .iter()
                    .any(|r| r.0 == code.code() && r.1 == Some(Severity::Error))
            })
    }

    /// Returns true if a code is off in every root and outside the roots.
    pub fn is_off(&self, code: Code) -> bool {
        self.severity(code, None).is_none()
            && (0..self.roots.len()).all(|r| self.severity(code, Some(r)).is_none())
    }

    /// Returns true if the project uses a document type (`types`).
    pub fn allows(&self, ty: DocType) -> bool {
        self.types.is_empty() || self.types.contains(&ty)
    }

    /// Returns true if a path is a test file for `covers:` tags.
    pub fn is_test_file(&self, path: &str) -> bool {
        self.evidence_tests
            .iter()
            .any(|g| crate::glob::matches(g, path))
    }

    /// Returns the root of a repository path: the deepest root that contains
    /// the path.
    pub fn root_of(&self, path: &str) -> Option<usize> {
        let mut best: Option<(usize, usize)> = None;
        for (i, r) in self.roots.iter().enumerate() {
            let inside = r.path.is_empty()
                || path.starts_with(&r.path) && path.as_bytes().get(r.path.len()) == Some(&b'/');
            if inside && best.is_none_or(|(_, len)| r.path.len() > len) {
                best = Some((i, r.path.len()));
            }
        }
        best.map(|(i, _)| i)
    }

    /// Returns true if a path is in `[templates] dir`.
    pub fn in_templates_dir(&self, path: &str) -> bool {
        path.strip_prefix(&self.templates_dir)
            .is_some_and(|rest| rest.starts_with('/'))
    }

    /// Returns true if a path is in `[evals] dir`.
    pub fn in_evals_dir(&self, path: &str) -> bool {
        self.evals.as_ref().is_some_and(|e| {
            path.strip_prefix(&e.dir)
                .is_some_and(|rest| rest.starts_with('/'))
        })
    }

    /// True for a document that the harness configuration writes: `REVIEW.md`
    /// and a stage skill (step 4, D44).
    fn is_harness_doc(&self, path: &str) -> bool {
        self.harness.as_ref().is_some_and(|h| h.writes_doc(path))
    }

    /// True for a Markdown file that `init` or `upgrade` writes whole, whatever
    /// the keys are: the adapter skill, the workflow skills, the agent files and
    /// the team page, with the paths of 0.5 and 0.6. It is `harness::is_output_path`
    /// without `CLAUDE.md` and `REVIEW.md`, and with the 12 copies in
    /// `.agents/skills/`. A project does not keep a document at these paths. The
    /// copies count with no regard to the key `agents-skills`, so a root `.` reads
    /// none of them (change `agents-skills`, rule 18). `AGENTS.md`, `CLAUDE.md`
    /// and `REVIEW.md` can be documents, so `Corpus::build` decides on them
    /// (change `carry-fixes`, rules 10 and 11).
    fn is_written_whole(path: &str) -> bool {
        path.ends_with(".md")
            && path != "CLAUDE.md"
            && path != "REVIEW.md"
            && (path == crate::adapters::SKILL
                || crate::harness::is_copy_path(path)
                || crate::harness::is_output_path(path))
    }

    pub fn is_excluded(&self, root: usize, path: &str) -> bool {
        let rel = self.roots[root].rel(path);
        self.in_templates_dir(path)
            || self.in_evals_dir(path)
            || self.is_harness_doc(path)
            || Self::is_written_whole(path)
            || self.exclude.iter().any(|g| crate::glob::matches(g, path))
            || self.roots[root]
                .exclude
                .iter()
                .any(|g| crate::glob::matches(g, rel))
    }

    /// Returns the Markdown files that a pointer of `conventions` names by
    /// path and that are not documents. These files are outside every root, or
    /// an exclude glob removes them. spec-dna reads these files only to serve
    /// the conventions (`context`, `show --conventions`) and to check the
    /// pointers (SD106).
    pub fn convention_files(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .conventions
            .iter()
            .flatten()
            .map(|p| p.split('#').next().unwrap_or(p).trim_start_matches("./"))
            // A path that leaves the repository would break `git status`
            // (`root_paths`): such a pointer resolves to nothing (SD106).
            .filter(|p| crate::model::is_doc_path(p) && !p.starts_with('/') && !p.contains('\\'))
            .filter(|p| !p.split('/').any(|s| s == ".." || s == "." || s.is_empty()))
            .filter(|p| self.root_of(p).is_none_or(|r| self.is_excluded(r, p)))
            .map(str::to_string)
            .collect();
        v.sort();
        v.dedup();
        v
    }

    /// Returns the prefixes of legacy `PREFIX-{n}` aliases, for bare-token
    /// checks.
    pub fn token_prefixes(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .roots
            .iter()
            .flat_map(|r| {
                r.legacy_ids
                    .iter()
                    .filter_map(|l| l.token_prefix().map(str::to_string))
            })
            .collect();
        v.sort();
        v.dedup();
        v
    }
}

impl Root {
    fn parse(tbl: &Table, prefix: &str) -> Result<Root, String> {
        let mut f = Fields::new(tbl, prefix);
        let path = f.req_str("path")?;
        let path = path.trim_matches('/').to_string();
        let path = if path == "." { String::new() } else { path };
        if path.split('/').any(|s| s == ".." || s == ".") {
            return Err(format!(
                "`{prefix}path` must be a plain path inside the repository"
            ));
        }
        let ty = f.opt_str("type")?.unwrap_or_else(|| "mixed".into());
        let single_type = if ty == "mixed" {
            None
        } else {
            let t = DocType::from_name(&ty)
                .ok_or_else(|| unknown_type(&format!("`{prefix}type`"), &ty))?;
            if t.is_intent_type() {
                return Err(format!("`{prefix}type`: {}", t.intent_only_hint()));
            }
            Some(t)
        };
        let default_type = match f.opt_str("default-type")? {
            Some(d) => {
                if single_type.is_some() {
                    return Err(format!(
                        "`{prefix}default-type` is only for `type = \"mixed\"`"
                    ));
                }
                let t = DocType::from_name(&d)
                    .ok_or_else(|| unknown_type(&format!("`{prefix}default-type`"), &d))?;
                if t.is_intent_type() {
                    return Err(format!("`{prefix}default-type`: {}", t.intent_only_hint()));
                }
                Some(t)
            }
            None => single_type,
        };
        let status = f.opt_str("status")?;
        if let Some(s) = &status {
            let Some(dt) = default_type else {
                return Err(format!(
                    "`{prefix}status` needs `{prefix}default-type`: the status is for the documents of that type"
                ));
            };
            if !dt.statuses().contains(&s.as_str()) {
                return Err(format!(
                    "`{prefix}status`: `{s}` is not a status of type `{}`",
                    dt.name()
                ));
            }
        }
        let exclude = f.opt_strs("exclude")?;
        let mut legacy_ids = Vec::new();
        if let Some(v) = f.take("legacy-ids") {
            let arr = v
                .as_array()
                .ok_or_else(|| format!("`{prefix}legacy-ids` must be an array"))?;
            for item in arr {
                let (alias, file) = match item {
                    Value::String(s) => (s.clone(), format!("{s}*")),
                    Value::Table(t) => {
                        let mut lf = Fields::new(t, &format!("{prefix}legacy-ids."));
                        let alias = lf.req_str("alias")?;
                        let file = lf.opt_str("file")?.unwrap_or_else(|| format!("{alias}*"));
                        lf.done()?;
                        (alias, file)
                    }
                    _ => return Err(format!("`{prefix}legacy-ids` items are strings or tables")),
                };
                if alias.matches("{n}").count() != 1 || file.matches("{n}").count() != 1 {
                    return Err(format!(
                        "`{prefix}legacy-ids`: `{alias}` and its file pattern need exactly one `{{n}}`"
                    ));
                }
                legacy_ids.push(LegacyId {
                    file: Pattern::new(&file)?,
                    alias,
                });
            }
        }
        let legacy_keys = f
            .opt_strs("legacy-keys")?
            .iter()
            .map(|s| Pattern::new(s))
            .collect::<Result<Vec<_>, _>>()?;
        let types: Vec<DocType> = match single_type {
            Some(t) => vec![t],
            None => DocType::ALL.to_vec(),
        };
        let mut status_map = Vec::new();
        if let Some(v) = f.take("status-map") {
            let tbl = v
                .as_table()
                .ok_or_else(|| format!("`{prefix}status-map` must be a table"))?;
            for (from, to) in tbl {
                let to = to
                    .as_str()
                    .ok_or_else(|| format!("`{prefix}status-map.{from}` must be a string"))?;
                // Do not map a word that every type of the root already allows.
                if types.iter().all(|t| t.statuses().contains(&from.as_str())) {
                    return Err(format!(
                        "`{prefix}status-map.{from}`: `{from}` is already a status"
                    ));
                }
                if !types.iter().any(|t| t.statuses().contains(&to)) {
                    return Err(format!(
                        "`{prefix}status-map.{from}`: `{to}` is not a status of {}",
                        match single_type {
                            Some(t) => format!("type `{}`", t.name()),
                            None => "any type".into(),
                        }
                    ));
                }
                status_map.push((from.clone(), to.to_string()));
            }
        }
        let mut required_sections = default_required_sections();
        if let Some(v) = f.take("required-sections") {
            section_groups_per_type(
                v,
                &format!("{prefix}required-sections"),
                &types,
                &mut required_sections,
            )?;
        }
        let mut amendment_sections: [Vec<String>; DocType::COUNT] = Default::default();
        amendment_sections[DocType::Decision as usize] =
            DEFAULT_AMENDMENT_SECTIONS.map(str::to_string).to_vec();
        if let Some(v) = f.take("amendment-sections") {
            headings_per_type(
                v,
                &format!("{prefix}amendment-sections"),
                &types,
                &mut amendment_sections,
            )?;
        }
        let mut history_sections: [Vec<String>; DocType::COUNT] = Default::default();
        if let Some(v) = f.take("history-sections") {
            headings_per_type(
                v,
                &format!("{prefix}history-sections"),
                &types,
                &mut history_sections,
            )?;
        }
        let mut companion_sections: [Vec<String>; DocType::COUNT] = Default::default();
        if let Some(v) = f.take("companion-sections") {
            headings_per_type(
                v,
                &format!("{prefix}companion-sections"),
                &types,
                &mut companion_sections,
            )?;
        }
        let mut live_sections: [Vec<String>; DocType::COUNT] = Default::default();
        live_sections[DocType::Decision as usize] =
            DEFAULT_LIVE_SECTIONS.map(str::to_string).to_vec();
        if let Some(v) = f.take("live-sections") {
            headings_per_type(
                v,
                &format!("{prefix}live-sections"),
                &types,
                &mut live_sections,
            )?;
        }
        let enforce_budgets = match f.take("enforce-budgets") {
            None => true,
            Some(Value::Boolean(b)) => *b,
            Some(_) => return Err(format!("`{prefix}enforce-budgets` must be true or false")),
        };
        let profile = match f.opt_str("profile")? {
            None => None,
            Some(p) => Some(Profile::from_name(&p).ok_or_else(|| {
                format!("`{prefix}profile` must be \"lite\", \"standard\" or \"strict\", not `{p}`")
            })?),
        };
        let mut rules = match f.take("rules") {
            Some(v) => rules_table(v, &format!("{prefix}rules"))?,
            None => Vec::new(),
        };
        // `lint-severity` and `drift-severity` are the rules `lint` and
        // `drift` of 0.1 configurations. A rule in `rules` has priority.
        for (key, group) in [("lint-severity", "lint"), ("drift-severity", "drift")] {
            if let Some(v) = f.take(key) {
                let s = severity_value(v, &format!("{prefix}{key}"))?;
                if !rules.iter().any(|r| r.0 == group) {
                    rules.push((group.to_string(), s));
                }
            }
        }
        f.done()?;
        Ok(Root {
            path,
            single_type,
            default_type,
            status,
            exclude,
            legacy_ids,
            legacy_keys,
            status_map,
            required_sections,
            amendment_sections,
            enforce_budgets,
            profile,
            rules,
            history_sections,
            companion_sections,
            live_sections,
            namespace: None,
        })
    }

    /// Returns the path relative to this root.
    pub fn rel<'a>(&self, path: &'a str) -> &'a str {
        if self.path.is_empty() {
            path
        } else {
            &path[self.path.len() + 1..]
        }
    }
}

/// Checks the value of `[templates] dir`.
fn templates_dir_value(d: &str) -> Result<String, String> {
    dir_value("templates.dir", d, ".spec-dna/templates")
}

/// Checks the value of a key that names a folder (`[templates] dir`,
/// `[evals] dir`) and returns it in the form that the code compares: no `./`
/// at the start, no `/` at the end.
fn dir_value(key: &str, d: &str, example: &str) -> Result<String, String> {
    let bad = |why: &str| {
        Err(format!(
            "`{key}`: `{d}` {why}; write a folder inside the repository, such as `{example}`"
        ))
    };
    let mut dir = d.trim();
    while let Some(rest) = dir.strip_prefix("./") {
        dir = rest;
    }
    let dir = dir.trim_end_matches('/');
    if dir.is_empty() || dir == "." {
        return bad("is empty or is the repository root");
    }
    if dir.starts_with('/') || dir.contains('\\') || dir.contains(':') {
        return bad("is not a relative path with `/` separators");
    }
    if dir
        .split('/')
        .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return bad("has an empty, `.` or `..` segment");
    }
    Ok(dir.to_string())
}

/// Gives each root of type `research` a namespace: the shortest suffix of
/// its path (whole segments) that no other research root has. A research
/// root at the repository root has no namespace.
fn set_namespaces(roots: &mut [Root]) {
    let paths: Vec<Option<Vec<String>>> = roots
        .iter()
        .map(|r| {
            (r.single_type == Some(DocType::Research) && !r.path.is_empty())
                .then(|| r.path.split('/').map(str::to_string).collect())
        })
        .collect();
    let suffix = |segs: &[String], n: usize| segs[segs.len().saturating_sub(n)..].join("/");
    for (i, own) in paths.iter().enumerate() {
        let Some(own) = own else { continue };
        let n = (1..=own.len())
            .find(|&n| {
                paths.iter().enumerate().all(|(j, o)| {
                    j == i || o.as_ref().is_none_or(|o| suffix(o, n) != suffix(own, n))
                })
            })
            .unwrap_or(own.len());
        roots[i].namespace = Some(suffix(own, n));
    }
}

/// Checks `areas`: each area is one plain folder name, once.
fn areas_list(areas: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for a in areas {
        if a.is_empty() || a == "." || a == ".." || a.contains(['/', '\\']) || a.trim() != a {
            return Err(format!(
                "`areas`: `{a}` must be the name of one folder of `requirements/`"
            ));
        }
        if out.contains(a) {
            return Err(format!("`areas`: `{a}` is listed twice"));
        }
        out.push(a.clone());
    }
    if let Some((a, b)) = area_case_pair(out.iter().map(String::as_str)) {
        return Err(format!(
            "`areas`: `{a}` and `{b}` differ only in case; use one of them (a case-insensitive file system gives one folder for both)"
        ));
    }
    Ok(out)
}

/// True if 2 area names are the same name in lowercase ASCII. The compare
/// changes no other letter: `É` and `é` are 2 names.
pub fn same_area_name(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// The first pair of names that differ only in case, as `(earlier, later)`.
/// A name that is listed twice is no pair.
pub fn area_case_pair<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<(&'a str, &'a str)> {
    let mut seen: Vec<&'a str> = Vec::new();
    for n in names {
        if let Some(&first) = seen.iter().find(|&&o| o != n && same_area_name(o, n)) {
            return Some((first, n));
        }
        seen.push(n);
    }
    None
}

/// Reads `[groups]`: each key is a group, and its value is a list of areas
/// that `areas` has.
fn groups_table(v: &Value, areas: &[String]) -> Result<Vec<(String, Vec<String>)>, String> {
    let tbl = v.as_table().ok_or("`groups` must be a table")?;
    let mut out = Vec::new();
    for (name, list) in tbl {
        let key = format!("groups.{name}");
        let items = list
            .as_array()
            .and_then(|a| {
                a.iter()
                    .map(|p| p.as_str().map(str::to_string))
                    .collect::<Option<Vec<_>>>()
            })
            .ok_or_else(|| format!("`{key}` must be an array of strings"))?;
        for a in &items {
            if !areas.contains(a) {
                return Err(format!(
                    "`{key}`: `{a}` is not in `areas`; a group names only areas of `areas`"
                ));
            }
        }
        let mut uniq: Vec<String> = Vec::new();
        for a in items {
            if !uniq.contains(&a) {
                uniq.push(a);
            }
        }
        out.push((name.clone(), uniq));
    }
    Ok(out)
}

/// Reads `required-sections` into `out`. For each type, the value is a list
/// of headings (one required section, with alternative headings) or a list of
/// such lists (several required sections). A value replaces the default of
/// its type.
fn section_groups_per_type(
    v: &Value,
    key: &str,
    types: &[DocType],
    out: &mut [Vec<Vec<String>>; DocType::COUNT],
) -> Result<(), String> {
    let tbl = v
        .as_table()
        .ok_or_else(|| format!("`{key}` must be a table"))?;
    for (name, list) in tbl {
        let key = format!("{key}.{name}");
        let ty = match DocType::from_name(name) {
            Some(t) if types.contains(&t) => t,
            Some(_) => return Err(format!("`{key}`: `{name}` is not a type of this root")),
            None => return Err(unknown_type(&format!("`{key}`"), name)),
        };
        let items = list
            .as_array()
            .ok_or_else(|| format!("`{key}` must be an array of strings or of arrays"))?;
        let strs = |a: &Vec<Value>| -> Option<Vec<String>> {
            a.iter().map(|h| h.as_str().map(str::to_string)).collect()
        };
        let groups: Vec<Vec<String>> = if items.iter().all(|i| i.is_str()) {
            if items.is_empty() {
                Vec::new()
            } else {
                vec![strs(items).unwrap_or_default()]
            }
        } else {
            items
                .iter()
                .map(|i| i.as_array().and_then(strs).filter(|g| !g.is_empty()))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| {
                    format!("`{key}` must be an array of strings or an array of non-empty arrays of strings")
                })?
        };
        if groups.iter().flatten().any(|h| h.trim().is_empty()) {
            return Err(format!("`{key}` has an empty heading"));
        }
        out[ty as usize] = groups;
    }
    Ok(())
}

/// Reads a table of heading lists per type, such as `amendment-sections`,
/// into `out`. A list replaces the default of its type.
fn headings_per_type(
    v: &Value,
    key: &str,
    types: &[DocType],
    out: &mut [Vec<String>; DocType::COUNT],
) -> Result<(), String> {
    let tbl = v
        .as_table()
        .ok_or_else(|| format!("`{key}` must be a table"))?;
    for (name, list) in tbl {
        let key = format!("{key}.{name}");
        let ty = match DocType::from_name(name) {
            Some(t) if types.contains(&t) => t,
            Some(_) => return Err(format!("`{key}`: `{name}` is not a type of this root")),
            None => return Err(unknown_type(&format!("`{key}`"), name)),
        };
        let headings = list
            .as_array()
            .and_then(|a| {
                a.iter()
                    .map(|h| h.as_str().map(str::to_string))
                    .collect::<Option<Vec<_>>>()
            })
            .ok_or_else(|| format!("`{key}` must be an array of strings"))?;
        if headings.iter().any(|h| h.trim().is_empty()) {
            return Err(format!("`{key}` has an empty heading"));
        }
        out[ty as usize] = headings;
    }
    Ok(())
}

/// Reads keys from a table and rejects unknown ones.
pub(crate) struct Fields<'a> {
    table: &'a Table,
    used: Vec<&'a str>,
    prefix: String,
}

impl<'a> Fields<'a> {
    pub(crate) fn new(table: &'a Table, prefix: &str) -> Self {
        Fields {
            table,
            used: Vec::new(),
            prefix: prefix.to_string(),
        }
    }

    pub(crate) fn take(&mut self, key: &'a str) -> Option<&'a Value> {
        self.used.push(key);
        self.table.get(key)
    }

    pub(crate) fn opt_str(&mut self, key: &'a str) -> Result<Option<String>, String> {
        match self.take(key) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(format!("`{}{key}` must be a string", self.prefix)),
        }
    }

    pub(crate) fn req_str(&mut self, key: &'a str) -> Result<String, String> {
        self.opt_str(key)?
            .ok_or_else(|| format!("`{}{key}` is required", self.prefix))
    }

    pub(crate) fn opt_strs(&mut self, key: &'a str) -> Result<Vec<String>, String> {
        match self.take(key) {
            None => Ok(Vec::new()),
            Some(Value::Array(a)) => a
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .ok_or_else(|| format!("`{}{key}` must hold strings", self.prefix))
                })
                .collect(),
            Some(_) => Err(format!(
                "`{}{key}` must be an array of strings",
                self.prefix
            )),
        }
    }

    pub(crate) fn opt_u32(&mut self, key: &'a str) -> Result<Option<u32>, String> {
        match self.take(key) {
            None => Ok(None),
            Some(Value::Integer(n)) if *n >= 0 && *n <= u32::MAX as i64 => Ok(Some(*n as u32)),
            Some(_) => Err(format!(
                "`{}{key}` must be a non-negative integer",
                self.prefix
            )),
        }
    }

    pub(crate) fn done(self) -> Result<(), String> {
        for k in self.table.keys() {
            if !self.used.contains(&k.as_str()) {
                return Err(format!("unknown key `{}{k}`", self.prefix));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convention_files_are_the_paths_outside_the_documents() {
        let c = Config::parse(
            "spec-dna = \"0.1.0\"\n[conventions]\ninterface = [\"docs/README.md#a\", \"./CONTRIBUTING.md\", \"docs/x.md#b\", \"token\", \"../up.md\", \"/abs.md\", \"a\\\\b.md\", \"notes.txt\"]\ndecision = [\"CONTRIBUTING.md#c\"]\n[[roots]]\npath = \"docs\"\nexclude = [\"README.md\"]\n",
        )
        .unwrap();
        // docs/x.md is a document. An id, a non-Markdown file and a path that
        // leaves the repository are not convention files.
        assert_eq!(
            c.convention_files(),
            vec!["CONTRIBUTING.md".to_string(), "docs/README.md".to_string()]
        );
    }

    /// The paths that `is_written_whole` accepts, built with `format!` from the
    /// skill names and the agent names. It is the reference for the guard on
    /// the prefix: the guard must not change an answer.
    fn written_whole_reference() -> std::collections::BTreeSet<String> {
        let mut set: std::collections::BTreeSet<String> = [
            ".claude/skills/spec-dna/SKILL.md",
            ".agents/skills/spec-dna/SKILL.md",
            ".claude/agents/model-team.md",
            ".claude/agents/checker.md",
            ".claude/agents/spec-writer.md",
            ".claude/skills/spec-dna-intent/SKILL.md",
            ".claude/skills/spec-dna-spec/SKILL.md",
            ".claude/skills/spec-dna-plan/SKILL.md",
        ]
        .iter()
        .map(|p| p.to_string())
        .collect();
        for s in Skill::ALL {
            set.insert(format!(".claude/skills/spec-dna-{}/SKILL.md", s.key()));
            set.insert(format!(".agents/skills/spec-dna-{}/SKILL.md", s.key()));
        }
        for a in [
            "fallback-advisor",
            "verifier",
            "acceptor",
            "Explore",
            "implementer",
            "code-simplifier",
        ] {
            set.insert(format!(".claude/agents/{a}.md"));
        }
        set
    }

    #[test]
    fn guard_is_written_whole_gives_the_answer_of_the_reference_for_each_path() {
        let reference = written_whole_reference();
        // Each path of the reference, and its near misses.
        let mut paths: Vec<String> = reference.iter().cloned().collect();
        for p in &reference {
            paths.push(p.replace(".md", ".txt"));
            paths.push(format!("docs/{p}"));
        }
        for p in [
            "CLAUDE.md",
            "REVIEW.md",
            "AGENTS.md",
            "README.md",
            "docs/a.md",
            ".claude/settings.json",
            ".claude/notes.md",
            ".claude/agents/other.md",
            ".claude/agents/checker.md.md",
            ".claude/skills/mine/SKILL.md",
            ".claude/skills/spec-dna-review/notes.md",
            ".claude/skills/spec-dna-review/x/SKILL.md",
            ".claude/skills/spec-dna-unknown/SKILL.md",
            ".agents/skills/mine/SKILL.md",
            ".agents/skills/spec-dna-review/notes.md",
            ".agents/skills/spec-dna-unknown/SKILL.md",
            ".agents/skills/SKILL.md",
            ".agents/notes.md",
            ".agent/skills/spec-dna/SKILL.md",
            "",
            ".md",
            ".claude/",
        ] {
            paths.push(p.to_string());
        }
        assert!(paths.len() >= 40, "{}", paths.len());
        for p in &paths {
            assert_eq!(
                Config::is_written_whole(p),
                reference.contains(p) && p.ends_with(".md"),
                "{p}"
            );
        }
    }

    const FULL: &str = r#"
spec-dna = "0.1.0"
exclude = ["**/vendor/**"]

[[roots]]
path = "docs"
type = "mixed"
default-type = "requirements"
status = "draft"
legacy-keys = ["R-{n}"]

[[roots]]
path = "docs/adr"
type = "decision"
legacy-ids = ["ADR-{n}", { alias = "KEP-{n}", file = "{n}-*" }]

[budgets.requirements]
soft = 100
hard = 200

[lint]
max-words = 25

[context]
budget = 9000
"#;

    #[test]
    fn parses_a_full_config() {
        let c = Config::parse(FULL).unwrap();
        assert_eq!(c.pin, "0.1.0");
        assert_eq!(c.roots.len(), 2);
        assert_eq!(c.roots[0].default_type, Some(DocType::Requirements));
        assert_eq!(c.roots[1].single_type, Some(DocType::Decision));
        assert_eq!(c.budgets[DocType::Requirements as usize], (100, 200));
        assert_eq!(c.max_words, 25);
        assert_eq!(c.context_budget, 9000);
        assert_eq!(c.root_of("docs/adr/ADR-1-x.md"), Some(1));
        assert_eq!(c.root_of("docs/a.md"), Some(0));
        assert_eq!(c.root_of("other/a.md"), None);
        assert!(c.is_excluded(0, "docs/vendor/x.md"));
        assert_eq!(
            c.token_prefixes(),
            vec!["ADR".to_string(), "KEP".to_string()]
        );
    }

    #[test]
    fn legacy_patterns() {
        let c = Config::parse(FULL).unwrap();
        let l = &c.roots[1].legacy_ids;
        assert_eq!(l[0].alias_for("ADR-012-cache").as_deref(), Some("ADR-12"));
        assert_eq!(l[0].alias_for("cache"), None);
        assert_eq!(
            l[1].alias_for("1205-bound-tokens").as_deref(),
            Some("KEP-1205")
        );
        assert!(c.roots[0].legacy_keys[0].is_match("R-12"));
        assert!(!c.roots[0].legacy_keys[0].is_match("R-x"));
    }

    #[test]
    fn rejects_unknown_keys_and_bad_values() {
        assert!(
            Config::parse(
                "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"d\"\ntyp = \"requirements\"\n"
            )
            .unwrap_err()
            .contains("roots[0].typ")
        );
        assert!(
            Config::parse("spec-dna = \"0.1.0\"\n")
                .unwrap_err()
                .contains("roots")
        );
        assert!(
            Config::parse("[[roots]]\npath = \"d\"\n")
                .unwrap_err()
                .contains("spec-dna")
        );
        assert!(Config::parse("spec-dna = \"0.1.0\"\n[[roots]]\npath = \"d\"\ntype = \"requirements\"\nstatus = \"accepted\"\n").is_err());
    }

    #[test]
    fn status_map_required_sections_and_self_urls() {
        let c = Config::parse(
            r#"
spec-dna = "0.1.0"
self-urls = ["https://example.org/acme/specs/blob/*/"]
[[roots]]
path = "docs"
status-map = { released = "active", wip = "draft" }
required-sections = { decision = ["Lösung"], requirements = ["Requirements", "Anforderungen"] }
enforce-budgets = false
[[roots]]
path = "adr"
type = "decision"
"#,
        )
        .unwrap();
        assert_eq!(c.self_urls, ["https://example.org/acme/specs/blob/*/"]);
        let r = &c.roots[0];
        assert_eq!(
            r.status_map,
            [
                ("released".to_string(), "active".to_string()),
                ("wip".to_string(), "draft".to_string())
            ]
        );
        assert_eq!(
            r.required_sections[DocType::Decision as usize],
            [["Lösung"]]
        );
        assert_eq!(
            r.required_sections[DocType::Requirements as usize],
            [["Requirements", "Anforderungen"]]
        );
        assert!(r.required_sections[DocType::Procedure as usize].is_empty());
        assert!(!r.enforce_budgets);
        assert_eq!(
            c.roots[1].required_sections[DocType::Decision as usize],
            [DEFAULT_DECISION_SECTIONS]
        );
        assert!(c.roots[1].enforce_budgets);
        assert!(c.roots[1].status_map.is_empty());

        let err = |extra: &str| {
            Config::parse(&format!(
                "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"d\"\ntype = \"requirements\"\n{extra}\n"
            ))
            .unwrap_err()
        };
        // `active` is already a spec status. `accepted` is not a spec status.
        assert!(err("status-map = { active = \"draft\" }").contains("already a status"));
        assert!(
            err("status-map = { frozen = \"accepted\" }")
                .contains("not a status of type `requirements`")
        );
        assert!(err("status-map = { frozen = 1 }").contains("must be a string"));
        assert!(err("required-sections = { requirements = [\" \"] }").contains("empty heading"));
        assert!(
            err("required-sections = { decision = [\"Outcome\"] }")
                .contains("not a type of this root")
        );
        assert!(err("required-sections = { requirements = \"Requirements\" }").contains("array"));
        assert!(err("enforce-budgets = \"no\"").contains("true or false"));
        // An empty list removes the required section.
        let c = Config::parse(
            "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"d\"\nrequired-sections = { decision = [] }\n",
        )
        .unwrap();
        assert!(c.roots[0].required_sections[DocType::Decision as usize].is_empty());
        // In a mixed root, you can map a word that some type does not allow.
        assert!(
            Config::parse(
                "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"d\"\nstatus-map = { accepted = \"active\" }\n"
            )
            .is_ok()
        );
        assert!(
            err("amendment-sections = { decision = [\"Nachtrag\"] }")
                .contains("not a type of this root")
        );
        assert!(err("amendment-sections = { requirements = [\"\"] }").contains("empty heading"));
        assert!(err("lint-severity = \"warn\"").contains("\"off\", \"warning\" or \"error\""));
        assert!(err("lint-severity = false").contains("lint-severity"));
        assert!(err("drift-severity = \"fatal\"").contains("`roots[0].drift-severity` must be"));
        assert!(err("profile = \"loose\"").contains("`roots[0].profile` must be"));
        assert!(err("rules = { drfit = \"off\" }").contains("not a rule group"));
        assert!(err("rules = { SD999 = \"off\" }").contains("not a rule group"));
        assert!(err("rules = { drift = \"loud\" }").contains("`roots[0].rules.drift` must be"));
        let c = Config::parse(
            "spec-dna = \"0.1.0\"\ninstall-source = \"file:///srv/git/spec-dna\"\n[[roots]]\npath = \"d\"\ndrift-severity = \"error\"\n",
        )
        .unwrap();
        assert_eq!(c.install_source, "file:///srv/git/spec-dna");
        assert_eq!(
            c.severity(Code::CitedPathRemoved, Some(0)),
            Some(Severity::Error)
        );
        let c = Config::parse("spec-dna = \"0.1.0\"\n[[roots]]\npath = \"d\"\n").unwrap();
        assert_eq!(c.install_source, DEFAULT_INSTALL_SOURCE);
        assert_eq!(
            c.severity(Code::CitedPathRemoved, Some(0)),
            Some(Severity::Warning)
        );
        assert!(
            Config::parse(
                "spec-dna = \"0.1.0\"\ninstall-source = \"a b\"\n[[roots]]\npath = \"d\"\n"
            )
            .unwrap_err()
            .contains("install-source")
        );
        for bad in [
            "ftp://example.org/x/",
            "https://example.org/x",
            "https://example.org/x*/",
            "https://example.org/*x/",
            "https://*/x/",
        ] {
            let e = Config::parse(&format!(
                "spec-dna = \"0.1.0\"\nself-urls = [\"{bad}\"]\n[[roots]]\npath = \"d\"\n"
            ))
            .unwrap_err();
            assert!(e.contains("self-urls"), "{bad}: {e}");
        }
    }

    #[test]
    fn amendment_sections_and_lint_severity() {
        let c = Config::parse(
            r#"
spec-dna = "0.1.0"
[[roots]]
path = "adr"
type = "decision"
amendment-sections = { decision = ["Nachtrag", "Amendments"] }
lint-severity = "off"
[[roots]]
path = "docs"
lint-severity = "error"
[[roots]]
path = "notes"
"#,
        )
        .unwrap();
        let d = DocType::Decision as usize;
        assert_eq!(c.roots[0].amendment_sections[d], ["Nachtrag", "Amendments"]);
        assert_eq!(c.severity(Code::SentenceLength, Some(0)), None);
        assert_eq!(c.roots[1].amendment_sections[d], DEFAULT_AMENDMENT_SECTIONS);
        assert!(c.roots[1].amendment_sections[DocType::Requirements as usize].is_empty());
        assert_eq!(
            c.severity(Code::SentenceLength, Some(1)),
            Some(Severity::Error)
        );
        // Without a rule, the profile decides: `standard` has no lint.
        assert_eq!(c.severity(Code::SentenceLength, Some(2)), None);
    }

    #[test]
    fn profiles_and_rules_set_severities() {
        use Severity::{Error as E, Warning as W};
        let c = Config::parse(
            r#"
spec-dna = "0.1.0"
profile = "lite"
[rules]
SD606 = "error"
[[roots]]
path = "docs"
[[roots]]
path = "strict"
profile = "strict"
rules = { lint = "off", evidence = "warning" }
[[roots]]
path = "legacy"
lint-severity = "warning"
rules = { lint = "error" }
"#,
        )
        .unwrap();
        assert_eq!(c.profile, Profile::Lite);
        let sev = |code, root| c.severity(code, root);
        // Lite: references, ids and budgets are warnings. Drift and evidence
        // are off. A code rule of `[rules]` has priority over every profile.
        assert_eq!(sev(Code::UnresolvedReference, Some(0)), Some(W));
        assert_eq!(sev(Code::DuplicateId, Some(0)), Some(W));
        assert_eq!(sev(Code::BudgetHard, Some(0)), Some(W));
        assert_eq!(sev(Code::CitedSymbolRemoved, Some(0)), None);
        assert_eq!(sev(Code::CitedPathRemoved, Some(0)), Some(E));
        assert_eq!(sev(Code::RequirementUnverified, Some(0)), None);
        assert_eq!(sev(Code::SentenceLength, Some(0)), None);
        // Codes outside the table keep their own severity.
        assert_eq!(sev(Code::DecisionFrozen, Some(0)), Some(E));
        assert_eq!(sev(Code::TokenUnresolved, Some(0)), Some(W));
        // A strict root: errors for drift, budgets and evidence, warnings for
        // the lint. Its own rules win over its profile.
        assert_eq!(sev(Code::CitedSymbolRemoved, Some(1)), Some(E));
        assert_eq!(sev(Code::BudgetHardKept, Some(1)), Some(E));
        assert_eq!(sev(Code::BudgetSoft, Some(1)), Some(E));
        assert_eq!(sev(Code::SentenceLength, Some(1)), None);
        assert_eq!(sev(Code::RequirementUnverified, Some(1)), Some(W));
        assert_eq!(sev(Code::EvidenceMissing, Some(1)), Some(W));
        // `rules` has priority over the old `lint-severity` key of the same root.
        assert_eq!(sev(Code::SentenceLength, Some(2)), Some(E));
        // Outside the roots, the project profile and rules apply.
        assert_eq!(sev(Code::AdapterModified, None), Some(E));
        // The default profile is `standard`.
        let c = Config::parse("spec-dna = \"0.1.0\"\n[[roots]]\npath = \"d\"\n").unwrap();
        assert_eq!(c.profile, Profile::Standard);
        assert_eq!(c.severity(Code::BudgetHard, Some(0)), Some(E));
        assert_eq!(c.severity(Code::BudgetHardKept, Some(0)), Some(W));
        assert_eq!(c.severity(Code::CitedPathRemoved, Some(0)), Some(W));
        assert_eq!(c.severity(Code::RequirementUnverified, Some(0)), Some(W));
        assert_eq!(c.severity(Code::RequirementKeyword, Some(0)), None);
        assert!(c.is_off(Code::PassiveVoice));
        assert!(!c.is_off(Code::CitedPathRemoved));
        assert!(
            Config::parse("spec-dna = \"0.1.0\"\nprofile = \"max\"\n[[roots]]\npath = \"d\"\n")
                .unwrap_err()
                .contains("`profile` must be")
        );
    }

    #[test]
    fn the_keys_of_the_test_reports_have_defaults_and_checks() {
        let text = |ev: &str| {
            format!("spec-dna = \"0.1.0\"\n[evidence]\n{ev}\n[[roots]]\npath = \"docs\"\n")
        };
        let c = Config::parse(&text("")).unwrap();
        assert!(c.evidence_reports.is_empty());
        assert_eq!(c.evidence_tree_exclude, ["**/*.md", "**/*.markdown"]);
        let c = Config::parse(&text("reports = [\"out/*.xml\"]\ntree-exclude = []")).unwrap();
        assert_eq!(c.evidence_reports, ["out/*.xml"]);
        assert!(c.evidence_tree_exclude.is_empty());
        let e = Config::parse(&text("reports = \"out.xml\"")).unwrap_err();
        assert!(e.contains("evidence.reports"), "{e}");
        // The group `reports` is a rule group: it sets SD613 to SD617, SD621 to SD624, SD626 and SD944, and the
        // group `evidence` does not.
        let on = |rule: &str, p: &str| {
            Config::parse(&format!(
                "spec-dna = \"0.1.0\"\nprofile = \"{p}\"\n[rules]\n{rule}\n[[roots]]\npath = \"docs\"\n"
            ))
            .unwrap()
            .severity(Code::ReportMissing, None)
        };
        assert_eq!(on("evidence = \"error\"", "lite"), None);
        assert_eq!(on("reports = \"error\"", "lite"), Some(Severity::Error));
        assert_eq!(on("reports = \"off\"", "strict"), None);
        assert_eq!(on("", "standard"), Some(Severity::Error));
    }

    #[test]
    fn required_sections_groups_and_evidence_globs() {
        let c = Config::parse(
            r#"
spec-dna = "0.1.0"
[evidence]
tests = ["spec/**"]
[[roots]]
path = "ops"
required-sections = { incident = [["Summary", "Zusammenfassung"], ["Root cause"]], procedure = [] }
"#,
        )
        .unwrap();
        let r = &c.roots[0];
        assert_eq!(
            r.required_sections[DocType::Incident as usize],
            [vec!["Summary", "Zusammenfassung"], vec!["Root cause"]]
        );
        assert!(r.required_sections[DocType::Procedure as usize].is_empty());
        assert_eq!(r.required_sections[DocType::Rule as usize], [["Rules"]]);
        assert_eq!(c.evidence_tests, ["spec/**"]);
        assert!(c.is_test_file("spec/a_spec.rb"));
        assert!(!c.is_test_file("tests/a.rs"));
        let c = Config::parse("spec-dna = \"0.1.0\"\n[[roots]]\npath = \"d\"\n").unwrap();
        assert!(c.is_test_file("tests/cli.rs"));
        assert!(c.is_test_file("src/loans_test.go"));
        assert!(c.is_test_file("web/app.test.ts"));
        assert!(c.is_test_file("lib/test_loans.py"));
        assert!(!c.is_test_file("src/loans.py"));
        let e = Config::parse(
            "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"d\"\nrequired-sections = { requirements = [[]] }\n",
        )
        .unwrap_err();
        assert!(e.contains("non-empty arrays"), "{e}");
    }

    const SUM: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const KEEP_2: &str = "docs/quickstart.md#keep-2-versions";

    fn with_table(pin: &str, table: &str) -> Result<Config, String> {
        Config::parse(&format!(
            "spec-dna = \"{pin}\"\n[spec-dna-sha256]\n{table}\n[[roots]]\npath = \"d\"\n"
        ))
    }

    #[test]
    fn the_sha256_table_is_validated_for_the_pin_of_the_binary() {
        assert!(
            Config::parse(&format!(
                "spec-dna = \"{VERSION}\"\n[[roots]]\npath = \"d\"\n"
            ))
            .unwrap()
            .sha256
            .is_none()
        );
        let good = format!(
            "\"spec-dna-{VERSION}-x86_64-unknown-linux-gnu\" = \"{SUM}\"\n\"spec-dna-{VERSION}-x86_64-pc-windows-gnu.exe\" = \"{SUM}\""
        );
        let c = with_table(VERSION, &good).unwrap();
        assert_eq!(c.sha256.unwrap().len(), 2);
        let e = with_table(
            VERSION,
            &format!("\"spec-dna-0.0.1-x86_64-unknown-linux-gnu\" = \"{SUM}\""),
        )
        .unwrap_err();
        assert_eq!(
            e,
            format!(
                "`spec-dna-sha256`: `spec-dna-0.0.1-x86_64-unknown-linux-gnu` is not a release asset of spec-dna {VERSION}; copy the table from spec-dna-pin.toml of release v{VERSION}"
            )
        );
        // The Windows assets have the extension `.exe`. The others do not.
        assert!(
            with_table(
                VERSION,
                &format!("\"spec-dna-{VERSION}-x86_64-pc-windows-gnu\" = \"{SUM}\"")
            )
            .unwrap_err()
            .contains("is not a release asset")
        );
        for bad in [
            SUM.to_uppercase(),
            SUM[1..].to_string(),
            format!("{SUM}0"),
            "z".repeat(64),
        ] {
            let e = with_table(
                VERSION,
                &format!("\"spec-dna-{VERSION}-x86_64-unknown-linux-gnu\" = \"{bad}\""),
            )
            .unwrap_err();
            assert_eq!(
                e,
                format!(
                    "`spec-dna-sha256`: the sum of `spec-dna-{VERSION}-x86_64-unknown-linux-gnu` must be 64 lowercase hexadecimal characters"
                )
            );
        }
        assert!(
            with_table(
                VERSION,
                &format!("\"spec-dna-{VERSION}-x86_64-unknown-linux-gnu\" = 1")
            )
            .unwrap_err()
            .contains("64 lowercase hexadecimal")
        );
        let e = Config::parse(&format!(
            "spec-dna = \"{VERSION}\"\nspec-dna-sha256 = \"x\"\n[[roots]]\npath = \"d\"\n"
        ))
        .unwrap_err();
        assert_eq!(
            e,
            "`spec-dna-sha256` must be a table of release assets and their SHA-256 sums"
        );
    }

    #[test]
    fn the_sha256_table_of_another_pin_is_not_validated() {
        // A wrong key and a wrong sum do not matter for another version.
        let c = with_table("0.0.1", "\"nonsense\" = 1").unwrap();
        assert_eq!(c.sha256, Some(Vec::new()));
        if let Some(own) = release::own_asset("0.0.1") {
            let c = with_table("0.0.1", &format!("\"{own}\" = \"{SUM}\"\n\"other\" = 1")).unwrap();
            assert_eq!(c.sha256, Some(vec![(own, SUM.to_string())]));
        }
    }

    #[test]
    fn read_pin_reads_a_quoted_key_as_toml_does() {
        for text in [
            "spec-dna = \"1.2.3\"\n",
            "\"spec-dna\" = \"1.2.3\"\n[[roots]]\npath = \"docs\"\n",
            "'spec-dna' = '1.2.3'\n",
            "\u{feff}spec-dna = \"1.2.3\"\n",
        ] {
            assert_eq!(read_pin(text).as_deref(), Some("1.2.3"), "{text}");
        }
        // A key that is only a table or a part of a name is no pin.
        assert_eq!(read_pin("[[roots]]\nspec-dna = \"1.2.3\"\n"), None);
        assert_eq!(read_pin("spec-dna-sha256 = \"x\"\n"), None);
        // A text that is no TOML gives the line scan.
        assert_eq!(
            read_pin("spec-dna = \"1.2.3\"\n[broken\n").as_deref(),
            Some("1.2.3")
        );
    }

    #[test]
    fn the_pin_is_found_by_a_line_scan() {
        assert_eq!(
            scan_pin("spec-dna = \"1.2.3\"\nfoo = ").as_deref(),
            Some("1.2.3")
        );
        assert_eq!(
            scan_pin("# c\n\nspec-dna=\"1.2.3\" # x\n[[roots]]").as_deref(),
            Some("1.2.3")
        );
        assert_eq!(scan_pin("spec-dna-sha256 = \"x\"\n"), None);
        assert_eq!(scan_pin("[[roots]]\nspec-dna = \"1.2.3\"\n"), None);
        assert_eq!(scan_pin("spec-dna = 5\n"), None);
    }

    #[test]
    fn a_pin_upgrade_may_add_skill_names_to_a_list_of_one_line() {
        let head = "spec-dna = \"0.7.0\"\n\n[harness]\nlevel = \"lean\"\n";
        let old = format!(
            "{head}skills = [\"review\", \"finish\"]  # mine\n\n[[roots]]\npath = \"docs\"\n"
        );
        let new = |skills: &str| {
            format!(
                "spec-dna = \"0.8.0\"\n\n[harness]\nlevel = \"lean\"\nskills = {skills}\n\n[[roots]]\npath = \"docs\"\n"
            )
        };
        // Names that the release added, and the comment stays.
        assert!(pin_upgrade_only_change(
            &old,
            &new("[\"review\", \"finish\", \"debug\"]  # mine")
        ));
        assert!(pin_upgrade_only_change(
            &old,
            &new("[\"review\", \"debug\", \"finish\"]  # mine")
        ));
        // The skill `accept` of 0.8.0 part A merged into `review` (design 0.8.0,
        // D71): it is no skill, so a list with it is a change of the file.
        assert!(!pin_upgrade_only_change(
            &old,
            &new("[\"review\", \"finish\", \"accept\"]  # mine")
        ));
        // A name that is no skill, a name that goes away, and a list of many
        // lines count as a change of the file.
        assert!(!pin_upgrade_only_change(
            &old,
            &new("[\"review\", \"finish\", \"nope\"]  # mine")
        ));
        assert!(!pin_upgrade_only_change(
            &old,
            &new("[\"review\", \"debug\"]  # mine")
        ));
        assert!(!pin_upgrade_only_change(
            &old,
            &new("[\"review\",\n  \"finish\", \"debug\"]  # mine")
        ));
        // Another edit with the new names is a change too.
        assert!(!pin_upgrade_only_change(
            &old,
            &new("[\"review\", \"finish\", \"debug\"]  # mine").replace("lean", "full")
        ));
        // The same list under another table is no skill list.
        let other = "spec-dna = \"0.7.0\"\n\n[x]\nskills = [\"review\"]\n";
        let other_new = "spec-dna = \"0.8.0\"\n\n[x]\nskills = [\"review\", \"debug\"]\n";
        assert!(!pin_upgrade_only_change(other, other_new));
    }

    #[test]
    fn a_pin_upgrade_may_add_the_2_lines_of_the_states_and_the_card_agents() {
        let old = "spec-dna = \"0.8.1\"\n\n[harness]\nlevel = \"lean\"\nsubagent-card = true\n\n[harness.roles]\nhelper = { claude-code = \"haiku\" }\n";
        let up = |lines: &str| {
            format!(
                "spec-dna = \"0.8.2\"\n\n[harness]\nlevel = \"lean\"\nsubagent-card = true\n{lines}\n[harness.roles]\nhelper = {{ claude-code = \"haiku\" }}\n"
            )
        };
        // Each of the 2 lines, and both in any order, with a pin that moves.
        for lines in [
            "return-states = []\n",
            "card-agents = [\"spec-dna\"]\n",
            "return-states = []\ncard-agents = [\"spec-dna\"]\n",
            "card-agents = [\"spec-dna\"]\nreturn-states = []\n",
        ] {
            assert!(pin_upgrade_only_change(old, &up(lines)), "{lines}");
        }
        // The names of new skills join them.
        let skills_old = old.replace(
            "level = \"lean\"\n",
            "level = \"lean\"\nskills = [\"tdd\"]\n",
        );
        let skills_new = up("return-states = []\n").replace(
            "level = \"lean\"\n",
            "level = \"lean\"\nskills = [\"tdd\", \"execute\"]\n",
        );
        assert!(pin_upgrade_only_change(&skills_old, &skills_new));
        // Another value, another key, the same pin, a line in another table, and a
        // line that the old text has: the file counts.
        for lines in [
            "return-states = [\"A\", \"B\", \"C\", \"D\"]\n",
            "card-agents = [\"*\"]\n",
            "card-agents = [\"spec-dna\", \"builder\"]\n",
            "return-states = []\nfix-limit = 4\n",
        ] {
            assert!(!pin_upgrade_only_change(old, &up(lines)), "{lines}");
        }
        assert!(!pin_upgrade_only_change(
            old,
            &up("").replace("[harness.roles]\n", "[harness.roles]\nreturn-states = []\n")
        ));
        let same_pin = up("return-states = []\n").replace("0.8.2", "0.8.1");
        assert!(!pin_upgrade_only_change(old, &same_pin));
        let had = old.replace(
            "subagent-card = true\n",
            "subagent-card = true\nreturn-states = []\n",
        );
        assert!(pin_upgrade_only_change(&had, &up("return-states = []\n")));
        // The removal of the line is a change of the configuration.
        assert!(!pin_upgrade_only_change(&had, &up("")));
    }

    #[test]
    fn a_pin_line_is_the_key_spec_dna_with_a_string() {
        assert!(is_pin_line("spec-dna = \"1.2.3\""));
        assert!(is_pin_line("  spec-dna='1.2.3' # c\r\n"));
        assert!(is_pin_line("\u{feff}spec-dna = \"1.2.3\""));
        assert!(!is_pin_line("spec-dna-sha256 = \"x\""));
        assert!(!is_pin_line("spec-dna = 5"));
        assert!(!is_pin_line("# spec-dna = \"1.2.3\""));
        assert!(!is_pin_line("name = \"spec-dna\""));
    }

    #[test]
    fn a_pin_upgrade_moves_the_pin_to_a_later_version_and_changes_the_sums_only() {
        let old = "spec-dna = \"0.6.1\"\n\n[[roots]]\npath = \"docs\"\n";
        let new = "spec-dna = \"0.7.1\"\n\n[[roots]]\npath = \"docs\"\n";
        assert!(pin_upgrade_only_change(old, new));
        // The table of sums comes with the new pin, at the end or in the middle.
        let sums = "[spec-dna-sha256]\n\"a\" = \"1\"\n";
        assert!(pin_upgrade_only_change(old, &format!("{new}\n{sums}")));
        assert!(pin_upgrade_only_change(
            &format!("{old}\n{sums}"),
            &format!("{new}\n[spec-dna-sha256]\n\"b\" = \"2\"\n")
        ));
        assert!(pin_upgrade_only_change(
            old,
            &format!("spec-dna = \"0.7.1\"\n\n{sums}\n[[roots]]\npath = \"docs\"\n")
        ));
        // The line ends are read as `\n`.
        assert!(pin_upgrade_only_change(
            &old.replace('\n', "\r\n"),
            &format!("{new}\n{sums}")
        ));
        // Another line, an equal pin, a pin that goes back or a pin that is
        // not a version: the file counts as before.
        assert!(!pin_upgrade_only_change(old, &new.replace("docs", "doc")));
        assert!(!pin_upgrade_only_change(old, old));
        assert!(!pin_upgrade_only_change(old, &format!("{old}\n{sums}")));
        assert!(!pin_upgrade_only_change(new, old));
        assert!(!pin_upgrade_only_change(
            old,
            &new.replace("0.7.1", "latest")
        ));
        assert!(!pin_upgrade_only_change(&old.replace("0.6.1", "x"), new));
        assert!(!pin_upgrade_only_change(
            old,
            &format!("{new}\n[rules]\nSD608 = \"off\"\n")
        ));
        // A pin line that moves into a table is no pin line.
        assert!(!pin_upgrade_only_change(
            old,
            "[[roots]]\nspec-dna = \"0.7.1\"\npath = \"docs\"\n"
        ));
    }

    #[test]
    fn a_pin_only_change_differs_in_the_pin_line_and_nowhere_else() {
        let old = "spec-dna = \"0.6.0\"\n[[roots]]\npath = \"docs\"\n";
        let new = "spec-dna = \"0.7.0\"\n[[roots]]\npath = \"docs\"\n";
        assert!(pin_line_only_change(old, new));
        // The comment above the pin is part of the text.
        assert!(!pin_line_only_change(old, &format!("# c\n{new}")));
        // Another line changes with the pin.
        assert!(!pin_line_only_change(old, &new.replace("docs", "doc")));
        assert!(!pin_line_only_change(old, &format!("{new}\n")));
        // The same text, or a pin line that moves into a table, is no pin-only change.
        assert!(!pin_line_only_change(old, old));
        assert!(!pin_line_only_change(
            old,
            "[[roots]]\nspec-dna = \"0.7.0\"\npath = \"docs\"\n"
        ));
        // The sums table is another line.
        assert!(!pin_line_only_change(
            "spec-dna = \"0.6.0\"\nspec-dna-sha256 = \"a\"\n",
            "spec-dna = \"0.7.0\"\nspec-dna-sha256 = \"b\"\n"
        ));
    }

    #[test]
    fn a_crlf_text_and_its_lf_base_differ_in_the_pin_only() {
        let old = "spec-dna = \"0.6.0\"\n[[roots]]\npath = \"docs\"\n";
        let new = "spec-dna = \"0.7.0\"\n[[roots]]\npath = \"docs\"\n";
        let crlf = |t: &str| t.replace('\n', "\r\n");
        // `\r\n` is read as `\n`, in the head text and in the base text.
        assert!(pin_line_only_change(old, &crlf(new)));
        assert!(pin_line_only_change(&crlf(old), new));
        assert!(pin_line_only_change(&crlf(old), &crlf(new)));
        // A change of the line ends alone has no pin change.
        assert!(!pin_line_only_change(old, &crlf(old)));
        // Another line changes with the pin.
        assert!(!pin_line_only_change(
            old,
            &crlf(&new.replace("docs", "doc"))
        ));
    }

    #[test]
    fn a_tree_manifest_is_the_package_spec_dna_at_the_version() {
        let m = |name: &str, version: &str| {
            format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\n")
        };
        assert!(is_tree_manifest(&m("spec-dna", "0.7.0"), "0.7.0"));
        assert!(!is_tree_manifest(&m("spec-dna", "0.7.1"), "0.7.0"));
        assert!(!is_tree_manifest(&m("tool", "0.7.0"), "0.7.0"));
        assert!(!is_tree_manifest("[workspace]\nmembers = []\n", "0.7.0"));
        assert!(!is_tree_manifest(
            "name = \"spec-dna\"\nversion = \"0.7.0\"\n",
            "0.7.0"
        ));
        // A workspace version is not a string, and a text that does not parse
        // is not a manifest.
        assert!(!is_tree_manifest(
            "[package]\nname = \"spec-dna\"\nversion.workspace = true\n",
            "0.7.0"
        ));
        assert!(!is_tree_manifest("[package\nname = ", "0.7.0"));
        assert!(!is_tree_manifest("", "0.7.0"));
    }

    #[test]
    fn the_pin_mismatch_message_has_a_release_form() {
        let Some(own) = release::own_asset("0.5.0") else {
            return;
        };
        let sums = [(own.clone(), SUM.to_string())];
        let m = pin_mismatch_message("0.5.0", DEFAULT_INSTALL_SOURCE, Some(&sums));
        let src = DEFAULT_INSTALL_SOURCE;
        let want = format!(
            "spec-dna.toml pins version 0.5.0, but this binary is {VERSION}.\n  To use 0.5.0, download it and compare its SHA-256 with spec-dna.toml:\n    {src}/releases/download/v0.5.0/{own}\n    SHA-256: {SUM}\n  Or build it from source:\n    cargo install --locked --force --git {src} --tag v0.5.0 spec-dna\n  To move the project to {VERSION}, download {src}/releases/download/v{VERSION}/spec-dna-pin.toml to a place outside the repository, for example the folder above it, verify it with `gh attestation verify`, and run `spec-dna upgrade --pin-file ../spec-dna-pin.toml` in the root folder of the repository."
        );
        assert_eq!(m, want);
        // A source of the project gets the build command only. The table still
        // sets the last line.
        let m = pin_mismatch_message("0.5.0", "file:///srv/x", Some(&sums));
        assert!(!m.contains("SHA-256"), "{m}");
        assert!(m.contains("--git file:///srv/x --tag v0.5.0"), "{m}");
        assert!(
            m.ends_with(
                "run `spec-dna upgrade --pin-file ../spec-dna-pin.toml` in the root folder of the repository."
            ),
            "{m}"
        );
        // No sum of this binary, or no table: the text of phase 1.
        let m = pin_mismatch_message("0.5.0", src, Some(&[]));
        assert!(m.contains("To use 0.5.0, install it:"), "{m}");
        assert!(m.contains("spec-dna-pin.toml"), "{m}");
        let m = pin_mismatch_message("0.5.0", src, None);
        assert!(
            m.ends_with(&format!(
                "To move the project to {VERSION}, run `spec-dna upgrade`."
            )),
            "{m}"
        );
    }

    #[test]
    fn the_last_sentence_of_the_message_follows_the_class_of_the_pin() {
        let src = DEFAULT_INSTALL_SOURCE;
        let sums: &[(String, String)] = &[];
        let last = |pin: &str, table: bool, binary: &str| {
            let m = mismatch_message(pin, src, table.then_some(sums), binary, None);
            m.lines().last().unwrap().to_string()
        };
        // Before 0.4.0: first to 0.4.2, with or without the table.
        let first = "  First move the project to 0.4.2 with the 0.4.2 binary and `spec-dna init`, then run `spec-dna upgrade`.";
        assert_eq!(last("0.3.3", false, "0.6.0"), first);
        assert_eq!(last("0.3.3", true, "0.6.0"), first);
        // 0.4.0 to before 0.6.0, and 0.6.0 to before the binary: upgrade.
        for pin in ["0.4.0", "0.5.0", "0.5.9", "0.6.0", "0.6.2"] {
            assert_eq!(
                last(pin, false, "0.6.3"),
                "  To move the project to 0.6.3, run `spec-dna upgrade`.",
                "{pin}"
            );
            assert_eq!(
                last(pin, true, "0.6.3"),
                format!(
                    "  To move the project to 0.6.3, download {src}/releases/download/v0.6.3/spec-dna-pin.toml to a place outside the repository, for example the folder above it, verify it with `gh attestation verify`, and run `spec-dna upgrade --pin-file ../spec-dna-pin.toml` in the root folder of the repository."
                ),
                "{pin}"
            );
        }
        // After the binary: no sentence to move the project.
        for table in [false, true] {
            let m = mismatch_message("0.7.0", src, table.then_some(sums), "0.6.3", None);
            assert!(!m.contains("To move the project"), "{m}");
            assert!(!m.contains("spec-dna upgrade"), "{m}");
            assert!(m.contains("To use 0.7.0, install it:"), "{m}");
        }
        // Not a release version: the sentence of 0.5.
        assert_eq!(
            last("0.5", false, "0.6.3"),
            "  To move the project to 0.6.3, set `spec-dna = \"0.6.3\"` in spec-dna.toml and run `spec-dna init`."
        );
        assert_eq!(
            last("0.5", true, "0.6.3"),
            format!(
                "  To move the project to 0.6.3, replace `spec-dna` and `[spec-dna-sha256]` in spec-dna.toml with {DEFAULT_INSTALL_SOURCE}/releases/download/v0.6.3/spec-dna-pin.toml and run `spec-dna init`."
            )
        );
    }

    #[test]
    fn the_warning_of_a_different_pin_names_the_rules_and_the_next_step() {
        let head = |pin: &str, binary: &str| {
            format!(
                "spec-dna: warning: spec-dna.toml pins {pin}, this binary is {binary}; this output follows the rules of {binary}\n"
            )
        };
        let w = |pin: &str, binary: &str, tree: bool, dir: Option<&str>| {
            pin_warning(pin, binary, tree, dir.map(std::path::Path::new))
        };
        for binary in ["0.9.0", "0.9.3"] {
            // A tree binary comes first, whatever the pin.
            for pin in ["0.9.1", "0.8.2", "9.9.9", "0.9"] {
                assert_eq!(
                    w(pin, binary, true, Some("/v")),
                    format!(
                        "{}  this is a tree binary; it runs no binary of the pin\n",
                        head(pin, binary)
                    ),
                    "{binary} {pin}"
                );
            }
            // A pin that is not 3 numbers.
            assert_eq!(
                w("0.9", binary, false, None),
                format!(
                    "{}  the pin 0.9 is not a version; run spec-dna upgrade\n",
                    head("0.9", binary)
                )
            );
            // A newer pin.
            assert_eq!(
                w("0.9.4", binary, false, None),
                format!(
                    "{}  install spec-dna 0.9.4 on PATH\n",
                    head("0.9.4", binary)
                )
            );
            // An older pin before 0.8.0.
            assert_eq!(
                w("0.7.9", binary, false, Some("/v")),
                format!(
                    "{}  run spec-dna upgrade to move the pin to {binary}\n",
                    head("0.7.9", binary)
                )
            );
            // An older pin from 0.8.0, also of an earlier minor line.
            let file = std::path::Path::new("/v")
                .join("0.8.2")
                .join("bin")
                .join(program_name())
                .display()
                .to_string();
            assert_eq!(
                w("0.8.2", binary, false, Some("/v")),
                format!(
                    "{}  install 0.8.2 for its rules: {file}\n",
                    head("0.8.2", binary)
                )
            );
        }
        // An older pin of the same minor line.
        let file = |dir: &str| {
            std::path::Path::new(dir)
                .join("0.9.1")
                .join("bin")
                .join(program_name())
                .display()
                .to_string()
        };
        assert_eq!(
            w("0.9.1", "0.9.3", false, Some("/v")),
            format!(
                "{}  install 0.9.1 for its rules: {}\n",
                head("0.9.1", "0.9.3"),
                file("/v")
            )
        );
        // The folder is unknown.
        assert_eq!(
            w("0.9.1", "0.9.3", false, None),
            format!(
                "{}  install 0.9.1 for its rules: <versions>/0.9.1/bin/{}\n",
                head("0.9.1", "0.9.3"),
                program_name()
            )
        );
        // At a version `0.9.0` the pin `0.9.1` is a newer pin.
        assert_eq!(
            w("0.9.1", "0.9.0", false, Some("/v")),
            format!(
                "{}  install spec-dna 0.9.1 on PATH\n",
                head("0.9.1", "0.9.0")
            )
        );
    }

    #[test]
    fn the_dispatch_floor_is_0_8_0() {
        assert_eq!(DISPATCH_OLDEST, "0.8.0");
        assert!(Version::parse(DISPATCH_OLDEST).is_some());
    }

    #[test]
    fn a_binary_runs_the_binary_of_each_older_pin_from_0_8_0() {
        // Rule 1 of the change `dispatch-any-pin`, with explicit versions.
        assert!(dispatch_pin("0.8.2", "0.9.0"));
        assert!(dispatch_pin("0.8.0", "0.8.1"));
        assert!(dispatch_pin("0.8.1", "1.8.2"));
        assert!(dispatch_pin("0.9.1", "0.9.3"));
        assert!(dispatch_pin("0.8.1", "0.8.2"));
        assert!(dispatch_pin("0.8.0", "0.9.0"));
        assert!(dispatch_pin("10.20.1", "10.20.30"));
        // The same pin, and a newer pin.
        assert!(!dispatch_pin("0.9.0", "0.9.0"));
        assert!(!dispatch_pin("0.9.1", "0.9.0"));
        assert!(!dispatch_pin("0.8.3", "0.8.2"));
        assert!(!dispatch_pin("1.0.0", "0.9.0"));
        // A pin before 0.8.0 runs no other binary, also in another line.
        assert!(!dispatch_pin("0.7.9", "0.9.0"));
        assert!(!dispatch_pin("0.7.9", "0.8.2"));
        // A pin that is not 3 numbers names no path.
        for bad in [
            "",
            "0.8",
            "0.8.1.1",
            "0.8.1-rc1",
            "../x",
            "0.8.x",
            "0.8.01",
            "/0.8.1",
        ] {
            assert!(!dispatch_pin(bad, "0.9.0"), "{bad:?}");
        }
        // A binary that is not 3 numbers runs no other binary.
        assert!(!dispatch_pin("0.8.1", "0.8"));
        // The first release has no older pin.
        assert!(!dispatch_pin("0.8.0", "0.8.0"));
    }

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<std::ffi::OsString> + use<> {
        let map: std::collections::HashMap<String, std::ffi::OsString> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), std::ffi::OsString::from(v)))
            .collect();
        move |k: &str| map.get(k).cloned()
    }

    /// An absolute path on each platform, for a variable of the environment.
    fn abs(name: &str) -> String {
        std::env::temp_dir().join(name).display().to_string()
    }

    #[test]
    fn the_folder_of_the_versions_follows_d104() {
        use std::path::PathBuf;
        let (v, x, h) = (abs("v"), abs("x"), abs("h"));
        let dir =
            |pairs: &[(&str, &str)], windows: bool| versions_dir_from(&env_of(pairs), windows);
        let home = PathBuf::from(&h).join(".local/share/spec-dna/versions");
        // The variable of the person wins.
        assert_eq!(
            dir(
                &[
                    ("SPEC_DNA_VERSIONS", &v),
                    ("XDG_DATA_HOME", &x),
                    ("HOME", &h)
                ],
                false
            ),
            Some(PathBuf::from(&v))
        );
        // Else the XDG folder, else the home folder.
        assert_eq!(
            dir(&[("XDG_DATA_HOME", &x), ("HOME", &h)], false),
            Some(PathBuf::from(&x).join("spec-dna/versions"))
        );
        assert_eq!(dir(&[("HOME", &h)], false), Some(home.clone()));
        // An empty value counts as not set.
        assert_eq!(
            dir(
                &[
                    ("SPEC_DNA_VERSIONS", ""),
                    ("XDG_DATA_HOME", ""),
                    ("HOME", &h)
                ],
                false
            ),
            Some(home.clone())
        );
        // A relative path would name a folder of the repository: a relative
        // `XDG_DATA_HOME` counts as not set, and a relative `SPEC_DNA_VERSIONS`
        // gives no folder.
        assert_eq!(
            dir(&[("XDG_DATA_HOME", "x"), ("HOME", &h)], false),
            Some(home)
        );
        assert_eq!(
            dir(&[("SPEC_DNA_VERSIONS", "v"), ("HOME", &h)], false),
            None
        );
        // No variable, no folder.
        assert_eq!(dir(&[], false), None);
        assert_eq!(dir(&[("HOME", "")], false), None);
    }

    #[test]
    fn the_folder_of_the_versions_on_windows_is_in_local_app_data() {
        use std::path::PathBuf;
        let (l, v, h) = (abs("l"), abs("v"), abs("h"));
        let get = env_of(&[("LOCALAPPDATA", &l), ("HOME", &h)]);
        assert_eq!(
            versions_dir_from(&get, true),
            Some(PathBuf::from(&l).join("spec-dna/versions"))
        );
        // The variable of the person still wins.
        let get = env_of(&[("SPEC_DNA_VERSIONS", &v), ("LOCALAPPDATA", &l)]);
        assert_eq!(versions_dir_from(&get, true), Some(PathBuf::from(&v)));
        // Without `LOCALAPPDATA` there is no folder: the XDG rules are for Unix.
        assert_eq!(versions_dir_from(&env_of(&[("HOME", &h)]), true), None);
    }

    /// The folder `<dir>/<pin>` and the file in it, as rule 4 writes them.
    fn root_and_file(dir: &str, pin: &str) -> (String, String) {
        let root = std::path::Path::new(dir).join(pin);
        let file = root.join("bin").join(program_name());
        (root.display().to_string(), file.display().to_string())
    }

    /// The last sentence of the message for a pin of the class `Model06`.
    fn move_sentence(binary: &str, table: bool) -> String {
        if table {
            format!(
                "  To move the project to {binary}, download {DEFAULT_INSTALL_SOURCE}/releases/download/v{binary}/spec-dna-pin.toml to a place outside the repository, for example the folder above it, verify it with `gh attestation verify`, and run `spec-dna upgrade --pin-file ../spec-dna-pin.toml` in the root folder of the repository."
            )
        } else {
            format!("  To move the project to {binary}, run `spec-dna upgrade`.")
        }
    }

    #[test]
    fn the_message_of_an_older_pin_from_0_8_0_names_the_install_in_the_folder() {
        let src = DEFAULT_INSTALL_SOURCE;
        let dir = std::path::Path::new("/v");
        let (root, file) = root_and_file("/v", "0.8.2");
        let install = format!(
            "install it as {file}, and spec-dna runs it for this tree, unless this tree builds the binary of its own version ({KEEP_2})"
        );
        let cargo =
            format!("cargo install --locked --git {src} --tag v0.8.2 --root \"{root}\" spec-dna");
        let head = "spec-dna.toml pins version 0.8.2, but this binary is 0.9.0.\n";
        // The release form: the sum of the asset of this binary, the default
        // source.
        if let Some(own) = release::own_asset("0.8.2") {
            let sums = [(own.clone(), SUM.to_string())];
            let m = mismatch_message("0.8.2", src, Some(&sums), "0.9.0", Some(dir));
            let want = format!(
                "{head}  To use 0.8.2, {install}. Download it and compare its SHA-256 with spec-dna.toml:\n    {src}/releases/download/v0.8.2/{own}\n    SHA-256: {SUM}\n  Or build it from source:\n    {cargo}\n{}",
                move_sentence("0.9.0", true)
            );
            assert_eq!(m, want);
            // No folder is known: the text names the place by its role.
            let m = mismatch_message("0.8.2", src, Some(&sums), "0.9.0", None);
            assert!(
                m.contains(&format!(
                    "install it as <versions>/0.8.2/bin/{}, and spec-dna runs it",
                    program_name()
                )),
                "{m}"
            );
            assert!(m.contains("--root \"<versions>/0.8.2\" spec-dna"), "{m}");
            assert!(!m.contains("--force"), "{m}");
        }
        // The build form: no table, no sum of this binary, or another source.
        let own = release::own_asset("0.8.2").unwrap_or_default();
        let other = [(format!("{own}x"), SUM.to_string())];
        for sums in [None, Some(&other[..]), Some(&[][..])] {
            let m = mismatch_message("0.8.2", src, sums, "0.9.0", Some(dir));
            let last = move_sentence("0.9.0", sums.is_some());
            let want = format!("{head}  To use 0.8.2, {install}:\n    {cargo}\n{last}");
            assert_eq!(m, want, "{sums:?}");
        }
        let m = mismatch_message("0.8.2", "file:///srv/x", None, "0.9.0", None);
        let want = format!(
            "{head}  To use 0.8.2, install it as <versions>/0.8.2/bin/{}, and spec-dna runs it for this tree, unless this tree builds the binary of its own version ({KEEP_2}):\n    cargo install --locked --git file:///srv/x --tag v0.8.2 --root \"<versions>/0.8.2\" spec-dna\n{}",
            program_name(),
            move_sentence("0.9.0", false)
        );
        assert_eq!(m, want);
        // The pin 0.8.0 is the floor: it gets the same text.
        let m = mismatch_message("0.8.0", src, None, "0.9.0", Some(dir));
        assert!(m.contains("--tag v0.8.0 --root \"/v/0.8.0\""), "{m}");
        assert!(!m.contains("--force"), "{m}");
        assert!(!m.contains("Or install it in"), "{m}");
    }

    #[test]
    fn the_message_of_the_other_pins_keeps_the_text_of_0_9_0() {
        let src = DEFAULT_INSTALL_SOURCE;
        let dir = std::path::Path::new("/v");
        // A pin before 0.8.0, a newer pin and a pin that is not 3 numbers.
        for pin in ["0.7.9", "0.9.1", "9.9.9", "0.8"] {
            let m = mismatch_message(pin, src, None, "0.9.0", Some(dir));
            let build = format!("cargo install --locked --force --git {src} --tag v{pin} spec-dna");
            assert!(
                m.contains(&format!("To use {pin}, install it:\n    {build}")),
                "{pin}: {m}"
            );
            assert!(!m.contains("--root"), "{pin}: {m}");
            assert!(!m.contains("install it as"), "{pin}: {m}");
            assert!(!m.contains("Or install it in"), "{pin}: {m}");
        }
    }

    #[test]
    fn the_message_is_the_same_when_the_file_of_the_pin_exists() {
        let dir = std::env::temp_dir().join(format!("spec-dna-hint-{}", std::process::id()));
        let bin = dir.join("0.8.1").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let src = DEFAULT_INSTALL_SOURCE;
        let before = mismatch_message("0.8.1", src, None, "0.9.0", Some(&dir));
        std::fs::write(bin.join(program_name()), b"#!").unwrap();
        let after = mismatch_message("0.8.1", src, None, "0.9.0", Some(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(before, after);
        assert!(before.contains("install it as "), "{before}");
        assert!(!before.contains("Or install it in"), "{before}");
    }

    #[test]
    fn a_program_starts_with_a_script_line_or_a_magic_number() {
        let ok: [&[u8]; 11] = [
            b"#!/bin/sh\n",
            b"\x7fELF\x02\x01",
            b"\xfe\xed\xfa\xce",
            b"\xfe\xed\xfa\xcf",
            b"\xce\xfa\xed\xfe",
            b"\xcf\xfa\xed\xfe",
            b"\xca\xfe\xba\xbe",
            b"\xbe\xba\xfe\xca",
            b"\xca\xfe\xba\xbf",
            b"\xbf\xba\xfe\xca",
            b"MZ\x90\x00",
        ];
        for head in ok {
            assert!(looks_like_program(head), "{head:?}");
        }
        let bad: [&[u8]; 6] = [b"", b"#", b"hello\n", b"\x7fEL", b"\xfe\xed", b"M"];
        for head in bad {
            assert!(!looks_like_program(head), "{head:?}");
        }
    }

    #[test]
    fn a_relative_home_or_local_app_data_gives_no_folder() {
        let (h, l) = (abs("h"), abs("l"));
        let dir =
            |pairs: &[(&str, &str)], windows: bool| versions_dir_from(&env_of(pairs), windows);
        assert_eq!(dir(&[("HOME", "h")], false), None);
        assert_eq!(dir(&[("LOCALAPPDATA", "l"), ("HOME", &h)], true), None);
        assert!(dir(&[("HOME", &h)], false).is_some());
        assert!(dir(&[("LOCALAPPDATA", &l)], true).is_some());
    }

    #[test]
    fn the_install_of_the_older_pin_comes_before_the_last_sentence() {
        let src = DEFAULT_INSTALL_SOURCE;
        let m = mismatch_message("0.8.2", src, None, "0.9.0", None);
        let hint = m.find("install it as ").expect("the text of rule 4");
        let last = m
            .find("To move the project to 0.9.0")
            .expect("the last sentence");
        assert!(hint < last, "{m}");
        assert!(
            m.lines()
                .last()
                .unwrap()
                .starts_with("  To move the project"),
            "{m}"
        );
        // A pin before 0.8.0 has no such text.
        let m = mismatch_message("0.5.0", src, None, "0.9.0", None);
        assert!(!m.contains("install it as "), "{m}");
    }

    #[test]
    fn a_version_is_3_numbers_with_dots() {
        assert_eq!(Version::parse("0.4.2"), Some(Version(0, 4, 2)));
        assert_eq!(Version::parse("10.20.30"), Some(Version(10, 20, 30)));
        for bad in [
            "",
            "0.5",
            "0.5.0.1",
            "0.5.",
            ".5.0",
            "a.b.c",
            "0.5.0-rc1",
            "0.5.0+b",
            "+0.5.0",
            "-1.0.0",
            "0.05.0",
            "00.5.0",
            " 0.5.0",
            "0.5.0 ",
            "0.5.x",
            "1_0.0.0",
            "99999999999999999999.0.0",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad:?}");
        }
        // The compare is by number, not by text.
        assert!(Version::parse("0.10.0") > Version::parse("0.9.0"));
        assert!(Version::parse("0.4.2") < Version::parse("0.6.0"));
    }

    #[test]
    fn the_class_of_a_pin_follows_d134() {
        use PinClass::*;
        let class = |pin: &str| pin_class(pin, "0.6.3");
        assert_eq!(class("0.5"), Invalid);
        assert_eq!(class("abc"), Invalid);
        assert_eq!(class("0.5.0-rc1"), Invalid);
        assert_eq!(class(""), Invalid);
        assert_eq!(class("0.1.0"), BeforeOldest);
        assert_eq!(class("0.3.3"), BeforeOldest);
        assert_eq!(class("0.3.99"), BeforeOldest);
        assert_eq!(class("0.4.0"), Model05);
        assert_eq!(class("0.4.2"), Model05);
        assert_eq!(class("0.5.0"), Model05);
        assert_eq!(class("0.5.99"), Model05);
        assert_eq!(class("0.6.0"), Model06);
        assert_eq!(class("0.6.2"), Model06);
        assert_eq!(class("0.6.3"), Binary);
        assert_eq!(class("0.6.4"), AfterBinary);
        assert_eq!(class("0.7.0"), AfterBinary);
        assert_eq!(class("1.0.0"), AfterBinary);
        // The binary 0.6.0 has no class of 0.6.0 to before the binary.
        assert_eq!(pin_class("0.6.0", "0.6.0"), Binary);
        assert_eq!(pin_class("0.5.0", "0.6.0"), Model05);
        // The numbers decide: 0.10.0 is after 0.9.0.
        assert_eq!(pin_class("0.10.0", "0.9.0"), AfterBinary);
        // The class of the pin of this binary is `Binary`.
        assert_eq!(pin_class(VERSION, VERSION), Binary);
    }

    #[test]
    fn the_limits_of_the_classes_are_consistent_with_the_binary() {
        let model = Version::parse(MODEL_06).unwrap();
        let binary = Version::parse(VERSION).unwrap();
        assert!(model <= binary, "MODEL_06 is not after the binary");
        assert!(Version::parse(PIN_OLDEST).unwrap() < model);
        assert!(Version::parse(PIN_FIRST_STEP).unwrap() < model);
        assert!(Version::parse(PIN_FIRST_STEP).unwrap() >= Version::parse(PIN_OLDEST).unwrap());
    }

    #[test]
    fn the_line_scan_reads_a_literal_string_and_a_byte_order_mark() {
        assert_eq!(scan_pin("spec-dna = '0.5.0'\n").as_deref(), Some("0.5.0"));
        assert_eq!(
            scan_pin("\u{feff}spec-dna = \"0.5.0\"\r\n[[roots]]\r\n").as_deref(),
            Some("0.5.0")
        );
        assert_eq!(scan_pin("spec-dna = '0.5.0\n"), None);
        assert_eq!(scan_pin("spec-dna = 0.5.0\n"), None);
    }

    const BASE: &str = "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\n";

    /// A configuration with the top-level lines `head` before the roots, and
    /// the tables `tail` after them.
    fn with(head: &str, tail: &str) -> Result<Config, String> {
        Config::parse(&format!(
            "spec-dna = \"0.1.0\"\n{head}\n[[roots]]\npath = \"docs\"\n{tail}"
        ))
    }

    #[test]
    fn the_table_owners_is_in_the_schema_and_the_parser_reads_it() {
        // Design 0.8.0, D77: a role, a person (a warning, no role) and the errors.
        let schema = crate::json::parse(SCHEMA).unwrap();
        assert!(matches!(
            schema.get("properties").get("owners"),
            crate::json::Value::Obj(_)
        ));
        assert!(with("", "").unwrap().owners.is_empty());
        let ok = with(
            "",
            "[owners]\n\"src/a/**\" = [\"security-reviewer\", \"@lead\"]\n",
        )
        .unwrap();
        assert_eq!(
            ok.owners.matched(&["src/a/x.rs".to_string()]),
            ["security-reviewer"]
        );
        assert_eq!(ok.owners.warnings().len(), 1);
        assert!(with("owners = true", "").is_err());
        for bad in [
            "[owners]\n\"src/a\" = [\"Role\"]\n",
            "[owners]\n\"src/a\" = \"role\"\n",
            "[owners]\n\"/src/a\" = [\"role\"]\n",
        ] {
            assert!(with("", bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn area_names_compare_in_lowercase_ascii() {
        assert!(same_area_name("Valves", "valves"));
        assert!(!same_area_name("valves", "valve"));
        // Only ASCII letters change case.
        assert!(!same_area_name("\u{c9}t\u{e9}", "\u{e9}t\u{e9}"));
        assert_eq!(
            area_case_pair(["a", "Valves", "b", "valves"]),
            Some(("Valves", "valves"))
        );
        assert_eq!(area_case_pair(["a", "a", "b"]), None);
        assert_eq!(area_case_pair(["\u{c9}", "\u{e9}"]), None);
        let e = with("areas = [\"b\", \"B\"]", "").unwrap_err();
        assert!(e.contains("`b` and `B` differ only in case"), "{e}");
        // The exact duplicate has its own message.
        let e = with("areas = [\"b\", \"b\"]", "").unwrap_err();
        assert!(e.contains("listed twice"), "{e}");
    }

    #[test]
    fn the_area_of_a_path_is_the_first_folder_under_the_requirements_layer() {
        let c = with("areas = [\"valves\"]", "type = \"mixed\"\n").unwrap();
        assert_eq!(
            c.area_of_path("docs/requirements/valves/a.md"),
            Some("valves")
        );
        assert_eq!(
            c.area_of_path("docs/requirements/valves/x/a.md"),
            Some("valves")
        );
        assert_eq!(c.area_of_path("docs/requirements/a.md"), None);
        assert_eq!(c.area_of_path("docs/rules/valves/a.md"), None);
        assert_eq!(
            c.area_case_clash("docs/requirements/Valves/a.md"),
            Some(("Valves", "valves"))
        );
        assert_eq!(c.area_case_clash("docs/requirements/valves/a.md"), None);
        assert_eq!(c.area_case_clash("docs/requirements/other/a.md"), None);
        // A root of the type `requirements` has no layer folder in its paths.
        let c = with("areas = [\"valves\"]", "type = \"requirements\"\n").unwrap();
        assert_eq!(c.area_of_path("docs/valves/a.md"), Some("valves"));
        assert_eq!(c.area_of_path("docs/a.md"), None);
    }

    #[test]
    fn agent_addresses_match_the_list_and_not_a_person() {
        for yes in [
            "noreply@anthropic.com",
            "NoReply@Anthropic.com",
            " noreply@anthropic.com ",
            "41898282+github-actions[bot]@users.noreply.github.com",
            "dependabot[bot]@users.noreply.github.com",
            "49699333+dependabot[bot]@users.noreply.github.com",
        ] {
            assert!(is_agent_address(yes), "{yes}");
        }
        for no in [
            "1234+someone@users.noreply.github.com",
            "bot@users.noreply.github.com",
            "x[bot]@example.com",
            "owner@example.test",
            "",
            "noreply@anthropic.com.example.test",
            "[bot]@users.noreply.github.com.example.test",
        ] {
            assert!(!is_agent_address(no), "{no}");
        }
    }

    #[test]
    fn no_approver_of_this_repository_is_an_agent_address() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/spec-dna.toml");
        let text = std::fs::read_to_string(path).unwrap();
        let t: toml::Table = text.parse().unwrap();
        let approvers = t["change"]["approvers"].as_array().unwrap();
        assert!(!approvers.is_empty());
        for a in approvers {
            let a = a.as_str().unwrap();
            assert!(!is_agent_address(a), "{a}");
        }
    }

    #[test]
    fn the_approvers_line_is_the_line_of_the_key_in_the_change_table() {
        let text = "spec-dna = \"0.1.0\"\n\n[[roots]]\npath = \"docs\"\n\n[change]\npolicy = \"three-class\"\napproval = \"branch\"\napprovers = [\"a@example.test\"]\n";
        assert_eq!(Config::parse(text).unwrap().change_approvers_line, 9);
        let none = "spec-dna = \"0.1.0\"\n\n[[roots]]\npath = \"docs\"\n";
        assert_eq!(Config::parse(none).unwrap().change_approvers_line, 1);
    }

    #[test]
    fn no_layers_table_gives_the_implied_graph() {
        let c = Config::parse(BASE).unwrap();
        assert!(!c.layers_declared);
        // The default graph without the layer `summaries` (design 0.8.0, D50).
        assert_eq!(c.layers, Graph::default_graph_without_summaries());
        assert!(c.layers.index("summaries").is_none());
        assert!(c.areas.is_empty() && c.groups.is_empty());
        // A `types` list keeps the layers that hold one of its types.
        let c = with("types = [\"requirements\", \"decision\"]", "").unwrap();
        let names: Vec<&str> = c.layers.layers().iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["requirements", "decisions"]);
        // An explicit table wins, and `types` does not filter it.
        let c = with(
            "types = [\"decision\"]",
            "[layers.mine]\ntypes = [\"rule\"]\n[layers.other]\n",
        )
        .unwrap();
        assert!(c.layers_declared);
        let names: Vec<&str> = c.layers.layers().iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["mine", "other"]);
    }

    #[test]
    fn layers_keep_the_order_of_the_file() {
        let c = Config::parse(&format!(
            "{BASE}[layers.zeta]\ntypes = [\"rule\"]\n[layers.alpha]\ntypes = [\"decision\"]\nmoves-to = [\"zeta\"]\nkeep = \"until-finished\"\ncontext = \"on-request\"\nmax-docs = 3\nmax-chars = 900\nmax-started = 2\nstale-days = 7\n"
        ))
        .unwrap();
        let l = c.layers.layers();
        assert_eq!((l[0].name.as_str(), l[1].name.as_str()), ("zeta", "alpha"));
        assert_eq!(c.layers.level(1), 1);
        assert_eq!(l[1].keep, layer::Keep::UntilFinished);
        assert_eq!(l[1].context, layer::ContextMode::OnRequest);
        assert_eq!(
            (
                l[1].max_docs,
                l[1].max_chars,
                l[1].max_started,
                l[1].stale_days
            ),
            (Some(3), Some(900), Some(2), Some(7))
        );
        assert_eq!(l[0].keep, layer::Keep::Forever);
        assert_eq!(l[0].dir(), Some("zeta"));
    }

    #[test]
    fn areas_and_groups() {
        let c = with(
            "areas = [\"valves\", \"sensors\", \"reports\"]",
            "[groups]\noperations = [\"valves\", \"sensors\"]\nreporting = [\"reports\"]\n",
        )
        .unwrap();
        assert_eq!(c.areas, ["valves", "sensors", "reports"]);
        assert_eq!(c.groups.len(), 2);
        assert_eq!(
            c.groups[0],
            ("operations".into(), vec!["valves".into(), "sensors".into()])
        );
        // An area is in 2 groups: allowed.
        assert!(
            with(
                "areas = [\"a\", \"b\"]",
                "[groups]\nx = [\"a\"]\ny = [\"a\", \"b\"]\n"
            )
            .is_ok()
        );
        let e = with("areas = [\"a\"]", "[groups]\nx = [\"b\"]\n").unwrap_err();
        assert!(
            e.contains("groups.x") && e.contains("`b`") && e.contains("areas"),
            "{e}"
        );
        let e = with("", "[groups]\nx = [\"b\"]\n").unwrap_err();
        assert!(e.contains("groups.x"), "{e}");
        let e = with("", "[groups]\nx = \"a\"\n").unwrap_err();
        assert!(e.contains("groups.x") && e.contains("array"), "{e}");
        for bad in ["\"a/b\"", "\"\"", "\"..\"", "\"a\", \"a\""] {
            let e = with(&format!("areas = [{bad}]"), "").unwrap_err();
            assert!(e.contains("`areas`"), "{bad}: {e}");
        }
    }

    #[test]
    fn a_later_step_key_is_still_unknown() {
        // `[evals]` and the 3 new keys of `[harness]` come in step 4. A key
        // of step 5 or later is unknown.
        let e = with("", "[evals]\nlist = true\n").unwrap_err();
        assert!(e.contains("unknown key `evals.list`"), "{e}");
        let e = with("", "[harness]\nlevel = \"lean\"\nupgrade = true\n").unwrap_err();
        assert!(e.contains("unknown key `harness.upgrade`"), "{e}");
        let e = with("upgrade = true", "").unwrap_err();
        assert!(e.contains("unknown key `upgrade`"), "{e}");
    }

    #[test]
    fn the_function_defaults_gives_the_table_of_an_empty_evals_table() {
        let parsed = with("", "[evals]\n").unwrap().evals.unwrap();
        assert_eq!(Evals::defaults("evals"), parsed);
        assert_eq!(Evals::defaults(DEFAULT_EVALS_DIR), parsed);
        let other = Evals::defaults("qa/evals");
        assert_eq!(other.dir, "qa/evals");
        assert_eq!(
            Evals {
                dir: parsed.dir.clone(),
                ..other
            },
            parsed
        );
    }

    #[test]
    fn evals_has_defaults_and_limits() {
        assert!(Config::parse(BASE).unwrap().evals.is_none());
        let e = with("", "[evals]\n").unwrap().evals.unwrap();
        assert_eq!(
            e,
            Evals {
                dir: "evals".into(),
                min_pass_rate: 0.8,
                runs: 3,
                max_total_usd: 20.0,
                min_free_mib: 2048
            }
        );
        let e = with(
            "",
            "[evals]\ndir = \"./q/e/\"\nmin-pass-rate = 1\nruns = 100\nmax-total-usd = 0.25\nmin-free-mib = 512\n",
        )
        .unwrap()
        .evals
        .unwrap();
        assert_eq!(e.dir, "q/e");
        assert_eq!((e.min_pass_rate, e.runs, e.max_total_usd), (1.0, 100, 0.25));
        assert_eq!(e.min_free_mib, 512);
        assert_eq!(
            with("", "[evals]\nmin-pass-rate = 0\n")
                .unwrap()
                .evals
                .unwrap()
                .min_pass_rate,
            0.0
        );
        for bad in [
            "min-pass-rate = 1.01",
            "runs = 0",
            "runs = 101",
            "max-total-usd = 0",
            "max-total-usd = inf",
            "pass-at = 1",
        ] {
            assert!(with("", &format!("[evals]\n{bad}\n")).is_err(), "{bad}");
        }
        let e = with("", "[evals]\ndir = \"..\"\n").unwrap_err();
        assert!(e.contains("`evals.dir`") && e.contains("`evals`"), "{e}");
    }

    #[test]
    fn min_free_mib_is_an_integer_of_0_or_more_with_the_default_2048() {
        let mib = |text: &str| -> Result<u64, String> {
            with("", &format!("[evals]\n{text}")).map(|c| c.evals.unwrap().min_free_mib)
        };
        assert_eq!(mib("").unwrap(), 2048);
        assert_eq!(DEFAULT_EVALS_MIN_FREE_MIB, 2048);
        assert_eq!(Evals::defaults("evals").min_free_mib, 2048);
        // 0 turns the check off.
        assert_eq!(mib("min-free-mib = 0\n").unwrap(), 0);
        assert_eq!(mib("min-free-mib = 1\n").unwrap(), 1);
        assert_eq!(mib("min-free-mib = 1048576\n").unwrap(), 1_048_576);
        // A value that is no integer of 0 or more is a configuration error.
        for bad in [
            "min-free-mib = -1",
            "min-free-mib = 1.5",
            "min-free-mib = 2048.0",
            "min-free-mib = \"2048\"",
            "min-free-mib = true",
            "min-free-mib = [1]",
            "min-free-mib = inf",
        ] {
            let e = mib(&format!("{bad}\n")).unwrap_err();
            assert!(
                e.contains("`evals.min-free-mib`") && e.contains("integer of 0 or more"),
                "{bad}: {e}"
            );
        }
    }

    #[test]
    fn the_evals_dir_and_the_harness_files_are_never_part_of_a_root() {
        let c = Config::parse(
            "spec-dna = \"0.1.0\"\n[[roots]]\npath = \".\"\n[evals]\ndir = \"q/evals/\"\n[harness]\nlevel = \"lean\"\nskills = [\"specify\"]\nreview-md = true\n",
        )
        .unwrap();
        assert!(c.is_excluded(0, "q/evals/fixtures/a/notes.md"));
        assert!(!c.is_excluded(0, "q/evals.md"));
        assert!(!c.is_excluded(0, "q/evalsx/a.md"));
        assert!(c.is_excluded(0, "REVIEW.md"));
        assert!(c.is_excluded(0, ".claude/skills/spec-dna-specify/SKILL.md"));
        // A root never reads the file of a workflow skill, whatever the keys write
        // (rule 10 of the change `carry-fixes`).
        assert!(c.is_excluded(0, ".claude/skills/spec-dna-write-plan/SKILL.md"));
        assert!(!c.is_excluded(0, "docs/a.md"));
        // With `review-md = false`, and at level `none`, `REVIEW.md` is a document,
        // and a skill file is no document.
        for h in [
            "[harness]\nlevel = \"lean\"\n",
            "[harness]\nlevel = \"none\"\nreview-md = true\nskills = [\"specify\"]\n",
        ] {
            let c = Config::parse(&format!(
                "spec-dna = \"0.1.0\"\n[[roots]]\npath = \".\"\n{h}"
            ))
            .unwrap();
            assert!(!c.is_excluded(0, "REVIEW.md"), "{h}");
            assert!(
                c.is_excluded(0, ".claude/skills/spec-dna-specify/SKILL.md"),
                "{h}"
            );
        }
        // No `[evals]` table: no folder.
        let c = Config::parse(BASE).unwrap();
        assert!(!c.in_evals_dir("evals/a.md"));
    }

    #[test]
    fn a_root_never_reads_a_file_that_init_writes_whole() {
        // No `[harness]` table, and a root `.`: the path rule needs no key.
        let c = Config::parse("spec-dna = \"0.1.0\"\n[[roots]]\npath = \".\"\n").unwrap();
        for p in [
            ".claude/skills/spec-dna/SKILL.md",
            ".claude/skills/spec-dna-specify/SKILL.md",
            ".claude/skills/spec-dna-post-mortem/SKILL.md",
            // The 3 skill paths of 0.6.
            ".claude/skills/spec-dna-intent/SKILL.md",
            ".claude/skills/spec-dna-spec/SKILL.md",
            ".claude/skills/spec-dna-plan/SKILL.md",
            ".claude/agents/verifier.md",
            ".claude/agents/acceptor.md",
            ".claude/agents/Explore.md",
            ".claude/agents/model-team.md",
            // The 2 agent paths of 0.5.
            ".claude/agents/checker.md",
            ".claude/agents/spec-writer.md",
        ] {
            assert!(c.is_excluded(0, p), "{p}");
        }
        for skill in crate::harness::Skill::ALL {
            assert!(c.is_excluded(0, &skill.path()), "{}", skill.path());
        }
        // A file that init does not write whole stays a file of the root. The
        // build of the corpus decides on `AGENTS.md`, `CLAUDE.md` and `REVIEW.md`
        // (rule 11), so the path rule leaves them alone.
        for p in [
            "AGENTS.md",
            "CLAUDE.md",
            "REVIEW.md",
            "docs/AGENTS.md",
            ".claude/agents/builder.md",
            ".claude/skills/spec-dna-specify/notes.md",
            ".claude/skills/own-skill/SKILL.md",
            "a/.claude/skills/spec-dna/SKILL.md",
            "docs/a.md",
        ] {
            assert!(!c.is_excluded(0, p), "{p}");
        }
    }

    #[test]
    fn language_has_a_default_and_a_form() {
        let c = Config::parse(BASE).unwrap();
        assert_eq!(c.language, "en");
        assert!(c.language_is_english());
        for (tag, english) in [
            ("en", true),
            ("EN", true),
            ("en-GB", true),
            ("en-Latn-US", true),
            ("de", false),
            ("de-AT", false),
            ("zh-Hant-TW", false),
            ("fil", false),
        ] {
            let c = with(&format!("language = \"{tag}\""), "").unwrap();
            assert_eq!(c.language, tag);
            assert_eq!(c.language_is_english(), english, "{tag}");
        }
        for bad in [
            "\"\"",
            "\"e\"",
            "\"english\"",
            "\"en_GB\"",
            "\"en-\"",
            "\"-en\"",
            "\"en--GB\"",
            "\"en-toolongsubtag\"",
            "\"x-private\"",
            "\"en GB\"",
            "\"d\u{e9}\"",
        ] {
            let e = with(&format!("language = {bad}"), "").unwrap_err();
            assert!(e.contains("`language` must be a BCP 47"), "{bad}: {e}");
        }
        for bad in ["1", "[\"en\"]"] {
            let e = with(&format!("language = {bad}"), "").unwrap_err();
            assert!(e.contains("`language` must be a string"), "{bad}: {e}");
        }
        // The key is a top-level key. A root does not have it.
        let e = Config::parse(&format!("{BASE}language = \"en\"\n")).unwrap_err();
        assert!(e.contains("unknown key `roots[0].language`"), "{e}");
    }

    #[test]
    fn history_terms_are_unique_strings_that_keep_absent_apart_from_empty() {
        let c = Config::parse(BASE).unwrap();
        assert_eq!(c.history_terms, None);
        let c = with("", "[lint]\nmax-words = 20\n").unwrap();
        assert_eq!(c.history_terms, None);
        let c = with("", "[lint]\nhistory-terms = []\n").unwrap();
        assert_eq!(c.history_terms, Some(Vec::new()));
        let c = with("", "[lint]\nhistory-terms = [\"no longer\", \"vormals\"]\n").unwrap();
        assert_eq!(
            c.history_terms,
            Some(vec!["no longer".to_string(), "vormals".to_string()])
        );
        for (value, want) in [
            ("1", "`lint.history-terms` must be an array of strings"),
            ("[1]", "`lint.history-terms` must hold strings"),
            (
                "[\"a\", \"a\"]",
                "`lint.history-terms` lists `a` more than once",
            ),
            (
                "[\"a\", \"  \"]",
                "`lint.history-terms` has an empty phrase",
            ),
            ("[\"\"]", "`lint.history-terms` has an empty phrase"),
        ] {
            let e = with("", &format!("[lint]\nhistory-terms = {value}\n")).unwrap_err();
            assert!(e.contains(want), "{value}: {e}");
        }
    }

    #[test]
    fn the_change_table_keys_and_their_defaults() {
        // No table: the policy is `none`, and the keys have their defaults.
        let c = Config::parse(BASE).unwrap();
        assert_eq!(c.change_policy, ChangePolicy::None);
        assert_eq!(c.change_gate, None);
        assert_eq!(c.max_fanout, 8);
        assert!(c.high_risk_paths.is_empty());
        for (value, want) in [
            ("three-class", ChangePolicy::ThreeClass),
            ("two-class", ChangePolicy::TwoClass),
            ("none", ChangePolicy::None),
        ] {
            let c = with("", &format!("[change]\npolicy = \"{value}\"\n")).unwrap();
            assert_eq!(c.change_policy, want);
            assert_eq!(want.name(), value);
            // The other keys keep their defaults.
            assert_eq!(c.change_gate, None);
            assert_eq!(c.max_fanout, DEFAULT_MAX_FANOUT);
            assert_eq!(c.max_task_files, 3);
        }
        for (tail, want) in [
            ("[change]\n", "`change.policy` is required"),
            (
                "[change]\ngate = \"block\"\n",
                "`change.policy` is required",
            ),
            ("[change]\npolicy = 1\n", "`change.policy` must be a string"),
            (
                "[change]\npolicy = \"four-class\"\n",
                "`change.policy` must be \"three-class\", \"two-class\" or \"none\", not `four-class`",
            ),
            ("[change]\npolicy = \"\"\n", "`change.policy` must be"),
        ] {
            let e = with("", tail).unwrap_err();
            assert!(e.contains(want), "{tail}: {e}");
        }
        let e = with("change = true", "").unwrap_err();
        assert!(e.contains("`change` must be a table"), "{e}");
        // An invented key is still an unknown key.
        let e = with("", "[change]\npolicy = \"none\"\ninvented = 1\n").unwrap_err();
        assert!(e.contains("unknown key `change.invented`"), "{e}");
        assert!(!e.contains("later step"), "{e}");
    }

    #[test]
    fn each_change_key_has_valid_and_invalid_values() {
        let table = |keys: &str| format!("[change]\npolicy = \"three-class\"\n{keys}\n");
        let ok = |keys: &str| with("", &table(keys)).unwrap();
        let err = |keys: &str| with("", &table(keys)).unwrap_err();
        // gate
        for (v, want) in [
            ("block", Gate::Block),
            ("warn", Gate::Warn),
            ("off", Gate::Off),
        ] {
            let c = ok(&format!("gate = \"{v}\""));
            assert_eq!(c.change_gate, Some(want));
            assert_eq!(want.name(), v);
        }
        for bad in ["gate = \"error\"", "gate = \"\"", "gate = \"Block\""] {
            let e = err(bad);
            assert!(e.contains("`change.gate` must be"), "{bad}: {e}");
        }
        assert!(err("gate = true").contains("`change.gate` must be a string"));
        // approval and approvers (design 0.7.0, D14 and D15)
        let c = ok("");
        assert_eq!(c.change_approval, Approval::Base);
        assert!(c.change_approvers.is_empty());
        let c = ok("approval = \"branch\"\napprovers = [\" A@Example.test \", \"b@example.test\"]");
        assert_eq!(c.change_approval, Approval::Branch);
        assert_eq!(c.change_approvers, ["A@Example.test", "b@example.test"]);
        assert!(err("approval = \"branch\"").contains("at least one e-mail"));
        assert!(err("approval = \"x\"").contains("`change.approval` must be"));
        assert!(err("approvers = [\" \"]").contains("`change.approvers`: an item is empty"));
        let strict = "profile = \"strict\"\n";
        let branch = table("approval = \"branch\"\napprovers = [\"a@example.test\"]");
        assert!(with(strict, &branch).unwrap_err().contains("`strict`"));
        assert!(with("profile = \"lite\"\n", &branch).is_ok());
        assert!(with(strict, &table("approval = \"base\"")).is_ok());
        // max-fanout
        assert_eq!(ok("max-fanout = 3").max_fanout, 3);
        assert_eq!(ok("max-fanout = 0").max_fanout, 0);
        for bad in ["max-fanout = -1", "max-fanout = \"8\"", "max-fanout = 1.5"] {
            let e = err(bad);
            assert!(
                e.contains("`change.max-fanout` must be a non-negative integer"),
                "{bad}: {e}"
            );
        }
        // max-task-files
        for good in [1, 3, 20] {
            assert_eq!(ok(&format!("max-task-files = {good}")).max_task_files, good);
        }
        for bad in [
            "max-task-files = 0",
            "max-task-files = 21",
            "max-task-files = -1",
            "max-task-files = \"3\"",
            "max-task-files = 1.5",
            "max-task-files = true",
        ] {
            let e = err(bad);
            assert!(
                e.contains("`change.max-task-files` must be an integer from 1 to 20"),
                "{bad}: {e}"
            );
        }
        // high-risk-paths
        assert_eq!(
            ok("high-risk-paths = [\"src/api/**\", \"./db/*.sql\"]").high_risk_paths,
            ["src/api/**", "db/*.sql"]
        );
        assert!(ok("high-risk-paths = []").high_risk_paths.is_empty());
        // shared-paths: the same rules, with its own key in the message.
        assert!(ok("shared-paths = []").shared_paths.is_empty());
        assert_eq!(
            ok("shared-paths = [\"./docs/roadmap.md\"]").shared_paths,
            ["docs/roadmap.md"]
        );
        let e = err("shared-paths = [\"\"]");
        assert!(
            e.contains("`change.shared-paths`") && e.contains("is empty"),
            "{e}"
        );
        for (bad, want) in [
            ("high-risk-paths = [\"\"]", "is empty"),
            ("high-risk-paths = [\"/abs/**\"]", "relative path"),
            ("high-risk-paths = [\"a\\\\b\"]", "relative path"),
            ("high-risk-paths = [\"../up/**\"]", "`.` or `..` segment"),
            ("high-risk-paths = [\"a/**\", \"./a/**\"]", "more than once"),
            ("high-risk-paths = [1]", "must hold strings"),
            ("high-risk-paths = \"src\"", "must be an array of strings"),
        ] {
            let e = err(bad);
            assert!(e.contains("`change.high-risk-paths`"), "{bad}: {e}");
            assert!(e.contains(want), "{bad}: {e}");
        }
        // watch-paths and large-change (ADR 0040): no key, no row.
        let c = ok("");
        assert!(c.watch_paths.is_empty());
        assert_eq!(c.large_change, None);
        assert_eq!(
            ok("watch-paths = [\"CONTRIBUTING.md\", \"./ci/**\"]").watch_paths,
            ["CONTRIBUTING.md", "ci/**"]
        );
        let e = err("watch-paths = [\"/abs\"]");
        assert!(
            e.contains("`change.watch-paths`") && e.contains("relative path"),
            "{e}"
        );
        assert_eq!(
            ok("large-change = { files = 100, lines = 10000 }").large_change,
            Some(LargeChange {
                files: 100,
                lines: 10000
            })
        );
        assert_eq!(
            ok("large-change = { lines = 1, files = 1000000 }").large_change,
            Some(LargeChange {
                files: 1_000_000,
                lines: 1
            })
        );
        for bad in [
            "large-change = { files = 0, lines = 10 }",
            "large-change = { files = 10, lines = 1000001 }",
            "large-change = { files = 10 }",
            "large-change = { files = 10, lines = 10, extra = 1 }",
            "large-change = { files = \"10\", lines = 10 }",
            "large-change = { files = 1.5, lines = 10 }",
            "large-change = 100",
        ] {
            let e = err(bad);
            assert!(
                e.contains(
                    "`change.large-change` must be `{ files = <n>, lines = <n> }`, with integers from 1 to 1000000"
                ),
                "{bad}: {e}"
            );
        }
        // high-risk-layers: the default graph has both layers of the default.
        let layers = "[layers.rules]\ntypes = [\"rule\"]\n[layers.other]\ntypes = [\"decision\"]\n";
        let c = with("", &format!("{layers}{}", table(""))).unwrap();
        // The default names only the layers that exist: `rules` here.
        assert_eq!(c.high_risk_layers, ["rules"]);
        let c = with("", &table("")).unwrap();
        assert_eq!(c.high_risk_layers, ["interfaces", "rules"]);
        let c = with(
            "",
            &format!("{layers}{}", table("high-risk-layers = [\"other\"]")),
        )
        .unwrap();
        assert_eq!(c.high_risk_layers, ["other"]);
        assert!(ok("high-risk-layers = []").high_risk_layers.is_empty());
        let e = with(
            "",
            &format!("{layers}{}", table("high-risk-layers = [\"nope\"]")),
        )
        .unwrap_err();
        assert!(
            e.contains("`change.high-risk-layers`: `nope` is not a layer of the graph"),
            "{e}"
        );
        assert!(e.contains("rules, other"), "{e}");
        let e = err("high-risk-layers = [\"rules\", \"rules\"]");
        assert!(e.contains("lists `rules` more than once"), "{e}");
        assert!(err("high-risk-layers = 3").contains("must be an array of strings"));
        // A project with no `[change]` table has the default layers of the
        // graph.
        let c = with("", layers).unwrap();
        assert_eq!(c.high_risk_layers, ["rules"]);
    }

    #[test]
    fn the_new_codes_follow_the_profile_table_and_the_new_groups() {
        use Severity::{Error as E, Warning as W};
        let by = |profile: &str, code: Code| {
            let c = with(
                &format!("profile = \"{profile}\""),
                "[change]\npolicy = \"three-class\"\n",
            )
            .unwrap();
            c.severity(code, Some(0))
        };
        for code in [
            Code::LinkDirection,
            Code::LayerLimit,
            Code::HistoryInRequirements,
            Code::TermForbidden,
            Code::AlwaysLayerEmpty,
        ] {
            assert_eq!(by("lite", code), None, "{}", code.code());
            assert_eq!(by("standard", code), Some(W), "{}", code.code());
            assert_eq!(by("strict", code), Some(W), "{}", code.code());
        }
        // SD906 is a warning in `standard` and `strict`, and off in `lite`.
        assert_eq!(by("lite", Code::FinishedFolderNamed), None);
        assert_eq!(by("standard", Code::FinishedFolderNamed), Some(W));
        assert_eq!(by("strict", Code::FinishedFolderNamed), Some(W));
        assert_eq!(by("lite", Code::TruthChangedWithoutChange), None);
        assert_eq!(by("standard", Code::TruthChangedWithoutChange), Some(W));
        assert_eq!(by("strict", Code::TruthChangedWithoutChange), Some(E));
        for (code, name) in [
            (Code::LinkDirection, "link-direction"),
            (Code::LayerLimit, "layer-limit"),
            (Code::HistoryInRequirements, "history-in-requirements"),
            (Code::TermForbidden, "term-forbidden"),
            (Code::AlwaysLayerEmpty, "always-layer-empty"),
            (
                Code::TruthChangedWithoutChange,
                "truth-changed-without-change",
            ),
            (Code::QuestionOpen, "question-open"),
            (Code::TaskIncomplete, "task-incomplete"),
            (Code::TaskTooLarge, "task-too-large"),
            (Code::CheckboxMissing, "checkbox-missing"),
            (Code::FinishedFolderNamed, "finished-folder-named"),
        ] {
            assert_eq!(code.name(), name);
            assert_eq!(Code::from_code(code.code()), Some(code));
        }
        // The group `layers` holds SD901 to SD904 and SD907. The group `changes` holds
        // SD905, SD906 and SD910 to SD926.
        let c = with(
            "profile = \"lite\"\n[rules]\nlayers = \"error\"\nchanges = \"warning\"\nSD902 = \"off\"",
            "[change]\npolicy = \"two-class\"\n",
        )
        .unwrap();
        assert_eq!(c.severity(Code::LinkDirection, Some(0)), Some(E));
        assert_eq!(c.severity(Code::LayerLimit, Some(0)), None);
        assert_eq!(c.severity(Code::TermForbidden, Some(0)), Some(E));
        assert_eq!(
            c.severity(Code::TruthChangedWithoutChange, Some(0)),
            Some(W)
        );
    }

    #[test]
    fn the_profile_rows_of_the_report_codes() {
        use Severity::{Error as E, Warning as W};
        // The design table of D1: code, lite, standard, strict. Each code is in
        // the group `reports` and in no other group.
        let rows = [
            (Code::ReportMissing, None, Some(E), Some(E)),
            (Code::ReportStale, None, Some(E), Some(E)),
            (Code::ReportUnreadable, None, Some(E), Some(E)),
            (Code::RequirementUnproven, None, Some(W), Some(E)),
            (Code::ChangeUnproven, None, Some(E), Some(E)),
            (Code::ReportReused, None, Some(W), Some(W)),
        ];
        for (code, lite, standard, strict) in rows {
            for (profile, want) in [("lite", lite), ("standard", standard), ("strict", strict)] {
                let c = with(&format!("profile = \"{profile}\""), "").unwrap();
                assert_eq!(c.severity(code, None), want, "{} {profile}", code.code());
            }
            let groups: Vec<&str> = GROUPS
                .iter()
                .filter(|g| g.1.contains(&code.code()))
                .map(|g| g.0)
                .collect();
            assert_eq!(groups, ["reports"], "{}", code.code());
        }
        // SD613 to SD617, SD621 (its row has a test of its own), SD622, SD623,
        // SD624 (its row has a test of its own), SD626 and SD944.
        assert_eq!(Code::REPORT_CODES.len(), 11);
    }

    #[test]
    fn the_profile_row_of_sd624_is_an_error_where_sd616_is_a_warning() {
        use Severity::{Error as E, Warning as W};
        // Design 0.8.2, `gate-holes`: off in `lite`, an error in `standard` and
        // `strict`. The definition is a warning, as for each code from SD600.
        let code = Code::from_code("SD624").expect("the code SD624 exists");
        assert_eq!(code.name(), "requirement-failed");
        assert_eq!(code.severity(), W);
        assert!(!code.is_state());
        assert!(Code::REPORT_CODES.contains(&code));
        for (profile, want) in [("lite", None), ("standard", Some(E)), ("strict", Some(E))] {
            let c = with(&format!("profile = \"{profile}\""), "").unwrap();
            assert_eq!(c.severity(code, None), want, "{profile}");
        }
        let groups: Vec<&str> = GROUPS
            .iter()
            .filter(|g| g.1.contains(&"SD624"))
            .map(|g| g.0)
            .collect();
        assert_eq!(groups, ["reports"]);
        // A rule for the group or for the code sets it down. SD616 stays.
        for rule in ["reports = \"warning\"", "SD624 = \"warning\""] {
            let c = with("profile = \"standard\"", &format!("[rules]\n{rule}\n")).unwrap();
            assert_eq!(c.severity(code, None), Some(W), "{rule}");
            assert_eq!(c.severity(Code::RequirementUnproven, None), Some(W));
        }
        let c = with("profile = \"standard\"", "[rules]\nSD624 = \"off\"\n").unwrap();
        assert_eq!(c.severity(code, None), None);
        // A rule for the group `evidence` does not change it.
        let c = with("profile = \"standard\"", "[rules]\nevidence = \"off\"\n").unwrap();
        assert_eq!(c.severity(code, None), Some(E));
    }

    #[test]
    fn the_profile_row_of_sd621_is_in_the_group_reports() {
        use Severity::{Error as E, Warning as W};
        // Design 0.8.1, D82: off in `lite`, a warning in `standard`, an error in
        // `strict`. It is in the group `reports` and in no other group.
        let code = Code::from_code("SD621").expect("the code SD621 exists");
        for (profile, want) in [("lite", None), ("standard", Some(W)), ("strict", Some(E))] {
            let c = with(&format!("profile = \"{profile}\""), "").unwrap();
            assert_eq!(c.severity(code, None), want, "{profile}");
        }
        let groups: Vec<&str> = GROUPS
            .iter()
            .filter(|g| g.1.contains(&"SD621"))
            .map(|g| g.0)
            .collect();
        assert_eq!(groups, ["reports"]);
        assert!(Code::REPORT_CODES.contains(&code));
        // A rule for the group sets it, and a rule for the code sets it alone.
        let c = with("profile = \"strict\"", "[rules]\nreports = \"off\"\n").unwrap();
        assert_eq!(c.severity(code, None), None);
        let c = with("profile = \"strict\"", "[rules]\nSD621 = \"warning\"\n").unwrap();
        assert_eq!(c.severity(code, None), Some(W));
        assert_eq!(c.severity(Code::RequirementUnproven, None), Some(E));
    }

    #[test]
    fn the_profile_rows_of_sd623_sd626_sd944_and_sd649_are_in_their_groups() {
        use Severity::{Error as E, Warning as W};
        // Design 0.8.2, D106 and item 4: off in `lite`, a warning in the 2 other
        // profiles. SD623 is in the group `reports` and SD649 in the group
        // `rollup`, each in no other group.
        for (name, group) in [
            ("SD623", "reports"),
            ("SD626", "reports"),
            ("SD944", "reports"),
            ("SD649", "rollup"),
        ] {
            let code = Code::from_code(name).unwrap_or_else(|| panic!("the code {name} exists"));
            assert_eq!(code.severity(), W, "{name}");
            for (profile, want) in [("lite", None), ("standard", Some(W)), ("strict", Some(W))] {
                let c = with(&format!("profile = \"{profile}\""), "").unwrap();
                assert_eq!(c.severity(code, None), want, "{name} {profile}");
            }
            let groups: Vec<&str> = GROUPS
                .iter()
                .filter(|g| g.1.contains(&name))
                .map(|g| g.0)
                .collect();
            assert_eq!(groups, [group], "{name}");
            assert_eq!(
                Code::REPORT_CODES.contains(&code),
                group == "reports",
                "{name}"
            );
            // A rule for the group sets it, and a rule for the code wins.
            let c = with(
                "profile = \"lite\"",
                &format!("[rules]\n{group} = \"warning\"\n"),
            )
            .unwrap();
            assert_eq!(c.severity(code, None), Some(W), "{name}");
            let c = with(
                "profile = \"strict\"",
                &format!("[rules]\n{name} = \"error\"\n"),
            )
            .unwrap();
            assert_eq!(c.severity(code, None), Some(E), "{name}");
            let c = with(
                "profile = \"strict\"",
                &format!("[rules]\n{group} = \"off\"\n"),
            )
            .unwrap();
            assert_eq!(c.severity(code, None), None, "{name}");
        }
    }

    #[test]
    fn a_rule_for_a_code_or_its_group_is_told_from_the_default_of_the_profile() {
        use Severity::{Error as E, Warning as W};
        let code = Code::CaseBoundByName;
        let c = with("profile = \"strict\"", "").unwrap();
        assert_eq!(c.setting(code, None), Setting::Default(Profile::Strict));
        assert_eq!(c.setting(code, Some(0)), Setting::Default(Profile::Strict));
        // A rule for the code, for its group, and one that turns it off.
        for (rules, want) in [
            ("SD621 = \"error\"", Some(E)),
            ("reports = \"warning\"", Some(W)),
            ("reports = \"off\"", None),
        ] {
            let c = with("profile = \"strict\"", &format!("[rules]\n{rules}\n")).unwrap();
            assert_eq!(c.setting(code, None), Setting::Rule(want), "{rules}");
            assert_eq!(c.setting(code, Some(0)), Setting::Rule(want), "{rules}");
            // The rules of a root come before `[rules]`.
            let c = with(
                "profile = \"strict\"",
                &format!("rules = {{ {rules} }}\n[rules]\nSD621 = \"off\"\n"),
            )
            .unwrap();
            assert_eq!(c.setting(code, Some(0)), Setting::Rule(want), "{rules}");
            assert_eq!(c.setting(code, None), Setting::Rule(None), "{rules}");
        }
        // A rule for another code or group is no rule for this one.
        let c = with(
            "profile = \"strict\"",
            "[rules]\nSD616 = \"warning\"\nlint = \"off\"\n",
        )
        .unwrap();
        assert_eq!(c.setting(code, None), Setting::Default(Profile::Strict));
        // The profile of a root comes before the one of the project.
        let c = with("profile = \"standard\"", "profile = \"strict\"\n").unwrap();
        assert_eq!(c.setting(code, Some(0)), Setting::Default(Profile::Strict));
        assert_eq!(c.setting(code, None), Setting::Default(Profile::Standard));
    }

    #[test]
    fn the_profile_rows_of_the_proof_codes() {
        use Severity::{Error as E, Warning as W};
        // The design table of D2: code, lite, standard, strict. Each code is in
        // the group `proof` and in no other group.
        let rows = [
            (Code::ProofOwed, None, Some(W), Some(W)),
            (Code::ProofOwedInvalid, None, Some(W), Some(E)),
            (Code::ProofNotReliable, None, Some(E), Some(E)),
        ];
        for (code, lite, standard, strict) in rows {
            for (profile, want) in [("lite", lite), ("standard", standard), ("strict", strict)] {
                let c = with(&format!("profile = \"{profile}\""), "").unwrap();
                assert_eq!(c.severity(code, None), want, "{} {profile}", code.code());
            }
            let groups: Vec<&str> = GROUPS
                .iter()
                .filter(|g| g.1.contains(&code.code()))
                .map(|g| g.0)
                .collect();
            assert_eq!(groups, ["proof"], "{}", code.code());
        }
        assert_eq!(Code::PROOF_CODES.len(), 3);
        // The group `evidence` of 0.7.1 and the group `reports` do not set them.
        for rule in [
            "evidence = \"error\"",
            "reports = \"error\"",
            "changes = \"error\"",
        ] {
            let c = with("profile = \"lite\"", &format!("[rules]\n{rule}\n")).unwrap();
            for code in Code::PROOF_CODES {
                assert_eq!(c.severity(*code, None), None, "{rule}");
            }
        }
        let c = with("profile = \"lite\"", "[rules]\nproof = \"warning\"\n").unwrap();
        for code in Code::PROOF_CODES {
            assert_eq!(c.severity(*code, None), Some(W));
        }
    }

    #[test]
    fn the_keys_of_the_proof_levels_have_defaults_and_checks() {
        let text = |ev: &str| {
            format!("spec-dna = \"0.1.0\"\n[evidence]\n{ev}\n[[roots]]\npath = \"docs\"\n")
        };
        let c = Config::parse(&text("")).unwrap();
        assert_eq!(c.evidence_reliable_runs, 3);
        assert_eq!(c.evidence_reliable_for, ReliableFor::None);
        let c = Config::parse(&text(
            "reports = [\"out/*.xml\"]\nreliable-runs = 20\nreliable-for = \"higher-risk\"",
        ))
        .unwrap();
        assert_eq!(c.evidence_reliable_runs, 20);
        assert_eq!(c.evidence_reliable_for, ReliableFor::HigherRisk);
        let c = Config::parse(&text("reports = [\"o/*\"]\nreliable-for = \"all\"")).unwrap();
        assert_eq!(c.evidence_reliable_for, ReliableFor::All);
        // The bounds of `reliable-runs`.
        for bad in ["1", "0", "21", "-1", "\"3\"", "3.5"] {
            let e = Config::parse(&text(&format!("reliable-runs = {bad}"))).unwrap_err();
            assert!(e.contains("evidence.reliable-runs"), "{bad}: {e}");
        }
        let c = Config::parse(&text("reliable-runs = 2")).unwrap();
        assert_eq!(c.evidence_reliable_runs, 2);
        // A value that is not in the list.
        for bad in ["\"sometimes\"", "\"All\"", "true"] {
            let e = Config::parse(&text(&format!("reports = [\"o/*\"]\nreliable-for = {bad}")))
                .unwrap_err();
            assert!(e.contains("evidence.reliable-for"), "{bad}: {e}");
        }
        // `reliable-for` other than `none` needs `reports` (design 0.8.0, D2).
        let want = "[evidence] reliable-for needs [evidence] reports: set reports, or set reliable-for = \"none\"";
        for ev in [
            "reliable-for = \"higher-risk\"",
            "reliable-for = \"all\"\nreports = []",
        ] {
            assert_eq!(Config::parse(&text(ev)).unwrap_err(), want, "{ev}");
        }
        assert!(Config::parse(&text("reliable-for = \"none\"")).is_ok());
    }

    #[test]
    fn the_profile_rows_of_the_acceptance_codes() {
        use Severity::Error as E;
        // The design table of D3: lite off, standard error, strict error. Each
        // code is in the group `acceptance` and in no other group. The rows need
        // a change policy: with none, the group is off.
        let codes = [
            Code::AcceptanceMissing,
            Code::AcceptanceInvalid,
            Code::AcceptanceStale,
            Code::AcceptanceRejected,
            Code::SelfAccepted,
            Code::RecordCommitInvalid,
            Code::AcceptorMissing,
            Code::AckMissing,
            Code::RecordEdited,
        ];
        let change = "[change]\npolicy = \"three-class\"\n";
        for code in codes {
            for (profile, want) in [("lite", None), ("standard", Some(E)), ("strict", Some(E))] {
                let c = with(&format!("profile = \"{profile}\""), change).unwrap();
                assert_eq!(c.severity(code, None), want, "{} {profile}", code.code());
                assert_eq!(c.is_off(code), want.is_none());
            }
            let groups: Vec<&str> = GROUPS
                .iter()
                .filter(|g| g.1.contains(&code.code()))
                .map(|g| g.0)
                .collect();
            assert_eq!(groups, ["acceptance"], "{}", code.code());
        }
        // A rule for the group `changes` of 0.7.1 does not change them, and a
        // rule for the group `acceptance` does, also in `lite`.
        let c = with(
            "profile = \"lite\"",
            &format!("{change}[rules]\nchanges = \"error\"\nevidence = \"error\"\n"),
        )
        .unwrap();
        for code in codes {
            assert_eq!(c.severity(code, None), None, "{}", code.code());
        }
        let c = with(
            "profile = \"lite\"",
            &format!("{change}[rules]\nacceptance = \"warning\"\n"),
        )
        .unwrap();
        for code in codes {
            assert_eq!(c.severity(code, None), Some(Severity::Warning));
        }
        let c = with(
            "profile = \"lite\"",
            &format!("{change}[rules]\nSD928 = \"error\"\n"),
        )
        .unwrap();
        assert_eq!(c.severity(Code::AcceptanceInvalid, None), Some(E));
        assert_eq!(c.severity(Code::AcceptanceStale, None), None);
        let c = with(
            "profile = \"standard\"",
            &format!("{change}[rules]\nacceptance = \"off\"\n"),
        )
        .unwrap();
        for code in codes {
            assert!(c.is_off(code), "{}", code.code());
        }
    }

    #[test]
    fn the_policy_none_turns_off_the_acceptance_group_before_the_rules() {
        for change in ["", "[change]\npolicy = \"none\"\n"] {
            for rules in ["", "[rules]\nacceptance = \"error\"\nSD927 = \"error\"\n"] {
                let text = format!(
                    "spec-dna = \"0.1.0\"\nprofile = \"strict\"\n{change}{rules}[[roots]]\npath = \"docs\"\nrules = {{ acceptance = \"error\", SD928 = \"error\" }}\n"
                );
                let c = Config::parse(&text).unwrap();
                for code in [
                    Code::AcceptanceMissing,
                    Code::AcceptanceInvalid,
                    Code::RecordEdited,
                ] {
                    assert_eq!(c.severity(code, Some(0)), None, "{change:?} {rules:?}");
                    assert_eq!(c.severity(code, None), None);
                    assert!(c.is_off(code));
                }
            }
        }
    }

    #[test]
    fn a_repeated_deviation_id_in_an_early_plan_is_a_warning_of_the_group_acceptance() {
        use Severity::Warning as W;
        let change = "[change]\npolicy = \"three-class\"\n";
        let code = Code::DeviationIdRepeated;
        assert_eq!((code.code(), code.severity()), ("SD942", W));
        for (profile, want) in [("lite", None), ("standard", Some(W)), ("strict", Some(W))] {
            let c = with(&format!("profile = \"{profile}\""), change).unwrap();
            assert_eq!(c.severity(code, None), want, "{profile}");
        }
        let groups: Vec<&str> = GROUPS
            .iter()
            .filter(|g| g.1.contains(&code.code()))
            .map(|g| g.0)
            .collect();
        assert_eq!(groups, ["acceptance"]);
        // The policy `none` turns the group off before the rules.
        let c = with("profile = \"standard\"\n[rules]\nSD942 = \"error\"\n", "").unwrap();
        assert!(c.is_off(code));
    }

    #[test]
    fn the_codes_of_the_invariants_and_the_deviations_have_the_design_rows() {
        use Severity::Error as E;
        let change = "[change]\npolicy = \"three-class\"\n";
        let keyed = "[change]\npolicy = \"three-class\"\ninvariants = true\n";
        let all = [
            Code::InvariantInvalid,
            Code::InvariantStale,
            Code::RecordIncomplete,
            Code::DeviationInvalid,
            Code::DeviationUnresolved,
        ];
        for code in all {
            let groups: Vec<&str> = GROUPS
                .iter()
                .filter(|g| g.1.contains(&code.code()))
                .map(|g| g.0)
                .collect();
            assert_eq!(groups, ["acceptance"], "{}", code.code());
            for (profile, want) in [("lite", None), ("standard", Some(E)), ("strict", Some(E))] {
                // SD936 and SD937 run only with the key.
                let keyless = matches!(code, Code::InvariantInvalid | Code::InvariantStale);
                let c = with(&format!("profile = \"{profile}\""), change).unwrap();
                let w = if keyless { None } else { want };
                assert_eq!(c.severity(code, None), w, "{} {profile}", code.code());
                let c = with(&format!("profile = \"{profile}\""), keyed).unwrap();
                assert_eq!(
                    c.severity(code, None),
                    want,
                    "{} {profile} key",
                    code.code()
                );
            }
        }
        // A rule for the group does not turn SD936 on without the key, and a rule
        // for the group turns the other codes on in `lite`.
        let c = with(
            "profile = \"lite\"",
            &format!("{change}[rules]\nacceptance = \"warning\"\n"),
        )
        .unwrap();
        assert_eq!(c.severity(Code::InvariantInvalid, None), None);
        assert_eq!(
            c.severity(Code::DeviationInvalid, None),
            Some(Severity::Warning)
        );
        let c = with(
            "profile = \"lite\"",
            &format!("{keyed}[rules]\nSD937 = \"warning\"\n"),
        )
        .unwrap();
        assert_eq!(
            c.severity(Code::InvariantStale, None),
            Some(Severity::Warning)
        );
        assert_eq!(c.severity(Code::InvariantInvalid, None), None);
    }

    #[test]
    fn the_key_invariants_is_a_boolean_that_defaults_to_false() {
        let text = |keys: &str| format!("[change]\npolicy = \"three-class\"\n{keys}\n");
        assert!(!with("", &text("")).unwrap().change_invariants);
        assert!(
            with("", &text("invariants = true"))
                .unwrap()
                .change_invariants
        );
        assert!(
            !with("", &text("invariants = false"))
                .unwrap()
                .change_invariants
        );
        for bad in ["1", "\"true\"", "[]"] {
            let e = with("", &text(&format!("invariants = {bad}"))).unwrap_err();
            assert!(e.contains("`change.invariants` must be a boolean"), "{e}");
        }
    }

    #[test]
    fn the_key_higher_risk_acceptors_has_a_default_and_bounds() {
        let text = |keys: &str| format!("[change]\npolicy = \"three-class\"\n{keys}\n");
        let c = with("", &text("")).unwrap();
        assert_eq!(c.higher_risk_acceptors, 1);
        for n in 1..=3 {
            let c = with("", &text(&format!("higher-risk-acceptors = {n}"))).unwrap();
            assert_eq!(c.higher_risk_acceptors, n);
        }
        for bad in ["0", "4", "-1", "\"2\"", "1.5", "true"] {
            let e = with("", &text(&format!("higher-risk-acceptors = {bad}"))).unwrap_err();
            assert!(e.contains("change.higher-risk-acceptors"), "{bad}: {e}");
        }
        // No table: the default.
        assert_eq!(with("", "").unwrap().higher_risk_acceptors, 1);
    }

    #[test]
    fn the_key_max_record_bytes_has_a_default_and_bounds() {
        let text = |keys: &str| format!("[change]\npolicy = \"three-class\"\n{keys}\n");
        assert_eq!(with("", &text("")).unwrap().max_record_bytes, 16_384);
        for n in [16_384, 32_768, 65_536] {
            let c = with("", &text(&format!("max-record-bytes = {n}"))).unwrap();
            assert_eq!(c.max_record_bytes, n);
        }
        for bad in ["16383", "65537", "0", "\"32768\"", "1.5"] {
            let e = with("", &text(&format!("max-record-bytes = {bad}"))).unwrap_err();
            assert_eq!(
                e, "`change.max-record-bytes` must be an integer from 16384 to 65536",
                "{bad}"
            );
        }
    }

    /// `[change] acceptance-for` (design 0.8.0, D70 and ADR 0032): 3 values, and
    /// the default follows the profile at run time. The file keeps `None` for an
    /// absent key, so `init` writes nothing and a profile change moves the default.
    #[test]
    fn the_key_acceptance_for_takes_3_values_and_defaults_by_profile() {
        use AcceptanceFor::{All, HigherRisk, None as Nothing};
        let text = |keys: &str| format!("[change]\npolicy = \"three-class\"\n{keys}\n");
        for (profile, want) in [
            ("lite", HigherRisk),
            ("standard", HigherRisk),
            ("strict", All),
        ] {
            let head = format!("profile = \"{profile}\"");
            let c = with(&head, &text("")).unwrap();
            assert_eq!(c.change_acceptance_for, None, "{profile}");
            assert_eq!(c.acceptance_for(), want, "{profile}");
            // A key in the file replaces the default of the profile.
            for (v, key) in [("none", Nothing), ("higher-risk", HigherRisk), ("all", All)] {
                let c = with(&head, &text(&format!("acceptance-for = \"{v}\""))).unwrap();
                assert_eq!(c.change_acceptance_for, Some(key), "{profile} {v}");
                assert_eq!(c.acceptance_for(), key, "{profile} {v}");
            }
        }
        assert_eq!(with("", "").unwrap().acceptance_for(), HigherRisk);
        for bad in ["\"routine\"", "\"\"", "\"All\""] {
            let e = with("", &text(&format!("acceptance-for = {bad}"))).unwrap_err();
            assert!(e.contains("`change.acceptance-for` must be"), "{bad}: {e}");
            assert!(
                e.contains("\"none\"") && e.contains("\"higher-risk\""),
                "{e}"
            );
        }
        for bad in ["true", "1"] {
            let e = with("", &text(&format!("acceptance-for = {bad}"))).unwrap_err();
            assert!(e.contains("`change.acceptance-for` must be"), "{bad}: {e}");
        }
    }

    /// The order of the 3 values is the order of the strictness: the need reads the
    /// stricter of the head and the base (D70 item 6).
    #[test]
    fn acceptance_for_orders_none_below_higher_risk_below_all() {
        use AcceptanceFor::{All, HigherRisk, None as Nothing};
        assert!(Nothing < HigherRisk && HigherRisk < All);
        assert_eq!(HigherRisk.max(All), All);
        assert_eq!(Nothing.max(HigherRisk), HigherRisk);
    }

    #[test]
    fn the_roll_up_codes_have_their_profile_rows_and_their_group() {
        use Severity::{Error as E, Warning as W};
        type Sev = Option<Severity>;
        // Design 0.8.0, D52: code, lite, standard, strict. The codes are off in
        // `lite`, and a stale summary is an error in the 2 other profiles.
        let rows: [(Code, &str, Sev, Sev, Sev); 8] = [
            (Code::SummaryStale, "SD641", None, Some(E), Some(E)),
            (Code::SummaryIncomplete, "SD642", None, Some(E), Some(E)),
            (Code::PinInvalid, "SD643", None, Some(E), Some(E)),
            (Code::SummaryNoArea, "SD644", None, Some(E), Some(E)),
            (Code::SummaryRepinned, "SD645", None, Some(W), Some(W)),
            // Design 0.8.1, D84, and ADR 0017 of 2026-11-25 for `strict`.
            (Code::SummaryRestsOnNothing, "SD646", None, Some(W), Some(W)),
            (Code::SummaryNoteChanged, "SD647", None, Some(W), Some(W)),
            // ADR 0035, amendment of 2026-11-29.
            (
                Code::SummaryAppliesToUnmatched,
                "SD648",
                None,
                Some(W),
                Some(W),
            ),
        ];
        for (code, name, lite, standard, strict) in rows {
            assert_eq!(code.code(), name);
            // The default of a code is a warning (P6).
            assert_eq!(code.severity(), Severity::Warning, "{name}");
            for (profile, want) in [("lite", lite), ("standard", standard), ("strict", strict)] {
                let c = with(&format!("profile = \"{profile}\""), "").unwrap();
                assert_eq!(c.severity(code, Some(0)), want, "{name} {profile}");
            }
            let groups: Vec<&str> = GROUPS
                .iter()
                .filter(|g| g.1.contains(&name))
                .map(|g| g.0)
                .collect();
            assert_eq!(groups, ["rollup"], "{name}");
            // A rule for the group sets the code, and a rule for the code
            // wins over the group.
            let c = with("profile = \"lite\"\n[rules]\nrollup = \"error\"", "").unwrap();
            assert_eq!(c.severity(code, Some(0)), Some(E), "{name}");
            let c = with("profile = \"standard\"\n[rules]\nrollup = \"off\"\n", "").unwrap();
            assert_eq!(c.severity(code, Some(0)), None, "{name}");
        }
        // The group `budgets` of 0.7.1 does not change the codes.
        let c = with("profile = \"standard\"\n[rules]\nbudgets = \"off\"\n", "").unwrap();
        assert_eq!(c.severity(Code::SummaryStale, Some(0)), Some(E));
        // The type has the budget of a rule.
        assert_eq!(
            DEFAULT_BUDGETS[DocType::Summary as usize],
            DEFAULT_BUDGETS[DocType::Rule as usize]
        );
    }

    #[test]
    fn the_area_budget_codes_have_their_profile_rows_and_their_own_group() {
        use Severity::{Error as E, Warning as W};
        type Sev = Option<Severity>;
        // Design 0.8.0, D55: code, lite, standard, strict. Off in `lite`.
        let rows: [(Code, &str, Sev, Sev, Sev); 3] = [
            (Code::AreaBudgetSoft, "SD705", None, Some(W), Some(E)),
            (Code::AreaBudgetHard, "SD706", None, Some(E), Some(E)),
            (Code::AreaBudgetHardKept, "SD707", None, Some(W), Some(E)),
        ];
        for (code, name, lite, standard, strict) in rows {
            assert_eq!(code.code(), name);
            // The default of a code is a warning (P6).
            assert_eq!(code.severity(), Severity::Warning, "{name}");
            for (profile, want) in [("lite", lite), ("standard", standard), ("strict", strict)] {
                let c = with(&format!("profile = \"{profile}\""), "").unwrap();
                assert_eq!(c.severity(code, Some(0)), want, "{name} {profile}");
            }
            let groups: Vec<&str> = GROUPS
                .iter()
                .filter(|g| g.1.contains(&name))
                .map(|g| g.0)
                .collect();
            assert_eq!(groups, ["area-budget"], "{name}");
            // The group sets the code, and a rule for the code wins.
            let c = with("profile = \"lite\"\n[rules]\narea-budget = \"error\"", "").unwrap();
            assert_eq!(c.severity(code, Some(0)), Some(E), "{name}");
            let c = with(
                "profile = \"standard\"\n[rules]\narea-budget = \"off\"\n",
                "",
            )
            .unwrap();
            assert_eq!(c.severity(code, Some(0)), None, "{name}");
            let c = with(
                &format!(
                    "profile = \"standard\"\n[rules]\narea-budget = \"off\"\n{name} = \"warning\"\n"
                ),
                "",
            )
            .unwrap();
            assert_eq!(c.severity(code, Some(0)), Some(W), "{name}");
            // The group `budgets` of 0.7.1 does not change the codes, and
            // the group `area-budget` does not change the codes of `budgets`.
            let c = with("profile = \"standard\"\n[rules]\nbudgets = \"off\"\n", "").unwrap();
            assert_eq!(c.severity(code, Some(0)), standard, "{name}");
        }
        let c = with(
            "profile = \"standard\"\n[rules]\narea-budget = \"off\"\n",
            "",
        )
        .unwrap();
        assert_eq!(c.severity(Code::BudgetHard, Some(0)), Some(E));
    }

    #[test]
    fn budgets_amendment_growth_is_optional() {
        assert_eq!(with("", "").unwrap().amendment_growth, None);
        let c = with("[budgets]\namendment-growth = 4000\n", "").unwrap();
        assert_eq!(c.amendment_growth, Some(4000));
        assert_eq!(c.growth, DEFAULT_GROWTH);
        let e = with("[budgets]\namendment-growth = -1\n", "").unwrap_err();
        assert!(e.contains("budgets.amendment-growth"), "{e}");
    }

    #[test]
    fn only_the_entry_of_the_code_is_an_explicit_error() {
        let code = Code::BudgetHardKept;
        let explicit = |root: &str, top: &str| {
            with(
                "profile = \"strict\"",
                &format!("rules = {{ {root} }}\n[rules]\n{top}\n"),
            )
            .unwrap()
            .explicit_error(code, Some(0))
        };
        for (root, top, want) in [
            ("", "", false),
            ("", "SD704 = \"error\"", true),
            ("", "SD704 = \"warning\"", false),
            ("", "budgets = \"error\"", false),
            ("", "budgets = \"error\"\nSD704 = \"error\"", true),
            ("SD704 = \"error\"", "SD704 = \"off\"", true),
            ("SD704 = \"off\"", "SD704 = \"error\"", false),
            // A rule of the root for the group comes before a top rule.
            ("budgets = \"error\"", "SD704 = \"error\"", false),
            ("SD702 = \"error\"", "SD704 = \"error\"", true),
        ] {
            assert_eq!(explicit(root, top), want, "{root} | {top}");
        }
    }

    #[test]
    fn the_table_budgets_area_is_read_and_checked() {
        // No table: no area budget (P5).
        assert_eq!(with("", "").unwrap().area_budget, None);
        assert_eq!(
            with("[budgets.requirements]\nsoft = 1\nhard = 2\n", "")
                .unwrap()
                .area_budget,
            None
        );
        let area = |keys: &str| with(&format!("[budgets.area]\n{keys}"), "");
        assert_eq!(
            area("soft = 60000\nhard = 120000\n").unwrap().area_budget,
            Some((60_000, 120_000))
        );
        // A missing field is 0: that budget is off. An empty table has none.
        assert_eq!(area("hard = 300\n").unwrap().area_budget, Some((0, 300)));
        assert_eq!(area("soft = 300\n").unwrap().area_budget, Some((300, 0)));
        assert_eq!(area("").unwrap().area_budget, Some((0, 0)));
        // The table does not touch the budget of a type.
        let c = area("hard = 300\n").unwrap();
        assert_eq!(c.budgets, DEFAULT_BUDGETS);
        let e = area("soft = 300\nhard = 200\n").unwrap_err();
        assert!(e.contains("`budgets.area`") && e.contains("below"), "{e}");
        let e = area("hard = \"big\"\n").unwrap_err();
        assert!(e.contains("budgets.area.hard"), "{e}");
        let e = area("limit = 5\n").unwrap_err();
        assert!(e.contains("budgets.area.limit"), "{e}");
        let e = with("[budgets]\narea = 5\n", "").unwrap_err();
        assert!(e.contains("`budgets.area` must be a table"), "{e}");
    }

    #[test]
    fn the_profile_rows_of_the_change_codes() {
        use Severity::{Error as E, Warning as W};
        // The design table: code, lite, standard, strict.
        type Sev = Option<Severity>;
        let rows: [(Code, Sev, Sev, Sev); 16] = [
            (Code::FanOut, None, Some(W), Some(W)),
            (Code::GateApprovalMissing, Some(W), Some(E), Some(E)),
            (Code::ChangeStale, None, Some(W), Some(W)),
            (Code::StartedLimit, None, Some(W), Some(E)),
            (Code::OutsidePlan, None, Some(W), Some(W)),
            (Code::DeltaInvalid, Some(W), Some(E), Some(E)),
            (Code::FinishIncomplete, Some(W), Some(E), Some(E)),
            (Code::DeltaEvidenceMissing, Some(W), Some(E), Some(E)),
            (Code::ClassTooLow, None, Some(W), Some(E)),
            (Code::ConcernOpen, Some(W), Some(E), Some(E)),
            (Code::QuestionOpen, Some(W), Some(E), Some(E)),
            (Code::DecisionNeededUnaccepted, Some(W), Some(E), Some(E)),
            (Code::IncidentEvalMissing, None, Some(W), Some(W)),
            (Code::TaskIncomplete, None, Some(W), Some(E)),
            (Code::TaskTooLarge, None, Some(W), Some(E)),
            (Code::CheckboxMissing, None, Some(W), Some(E)),
        ];
        for (code, lite, standard, strict) in rows {
            for (profile, want) in [("lite", lite), ("standard", standard), ("strict", strict)] {
                let c = with(
                    &format!("profile = \"{profile}\""),
                    "[change]\npolicy = \"three-class\"\n",
                )
                .unwrap();
                assert_eq!(c.severity(code, Some(0)), want, "{} {profile}", code.code());
                assert_eq!(c.severity(code, None), want, "{} {profile}", code.code());
            }
            assert!(
                GROUPS
                    .iter()
                    .any(|g| g.0 == "changes" && g.1.contains(&code.code()))
            );
        }
        // SD918 (step 4) is in the group `changes`, and it needs `[evals]`.
        assert_eq!(Code::from_code("SD918"), Some(Code::IncidentEvalMissing));
        assert_eq!(Code::IncidentEvalMissing.name(), "incident-eval-missing");
        // SD506 (step 4) is in no group, and it keeps its severity in each
        // profile.
        assert_eq!(Code::from_code("SD506"), Some(Code::EvalsInvalid));
        assert_eq!(Code::EvalsInvalid.name(), "evals-invalid");
        assert!(!GROUPS.iter().any(|g| g.1.contains(&"SD506")));
        for profile in ["lite", "standard", "strict"] {
            let c = with(&format!("profile = \"{profile}\""), "").unwrap();
            assert_eq!(
                c.severity(Code::EvalsInvalid, Some(0)),
                Some(E),
                "{profile}"
            );
        }
        // SD911 is a state code: it is never new against the base (K4).
        assert!(Code::ChangeStale.is_state());
        assert!(!Code::GateApprovalMissing.is_state());
        assert!(!Code::TruthChangedWithoutChange.is_state());
        assert_eq!(Code::ChangeStale.name(), "change-stale");
        assert_eq!(Code::GateApprovalMissing.name(), "gate-approval-missing");
    }

    #[test]
    fn sd910_follows_the_gate_the_profile_and_the_rules() {
        use Severity::{Error as E, Warning as W};
        // The expected severity by the order of the design: the policy, the
        // rules, the gate, the profile.
        let profile_col = |p: &str| match p {
            "lite" => Some(W),
            _ => Some(E),
        };
        let gate_col = |g: &str| match g {
            "block" => Some(E),
            "warn" => Some(W),
            "off" => None,
            _ => unreachable!(),
        };
        // The rule text, the rule that SD910 gets, the rule that another code
        // of the group `changes` gets.
        type Rule = Option<Option<Severity>>;
        let rule_sets: [(&str, Rule, Rule); 7] = [
            ("", None, None),
            ("SD910 = \"off\"\n", Some(None), None),
            ("SD910 = \"warning\"\n", Some(Some(W)), None),
            ("SD910 = \"error\"\n", Some(Some(E)), None),
            ("changes = \"off\"\n", Some(None), Some(None)),
            ("changes = \"error\"\n", Some(Some(E)), Some(Some(E))),
            // A code rule has priority over a group rule.
            (
                "changes = \"error\"\nSD910 = \"warning\"\n",
                Some(Some(W)),
                Some(Some(E)),
            ),
        ];
        for profile in ["lite", "standard", "strict"] {
            for gate in [None, Some("block"), Some("warn"), Some("off")] {
                for (rules, rule, group_rule) in &rule_sets {
                    let gate_line = gate.map_or(String::new(), |g| format!("gate = \"{g}\"\n"));
                    let text = format!(
                        "spec-dna = \"0.1.0\"\nprofile = \"{profile}\"\n[change]\npolicy = \"three-class\"\n{gate_line}[rules]\n{rules}[[roots]]\npath = \"docs\"\n"
                    );
                    let c = Config::parse(&text).unwrap();
                    let want = match (rule, gate) {
                        (Some(r), _) => *r,
                        (None, Some(g)) => gate_col(g),
                        (None, None) => profile_col(profile),
                    };
                    assert_eq!(
                        c.severity(Code::GateApprovalMissing, Some(0)),
                        want,
                        "{profile} gate={gate:?} rules={rules:?}"
                    );
                    // The gate does not change any other code.
                    assert_eq!(
                        c.severity(Code::DeltaInvalid, Some(0)),
                        group_rule.unwrap_or_else(|| profile_col(profile)),
                        "{profile} gate={gate:?} rules={rules:?}"
                    );
                }
            }
        }
        // A rule of a root has priority over `[rules]` and over the gate.
        let c = Config::parse(
            "spec-dna = \"0.1.0\"\n[change]\npolicy = \"three-class\"\ngate = \"block\"\n[rules]\nSD910 = \"error\"\n[[roots]]\npath = \"docs\"\nrules = { SD910 = \"off\" }\n",
        )
        .unwrap();
        assert_eq!(c.severity(Code::GateApprovalMissing, Some(0)), None);
        assert_eq!(c.severity(Code::GateApprovalMissing, None), Some(E));
    }

    #[test]
    fn the_policy_none_turns_off_every_change_code_before_the_rules() {
        let codes = [
            Code::FanOut,
            Code::GateApprovalMissing,
            Code::ChangeStale,
            Code::StartedLimit,
            Code::OutsidePlan,
            Code::DeltaInvalid,
            Code::FinishIncomplete,
            Code::DeltaEvidenceMissing,
            Code::ClassTooLow,
            Code::ConcernOpen,
            Code::QuestionOpen,
            Code::DecisionNeededUnaccepted,
            Code::TruthChangedWithoutChange,
            Code::TaskIncomplete,
            Code::TaskTooLarge,
            Code::CheckboxMissing,
        ];
        for change in [
            "",
            "[change]\npolicy = \"none\"\n",
            "[change]\npolicy = \"none\"\ngate = \"block\"\n",
        ] {
            for rules in [
                "",
                "[rules]\nchanges = \"error\"\n",
                "[rules]\nSD910 = \"error\"\nSD914 = \"error\"\nSD905 = \"error\"\n",
            ] {
                let text = format!(
                    "spec-dna = \"0.1.0\"\nprofile = \"strict\"\n{change}{rules}[[roots]]\npath = \"docs\"\nrules = {{ changes = \"error\", SD911 = \"error\" }}\n"
                );
                let c = Config::parse(&text).unwrap();
                for code in codes {
                    assert_eq!(
                        c.severity(code, Some(0)),
                        None,
                        "{} {change:?}",
                        code.code()
                    );
                    assert_eq!(c.severity(code, None), None, "{} {change:?}", code.code());
                    assert!(c.is_off(code));
                }
            }
        }
        // The other codes keep their rules.
        let c = Config::parse(
            "spec-dna = \"0.1.0\"\n[rules]\nSD701 = \"error\"\n[[roots]]\npath = \"docs\"\n",
        )
        .unwrap();
        assert_eq!(c.severity(Code::BudgetSoft, Some(0)), Some(Severity::Error));
    }

    #[test]
    fn no_rule_turns_sd921_on_without_a_change_policy() {
        let rule_sets = [
            "[rules]\nchanges = \"error\"\n",
            "[rules]\nSD921 = \"error\"\n",
            "[rules]\nSD921 = \"warning\"\nchanges = \"error\"\n",
        ];
        for rules in rule_sets {
            for profile in ["lite", "standard", "strict"] {
                let parse = |change: &str| {
                    Config::parse(&format!(
                        "spec-dna = \"0.1.0\"\nprofile = \"{profile}\"\n{change}{rules}[[roots]]\npath = \"docs\"\n"
                    ))
                    .unwrap()
                };
                // No table: the policy is `none`.
                let c = parse("");
                assert_eq!(c.severity(Code::TruthChangedWithoutChange, Some(0)), None);
                assert_eq!(c.severity(Code::TruthChangedWithoutChange, None), None);
                assert!(c.is_off(Code::TruthChangedWithoutChange));
                // The same with an explicit `none`.
                let c = parse("[change]\npolicy = \"none\"\n");
                assert_eq!(c.severity(Code::TruthChangedWithoutChange, Some(0)), None);
                // With a policy, the same rule turns it on, also in `lite`.
                let c = parse("[change]\npolicy = \"three-class\"\n");
                assert!(
                    c.severity(Code::TruthChangedWithoutChange, Some(0))
                        .is_some()
                );
            }
        }
        // A rule of a root cannot turn it on either.
        let c = Config::parse(
            "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\nrules = { SD921 = \"error\", changes = \"error\" }\n",
        )
        .unwrap();
        assert_eq!(c.severity(Code::TruthChangedWithoutChange, Some(0)), None);
        // The other codes keep their rules under `none`.
        let c = Config::parse(
            "spec-dna = \"0.1.0\"\n[rules]\nlayers = \"error\"\n[[roots]]\npath = \"docs\"\n",
        )
        .unwrap();
        assert_eq!(
            c.severity(Code::LinkDirection, Some(0)),
            Some(Severity::Error)
        );
    }

    const SCHEMA: &str = include_str!("../schema/spec-dna.schema.json");

    /// The schema and the parser accept the same keys. For each key of the
    /// schema, the parser must not call the key unknown, and an invented key
    /// must be unknown.
    #[test]
    fn the_schema_lists_the_skills_of_the_workflow_pack_and_no_other() {
        // `accept` merged into `review` (design 0.8.0, D71), so the enum of `skills`
        // is the 11 names of `Skill::ALL`.
        let schema = crate::json::parse(SCHEMA).unwrap();
        let skills = schema
            .get("properties")
            .get("harness")
            .get("properties")
            .get("skills")
            .get("items")
            .get("enum");
        let mut in_schema: Vec<&str> = skills.as_arr().iter().filter_map(|v| v.as_str()).collect();
        in_schema.sort_unstable();
        let mut want: Vec<&str> = Skill::ALL.iter().map(|s| s.key()).collect();
        want.sort_unstable();
        assert_eq!(in_schema, want);
        assert!(!in_schema.contains(&"accept"));
    }

    #[test]
    fn the_schema_and_the_parser_accept_the_same_keys() {
        let schema = crate::json::parse(SCHEMA).unwrap();
        let keys = |v: &crate::json::Value| -> Vec<String> {
            match v.get("properties") {
                crate::json::Value::Obj(f) => f.iter().map(|(k, _)| k.clone()).collect(),
                _ => Vec::new(),
            }
        };
        let is_unknown = |e: &str| e.contains("unknown key");

        // The top level.
        let top = keys(&schema);
        for k in [
            "areas",
            "groups",
            "layers",
            "templates",
            "language",
            "change",
        ] {
            assert!(top.iter().any(|t| t == k), "the schema lacks `{k}`");
        }
        for k in &top {
            // `with` writes these 2 keys.
            if k == "spec-dna" || k == "roots" {
                continue;
            }
            // A value of the wrong type is an error that is not "unknown key".
            // A key can also accept the value `true`.
            if let Err(e) = with(&format!("{k} = true"), "") {
                assert!(!is_unknown(&e), "the parser does not know `{k}`: {e}");
            }
        }
        let e = Config::parse("invented = true\nspec-dna = \"0.1.0\"\n[[roots]]\npath = \"d\"\n")
            .unwrap_err();
        assert!(is_unknown(&e), "{e}");

        // The keys of `[change]` and `[lint]` that step 2 adds.
        let change = schema.get("properties").get("change");
        let mut ckeys = keys(change);
        ckeys.sort();
        assert_eq!(
            ckeys,
            [
                "acceptance-for",
                "approval",
                "approvers",
                "base",
                "free-task-fields",
                "gate",
                "high-risk-layers",
                "high-risk-paths",
                "higher-risk-acceptors",
                "invariants",
                "large-change",
                "max-fanout",
                "max-record-bytes",
                "max-task-files",
                "policy",
                "shared-paths",
                "watch-paths"
            ]
        );
        for (k, bad) in [
            ("acceptance-for", "1"),
            ("approval", "1"),
            ("approvers", "1"),
            ("base", "1"),
            ("free-task-fields", "1"),
            ("gate", "1"),
            ("high-risk-layers", "1"),
            ("high-risk-paths", "1"),
            ("shared-paths", "1"),
            ("watch-paths", "1"),
            ("large-change", "1"),
            ("max-fanout", "\"x\""),
            ("max-task-files", "\"x\""),
            ("higher-risk-acceptors", "\"x\""),
            ("max-record-bytes", "\"x\""),
            ("invariants", "\"x\""),
        ] {
            let e = with("", &format!("[change]\npolicy = \"none\"\n{k} = {bad}\n")).unwrap_err();
            assert!(
                !is_unknown(&e),
                "the parser does not know `change.{k}`: {e}"
            );
        }
        assert_eq!(
            change.get("additionalProperties"),
            &crate::json::Value::Bool(false)
        );
        let e = with("", "[change]\npolicy = \"none\"\ninvented = true\n").unwrap_err();
        assert!(is_unknown(&e), "{e}");
        let e = with("", "[change]\npolicy = true\n").unwrap_err();
        assert!(
            !is_unknown(&e),
            "the parser does not know `change.policy`: {e}"
        );
        let lint = schema.get("properties").get("lint");
        assert!(keys(lint).iter().any(|k| k == "history-terms"));
        let e = with("", "[lint]\nhistory-terms = true\n").unwrap_err();
        assert!(
            !is_unknown(&e),
            "the parser does not know `lint.history-terms`: {e}"
        );
        // The keys of `[evals]`: the 4 keys of step 4, and `min-free-mib`.
        let evals = schema.get("properties").get("evals");
        let mut ekeys = keys(evals);
        ekeys.sort();
        assert_eq!(
            ekeys,
            [
                "dir",
                "max-total-usd",
                "min-free-mib",
                "min-pass-rate",
                "runs"
            ]
        );
        for k in &ekeys {
            let e = with("", &format!("[evals]\n{k} = true\n")).unwrap_err();
            assert!(!is_unknown(&e), "the parser does not know `evals.{k}`: {e}");
        }
        assert_eq!(
            evals.get("additionalProperties"),
            &crate::json::Value::Bool(false)
        );
        let e = with("", "[evals]\ninvented = true\n").unwrap_err();
        assert!(is_unknown(&e), "{e}");
        // The keys of `[harness]`.
        let harness = schema.get("properties").get("harness");
        let mut hkeys = keys(harness);
        hkeys.sort();
        assert_eq!(
            hkeys,
            [
                "agents-skills",
                "card-agents",
                "context-meter",
                "deny",
                "efforts",
                "fanout-cap",
                "fix-limit",
                "level",
                "protect-approvals",
                "protect-tests",
                "return-states",
                "review-md",
                "roles",
                "skills",
                "subagent-card",
                "subagent-meter",
            ]
        );
        for k in &hkeys {
            let e = with("", &format!("[harness]\nlevel = \"lean\"\n{k} = \"x\"\n")).unwrap_err();
            assert!(
                !is_unknown(&e),
                "the parser does not know `harness.{k}`: {e}"
            );
        }
        assert_eq!(
            harness.get("additionalProperties"),
            &crate::json::Value::Bool(false)
        );
        // The roles of `[harness.roles]`. The roles of 0.5 that ended are not
        // in the schema, and the parser gives an error that is not "unknown".
        let mut rkeys = keys(harness.get("properties").get("roles"));
        rkeys.sort();
        let mut roles: Vec<&str> = crate::harness::Role::ALL.iter().map(|r| r.key()).collect();
        // The entry `advisor` ended in 0.11.0, and the parser still reads it.
        roles.push("advisor");
        roles.sort();
        assert_eq!(rkeys, roles);
        for gone in ["reviewer", "spec-writer"] {
            assert!(!rkeys.iter().any(|k| k == gone), "{gone}");
            let toml = format!("[harness]\nlevel = \"lean\"\n[harness.roles]\n{gone} = {{}}\n");
            let e = with("", &toml).unwrap_err();
            assert!(!is_unknown(&e), "{gone}: {e}");
            assert!(
                e.contains(&format!("`harness.roles.{gone}`")),
                "{gone}: {e}"
            );
        }
        // The rule groups of the schema are the groups of the parser.
        let pattern = match schema
            .get("$defs")
            .get("rules")
            .get("propertyNames")
            .get("pattern")
        {
            crate::json::Value::Str(p) => p.clone(),
            other => panic!("no pattern: {other:?}"),
        };
        for (name, _) in GROUPS {
            assert!(
                pattern.contains(name),
                "the schema lacks the group `{name}`"
            );
            assert!(with("", &format!("[rules]\n{name} = \"off\"\n")).is_ok());
        }

        // The keys of a layer: exactly the 13 keys of the design.
        let layer = &schema.get("$defs").get("layer");
        let mut lkeys = keys(layer);
        lkeys.sort();
        let mut want = [
            "types",
            "dir",
            "files",
            "paths",
            "moves-to",
            "linked-from",
            "keep",
            "context",
            "max-docs",
            "max-chars",
            "max-started",
            "stale-days",
            "rolls-up",
        ]
        .map(String::from)
        .to_vec();
        want.sort();
        assert_eq!(lkeys, want);
        for k in &lkeys {
            let e = with("", &format!("[layers.a]\n{k} = true\n")).unwrap_err();
            assert!(
                !is_unknown(&e),
                "the parser does not know `layers.a.{k}`: {e}"
            );
        }
        let e = with("", "[layers.a]\ninvented = true\n").unwrap_err();
        assert!(is_unknown(&e), "{e}");
        // The schema forbids other keys of a layer, as the parser does.
        assert_eq!(
            layer.get("additionalProperties"),
            &crate::json::Value::Bool(false)
        );
    }

    #[test]
    fn the_12_copies_are_written_whole_and_no_other_file_of_the_folder_is() {
        assert!(Config::is_written_whole(".agents/skills/spec-dna/SKILL.md"));
        for skill in crate::harness::Skill::ALL {
            assert!(Config::is_written_whole(&skill.copy_path()));
        }
        assert!(!Config::is_written_whole(".agents/skills/mine/SKILL.md"));
        assert!(!Config::is_written_whole(
            ".agents/skills/spec-dna/notes.md"
        ));
    }
}
