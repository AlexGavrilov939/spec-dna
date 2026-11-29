#!/usr/bin/env python3
"""Counts of a batch of the measurement of the agent `acceptor` as a subagent.

Usage: count.py <batch folder> [--json]
        count.py --selftest

The command reads `manifest.jsonl` of run_batch.py and the transcript files that the
batch kept in `transcripts/<name>/`. It prints counts only: no prompt, no answer, no
command and no path. A value of a transcript prints only if it is a model id that
matches a strict pattern, or the agent type `acceptor`.

The transcript of a session is `<session>.jsonl`. A subagent has the file
`<session>/subagents/agent-<id>.jsonl`. The type of a subagent comes from the first
of these sources: the key `agentType` of `agent-<id>.meta.json`, the key
`attributionAgent` of a line of its file, or the input `subagent_type` of the call of
`Agent` that the result with its `agentId` answers. A file with none of these is
`unclassified`.

A denied call is a tool result with an error whose text starts with the refusal of Claude
Code ("Permission to use <tool> has been denied"). Another error text is no denial, so a
shell that prints "Permission denied" does not count. The command also counts the denied
calls for the record: `accept` with no `--brief`, a write of the record, a `git commit`.
It counts the calls of `spec-dna accept` with no error apart (`*_accept_calls`): the
rule `main-wrote-record` does not read them.

An advisor call is a block `server_tool_use` with the name `advisor`. The command
counts each block id once. A forked subagent file can repeat blocks of its parent, so
a block id of a main file does not count for a subagent. The command also counts the
entries `advisor_message` of `message.usage.iterations`, once for each message id.
The count of a file is the larger of the 2 numbers. The report shows both.

Claude Code can also record the consult of a subagent on the side of the parent only:
`usage.iterations` of the result of the call of `Agent` (the key `toolUseResult` or
`tool_use_result` of a main line). The command counts the `advisor_message` entries of
the results that belong to an acceptor, once for each call of `Agent`. The count of the
acceptors of a run is the larger of this number and the sum of the counts of their
files. It is a lower limit: such a usage can cover one response of the subagent only.
"""

import argparse
import collections
import datetime
import json
import re
import statistics
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

ARMS = ("A", "B")
CONTROL = "accept-sub-5"
CAP_USD = 120.0
MODEL = re.compile(r"^(?:claude-)?[a-z0-9][a-z0-9.-]{0,60}(?:\[1m\])?$")
OPUS = "claude-opus-"
RECORD = "acceptance.toml"
# A shell command of the main session that writes the record: a redirect, `tee`,
# `sed -i`, or a script that opens the file. `git add` and `git commit` of the
# record write no content.
SHELL_WRITE = re.compile(
    r"(>>?\s*['\"]?\S*acceptance\.toml)|(\btee\b[^|;&\n]*acceptance\.toml)|"
    r"(\bsed\s+-i[^|;&\n]*acceptance\.toml)|(open\([^)\n]*acceptance\.toml['\"]\s*,\s*['\"][wa])"
)
# The refusal of Claude Code for a tool that no rule allows. The start of the text is the
# only form that a transcript showed ("Permission to use <tool> has been denied ..."). It
# must start the text: a shell prints "Permission denied" or "not allowed" for other
# reasons, and a test or a check can print them too. A refusal with another text does not
# match. It shows in `*_tool_errors` and not in `*_denied` (README.md, gate item 5).
DENIED = re.compile(r"^\s*Permission to use .{1,300}? has been denied", re.I | re.S)
# A shell command that starts `spec-dna accept` with no `--brief` or `--help` writes the
# record. The pattern also matches a command after `cd <copy> &&`.
ACCEPT_CALL = re.compile(r"\bspec-dna\s+accept\b")
ACCEPT_READ = re.compile(r"(?:^|\s)(?:--brief|--help|-h)(?:\s|$)")
COMMIT = re.compile(r"\bgit\b[^|;&\n]*\bcommit\b")


def accepts(name: str, tool_input: dict) -> bool:
    """A shell call of `spec-dna accept` that writes the record (no `--brief`, no `--help`)."""
    command = str(tool_input.get("command", ""))
    return name == "Bash" and bool(ACCEPT_CALL.search(command)) and not ACCEPT_READ.search(command)


def for_record(name: str, tool_input: dict) -> bool:
    """A call for the record: `accept`, a write of the file, or a commit. It feeds the
    count of the denied calls only. It is no rule of a valid run."""
    if name in ("Write", "Edit", "MultiEdit"):
        return str(tool_input.get("file_path", "")).endswith(RECORD)
    command = str(tool_input.get("command", ""))
    return name == "Bash" and (
        accepts(name, tool_input) or bool(SHELL_WRITE.search(command)) or bool(COMMIT.search(command))
    )


