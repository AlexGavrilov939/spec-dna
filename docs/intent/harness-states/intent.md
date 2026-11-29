---
status: accepted
class: higher-risk
---
# The return states and the card of the subagent as keys of the harness

## Intent

A project with a team of its own keeps its own status words and its own commit rules. `[harness] return-states` holds the 4 lines of the states, and `[]` turns them off. `[harness] card-agents` lists the agents that get the card and the check of `return-state`. `init` and `upgrade` turn the return states off, and `upgrade` limits the card to the agents of spec-dna, in a project that has agent files of its own: a file `.claude/agents/<name>.md` with a front matter `name` and no harness marker. A project of 0.8.1 with no new key keeps the bytes of 0.8.1. [ADR 0036](../../adr/0036-limits-of-0-8-1.md) and [the design of 0.8.2](../../design/0.8.2.md) (D105) give the rules.

## Why now

Issue #153: the card and the return states override the status words and the commit rules of the team of a project. The order of the owner for 0.8.2 asks for configurable words and roles, and for the card to be off by default on `upgrade` of a project that has agent files of its own.

## Out of scope

- A change to what a project that has no agent files of its own gets.
- A regular expression in the matcher of the hook (Q10 of the design).
- A tag, a tree or a release: the owner decides them after the report.
