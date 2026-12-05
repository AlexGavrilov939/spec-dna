//! `spec-dna transcript` reads agent transcripts. For each session and each
//! episode, it reports token usage, tool calls, and the documents that the
//! agent read, as spec-dna ids and sections. With `--cost`, it reports the
//! list price in USD by change, model and role.
//!
//! A transcript can contain secrets. Thus this module prints counts, USD
//! values, names of tools, models and roles, spec-dna ids and names of changes
//! only. It never prints prompt, command, path or file text. It reads that
//! text in memory to find document reads and the changes that an episode
//! names, and then discards it. A session id, agent id, origin, model name,
//! tool name or role that does not match the strict pattern of its field prints
//! as `<redacted>` (`safe`). The name of a change prints only if the
//! repository has that change (`Ties`).
//!
//! An adapter converts one transcript format into `Record`s. The analysis does
//! not depend on the format. `ClaudeCode` reads Claude Code JSONL files.
//!
//! The branch and the edited paths of an episode only decide which change it
//! belongs to (`tie_episodes`). No report prints them.

use crate::json::{self, Obj, Value};
use crate::model::{Corpus, Res};
use crate::prices::{Prices, Rates, Source};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The text that replaces a value that does not match its pattern.
pub const REDACTED: &str = "<redacted>";

/// A transcript field that the report prints.
#[derive(Clone, Copy, Debug)]
enum Field {
    /// A UUID in lowercase hexadecimal.
    Session,
    /// `main`, `sidechain` or 1 to 32 lowercase hexadecimal digits.
    Agent,
    /// 1 to 32 lowercase ASCII letters and hyphens.
    Origin,
    /// 1 to 64 lowercase ASCII letters, digits and `.`, `-`, `_`, `:`, `@`,
    /// with a letter first.
    Model,
    /// The tool name pattern of the Anthropic API, with a letter first: 1 to
    /// 64 ASCII letters, digits, `_` and `-`.
    Tool,
}

/// Returns the value if it matches the pattern of its field, or `REDACTED`.
/// Thus a malformed or hostile transcript cannot put free text into the
/// output.
fn safe(field: Field, v: &str) -> String {
    if fits(field, v) {
        v.to_string()
    } else {
        REDACTED.to_string()
    }
}

/// The change of a session that no rule ties. It is the value of `change` in
/// the cost report, so it is no name of a change.
pub const UNASSIGNED: &str = "unassigned";

/// True if `v` can be the name of a change: a name that the commands of a
/// change take (`finish::valid_slug`), with no space and no control character,
/// so that it cannot break a line of the report. `unassigned` is the value of
/// a session with no change, so it is no name.
pub fn is_change_name(v: &str) -> bool {
    v != UNASSIGNED
        && crate::finish::valid_slug(v)
        && !v.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// True if the value has the pattern of a model name.
pub fn is_model_id(v: &str) -> bool {
    fits(Field::Model, v)
}

fn fits(field: Field, v: &str) -> bool {
    let b = v.as_bytes();
    let len = |max: usize| (1..=max).contains(&b.len());
    let hex = |c: &u8| c.is_ascii_digit() || (b'a'..=b'f').contains(c);
    match field {
        Field::Session => {
            b.len() == 36
                && b.iter().enumerate().all(|(i, c)| match i {
                    8 | 13 | 18 | 23 => *c == b'-',
                    _ => hex(c),
                })
        }
        Field::Agent => v == "main" || v == "sidechain" || (len(32) && b.iter().all(hex)),
        Field::Origin => len(32) && b.iter().all(|c| c.is_ascii_lowercase() || *c == b'-'),
        Field::Model => {
            len(64)
                && b[0].is_ascii_lowercase()
                && b.iter().all(|c| {
                    c.is_ascii_lowercase()
                        || c.is_ascii_digit()
                        || matches!(c, b'.' | b'-' | b'_' | b':' | b'@')
                })
        }
        Field::Tool => {
            len(64)
                && b[0].is_ascii_alphabetic()
                && b.iter()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        }
    }
}

/// What a tool call reads or writes.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    None,
    /// A file read. `offset` and `limit` are lines.
    Read {
        path: String,
        offset: Option<u64>,
        limit: Option<u64>,
    },
    Write {
        path: String,
    },
    Search,
    Shell {
        command: String,
    },
}

/// The line range of a file read: first line (1-based), number of lines, and
/// number of lines in the file, if the transcript records them.
pub type Lines = (u64, u64, Option<u64>);

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A message that starts an episode, with its origin (such as `human`).
    /// `id` identifies the message, so that a copy in another file counts once.
    Prompt { origin: String, id: String },
    /// One model request. Records with the same `request` are one request.
    Usage {
        request: String,
        model: String,
        tokens: Tokens,
        billing: Billing,
        /// The type of the subagent, if the record of a subagent names it.
        role: Option<String>,
    },
    /// A call of the advisor in a request. It is not a tool call of the read
    /// report. Calls with the same `id` are one call.
    AdvisorCall { request: String, id: String },
    Call {
        id: String,
        name: String,
        target: Target,
    },
    Result {
        id: String,
        text: String,
        /// Characters of the result. A tool can store a long result outside
        /// the transcript, so this can be more than `text` has.
        chars: u64,
        error: bool,
        lines: Option<Lines>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub session: String,
    /// `main`, or the id of a subagent.
    pub agent: String,
    /// Milliseconds since 1970-01-01T00:00:00Z.
    pub time: Option<i64>,
    pub cwd: Option<String>,
    /// The branch of the repository that the agent was on. It only ties an
    /// episode to a change: no report prints it.
    pub branch: Option<String>,
    pub event: Event,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tokens {
    pub input: u64,
    pub cache_creation: u64,
    pub cache_read: u64,
    pub output: u64,
}

/// The sum of the values. A sum that does not fit is `u64::MAX`, which the
/// cost report takes as a sum that lacks a part.
fn total_of(values: impl Iterator<Item = u64>) -> u64 {
    values.fold(0, u64::saturating_add)
}

impl Tokens {
    /// A sum that does not fit stays at `u64::MAX`.
    fn add(&mut self, o: &Tokens) {
        self.input = self.input.saturating_add(o.input);
        self.cache_creation = self.cache_creation.saturating_add(o.cache_creation);
        self.cache_read = self.cache_read.saturating_add(o.cache_read);
        self.output = self.output.saturating_add(o.output);
    }

    fn sub(&mut self, o: &Tokens) {
        self.input = self.input.saturating_sub(o.input);
        self.cache_creation = self.cache_creation.saturating_sub(o.cache_creation);
        self.cache_read = self.cache_read.saturating_sub(o.cache_read);
        self.output = self.output.saturating_sub(o.output);
    }

    fn json(&self) -> String {
        Obj::new()
            .num("input", self.input)
            .num("cache_creation", self.cache_creation)
            .num("cache_read", self.cache_read)
            .num("output", self.output)
            .end()
    }

    fn text(&self) -> String {
        format!(
            "input {}, cache creation {}, cache read {}, output {}",
            self.input, self.cache_creation, self.cache_read, self.output
        )
    }
}

/// The 5-minute part and the 1-hour part of the cache writes.
pub type Split = (u64, u64);

/// What `--cost` reads of the usage of a request, besides its 4 token counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Billing {
    /// `None`: the usage does not split the cache writes.
    pub split: Option<Split>,
    /// The input, cache read and cache write tokens of the context before the
    /// first call of the advisor. It gives the lower limit of a call with no
    /// entry in `advice`.
    pub context: u64,
    /// The usage of the advisor, for each call that the transcript records
    /// with its tokens. The 4 counts of the request do not include them.
    pub advice: Vec<Advice>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Advice {
    pub model: String,
    pub tokens: Tokens,
    pub split: Option<Split>,
}

/// Converts the records of one transcript format.
pub trait Adapter {
    fn name(&self) -> &'static str;
    /// Returns true if a parsed line has this format.
    fn detect(&self, line: &Value) -> bool;
    /// Appends the records of one parsed line.
    fn records(&self, line: &Value, out: &mut Vec<Record>);
}

pub const ADAPTERS: &[&dyn Adapter] = &[&ClaudeCode];

/// Claude Code writes one JSON object per line. Subagents write their own
/// files with `isSidechain: true`. A streamed response repeats its usage on
/// several lines with the same message id.
pub struct ClaudeCode;

impl Adapter for ClaudeCode {
    fn name(&self) -> &'static str {
        "claude-code"
    }

    fn detect(&self, line: &Value) -> bool {
        line.get("sessionId").as_str().is_some() && line.get("type").as_str().is_some()
    }

    fn records(&self, o: &Value, out: &mut Vec<Record>) {
        let kind = o.get("type").as_str().unwrap_or("");
        if kind != "user" && kind != "assistant" {
            return;
        }
        let Some(session) = o.get("sessionId").as_str() else {
            return;
        };
        let agent = if o.get("isSidechain").is_true() {
            o.get("agentId").as_str().unwrap_or("sidechain").to_string()
        } else {
            "main".to_string()
        };
        let base = Record {
            session: session.to_string(),
            agent,
            time: o.get("timestamp").as_str().and_then(parse_time),
            cwd: o.get("cwd").as_str().map(str::to_string),
            branch: o.get("gitBranch").as_str().map(str::to_string),
            event: Event::Prompt {
                origin: String::new(),
                id: String::new(),
            },
        };
        let msg = o.get("message");
        let push = |out: &mut Vec<Record>, event: Event| {
            let mut r = base.clone();
            r.event = event;
            out.push(r);
        };
        if kind == "assistant" {
            let request = msg
                .get("id")
                .as_str()
                .or_else(|| o.get("requestId").as_str())
                .unwrap_or("");
            let u = msg.get("usage");
            let model = msg.get("model").as_str().unwrap_or("");
            // Claude Code writes `<synthetic>` messages itself: they are not
            // model requests.
            if !request.is_empty() && u != &Value::Null && model != "<synthetic>" {
                let role = o
                    .get("isSidechain")
                    .is_true()
                    .then(|| o.get("attributionAgent").as_str())
                    .flatten();
                push(
                    out,
                    Event::Usage {
                        request: request.to_string(),
                        model: model.to_string(),
                        tokens: claude_tokens(u),
                        billing: claude_billing(u),
                        role: role.map(str::to_string),
                    },
                );
            }
            for b in msg.get("content").as_arr() {
                let id = b.get("id").as_str().unwrap_or("").to_string();
                match b.get("type").as_str() {
                    Some("tool_use") => {
                        let name = b.get("name").as_str().unwrap_or("").to_string();
                        let target = claude_target(&name, b.get("input"));
                        push(out, Event::Call { id, name, target });
                    }
                    Some("server_tool_use") if b.get("name").as_str() == Some("advisor") => {
                        let request = request.to_string();
                        push(out, Event::AdvisorCall { request, id });
                    }
                    _ => {}
                }
            }
            return;
        }
        let content = msg.get("content");
        let blocks = content.as_arr();
        let results: Vec<&Value> = blocks
            .iter()
            .filter(|b| b.get("type").as_str() == Some("tool_result"))
            .collect();
        if results.is_empty() {
            // A compaction summary continues the episode. It is not a prompt.
            if o.get("isMeta").is_true() || o.get("isCompactSummary").is_true() {
                return;
            }
            let origin = match o.get("origin").get("kind").as_str() {
                Some(k) => k.to_string(),
                None => "human".to_string(),
            };
            let id = o.get("uuid").as_str().unwrap_or("").to_string();
            push(out, Event::Prompt { origin, id });
            return;
        }
        let meta = o.get("toolUseResult");
        for b in &results {
            let text = match b.get("content") {
                Value::Str(s) => s.clone(),
                Value::Arr(parts) => parts
                    .iter()
                    .filter_map(|p| p.get("text").as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
                _ => String::new(),
            };
            let mut chars = text.chars().count() as u64;
            let mut lines = None;
            if results.len() == 1 {
                let stored = meta.get("persistedOutputSize").as_u64();
                if stored > chars {
                    chars = stored;
                }
                let f = meta.get("file");
                if f.get("numLines") != &Value::Null {
                    let total = f.get("totalLines");
                    lines = Some((
                        f.get("startLine").as_u64().max(1),
                        f.get("numLines").as_u64(),
                        (total != &Value::Null).then(|| total.as_u64()),
                    ));
                }
            }
            push(
                out,
                Event::Result {
                    id: b.get("tool_use_id").as_str().unwrap_or("").to_string(),
                    text,
                    chars,
                    error: b.get("is_error").is_true(),
                    lines,
                },
            );
        }
    }
}

/// The 4 token counts of a usage object, or of one of its iterations.
fn claude_tokens(u: &Value) -> Tokens {
    Tokens {
        input: u.get("input_tokens").as_u64(),
        cache_creation: u.get("cache_creation_input_tokens").as_u64(),
        cache_read: u.get("cache_read_input_tokens").as_u64(),
        output: u.get("output_tokens").as_u64(),
    }
}

fn claude_split(u: &Value) -> Option<Split> {
    let parts = u.get("cache_creation");
    let part = |key: &str| {
        let v = parts.get(key);
        matches!(v, Value::Num(_)).then(|| v.as_u64())
    };
    Some((
        part("ephemeral_5m_input_tokens")?,
        part("ephemeral_1h_input_tokens")?,
    ))
}

/// `usage.iterations` lists the steps of a request: `message` for the model of
/// the request, and `advisor_message` for a call of the advisor. The 4 counts
/// of the usage are the sums of the `message` entries.
fn claude_billing(u: &Value) -> Billing {
    let iterations = u.get("iterations").as_arr();
    let of_type = |t: &'static str| {
        iterations
            .iter()
            .filter(move |i| i.get("type").as_str() == Some(t))
    };
    let first = claude_tokens(of_type("message").next().unwrap_or(u));
    Billing {
        split: claude_split(u),
        context: first
            .input
            .saturating_add(first.cache_read)
            .saturating_add(first.cache_creation),
        advice: of_type("advisor_message")
            .map(|i| Advice {
                model: i.get("model").as_str().unwrap_or("").to_string(),
                tokens: claude_tokens(i),
                split: claude_split(i),
            })
            .collect(),
    }
}