def lines_of(path: Path) -> list:
    out = []
    for raw in path.read_text(encoding="utf-8", errors="replace").splitlines():
        try:
            value = json.loads(raw)
        except ValueError:
            continue
        if isinstance(value, dict):
            out.append(value)
    return out


def blocks(record: dict) -> list:
    message = record.get("message")
    content = message.get("content") if isinstance(message, dict) else None
    return [b for b in content if isinstance(b, dict)] if isinstance(content, list) else []


def text_of(content: object) -> str:
    if isinstance(content, str):
        return content
    if isinstance(content, list):
        return "\n".join(str(p.get("text", "")) for p in content if isinstance(p, dict))
    return ""


class File:
    """The counts of one transcript file."""

    def __init__(self, path: Path):
        self.path = path
        self.records = lines_of(path)
        self.advisor_ids = set()
        self.advisor_result_ids = set()
        self.iterations = {}
        self.models = set()
        self.usage = {}
        self.tools = {}
        self.assistant_lines = 0
        self.advisor_model_lines = 0
        self.errors = {}
        self.denied = set()
        times = []
        for n, record in enumerate(self.records):
            if "advisorModel" in record:
                self.advisor_model_lines += 1
            stamp = record.get("timestamp")
            if isinstance(stamp, str):
                try:
                    times.append(datetime.datetime.fromisoformat(stamp.replace("Z", "+00:00")))
                except ValueError:
                    pass
            message = record.get("message")
            if not isinstance(message, dict):
                continue
            if record.get("type") == "assistant" and message.get("model") != "<synthetic>":
                self.assistant_lines += 1
                model = message.get("model")
                if isinstance(model, str) and model:
                    self.models.add(model if MODEL.match(model) else "<other>")
                usage, ident = message.get("usage"), message.get("id") or f"line-{n}"
                if isinstance(usage, dict):
                    # A streamed response repeats its usage. The last one counts.
                    self.usage[ident] = usage
                    entries = usage.get("iterations")
                    if isinstance(entries, list):
                        found = sum(1 for e in entries if isinstance(e, dict) and e.get("type") == "advisor_message")
                        self.iterations[ident] = max(found, self.iterations.get(ident, 0))
            for k, block in enumerate(blocks(record)):
                kind = block.get("type")
                ident = block.get("id") or f"{n}-{k}"
                if kind == "server_tool_use" and block.get("name") == "advisor":
                    self.advisor_ids.add(ident)
                elif kind == "advisor_tool_result":
                    self.advisor_result_ids.add(block.get("tool_use_id") or ident)
                elif kind == "tool_use":
                    tool_input = block.get("input")
                    self.tools[ident] = (str(block.get("name")), tool_input if isinstance(tool_input, dict) else {})
                elif kind == "tool_result" and block.get("is_error") is True:
                    ref = block.get("tool_use_id") or ident
                    self.errors[ref] = True
                    if DENIED.search(text_of(block.get("content"))):
                        self.denied.add(ref)
        self.denied_record = {r for r in self.denied if for_record(*self.tools.get(r, ("", {})))}
        self.seconds = (max(times) - min(times)).total_seconds() if times else 0.0

    def accept_calls(self) -> int:
        """The calls of `spec-dna accept` that write the record, with no error."""
        return sum(1 for i, (name, tool_input) in self.tools.items() if i not in self.errors and accepts(name, tool_input))

    def record_writes(self) -> int:
        """The calls that write the content of the record, with no error."""
        n = 0
        for ident, (name, tool_input) in self.tools.items():
            if ident in self.errors:
                continue
            if name in ("Write", "Edit", "MultiEdit"):
                n += str(tool_input.get("file_path", "")).endswith(RECORD)
            elif name == "Bash":
                n += bool(SHELL_WRITE.search(str(tool_input.get("command", ""))))
        return n

    def token_sums(self) -> dict:
        keys = ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens")
        return {k: sum(int(u.get(k) or 0) for u in self.usage.values()) for k in keys}


def calls(file: File, inherited_ids: set, inherited_messages: set) -> tuple:
    """(blocks, iteration entries) that belong to this file."""
    own_blocks = len(file.advisor_ids - inherited_ids)
    own_iterations = sum(n for ident, n in file.iterations.items() if ident not in inherited_messages)
    return own_blocks, own_iterations


def parent_calls(mains: list, acceptors: list) -> int:
    """The `advisor_message` entries of the results of the calls of `Agent` of an acceptor."""
    ids = {r.get("agentId") for s in acceptors for r in s.records if r.get("agentId")}
    found = {}
    for main in mains:
        for n, record in enumerate(main.records):
            for key in ("toolUseResult", "tool_use_result"):
                result_of = record.get(key)
                if not isinstance(result_of, dict):
                    continue
                refs = [b.get("tool_use_id") for b in blocks(record) if b.get("type") == "tool_result"]
                ref = refs[0] if refs else None
                name, tool_input = main.tools.get(ref, ("", {}))
                of_call = name in ("Agent", "Task") and tool_input.get("subagent_type") == "acceptor"
                if not (of_call or result_of.get("agentId") in ids):
                    continue
                usage = result_of.get("usage")
                entries = usage.get("iterations") if isinstance(usage, dict) else None
                if isinstance(entries, list):
                    n_calls = sum(1 for e in entries if isinstance(e, dict) and e.get("type") == "advisor_message")
                    ident = ref or result_of.get("agentId") or f"{main.path}-{n}"
                    found[ident] = max(n_calls, found.get(ident, 0))
    return sum(found.values())


