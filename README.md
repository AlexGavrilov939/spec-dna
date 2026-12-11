<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg">
  <img alt="The spec-dna logo: a blue strand and a green strand with gray rungs" src="docs/assets/logo.svg" width="64" height="64">
</picture>

# spec-dna

**spec-dna is a linter for the documents that your AI agents work from.**

<!-- site: skip -->
[![CI](https://github.com/AlexGavrilov939/spec-dna/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/AlexGavrilov939/spec-dna/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/AlexGavrilov939/spec-dna)](https://github.com/AlexGavrilov939/spec-dna/releases)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
<!-- site: end -->

An agent reads your requirements and decisions, and it does what they say. But the documents become wrong:

- The code changes, and the text stays old.
- An agent rewrites a decision, so that it agrees with the new code.
- The documents grow, and the agent does not find the rule for its file.

spec-dna checks each change. It stops a rewrite of an accepted decision and a broken link. It warns when a change removes a file or a function that a document names. Before an edit, it gives the agent only the rules and sections for that file.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/demo-dark.svg">
  <img alt="A terminal recording: spec-dna check stops a change that rewrote an accepted decision, then spec-dna context gives the section for one file" src="docs/assets/demo.svg">
</picture>

## Install

On macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/install.sh | sh
```

To read the script before you run it:

```sh
curl -fsSLO https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/install.sh
sh install.sh
```

The script installs the binary to `~/.local/bin` after its SHA-256 sum agrees, and it never uses `sudo`. [Install](docs/install.md) gives Windows, `cargo binstall`, the build from source and the check of the build provenance.

## Quickstart

In your git repository:

```sh
spec-dna init                   # asks first, in a terminal
spec-dna check --all            # checks the whole tree
spec-dna context src/app.py     # the rules for 1 file, before an edit
```

By default, `init` also adds a change process, a harness for Claude Code and eval files. The [quickstart](docs/quickstart.md) shows how to take the checks only.

## What it does

- **Fails only for new problems.** `check` compares your change with its base, so an old repository can start today ([the gate](docs/concepts.md#the-gate)).
- **Gives an agent the rules for a file.** `context` returns the rules and sections for that file. Where the project has summaries of its areas, they come before most of the detail ([context](docs/commands.md#context)).
- **Runs an optional change process.** An intent and a plan, and a spec for a higher-risk change. `finish` applies the requirement edits of the spec ([the change guide](docs/guides/change.md)).
- **Reads your test reports.** A `covers:` tag counts when its test case passed. In `standard` and `strict`, a failed case is an error ([turn reports on](docs/guides/test-reports.md)).
- **Requires an acceptance record.** In `standard` and `strict`, `finish` needs an acceptance record for a higher-risk change, and a second agent writes it ([the record](docs/config.md#the-acceptance-record)).
- **Detects a stale summary.** A summary pins the text that it summarizes. In `standard` and `strict`, `check` fails when that text changes ([roll-up](docs/diagnostics.md#roll-up-sd641-to-sd649)).
- **Proposes the class of a change.** `classify` reads the diff and writes nothing ([classify](docs/commands.md#classify)).
- **Works with any agent.** One line in `AGENTS.md` for each agent that runs shell commands, and skills, hooks and roles for Claude Code ([agents](docs/agents.md)).

spec-dna does not check what the code does. Its checks use no model and no network ([limits](docs/concepts.md#what-spec-dna-does-not-do)).

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/how-it-works-dark.svg">
  <img alt="An agent writes one change: intent.md, spec.md for a higher-risk change only, plan.md, then code and tests, and a second agent accepts a higher-risk change. finish applies the delta to the requirements in docs/ and deletes the folder. check tests the pull request of each step. context gives the agent only the sections that its task needs." src="docs/assets/how-it-works.svg">
</picture>

Your documents stay Markdown files in git, and the folder gives the type. A requirement is a list item with a bold key, and a test links to it with a `covers:` comment. [Concepts](docs/concepts.md) explains the model.

## Spec Kit and OpenSpec

[Spec Kit](https://github.com/github/spec-kit) and [OpenSpec](https://github.com/Fission-AI/OpenSpec) help an agent write specifications. spec-dna checks the documents on each change. You can keep the files of either tool, or import them.

| Tool | Keep its files | Import |
| --- | --- | --- |
| Spec Kit 1.5.0 | test links as `covers: <feature>/spec#FR-001`, renamed cited files, `context` | `spec-dna import speckit` |
| OpenSpec 2.3.0 | links, renamed cited files, `context`; no `covers:` tag, because a requirement is a heading | `spec-dna import openspec` |

Tested on 2026-12-11 with a small project of each tool. [The adoption guide](docs/guides/existing-repo.md#spec-kit-and-openspec) gives the configuration and its limits.

## Status and evidence

- spec-dna is at 0.x. A minor version can rename configuration keys. A diagnostic code keeps its meaning.
- 2 private projects used it through several releases. That use found problems around approval, acceptance and merged work, which later releases fixed. It did not measure whether agents work better there.
- In experiments on a synthetic project, 15 of 15 runs were correct with spec-dna, and 6 of 15 without it. The agents read more tokens with it. [Evidence](docs/evidence.md) gives the method and the limits.

## Commands

| Command | Use it to |
| --- | --- |
| `spec-dna check` | find new problems, before a commit |
| `spec-dna context <file>` | get the sections for a file, before an edit |
| `spec-dna new intent <slug>` | start a change |
| `spec-dna next <slug>` | see the next step of a change |
| `spec-dna finish <slug>` | apply a change and delete its folder |

[Commands](docs/commands.md) gives each command and option.

<!-- site: skip -->
## Documentation

The [documentation site](https://alexgavrilov939.github.io/spec-dna/) has search. The same pages are in [docs/](docs/README.md).

- [Examples](examples/README.md): 3 scripts with their real output.
- [Troubleshooting](docs/troubleshooting.md) and [Diagnostics](docs/diagnostics.md): each code and its fix.
- [Changelog](CHANGELOG.md) and [Decisions](docs/adr/).
- [Support](SUPPORT.md): where to ask a question.

## Contributing

spec-dna is a Rust binary with 4 dependencies and no network code. [CONTRIBUTING.md](CONTRIBUTING.md) starts with your first contribution. Report a vulnerability through [SECURITY.md](SECURITY.md).

## License

[Apache-2.0](LICENSE)
<!-- site: end -->