fn claude_target(name: &str, input: &Value) -> Target {
    let s = |k: &str| input.get(k).as_str().map(str::to_string);
    let n = |k: &str| match input.get(k) {
        Value::Num(v) if *v >= 0.0 => Some(*v as u64),
        _ => None,
    };
    match name {
        "Read" => match s("file_path") {
            Some(path) => Target::Read {
                path,
                offset: n("offset"),
                limit: n("limit"),
            },
            None => Target::None,
        },
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => {
            match s("file_path").or_else(|| s("notebook_path")) {
                Some(path) => Target::Write { path },
                None => Target::None,
            }
        }
        "Grep" | "Glob" => Target::Search,
        "Bash" => match s("command") {
            Some(command) => Target::Shell { command },
            None => Target::None,
        },
        _ => Target::None,
    }
}

/// Parses an RFC 3339 UTC time such as `2026-11-07T21:10:38.029Z`.
pub fn parse_time(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi, sec) = (num(11..13)?, num(14..16)?, num(17..19)?);
    let mut ms = 0;
    let mut rest = &s[19..];
    if let Some(frac) = rest.strip_prefix('.') {
        let digits: String = frac.chars().take_while(char::is_ascii_digit).collect();
        rest = &frac[digits.len()..];
        ms = format!("{digits:0<3}")[..3].parse().ok()?;
    }
    if rest != "Z" {
        return None;
    }
    // Days from 1970-01-01 to the date (Howard Hinnant, "days_from_civil").
    let y = if mo <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 24 + h) * 60 + mi) * 60_000 + sec * 1000 + ms)
}

/// How a document reached the context.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Via {
    /// A file read tool.
    Read,
    /// A shell command that names the file. Its size is an estimate.
    Shell,
    /// `spec-dna context` or `spec-dna show` output.
    SpecDna,
}

impl Via {
    fn name(self) -> &'static str {
        match self {
            Via::Read => "read",
            Via::Shell => "shell",
            Via::SpecDna => "spec-dna",
        }
    }
}

#[derive(Default)]
struct DocStat {
    reads: u32,
    chars: u64,
    full: bool,
    sections: BTreeSet<String>,
    via: BTreeSet<Via>,
    first_ms: Option<i64>,
}

/// The most branches that an episode keeps. A session changes its branch a few
/// times at most.
const MAX_BRANCHES: usize = 16;

/// A request, with its kept usage.
struct Request {
    /// Index into `Session::episodes` of its first record.
    episode: usize,
    model: String,
    tokens: Tokens,
    billing: Billing,
    /// The role of its first record.
    role: Option<String>,
    /// The distinct calls of the advisor in its content.
    calls: u64,
}

#[derive(Default)]
struct Episode {
    /// The agent as the transcript names it. The report never prints it:
    /// `agent` is its printed form.
    raw_agent: String,
    agent: String,
    origin: String,
    /// The slugs that a call names or edits, in the order of the calls. Only
    /// `--cost` reads them, and it prints one only if it names a change.
    mentions: Vec<String>,
    /// The branches that its records name, in the order of the records. Only
    /// `--cost` reads them, and it prints none.
    branches: Vec<String>,
    /// The files that its edit tools name, from the repository root (see
    /// `touched_path`). Only `--cost` reads them, and it prints none.
    touched: BTreeSet<String>,
    start: Option<i64>,
    end: Option<i64>,
    requests: u32,
    tokens: Tokens,
    models: BTreeSet<String>,
    tools: BTreeMap<String, u32>,
    errors: u32,
    searches: u32,
    /// Shell runs of spec-dna, by subcommand.
    spec_dna: BTreeMap<&'static str, u32>,
    other_reads: u32,
    docs: BTreeMap<String, DocStat>,
    writes: BTreeMap<String, u32>,
}

impl Episode {
    fn touch(&mut self, t: Option<i64>) {
        if let Some(t) = t {
            self.start = Some(self.start.map_or(t, |s| s.min(t)));
            self.end = Some(self.end.map_or(t, |e| e.max(t)));
        }
    }

    fn doc_reads(&self) -> u32 {
        self.docs.values().map(|d| d.reads).sum()
    }

    fn spec_chars(&self) -> u64 {
        self.docs.values().map(|d| d.chars).sum()
    }
}

struct AgentState {
    /// Index into `Session::episodes` of the open episode.
    current: Option<usize>,
    calls: HashMap<String, (String, Target)>,
}

#[derive(Default)]
struct Session {
    adapter: &'static str,
    episodes: Vec<Episode>,
    agents: BTreeMap<String, AgentState>,
    requests: HashMap<String, Request>,
    /// For each subagent, the first role that a record of it names.
    agent_roles: HashMap<String, String>,
    /// Ids of prompts, tool calls, tool results and advisor calls already
    /// counted. A forked subagent file can repeat records of its parent.
    seen: HashSet<(u8, String)>,
}

/// Collects records and attributes reads to documents.
pub struct Analysis<'a> {
    corpus: Option<&'a Corpus>,
    root: Option<String>,
    /// The folders of the `intent` layer, from the repository root.
    intent_dirs: Vec<String>,
    sessions: BTreeMap<String, Session>,
}

impl<'a> Analysis<'a> {
    /// `corpus` and `root` (the repository root) map file paths to documents.
    /// Without them, the analysis counts tokens and tools only.
    pub fn new(corpus: Option<&'a Corpus>, root: Option<&std::path::Path>) -> Self {
        Analysis {
            corpus,
            root: root.map(|r| r.to_string_lossy().trim_end_matches('/').to_string()),
            intent_dirs: Vec::new(),
            sessions: BTreeMap::new(),
        }
    }

    /// With these folders, an edit below `<folder>/<slug>/` names the slug.
    pub fn set_intent_dirs(&mut self, dirs: Vec<String>) {
        self.intent_dirs = dirs;
    }

