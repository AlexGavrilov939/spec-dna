//! `spec-dna init` (docs/init.md). It detects the facts of the repository
//! (`detect.rs`). It asks at most 14 questions with the detected defaults (see
//! `QUESTIONS`). It
//! shows a preview (the full `spec-dna.toml` and the files to create or
//! change), and it writes only after a confirmation. It never edits a
//! document. It changes an instruction file (`AGENTS.md`, `CLAUDE.md`) only by
//! its generated lines: the spec-dna line, and the model-team line of the
//! agent harness (ADR 0004).
//!
//! The modes are:
//!
//! - interactive (a terminal)
//! - `--non-interactive` (the detected defaults, also without a terminal)
//! - `--answers <file>`
//! - `--reconfigure` (the current values as defaults)
//! - `--dry-run` (the preview only)
//!
//! If `spec-dna.toml` exists and `--reconfigure` is not set, `init` updates
//! the adapters, and the harness files if the configuration has a `[harness]`
//! table. It never removes a file then.

use crate::adapters::{self, VERSION};
use crate::config::{self, Approval, ChangePolicy, Config, DEFAULT_BUDGETS, Gate, Profile, Rules};
use crate::detect::{self, Facts, GitInfo, Row};
use crate::diag::Severity;
use crate::harness::{self, Effort, GoneRole, Harness, Level, Model, Protect, Role, Skill};
use crate::json::{self, Obj};
use crate::layer::{self, Graph};
use crate::model::DocType;
use crate::repo::{Fatal, Repo, Snapshot};
use crate::{adopt, evals, harness_text, skeleton, system_init};
use std::io::{BufRead, IsTerminal, Write};

/// The options of `init`.
pub struct Opts {
    pub root: Option<String>,
    pub non_interactive: bool,
    pub answers: Option<String>,
    pub reconfigure: bool,
    pub dry_run: bool,
    pub json: bool,
    /// Each `--approver <e-mail>` (owner review of 0.7.0, item 1).
    pub approvers: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Covers,
    VerifiedBy,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Budgets {
    Default,
    Relaxed,
    Tight,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adapter {
    AgentsMd,
    ClaudeMd,
    Skill,
    /// The value `agents-skills` of question 10 (ADR 0038). `standard` and
    /// `strict` have it. It writes the key `[harness] agents-skills = true`, and
    /// the copies in `.agents/skills/`.
    AgentsSkills,
}

/// The default of question 10 in `standard` and `strict` (rule 9 of the change
/// `agents-skills`): no profile has `agents-skills` in it.
const STANDARD_ADAPTERS: [Adapter; 3] = [Adapter::AgentsMd, Adapter::ClaudeMd, Adapter::Skill];

const ADAPTERS: [(Adapter, &str); 4] = [
    (Adapter::AgentsMd, "agents-md"),
    (Adapter::ClaudeMd, "claude-md"),
    (Adapter::Skill, "skill"),
    (Adapter::AgentsSkills, "agents-skills"),
];

/// The answer to question 2: the layer graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphChoice {
    /// The graph for a project of fewer than 30 documents.
    Small,
    /// The graph for a project of 30 documents or more.
    Default,
    /// The `[layers]` tables of the current `spec-dna.toml`.
    Custom,
}

impl GraphChoice {
    fn name(self) -> &'static str {
        match self {
            GraphChoice::Small => "small",
            GraphChoice::Default => "default",
            GraphChoice::Custom => "custom",
        }
    }

    fn from_name(s: &str) -> Option<GraphChoice> {
        [
            GraphChoice::Small,
            GraphChoice::Default,
            GraphChoice::Custom,
        ]
        .into_iter()
        .find(|g| g.name() == s)
    }

    /// The choice that the size of a project gives.
    fn of_size(documents: usize) -> GraphChoice {
        if documents < SMALL_LIMIT {
            GraphChoice::Small
        } else {
            GraphChoice::Default
        }
    }
}

/// A project of fewer documents than this gets the small graph. From this
/// number on, `init` lists the candidates of `adopt`, and SD907 applies.
pub(crate) const SMALL_LIMIT: usize = 30;

/// The questions of `init` with their numbers in the design
/// (docs/dev/0.6.0.md, "Init questions"), and the name that the preview
/// shows. Question 12 has a second prompt for the parts of the harness, with
/// the same number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Question {
    Profile,
    Graph,
    Areas,
    Policy,
    Gate,
    Evidence,
    Language,
    Mapping,
    Budgets,
    Adapters,
    Ci,
    Harness,
    Models,
    Evals,
}

/// The questions in the order that `init` asks them: the number of the design
/// and the name in the preview.
const QUESTIONS: [(Question, usize, &str); 14] = [
    (Question::Profile, 1, "profile"),
    (Question::Graph, 2, "layer graph"),
    (Question::Areas, 3, "areas of requirements"),
    (Question::Policy, 4, "change policy"),
    (Question::Gate, 5, "change gate"),
    (Question::Evidence, 6, "evidence policy and link style"),
    (
        Question::Language,
        7,
        "normative language and heading aliases",
    ),
    (Question::Mapping, 8, "mapping"),
    (Question::Budgets, 9, "budget level"),
    (Question::Adapters, 10, "agent adapters"),
    (Question::Ci, 11, "CI step, hook and base branch"),
    (Question::Harness, 12, "agent harness"),
    (Question::Models, 13, "harness models"),
    (Question::Evals, 14, "evals"),
];

impl Question {
    fn entry(self) -> (Question, usize, &'static str) {
        *QUESTIONS
            .iter()
            .find(|q| q.0 == self)
            .expect("each question is in the table")
    }

    fn number(self) -> usize {
        self.entry().1
    }

    /// The start of a prompt: the number, a point and the text.
    fn prompt(self, text: &str) -> String {
        format!("{}. {text}", self.number())
    }
}

/// The answer to question 14.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvalsAnswer {
    /// No `[evals]` table. A current table goes, and its files stay.
    None,
    /// The table `[evals]` and the starter files.
    Skeleton,
}

impl EvalsAnswer {
    fn name(self) -> &'static str {
        match self {
            EvalsAnswer::None => "none",
            EvalsAnswer::Skeleton => "skeleton",
        }
    }

    fn from_name(s: &str) -> Option<EvalsAnswer> {
        [EvalsAnswer::None, EvalsAnswer::Skeleton]
            .into_iter()
            .find(|a| a.name() == s)
    }
}

/// The 3 parts of question 12: `skills`, `review-md` and `protect-tests`.
/// A part that the person did not set follows its default. The default of
/// `skills` follows the final change policy, and the default of
/// `protect-tests` follows the test globs, so `settle_parts` computes both
/// after the answers.
#[derive(Clone, Debug, Default)]
pub struct Parts {
    /// True: `skills` has no value in the file and no answer.
    derive_skills: bool,
    derive_review: bool,
    derive_protect: bool,
    /// The stage skills whose file exists with no marker. The default leaves
    /// them out.
    unmarked_skills: Vec<Skill>,
    /// True if `REVIEW.md` exists with no marker.
    unmarked_review: bool,
}

impl Parts {
    /// All 3 parts follow their defaults.
    fn derived() -> Parts {
        Parts {
            derive_skills: true,
            derive_review: true,
            derive_protect: true,
            ..Parts::default()
        }
    }
}

/// The answers of the questions, with the detected defaults.
#[derive(Clone, Debug)]
pub struct Plan {
    pub kind: &'static str,
    pub profile: Profile,
    /// The profile whose preset gives the defaults of the parts (D37, ADR
    /// 0023). For a new project it is the answer to question 1. For
    /// `--reconfigure` it is the profile of the current file: a new answer
    /// changes the severities, and no other default.
    pub preset: Profile,
    pub graph: GraphChoice,
    /// For `custom`: the graph of the current file, and true if the file has
    /// the tables `[layers]`. `None` if there is no current file.
    pub custom: Option<(Graph, bool)>,
    /// The layers that `settle` adds to the graph of `small` or `default`,
    /// one for each type that a root needs and the graph has no layer for.
    /// Each is the layer of the default graph for its type, with the edges
    /// to the layers that the graph has (`default_layer`). `settle` computes
    /// the list again at each call.
    pub extra_layers: Vec<layer::Layer>,
    /// The areas of `requirements/`. Empty: one folder.
    pub areas: Vec<String>,
    /// The answer to question 4: `[change] policy`.
    pub change_policy: ChangePolicy,
    /// The answer to question 5: `[change] gate`. The question is not asked
    /// for the policy `none`, and the key keeps its value.
    pub change_gate: Gate,
    /// True if `init` writes the table `[change]` also for the policy
    /// `none`: a new project, or a current file that has the table.
    pub change_table: bool,
    /// `[change] high-risk-layers` of the current file. `None`: the default
    /// layers. `init` writes only the layers that the graph has.
    pub high_risk_layers: Option<Vec<String>>,
    /// `[change] high-risk-paths` of the current file.
    pub high_risk_paths: Vec<String>,
    /// `[change] shared-paths` of the current file. `None` (a new project):
    /// the top files of the roadmap and the questions, and `detected_shared`.
    pub shared_paths: Option<Vec<String>>,
    /// The Markdown files of the repository that a roadmap or a list of
    /// questions suggests by their name (`Facts::shared`).
    pub detected_shared: Vec<String>,
    /// `[change] large-change` (ADR 0040, rule 20): the value of the current
    /// file or of the answers key. `None`: no source gave a value. A new
    /// configuration of `standard` and `strict` then writes
    /// `LARGE_CHANGE_DEFAULT`, and `--reconfigure` writes no key.
    pub large_change: Option<config::LargeChange>,
    /// `[change] watch-paths`: the same rules as `large_change`. A new
    /// configuration writes `detected_watch` when it is `None`.
    pub watch_paths: Option<Vec<String>>,
    /// The list of `[change] watch-paths` that `init` writes (`detect::watch_globs`).
    pub detected_watch: Vec<String>,
    /// `[change] max-fanout`.
    pub max_fanout: u32,
    /// `[change] max-task-files`. No question asks for it. `--reconfigure`
    /// keeps the value if the current file sets the key. `None`: no key.
    pub max_task_files: Option<u32>,
    /// `[change] acceptance-for` (design 0.8.0, D70). No question asks for it.
    /// `--reconfigure` keeps the value if the current file sets the key, also
    /// when it is the default of the profile. `None`: no key, and the profile
    /// gives the value at run time.
    pub acceptance_for: Option<config::AcceptanceFor>,
    /// `[change] higher-risk-acceptors` (design 0.8.0, D3 item 7). `--reconfigure`
    /// keeps the value if the current file sets the key. `None`: no key, and the
    /// profile `strict` writes 2.
    pub higher_risk_acceptors: Option<u32>,
    /// `[change] free-task-fields` (ADR 0058). No question asks for it.
    /// `--reconfigure` keeps the labels. No label: no key.
    pub free_task_fields: Vec<String>,
    /// `[change] max-record-bytes` (ADR 0054). No question asks for it.
    /// `--reconfigure` keeps the value if the current file sets the key. `None`:
    /// no key.
    pub max_record_bytes: Option<usize>,
    /// `[change] invariants` (design 0.8.0, D6). `--reconfigure` keeps the value
    /// if the current file sets the key. `None`: no key, and the profile `strict`
    /// writes `true`.
    pub invariants: Option<bool>,
    /// `[change] base`. No question asks for it. `--reconfigure` keeps the
    /// value that the file sets. The config loader has checked the name.
    pub change_base: Option<String>,
    /// `[change] approval` and `[change] approvers` (design 0.7.0, D15). No
    /// question asks for them. `settle_approval` sets them from the profile
    /// and from `git_email`, unless the current file sets `approval`.
    pub approval: Approval,
    pub approvers: Vec<String>,
    /// The list that a person gave: `--approver`, the answers key
    /// `approvers` or the approvers prompt of question 5. `Some(vec![])`
    /// means "no approvers". `None`: no source gave a list.
    pub approvers_given: Option<Vec<String>>,
    /// True if the table `[change]` of the current file has the key
    /// `approval`. Then `init` keeps the 2 keys.
    pub approval_set: bool,
    /// The value of `git config user.email`, or `None` if it is not set.
    pub git_email: Option<String>,
    /// The documents that detection found in the roots.
    pub documents: usize,
    /// The root of a new project (`docs`, or the directory of `--root`).
    pub root: String,
    /// The reasons why `init` did not write a root or a default type.
    pub notes: Vec<String>,
    /// For `--reconfigure`: the key `types` of the current file. The file
    /// keeps it, and it narrows the types of the skill.
    pub kept_types: Vec<DocType>,
    /// `None`: the profile decides. `Some(s)`: the rule `evidence`.
    pub evidence: Option<Option<Severity>>,
    pub style: Style,
    pub tests: Vec<String>,
    /// `[evidence] reports`. For a new project it is empty: `init` writes
    /// `reports = []` with a comment in `standard` and `strict`, and it detects
    /// no runner. For `--reconfigure` it is the list of the current file.
    pub reports: Vec<String>,
    /// For `--reconfigure`: the `[[evidence.scope]]` tables of the current file.
    pub scopes: Vec<config::EvidenceScope>,
    /// For `--reconfigure`: the `[evidence] tree-exclude` of the current file,
    /// if it sets one. `None`: the default list.
    pub tree_exclude: Option<Vec<String>>,
    /// For `--reconfigure`: `[evidence] reliable-runs` of the current file, if
    /// it is not the default. A new project gets none.
    pub reliable_runs: Option<u32>,
    /// For `--reconfigure`: `[evidence] reliable-for` of the current file, if it
    /// is not `none`. A new project gets none: `strict` writes a comment only,
    /// because the key needs `reports` (design 0.8.0, D2).
    pub reliable_for: Option<config::ReliableFor>,
    pub language: String,
    pub outcome: Vec<String>,
    pub amendments: Vec<String>,
    pub rows: Vec<Row>,
    /// True if the roots are the layout of a new project.
    pub layout: bool,
    pub budgets: Budgets,
    pub adapters: Vec<Adapter>,
    /// The default of question 10 in the base: `claude-md` and `skill`, and
    /// `agents-md` when `AGENTS.md` exists or `CLAUDE.md` does not. `lite` and
    /// `--reconfigure` offer it (rules 9 and 11 of the change `agents-skills`).
    pub adapters_base: Vec<Adapter>,
    pub ci: String,
    pub hook: String,
    pub base: String,
    pub exclude: Vec<String>,
    /// For `--reconfigure`: the lines of keys that no question asks for, such
    /// as `install-source` or `[context]`. They stay as they are.
    pub kept: Vec<String>,
    /// For `--reconfigure`: the other rules of `[rules]`.
    pub rules: Rules,
    /// For `--reconfigure`: the `[budgets.<type>]` tables. A new budget level
    /// replaces them.
    pub kept_budgets: Vec<String>,
    /// For `--reconfigure`: the lines of `[budgets.area]` (design 0.8.0, D55).
    /// A budget level does not replace them.
    pub kept_area: Vec<String>,
    /// The agent harness (ADR 0004).
    pub harness: Harness,
    /// The harness of the current configuration, for `--reconfigure`.
    pub harness_old: Option<Harness>,
    /// Why a role is off by default.
    pub harness_notes: Vec<String>,
    /// The parts of question 12 that follow a default.
    pub parts: Parts,
    /// The answer to question 14.
    pub evals: EvalsAnswer,
    /// The table `[evals]` that `init` writes for the answer `skeleton`: the
    /// current table, or the defaults.
    pub evals_table: config::Evals,
    /// True if the current file has the table `[evals]`.
    pub evals_current: bool,
    /// The candidates of the system model, or `None` if the file has the table
    /// `[system]` (ADR 0063). The prompt needs them.
    pub system_found: Option<Vec<system_init::Candidate>>,
    /// The answer to the prompt of the system model: the kept candidates, or
    /// `None` for no.
    pub system: Option<Vec<system_init::Candidate>>,
}

impl Plan {
    /// The layer graph that the answer to question 2 gives.
    fn layers(&self) -> Graph {
        let base = match self.graph {
            // The caller checked that there is a current file. `custom` adds
            // no layer.
            GraphChoice::Custom => {
                return self
                    .custom
                    .as_ref()
                    .map_or_else(|| Graph::implied(&[]), |c| c.0.clone());
            }
            // The roll-up is off in `lite` (design 0.8.0, D50): the default
            // graph that `init` writes has no layer `summaries` there.
            GraphChoice::Default if self.profile == Profile::Lite => {
                Graph::default_graph_without_summaries()
            }
            size => Graph::of_size(size.name()).expect("a size has a graph"),
        };
        if self.extra_layers.is_empty() {
            return base;
        }
        let mut layers = base.layers().to_vec();
        // A written layer that moves to the added layer in the default graph
        // moves to it (`layer add --moved-from`). A written layer that names
        // it in `linked-from` in the default graph names it too.
        for extra in &self.extra_layers {
            for from in moved_from(&extra.name, &base) {
                if let Some(l) = layers.iter_mut().find(|l| l.name == from) {
                    l.moves_to.push(extra.name.clone());
                }
            }
            for from in linked_from_names(&extra.name, &base) {
                if let Some(l) = layers.iter_mut().find(|l| l.name == from) {
                    l.linked_from.push(extra.name.clone());
                }
            }
        }
        layers.extend(self.extra_layers.iter().cloned());
        // `settle` makes a list that fits the graph. A list that does not fit
        // (a graph that changed after `settle`) gives the graph with no layer
        // added.
        Graph::new(layers).unwrap_or(base)
    }

    /// The key `types` of the new file, for `--reconfigure` with a file that
    /// has the key: the current list, and the types of the layers that
    /// `settle` added, as `layer add` does. Empty if the file has no list: a
    /// file with no list allows each type.
    fn types_list(&self) -> Vec<DocType> {
        let mut all = self.kept_types.clone();
        if all.is_empty() {
            return all;
        }
        for t in self.extra_layers.iter().flat_map(|l| l.types.iter()) {
            if !all.contains(t) {
                all.push(*t);
            }
        }
        all
    }

    /// True if the new file has the tables `[layers.*]`. `custom` keeps what
    /// the current file has: a file with no such tables stays without them.
    fn writes_layers(&self) -> bool {
        match self.graph {
            GraphChoice::Custom => self.custom.as_ref().is_some_and(|c| c.1),
            _ => true,
        }
    }
}

impl Plan {
    /// Sets the answer to question 1 and, for a new project, the preset of
    /// the profile (D37, ADR 0023).
    fn set_profile(&mut self, profile: Profile) {
        self.profile = profile;
        // The text of a skill and the agent `acceptor` follow the profile (design
        // 0.8.0, D71 and D76).
        self.harness.profile = profile;
        self.apply_preset(profile);
    }

    /// The default of question 10 for `--reconfigure`: the default of the base,
    /// and the value `agents-skills` only in `standard` and `strict`, and only for
    /// a file that has the key `true` (rule 11). `lite` hides the value, so a key
    /// that a person set there stays in `plan.harness` and not in the answer.
    fn reconfigure_adapters(&mut self, profile: Profile) {
        self.adapters.retain(|a| *a != Adapter::AgentsSkills);
        let on = self
            .harness_old
            .as_ref()
            .is_some_and(|h| h.agents_skills == Some(true));
        if on && profile != Profile::Lite {
            self.adapters.push(Adapter::AgentsSkills);
        }
    }

    /// The defaults of a profile for a new project: the change policy, the
    /// gate, the answer to question 14 and the profile of the parts. A later
    /// answer replaces each of them. `--reconfigure` keeps the current values.
    /// The skills, `review-md` and `protect-tests` follow `preset` in
    /// `settle_parts`, and `strict` gets `approval = "base"` and
    /// `protect-approvals` in `settle_approval` and `settle_approvals_hook`.
    fn apply_preset(&mut self, profile: Profile) {
        if self.kind == "reconfigure" {
            self.reconfigure_adapters(profile);
            return;
        }
        self.preset = profile;
        self.adapters = match profile {
            Profile::Lite => self.adapters_base.clone(),
            Profile::Standard | Profile::Strict => STANDARD_ADAPTERS.to_vec(),
        };
        self.change_policy = match profile {
            Profile::Lite => ChangePolicy::TwoClass,
            Profile::Standard | Profile::Strict => ChangePolicy::ThreeClass,
        };
        self.change_gate = match profile {
            Profile::Lite => Gate::Warn,
            Profile::Standard | Profile::Strict => Gate::Block,
        };
        self.evals = match profile {
            Profile::Lite => EvalsAnswer::None,
            Profile::Standard | Profile::Strict => EvalsAnswer::Skeleton,
        };
    }
}

impl Plan {
    /// True if the new file has the table `[change]`. A file with no table
    /// and the policy `none` stays without it: no table means `none`.
    fn writes_change(&self) -> bool {
        self.change_policy != ChangePolicy::None || self.change_table
    }

    /// The layers of `[change] high-risk-layers`: the current or the default
    /// names, without the names that the graph does not have.
    fn high_risk_layers_written(&self) -> Vec<String> {
        let graph = self.layers();
        let names: Vec<String> = match &self.high_risk_layers {
            Some(v) => v.clone(),
            None => config::DEFAULT_HIGH_RISK_LAYERS
                .map(str::to_string)
                .to_vec(),
        };
        names
            .into_iter()
            .filter(|n| graph.index(n).is_some())
            .collect()
    }

    /// The paths of `[change] shared-paths`: the current value, or for a new
    /// project the top file of each layer whose types have `roadmap` or
    /// `questions` (the path that `spec-dna new` writes, in the first mixed
    /// root) and the files that `Facts::shared` names. Sorted and unique.
    fn shared_paths_written(&self) -> Vec<String> {
        if let Some(v) = &self.shared_paths {
            return v.clone();
        }
        let graph = self.layers();
        let root = self
            .rows
            .iter()
            .find(|r| r.ty.is_none())
            .map_or(self.root.as_str(), |r| r.path.as_str())
            .trim_matches('/');
        let prefix = if root.is_empty() || root == "." {
            String::new()
        } else {
            format!("{root}/")
        };
        let mut out: Vec<String> = Vec::new();
        for layer in graph.layers() {
            for ty in [DocType::Roadmap, DocType::Questions] {
                let file = format!("{}.md", ty.name());
                if layer.types.contains(&ty)
                    && layer
                        .files
                        .iter()
                        .any(|f| f.trim_start_matches("./") == file)
                {
                    out.push(format!("{prefix}{file}"));
                }
            }
        }
        out.extend(self.detected_shared.iter().cloned());
        out.sort();
        out.dedup();
        out
    }

    /// The lines of the keys `large-change` and `watch-paths` (ADR 0040, rule
    /// 20), or an empty string. A new configuration of `standard` and `strict`
    /// with a policy other than `none` writes both: the answer, else the
    /// default and the detected list. `--reconfigure` writes only the keys that
    /// the file or an answer sets.
    fn floor_keys(&self) -> String {
        let (large, watch) = if self.kind == "reconfigure" {
            (self.large_change, self.watch_paths.clone())
        } else if self.profile == Profile::Lite || self.change_policy == ChangePolicy::None {
            (None, None)
        } else {
            (
                Some(self.large_change.unwrap_or(LARGE_CHANGE_DEFAULT)),
                Some(
                    self.watch_paths
                        .clone()
                        .unwrap_or_else(|| self.detected_watch.clone()),
                ),
            )
        };
        let mut out = String::new();
        if let Some(v) = large {
            out.push_str(&format!(
                "large-change = {}  # a diff with more files or more lines gets a higher-risk proposal (ADR 0040)\n",
                large_change_toml(v)
            ));
        }
        if let Some(v) = watch {
            out.push_str(&format!(
                "watch-paths = {}  # test gates and rule files: a change that edits one gets a higher-risk proposal (ADR 0040)\n",
                toml_list(&v)
            ));
        }
        out
    }

    /// The `[change]` table, or an empty string.
    fn change_section(&self) -> String {
        if !self.writes_change() {
            return String::new();
        }
        let mut out = format!(
            "\n[change]  # the change process (docs/config.md)\npolicy = {}  # \"three-class\", \"two-class\" or \"none\"\ngate = {}  # \"block\", \"warn\" or \"off\"\nhigh-risk-layers = {}  # a delta in these layers makes a change higher-risk\nhigh-risk-paths = {}  # globs from the repository root\nshared-paths = {}  # documents that each change can edit (SD913)\nmax-fanout = {}  # documents that one change can touch before SD905\n{}approval = {}  # \"base\" or \"branch\": where an approval can be\n",
            toml_str(self.change_policy.name()),
            toml_str(self.change_gate.name()),
            toml_list(&self.high_risk_layers_written()),
            toml_list(&self.high_risk_paths),
            toml_list(&self.shared_paths_written()),
            self.max_fanout,
            self.floor_keys(),
            toml_str(self.approval.name())
        );
        if !self.approvers.is_empty() {
            out.push_str(&format!(
                "approvers = {}  # the author e-mails of the approval commits\n",
                toml_list(&self.approvers)
            ));
        }
        if let Some(n) = self.max_task_files {
            out.push_str(&format!(
                "max-task-files = {n}  # tasks of an approved plan: paths in `Files:` before SD924\n"
            ));
        }
        if !self.free_task_fields.is_empty() {
            out.push_str(&format!(
                "free-task-fields = {}  # task fields that SD943 does not compare\n",
                toml_list(&self.free_task_fields)
            ));
        }
        // Which changes need an acceptance record (design 0.8.0, D70): `init`
        // writes the key only for a file that sets it.
        if let Some(a) = self.acceptance_for {
            out.push_str(&format!(
                "acceptance-for = {}  # the changes that need an acceptance record: \"none\", \"higher-risk\" or \"all\"\n",
                toml_str(a.name())
            ));
        }
        // The acceptance record (design 0.8.0, D3): a `higher-risk` change needs
        // 2 acceptors in `strict`.
        let acceptors = self
            .higher_risk_acceptors
            .or((self.profile == Profile::Strict).then_some(2));
        if let Some(n) = acceptors {
            out.push_str(&format!(
                "higher-risk-acceptors = {n}  # acceptors that a higher-risk change needs, from 1 to 3\n"
            ));
        }
        if let Some(n) = self.max_record_bytes {
            out.push_str(&format!(
                "max-record-bytes = {n}  # the most bytes of an acceptance record, from 16384 to 65536\n"
            ));
        }
        // The invariants of a spec (design 0.8.0, D6): `strict` turns them on.
        let invariants = self
            .invariants
            .or((self.profile == Profile::Strict).then_some(true));
        if let Some(on) = invariants {
            out.push_str(&format!(
                "invariants = {on}  # a spec lists the rules that the change must keep true (SD936 and SD937)\n"
            ));
        }
        if let Some(b) = &self.change_base {
            out.push_str(&format!(
                "base = {}  # the local branch that the change checks use as the base\n",
                toml_str(b)
            ));
        }
        out
    }

    /// The table `[evals]` and the empty line after it, or an empty string.
    /// It comes directly before `[harness]`.
    fn evals_section(&self) -> String {
        if self.evals != EvalsAnswer::Skeleton {
            return String::new();
        }
        let e = &self.evals_table;
        // `init` proposes no floor (D100). `--reconfigure` keeps the value of
        // the file, and a default value needs no line.
        let floor = if e.min_free_mib == config::DEFAULT_EVALS_MIN_FREE_MIB {
            String::new()
        } else {
            format!(
                "min-free-mib = {}  # the free space that each run needs, in MiB; 0: no check\n",
                e.min_free_mib
            )
        };
        format!(
            "[evals]  # agent evals (docs/config.md)\ndir = {}\nmin-pass-rate = {}  # the share of evals that must pass\nruns = {}  # the runs of an eval that sets no `runs`\nmax-total-usd = {}  # eval run refuses or stops above this spend\n{floor}\n",
            toml_str(&e.dir),
            e.min_pass_rate,
            e.runs,
            e.max_total_usd
        )
    }

    /// The `CODEOWNERS` line for the specs of the changes, or `None` for the
    /// policy `none`. Only a higher-risk change has a spec. The path is the
    /// folder of the `intent` layer in the first mixed root.
    fn codeowners(&self) -> Option<String> {
        if self.change_policy == ChangePolicy::None {
            return None;
        }
        let graph = self.layers();
        let dir = graph
            .layer_of_type(DocType::Intent)
            .and_then(|i| graph.layers()[i].dir())
            .unwrap_or("intent");
        let root = self
            .rows
            .iter()
            .find(|r| r.ty.is_none())
            .map_or(self.root.as_str(), |r| r.path.as_str());
        let root = root.trim_matches('/');
        let prefix = if root.is_empty() || root == "." {
            String::new()
        } else {
            format!("{root}/")
        };
        Some(format!("{prefix}{dir}/*/spec.md @OWNER"))
    }
}

/// The warning of a policy that needs types: the current `types` list lacks a
/// type of the intent layer (D16). `init` does not edit the key, because no
/// question asks for it. A file with no list allows each type.
fn types_warning(plan: &Plan) -> Option<String> {
    if plan.change_policy == ChangePolicy::None || plan.kept_types.is_empty() {
        return None;
    }
    let absent: Vec<&str> = [DocType::Intent, DocType::Spec, DocType::Plan]
        .into_iter()
        .filter(|t| !plan.kept_types.contains(t))
        .map(DocType::name)
        .collect();
    let list = match absent.split_last() {
        None => return None,
        Some((last, [])) => last.to_string(),
        Some((last, [first])) => format!("{first} and {last}"),
        Some((last, head)) => format!("{} and {last}", head.join(", ")),
    };
    Some(format!(
        "the policy {} needs the types intent, spec and plan; add {list} to types in spec-dna.toml",
        plan.change_policy.name()
    ))
}

/// The note that gives the `CODEOWNERS` line. `init` never writes the file.
fn codeowners_note(line: &str) -> String {
    format!(
        "CODEOWNERS: add the line `{line}` to your CODEOWNERS file, and replace `@OWNER` with the owner. `init` does not write that file. Only a higher-risk change has a spec, so the line protects its approval. A higher-risk plan has the same path as a routine plan, so a path rule cannot select it. The process of your repository (for example branch protection) must require the owner for it"
    )
}

/// The policy is `none` if the graph has no `intent` layer: a change needs
/// the folder `intent/<slug>/`. A note says why. The call is idempotent.
fn settle_change(plan: &mut Plan) {
    if plan.change_policy == ChangePolicy::None {
        return;
    }
    if plan.layers().layer_of_type(DocType::Intent).is_some() {
        return;
    }
    let note = format!(
        "the policy `{}` needs an `intent` layer, and the {} graph has none: `init` writes the policy `none`. Add a layer with `spec-dna layer add intent --types intent,spec,plan`, then run `init --reconfigure` to choose a policy",
        plan.change_policy.name(),
        plan.graph.name()
    );
    plan.change_policy = ChangePolicy::None;
    // The answer asked for a policy, so the file says `none` and does not
    // leave the key out.
    plan.change_table = true;
    if !plan.notes.contains(&note) {
        plan.notes.push(note);
    }
}

