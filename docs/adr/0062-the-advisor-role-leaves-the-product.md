---
status: accepted
---

# 0062. The advisor role leaves the product

Status: accepted under the owner's word of 2026-12-30.

## Context and Problem Statement

The advisor of Claude Code is an experimental feature. The changelog of 2026-12-21 says: "Starting January 5, 2027, the experimental advisor feature turns off" ([source](https://claude.com/changelog/claude-code-advisor-turns-off-by-default)). After that date, a project that sets an advisor model has no advisor tool. spec-dna 0.10.4 still writes `advisorModel`, the agent `fallback-advisor`, a consult line in `CLAUDE.md` and a section on the advisor in `model-team.md` for such a project. It also writes `advisor = false` in the entry `acceptor` of each new `standard` project, and `acceptor.md` has the line "Advisor: do not consult the advisor in this task". [Issue 320](https://github.com/AlexGavrilov939/spec-dna/issues/320) has the sources.

## Decision Outcome

Decision: the advisor role leaves the product in 0.11.0. The owner chose this option over a fallback-only role and over a warning with no removal.

### What `init` does

`init` asks no advisor question, and the word `advisor=<model>` of question 13 is an error. `advisor=none` of an old answer file has no effect. `init` writes no entry `advisor` and no key `advisor` in the entry `acceptor`, no `advisorModel`, no `fallback-advisor.md`, and no advisor text in `CLAUDE.md`, `model-team.md`, `acceptor.md` or `REVIEW.md`. A first `init`, with no old configuration, does not read `advisorModel` of `.claude/settings.json`. `init` with an existing configuration that has a harness above the level `none` reads it: it removes the key when its value is the one that 0.10.4 wrote, and else it prints a `kept` line. Plain `init` at the level `none` keeps the key and prints nothing. `init --reconfigure` to a harness keeps the key too when the file has no `[harness]` table, and it prints nothing; when the file has a `[harness]` table at the level `none`, it keeps the key and prints a `kept` line.

### What the configuration does

A `spec-dna.toml` with the entry `advisor` still parses, and the rules on its model are gone. The key `advisor` of the entry `acceptor` still parses and sets nothing. A table with no entry `advisor` gives no SD508, but `upgrade` and `transcript --cost` read it as `fable`, as 0.10.4 did.

SD508 `advisor-configured` is a warning in `standard` and `strict`, and off in `lite` and at the harness level `none`. It fires when the entry names a model: a `claude-code` value that is not `none` or `inherit`, or an entry with no `claude-code` (0.10.4 read it as `fable`). The message gives the date and the changelog link. SD508 is in no rule group.

### What `upgrade` does

`upgrade` writes the generated files again, so each generated block loses its advisor text. It also removes:

- `advisorModel` from `.claude/settings.json`, only when its value is the one that 0.10.4 wrote for the configuration: the model of the entry, or `fable` where the file has no entry;
- `.claude/agents/fallback-advisor.md`, only when its marker shows no hand edit. An edited file stays, and the output says so.

`upgrade` does not edit the entry of the owner in `spec-dna.toml`. A second run changes nothing.

### Text that this ADR ends

This ADR replaces the advisor text of these ADRs. They keep their text as history.

- [ADR 0004](0004-harness.md): the row `advisor` of the table of roles. ADR 0004 is near its hard budget, so it gets no amendment.
- [ADR 0008](0008-harness-and-evals.md): the rule that `advisor` keeps the name of Claude Code.
- [ADR 0032](0032-acceptance-in-one-pass.md): the amendments of 2026-11-23 and 2026-11-25 on the advisor of the acceptor.

### Consequences

- Good: no generated file names a feature that Claude Code turns off.
- Good: the prefix of a `strict` project is shorter, because it has no advisor sentences.
- Bad: a project that kept `advisorModel` for its own use loses the key when the value is the generated one. The owner can set it in the user settings.
- Bad: the arms `lean` and `lean-no-advisor` of `eval run --harness` now write the same files.
- Limit: the removal of `advisorModel` reads the value, not the history. If a person sets `advisorModel` to `fable` and `spec-dna.toml` has no entry `advisor`, the next `upgrade` or `init` removes the key, at a level other than `none`. This also hits a project that was set up only with 0.11.0, where spec-dna never wrote the key. `upgrade` prints only `wrote .claude/settings.json` for it.

## Amendments

None.
