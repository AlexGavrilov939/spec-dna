<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/assets/banner-narrow-dark.svg"><source media="(max-width: 600px)" srcset="docs/assets/banner-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.svg">
  <img alt="spec-dna. The agent writes the code. With no approved plan, the check fails." src="docs/assets/banner.svg" width="100%">
</picture>

**Spec-driven development for coding agents. You approve the plan, and a check fails a change that ignores it.**

Use it in a git repository where a coding agent changes the code and a person approves the plan.

[Quickstart](docs/quickstart.md) · [Docs](https://alexgavrilov939.github.io/spec-dna/) · [Commands](docs/commands.md) · [Changelog](CHANGELOG.md)

<!-- site: skip -->
[![CI](https://github.com/AlexGavrilov939/spec-dna/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/AlexGavrilov939/spec-dna/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/AlexGavrilov939/spec-dna)](https://github.com/AlexGavrilov939/spec-dna/releases)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
<!-- site: end -->

## Quickstart

```sh
curl -fsSL https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/install.sh | sh
```

Then, in the root of your git repository, with a clean tree:

```sh
# in a terminal: answer y at the end to write the files
spec-dna init
git add -A && git commit -m "build: adopt spec-dna"
spec-dna check
```

In a terminal, `init` writes nothing until you answer `y`. With no terminal, as when an agent runs it, it writes the defaults at once, so run `spec-dna init --dry-run` first. The install script is for macOS and Linux and never uses `sudo`.

[Install](docs/install.md) has Windows and the other ways, and [your coding agent](docs/install.md#with-your-coding-agent) can do the steps for you.

## One change

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/assets/how-it-works-narrow-dark.svg"><source media="(max-width: 600px)" srcset="docs/assets/how-it-works-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/how-it-works-dark.svg">
  <img alt="One change in 2 steps. First you approve the intent, the plan and, for a higher-risk change, the spec. Then the agent writes the code and the tests, a second agent accepts a higher-risk change, and finish writes the requirements into docs/ and deletes the folder of the change. spec-dna check runs on each pull request." src="docs/assets/how-it-works.svg">
</picture>

You say what you want. The agent writes an intent, a plan and, for a higher-risk change, a spec, and you approve each one before it writes code. At the end, `finish` writes what changed into `docs/requirements/` and deletes the folder of the change, so one set of documents says what is true now.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/demo-dark.svg">
  <img alt="A terminal recording of one change: next shows the missing proof, finish stops with no acceptance record, then finish writes the requirement and deletes the folder" src="docs/assets/demo.svg" width="100%">
</picture>

## Without and with spec-dna

| An agent | Without spec-dna | With spec-dna |
| --- | --- | --- |
| edits a file of a plan that is not approved | the edit is 1 more diff to review | `check` fails (SD910) |
| edits an accepted decision to match its code | a reviewer must notice the edit | `check` fails (SD405) |
| removes a requirement that no approved spec removes | the requirement is gone from the docs | `check` fails (SD205) |
| deletes the folder of an unfinished change | the open tasks and the delta go with it | `check` fails (SD915) |
| leaves the tagged test of a new requirement failed or missing | the tag still looks like proof | with test reports on, `finish` stops (SD617) |
| says "done" with open tasks in its plan | you find out later | `finish` stops and lists the tasks |

The codes are those of `standard`, the default profile; in `lite`, only the second and the last row still stop the agent. [This example](examples/gate/README.md) runs all 6 cases, and a test keeps its output true. The gate works only where something runs it. `init` writes a CI job when the repository has GitHub Actions.

In an experiment on a synthetic project, 15 of 15 runs with spec-dna were correct, against 6 of 15 without it. [Evidence](docs/evidence.md) gives the method and the limits.

## What it is not

- **Not a judge of meaning.** The gate reads files and git. It does not know if a requirement is right, or if the code does what the text says.
- **Not a lock on all code.** Work with no intent and no plan passes the checks of the change process.
- **Not a proof of who approved.** An agent with a shell can run `approve`, so your code host is the control. The profile `strict` adds [a Claude Code hook that denies it](docs/guides/approve.md#change-the-approval-rule).
- **Not a cleanup.** It reports the problems that a change adds. It does not fix old problems.
- **Not for a tiny solo project.** A small script that only you own does not need intents and approvals.
- **Not proven to save time or money.** The release makes no claim that it makes an agent cheaper or faster. [Evidence](docs/evidence.md) gives the measurements.

[What the gate does not catch](docs/concepts.md#what-the-gate-does-not-catch) lists the ways around it.

## Compared with other tools

- [Spec Kit](https://github.com/github/spec-kit) gives processes and templates for spec-driven development. We found no command in its core that checks a specification in CI.
- [OpenSpec](https://github.com/Fission-AI/OpenSpec) also keeps 1 current set of specs and checks their form. We found no check of approvals, locked decisions or test results.
- [Superpowers](https://github.com/obra/superpowers) is a set of skills that the agent follows. spec-dna adds a program, with no model, that fails the pull request.

This is what their pages said on 2026-12-20. [The comparison](docs/comparison.md) gives the sources.

## How it is built

The architecture of this repository is a [LikeC4](https://likec4.dev) model in `docs/system`. `spec-dna system build` exports it, `check` reads the export, and `context` names the element that owns a file. The diagram is the export of the view `overview`. [The system model](docs/guides/system-model.md) shows how to do the same in your project.

```mermaid
---
title: "spec-dna: how a command reaches the repository"
---
graph TB
  SpecdnaCli@{ shape: rectangle, label: "Command line" }
  SpecdnaChange@{ shape: rectangle, label: "Change lifecycle" }
  SpecdnaSystem@{ shape: rectangle, label: "System model" }
  SpecdnaCheck@{ shape: rectangle, label: "Check" }
  Likec4@{ shape: rectangle, label: "LikeC4" }
  SpecdnaCore@{ shape: rectangle, label: "Core" }
  Git@{ shape: rectangle, label: "git" }
  SpecdnaCli -. "`reads the repository`" .-> SpecdnaCore
  SpecdnaCli -. "`check`" .-> SpecdnaCheck
  SpecdnaCheck -. "`reads documents`" .-> SpecdnaCore
  SpecdnaCli -. "`new, approve, accept, finish`" .-> SpecdnaChange
  SpecdnaChange -. "`reads documents`" .-> SpecdnaCore
  SpecdnaChange -. "`gates a change`" .-> SpecdnaCheck
  SpecdnaCli -. "`system build`" .-> SpecdnaSystem
  SpecdnaSystem -. "`reads sources`" .-> SpecdnaCore
  SpecdnaCore -. "`reads`" .-> Git
  SpecdnaSystem -. "`runs`" .-> Likec4
  classDef primary fill:#3b82f6,stroke:#2563eb,color:#eff6ff
  class SpecdnaCli,SpecdnaChange,SpecdnaSystem,SpecdnaCheck,Likec4,SpecdnaCore,Git primary
  linkStyle 0,1,2,3,4,5,6,7,8,9 stroke:#8D8D8D,stroke-dasharray:8 4
```

## Where to go

| You want to | Start here |
| --- | --- |
| try it on a new project | [Your first change](docs/quickstart.md) |
| add it to an existing repository | [Adopt in an existing repository](docs/guides/existing-repo.md) |
| move from Spec Kit or OpenSpec | [Spec Kit and OpenSpec](docs/guides/existing-repo.md#spec-kit-and-openspec) |
| run only the gate in CI | [The gate in CI](docs/guides/ci.md#the-gate-with-no-change-process) |

<!-- site: skip -->
## Documentation

| Part | Pages |
| --- | --- |
| Start | [Install](docs/install.md), [first change](docs/quickstart.md), [existing project](docs/guides/existing-repo.md) |
| Guides | [Approve](docs/guides/approve.md), [test reports](docs/guides/test-reports.md), [acceptance](docs/guides/acceptance.md), [CI](docs/guides/ci.md), [all](docs/README.md) |
| Concepts | [Layout](docs/concepts.md), [change process](docs/lifecycle.md), [the gate](docs/gate.md), [profiles](docs/strictness.md) |
| Reference | [Commands](docs/commands.md), [configuration](docs/config.md), [diagnostics](docs/diagnostics.md), [glossary](docs/glossary.md) |

Also: [examples](examples/README.md), [support](SUPPORT.md), [contributing](CONTRIBUTING.md) and [security](SECURITY.md).

## License

[Apache-2.0](LICENSE)
<!-- site: end -->