    /// Each slug that a call names or edits. A slug is not a change until the
    /// repository has a change of that name ([`Ties::known`]).
    pub fn slug_candidates(&self) -> BTreeSet<String> {
        self.sessions
            .values()
            .flat_map(|s| &s.episodes)
            .flat_map(|e| {
                let segments = e.branches.iter().flat_map(|b| b.split('/'));
                e.mentions
                    .iter()
                    .map(String::as_str)
                    .chain(segments.filter(|s| is_change_name(s)))
            })
            .map(str::to_string)
            .collect()
    }

    pub fn feed(&mut self, adapter: &'static str, r: Record) {
        let s = self.sessions.entry(r.session.clone()).or_default();
        s.adapter = adapter;
        let key = match &r.event {
            Event::Prompt { id, .. } => Some((0, id)),
            Event::Call { id, .. } => Some((1, id)),
            Event::Result { id, .. } => Some((2, id)),
            Event::AdvisorCall { id, .. } => Some((3, id)),
            Event::Usage { .. } => None,
        };
        if let Some((kind, id)) = key
            && !id.is_empty()
            && !s.seen.insert((kind, id.clone()))
        {
            return;
        }
        // The usage of its request comes first, on the same line.
        if let Event::AdvisorCall { request, .. } = &r.event {
            if let Some(q) = s.requests.get_mut(request) {
                q.calls += 1;
            }
            return;
        }
        if let Event::Usage {
            role: Some(role), ..
        } = &r.event
        {
            s.agent_roles
                .entry(r.agent.clone())
                .or_insert_with(|| role.clone());
        }
        // A request id that the analysis knows is the same request (streamed
        // lines and forked copies). Its later usage replaces the kept one as
        // one unit, unless it has fewer output tokens: the file of a forked
        // subagent can hold an early copy. Its episode and its role stay those
        // of the first record.
        if let Event::Usage {
            request,
            model,
            tokens,
            billing,
            ..
        } = &r.event
            && let Some(q) = s.requests.get_mut(request)
        {
            if tokens.output >= q.tokens.output {
                s.episodes[q.episode].tokens.sub(&q.tokens);
                s.episodes[q.episode].tokens.add(tokens);
                q.tokens = *tokens;
                q.billing = billing.clone();
                if !model.is_empty() {
                    q.model = model.clone();
                }
            }
            return;
        }
        let agent = s
            .agents
            .entry(r.agent.clone())
            .or_insert_with(|| AgentState {
                current: None,
                calls: HashMap::new(),
            });
        let start_new = matches!(r.event, Event::Prompt { .. }) || agent.current.is_none();
        if start_new {
            s.episodes.push(Episode {
                raw_agent: r.agent.clone(),
                agent: safe(Field::Agent, &r.agent),
                origin: match &r.event {
                    Event::Prompt { origin, .. } => safe(Field::Origin, origin),
                    _ => "unknown".into(),
                },
                ..Episode::default()
            });
            agent.current = Some(s.episodes.len() - 1);
        }
        let ei = agent.current.unwrap_or(0);
        s.episodes[ei].touch(r.time);
        if let Some(branch) = &r.branch {
            let e = &mut s.episodes[ei];
            if e.branches.len() < MAX_BRANCHES && !e.branches.contains(branch) {
                e.branches.push(branch.clone());
            }
        }
        match r.event {
            Event::Prompt { .. } => {}
            Event::Usage {
                request,
                model,
                tokens,
                billing,
                role,
            } => {
                let e = &mut s.episodes[ei];
                e.requests += 1;
                e.tokens.add(&tokens);
                if !model.is_empty() {
                    e.models.insert(safe(Field::Model, &model));
                }
                s.requests.insert(
                    request,
                    Request {
                        episode: ei,
                        model,
                        tokens,
                        billing,
                        role,
                        calls: 0,
                    },
                );
            }
            // `feed` counts it above, before it opens an episode.
            Event::AdvisorCall { .. } => {}
            Event::Call { id, name, target } => {
                let e = &mut s.episodes[ei];
                *e.tools.entry(safe(Field::Tool, &name)).or_default() += 1;
                match &target {
                    Target::Search => e.searches += 1,
                    Target::Shell { command } => {
                        e.mentions.extend(command_slugs(command));
                        e.searches += shell_searches(command);
                        for sub in spec_dna_runs(command) {
                            *e.spec_dna.entry(sub).or_default() += 1;
                        }
                    }
                    Target::Write { path } => {
                        e.touched.extend(touched_path(
                            self.root.as_deref(),
                            r.cwd.as_deref(),
                            path,
                        ));
                        e.mentions.extend(edit_slug(
                            &self.intent_dirs,
                            self.root.as_deref(),
                            r.cwd.as_deref(),
                            path,
                        ));
                        let c = self.corpus;
                        if let Some(d) = map_path(c, self.root.as_deref(), r.cwd.as_deref(), path)
                            && let Some(c) = c
                        {
                            *e.writes.entry(c.docs[d as usize].id.clone()).or_default() += 1;
                        }
                    }
                    _ => {}
                }
                agent.calls.insert(id, (name, target));
            }
            Event::Result {
                id,
                text,
                chars,
                error,
                lines,
            } => {
                let e = &mut s.episodes[ei];
                if error {
                    e.errors += 1;
                }
                let Some((_, target)) = agent.calls.remove(&id) else {
                    return;
                };
                if error {
                    return;
                }
                attribute(
                    self.corpus,
                    self.root.as_deref(),
                    r.cwd.as_deref(),
                    e,
                    &target,
                    &text,
                    chars,
                    lines,
                    r.time,
                );
            }
        }
    }

    /// Returns the report. `expect` lists the document ids that the task
    /// needs. With them, the report gives the time to the first relevant read
    /// and the share of expected documents that the agent read.
    pub fn report(&self, expect: &[String], as_json: bool) -> String {
        let mut out = String::new();
        let mut sessions_json = Vec::new();
        let (mut n_agents, mut n_episodes, mut n_requests) = (0, 0, 0);
        for (raw_id, s) in &self.sessions {
            let id = &safe(Field::Session, raw_id);
            // An episode without a request or a tool call did nothing, for
            // example a prompt that a local command answered.
            let mut episodes: Vec<&Episode> = s
                .episodes
                .iter()
                .filter(|e| e.requests > 0 || !e.tools.is_empty())
                .collect();
            // The files of a session can come in any order. Sort by start time.
            episodes.sort_by_key(|e| e.start);
            n_agents += s.agents.len();
            n_episodes += episodes.len();
            let mut total = Episode::default();
            for e in &episodes {
                total.requests += e.requests;
                total.tokens.add(&e.tokens);
                total.errors += e.errors;
                total.searches += e.searches;
                for (k, v) in &e.spec_dna {
                    *total.spec_dna.entry(k).or_default() += v;
                }
                total.other_reads += e.other_reads;
                total.models.extend(e.models.iter().cloned());
                total.touch(e.start);
                total.touch(e.end);
                for (k, v) in &e.tools {
                    *total.tools.entry(k.clone()).or_default() += v;
                }
                for (k, v) in &e.writes {
                    *total.writes.entry(k.clone()).or_default() += v;
                }
                for (k, d) in &e.docs {
                    let t = total.docs.entry(k.clone()).or_default();
                    t.reads += d.reads;
                    t.chars += d.chars;
                    t.full |= d.full;
                    t.sections.extend(d.sections.iter().cloned());
                    t.via.extend(d.via.iter().copied());
                    t.first_ms = match (t.first_ms, d.first_ms) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    };
                }
            }
            n_requests += total.requests;
            let expected = expect_stats(&total, expect);
            if as_json {
                let list = episodes
                    .iter()
                    .enumerate()
                    .map(|(i, e)| episode_json(e, i + 1, expect));
                let mut o = Obj::new()
                    .str("session", id)
                    .str("adapter", s.adapter)
                    .num("agents", s.agents.len())
                    .num("episodes", episodes.len());
                o = o.raw("total", &episode_json(&total, 0, expect));
                if let Some(x) = &expected {
                    o = o.raw("expected", x);
                }
                sessions_json.push(o.raw("episode_list", &json::array(list)).end());
            } else {
                out.push_str(&format!(
                    "session {id} ({}): {}, {}\n",
                    s.adapter,
                    n(s.agents.len() as u64, "agent"),
                    n(episodes.len() as u64, "episode")
                ));
                out.push_str(&episode_text(&total, "  "));
                if let Some(x) = &expected {
                    out.push_str(&format!("  expected: {x}\n"));
                }
                for (i, e) in episodes.iter().enumerate() {
                    out.push_str(&format!(
                        "  episode {} ({}, {}){}:\n",
                        i + 1,
                        e.agent,
                        e.origin,
                        duration(e)
                    ));
                    out.push_str(&episode_text(e, "    "));
                }
            }
        }
        if as_json {
            return format!(
                "{}\n",
                Obj::new()
                    .str("version", crate::adapters::VERSION)
                    .bool("documents_mapped", self.corpus.is_some())
                    .strs("expect", expect)
                    .raw("sessions", &json::array(sessions_json))
                    .end()
            );
        }
        let head = format!(
            "spec-dna transcript: {}, {}, {}, {}{}\n",
            n(self.sessions.len() as u64, "session"),
            n(n_agents as u64, "agent"),
            n(n_episodes as u64, "episode"),
            n(n_requests, "request"),
            if self.corpus.is_none() {
                "; no spec-dna.toml, so file reads are not mapped to documents"
            } else {
                ""
            }
        );
        format!("{head}{out}")
    }
}

/// What ties an episode to a change of the repository. Each slug of `forced`,
/// `known` and `sessions` names such a change, so the report can print it.
#[derive(Debug, Default)]
pub struct Ties {
    /// `--change <slug>`: the change of each session.
    pub forced: Option<String>,
    /// The changes of the repository. They include each slug of a call that
    /// names one.
    pub known: BTreeSet<String>,
    /// The session of each acceptor entry and of each follow-up entry of a
    /// record, and its change.
    pub sessions: BTreeMap<String, String>,
    /// Each started change that has a plan, with the patterns of its `Files`,
    /// in the order of the folders.
    pub scopes: Vec<(String, Vec<String>)>,
    /// The class of each change that has a folder with a valid class.
    pub classes: BTreeMap<String, &'static str>,
}

