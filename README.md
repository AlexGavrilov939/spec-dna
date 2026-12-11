<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg">
  <img alt="The spec-dna logo: a blue strand and a green strand with gray rungs" src="docs/assets/logo.svg" width="64" height="64">
</picture>

# spec-dna

**Spec-driven development for coding agents, with a gate they cannot talk their way past.**

<!-- site: skip -->
[![CI](https://github.com/AlexGavrilov939/spec-dna/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/AlexGavrilov939/spec-dna/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/AlexGavrilov939/spec-dna)](https://github.com/AlexGavrilov939/spec-dna/releases)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
<!-- site: end -->

spec-dna takes a coding agent through each change, from the idea to a requirement in your repository. It is for a developer or a team that lets agents write the code and wants the project to stay in order.

## One change, from the idea to `finish`

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/how-it-works-dark.svg">
  <img alt="One change: the intent, the spec for a higher-risk change, the plan, the build with tests first, the proof from test reports, the acceptance by a second agent, and finish. check stands over each step. finish writes the requirements into docs/ and deletes the working folder." src="docs/assets/how-it-works.svg">
</picture>

1. The idea becomes an intent: what you want, and why.
2. A higher-risk change gets a spec: the requirements that it adds, changes or removes.
3. The plan gives the files, the order, the risks and the proof.
4. The agent builds, with the test first.
5. A passed test case proves each requirement, when you turn the test reports on.
6. A second agent accepts a higher-risk change in `standard`, and each change with a plan in `strict`.
7. `finish` writes the requirements into the source of truth and deletes the working folder.

| Stage | Skills | Commands | `check` and `finish` stop or report | Hooks (Claude Code) |
| --- | --- | --- | --- | --- |
| Plan | `brainstorm` | `new intent`, `next` | a class that is too low (SD917) | `protect-approvals` |
| Design | `specify`, `clarify` | `new spec` | an invalid delta (SD914), an open concern (SD919) | `protect-approvals` |
| Build | `write-plan`, `execute` | `new plan`, `context` | code before the approval of its plan (SD910), a file outside the plan (SD913) | `subagent-card`, `return-state` |
| Test | `tdd` | `evidence run`, `check --reports` | no test (SD608), a failed test (SD624) | `protect-tests`, `fix-limit` |
| Deploy | `review`, `verify`, `finish` | `accept`, `finish` | an open task, no acceptance record (SD927) | none |
| Maintain | `post-mortem` | `status`, `stats` | a change with no commit for a long time (SD911, with `check --all`) | none |

The hooks `context-meter` and `fanout-cap` work in each stage, and `protect-approvals` comes with `strict` only. `init` turns on the skills for the profile; `execute`, `verify` and `debug` are off by default. `debug` is for a failure in any stage. In `lite`, most of these codes are off. Some stages are thin. spec-dna does not deploy: its Deploy stage ends at `finish` and the merge. The binary prints no Maintain stage: that row gives the commands for the work after a release, and nothing watches your service.

## See it

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/demo-dark.svg">
  <img alt="A terminal recording of one change: next shows the missing proof, finish stops with no acceptance record, then finish writes the requirement and deletes the folder" src="docs/assets/demo.svg">
</picture>

## Install

On macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/install.sh | sh
```

The script installs to `~/.local/bin` after the SHA-256 sum agrees, and it never uses `sudo`. [Install](docs/install.md) gives the 2-step form, Windows, `cargo binstall`, the build from source and the check of the build provenance.

### Install with your agent

Paste this into your coding agent, in the repository:

```text
Install spec-dna in this repository. Follow
https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/docs/install.md
section "The steps for the agent". Ask me each question there, and wait.
```

## Quickstart

```sh
spec-dna init     # in a terminal: asks, shows a preview, then writes
```

| `init` writes | `lite` | `standard` | `strict` |
| --- | --- | --- | --- |
| Classes of a change | routine, higher-risk | small fix, routine, higher-risk | small fix, routine, higher-risk |
| Skills for Claude Code | 3 | 8 | 8 |
| Roles and hooks for Claude Code | roles, 2 hooks | roles, 6 hooks | roles, 7 hooks |
| `REVIEW.md` and eval files | no | yes | yes |
| A gate on the change process | warns | blocks | blocks |

Then tell your agent what to build, for example: "Close the valve when a sensor times out. Use the spec-dna change process." The agent runs `spec-dna new intent`, and `spec-dna next` names each step after it. You approve the intent, the spec and the plan. [The first hour](docs/quickstart.md#the-first-hour) shows each step with its real output.

## Why a gate

Instructions ask an agent to behave. A gate is a program with no model: it reads your files, not the words of the agent. It checks fixed rules.

| The agent tries to | What stops it | Profiles |
| --- | --- | --- |
| edit the locked text of an accepted decision | SD405 | each one |
| change a file of a plan that nobody approved | SD910 | `standard`, `strict`; a warning in `lite` |
| prove a requirement with a failed test | SD624, from `check --reports` after the tests | `standard`, `strict` |
| run `finish` with open tasks | `finish` stops | each one |
| finish a higher-risk change with no acceptance record | SD927 | `standard`, `strict` |
| turn a rule off in the same change | SD503 | each one |

The gate works where something runs it. `init` writes a CI job that runs `check` in a repository with GitHub Actions; elsewhere, add it yourself. That job runs no tests. For SD624, a job must run your tests and then `spec-dna check --reports --all` ([turn reports on](docs/guides/test-reports.md)).

The gate does not catch everything:

- An agent can reverse a decision in an amendment, or remove one through the front matter in 2 pull requests. A review must catch both.
- Work with no intent and no plan passes the checks of the change process. A file outside a plan is at most a warning (SD913). An edit of a requirement with no intent gives SD921: a warning in `standard`, an error in `strict`.
- A requirement can name its proof with a `verified-by` marker, which runs no test.
- No record proves who wrote it. The agent commits with your identity, so the code host is the control for approvals.
- "Test first" and "cause first" are words in a skill.

With Claude Code, hooks cover a part; [agents](docs/agents.md#the-controls-of-the-claude-code-adapter) lists each one.

## The documents stay in order

- A change has a working folder, and `finish` deletes it. git keeps the history.
- `check` reports a 4th started change by default (SD912: a warning in `standard`, an error in `strict`).
- Each document has a size budget. Over the hard budget is an error (SD702; a warning in `lite`).
- A summary pins the text that it summarizes. When that text changes, `check` fails (SD641, `standard` and `strict`). You add the summaries with `spec-dna layer add summaries`.
- `context <file>` gives an agent the sections for a file, from the top: stable layers first, and summaries before most of the detail.

## Compared with other tools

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

We read the pages of the other tools on 2026-12-11. [The comparison](docs/comparison.md) gives the sources of each cell.

To move from Spec Kit or OpenSpec, run `spec-dna init`, then `spec-dna import speckit` or `spec-dna import openspec` ([the guide](docs/guides/existing-repo.md#spec-kit-and-openspec)). There is no import from Superpowers. To keep another tool and take only the gate, map its folder as a root.

## Update

```sh
curl -fsSL https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/install.sh | sh
spec-dna upgrade     # on a clean tree; commit the paths that it prints
```

A project with SHA-256 sums in `spec-dna.toml` needs `--pin-file`. A branch on an older pin (0.8.0 or later) keeps working when that older binary is installed beside the new one ([keep 2 versions](docs/quickstart.md#keep-2-versions)).

## Status and evidence

- spec-dna is at 0.x. A minor version can rename configuration keys. A diagnostic code keeps its meaning.
- 2 private projects used it through several releases. That use found problems around approval, acceptance and merged work, which later releases fixed. It did not measure whether agents work better there.
- In experiments on a synthetic project, 15 of 15 runs were correct with spec-dna, and 6 of 15 without it. The agents read more tokens with it. [Evidence](docs/evidence.md) gives the method and the limits.

<!-- site: skip -->
## Documentation

The [documentation site](https://alexgavrilov939.github.io/spec-dna/) has search. The same pages are in [docs/](docs/README.md): [examples](examples/README.md), [commands](docs/commands.md), [diagnostics](docs/diagnostics.md), [changelog](CHANGELOG.md) and [support](SUPPORT.md).

## Contributing

spec-dna is a Rust binary with 4 dependencies and no network code. [CONTRIBUTING.md](CONTRIBUTING.md) starts with your first contribution. Report a vulnerability through [SECURITY.md](SECURITY.md).

## License

[Apache-2.0](LICENSE)
<!-- site: end -->