/// Sets `[change] approval` and `[change] approvers` (design 0.7.0, D15, and
/// the owner review, item 1). The sources, in the order of priority: the list
/// that a person gave (`approvers_given`), the current file that sets
/// `approval` (it keeps its 2 keys), and the e-mail of git, if it is not the
/// address of an agent or a bot. `strict` gets `base` and no new approvers,
/// because it reads the approvals of the base only. With no person to list,
/// the result is `base`, no approvers and a note. The call is idempotent.
fn settle_approval(plan: &mut Plan) {
    if !plan.writes_change() {
        return;
    }
    let note = |plan: &mut Plan, n: String| {
        if !plan.notes.contains(&n) {
            plan.notes.push(n);
        }
    };
    if plan.profile == Profile::Strict {
        if plan.kind == "reconfigure" && plan.approval == Approval::Branch {
            note(
                plan,
                "the profile `strict` reads the approvals of the base only, so `init` changes `approval = \"branch\"` to `\"base\"`. `approvers` stays in the file and has no effect until the approval is `branch` again".to_string(),
            );
        }
        plan.approval = Approval::Base;
        if plan.approvers_given.as_ref().is_some_and(|l| !l.is_empty()) {
            note(
                plan,
                "`strict` reads the approvals of the base only, so `init` writes no approvers"
                    .to_string(),
            );
        }
        return;
    }
    if let Some(list) = &plan.approvers_given {
        plan.approval = if list.is_empty() {
            Approval::Base
        } else {
            Approval::Branch
        };
        plan.approvers = list.clone();
        return;
    }
    if plan.approval_set {
        for e in plan
            .approvers
            .clone()
            .iter()
            .filter(|e| config::is_agent_address(e))
        {
            note(
                plan,
                format!(
                    "`[change] approvers` lists `{e}`, the address of an agent or a bot, and `init` keeps it. Remove it in a pull request of its own (SD926)"
                ),
            );
        }
        return;
    }
    if plan.approvers.is_empty() {
        let email = plan.git_email.clone().filter(|e| !e.trim().is_empty());
        match email {
            Some(e) if !config::is_agent_address(&e) => plan.approvers = vec![e],
            Some(e) => note(
                plan,
                format!(
                    "git `user.email` is `{e}`, the address of an agent or a bot, so `init` writes `[change] approval = \"base\"` and no approvers. To use the approval in the branch, run `spec-dna init --reconfigure --approver <your e-mail>` (docs/config.md)"
                ),
            ),
            None => note(
                plan,
                "git has no `user.email`, so `init` writes `[change] approval = \"base\"` and no approvers. To use the approval in the branch, set `[change] approval = \"branch\"` and `[change] approvers` in spec-dna.toml (docs/config.md)".to_string(),
            ),
        }
    }
    plan.approval = if plan.approvers.is_empty() {
        Approval::Base
    } else {
        Approval::Branch
    };
}

/// The e-mails of a list that a person gave, checked one by one. An item
/// follows the rules of the config reader (not empty, an `@`, no `*`), and it
/// is never the address of an agent or a bot. `source` names where the list
/// comes from, for the message. The result has no item twice (the compare
/// ignores case).
fn parse_approvers(source: &str, items: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for raw in items {
        let e = raw.trim();
        if e.is_empty() || e.contains('*') || !e.contains('@') {
            return Err(format!(
                "{source}: `{e}` is not an e-mail; give the e-mail in full, such as `owner@example.test` (docs/config.md)"
            ));
        }
        if config::is_agent_address(e) {
            return Err(format!(
                "{source}: `{e}` is the address of an agent or a bot; give the e-mail of a person (docs/config.md)"
            ));
        }
        if !out.iter().any(|x| x.eq_ignore_ascii_case(e)) {
            out.push(e.to_string());
        }
    }
    Ok(out)
}

/// The default of the approvers prompt: the list of the first source that has
/// one. The sources are the list that a flag or an answers file gave, the
/// current list of `--reconfigure` (if it is not empty), and the e-mail of git if it is not the
/// address of an agent or a bot. The result can be empty.
fn approvers_default(plan: &Plan) -> Vec<String> {
    if let Some(list) = &plan.approvers_given {
        return list.clone();
    }
    if plan.approval_set && !plan.approvers.is_empty() {
        return plan.approvers.clone();
    }
    plan.git_email
        .iter()
        .filter(|e| !config::is_agent_address(e))
        .cloned()
        .collect()
}

/// The second prompt of question 5: the e-mails whose approval commits count.
/// The prompt runs for `lite` and `standard`, and only when `init` writes the
/// table `[change]` with a policy other than `none`. The answer `none` or an
/// empty list gives `approval = "base"`.
fn ask_approvers(plan: &mut Plan, io: &mut Ask) -> Result<(), String> {
    if plan.profile == Profile::Strict
        || plan.change_policy == ChangePolicy::None
        || !plan.writes_change()
    {
        return Ok(());
    }
    if let Some(e) = plan.git_email.iter().find(|e| config::is_agent_address(e)) {
        io.say(&format!(
            "    git `user.email` is `{e}`, the address of an agent or a bot, so it is not offered."
        ));
    }
    io.say("    An approval commit of one of these e-mails counts in the branch (`approval = \"branch\"`). List persons only. none writes `approval = \"base\"`: the merge is the approval.");
    let default = approvers_default(plan);
    let shown = if default.is_empty() {
        "none".to_string()
    } else {
        default.join(", ")
    };
    let a = io.line(
        &Question::Gate.prompt(
            "Approvers: the e-mails whose approval commits count, comma-separated, or none",
        ),
        &shown,
    );
    // Enter, or the default typed again, takes the default as it is. A list
    // that holds an agent address is the current list of `--reconfigure`: it
    // stays, and `check` gives SD926 for it.
    let list = if a == shown {
        default
    } else if a.eq_ignore_ascii_case("none") {
        Vec::new()
    } else {
        parse_approvers("question 5", &words(&a))?
    };
    // The current list of `--reconfigure` as the answer changes nothing.
    let same = plan.approval_set
        && plan.approvers_given.is_none()
        && list.len() == plan.approvers.len()
        && list
            .iter()
            .all(|e| plan.approvers.iter().any(|x| x.eq_ignore_ascii_case(e)));
    if !same {
        plan.approvers_given = Some(list);
    }
    Ok(())
}

/// `strict` gets `[harness] protect-approvals = true` in a file that has no
/// such key, so the profile has no hidden effect (ADR 0017). A file that has
/// the key keeps its value, and the level `none` writes no key.
fn settle_approvals_hook(plan: &mut Plan) {
    if plan.profile == Profile::Strict
        && plan.harness.level != Level::None
        && plan.harness.protect_approvals.is_none()
    {
        plan.harness.protect_approvals = Some(true);
    }
}

/// A new configuration with a harness gets the keys `subagent-card` and
/// `fix-limit` of its profile: `lite` has the hooks off (harness additions of
/// 0.8.1). `new_config` is true when no `spec-dna.toml` exists. A current file
/// keeps its keys, and a file with no key gets none, so `--reconfigure` adds no
/// hook to a project of 0.8.0.
///
/// A new configuration also gets `card-agents = ["spec-dna"]`. For a project with
/// agent files of its own (`own`, design 0.8.2, D105), it gets
/// `subagent-card = false` and `return-states = []` too: the words and the commit
/// rules of its team stay.
fn settle_report_hooks(plan: &mut Plan, new_config: bool, own: bool) {
    if !new_config || plan.harness.level == Level::None {
        return;
    }
    let on = plan.profile != Profile::Lite;
    plan.harness.subagent_card.get_or_insert(on && !own);
    plan.harness.fix_limit.get_or_insert(if on { 3 } else { 0 });
    plan.harness
        .card_agents
        .get_or_insert_with(|| vec!["spec-dna".to_string()]);
    if own {
        plan.harness.return_states.get_or_insert_with(Vec::new);
    }
}

/// The types that a graph has, in the order of `DocType::ALL`.
fn graph_types(g: &Graph) -> Vec<DocType> {
    DocType::ALL
        .into_iter()
        .filter(|t| g.layer_of_type(*t).is_some())
        .collect()
}

/// The roots of a new project: one mixed root with no `default-type`. The
/// folder of a layer gives the type of a document (`requirements/` gives
/// `requirements`), so a new document needs no `type:` line.
fn layout_rows(root: &str) -> Vec<Row> {
    let mut main = blank_row(root, None, DocType::Research);
    main.no_default_type = true;
    main.why = "new documents: the folder of a layer gives the type; `spec-dna new <type> <id>` writes a document there".into();
    vec![main]
}

fn blank_row(path: &str, ty: Option<DocType>, default_type: DocType) -> Row {
    Row {
        path: path.to_string(),
        ty,
        default_type,
        no_default_type: false,
        status: None,
        legacy_ids: Vec::new(),
        legacy_keys: Vec::new(),
        status_map: Vec::new(),
        required_off: Vec::new(),
        exclude: Vec::new(),
        docs: 0,
        decisions: 0,
        extra: Vec::new(),
        why: String::new(),
    }
}

/// Lists the files of the working tree and reads the facts. Returns the file
/// list too: tracked files, and untracked files that git does not ignore.
fn detect_repo(repo: &Repo) -> Result<(Facts, Vec<String>), Fatal> {
    let snap = Snapshot::worktree(repo, &[], true)?;
    let files: Vec<String> = snap.files.iter().map(|e| e.path.clone()).collect();
    let root = repo.root.clone();
    let facts = detect::detect(
        &files,
        |p| std::fs::read_to_string(root.join(p)).ok(),
        GitInfo {
            base: repo.git.default_branch(),
        },
    );
    Ok((facts, files))
}

/// The candidates of `adopt` for the planned configuration, in a tree of 30
/// documents or more. It reads the work tree only.
fn adopt_candidates(
    repo: &Repo,
    files: &[String],
    cfg: &Config,
) -> Result<Vec<adopt::Listed>, Fatal> {
    let read = |paths: &[String]| {
        Ok(paths
            .iter()
            .filter_map(|p| Some((p.clone(), std::fs::read(repo.root.join(p)).ok()?)))
            .collect())
    };
    let tree = crate::upgrade_docs::Tree { files, read: &read };
    adopt::listed(&tree, cfg, SMALL_LIMIT)
}

fn print_candidates(list: &[adopt::Listed]) {
    if list.is_empty() {
        return;
    }
    println!("Candidates for binding rules and top files (`init` edits no document):");
    for x in list {
        println!(
            "  {}: {}, {} characters; {}",
            x.path,
            x.ty.name(),
            x.chars,
            x.signals
        );
    }
    println!("Commit the files of `init`, then run `spec-dna adopt --dry-run`.");
}

/// The plan of the detected defaults.
fn defaults(facts: &Facts, root: Option<&str>) -> Plan {
    let rows: Vec<Row> = facts.rows.clone();
    let layout = rows.is_empty();
    let docs_root = root.unwrap_or("docs").trim_matches('/');
    let docs_root = if docs_root.is_empty() { "." } else { docs_root };
    // The size of the project gives the graph: the documents of the detected
    // roots. A new project has none, so it gets the small graph.
    let documents: usize = rows.iter().map(|r| r.docs).sum();
    let mut adapters_base = vec![Adapter::Skill];
    let agents = facts.agent_files.iter().any(|f| f == "AGENTS.md");
    let claude = facts.agent_files.iter().any(|f| f == "CLAUDE.md");
    if agents || !claude {
        adapters_base.insert(0, Adapter::AgentsMd);
    }
    adapters_base.insert(adapters_base.len() - 1, Adapter::ClaudeMd);
    let (language, language_note) = detected_language(facts);
    Plan {
        kind: if facts.brownfield {
            "brownfield"
        } else {
            "greenfield"
        },
        profile: Profile::Standard,
        preset: Profile::Standard,
        graph: GraphChoice::of_size(documents),
        custom: None,
        extra_layers: Vec::new(),
        areas: facts.areas.clone(),
        change_policy: ChangePolicy::ThreeClass,
        change_gate: Gate::Block,
        change_table: true,
        high_risk_layers: None,
        high_risk_paths: Vec::new(),
        shared_paths: None,
        free_task_fields: Vec::new(),
        detected_shared: facts.shared.clone(),
        large_change: None,
        watch_paths: None,
        detected_watch: Vec::new(),
        max_fanout: config::DEFAULT_MAX_FANOUT,
        max_task_files: None,
        max_record_bytes: None,
        acceptance_for: None,
        higher_risk_acceptors: None,
        invariants: None,
        change_base: None,
        approval: Approval::Base,
        approvers: Vec::new(),
        approvers_given: None,
        approval_set: false,
        git_email: None,
        documents,
        root: docs_root.to_string(),
        notes: language_note
            .into_iter()
            .chain(facts.areas_dropped.iter().map(|(kept, other)| {
                format!(
                    "the folders `{other}` and `{kept}` of `requirements/` differ only in case, and the reader of `spec-dna.toml` stops such a pair. `areas` lists `{kept}`, which has more documents or the first name. Rename `{other}`, or move its documents with `spec-dna mv`, and add it to `areas` by hand if you want it"
                )
            }))
            .collect(),
        kept_types: Vec::new(),
        evidence: None,
        style: Style::Both,
        tests: facts.tests.iter().map(|t| t.0.clone()).collect(),
        reports: Vec::new(),
        tree_exclude: None,
        scopes: Vec::new(),
        reliable_runs: None,
        reliable_for: None,
        language,
        outcome: facts.outcome_aliases.clone(),
        amendments: facts.amendment_aliases.clone(),
        rows: if layout { layout_rows(docs_root) } else { rows },
        layout,
        budgets: Budgets::Default,
        // The profile of a new plan is `standard`, so the default is the one of
        // `standard`. `apply_preset` sets the default of another profile.
        adapters: STANDARD_ADAPTERS.to_vec(),
        adapters_base,
        ci: if facts.ci.iter().any(|c| c == "GitHub Actions") {
            "github".into()
        } else if facts.ci.iter().any(|c| c == "GitLab CI") {
            "gitlab".into()
        } else {
            "none".into()
        },
        hook: facts
            .hooks
            .iter()
            .find(|h| ["pre-commit", "husky", "lefthook"].contains(&h.as_str()))
            .cloned()
            .unwrap_or_else(|| "none".into()),
        base: if facts.base.is_empty() {
            "main".into()
        } else {
            facts.base.clone()
        },
        exclude: facts.exclude.iter().map(|e| e.0.clone()).collect(),
        kept: Vec::new(),
        rules: Vec::new(),
        kept_budgets: Vec::new(),
        kept_area: Vec::new(),
        harness: Harness::new(Level::Lean),
        harness_old: None,
        harness_notes: Vec::new(),
        parts: Parts::derived(),
        evals: EvalsAnswer::Skeleton,
        evals_table: default_evals(config::DEFAULT_EVALS_DIR),
        evals_current: false,
        system_found: None,
        system: None,
    }
}

/// The table `[evals]` with the default values and the folder `dir`.
fn default_evals(dir: &str) -> config::Evals {
    config::Evals::defaults(dir)
}

/// The plan of the current configuration, for `--reconfigure`.
fn current(cfg: &Config, text: &str, facts: &Facts) -> Plan {
    let mut p = defaults(facts, None);
    p.kind = "reconfigure";
    // The language of the current file is the default of question 7. The only
    // note of `defaults` is about the detected language, so it ends here.
    p.language = cfg.language.clone();
    p.notes.clear();
    p.profile = cfg.profile;
    p.preset = cfg.profile;
    p.layout = false;
    // The current layers are the default of question 2.
    p.graph = GraphChoice::Custom;
    p.custom = Some((cfg.layers.clone(), cfg.layers_declared));
    p.areas = cfg.areas.clone();
    // The current `[change]` is the default of questions 4 and 5. A file with
    // no table has the policy `none`, and `init` writes no table for it unless
    // the answer changes the policy.
    p.change_policy = cfg.change_policy;
    p.change_table = text
        .parse::<toml::Table>()
        .is_ok_and(|t| t.contains_key("change"));
    // A table with no `gate` leaves SD910 to the profile. The gate that gives
    // the same severity is the default, so a default answer changes nothing.
    p.change_gate = match cfg.change_gate {
        Some(g) => g,
        None if p.change_table && cfg.profile == Profile::Lite => Gate::Warn,
        None => Gate::Block,
    };
    // The current value stays only if it is not the default of the current
    // graph. The default follows the new graph (D17).
    p.high_risk_layers = (p.change_table
        && cfg.high_risk_layers != config::default_high_risk_layers(&cfg.layers))
    .then(|| cfg.high_risk_layers.clone());
    p.high_risk_paths = cfg.high_risk_paths.clone();
    p.shared_paths = Some(cfg.shared_paths.clone());
    p.free_task_fields = cfg.free_task_fields.clone();
    p.max_fanout = cfg.max_fanout;
    // The 2 keys of the class floor stay as the file has them, and
    // `--reconfigure` adds none (ADR 0040, rule 20).
    p.large_change = cfg.large_change;
    p.watch_paths = text
        .parse::<toml::Table>()
        .ok()
        .and_then(|t| {
            t.get("change")
                .and_then(toml::Value::as_table)
                .map(|c| c.contains_key("watch-paths"))
        })
        .unwrap_or(false)
        .then(|| cfg.watch_paths.clone());
    p.max_task_files = text
        .parse::<toml::Table>()
        .ok()
        .and_then(|t| {
            t.get("change")
                .and_then(toml::Value::as_table)
                .map(|c| c.contains_key("max-task-files"))
        })
        .unwrap_or(false)
        .then_some(cfg.max_task_files);
    // `Config::change_acceptance_for` is `None` for a file with no key.
    p.acceptance_for = cfg.change_acceptance_for;
    p.higher_risk_acceptors = text
        .parse::<toml::Table>()
        .ok()
        .and_then(|t| {
            t.get("change")
                .and_then(toml::Value::as_table)
                .map(|c| c.contains_key("higher-risk-acceptors"))
        })
        .unwrap_or(false)
        .then_some(cfg.higher_risk_acceptors);
    p.max_record_bytes = text
        .parse::<toml::Table>()
        .ok()
        .and_then(|t| {
            t.get("change")
                .and_then(toml::Value::as_table)
                .map(|c| c.contains_key("max-record-bytes"))
        })
        .unwrap_or(false)
        .then_some(cfg.max_record_bytes);
    p.invariants = text
        .parse::<toml::Table>()
        .ok()
        .and_then(|t| {
            t.get("change")
                .and_then(toml::Value::as_table)
                .map(|c| c.contains_key("invariants"))
        })
        .unwrap_or(false)
        .then_some(cfg.change_invariants);
    p.change_base = cfg.change_base.clone();
    p.approval = cfg.change_approval;
    p.approvers = cfg.change_approvers.clone();
    p.approval_set = text
        .parse::<toml::Table>()
        .ok()
        .and_then(|t| {
            t.get("change")
                .and_then(toml::Value::as_table)
                .map(|c| c.contains_key("approval"))
        })
        .unwrap_or(false);
    p.kept_types = cfg.types.clone();
    p.exclude = cfg.exclude.clone();
    p.evidence = cfg.rules.iter().find(|r| r.0 == "evidence").map(|r| r.1);
    // Every current rule stays. The answers for evidence, budgets and the
    // language replace their rule when `render` writes the file.
    p.rules = cfg.rules.clone();
    if cfg.rules.iter().any(|r| r.0 == "budgets" && r.1.is_none()) {
        p.budgets = Budgets::Off;
    }
    if cfg.evidence_tests.is_empty() {
        p.style = Style::VerifiedBy;
    }
    // The current globs stay. The default list renders as no `[evidence]`.
    p.tests = cfg.evidence_tests.clone();
    p.reports = cfg.evidence_reports.clone();
    p.scopes = cfg.evidence_scopes.clone();
    p.tree_exclude = (cfg.evidence_tree_exclude != config::DEFAULT_TREE_EXCLUDE)
        .then(|| cfg.evidence_tree_exclude.clone());
    p.reliable_runs = (cfg.evidence_reliable_runs != config::DEFAULT_RELIABLE_RUNS)
        .then_some(cfg.evidence_reliable_runs);
    p.reliable_for = (cfg.evidence_reliable_for != config::ReliableFor::None)
        .then_some(cfg.evidence_reliable_for);
    p.rows = cfg.roots.iter().map(row_of_root).collect();
    if let Some(h) = &cfg.harness {
        p.harness = h.clone();
        p.harness_old = Some(h.clone());
    }
    // Question 10 offers the default of the base, and the value `agents-skills`
    // for a file that has the key `true` (rule 11).
    p.adapters = p.adapters_base.clone();
    p.reconfigure_adapters(cfg.profile);
    // A part that the file sets stays. A part that the file has no key for
    // follows its default: `Harness::parse` cannot tell an absent `skills`
    // from `skills = []`, so the raw table decides.
    let has_key = |k: &str| {
        text.parse::<toml::Table>()
            .ok()
            .and_then(|t| {
                t.get("harness")
                    .and_then(|h| h.as_table().map(|h| h.contains_key(k)))
            })
            .unwrap_or(false)
    };
    p.parts = Parts {
        derive_skills: !has_key("skills"),
        derive_review: !has_key("review-md"),
        derive_protect: !has_key("protect-tests"),
        ..Parts::default()
    };
    // The current table is the default of question 14. A file with no table
    // has the answer `none`.
    p.evals_current = cfg.evals.is_some();
    p.evals = if cfg.evals.is_some() {
        EvalsAnswer::Skeleton
    } else {
        EvalsAnswer::None
    };
    if let Some(e) = &cfg.evals {
        p.evals_table = e.clone();
    }
    // The outcome and amendment aliases are in the rows already.
    p.outcome = Vec::new();
    p.amendments = Vec::new();
    // Keep the keys that no question asks for, as written.
    let table: toml::Table = text.parse().unwrap_or_default();
    for key in ["install-source", "self-urls", "types"] {
        if let Some(v) = table.get(key) {
            p.kept.push(format!("{key} = {}", toml_value(v)));
        }
    }
    for key in [
        "lint",
        "context",
        "repos",
        "conventions",
        "groups",
        "templates",
        "spec-dna-sha256",
        // The table `[owners]` is a gate that no question asks for (design 0.8.0, D77).
        "owners",
        // The table `[system]` is the LikeC4 model that no question asks for (ADR 0063).
        "system",
    ] {
        if let Some(toml::Value::Table(t)) = table.get(key) {
            p.kept.push(format!("\n[{key}]"));
            for (k, v) in t {
                p.kept.push(format!("{} = {}", toml_key(k), toml_value(v)));
            }
        }
    }
    if let Some(toml::Value::Table(t)) = table.get("budgets") {
        for (ty, v) in t {
            if let toml::Value::Table(b) = v {
                // The table of the area is no table of a type: a new budget
                // level does not replace it.
                let lines = if ty == "area" {
                    &mut p.kept_area
                } else {
                    &mut p.kept_budgets
                };
                lines.push(format!("\n[budgets.{ty}]"));
                for k in ["soft", "hard"] {
                    if let Some(v) = b.get(k) {
                        lines.push(format!("{k} = {}", toml_value(v)));
                    }
                }
            }
        }
    }
    p
}

/// A row of a configured root, for `--reconfigure` and for the roots of an
/// answers file.
fn row_of_root(r: &config::Root) -> Row {
    let mut row = blank_row(
        if r.path.is_empty() { "." } else { &r.path },
        r.single_type,
        r.default_type.unwrap_or(DocType::Research),
    );
    // A mixed root with no `default-type` stays so.
    row.no_default_type = r.single_type.is_none() && r.default_type.is_none();
    row.status = r.status.clone();
    row.exclude = r.exclude.clone();
    row.legacy_ids = r
        .legacy_ids
        .iter()
        .map(|l| {
            if l.file.source == format!("{}*", l.alias) {
                l.alias.clone()
            } else {
                format!("{}|{}", l.alias, l.file.source)
            }
        })
        .collect();
    row.legacy_keys = r.legacy_keys.iter().map(|k| k.source.clone()).collect();
    row.status_map = r.status_map.clone();
    // The section keys that differ from the defaults stay as written.
    let defaults = config::default_required_sections();
    let mut required = Vec::new();
    let mut amendments = Vec::new();
    for t in row.types() {
        let groups = &r.required_sections[t as usize];
        if *groups != defaults[t as usize] {
            let g: Vec<String> = groups.iter().map(|g| toml_list(g)).collect();
            required.push(format!("{} = [{}]", t.name(), g.join(", ")));
        }
        let names = &r.amendment_sections[t as usize];
        let default: Vec<String> = if t == DocType::Decision {
            config::DEFAULT_AMENDMENT_SECTIONS
                .map(str::to_string)
                .to_vec()
        } else {
            Vec::new()
        };
        if *names != default {
            amendments.push(format!("{} = {}", t.name(), toml_list(names)));
        }
    }
    if !required.is_empty() {
        row.extra
            .push(format!("required-sections = {{ {} }}", required.join(", ")));
    }
    if !amendments.is_empty() {
        row.extra.push(format!(
            "amendment-sections = {{ {} }}",
            amendments.join(", ")
        ));
    }
    // The section keys of 0.3 (no default value): history, companion and
    // live sections.
    for (key, lists) in [
        ("history-sections", &r.history_sections),
        ("companion-sections", &r.companion_sections),
        ("live-sections", &r.live_sections),
    ] {
        // A list that differs from the default stays. The default of a
        // decision is the live section `Status`, so `decision = []` is a
        // choice of the file, and `decision = ["Status"]` is not.
        let default = |t: DocType| -> Vec<String> {
            if key == "live-sections" && t == DocType::Decision {
                config::DEFAULT_LIVE_SECTIONS.map(str::to_string).to_vec()
            } else {
                Vec::new()
            }
        };
        let v: Vec<String> = row
            .types()
            .into_iter()
            .filter(|&t| lists[t as usize] != default(t))
            .map(|t| format!("{} = {}", t.name(), toml_list(&lists[t as usize])))
            .collect();
        if !v.is_empty() {
            row.extra.push(format!("{key} = {{ {} }}", v.join(", ")));
        }
    }
    if !r.enforce_budgets {
        row.extra.push("enforce-budgets = false".into());
    }
    if let Some(p) = r.profile {
        row.extra.push(format!("profile = {}", toml_str(p.name())));
    }
    if !r.rules.is_empty() {
        let v: Vec<String> = r
            .rules
            .iter()
            .map(|(k, s)| format!("{} = {}", toml_key(k), toml_str(severity_name(*s))))
            .collect();
        row.extra.push(format!("rules = {{ {} }}", v.join(", ")));
    }
    row.why = String::new();
    row
}

fn toml_key(k: &str) -> String {
    if !k.is_empty()
        && k.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        k.to_string()
    } else {
        toml_str(k)
    }
}

/// A TOML basic string.
fn toml_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn toml_list(items: &[String]) -> String {
    let v: Vec<String> = items.iter().map(|s| toml_str(s)).collect();
    format!("[{}]", v.join(", "))
}

fn toml_value(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => toml_str(s),
        toml::Value::Integer(n) => n.to_string(),
        toml::Value::Float(f) => f.to_string(),
        toml::Value::Boolean(b) => b.to_string(),
        toml::Value::Datetime(d) => d.to_string(),
        toml::Value::Array(a) => {
            let v: Vec<String> = a.iter().map(toml_value).collect();
            format!("[{}]", v.join(", "))
        }
        toml::Value::Table(t) => {
            let v: Vec<String> = t
                .iter()
                .map(|(k, v)| format!("{} = {}", toml_key(k), toml_value(v)))
                .collect();
            format!("{{ {} }}", v.join(", "))
        }
    }
}

fn severity_name(s: Option<Severity>) -> &'static str {
    match s {
        None => "off",
        Some(s) => s.name(),
    }
}

/// Renders the plan as `spec-dna.toml`.
pub fn render(plan: &Plan) -> String {
    let mut out = String::from(
        "# spec-dna configuration (docs/config.md). `spec-dna init` wrote it; edit it freely.\n",
    );
    out.push_str(&format!("spec-dna = {}\n", toml_str(VERSION)));
    out.push_str(&format!(
        "profile = {}  # lite, standard or strict (docs/profiles.md)\n",
        toml_str(plan.profile.name())
    ));
    if !plan.exclude.is_empty() {
        out.push_str(&format!("exclude = {}\n", toml_list(&plan.exclude)));
    }
    if !plan.areas.is_empty() {
        out.push_str(&format!(
            "areas = {}  # the folders of requirements/\n",
            toml_list(&plan.areas)
        ));
    }
    if !plan.language.eq_ignore_ascii_case(config::DEFAULT_LANGUAGE) {
        out.push_str(&format!(
            "language = {}  # the language of normative text (a BCP 47 tag)\n",
            toml_str(&plan.language)
        ));
    }
    if plan.kept.iter().all(|k| !k.starts_with("install-source")) {
        out.push_str(&format!(
            "# install-source = {}  # a local or private clone\n",
            toml_str(config::DEFAULT_INSTALL_SOURCE)
        ));
    }
    let mut kept_top: Vec<&String> = Vec::new();
    let mut kept_tables: Vec<&String> = Vec::new();
    let mut in_table = false;
    for k in &plan.kept {
        in_table |= k.starts_with('\n');
        if in_table {
            kept_tables.push(k);
        } else {
            kept_top.push(k);
        }
    }
    for k in kept_top {
        // The list `types` grows with the types of the layers that `settle`
        // added.
        let grown = plan.types_list();
        if k.starts_with("types = ") && grown.len() != plan.kept_types.len() {
            let names: Vec<String> = grown.iter().map(|t| t.name().to_string()).collect();
            out.push_str(&format!("types = {}\n", toml_list(&names)));
            continue;
        }
        out.push_str(&format!("{k}\n"));
    }
    // Rules: the answers that differ from the profile. The answers replace the
    // rule of the same group. The other rules stay.
    let mut rules: Vec<(String, &str)> = plan
        .rules
        .iter()
        .map(|(k, s)| (k.clone(), severity_name(*s)))
        .collect();
    let mut set = |key: &str, value: Option<&'static str>| {
        let at = rules.iter().position(|r| r.0 == key);
        match (at, value) {
            (Some(i), Some(v)) => rules[i].1 = v,
            (None, Some(v)) => rules.push((key.to_string(), v)),
            (Some(i), None) => {
                rules.remove(i);
            }
            (None, None) => {}
        }
    };
    set("evidence", plan.evidence.map(severity_name));
    match plan.budgets {
        Budgets::Off => set("budgets", Some("off")),
        // A budget level replaces a rule that turned the budgets off.
        _ if plan.rules.iter().any(|r| r.0 == "budgets" && r.1.is_none()) => set("budgets", None),
        _ => {}
    }
    if !rules.is_empty() {
        out.push_str("\n[rules]  # overrides of the profile, by rule group or by code\n");
        for (k, v) in rules {
            out.push_str(&format!("{} = {}\n", toml_key(&k), toml_str(v)));
        }
    }
    // The table `[evidence]`: the test globs, then the test reports (design
    // 0.8.0, D1). A new project of `standard` or `strict` gets `reports = []`
    // with a comment, because `init` knows no runner. `lite` writes no key.
    let mut evidence: Vec<String> = Vec::new();
    match plan.style {
        Style::VerifiedBy => {
            evidence.push("tests = []  # evidence by `verified-by` only".to_string())
        }
        _ if !plan.tests.is_empty()
            && plan.tests != config::DEFAULT_TEST_GLOBS.map(str::to_string) =>
        {
            evidence.push(format!(
                "tests = {}  # test files with `covers: <doc-id>#<key>` tags",
                toml_list(&plan.tests)
            ))
        }
        _ => {}
    }
    if !plan.reports.is_empty() {
        evidence.push(format!(
            "reports = {}  # test reports: `spec-dna evidence stamp` stamps them, and `check --reports` reads them",
            toml_list(&plan.reports)
        ));
    } else if plan.profile != Profile::Lite {
        evidence.push(
            "reports = []  # globs of the test reports (docs/config.md, \"Evidence\"); empty: a tag proves a requirement with no report"
                .to_string(),
        );
    }
    if let Some(x) = &plan.tree_exclude {
        evidence.push(format!("tree-exclude = {}", toml_list(x)));
    }
    // The reliable level (design 0.8.0, D2). The key needs `reports`, so a new
    // project of `strict` gets a comment, ready to use when it sets `reports`.
    if let Some(n) = plan.reliable_runs {
        evidence.push(format!("reliable-runs = {n}"));
    }
    match plan.reliable_for {
        Some(v) => evidence.push(format!("reliable-for = \"{}\"", v.name())),
        None if plan.profile == Profile::Strict => evidence.push(
            "# reliable-for = \"higher-risk\"  # needs `reports`: the level `reliable` is N passes of each bound case (docs/config.md, \"Proof levels and the proof debt\")"
                .to_string(),
        ),
        None => {}
    }
    if !evidence.is_empty() {
        out.push_str(&format!("\n[evidence]\n{}\n", evidence.join("\n")));
    }
    for s in &plan.scopes {
        out.push_str(&format!(
            "\n[[evidence.scope]]\nreports = {}\npaths = {}\n",
            toml_list(&s.reports),
            toml_list(&s.paths)
        ));
    }
    let factor = match plan.budgets {
        Budgets::Relaxed => Some(2.0),
        Budgets::Tight => Some(0.5),
        _ => None,
    };
    if let Some(f) = factor {
        for t in &graph_types(&plan.layers()) {
            let (soft, hard) = DEFAULT_BUDGETS[*t as usize];
            if hard > 0 {
                out.push_str(&format!(
                    "\n[budgets.{}]\nsoft = {}\nhard = {}\n",
                    t.name(),
                    (f64::from(soft) * f) as u32,
                    (f64::from(hard) * f) as u32
                ));
            }
        }
    }
    // The budget of an area (design 0.8.0, D55). A new project gets the table
    // in `standard` and `strict`. `--reconfigure` writes none: it keeps the
    // table of the file at each budget level, and adds none to a file that has
    // none.
    if plan.kind != "reconfigure"
        && let Some((soft, hard)) = area_budget_of(plan.profile, plan.budgets)
    {
        out.push_str(&format!("\n[budgets.area]\nsoft = {soft}\nhard = {hard}\n"));
    }
    for k in &plan.kept_area {
        out.push_str(&format!("{k}\n"));
    }
    if plan.budgets == Budgets::Default {
        for k in &plan.kept_budgets {
            out.push_str(&format!("{k}\n"));
        }
    }
    for k in kept_tables {
        out.push_str(&format!("{k}\n"));
    }
    out.push_str(&plan.change_section());
    out.push('\n');
    out.push_str(&plan.evals_section());
    out.push_str(&plan.harness.toml_section());
    if plan.writes_layers() {
        out.push_str("\n# The layer graph (docs/config.md). `spec-dna layer add` adds a layer.\n");
        out.push_str(&layer::render_graph(&plan.layers()));
    }
    for r in &plan.rows {
        out.push('\n');
        if !r.why.is_empty() {
            out.push_str(&format!("# {}\n", r.why));
        }
        out.push_str(&render_row(plan, r));
    }
    out
}