/// Returns the change of each episode of a session, by the first of these
/// rules that gives one (design 0.8.1, item 21, step 5, 0.8.2, item 8, and
/// the change `transcript-cost`):
///
/// 1. `--change`
/// 2. the first slug of a change that the episode names or edits
/// 3. the record that has the session as an acceptor or as a follow-up
/// 4. the branch: the last segment of a branch of the episode that is the name
///    of a change
/// 5. the paths: the started change whose `Files` match most of the files that
///    the episode edits. An equal number gives no change.
/// 6. the change of the episode before it in the same agent. For the first
///    episode of a subagent, or when the episode before it has no change: the
///    change of the main agent at its start.
///
/// Episodes that start together have no order in time. Among them, an episode
/// with a change of its own (rules 1, 2, 4 and 5) comes first, and then the
/// order of the names of the changes decides. The order of the files of the
/// input has no effect.
///
/// The order of use is 1, 2, 4, 5, 6 and then 3. The record of an acceptor has
/// the session of the parent, because the shell of a subagent has the session
/// id of its parent. So rule 3 first would tie each episode of the session to
/// one change. Rule 3 applies only to an episode that no other rule ties, and
/// that does not start before the first episode that rule 2 or rule 4 ties.
/// The start times decide, so an episode that starts with that episode is not
/// before it, and the order of the files of the input has no effect. An episode
/// with no start time counts as the last one: if the first such episode has no
/// start time, each episode with a start time is before it. If no episode has
/// such a change, rule 3 applies to each episode.
///
/// An episode that no rule ties has no change.
fn tie_episodes(id: &str, s: &Session, ties: &Ties) -> Vec<Option<String>> {
    if ties.forced.is_some() {
        return vec![ties.forced.clone(); s.episodes.len()];
    }
    let named = |e: &Episode| e.mentions.iter().find(|m| ties.known.contains(*m)).cloned();
    let own = |e: &Episode| {
        named(e)
            .or_else(|| branch_change(e, ties))
            .or_else(|| path_change(e, ties))
    };
    // The files of a session can come in any order, so the order of the
    // episodes is the order of their start times. An episode with no start
    // time is the last: its place in time is not known. Episodes that start
    // together have no order in time, and the order of the files must not
    // decide their figures. So an episode that has a change of its own comes
    // before one that has none, and episodes with a change of their own come
    // in the order of the names of their changes. Then an episode that has no
    // change takes the change of an episode that starts with it.
    let mut order: Vec<usize> = (0..s.episodes.len()).collect();
    order.sort_by_cached_key(|&i| {
        let e = &s.episodes[i];
        let change = own(e);
        (e.start.is_none(), e.start, change.is_none(), change)
    });
    // The start time of the first episode that rule 2 or rule 4 ties. An
    // episode with no start time counts as the last one, so its time is the
    // largest. The time decides, not the order of the files of the input: an
    // episode that starts with the first named episode is not before it.
    let when = |e: &Episode| e.start.unwrap_or(i64::MAX);
    let first = s
        .episodes
        .iter()
        .filter(|e| named(e).is_some() || branch_change(e, ties).is_some())
        .map(when)
        .min();
    let by_record = |i: usize| {
        let before_first = first.is_some_and(|f| when(&s.episodes[i]) < f);
        ties.sessions.get(id).filter(|_| !before_first).cloned()
    };
    let mut out: Vec<Option<String>> = vec![None; s.episodes.len()];
    let (main, subagents): (Vec<usize>, Vec<usize>) = order
        .into_iter()
        .partition(|&i| s.episodes[i].raw_agent == "main");
    let mut before = None;
    for &i in &main {
        let e = &s.episodes[i];
        before = own(e).or(before).or_else(|| by_record(i));
        out[i] = before.clone();
    }
    let mut previous: HashMap<&str, Option<String>> = HashMap::new();
    for i in subagents {
        let e = &s.episodes[i];
        // The change of the episode before it in the same agent. If that
        // episode has none, or there is none, the change of the main agent
        // at its start: a checker that a person resumes after the main agent
        // names a change is in that change.
        let before = previous
            .get(e.raw_agent.as_str())
            .cloned()
            .flatten()
            .or_else(|| {
                e.start.and_then(|start| {
                    let open = main
                        .iter()
                        .rfind(|&&m| s.episodes[m].start.is_some_and(|t| t <= start));
                    open.and_then(|&m| out[m].clone())
                })
            });
        let change = own(e).or(before).or_else(|| by_record(i));
        previous.insert(&e.raw_agent, change.clone());
        out[i] = change;
    }
    out
}

/// The change that a branch of the episode names: the last segment of a branch
/// that is the name of a change of the repository. Thus `feat/sensor-timeout`
/// names `sensor-timeout`, and `sensor-timeout-2` names no change.
fn branch_change(e: &Episode, ties: &Ties) -> Option<String> {
    e.branches.iter().find_map(|b| {
        b.rsplit('/')
            .find(|segment| ties.known.contains(*segment))
            .map(str::to_string)
    })
}

/// The started change whose `Files` match most of the files that the episode
/// edits. A file that the plans of 2 changes match counts for both, and an
/// equal number gives no change, because the paths do not decide.
fn path_change(e: &Episode, ties: &Ties) -> Option<String> {
    let mut best: Option<(&str, usize)> = None;
    let mut tied = false;
    for (slug, patterns) in &ties.scopes {
        let n = e
            .touched
            .iter()
            .filter(|path| crate::change::in_scope(patterns, path))
            .count();
        match best {
            _ if n == 0 => {}
            Some((_, most)) if n == most => tied = true,
            Some((_, most)) if n < most => {}
            _ => {
                best = Some((slug, n));
                tied = false;
            }
        }
    }
    best.filter(|_| !tied).map(|(slug, _)| slug.to_string())
}

/// What `--cost` needs besides the transcripts.
pub struct CostInput<'a> {
    pub prices: &'a Prices,
    pub ties: &'a Ties,
    /// The model of the role `advisor` of `[harness.roles]`, if the role is
    /// on. It prices a call of the advisor with no entry in `Billing::advice`.
    pub advisor: Option<&'a str>,
}

/// The output of `--cost`: `out` for stdout, and a note for stderr.
pub struct CostReport {
    pub out: String,
    pub note: Option<String>,
}

/// The role of the cost of the advisor.
const ADVISOR: &str = "advisor";

/// The tokens that one price applies to.
#[derive(Default)]
struct Count {
    requests: u64,
    tokens: Tokens,
    five: u64,
    hour: u64,
    /// The cache writes in neither part. They take the 5-minute rate, so the
    /// price is an estimate.
    other_writes: u64,
    /// True if at least one request splits its cache writes.
    split: bool,
}

impl Count {
    fn add(&mut self, t: &Tokens, split: Option<Split>) {
        self.requests += 1;
        self.tokens.add(t);
        self.split |= split.is_some();
        let (five, hour) = split.unwrap_or_default();
        self.five = self.five.saturating_add(five);
        self.hour = self.hour.saturating_add(hour);
        let other = t.cache_creation.saturating_sub(five.saturating_add(hour));
        self.other_writes = self.other_writes.saturating_add(other);
    }

    /// True if a count is `u64::MAX`: it did not fit.
    fn clipped(&self) -> bool {
        let t = &self.tokens;
        [
            t.input,
            t.cache_creation,
            t.cache_read,
            t.output,
            self.five,
            self.hour,
            self.other_writes,
        ]
        .contains(&u64::MAX)
    }

    /// The price in millionths of a USD: a rate is in USD for 1 million tokens.
    fn micro_usd(&self, r: &Rates) -> f64 {
        self.tokens.input as f64 * r.input
            + self.tokens.output as f64 * r.output
            + self.tokens.cache_read as f64 * r.read
            + (self.five as f64 + self.other_writes as f64) * r.write_5m
            + self.hour as f64 * r.write_1h
    }

    fn json(&self) -> String {
        let part = |v: u64| match self.split {
            true => v.to_string(),
            false => "null".into(),
        };
        Obj::new()
            .num("input", self.tokens.input)
            .num("cache_creation", self.tokens.cache_creation)
            .raw("cache_write_5m", &part(self.five))
            .raw("cache_write_1h", &part(self.hour))
            .num("cache_read", self.tokens.cache_read)
            .num("output", self.tokens.output)
            .end()
    }
}

/// The tokens of one change, before the prices. Each model name has its printed
/// form.
#[derive(Default)]
struct ChangeCost<'s> {
    sessions: BTreeSet<&'s str>,
    /// The requests and the advisor entries, by model.
    models: BTreeMap<String, Count>,
    /// The requests, by role and model.
    roles: BTreeMap<String, BTreeMap<String, Count>>,
    /// The advisor entries, by model.
    advice: BTreeMap<String, Count>,
    advisor_calls: u64,
    /// The calls with no entry, and the sum of the contexts before them.
    limit_calls: u64,
    limit_context: u64,
}

/// One priced change. Each USD value is in millionths. A `None` has no price.
/// A USD value of `u64::MAX` did not fit.
struct Priced<'a> {
    change: &'a Option<String>,
    cost: &'a ChangeCost<'a>,
    models: Vec<(&'a str, &'a Count, Option<u64>)>,
    roles: BTreeMap<&'a str, u64>,
    /// The sum of the rounded roles, so that the printed values add up.
    usd: u64,
    /// The advisor part. `None`: a part of it has no price.
    advisor: Option<u64>,
}

impl Priced<'_> {
    /// True if a count or a USD value of the change did not fit. The true
    /// value is then more than the printed one.
    fn clipped(&self) -> bool {
        let max = Some(u64::MAX);
        self.usd == u64::MAX
            || self.advisor == max
            || self.models.iter().any(|m| m.2 == max || m.1.clipped())
            || self.cost.limit_context == u64::MAX
    }
}