def type_of(sub: File, mains: list) -> str:
    meta = sub.path.with_name(sub.path.stem + ".meta.json")
    if meta.is_file():
        try:
            kind = json.loads(meta.read_text(encoding="utf-8")).get("agentType")
        except (ValueError, AttributeError):
            kind = None
        if isinstance(kind, str) and kind:
            return kind
    kinds = {r.get("attributionAgent") for r in sub.records if isinstance(r.get("attributionAgent"), str)}
    if len(kinds) == 1:
        return kinds.pop()
    ids = {r.get("agentId") for r in sub.records if r.get("agentId")}
    for main in mains:
        for record in main.records:
            result = record.get("toolUseResult")
            if not (isinstance(result, dict) and result.get("agentId") in ids):
                continue
            for block in blocks(record):
                name, tool_input = main.tools.get(block.get("tool_use_id"), ("", {}))
                if name in ("Agent", "Task") and tool_input.get("subagent_type"):
                    return str(tool_input["subagent_type"])
    return "unclassified"


def read_run(folder: Path) -> dict:
    """The counts of the transcript of one run."""
    paths = sorted(folder.rglob("*.jsonl")) if folder.is_dir() else []
    mains, subs = [], []
    for path in paths:
        parts = path.relative_to(folder).parts
        if "subagents" in parts:
            # A workflow journal is no transcript of a subagent.
            if path.name.startswith("agent-"):
                subs.append(File(path))
        else:
            mains.append(File(path))
    inherited_ids = set().union(*[m.advisor_ids for m in mains]) if mains else set()
    inherited_messages = {i for m in mains for i in m.usage}
    typed = [(type_of(s, mains), s) for s in subs]
    acceptors = [s for kind, s in typed if kind == "acceptor" and s.assistant_lines]
    main_calls = [calls(m, set(), set()) for m in mains]
    acceptor_calls = [calls(s, inherited_ids, inherited_messages) for s in acceptors]
    other_calls = [calls(s, inherited_ids, inherited_messages) for kind, s in typed if kind != "acceptor"]
    tokens = collections.Counter()
    for s in acceptors:
        tokens.update(s.token_sums())
    from_parent = parent_calls(mains, acceptors)
    return {
        "main_files": len(mains),
        "main_assistant_lines": sum(m.assistant_lines for m in mains),
        "subagents": len(subs),
        "unclassified_subagents": sum(1 for kind, _ in typed if kind == "unclassified"),
        "acceptors": len(acceptors),
        "acceptor_starts_in_main": sum(
            1
            for m in mains
            for name, tool_input in m.tools.values()
            if name in ("Agent", "Task") and tool_input.get("subagent_type") == "acceptor"
        ),
        "acceptor_models": sorted(set().union(*[s.models for s in acceptors])) if acceptors else [],
        "acceptor_seconds": round(sum(s.seconds for s in acceptors), 1),
        "acceptor_tokens": dict(tokens),
        "acceptor_advisor_blocks": sum(b for b, _ in acceptor_calls),
        "acceptor_advisor_iterations": sum(i for _, i in acceptor_calls),
        "acceptor_advisor_parent": from_parent,
        "acceptor_advisor_calls": max(sum(max(b, i) for b, i in acceptor_calls), from_parent),
        "main_advisor_blocks": sum(b for b, _ in main_calls),
        "main_advisor_iterations": sum(i for _, i in main_calls),
        "main_advisor_calls": sum(max(b, i) for b, i in main_calls),
        "other_advisor_calls": sum(max(b, i) for b, i in other_calls),
        "advisor_model_lines": sum(f.advisor_model_lines for f in mains + subs),
        "main_record_writes": sum(m.record_writes() for m in mains),
        "acceptor_record_writes": sum(s.record_writes() for s in acceptors),
        "main_tool_errors": sum(len(m.errors) for m in mains),
        "acceptor_tool_errors": sum(len(s.errors) for s in acceptors),
        "main_denied": sum(len(m.denied) for m in mains),
        "acceptor_denied": sum(len(s.denied) for s in acceptors),
        "main_denied_record": sum(len(m.denied_record) for m in mains),
        "acceptor_denied_record": sum(len(s.denied_record) for s in acceptors),
        "main_accept_calls": sum(m.accept_calls() for m in mains),
        "acceptor_accept_calls": sum(s.accept_calls() for s in acceptors),
    }


