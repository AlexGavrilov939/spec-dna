# Concepts

This page lets you say where each document lives, how a change rises into the requirements, and what an agent gets to read. spec-dna is spec-driven development for coding agents, with a gate: a process for each change, and a program that checks each step. [glossary.md](glossary.md) gives the meaning of each term.

## The problem

When AI agents write a large part of the code, the specifications are the main input of each task. Then 4 problems occur:

1. An agent changes a decision that the team accepted. For example, it edits the text of an accepted decision so that the text agrees with its new code. A review can miss this edit.
2. References go stale. A change renames a file or a function, but a document still names the old one.
3. Documents grow. Each task adds text, and nobody removes it. An agent reads whole long files to find one rule.
4. Proposals and plans stay in the tree after the work. An agent cannot tell them from the current truth.

spec-dna gives each change a process and treats the specifications as code. Each document has a type and a stable id. Each requirement has a key and a hash. A check compares each change with its base and reports the change that breaks a rule. The profile says if it also stops it. A change has its own folder, and `finish` deletes the folder when the change is complete.

## Documents and types

The documents are plain Markdown files in git. spec-dna reads their front matter, headings, links, code spans and requirement list items. It needs no database and no service.

Each document has 1 of 16 types. The place of a file gives its type: a file under `rules/` is a `rule`, and `terms.md` is the `terms` document. A `type:` field in the front matter is necessary only where the place gives no type.

| Type | Content | Place in the default graph |
| --- | --- | --- |
| `product`, `system`, `terms` | What the product is, how the system works, the terms of the project | `docs/product.md`, `docs/system.md`, `docs/terms.md` |
| `roadmap`, `questions` | Planned work and open questions | `docs/roadmap.md`, `docs/questions.md` |
| `rule` | Project-wide rules with stable ids | `docs/rules/` |
| `requirements` | The behavior and the constraints of one capability | `docs/requirements/<area>/` |
| `interface` | An API, an event or a tool schema | `docs/interfaces/` |
| `decision` | The reason for a choice (MADR) | `docs/decisions/` |
| `procedure` | A guide or a runbook | `docs/procedures/` |
| `incident` | A post-mortem record of one event | `docs/incidents/` |
| `research` | Material that agents read only on request | `docs/research/` |
| `intent`, `spec`, `plan` | The documents of one change | `docs/intent/<slug>/` |
| `summary` | The short text of one area of the requirements | `docs/summaries/<area>.md`, in the layer `summaries` that `spec-dna layer add summaries` adds |

A new project with fewer than 30 documents gets the small graph. It has no layer for `interface`, `procedure` and `research`, and `spec-dna layer add` adds one.

A `status` field gives the lifecycle of a document, for example `draft`, `active` and `retired`. A status moves forward only. After a decision is `accepted`, its text is locked. A new fact goes into an amendment section, or into a new decision that supersedes the old one. Only a live section, such as `Status`, can change without an amendment.

A mature repository keeps its folders. A root in `spec-dna.toml` maps a folder to a type, so no file has to move.

Reference: [types.md](types.md), [config.md](config.md).

## Ids and requirements

The id of a document is its path in its root, without `.md`, for example `requirements/valves/closing`. A requirement is a list item with a bold key and a BCP 14 keyword, such as SHALL or MUST:

```md
- **sensor-timeout**: When a moisture sensor times out, the controller SHALL close the valve of its bed.
```

The id of this requirement is `requirements/valves/closing#sensor-timeout`. Other documents, tests and changes refer to it by this id.

- **Hash.** spec-dna keeps a hash of each requirement and each section: the first 16 hexadecimal digits of SHA-256 over the normalized text. The key is not part of the hash, so a move or a new key keeps the hash. `spec-dna show <requirement id>` prints the hash of a requirement, and `context` prints the hash of each section.
- **Alias.** `spec-dna mv` moves a document or a requirement and writes the old id as an alias. A reference to the old id continues to resolve.
- **Evidence.** A test links itself to a requirement with a comment such as `# covers: requirements/valves/closing#sensor-timeout`. A document can also name its tests in `verified-by`. `show` lists the tests of each requirement.
- **Code citations.** A code span in a document can name a file or a symbol, such as `src/valves.rs` or `close_valve()`. `check` reports a citation that does not resolve after a change.