/// The role of a request: `main`, or the type of the subagent that made it.
fn role_of(s: &Session, q: &Request) -> String {
    let agent = &s.episodes[q.episode].raw_agent;
    if agent == "main" {
        return "main".into();
    }
    match q.role.as_ref().or_else(|| s.agent_roles.get(agent)) {
        Some(role) => safe(Field::Tool, role),
        None => "subagent".into(),
    }
}

/// The advisor blocks of a session that an entry on another request pays for,
/// by request id. A call has a block, and it has an entry if the transcript
/// records the tokens of the advisor. A block and its entry can be on 2
/// requests, so the count of a session is the larger of its blocks and its
/// entries. A block that has no entry on its own request pairs with an entry
/// that has no block on its own request. A paired block adds no call and no
/// lower limit: its entry is the call. The blocks with the largest context pair
/// first, so the lower limit that is left is the smallest. Equal contexts pair
/// in the order of the request ids, so the result does not depend on the order
/// of a map.
fn paid_blocks(s: &Session) -> HashMap<&str, u64> {
    let mut blocks: Vec<(&str, u64, u64)> = Vec::new();
    let mut entries = 0u64;
    for (id, q) in &s.requests {
        let own = q.billing.advice.len() as u64;
        if q.calls > own {
            blocks.push((id, q.calls - own, q.billing.context));
        }
        entries = entries.saturating_add(own.saturating_sub(q.calls));
    }
    blocks.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(b.0)));
    let mut paid = HashMap::new();
    for (id, blocks, _) in blocks {
        let n = blocks.min(entries);
        if n == 0 {
            break;
        }
        entries -= n;
        paid.insert(id, n);
    }
    paid
}

impl Analysis<'_> {
    fn count_costs(&self, ties: &Ties) -> BTreeMap<Option<String>, ChangeCost<'_>> {
        let mut changes: BTreeMap<Option<String>, ChangeCost> = BTreeMap::new();
        for (id, s) in &self.sessions {
            let tied = tie_episodes(id, s, ties);
            let paid = paid_blocks(s);
            // The sums are of integers, so the order of the requests has no
            // effect on a price.
            for (rid, q) in &s.requests {
                let c = changes.entry(tied[q.episode].clone()).or_default();
                c.sessions.insert(id);
                let model = safe(Field::Model, &q.model);
                let split = q.billing.split;
                c.models
                    .entry(model.clone())
                    .or_default()
                    .add(&q.tokens, split);
                c.roles
                    .entry(role_of(s, q))
                    .or_default()
                    .entry(model)
                    .or_default()
                    .add(&q.tokens, split);
                for a in &q.billing.advice {
                    let model = safe(Field::Model, &a.model);
                    c.models
                        .entry(model.clone())
                        .or_default()
                        .add(&a.tokens, a.split);
                    c.advice.entry(model).or_default().add(&a.tokens, a.split);
                }
                let entries = q.billing.advice.len() as u64;
                let calls = q.calls - paid.get(rid.as_str()).copied().unwrap_or(0);
                let rest = calls.saturating_sub(entries);
                c.advisor_calls += calls.max(entries);
                c.limit_calls += rest;
                c.limit_context = c
                    .limit_context
                    .saturating_add(rest.saturating_mul(q.billing.context));
            }
        }
        changes
    }

    /// Returns the cost report: the list price in USD, by change, model and
    /// role.
    pub fn cost(&self, input: &CostInput, as_json: bool) -> CostReport {
        let changes = self.count_costs(input.ties);
        let mut unpriced = BTreeSet::new();
        let mut partial = false;
        let priced: Vec<Priced> = changes
            .iter()
            .map(|(change, cost)| price(input, change, cost, &mut unpriced))
            .collect();
        for p in &priced {
            partial |= p.advisor.is_none() || p.models.iter().any(|m| m.2.is_none()) || p.clipped();
        }
        let estimated = changes
            .values()
            .any(|c| c.models.values().any(|m| m.other_writes > 0));
        let total = total_of(priced.iter().map(|p| p.usd));
        partial |= total == u64::MAX;
        let requests: u64 = priced
            .iter()
            .flat_map(|p| p.models.iter().map(|m| m.1.requests))
            .sum();
        let unpriced: Vec<String> = unpriced.into_iter().collect();
        let classes = advisor_classes(&priced, input.ties);
        let out = if as_json {
            let totals = Totals {
                usd: total,
                requests,
                estimated,
                partial,
            };
            cost_json(input.prices, &priced, &totals, &classes, &unpriced)
        } else {
            let mut flags = String::from("list price");
            if estimated {
                flags.push_str(", estimated");
            }
            if partial {
                flags.push_str(", partial");
            }
            let prices = match (input.prices.source, &input.prices.date) {
                (Source::BuiltIn, date) => format!("built-in {}", date.as_deref().unwrap_or("-")),
                (Source::File, Some(date)) => format!("file {date}"),
                (Source::File, None) => "file".into(),
            };
            let mut out = format!(
                "cost: {} USD for {requests} requests ({flags}); prices: {prices}\n",
                usd_text(total)
            );
            for p in &priced {
                out.push_str(&cost_text(p));
            }
            for row in &classes {
                out.push_str(&format!(
                    "advisor class {}: {} calls, {}\n",
                    row.class,
                    row.calls,
                    row.usd.map_or("no price".into(), |v| format!(
                        "at least {} USD",
                        usd_text(v)
                    ))
                ));
            }
            let list = match unpriced.is_empty() {
                true => "none".into(),
                false => unpriced.join(", "),
            };
            out.push_str(&format!("unpriced: {list}\n"));
            out
        };
        // A session file alone does not hold the requests of its subagents.
        let alone = self
            .sessions
            .values()
            .filter(|s| {
                s.agents.keys().all(|a| a == "main")
                    && s.episodes.iter().any(|e| e.tools.contains_key("Agent"))
            })
            .count();
        let note = (alone > 0).then(|| {
            format!(
                "note: {alone} sessions call the tool Agent and have no file of a subagent; give the folder of the session"
            )
        });
        CostReport { out, note }
    }
}

fn price<'a>(
    input: &CostInput,
    change: &'a Option<String>,
    cost: &'a ChangeCost<'a>,
    unpriced: &mut BTreeSet<String>,
) -> Priced<'a> {
    let micro = |model: &str, n: &Count| input.prices.rates(model).map(|r| n.micro_usd(r));
    let models: Vec<(&str, &Count, Option<u64>)> = cost
        .models
        .iter()
        .map(|(m, n)| (m.as_str(), n, micro(m, n).map(round)))
        .collect();
    for (model, _, usd) in &models {
        if usd.is_none() {
            unpriced.insert(model.to_string());
        }
    }
    // The lower limit of the calls with no entry: their context at the input
    // rate of the advisor model.
    let limit = match cost.limit_calls {
        0 => Some(0.0),
        _ => input
            .advisor
            .and_then(|m| input.prices.rates(m))
            .map(|r| cost.limit_context as f64 * r.input),
    };
    if let (None, Some(model)) = (limit, input.advisor) {
        unpriced.insert(safe(Field::Model, model));
    }
    // A part with no price adds nothing to a sum.
    let mut roles: BTreeMap<&str, f64> = cost
        .roles
        .iter()
        .map(|(role, models)| {
            let sum = models.iter().filter_map(|(m, n)| micro(m, n)).sum();
            (role.as_str(), sum)
        })
        .collect();
    let advice: f64 = cost.advice.iter().filter_map(|(m, n)| micro(m, n)).sum();
    let advisor = advice + limit.unwrap_or(0.0);
    if cost.advisor_calls > 0 {
        *roles.entry(ADVISOR).or_default() += advisor;
    }
    let known = limit.is_some() && cost.advice.keys().all(|m| input.prices.rates(m).is_some());
    let roles: BTreeMap<&str, u64> = roles.into_iter().map(|(r, v)| (r, round(v))).collect();
    Priced {
        change,
        cost,
        models,
        usd: total_of(roles.values().copied()),
        roles,
        advisor: known.then(|| round(advisor)),
    }
}

fn round(micro: f64) -> u64 {
    // A cast from a float saturates.
    micro.round() as u64
}

/// A USD value with 6 decimals, from millionths.
fn usd_text(micro: u64) -> String {
    format!("{}.{:06}", micro / 1_000_000, micro % 1_000_000)
}

/// A USD value of the JSON: at most 6 decimals, with no trailing zero.
fn usd_json(micro: u64) -> String {
    let text = usd_text(micro);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn cost_text(p: &Priced) -> String {
    let mut out = format!(
        "change {}: {} sessions, {} USD\n",
        p.change.as_deref().unwrap_or(UNASSIGNED),
        p.cost.sessions.len(),
        usd_text(p.usd)
    );
    for (model, n, usd) in &p.models {
        let usd = usd.map_or("no price".into(), |v| format!("{} USD", usd_text(v)));
        out.push_str(&format!(
            "  model {model}: {} requests, {usd}\n",
            n.requests
        ));
    }
    for (role, usd) in &p.roles {
        out.push_str(&format!("  role {role}: {} USD\n", usd_text(*usd)));
    }
    let usd = p.advisor.map_or("no price".into(), |v| {
        format!("at least {} USD", usd_text(v))
    });
    out.push_str(&format!(
        "  advisor: {} calls, {usd}\n",
        p.cost.advisor_calls
    ));
    out
}

/// The sums of the report.
struct Totals {
    usd: u64,
    requests: u64,
    estimated: bool,
    partial: bool,
}

/// The classes of a change, in the order of the report. A change with no
/// folder, such as a finished one, or with no valid class, is `unknown`.
const CLASSES: [&str; 4] = ["higher-risk", "routine", "unknown", UNASSIGNED];

/// The advisor calls of the changes of one class.
struct ClassRow {
    class: &'static str,
    calls: u64,
    /// The sum of the lower limits of its changes. `None`: a change has no
    /// price for a part of it.
    usd: Option<u64>,
}

/// The class of the change of a row of the report.
fn class_of(change: &Option<String>, ties: &Ties) -> &'static str {
    match change {
        None => UNASSIGNED,
        Some(slug) => ties.classes.get(slug).copied().unwrap_or("unknown"),
    }
}