fn render_row(plan: &Plan, r: &Row) -> String {
    let mut out = format!("[[roots]]\npath = {}\n", toml_str(&r.path));
    match r.ty {
        Some(t) => out.push_str(&format!("type = {}\n", toml_str(t.name()))),
        None => {
            out.push_str("type = \"mixed\"\n");
            if !r.no_default_type {
                out.push_str(&format!(
                    "default-type = {}\n",
                    toml_str(r.default_type.name())
                ));
            }
        }
    }
    if let Some(s) = &r.status {
        out.push_str(&format!("status = {}\n", toml_str(s)));
    }
    if !r.exclude.is_empty() {
        out.push_str(&format!("exclude = {}\n", toml_list(&r.exclude)));
    }
    if !r.legacy_ids.is_empty() {
        let v: Vec<String> = r
            .legacy_ids
            .iter()
            .map(|l| match l.split_once('|') {
                Some((a, f)) => format!("{{ alias = {}, file = {} }}", toml_str(a), toml_str(f)),
                None => toml_str(l),
            })
            .collect();
        out.push_str(&format!("legacy-ids = [{}]\n", v.join(", ")));
    }
    if !r.legacy_keys.is_empty() {
        out.push_str(&format!("legacy-keys = {}\n", toml_list(&r.legacy_keys)));
    }
    if !r.status_map.is_empty() {
        let v: Vec<String> = r
            .status_map
            .iter()
            .map(|(a, b)| format!("{} = {}", toml_key(a), toml_str(b)))
            .collect();
        out.push_str(&format!("status-map = {{ {} }}\n", v.join(", ")));
    }
    // The headings of other languages go to the roots that hold decisions, or
    // that can hold new ones (a new project).
    let decisions = r.ty == Some(DocType::Decision)
        || (r.default_type == DocType::Decision && !r.no_default_type)
        || (r.ty.is_none() && (r.decisions > 0 || plan.layout));
    let mut required: Vec<String> = Vec::new();
    if decisions && !plan.outcome.is_empty() && !r.required_off.contains(&DocType::Decision) {
        let mut h = plan.outcome.clone();
        h.extend(config::DEFAULT_DECISION_SECTIONS.map(str::to_string));
        required.push(format!("decision = {}", toml_list(&h)));
    }
    for t in &r.required_off {
        required.push(format!("{} = []", t.name()));
    }
    let has = |k: &str| r.extra.iter().any(|e| e.starts_with(k));
    if !required.is_empty() && !has("required-sections") {
        out.push_str(&format!(
            "required-sections = {{ {} }}\n",
            required.join(", ")
        ));
    }
    if decisions && !plan.amendments.is_empty() && !has("amendment-sections") {
        let mut h = plan.amendments.clone();
        h.extend(config::DEFAULT_AMENDMENT_SECTIONS.map(str::to_string));
        out.push_str(&format!(
            "amendment-sections = {{ decision = {} }}\n",
            toml_list(&h)
        ));
    }
    for e in &r.extra {
        out.push_str(&format!("{e}\n"));
    }
    out
}

/// One file that `init` creates or changes.
pub struct Change {
    pub path: String,
    pub created: bool,
    /// True if `init` deletes the file. Only the harness removes files.
    pub remove: bool,
    pub text: String,
    pub note: String,
}

impl Change {
    pub(crate) fn verb(&self) -> &'static str {
        if self.remove {
            "remove"
        } else if self.created {
            "create"
        } else {
            "change"
        }
    }
}

/// A reader of the text files of a tree: the text of a path, or `None` if the
/// tree has no such file. `init` reads the disk. `upgrade` reads a tree in
/// memory (D148).
pub(crate) type ReadText<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// The reader of the work directory. A file that exists but cannot be read
/// gives an empty text, as before.
pub(crate) fn disk(repo: &Repo) -> impl Fn(&str) -> Option<String> + '_ {
    move |p| {
        let path = repo.root.join(p);
        if harness::is_copy_path(p) {
            // A copy that is not text has no marker. A lossy text gives it the
            // error of a file that spec-dna did not generate, and not an overwrite.
            return path.exists().then(|| read_lossy(&path).unwrap_or_default());
        }
        path.exists()
            .then(|| std::fs::read_to_string(path).unwrap_or_default())
    }
}

/// The text of a file, with the bytes that are not UTF-8 replaced, as `check`
/// reads the base.
fn read_lossy(path: &std::path::Path) -> Option<String> {
    std::fs::read(path)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Stops `init` if the key `agents-skills` is set and one of the 12 copy paths
/// is reached through a symbolic link. `init` writes no copy and removes none
/// through a link, as `upgrade` does not, because the link can lead to
/// `.claude/skills/`. Nothing changes.
pub(crate) fn refuse_links(repo: &Repo, h: &Harness) -> Result<(), Fatal> {
    if h.agents_skills.is_none() {
        return Ok(());
    }
    let mut links: Vec<String> = harness::copy_links(&repo.root)
        .into_iter()
        .map(|(_, l)| l)
        .collect();
    links.sort();
    links.dedup();
    if links.is_empty() {
        return Ok(());
    }
    let named: Vec<String> = links.iter().map(|l| format!("`{l}`")).collect();
    Err(Fatal::Refused(format!(
        "{} {} a symbolic link, and each copy in .agents/skills/ must be a real file; init writes and removes no copy through a link. Replace the link, then run `spec-dna init` again. init changes nothing",
        named.join(", "),
        if links.len() == 1 { "is" } else { "are" }
    )))
}

/// The adapter files for a set of adapters. `copy` is true when the key
/// `[harness] agents-skills` is `true`: then the adapter copy in
/// `.agents/skills/` follows the adapter skill, whatever the answer for `skill`.
/// A copy with a hand edit stays, and the plan of the harness names it. With
/// `false`, the plan of the harness removes the copy. With no key, `init` reads
/// no file in `.agents/`.
pub(crate) fn adapter_changes(
    src: &ReadText,
    chosen: &[Adapter],
    types: &[DocType],
    profile: Profile,
    copy: bool,
    system: Option<&str>,
) -> Result<Vec<Change>, Fatal> {
    let read = |p: &str| src(p).unwrap_or_default();
    let exists = |p: &str| src(p).is_some();
    let mut out = Vec::new();
    // An older version wrote a `claude` block that imported AGENTS.md. If
    // AGENTS.md has text of its own, the import stays as a plain line.
    let agents_target = chosen.contains(&Adapter::AgentsMd);
    let claude = adapters::migrate_claude(
        &read(adapters::CLAUDE),
        adapters::has_own_text(&read(adapters::AGENTS)),
    );
    let imports = adapters::imports_agents(&claude);
    // A file that the agent reads through an import keeps no second copy.
    let claude_target = chosen.contains(&Adapter::ClaudeMd) && !(agents_target && imports);
    for (path, target) in [
        (adapters::AGENTS, agents_target),
        (adapters::CLAUDE, claude_target),
    ] {
        let old = read(path);
        let current = if path == adapters::CLAUDE {
            claude.clone()
        } else {
            old.clone()
        };
        let new = if target {
            adapters::upsert_line(&current, profile)
        } else {
            adapters::remove_line(&current)
        };
        if new != old && !(new.is_empty() && !exists(path)) {
            out.push(Change {
                path: path.to_string(),
                created: !exists(path),
                remove: false,
                text: new,
                note: if target {
                    "one generated line".into()
                } else {
                    "remove the generated line".into()
                },
            });
        }
    }
    let skill = read(adapters::SKILL);
    if chosen.contains(&Adapter::Skill) {
        if !skill.is_empty() && !skill.contains("<!-- spec-dna:begin skill ") {
            return Err(Fatal::Usage(format!(
                "{} exists and was not generated by spec-dna; move it first",
                adapters::SKILL
            )));
        }
        let new = adapters::skill_file_for(types, profile, system);
        if skill != new {
            out.push(Change {
                path: adapters::SKILL.into(),
                created: skill.is_empty(),
                remove: false,
                text: new,
                note: "the skill".into(),
            });
        }
    }
    if copy {
        let have = read(adapters::SKILL_COPY);
        if !have.is_empty() && adapters::skill_block_edited(&have).is_none() {
            return Err(Fatal::Usage(format!(
                "{} exists, and spec-dna did not generate it; move it, or set `agents-skills = false` in [harness]",
                adapters::SKILL_COPY
            )));
        }
        let new = adapters::skill_file_for(types, profile, system);
        if have != new && adapters::skill_block_edited(&have) != Some(true) {
            out.push(Change {
                path: adapters::SKILL_COPY.into(),
                created: have.is_empty(),
                remove: false,
                text: new,
                note: "the skill (neutral copy)".into(),
            });
        }
    }
    Ok(out)
}

/// Joins lines that keep their YAML indentation (a source file of this
/// repository indents by 4 spaces, so the YAML lines are strings here).
fn lines(items: &[&str]) -> String {
    items.iter().map(|l| format!("{l}\n")).collect()
}

/// The step that checks out the repository, with the full commit SHA that
/// Dependabot keeps current in this repository. `spec-dna.yml` and
/// `agent-evals.yml` use it, so `init` needs no network. The version tag is in
/// the trailing comment (`AGENTS.md`, "Conventions").
const CHECKOUT_USES: &str = "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1";

/// The step "Install the pinned spec-dna" of the CI jobs, with its indent for
/// a step of a job. With the sum of the release asset in `spec-dna.toml` and
/// no `install-source`, the step downloads the binary and verifies its sum.
/// Otherwise it builds the pin from source.
fn install_step() -> String {
    let download = format!(
        "            curl --fail --silent --show-error --location --output \"$RUNNER_TEMP/$asset\" \"{}/releases/download/v$pin/$asset\"",
        config::DEFAULT_INSTALL_SOURCE
    );
    let build = format!(
        "            cargo install --locked --git \"${{src:-{}}}\" --tag \"v$pin\" spec-dna",
        config::DEFAULT_INSTALL_SOURCE
    );
    lines(&[
        "      - name: Install the pinned spec-dna",
        "        run: |",
        "          pin=$(sed -n 's/^spec-dna = \"\\(.*\\)\"/\\1/p' spec-dna.toml)",
        "          src=$(sed -n 's/^install-source = \"\\(.*\\)\"/\\1/p' spec-dna.toml)",
        "          asset=\"spec-dna-$pin-x86_64-unknown-linux-gnu\"",
        "          sum=$(sed -n \"s/^\\\"$asset\\\" = \\\"\\(.*\\)\\\"/\\1/p\" spec-dna.toml)",
        "          if [ -z \"$src\" ] && [ -n \"$sum\" ]; then",
        &download,
        "            echo \"$sum  $RUNNER_TEMP/$asset\" | sha256sum --check -",
        "            install -D -m 755 \"$RUNNER_TEMP/$asset\" \"$HOME/.local/bin/spec-dna\"",
        "            echo \"$HOME/.local/bin\" >> \"$GITHUB_PATH\"",
        "          else",
        &build,
        "          fi",
    ])
}

/// The GitHub Actions job, as in docs/quickstart.md.
fn github_workflow(base: &str) -> String {
    let check =
        format!("      - run: spec-dna check --base \"origin/${{GITHUB_BASE_REF:-{base}}}\"");
    let head = lines(&[
        "name: Specs",
        "on: pull_request",
        "permissions: {}",
        "jobs:",
        "  spec-dna:",
        "    runs-on: ubuntu-24.04",
        "    permissions:",
        "      contents: read",
        "    steps:",
        &format!("      - uses: {CHECKOUT_USES}"),
        "        with:",
        "          fetch-depth: 0",
        "          persist-credentials: false",
    ]);
    format!("{head}{}{}", install_step(), lines(&[&check]))
}

/// The workflow of the evals: `.github/workflows/agent-evals.yml`.
fn evals_workflow(dir: &str, base: &str) -> String {
    let checkout = lines(&[
        &format!("      - uses: {CHECKOUT_USES}"),
        "        with:",
        "          persist-credentials: false",
    ]);
    skeleton::workflow(dir, base, &checkout, &install_step())
}

/// The local hook of pre-commit.
fn pre_commit_hook() -> String {
    lines(&[
        "- repo: local",
        "  hooks:",
        "    - id: spec-dna",
        "      name: spec-dna check",
        "      entry: spec-dna check --staged",
        "      language: system",
        "      pass_filenames: false",
        "      always_run: true",
    ])
}

/// The hook files that `init` writes or upgrades. A change of `spec-dna.toml`
/// with one of them is still a change of its own (SD503). `init` writes no
/// file for lefthook.
pub const HOOK_FILES: [&str; 2] = [".pre-commit-config.yaml", ".husky/pre-commit"];

/// The value of `[change] large-change` that `init` writes in a new
/// configuration of `standard` and `strict` (design 0.9.0, Q9).
pub const LARGE_CHANGE_DEFAULT: config::LargeChange = config::LargeChange {
    files: 100,
    lines: 10_000,
};

/// The TOML text of a value of `[change] large-change`.
pub fn large_change_toml(value: config::LargeChange) -> String {
    format!("{{ files = {}, lines = {} }}", value.files, value.lines)
}

/// True if the line starts a hook item with the id `spec-dna`: `- id: spec-dna`,
/// with optional quotes and an optional comment.
fn is_spec_dna_hook_item(line: &str) -> bool {
    let text = line.split(" #").next().unwrap_or(line).trim();
    text.strip_prefix("- id:")
        .is_some_and(|v| v.trim().trim_matches(['"', '\'']) == "spec-dna")
}

/// The number of spaces before the first character of a line.
fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The `entry` values of the local hook that `init` writes: the current value
/// and the value of 0.4.1, which `upgrade` replaces.
const HOOK_ENTRIES: [&str; 2] = ["spec-dna check --staged", "spec-dna check"];

/// True if the lines under `- id: spec-dna` are the body that `init` writes: the
/// keys `name`, `entry`, `language: system`, `pass_filenames: false` and
/// `always_run: true`, with one of `HOOK_ENTRIES` as the entry. A hook with
/// another entry (`true`, `bash -c "spec-dna check; npm run deploy"`) or another
/// key (`args`, `stages`) is a hook of the project, whatever its id.
fn is_init_hook_body(body: &[&str]) -> bool {
    let mut entry = false;
    for line in body {
        let text = line.trim();
        if text.is_empty() {
            continue;
        }
        let Some((key, value)) = text.split_once(':') else {
            return false;
        };
        // The raw text of the value must be the text that `init` writes. A `#`,
        // a quote or a comment makes another text, so the hook counts.
        let value = value.trim();
        match key.trim() {
            "name" => {}
            "entry" => {
                if !HOOK_ENTRIES.contains(&value) {
                    return false;
                }
                entry = true;
            }
            "language" => {
                if value != "system" {
                    return false;
                }
            }
            "pass_filenames" => {
                if value != "false" {
                    return false;
                }
            }
            "always_run" => {
                if value != "true" {
                    return false;
                }
            }
            _ => return false,
        }
    }
    entry
}

/// The text of a hook file without the hook of spec-dna (ADR 0040, rule 6): each
/// other line, with no blank line and with no space at the end of a line. For
/// `.husky/pre-commit`, the hook is each line `spec-dna check --staged` and
/// `spec-dna check`. For `.pre-commit-config.yaml`, it is the item with the id
/// `spec-dna` and each line under it, when its body is what `init` writes
/// (`is_init_hook_body`), and then the item `- repo: local` that has no hook
/// left. Another item with this id stays in the text. `check` compares the text
/// of the head with the text of the base.
pub fn hook_file_without_spec_dna(path: &str, text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let mut kept: Vec<&str> = Vec::new();
    if path == ".husky/pre-commit" {
        kept.extend(
            lines
                .iter()
                .filter(|l| !matches!(l.trim(), "spec-dna check --staged" | "spec-dna check")),
        );
    } else {
        let mut i = 0;
        while i < lines.len() {
            if is_spec_dna_hook_item(lines[i]) {
                let col = indent_of(lines[i]);
                let mut end = i + 1;
                while end < lines.len()
                    && (lines[end].trim().is_empty() || indent_of(lines[end]) > col)
                {
                    end += 1;
                }
                if is_init_hook_body(&lines[i + 1..end]) {
                    i = end;
                } else {
                    // The hook runs something that `init` does not write: its
                    // lines stay in the text, so a change of them counts.
                    kept.push(lines[i]);
                    i += 1;
                }
            } else {
                kept.push(lines[i]);
                i += 1;
            }
        }
        // An item `- repo: local` with no hook left goes: its body has no line,
        // or only the key `hooks:`.
        let mut out: Vec<&str> = Vec::new();
        let mut i = 0;
        while i < kept.len() {
            let local = kept[i].trim().split(" #").next().unwrap_or("").trim() == "- repo: local";
            if local {
                let col = indent_of(kept[i]);
                let mut end = i + 1;
                while end < kept.len()
                    && (kept[end].trim().is_empty() || indent_of(kept[end]) > col)
                {
                    end += 1;
                }
                let body: Vec<&str> = kept[i + 1..end]
                    .iter()
                    .map(|l| l.split(" #").next().unwrap_or("").trim())
                    .filter(|l| !l.is_empty() && !l.starts_with('#'))
                    .collect();
                if body.is_empty() || body == ["hooks:"] {
                    i = end;
                    continue;
                }
            }
            out.push(kept[i]);
            i += 1;
        }
        kept = out;
    }
    kept.retain(|l| !l.trim().is_empty());
    kept.iter().map(|l| format!("{l}\n")).collect()
}

/// True if `path` is a file that `init` or `upgrade` writes with
/// `spec-dna.toml`: an adapter, a harness file, a hook file, a starter file of
/// the evals, or a file whose name starts with `spec-dna`. SD503 does not count
/// it as other work, and SD913 does not report it (ADR 0019).
pub fn is_tool_file(config: &Config, path: &str) -> bool {
    adapters::PATHS.contains(&path)
        || harness::is_output_path(path)
        // The 12 copies in `.agents/skills/` are files of the tool only with the
        // key `agents-skills = true` (rule 19 of the change `agents-skills`).
        || (harness::is_copy_path(path) && config.harness.as_ref().is_some_and(Harness::copies_on))
        || HOOK_FILES.contains(&path)
        || path
            .rsplit('/')
            .next()
            .unwrap_or(path)
            .starts_with("spec-dna")
        || config
            .evals
            .as_ref()
            .is_some_and(|e| evals::skeleton_paths(&e.dir).iter().any(|s| s == path))
}

/// The hook that 0.4.1 wrote runs `spec-dna check`, which reads the working
/// tree. A commit can pass while the committed tree fails. The hook of this
/// version runs `spec-dna check --staged`, which reads the index. This
/// function changes the old line of a hook file in place. It changes only the
/// exact line that 0.4.1 wrote. Any other text stays the same.
pub(crate) fn hook_upgrade(src: &ReadText, path: &str) -> Option<Change> {
    let old = src(path)?;
    let (is_old, new_line): (fn(&str) -> bool, &str) = if path == ".husky/pre-commit" {
        (|l| l == "spec-dna check", "spec-dna check --staged")
    } else {
        (
            |l| l == "entry: spec-dna check",
            "entry: spec-dna check --staged",
        )
    };
    let mut changed = false;
    let text: String = old
        .split_inclusive('\n')
        .map(|l| {
            let body = l.trim_end_matches(['\n', '\r']);
            let t = body.trim_start();
            if is_old(t.trim_end()) {
                changed = true;
                let pad = &body[..body.len() - t.len()];
                format!("{pad}{new_line}{}", &l[body.len()..])
            } else {
                l.to_string()
            }
        })
        .collect();
    changed.then(|| Change {
        path: path.to_string(),
        created: false,
        remove: false,
        text,
        note: "the hook of 0.4.1 reads the working tree; it now runs `spec-dna check --staged`"
            .into(),
    })
}

/// Appends the local hook to `.pre-commit-config.yaml`, if `repos:` is its
/// last top-level key. Otherwise returns `None`, and the preview gives the
/// text to add manually.
fn pre_commit_append(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let repos = lines.iter().rposition(|l| l.trim_end() == "repos:")?;
    let after_top = lines[repos + 1..]
        .iter()
        .any(|l| !l.is_empty() && !l.starts_with([' ', '\t', '-', '#']));
    if after_top {
        return None;
    }
    let indent = lines[repos + 1..]
        .iter()
        .find_map(|l| {
            let t = l.trim_start();
            t.starts_with("- repo:").then(|| l.len() - t.len())
        })
        .unwrap_or(2);
    let pad = " ".repeat(indent);
    let block: String = pre_commit_hook()
        .lines()
        .map(|l| format!("{pad}{l}\n"))
        .collect();
    let mut t = text.to_string();
    if !t.ends_with('\n') {
        t.push('\n');
    }
    Some(format!("{t}{block}"))
}

/// The workflow of the check, the file of the `pre-commit` hook and the file of
/// the `husky` hook. `ci_changes` writes them, and `writable_paths` lists them.
const CI_WORKFLOW: &str = ".github/workflows/spec-dna.yml";
const PRE_COMMIT_FILE: &str = ".pre-commit-config.yaml";
const HUSKY_FILE: &str = ".husky/pre-commit";

/// The CI and hook files, and the text to add manually.
fn ci_changes(repo: &Repo, plan: &Plan) -> (Vec<Change>, Vec<String>) {
    let mut out = Vec::new();
    let mut manual = Vec::new();
    let read = |p: &str| std::fs::read_to_string(repo.root.join(p)).ok();
    match plan.ci.as_str() {
        "github" => {
            let path = CI_WORKFLOW;
            let text = github_workflow(&plan.base);
            match read(path) {
                None => out.push(Change {
                    path: path.into(),
                    created: true,
                    remove: false,
                    text,
                    note: "the CI job: `spec-dna check --base`".into(),
                }),
                // A workflow of the project stays as it is.
                Some(old) if old != text => manual.push(format!(
                    "{path} exists and differs from the job of this version; init does not change it"
                )),
                Some(_) => {}
            }
        }
        "gitlab" => manual.push(format!(
            "Add this job to .gitlab-ci.yml:\nspec-dna:\n  stage: test\n  script:\n    - cargo install --locked --git {} --tag v{VERSION}\n    - git fetch origin \"${{CI_MERGE_REQUEST_TARGET_BRANCH_NAME:-{}}}\"\n    - spec-dna check --base \"origin/${{CI_MERGE_REQUEST_TARGET_BRANCH_NAME:-{}}}\"\n  rules:\n    - if: $CI_PIPELINE_SOURCE == \"merge_request_event\"",
            config::DEFAULT_INSTALL_SOURCE,
            plan.base,
            plan.base
        )),
        _ => {}
    }
    match plan.hook.as_str() {
        "pre-commit" => {
            let path = PRE_COMMIT_FILE;
            let old = read(path).unwrap_or_default();
            if old.contains("entry: spec-dna check") {
                out.extend(hook_upgrade(&disk(repo), path));
            } else if old.is_empty() {
                out.push(Change {
                    path: path.into(),
                    created: true,
                    remove: false,
                    text: format!("repos:\n{}", indent2(&pre_commit_hook())),
                    note: "a local hook: `spec-dna check --staged`".into(),
                });
            } else if let Some(text) = pre_commit_append(&old) {
                out.push(Change {
                    path: path.into(),
                    created: false,
                    remove: false,
                    text,
                    note: "a local hook at the end: `spec-dna check --staged`".into(),
                });
            } else {
                manual.push(format!(
                    "Add this hook under `repos:` in .pre-commit-config.yaml:\n{}",
                    indent2(&pre_commit_hook()).trim_end()
                ));
            }
        }
        "husky" => {
            let path = HUSKY_FILE;
            let old = read(path).unwrap_or_default();
            if old.lines().any(|l| l.trim() == "spec-dna check") {
                out.extend(hook_upgrade(&disk(repo), path));
            } else if !old.lines().any(|l| l.trim() == "spec-dna check --staged") {
                let mut t = old.clone();
                if !t.is_empty() && !t.ends_with('\n') {
                    t.push('\n');
                }
                t.push_str("spec-dna check --staged\n");
                out.push(Change {
                    path: path.into(),
                    created: old.is_empty(),
                    remove: false,
                    text: t,
                    note: "one line: `spec-dna check --staged`".into(),
                });
            }
        }
        "lefthook" => manual.push(
            "Add this command to lefthook.yml:\npre-commit:\n  commands:\n    spec-dna:\n      run: spec-dna check --staged".into(),
        ),
        _ => {}
    }
    (out, manual)
}

/// The path of the workflow of the evals.
const EVALS_WORKFLOW: &str = ".github/workflows/agent-evals.yml";

/// The 2 commands that enable the CI runs of the evals.
const EVALS_COMMANDS: [&str; 2] = [
    "gh secret set ANTHROPIC_API_KEY",
    "gh variable set SPEC_DNA_EVALS --body true",
];

/// The starter files of the answer `skeleton`, and the notes. `init` writes
/// a file once: a path that exists stays, and a note names it. The workflow
/// is only for the CI answer `github` (D43). With a current table, `init`
/// writes no file. `tests` holds the globs of `[evidence] tests` that the new
/// configuration has.
fn skeleton_changes(repo: &Repo, plan: &Plan, tests: &[String]) -> (Vec<Change>, Vec<String>) {
    let dir = plan.evals_table.dir.as_str();
    let mut notes = Vec::new();
    if plan.evals == EvalsAnswer::None {
        if plan.evals_current {
            notes.push(format!(
                "`init` removes the table `[evals]`. The files in `{dir}/` stay. Delete them by hand if you do not need them"
            ));
        }
        return (Vec::new(), notes);
    }
    if plan.evals_current {
        return (Vec::new(), notes);
    }
    if dir != config::DEFAULT_EVALS_DIR {
        notes.push(format!(
            "`{}/` holds files of the project, so `[evals] dir` is `{dir}`",
            config::DEFAULT_EVALS_DIR
        ));
    }
    let pathspecs: Vec<String> = crate::git::glob_pathspecs(tests)
        .iter()
        .map(|p| harness::shell_quote(p))
        .collect();
    let paths = evals::skeleton_paths(dir);
    let mut files = vec![
        (
            paths[0].clone(),
            skeleton::check_sh(&pathspecs),
            "the checks of the evals",
        ),
        (
            paths[1].clone(),
            skeleton::example_json(dir),
            "an example eval",
        ),
        (
            paths[2].clone(),
            skeleton::NOTES.to_string(),
            "the fixture of the example eval",
        ),
    ];
    if plan.ci == "github" {
        files.push((
            paths[3].clone(),
            evals_workflow(dir, &plan.base),
            "the CI job of the evals: it runs only if the variable SPEC_DNA_EVALS is true",
        ));
    }
    let mut out = Vec::new();
    for (path, text, note) in files {
        if repo.root.join(&path).exists() {
            notes.push(format!("{path} exists, so `init` did not write it"));
        } else {
            out.push(Change {
                path,
                created: true,
                remove: false,
                text,
                note: note.into(),
            });
        }
    }
    (out, notes)
}

fn indent2(text: &str) -> String {
    text.lines().map(|l| format!("  {l}\n")).collect()
}

/// Reads one answer from the terminal. An empty line or the end of the input
/// keeps the default.
struct Ask<'a> {
    input: &'a mut dyn BufRead,
    out: &'a mut dyn Write,
}

impl Ask<'_> {
    fn line(&mut self, prompt: &str, default: &str) -> String {
        let _ = write!(self.out, "{prompt} [{default}]: ");
        let _ = self.out.flush();
        let mut s = String::new();
        match self.input.read_line(&mut s) {
            Ok(n) if n > 0 && !s.trim().is_empty() => s.trim().to_string(),
            _ => default.to_string(),
        }
    }

    fn say(&mut self, text: &str) {
        let _ = writeln!(self.out, "{text}");
    }
}

fn list(items: &[String]) -> String {
    items.join(", ")
}

