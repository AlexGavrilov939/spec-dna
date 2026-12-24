# spec-dna, Spec Kit, OpenSpec and Superpowers

This page lets you choose between spec-dna, Spec Kit, OpenSpec and Superpowers, with the source of each claim. We read the public pages of the other 3 tools on 2026-12-11, on their `main` branches: Spec Kit 1.5.0, OpenSpec 2.3.0 and Superpowers 7.0.2. We did not run Spec Kit, OpenSpec or Superpowers for this page.

"Not stated" means that we found no statement on the pages that we read. It does not mean that the tool cannot do it. If a cell is wrong, open an [issue](https://github.com/AlexGavrilov939/spec-dna/issues/new/choose).

## The table

On 2026-12-20, we read again the statements about CI and the 3 lines that the README gives, on Spec Kit 1.5.1, OpenSpec 2.4.1 and Superpowers 7.1.0. The other cells are from 2026-12-11.

| | spec-dna | Spec Kit | OpenSpec | Superpowers |
| --- | --- | --- | --- | --- |
| Writes the spec with the agent | yes | yes | yes | yes, as a design document |
| One current set of requirements | yes | a team choice | yes | not stated |
| A program that fails CI | yes | for its own files | for the form of a spec | not stated |
| Proof from test results | yes, opt-in reports | in the bug process | the agent looks for tests | a task runs its test |
| Independent acceptance | a record that `finish` needs | not stated | advisory | review subagents |
| Control of growth | budgets, limits, deletion | a team policy | archive | clean-up of a workspace |
| Agent team and hooks | Claude Code only | extension hooks | not enforced | subagents, 1 hook |
| Works with any agent | yes, hooks only for Claude Code | yes | yes | 16 harnesses |
| Checks of the work | no model | a model | `validate`: no model; `verify`: a model | reviews by a model |

## Writes the specification with the agent

- Spec Kit: `specify` writes `spec.md` from a description, and `clarify` asks questions ([agentic SDD](https://github.com/github/spec-kit/blob/main/docs/reference/agentic-sdd.md)).
- OpenSpec: `propose` writes the proposal, the specs, the design and the tasks ([the propose skill](https://github.com/Fission-AI/OpenSpec/blob/main/skills/openspec-propose/SKILL.md)).
- Superpowers: `brainstorming` asks questions and writes a design document ([the brainstorming skill](https://github.com/obra/superpowers/blob/main/skills/brainstorming/SKILL.md)).
- spec-dna: the skills `brainstorm`, `specify` and `clarify` ([the change guide](guides/change.md)).

## One current set of requirements after a change

- Spec Kit: the team chooses 1 of 4 persistence models ([persisting specs](https://github.com/github/spec-kit/blob/main/docs/how-to/persisting-specs.md)).
- OpenSpec: `openspec/specs/` is the source of truth, and `archive` merges the delta of a change into it ([concepts](https://github.com/Fission-AI/OpenSpec/blob/main/docs/concepts.md)).
- Superpowers: each topic gets a design document with a date. We found no merged set of requirements ([the brainstorming skill](https://github.com/obra/superpowers/blob/main/skills/brainstorming/SKILL.md)).
- spec-dna: `finish` writes the delta into `docs/` and deletes the folder of the change ([commands](commands.md#finish)).

## A program that fails CI

- Spec Kit: `specify integration status` exits with 1 for an error in its installed files. We found no command in the core that checks a specification ([integration commands](https://github.com/github/spec-kit/blob/main/docs/integrations/cli.md)).
- OpenSpec: `openspec validate` checks the form of specs and changes, and `--archived` checks that the tasks have ticks ([CLI](https://github.com/Fission-AI/OpenSpec/blob/main/docs/cli.md)).
- Superpowers: not stated. Its hook file has 1 hook at the start of a session ([hooks](https://github.com/obra/superpowers/blob/main/hooks/hooks.json)).
- spec-dna: `check` ([diagnostics](diagnostics.md)).

## Proof from test results

- Spec Kit: in the optional bug process, the agent writes `verified`, `partial` or `failed` ([bug fixing](https://github.com/github/spec-kit/blob/main/docs/reference/agentic-bugfix.md)).
- OpenSpec: the skill `verify` asks the agent to look for tests of each scenario ([the verify skill](https://github.com/Fission-AI/OpenSpec/blob/main/skills/openspec-verify-change/SKILL.md)).
- Superpowers: the script `task-done` records a task as done only when its test command passes ([task-done](https://github.com/obra/superpowers/blob/main/skills/executing-plans/scripts/task-done)).
- spec-dna: `check --reports` reads the test reports and ties each requirement to a case. It is off until you set `[evidence] reports` ([test reports](test-report.md)).

## Independent acceptance

- Spec Kit: `converge` has the agent compare the code with the spec, the plan and the tasks. We found no second agent ([converge](https://github.com/github/spec-kit/blob/main/templates/commands/converge.md)).
- OpenSpec: `verify` says "Verification is advisory" ([the verify skill](https://github.com/Fission-AI/OpenSpec/blob/main/skills/openspec-verify-change/SKILL.md)).
- Superpowers: a fresh subagent reviews each task, as its skill says ([subagent development](https://github.com/obra/superpowers/blob/main/skills/subagent-driven-development/SKILL.md)).
- spec-dna: `finish` needs an acceptance record for a higher-risk change, in `standard` and `strict`. The record does not prove who wrote it ([agents](agents.md#what-each-agent-gets)).

## Control of growth

- Spec Kit: archive and deletion are "team-owned policies, not automatic" ([persisting specs](https://github.com/github/spec-kit/blob/main/docs/how-to/persisting-specs.md)).
- OpenSpec: `archive` moves a change to a dated folder ([CLI](https://github.com/Fission-AI/OpenSpec/blob/main/docs/cli.md)). A requirement over 500 characters gets a warning ([the validator](https://github.com/Fission-AI/OpenSpec/blob/main/src/core/validation/validator.ts), [its limits](https://github.com/Fission-AI/OpenSpec/blob/main/src/core/validation/constants.ts)).
- Superpowers: it deletes its work folder after the last review ([subagent development](https://github.com/obra/superpowers/blob/main/skills/subagent-driven-development/SKILL.md)).
- spec-dna: size budgets, a limit of started changes, summaries that go stale, and the deletion of finished folders ([concepts](concepts.md)).

## An agent team and hooks

- Spec Kit: extensions can add hooks around its commands ([extension API](https://github.com/github/spec-kit/blob/main/docs/extensions/api.md)).
- OpenSpec: "lifecycle actions" are instructions at checkpoints ([lifecycle actions](https://openspec.dev/docs/lifecycle-actions)).
- Superpowers: implementer and reviewer subagents, and 1 hook at the start of a session ([subagent development](https://github.com/obra/superpowers/blob/main/skills/subagent-driven-development/SKILL.md)).
- spec-dna: roles, skills and hooks, for Claude Code only ([harness](harness.md)).

## Works with any agent

- Spec Kit: more than 40 agents ([integrations](https://github.com/github/spec-kit/blob/main/docs/integrations/index.md)).
- OpenSpec: more than 30 tools ([supported tools](https://github.com/Fission-AI/OpenSpec/blob/main/docs/supported-tools.md)).
- Superpowers: its README lists 16 harnesses ([README](https://github.com/obra/superpowers/blob/main/README.md)).
- spec-dna: any agent that runs a shell command. The hooks work with Claude Code only ([agents](agents.md)).

## Checks of the work

- Spec Kit: `analyze` and `converge` are instructions that the model of the agent follows ([analyze](https://github.com/github/spec-kit/blob/main/templates/commands/analyze.md)).
- OpenSpec: `validate` is code, and `verify` runs in the agent ([CLI](https://github.com/Fission-AI/OpenSpec/blob/main/docs/cli.md)).
- Superpowers: its reviews are model subagents ([the reviewer prompt](https://github.com/obra/superpowers/blob/main/skills/subagent-driven-development/task-reviewer-prompt.md)).
- spec-dna: `check` and `finish` use no model. `eval run` starts an agent, and it is no check of your documents ([concepts](concepts.md#what-spec-dna-does-not-do)).

Next: [Evidence](evidence.md).