/// The advisor calls by the class of the change. A class with no call has no
/// row.
fn advisor_classes(priced: &[Priced], ties: &Ties) -> Vec<ClassRow> {
    CLASSES
        .iter()
        .filter_map(|&class| {
            let of_class = || priced.iter().filter(|p| class_of(p.change, ties) == class);
            let calls = total_of(of_class().map(|p| p.cost.advisor_calls));
            let usd = of_class().try_fold(0u64, |sum, p| p.advisor.map(|v| sum.saturating_add(v)));
            (calls > 0).then_some(ClassRow { class, calls, usd })
        })
        .collect()
}

fn cost_json(
    prices: &Prices,
    priced: &[Priced],
    totals: &Totals,
    classes: &[ClassRow],
    unpriced: &[String],
) -> String {
    let usd = |v: Option<u64>| v.map_or("null".into(), usd_json);
    let changes = priced.iter().map(|p| {
        let models = p.models.iter().map(|(model, n, v)| {
            Obj::new()
                .str("model", model)
                .num("requests", n.requests)
                .raw("tokens", &n.json())
                .raw("usd", &usd(*v))
                .end()
        });
        let roles = p
            .roles
            .iter()
            .map(|(role, v)| Obj::new().str("role", role).raw("usd", &usd_json(*v)).end());
        let advisor = Obj::new()
            .num("calls", p.cost.advisor_calls)
            .raw("usd_lower_limit", &usd(p.advisor))
            .end();
        Obj::new()
            .str("change", p.change.as_deref().unwrap_or(UNASSIGNED))
            .num("sessions", p.cost.sessions.len())
            .raw("usd", &usd_json(p.usd))
            .raw("models", &json::array(models))
            .raw("roles", &json::array(roles))
            .raw("advisor", &advisor)
            .end()
    });
    let source = match prices.source {
        Source::BuiltIn => "built-in",
        Source::File => "file",
    };
    let prices = Obj::new()
        .str("source", source)
        .opt_str("date", prices.date.as_deref())
        .end();
    let total = Obj::new()
        .raw("usd", &usd_json(totals.usd))
        .num("requests", totals.requests)
        .bool("estimated", totals.estimated)
        .bool("partial", totals.partial)
        .end();
    let classes = classes.iter().map(|c| {
        Obj::new()
            .str("class", c.class)
            .num("calls", c.calls)
            .raw("usd_lower_limit", &usd(c.usd))
            .end()
    });
    format!(
        "{}\n",
        Obj::new()
            .str("version", crate::adapters::VERSION)
            .str("currency", "USD")
            .raw("prices", &prices)
            .raw("total", &total)
            .raw("changes", &json::array(changes))
            .strs("unpriced", unpriced)
            .raw("advisor_classes", &json::array(classes))
            .end()
    )
}

fn duration(e: &Episode) -> String {
    match (e.start, e.end) {
        (Some(a), Some(b)) => format!(", {} s", (b - a) / 1000),
        _ => String::new(),
    }
}

