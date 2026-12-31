---
status: accepted
class: higher-risk
---
# The advisor role leaves the product

## Intent

`init` stops offering the advisor role of Claude Code. It writes no `advisorModel`, no `fallback-advisor` agent and no advisor line in a generated file. A `spec-dna.toml` that still names an advisor model gets the warning SD508, which says that Claude Code turns the advisor feature off on 2027-01-05. `spec-dna upgrade` removes the advisor files and lines that spec-dna generated: `.claude/agents/fallback-advisor.md`, `advisorModel` in `.claude/settings.json` and the advisor lines of the other generated files. It keeps a file with a hand edit and says so with a `kept` line. It does not edit the advisor entry of `spec-dna.toml`. The change is for each project that has a harness, and in particular for a project that set an advisor model.

## Why now

Claude Code turns the experimental advisor feature off on 2027-01-05 for most users. After that date a project that set an advisor model has no advisor tool, and its `CLAUDE.md` line still tells the agent to consult the advisor or to brief `fallback-advisor`. The owner chose to remove the role in 0.11.0 and not to keep the fallback agent. See [ADR 0062](../../adr/0062-the-advisor-role-leaves-the-product.md). Issue 320 holds the sources.

## Out of scope

- The advice of Claude Code to turn the feature on again with an environment variable. spec-dna does not write or document that setting.
- The measures of the advisor in `docs/evals.md`, `docs/transcript.md` and `docs/dev/`. They describe past runs. `spec-dna transcript --cost` still reads the advisor calls of a past session.
- The files of this repository in `.claude/`.
- A change of the configuration file by `upgrade`. The warning SD508 asks the owner to remove the entry.