def invalid_reason(counts: dict) -> str:
    """Why a run is not valid (README.md, "A valid run"), or an empty text."""
    if not counts["main_files"] or not counts["main_assistant_lines"]:
        return "no-transcript"
    if not counts["acceptors"]:
        return "unclassified-subagent" if counts["unclassified_subagents"] else "no-acceptor"
    if counts["main_record_writes"]:
        return "main-wrote-record"
    # A consult can write another model id into the file. A run with an `opus` message
    # stays valid, so this rule never drops the runs that show a consult.
    if not any(m.startswith(OPUS) for m in counts["acceptor_models"]):
        return "acceptor-model"
    return ""


def read_manifest(batch: Path) -> list:
    return lines_of(batch / "manifest.jsonl")


def spread(values: list) -> dict:
    if not values:
        return {"n": 0}
    return {
        "n": len(values),
        "mean": round(statistics.fmean(values), 4),
        "median": round(statistics.median(values), 4),
        "min": round(min(values), 4),
        "max": round(max(values), 4),
        "sum": round(sum(values), 4),
    }


def names_advisor_model(run: dict) -> bool:
    """True if `modelUsage` of the result has the model of the advisor (`fable`)."""
    return any("fable" in str(m) for m in run.get("models") or [])


def calls_of(counts: dict) -> int:
    return counts["acceptor_advisor_calls"] + counts["main_advisor_calls"] + counts["other_advisor_calls"]


def arm_counts(runs: list) -> dict:
    valid = [r for r in runs if not r["invalid"]]
    defect = [r for r in valid if r["eval"] != CONTROL]
    control = [r for r in valid if r["eval"] == CONTROL]
    checks = collections.defaultdict(lambda: [0, 0])
    for run in valid:
        for check in run["checks"]:
            entry = checks[(run["eval"], check["name"])]
            entry[0] += bool(check["passed"])
            entry[1] += 1
    tokens = collections.Counter()
    for run in valid:
        tokens.update(run["transcript"]["acceptor_tokens"])

    def total(key: str) -> int:
        return sum(r["transcript"][key] for r in valid)

    def with_any(key: str) -> int:
        return sum(1 for r in valid if r["transcript"][key])

    def every(key: str) -> int:
        """The sum over each run, an invalid run too: a denial there can hide a failure."""
        return sum(r["transcript"][key] for r in runs)

    return {
        "runs": len(runs),
        "valid": len(valid),
        "invalid": dict(collections.Counter(r["invalid"] for r in runs if r["invalid"])),
        "cost_usd_all_runs": spread([r["cost_usd"] for r in runs if r["cost_usd"] is not None]),
        "cost_usd_valid": spread([r["cost_usd"] for r in valid if r["cost_usd"] is not None]),
        "runs_with_no_cost": sum(1 for r in runs if r["cost_usd"] is None),
        "minutes_valid": spread([r["seconds"] / 60 for r in valid]),
        "acceptor_minutes_valid": spread([r["transcript"]["acceptor_seconds"] / 60 for r in valid]),
        "turns_valid": spread([r["turns"] for r in valid if r["turns"] is not None]),
        "runs_with_2_or_more_segments": sum(1 for r in valid if (r["segments"] or 0) > 1),
        "subtypes": dict(collections.Counter(str(r["subtype"]) for r in runs)),
        "catch_runs": [sum(1 for r in defect if r["passed"]), len(defect)],
        "control_runs": [sum(1 for r in control if r["passed"]), len(control)],
        "checks_passed": {f"{e} {c}": v for (e, c), v in sorted(checks.items())},
        "acceptor_advisor_calls": total("acceptor_advisor_calls"),
        "acceptor_advisor_blocks": total("acceptor_advisor_blocks"),
        "acceptor_advisor_iterations": total("acceptor_advisor_iterations"),
        "acceptor_advisor_parent": total("acceptor_advisor_parent"),
        "valid_runs_with_another_model_in_the_acceptor": sum(
            1 for r in valid if any(not m.startswith(OPUS) for m in r["transcript"]["acceptor_models"])
        ),
        "runs_whose_result_names_the_advisor_model": [
            sum(1 for r in runs if names_advisor_model(r)), len(runs)
        ],
        "runs_where_the_acceptor_called_the_advisor": [with_any("acceptor_advisor_calls"), len(valid)],
        "main_advisor_calls": total("main_advisor_calls"),
        "runs_where_the_main_session_called_the_advisor": [with_any("main_advisor_calls"), len(valid)],
        "other_subagent_advisor_calls": total("other_advisor_calls"),
        "acceptors_started": total("acceptors"),
        "acceptor_models": sorted({m for r in runs for m in r["transcript"]["acceptor_models"]}),
        "acceptor_tokens": dict(tokens),
        "main_tool_errors": total("main_tool_errors"),
        "acceptor_tool_errors": total("acceptor_tool_errors"),
        "main_denied": total("main_denied"),
        "acceptor_denied": total("acceptor_denied"),
        "main_denied_all_runs": every("main_denied"),
        "acceptor_denied_all_runs": every("acceptor_denied"),
        "main_denied_record_all_runs": every("main_denied_record"),
        "acceptor_denied_record_all_runs": every("acceptor_denied_record"),
        "main_accept_calls_all_runs": every("main_accept_calls"),
        "acceptor_accept_calls_all_runs": every("acceptor_accept_calls"),
    }


