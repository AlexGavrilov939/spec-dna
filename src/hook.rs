//! The hooks of the agent harness: `spec-dna hook <name> [flags]`.
//!
//! A hook runs on a tool call, or at the start or the stop of a subagent. It
//! reads one JSON object from stdin and one file at most. It never reads `spec-dna.toml`, never checks the
//! pin and never scans the repository. Unknown flags and bad values are
//! ignored, the exit code is always 0, and an error gives no output.
//! `protect-tests` reads no file. It runs `git` at most 2 times, and only for
//! a path that matches a test glob. `protect-approvals` runs `git` only for a
//! command that holds the words `git` and `commit` (see its section).

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};

use crate::harness_text::{self, States};
use crate::json::{self, Obj, Value};

/// The most bytes that a hook reads from stdin or from a script file.
const MAX_INPUT: u64 = 1 << 20;
/// The meter reads a transcript backward in chunks of this size.
const CHUNK: u64 = 256 << 10;
/// The meter reads at most this many bytes from the end of a transcript.
const MAX_SCAN: u64 = 4 << 20;
/// A state file that is older than this is stale.
const STATE_TTL: Duration = Duration::from_secs(3 * 24 * 3600);
const DEFAULT_CAP: u64 = 10;

/// Runs one hook. It returns after it printed the output, if any.
pub fn run(args: &[String]) {
    // A panic must give no text and no exit code other than 0.
    std::panic::set_hook(Box::new(|_| {}));
    let _ = std::panic::catch_unwind(|| {
        let Some((name, flags)) = args.split_first() else {
            return;
        };
        let mut raw = Vec::new();
        if std::io::stdin()
            .take(MAX_INPUT)
            .read_to_end(&mut raw)
            .is_err()
        {
            return;
        }
        let Ok(input) = String::from_utf8(raw) else {
            return;
        };
        let out = match name.as_str() {
            "context-meter" => meter(
                &input,
                &MeterOpts::parse(flags),
                &std::env::temp_dir().join("spec-dna-meter"),
            ),
            "fanout-cap" => {
                let project = std::env::var_os("CLAUDE_PROJECT_DIR").map(PathBuf::from);
                let env_cap = std::env::var("SPEC_DNA_FANOUT_CAP").ok();
                fanout(
                    &input,
                    flag_cap(flags),
                    env_cap.as_deref(),
                    project.as_deref(),
                )
            }
            "protect-tests" => {
                let project = std::env::var_os("CLAUDE_PROJECT_DIR").map(PathBuf::from);
                protect(
                    &input,
                    &ProtectOpts::parse(flags),
                    project.as_deref(),
                    &mut run_git,
                )
            }
            "protect-approvals" => {
                let project = std::env::var_os("CLAUDE_PROJECT_DIR").map(PathBuf::from);
                approvals(
                    &input,
                    &ApprovalsOpts::parse(flags),
                    project.as_deref(),
                    &mut run_git,
                )
            }
            "subagent-card" => subagent_card(&input, &CardOpts::parse(flags)),
            "return-state" => return_state(&input, &CardOpts::parse(flags)),
            "fix-limit" => {
                let project = std::env::var_os("CLAUDE_PROJECT_DIR").map(PathBuf::from);
                fix_limit(
                    &input,
                    &FixOpts::parse(flags),
                    project.as_deref(),
                    &std::env::temp_dir().join("spec-dna-fix"),
                )
            }
            _ => None,
        };
        if let Some(text) = out {
            let _ = writeln!(std::io::stdout(), "{text}");
        }
    });
}

/// Returns the value of a flag, in the form `--name value` or `--name=value`.
fn flag_value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    let mut found = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == name {
            found = args.get(i + 1).map(String::as_str);
            i += 1;
        } else if let Some(v) = args[i].strip_prefix(name).and_then(|r| r.strip_prefix('=')) {
            found = Some(v);
        }
        i += 1;
    }
    found
}

fn flag_cap(args: &[String]) -> Option<u64> {
    flag_value(args, "--cap").and_then(|v| v.parse().ok())
}

/// Returns each value of a flag that can repeat, in order, in the form
/// `--name value` or `--name=value`.
fn flag_values<'a>(args: &'a [String], name: &str) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == name {
            if let Some(v) = args.get(i + 1) {
                found.push(v.as_str());
            }
            i += 1;
        } else if let Some(v) = args[i].strip_prefix(name).and_then(|r| r.strip_prefix('=')) {
            found.push(v);
        }
        i += 1;
    }
    found
}

fn output(event: &str, key: &str, text: &str) -> String {
    let inner = Obj::new().str("hookEventName", event).str(key, text).end();
    Obj::new().raw("hookSpecificOutput", &inner).end()
}

// ---------------------------------------------------------------------------
// context-meter
// ---------------------------------------------------------------------------

/// The flags of `context-meter`. An empty `levels` list and a `subagent` of 0
/// turn the meter off.
#[derive(Default)]
pub struct MeterOpts {
    pub levels: Vec<u64>,
    pub subagent: u64,
}

impl MeterOpts {
    fn parse(args: &[String]) -> Self {
        let mut levels: Vec<u64> = flag_value(args, "--levels")
            .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
            .unwrap_or_default();
        levels.retain(|&l| l > 0);
        levels.sort_unstable();
        levels.dedup();
        let subagent = flag_value(args, "--subagent")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        MeterOpts { levels, subagent }
    }
}

const MSG_FIRST: &str = "spec-dna context meter: this session has about {k}K tokens of context, and each request sends all of them again. Delegate long searches and long reads to a subagent. Ask it for a short summary.";
const MSG_HIGHER: &str = "spec-dna context meter: this session has about {k}K tokens of context. Save the state of the task in a file: the goal, the work done, the next steps and the open questions. Then tell the user that a new session can continue from that file.";
const MSG_SUBAGENT: &str = "spec-dna context meter: this subagent has about {k}K tokens of context. Complete the current step. Then return your findings and the open work to the caller.";

/// An id of a session or of a subagent: 1 to 64 of `A-Za-z0-9_-`.
fn valid_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// Handles one PostToolUse event. It returns the JSON to print, if the meter
/// must speak. `state_dir` holds one empty file for each crossing.
pub fn meter(input: &str, opts: &MeterOpts, state_dir: &Path) -> Option<String> {
    let v = json::parse(input).ok()?;
    let transcript = v
        .get("transcript_path")
        .as_str()
        .filter(|s| !s.is_empty())?;
    let session = v.get("session_id").as_str().filter(|s| valid_id(s))?;
    let agent = match v.get("agent_id") {
        Value::Null => None,
        Value::Str(a) if a.is_empty() => None,
        Value::Str(a) if valid_id(a) => Some(a.as_str()),
        _ => return None,
    };
    let (path, levels, key) = match agent {
        Some(a) => {
            let dir = Path::new(transcript).parent()?;
            let file = format!("agent-{a}.jsonl");
            (
                dir.join(session).join("subagents").join(file),
                if opts.subagent > 0 {
                    vec![opts.subagent]
                } else {
                    Vec::new()
                },
                format!("{session}-{a}"),
            )
        }
        None => (
            PathBuf::from(transcript),
            opts.levels.clone(),
            session.to_string(),
        ),
    };
    let first = *levels.first()?;
    let context = last_context(&path)?;
    if context.saturating_mul(3) < first.saturating_mul(2) {
        // The context dropped: the agent compacted it. The next crossing speaks.
        for l in &levels {
            let _ = fs::remove_file(state_dir.join(format!("{key}-{l}")));
        }
        return None;
    }
    let level = *levels.iter().rev().find(|&&l| context >= l)?;
    fs::create_dir_all(state_dir).ok()?;
    remove_stale(state_dir);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(state_dir.join(format!("{key}-{level}")))
        .ok()?;
    let template = match (agent.is_some(), level == first) {
        (true, _) => MSG_SUBAGENT,
        (false, true) => MSG_FIRST,
        (false, false) => MSG_HIGHER,
    };
    let text = template.replace("{k}", &(context / 1000).to_string());
    Some(output("PostToolUse", "additionalContext", &text))
}

/// Removes the state files that are older than `STATE_TTL`.
fn remove_stale(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for e in entries.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age > STATE_TTL);
        if old {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Returns the context size of the last assistant message of a transcript.
fn last_context(path: &Path) -> Option<u64> {
    scan_back(path, line_context)
}

/// Reads the lines of a transcript from the last one to the first one, and
/// returns the first value that `find` gives. It reads the file backward and
/// stops after `MAX_SCAN` bytes.
fn scan_back<T>(path: &Path, find: impl Fn(&[u8]) -> Option<T>) -> Option<T> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let stop = len.saturating_sub(MAX_SCAN);
    let mut pos = len;
    // The start of a line that the next chunk completes.
    let mut carry: Vec<u8> = Vec::new();
    while pos > stop {
        let from = pos.saturating_sub(CHUNK).max(stop);
        let mut buf = vec![0u8; (pos - from) as usize];
        file.seek(SeekFrom::Start(from)).ok()?;
        file.read_exact(&mut buf).ok()?;
        buf.extend_from_slice(&carry);
        let mut end = buf.len();
        while let Some(k) = buf[..end].iter().rposition(|&c| c == b'\n') {
            if let Some(n) = find(&buf[k + 1..end]) {
                return Some(n);
            }
            end = k;
        }
        buf.truncate(end);
        carry = buf;
        pos = from;
    }
    // At the start of the file, the carry is a whole line.
    if pos == 0 { find(&carry) } else { None }
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    let first = needle[0];
    let mut i = 0;
    while let Some(k) = hay[i..].iter().position(|&c| c == first) {
        i += k;
        if hay[i..].starts_with(needle) {
            return true;
        }
        i += 1;
    }
    false
}

/// Returns the context size of a transcript line, or `None` if the line is not
/// an assistant message with a usage object. The size is the sum of the 3 input
/// token fields of the last iteration of type `message` that has them, else of
/// `usage`. A line of the model `<synthetic>` has no size.
fn line_context(line: &[u8]) -> Option<u64> {
    if !contains(line, br#""type":"assistant""#) {
        return None;
    }
    let v = json::parse(std::str::from_utf8(line).ok()?).ok()?;
    if v.get("type").as_str() != Some("assistant") {
        return None;
    }
    // A synthetic line has no request: its usage is 0.
    if v.get("message").get("model").as_str() == Some("<synthetic>") {
        return None;
    }
    let usage = v.get("message").get("usage");
    if !matches!(usage, Value::Obj(_)) {
        return None;
    }
    // The top-level usage can be the sum of several iterations of one request.
    // The context is the one of the last iteration of the executor.
    let last = usage
        .get("iterations")
        .as_arr()
        .iter()
        .rev()
        .find(|i| i.get("type").as_str() == Some("message") && has_tokens(i));
    Some(token_sum(last.unwrap_or(usage)))
}

/// Returns true if a usage object has at least 1 of the 3 input token fields.
fn has_tokens(usage: &Value) -> bool {
    [
        "input_tokens",
        "cache_creation_input_tokens",
        "cache_read_input_tokens",
    ]
    .iter()
    .any(|k| !matches!(usage.get(k), Value::Null))
}

/// Returns the sum of the 3 input token fields of a usage object.
fn token_sum(usage: &Value) -> u64 {
    usage
        .get("input_tokens")
        .as_u64()
        .saturating_add(usage.get("cache_creation_input_tokens").as_u64())
        .saturating_add(usage.get("cache_read_input_tokens").as_u64())
}

// ---------------------------------------------------------------------------
// subagent-card
// ---------------------------------------------------------------------------

/// Returns the `agent_type` of an event with the name `event`, if it is not
/// empty. An internal agent of Claude Code can have an empty one.
fn subagent_type<'a>(v: &'a Value, event: &str) -> Option<&'a str> {
    if v.get("hook_event_name").as_str() != Some(event) {
        return None;
    }
    v.get("agent_type").as_str().filter(|t| !t.is_empty())
}

/// The flags of `subagent-card` and `return-state` (design 0.8.2, D105). With
/// no flag, the hooks act as in 0.8.1: the 4 states of 0.8.1, for each agent.
#[derive(Default)]
pub struct CardOpts {
    /// The return states. 4 `--state` flags give 4 lines, and one empty
    /// `--state` turns the states off. Any other set of flags gives the states
    /// of 0.8.1.
    pub states: States,
    /// One `--agent <type>` for each agent that gets the card and the check. No
    /// flag: each agent.
    pub agents: Vec<String>,
}

impl CardOpts {
    fn parse(args: &[String]) -> Self {
        let lines = flag_values(args, "--state");
        let states = match lines.as_slice() {
            [""] => States::Off,
            [_, _, _, _] if lines.iter().all(|l| !l.is_empty()) => {
                let owned: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
                States::of(Some(&owned))
            }
            _ => States::Default,
        };
        CardOpts {
            states,
            agents: flag_values(args, "--agent")
                .into_iter()
                .filter(|a| !a.is_empty())
                .map(str::to_string)
                .collect(),
        }
    }

    /// True if a subagent of the type `agent_type` gets the card and the check.
    fn takes(&self, agent_type: &str) -> bool {
        self.agents.is_empty() || self.agents.iter().any(|a| a == "*" || a == agent_type)
    }
}

/// Handles one SubagentStart event. It returns the JSON that adds the card to
/// the context of the subagent. The event cannot block.
pub fn subagent_card(input: &str, opts: &CardOpts) -> Option<String> {
    let v = json::parse(input).ok()?;
    let agent_type = subagent_type(&v, "SubagentStart").filter(|t| opts.takes(t))?;
    let card = harness_text::card_with(agent_type, &opts.states);
    Some(output("SubagentStart", "additionalContext", &card))
}

// ---------------------------------------------------------------------------
// return-state
// ---------------------------------------------------------------------------

/// The tool with which a subagent can give its report. Its `message` input is
/// then the report, and `last_assistant_message` is only the text after the
/// call.
const HANDBACK: &str = "SubagentHandback";

/// True if the last line of a report that is not empty is one of the lines in
/// `states`. The white space, `*` and `` ` `` at the 2 ends of the line do not
/// count.
fn ends_with_state(report: &str, states: [&str; 4]) -> bool {
    report
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim_matches(|c: char| c.is_whitespace() || c == '*' || c == '`'))
        .is_some_and(|l| states.contains(&l))
}