fn tools_text(tools: &BTreeMap<String, u32>) -> String {
    let mut v: Vec<(&String, &u32)> = tools.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    v.iter()
        .map(|(k, n)| format!("{k} {n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn episode_text(e: &Episode, indent: &str) -> String {
    let calls: u32 = e.tools.values().sum();
    let reads = e.doc_reads();
    let mut out = format!(
        "{indent}{}; tokens: {}\n{indent}{} ({}); {}; {}\n{indent}documents: {} in {} ({} repeated); other files: {}; spec-related about {} (estimated)\n",
        n(e.requests, "request"),
        e.tokens.text(),
        n(calls, "tool call"),
        tools_text(&e.tools),
        n(e.errors, "error"),
        if e.searches == 1 {
            "1 search".to_string()
        } else {
            format!("{} searches", e.searches)
        },
        n(e.docs.len() as u64, "document"),
        n(reads, "read"),
        reads.saturating_sub(e.docs.len() as u32),
        n(e.other_reads, "read"),
        n(e.spec_chars().div_ceil(4), "token")
    );
    for (id, d) in &e.docs {
        let what = if d.full {
            "full".to_string()
        } else if d.sections.is_empty() {
            "front matter only".to_string()
        } else {
            d.sections.iter().cloned().collect::<Vec<_>>().join(" ")
        };
        let via: Vec<&str> = d.via.iter().map(|v| v.name()).collect();
        out.push_str(&format!(
            "{indent}  {id}: {}, {what}, via {}\n",
            n(d.reads, "read"),
            via.join("+")
        ));
    }
    if !e.spec_dna.is_empty() {
        let runs: Vec<String> = e.spec_dna.iter().map(|(k, n)| format!("{k} {n}")).collect();
        out.push_str(&format!("{indent}spec-dna commands: {}\n", runs.join(", ")));
    }
    if !e.writes.is_empty() {
        let w: Vec<String> = e.writes.iter().map(|(k, n)| format!("{k} {n}")).collect();
        out.push_str(&format!("{indent}  document edits: {}\n", w.join(", ")));
    }
    out
}

fn episode_json(e: &Episode, index: usize, expect: &[String]) -> String {
    let docs = e.docs.iter().map(|(id, d)| {
        let sections: Vec<String> = d.sections.iter().cloned().collect();
        let via: Vec<String> = d.via.iter().map(|v| v.name().to_string()).collect();
        Obj::new()
            .str("id", id)
            .num("reads", d.reads)
            .bool("full", d.full)
            .strs("sections", &sections)
            .strs("via", &via)
            .num("chars", d.chars)
            .end()
    });
    let tools = e
        .tools
        .iter()
        .map(|(k, n)| Obj::new().str("name", k).num("calls", n).end());
    let writes = e
        .writes
        .iter()
        .map(|(k, n)| Obj::new().str("id", k).num("edits", n).end());
    let models: Vec<String> = e.models.iter().cloned().collect();
    let mut o = Obj::new();
    if index > 0 {
        o = o
            .num("index", index)
            .str("agent", &e.agent)
            .str("origin", &e.origin);
    }
    o = o
        .opt_str("start", e.start.map(format_time).as_deref())
        .raw(
            "duration_ms",
            &match (e.start, e.end) {
                (Some(a), Some(b)) => (b - a).to_string(),
                _ => "null".into(),
            },
        )
        .num("requests", e.requests)
        .strs("models", &models)
        .raw("tokens", &e.tokens.json())
        .num("tool_calls", e.tools.values().sum::<u32>())
        .raw("tools", &json::array(tools))
        .num("errors", e.errors)
        .num("searches", e.searches)
        .raw("spec_dna_commands", &{
            let mut o = Obj::new();
            for (k, n) in &e.spec_dna {
                o = o.num(k, n);
            }
            o.end()
        })
        .num("doc_reads", e.doc_reads())
        .num(
            "repeated_reads",
            e.doc_reads().saturating_sub(e.docs.len() as u32),
        )
        .num("other_file_reads", e.other_reads)
        .num("spec_chars", e.spec_chars())
        .num("spec_tokens_estimated", e.spec_chars().div_ceil(4))
        .raw("documents", &json::array(docs))
        .raw("document_edits", &json::array(writes));
    if index > 0
        && let Some(x) = expect_stats(e, expect)
    {
        o = o.raw("expected", &x);
    }
    o.end()
}

/// With an expected set: the share of expected documents read, and the time
/// from the start to the first read of one of them.
fn expect_stats(e: &Episode, expect: &[String]) -> Option<String> {
    if expect.is_empty() {
        return None;
    }
    // A read that delivers no section (only front matter) is not relevant
    // context.
    let read: Vec<&String> = expect
        .iter()
        .filter(|x| e.docs.get(*x).is_some_and(|d| d.first_ms.is_some()))
        .collect();
    let first = expect
        .iter()
        .filter_map(|x| e.docs.get(x).and_then(|d| d.first_ms))
        .min();
    let ttf = match (first, e.start) {
        (Some(f), Some(s)) => (f - s).to_string(),
        _ => "null".into(),
    };
    Some(
        Obj::new()
            .num("read", read.len())
            .num("of", expect.len())
            .raw("first_relevant_ms", &ttf)
            .end(),
    )
}

/// Formats milliseconds since 1970 as an RFC 3339 UTC time.
fn format_time(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let rem = ms.rem_euclid(86_400_000);
    // "civil_from_days" (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600_000,
        rem / 60_000 % 60,
        rem / 1000 % 60
    )
}

/// The path with `/` separators. A relative path starts at `cwd`.
fn absolute(cwd: Option<&str>, path: &str) -> String {
    let path = path.replace('\\', "/");
    if !path.starts_with('/')
        && let Some(abs) = cwd.and_then(|c| crate::model::join(c, &path))
    {
        return abs;
    }
    path
}

/// The forms of a path relative to the repository: below `root`, below `cwd`,
/// and the path itself if it is relative.
fn path_tries(root: Option<&str>, cwd: Option<&str>, path: &str) -> Vec<String> {
    let mut tries: Vec<String> = Vec::new();
    for base in [root, cwd].into_iter().flatten() {
        if let Some(rest) = path.strip_prefix(base).and_then(|r| r.strip_prefix('/')) {
            tries.push(rest.to_string());
        }
    }
    if !path.starts_with('/') {
        tries.push(path.trim_start_matches("./").to_string());
    }
    tries
}

/// Maps a file path from a transcript to a document id. The order of tries:
///
/// - the path relative to the repository root, or to the working directory of
///   the agent (a relative path starts at that directory)
/// - the longest tail of the path, with at least 2 segments, that is a
///   document path
///
/// Thus a run in an exported copy of the repository maps to the same ids.
fn map_path(
    corpus: Option<&Corpus>,
    root: Option<&str>,
    cwd: Option<&str>,
    path: &str,
) -> Option<u32> {
    let c = corpus?;
    let path = absolute(cwd, path);
    for t in &path_tries(root, cwd, &path) {
        if let Some(&d) = c.by_path.get(t) {
            return Some(d);
        }
    }
    let segs: Vec<&str> = path.split('/').collect();
    (0..segs.len().saturating_sub(1)).find_map(|i| c.by_path.get(&segs[i..].join("/")).copied())
}

/// Returns true if a read covers the whole document. Else it returns the ids of
/// the sections that the line range of the read overlaps.
fn sections_for(
    c: &Corpus,
    d: u32,
    lines: Option<Lines>,
    offset: Option<u64>,
    limit: Option<u64>,
) -> (bool, Vec<String>) {
    let doc = &c.docs[d as usize];
    let (start, count, total) = match lines {
        Some(l) => l,
        None => match (offset, limit) {
            (None, None) => return (true, Vec::new()),
            (o, l) => (o.unwrap_or(1).max(1), l.unwrap_or(u64::MAX / 2), None),
        },
    };
    let end = start.saturating_add(count.max(1)) - 1;
    if start <= 1 && total.is_some_and(|t| end >= t) {
        return (true, Vec::new());
    }
    let chunks = &doc.parsed.chunks;
    let mut out = Vec::new();
    for (j, ch) in chunks.iter().enumerate() {
        let first = u64::from(ch.line);
        let last = chunks
            .get(j + 1)
            .map_or(u64::MAX, |n| u64::from(n.line) - 1);
        if first <= end && last >= start {
            out.push(crate::context::section_id(doc, j));
        }
    }
    let full = out.len() == chunks.len();
    (full, if full { Vec::new() } else { out })
}

#[allow(clippy::too_many_arguments)]
fn attribute(
    corpus: Option<&Corpus>,
    root: Option<&str>,
    cwd: Option<&str>,
    e: &mut Episode,
    target: &Target,
    text: &str,
    chars: u64,
    lines: Option<Lines>,
    time: Option<i64>,
) {
    let note =
        |e: &mut Episode, id: String, via: Via, chars: u64, full: bool, sections: Vec<String>| {
            let d = e.docs.entry(id).or_default();
            d.reads += 1;
            d.chars += chars;
            d.full |= full;
            d.sections.extend(sections);
            d.via.insert(via);
            if d.first_ms.is_none() && (full || !d.sections.is_empty()) {
                d.first_ms = time;
            }
        };
    match target {
        Target::Read {
            path,
            offset,
            limit,
        } => match (corpus, map_path(corpus, root, cwd, path)) {
            (Some(c), Some(d)) => {
                let (full, sections) = sections_for(c, d, lines, *offset, *limit);
                note(
                    e,
                    c.docs[d as usize].id.clone(),
                    Via::Read,
                    chars,
                    full,
                    sections,
                );
            }
            _ => e.other_reads += 1,
        },
        Target::Shell { command } => {
            let commands = shell_commands(command);
            // spec-dna output names its sections in headers. A served section
            // counts as a read. A listed stub does not. Only the output of a
            // spec-dna command counts. Only ids that are documents count.
            // Without a configuration, only ids that have the form of an id
            // count. Any other text can contain a line of the same shape.
            let runs_spec_dna = commands
                .iter()
                .any(|c| program(c).is_some_and(|p| p == "spec-dna"));
            let served: Vec<String> = if runs_spec_dna {
                spec_dna_sections(text)
                    .into_iter()
                    .filter_map(|id| match corpus {
                        Some(c) => match c.resolve(&id) {
                            Res::Found(d, frag, true) => Some(match frag {
                                Some(f) => format!("{}#{f}", c.docs[d as usize].id),
                                None => c.docs[d as usize].id.clone(),
                            }),
                            _ => None,
                        },
                        None => is_plain_id(&id).then_some(id),
                    })
                    .collect()
            } else {
                Vec::new()
            };
            if !served.is_empty() {
                let mut by_doc: BTreeMap<String, Vec<String>> = BTreeMap::new();
                for s in served {
                    let doc = s.split('#').next().unwrap_or("").to_string();
                    by_doc.entry(doc).or_default().push(s);
                }
                let share = chars / by_doc.len() as u64;
                for (doc, secs) in by_doc {
                    note(e, doc, Via::SpecDna, share, false, secs);
                }
                return;
            }
            let Some(c) = corpus else {
                return;
            };
            let docs: BTreeSet<String> = shell_reads(&commands)
                .iter()
                .filter_map(|p| map_path(corpus, root, cwd, p))
                .map(|d| c.docs[d as usize].id.clone())
                .collect();
            if docs.is_empty() {
                return;
            }
            let share = chars / docs.len() as u64;
            for id in docs {
                note(e, id, Via::Shell, share, true, Vec::new());
            }
        }
        _ => {}
    }
}

/// Returns the section ids of spec-dna output headers in a text:
/// `<!-- <id> h:<16 hex digits> ...`.
fn spec_dna_sections(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.trim_start().strip_prefix("<!-- ") else {
            continue;
        };
        let mut parts = rest.split(' ');
        let (Some(id), Some(h)) = (parts.next(), parts.next()) else {
            continue;
        };
        let hash = h.strip_prefix("h:").unwrap_or("");
        if hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && !id.is_empty() {
            out.push(id.to_string());
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Splits a shell command into simple commands, each a list of words. Quotes
/// keep a word together. `<` and `>` are words of their own.
fn shell_commands(command: &str) -> Vec<Vec<String>> {
    fn flush(word: &mut String, cmds: &mut [Vec<String>]) {
        if !word.is_empty()
            && let Some(last) = cmds.last_mut()
        {
            last.push(std::mem::take(word));
        }
    }
    let mut cmds: Vec<Vec<String>> = vec![Vec::new()];
    let mut word = String::new();
    let mut quote: Option<char> = None;
    for ch in command.chars() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => word.push(c),
            (None, '"' | '\'') => quote = Some(ch),
            (None, ';' | '|' | '&' | '\n' | '(' | ')') => {
                flush(&mut word, &mut cmds);
                if cmds.last().is_some_and(|c| !c.is_empty()) {
                    cmds.push(Vec::new());
                }
            }
            (None, '<' | '>') => {
                flush(&mut word, &mut cmds);
                if let Some(last) = cmds.last_mut() {
                    last.push(ch.to_string());
                }
            }
            (None, c) if c.is_whitespace() => flush(&mut word, &mut cmds),
            (None, c) => word.push(c),
        }
    }
    flush(&mut word, &mut cmds);
    cmds.retain(|c| !c.is_empty());
    cmds
}

/// Returns the program name of a simple command, after any `NAME=value`
/// assignments, without its directory.
/// The spec-dna subcommands that the report names. Any other word counts as
/// `other`, so the report never prints text from a command.
const SPEC_DNA_COMMANDS: &[&str] = &[
    "init",
    "check",
    "context",
    "show",
    "outline",
    "mv",
    "transcript",
];

/// Returns the subcommand of each spec-dna run in a shell command.
fn spec_dna_runs(command: &str) -> Vec<&'static str> {
    shell_commands(command)
        .iter()
        .filter(|c| program(c) == Some("spec-dna"))
        .map(|c| {
            // The first word after the program that is not an option.
            let at = c.iter().position(|w| !w.contains('=')).unwrap_or(0);
            let words = &c[(at + 1).min(c.len())..];
            let sub = match words.first().map(String::as_str) {
                Some("-h" | "--help") => "--help",
                Some("-V" | "--version") => "--version",
                _ => words
                    .iter()
                    .map(String::as_str)
                    .find(|w| !w.starts_with('-'))
                    .unwrap_or(""),
            };
            match sub {
                "-h" | "--help" | "help" | "" => "help",
                "-V" | "--version" => "version",
                s => SPEC_DNA_COMMANDS
                    .iter()
                    .find(|k| **k == s)
                    .copied()
                    .unwrap_or("other"),
            }
        })
        .collect()
}

/// Returns the slugs that the spec-dna runs of a shell command can name: the
/// slug of `new intent`, and each word of `next`, `accept`, `approve` or
/// `finish`. Such a word can be the value of an option, so the report keeps
/// only the name of a change of the repository.
fn command_slugs(command: &str) -> Vec<String> {
    let mut out = Vec::new();
    for cmd in shell_commands(command) {
        if program(&cmd) != Some("spec-dna") {
            continue;
        }
        let at = cmd.iter().position(|w| !w.contains('=')).unwrap_or(0);
        let mut words = cmd
            .iter()
            .skip(at + 1)
            .map(String::as_str)
            .filter(|w| !w.starts_with('-'));
        match words.next() {
            Some("new") if words.next() == Some("intent") => {
                out.extend(
                    words
                        .next()
                        .filter(|w| is_change_name(w))
                        .map(str::to_string),
                );
            }
            Some("next" | "accept" | "approve" | "finish") => {
                out.extend(words.filter(|w| is_change_name(w)).map(str::to_string));
            }
            _ => {}
        }
    }
    out
}

/// The path of an edit from the repository root, or from the working directory
/// of the agent (the first form of `path_tries`). A path outside both gives
/// none, so a file of another repository never matches a plan.
fn touched_path(root: Option<&str>, cwd: Option<&str>, path: &str) -> Option<String> {
    let path = absolute(cwd, path);
    path_tries(root, cwd, &path).into_iter().next()
}

/// Returns the slug of an edit below `<intent folder>/<slug>/`. The path
/// starts at the repository root or at the working directory of the agent, so a
/// run in a copy of the repository gives the same slug.
fn edit_slug(
    intent_dirs: &[String],
    root: Option<&str>,
    cwd: Option<&str>,
    path: &str,
) -> Option<String> {
    let path = absolute(cwd, path);
    path_tries(root, cwd, &path).iter().find_map(|rest| {
        intent_dirs.iter().find_map(|dir| {
            let below = rest.strip_prefix(dir.as_str())?.strip_prefix('/')?;
            let (slug, _) = below.split_once('/')?;
            is_change_name(slug).then(|| slug.to_string())
        })
    })
}

fn program(cmd: &[String]) -> Option<&str> {
    let w = cmd.iter().find(|w| !w.contains('='))?;
    Some(w.rsplit('/').next().unwrap_or(w))
}