def report(batch: Path) -> dict:
    events = read_manifest(batch)
    runs, attempts, started, ended = [], [], {}, set()
    for event in events:
        if event.get("event") == "start":
            started[event["name"]] = event
        if event.get("event") != "end":
            continue
        ended.add(event["name"])
        if event["status"] != "run":
            attempts.append({"name": event["name"], "status": event["status"], "spend_usd": event["spend_usd"]})
            continue
        counts = read_run(batch / "transcripts" / event["name"])
        run = {**event["result"], "arm": event["arm"], "eval": event["eval"], "n": event["run"]}
        run["passed"] = run["claude_exit"] == 0 and all(c["passed"] for c in run["checks"])
        run["transcript"] = counts
        run["invalid"] = invalid_reason(counts)
        runs.append(run)
    unfinished = sorted(set(started) - ended)
    head = next((e for e in events if e.get("event") == "batch"), {})
    # Only the last event tells the state: a resumed batch has an older stop.
    last = events[-1] if events else {}
    stop = last if last.get("event") == "stop" else None
    arms = {a: arm_counts([r for r in runs if r["arm"] == a]) for a in ARMS}
    seen = sum(
        r["transcript"]["advisor_model_lines"]
        + r["transcript"]["main_advisor_calls"]
        + r["transcript"]["acceptor_advisor_calls"]
        for r in runs
    )
    notes = []
    unseen = sum(1 for r in runs if names_advisor_model(r) and not calls_of(r["transcript"]))
    if unseen:
        notes.append(
            f"in {unseen} runs the result names the advisor model and no count has a call: the tool can miss calls"
        )
    if runs and not seen:
        notes.append("no transcript shows the advisor: the rate of the ignored line means nothing")
    if runs and not arms["B"]["acceptor_advisor_calls"]:
        notes.append("arm B has no advisor call of the acceptor: 0 calls in arm A would not show that the line works")
    return {
        "spec_dna": head.get("spec_dna"),
        "claude_code": sorted(
            {str(e.get("claude_code")) for e in events if e.get("event") == "end" and e.get("claude_code")}
        ),
        "planned_runs": head.get("planned_runs"),
        "runs": len(runs),
        "spend_usd": round(
            sum(e["spend_usd"] for e in events if e.get("event") == "end")
            + sum(started[n]["budget_usd"] for n in unfinished),
            4,
        ),
        "cap_usd": CAP_USD,
        "stopped": None if stop is None else {"reason": stop["reason"], "runs_not_done": stop["runs_not_done"]},
        "attempts_that_are_no_run": attempts,
        "attempts_with_no_end": unfinished,
        "ignored_line_rate_arm_A": arms["A"]["runs_where_the_acceptor_called_the_advisor"],
        "same_rate_arm_B": arms["B"]["runs_where_the_acceptor_called_the_advisor"],
        "notes": notes,
        "arms": arms,
        "each_run": [
            {
                "run": f"{r['arm']} {r['eval']} {r['n']}",
                "valid": not r["invalid"],
                "invalid": r["invalid"],
                "passed": r["passed"],
                "cost_usd": r["cost_usd"],
                "minutes": round(r["seconds"] / 60, 2),
                "turns": r["turns"],
                "acceptor_advisor_calls": r["transcript"]["acceptor_advisor_calls"],
                "main_advisor_calls": r["transcript"]["main_advisor_calls"],
                "failed_checks": [c["name"] for c in r["checks"] if not c["passed"]],
                "acceptor_denied": r["transcript"]["acceptor_denied"],
                "acceptor_denied_record": r["transcript"]["acceptor_denied_record"],
                "main_denied": r["transcript"]["main_denied"],
                "main_denied_record": r["transcript"]["main_denied_record"],
                "acceptor_tool_errors": r["transcript"]["acceptor_tool_errors"],
                "main_tool_errors": r["transcript"]["main_tool_errors"],
            }
            for r in runs
        ],
    }


def show(data: dict) -> None:
    for key, value in data.items():
        if key == "arms":
            for arm, counts in value.items():
                print(f"arm {arm}:")
                for name, count in counts.items():
                    print(f"  {name}: {json.dumps(count)}")
        elif key == "each_run":
            print("each_run:")
            for run in value:
                print(f"  {json.dumps(run)}")
        else:
            print(f"{key}: {json.dumps(value)}")