fn words(s: &str) -> Vec<String> {
    s.split([',', ' '])
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Reads the answer to question 2. `custom` needs the layers of a current
/// `spec-dna.toml`.
fn parse_graph(w: &str, plan: &Plan) -> Result<GraphChoice, String> {
    let g = GraphChoice::from_name(w)
        .ok_or_else(|| format!("graph `{w}`: use small, default or custom"))?;
    if g == GraphChoice::Custom && plan.custom.is_none() {
        return Err(
            "graph `custom` keeps the layers of the current spec-dna.toml, and there is none: use small or default (or `init --reconfigure` on an existing file)".into(),
        );
    }
    Ok(g)
}

/// Reads the answer to question 3: the names of the folders of
/// `requirements/`, or `none`.
fn parse_areas(v: &[String]) -> Result<Vec<String>, String> {
    if v.len() == 1 && v[0] == "none" {
        return Ok(Vec::new());
    }
    let mut out: Vec<String> = Vec::new();
    for a in v {
        if a.is_empty()
            || a == "none"
            || a == "."
            || a == ".."
            || a.contains(['/', '\\'])
            || a.trim() != a
        {
            return Err(format!(
                "area `{a}`: write the name of one folder of requirements/, or `none`"
            ));
        }
        if out.contains(a) {
            return Err(format!("area `{a}` is listed twice"));
        }
        out.push(a.clone());
    }
    Ok(out)
}

fn areas_value(areas: &[String]) -> String {
    if areas.is_empty() {
        "none".into()
    } else {
        list(areas)
    }
}

/// Reads the answer to question 4.
fn parse_policy(w: &str) -> Result<ChangePolicy, String> {
    Ok(match w {
        "three-class" => ChangePolicy::ThreeClass,
        "two-class" => ChangePolicy::TwoClass,
        "none" => ChangePolicy::None,
        _ => {
            return Err(format!(
                "change policy `{w}`: use three-class, two-class or none"
            ));
        }
    })
}

/// Reads the answer to question 5.
fn parse_gate(w: &str) -> Result<Gate, String> {
    Ok(match w {
        "block" => Gate::Block,
        "warn" => Gate::Warn,
        "off" => Gate::Off,
        _ => return Err(format!("gate `{w}`: use block, warn or off")),
    })
}

fn parse_evidence(w: &str) -> Result<Option<Option<Severity>>, String> {
    Ok(match w {
        "profile" => None,
        "off" => Some(None),
        "warning" => Some(Some(Severity::Warning)),
        "error" => Some(Some(Severity::Error)),
        _ => {
            return Err(format!(
                "evidence `{w}`: use profile, off, warning or error"
            ));
        }
    })
}

fn parse_style(w: &str) -> Result<Style, String> {
    Ok(match w {
        "covers" => Style::Covers,
        "verified-by" => Style::VerifiedBy,
        "both" => Style::Both,
        _ => return Err(format!("link style `{w}`: use covers, verified-by or both")),
    })
}

/// The `[budgets.area]` that `init` writes for a new project (design 0.8.0,
/// D55): `standard` 60,000 and 120,000 characters, `strict` 40,000 and 80,000,
/// and none in `lite`. The budget level scales it as it scales the budget of a
/// type: relaxed by 2, tight by 0.5, and `off` writes none.
fn area_budget_of(profile: Profile, level: Budgets) -> Option<(u32, u32)> {
    let (soft, hard) = match profile {
        Profile::Lite => return None,
        Profile::Standard => (60_000, 120_000),
        Profile::Strict => (40_000, 80_000),
    };
    match level {
        Budgets::Off => None,
        Budgets::Relaxed => Some((soft * 2, hard * 2)),
        Budgets::Tight => Some((soft / 2, hard / 2)),
        Budgets::Default => Some((soft, hard)),
    }
}

fn parse_budgets(w: &str) -> Result<Budgets, String> {
    Ok(match w {
        "default" => Budgets::Default,
        "relaxed" => Budgets::Relaxed,
        "tight" => Budgets::Tight,
        "off" => Budgets::Off,
        _ => {
            return Err(format!(
                "budget level `{w}`: use default, relaxed, tight or off"
            ));
        }
    })
}

/// The words of the adapters of question 10 for a profile. `lite` has no value
/// `agents-skills` (rule 8 of the change `agents-skills`).
fn adapter_words(profile: Profile) -> &'static str {
    match profile {
        Profile::Lite => "agents-md, claude-md, skill, none",
        Profile::Standard | Profile::Strict => "agents-md, claude-md, skill, agents-skills, none",
    }
}

fn parse_adapters(v: &[String], profile: Profile) -> Result<Vec<Adapter>, String> {
    let mut out = Vec::new();
    for w in v {
        if w == "none" {
            continue;
        }
        let a = ADAPTERS
            .iter()
            .find(|x| x.1 == w && (profile != Profile::Lite || x.0 != Adapter::AgentsSkills))
            .ok_or_else(|| {
                // The message has `or` before the last word.
                let words = adapter_words(profile);
                let (head, last) = words.rsplit_once(", ").unwrap_or(("", words));
                format!("adapter `{w}`: use {head} or {last}")
            })?;
        out.push(a.0);
    }
    Ok(out)
}

fn adapter_names(v: &[Adapter]) -> Vec<String> {
    if v.is_empty() {
        return vec!["none".into()];
    }
    v.iter()
        .map(|a| ADAPTERS.iter().find(|x| x.0 == *a).unwrap().1.to_string())
        .collect()
}

fn check_choice(what: &str, w: &str, allowed: &[&str]) -> Result<String, String> {
    if allowed.contains(&w) {
        Ok(w.to_string())
    } else {
        Err(format!("{what} `{w}`: use {}", allowed.join(", ")))
    }
}

fn parse_level(w: &str) -> Result<Level, String> {
    Level::from_name(w).ok_or_else(|| format!("harness level `{w}`: use none, lean or full"))
}

/// The line of question 13: one `role=model[:effort]` word for each role of
/// the level.
fn models_line(h: &Harness) -> String {
    let lean = Role::ALL.into_iter().filter(|r| !r.full_only());
    let full = Role::ALL.into_iter().filter(|r| r.full_only());
    let mut out = Vec::new();
    for r in lean.chain(full).filter(|r| h.has_role(*r)) {
        let c = h.cfg(r);
        let mut w = format!("{}={}", r.key(), c.model.name());
        if r != Role::Helper && c.model != Model::None {
            w += &format!(":{}", c.effort.name());
        }
        out.push(w);
    }
    out.join(" ")
}

/// Applies `role=model[:effort]` words to the harness. The word `advisor=none`
/// of an old answer file has no effect. Another `advisor` word is an error (ADR
/// 0062).
fn apply_models(h: &mut Harness, words: &[String]) -> Result<(), String> {
    for w in words {
        let (key, value) = w
            .split_once('=')
            .ok_or_else(|| format!("`{w}`: write role=model[:effort]"))?;
        if let Some(gone) = GoneRole::from_key(key) {
            return Err(gone.word_message());
        }
        if key == "advisor" {
            if value.split([':', '/']).next() == Some("none") {
                continue;
            }
            return Err(ADVISOR_WORD.to_string());
        }
        let role = Role::from_key(key).ok_or_else(|| {
            let keys: Vec<&str> = Role::ALL.iter().map(|r| r.key()).collect();
            format!("unknown role `{key}`; use {}", keys.join(", "))
        })?;
        if h.level != Level::None && !h.level.includes(role) {
            return Err(format!("role `{key}` is in level full"));
        }
        // A suffix with a digit belongs to the model id, for example `-v1:0`.
        // A suffix with no digit, or an empty one, must be an effort.
        let (spec, effort) = match value.rsplit_once(':') {
            Some((m, e)) => match Effort::from_name(e) {
                Some(x) => (m, Some(x)),
                None if !e.bytes().any(|b| b.is_ascii_digit()) => {
                    return Err(format!(
                        "`{w}`: unknown effort `{e}`; use low, medium, high, xhigh, max or inherit"
                    ));
                }
                None => (value, None),
            },
            None => (value, None),
        };
        let model = spec;
        if model.is_empty() {
            return Err(format!("`{w}`: the model is empty"));
        }
        if role == Role::Helper && effort.is_some() {
            return Err(format!("`{w}`: the role `helper` has no effort"));
        }
        let c = h.cfg_mut(role);
        c.model = Model::parse(model);
        if let Some(e) = effort {
            c.effort = e;
        }
    }
    Ok(())
}

/// Reads the `[harness]` table that the harness renders, with the rules of
/// `spec-dna.toml`. It reports a model or an effort that the file does not
/// accept as a usage error.
fn validate_harness(h: &Harness) -> Result<(), String> {
    let t: toml::Table = h
        .toml_section()
        .parse()
        .map_err(|e: toml::de::Error| e.to_string())?;
    match t.get("harness") {
        Some(v) => Harness::parse(v).map(|_| ()),
        None => Ok(()),
    }
}

/// The harness files that exist: (path, text) of `CLAUDE.md`,
/// `.claude/settings.json`, `REVIEW.md`, `.claude/agents/*.md` and
/// `.claude/skills/*/SKILL.md`. The adapter skill is not one of them. The
/// 12 copies in `.agents/skills/` are, when they exist.
fn harness_existing(repo: &Repo) -> Vec<(String, String)> {
    let read = |p: &str| {
        if harness::is_copy_path(p) {
            read_lossy(&repo.root.join(p))
        } else {
            std::fs::read_to_string(repo.root.join(p)).ok()
        }
    };
    let mut out = Vec::new();
    for p in [harness::CLAUDE, harness::SETTINGS, harness::REVIEW] {
        if let Some(t) = read(p) {
            out.push((p.to_string(), t));
        }
    }
    let names = |dir: &str| -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(repo.root.join(dir))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        names.sort();
        names
    };
    for n in names(harness::AGENTS_DIR) {
        let p = format!("{}{n}", harness::AGENTS_DIR);
        if harness::wanted(&p)
            && let Some(t) = read(&p)
        {
            out.push((p, t));
        }
    }
    // The copies in `.agents/skills/`. `harness::plan` reads them with the key only.
    for dir in [harness::SKILLS_DIR, harness::NEUTRAL_DIR] {
        for n in names(dir) {
            let p = format!("{dir}{n}/SKILL.md");
            if harness::wanted(&p)
                && let Some(t) = read(&p)
            {
                out.push((p, t));
            }
        }
    }
    out
}

/// Turns off each role whose agent name belongs to a file that spec-dna did
/// not generate, and tells why. With `outside_level`, only a role that the
/// level does not include changes: the configuration set the other roles, and
/// a conflict with them is an error of `plan`.
fn apply_conflicts(
    h: &mut Harness,
    existing: &[(String, String)],
    outside_level: bool,
) -> Vec<String> {
    let mut notes = Vec::new();
    for (role, path) in harness::name_conflicts(existing) {
        if outside_level && h.level.includes(role) {
            continue;
        }
        let Some(def) = role.agent() else { continue };
        h.cfg_mut(role).model = Model::None;
        notes.push(format!(
            "{path} holds the agent `{}`, and spec-dna did not generate it: the role `{}` is none",
            def.name,
            role.key()
        ));
    }
    notes
}

/// The defaults of the harness for a new configuration of `profile`: level
/// `lean`, the models of the table, the deny rule for notebooks, the main model
/// of an existing `.claude/settings.json`, and no role over a file of the
/// project. Returns
/// the harness and the reasons of the roles that are off.
fn harness_defaults(repo: &Repo, existing: &[(String, String)]) -> (Harness, Vec<String>) {
    let mut h = Harness::new(Level::Lean);
    let notebooks = repo
        .git
        .ls_files()
        .is_ok_and(|f| f.iter().any(|e| e.0.ends_with(".ipynb")));
    if !notebooks {
        h.deny.push("NotebookEdit".into());
    }
    let settings = existing
        .iter()
        .find(|e| e.0 == harness::SETTINGS)
        .and_then(|e| json::parse(&e.1).ok());
    if let Some(v) = settings {
        let pick = |key: &str| {
            v.get(key)
                .as_str()
                .filter(|m| !m.is_empty() && !m.contains(char::is_whitespace))
                .filter(|m| !matches!(*m, "none" | "inherit"))
                .map(str::to_string)
        };
        if let Some(m) = pick("model") {
            // The effort of the orchestrator applies to its model. An entry
            // of `[harness.efforts]` for the same model would have no effect.
            let base = m.split('[').next().unwrap_or(&m).to_string();
            h.efforts
                .retain(|(k, _)| k.split('[').next().unwrap_or(k) != base);
            h.cfg_mut(Role::Orchestrator).model = Model::Id(m);
        }
    }
    let notes = apply_conflicts(&mut h, existing, false);
    (h, notes)
}

/// Refuses the harness if git ignores a file that it writes: each generated
/// file, `CLAUDE.md` and the settings file. A team could not commit it.
pub(crate) fn refuse_ignored(repo: &Repo, h: &Harness) -> Result<(), Fatal> {
    let mut paths: Vec<String> = harness::generated_files(h)
        .into_iter()
        .map(|g| g.path)
        .collect();
    // At the level `none`, `init` writes the copies only.
    if h.level != Level::None {
        paths.push(harness::CLAUDE.to_string());
        paths.push(harness::SETTINGS.to_string());
    }
    for p in paths {
        if repo.git.is_ignored(&p) {
            return Err(Fatal::Usage(format!(
                "git ignores {p}, so the harness files cannot be committed; remove the ignore rule, or choose the harness level none"
            )));
        }
    }
    Ok(())
}

/// The harness plan of `init`, merged into the list of changes.
pub(crate) struct HarnessRun {
    level: Level,
    /// The first version of spec-dna that has the hooks of the configuration.
    hooks_version: &'static str,
    pub(crate) plan: harness::Plan,
    notes: Vec<String>,
}

/// Plans the harness files and merges them into `changes`. The text of
/// `CLAUDE.md` after the adapter line is the input of the plan, and the two
/// changes of `CLAUDE.md` become one. Returns `None` if the harness is off and
/// nothing of it is installed.
fn plan_harness(
    repo: &Repo,
    new: &Harness,
    old: Option<&Harness>,
    notes: &[String],
    mode: harness::Mode,
    changes: &mut Vec<Change>,
) -> Result<Option<HarnessRun>, Fatal> {
    let existing = harness_existing(repo);
    let installed = harness::is_installed(&existing);
    // The key `agents-skills` keeps the copies at the level `none`: with `true`
    // `init` writes them, and with `false` it removes them.
    if new.level == Level::None
        && new.agents_skills.is_none()
        && !(mode == harness::Mode::Reconfigure && installed)
    {
        return Ok(None);
    }
    if new.level != Level::None || new.copies_on() {
        refuse_ignored(repo, new)?;
    }
    harness_run(existing, new, old, notes, mode, changes).map(Some)
}

/// The part of `plan_harness` that reads no disk and no git: the files in
/// `existing` and the changes of the adapter step give the plan of the harness.
/// `upgrade` calls it with the files of a tree.
pub(crate) fn harness_run(
    mut existing: Vec<(String, String)>,
    new: &Harness,
    old: Option<&Harness>,
    notes: &[String],
    mode: harness::Mode,
    changes: &mut Vec<Change>,
) -> Result<HarnessRun, Fatal> {
    if let Some(c) = changes.iter().find(|c| c.path == harness::CLAUDE) {
        existing.retain(|e| e.0 != harness::CLAUDE);
        existing.push((harness::CLAUDE.to_string(), c.text.clone()));
    }
    let mut plan = harness::plan(&existing, old, new, mode).map_err(Fatal::Usage)?;
    // The adapter step can create `CLAUDE.md`, and then the harness step sees a
    // file. The preview must say that the file is new.
    let claude_is_new = changes
        .iter()
        .any(|c| c.path == harness::CLAUDE && c.created);
    for c in plan
        .changes
        .iter_mut()
        .filter(|c| c.path == harness::CLAUDE)
    {
        if claude_is_new && c.action == harness::Action::Change {
            c.action = harness::Action::Create;
        }
    }
    for c in &plan.changes {
        let remove = c.action == harness::Action::Remove;
        match changes.iter_mut().find(|x| x.path == c.path) {
            Some(x) => {
                x.text = c.text.clone();
                x.remove = remove;
                x.note = format!("{}; {}", x.note, c.note);
            }
            None => changes.push(Change {
                path: c.path.clone(),
                created: c.action == harness::Action::Create,
                remove,
                text: c.text.clone(),
                note: c.note.clone(),
            }),
        }
    }
    let mut notes = notes.to_vec();
    // The file replaces a built-in subagent, so the person must know it when
    // `init` writes the file. An unchanged file gives no note.
    if let Some(def) = Role::Researcher.agent()
        && plan.changes.iter().any(|c| {
            c.path == def.path()
                && matches!(c.action, harness::Action::Create | harness::Action::Change)
        })
    {
        notes.push(EXPLORE_NOTE.to_string());
    }
    if new.level != Level::None
        && let Some((_, t)) = existing.iter().find(|e| e.0 == harness::SETTINGS)
        && has_workflow_plugin(t)
    {
        notes.push(WORKFLOW_PLUGIN_NOTE.to_string());
    }
    Ok(HarnessRun {
        level: new.level,
        hooks_version: harness::hooks_version(new),
        plan,
        notes,
    })
}

/// Computes the parts that follow a default, from the final answers: the
/// skills follow the policy that `settle_change` leaves, `review-md` follows
/// the file `REVIEW.md` of the project, and `protect-tests` follows the test
/// globs. A part that the file or the person set stays. The call is
/// idempotent.
fn settle_parts(plan: &mut Plan) {
    if plan.harness.level == Level::None {
        return;
    }
    if plan.parts.derive_skills {
        plan.harness.skills = if plan.change_policy == ChangePolicy::None {
            Vec::new()
        } else {
            profile_skills(plan.preset, plan.harness.level, &|s| s.default_on())
                .into_iter()
                .filter(|s| !plan.parts.unmarked_skills.contains(s))
                .collect()
        };
    }
    if plan.parts.derive_review {
        plan.harness.review_md = plan.preset != Profile::Lite && !plan.parts.unmarked_review;
    }
    if plan.parts.derive_protect {
        // `[evidence] tests` is empty only for the link style `verified-by`.
        // An empty list of detected globs renders no table, and the default
        // globs apply. `lite` asks before no edit of a test file.
        plan.harness.protect_tests =
            if plan.style == Style::VerifiedBy || plan.preset == Profile::Lite {
                Protect::Off
            } else {
                Protect::FixBranches
            };
    }
}

/// Sets the key `[harness] agents-skills` from the answer to question 10 (rules 7,
/// 10 and 11 of the change `agents-skills`). The value gives `true`. Without the
/// value, a file that has the key gets `false`, and a file with no key gets none.
/// `lite` has no value, so a key that a person set there stays. At the level
/// `none`, the question about the parts does not run, so the skills of the copies
/// are the skills that are on by default in the release. The call is idempotent.
fn settle_agents_skills(plan: &mut Plan) {
    if plan.profile == Profile::Lite {
        return;
    }
    let asked = plan.adapters.contains(&Adapter::AgentsSkills);
    let key = plan.harness.agents_skills;
    plan.harness.agents_skills = match (asked, key) {
        (true, _) => Some(true),
        (false, Some(_)) => Some(false),
        (false, None) => None,
    };
    if asked && plan.harness.level == Level::None && plan.parts.derive_skills {
        plan.harness.skills = if plan.change_policy == ChangePolicy::None {
            Vec::new()
        } else {
            profile_skills(plan.preset, Level::Lean, &|s| s.default_on())
                .into_iter()
                .filter(|s| !plan.parts.unmarked_skills.contains(s))
                .collect()
        };
    }
}

/// The notes of the profile (ADR 0023). `strict` with the answer `skeleton`
/// writes no eval pack, so a note names `eval pack`. `--reconfigure` with
/// another profile keeps the current values, so a note says that the preset is
/// for a new project. The note on `eval pack` goes when the folder
/// `<dir>/pack/` exists. The call is idempotent.
fn profile_notes(plan: &mut Plan, pack_exists: bool) {
    let mut add = |n: String| {
        if !plan.notes.contains(&n) {
            plan.notes.push(n);
        }
    };
    let mut new = Vec::new();
    if plan.profile == Profile::Strict && plan.evals == EvalsAnswer::Skeleton && !pack_exists {
        new.push(format!(
            "the profile `strict` uses the verdicts of the skills; run `spec-dna eval pack` to write the {} evals of the pack into `{}/pack/` before `spec-dna eval run --ab` (docs/evals.md)",
            crate::eval_pack::all().len(),
            plan.evals_table.dir
        ));
    }
    if plan.kind == "reconfigure" && plan.profile != plan.preset {
        new.push(format!(
            "the profile `{}` sets other defaults only for a new project; answer questions 4, 5, 12, 13 and 14 to change them (docs/profiles.md)",
            plan.profile.name()
        ));
    }
    for n in new {
        add(n);
    }
}

/// The level `none` asks no question 14. A new configuration then has no
/// evals. With `--reconfigure`, the current state stays: a file that has the
/// table `[evals]` keeps it.
fn settle_evals(plan: &mut Plan) {
    if plan.harness.level == Level::None && !plan.evals_current {
        plan.evals = EvalsAnswer::None;
    }
}

/// The parts of the harness whose files exist with no marker. The default
/// leaves them out, and a note names each file. A skill or `REVIEW.md` that
/// spec-dna generated has a marker, so it is no conflict.
fn unmarked_parts(plan: &mut Plan, existing: &[(String, String)]) {
    plan.parts.unmarked_skills.clear();
    plan.parts.unmarked_review = false;
    for (path, text) in existing {
        if harness::has_marker(text) {
            continue;
        }
        if path == harness::REVIEW && plan.parts.derive_review {
            plan.parts.unmarked_review = true;
            plan.harness_notes.push(format!(
                "{path} exists, and spec-dna did not generate it: `review-md` is false. Move the file to get the generated one"
            ));
        } else if let Some(s) = Skill::ALL
            .into_iter()
            .find(|s| s.path() == *path && plan.parts.derive_skills)
        {
            plan.parts.unmarked_skills.push(s);
            plan.harness_notes.push(format!(
                "{path} exists, and spec-dna did not generate it: the skill `{}` is not in `skills`. Move the file to get the generated one",
                s.key()
            ));
        }
    }
}

/// The line of question 12 for the parts, as it is the default: `skills=none`
/// or the names with commas, then `review-md` and `protect-tests`.
fn parts_line(h: &Harness) -> String {
    let skills = if h.skills.is_empty() {
        "none".to_string()
    } else {
        h.skills
            .iter()
            .map(|s| s.key())
            .collect::<Vec<_>>()
            .join(",")
    };
    format!(
        "skills={skills} review-md={} protect-tests={}",
        h.review_md,
        h.protect_tests.name()
    )
}

/// Reads the names of `skills`: each name once, in the order of `Skill`.
fn parse_skills(names: &[String]) -> Result<Vec<Skill>, String> {
    let mut out: Vec<Skill> = Vec::new();
    for n in names {
        let s = Skill::from_key(n).ok_or_else(|| {
            harness::gone_skill_answer_message(n)
                .unwrap_or_else(|| format!("unknown skill `{n}`; use {}", harness::skill_keys()))
        })?;
        if out.contains(&s) {
            return Err(format!("`skills` lists `{n}` more than once"));
        }
        out.push(s);
    }
    out.sort();
    Ok(out)
}

fn parse_bool_word(what: &str, w: &str) -> Result<bool, String> {
    match w {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("`{what}` must be true or false, not `{w}`")),
    }
}

fn parse_protect(w: &str) -> Result<Protect, String> {
    Protect::from_name(w)
        .ok_or_else(|| format!("`protect-tests` must be fix-branches, always or off, not `{w}`"))
}

/// Applies the `key=value` words of the parts line of question 12. A word
/// that is not in the line keeps the default.
fn apply_parts(plan: &mut Plan, words: &[String]) -> Result<(), String> {
    for w in words {
        let (key, value) = w
            .split_once('=')
            .ok_or_else(|| format!("`{w}`: write key=value"))?;
        match key {
            "skills" => {
                let names: Vec<String> = value
                    .split(',')
                    .filter(|n| !n.is_empty() && *n != "none")
                    .map(str::to_string)
                    .collect();
                plan.harness.skills = parse_skills(&names)?;
                plan.parts.derive_skills = false;
            }
            "review-md" => {
                plan.harness.review_md = parse_bool_word("review-md", value)?;
                plan.parts.derive_review = false;
            }
            "protect-tests" => {
                plan.harness.protect_tests = parse_protect(value)?;
                plan.parts.derive_protect = false;
            }
            other => {
                return Err(format!(
                    "unknown part `{other}`; use skills, review-md, protect-tests"
                ));
            }
        }
    }
    Ok(())
}

/// The bytes of the skill listing that `skills` adds to each request. It
/// counts each skill of the list.
fn skill_listing_bytes(skills: &[Skill]) -> usize {
    skills
        .iter()
        .map(|s| format!("- {}: {}\n", s.name(), harness_text::description(*s)).len())
        .sum()
}

/// The skills that a profile and a level propose (D37, D39, ADR 0023). `on`
/// gives the default of a skill: the caller passes `|s| s.default_on()`, and a
/// test passes a fake table. The level `full` proposes the 11 skills and
/// ignores the verdicts. `lite` proposes `brainstorm`, `write-plan` and
/// `finish` that are on by default. `standard` and `strict` propose each skill
/// that is on by default, also a skill outside D2 with the verdict `on`. The
/// result has the order of D2. The skill `accept` merged into `review` (design
/// 0.8.0, D71), so no profile has a skill for the acceptance.
pub fn profile_skills(profile: Profile, level: Level, on: &dyn Fn(Skill) -> bool) -> Vec<Skill> {
    if level == Level::Full {
        return Skill::ALL.to_vec();
    }
    Skill::ALL
        .into_iter()
        .filter(|s| on(*s))
        .filter(|s| {
            profile != Profile::Lite
                || matches!(s, Skill::Brainstorm | Skill::WritePlan | Skill::Finish)
        })
        .collect()
}

/// The note for a project whose pre-commit hook `typos` can rewrite the hashes
/// of the markers (docs/init.md, "Spell checkers"). The hash is a word to
/// `typos`, which writes its fixes by default.
const TYPOS_NOTE: &str = "the pre-commit hook `typos` can rewrite the 16-digit hashes of the spec-dna markers (`h:<hash>`) and of the lines `tree` and `brief` of `acceptance.toml`. A changed hash makes `check` fail. Under `[default]` in _typos.toml, add this line, or replace the line `extend-ignore-re` that you have (a second line with that key stops `typos`): extend-ignore-re = ['(?:h:|@|tree = \"|brief = \")[0-9a-f]{16}\\b'] (docs/init.md#spell-checkers)";

/// The note `TYPOS_NOTE`, if the project runs the hook `typos` and has no
/// setting for the hashes. `read` gives the text of a file of the project.
/// `init` and `upgrade` both call it.
pub fn typos_note(read: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    detect::typos_unguarded(read).then(|| TYPOS_NOTE.to_string())
}

/// The note for a pre-commit hook that runs the tests and does not run `spec-dna
/// evidence stamp` or `spec-dna evidence run` (design 0.8.1, D89, and 0.8.2,
/// D102). Each commit writes the report again, so the stamp of the report is
/// stale. The note names `evidence run` first, and `evidence stamp` as the
/// alternative.
fn test_hook_note_text(id: &str) -> String {
    format!(
        "the pre-commit hook `{id}` runs the tests. If it writes a report that `[evidence] reports` matches, each commit writes the report again after `spec-dna evidence stamp`, and `check --reports` gives SD614. Run the tests with `spec-dna evidence run`, in the same hook: entry: spec-dna evidence run -- <test command>. It runs the tests and stamps the reports of the run. As an alternative, run the stamp after the tests: entry: sh -c '<test command> && spec-dna evidence stamp' (docs/test-report.md#a-hook-that-runs-the-tests)"
    )
}

/// The notes of `test_hook_note_text`, one for each hook of the pre-commit file
/// that runs the tests and does not stamp. `read` gives the text of a file of
/// the project. `init` and `upgrade` both call it.
pub fn test_hook_notes(read: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    read(".pre-commit-config.yaml")
        .map(|t| detect::test_hooks_without_stamp(&t))
        .unwrap_or_default()
        .iter()
        .map(|id| test_hook_note_text(id))
        .collect()
}

/// The note for a project that also has the plugin Superpowers (D5). A spec-dna
/// skill and a skill of the plugin for the same stage compete.
const WORKFLOW_PLUGIN_NOTE: &str = "`.claude/settings.json` enables a plugin with the word `superpowers`. The description of each spec-dna skill starts with \"In a spec-dna project\", and the adapter skill `spec-dna` states that a spec-dna skill replaces a general skill of the same stage (for `write-plan`, `writing-plans`). Nothing proves that Claude Code selects the spec-dna skill first. `init` does not move a file that the plugin writes, such as `docs/superpowers/specs/`: exclude that folder from the roots.";

/// Returns true if `enabledPlugins` of a `.claude/settings.json` names a
/// plugin with the word `superpowers`, in any case, and does not set it to
/// `false`. `init` reads this file of the project only, never a file of the
/// home folder (D5).
fn has_workflow_plugin(settings: &str) -> bool {
    let Ok(doc) = json::parse(settings) else {
        return false;
    };
    match doc.get("enabledPlugins") {
        json::Value::Obj(items) => items.iter().any(|(k, v)| {
            k.to_ascii_lowercase().contains("superpowers") && *v != json::Value::Bool(false)
        }),
        _ => false,
    }
}

/// The note for `.claude/agents/Explore.md`. Only an agent with the name
/// `Explore` replaces the built-in subagent (ADR 0008).
const EXPLORE_NOTE: &str = "`.claude/agents/Explore.md` replaces the built-in `Explore` subagent of Claude Code, with its model, tools and text. The built-in subagent uses the model of the main session. To remove the file, set `researcher = { claude-code = \"none\" }` in `[harness.roles]` and run `spec-dna init --reconfigure`.";

/// Prints the harness block of the preview, or its summary after a write.
fn print_harness(h: &HarnessRun, with_files: bool) {
    println!("Agent harness: {} (for Claude Code)", h.level.name());
    for n in &h.notes {
        println!("  note: {n}");
    }
    if with_files {
        for c in &h.plan.changes {
            println!("  {} {} ({})", c.action.name(), c.path, c.note);
        }
        if h.plan.changes.is_empty() {
            println!("  no file changes");
        }
    }
    for k in &h.plan.kept {
        println!("  {k}");
    }
    for w in &h.plan.warnings {
        println!("  warning: {w}");
    }
    if h.level != Level::None {
        let what = if h.plan.skill_bytes > 0 {
            "the CLAUDE.md line, the agent descriptions and the skill descriptions"
        } else {
            "the CLAUDE.md line and the agent descriptions"
        };
        println!(
            "  The harness adds about {} bytes to each request of the main session ({what}).",
            h.plan.request_bytes
        );
        println!(
            "  Each teammate needs spec-dna {} or later on PATH for the hooks.",
            h.hooks_version
        );
    }
}

/// The `harness` object of `--json`.
fn harness_json(h: Option<&HarnessRun>, level: Level) -> String {
    let Some(h) = h else {
        return Obj::new()
            .str("level", level.name())
            .raw("files", "[]")
            .strs("kept", &[])
            .strs("warnings", &[])
            .strs("notes", &[])
            .num("request_bytes", 0)
            .end();
    };
    let files = h.plan.changes.iter().map(|c| {
        Obj::new()
            .str("path", &c.path)
            .str("action", c.action.name())
            .str("note", &c.note)
            .end()
    });
    Obj::new()
        .str("level", h.level.name())
        .raw("files", &json::array(files))
        .strs("kept", &h.plan.kept)
        .strs("warnings", &h.plan.warnings)
        .strs("notes", &h.notes)
        .num("request_bytes", h.plan.request_bytes)
        .end()
}

const RESTART: &str =
    "Restart Claude Code. Then check: the header shows the main model, and @ lists the agents.";

/// The error for a word `advisor=<model>` of question 13 (ADR 0062).
const ADVISOR_WORD: &str = "the role `advisor` ended in 0.11.0, because Claude Code turns the advisor feature off on 2027-01-05; remove the word";

/// The words that mark the note that names the layers that `settle` adds.
const ADDED_LAYERS_MARK: &str = "has no layer for the type of a root, so `init` adds ";