/// Returns the `message` of the last handback call of a transcript line. The
/// caller reads the lines from the last one. `text_after` becomes `true` for an
/// assistant text that is not empty, so it tells if a text follows the call.
fn line_handback(line: &[u8], text_after: &Cell<bool>) -> Option<String> {
    if !contains(line, HANDBACK.as_bytes()) && (text_after.get() || !contains(line, br#""text""#)) {
        return None;
    }
    let v = json::parse(std::str::from_utf8(line).ok()?).ok()?;
    if v.get("type").as_str() != Some("assistant") {
        return None;
    }
    for b in v.get("message").get("content").as_arr().iter().rev() {
        match b.get("type").as_str() {
            Some("text") if b.get("text").as_str().is_some_and(|t| !t.trim().is_empty()) => {
                text_after.set(true);
            }
            Some("tool_use") if b.get("name").as_str() == Some(HANDBACK) => {
                if let Some(message) = b.get("input").get("message").as_str() {
                    return Some(message.to_string());
                }
            }
            _ => {}
        }
    }
    None
}

/// Handles one SubagentStop event. It returns the JSON that gives the subagent
/// one more instruction, if its report has no state line. It blocks only when
/// `stop_hook_active` is `false`, so a subagent gets one more request at most.
/// An input with no such key never blocks. It stores nothing.
pub fn return_state(input: &str, opts: &CardOpts) -> Option<String> {
    let v = json::parse(input).ok()?;
    subagent_type(&v, "SubagentStop").filter(|t| opts.takes(t))?;
    if v.get("stop_hook_active") != &Value::Bool(false) {
        return None;
    }
    // With the states off, the harness writes no entry. A command that has the
    // flag anyway asks for nothing.
    let states = opts.states.lines()?;
    let reason = opts.states.reason()?;
    let text_after = Cell::new(false);
    let sent = v
        .get("agent_transcript_path")
        .as_str()
        .filter(|p| !p.is_empty())
        .and_then(|p| scan_back(Path::new(p), |line| line_handback(line, &text_after)));
    let last = v.get("last_assistant_message").as_str();
    let has_state = match &sent {
        // A text after the call is a later report, if it has a state line.
        // Else the message of the call stays the report.
        Some(message) => {
            ends_with_state(message, states)
                || (text_after.get() && last.is_some_and(|l| ends_with_state(l, states)))
        }
        None => ends_with_state(last?, states),
    };
    if has_state {
        return None;
    }
    Some(
        Obj::new()
            .str("decision", "block")
            .str("reason", &reason)
            .end(),
    )
}

// ---------------------------------------------------------------------------
// fix-limit
// ---------------------------------------------------------------------------

/// The flags of `fix-limit`. A limit of 0 turns the hook off.
#[derive(Default)]
pub struct FixOpts {
    pub limit: u64,
    /// One `--intent <dir>` for each folder of the `intent` layer, from the
    /// repository root. An edit below one of them is no fix.
    pub intent: Vec<String>,
    /// The line of the state "blocked" (design 0.8.2, D105): the value of
    /// `--blocked`. `None`: no flag, so the line of 0.8.1. An empty value: the
    /// states are off, and the message has no last sentence.
    pub blocked: Option<String>,
}

impl FixOpts {
    fn parse(args: &[String]) -> Self {
        FixOpts {
            limit: flag_value(args, "--limit")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
            intent: flag_values(args, "--intent")
                .into_iter()
                .map(str::to_string)
                .collect(),
            blocked: flag_value(args, "--blocked").map(str::to_string),
        }
    }

    /// The message at the limit: the 3 sentences, and the sentence on the state
    /// "blocked" if the states are on.
    fn message(&self) -> String {
        let mut text = MSG_FIX_LIMIT.replace("{n}", &self.limit.to_string());
        let blocked = self
            .blocked
            .as_deref()
            .unwrap_or(harness_text::DEFAULT_STATES[3]);
        if !blocked.is_empty() {
            text += &format!(" A subagent ends its report with `{blocked}`.");
        }
        text
    }
}

const MSG_FIX_LIMIT: &str = "spec-dna fix limit: this command failed after {n} fixes. Stop the fixes of this problem. Tell the person the command, the cause that each fix assumed, the error now, and the next step that you propose.";

/// The first 8 bytes of SHA-256 of the session id and the command, in
/// hexadecimal. Each run of white space of the command counts as one space.
/// The session id is the salt. The state holds this hash and no command text
/// (ADR 0004, amendment of 2026-11-25).
fn command_hash(session: &str, command: &str) -> String {
    let mut text = String::with_capacity(command.len());
    let mut space = false;
    for ch in command.chars() {
        if !ch.is_whitespace() {
            text.push(ch);
        } else if !space {
            text.push(' ');
        }
        space = ch.is_whitespace();
    }
    let mut sha = Sha256::new();
    sha.update(session);
    sha.update([0]);
    sha.update(text);
    sha.finalize()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// True if the edit of `file` is below one of the `--intent` folders of the
/// project. For a path that the hook cannot resolve, it is false, so the edit
/// counts.
fn below_intent(v: &Value, opts: &FixOpts, project: Option<&Path>, file: &str) -> bool {
    let cwd = v.get("cwd").as_str().filter(|c| !c.is_empty());
    let root = project
        .and_then(Path::to_str)
        .filter(|p| !p.is_empty())
        .or(cwd);
    let Some((_, rel)) = root
        .zip(plain_path(cwd, file))
        .and_then(|(r, f)| relative_to(r, &f))
    else {
        return false;
    };
    opts.intent
        .iter()
        .any(|d| below(d.trim_end_matches('/'), &rel).is_some())
}

/// The path of an edit for `relative_to`. A relative path starts at the `cwd`
/// of the event. For a path with a `.` or `..` segment, the system resolves the
/// folder of the file, because a rule on the text gives another folder for a
/// `..` after a link. It returns `None` for a folder that it cannot resolve.
fn plain_path(cwd: Option<&str>, file: &str) -> Option<String> {
    let mut file = slashes(file);
    if !is_absolute(&file) {
        file = format!("{}/{file}", slashes(cwd?).trim_end_matches('/'));
    }
    // A relative `cwd` names no folder: the system would take it from the folder
    // of this process.
    if !is_absolute(&file) {
        return None;
    }
    if !file.split('/').any(|s| s == "." || s == "..") {
        return Some(file);
    }
    let path = Path::new(&file);
    let folder = fs::canonicalize(path.parent()?).ok()?;
    Some(slashes(&folder.join(path.file_name()?).to_string_lossy()))
}

/// A path in `dir` for a short-lived file. No other call that runs now has it.
fn temp_path(dir: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(".tmp-{}-{n}", std::process::id()))
}

/// Creates a file that is not there. It never writes through a symlink.
fn create_file(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

/// True if `dir` is a folder, and no symlink, that the user of this process
/// owns. The temporary directory can be a shared one, where another user can
/// make the folder first.
fn own_dir(dir: &Path) -> bool {
    fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && same_owner(dir, &m))
}

/// std gives no id of the user. A new file has the user of the process as its
/// owner, so the owner of a new file in the folder is the test.
#[cfg(unix)]
fn same_owner(dir: &Path, meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    let probe = temp_path(dir);
    let Ok(file) = create_file(&probe) else {
        return false;
    };
    let same = file.metadata().is_ok_and(|m| m.uid() == meta.uid());
    let _ = fs::remove_file(&probe);
    same
}

#[cfg(not(unix))]
fn same_owner(_dir: &Path, _meta: &fs::Metadata) -> bool {
    true
}

/// Makes the state folder of `fix-limit`, if it is not there. It returns `None`
/// for a folder that the hook must not use. Then the hook keeps no state there
/// and changes no other file. The owner test of `own_dir` makes and removes one
/// empty file in a real folder.
fn state_folder(dir: &Path) -> Option<()> {
    fs::create_dir_all(dir).ok()?;
    own_dir(dir).then_some(())
}

/// Puts a new file with `text` at `path` in one step. A reader sees the old
/// file or the new one. The rename replaces a symlink at `path`, and does not
/// write to its target.
fn replace_file(dir: &Path, path: &Path, text: &str) -> Option<()> {
    let temp = temp_path(dir);
    let done = create_file(&temp)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .and_then(|()| fs::rename(&temp, path));
    if done.is_err() {
        let _ = fs::remove_file(&temp);
    }
    done.ok()
}

/// The file that says that the message of a count is out.
fn said_file(count: &Path) -> PathBuf {
    let mut name = count.as_os_str().to_owned();
    name.push(".said");
    PathBuf::from(name)
}

/// Takes the one message of a count. `create_new` gives the file of the message
/// to one call only. A pass of the command can delete the count at the same
/// time. So the call then looks for the count. If it is gone, the call removes
/// its file and prints nothing: the problem ended, and a call that removes the
/// file must not speak, because another call can then create it again.
///
/// A pass removes the count first and this file second. So if the look is
/// before the first removal, the pass removes the file. If the look is after it,
/// the call finds no count and removes the file, unless another call started a
/// new count in between (`docs/harness.md` lists this case). The look rests on a
/// rule of `rename`: no lookup misses a path while a new file replaces it. So
/// with no pass, the count is there, and no call removes the file of a message.
fn claim(count: &Path, step: &mut dyn FnMut(&'static str)) -> bool {
    let said = said_file(count);
    step("claim");
    if create_file(&said).is_err() {
        return false;
    }
    step("look");
    if !fs::symlink_metadata(count).is_err_and(|e| e.kind() == ErrorKind::NotFound) {
        return true;
    }
    step("withdraw");
    let _ = fs::remove_file(said);
    false
}

/// Handles one event of `Bash`, `Edit` or `Write`. A failed fix is a failure
/// of a command after the same agent made an edit since its last failure. At
/// the limit, the hook returns the JSON that tells the agent to stop, once for
/// each command. It cannot block.
///
/// `state_dir` holds one file for each count, one for the edit mark of each
/// agent and one for each message. The names are `<session>.<agent>.<hash>`,
/// `<session>.<agent>.edit` and `<session>.<agent>.<hash>.said`. A count file
/// holds a number, and the other files are empty.
pub fn fix_limit(
    input: &str,
    opts: &FixOpts,
    project: Option<&Path>,
    state_dir: &Path,
) -> Option<String> {
    fix_limit_steps(input, opts, project, state_dir, &mut |_| {})
}

/// `fix_limit`, with a call of `step` before each file step on a count, its
/// message file and the edit mark of a failure. A unit test holds a call
/// there, so it can run calls at the same time in a given order.
fn fix_limit_steps(
    input: &str,
    opts: &FixOpts,
    project: Option<&Path>,
    state_dir: &Path,
    step: &mut dyn FnMut(&'static str),
) -> Option<String> {
    if opts.limit == 0 {
        return None;
    }
    let v = json::parse(input).ok()?;
    let session = v.get("session_id").as_str().filter(|s| valid_id(s))?;
    let agent = match v.get("agent_id") {
        Value::Null => "main",
        Value::Str(a) if a.is_empty() => "main",
        Value::Str(a) if valid_id(a) => a,
        _ => return None,
    };
    let mark = state_dir.join(format!("{session}.{agent}.edit"));
    let count_file = || {
        let command = v.get("tool_input").get("command").as_str()?;
        let hash = command_hash(session, command);
        Some(state_dir.join(format!("{session}.{agent}.{hash}")))
    };
    let event = v.get("hook_event_name").as_str()?;
    match (event, v.get("tool_name").as_str()?) {
        ("PostToolUseFailure", "Bash") => {
            // An abort, not an error of the tool: it tells nothing about a fix.
            if v.get("is_interrupt") == &Value::Bool(true) {
                return None;
            }
            let path = count_file()?;
            state_folder(state_dir)?;
            remove_stale(state_dir);
            // Each failure uses up the mark, so one edit counts once.
            step("mark");
            let edited = fs::remove_file(&mark).is_ok();
            step("read");
            let old = fs::read_to_string(&path)
                .ok()
                .and_then(|t| t.parse::<u64>().ok());
            let count = match old {
                None => 0,
                Some(n) if edited => n.saturating_add(1),
                Some(_) => return None,
            };
            step("write");
            replace_file(state_dir, &path, &count.to_string())?;
            if count != opts.limit {
                return None;
            }
            // Calls at the same time can read the same count. One call speaks.
            if !claim(&path, step) {
                return None;
            }
            Some(output(
                "PostToolUseFailure",
                "additionalContext",
                &opts.message(),
            ))
        }
        ("PostToolUse", "Bash") => {
            let path = count_file()?;
            // Most calls pass with no count, and then the folder needs no test.
            step("pass look");
            if fs::symlink_metadata(&path).is_ok() && own_dir(state_dir) {
                // The count goes first: see `claim`.
                step("pass count");
                let _ = fs::remove_file(&path);
                step("pass said");
                let _ = fs::remove_file(said_file(&path));
            }
            None
        }
        ("PostToolUse", "Edit" | "Write") => {
            let file = v.get("tool_input").get("file_path").as_str()?;
            if !below_intent(&v, opts, project, file) {
                state_folder(state_dir)?;
                remove_stale(state_dir);
                // A mark that is there already is the same mark.
                let _ = create_file(&mark);
            }
            None
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// fanout-cap
// ---------------------------------------------------------------------------

/// Handles one PreToolUse event of the `Workflow` tool. It returns the JSON to
/// print when the run needs the approval of the user. `env_cap` is the value of
/// `SPEC_DNA_FANOUT_CAP`, and `project` is `CLAUDE_PROJECT_DIR`.
pub fn fanout(
    input: &str,
    cap_flag: Option<u64>,
    env_cap: Option<&str>,
    project: Option<&Path>,
) -> Option<String> {
    let cap = env_cap
        .and_then(|v| v.trim().parse().ok())
        .or(cap_flag)
        .unwrap_or(DEFAULT_CAP);
    if cap == 0 {
        return None;
    }
    let v = json::parse(input).ok()?;
    let script = read_script(&v, project)?;
    let found = bound(&script)?;
    let reason = match found.total {
        None => format!(
            "spec-dna fan-out cap: line {} can start agents without a limit: a loop over a list that the run makes, a loop without a number limit, a recursive call or a nested workflow. Limit the loop, for example with .slice(0, {cap}). Or approve this run.",
            found.line
        ),
        Some(n) if n > cap => format!(
            "spec-dna fan-out cap: this workflow can start {n} agents, more than the cap of {cap}. Approve it only if you need the extra agents. To change the cap, start Claude Code with SPEC_DNA_FANOUT_CAP=<n>."
        ),
        Some(_) => return None,
    };
    let inner = Obj::new()
        .str("hookEventName", "PreToolUse")
        .str("permissionDecision", "ask")
        .str("permissionDecisionReason", &reason)
        .end();
    Some(Obj::new().raw("hookSpecificOutput", &inner).end())
}

/// Finds the script text of a Workflow call: the inline script, a script file
/// relative to `cwd`, or a named script of the project.
fn read_script(v: &Value, project: Option<&Path>) -> Option<String> {
    let tool = v.get("tool_input");
    let cwd = v.get("cwd").as_str().map(PathBuf::from);
    if let Some(s) = tool.get("script").as_str().filter(|s| !s.is_empty()) {
        return Some(s.to_string());
    }
    if let Some(p) = tool.get("scriptPath").as_str().filter(|s| !s.is_empty()) {
        return read_limited(&cwd.unwrap_or_default().join(p));
    }
    let name = tool.get("name").as_str()?;
    if name.is_empty() || name.contains(['/', '\\']) || name.contains("..") {
        return None;
    }
    let root = project.map(Path::to_path_buf).or(cwd)?;
    let dir = root.join(".claude").join("workflows");
    ["js", "mjs"]
        .iter()
        .find_map(|ext| read_limited(&dir.join(format!("{name}.{ext}"))))
}

fn read_limited(path: &Path) -> Option<String> {
    let mut raw = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_INPUT)
        .read_to_end(&mut raw)
        .ok()?;
    String::from_utf8(raw).ok()
}

/// A count of agents. `None` means that the count has no limit.
type Count = Option<u64>;

fn mul(a: Count, b: Count) -> Count {
    match (a, b) {
        (Some(0), _) | (_, Some(0)) => Some(0),
        (Some(x), Some(y)) => Some(x.saturating_mul(y)),
        _ => None,
    }
}

fn add(a: Count, b: Count) -> Count {
    Some(a?.saturating_add(b?))
}

/// The upper limit of the agents of a script.
#[derive(Debug, PartialEq)]
pub struct Bound {
    pub total: Count,
    /// The line of the first call site with no limit. It is 0 if there is none.
    pub line: usize,
}

/// Returns the upper limit of the agents that a script starts. It returns
/// `None` if the script cannot be read: then the caller allows the run.
pub fn bound(script: &str) -> Option<Bound> {
    let b = blank(script.as_bytes())?;
    let pair = pair_brackets(&b)?;
    let mut s = Scan {
        b: &b,
        pair,
        toks: Vec::new(),
        consts: HashMap::new(),
        funcs: Vec::new(),
        loops: Vec::new(),
        sites: Vec::new(),
        memo: Vec::new(),
    };
    s.toks = s.tokens();
    s.collect_declarations();
    s.collect_loops_and_sites();
    s.memo = vec![None; s.funcs.len()];
    let mut total = Some(0);
    let mut line = 0;
    for i in 0..s.sites.len() {
        let (pos, base) = s.sites[i];
        let n = s.count_at(pos, base, &mut Vec::new());
        if n.is_none() && line == 0 {
            line = 1 + b[..pos].iter().filter(|&&c| c == b'\n').count();
        }
        total = add(total, n);
    }
    Some(Bound { total, line })
}

/// Replaces comments, strings and the text of templates with spaces. It keeps
/// each newline and each offset. The code inside `${ }` stays. A regular
/// expression literal is not known: a quote in it can unbalance the brackets,
/// and then the script is allowed.
fn blank(src: &[u8]) -> Option<Vec<u8>> {
    let mut out = src.to_vec();
    let mut i = 0;
    blank_code(src, &mut out, &mut i, 0, false)?;
    Some(out)
}

fn put_blank(out: &mut [u8], i: usize) {
    if out[i] != b'\n' {
        out[i] = b' ';
    }
}

/// Blanks the code from `*i`. In a template (`in_tpl`), it stops after the `}`
/// that closes the `${`.
fn blank_code(src: &[u8], out: &mut [u8], i: &mut usize, depth: u32, in_tpl: bool) -> Option<()> {
    if depth > 32 {
        return None;
    }
    let n = src.len();
    let mut braces = 0usize;
    while *i < n {
        let c = src[*i];
        let next = src.get(*i + 1).copied();
        match c {
            b'/' if next == Some(b'/') => {
                while *i < n && src[*i] != b'\n' {
                    put_blank(out, *i);
                    *i += 1;
                }
            }
            b'/' if next == Some(b'*') => {
                put_blank(out, *i);
                put_blank(out, *i + 1);
                *i += 2;
                while *i < n && !(src[*i] == b'*' && src.get(*i + 1) == Some(&b'/')) {
                    put_blank(out, *i);
                    *i += 1;
                }
                for _ in 0..2 {
                    if *i < n {
                        put_blank(out, *i);
                        *i += 1;
                    }
                }
            }
            b'\'' | b'"' => {
                put_blank(out, *i);
                *i += 1;
                // An unterminated string ends at the end of the line.
                while *i < n && src[*i] != c && src[*i] != b'\n' {
                    if src[*i] == b'\\' && *i + 1 < n {
                        put_blank(out, *i);
                        *i += 1;
                    }
                    put_blank(out, *i);
                    *i += 1;
                }
                if *i < n && src[*i] == c {
                    put_blank(out, *i);
                    *i += 1;
                }
            }
            b'`' => {
                put_blank(out, *i);
                *i += 1;
                loop {
                    if *i >= n {
                        return None;
                    }
                    match src[*i] {
                        b'`' => {
                            put_blank(out, *i);
                            *i += 1;
                            break;
                        }
                        b'\\' if *i + 1 < n => {
                            put_blank(out, *i);
                            put_blank(out, *i + 1);
                            *i += 2;
                        }
                        b'$' if src.get(*i + 1) == Some(&b'{') => {
                            put_blank(out, *i);
                            put_blank(out, *i + 1);
                            *i += 2;
                            blank_code(src, out, i, depth + 1, true)?;
                        }
                        _ => {
                            put_blank(out, *i);
                            *i += 1;
                        }
                    }
                }
            }
            b'{' => {
                braces += 1;
                *i += 1;
            }
            b'}' => {
                if in_tpl && braces == 0 {
                    put_blank(out, *i);
                    *i += 1;
                    return Some(());
                }
                braces = braces.saturating_sub(1);
                *i += 1;
            }
            _ => *i += 1,
        }
    }
    if in_tpl { None } else { Some(()) }
}

const NONE: usize = usize::MAX;

/// Matches the brackets. For each bracket, the result has the index of its
/// partner. It returns `None` if the brackets are not balanced.
fn pair_brackets(b: &[u8]) -> Option<Vec<usize>> {
    let mut pair = vec![NONE; b.len()];
    let mut stack: Vec<usize> = Vec::new();
    for (i, &c) in b.iter().enumerate() {
        match c {
            b'(' | b'[' | b'{' => stack.push(i),
            b')' | b']' | b'}' => {
                let o = stack.pop()?;
                let want = match b[o] {
                    b'(' => b')',
                    b'[' => b']',
                    _ => b'}',
                };
                if c != want {
                    return None;
                }
                pair[o] = i;
                pair[i] = o;
            }
            _ => {}
        }
    }
    stack.is_empty().then_some(pair)
}

fn is_ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r')
}

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$') || c >= 0x80
}

/// A loop: the span of the code that it repeats, and the repeat count.
struct Loop {
    start: usize,
    end: usize,
    size: Count,
}

/// A function with a name, and the span of its body.
struct Func<'a> {
    name: &'a [u8],
    /// The offset of the name in the declaration.
    decl: usize,
    start: usize,
    end: usize,
}

struct Scan<'a> {
    /// The blanked script.
    b: &'a [u8],
    pair: Vec<usize>,
    /// The identifiers of the script: start and end.
    toks: Vec<(usize, usize)>,
    /// The size of the array literal of each variable. `None`: no limit.
    consts: HashMap<&'a [u8], Count>,
    funcs: Vec<Func<'a>>,
    loops: Vec<Loop>,
    /// A call site of `agent(` (base 1) or of `workflow(` (no limit).
    sites: Vec<(usize, Count)>,
    /// The call count of each function, when known.
    memo: Vec<Option<Count>>,
}

const ITERATORS: [&[u8]; 8] = [
    b"reduce", b"filter", b"map", b"every", b"flatMap", b"some", b"forEach", b"find",
];

impl<'a> Scan<'a> {
    fn skip_ws(&self, mut i: usize) -> usize {
        while i < self.b.len() && is_ws(self.b[i]) {
            i += 1;
        }
        i
    }

    /// Returns the end of the text before `p`, without the spaces at its end.
    fn skip_ws_back(&self, mut p: usize) -> usize {
        while p > 0 && is_ws(self.b[p - 1]) {
            p -= 1;
        }
        p
    }

    /// Returns the end of the identifier that starts at `i`.
    fn ident_end(&self, mut i: usize) -> usize {
        while i < self.b.len() && is_ident(self.b[i]) {
            i += 1;
        }
        i
    }

    /// Returns the identifier at `i` (after spaces) and its end.
    fn ident_after(&self, i: usize) -> Option<(&'a [u8], usize)> {
        let s = self.skip_ws(i);
        let e = self.ident_end(s);
        (e > s).then(|| (&self.b[s..e], e))
    }

    /// Returns the offset of a `(` that follows `i`, after spaces.
    fn paren_after(&self, i: usize) -> Option<usize> {
        let p = self.skip_ws(i);
        (self.b.get(p) == Some(&b'(')).then_some(p)
    }

    /// Returns the identifiers of the script, each with its offset.
    fn tokens(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.b.len() {
            if is_ident(self.b[i]) {
                let e = self.ident_end(i);
                // A number is not an identifier.
                if !self.b[i].is_ascii_digit() {
                    out.push((i, e));
                }
                i = e;
            } else {
                i += 1;
            }
        }
        out
    }

    /// Splits the content of a bracket pair at the commas of its top level.
    /// Each part is trimmed. A trailing comma gives no part.
    fn args(&self, open: usize) -> Vec<(usize, usize)> {
        let close = self.pair[open];
        let mut out = Vec::new();
        let mut start = open + 1;
        let mut i = open + 1;
        while i < close {
            match self.b[i] {
                b'(' | b'[' | b'{' => i = self.pair[i],
                b',' => {
                    out.push(self.trim(start, i));
                    start = i + 1;
                }
                _ => {}
            }
            i += 1;
        }
        let last = self.trim(start, close);
        if last.0 < last.1 {
            out.push(last);
        }
        out
    }

    fn trim(&self, s: usize, e: usize) -> (usize, usize) {
        let s = self.skip_ws(s).min(e);
        (s, self.skip_ws_back(e).max(s))
    }

    /// Returns the value and the end of a decimal number at `i`.
    fn number(&self, i: usize) -> Option<(u64, usize)> {
        let mut k = i;
        let mut n: u64 = 0;
        while k < self.b.len() && self.b[k].is_ascii_digit() {
            n = n
                .saturating_mul(10)
                .saturating_add((self.b[k] - b'0') as u64);
            k += 1;
        }
        let ok = k > i && !self.b.get(k).is_some_and(|&c| is_ident(c) || c == b'.');
        ok.then_some((n, k))
    }

    /// Returns the end of a statement that starts at `i`: a `;`, a closing
    /// bracket, a comma (if `comma`), or a line end that does not go on.
    fn stmt_end(&self, mut i: usize, comma: bool) -> usize {
        let n = self.b.len();
        while i < n {
            match self.b[i] {
                b'(' | b'[' | b'{' => i = self.pair[i],
                b')' | b']' | b'}' | b';' => return i,
                b',' if comma => return i,
                b'\n' => {
                    let j = self.skip_ws(i);
                    let before = self.skip_ws_back(i);
                    let goes_on = j < n
                        && (b".?:+-*/%&|^<>=,([".contains(&self.b[j])
                            || self.b[j..].starts_with(b"else"));
                    let open_end = before > 0 && b"=>+-*/%&|^?:,.!<~".contains(&self.b[before - 1]);
                    if j >= n || !(goes_on || open_end) {
                        return i;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        n
    }

    /// Returns the span of the body of a loop or of a function that starts at
    /// `i`: a block, or one statement.
    fn body(&self, i: usize, comma: bool) -> (usize, usize) {
        let s = self.skip_ws(i);
        if self.b.get(s) == Some(&b'{') {
            (s, self.pair[s])
        } else {
            (s, self.stmt_end(s, comma))
        }
    }

    // ----- declarations (first pass) -----

    /// Reads the variables with an array literal, and the named functions.
    fn collect_declarations(&mut self) {
        let b = self.b;
        for k in 0..self.toks.len() {
            let (s, e) = self.toks[k];
            match &b[s..e] {
                b"function" => {
                    let mut p = self.skip_ws(e);
                    if b.get(p) == Some(&b'*') {
                        p = self.skip_ws(p + 1);
                    }
                    let pe = self.ident_end(p);
                    if pe > p {
                        self.add_function(&b[p..pe], p, pe);
                    }
                }
                b"const" | b"let" | b"var" => self.declaration(e),
                _ => {}
            }
        }
    }

    /// Reads `function name (...) { ... }`; `from` is the end of the name.
    fn add_function(&mut self, name: &'a [u8], decl: usize, from: usize) {
        if let Some(open) = self.paren_after(from) {
            let body = self.skip_ws(self.pair[open] + 1);
            if self.b.get(body) == Some(&b'{') {
                self.funcs.push(Func {
                    name,
                    decl,
                    start: body,
                    end: self.pair[body],
                });
            }
        }
    }

    /// Reads `const|let|var name = ...` after the keyword that ends at `e`.
    fn declaration(&mut self, e: usize) {
        let Some((name, after)) = self.ident_after(e) else {
            return;
        };
        let decl = after - name.len();
        let eq = self.skip_ws(after);
        if self.b.get(eq) != Some(&b'=') || matches!(self.b.get(eq + 1), Some(b'=' | b'>')) {
            return;
        }
        let v = self.skip_ws(eq + 1);
        let size = if self.b.get(v) == Some(&b'[') && self.literal_ends(self.pair[v] + 1) {
            self.literal_len(v)
        } else {
            None
        };
        // A name with two declarations takes the larger size.
        let known = self.consts.get(name).copied();
        self.consts.insert(
            name,
            match known {
                None => size,
                Some(old) => old.zip(size).map(|(x, y)| x.max(y)),
            },
        );
        // An arrow function, or a function expression, with a name.
        let mut p = v;
        if let Some((_, a)) = self.ident_after(p).filter(|(w, _)| *w == b"async") {
            p = a;
        }
        let p = self.skip_ws(p);
        if self.b[p..].starts_with(b"function") && !self.b.get(p + 8).is_some_and(|&c| is_ident(c))
        {
            let mut q = self.skip_ws(p + 8);
            if self.b.get(q) == Some(&b'*') {
                q = self.skip_ws(q + 1);
            }
            // The function can have its own name.
            q = self.ident_end(q);
            self.add_function(name, decl, q);
            return;
        }
        let params_end = if self.b.get(p) == Some(&b'(') {
            self.pair[p] + 1
        } else {
            self.ident_end(p)
        };
        if params_end == p {
            return;
        }
        let arrow = self.skip_ws(params_end);
        if self.b[arrow..].starts_with(b"=>") {
            let (start, end) = self.body(arrow + 2, true);
            self.funcs.push(Func {
                name,
                decl,
                start,
                end,
            });
        }
    }

    /// Tests whether a literal that ends before `i` is the whole value of a
    /// declaration: a `;`, a comma, or a new statement follows it.
    fn literal_ends(&self, i: usize) -> bool {
        let j = self.skip_ws(i);
        if j >= self.b.len() || matches!(self.b[j], b';' | b',' | b'}') {
            return true;
        }
        self.b[i..j].contains(&b'\n') && !b".([?+-*/%&|^<>=:".contains(&self.b[j])
    }

    // ----- sizes -----

    /// Returns the count of the elements of an array literal that starts at
    /// `open`.
    fn literal_len(&self, open: usize) -> Count {
        let args = self.args(open);
        if args.iter().any(|&(s, e)| self.b[s..e].starts_with(b"...")) {
            return None;
        }
        Some(args.len() as u64)
    }

    /// Returns the size of the expression in `s..e`.
    fn size(&self, s: usize, e: usize, depth: u32) -> Count {
        let (s, e) = self.trim(s, e);
        if s >= e || depth > 32 {
            return None;
        }
        let last = e - 1;
        if self.b[s] == b'[' && self.pair[s] == last {
            return self.literal_len(s);
        }
        if self.b[s..e].iter().all(|&c| is_ident(c)) {
            return self.consts.get(&self.b[s..e]).copied().flatten();
        }
        if self.b[last] != b')' || self.pair[last] == NONE || self.pair[last] < s {
            return None;
        }
        let open = self.pair[last];
        let name_end = self.skip_ws_back(open);
        let mut name_start = name_end;
        while name_start > s && is_ident(self.b[name_start - 1]) {
            name_start -= 1;
        }
        let name = &self.b[name_start..name_end];
        let dot = self.skip_ws_back(name_start);
        if dot > s && self.b[dot - 1] == b'.' {
            let mut recv_end = dot - 1;
            if recv_end > s && self.b[recv_end - 1] == b'?' {
                recv_end -= 1;
            }
            let recv = |this: &Self| this.size(s, recv_end, depth + 1);
            return match name {
                b"filter" | b"sort" | b"map" | b"reverse" => recv(self),
                b"slice" => {
                    let args = self.args(open);
                    let num = |k: usize| args.get(k).and_then(|&(a, b)| self.exact_number(a, b));
                    match args.len() {
                        0 => recv(self),
                        1 => Some(recv(self)?.saturating_sub(num(0)?)),
                        2 => Some(num(1)?.saturating_sub(num(0)?)),
                        _ => None,
                    }
                }
                b"from" if self.is_array(s, recv_end) => self.array_from_size(open),
                _ => None,
            };
        }
        None
    }

    fn is_array(&self, s: usize, e: usize) -> bool {
        &self.b[s..e] == b"Array"
    }

    fn exact_number(&self, s: usize, e: usize) -> Option<u64> {
        self.number(s).filter(|&(_, k)| k == e).map(|(n, _)| n)
    }

    /// Returns the size of the first argument of `Array.from(` at `open`:
    /// `{ length: N }` gives N.
    fn array_from_size(&self, open: usize) -> Count {
        let &(s, e) = self.args(open).first()?;
        if self.b[s] == b'{' && self.pair[s] == e - 1 {
            for (a, b) in self.args(s) {
                let Some((key, key_end)) = self.ident_after(a) else {
                    continue;
                };
                let colon = self.skip_ws(key_end);
                if key == b"length" && self.b.get(colon) == Some(&b':') {
                    let (v, ve) = self.trim(colon + 1, b);
                    return self.exact_number(v, ve);
                }
            }
            return None;
        }
        self.size(s, e, 1)
    }

    /// Returns the span of the receiver of a method whose `.` is at `dot`.
    fn receiver(&self, dot: usize) -> (usize, usize) {
        let mut end = self.skip_ws_back(dot);
        if end > 0 && self.b[end - 1] == b'?' {
            end -= 1;
        }
        let mut start = end;
        let mut p = end;
        loop {
            let mut q = self.skip_ws_back(p);
            let mut got = false;
            while q > 0 && matches!(self.b[q - 1], b')' | b']') && self.pair[q - 1] != NONE {
                q = self.pair[q - 1];
                got = true;
            }
            let ie = q;
            while q > 0 && is_ident(self.b[q - 1]) {
                q -= 1;
            }
            if q < ie {
                got = true;
            }
            if !got {
                return (start, end);
            }
            start = q;
            let mut d = self.skip_ws_back(q);
            if d > 0 && self.b[d - 1] == b'.' {
                d -= 1;
                if d > 0 && self.b[d - 1] == b'?' {
                    d -= 1;
                }
                p = d;
            } else {
                return (start, end);
            }
        }
    }

    // ----- loops and call sites (second pass) -----

    fn collect_loops_and_sites(&mut self) {
        let mut consumed: HashSet<usize> = HashSet::new();
        for k in 0..self.toks.len() {
            let (s, e) = self.toks[k];
            let word = &self.b[s..e];
            let after_dot = self.b[..self.skip_ws_back(s)].last() == Some(&b'.');
            if after_dot {
                if ITERATORS.contains(&word) {
                    self.iterator_method(s, e);
                }
                continue;
            }
            let plain = s == 0 || self.b[s - 1] != b'.';
            match word {
                b"agent" if plain && self.paren_after(e).is_some() => {
                    self.sites.push((s, Some(1)));
                }
                b"workflow" if plain && self.paren_after(e).is_some() => {
                    self.sites.push((s, None));
                }
                b"for" => self.for_loop(e),
                b"while" if !consumed.contains(&s) => {
                    if let Some(open) = self.paren_after(e) {
                        let size = self.cond_bound(open);
                        let (start, end) = self.body(self.pair[open] + 1, false);
                        self.loops.push(Loop { start, end, size });
                    }
                }
                b"do" => self.do_while(e, &mut consumed),
                b"pipeline" if plain => self.pipeline(e),
                b"Array" => self.array_from(e),
                _ => {}
            }
        }
    }

    /// `x.map(...)` and its relatives: the arguments repeat for each element.
    fn iterator_method(&mut self, s: usize, e: usize) {
        let Some(open) = self.paren_after(e) else {
            return;
        };
        let dot = self.skip_ws_back(s) - 1;
        let (start, end) = self.receiver(dot);
        let size = self.size(start, end, 0);
        self.loops.push(Loop {
            start: open,
            end: self.pair[open],
            size,
        });
    }

    /// `for (...) body`, `for await (...) body`.
    fn for_loop(&mut self, e: usize) {
        let mut p = e;
        if let Some((_, a)) = self.ident_after(p).filter(|(w, _)| *w == b"await") {
            p = a;
        }
        let Some(open) = self.paren_after(p) else {
            return;
        };
        let close = self.pair[open];
        let mut semis = Vec::new();
        let mut keyword = None;
        let mut i = open + 1;
        while i < close {
            match self.b[i] {
                b'(' | b'[' | b'{' => i = self.pair[i],
                b';' => semis.push(i),
                c if is_ident(c) && (i == 0 || !is_ident(self.b[i - 1])) => {
                    let w = &self.b[i..self.ident_end(i)];
                    if keyword.is_none() && (w == b"of" || w == b"in") {
                        keyword = Some(i + w.len());
                    }
                }
                _ => {}
            }
            i += 1;
        }
        let size = if semis.len() == 2 {
            self.simple_bound(semis[0] + 1, semis[1])
        } else if let Some(k) = keyword {
            self.size(k, close, 0)
        } else {
            None
        };
        let (start, end) = self.body(close + 1, false);
        self.loops.push(Loop { start, end, size });
    }

    /// `i < N` or `i <= N`, and nothing else.
    fn simple_bound(&self, s: usize, e: usize) -> Count {
        let (s, e) = self.trim(s, e);
        let ie = self.ident_end(s);
        let mut p = self.skip_ws(ie);
        if ie == s || self.b.get(p) != Some(&b'<') {
            return None;
        }
        p += 1;
        let eq = self.b.get(p) == Some(&b'=');
        let (n, k) = self.number(self.skip_ws(p + usize::from(eq)))?;
        (self.skip_ws(k) >= e).then_some(n.saturating_add(u64::from(eq)))
    }

    /// The count of a `while` condition: the first `< N` or `<= N` with a
    /// number.
    fn cond_bound(&self, open: usize) -> Count {
        let close = self.pair[open];
        for i in open + 1..close {
            if self.b[i] != b'<' || self.b[i - 1] == b'<' || self.b.get(i + 1) == Some(&b'<') {
                continue;
            }
            let eq = self.b.get(i + 1) == Some(&b'=');
            if let Some((n, _)) = self.number(self.skip_ws(i + 1 + usize::from(eq))) {
                return Some(n.saturating_add(u64::from(eq)));
            }
        }
        None
    }

    /// `do body while (cond)`; `e` is the end of `do`.
    fn do_while(&mut self, e: usize, consumed: &mut HashSet<usize>) {
        let (start, end) = self.body(e, false);
        // After a block, `end` is its `}`. After a statement, it is a `;`.
        let after = if self.b.get(end).is_some_and(|c| matches!(c, b'}' | b';')) {
            end + 1
        } else {
            end
        };
        let Some((w, a)) = self.ident_after(after) else {
            return;
        };
        let Some(open) = self.paren_after(a).filter(|_| w == b"while") else {
            return;
        };
        consumed.insert(a - 5);
        let size = self.cond_bound(open);
        self.loops.push(Loop { start, end, size });
    }

    /// `pipeline(X, s1, s2, ...)`: each stage repeats for each element of X.
    fn pipeline(&mut self, e: usize) {
        let Some(open) = self.paren_after(e) else {
            return;
        };
        let args = self.args(open);
        let Some(&(xs, xe)) = args.first() else {
            return;
        };
        let size = self.size(xs, xe, 0);
        for &(start, end) in &args[1..] {
            self.loops.push(Loop { start, end, size });
        }
    }

    /// `Array.from(X, fn)`: the function repeats for each element of X.
    fn array_from(&mut self, e: usize) {
        let dot = self.skip_ws(e);
        if self.b.get(dot) != Some(&b'.') {
            return;
        }
        let Some((_, a)) = self.ident_after(dot + 1).filter(|(w, _)| *w == b"from") else {
            return;
        };
        let Some(open) = self.paren_after(a) else {
            return;
        };
        let args = self.args(open);
        if args.len() >= 2 {
            self.loops.push(Loop {
                start: args[0].1,
                end: self.pair[open],
                size: self.array_from_size(open),
            });
        }
    }

    // ----- counts -----

    /// Returns the number of times that the code at `pos` runs, times `base`.
    fn count_at(&mut self, pos: usize, base: Count, visiting: &mut Vec<usize>) -> Count {
        let scope = self
            .funcs
            .iter()
            .enumerate()
            .filter(|(_, f)| f.start <= pos && pos < f.end)
            .max_by_key(|(_, f)| f.start)
            .map(|(i, _)| i);
        let lower = scope.map_or(0, |i| self.funcs[i].start);
        let mut n = base;
        for l in &self.loops {
            if l.start >= lower && l.start <= pos && pos < l.end {
                n = mul(n, l.size);
            }
        }
        match scope {
            Some(f) => mul(n, self.calls_of(f, visiting)),
            None => n,
        }
    }

    /// Returns how many times a function runs: one for each mention of its
    /// name outside its body, with the loops of the mention. A mention in its
    /// own body is a recursion, and it has no limit.
    fn calls_of(&mut self, f: usize, visiting: &mut Vec<usize>) -> Count {
        if let Some(done) = self.memo[f] {
            return done;
        }
        if visiting.contains(&f) {
            return None;
        }
        visiting.push(f);
        let (name, decl, start, end) = {
            let g = &self.funcs[f];
            (g.name, g.decl, g.start, g.end)
        };
        let mut total = Some(0);
        for k in 0..self.toks.len() {
            let (s, e) = self.toks[k];
            if &self.b[s..e] != name || s == decl {
                continue;
            }
            if self.b[..self.skip_ws_back(s)].last() == Some(&b'.') {
                continue;
            }
            if start <= s && s < end {
                total = None;
                break;
            }
            total = add(total, self.count_at(s, Some(1), visiting));
        }
        visiting.pop();
        self.memo[f] = Some(total);
        total
    }
}

// ---------------------------------------------------------------------------
// protect-tests
// ---------------------------------------------------------------------------

/// The flags of `protect-tests`. With no glob, the hook is off.
#[derive(Default)]
pub struct ProtectOpts {
    /// `--mode always`. Any other value, or no `--mode`, acts as
    /// `fix-branches`.
    pub always: bool,
    /// One `--test <glob>` for each glob of `[evidence] tests`.
    pub tests: Vec<String>,
}

impl ProtectOpts {
    fn parse(args: &[String]) -> Self {
        ProtectOpts {
            always: flag_value(args, "--mode") == Some("always"),
            tests: flag_values(args, "--test")
                .into_iter()
                .map(str::to_string)
                .collect(),
        }
    }
}

/// The answer of one `git` call: true for exit code 0, and its stdout.
pub struct GitOut {
    pub ok: bool,
    pub stdout: String,
}

/// Runs `git -C <root> <args>`. The call takes no lock, reads no input and
/// shows no error text. It returns `None` if `git` does not start.
fn run_git(root: &Path, args: &[&str]) -> Option<GitOut> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    Some(GitOut {
        ok: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
    })
}

/// The part of `file` below `root`, if both use `/` and `file` is inside.
fn below<'a>(root: &str, file: &'a str) -> Option<&'a str> {
    let rest = file
        .strip_prefix(root.trim_end_matches('/'))?
        .strip_prefix('/')?;
    (!rest.is_empty()).then_some(rest)
}

/// Gives each `\` as `/`.
fn slashes(p: &str) -> String {
    p.replace('\\', "/")
}

/// True for a path that starts with `/` or with a drive letter and `:`.
fn is_absolute(p: &str) -> bool {
    p.starts_with('/')
        || (p.as_bytes().get(1) == Some(&b':') && p.as_bytes()[0].is_ascii_alphabetic())
}

/// Returns the root and the path of `file` relative to it. If `file` is not
/// below `root`, the function resolves links in `root` and in the folder of
/// `file`, and tries again (`/var` is a link to `/private/var` on macOS). Both
/// paths must be absolute. The relative path has no `..`, `.` or empty segment.
fn relative_to(root: &str, file: &str) -> Option<(String, String)> {
    let (root, file) = (slashes(root), slashes(file));
    if !is_absolute(&root) || !is_absolute(&file) {
        return None;
    }
    let (root, rel) = match below(&root, &file) {
        Some(rel) => (root.clone(), rel.to_string()),
        None => {
            let real_root = slashes(&std::fs::canonicalize(&root).ok()?.to_string_lossy());
            let path = Path::new(&file);
            let parent = std::fs::canonicalize(path.parent()?).ok()?;
            let real_file = slashes(&parent.join(path.file_name()?).to_string_lossy());
            let rel = below(&real_root, &real_file)?.to_string();
            (real_root, rel)
        }
    };
    rel.split('/')
        .all(|s| !s.is_empty() && s != "." && s != "..")
        .then_some((root, rel))
}

/// Handles one `PreToolUse` event of `Edit` or `Write`. It returns the JSON to
/// print when the file is a test file that git tracks, and (unless the mode is
/// `always`) the branch starts with `fix/`. `project` is `CLAUDE_PROJECT_DIR`.
/// `git` runs `git -C <root> <args>`. It runs 0 times for a path that matches
/// no glob, and at most 2 times.
pub fn protect(
    input: &str,
    opts: &ProtectOpts,
    project: Option<&Path>,
    git: &mut dyn FnMut(&Path, &[&str]) -> Option<GitOut>,
) -> Option<String> {
    if opts.tests.is_empty() {
        return None;
    }
    let v = json::parse(input).ok()?;
    if !matches!(v.get("tool_name").as_str(), Some("Edit" | "Write")) {
        return None;
    }
    let file = v.get("tool_input").get("file_path").as_str()?;
    let root = match project.and_then(Path::to_str).filter(|p| !p.is_empty()) {
        Some(p) => p,
        None => v.get("cwd").as_str().filter(|c| !c.is_empty())?,
    };
    let (root, rel) = relative_to(root, file)?;
    if !opts.tests.iter().any(|g| crate::glob::matches(g, &rel)) {
        return None;
    }
    let root = PathBuf::from(root);
    let mut branch = String::new();
    if !opts.always {
        let out = git(&root, &["symbolic-ref", "--short", "-q", "HEAD"])?;
        branch = out.stdout.trim_end_matches(['\n', '\r']).to_string();
        if !out.ok || !branch.starts_with("fix/") {
            return None;
        }
    }
    let spec = format!(":(literal){rel}");
    if !git(&root, &["ls-files", "--error-unmatch", "--", &spec])?.ok {
        return None;
    }
    let reason = if opts.always {
        format!(
            "spec-dna protect-tests: {rel} is a test file that git tracks. Approve the edit only if the test is wrong."
        )
    } else {
        format!(
            "spec-dna protect-tests: {rel} is a test file that git tracks, and {branch} is a fix branch. A fix changes the code, not the test. Approve the edit only if the test is wrong."
        )
    };
    let inner = Obj::new()
        .str("hookEventName", "PreToolUse")
        .str("permissionDecision", "ask")
        .str("permissionDecisionReason", &reason)
        .end();
    Some(Obj::new().raw("hookSpecificOutput", &inner).end())
}

// ---------------------------------------------------------------------------
// protect-approvals
// ---------------------------------------------------------------------------

/// The flags of `protect-approvals`: one `--intent <dir>` for each folder of
/// the `intent` layer, from the repository root. With no folder, the hook
/// still denies `spec-dna approve`, and it reads no commit.
#[derive(Default)]
pub struct ApprovalsOpts {
    pub intent: Vec<String>,
}

impl ApprovalsOpts {
    fn parse(args: &[String]) -> Self {
        ApprovalsOpts {
            intent: flag_values(args, "--intent")
                .into_iter()
                .map(|d| d.trim_matches('/').to_string())
                .filter(|d| !d.is_empty())
                .collect(),
        }
    }
}

/// Splits a command into segments and words. It removes the quote characters,
/// and it splits at `;`, `&`, `|`, `(`, `)`, a backtick and a line feed (so
/// `&&` and `||` split too), then at white space. It is a text scan, not a
/// shell parser: `sh -c "a; b"` gives the words of `a` and `b`.
fn command_segments(command: &str) -> Vec<Vec<String>> {
    // A backslash before a line feed joins the 2 lines, as a shell reads it.
    let command = command.replace("\\\n", " ").replace("\\\r\n", " ");
    let text: String = command
        .chars()
        .filter(|c| !matches!(c, '"' | '\''))
        .collect();
    text.split([';', '&', '|', '(', ')', '`', '\n'])
        .map(|seg| {
            seg.split_whitespace()
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// The last part of a path word, without `.exe`: `/usr/bin/git` gives `git`.
fn program(word: &str) -> &str {
    let last = word.rsplit(['/', '\\']).next().unwrap_or(word);
    last.strip_suffix(".exe").unwrap_or(last)
}

/// The index of the first word `name` (as a program) in a segment that has the
/// word `after` later.
fn program_then(words: &[String], name: &str, after: &str) -> Option<usize> {
    let i = words.iter().position(|w| program(w) == name)?;
    words[i + 1..].iter().any(|w| w == after).then_some(i)
}

/// The index of the word `git` and of its subcommand `commit` in a segment, if
/// the subcommand is `commit`. The options of `git` before the subcommand are
/// skipped (`-C <dir>`, `-c <name=value>`, and the others), so `git log --grep
/// commit` is no commit.
fn git_commit(words: &[String]) -> Option<(usize, usize)> {
    git_subcommand(words).filter(|(_, i)| words[*i] == "commit")
}

/// The index of the word `git` and of its subcommand in a segment. The options of
/// `git` before the subcommand are skipped, as for [`git_commit`].
fn git_subcommand(words: &[String]) -> Option<(usize, usize)> {
    let g = words.iter().position(|w| program(w) == "git")?;
    let mut i = g + 1;
    while let Some(w) = words.get(i) {
        match w.as_str() {
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--exec-path" => i += 2,
            w if w.starts_with('-') => i += 1,
            _ => break,
        }
    }
    words.get(i).map(|_| (g, i))
}

fn deny(reason: &str) -> String {
    let inner = Obj::new()
        .str("hookEventName", "PreToolUse")
        .str("permissionDecision", "deny")
        .str(
            "permissionDecisionReason",
            &format!("spec-dna protect-approvals: {reason}"),
        )
        .end();
    Obj::new().raw("hookSpecificOutput", &inner).end()
}

const ASK_PERSON: &str = "Only a person approves: ask the person to run `spec-dna approve <slug> <artifact>` in a terminal of their own.";

/// The approval value of an artifact file name, or `None` for another name.
fn approval_of_file(file: &str) -> Option<(&'static str, &'static str)> {
    match file {
        "intent.md" => Some(("intent", "accepted")),
        "spec.md" => Some(("spec", "approved")),
        "plan.md" => Some(("plan", "approved")),
        _ => None,
    }
}

/// The value of the `status` line of the front matter of a text.
fn status_of(text: &str) -> Option<String> {
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r'));
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    for line in lines {
        if line.trim_end() == "---" {
            return None;
        }
        // The key as `check` reads it: the text before the first `:`, with no
        // white space at its end, and a space or a tab after the colon.
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim_end();
        let key = key
            .strip_prefix('"')
            .and_then(|k| k.strip_suffix('"'))
            .unwrap_or(key);
        if key != "status" || !(rest.is_empty() || rest.starts_with([' ', '\t'])) {
            continue;
        }
        let end = rest
            .match_indices('#')
            .find(|(i, _)| rest[..*i].ends_with([' ', '\t']))
            .map_or(rest.len(), |(i, _)| i);
        let value = rest[..end].trim();
        return Some(value.trim_matches(['"', '\'']).to_string());
    }
    None
}

/// Handles one `PreToolUse` event of `Bash`. It returns the JSON of a deny
/// for a call that runs `spec-dna approve`, for a `git commit` that moves
/// the status of an artifact of a change to its approval value, and for a
/// `git commit` that adds an entry to `acknowledged-by` of the record
/// `acceptance.toml` in a change folder. Another call
/// gives `None`, also when the input is bad or `git` fails. `project` is
/// `CLAUDE_PROJECT_DIR`. `git` runs `git -C <dir> <args>`. It runs 0 times for
/// a command with no word `commit` after a word `git`, and then 3 times, and 2
/// more times for each artifact file that the working tree changes (the old
/// text and the index of an artifact file or a record, and the old text, the
/// index and the working tree for a record).
pub fn approvals(
    input: &str,
    opts: &ApprovalsOpts,
    project: Option<&Path>,
    git: &mut dyn FnMut(&Path, &[&str]) -> Option<GitOut>,
) -> Option<String> {
    let v = json::parse(input).ok()?;
    if v.get("tool_name").as_str() != Some("Bash") {
        return None;
    }
    let command = v.get("tool_input").get("command").as_str()?;
    let segments = command_segments(command);
    // Rule A: `spec-dna approve` is for a person.
    if segments
        .iter()
        .any(|w| program_then(w, "spec-dna", "approve").is_some())
    {
        return Some(deny(
            "`spec-dna approve` is for a person. Ask the person to run it in a terminal of their own.",
        ));
    }
    if opts.intent.is_empty() {
        return None;
    }
    // Rule C: an edit and a commit in one call. The status is not in the tree
    // yet, so the state cannot show it.
    let mut before: Vec<&String> = Vec::new();
    for words in &segments {
        if let Some((i, _)) = git_commit(words)
            && before.iter().copied().chain(&words[..i]).any(|w| {
                // The archive folder `.spec-dna/accepted/` is a path, not an
                // edit of a status: the commit of `finish` adds it.
                let w = w.to_ascii_lowercase().replace(".spec-dna/accepted", "");
                w.contains("accepted") || w.contains("approved")
            })
        {
            return Some(deny(&format!(
                "this call writes `accepted` or `approved` and runs `git commit`; run the edit and the commit as 2 calls, so the hook can read the edit. {ASK_PERSON}"
            )));
        }
        before.extend(words);
    }
    // Rule B: the state of the repository.
    let start = match v.get("cwd").as_str().filter(|c| !c.is_empty()) {
        Some(c) => c.to_string(),
        None => project
            .and_then(Path::to_str)
            .filter(|p| !p.is_empty())?
            .to_string(),
    };
    let start = PathBuf::from(start);
    // Rule D: a call of the agent `acceptor` commits the record alone.
    if v.get("agent_type").as_str() == Some("acceptor")
        && let Some(why) = acceptor_commit(command, &opts.intent, &start, project, git)
    {
        return Some(deny(&format!(
            "a commit of the agent `acceptor` commits the record `acceptance.toml` of a change alone, in a call of its own: {why}"
        )));
    }
    // The folder that the commit runs in. `None`: a `cd` or a `-C` has a target
    // that the hook cannot read, so the hook fails closed (see `fallbacks`).
    let mut dir = Some(start.clone());
    let mut ask = |here: &Option<PathBuf>, amend: bool| -> Option<String> {
        let dirs = match here {
            Some(d) => vec![d.clone()],
            None => fallbacks(&start, project),
        };
        dirs.iter()
            .find_map(|d| moved_to_approval(d, amend, &opts.intent, git))
    };
    for words in &segments {
        if program(&words[0]) == "cd" {
            if let Some(target) = words.get(1) {
                dir = dir
                    .as_deref()
                    .and_then(|d| moved(d, &start, project, target));
            }
            continue;
        }
        let Some((g, c)) = git_commit(words) else {
            continue;
        };
        // `git -C <dir>` moves the folder, in order.
        let mut here = dir.clone();
        let mut i = g + 1;
        while i < c {
            if words[i] == "-C" {
                here = match (here.as_deref(), words.get(i + 1)) {
                    (Some(d), Some(t)) => moved(d, &start, project, t),
                    _ => None,
                };
                i += 1;
            }
            i += 1;
        }
        let amend = words[c..].iter().any(|w| w == "--amend");
        if let Some(reason) = ask(&here, amend) {
            return Some(deny(&reason));
        }
    }
    None
}

/// True if rule D reads the call: the text has the word `commit`, or it has the
/// word `git` and a dynamic construct outside single quotes (`$`, a backtick,
/// `*`, `?`, `[` or `{`). The scan ignores the case, and it removes a `\` before
/// a line feed, then `'`, `"` and `\`, so `GIT`, `g''it`, `c\ommit` and
/// `comm\<LF>it` count. The words are the runs of letters and digits, so they
/// count also inside a quote, a `bash -c` script, an `eval` or a here-document.
/// A command that is built from variables or escapes, and has neither the word
/// `git` nor the word `commit`, is not read: this is a text filter, not a proof.
fn mentions_git_commit(command: &str) -> bool {
    let joined = command.replace("\\\r\n", "").replace("\\\n", "");
    let plain: String = joined
        .chars()
        .filter(|c| !matches!(c, '\'' | '"' | '\\'))
        .flat_map(char::to_lowercase)
        .collect();
    let (mut git, mut commit) = (false, false);
    for w in plain.split(|c: char| !c.is_alphanumeric()) {
        match w {
            "git" => git = true,
            "commit" => commit = true,
            _ => {}
        }
    }
    commit || (git && dynamic_outside_single_quotes(&joined))
}

/// True if the text has `$`, a backtick, `*`, `?`, `[` or `{` outside a
/// single-quoted word and not after a `\`.
fn dynamic_outside_single_quotes(text: &str) -> bool {
    let (mut single, mut double) = (false, false);
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if single {
            single = c != '\'';
            continue;
        }
        match c {
            '\\' => {
                chars.next();
            }
            '"' => double = !double,
            '\'' if !double => single = true,
            '$' | '`' | '*' | '?' | '[' | '{' => return true,
            _ => {}
        }
    }
    false
}

/// The one shape of a call that commits a record, for the reason of each deny of
/// rule D.
const RULE_D_SHAPE: &str = "write the commit of the record as one call of this shape: `cd '<root>' && git add <path> && git commit -m '<text>' <path>`. The `cd` and the `git add` are optional. `<path>` is the literal path of the one `acceptance.toml`. Join the parts with `&&` only. Use no `;`, `||`, `|`, `&`, `$`, backtick, `#`, `\\`, `<`, `>`, `(`, `)`, `{`, `}`, `~`, `*`, `?`, `[` or `]` outside a quoted word, and no other command, option or `git` verb. The hook reads each call that has the word `commit`, or the word `git` with `$`, a backtick, `*`, `?`, `[` or `{` outside single quotes: split any other command from it, or write its value in full";

/// Splits a command for rule D with a strict grammar, or says why it cannot.
/// The words are separated by white space, and `&&` is the only operator. A
/// single-quoted word keeps each character, and the exact sequence `'\''` between
/// 2 single-quoted parts puts a `'` in the word (`next` writes a root with a
/// quote so). A double-quoted word keeps each character, but `$`, a backtick and
/// `\` are errors in it. Outside a quote, each of `;`, `|`, a single `&`, `(`,
/// `)`, `{`, `}`, `<`, `>`, `$`, a backtick, `#`, `\`, `~`, `*`, `?`, `[`, `]`, a
/// line feed and a carriage return is an error. So the text of a message is a
/// word and is never read as an operator, an option, a path or a pattern.
fn strict_segments(command: &str) -> Result<Vec<Vec<String>>, String> {
    let chars: Vec<char> = command.chars().collect();
    let mut segments: Vec<Vec<String>> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut i = 0;
    let bad = |c: char| {
        format!(
            "the call has `{}` outside a quoted word, which the hook does not read",
            c.escape_default()
        )
    };
    let unended = || "the call has a quote that does not end".to_string();
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        match c {
            '\'' => {
                in_word = true;
                loop {
                    match chars.get(i) {
                        // The sequence `'\''`: the closing quote, a `\'`, the opening
                        // quote of the next part.
                        Some('\'') if chars.get(i + 1..i + 4) == Some(&['\\', '\'', '\''][..]) => {
                            cur.push('\'');
                            i += 4;
                        }
                        Some('\'') => {
                            i += 1;
                            break;
                        }
                        Some(c) => {
                            cur.push(*c);
                            i += 1;
                        }
                        None => return Err(unended()),
                    }
                }
            }
            '"' => {
                in_word = true;
                loop {
                    match chars.get(i) {
                        Some('"') => {
                            i += 1;
                            break;
                        }
                        Some(c @ ('$' | '`' | '\\')) => {
                            return Err(format!(
                                "the call has `{c}` in a double-quoted word, which the hook does not read; use a single-quoted word"
                            ));
                        }
                        Some(c) => {
                            cur.push(*c);
                            i += 1;
                        }
                        None => return Err(unended()),
                    }
                }
            }
            ' ' | '\t' => {
                if in_word {
                    words.push(std::mem::take(&mut cur));
                    in_word = false;
                }
            }
            '&' if chars.get(i) == Some(&'&') => {
                i += 1;
                if in_word {
                    words.push(std::mem::take(&mut cur));
                    in_word = false;
                }
                if words.is_empty() {
                    return Err("the call has `&&` with no command before it".into());
                }
                segments.push(std::mem::take(&mut words));
            }
            ';' | '|' | '&' | '(' | ')' | '{' | '}' | '<' | '>' | '$' | '`' | '#' | '\\' | '~'
            | '*' | '?' | '[' | ']' | '\n' | '\r' => return Err(bad(c)),
            c => {
                cur.push(c);
                in_word = true;
            }
        }
    }
    if in_word {
        words.push(cur);
    }
    if words.is_empty() {
        return Err("the call has `&&` with no command after it".into());
    }
    segments.push(words);
    Ok(segments)
}

/// The path arguments of a `git commit` that rule D allows, or why not. Rule D
/// allows only these options: `-m` and `--message` (with the text), `-s` and
/// `--signoff`, `-n` and `--no-verify`, and `--` before the paths. Git accepts an
/// abbreviated long option, so only the exact names pass. The text of a message
/// is the value of its option: it is never read as an option or a path.
fn commit_paths(args: &[String]) -> Result<Vec<String>, String> {
    let refuse = |w: &str| {
        format!(
            "the option `{w}` can commit more than the record, or change the commit; the hook allows only `-m`, `--message`, `-s`, `--signoff`, `-n` and `--no-verify`"
        )
    };
    let mut paths: Vec<String> = Vec::new();
    let mut only_paths = false;
    let mut i = 0;
    while i < args.len() {
        let w = args[i].as_str();
        i += 1;
        if only_paths || !w.starts_with('-') || w == "-" {
            paths.push(w.to_string());
        } else if w == "--" {
            only_paths = true;
        } else if let Some(long) = w.strip_prefix("--") {
            let (name, value) = match long.split_once('=') {
                Some((n, _)) => (n, true),
                None => (long, false),
            };
            match name {
                "message" => {
                    if !value {
                        i += 1;
                    }
                }
                "signoff" | "no-verify" if !value => {}
                _ => return Err(refuse(w)),
            }
        } else {
            let shorts: Vec<char> = w[1..].chars().collect();
            for (k, c) in shorts.iter().enumerate() {
                match c {
                    's' | 'n' => {}
                    'm' => {
                        // The rest of the word is the text, or the next word is.
                        if k + 1 == shorts.len() {
                            i += 1;
                        }
                        break;
                    }
                    _ => return Err(refuse(w)),
                }
            }
        }
    }
    Ok(paths)
}

/// True if `p` is a literal path: no glob character, and no pathspec magic.
fn literal_path(p: &str) -> bool {
    !p.starts_with(':') && !p.contains(['*', '?', '[', ']', '{', '}', '\\'])
}

/// The id of the repository of the folder `dir`: its common git folder, which a
/// linked worktree shares with the main checkout. `None`: not a repository.
fn repo_id(dir: &Path, git: &mut dyn FnMut(&Path, &[&str]) -> Option<GitOut>) -> Option<PathBuf> {
    let out = git(dir, &["rev-parse", "--git-common-dir"]).filter(|o| o.ok)?;
    let common = PathBuf::from(out.stdout.trim_end_matches(['\n', '\r']));
    let common = if common.is_absolute() {
        common
    } else {
        dir.join(common)
    };
    Some(std::fs::canonicalize(&common).unwrap_or(common))
}

/// A `git` segment of a call that rule D reads.
struct GitSeg {
    /// The folder of `-C`, as written.
    dash_c: Option<String>,
    verb: String,
    args: Vec<String>,
}

/// Rule D of `protect-approvals` (design 0.8.0, D75 item 5): for a call of the
/// agent `acceptor` that has the words `git` and `commit` anywhere, it returns
/// why the call is not the one allowed shape that commits the record of a change
/// alone ([`RULE_D_SHAPE`]). The hook does not interpret a shell. The whole call
/// must match this grammar, and each other call is denied:
///
/// ```text
/// call := [ cd <absolute path> && ] [ git [-C <path>] add <record> && ]
///         git [-C <path>] commit <options> [<record>]
/// ```
///
/// Only `&&` joins the parts ([`strict_segments`]). The options of `commit` are
/// those of [`commit_paths`]. The rule guards the repository of the project (the
/// repository of the `cwd` of the event and of `CLAUDE_PROJECT_DIR`, with its
/// linked worktrees). A folder that is the worktree of another existing
/// repository, such as a scratch repository of the agent, is not guarded: rule D
/// reads no part of the call there. A folder that is no repository is denied. The
/// hook reads the text of the command, and the index when the commit has no path
/// argument. A commit in a script file, through an alias or a git hook, by
/// another tool, an index that `git update-index` changes, and each write of a
/// file, are outside what it reads.
fn acceptor_commit(
    command: &str,
    intent: &[String],
    start: &Path,
    project: Option<&Path>,
    git: &mut dyn FnMut(&Path, &[&str]) -> Option<GitOut>,
) -> Option<String> {
    if !mentions_git_commit(command) {
        return None;
    }
    let reason = |why: String| Some(format!("{why}; {RULE_D_SHAPE}"));
    let segments = match strict_segments(command) {
        Ok(s) => s,
        Err(why) => return reason(why),
    };
    // The parts of the call, in the grammar.
    let mut cd: Option<&str> = None;
    let mut gits: Vec<GitSeg> = Vec::new();
    for (n, words) in segments.iter().enumerate() {
        match words[0].as_str() {
            "cd" if n == 0 => {
                match &words[1..] {
                    [path] if path.starts_with('/') && literal_path(path) => cd = Some(path),
                    _ => {
                        return reason(
                            "`cd` takes one literal absolute path, with no option, and only as the first part of the call"
                                .to_string(),
                        );
                    }
                };
            }
            "git" => {
                let mut rest = &words[1..];
                let mut dash_c = None;
                if let [first, path, tail @ ..] = rest
                    && first == "-C"
                {
                    if !literal_path(path) {
                        return reason(format!(
                            "the `-C` folder `{path}` is a pattern, not a literal path"
                        ));
                    }
                    dash_c = Some(path.clone());
                    rest = tail;
                }
                let Some((verb, args)) = rest.split_first() else {
                    return reason("`git` has no verb".to_string());
                };
                if verb.starts_with('-') {
                    return reason(format!(
                        "the `git` option `{verb}` is not allowed; only `-C <path>` is"
                    ));
                }
                gits.push(GitSeg {
                    dash_c,
                    verb: verb.clone(),
                    args: args.to_vec(),
                });
            }
            other => {
                return reason(format!(
                    "the part `{other}` is not `git`, or a first `cd`, and the hook reads no other command"
                ));
            }
        }
    }
    let commits = gits.iter().filter(|g| g.verb == "commit").count();
    if commits != 1 || gits.last().is_none_or(|g| g.verb != "commit") {
        return reason("the call must hold one `git commit`, as its last part".to_string());
    }
    // The repositories that rule D guards. With none that git can read, each
    // repository is guarded.
    let mut guarded: Vec<PathBuf> = Vec::new();
    for dir in [Some(start), project].into_iter().flatten() {
        guarded.extend(repo_id(dir, git));
    }
    let mut dir = start.to_path_buf();
    if let Some(target) = cd {
        dir = PathBuf::from(target);
        if repo_id(&dir, git).is_none() {
            return reason(format!(
                "the `cd` folder `{target}` does not exist, or it is no folder of a git repository"
            ));
        }
    }
    // The paths (from the top of the repository) that the `git add` of the call
    // stages.
    let mut staged: Vec<String> = Vec::new();
    for seg in &gits {
        let here = match &seg.dash_c {
            Some(c) => dir.join(c),
            None => dir.clone(),
        };
        let Some(id) = repo_id(&here, git) else {
            return reason(format!(
                "the folder `{}` of `git {}` does not exist, or it is no folder of a git repository",
                here.display(),
                seg.verb
            ));
        };
        if !guarded.is_empty() && !guarded.contains(&id) {
            // Another repository, such as a scratch repository of the agent.
            continue;
        }
        let Some(out) =
            git(&here, &["rev-parse", "--show-toplevel", "--show-prefix"]).filter(|o| o.ok)
        else {
            return reason(format!("the folder `{}` cannot be read", here.display()));
        };
        let mut lines = out.stdout.lines();
        let top = PathBuf::from(lines.next().unwrap_or(""));
        let prefix = lines.next().unwrap_or("").to_string();
        let rel = |p: &str| repo_path(&top, &prefix, p);
        let is_record = |p: &str| literal_path(p) && record_slug(&rel(p), intent).is_some();
        match seg.verb.as_str() {
            "add" => {
                let [path] = seg.args.as_slice() else {
                    return reason(
                        "`git add` names one path, with no option: the record".to_string(),
                    );
                };
                if !is_record(path) {
                    return reason(format!(
                        "`git add` names `{path}`, which is not the literal path of the record"
                    ));
                }
                if !staged.is_empty() {
                    return reason("the call has more than one `git add`".to_string());
                }
                staged.push(rel(path));
            }
            "commit" => {
                let paths = match commit_paths(&seg.args) {
                    Ok(p) => p,
                    Err(why) => return reason(why),
                };
                if let [a, b, ..] = paths.as_slice() {
                    return reason(format!(
                        "the commit names more than one path (`{a}` and `{b}`)"
                    ));
                }
                if let Some(p) = paths.first()
                    && !is_record(p)
                {
                    return reason(if literal_path(p) {
                        format!("the path `{p}` is not the record")
                    } else {
                        format!("the path `{p}` is a pattern, not the record")
                    });
                }
                // One record only: D75 item 5 says "one `acceptance.toml`".
                let mut records: Vec<String> = staged.clone();
                records.extend(paths.iter().map(|p| rel(p)));
                records.sort();
                records.dedup();
                if let [a, b, ..] = records.as_slice() {
                    return reason(format!("the call handles the records `{a}` and `{b}`"));
                }
                if paths.is_empty() {
                    let Some(out) = git(
                        &here,
                        &["diff", "--cached", "--name-only", "--no-renames", "-z"],
                    )
                    .filter(|o| o.ok) else {
                        return reason("the index cannot be read, so the hook cannot show that it holds the record alone".to_string());
                    };
                    let held: Vec<String> = split_z(&out.stdout).collect();
                    if let Some(p) = held.iter().find(|p| record_slug(p, intent).is_none()) {
                        return reason(format!("the index holds `{p}`, which is not the record"));
                    }
                    let mut records = held;
                    records.extend(staged.iter().cloned());
                    records.sort();
                    records.dedup();
                    if let [a, b, ..] = records.as_slice() {
                        return reason(format!("the index holds the records `{a}` and `{b}`"));
                    }
                }
            }
            other => {
                return reason(format!("the `git` verb `{other}` is not `add` or `commit`"));
            }
        }
    }
    None
}

/// The path `p` of a word of a command that runs in the folder `prefix` of the
/// repository `top` (`git rev-parse --show-prefix`), as a path from the top. `.`
/// and `..` are folded by the text, with no read of the disk. An absolute path
/// below `top` loses that prefix. A path outside `top` stays as it is.
fn repo_path(top: &Path, prefix: &str, p: &str) -> String {
    let joined = if Path::new(p).is_absolute() {
        let abs = Path::new(p);
        match abs.strip_prefix(top) {
            Ok(rest) => rest.to_path_buf(),
            // A link in the path (`/var` for `/private/var`): read the real path
            // of the file, or of its folder when the file is new.
            Err(_) => real_below(abs, top).unwrap_or_else(|| abs.to_path_buf()),
        }
    } else {
        Path::new(prefix).join(p)
    };
    let mut out = PathBuf::new();
    for c in joined.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out.to_string_lossy().into_owned()
}

/// The part of the absolute path `abs` below `top`, with the links of `abs`
/// resolved by the disk. `None` when it is not below `top`.
fn real_below(abs: &Path, top: &Path) -> Option<PathBuf> {
    let name = abs.file_name()?;
    let real = match std::fs::canonicalize(abs) {
        Ok(r) => r,
        Err(_) => std::fs::canonicalize(abs.parent()?).ok()?.join(name),
    };
    let top = std::fs::canonicalize(top).unwrap_or_else(|_| top.to_path_buf());
    real.strip_prefix(top).ok().map(Path::to_path_buf)
}

/// The repositories to inspect when a folder cannot be read: the `cwd` of the
/// event and `CLAUDE_PROJECT_DIR`. The hook allows the call only if none of
/// them has an approval that this commit would record.
fn fallbacks(start: &Path, project: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = vec![start.to_path_buf()];
    if let Some(p) = project.filter(|p| !p.as_os_str().is_empty() && *p != start) {
        dirs.push(p.to_path_buf());
    }
    dirs
}

/// The folder that `cd <target>` or `git -C <target>` gives. A target that
/// starts with `~`, `$PWD`, `${PWD}`, `$CLAUDE_PROJECT_DIR` or
/// `${CLAUDE_PROJECT_DIR}` is expanded (`~` is `$HOME`; `$PWD` is the folder
/// before the move). Another `$` or `~` gives `None`: the hook cannot read it.
fn moved(from: &Path, start: &Path, project: Option<&Path>, target: &str) -> Option<PathBuf> {
    if !target.contains(['$', '~']) {
        return Some(from.join(target));
    }
    let (base, rest): (PathBuf, &str) = if let Some(r) = target.strip_prefix('~') {
        (std::env::var_os("HOME").map(PathBuf::from)?, r)
    } else {
        let var = target.strip_prefix('$')?;
        let (name, rest) = match var.strip_prefix('{') {
            Some(b) => b.split_once('}')?,
            None => {
                let end = var
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(var.len());
                var.split_at(end)
            }
        };
        let base = match name {
            "PWD" => from.to_path_buf(),
            "CLAUDE_PROJECT_DIR" => project
                .map(Path::to_path_buf)
                .unwrap_or_else(|| start.to_path_buf()),
            _ => return None,
        };
        (base, rest)
    };
    if rest.contains(['$', '~']) || !(rest.is_empty() || rest.starts_with('/')) {
        return None;
    }
    Some(base.join(rest.trim_start_matches('/')))
}

/// The reason to deny a commit in `dir`, if the commit sets the status of an
/// artifact file to its approval value. The old tree is `HEAD`, or `HEAD~1`
/// for an amend. A tree that is not there gives the empty tree.
fn moved_to_approval(
    dir: &Path,
    amend: bool,
    intent: &[String],
    git: &mut dyn FnMut(&Path, &[&str]) -> Option<GitOut>,
) -> Option<String> {
    let top = git(dir, &["rev-parse", "--show-toplevel"])?;
    let top = top.stdout.trim_end_matches(['\n', '\r']).to_string();
    if !top_ok(&top) {
        return None;
    }
    let root = PathBuf::from(&top);
    // The folders of the changes, and the archive folder of the acceptance
    // records.
    let specs: Vec<String> = intent
        .iter()
        .map(String::as_str)
        .chain([crate::acceptance::ARCHIVE_DIR])
        .map(|d| format!(":(top,literal){d}"))
        .collect();
    let old = if amend { "HEAD~1" } else { "HEAD" };
    // `--no-renames`: a staged delete of the record and a new archive file
    // look like a rename, and `--name-only` then prints the new path only. So
    // the diff would not list the deleted record (also with `diff.renames = copies`).
    let mut args = vec!["diff", "--name-only", "--no-renames", "-z", old, "--"];
    args.extend(specs.iter().map(String::as_str));
    let mut paths: Vec<String> = Vec::new();
    let mut old_tree = Some(old);
    match git(&root, &args) {
        Some(out) if out.ok => paths.extend(split_z(&out.stdout)),
        _ => {
            // No such commit: the files of the index have no old status.
            old_tree = None;
            let mut args = vec!["ls-files", "-z", "--cached", "--full-name", "--"];
            args.extend(specs.iter().map(String::as_str));
            paths.extend(split_z(&git(&root, &args)?.stdout));
        }
    }
    let mut args = vec![
        "ls-files",
        "-z",
        "--others",
        "--exclude-standard",
        "--full-name",
        "--",
    ];
    args.extend(specs.iter().map(String::as_str));
    paths.extend(split_z(&git(&root, &args)?.stdout));
    paths.sort();
    paths.dedup();
    // The old text of each record that this commit deletes, and the archive
    // files. The archive files are checked after the loop, because they
    // sort before the folders of the changes.
    let mut deleted: Vec<String> = Vec::new();
    let mut archives: Vec<String> = Vec::new();
    for path in paths {
        if crate::acceptance::is_archive_path(&path) {
            archives.push(path);
            continue;
        }
        // The record of a change: an agent adds no entry to `acknowledged-by`
        // (design 0.8.0, D3 item 11). The commit of `finish` deletes this file,
        // so it adds no entry here.
        if record_slug(&path, intent).is_some() {
            let entries = |text: Option<String>| -> Vec<String> {
                text.as_deref()
                    .and_then(acknowledged_by)
                    .unwrap_or_default()
            };
            let old_text = match old_tree {
                Some(rev) => git(&root, &["show", &format!("{rev}:{path}")])
                    .filter(|o| o.ok)
                    .map(|o| o.stdout),
                None => None,
            };
            let old = entries(old_text.clone());
            let index = git(&root, &["show", &format!(":{path}")])
                .filter(|o| o.ok)
                .map(|o| o.stdout);
            let tree = read_limited(&root.join(&path));
            if let (Some(text), true) = (&old_text, index.is_none() || tree.is_none()) {
                deleted.push(text.clone());
            }
            if entries(index)
                .into_iter()
                .chain(entries(tree))
                .any(|e| !old.contains(&e))
            {
                return Some(format!(
                    "{path} adds an entry to `acknowledged-by` in this commit. An agent never acknowledges a record. Remove the entry; only a person acknowledges a record, in a terminal of their own."
                ));
            }
            continue;
        }
        let Some((slug, artifact, approved)) = artifact_of(&path, intent) else {
            continue;
        };
        let old_status = match old_tree {
            Some(rev) => git(&root, &["show", &format!("{rev}:{path}")])
                .filter(|o| o.ok)
                .and_then(|o| status_of(&o.stdout)),
            None => None,
        };
        if old_status.as_deref() == Some(approved) {
            continue;
        }
        let index = git(&root, &["show", &format!(":{path}")])
            .filter(|o| o.ok)
            .and_then(|o| status_of(&o.stdout));
        let tree = read_limited(&root.join(&path)).and_then(|t| status_of(&t));
        if index.as_deref() == Some(approved) || tree.as_deref() == Some(approved) {
            return Some(format!(
                "{path} has the status `{approved}` in this commit. Only a person approves. Set the status back, and ask the person to run `spec-dna approve {slug} {artifact}` in a terminal of their own."
            ));
        }
    }
    // The archive files (design 0.8.0, D3 item 3). `finish` adds one with the
    // content of the record that it deletes. A file that is in the old tree
    // stays as it is, and a new file must be such a copy.
    for path in archives {
        let old = match old_tree {
            Some(rev) => git(&root, &["show", &format!("{rev}:{path}")])
                .filter(|o| o.ok)
                .map(|o| o.stdout),
            None => None,
        };
        let index = git(&root, &["show", &format!(":{path}")])
            .filter(|o| o.ok)
            .map(|o| o.stdout);
        let tree = read_limited(&root.join(&path));
        // `core.autocrlf` makes a file CRLF on disk and LF in HEAD, so the
        // compare reads `\r\n` as `\n` (as SD503 does, ADR 0019).
        let new: Vec<String> = index.into_iter().chain(tree).map(|s| lf(&s)).collect();
        let old = old.map(|s| lf(&s));
        match old {
            Some(old) => {
                // A delete is no edit, so the fix of SD929 after `finish` passes: `git
                // revert --no-commit` the commit of `finish`, delete
                // `<folder>/acceptance.toml`, commit, merge the base, accept again, and
                // run `finish` again.
                if new.iter().any(|n| *n != old) {
                    return Some(format!(
                        "{path} edits an archive file in this commit. An archive file never changes. Restore the file."
                    ));
                }
            }
            None => {
                if new.iter().any(|n| !deleted.iter().any(|d| lf(d) == *n)) {
                    return Some(format!(
                        "{path} is an archive file that is not the record that this commit deletes from the change folder. Only `spec-dna finish` writes an archive file, with the content of the record (line ends CRLF and LF count the same). Remove the file, and run `spec-dna finish` again."
                    ));
                }
            }
        }
    }
    None
}

/// The text with each `\r\n` read as `\n`.
fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// True if the output of `rev-parse --show-toplevel` is a path.
fn top_ok(top: &str) -> bool {
    !top.is_empty() && is_absolute(top)
}

fn split_z(out: &str) -> impl Iterator<Item = String> + '_ {
    out.split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
}

/// The slug of a path `<dir>/<slug>/acceptance.toml`, if `dir` is one of the
/// folders.
fn record_slug(path: &str, intent: &[String]) -> Option<String> {
    intent.iter().find_map(|d| {
        let rest = path.strip_prefix(d.as_str())?.strip_prefix('/')?;
        let (slug, file) = rest.split_once('/')?;
        (file == "acceptance.toml" && !slug.is_empty()).then(|| slug.to_string())
    })
}

/// The strings of the top-level array `acknowledged-by` of a record. `None` if
/// the text is not TOML, so the hook cannot read it, or has no such array.
fn acknowledged_by(text: &str) -> Option<Vec<String>> {
    let table: toml::Table = text.parse().ok()?;
    let list = table.get("acknowledged-by")?.as_array()?;
    Some(
        list.iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
    )
}

/// The slug, the artifact name and the approval value of a path
/// `<dir>/<slug>/<artifact>.md`, if `dir` is one of the folders.
fn artifact_of(path: &str, intent: &[String]) -> Option<(String, &'static str, &'static str)> {
    intent.iter().find_map(|d| {
        let rest = path.strip_prefix(d.as_str())?.strip_prefix('/')?;
        let (slug, file) = rest.split_once('/')?;
        let (artifact, approved) = approval_of_file(file)?;
        (!slug.is_empty()).then(|| (slug.to_string(), artifact, approved))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Receiver, Sender, channel};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    /// A unique temporary directory, removed when the value is dropped.
    struct Tmp(PathBuf);

    impl Tmp {
        fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let dir =
                std::env::temp_dir().join(format!("spec-dna-hook-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Tmp(dir)
        }

        fn state(&self) -> PathBuf {
            self.0.join("state")
        }
    }

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    // ----- fix-limit state -----

    /// `/tmp` belongs to root, and each user can write into it. So it is a
    /// folder of another user for each test run that is not root.
    #[cfg(unix)]
    #[test]
    fn fix_limit_takes_no_folder_of_another_user() {
        use std::os::unix::fs::MetadataExt;
        let tmp = Tmp::new();
        assert!(own_dir(&tmp.0));
        let shared = fs::canonicalize("/tmp").unwrap();
        // A run as root owns `/tmp`, and then this test proves nothing.
        if fs::metadata(&shared).unwrap().uid() != fs::metadata(&tmp.0).unwrap().uid() {
            assert!(!own_dir(&shared));
        }
    }

    #[test]
    fn fix_limit_speaks_once_for_calls_at_the_same_time() {
        let opts = FixOpts {
            limit: 3,
            intent: Vec::new(),
            blocked: None,
        };
        let event = |event: &str, tool: &str, input: &str| {
            format!(
                r#"{{"session_id":"s1","cwd":"/p","hook_event_name":"{event}","tool_name":"{tool}","tool_input":{input}}}"#
            )
        };
        let fail = event("PostToolUseFailure", "Bash", r#"{"command":"make"}"#);
        let edit = event("PostToolUse", "Edit", r#"{"file_path":"/p/src/a.c"}"#);
        for round in 0..50 {
            let tmp = Tmp::new();
            let state = tmp.state();
            let run = |input: &str| fix_limit(input, &opts, None, &state).is_some();
            // 32 threads make 384 calls, one half edits and one half failures.
            let mut messages: usize = std::thread::scope(|s| {
                let threads: Vec<_> = (0..32)
                    .map(|t| {
                        let (run, fail, edit) = (&run, &fail, &edit);
                        s.spawn(move || {
                            (0..12)
                                .filter(|i| run(if (t + i) % 2 == 0 { edit } else { fail }))
                                .count()
                        })
                    })
                    .collect();
                threads.into_iter().map(|t| t.join().unwrap()).sum()
            });
            // Then calls in sequence, so each round reaches the limit.
            for _ in 0..5 {
                run(&edit);
                messages += usize::from(run(&fail));
            }
            assert_eq!(messages, 1, "round {round}");
        }
    }

    /// One call of `fix-limit` in a thread of its own. It stops before each
    /// file step, until the test lets it go on.
    struct Held {
        go: Sender<()>,
        stops: Receiver<Stop>,
        /// The step before which the call stops. `None`: the call ended.
        next: Option<&'static str>,
        spoke: bool,
    }

    enum Stop {
        Before(&'static str),
        End(bool),
    }

    impl Held {
        fn new(state: PathBuf, input: String) -> Held {
            let (go, wait) = channel::<()>();
            let (send, stops) = channel();
            std::thread::spawn(move || {
                let mut step = |name| {
                    let _ = send.send(Stop::Before(name));
                    // A test that fails drops `go`. Then the call runs to its end.
                    let _ = wait.recv();
                };
                let out = fix_limit_steps(&input, &limit_3(), None, &state, &mut step);
                let _ = send.send(Stop::End(out.is_some()));
            });
            let mut held = Held {
                go,
                stops,
                next: None,
                spoke: false,
            };
            held.wait_for_stop();
            held
        }

        fn wait_for_stop(&mut self) {
            match self.stops.recv().expect("the call did not panic") {
                Stop::Before(name) => self.next = Some(name),
                Stop::End(spoke) => (self.next, self.spoke) = (None, spoke),
            }
        }

        /// Runs the next step, and returns its name. `None`: the call ended.
        fn step(&mut self) -> Option<&'static str> {
            let name = self.next?;
            self.go.send(()).expect("the call waits");
            self.wait_for_stop();
            Some(name)
        }

        fn run(&mut self, steps: usize) {
            for _ in 0..steps {
                self.step();
            }
        }

        /// Runs the call to its end. True if it printed the message.
        fn finish(&mut self) -> bool {
            while self.step().is_some() {}
            self.spoke
        }
    }

    fn limit_3() -> FixOpts {
        FixOpts {
            limit: 3,
            intent: Vec::new(),
            blocked: None,
        }
    }

    fn tool_event(event: &str, tool: &str, input: &str) -> String {
        format!(
            r#"{{"session_id":"s1","cwd":"/p","hook_event_name":"{event}","tool_name":"{tool}","tool_input":{input}}}"#
        )
    }

    /// The calls of the command `make` in one state folder. Each function that
    /// returns a number gives the number of messages of its calls.
    struct Make(Tmp);

    impl Make {
        fn new() -> Make {
            Make(Tmp::new())
        }

        fn event(event: &str) -> String {
            tool_event(event, "Bash", r#"{"command":"make"}"#)
        }

        fn call(&self, input: &str) -> usize {
            usize::from(fix_limit(input, &limit_3(), None, &self.0.state()).is_some())
        }

        fn fail(&self) -> usize {
            self.call(&Make::event("PostToolUseFailure"))
        }

        fn edit(&self) {
            self.call(&tool_event(
                "PostToolUse",
                "Edit",
                r#"{"file_path":"/p/src/a.c"}"#,
            ));
        }

        /// `n` fixes that fail: an edit, then a failure, `n` times.
        fn fixes(&self, n: usize) -> usize {
            (0..n)
                .map(|_| {
                    self.edit();
                    self.fail()
                })
                .sum()
        }

        fn pass(&self) {
            self.call(&Make::event("PostToolUse"));
        }

        fn held(&self, event: &str) -> Held {
            Held::new(self.0.state(), Make::event(event))
        }

        /// True if the state has a count file, and if it has a message file.
        fn files(&self) -> (bool, bool) {
            let names: Vec<String> = fs::read_dir(self.0.state())
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            let said = names.iter().any(|n| n.ends_with(".said"));
            let count = names
                .iter()
                .any(|n| !n.ends_with(".said") && !n.ends_with(".edit"));
            (count, said)
        }
    }

    #[test]
    fn fix_limit_speaks_once_with_2_failures_held_before_any_step() {
        // More than the file steps of one failure.
        const STEPS: usize = 9;
        // No pass runs. 2 failures run at the same time as the other calls, and
        // the test holds each one before each of its steps in turn.
        for first in 0..STEPS {
            for second in 0..STEPS {
                let make = Make::new();
                // The first one starts before the count exists.
                let mut a = make.held("PostToolUseFailure");
                a.run(first);
                let mut messages = make.fail() + make.fixes(2);
                // The second one and the next call both can reach the limit.
                make.edit();
                let mut b = make.held("PostToolUseFailure");
                b.run(second);
                assert!(
                    (first < STEPS - 1 || a.next.is_none())
                        && (second < STEPS - 1 || b.next.is_none()),
                    "give STEPS a higher value"
                );
                messages += make.fixes(1);
                messages += usize::from(a.finish());
                messages += usize::from(b.finish());
                // Then calls in sequence, so each case reaches the limit.
                messages += make.fixes(5);
                assert_eq!(messages, 1, "held after {first} and {second} steps");
            }
        }
    }

    #[test]
    fn fix_limit_leaves_no_message_file_after_a_pass_in_any_order() {
        // A pass and the failure that reaches the limit, in each order of the
        // steps of the 2 calls. `choices` says which call runs at each point
        // where both can run.
        let mut choices: Vec<bool> = Vec::new();
        let mut withdrawn = 0;
        loop {
            let make = Make::new();
            assert_eq!(make.fail() + make.fixes(2), 0);
            make.edit();
            let mut speaker = make.held("PostToolUseFailure");
            let mut pass = make.held("PostToolUse");
            let mut ran = Vec::new();
            let mut depth = 0;
            while speaker.next.or(pass.next).is_some() {
                let take_pass = if speaker.next.is_some() && pass.next.is_some() {
                    if depth == choices.len() {
                        choices.push(false);
                    }
                    depth += 1;
                    choices[depth - 1]
                } else {
                    pass.next.is_some()
                };
                let call = if take_pass { &mut pass } else { &mut speaker };
                ran.push(call.step().unwrap());
            }
            let at = |name: &str| ran.iter().position(|&s| s == name).unwrap();
            // The setup leaves a count, so the pass always removes one.
            let removed = at("pass count");
            let (count, said) = make.files();
            if !count {
                assert!(!said, "a message file with no count: {ran:?}");
            } else if removed < at("read") {
                // The failure came after the pass: a new count.
                assert!(!said, "a new count with a message file: {ran:?}");
            } else {
                // The count came back: the pass removed it after the failure
                // read it, and before the failure wrote it. The next pass ends
                // this count.
                assert!(removed < at("write"), "{ran:?}");
                make.pass();
                assert_eq!(make.files(), (false, false), "{ran:?}");
            }
            // A call that removes its message file prints nothing.
            if ran.contains(&"withdraw") {
                assert!(!speaker.spoke, "{ran:?}");
                withdrawn += 1;
            }
            // The next problem has its own message.
            assert_eq!(make.fail() + make.fixes(5), 1, "{ran:?}");
            while choices.last() == Some(&true) {
                choices.pop();
            }
            let Some(last) = choices.last_mut() else {
                break;
            };
            *last = true;
        }
        assert!(withdrawn > 0);
    }

    // ----- fan-out bound -----

    fn total(script: &str) -> Count {
        bound(script).expect("balanced script").total
    }

    #[test]
    fn plain_calls_add_up() {
        assert_eq!(total("agent('a'); agent('b'); await agent ('c')"), Some(3));
        assert_eq!(total("const x = 1;"), Some(0));
    }

    #[test]
    fn call_site_needs_a_clean_start() {
        assert_eq!(
            total("myagent(1); agent_2(1); $agent(1); a.agent(1)"),
            Some(0)
        );
        assert_eq!(total("x = agent\n(1)"), Some(1));
    }

    #[test]
    fn comments_and_strings_are_ignored() {
        let script = "// agent(1)\n/* agent(2)\nagent(3) */\nconst s = 'agent(4)' + \"agent(5)\" + `agent(6)`;\nagent(7);";
        assert_eq!(total(script), Some(1));
        assert_eq!(total(r#"const s = 'it\'s agent(1)'; agent(2)"#), Some(1));
    }

    #[test]
    fn template_code_is_scanned() {
        assert_eq!(
            total("const s = `text agent(1) ${ await agent(2) } more`;"),
            Some(1)
        );
        assert_eq!(total("const s = `${ `${ agent(1) }` }`;"), Some(1));
    }

    #[test]
    fn iterator_methods_use_the_receiver_size() {
        for m in [
            "reduce", "filter", "map", "every", "flatMap", "some", "forEach", "find",
        ] {
            let script = format!("[1, 2, 3].{m}(x => agent(x))");
            assert_eq!(total(&script), Some(3), "{m}");
        }
    }

    #[test]
    fn receiver_forms() {
        let t = |r: &str| total(&format!("{r}.map(x => agent(x))"));
        assert_eq!(t("[]"), Some(0));
        assert_eq!(t("[1, 2,]"), Some(2));
        assert_eq!(t("[[1, 2], [3]]"), Some(2));
        assert_eq!(t("[...a, 1]"), None);
        assert_eq!(t("items"), None);
        assert_eq!(t("[1,2,3,4,5].slice(1, 3)"), Some(2));
        assert_eq!(t("[1,2,3,4,5].slice(2)"), Some(3));
        assert_eq!(t("items.slice(0, 4)"), Some(4));
        assert_eq!(t("items.slice(2)"), None);
        assert_eq!(t("items.slice(0, n)"), None);
        assert_eq!(t("[1,2,3].filter(f).sort().reverse().map(g)"), Some(3));
        assert_eq!(t("Array.from({ length: 6 })"), Some(6));
        assert_eq!(t("Array.from({ length: n })"), None);
        assert_eq!(t("Array.from({ length: 6 }).slice(0, 2)"), Some(2));
        assert_eq!(t("getItems().concat(b)"), None);
        assert_eq!(t("a?.slice(0, 2)"), Some(2));
    }

    #[test]
    fn receiver_over_several_lines() {
        let script = "const r = [1, 2, 3]\n  .filter(Boolean)\n  .map(x => agent(x));";
        assert_eq!(total(script), Some(3));
    }

    #[test]
    fn variable_with_a_literal() {
        assert_eq!(
            total("const xs = [1, 2, 3]; xs.map(x => agent(x));"),
            Some(3)
        );
        assert_eq!(total("let xs = [1, 2]\nxs.forEach(x => agent(x))"), Some(2));
        assert_eq!(total("var xs = [1]; xs.map(x => agent(x));"), Some(1));
        assert_eq!(total("const xs = load(); xs.map(x => agent(x));"), None);
        assert_eq!(
            total("const xs = [1, 2].concat(b); xs.map(x => agent(x));"),
            None
        );
        assert_eq!(
            total("const xs = [1]; { const xs = [1, 2, 3]; } xs.map(x => agent(x));"),
            Some(3)
        );
    }

    #[test]
    fn for_of_and_for_in() {
        assert_eq!(total("for (const x of [1, 2, 3]) { agent(x); }"), Some(3));
        assert_eq!(total("for (const x of [1, 2, 3]) agent(x);"), Some(3));
        assert_eq!(
            total("for (const [a, b] of [[1, 2], [3, 4]]) { agent(a); }"),
            Some(2)
        );
        assert_eq!(
            total("const o = [1, 2]; for (const k in o) { agent(k); }"),
            Some(2)
        );
        assert_eq!(total("for (const x of items) { agent(x); }"), None);
        assert_eq!(
            total("for await (const x of [1, 2]) { agent(x); }"),
            Some(2)
        );
    }

    #[test]
    fn classic_for() {
        assert_eq!(total("for (let i = 0; i < 4; i++) { agent(i); }"), Some(4));
        assert_eq!(total("for (let i = 0; i <= 4; i++) { agent(i); }"), Some(5));
        assert_eq!(total("for (let i = 0; i < n; i++) { agent(i); }"), None);
        assert_eq!(
            total("for (let i = 0; i < xs.length; i++) { agent(i); }"),
            None
        );
        assert_eq!(total("for (;;) { agent(1); }"), None);
        assert_eq!(
            total("for (let i = 0; i < 3; i++) agent(i);\nagent(9);"),
            Some(4)
        );
    }

    #[test]
    fn while_and_do_while() {
        assert_eq!(total("while (more()) { agent(1); }"), None);
        assert_eq!(total("while (i < 5) { agent(1); i++; }"), Some(5));
        assert_eq!(total("while (more() && i <= 5) { agent(1); }"), Some(6));
        assert_eq!(total("do { agent(1); } while (more());"), None);
        assert_eq!(total("do { agent(1); } while (i < 3);"), Some(3));
        assert_eq!(total("do { agent(1); } while (i < 3)\nagent(2);"), Some(4));
    }

    #[test]
    fn pipeline_stages() {
        assert_eq!(
            total("pipeline([1, 2, 3], x => agent(x), x => agent(x))"),
            Some(6)
        );
        assert_eq!(total("pipeline(items, x => agent(x))"), None);
        assert_eq!(total("pipeline([1, 2], x => x); agent(1)"), Some(1));
    }

    #[test]
    fn array_from_with_a_function() {
        assert_eq!(total("Array.from({ length: 3 }, () => agent(1))"), Some(3));
        assert_eq!(total("Array.from(items, x => agent(x))"), None);
    }

    #[test]
    fn loops_multiply() {
        let script = "for (const a of [1, 2]) { [1, 2, 3].map(b => agent(a, b)); }";
        assert_eq!(total(script), Some(6));
        assert_eq!(
            total("[1, 2].map(a => agent(a)); [1, 2, 3].map(a => agent(a))"),
            Some(5)
        );
        assert_eq!(total("[].map(x => agent(x))"), Some(0));
    }

    #[test]
    fn helper_function_counts_once_per_call() {
        let script = "async function run(x) { return agent(x); }\nawait run(1); await run(2);\n[1, 2, 3].map(x => run(x));";
        assert_eq!(total(script), Some(5));
        let arrow = "const run = async (x) => { await agent(x); };\nrun(1);\nrun(2);";
        assert_eq!(total(arrow), Some(2));
        let expr = "const run = x => agent(x);\nrun(1);\n[1, 2].forEach(run);";
        assert_eq!(total(expr), Some(3));
        let expr_decl = "const run = function (x) { return agent(x); };\nrun(1);";
        assert_eq!(total(expr_decl), Some(1));
    }

    #[test]
    fn loops_inside_a_helper_count() {
        let script = "function run() { [1, 2].map(x => agent(x)); }\nrun(); run();";
        assert_eq!(total(script), Some(4));
    }

    #[test]
    fn helper_without_a_call_counts_zero() {
        assert_eq!(total("function run() { agent(1); }\nagent(2);"), Some(1));
    }

    #[test]
    fn helper_called_by_a_helper() {
        let script =
            "function one() { agent(1); }\nfunction two() { one(); one(); }\ntwo(); two();";
        assert_eq!(total(script), Some(4));
    }

    #[test]
    fn recursion_has_no_limit() {
        let script = "function walk(n) {\n  agent(n);\n  walk(n - 1);\n}\nwalk(3);";
        assert_eq!(
            bound(script),
            Some(Bound {
                total: None,
                line: 2
            })
        );
        let mutual = "function a() { agent(1); b(); }\nfunction b() { a(); }\na();";
        assert_eq!(total(mutual), None);
    }

    #[test]
    fn nested_workflow_has_no_limit() {
        let b = bound("agent(1);\nawait workflow('other');").unwrap();
        assert_eq!(
            b,
            Bound {
                total: None,
                line: 2
            }
        );
        assert_eq!(total("// workflow(1)\nconst s = 'workflow(1)';"), Some(0));
    }

    #[test]
    fn unbalanced_brackets_are_allowed() {
        assert!(bound("agent(1").is_none());
        assert!(bound("agent(1)) }").is_none());
        assert!(bound("[1, 2).map(x => agent(x))").is_none());
        assert!(bound("const s = `${ agent(1) ").is_none());
        assert!(bound("agent(1); // (").is_some());
    }

    #[test]
    fn line_of_the_first_unbounded_site() {
        let script = "agent(1);\n\n// note\nfor (const x of items) {\n  agent(x);\n}";
        assert_eq!(
            bound(script),
            Some(Bound {
                total: None,
                line: 5
            })
        );
    }

    fn fan(script: &str, cap: Option<u64>, env: Option<&str>) -> Option<String> {
        let input = Obj::new()
            .raw("tool_input", &Obj::new().str("script", script).end())
            .end();
        fanout(&input, cap, env, None)
    }

    #[test]
    fn fanout_reasons() {
        let over = "[1, 2, 3].map(x => agent(x))";
        assert_eq!(fan(over, Some(3), None), None);
        let out = fan(over, Some(2), None).unwrap();
        let v = json::parse(&out).unwrap();
        let h = v.get("hookSpecificOutput");
        assert_eq!(h.get("hookEventName").as_str(), Some("PreToolUse"));
        assert_eq!(h.get("permissionDecision").as_str(), Some("ask"));
        assert_eq!(
            h.get("permissionDecisionReason").as_str(),
            Some(
                "spec-dna fan-out cap: this workflow can start 3 agents, more than the cap of 2. Approve it only if you need the extra agents. To change the cap, start Claude Code with SPEC_DNA_FANOUT_CAP=<n>."
            )
        );
        let out = fan("items.map(x => agent(x))", None, None).unwrap();
        let v = json::parse(&out).unwrap();
        assert_eq!(
            v.get("hookSpecificOutput")
                .get("permissionDecisionReason")
                .as_str(),
            Some(
                "spec-dna fan-out cap: line 1 can start agents without a limit: a loop over a list that the run makes, a loop without a number limit, a recursive call or a nested workflow. Limit the loop, for example with .slice(0, 10). Or approve this run."
            )
        );
    }

    #[test]
    fn fanout_cap_sources() {
        let script = "[1, 2, 3, 4, 5].map(x => agent(x))";
        assert_eq!(fan(script, None, None), None);
        assert!(fan(script, Some(4), None).is_some());
        // The environment wins over the flag.
        assert_eq!(fan(script, Some(4), Some("5")), None);
        assert!(fan(script, Some(9), Some("4")).is_some());
        // A bad environment value is ignored.
        assert!(fan(script, Some(4), Some("many")).is_some());
        // 0 turns the hook off, also for an unbounded script.
        assert_eq!(fan("items.map(x => agent(x))", Some(0), None), None);
        assert_eq!(fan("items.map(x => agent(x))", Some(4), Some("0")), None);
    }

    #[test]
    fn fanout_script_sources() {
        let tmp = Tmp::new();
        let wf = tmp.0.join(".claude").join("workflows");
        fs::create_dir_all(&wf).unwrap();
        fs::write(wf.join("wide.mjs"), "items.map(x => agent(x))").unwrap();
        fs::write(wf.join("narrow.js"), "agent(1)").unwrap();
        fs::write(tmp.0.join("own.js"), "items.map(x => agent(x))").unwrap();
        let mut cwd = String::new();
        json::string(&mut cwd, tmp.0.to_str().unwrap());
        let call = |tool_input: &str, project: Option<&Path>| {
            let input = format!(r#"{{"cwd":{cwd},"tool_input":{tool_input}}}"#);
            fanout(&input, None, None, project)
        };
        assert!(call(r#"{"name":"wide"}"#, Some(&tmp.0)).is_some());
        assert!(call(r#"{"name":"wide"}"#, None).is_some());
        assert_eq!(call(r#"{"name":"narrow"}"#, Some(&tmp.0)), None);
        assert_eq!(call(r#"{"name":"absent"}"#, Some(&tmp.0)), None);
        assert_eq!(call(r#"{"name":"../wide"}"#, Some(&tmp.0)), None);
        assert!(call(r#"{"scriptPath":"own.js"}"#, None).is_some());
        assert_eq!(call(r#"{"scriptPath":"absent.js"}"#, None), None);
        assert_eq!(call(r#"{}"#, None), None);
    }

    #[test]
    fn fanout_bad_input_is_silent() {
        assert_eq!(fanout("not json", None, None, None), None);
        assert_eq!(fanout("", None, None, None), None);
        assert_eq!(fanout("[]", None, None, None), None);
        assert_eq!(fan("items.map(x => agent(x)", None, None), None);
    }

    // ----- context meter -----

    fn assistant(input: u64, created: u64, read: u64) -> String {
        format!(
            r#"{{"type":"assistant","message":{{"role":"assistant","content":[{{"type":"text","text":"x"}}],"usage":{{"input_tokens":{input},"cache_creation_input_tokens":{created},"cache_read_input_tokens":{read},"output_tokens":5}}}}}}"#
        )
    }

    fn write_lines(path: &Path, lines: &[String]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, lines.join("\n") + "\n").unwrap();
    }

    fn event(transcript: &Path, session: &str, agent: Option<&str>) -> String {
        let mut o = Obj::new()
            .str("session_id", session)
            .str("transcript_path", transcript.to_str().unwrap());
        if let Some(a) = agent {
            o = o.str("agent_id", a);
        }
        o.end()
    }

    fn opts(levels: &[u64], subagent: u64) -> MeterOpts {
        MeterOpts {
            levels: levels.to_vec(),
            subagent,
        }
    }

    fn message(out: &str) -> String {
        let v = json::parse(out).unwrap();
        let h = v.get("hookSpecificOutput");
        assert_eq!(h.get("hookEventName").as_str(), Some("PostToolUse"));
        h.get("additionalContext").as_str().unwrap().to_string()
    }

    #[test]
    fn meter_main_levels() {
        let tmp = Tmp::new();
        let t = tmp.0.join("s1.jsonl");
        let o = opts(&[300_000, 600_000], 0);
        let ev = event(&t, "s1", None);
        write_lines(&t, &[assistant(10, 20_000, 100_000)]);
        assert_eq!(meter(&ev, &o, &tmp.state()), None);
        write_lines(&t, &[assistant(10, 20_000, 300_000)]);
        let first = message(&meter(&ev, &o, &tmp.state()).unwrap());
        assert_eq!(
            first,
            "spec-dna context meter: this session has about 320K tokens of context, and each request sends all of them again. Delegate long searches and long reads to a subagent. Ask it for a short summary."
        );
        // The same crossing is silent.
        assert_eq!(meter(&ev, &o, &tmp.state()), None);
        write_lines(&t, &[assistant(10, 20_000, 700_000)]);
        let higher = message(&meter(&ev, &o, &tmp.state()).unwrap());
        assert_eq!(
            higher,
            "spec-dna context meter: this session has about 720K tokens of context. Save the state of the task in a file: the goal, the work done, the next steps and the open questions. Then tell the user that a new session can continue from that file."
        );
        assert_eq!(meter(&ev, &o, &tmp.state()), None);
    }

    #[test]
    fn meter_jump_over_a_level_speaks_the_highest() {
        let tmp = Tmp::new();
        let t = tmp.0.join("s1.jsonl");
        write_lines(&t, &[assistant(0, 0, 650_000)]);
        let out = meter(
            &event(&t, "s1", None),
            &opts(&[300_000, 600_000], 0),
            &tmp.state(),
        );
        assert!(message(&out.unwrap()).contains("Save the state of the task"));
    }

    #[test]
    fn meter_subagent_path_and_message() {
        let tmp = Tmp::new();
        let parent = tmp.0.join("proj").join("s1.jsonl");
        let sub = tmp
            .0
            .join("proj")
            .join("s1")
            .join("subagents")
            .join("agent-a_7.jsonl");
        // The parent transcript is huge, but it is not read.
        write_lines(&parent, &[assistant(0, 0, 900_000)]);
        write_lines(&sub, &[assistant(1, 0, 260_000)]);
        let ev = event(&parent, "s1", Some("a_7"));
        let o = opts(&[300_000], 250_000);
        assert_eq!(
            message(&meter(&ev, &o, &tmp.state()).unwrap()),
            "spec-dna context meter: this subagent has about 260K tokens of context. Complete the current step. Then return your findings and the open work to the caller."
        );
        assert_eq!(meter(&ev, &o, &tmp.state()), None);
        // 0 turns the subagent meter off.
        assert_eq!(meter(&ev, &opts(&[300_000], 0), &tmp.state()), None);
        // The main session uses its own key.
        let main = event(&parent, "s1", None);
        assert!(meter(&main, &o, &tmp.state()).is_some());
    }

    #[test]
    fn meter_main_off_without_levels() {
        let tmp = Tmp::new();
        let t = tmp.0.join("s1.jsonl");
        write_lines(&t, &[assistant(0, 0, 900_000)]);
        assert_eq!(
            meter(&event(&t, "s1", None), &opts(&[], 250_000), &tmp.state()),
            None
        );
    }

    #[test]
    fn meter_two_calls_one_message() {
        let tmp = Tmp::new();
        let t = tmp.0.join("s1.jsonl");
        write_lines(&t, &[assistant(0, 0, 310_000)]);
        let ev = event(&t, "s1", None);
        let o = opts(&[300_000], 0);
        let a = meter(&ev, &o, &tmp.state());
        let b = meter(&ev, &o, &tmp.state());
        assert_eq!([a.is_some(), b.is_some()].iter().filter(|&&x| x).count(), 1);
    }

    #[test]
    fn meter_speaks_again_after_a_drop() {
        let tmp = Tmp::new();
        let t = tmp.0.join("s1.jsonl");
        let ev = event(&t, "s1", None);
        let o = opts(&[300_000], 0);
        write_lines(&t, &[assistant(0, 0, 310_000)]);
        assert!(meter(&ev, &o, &tmp.state()).is_some());
        assert_eq!(meter(&ev, &o, &tmp.state()), None);
        // 190K is under 2/3 of 300K: the state resets.
        write_lines(&t, &[assistant(0, 0, 190_000)]);
        assert_eq!(meter(&ev, &o, &tmp.state()), None);
        write_lines(&t, &[assistant(0, 0, 310_000)]);
        assert!(meter(&ev, &o, &tmp.state()).is_some());
        // A drop that stays above 2/3 does not reset.
        write_lines(&t, &[assistant(0, 0, 250_000)]);
        assert_eq!(meter(&ev, &o, &tmp.state()), None);
        write_lines(&t, &[assistant(0, 0, 310_000)]);
        assert_eq!(meter(&ev, &o, &tmp.state()), None);
    }

    fn iterated(top: u64, iterations: &[(&str, u64)]) -> String {
        let its: Vec<String> = iterations
            .iter()
            .map(|(kind, n)| {
                format!(
                    r#"{{"input_tokens":1,"cache_creation_input_tokens":0,"cache_read_input_tokens":{n},"output_tokens":5,"type":"{kind}"}}"#
                )
            })
            .collect();
        format!(
            r#"{{"type":"assistant","message":{{"role":"assistant","usage":{{"input_tokens":1,"cache_creation_input_tokens":0,"cache_read_input_tokens":{top},"output_tokens":5,"iterations":[{}]}}}}}}"#,
            its.join(",")
        )
    }

    #[test]
    fn line_context_reads_the_last_iteration_of_type_message() {
        // The advisor iteration at the end does not count.
        let line = iterated(
            300_000,
            &[
                ("message", 100_000),
                ("message", 120_000),
                ("advisor_message", 80_000),
            ],
        );
        assert_eq!(line_context(line.as_bytes()), Some(120_001));
        // The last iteration of type message is the first of 2.
        let line = iterated(200_000, &[("message", 90_000), ("advisor_message", 9_000)]);
        assert_eq!(line_context(line.as_bytes()), Some(90_001));
        // No iteration of type message: the top-level usage counts.
        let line = iterated(70_000, &[("advisor_message", 9_000)]);
        assert_eq!(line_context(line.as_bytes()), Some(70_001));
        // No iterations, an empty list, or a value that is not a list (guard).
        assert_eq!(line_context(assistant(1, 2, 3).as_bytes()), Some(6));
        // An iteration of type message with no token field is skipped.
        let line = assistant(1, 2, 3).replace(
            r#""output_tokens":5"#,
            r#""output_tokens":5,"iterations":[{"type":"message","input_tokens":40},{"type":"message"}]"#,
        );
        assert_eq!(line_context(line.as_bytes()), Some(40));
        let line = assistant(1, 2, 3).replace(
            r#""output_tokens":5"#,
            r#""output_tokens":5,"iterations":[{"type":"message"}]"#,
        );
        assert_eq!(line_context(line.as_bytes()), Some(6));
        let line = iterated(5_000, &[]);
        assert_eq!(line_context(line.as_bytes()), Some(5_001));
        let line = assistant(1, 2, 3).replace(
            r#""output_tokens":5"#,
            r#""output_tokens":5,"iterations":7"#,
        );
        assert_eq!(line_context(line.as_bytes()), Some(6));
    }

    #[test]
    fn line_context_skips_a_synthetic_line() {
        let line = assistant(0, 0, 9).replace(
            r#""role":"assistant""#,
            r#""role":"assistant","model":"<synthetic>""#,
        );
        assert_eq!(line_context(line.as_bytes()), None);
        let real = line.replace("<synthetic>", "some-model");
        assert_eq!(line_context(real.as_bytes()), Some(9));
    }

    #[test]
    fn meter_reads_the_last_assistant_line() {
        let tmp = Tmp::new();
        let t = tmp.0.join("s1.jsonl");
        let lines = [
            assistant(0, 0, 500_000),
            assistant(0, 0, 320_000),
            r#"{"type":"user","message":{"role":"user","content":"hi"}}"#.to_string(),
            r#"{"type":"assistant","message":{"role":"assistant","content":[]}}"#.to_string(),
            r#"{"type":"system","subtype":"x"}"#.to_string(),
        ];
        write_lines(&t, &lines);
        let out = meter(&event(&t, "s1", None), &opts(&[300_000], 0), &tmp.state());
        assert!(message(&out.unwrap()).contains("about 320K"));
    }

    #[test]
    fn meter_skips_a_partial_last_line() {
        let tmp = Tmp::new();
        let t = tmp.0.join("s1.jsonl");
        let mut text = assistant(0, 0, 330_000);
        text.push('\n');
        text.push_str(&assistant(0, 0, 1)[..60]);
        fs::write(&t, text).unwrap();
        let out = meter(&event(&t, "s1", None), &opts(&[300_000], 0), &tmp.state());
        assert!(message(&out.unwrap()).contains("about 330K"));
    }

    #[test]
    fn meter_long_last_line() {
        let tmp = Tmp::new();
        let t = tmp.0.join("s1.jsonl");
        // The last line is longer than 1 chunk: its text is 700 KiB.
        let long = assistant(0, 0, 340_000).replace(
            r#""text":"x""#,
            &format!(r#""text":"{}""#, "y".repeat(700 << 10)),
        );
        let lines = [assistant(0, 0, 1_000_000), long];
        write_lines(&t, &lines);
        let out = meter(&event(&t, "s1", None), &opts(&[300_000], 0), &tmp.state());
        assert!(message(&out.unwrap()).contains("about 340K"));
    }

    #[test]
    fn meter_stops_after_4_mib() {
        let tmp = Tmp::new();
        let t = tmp.0.join("s1.jsonl");
        let filler = r#"{"type":"user","message":{"content":"padding padding padding padding"}}"#;
        let mut lines = vec![assistant(0, 0, 500_000)];
        lines.extend(std::iter::repeat_n(
            filler.to_string(),
            (5 << 20) / filler.len(),
        ));
        write_lines(&t, &lines);
        let out = meter(&event(&t, "s1", None), &opts(&[300_000], 0), &tmp.state());
        assert_eq!(out, None);
    }

    #[test]
    fn meter_bad_input_is_silent() {
        let tmp = Tmp::new();
        let t = tmp.0.join("s1.jsonl");
        let o = opts(&[1], 1);
        assert_eq!(meter("not json", &o, &tmp.state()), None);
        assert_eq!(meter("", &o, &tmp.state()), None);
        assert_eq!(meter("{}", &o, &tmp.state()), None);
        // The file is missing.
        assert_eq!(meter(&event(&t, "s1", None), &o, &tmp.state()), None);
        write_lines(&t, &[assistant(0, 0, 99)]);
        // A bad id.
        for bad in ["", "a/b", "..", "a b", &"x".repeat(65)] {
            assert_eq!(
                meter(&event(&t, bad, None), &o, &tmp.state()),
                None,
                "{bad}"
            );
            // An empty agent id means no agent.
            if !bad.is_empty() {
                assert_eq!(
                    meter(&event(&t, "s1", Some(bad)), &o, &tmp.state()),
                    None,
                    "{bad}"
                );
            }
        }
        // A file with no usage, and an empty file.
        write_lines(&t, &[r#"{"type":"user"}"#.to_string()]);
        assert_eq!(meter(&event(&t, "s1", None), &o, &tmp.state()), None);
        fs::write(&t, "").unwrap();
        assert_eq!(meter(&event(&t, "s1", None), &o, &tmp.state()), None);
        assert!(!tmp.state().exists());
    }

    #[test]
    fn meter_removes_stale_state_files() {
        let tmp = Tmp::new();
        let t = tmp.0.join("s2.jsonl");
        fs::create_dir_all(tmp.state()).unwrap();
        let old = tmp.state().join("other-300000");
        let fresh = tmp.state().join("fresh-300000");
        fs::write(&old, "").unwrap();
        fs::write(&fresh, "").unwrap();
        let four_days = SystemTime::now() - Duration::from_secs(4 * 24 * 3600);
        File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(four_days)
            .unwrap();
        write_lines(&t, &[assistant(0, 0, 310_000)]);
        assert!(meter(&event(&t, "s2", None), &opts(&[300_000], 0), &tmp.state()).is_some());
        assert!(!old.exists());
        assert!(fresh.exists());
    }

    #[test]
    fn flags_ignore_bad_values() {
        let a = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let o = MeterOpts::parse(&a(&[
            "--levels",
            "600000,x,300000,0,300000",
            "--subagent",
            "250000",
            "--wat",
        ]));
        assert_eq!((o.levels, o.subagent), (vec![300_000, 600_000], 250_000));
        let o = MeterOpts::parse(&a(&["--levels=5", "--subagent", "many", "--levels"]));
        assert_eq!((o.levels.len(), o.subagent), (0, 0));
        assert_eq!(flag_cap(&a(&["--cap", "4"])), Some(4));
        assert_eq!(flag_cap(&a(&["--cap=4"])), Some(4));
        assert_eq!(flag_cap(&a(&["--cap", "x"])), None);
        assert_eq!(flag_cap(&a(&["--cap"])), None);
        assert_eq!(flag_cap(&a(&[])), None);
    }
    // ---- protect-approvals ----

    #[test]
    fn approvals_split_a_command_into_segments_and_words() {
        let words = |c: &str| command_segments(c);
        assert_eq!(
            words("cd /p && git add -A; git commit -m \"a b\" || echo 'x'"),
            vec![
                vec!["cd", "/p"],
                vec!["git", "add", "-A"],
                vec!["git", "commit", "-m", "a", "b"],
                vec!["echo", "x"],
            ]
        );
        // The inner text of `sh -c` and a substitution give their own words.
        assert_eq!(
            words("sh -c \"spec-dna approve a intent\""),
            vec![vec!["sh", "-c", "spec-dna", "approve", "a", "intent"],]
        );
        assert_eq!(
            words("echo $(spec-dna approve a intent)"),
            vec![
                vec!["echo", "$"],
                vec!["spec-dna", "approve", "a", "intent"]
            ]
        );
        assert_eq!(program("/usr/bin/git"), "git");
        assert_eq!(program("C:\\bin\\spec-dna.exe"), "spec-dna");
        assert_eq!(program("spec-dna-x"), "spec-dna-x");
    }

    #[test]
    fn approvals_read_a_status_key_as_check_does() {
        for line in [
            "status : accepted",
            "status\t: accepted",
            "\"status\": accepted",
            "status: accepted # why",
        ] {
            assert_eq!(
                status_of(&format!("---\n{line}\n---\n")),
                Some("accepted".to_string()),
                "{line}"
            );
        }
        // No space after the colon: the key is another word.
        assert_eq!(status_of("---\nstatus:accepted\n---\n"), None);
        assert_eq!(status_of("---\nstatus-x: accepted\n---\n"), None);
    }

    #[test]
    fn approvals_read_the_status_and_the_artifact_of_a_path() {
        assert_eq!(
            status_of("---\r\nstatus: \"accepted\"  # ok\r\nclass: routine\r\n---\n"),
            Some("accepted".to_string())
        );
        assert_eq!(status_of("---\nclass: routine\n---\nstatus: draft\n"), None);
        assert_eq!(status_of("status: draft\n"), None);
        let dirs = vec!["docs/intent".to_string()];
        assert_eq!(
            artifact_of("docs/intent/a-b/plan.md", &dirs),
            Some(("a-b".to_string(), "plan", "approved"))
        );
        assert_eq!(
            artifact_of("docs/intent/a-b/intent.md", &dirs),
            Some(("a-b".to_string(), "intent", "accepted"))
        );
        for no in [
            "docs/intent/a-b/notes.md",
            "docs/intent/readme.md",
            "docs/intents/a-b/plan.md",
            "docs/other/a-b/plan.md",
        ] {
            assert_eq!(artifact_of(no, &dirs), None, "{no}");
        }
    }

    #[test]
    fn approvals_run_no_git_for_a_command_with_no_commit() {
        let ev = |c: &str| {
            format!(
                "{{\"cwd\":\"/p\",\"tool_name\":\"Bash\",\"tool_input\":{{\"command\":\"{c}\"}}}}"
            )
        };
        let opts = ApprovalsOpts {
            intent: vec!["docs/intent".into()],
        };
        let mut calls = 0;
        for c in ["git status", "git add -A && git diff", "ls; echo accepted"] {
            let out = approvals(&ev(c), &opts, None, &mut |_, _| {
                calls += 1;
                None
            });
            assert_eq!(out, None, "{c}");
        }
        assert_eq!(calls, 0);
        // The words `git` and `commit` run git, which fails here: no output.
        let out = approvals(&ev("git commit -m x"), &opts, None, &mut |_, _| {
            calls += 1;
            None
        });
        assert_eq!((out, calls), (None, 1));
        // The flag `--intent` repeats and trims a final `/`.
        let flags: Vec<String> = ["--intent", "a/b/", "--intent=c", "--other"]
            .map(String::from)
            .to_vec();
        assert_eq!(ApprovalsOpts::parse(&flags).intent, ["a/b", "c"]);
    }

    // ---- protect-tests ----

    fn ptest(always: bool, globs: &[&str]) -> ProtectOpts {
        ProtectOpts {
            always,
            tests: globs.iter().map(|g| g.to_string()).collect(),
        }
    }

    fn protect_event(tool: &str, file: &str, cwd: &str) -> String {
        let q = |s: &str| s.replace('\\', "\\\\");
        format!(
            "{{\"tool_name\":\"{tool}\",\"cwd\":\"{}\",\"tool_input\":{{\"file_path\":\"{}\"}}}}",
            q(cwd),
            q(file)
        )
    }

    /// Runs `protect` with a fake `git`. `branch` is the answer of
    /// `symbolic-ref` (`None`: a detached HEAD), and `tracked` is the answer
    /// of `ls-files`. Returns the output and the calls of `git`.
    fn pcall(
        input: &str,
        opts: &ProtectOpts,
        project: Option<&str>,
        branch: Option<&str>,
        tracked: bool,
    ) -> (Option<String>, Vec<(String, Vec<String>)>) {
        let mut calls = Vec::new();
        let out = protect(input, opts, project.map(Path::new), &mut |root, args| {
            calls.push((
                root.to_string_lossy().into_owned(),
                args.iter().map(|a| a.to_string()).collect::<Vec<_>>(),
            ));
            Some(if args[0] == "symbolic-ref" {
                GitOut {
                    ok: branch.is_some(),
                    stdout: branch.map(|b| format!("{b}\n")).unwrap_or_default(),
                }
            } else {
                GitOut {
                    ok: tracked,
                    stdout: String::new(),
                }
            })
        });
        (out, calls)
    }

    #[test]
    fn protect_runs_git_only_for_a_path_that_matches_a_glob() {
        let opts = ptest(false, &["**/tests/**", "**/*_test.*"]);
        let ev = |f: &str| protect_event("Edit", f, "/p");
        // No glob matches: no process.
        let (out, calls) = pcall(&ev("/p/src/lib.rs"), &opts, Some("/p"), Some("fix/x"), true);
        assert_eq!((out, calls.len()), (None, 0));
        // A match on another branch: 1 process.
        let (out, calls) = pcall(&ev("/p/tests/a.rs"), &opts, Some("/p"), Some("main"), true);
        assert_eq!((out, calls.len()), (None, 1));
        assert_eq!(calls[0].0, "/p");
        assert_eq!(calls[0].1, ["symbolic-ref", "--short", "-q", "HEAD"]);
        // A detached HEAD: 1 process.
        let (out, calls) = pcall(&ev("/p/tests/a.rs"), &opts, Some("/p"), None, true);
        assert_eq!((out, calls.len()), (None, 1));
        // A new file on a fix branch: 2 processes, no output.
        let (out, calls) = pcall(
            &ev("/p/tests/a.rs"),
            &opts,
            Some("/p"),
            Some("fix/x"),
            false,
        );
        assert_eq!((out, calls.len()), (None, 2));
        assert_eq!(
            calls[1].1,
            ["ls-files", "--error-unmatch", "--", ":(literal)tests/a.rs"]
        );
        // A tracked file on a fix branch: 2 processes, and the answer.
        let (out, calls) = pcall(&ev("/p/tests/a.rs"), &opts, Some("/p"), Some("fix/x"), true);
        assert_eq!(calls.len(), 2);
        let out = out.unwrap();
        assert!(out.contains("\"permissionDecision\":\"ask\""), "{out}");
        assert!(
            out.contains("tests/a.rs is a test file that git tracks, and fix/x is a fix branch")
        );
        // The mode `always` has no branch call.
        let always = ptest(true, &["**/tests/**"]);
        let (out, calls) = pcall(&ev("/p/tests/a.rs"), &always, Some("/p"), None, true);
        assert_eq!(calls.len(), 1);
        assert!(
            out.unwrap()
                .contains("tests/a.rs is a test file that git tracks. Approve")
        );
    }

    #[test]
    fn protect_reads_a_windows_path() {
        let opts = ptest(false, &["**/tests/**"]);
        let ev = protect_event("Write", "C:\\work\\p\\tests\\a.rs", "C:\\work\\p");
        let (out, calls) = pcall(&ev, &opts, Some("C:\\work\\p"), Some("fix/x"), true);
        assert!(
            out.unwrap()
                .contains("spec-dna protect-tests: tests/a.rs is")
        );
        // The root has no backslash when git runs.
        assert_eq!(calls[0].0, "C:/work/p");
        // The root has a final separator, and the cwd is the root.
        let ev = protect_event("Write", "C:\\work\\p\\tests\\a.rs", "C:\\work\\p\\");
        assert!(pcall(&ev, &opts, None, Some("fix/x"), true).0.is_some());
        let (out, _) = pcall(&ev, &opts, Some("C:\\work\\p\\"), Some("fix/x"), true);
        assert!(out.is_some());
        // A path of another drive, or of a longer folder name, is outside.
        for f in ["D:\\work\\p\\tests\\a.rs", "C:\\work\\pp\\tests\\a.rs"] {
            let ev = protect_event("Edit", f, "C:\\work\\p");
            let (out, calls) = pcall(&ev, &opts, Some("C:\\work\\p"), Some("fix/x"), true);
            assert_eq!((out, calls.len()), (None, 0), "{f}");
        }
    }

    #[test]
    fn protect_stops_on_each_bad_input_before_it_starts_git() {
        let opts = ptest(true, &["**"]);
        for input in [
            "",
            "not json",
            "[]",
            "{}",
            "{\"tool_name\":\"Edit\"}",
            "{\"tool_name\":\"Bash\",\"tool_input\":{\"file_path\":\"/p/a\"}}",
            "{\"tool_name\":\"Edit\",\"tool_input\":{\"file_path\":\"\"}}",
            "{\"tool_name\":\"Edit\",\"tool_input\":{\"file_path\":\"/p/a\"}}",
            "{\"tool_name\":\"Edit\",\"cwd\":\"\",\"tool_input\":{\"file_path\":\"/p/a\"}}",
        ] {
            let (out, calls) = pcall(input, &opts, None, Some("fix/x"), true);
            assert_eq!((out, calls.len()), (None, 0), "{input}");
        }
        // A segment `..`, `.` or an empty segment gives no output.
        for f in [
            "/p/../p/a",
            "/p/./a",
            "/p//a",
            "/p/a/..",
            "/p",
            "/p/",
            "a/b",
        ] {
            let (out, calls) = pcall(
                &protect_event("Edit", f, "/p"),
                &opts,
                Some("/p"),
                None,
                true,
            );
            assert_eq!((out, calls.len()), (None, 0), "{f}");
        }
        // No glob: no output, even with a test file.
        let none = ptest(true, &[]);
        let ev = protect_event("Edit", "/p/tests/a.rs", "/p");
        assert_eq!(pcall(&ev, &none, Some("/p"), None, true).1.len(), 0);
        // A `git` that does not start gives no output.
        let ev = protect_event("Edit", "/p/tests/a.rs", "/p");
        assert_eq!(
            protect(&ev, &ptest(true, &["**"]), None, &mut |_, _| None),
            None
        );
    }

    #[test]
    fn protect_flags_collect_each_test_glob() {
        let a = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let o = ProtectOpts::parse(&a(&[
            "--mode",
            "always",
            "--test",
            "a/**",
            "--test=b/**",
            "--wat",
            "--test",
        ]));
        assert!(o.always);
        assert_eq!(o.tests, ["a/**", "b/**"]);
        let o = ProtectOpts::parse(&a(&["--mode=fix-branches"]));
        assert!(!o.always && o.tests.is_empty());
        assert!(!ProtectOpts::parse(&a(&["--mode", "x"])).always);
    }

    // ----- the flags of the card hooks (design 0.8.2, D105) -----

    fn flags(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    fn start(agent: &str) -> String {
        format!(r#"{{"hook_event_name":"SubagentStart","agent_id":"a1","agent_type":"{agent}"}}"#)
    }

    fn stop(agent: &str, report: &str) -> String {
        format!(
            r#"{{"hook_event_name":"SubagentStop","agent_id":"a1","agent_type":"{agent}","stop_hook_active":false,"last_assistant_message":"{report}"}}"#
        )
    }

    #[test]
    fn the_card_flags_default_to_the_hooks_of_0_8_1() {
        let none = CardOpts::parse(&[]);
        assert_eq!(none.states, States::Default);
        assert!(none.agents.is_empty());
        // A set of flags that is not 4 lines, and not one empty line, is the default.
        for set in [
            flags(&["--state", "A", "--state", "B", "--state", "C"]),
            flags(&[
                "--state", "A", "--state", "B", "--state", "C", "--state", "",
            ]),
            flags(&["--state", "A", "--state", ""]),
            flags(&["--wat"]),
        ] {
            assert_eq!(CardOpts::parse(&set).states, States::Default, "{set:?}");
        }
        let o = CardOpts::parse(&flags(&["--state", ""]));
        assert_eq!(o.states, States::Off);
        let o = CardOpts::parse(&flags(&[
            "--state=A",
            "--state",
            "B",
            "--state",
            "C",
            "--state",
            "D",
        ]));
        assert_eq!(
            o.states.lines(),
            Some(["A", "B", "C", "D"]),
            "{:?}",
            o.states
        );
        // The card and the check are the 0.8.1 ones with no flag.
        assert_eq!(
            subagent_card(&start("builder"), &none),
            Some(output(
                "SubagentStart",
                "additionalContext",
                &harness_text::subagent_card("builder")
            ))
        );
    }

    #[test]
    fn a_value_with_a_dash_in_the_form_with_equal_is_a_value() {
        let o = CardOpts::parse(&flags(&[
            "--state=--agent",
            "--state=--state",
            "--state=-x",
            "--state=--blocked",
            "--agent=--state",
            "--agent=verifier",
        ]));
        assert_eq!(
            o.states.lines(),
            Some(["--agent", "--state", "-x", "--blocked"])
        );
        assert_eq!(o.agents, ["--state", "verifier"]);
        assert_eq!(CardOpts::parse(&flags(&["--state="])).states, States::Off);
        let f = FixOpts::parse(&flags(&["--limit", "3", "--blocked=--limit"]));
        assert_eq!((f.limit, f.blocked.as_deref()), (3, Some("--limit")));
        assert!(f.message().ends_with("`--limit`."), "{}", f.message());
    }

    #[test]
    fn the_agent_flags_limit_the_card_and_the_check() {
        let o = CardOpts::parse(&flags(&["--agent", "verifier", "--agent=general-purpose"]));
        assert_eq!(o.agents, ["verifier", "general-purpose"]);
        for (agent, on) in [
            ("verifier", true),
            ("general-purpose", true),
            ("builder", false),
        ] {
            assert_eq!(subagent_card(&start(agent), &o).is_some(), on, "{agent}");
            assert_eq!(
                return_state(&stop(agent, "Done."), &o).is_some(),
                on,
                "{agent}"
            );
        }
        // `*` is each agent. An empty name counts for nothing.
        let all = CardOpts::parse(&flags(&["--agent", "*"]));
        assert!(subagent_card(&start("builder"), &all).is_some());
        assert!(CardOpts::parse(&flags(&["--agent", ""])).agents.is_empty());
    }

    #[test]
    fn return_state_uses_the_lines_of_the_flags() {
        let o = CardOpts::parse(&flags(&[
            "--state",
            "FINISHED",
            "--state",
            "FINISHED_WITH_NOTES",
            "--state",
            "NEED_INFO",
            "--state",
            "STUCK",
        ]));
        assert_eq!(return_state(&stop("a", "Done.\\nFINISHED"), &o), None);
        assert_eq!(return_state(&stop("a", "Done.\\n**`STUCK`**"), &o), None);
        let block = return_state(&stop("a", "Done.\\nState: COMPLETE"), &o).unwrap();
        assert!(
            block.ends_with("`FINISHED`, `FINISHED_WITH_NOTES`, `NEED_INFO` or `STUCK`.\"}"),
            "{block}"
        );
        // The lines of 0.8.1 give no block under the default.
        let plain = CardOpts::default();
        assert_eq!(
            return_state(&stop("a", "Done.\\nState: BLOCKED"), &plain),
            None
        );
        // With the states off, the hook asks for nothing.
        let off = CardOpts::parse(&flags(&["--state", ""]));
        assert_eq!(return_state(&stop("a", "Done."), &off), None);
        let card = subagent_card(&start("a"), &off).unwrap();
        assert!(!card.contains("State"), "{card}");
    }

    #[test]
    fn the_message_of_fix_limit_follows_the_blocked_flag() {
        let sentence = " A subagent ends its report with `";
        let mut o = FixOpts::parse(&flags(&["--limit", "3"]));
        assert_eq!(o.blocked, None);
        assert!(
            o.message()
                .ends_with("A subagent ends its report with `State: BLOCKED`.")
        );
        assert!(
            o.message()
                .starts_with("spec-dna fix limit: this command failed after 3 fixes.")
        );
        o = FixOpts::parse(&flags(&["--limit", "3", "--blocked", "STUCK"]));
        assert!(o.message().ends_with(&format!("{sentence}STUCK`.")));
        o = FixOpts::parse(&flags(&["--limit", "3", "--blocked", ""]));
        assert!(!o.message().contains(sentence), "{}", o.message());
        assert!(o.message().ends_with("the next step that you propose."));
    }
}