/// Programs that print the text of the files that they get.
const READERS: &[&str] = &[
    "cat", "head", "tail", "sed", "less", "more", "bat", "nl", "awk", "grep", "egrep", "rg", "ag",
    "cut", "diff",
];

/// Returns the Markdown paths that a shell command reads: the arguments of a
/// reader program, but not the target of a `>` redirection. The function
/// removes a `:line` suffix (as `grep -n` prints).
fn shell_reads(cmds: &[Vec<String>]) -> Vec<String> {
    let mut out = Vec::new();
    for cmd in cmds {
        if !program(cmd).is_some_and(|p| READERS.contains(&p)) {
            continue;
        }
        for (i, w) in cmd.iter().enumerate() {
            if i > 0 && cmd[i - 1] == ">" {
                continue;
            }
            let w = match w.rsplit_once(':') {
                Some((p, line)) if !line.is_empty() && line.bytes().all(|b| b.is_ascii_digit()) => {
                    p
                }
                _ => w.as_str(),
            };
            if w.ends_with(".md") || w.ends_with(".markdown") {
                out.push(w.to_string());
            }
        }
    }
    out
}

/// Returns true for a string with the form of a document or section id:
/// letters and digits in any script, and `-`, `_`, `.`, `/` and `#`. A path
/// that starts with `/` or `.`, or ends in a Markdown extension, is not one.
fn is_plain_id(s: &str) -> bool {
    !s.is_empty()
        && s.chars().count() <= 200
        && !s.starts_with(['/', '.'])
        && !s.ends_with(".md")
        && !s.ends_with(".markdown")
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '#'))
}

/// Counts the search programs of a shell command: `grep`, `rg`, `find` and
/// similar at the start of a command of a list. A `grep` after `|` filters the
/// output of another command, so it does not count.
fn shell_searches(command: &str) -> u32 {
    command
        .replace("&&", ";")
        .replace("||", ";")
        .split([';', '\n', '&'])
        .filter_map(|part| {
            let mut words = part.split_whitespace().skip_while(|w| w.contains('='));
            match words.next()? {
                "git" => words.next().filter(|w| *w == "grep"),
                w => Some(w),
            }
        })
        .filter(|w| matches!(*w, "grep" | "egrep" | "rg" | "ag" | "find" | "fd"))
        .count() as u32
}

/// `1 session`, `2 sessions`.
fn n(count: impl Into<u64>, what: &str) -> String {
    let count = count.into();
    format!("{count} {what}{}", if count == 1 { "" } else { "s" })
}

/// Reads transcript files. `format` names an adapter. Without it, the first
/// line that parses selects the adapter of each file.
pub fn read_files(
    files: &[(std::path::PathBuf, bool)],
    format: Option<&str>,
    analysis: &mut Analysis,
) -> Result<(), String> {
    let forced = match format {
        Some(f) => Some(
            *ADAPTERS
                .iter()
                .find(|a| a.name() == f)
                .ok_or_else(|| format!("unknown transcript format `{f}`"))?,
        ),
        None => None,
    };
    // A forked subagent can repeat records of its parent, and the analysis
    // counts a record once. Thus read the files of main agents first, so that
    // a repeated record stays with the agent that made it.
    let mut order: Vec<(bool, usize)> = Vec::new();
    for (i, (f, named)) in files.iter().enumerate() {
        let text = std::fs::read(f).map_err(|e| format!("{}: {e}", f.display()))?;
        let text = String::from_utf8_lossy(&text);
        let mut adapter = forced;
        let mut first: Option<bool> = None;
        let mut records = Vec::new();
        for line in text.lines() {
            let Ok(v) = json::parse(line) else {
                continue;
            };
            if adapter.is_none() {
                adapter = ADAPTERS.iter().copied().find(|a| a.detect(&v));
            }
            if let Some(a) = adapter {
                a.records(&v, &mut records);
                if let Some(r) = records.first() {
                    first = Some(r.agent != "main");
                    break;
                }
            }
        }
        if adapter.is_none() {
            // A directory can hold other JSONL files, such as workflow
            // journals. Only a file that the user names is an error.
            if *named {
                return Err(format!(
                    "{}: no transcript adapter reads this file",
                    f.display()
                ));
            }
            eprintln!(
                "spec-dna: skipped {}: no transcript adapter reads this file",
                f.display()
            );
            continue;
        }
        order.push((first.unwrap_or(true), i));
    }
    order.sort();
    for (_, i) in order {
        let f = &files[i].0;
        let text = std::fs::read(f).map_err(|e| format!("{}: {e}", f.display()))?;
        let text = String::from_utf8_lossy(&text);
        let mut adapter = forced;
        let mut records = Vec::new();
        for line in text.lines() {
            let Ok(v) = json::parse(line) else {
                continue;
            };
            if adapter.is_none() {
                adapter = ADAPTERS.iter().copied().find(|a| a.detect(&v));
            }
            if let Some(a) = adapter {
                a.records(&v, &mut records);
                for r in records.drain(..) {
                    analysis.feed(a.name(), r);
                }
            }
        }
    }
    Ok(())
}

/// Returns the `.jsonl` files of the arguments, each with true if the user
/// named it. A directory gives its files at any depth, in sorted order. The
/// function returns a file once, even if two arguments give it.
pub fn collect_files(args: &[String]) -> Result<Vec<(std::path::PathBuf, bool)>, String> {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
        let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            if e.file_type()?.is_dir() {
                walk(&p, out)?;
            } else if p.extension().is_some_and(|x| x == "jsonl") {
                out.push(p);
            }
        }
        Ok(())
    }
    let mut out: Vec<(std::path::PathBuf, bool)> = Vec::new();
    for a in args {
        let p = std::path::PathBuf::from(a);
        if p.is_dir() {
            let mut found = Vec::new();
            walk(&p, &mut found).map_err(|e| format!("{a}: {e}"))?;
            out.extend(found.into_iter().map(|f| (f, false)));
        } else if p.is_file() {
            out.push((p, true));
        } else {
            return Err(format!("{a}: no such file or directory"));
        }
    }
    let mut seen = HashSet::new();
    out.retain(|(p, _)| seen.insert(p.canonicalize().unwrap_or_else(|_| p.clone())));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsafe_names_are_redacted() {
        let ok = [
            (Field::Session, "0b7e2c1a-5f3d-4c8e-9a6b-1d2e3f4a5b6c"),
            (Field::Agent, "main"),
            (Field::Agent, "a4c8a27e0135498c0"),
            (Field::Origin, "task-notification"),
            (Field::Model, "claude-opus-5-5"),
            (Field::Model, "vendor.model-v1:0"),
            (Field::Tool, "Read"),
            (Field::Tool, "mcp__docs__search-pages"),
        ];
        for (f, v) in ok {
            assert_eq!(safe(f, v), v, "{f:?}");
        }
        let bad = [
            (Field::Session, "s-0001"),
            (Field::Session, "0B7E2C1A-5F3D-4C8E-9A6B-1D2E3F4A5B6C"),
            (Field::Agent, "agent-x"),
            (Field::Agent, ""),
            (Field::Origin, "Human"),
            (Field::Model, "SECRET-KEY"),
            (Field::Model, "model with spaces"),
            (Field::Tool, "rm -rf /"),
            (Field::Tool, "_hidden"),
            (Field::Tool, &"x".repeat(65)),
        ];
        for (f, v) in bad {
            assert_eq!(safe(f, v), REDACTED, "{f:?} {v}");
        }
    }

    #[test]
    fn times() {
        assert_eq!(parse_time("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_time("2026-11-07T21:10:38.029Z"),
            Some(1_794_085_838_029)
        );
        assert_eq!(parse_time("2000-02-29T12:00:00.5Z"), Some(951_825_600_500));
        assert_eq!(parse_time("2026-11-07 21:10:38Z"), None);
        assert_eq!(format_time(1_794_085_838_029), "2026-11-07T21:10:38Z");
        assert_eq!(format_time(951_825_600_500), "2000-02-29T12:00:00Z");
    }

    #[test]
    fn shell_words() {
        let reads = |c: &str| shell_reads(&shell_commands(c));
        assert_eq!(
            reads("sed -n '1,40p' docs/a.md && cat \"docs/b c.md\" | head; grep -n x docs/c.md:12"),
            ["docs/a.md", "docs/b c.md", "docs/c.md"]
        );
        // Writes, staging and counts are not reads.
        assert!(
            reads("cat > docs/a.md; git add docs/b.md; wc -c docs/c.md; echo x >> docs/d.md")
                .is_empty()
        );
        assert_eq!(
            reads("LC_ALL=C /usr/bin/cat docs/e.md > out.md"),
            ["docs/e.md"]
        );
        assert_eq!(
            program(&shell_commands("X=1 ~/.cargo/bin/spec-dna context a")[0]),
            Some("spec-dna")
        );
        assert_eq!(
            spec_dna_runs(
                "X=1 spec-dna context a && spec-dna check --base main; spec-dna secret-word; spec-dna --help | head; spec-dna --json show x"
            ),
            ["context", "check", "other", "help", "show"]
        );
        assert!(is_plain_id("irrigation/valves#requirements") && is_plain_id("Ünterlagen/x"));
        for bad in ["KEY=value", "/home/u/a", "./a", "a.md", "a b", "a:b"] {
            assert!(!is_plain_id(bad), "{bad}");
        }
        assert_eq!(
            shell_searches(
                "grep -r x . | grep -v y; find . -name '*.md' && LC_ALL=C git grep z; cat a | grep q"
            ),
            3
        );
    }

    #[test]
    fn spec_dna_headers() {
        let text = "<!-- spec-dna context 0.1.0: a; 2 sections -->\n\n<!-- irrigation/valves#requirements h:c45e6a10f2970c6b spec/active entry -->\n## R\n- `irrigation/sensors` h:6860bfc09e21e7a5 10 chars (depends): Sensors\n<!-- irrigation/valves h:958433b88811cebb spec/active docs/irrigation/valves.md -->\n";
        assert_eq!(
            spec_dna_sections(text),
            ["irrigation/valves", "irrigation/valves#requirements"]
        );
    }
}
