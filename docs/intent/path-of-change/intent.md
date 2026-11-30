---
status: accepted
class: higher-risk
---
# `context --path` serves the change that names the file

## Intent

`context --path <file>` for a file that a started change names returns that change: its spec with the delta requirements, its plan and its intent. A started change names a file when its plan lists the file under `Files`, or when a valid line of its spec delta names a document at that path. The documents go to a new tier `change`, with at most a half of the budget. The text has one note line, and `--json` has the key `changes` and the tier name `change` on each section. A request that no started change names keeps its output byte for byte. [ADR 0037](../../adr/0037-a-path-names-the-change-that-lists-it.md) holds the rules, and the owner accepted it on 2026-11-30.

## Why now

Issue #157: an agent that works on an open change runs `context --path` and gets the context of the rest of the project, and not the intent and the plan of its own change. The order of the owner for 0.8.2 asks for it.

## Out of scope

- A request with a document target or with `--query`: it keeps its output.
- The 4 rules of the tier `summary` of ADR 0035.
- The text of a skill, so no eval runs again.
- A tag, a tree or a release: the owner decides them after the report.