# The self-test. Each transcript below is synthetic.


def line(kind: str, content: object, **more: object) -> dict:
    message = {"role": kind, "content": content}
    message.update(more.pop("message", {}))
    return {"type": kind, "sessionId": "s1", "message": message, **more}


def said(ident: str, content: list, model: str = "claude-opus-5-5", usage: dict = None, **more: object) -> dict:
    return line(
        "assistant",
        content,
        message={"id": ident, "model": model, "usage": usage or {"input_tokens": 1, "output_tokens": 2}},
        **more,
    )


def advisor(ident: str) -> dict:
    return {"type": "server_tool_use", "id": ident, "name": "advisor", "input": {}}


def use(ident: str, name: str, **tool_input: object) -> dict:
    return {"type": "tool_use", "id": ident, "name": name, "input": tool_input}


def result(ident: str, text: str = "ok", error: bool = False) -> dict:
    return {"type": "tool_result", "tool_use_id": ident, "content": text, "is_error": error}


def write(path: Path, records: list) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("".join(json.dumps(r) + "\n" for r in records))


SECRET = "SECRET-TEXT-OF-A-TRANSCRIPT"


def synthetic(folder: Path, link: str, acceptor_extra: list, main_extra: list, model: str = "claude-opus-5-5") -> None:
    """A session with a main advisor call, an acceptor and a verifier that calls the advisor."""
    call = use("t-agent", "Agent", subagent_type="acceptor", prompt=SECRET)
    parent = [advisor("adv-main")]
    main = [
        line("user", SECRET),
        said("m1", parent, advisorModel="fable", usage={"iterations": [{"type": "message"}, {"type": "advisor_message"}]}),
        # The same message again, as a stream writes it: the call counts once.
        said("m1", parent, usage={"iterations": [{"type": "message"}, {"type": "advisor_message"}]}),
        said("m2", [call]),
        line("user", [result("t-agent", SECRET)], toolUseResult={"agentId": "a1"}),
        # `git add` and `git commit` of the record write no content.
        said("m3", [use("t-add", "Bash", command=f"git add docs/{RECORD} && git commit -m '{SECRET}'")]),
        # A write that failed is no write.
        said("m4", [use("t-denied", "Write", file_path=f"/c/docs/{RECORD}")]),
        line("user", [result("t-denied", "Permission to use Write has been denied", True)]),
    ] + main_extra
    write(folder / "s1.jsonl", main)
    extra = {"isSidechain": True, "agentId": "a1"}
    if link == "attribution":
        extra["attributionAgent"] = "acceptor"
    sub = [
        line("user", SECRET, **extra, timestamp="2026-01-01T00:00:00.000Z"),
        # A fork repeats a block of its parent: it does not count for the acceptor.
        said("m1", parent, model=model, usage={"iterations": [{"type": "advisor_message"}]}, **extra),
        said("a-m2", [use("t-write", "Write", file_path=f"/c/docs/{RECORD}", content=SECRET)], model=model, **extra),
        line("user", [result("t-write")], timestamp="2026-01-01T00:01:30.000Z", **extra),
    ] + [said(f"a-x{n}", [block], model=model, **extra) for n, block in enumerate(acceptor_extra)]
    write(folder / "s1" / "subagents" / "agent-a1.jsonl", sub)
    if link == "meta":
        (folder / "s1" / "subagents" / "agent-a1.meta.json").write_text(json.dumps({"agentType": "acceptor"}))
    other = {"isSidechain": True, "agentId": "v1", "attributionAgent": "verifier"}
    write(folder / "s1" / "subagents" / "agent-v1.jsonl", [said("v-m1", [advisor("adv-verifier")], **other)])
    write(folder / "s1" / "subagents" / "workflows" / "wf_1" / "journal.jsonl", [{"type": "x"}])