Reference: [commands.md](commands.md#show) (`show`, `mv`), [config.md](config.md#evidence), [diagnostics.md](diagnostics.md#code-citations).

## Layers and the graph

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="assets/layout-narrow-dark.svg"><source media="(max-width: 600px)" srcset="assets/layout-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="assets/layout-dark.svg">
  <img alt="Where documents live. Level 0 is the current truth: product.md, system.md and terms.md, then rules, requirements and decisions, and optional summaries. spec-dna context gives these first. Level 1 is the work in progress in docs/intent/, and finish moves its requirements up and deletes the folder. Level 2 holds incidents, the roadmap and questions, which become new intents." src="assets/layout.svg">
</picture>

A layer is a named set of document types. It has a folder, or top files such as `terms.md`. The layers form a graph. An edge `moves-to` means that the text of one layer matures into another layer. For example, an intent moves into requirements and decisions, and an incident moves into a new intent.

The level of a layer is the length of its longest `moves-to` path. Level 0 is the most stable. The layers of level 0 are the stable layers. The current truth of the project, its requirements, rules and interfaces, is in stable layers. This is the default graph:

| Layer | Types | Level | `context` |
| --- | --- | --- | --- |
| `foundation` | `product`, `system`, `terms` | 0 | `always` |
| `rules` | `rule` | 0 | `always` |
| `requirements` | `requirements` | 0 | `always` |
| `interfaces` | `interface` | 0 | `always` |
| `decisions` | `decision` | 0 | `always` |
| `procedures` | `procedure` | 0 | `always` |
| `research` | `research` | 1 | `on-request` |
| `intent` | `intent`, `spec`, `plan` | 1 | `on-request` |
| `incidents` | `incident` | 2 | `on-request` |
| `pending` | `roadmap`, `questions` | 2 | `on-request` |

A change rises through these levels. `finish` writes the requirements of a change into level 0. A summary of an area is optional: it pins the requirements, and `check` reports it as stale when they change (SD641). Edit its text and run `spec-dna refresh <id>` ([the first summary](guides/first-summary.md)).

These rules follow from the graph:

- `context` gives the layers by level, from 0 up.
- A document must not link a document of a less stable layer, unless that layer allows it in `linked-from` (SD901). Thus a stable layer never depends on a proposal.
- A layer can limit its size with `max-docs` and `max-chars` (SD902).
- A layer with `context = "always"` can fill the context with no named target. A top file of `foundation` goes into the context only for its `applies-to` paths.
- The documents of an `on-request` layer go to an agent only when the agent names them.

`init` proposes a small graph of 7 layers for a project with fewer than 30 documents. `spec-dna layer add` adds a layer later, and `spec-dna layer list` shows the layers and their levels.

Reference: [config.md](config.md#the-table-layers), [commands.md](commands.md#layer).

## The gate

`spec-dna check` compares your branch with its base and reports only the problems that the change adds. It is a program with no model. [The gate](gate.md) gives what it finds.

## What the gate does not catch

The gate checks fixed rules on files and git, and it does not read the meaning of a change. [The list of its limits](gate.md#what-the-gate-does-not-catch) is on the page of the gate.

## The change lifecycle

A change is a folder `docs/intent/<slug>/` with an intent, a spec and a plan. `finish` applies it to the requirements and deletes the folder. [The change process](lifecycle.md) gives the classes, the approvals and the stages.

## Context

`spec-dna context <file>` gives an agent the sections that apply to the files that it will change. Examples are the requirements that cite the file, the rules whose `applies-to` matches the path, and the summaries of the linked decisions. `context` gives the layers by level, so it gives the stable layers first. If the project has summaries, `context` gives the summaries of the areas that the request reaches before the layers. They use at most a half of the budget.

The unit is a section, with its id and its hash. Thus an agent can cite what it read. A spec names the hash of each requirement that it changes, and `finish` stops if that text changed after the author read it (SD914). A budget limits the size of the output. `context` lists a section that does not fit with its id, hash and size. It counts the documents of `on-request` layers in one line and does not give them.

The rules and top files are in full only inside a share of the budget that the tier `change` leaves. Above it, each one is a short entry (its id, its title, a line `not the text` that gives the command `spec-dna show <id>`, its headings and its title section) or, while the share has room, in full. With `--query`, a rule or top file whose sections match the query comes first. No rule or top file drops out of the output ([commands.md](commands.md#the-share-of-the-rules-and-top-files)).

`spec-dna context --query "<words>"` with no target is a search over the whole corpus. It lists the rules that apply to each target and the documents that match. It gives the text of the best section of each rule or top file that matches, and no other section text ([commands.md](commands.md#search-with-no-target)). It does not translate: a query in one language does not find a text in another one, except by identifiers.

`spec-dna show <id>` gives one whole document. It also works for a document of an `on-request` layer.

Reference: [commands.md](commands.md#context).

## Agents and adapters

spec-dna is a command-line tool, so each agent that can run a shell command can use it. In `standard` and `strict`, the agent follows 3 steps. It runs `spec-dna context --query "<words>"` at the start of each task. It runs `spec-dna context <file>` before an edit, and `spec-dna check` before the work is complete. In `lite`, it follows the last 2 steps. `spec-dna init` writes these steps into the instruction file of the agent. Codex, Cursor and many other agents read `AGENTS.md`, and Claude Code reads `CLAUDE.md`.

For Claude Code, more adapters add the spec-dna skill, a harness and evals. The harness has roles with their models, the 11 skills of the workflow pack, hooks and `REVIEW.md`. [agents.md](agents.md) lists the parts for each agent.

`check` reports a generated file that a person edited (SD501), so the files of an adapter stay in agreement with the configuration.

Reference: [agents.md](agents.md), [harness.md](harness.md), [evals.md](evals.md).

## What spec-dna does not do

- It uses no network and no language model. The one exception is `eval run`, which starts an agent.
- It does not write the specifications. An agent or a person writes them, and spec-dna checks them.
- It does not know who approved a change. The branch protection of the repository decides who can merge.
- It does not read pull request data, CI logs or an issue tracker. `stats --sdlc` marks the indicators that need them as `n/a`.
- It never changes a requirement to agree with the code. `finish` is the only command that deletes documents. It deletes only the folder of a change.

Next: [The change process](lifecycle.md).
