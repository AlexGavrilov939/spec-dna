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

A coding agent can rewrite what your team agreed. Specifications drift and grow, and nobody knows which document is true. spec-dna takes the agent through each change, keeps one current set of requirements in your repository, and checks fixed rules in CI.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/demo-dark.svg">
  <img alt="A terminal recording of one change: next shows the missing proof, finish stops with no acceptance record, then finish writes the requirement and deletes the folder" src="docs/assets/demo.svg" width="100%">
</picture>

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/install.sh | sh
```

The script, for macOS and Linux, checks the SHA-256 sum, installs to `~/.local/bin` and never uses `sudo`. [Install](docs/install.md) gives Windows, `cargo binstall`, the build from source and the check of the provenance.

Or paste this into your coding agent, in the repository:

```text
Install spec-dna in this repository. Follow
https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/docs/install.md
section "The steps for the agent". Ask me each question there, and wait.
```

## Quickstart

```sh
spec-dna init     # in a terminal: asks, previews, writes; then commit
```

Then tell your agent what to build, for example: "Close the valve when a sensor times out. Use the spec-dna change process." You approve the intent and the plan, and the spec of a higher-risk change. [The first hour](docs/quickstart.md#the-first-hour) shows each step with its real output.

## One change, from the idea to `finish`

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/assets/how-it-works-narrow-dark.svg"><source media="(max-width: 600px)" srcset="docs/assets/how-it-works-narrow.svg">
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

[The lifecycle](docs/lifecycle.md) gives the skills, the commands, the codes and the hooks of each stage.

## Why a gate

Instructions ask an agent to behave. A gate is a program with no model: it reads your files, not the words of the agent. It checks fixed rules. It lets the allowed ways pass: a `REMOVE` line in an approved spec or a superseding decision ends what is [in force](docs/glossary.md), `spec-dna mv` moves it, and `finish` closes a change ([each way](docs/types.md#a-document-in-force)).

| The agent tries to | What stops it | Profiles |
| --- | --- | --- |
| edit the locked text of an accepted decision | SD405 | each one |
| remove or retype an accepted decision, a requirement or a rule, or retire a requirement or a rule | SD202, SD205 | `standard`, `strict`; a warning in `lite` |
| change a file of a plan that nobody approved | SD910 | `standard`, `strict`; a warning in `lite` |
| prove a requirement with a failed test | SD624, from `check --reports` after the tests | `standard`, `strict` |
| run `finish` with open tasks, or delete the folder of the change by hand with an open task or a delta that is not applied | `finish` stops; SD915 | `finish`: each one; SD915: `standard`, `strict`, a warning in `lite` |
| finish a higher-risk change with no [acceptance record](docs/glossary.md) | SD927 | `standard`, `strict` |
| turn a rule off in the same change | SD503 | each one |

The gate works where something runs it. `init` writes a CI job that runs `check` in a repository with GitHub Actions; elsewhere, add it yourself. That job runs no tests: SD624 needs a test job ([turn reports on](docs/guides/test-reports.md)). The gate does not catch everything: for example, an agent can reverse a decision in an amendment. Read [what the gate does not catch](docs/concepts.md#what-the-gate-does-not-catch) before you rely on it.

## The documents stay in order

- A change has a working folder, and `finish` deletes it. git keeps the history.
- `check` reports a 4th [started change](docs/glossary.md) by default (SD912: a warning in `standard`, an error in `strict`).
- Each document has a size budget. Over the hard budget is an error (SD702; a warning in `lite`).
- A summary pins the text that it summarizes. When that text changes, `check` fails (SD641, `standard` and `strict`). You add the summaries with `spec-dna layer add summaries`.
- `context <file>` gives an agent the sections for a file, from the top: stable layers first, and summaries before most of the detail.
- `context --query "<words>"` searches the documents for a task or a question ([search](docs/commands.md#search-with-no-target)). In an existing project, `adopt` puts the binding rules where each agent gets them, and `stats --order` shows what is left ([adopt](docs/commands.md#adopt)).

## Compared with other tools

| | spec-dna | Spec Kit | Open­Spec |
| --- | --- | --- | --- |
| Writes specs | yes | yes | yes |
| One spec set | yes | team choice | yes |
| Fails CI | yes | own files | spec form |
| Test proof | opt-in | bug flow | agent looks |
| 2nd-agent check | record needed | not stated | advice |
| Limits growth | yes | team rule | archive |
| Hooks | Claude Code only | add-ons | not forced |
| Any agent | yes | yes | yes |
| Model judges work | no | yes | in a skill |

We read the pages of the other tools on 2026-12-11. [The comparison](docs/comparison.md) gives the full cells, their sources and a 4th tool, Superpowers. To move from Spec Kit or OpenSpec, run `spec-dna init`, then `spec-dna import speckit` or `spec-dna import openspec` ([the guide](docs/guides/existing-repo.md#spec-kit-and-openspec)). There is no import from Superpowers. To keep another tool and take only the gate, map its folder as a root.

## Update

Run the install line again. Then run `spec-dna upgrade` on a clean tree, and commit the paths that it prints. A project with SHA-256 sums in `spec-dna.toml` needs `--pin-file <spec-dna-pin.toml>`, a file of [the release](https://github.com/AlexGavrilov939/spec-dna/releases) that you install; save it outside the repository. A branch on an older pin (0.8.0 or later) keeps working when that older binary is installed beside the new one ([keep 2 versions](docs/quickstart.md#keep-2-versions)).

## Status and evidence

- spec-dna is at 0.x. A minor version can rename configuration keys. A diagnostic code keeps its meaning.
- 2 private projects used it through several releases. That use found problems around approval, acceptance and merged work, which later releases fixed. It did not measure whether agents work better there.
- In experiments on a synthetic project, 15 of 15 runs were correct with spec-dna, and 6 of 15 without it. The agents read more tokens with it. [Evidence](docs/evidence.md) gives the method and the limits.
- In small evals of the skills, more runs passed the checks with `specify`, `tdd` and `post-mortem`, and `brainstorm`, `clarify` and `write-plan` cost less for each passed run. `execute`, `review`, `verify`, `finish` and `debug` are [`inconclusive`](docs/evidence.md#the-skill-evals).
- The measurement of the model team is [`inconclusive`](docs/evidence.md#the-model-team). On all its runs, the team with the advisor cost 1.5 to 1.9 times as much as the other setups, with no gain on the main measure.

<!-- site: skip -->
## Documentation

The [documentation site](https://alexgavrilov939.github.io/spec-dna/) has search. The same pages are in [docs/](docs/README.md): [examples](examples/README.md), [commands](docs/commands.md), [diagnostics](docs/diagnostics.md), [changelog](CHANGELOG.md) and [support](SUPPORT.md).

## Contributing

spec-dna is a Rust binary with 4 dependencies and no network code. [CONTRIBUTING.md](CONTRIBUTING.md) starts with your first contribution. Report a vulnerability through [SECURITY.md](SECURITY.md).

## License

[Apache-2.0](LICENSE)
<!-- site: end -->