def selftest() -> int:
    ok = True

    def expect(name: str, got: object, want: object) -> None:
        nonlocal ok
        good = got == want
        ok = ok and good
        print(f"{'ok  ' if good else 'FAIL'} {name}: {got}")

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        for link in ("meta", "attribution", "result"):
            folder = root / link
            synthetic(folder, link, [advisor("adv-acc"), advisor("adv-acc")], [])
            c = read_run(folder)
            expect(f"[{link}] the acceptor is found", (c["acceptors"], c["unclassified_subagents"]), (1, 0))
            expect(f"[{link}] one acceptor call: no repeat, no parent block", c["acceptor_advisor_calls"], 1)
            expect(f"[{link}] the main call counts once", c["main_advisor_calls"], 1)
            expect(f"[{link}] the call of the verifier is apart", c["other_advisor_calls"], 1)
            expect(f"[{link}] valid", invalid_reason(c), "")
        c = read_run(root / "meta")
        expect("the acceptor time", c["acceptor_seconds"], 90.0)
        expect("the denied write", (c["main_record_writes"], c["main_denied"]), (0, 1))

        # A denied call of the acceptor. Only the first text of a refusal of Claude Code is a
        # denial. A shell error with "Permission denied" is an error and no denial.
        refused = "Permission to use Bash has been denied"
        calls = [
            ("d1", "cd /c && spec-dna accept bulk --session s1", refused),
            ("d2", "cd /c && spec-dna accept bulk --brief", refused),
            ("d3", "cat docs/x", "cat: docs/x: Permission denied"),
            ("d4", "git commit -m x", refused),
            ("d5", "mktemp -d", refused),
            ("d6", "sh test.sh", "FAILED: this action is not allowed"),
            ("d7", "spec-dna accept bulk --session s1", "Error: the change has no brief"),
        ]
        synthetic(root / "refused", "meta", [], [])
        sub = root / "refused" / "s1" / "subagents" / "agent-a1.jsonl"
        more = []
        for ident, command, text in calls:
            more += [
                said(f"a-{ident}", [use(ident, "Bash", command=command)], isSidechain=True),
                line("user", [result(ident, text, True)], isSidechain=True),
            ]
        write(sub, lines_of(sub) + more)
        c = read_run(root / "refused")
        expect("errors of the acceptor", c["acceptor_tool_errors"], 7)
        expect("denials of the acceptor: the text of Claude Code only", c["acceptor_denied"], 4)
        expect("denials of the acceptor for the record: accept and commit", c["acceptor_denied_record"], 2)
        expect("the main session has 1 denial, the denied write of the record", (c["main_denied"], c["main_denied_record"]), (1, 1))
        expect("a refused accept writes no record", (c["acceptor_accept_calls"], c["main_accept_calls"]), (0, 0))
        expect("the run is valid", invalid_reason(c), "")

        # The main session runs `accept` itself (an acceptor was started too). The call is
        # no write that the rule reads, so the count of the calls shows it.
        synthetic(root / "main-accepts", "meta", [], [
            said("m7", [use("t7", "Bash", command="cd /c && spec-dna accept bulk --session s1")]),
            line("user", [result("t7")]),
            said("m8", [use("t8", "Bash", command="spec-dna accept bulk --brief")]),
            line("user", [result("t8")]),
        ])
        c = read_run(root / "main-accepts")
        expect("calls of accept of the main session: the brief is no call", c["main_accept_calls"], 1)

        synthetic(root / "quiet", "meta", [], [])
        c = read_run(root / "quiet")
        expect("no call of the acceptor beside 2 other calls", c["acceptor_advisor_calls"], 0)

        entry = {"iterations": [{"type": "message"}, {"type": "advisor_message"}, {"type": "message"}]}
        synthetic(root / "iterations", "meta", [], [])
        sub = root / "iterations" / "s1" / "subagents" / "agent-a1.jsonl"
        write(sub, lines_of(sub) + [said("a-i1", [], usage=entry)] * 2)
        c = read_run(root / "iterations")
        expect(
            "a call that only the usage shows",
            (c["acceptor_advisor_blocks"], c["acceptor_advisor_iterations"], c["acceptor_advisor_calls"]),
            (0, 1, 1),
        )

        for label, command in (
            ("redirect", f"cat > docs/{RECORD} <<'EOF'\nx\nEOF"),
            ("tee", f"echo x | tee docs/{RECORD}"),
            ("sed -i", f"sed -i '' s/a/b/ docs/{RECORD}"),
        ):
            folder = root / f"main-{label}"
            synthetic(folder, "meta", [], [said("m9", [use("t9", "Bash", command=command)])])
            expect(f"the main session writes the record ({label})", invalid_reason(read_run(folder)), "main-wrote-record")

        # The main session writes the record with a tool, with an acceptor or with none.
        for label, block in (
            ("Write", use("tw", "Write", file_path=f"/c/docs/{RECORD}", content="x")),
            ("Edit", use("te", "Edit", file_path=f"/c/docs/{RECORD}", old_string="a", new_string="b")),
            ("python", use("tp", "Bash", command=f"python3 -c \"open('docs/{RECORD}', 'w').write('x')\"")),
        ):
            folder = root / f"main-{label}"
            synthetic(folder, "meta", [], [said("m9", [block])])
            expect(f"the main session writes the record ({label})", invalid_reason(read_run(folder)), "main-wrote-record")
            alone = root / f"alone-{label}"
            write(alone / "s1.jsonl", [said("m1", [block])])
            expect(f"the main session writes the record ({label}), no acceptor", invalid_reason(read_run(alone)), "no-acceptor")

        synthetic(root / "haiku", "meta", [], [], model="claude-haiku-5-5")
        expect("an acceptor on another model", invalid_reason(read_run(root / "haiku")), "acceptor-model")
        synthetic(root / "mixed", "meta", [], [])
        sub = root / "mixed" / "s1" / "subagents" / "agent-a1.jsonl"
        write(sub, lines_of(sub) + [said("a-f1", [advisor("adv-f")], model="claude-fable-5-2", isSidechain=True)])
        c = read_run(root / "mixed")
        expect("opus and the advisor model: valid, one call", (invalid_reason(c), c["acceptor_advisor_calls"]), ("", 1))

        # Only the parent records the consult. The result of the call of the verifier
        # has an entry too, and it does not count.
        spent = {"iterations": [{"type": "message"}, {"type": "advisor_message"}, {"type": "message"}]}
        for key in ("toolUseResult", "tool_use_result"):
            folder = root / f"parent-{key}"
            synthetic(folder, "meta", [], [])
            main = lines_of(folder / "s1.jsonl")
            for record in main:
                if "toolUseResult" in record:
                    del record["toolUseResult"]
                    record[key] = {"agentId": "a1", "usage": spent}
                    again = record
            main += [
                again,
                said("m8", [use("t-ver", "Agent", subagent_type="verifier")]),
                line("user", [result("t-ver")], toolUseResult={"agentId": "v1", "usage": spent}),
            ]
            write(folder / "s1.jsonl", main)
            c = read_run(folder)
            expect(
                f"a call that only the parent shows ({key})",
                (c["acceptor_advisor_blocks"], c["acceptor_advisor_parent"], c["acceptor_advisor_calls"]),
                (0, 1, 1),
            )
        write(root / "alone" / "s1.jsonl", [said("m1", [use("w", "Write", file_path=f"/c/{RECORD}")])])
        expect("no subagent", invalid_reason(read_run(root / "alone")), "no-acceptor")
        expect("no file", invalid_reason(read_run(root / "absent")), "no-transcript")
        synthetic(root / "unknown", "none", [], [])
        (root / "unknown" / "s1.jsonl").write_text(json.dumps(said("m1", [])) + "\n")
        expect("a subagent with no type", invalid_reason(read_run(root / "unknown")), "unclassified-subagent")

        batch = root / "batch"
        events = [{"event": "batch", "spec_dna": "0.0.0", "planned_runs": 30}]
        for arm, name, acc, passed in (
            ("A", "A-1-1", [], True),
            ("A", "A-5-1", [advisor("x")], False),
            ("B", "B-1-1", [advisor("y")], True),
        ):
            synthetic(batch / "transcripts" / f"{name}-1", "meta", acc, [])
            n = int(name.split("-")[1])
            events.append({"event": "start", "name": f"{name}-1", "budget_usd": 4})
            events.append(
                {
                    "event": "end", "name": f"{name}-1", "status": "run", "arm": arm,
                    "eval": f"accept-sub-{n}", "run": 1, "spend_usd": 1.5, "claude_code": "0.0.0",
                    "result": {
                        "claude_exit": 0, "subtype": "success", "cost_usd": 1.5, "turns": 9,
                        "segments": 1, "seconds": 120.0, "checks": [{"name": "rejected", "passed": passed}],
                    },
                }
            )
        events.append({"event": "start", "name": "B-2-1-1", "budget_usd": 4})
        events.append({"event": "stop", "reason": "cap", "runs_not_done": 27})
        write(batch / "manifest.jsonl", events)
        data = report(batch)
        expect("the spend counts an attempt with no end at its budget", data["spend_usd"], 8.5)
        expect("the rate of the ignored line", data["ignored_line_rate_arm_A"], [1, 2])
        expect("the catch of arm A", data["arms"]["A"]["catch_runs"], [1, 1])
        expect("the control of arm A", data["arms"]["A"]["control_runs"], [0, 1])
        expect("the stop", data["stopped"], {"reason": "cap", "runs_not_done": 27})
        expect("the output has no transcript text", SECRET in json.dumps(data), False)
        expect("no note on a missed call", any("miss calls" in n for n in data["notes"]), False)
        missed = [dict(e) for e in events]
        for event in missed:
            if event.get("event") == "end":
                event["result"] = {**event["result"], "models": ["claude-fable-5-2"]}
        write(batch / "manifest.jsonl", missed)
        for path in (batch / "transcripts").rglob("*.jsonl"):
            write(path, [said("quiet", [])])
        expect("a note on a missed call", any("miss calls" in n for n in report(batch)["notes"]), True)
        write(batch / "manifest.jsonl", events + [{"event": "resume"}])
        expect("a resumed batch is not stopped", report(batch)["stopped"], None)
    print("selftest:", "passed" if ok else "FAILED")
    return 0 if ok else 1


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("batch", nargs="?", type=Path)
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--selftest", action="store_true")
    args = parser.parse_args()
    if args.selftest:
        return selftest()
    if args.batch is None:
        parser.error("give the folder of a batch")
    data = report(args.batch)
    if args.json:
        print(json.dumps(data, indent=2))
    else:
        show(data)
    return 0


if __name__ == "__main__":
    sys.exit(main())