/// Makes the roots and the layer graph fit each other. A root of one type, or
/// a mixed root with a `default-type`, needs a layer that has that type. If
/// the graph of `small` or `default` has none, `settle` adds the layer to
/// `plan.extra_layers`: the layer that the default graph has for the type,
/// with its keys and its edges to the layers that the graph has.
/// No root changes. One note names each layer that `init` added and its
/// roots. The names of the layers that `small` and `default` have never
/// collide with such a name, so no case drops a root. `custom` changes no
/// root and adds no layer: the file of the project is the choice. The call
/// is idempotent.
fn settle(plan: &mut Plan) {
    plan.extra_layers.clear();
    plan.notes.retain(|n| !n.contains(ADDED_LAYERS_MARK));
    if plan.layout || plan.graph == GraphChoice::Custom {
        return;
    }
    let graph = plan.layers();
    let choice = plan.graph.name();
    // The note comes from the roots that detection found, also if the graph
    // has no layer for them.
    if has_proposals(&plan.rows) && !plan.notes.iter().any(|n| n == PROPOSALS_NOTE) {
        plan.notes.push(PROPOSALS_NOTE.to_string());
    }
    // The layers to add, each with the roots that need it.
    let mut added: Vec<(layer::Layer, Vec<String>)> = Vec::new();
    for r in &plan.rows {
        let needs = match r.ty {
            Some(t) => t,
            None if !r.no_default_type => r.default_type,
            None => continue,
        };
        if graph.layer_of_type(needs).is_some() {
            continue;
        }
        if let Some((_, roots)) = added.iter_mut().find(|(l, _)| l.types.contains(&needs)) {
            roots.push(r.path.clone());
            continue;
        }
        added.push((default_layer(needs, &graph), vec![r.path.clone()]));
    }
    if !added.is_empty() {
        let items: Vec<String> = added
            .iter()
            .map(|(l, roots)| {
                format!(
                    "`[layers.{}]` with `types = [\"{}\"]` (for the {} {})",
                    l.name,
                    l.types[0].name(),
                    if roots.len() == 1 { "root" } else { "roots" },
                    list_quoted(roots)
                )
            })
            .collect();
        let mut note = format!(
            "the {choice} graph {ADDED_LAYERS_MARK}{}. Each layer is the layer of the default graph for its type; edit or remove it in spec-dna.toml",
            items.join(", ")
        );
        // A file with a `types` list gets the new types, as `layer add` does.
        let grown: Vec<String> = added
            .iter()
            .map(|(l, _)| l.types[0])
            .filter(|t| !plan.kept_types.is_empty() && !plan.kept_types.contains(t))
            .map(|t| t.name().to_string())
            .collect();
        if !grown.is_empty() {
            note.push_str(&format!(
                ". `init` also adds {} to the list `types`",
                list_quoted(&grown)
            ));
        }
        plan.notes.push(note);
    }
    plan.extra_layers = added.into_iter().map(|(l, _)| l).collect();
    // A configuration needs a root. If the answers left none, the project gets
    // the root of a new project.
    if plan.rows.is_empty() {
        plan.rows = layout_rows(&plan.root);
        plan.layout = true;
        plan.notes.push(format!(
            "no detected root fits the {choice} graph: `init` writes the root `{}` of a new project",
            plan.root
        ));
    }
}

/// For a tree that is past `init`: the note that gives the commands to fix SD303
/// where the file has a mixed root with no `default-type`, and a detected
/// folder of one type inside it gets no type from its place. A type has one
/// layer at most, and a layer has one `dir`. So the fix of a type is 2 lines:
/// `layer add` for the layer (if the graph has none), and one `printf` that
/// appends a root of that type, with its status, for each folder of the type.
/// The note gives the commands of the first type. The call reads only.
fn layer_hints(detected: &[Row], roots: &[config::Root], graph: &Graph) -> Option<String> {
    // The folders of each type, in the order of detection.
    let mut groups: Vec<(DocType, Vec<&Row>)> = Vec::new();
    for row in detected {
        let Some(t) = row.ty else { continue };
        // A layer with the type has the folder of its documents, or the
        // project chose it: the note is for a type that no layer has.
        if graph.layer_of_type(t).is_some() || roots.iter().any(|r| r.path == row.path) {
            continue;
        }
        // The deepest root that holds the folder.
        let Some(root) = roots
            .iter()
            .filter(|r| row.path.starts_with(&format!("{}/", r.path)))
            .max_by_key(|r| r.path.len())
        else {
            continue;
        };
        if root.single_type.is_some() || root.default_type.is_some() {
            continue;
        }
        // A layer with this `dir` gives the type to the documents already.
        if graph
            .place_type(&format!("{}/x.md", &row.path[root.path.len() + 1..]))
            .is_some()
        {
            continue;
        }
        match groups.iter_mut().find(|(g, _)| *g == t) {
            Some((_, rows)) => rows.push(row),
            None => groups.push((t, vec![row])),
        }
    }
    let (t, rows) = groups.first()?;
    let t = *t;
    let mut by_hand: Vec<String> = Vec::new();
    let mut name = new_layer_name(t);
    if graph.index(&name).is_some() {
        name = rows[0].path.rsplit('/').next().unwrap_or(&name).to_string();
    }
    for f in linked_from_names(&new_layer_name(t), graph) {
        by_hand.push(format!("`{name}` to `linked-from` of `{f}`"));
    }
    let mut cmds: Vec<String> = vec![format!(
        "spec-dna layer add {name} --types {}{}",
        t.name(),
        layer_add_options(t, graph)
    )];
    // A path with another character needs a quote that `printf` and TOML read
    // in different ways, so it gets no command.
    let safe = |p: &str| {
        p.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
    };
    let (easy, odd): (Vec<&&Row>, Vec<&&Row>) = rows.iter().partition(|r| safe(&r.path));
    if !easy.is_empty() {
        let tables: Vec<String> = easy
            .iter()
            .map(|r| {
                let status = r
                    .status
                    .as_ref()
                    .map(|s| format!("\\nstatus = \"{s}\""))
                    .unwrap_or_default();
                format!(
                    "\\n[[roots]]\\npath = \"{}\"\\ntype = \"{}\"{status}\\n",
                    r.path,
                    t.name()
                )
            })
            .collect();
        cmds.push(format!("printf '{}' >> spec-dna.toml", tables.join("")));
    }
    let more: usize = groups[1..].iter().map(|(_, r)| r.len()).sum();
    let mut note = format!(
        "a mixed root of spec-dna.toml has no `default-type`. A folder inside it has a type that its place does not give, so its documents give SD303. Run these commands in this order, in the directory of `spec-dna.toml`: {}. Then run `spec-dna init` (a new root changes the hook of the harness), and commit `spec-dna.toml`, the skill and the files that `init` changes",
        cmds.iter()
            .map(|c| format!("`{c}`"))
            .collect::<Vec<_>>()
            .join(" and ")
    );
    if !by_hand.is_empty() {
        note.push_str(&format!(
            ". The default graph also has these edges. `layer add` has no option for them, so add them by hand: {}",
            by_hand.join(" and ")
        ));
    }
    if !odd.is_empty() {
        note.push_str(&format!(
            ". The name of {} has a special character, so add a `[[roots]]` table with `type = \"{}\"` for each of them by hand (docs/config.md)",
            list_quoted(&odd.iter().map(|r| r.path.clone()).collect::<Vec<_>>()),
            t.name()
        ));
    }
    if more > 0 {
        note.push_str(&format!(
            ". {more} more folder(s) of other types need the same. Run `spec-dna init` again after these commands, and it gives the commands of the next type"
        ));
    }
    Some(note)
}

/// The layer of the default graph for a type: its name, `keep`, `context` and
/// limits. Its `moves-to` and `linked-from` lists name only the layers that
/// `present` has. A type that the default graph has no layer for gives a layer
/// with the defaults of each key. Only `interface`, `procedure` and `research`
/// can need a layer.
fn default_layer(t: DocType, present: &Graph) -> layer::Layer {
    let default = Graph::default_graph();
    let mut l = match default.layer_of_type(t) {
        Some(i) => default.layers()[i].clone(),
        None => {
            let mut l = layer::Layer::new(t.name());
            l.types.push(t);
            l
        }
    };
    l.moves_to.retain(|n| present.index(n).is_some());
    l.linked_from.retain(|n| present.index(n).is_some());
    l
}

/// The layers of `present` that move to the layer `name` in the default
/// graph. `layer add` writes them with `--moved-from`.
fn moved_from(name: &str, present: &Graph) -> Vec<String> {
    Graph::default_graph()
        .layers()
        .iter()
        .filter(|l| l.moves_to.iter().any(|m| m == name))
        .filter(|l| present.index(&l.name).is_some())
        .map(|l| l.name.clone())
        .collect()
}

/// The layers of `present` that have the layer `name` in their `linked-from`
/// list in the default graph.
fn linked_from_names(name: &str, present: &Graph) -> Vec<String> {
    Graph::default_graph()
        .layers()
        .iter()
        .filter(|l| l.linked_from.iter().any(|m| m == name))
        .filter(|l| present.index(&l.name).is_some())
        .map(|l| l.name.clone())
        .collect()
}

/// The options of `layer add` after `--types` and `--dir` that write the layer
/// of the default graph for a type, with its edges to the layers of `present`.
fn layer_add_options(t: DocType, present: &Graph) -> String {
    let l = default_layer(t, present);
    let mut out = String::new();
    let mut add = |key: &str, value: String| out.push_str(&format!(" --{key} {value}"));
    let from = moved_from(&new_layer_name(t), present);
    if !from.is_empty() {
        add("moved-from", from.join(","));
    }
    if l.keep != layer::Keep::Forever {
        add("keep", l.keep.name().to_string());
    }
    if l.context != layer::ContextMode::Always {
        add("context", l.context.name().to_string());
    }
    if !l.moves_to.is_empty() {
        add("moves-to", l.moves_to.join(","));
    }
    if !l.linked_from.is_empty() {
        add("linked-from", l.linked_from.join(","));
    }
    for (key, n) in [
        ("max-docs", l.max_docs),
        ("max-chars", l.max_chars),
        ("max-started", l.max_started),
        ("stale-days", l.stale_days),
    ] {
        if let Some(n) = n {
            add(key, n.to_string());
        }
    }
    out
}

/// The name of the layer that `settle` adds for a type: the name that the
/// `default` graph gives to the layer of the type, or the name of the type.
fn new_layer_name(t: DocType) -> String {
    Graph::default_graph()
        .layer_of_type(t)
        .map(|i| Graph::default_graph().layers()[i].name.clone())
        .unwrap_or_else(|| t.name().to_string())
}

/// A list of items in backticks, with commas.
fn list_quoted(items: &[String]) -> String {
    items
        .iter()
        .map(|i| format!("`{i}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The note for a folder of proposals or changes. A flat folder of them
/// (`rfcs`, `proposals`) and the prefixes `RFC` and `KEP` give `research`,
/// because the type `intent` is valid only as `intent/<slug>/intent.md`.
const PROPOSALS_NOTE: &str = "a folder of proposals or changes is a `research` root: an intent is valid only as `intent/<slug>/intent.md`. To start an open proposal, run `spec-dna new intent <slug>`";

/// True if a root holds proposals or changes.
fn has_proposals(rows: &[Row]) -> bool {
    const FLAT: [&str; 6] = [
        "rfcs",
        "proposals",
        "changes",
        "tasks",
        "plans",
        "enhancements",
    ];
    const PREFIXES: [&str; 4] = ["RFC", "RFD", "KEP", "PEP"];
    rows.iter().any(|r| {
        let name = r.path.rsplit('/').next().unwrap_or(&r.path);
        r.ty == Some(DocType::Research)
            && (FLAT.contains(&name.to_ascii_lowercase().as_str())
                || PREFIXES.iter().any(|p| has_prefix(r, p)))
    })
}

/// The notes of the preview: why `init` left a root out, and how to start a
/// proposal.
fn notes(plan: &Plan) -> Vec<String> {
    let mut out = plan.notes.clone();
    if has_proposals(&plan.rows) && !out.iter().any(|n| n == PROPOSALS_NOTE) {
        out.push(PROPOSALS_NOTE.into());
    }
    out.extend(plan.codeowners().map(|l| codeowners_note(&l)));
    out
}

/// True if a legacy id of a root starts with the prefix (`RFC-{n}`).
fn has_prefix(r: &Row, prefix: &str) -> bool {
    r.legacy_ids.iter().any(|l| {
        l.split_once('|')
            .map_or(l.as_str(), |(a, _)| a)
            .starts_with(&format!("{prefix}-"))
    })
}

/// Edits a row with `key=value` words: `path`, `type` (a type or `mixed`),
/// `default-type`, `status`, `exclude`, `legacy-ids` and `legacy-keys` (lists
/// with commas).
fn edit_row(r: &mut Row, edits: &str) -> Result<(), String> {
    for w in edits.split_whitespace() {
        let (k, v) = w
            .split_once('=')
            .ok_or_else(|| format!("`{w}`: write key=value"))?;
        let items = || -> Vec<String> {
            v.split(',')
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        };
        match k {
            "path" => r.path = v.trim_matches('/').to_string(),
            "type" if v == "mixed" => r.ty = None,
            "type" => {
                let t = DocType::from_name(v)
                    .ok_or_else(|| format!("unknown type `{v}`; {}", DocType::unknown_hint(v)))?;
                r.ty = Some(t);
                r.default_type = t;
                retype(r);
            }
            "default-type" => {
                r.default_type = DocType::from_name(v)
                    .ok_or_else(|| format!("unknown type `{v}`; {}", DocType::unknown_hint(v)))?;
                r.no_default_type = false;
                retype(r);
            }
            "status" => {
                if r.ty.is_none() && r.no_default_type && !v.is_empty() && v != "none" {
                    return Err(
                        "a mixed root with no default type has no status: set `default-type` first"
                            .into(),
                    );
                }
                r.status = (!v.is_empty() && v != "none").then(|| v.to_string());
            }
            "exclude" => r.exclude = items(),
            "legacy-ids" => r.legacy_ids = items(),
            "legacy-keys" => r.legacy_keys = items(),
            _ => return Err(format!("`{k}` is not a key of a row")),
        }
    }
    Ok(())
}

/// When the type of a row changes, the status, the status map and the section
/// keys keep only the values that the new types allow.
fn retype(r: &mut Row) {
    let types = r.types();
    let ok = |s: &str| types.iter().any(|t| t.statuses().contains(&s));
    if r.status
        .as_deref()
        .is_some_and(|s| !r.default_type.statuses().contains(&s))
    {
        r.status = match r.default_type {
            DocType::Decision => Some("proposed".into()),
            DocType::Intent | DocType::Spec | DocType::Plan => Some("draft".into()),
            t if t.has_status() => Some("active".into()),
            _ => None,
        };
    }
    if !r.default_type.has_status() {
        r.status = None;
    }
    r.status_map.retain(|(from, to)| {
        ok(to) && !types.iter().all(|t| t.statuses().contains(&from.as_str()))
    });
    r.required_off.retain(|t| types.contains(t));
    r.extra
        .retain(|e| !e.starts_with("required-sections") && !e.starts_with("amendment-sections"));
}

fn row_line(r: &Row) -> String {
    let ty = match r.ty {
        Some(t) => t.name().to_string(),
        None if r.no_default_type => "mixed, no default type".to_string(),
        None => format!("mixed, default {}", r.default_type.name()),
    };
    let mut extra = Vec::new();
    if let Some(s) = &r.status {
        extra.push(format!("status {s}"));
    }
    if !r.legacy_ids.is_empty() {
        extra.push(format!("ids {}", list(&r.legacy_ids)));
    }
    if !r.legacy_keys.is_empty() {
        extra.push(format!("keys {}", list(&r.legacy_keys)));
    }
    if !r.status_map.is_empty() {
        let m: Vec<String> = r
            .status_map
            .iter()
            .map(|(a, b)| format!("{a}->{b}"))
            .collect();
        extra.push(format!("map {}", m.join(" ")));
    }
    if !r.exclude.is_empty() {
        extra.push(format!("exclude {}", list(&r.exclude)));
    }
    format!(
        "{} ({ty}; {} documents{}{})",
        r.path,
        r.docs,
        if extra.is_empty() { "" } else { "; " },
        extra.join("; ")
    )
}

/// The value of the evidence answer, as the question shows it.
fn evidence_value(plan: &Plan) -> String {
    let ev = match plan.evidence {
        None => "profile",
        Some(s) => severity_name(s),
    };
    let st = match plan.style {
        Style::Covers => "covers",
        Style::VerifiedBy => "verified-by",
        Style::Both => "both",
    };
    format!("{ev}, {st}")
}

/// Checks the answer of question 7: a BCP 47 language tag. `config` owns the
/// rule.
fn check_language(tag: &str) -> Result<(), String> {
    if config::is_language_tag(tag) {
        Ok(())
    } else {
        Err(format!(
            "`{tag}`: the language must be a BCP 47 tag, such as `en`, `en-GB` or `de`"
        ))
    }
}

/// The scripts of the headings that give a language, with the tag of each.
/// A script that several languages use (Cyrillic, Han) gets the most common
/// language. The heading aliases can give a better answer ([`ALIAS_LANGUAGES`]).
const SCRIPT_LANGUAGES: [(&str, &str); 9] = [
    ("Greek", "el"),
    ("Cyrillic", "ru"),
    ("Hebrew", "he"),
    ("Arabic", "ar"),
    ("Devanagari", "hi"),
    ("Thai", "th"),
    ("Japanese kana", "ja"),
    ("Hangul", "ko"),
    ("Han", "zh"),
];

/// The scripts of [`SCRIPT_LANGUAGES`] that several languages use. The tag of
/// such a script is a guess, so the preview has a note.
const SHARED_SCRIPTS: [&str; 4] = ["Cyrillic", "Arabic", "Devanagari", "Han"];

/// The language of each heading alias that detection can find. An alias in a
/// script that the table above shares between languages gives the language
/// that the alias proves.
const ALIAS_LANGUAGES: [(&str, &str); 29] = [
    ("Решение", "ru"),
    ("Поправки", "ru"),
    ("Дополнения", "ru"),
    ("Рішення", "uk"),
    ("Entscheidung", "de"),
    ("Lösung", "de"),
    ("Nachtrag", "de"),
    ("Nachträge", "de"),
    ("Änderungen", "de"),
    ("Décision", "fr"),
    ("Amendements", "fr"),
    ("Decisión", "es"),
    ("Enmiendas", "es"),
    ("Decisão", "pt"),
    ("Emendas", "pt"),
    ("Decisione", "it"),
    ("Emendamenti", "it"),
    ("Besluit", "nl"),
    ("Wijzigingen", "nl"),
    ("Beslut", "sv"),
    ("Decyzja", "pl"),
    ("Poprawki", "pl"),
    ("Rozhodnutí", "cs"),
    ("Karar", "tr"),
    ("Değişiklikler", "tr"),
    ("決定", "ja"),
    ("决策", "zh"),
    ("决定", "zh"),
    ("결정", "ko"),
];

/// The language that question 7 proposes, from the result of detection: the
/// heading aliases first, then the most common script of the headings. A
/// Latin script with no alias is `en`, with no note. If the result gives no
/// tag, or two tags, the language is `en` and a note says why.
fn detected_language(facts: &Facts) -> (String, Option<String>) {
    let en = || config::DEFAULT_LANGUAGE.to_string();
    let aliases = facts.outcome_aliases.iter().chain(&facts.amendment_aliases);
    let mut tags: Vec<&str> = Vec::new();
    for a in aliases {
        let tag = ALIAS_LANGUAGES
            .iter()
            .find(|(w, _)| w == a)
            .map(|(_, t)| *t);
        if let Some(t) = tag
            && !tags.contains(&t)
        {
            tags.push(t);
        }
    }
    let script = facts.scripts.first().map(|s| s.0.as_str());
    match (tags.as_slice(), script) {
        ([one], _) => ((*one).to_string(), None),
        ([], None | Some("Latin")) => (en(), None),
        ([], Some(s)) => match SCRIPT_LANGUAGES.iter().find(|(n, _)| *n == s) {
            Some((_, t)) if SHARED_SCRIPTS.contains(&s) => (
                (*t).to_string(),
                Some(format!(
                    "the headings are mostly in the script `{s}`, which several languages use: question 7 proposes `{t}` as a guess. Enter the tag of the language of the text"
                )),
            ),
            Some((_, t)) => ((*t).to_string(), None),
            None => (
                en(),
                Some(format!(
                    "the headings are mostly in a script (`{s}`) that has no language tag in detection: question 7 proposes `en`. Enter the tag of the language of the text"
                )),
            ),
        },
        (many, _) => (
            en(),
            Some(format!(
                "the heading aliases belong to {} languages ({}): question 7 proposes `en`. Enter the tag of the language of the text",
                many.len(),
                many.join(", ")
            )),
        ),
    }
}

/// The value of the language answer, as the question shows it.
fn language_value(plan: &Plan) -> String {
    let aliases = |v: &[String]| {
        if v.is_empty() {
            "-".to_string()
        } else {
            list(v)
        }
    };
    format!(
        "{}; outcome: {}; amendments: {}",
        plan.language,
        aliases(&plan.outcome),
        aliases(&plan.amendments)
    )
}

fn budgets_value(b: Budgets) -> &'static str {
    match b {
        Budgets::Default => "default",
        Budgets::Relaxed => "relaxed",
        Budgets::Tight => "tight",
        Budgets::Off => "off",
    }
}

/// Asks the questions on a terminal.
fn ask(plan: &mut Plan, facts: &Facts, io: &mut Ask) -> Result<(), String> {
    io.say(&format!(
        "spec-dna init: {} repository with {} files and {} Markdown documents. Press Enter to keep a default.",
        plan.kind, facts.files, facts.markdown
    ));
    io.say("lite: warnings only. standard: broken references and budget growth are errors. strict: drift, evidence and budgets are errors, and lint gives warnings.");
    let p = io.line(
        &Question::Profile.prompt("Profile (lite, standard, strict)"),
        plan.profile.name(),
    );
    plan.set_profile(
        Profile::from_name(&p).ok_or(format!("profile `{p}`: use lite, standard or strict"))?,
    );

    io.say(&format!(
        "    Documents found: {}. small: foundation, pending, rules, requirements, decisions, intent and incidents (fewer than {SMALL_LIMIT} documents). default: also interfaces, procedures and research. custom: the layers of the current spec-dna.toml.",
        plan.documents
    ));
    let small = Graph::small();
    let outside: Vec<String> = facts
        .types
        .iter()
        .filter(|t| small.layer_of_type(**t).is_none())
        .map(|t| t.name().to_string())
        .collect();
    if !outside.is_empty() && plan.graph != GraphChoice::Custom {
        io.say(&format!(
            "    Found types that the small graph has no layer for: {}. `init` adds a layer for each one that a root needs, as `spec-dna layer add <name> --types <type>` does.",
            list(&outside)
        ));
    }
    let g = io.line(
        &Question::Graph.prompt("Layer graph (small, default, custom)"),
        plan.graph.name(),
    );
    plan.graph = parse_graph(&g, plan)?;
    settle(plan);

    io.say(&format!(
        "    Areas found: {}. An area is a folder of requirements/.",
        areas_value(&facts.areas)
    ));
    let a = io.line(
        &Question::Areas.prompt("Areas of requirements/ (names, or none)"),
        &areas_value(&plan.areas),
    );
    plan.areas = parse_areas(&words(&a))?;

    settle_change(plan);
    io.say("    three-class: a small-fix is a pull request only, a routine change has an intent and a plan, and a higher-risk change also has a spec that the owner approves. two-class: each change has an intent. none: no change process; only the checks of the layers.");
    let a = io.line(
        &Question::Policy.prompt("Change policy (three-class, two-class, none)"),
        plan.change_policy.name(),
    );
    plan.change_policy = parse_policy(&a)?;
    settle_change(plan);
    if plan.change_policy != ChangePolicy::None {
        io.say("    block: a plan with no approval is an error (SD910). warn: it is a warning. off: no report.");
        let a = io.line(
            &Question::Gate.prompt("Gate (block, warn, off)"),
            plan.change_gate.name(),
        );
        plan.change_gate = parse_gate(&a)?;
        ask_approvers(plan, io)?;
    }

    let found: Vec<String> = facts
        .tests
        .iter()
        .map(|(g, n)| format!("{g} ({n})"))
        .collect();
    io.say(&format!(
        "    Test files: {}.",
        if found.is_empty() {
            "none yet".to_string()
        } else {
            list(&found)
        }
    ));
    let ev = match plan.evidence {
        None => "profile",
        Some(s) => severity_name(s),
    };
    let st = match plan.style {
        Style::Covers => "covers",
        Style::VerifiedBy => "verified-by",
        Style::Both => "both",
    };
    let a = io.line(
        &Question::Evidence.prompt(
            "Evidence policy (profile, off, warning, error) and link style (covers, verified-by, both)",
        ),
        &format!("{ev}, {st}"),
    );
    let w = words(&a);
    plan.evidence = parse_evidence(w.first().map_or(ev, |s| s.as_str()))?;
    plan.style = parse_style(w.get(1).map_or(st, |s| s.as_str()))?;

    let scripts: Vec<String> = facts
        .scripts
        .iter()
        .take(3)
        .map(|(s, n)| format!("{s} {n}"))
        .collect();
    io.say(&format!(
        "    Heading scripts: {}. The word lists of the lint are English, so another language turns them off.",
        if scripts.is_empty() {
            "none".into()
        } else {
            list(&scripts)
        }
    ));
    let default = format!(
        "{}; outcome: {}; amendments: {}",
        plan.language,
        if plan.outcome.is_empty() {
            "-".into()
        } else {
            list(&plan.outcome)
        },
        if plan.amendments.is_empty() {
            "-".into()
        } else {
            list(&plan.amendments)
        }
    );
    let a = io.line(
        &Question::Language.prompt("Normative language and heading aliases"),
        &default,
    );
    let mut parts = a.split(';');
    plan.language = parts.next().unwrap_or("en").trim().to_string();
    check_language(&plan.language)?;
    for part in parts {
        let (k, v) = part.split_once(':').unwrap_or((part, ""));
        let v: Vec<String> = v
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "-")
            .map(str::to_string)
            .collect();
        match k.trim() {
            "outcome" => plan.outcome = v,
            "amendments" => plan.amendments = v,
            other => return Err(format!("`{other}`: use outcome: and amendments:")),
        }
    }

    io.say(&format!(
        "{}. Mapping: {} roots. For each root, press Enter to accept it, enter `drop` to remove it, or enter `key=value ...` to edit it (path, type, default-type, status, exclude, legacy-ids, legacy-keys).",
        Question::Mapping.number(),
        plan.rows.len()
    ));
    let mut rows = Vec::new();
    for mut r in std::mem::take(&mut plan.rows) {
        if !r.why.is_empty() {
            io.say(&format!("    # {}", r.why));
        }
        loop {
            let a = io.line(&format!("    {}", row_line(&r)), "accept");
            match a.as_str() {
                "accept" => {
                    rows.push(r);
                    break;
                }
                "drop" => break,
                edits => match edit_row(&mut r, edits) {
                    Ok(()) => continue,
                    Err(e) => io.say(&format!("    {e}")),
                },
            }
        }
    }
    plan.rows = rows;
    // An edited root can have a type that the graph has no layer for.
    settle(plan);

    io.say(&format!(
        "    Documents over the hard budget: default {}, relaxed (x2) {}, tight (x0.5) {}.",
        detect::over_budget(facts, 1.0),
        detect::over_budget(facts, 2.0),
        detect::over_budget(facts, 0.5)
    ));
    let b = io.line(
        &Question::Budgets.prompt("Budget level (default, relaxed, tight, off)"),
        match plan.budgets {
            Budgets::Default => "default",
            Budgets::Relaxed => "relaxed",
            Budgets::Tight => "tight",
            Budgets::Off => "off",
        },
    );
    plan.budgets = parse_budgets(&b)?;

    io.say(&format!(
        "    Agent files: {}.",
        if facts.agent_files.is_empty() {
            "none".into()
        } else {
            list(&facts.agent_files)
        }
    ));
    let a = io.line(
        &Question::Adapters.prompt(&format!("Agent adapters ({})", adapter_words(plan.profile))),
        &list(&adapter_names(&plan.adapters)),
    );
    plan.adapters = parse_adapters(&words(&a), plan.profile)?;

    io.say(&format!(
        "    CI: {}. Hooks: {}.",
        if facts.ci.is_empty() {
            "none".into()
        } else {
            list(&facts.ci)
        },
        if facts.hooks.is_empty() {
            "none".into()
        } else {
            list(&facts.hooks)
        }
    ));
    let a = io.line(
        &Question::Ci.prompt(
            "CI step (github, gitlab, none), hook (pre-commit, husky, lefthook, none) and base branch",
        ),
        &format!("{}, {}, {}", plan.ci, plan.hook, plan.base),
    );
    let w = words(&a);
    if let Some(c) = w.first() {
        plan.ci = check_choice("CI step", c, &["github", "gitlab", "none"])?;
    }
    if let Some(h) = w.get(1) {
        plan.hook = check_choice("hook", h, &["pre-commit", "husky", "lefthook", "none"])?;
    }
    if let Some(b) = w.get(2) {
        plan.base = b.clone();
    }

    io.say("    The agent harness is a team of models for Claude Code. lean writes the main model, `verifier`, `Explore`, `acceptor` (it comes with the skill `review`, and `lite` has none), the stage skills, `REVIEW.md`, up to 7 hooks and a model-team line in CLAUDE.md.");
    io.say("    full also writes `implementer` and `code-simplifier`, and proposes the 11 skills, also the skills that are off by default (`spec-dna skill list` shows them). none writes nothing. The files are for Claude Code only.");
    for n in &plan.harness_notes {
        io.say(&format!("    {n}"));
    }
    let a = io.line(
        &Question::Harness.prompt("Agent harness (none, lean, full)"),
        plan.harness.level.name(),
    );
    plan.harness.level = parse_level(&a)?;
    settle_evals(plan);
    if plan.harness.level != Level::None {
        settle_parts(plan);
        // The level `full` proposes the skills that are off by default too (D39).
        let proposed = profile_skills(plan.preset, plan.harness.level, &|s| s.default_on());
        io.say(&format!(
            "    The {} skills add {} bytes to each request (their descriptions). `REVIEW.md` adds none. `protect-tests` asks before an edit of a test file that git tracks, on a branch of the form `fix/...`, and it needs a test glob.",
            proposed.len(),
            skill_listing_bytes(&proposed)
        ));
        let a = io.line(
            &Question::Harness.prompt(
                "Harness parts (skills=<names or none> review-md=<true or false> protect-tests=<fix-branches, always or off>)",
            ),
            &parts_line(&plan.harness),
        );
        // A skills value has commas, so the words split at spaces only.
        let parts: Vec<String> = a.split_whitespace().map(str::to_string).collect();
        apply_parts(plan, &parts)?;
        io.say("    The main model sets the cost of each request.");
        io.say("    `verifier` and `Explore` run only when the main session uses them.");
        io.say("    `none` turns a role off.");
        let a = io.line(
            &Question::Models.prompt("Models (role=model[:effort] ...)"),
            &models_line(&plan.harness),
        );
        apply_models(&mut plan.harness, &words(&a))?;
        io.say(&format!(
            "    skeleton writes the table [evals], {dir}/check.sh and an example eval with its fixture. For the CI answer github, it also writes .github/workflows/agent-evals.yml. CI runs no eval until you set the repository variable SPEC_DNA_EVALS. The check SD918 (each incident needs an eval) needs skeleton.",
            dir = plan.evals_table.dir
        ));
        let a = io.line(
            &Question::Evals.prompt("Evals (none, skeleton)"),
            plan.evals.name(),
        );
        plan.evals =
            EvalsAnswer::from_name(&a).ok_or(format!("evals `{a}`: use none or skeleton"))?;
    }
    validate_harness(&plan.harness)?;
    ask_system(plan, io)
}

/// The prompt of the system model (ADR 0063). It has no number, so `init` still
/// asks 14 numbered questions. `lite`, the policy `none` and a file with the
/// table `[system]` get no prompt.
fn ask_system(plan: &mut Plan, io: &mut Ask) -> Result<(), String> {
    let Some(found) = plan.system_found.clone() else {
        return Ok(());
    };
    if plan.profile == Profile::Lite || plan.change_policy == ChangePolicy::None {
        return Ok(());
    }
    let a = io.line(
        "Does the project want a system model (LikeC4)? (yes, no)",
        "no",
    );
    match a.as_str() {
        "yes" | "y" => {}
        "no" | "n" => return Ok(()),
        other => return Err(format!("system model `{other}`: use yes or no")),
    }
    io.say(&format!(
        "    Candidates: {}. A candidate is a directory with a package manifest or a Dockerfile, or a service of a compose file.",
        system_init::listing(&found)
    ));
    let a = io.line("Candidates to model (names, or none)", "all");
    let names = if a == "all" { Vec::new() } else { words(&a) };
    plan.system = Some(system_init::pick(&names, &found)?);
    Ok(())
}

/// Applies an answers file (TOML) to the plan. A key that is not in the file
/// keeps its default.
fn apply_answers(plan: &mut Plan, text: &str) -> Result<bool, String> {
    let t: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let s = |k: &str| -> Result<Option<String>, String> {
        match t.get(k) {
            None => Ok(None),
            Some(toml::Value::String(v)) => Ok(Some(v.clone())),
            Some(_) => Err(format!("answers: `{k}` must be a string")),
        }
    };
    let l = |k: &str| -> Result<Option<Vec<String>>, String> {
        match t.get(k) {
            None => Ok(None),
            Some(toml::Value::Array(a)) => a
                .iter()
                .map(|v| v.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()
                .map(Some)
                .ok_or_else(|| format!("answers: `{k}` must be an array of strings")),
            Some(_) => Err(format!("answers: `{k}` must be an array of strings")),
        }
    };
    const KEYS: [&str; 31] = [
        "profile",
        "graph",
        "areas",
        "change-policy",
        "change-large-change",
        "change-watch-paths",
        "gate",
        "approvers",
        "evidence",
        "evidence-style",
        "language",
        "outcome-headings",
        "amendment-headings",
        "mapping",
        "roots",
        "drop",
        "budgets",
        "adapters",
        "ci",
        "hook",
        "base",
        "harness",
        "harness-models",
        "harness-deny",
        "harness-skills",
        "harness-review-md",
        "harness-protect-tests",
        "evals",
        "system",
        "system-candidates",
        "write",
    ];
    if t.contains_key("types") {
        return Err(
            "answers: the key `types` ended in 0.6; use the key `graph` (\"small\", \"default\" or \"custom\"): the layers give the types".into(),
        );
    }
    if let Some(k) = t.keys().find(|k| !KEYS.contains(&k.as_str())) {
        return Err(format!(
            "answers: unknown key `{k}`; use {}",
            KEYS.join(", ")
        ));
    }
    if let Some(p) = s("profile")? {
        plan.set_profile(Profile::from_name(&p).ok_or(format!("answers: profile `{p}`"))?);
    }
    if let Some(g) = s("graph")? {
        plan.graph = parse_graph(&g, plan).map_err(|e| format!("answers: {e}"))?;
    }
    // `areas = []` and `areas = "none"` give one folder.
    let areas = match t.get("areas") {
        None => None,
        Some(toml::Value::String(v)) => Some(vec![v.clone()]),
        Some(_) => l("areas")?,
    };
    if let Some(v) = areas {
        plan.areas = parse_areas(&v).map_err(|e| format!("answers: {e}"))?;
    }
    if let Some(v) = s("change-policy")? {
        plan.change_policy = parse_policy(&v).map_err(|e| format!("answers: {e}"))?;
    }
    if let Some(v) = s("gate")? {
        plan.change_gate = parse_gate(&v).map_err(|e| format!("answers: {e}"))?;
    }
    // The 2 keys of the class floor (ADR 0040, rule 22). The reader of the
    // configuration checks the value, so the rules are the rules of the keys.
    let floor = floor_answers(&t)?;
    if plan.profile == Profile::Lite {
        if t.contains_key("change-large-change") || t.contains_key("change-watch-paths") {
            let note = LITE_ANSWERS_NOTE.to_string();
            if !plan.notes.contains(&note) {
                plan.notes.push(note);
            }
        }
    } else {
        if floor.0.is_some() {
            plan.large_change = floor.0;
        }
        if floor.1.is_some() {
            plan.watch_paths = floor.1;
        }
    }
    // The flag `--approver` has priority over the key.
    if let Some(v) = l("approvers")? {
        let list = parse_approvers("answers: `approvers`", &v)?;
        if plan.approvers_given.is_none() {
            plan.approvers_given = Some(list);
        }
    }
    if let Some(e) = s("evidence")? {
        plan.evidence = parse_evidence(&e)?;
    }
    if let Some(e) = s("evidence-style")? {
        plan.style = parse_style(&e)?;
    }
    if let Some(v) = s("language")? {
        check_language(&v).map_err(|e| format!("answers: {e}"))?;
        plan.language = v;
    }
    if let Some(v) = l("outcome-headings")? {
        plan.outcome = v;
    }
    if let Some(v) = l("amendment-headings")? {
        plan.amendments = v;
    }
    if let Some(m) = s("mapping")?
        && m != "accept"
    {
        return Err(format!(
            "answers: mapping `{m}`: use \"accept\", or give `[[roots]]` tables"
        ));
    }
    if let Some(roots) = t.get("roots") {
        // The roots replace the detected mapping. They use the keys of
        // spec-dna.toml.
        let mut tbl = toml::Table::new();
        tbl.insert("spec-dna".into(), toml::Value::String(VERSION.into()));
        tbl.insert("roots".into(), roots.clone());
        let src = format!(
            "spec-dna = {}\n{}",
            toml_str(VERSION),
            roots_text(roots).ok_or("answers: `roots` must be an array of tables")?
        );
        let cfg = Config::parse(&src).map_err(|e| format!("answers: roots: {e}"))?;
        plan.rows = cfg.roots.iter().map(row_of_root).collect();
        for r in &mut plan.rows {
            r.why = "from the answers file".into();
        }
        plan.layout = false;
    }
    if let Some(v) = l("drop")? {
        plan.rows.retain(|r| !v.contains(&r.path));
    }
    if let Some(b) = s("budgets")? {
        plan.budgets = parse_budgets(&b)?;
    }
    if let Some(v) = l("adapters")? {
        plan.adapters = parse_adapters(&v, plan.profile)?;
    }
    if let Some(c) = s("ci")? {
        plan.ci = check_choice("CI step", &c, &["github", "gitlab", "none"])?;
    }
    if let Some(h) = s("hook")? {
        plan.hook = check_choice("hook", &h, &["pre-commit", "husky", "lefthook", "none"])?;
    }
    if let Some(b) = s("base")? {
        plan.base = b;
    }
    if let Some(v) = s("harness")? {
        plan.harness.level = parse_level(&v).map_err(|e| format!("answers: {e}"))?;
    }
    if let Some(v) = l("harness-deny")? {
        plan.harness.deny.clear();
        for d in v {
            if !plan.harness.deny.contains(&d) {
                plan.harness.deny.push(d);
            }
        }
    }
    if let Some(v) = l("harness-models")? {
        apply_models(&mut plan.harness, &v).map_err(|e| format!("answers: harness-models: {e}"))?;
    }
    if let Some(v) = l("harness-skills")? {
        plan.harness.skills = parse_skills(&v).map_err(|e| format!("answers: {e}"))?;
        plan.parts.derive_skills = false;
    }
    match t.get("harness-review-md") {
        None => {}
        Some(toml::Value::Boolean(b)) => {
            plan.harness.review_md = *b;
            plan.parts.derive_review = false;
        }
        Some(_) => return Err("answers: `harness-review-md` must be true or false".into()),
    }
    if let Some(v) = s("harness-protect-tests")? {
        plan.harness.protect_tests = parse_protect(&v).map_err(|e| format!("answers: {e}"))?;
        plan.parts.derive_protect = false;
    }
    if let Some(v) = s("evals")? {
        plan.evals = EvalsAnswer::from_name(&v)
            .ok_or_else(|| format!("answers: evals `{v}`: use none or skeleton"))?;
    }
    // The level `none` asks no question 12 parts and no question 14, so an
    // answer for them has no effect: say so.
    if plan.harness.level == Level::None {
        for key in [
            "harness-skills",
            "harness-review-md",
            "harness-protect-tests",
        ] {
            if t.contains_key(key) {
                return Err(format!(
                    "answers: `{key}` needs a harness level other than none"
                ));
            }
        }
        if s("evals")?.as_deref() == Some("skeleton") && !plan.evals_current {
            return Err(
                "answers: `evals` \"skeleton\" needs a harness level other than none".into(),
            );
        }
    }
    validate_harness(&plan.harness).map_err(|e| format!("answers: {e}"))?;
    system_answers(plan, &t, l("system-candidates")?)?;
    match t.get("write") {
        None => Ok(true),
        Some(toml::Value::Boolean(b)) => Ok(*b),
        Some(_) => Err("answers: `write` must be true or false".into()),
    }
}

/// The keys `system` and `system-candidates` of an answers file (ADR 0063).
fn system_answers(
    plan: &mut Plan,
    t: &toml::Table,
    names: Option<Vec<String>>,
) -> Result<(), String> {
    let yes = match t.get("system") {
        None => false,
        Some(toml::Value::Boolean(b)) => *b,
        Some(_) => return Err("answers: `system` must be true or false".into()),
    };
    if !yes {
        return names.map_or(Ok(()), |_| {
            Err("answers: `system-candidates` needs `system = true`".into())
        });
    }
    if plan.profile == Profile::Lite || plan.change_policy == ChangePolicy::None {
        return Err("answers: `system` needs the profile standard or strict and a change policy other than none".into());
    }
    let Some(found) = plan.system_found.clone() else {
        plan.notes
            .push("kept the table [system]: it exists, so init writes no model".into());
        return Ok(());
    };
    let words = match names {
        None => Vec::new(),
        Some(v) if v.is_empty() => vec!["none".to_string()],
        Some(v) => v,
    };
    plan.system = Some(system_init::pick(&words, &found).map_err(|e| format!("answers: {e}"))?);
    Ok(())
}

/// The note of an answers file that has a key of the class floor in `lite`.
const LITE_ANSWERS_NOTE: &str = "the answers keys `change-large-change` and `change-watch-paths` have no effect in `lite`; SD917 is off";

/// The values of the answers keys `change-large-change` and
/// `change-watch-paths`. Each value goes through the reader of the
/// configuration, so a bad value gives the message of the key, with the name of
/// the answers key.
fn floor_answers(
    t: &toml::Table,
) -> Result<(Option<config::LargeChange>, Option<Vec<String>>), String> {
    let mut out = (None, None);
    for (key, config_key) in [
        ("change-large-change", "large-change"),
        ("change-watch-paths", "watch-paths"),
    ] {
        let Some(v) = t.get(key) else {
            continue;
        };
        let src = format!(
            "spec-dna = {}\n[[roots]]\npath = \"docs\"\ntype = \"research\"\n[change]\npolicy = \"three-class\"\n{config_key} = {}\n",
            toml_str(VERSION),
            toml_value(v)
        );
        let cfg = Config::parse(&src).map_err(|e| {
            format!(
                "answers: {}",
                e.to_string()
                    .replace(&format!("`change.{config_key}`"), &format!("`{key}`"))
            )
        })?;
        if key == "change-large-change" {
            out.0 = cfg.large_change;
        } else {
            out.1 = Some(cfg.watch_paths);
        }
    }
    Ok(out)
}

/// The `[[roots]]` tables of an answers file as TOML text.
fn roots_text(v: &toml::Value) -> Option<String> {
    let mut out = String::new();
    for item in v.as_array()? {
        out.push_str("\n[[roots]]\n");
        for (k, v) in item.as_table()? {
            out.push_str(&format!("{} = {}\n", toml_key(k), toml_value(v)));
        }
    }
    Some(out)
}

/// The exit code of an error of the answers: 3 for a role of 0.5 that does
/// not exist (the same code as the key of the table), else 2.
fn answer_error(e: String) -> Fatal {
    if GoneRole::is_word_error(&e) {
        Fatal::Config(e)
    } else {
        Fatal::Usage(e)
    }
}

/// Runs `init`.
pub fn run(repo: &Repo, o: &Opts) -> Result<u8, Fatal> {
    // A bad `--approver` stops `init` before it reads or writes anything.
    let flag_approvers = parse_approvers("`--approver`", &o.approvers).map_err(Fatal::Usage)?;
    // A link in an entry file stops `init` before it reads the configuration,
    // asks a question or reads an answer file.
    refuse_entry_links(repo)?;
    let cfg_path = repo.config_path();
    let exists = cfg_path.exists();
    if exists {
        let cfg = repo.load_config()?;
        if cfg.pin != VERSION {
            return Err(crate::pin_mismatch(&cfg));
        }
        if !o.reconfigure {
            return adapters_only(repo, o, &cfg);
        }
    } else if o.reconfigure {
        return Err(Fatal::Usage(
            "--reconfigure needs a spec-dna.toml; run `spec-dna init` first".into(),
        ));
    }
    let (facts, files) = detect_repo(repo)?;
    let root = o.root.as_deref().unwrap_or("docs").to_string();
    // The model folder of the table `[system]` (ADR 0063): `--reconfigure` adds its glob.
    let model = exists
        .then(|| repo.load_config())
        .transpose()?
        .and_then(|c| c.system.map(|s| s.model));
    let mut plan = if exists {
        let text = std::fs::read_to_string(&cfg_path).map_err(|e| Fatal::Io(e.to_string()))?;
        current(&repo.load_config()?, &text, &facts)
    } else {
        let mut plan = defaults(&facts, Some(&root));
        // Only the files that git tracks count (ADR 0040, rule 21).
        let tracked: Vec<String> = repo
            .git
            .ls_files()
            .map_err(Fatal::Io)?
            .into_iter()
            .map(|e| e.0)
            .collect();
        plan.detected_watch = detect::watch_globs(&tracked, &|p| {
            std::fs::read_to_string(repo.root.join(p)).ok()
        });
        plan
    };
    plan.system_found = model
        .is_none()
        .then(|| system_init::find(&files, &|p| std::fs::read_to_string(repo.root.join(p)).ok()));
    let existing = harness_existing(repo);
    // The agent files of the project, on the disk: also a file that git does not
    // track yet (design 0.8.2, D105).
    let own_agents = !harness::own_agent_files(&existing).is_empty();
    let was_none = plan
        .harness_old
        .as_ref()
        .is_some_and(|h| h.level == Level::None);
    if plan.harness_old.is_none() || was_none {
        // A configuration of level `none` holds no other key, so a new level
        // takes the fresh defaults. The level `none` stays the default.
        let (h, notes) = harness_defaults(repo, &existing);
        plan.harness = h;
        // The defaults have the profile `standard`: the profile of the plan
        // decides the text of a skill and the agent `acceptor` (design 0.8.0, D71
        // and D76).
        plan.harness.profile = plan.profile;
        plan.harness_notes = notes;
        plan.parts = Parts::derived();
        if was_none {
            plan.harness.level = Level::None;
            // The level `none` holds the key of the copies and their skills.
            if let Some(old) = plan
                .harness_old
                .as_ref()
                .filter(|h| h.agents_skills.is_some())
            {
                plan.harness.agents_skills = old.agents_skills;
                plan.harness.skills = old.skills.clone();
                plan.parts.derive_skills = false;
            }
        }
    } else {
        // A new level can add a role whose agent name the project uses.
        let h = &mut plan.harness;
        plan.harness_notes = apply_conflicts(h, &existing, true);
    }
    unmarked_parts(&mut plan, &existing);
    plan.git_email = repo.git.user_email();
    // A folder `evals/` of the project is not the folder of the evals (D50).
    if !plan.evals_current
        && plan.evals_table.dir == config::DEFAULT_EVALS_DIR
        && files
            .iter()
            .any(|f| f.starts_with(&format!("{}/", config::DEFAULT_EVALS_DIR)))
    {
        plan.evals_table.dir = ".spec-dna/evals".to_string();
    }
    let before = plan.clone();
    if !flag_approvers.is_empty() {
        plan.approvers_given = Some(flag_approvers);
    }
    let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let interactive = !o.non_interactive && o.answers.is_none() && terminal;
    let mut write = true;
    if let Some(path) = &o.answers {
        let text = std::fs::read_to_string(path)
            .map_err(|e| Fatal::Usage(format!("--answers {path}: {e}")))?;
        write = apply_answers(&mut plan, &text).map_err(answer_error)?;
    } else if interactive {
        let stdin = std::io::stdin();
        let mut input = stdin.lock();
        let mut out = std::io::stdout();
        let mut io = Ask {
            input: &mut input,
            out: &mut out,
        };
        ask(&mut plan, &facts, &mut io).map_err(answer_error)?;
    }
    // The answers can change the graph, so the roots follow it now. The
    // preview shows the defaults with the same rule.
    settle(&mut plan);
    settle_change(&mut plan);
    settle_approval(&mut plan);
    settle_parts(&mut plan);
    settle_agents_skills(&mut plan);
    settle_evals(&mut plan);
    settle_approvals_hook(&mut plan);
    settle_report_hooks(&mut plan, !exists, own_agents);
    if exists
        && plan.graph == GraphChoice::Custom
        && let Some(n) = layer_hints(&facts.rows, &repo.load_config()?.roots, &plan.layers())
    {
        plan.notes.push(n);
    }
    let mut offered = before.clone();
    // The offered defaults are the defaults of the profile that was chosen.
    offered.apply_preset(plan.profile);
    settle(&mut offered);
    settle_change(&mut offered);
    settle_approval(&mut offered);
    settle_parts(&mut offered);
    settle_agents_skills(&mut offered);
    settle_evals(&mut offered);
    settle_approvals_hook(&mut offered);
    settle_report_hooks(&mut offered, !exists, own_agents);
    // The answer yes of the prompt writes the table `[system]` and the glob of the model.
    let model = model.or_else(|| {
        plan.system.as_ref().map(|_| {
            plan.kept.push("\n[system]".into());
            plan.kept
                .push(format!("likec4 = {}", toml_str(system_init::PIN)));
            system_init::DEFAULT_MODEL.to_string()
        })
    });
    if let Some(m) = model.as_deref()
        && plan.profile != Profile::Lite
        && plan.change_policy != ChangePolicy::None
    {
        // A new project keeps its detected globs.
        let globs = plan.watch_paths.clone().unwrap_or_else(|| {
            if plan.kind == "reconfigure" {
                Vec::new()
            } else {
                plan.detected_watch.clone()
            }
        });
        plan.watch_paths = Some(crate::system::watch_with_model(&globs, m));
    }
    let text = render(&plan);
    // spec-dna never writes a configuration that it cannot read.
    let parsed = Config::parse(&text)
        .map_err(|e| Fatal::Config(format!("the new spec-dna.toml is not valid: {e}")))?;
    // The hook `protect-tests` uses the test globs that `check` reads from this
    // text, so `check` finds no difference.
    let mut new_harness = plan.harness.clone();
    new_harness.tests = parsed.evidence_tests.clone();
    // The text of a skill is a function of the profile (design 0.8.0, D76).
    new_harness.profile = parsed.profile;
    // The hook `protect-approvals` reads the folders of the `intent` layer, as
    // `check` reads them from this text.
    new_harness.intent_dirs = crate::lifecycle::intent_dirs(&parsed);
    let mut changes = Vec::new();
    let old = std::fs::read_to_string(&cfg_path).ok();
    if old.as_deref() != Some(text.as_str()) {
        changes.push(Change {
            path: config::FILE_NAME.into(),
            created: old.is_none(),
            remove: false,
            text: text.clone(),
            note: if old.is_some() {
                "replaced; comments of the old file are lost".into()
            } else {
                "the configuration".into()
            },
        });
    }
    refuse_links(repo, &new_harness)?;
    let types = adapters::project_types(&plan.layers(), &plan.types_list());
    changes.extend(adapter_changes(
        &disk(repo),
        &plan.adapters,
        &types,
        parsed.profile,
        new_harness.copies_on(),
        adapters::system_model(&parsed),
    )?);
    let (ci, manual) = ci_changes(repo, &plan);
    changes.extend(ci);
    // A new configuration and `--reconfigure` both replace the harness.
    let hrun = plan_harness(
        repo,
        &new_harness,
        plan.harness_old.as_ref(),
        &plan.harness_notes,
        harness::Mode::Reconfigure,
        &mut changes,
    )?;
    let (skeleton, skeleton_notes) = skeleton_changes(repo, &plan, &parsed.evidence_tests);
    changes.extend(skeleton);
    if let (Some(kept), Some(m)) = (&plan.system, model.as_deref()) {
        let root = repo
            .root
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let (files, notes) = system_init::files(&root, m, kept, &disk(repo));
        changes.extend(files);
        plan.notes.extend(notes);
        if exists {
            plan.notes.push(system_init::SD503_NOTE.to_string());
        }
    }
    // The check of the links comes before the preview, also with `--dry-run`:
    // a preview must not show a write that the run refuses.
    refuse_change_links(repo, &changes)?;
    plan.notes.extend(skeleton_notes);
    let pack_exists = repo.root.join(&plan.evals_table.dir).join("pack").exists();
    profile_notes(&mut plan, pack_exists);
    plan.notes.extend(typos_note(&disk(repo)));
    plan.notes.extend(test_hook_notes(&disk(repo)));

    // The documents that `adopt` can put into the layers that are always
    // served (ADR 0045). `init` names them and edits no document.
    let candidates = adopt_candidates(repo, &files, &parsed)?;
    let preview = o.dry_run || interactive || !write;
    let resolved = resolved_answers(&plan, &offered, &text, &changes, &manual, hrun.as_ref());
    let codeowners = plan.codeowners();
    let notes = notes(&plan);
    let warnings: Vec<String> = types_warning(&plan).into_iter().collect();
    if o.json {
        let answers = resolved.iter().map(|r| {
            Obj::new()
                .num("number", r.number)
                .str("name", r.name)
                .str("value", &r.value)
                .str("default", &r.offered)
                .bool("is_default", r.default)
                .str("writes", &r.writes)
                .end()
        });
        let rows = plan.rows.iter().map(|r| {
            Obj::new()
                .str("path", &r.path)
                .str("type", r.ty.map_or("mixed", DocType::name))
                .raw(
                    "default_type",
                    &if r.no_default_type {
                        "null".to_string()
                    } else {
                        format!("\"{}\"", r.default_type.name())
                    },
                )
                .num("documents", r.docs)
                .str("why", &r.why)
                .end()
        });
        let detected = Obj::new()
            .str("kind", plan.kind)
            .num("files", facts.files)
            .num("markdown", facts.markdown)
            .raw("roots", &crate::json::array(rows))
            .strs("stack", &facts.stack)
            .strs("apps", &facts.apps)
            .strs("agent_files", &facts.agent_files)
            .strs("ci", &facts.ci)
            .strs("hooks", &facts.hooks)
            .str("base", &facts.base)
            .num("over_budget", detect::over_budget(&facts, 1.0))
            .end();
        let written: Vec<String> = if o.dry_run || !write {
            Vec::new()
        } else {
            apply(repo, &changes)?
        };
        let mut out = Obj::new()
            .str("version", VERSION)
            .bool("dry_run", o.dry_run || !write);
        if !candidates.is_empty() {
            let list = candidates.iter().map(|x| {
                Obj::new()
                    .str("path", &x.path)
                    .str("type", x.ty.name())
                    .num("characters", x.chars)
                    .str("signals", &x.signals)
                    .end()
            });
            out = out.raw("candidates", &crate::json::array(list));
        }
        println!(
            "{}",
            out.raw("detected", &detected)
                .raw("answers", &crate::json::array(answers))
                .str("config", &text)
                .raw("files", &files_json(repo, &changes))
                .strs("manual", &manual)
                .strs("notes", &notes)
                .strs("warnings", &warnings)
                .opt_str("codeowners", codeowners.as_deref())
                .raw("harness", &harness_json(hrun.as_ref(), plan.harness.level))
                .strs("written", &written)
                .strs("evals_commands", &evals_commands(&written))
                .end()
        );
        return Ok(0);
    }
    if preview {
        println!("\nHow the answers were applied:");
        for r in &resolved {
            println!("{}", r.line());
        }
        for n in &notes {
            println!("note: {n}");
        }
        for w in &warnings {
            println!("warning: {w}");
        }
        print_candidates(&candidates);
        println!("\n--- spec-dna.toml ---\n{}---", text);
        println!("Files to create or change:");
        if changes.is_empty() {
            println!("  none");
        }
        for c in &changes {
            if hrun.as_ref().is_some_and(|h| {
                c.path != harness::CLAUDE && h.plan.changes.iter().any(|x| x.path == c.path)
            }) {
                continue;
            }
            println!("  {} {} ({})", c.verb(), c.path, c.note);
        }
        for c in changes.iter().filter(|c| c.path != config::FILE_NAME) {
            print!("\n{}", change_diff(repo, c));
        }
        for m in &manual {
            println!("{m}");
        }
        if let Some(h) = &hrun {
            print_harness(h, true);
        }
    }
    if o.dry_run || !write {
        println!("dry run: nothing written");
        return Ok(0);
    }
    if interactive {
        print!("Write these files? [y/N]: ");
        let _ = std::io::stdout().flush();
        let mut s = String::new();
        let _ = std::io::stdin().lock().read_line(&mut s);
        if !matches!(s.trim(), "y" | "Y" | "yes") {
            println!("nothing written");
            return Ok(0);
        }
    } else {
        println!(
            "spec-dna init: {} repository; profile {}; {} root{}{}",
            plan.kind,
            plan.profile.name(),
            plan.rows.len(),
            if plan.rows.len() == 1 { "" } else { "s" },
            if exists { "" } else { " (see spec-dna.toml)" }
        );
    }
    let written = apply(repo, &changes)?;
    report(&written, &plan.adapters, plan.profile, &changes);
    if !preview {
        for n in &notes {
            println!("note: {n}");
        }
        for w in &warnings {
            println!("warning: {w}");
        }
        print_candidates(&candidates);
    }
    for m in &manual {
        println!("{m}");
    }
    report_harness(hrun.as_ref(), &written);
    let commands = evals_commands(&written);
    if !commands.is_empty() {
        println!("To run the evals in CI, set the secret and the variable:");
        for c in commands {
            println!("  {c}");
        }
    }
    report_commit(&written);
    Ok(0)
}

/// The 2 commands that enable the CI runs of the evals, if the write created
/// the workflow. Otherwise `init` prints nothing and the list is empty.
fn evals_commands(written: &[String]) -> Vec<String> {
    if written.iter().any(|w| w == EVALS_WORKFLOW) {
        EVALS_COMMANDS.map(str::to_string).to_vec()
    } else {
        Vec::new()
    }
}

/// The first link in the path of a change: its place in the repository and
/// the text that it names.
fn link_in(repo: &Repo, paths: &[&str]) -> Option<(String, String)> {
    for path in paths {
        let mut cur = repo.root.clone();
        let mut shown = String::new();
        for part in path.split('/') {
            cur.push(part);
            if !shown.is_empty() {
                shown.push('/');
            }
            shown.push_str(part);
            match std::fs::symlink_metadata(&cur) {
                Ok(m) if m.file_type().is_symlink() => {
                    let to = std::fs::read_link(&cur)
                        .map(|t| t.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    return Some((shown, to));
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
    }
    None
}

/// True if the link at `at` (a path in the repository) with the text `to`
/// names the file `AGENTS.md` of the repository root. The text is relative to
/// the folder of the link, or absolute. The check compares the resolved
/// paths, so `./AGENTS.md`, `sub/../AGENTS.md` and an absolute path of the
/// file are the same file.
fn names_agents_file(repo: &Repo, at: &str, to: &str) -> bool {
    use std::path::{Component, Path, PathBuf};
    // The existing part resolves with the file system. A part that does not
    // exist is normalized in the text, so `.` and `..` do not matter.
    fn resolve(p: &Path) -> PathBuf {
        if let Ok(c) = std::fs::canonicalize(p) {
            return c;
        }
        let mut out = PathBuf::new();
        for part in p.components() {
            match part {
                Component::ParentDir => {
                    out.pop();
                }
                Component::CurDir => {}
                other => out.push(other.as_os_str()),
            }
        }
        match (out.parent(), out.file_name()) {
            (Some(dir), Some(name)) => std::fs::canonicalize(dir)
                .map(|d| d.join(name))
                .unwrap_or(out),
            _ => out,
        }
    }
    let at_dir = Path::new(at).parent().unwrap_or(Path::new(""));
    let target = repo.root.join(at_dir).join(to);
    resolve(&target) == resolve(&repo.root.join(adapters::AGENTS))
}

/// Stops `init` if a path of the changes is, or goes through, a link. The
/// refusal says what to do. A `CLAUDE.md` that is a link to `AGENTS.md` gets
/// the file with the import: with that file, `init` writes its line in
/// `AGENTS.md` only. `init` runs this check before the preview, also with
/// `--dry-run`, and `apply` runs it again before the first write.
pub(crate) fn refuse_change_links(repo: &Repo, changes: &[Change]) -> Result<(), Fatal> {
    let paths: Vec<&str> = changes.iter().map(|c| c.path.as_str()).collect();
    refuse_path_links(repo, &paths)
}

/// Each file that `init` can write or change, whatever the profile, the flags
/// and the answers are. The list has the configuration, the files of the
/// adapters, each file of the harness (from `harness::every_generated_path`,
/// which reads the same table as the plan of the harness), the CI file, the
/// files of the hooks and the files of the evals. The copies in `.agents/` are
/// not in it: they have their own rule, and a project with no key
/// `agents-skills` keeps its folder `.agents/`.
fn writable_paths() -> Vec<String> {
    let mut all: Vec<String> = vec![config::FILE_NAME.to_string()];
    all.extend(adapters::PATHS.map(String::from));
    all.extend(harness::every_generated_path());
    all.extend([CI_WORKFLOW, PRE_COMMIT_FILE, HUSKY_FILE].map(String::from));
    for dir in [config::DEFAULT_EVALS_DIR, ".spec-dna/evals"] {
        all.extend(evals::skeleton_paths(dir));
    }
    all.retain(|p| !p.starts_with(harness::NEUTRAL_DIR) && !p.starts_with(".agents/"));
    let mut seen = std::collections::HashSet::new();
    all.retain(|p| seen.insert(p.clone()));
    all
}

/// Stops `init` at once if a file that it writes is, or goes through, a link,
/// or is a file that `init` cannot read as UTF-8 text. The check runs before
/// `init` reads the configuration, asks a question or reads an answer file, so
/// a refusal asks nothing and changes nothing. It does not wait for the
/// answers: it cannot know which files the answers choose, so it checks each
/// file of `writable_paths`, and the folders above it.
fn refuse_entry_links(repo: &Repo) -> Result<(), Fatal> {
    let paths = writable_paths();
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    refuse_path_links(repo, &refs)?;
    refuse_unreadable_text(repo, &paths)
}

/// The files of the project that `init` reads as text, and does not write: the
/// agent files in `.claude/agents/` and the skill files in `.claude/skills/`.
/// `init` reads them to find a name that two files use, so it must not treat
/// one that it cannot read as absent.
fn read_only_text_files(repo: &Repo) -> Vec<String> {
    let names = |dir: &str| -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(repo.root.join(dir))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        names.sort();
        names
    };
    let mut out: Vec<String> = names(harness::AGENTS_DIR)
        .into_iter()
        .map(|n| format!("{}{n}", harness::AGENTS_DIR))
        .collect();
    out.extend(
        names(harness::SKILLS_DIR)
            .into_iter()
            .map(|n| format!("{}{n}/SKILL.md", harness::SKILLS_DIR)),
    );
    out.retain(|p| harness::wanted(p));
    out
}

/// Stops `init` if a file of `paths`, or a file of the project that `init`
/// reads, exists and is not valid UTF-8 or cannot be read. A lossy read would
/// replace the file with the generated text, or change each byte that is no
/// UTF-8 into U+FFFD, and an error of the read would make the file look absent.
/// A path that is not a file is no case of this stop.
fn refuse_unreadable_text(repo: &Repo, paths: &[String]) -> Result<(), Fatal> {
    let mut bad = Vec::new();
    let mut unreadable = Vec::new();
    let mut all: Vec<String> = paths.to_vec();
    all.extend(read_only_text_files(repo));
    let mut seen = std::collections::HashSet::new();
    all.retain(|p| seen.insert(p.clone()));
    for p in &all {
        let full = repo.root.join(p);
        if !std::fs::symlink_metadata(&full).is_ok_and(|m| m.is_file()) {
            continue;
        }
        match std::fs::read(&full) {
            Ok(b) if std::str::from_utf8(&b).is_err() => bad.push(format!("`{p}`")),
            Ok(_) => {}
            Err(e) => unreadable.push(format!("`{p}` ({e})")),
        }
    }
    if !unreadable.is_empty() {
        return Err(Fatal::Refused(format!(
            "{} cannot be read, and init does not treat a file that exists as absent; make the {} readable, then run `spec-dna init` again. init changes nothing",
            unreadable.join(", "),
            if unreadable.len() == 1 {
                "file"
            } else {
                "files"
            },
        )));
    }
    if bad.is_empty() {
        return Ok(());
    }
    Err(Fatal::Refused(format!(
        "{} not valid UTF-8, and init would change each byte of it that is no UTF-8: {}; convert the {} to UTF-8, commit, then run `spec-dna init` again. init changes nothing",
        if bad.len() == 1 {
            "1 file is"
        } else {
            "some files are"
        },
        bad.join(", "),
        if bad.len() == 1 { "file" } else { "files" },
    )))
}

/// The refusal of `refuse_change_links` and `refuse_entry_links` for a list of
/// paths.
fn refuse_path_links(repo: &Repo, paths: &[&str]) -> Result<(), Fatal> {
    match crate::mv::refuse_links(repo, "init", paths.iter().copied()) {
        Err(Fatal::Refused(m)) if m.contains("symbolic link") => {
            let end = match link_in(repo, paths) {
                Some((at, to)) if at == adapters::CLAUDE && names_agents_file(repo, &at, &to) => {
                    ". Replace the link with a file that holds the line `@AGENTS.md`, then run `spec-dna init` again. Claude Code reads `AGENTS.md` through this import"
                }
                _ => ". Replace the link with a file or a folder, then run `spec-dna init` again",
            };
            Err(Fatal::Refused(format!("{m}{end}")))
        }
        other => other,
    }
}

/// Writes the changes. Returns the paths.
pub(crate) fn apply(repo: &Repo, changes: &[Change]) -> Result<Vec<String>, Fatal> {
    // A link in the path of a change is a refusal. The check comes before the
    // first change, so a refusal changes nothing.
    refuse_change_links(repo, changes)?;
    let mut written = Vec::new();
    for c in changes {
        let p = repo.root.join(&c.path);
        if c.remove {
            match std::fs::remove_file(&p) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(Fatal::Io(format!("{}: {e}", p.display()))),
            }
            harness::remove_empty_skill_dir(&repo.root, &c.path);
            written.push(c.path.clone());
            continue;
        }
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| Fatal::Io(e.to_string()))?;
        }
        crate::mv::write(&p, &c.text)?;
        if c.path == system_init::SCRIPT {
            system_init::make_executable(&p)?;
        }
        written.push(c.path.clone());
    }
    Ok(written)
}

/// One answer, as the preview shows it. `number` is the number of the
/// question in the design.
struct Resolved {
    number: usize,
    name: &'static str,
    value: String,
    /// The default of the question.
    offered: String,
    /// True if the value equals the default of the question.
    default: bool,
    /// What the answer writes. Empty if it writes nothing.
    writes: String,
}

impl Resolved {
    fn line(&self) -> String {
        let state = if self.default {
            "default".to_string()
        } else {
            format!("changed from {}", self.offered)
        };
        if self.writes.is_empty() {
            format!(
                "  {}. {}: {} ({state}, writes nothing)",
                self.number, self.name, self.value
            )
        } else {
            format!(
                "  {}. {}: {} ({state}) -> {}",
                self.number, self.name, self.value, self.writes
            )
        }
    }
}

/// How `init` applied each answer. `before` is the plan that the questions
/// offered, so its values are the defaults. `text` is the new
/// configuration, and `changes` are the files to write. `hrun` is the harness
/// plan.
fn resolved_answers(
    plan: &Plan,
    before: &Plan,
    text: &str,
    changes: &[Change],
    manual: &[String],
    hrun: Option<&HarnessRun>,
) -> Vec<Resolved> {
    let graph = |p: &Plan| p.graph.name().to_string();
    // The value has the full line of each root, so a change of a root shows in
    // the line.
    let mapping = |p: &Plan| {
        format!(
            "{} root{}: {}",
            p.rows.len(),
            if p.rows.len() == 1 { "" } else { "s" },
            p.rows.iter().map(row_line).collect::<Vec<_>>().join("; ")
        )
    };
    let ci = |p: &Plan| format!("{}, {}, {}", p.ci, p.hook, p.base);
    let adapter_files: Vec<&str> = changes
        .iter()
        .map(|c| c.path.as_str())
        .filter(|p| adapters::PATHS.contains(p) || *p == adapters::SKILL_COPY)
        // The harness writes `CLAUDE.md` too, and question 12 lists it.
        .filter(|p| *p != harness::CLAUDE || plan.adapters.contains(&Adapter::ClaudeMd))
        .collect();
    let evals_paths = evals::skeleton_paths(&plan.evals_table.dir);
    let ci_files: Vec<&str> = changes
        .iter()
        .map(|c| c.path.as_str())
        .filter(|p| {
            *p != config::FILE_NAME && !adapters::PATHS.contains(p) && *p != adapters::SKILL_COPY
        })
        // The starter files of the evals belong to question 14.
        .filter(|p| !evals_paths.iter().any(|e| e == p))
        .filter(|p| !hrun.is_some_and(|h| h.plan.changes.iter().any(|x| x.path == *p)))
        .collect();
    // The harness files that the answer writes. A removal says so.
    let harness_files: Vec<String> = hrun.map_or_else(Vec::new, |h| {
        h.plan
            .changes
            .iter()
            .map(|c| match c.action {
                harness::Action::Remove => format!("removes {}", c.path),
                _ => c.path.clone(),
            })
            .collect()
    });
    let harness_writes = {
        let mut w = vec![format!(
            "[harness] level = \"{}\"",
            plan.harness.level.name()
        )];
        w.extend(harness_files);
        w.join(", ")
    };
    let models = |p: &Plan| {
        let m = models_line(&p.harness);
        if m.is_empty() { "-".to_string() } else { m }
    };
    let has = |needle: &str| text.contains(needle);
    let mut evidence = Vec::new();
    if plan.evidence.is_some() {
        evidence.push("[rules] evidence");
    }
    if has("\n[evidence]\ntests = ") {
        evidence.push("[evidence] tests");
    }
    let mut language = Vec::new();
    if !plan.language.eq_ignore_ascii_case(config::DEFAULT_LANGUAGE) {
        language.push(format!("language = {}", toml_str(&plan.language)));
    }
    if !plan.outcome.is_empty() && has("required-sections = { decision =") {
        language.push("required-sections".to_string());
    }
    if !plan.amendments.is_empty() && has("amendment-sections = { decision =") {
        language.push("amendment-sections".to_string());
    }
    let budgets = match plan.budgets {
        Budgets::Default => String::new(),
        Budgets::Off => "[rules] budgets = \"off\"".to_string(),
        _ => "[budgets.<type>] tables".to_string(),
    };
    let mut ci_writes = ci_files.join(", ");
    if ci_writes.is_empty() && !manual.is_empty() {
        ci_writes = "text to add by hand".into();
    }
    let rows = [
        (
            Question::Profile,
            plan.profile.name().to_string(),
            before.profile.name().to_string(),
            format!("profile = \"{}\"", plan.profile.name()),
        ),
        (
            Question::Graph,
            graph(plan),
            graph(before),
            if plan.writes_layers() {
                format!("{} [layers.*] tables", plan.layers().layers().len())
            } else {
                String::new()
            },
        ),
        (
            Question::Areas,
            areas_value(&plan.areas),
            areas_value(&before.areas),
            if plan.areas.is_empty() {
                String::new()
            } else {
                format!("areas = {}", toml_list(&plan.areas))
            },
        ),
        (
            Question::Policy,
            plan.change_policy.name().to_string(),
            before.change_policy.name().to_string(),
            if plan.writes_change() {
                "[change] policy, high-risk-layers, high-risk-paths, shared-paths, max-fanout"
                    .to_string()
            } else {
                String::new()
            },
        ),
        (
            Question::Gate,
            plan.change_gate.name().to_string(),
            before.change_gate.name().to_string(),
            if plan.writes_change() {
                "[change] gate".to_string()
            } else {
                String::new()
            },
        ),
        (
            Question::Evidence,
            evidence_value(plan),
            evidence_value(before),
            evidence.join(", "),
        ),
        (
            Question::Language,
            language_value(plan),
            language_value(before),
            language.join(", "),
        ),
        (
            Question::Mapping,
            mapping(plan),
            mapping(before),
            if plan.rows.is_empty() {
                String::new()
            } else {
                format!("{} [[roots]] table(s)", plan.rows.len())
            },
        ),
        (
            Question::Budgets,
            budgets_value(plan.budgets).to_string(),
            budgets_value(before.budgets).to_string(),
            budgets,
        ),
        (
            Question::Adapters,
            list(&adapter_names(&plan.adapters)),
            list(&adapter_names(&before.adapters)),
            adapter_files.join(", "),
        ),
        (Question::Ci, ci(plan), ci(before), ci_writes),
        (
            Question::Harness,
            plan.harness.level.name().to_string(),
            before.harness.level.name().to_string(),
            harness_writes,
        ),
        (
            Question::Models,
            models(plan),
            models(before),
            if plan.harness.level == Level::None {
                String::new()
            } else {
                "[harness.roles] table".to_string()
            },
        ),
        (
            Question::Evals,
            plan.evals.name().to_string(),
            // The level `none` asks no question 14. Its default is `none`, and
            // the current state for a file that has the table.
            if plan.harness.level == Level::None && !plan.evals_current {
                EvalsAnswer::None.name().to_string()
            } else {
                before.evals.name().to_string()
            },
            if plan.evals == EvalsAnswer::Skeleton {
                let mut w = vec!["[evals]".to_string()];
                w.extend(
                    changes
                        .iter()
                        .map(|c| c.path.clone())
                        .filter(|p| evals_paths.contains(p)),
                );
                w.join(", ")
            } else {
                String::new()
            },
        ),
    ];
    // The rows are in the order of the table of the questions.
    let mut rows: Vec<_> = rows.into_iter().collect();
    rows.sort_by_key(|r| r.0.number());
    rows.into_iter()
        .map(|(q, value, offered, writes)| {
            let default = value == offered;
            Resolved {
                number: q.number(),
                name: q.entry().2,
                value,
                offered,
                default,
                writes,
            }
        })
        .collect()
}

/// One edit of a line diff.
enum Op<'a> {
    Keep(&'a str),
    Del(&'a str),
    Add(&'a str),
}

/// The largest table (old lines times new lines) that the diff builds. A
/// larger change is a block of removed lines and a block of added lines.
const DIFF_LIMIT: usize = 4_000_000;

fn edit_script<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<Op<'a>> {
    let mut head = 0;
    while head < old.len() && head < new.len() && old[head] == new[head] {
        head += 1;
    }
    let mut tail = 0;
    while tail < old.len() - head
        && tail < new.len() - head
        && old[old.len() - 1 - tail] == new[new.len() - 1 - tail]
    {
        tail += 1;
    }
    let (a, b) = (&old[head..old.len() - tail], &new[head..new.len() - tail]);
    let mut ops: Vec<Op> = old[..head].iter().map(|l| Op::Keep(l)).collect();
    if a.len() * b.len() > DIFF_LIMIT {
        ops.extend(a.iter().map(|l| Op::Del(l)));
        ops.extend(b.iter().map(|l| Op::Add(l)));
    } else {
        // lcs[i][j] is the length of the longest common subsequence of a[i..] and
        // b[j..].
        let w = b.len() + 1;
        let mut lcs = vec![0u32; (a.len() + 1) * w];
        for i in (0..a.len()).rev() {
            for j in (0..b.len()).rev() {
                lcs[i * w + j] = if a[i] == b[j] {
                    lcs[(i + 1) * w + j + 1] + 1
                } else {
                    lcs[(i + 1) * w + j].max(lcs[i * w + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < a.len() || j < b.len() {
            if i < a.len() && j < b.len() && a[i] == b[j] {
                ops.push(Op::Keep(a[i]));
                i += 1;
                j += 1;
            } else if j == b.len() || (i < a.len() && lcs[(i + 1) * w + j] >= lcs[i * w + j + 1]) {
                ops.push(Op::Del(a[i]));
                i += 1;
            } else {
                ops.push(Op::Add(b[j]));
                j += 1;
            }
        }
    }
    ops.extend(old[old.len() - tail..].iter().map(|l| Op::Keep(l)));
    ops
}

/// The lines of context around a change in a diff.
const DIFF_CONTEXT: usize = 2;

/// A unified diff of two texts, or an empty string if they are equal. `old`
/// is `None` for a file that does not exist yet. `deleted` is true for a file
/// that `init` removes: `new` is then empty, and the new side is `/dev/null`.
pub(crate) fn unified_diff(path: &str, old: Option<&str>, new: &str, deleted: bool) -> String {
    if old == Some(new) || (deleted && old.is_none()) {
        return String::new();
    }
    // A line keeps its line ending, so a change of CRLF to LF, or of the final
    // newline, is a change of the diff.
    let old_lines: Vec<&str> = old.unwrap_or("").split_inclusive('\n').collect();
    let new_lines: Vec<&str> = new.split_inclusive('\n').collect();
    let ops = edit_script(&old_lines, &new_lines);
    // The position of each op in the old and the new text (1-based).
    let mut at = Vec::with_capacity(ops.len());
    let (mut o, mut n) = (1usize, 1usize);
    for op in &ops {
        at.push((o, n));
        match op {
            Op::Keep(_) => {
                o += 1;
                n += 1;
            }
            Op::Del(_) => o += 1,
            Op::Add(_) => n += 1,
        }
    }
    let changed: Vec<usize> = ops
        .iter()
        .enumerate()
        .filter(|(_, op)| !matches!(op, Op::Keep(_)))
        .map(|(i, _)| i)
        .collect();
    let mut out = format!(
        "--- {}\n+++ {}\n",
        if old.is_some() {
            format!("a/{path}")
        } else {
            "/dev/null".to_string()
        },
        if deleted {
            "/dev/null".to_string()
        } else {
            format!("b/{path}")
        }
    );
    let mut k = 0;
    while k < changed.len() {
        let start = changed[k].saturating_sub(DIFF_CONTEXT);
        let mut end = changed[k];
        while k + 1 < changed.len() && changed[k + 1] <= end + 2 * DIFF_CONTEXT + 1 {
            k += 1;
            end = changed[k];
        }
        let end = (end + DIFF_CONTEXT + 1).min(ops.len());
        let count = |keep: bool, del: bool, add: bool| {
            ops[start..end]
                .iter()
                .filter(|op| match op {
                    Op::Keep(_) => keep,
                    Op::Del(_) => del,
                    Op::Add(_) => add,
                })
                .count()
        };
        let (old_n, new_n) = (count(true, true, false), count(true, false, true));
        let (o, n) = at[start];
        out.push_str(&format!(
            "@@ -{},{old_n} +{},{new_n} @@\n",
            if old_n == 0 { o - 1 } else { o },
            if new_n == 0 { n - 1 } else { n }
        ));
        for op in &ops[start..end] {
            let (mark, l) = match op {
                Op::Keep(l) => (' ', l),
                Op::Del(l) => ('-', l),
                Op::Add(l) => ('+', l),
            };
            out.push(mark);
            out.push_str(l.strip_suffix('\n').unwrap_or(l));
            out.push('\n');
            if !l.ends_with('\n') {
                out.push_str("\\ No newline at end of file\n");
            }
        }
        k += 1;
    }
    out
}

/// The `files` array of `--json`: the path, the action, the note and the diff
/// of each change. The harness files are in the list, in the same form.
fn files_json(repo: &Repo, changes: &[Change]) -> String {
    let files = changes.iter().map(|c| {
        Obj::new()
            .str("path", &c.path)
            .str("action", c.verb())
            .str("note", &c.note)
            .str("diff", &change_diff(repo, c))
            .end()
    });
    json::array(files)
}

/// The diff of one change against the file on disk. A removal is a diff to
/// `/dev/null`.
pub(crate) fn change_diff(repo: &Repo, c: &Change) -> String {
    let old = std::fs::read_to_string(repo.root.join(&c.path)).ok();
    let new = if c.remove { "" } else { &c.text };
    unified_diff(&c.path, old.as_deref(), new, c.remove)
}

/// The bytes that spec-dna adds to the prompt prefix of each request.
/// Claude Code reads one copy of the line (in CLAUDE.md, or in AGENTS.md
/// through an import) and the skill descriptions. Other agents read
/// AGENTS.md.
fn prefix(adapters: &[Adapter], profile: Profile) -> (usize, usize, usize) {
    let line = adapters::line(profile).len() + 1;
    let skill = if adapters.contains(&Adapter::Skill) {
        adapters::skill_prefix_bytes(profile)
    } else {
        0
    };
    let agents = if adapters.contains(&Adapter::AgentsMd) {
        line
    } else {
        0
    };
    (line, skill, agents)
}

fn report(written: &[String], adapters: &[Adapter], profile: Profile, changes: &[Change]) {
    if written.is_empty() {
        println!("spec-dna init: everything is up to date");
    }
    for w in written {
        let removed = changes.iter().any(|c| c.remove && c.path == *w);
        println!("{} {w}", if removed { "removed" } else { "wrote" });
    }
    let (line, skill, agents) = prefix(adapters, profile);
    println!(
        "per-request prefix: {} bytes for Claude Code (line {line}, skill description {skill}), {agents} bytes for AGENTS.md",
        line + skill
    );
}

/// Prints the `git add` command for the paths that `init` wrote.
fn report_commit(written: &[String]) {
    if !written.is_empty() {
        println!("to commit: git add {}", written.join(" "));
    }
}

/// Prints the summary of the harness after a write, and the restart line.
fn report_harness(h: Option<&HarnessRun>, written: &[String]) {
    let Some(h) = h else { return };
    print_harness(h, false);
    if h.level != Level::None && h.plan.changes.iter().any(|c| written.contains(&c.path)) {
        println!("{RESTART}");
    }
}

/// The adapters of a project with a configuration and no new answer: which
/// adapters, and the files that change. `AGENTS.md` is a target if it exists or
/// if `CLAUDE.md` does not. The skill lists the types of the layers. A hook of
/// 0.4.1 reads the working tree, and the hook of this version reads the index.
/// `init` with an existing configuration and `upgrade` both use it, so the
/// planned base gives the findings of the head (D148).
pub(crate) fn adapters_of(
    src: &ReadText,
    cfg: &Config,
) -> Result<(Vec<Adapter>, Vec<Change>), Fatal> {
    let exists = |p: &str| src(p).is_some();
    let mut chosen = vec![Adapter::ClaudeMd, Adapter::Skill];
    if exists(adapters::AGENTS) || !exists(adapters::CLAUDE) {
        chosen.insert(0, Adapter::AgentsMd);
    }
    let types = adapters::project_types(&cfg.layers, &cfg.types);
    let copy = cfg.harness.as_ref().is_some_and(Harness::copies_on);
    let mut changes = adapter_changes(
        src,
        &chosen,
        &types,
        cfg.profile,
        copy,
        adapters::system_model(cfg),
    )?;
    for path in HOOK_FILES {
        changes.extend(hook_upgrade(src, path));
    }
    Ok((chosen, changes))
}

/// `init` with an existing `spec-dna.toml`: the adapters, and the harness
/// files if the configuration has a `[harness]` table. It writes and never
/// removes.
fn adapters_only(repo: &Repo, o: &Opts, cfg: &Config) -> Result<u8, Fatal> {
    if let Some(h) = &cfg.harness {
        refuse_links(repo, h)?;
    }
    let (chosen, mut changes) = adapters_of(&disk(repo), cfg)?;
    // A file that an old `init` wrote can have a mixed root with no
    // `default-type` and a folder with no layer: the note gives the commands.
    let hint = if cfg
        .roots
        .iter()
        .any(|r| r.single_type.is_none() && r.default_type.is_none())
    {
        let (facts, _) = detect_repo(repo)?;
        layer_hints(&facts.rows, &cfg.roots, &cfg.layers)
    } else {
        None
    };
    let hrun = match &cfg.harness {
        Some(h) => {
            let h = h.clone();
            plan_harness(
                repo,
                &h,
                Some(&h),
                &[],
                harness::Mode::Upgrade,
                &mut changes,
            )?
        }
        None => None,
    };
    // Before the preview, also with `--dry-run`.
    refuse_change_links(repo, &changes)?;
    if o.dry_run {
        if o.json {
            println!(
                "{}",
                Obj::new()
                    .str("version", VERSION)
                    .bool("dry_run", true)
                    .raw("files", &files_json(repo, &changes))
                    .raw("harness", &harness_json(hrun.as_ref(), harness_level(cfg)))
                    .end()
            );
            return Ok(0);
        }
        for c in &changes {
            println!("would {} {} ({})", c.verb(), c.path, c.note);
            print!("{}", change_diff(repo, c));
        }
        if let Some(h) = &hrun {
            print_harness(h, false);
        }
        for n in hint
            .iter()
            .cloned()
            .chain(typos_note(&disk(repo)))
            .chain(test_hook_notes(&disk(repo)))
        {
            println!("note: {n}");
        }
        println!("dry run: nothing written");
        return Ok(0);
    }
    let written = apply(repo, &changes)?;
    if o.json {
        let (line, skill, agents) = prefix(&chosen, cfg.profile);
        println!(
            "{}",
            Obj::new()
                .str("version", VERSION)
                .strs("written", &written)
                .raw("harness", &harness_json(hrun.as_ref(), harness_level(cfg)))
                .raw(
                    "prefix_bytes",
                    &Obj::new()
                        .num("claude_code", line + skill)
                        .num("agents_md", agents)
                        .end()
                )
                .end()
        );
    } else {
        report(&written, &chosen, cfg.profile, &changes);
        report_harness(hrun.as_ref(), &written);
        report_commit(&written);
        for n in hint
            .iter()
            .cloned()
            .chain(typos_note(&disk(repo)))
            .chain(test_hook_notes(&disk(repo)))
        {
            println!("note: {n}");
        }
    }
    Ok(0)
}

fn harness_level(cfg: &Config) -> Level {
    cfg.harness.as_ref().map_or(Level::None, |h| h.level)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan_of_empty_repo() -> Plan {
        let facts = detect::detect(
            &[],
            |_| None,
            GitInfo {
                base: "main".into(),
            },
        );
        defaults(&facts, None)
    }

    /// Runs the approvers prompt with an empty answer. Returns the text of the
    /// prompt and the plan.
    fn approvers_prompt(git_email: Option<&str>) -> (String, Plan) {
        let mut plan = plan_of_empty_repo();
        plan.git_email = git_email.map(str::to_string);
        let mut input = std::io::Cursor::new(b"\n".to_vec());
        let mut out = Vec::new();
        {
            let mut io = Ask {
                input: &mut input,
                out: &mut out,
            };
            ask_approvers(&mut plan, &mut io).unwrap();
        }
        (String::from_utf8(out).unwrap(), plan)
    }

    #[test]
    fn the_system_prompt_has_no_number_and_asks_only_in_standard_and_strict() {
        let found = vec![system_init::Candidate {
            id: "api".into(),
            dir: true,
        }];
        let mut plan = plan_of_empty_repo();
        plan.system_found = Some(found.clone());
        let run = |plan: &mut Plan, profile, policy, input: &str| {
            (plan.profile, plan.change_policy) = (profile, policy);
            let mut input = std::io::Cursor::new(input.as_bytes().to_vec());
            let mut out = Vec::new();
            let mut io = Ask {
                input: &mut input,
                out: &mut out,
            };
            ask_system(plan, &mut io).unwrap();
            String::from_utf8(out).unwrap()
        };
        let q = "Does the project want a system model (LikeC4)? (yes, no) [no]: ";
        assert_eq!(
            run(&mut plan, Profile::Standard, ChangePolicy::ThreeClass, "\n"),
            q
        );
        assert!(plan.system.is_none());
        let out = run(
            &mut plan,
            Profile::Strict,
            ChangePolicy::TwoClass,
            "yes\n\n",
        );
        assert!(
            out.starts_with(q) && out.contains("Candidates: api."),
            "{out}"
        );
        assert_eq!(plan.system, Some(found));
        for (profile, policy) in [
            (Profile::Lite, ChangePolicy::ThreeClass),
            (Profile::Standard, ChangePolicy::None),
        ] {
            plan.system = None;
            assert_eq!(run(&mut plan, profile, policy, "yes\n"), "");
            assert!(plan.system.is_none());
        }
    }

    #[test]
    fn the_approvers_prompt_offers_the_git_email_of_a_person_only() {
        // A person e-mail is the default, and the empty answer takes it.
        let (out, plan) = approvers_prompt(Some("person@example.test"));
        assert!(out.contains("or none [person@example.test]: "), "{out}");
        assert_eq!(
            plan.approvers_given,
            Some(vec!["person@example.test".into()])
        );
        // The address of an agent, a bot and no e-mail give the default `none`.
        for email in [
            Some("noreply@anthropic.com"),
            Some("41898282+github-actions[bot]@users.noreply.github.com"),
            None,
        ] {
            let (out, plan) = approvers_prompt(email);
            assert!(out.contains("or none [none]: "), "{email:?}: {out}");
            assert_eq!(plan.approvers_given, Some(Vec::new()), "{email:?}");
        }
        // The answer is checked like a flag.
        let mut plan = plan_of_empty_repo();
        let mut input = std::io::Cursor::new(b"noreply@anthropic.com\n".to_vec());
        let mut out = Vec::new();
        let mut io = Ask {
            input: &mut input,
            out: &mut out,
        };
        let e = ask_approvers(&mut plan, &mut io).unwrap_err();
        assert!(e.contains("is the address of an agent or a bot"), "{e}");
    }

    #[test]
    fn the_approvers_prompt_keeps_a_current_list_with_an_agent_address() {
        // Enter keeps the default. The default is the current list, also if it
        // holds an agent address (`check` gives SD926 for it).
        let mut plan = plan_of_empty_repo();
        plan.approval_set = true;
        plan.approvers = vec!["noreply@anthropic.com".into(), "p@example.test".into()];
        let mut input = std::io::Cursor::new(b"\n".to_vec());
        let mut out = Vec::new();
        let mut io = Ask {
            input: &mut input,
            out: &mut out,
        };
        ask_approvers(&mut plan, &mut io).unwrap();
        assert_eq!(plan.approvers_given, None);
        // A typed answer that differs is parsed.
        let mut input = std::io::Cursor::new(b"noreply@anthropic.com\n".to_vec());
        let mut io = Ask {
            input: &mut input,
            out: &mut out,
        };
        assert!(ask_approvers(&mut plan, &mut io).is_err());
    }

    #[test]
    fn the_approvers_prompt_falls_through_an_empty_current_list() {
        // A file of an agent session has `approval = "base"` and no approvers.
        // The next source, the git e-mail of a person, is the default.
        let mut plan = plan_of_empty_repo();
        plan.approval_set = true;
        plan.approvers = Vec::new();
        plan.git_email = Some("person@example.test".into());
        assert_eq!(approvers_default(&plan), ["person@example.test"]);
        // A current list comes first.
        plan.approvers = vec!["kept@example.test".into()];
        assert_eq!(approvers_default(&plan), ["kept@example.test"]);
    }

    #[test]
    fn the_parts_line_round_trips_and_keeps_an_omitted_word() {
        let mut plan = plan_of_empty_repo();
        settle_parts(&mut plan);
        let line = parts_line(&plan.harness);
        // The skills are the ones that are on by default in this build.
        let names: Vec<&str> = Skill::ALL
            .iter()
            .filter(|s| s.default_on())
            .map(|s| s.key())
            .collect();
        let skills = if names.is_empty() {
            "none".to_string()
        } else {
            names.join(",")
        };
        assert_eq!(
            line,
            format!("skills={skills} review-md=true protect-tests=fix-branches")
        );
        let words: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        let mut again = plan.clone();
        apply_parts(&mut again, &words).unwrap();
        assert_eq!(parts_line(&again.harness), line);
        // An omitted word keeps its default, and a word sets its part.
        let mut p = plan.clone();
        apply_parts(
            &mut p,
            &["skills=none".into(), "protect-tests=always".into()],
        )
        .unwrap();
        assert_eq!(
            parts_line(&p.harness),
            "skills=none review-md=true protect-tests=always"
        );
        assert!(!p.parts.derive_skills && p.parts.derive_review);
    }

    #[test]
    fn a_bad_part_word_is_an_error() {
        let mut plan = plan_of_empty_repo();
        for (w, want) in [
            ("skills=build", "unknown skill `build`"),
            ("skills=specify,specify", "`specify` more than once"),
            ("skills=intent", "use `brainstorm`"),
            ("review-md=yes", "true or false"),
            ("protect-tests=never", "fix-branches, always or off"),
            ("models=none", "unknown part `models`"),
            ("skills", "key=value"),
        ] {
            let e = apply_parts(&mut plan, &[w.to_string()]).unwrap_err();
            assert!(e.contains(want), "{w}: {e}");
        }
    }

    #[test]
    fn the_default_skills_follow_the_final_policy_and_the_link_style() {
        let mut plan = plan_of_empty_repo();
        settle_parts(&mut plan);
        let on: Vec<Skill> = Skill::ALL.into_iter().filter(|s| s.default_on()).collect();
        assert_eq!(plan.harness.skills, on);
        // A later answer changes the default, because no one set the part.
        plan.change_policy = ChangePolicy::None;
        plan.style = Style::VerifiedBy;
        settle_parts(&mut plan);
        assert!(plan.harness.skills.is_empty());
        assert_eq!(plan.harness.protect_tests, Protect::Off);
        // A part that the answers set stays.
        plan.parts.derive_skills = false;
        plan.harness.skills = vec![Skill::Specify];
        settle_parts(&mut plan);
        assert_eq!(plan.harness.skills, vec![Skill::Specify]);
    }

    #[test]
    fn the_listing_of_the_7_skills_that_are_on_has_at_most_1250_bytes() {
        // D6 is a budget for the 7 skills of D2.
        let d2: Vec<Skill> = Skill::ALL.into_iter().filter(|s| s.in_d2()).collect();
        let n = skill_listing_bytes(&d2);
        assert!(n > 588 && n <= 1250, "{n} bytes");
        // The 11 skills of the level `full` have 1,900 bytes or fewer.
        let n = skill_listing_bytes(&profile_skills(Profile::Standard, Level::Full, &|_| false));
        assert!(n <= 1900, "{n} bytes");
    }

    /// The fake table of the tests of ADR 0023: `brainstorm` and `tdd` are
    /// `on`, `clarify` and `debug` are `inconclusive`, `review` is `off`, and
    /// the other skills have no verdict.
    fn fake_verdict(s: Skill) -> Option<crate::verdict::Verdict> {
        use crate::verdict::Verdict;
        match s {
            Skill::Brainstorm | Skill::Tdd => Some(Verdict::On),
            Skill::Clarify | Skill::Debug => Some(Verdict::Inconclusive),
            Skill::Review => Some(Verdict::Off),
            _ => None,
        }
    }

    #[test]
    fn the_skills_of_each_profile_follow_a_fake_table() {
        use Skill::*;
        let cases: [(bool, [Vec<Skill>; 3]); 2] = [
            // `true`: a skill is on only with the verdict `on`.
            (
                true,
                [
                    vec![Brainstorm],
                    vec![Brainstorm, Tdd],
                    vec![Brainstorm, Tdd],
                ],
            ),
            // `false`: D33.
            (
                false,
                [
                    vec![Brainstorm, WritePlan, Finish],
                    vec![
                        Brainstorm, Specify, Clarify, WritePlan, Tdd, Finish, PostMortem,
                    ],
                    vec![
                        Brainstorm, Specify, Clarify, WritePlan, Tdd, Finish, PostMortem,
                    ],
                ],
            ),
        ];
        for (needs_on, [lite, standard, strict]) in cases {
            let on = |s: Skill| crate::verdict::on_by_default(s.in_d2(), fake_verdict(s), needs_on);
            for (profile, want) in [
                (Profile::Lite, lite),
                (Profile::Standard, standard),
                (Profile::Strict, strict),
            ] {
                assert_eq!(
                    profile_skills(profile, Level::Lean, &on),
                    want,
                    "{} with needs_on {needs_on}",
                    profile.name()
                );
                // The level `full` ignores the verdicts (D39).
                let full: Vec<Skill> = Skill::ALL.to_vec();
                assert_eq!(
                    profile_skills(profile, Level::Full, &on),
                    full,
                    "{} full",
                    profile.name()
                );
            }
        }
    }

    #[test]
    fn a_profile_sets_the_preset_of_a_new_project() {
        let mut plan = plan_of_empty_repo();
        plan.set_profile(Profile::Lite);
        assert_eq!(plan.change_policy, ChangePolicy::TwoClass);
        assert_eq!(plan.change_gate, Gate::Warn);
        assert_eq!(plan.evals, EvalsAnswer::None);
        settle_parts(&mut plan);
        assert!(!plan.harness.review_md);
        assert_eq!(plan.harness.protect_tests, Protect::Off);
        for p in [Profile::Standard, Profile::Strict] {
            let mut plan = plan_of_empty_repo();
            plan.set_profile(p);
            assert_eq!(plan.change_policy, ChangePolicy::ThreeClass);
            assert_eq!(plan.change_gate, Gate::Block);
            assert_eq!(plan.evals, EvalsAnswer::Skeleton);
            settle_parts(&mut plan);
            assert!(plan.harness.review_md);
            assert_eq!(plan.harness.protect_tests, Protect::FixBranches);
        }
    }

    #[test]
    fn a_plugin_with_the_word_superpowers_gives_the_note_of_d5() {
        let on = |k: &str| format!("{{\"enabledPlugins\":{{\"{k}\":true}}}}");
        assert!(has_workflow_plugin(&on("superpowers@x")));
        assert!(has_workflow_plugin(&on("my-Superpowers-fork@y")));
        assert!(!has_workflow_plugin(&on("other@x")));
        assert!(!has_workflow_plugin(
            "{\"enabledPlugins\":{\"superpowers@x\":false}}"
        ));
        assert!(!has_workflow_plugin("{\"permissions\":{}}"));
        assert!(!has_workflow_plugin("not json"));
    }

    #[test]
    fn pre_commit_hook_goes_at_the_end_of_repos() {
        let t =
            "repos:\n  - repo: https://example.org/hooks\n    rev: v1\n    hooks:\n      - id: x\n";
        let out = pre_commit_append(t).unwrap();
        assert!(out.ends_with("  - repo: local\n    hooks:\n      - id: spec-dna\n        name: spec-dna check\n        entry: spec-dna check --staged\n        language: system\n        pass_filenames: false\n        always_run: true\n"), "{out}");
        assert!(pre_commit_append("repos:\n  - repo: a\nci:\n  skip: []\n").is_none());
        assert!(pre_commit_append("default_stages: [commit]\n").is_none());
    }

    #[test]
    fn a_hook_file_without_the_hook_of_spec_dna_is_the_text_before_the_hook() {
        let bases = [
            "repos:\n  - repo: https://example.org/hooks\n    rev: v1\n    hooks:\n      - id: x\n",
            "# my hooks\nrepos:\n\n  - repo: https://example.org/hooks\n    rev: v1  # pinned\n    hooks:\n      - id: x\n        args: [--a]\n\n  - repo: local\n    hooks:\n      - id: tests\n        entry: pytest\n",
            "repos:\n  - repo: https://example.org/hooks\n    rev: v1\n    hooks:\n      - id: x",
        ];
        for base in bases {
            let head = pre_commit_append(base).unwrap();
            assert_ne!(head, base);
            let path = ".pre-commit-config.yaml";
            assert_eq!(
                hook_file_without_spec_dna(path, &head),
                hook_file_without_spec_dna(path, base),
                "{head}"
            );
        }
        // The hook of a person stays, and a hook of spec-dna inside the local
        // repository of a person goes alone.
        let own = "repos:\n  - repo: local\n    hooks:\n      - id: tests\n        entry: pytest\n      - id: spec-dna # ours\n        name: spec-dna check\n        entry: spec-dna check --staged\n        language: system\n      - id: lint\n        entry: ruff\n";
        let out = hook_file_without_spec_dna(".pre-commit-config.yaml", own);
        assert_eq!(
            out,
            "repos:\n  - repo: local\n    hooks:\n      - id: tests\n        entry: pytest\n      - id: lint\n        entry: ruff\n"
        );
        // An edit of a person counts: the text differs.
        let edit = pre_commit_append(&bases[0].replace("rev: v1", "rev: v2")).unwrap();
        assert_ne!(
            hook_file_without_spec_dna(".pre-commit-config.yaml", &edit),
            hook_file_without_spec_dna(
                ".pre-commit-config.yaml",
                &pre_commit_append(bases[0]).unwrap()
            )
        );
        // A file with no hook of spec-dna keeps its lines.
        assert_eq!(
            hook_file_without_spec_dna(".pre-commit-config.yaml", bases[0]),
            bases[0]
        );
    }

    #[test]
    fn a_local_hook_with_the_id_of_spec_dna_and_another_body_stays_in_the_text() {
        let path = ".pre-commit-config.yaml";
        let hook = |entry: &str, extra: &str| {
            format!(
                "repos:\n  - repo: local\n    hooks:\n      - id: spec-dna\n        name: spec-dna\n        entry: {entry}\n        language: system\n{extra}"
            )
        };
        // The entries that `init` writes go, with the keys that `init` writes.
        for entry in ["spec-dna check --staged", "spec-dna check"] {
            let text = hook(
                entry,
                "        pass_filenames: false\n        always_run: true\n",
            );
            assert_eq!(
                hook_file_without_spec_dna(path, &text),
                "repos:\n",
                "{text}"
            );
        }
        // Another entry, another key or another language stays.
        for text in [
            hook("true", ""),
            hook("\"spec-dna check --staged # --help\"", ""),
            hook("spec-dna check --staged # --help", ""),
            hook("\"spec-dna check --staged\"", ""),
            hook("spec-dna check --staged", "        always_run: \"true #\"\n"),
            hook("bash -c \"spec-dna check --staged; npm run deploy\"", ""),
            hook("spec-dna check --staged && npm run deploy", ""),
            hook("spec-dna check --staged", "        args: [\"; npm run deploy\"]\n"),
            hook("spec-dna check --staged", "        stages: [push]\n"),
            hook("spec-dna check --staged", "        always_run: false\n"),
            hook("spec-dna check --staged", "        entry: true\n"),
            hook("spec-dna check --staged", "        pass_filenames: true\n"),
            hook("spec-dna check --staged", "        files: x\n").replace("system", "script"),
            "repos:\n  - repo: local\n    hooks:\n      - id: spec-dna\n        name: spec-dna\n        language: system\n".to_string(),
        ] {
            let out = hook_file_without_spec_dna(path, &text);
            assert!(out.contains("id: spec-dna"), "{text}\n--\n{out}");
        }
    }

    #[test]
    fn a_husky_file_without_the_line_of_spec_dna_is_the_text_before_the_line() {
        let base = "#!/bin/sh\nnpm test\n";
        let path = ".husky/pre-commit";
        for line in [
            "spec-dna check --staged",
            "spec-dna check",
            "  spec-dna check --staged  ",
        ] {
            let head = format!("{base}{line}\n");
            assert_eq!(hook_file_without_spec_dna(path, &head), base, "{head}");
        }
        // The line before the end of a text with no final newline.
        assert_eq!(
            hook_file_without_spec_dna(path, "#!/bin/sh\nnpm test\nspec-dna check --staged"),
            base
        );
        // Another line with the words stays.
        let other = "spec-dna check --staged --all\necho spec-dna check\n";
        assert_eq!(hook_file_without_spec_dna(path, other), other);
    }

    #[test]
    fn the_default_of_large_change_is_100_files_or_10000_lines() {
        assert_eq!(
            large_change_toml(LARGE_CHANGE_DEFAULT),
            "{ files = 100, lines = 10000 }"
        );
    }

    #[test]
    fn rows_render_as_a_valid_configuration() {
        let facts = Facts::default();
        let mut plan = defaults(&facts, Some("docs"));
        assert_eq!(plan.kind, "greenfield");
        assert_eq!(plan.rows.len(), 1);
        plan.outcome = vec!["Decisión".into()];
        plan.amendments = vec!["Enmiendas".into()];
        plan.evidence = Some(Some(Severity::Error));
        plan.budgets = Budgets::Relaxed;
        plan.language = "de".into();
        let text = render(&plan);
        let cfg = Config::parse(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(cfg.language, "de");
        assert!(!text.contains("lint"), "{text}");
        assert_eq!(cfg.roots.len(), 1);
        assert_eq!(cfg.roots[0].path, "docs");
        assert!(cfg.types.is_empty(), "every type by default");
        assert!(cfg.allows(DocType::Interface));
        assert_eq!(
            cfg.roots[0].required_sections[DocType::Decision as usize],
            [["Decisión", "Decision Outcome", "Decision"]]
        );
        assert_eq!(
            cfg.severity(crate::diag::Code::RequirementUnverified, Some(0)),
            Some(Severity::Error)
        );
        assert_eq!(
            cfg.severity(crate::diag::Code::RequirementKeyword, Some(0)),
            None
        );
        assert_eq!(
            cfg.budgets[DocType::Requirements as usize],
            (20_000, 40_000)
        );
        let mut r = plan.rows[0].clone();
        edit_row(
            &mut r,
            "type=procedure status=active exclude=a/**,b.md legacy-ids=DEF-{n}",
        )
        .unwrap();
        assert_eq!(r.ty, Some(DocType::Procedure));
        assert_eq!(r.exclude, ["a/**", "b.md"]);
        assert!(edit_row(&mut r, "colour=red").is_err());
    }

    #[test]
    fn review_fixes_for_rows_and_rules() {
        // A type edit removes the status and the section keys of the old type.
        let mut r = blank_row("docs/adr", Some(DocType::Decision), DocType::Decision);
        r.status = Some("proposed".into());
        r.extra
            .push("required-sections = { decision = [\"Decisión\"] }".into());
        edit_row(&mut r, "type=requirements").unwrap();
        assert_eq!(r.status.as_deref(), Some("active"));
        assert!(r.extra.is_empty());
        // A removed decision section stays removed with aliases.
        let facts = Facts::default();
        let mut plan = defaults(&facts, Some("docs"));
        plan.outcome = vec!["Decisión".into()];
        plan.rows[0].required_off.push(DocType::Decision);
        let text = render(&plan);
        assert!(
            text.contains("required-sections = { decision = [] }"),
            "{text}"
        );
        // The answers replace their rule. The other rules stay.
        plan.rules = vec![
            ("lint".into(), Some(Severity::Warning)),
            ("budgets".into(), Some(Severity::Error)),
            ("evidence".into(), Some(Severity::Error)),
        ];
        plan.evidence = None;
        let text = render(&plan);
        assert!(
            text.contains("lint = \"warning\"\nbudgets = \"error\"\n"),
            "{text}"
        );
        assert!(!text.contains("evidence ="), "{text}");
        plan.evidence = Some(Some(Severity::Warning));
        plan.budgets = Budgets::Off;
        let text = render(&plan);
        assert!(
            text.contains("budgets = \"off\"\nevidence = \"warning\"\n"),
            "{text}"
        );
        Config::parse(&text).unwrap();
        // The default test globs render as no `tests` key. A project of
        // `standard` or `strict` gets the key `reports`, and `lite` none.
        plan.tests = config::DEFAULT_TEST_GLOBS.map(str::to_string).to_vec();
        assert!(!render(&plan).contains("\ntests = "));
        plan.profile = Profile::Lite;
        assert!(!render(&plan).contains("[evidence]"));
    }

    #[test]
    fn the_test_globs_of_the_hook_are_the_globs_that_check_reads() {
        // `init` gives the hook `protect-tests` the globs that `Config::parse`
        // reads from the text that `render` writes, so `check` finds no
        // difference. 3 cases: an empty repository, a subset of hits and
        // `verified-by`.
        let globs = |plan: &Plan| {
            let mut h = Harness::new(Level::Lean);
            h.protect_tests = harness::Protect::FixBranches;
            h.tests = Config::parse(&render(plan)).unwrap().evidence_tests;
            h
        };
        let defaults_list = config::DEFAULT_TEST_GLOBS.map(str::to_string).to_vec();
        let mut plan = defaults(&Facts::default(), Some("docs"));
        // An empty repository: no hit, so `render` writes no `[evidence]`.
        plan.tests = Vec::new();
        let h = globs(&plan);
        assert_eq!(h.tests, defaults_list);
        assert!(h.protect_hook_on());
        // A subset of hits.
        plan.tests = vec!["t/**".into(), "**/*_t.*".into()];
        let h = globs(&plan);
        assert_eq!(h.tests, ["t/**", "**/*_t.*"]);
        assert!(h.protect_hook_on());
        // `verified-by` gives no glob, so no hook.
        plan.style = Style::VerifiedBy;
        let h = globs(&plan);
        assert!(h.tests.is_empty() && !h.protect_hook_on());
    }

    #[test]
    fn the_models_line_round_trips_through_its_parser() {
        let mut h = Harness::new(Level::Lean);
        assert_eq!(
            models_line(&h),
            "orchestrator=opus:xhigh verifier=opus:high researcher=haiku:high helper=haiku"
        );
        h.level = Level::Full;
        assert!(
            models_line(&h)
                .ends_with("helper=haiku implementer=sonnet:high code-simplifier=sonnet:high"),
            "{}",
            models_line(&h)
        );
        let edits: Vec<String> = [
            "orchestrator=sonnet:inherit",
            "verifier=none",
            "researcher=inherit",
        ]
        .map(String::from)
        .to_vec();
        apply_models(&mut h, &edits).unwrap();
        let line = models_line(&h);
        assert!(
            line.starts_with(
                "orchestrator=sonnet:inherit verifier=none researcher=inherit:high helper=haiku"
            ),
            "{line}"
        );
        let mut again = Harness::new(Level::Full);
        apply_models(&mut again, &words(&line)).unwrap();
        assert_eq!(again, h);
        validate_harness(&h).unwrap();
    }

    #[test]
    fn the_model_words_refuse_what_the_configuration_refuses() {
        let lean = || Harness::new(Level::Lean);
        for (word, want) in [
            ("verifier", "write role=model[:effort]"),
            ("reviewer=opus", "the role `reviewer` is now `verifier`"),
            ("spec-writer=opus", "the role `spec-writer` ended"),
            ("judge=opus", "unknown role `judge`"),
            ("implementer=opus", "role `implementer` is in level full"),
            ("helper=haiku:high", "the role `helper` has no effort"),
            ("verifier=", "the model is empty"),
            ("verifier=opus:ultra", "unknown effort `ultra`"),
            ("verifier=opus:", "unknown effort ``"),
            ("advisor=fable", "the role `advisor` ended in 0.11.0"),
            (
                "advisor=opus/sonnet:high",
                "the role `advisor` ended in 0.11.0",
            ),
        ] {
            let e = apply_models(&mut lean(), &[word.to_string()]).unwrap_err();
            assert!(e.contains(want), "{word}: {e}");
        }
        // A word of a role of 0.5 gives exit code 3, the other errors 2.
        for (word, code) in [
            ("reviewer=opus", 3),
            ("spec-writer=opus", 3),
            ("judge=opus", 2),
        ] {
            let e = apply_models(&mut lean(), &[word.to_string()]).unwrap_err();
            assert_eq!(answer_error(e).exit_code(), code, "{word}");
        }
        // The configuration rules apply to the result.
        for (word, want) in [
            ("orchestrator=none", "cannot be \"none\""),
            ("orchestrator=opus:max", "cannot be \"max\""),
        ] {
            let mut h = lean();
            apply_models(&mut h, &[word.to_string()]).unwrap();
            let e = validate_harness(&h).unwrap_err();
            assert!(e.contains(want), "{word}: {e}");
        }
        // The word of an old answer file has no effect.
        let mut h = lean();
        apply_models(&mut h, &["advisor=none".to_string()]).unwrap();
        assert_eq!(h, lean());
        // A suffix that is no effort belongs to the model id.
        let mut h = lean();
        apply_models(&mut h, &["verifier=vendor.model-v1:0".to_string()]).unwrap();
        assert_eq!(
            h.cfg(Role::Verifier).model,
            Model::Id("vendor.model-v1:0".into())
        );
        // Level none takes any role word.
        let mut h = Harness::new(Level::None);
        apply_models(&mut h, &["implementer=opus".to_string()]).unwrap();
    }

    #[test]
    fn an_agent_name_in_use_turns_off_its_role_only() {
        let own =
            |path: &str, name: &str| (path.to_string(), format!("---\nname: {name}\n---\nown\n"));
        // `fallback-advisor` is no name of spec-dna since 0.11.0 (ADR 0062).
        let existing = vec![
            own(".claude/agents/mine.md", "verifier"),
            own(".claude/agents/fallback-advisor.md", "fallback-advisor"),
            own(".claude/agents/implementer.md", "implementer"),
        ];
        let mut h = Harness::new(Level::Lean);
        let notes = apply_conflicts(&mut h, &existing, false);
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert_eq!(h.cfg(Role::Verifier).model, Model::None);
        assert_eq!(h.cfg(Role::Implementer).model, Model::None);
        // For an existing configuration only the roles outside the level go.
        let mut h = Harness::new(Level::Lean);
        let notes = apply_conflicts(&mut h, &existing, true);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert_eq!(h.cfg(Role::Verifier).model, Model::Id("opus".into()));
    }

    fn facts_with(scripts: &[(&str, usize)], outcome: &[&str]) -> Facts {
        Facts {
            scripts: scripts.iter().map(|s| (s.0.to_string(), s.1)).collect(),
            outcome_aliases: outcome.iter().map(|s| s.to_string()).collect(),
            ..Facts::default()
        }
    }

    #[test]
    fn detection_proposes_a_language_tag() {
        let tag = |f: &Facts| detected_language(f);
        assert_eq!(tag(&Facts::default()), ("en".into(), None));
        assert_eq!(tag(&facts_with(&[("Latin", 9)], &[])), ("en".into(), None));
        assert_eq!(
            tag(&facts_with(&[("Latin", 9)], &["Entscheidung"])),
            ("de".into(), None)
        );
        assert_eq!(tag(&facts_with(&[("Greek", 4)], &[])), ("el".into(), None));
        // An alias decides between the languages of one script.
        assert_eq!(
            tag(&facts_with(&[("Cyrillic", 4)], &["Рішення"])),
            ("uk".into(), None)
        );
        // A script that several languages use gives a guess, and a note.
        let (t, note) = tag(&facts_with(&[("Cyrillic", 4)], &[]));
        assert_eq!(t, "ru");
        assert!(note.is_some_and(|n| n.contains("`Cyrillic`") && n.contains("guess")));
        // No tag for the script: `en`, and a note.
        let (t, note) = tag(&facts_with(&[("other", 4)], &[]));
        assert_eq!(t, "en");
        assert!(note.is_some_and(|n| n.contains("`other`")));
        // Aliases of 2 languages: `en`, and a note.
        let (t, note) = tag(&facts_with(&[("Latin", 4)], &["Entscheidung", "Décision"]));
        assert_eq!(t, "en");
        assert!(note.is_some_and(|n| n.contains("de, fr")));
    }

    #[test]
    fn the_answer_of_question_7_is_a_language_tag() {
        for ok in ["en", "de", "en-GB", "zh-Hans", "yue"] {
            assert!(check_language(ok).is_ok(), "{ok}");
        }
        for bad in ["", "German", "e", "de_DE", "x-private"] {
            assert!(check_language(bad).is_err(), "{bad}");
        }
    }

    // ---- The copies in `.agents/skills/` (change `agents-skills`) ----

    const COPIES: [&str; 3] = [
        ".agents/skills/spec-dna/SKILL.md",
        ".agents/skills/spec-dna-review/SKILL.md",
        ".agents/skills/spec-dna-post-mortem/SKILL.md",
    ];

    fn config_with(harness: &str) -> Config {
        Config::parse(&format!(
            "spec-dna = \"{VERSION}\"\n[[roots]]\npath = \"docs\"\n{harness}"
        ))
        .unwrap()
    }

    #[test]
    fn the_12_copies_are_files_of_the_tool_only_with_the_key_true() {
        let with = |key: &str| config_with(&format!("[harness]\nlevel = \"lean\"\n{key}"));
        for p in COPIES {
            assert!(is_tool_file(&with("agents-skills = true\n"), p), "{p}");
            assert!(!is_tool_file(&with("agents-skills = false\n"), p), "{p}");
            assert!(!is_tool_file(&with(""), p), "{p}");
            assert!(!is_tool_file(&config_with(""), p), "{p}");
        }
        // The key opens no other path of the folder.
        let on = with("agents-skills = true\n");
        assert!(!is_tool_file(&on, ".agents/skills/mine/SKILL.md"));
        assert!(!is_tool_file(&on, ".agents/notes.md"));
    }

    fn reader(files: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let files: Vec<(String, String)> = files
            .iter()
            .map(|(p, t)| (p.to_string(), t.to_string()))
            .collect();
        move |p| files.iter().find(|f| f.0 == p).map(|f| f.1.clone())
    }

    #[test]
    fn the_adapter_copy_follows_the_key_and_not_the_value_skill() {
        let types = DocType::ALL.to_vec();
        let skill = adapters::skill_file_for(&types, Profile::Standard, None);
        let none: [Adapter; 0] = [];
        let copy = |src: &ReadText, chosen: &[Adapter], on: bool| {
            adapter_changes(src, chosen, &types, Profile::Standard, on, None)
                .unwrap()
                .into_iter()
                .filter(|c| c.path == adapters::SKILL_COPY)
                .collect::<Vec<_>>()
        };
        // With the key, the copy has the bytes of the adapter skill, with no `skill`.
        let c = copy(&reader(&[]), &none, true);
        assert_eq!(c.len(), 1);
        assert_eq!(
            (c[0].text.as_str(), c[0].created, c[0].remove),
            (skill.as_str(), true, false)
        );
        assert!(copy(&reader(&[]), &none, false).is_empty());
        // The copy that is current gives no change, an old one is written again.
        assert!(copy(&reader(&[(adapters::SKILL_COPY, &skill)]), &none, true).is_empty());
        let old = skill.replacen(&format!("v{VERSION} "), "v0.0.1 ", 1);
        assert_eq!(
            copy(&reader(&[(adapters::SKILL_COPY, &old)]), &none, true).len(),
            1
        );
        // A copy with a hand edit stays.
        let edited = skill.replacen("# spec-dna\n", "# spec-dna!\n", 1);
        assert!(copy(&reader(&[(adapters::SKILL_COPY, &edited)]), &none, true).is_empty());
        // A file with no block gives an error with the key, and none without it.
        let own = reader(&[(adapters::SKILL_COPY, "My own skill.\n")]);
        let Err(e) = adapter_changes(&own, &none, &types, Profile::Standard, true, None) else {
            panic!("a file with no block must give an error");
        };
        assert!(
            matches!(&e, Fatal::Usage(m) if m.starts_with(&format!("{} exists, and spec-dna did not generate it;", adapters::SKILL_COPY))),
            "{e:?}"
        );
        assert!(copy(&own, &none, false).is_empty());
    }

    #[test]
    fn init_with_a_configuration_writes_the_adapter_copy_with_the_key_only() {
        let want = |text: &str| {
            let cfg = config_with(text);
            let types = adapters::project_types(&cfg.layers, &cfg.types);
            let (_, changes) = adapters_of(&reader(&[]), &cfg).unwrap();
            changes.iter().any(|c| {
                c.path == adapters::SKILL_COPY
                    && c.text == adapters::skill_file_for(&types, cfg.profile, None)
            })
        };
        assert!(want("[harness]\nlevel = \"lean\"\nagents-skills = true\n"));
        assert!(!want(
            "[harness]\nlevel = \"lean\"\nagents-skills = false\n"
        ));
        assert!(!want("[harness]\nlevel = \"lean\"\n"));
        assert!(!want(""));
    }

    fn facts_with_agent_files(files: &[&str]) -> Facts {
        Facts {
            agent_files: files.iter().map(|f| f.to_string()).collect(),
            ..Facts::default()
        }
    }

    fn names_of(v: &[Adapter]) -> Vec<String> {
        adapter_names(v)
    }

    #[test]
    fn the_default_of_question_10_follows_the_profile() {
        let facts = facts_with_agent_files(&["CLAUDE.md"]);
        for profile in [Profile::Standard, Profile::Strict] {
            let mut plan = defaults(&facts, None);
            plan.set_profile(profile);
            assert_eq!(
                names_of(&plan.adapters),
                ["agents-md", "claude-md", "skill"],
                "{profile:?}"
            );
        }
        // `lite` keeps the default of the base: no `AGENTS.md` next to a `CLAUDE.md`.
        let mut plan = defaults(&facts, None);
        plan.set_profile(Profile::Lite);
        assert_eq!(names_of(&plan.adapters), ["claude-md", "skill"]);
        plan.set_profile(Profile::Standard);
        assert_eq!(
            names_of(&plan.adapters),
            ["agents-md", "claude-md", "skill"]
        );
        // `lite` with an `AGENTS.md`, or with no agent file, has `agents-md`.
        for files in [&["AGENTS.md", "CLAUDE.md"][..], &[]] {
            let mut plan = defaults(&facts_with_agent_files(files), None);
            plan.set_profile(Profile::Lite);
            assert_eq!(
                names_of(&plan.adapters),
                ["agents-md", "claude-md", "skill"],
                "{files:?}"
            );
        }
    }

    #[test]
    fn the_value_agents_skills_is_in_no_default_and_in_no_profile_of_lite() {
        for profile in [Profile::Lite, Profile::Standard, Profile::Strict] {
            let mut plan = defaults(&facts_with_agent_files(&[]), None);
            plan.set_profile(profile);
            assert!(
                !plan.adapters.contains(&Adapter::AgentsSkills),
                "{profile:?}"
            );
        }
    }

    #[test]
    fn the_error_and_the_values_of_question_10_follow_the_profile() {
        let w = |s: &str| vec![s.to_string()];
        assert_eq!(
            parse_adapters(&w("agents-skills"), Profile::Lite).unwrap_err(),
            "adapter `agents-skills`: use agents-md, claude-md, skill or none"
        );
        for profile in [Profile::Standard, Profile::Strict] {
            assert_eq!(
                parse_adapters(&w("agents-skills"), profile).unwrap(),
                [Adapter::AgentsSkills]
            );
            assert_eq!(
                parse_adapters(&w("agents-skill"), profile).unwrap_err(),
                "adapter `agents-skill`: use agents-md, claude-md, skill, agents-skills or none"
            );
        }
        assert_eq!(
            parse_adapters(&w("skil"), Profile::Lite).unwrap_err(),
            "adapter `skil`: use agents-md, claude-md, skill or none"
        );
        assert!(
            parse_adapters(&w("none"), Profile::Lite)
                .unwrap()
                .is_empty()
        );
    }

    /// The text of the prompts when the person gives the profile and then accepts
    /// each default.
    fn prompts_for(profile: &str) -> String {
        let mut plan = plan_of_empty_repo();
        let facts = Facts::default();
        let mut input = std::io::Cursor::new(format!("{profile}\n").into_bytes());
        let mut out = Vec::new();
        {
            let mut io = Ask {
                input: &mut input,
                out: &mut out,
            };
            ask(&mut plan, &facts, &mut io).unwrap();
        }
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn the_prompt_of_question_10_has_the_value_in_standard_and_strict_only() {
        for profile in ["standard", "strict"] {
            let out = prompts_for(profile);
            assert!(
                out.contains("Agent adapters (agents-md, claude-md, skill, agents-skills, none) [agents-md, claude-md, skill]: "),
                "{profile}\n{out}"
            );
        }
        let out = prompts_for("lite");
        assert!(
            out.contains("Agent adapters (agents-md, claude-md, skill, none) ["),
            "{out}"
        );
        assert!(!out.contains("agents-skills"), "{out}");
    }

    #[test]
    fn the_answer_to_question_10_sets_the_key_in_standard_and_strict_only() {
        let mut plan = plan_of_empty_repo();
        plan.profile = Profile::Standard;
        // No value and no key: no key.
        settle_agents_skills(&mut plan);
        assert_eq!(plan.harness.agents_skills, None);
        // The value gives `true`.
        plan.adapters.push(Adapter::AgentsSkills);
        settle_agents_skills(&mut plan);
        assert_eq!(plan.harness.agents_skills, Some(true));
        // No value with a key gives `false`, and the key stays.
        plan.adapters.retain(|a| *a != Adapter::AgentsSkills);
        settle_agents_skills(&mut plan);
        assert_eq!(plan.harness.agents_skills, Some(false));
        settle_agents_skills(&mut plan);
        assert_eq!(plan.harness.agents_skills, Some(false));
        // `lite` has no value, so a key that a person set there stays.
        for key in [Some(true), Some(false), None] {
            let mut plan = plan_of_empty_repo();
            plan.profile = Profile::Lite;
            plan.harness.agents_skills = key;
            settle_agents_skills(&mut plan);
            assert_eq!(plan.harness.agents_skills, key);
        }
    }

    #[test]
    fn the_level_none_with_the_value_gets_the_skills_that_are_on_by_default() {
        let mut plan = plan_of_empty_repo();
        plan.profile = Profile::Standard;
        plan.harness.level = Level::None;
        plan.adapters.push(Adapter::AgentsSkills);
        settle_agents_skills(&mut plan);
        let want = profile_skills(Profile::Standard, Level::Lean, &|s| s.default_on());
        assert!(!want.is_empty());
        assert_eq!(plan.harness.skills, want);
        // With the policy `none`, the list is empty, as it is at the other levels.
        plan.harness.skills.clear();
        plan.change_policy = ChangePolicy::None;
        settle_agents_skills(&mut plan);
        assert!(plan.harness.skills.is_empty());
    }

    #[test]
    fn reconfigure_offers_the_value_only_for_a_file_with_the_key_true_in_standard() {
        let with = |key: Option<bool>, profile: Profile| {
            let mut plan = plan_of_empty_repo();
            plan.kind = "reconfigure";
            let mut h = Harness::new(Level::Lean);
            h.agents_skills = key;
            plan.harness_old = Some(h);
            plan.reconfigure_adapters(profile);
            plan.adapters.contains(&Adapter::AgentsSkills)
        };
        assert!(with(Some(true), Profile::Standard));
        assert!(with(Some(true), Profile::Strict));
        assert!(!with(Some(true), Profile::Lite));
        assert!(!with(Some(false), Profile::Standard));
        assert!(!with(None, Profile::Standard));
    }
}
