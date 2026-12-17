---
status: accepted
---

# 0045. The `adopt` flow and the binding rules

## Context and Problem Statement

A trial of 0.9.3 used a private corpus of about 1,900 documents. The migration reached 0 errors, but the verdict was "not shown". In 5 of the 11 misses of arm B, 2 documents of binding rules had the type `procedure`, so `context` did not serve them. 11 of the 19 steps of the migration were by hand or by script. A person could not read in numbers what was left to do.

How does a project with many documents put its binding rules into the layers that `context` always serves? The steps must come in the right order, with a proof. How does a person see the order of a corpus?

Constraints: no model and no network in the binary ([ADR 0011](0011-entry-points.md)). The tool never deletes a document and never commits. A change of `spec-dna.toml` is a change of its own (SD503). [The design of 0.10.0](../dev/0.10.0.md) gives the facts and the detail: [the commands](../dev/0.10.0.md#the-commands), [item 1](../dev/0.10.0.md#item-1-binding-rules-in-the-layers-that-are-always-served) and [item 7](../dev/0.10.0.md#item-7-how-ordered-a-corpus-is).

## Considered Options

1. A separate command for each item. Each command is small, but a person must know the order.
2. One command `adopt` that walks a person through the steps. The current commands stay for a later single action.
3. A migration by an agent with a skill and no new code.

## Decision Outcome

Option 2.

### The command

`spec-dna adopt [--dry-run] [--answers <file>]` runs after `init`.

- The steps come in this order. 0.10.0 has steps 1 and 4.
  1. Binding rules and top files.
  2. Old change folders ([ADR 0051](0051-old-change-folders-and-path-mentions.md), 0.10.1).
  3. Requirement lines in other forms (ADR 0051, 0.10.1).
  4. Budget debt ([ADR 0047](0047-budget-debt-and-the-split-of-a-document.md)).
  5. Repeated statements ([ADR 0050](0050-repeated-requirements.md), 0.10.1).
- Each step shows a preview and asks for a confirmation. Without a terminal, the command needs `--answers`, else it stops with exit code 2. The answers file is TOML. A document that the file does not name gets no change.
- It reads the committed tree (`HEAD`), and it refuses a tree that is not clean, also with `--dry-run`, as `import` does. It builds the whole plan, proves it, and then writes. The proof: each id and alias of `HEAD` still resolves. Each requirement of `HEAD` resolves to a requirement with the same `frozen` hash, as in the preservation check of `mv`. The locked text of each accepted decision passes SD405 ([ADR 0048](0048-changes-of-a-document-in-force.md)). Steps 1 and 3 can add a requirement only from a line of `HEAD` with the same sentence. If the proof fails, it writes nothing.
- It moves files with `git mv`. It never commits and never deletes a document.
- A change of `spec-dna.toml` is a run of its own, as in `import`. That run writes only the file. The person commits it and runs `adopt` again.
- At the end, it prints `stats --order` before and after. A second run after the commit changes nothing.
- `--dry-run` prints the plan and writes nothing.
- The exit codes:
  - 0: done, or nothing to change;
  - 1: a tree that is not clean, a stop or a failed proof;
  - 2: usage;
  - 3: configuration, pin or no project;
  - 4: a git error or a write error.

### Step 1: binding rules and top files

- A candidate has 1 or more of 2 signals. `AGENTS.md` or `CLAUDE.md` names it by path or by link. Or its file name or title matches a word list, in English and in the `language` of the project. Examples of words: invariants, principles, rules, glossary, architecture.
- The list shows the candidates with 2 signals first, each with its size. For each one, the person selects a type or no change.
- The list offers only the types that [ADR 0048](0048-changes-of-a-document-in-force.md) allows. A document in force gets the directions of its table. `product`, `system` and `terms` are only for a document that is not in force, and only when the root has no such top file yet.
- A document that is not in force and is over the budget of a type is no candidate for that type. `adopt` refuses it and says to split it first. Its type change compares like a new document, so it gives SD702 ([ADR 0047](0047-budget-debt-and-the-split-of-a-document.md)).
- `adopt` then changes the type with `mv <doc> --type` (ADR 0048), and the file moves to the place of its layer. A top file gets `applies-to: ["**"]`, so that `context` serves it.
- A document in force that becomes a rule over the budget of a rule (6,000 characters) becomes budget debt (ADR 0047), not an error.
- A move into `rules` or `interfaces` changes a high-risk layer. With keyed requirements, SD917 and SD921 apply. They are warnings in `standard`. In `strict` they are errors, and the person writes a `higher-risk` intent first.
- `init` edits no document. When the corpus has 30 documents or more, the limit of the default graph, `init` prints the candidates of step 1 and the command `spec-dna adopt`. Only `adopt` changes a document. This is a choice of the design.

### The rules in `context`

`context <target>` serves the rules before the target, so long rules can push out the sections of the target. In 0.10.0, the first tier of rules and top files gets a cap. It uses at most a half of the budget that the tier `change` leaves ([ADR 0037](0037-a-path-names-the-change-that-lists-it.md)). The cap counts full sections and stubs, as for the tier `summary`. `context` lists the other rule sections as stubs by id.

In a probe on a copy of the trial, the 2 binding documents became `rule`. Then 6 of 10 recorded calls named 1 or more of them, and the output stayed at about 8,300 characters. That probe had no cap. Nobody measured how much of the 2 documents `context` serves with the cap. The free check of [ADR 0049](0049-the-release-condition-of-0-10-0.md) has a target that the calls still name each of them.

### SD907

The new code `SD907` (`always-layer-empty`) is in the group `layers`: off in `lite`, a warning in `standard` and `strict`. It reports a project of 30 documents or more with no document that `context` serves to each target. SD907 counts them as the first tier of `context` does:

- each rule in any layer that is not inactive, with no `applies-to` or with the entry `**`;
- each top file with the entry `**` in `applies-to`.

`context` holds a document of a layer with `context = "on-request"`, so such a document does not count. The finding is on `spec-dna.toml`, as for SD902, so the profile of a root does not apply to it. The code is a warning, because a new rule starts as a warning ([ADR 0003](0003-distribution.md)).

### `stats --order`

`spec-dna stats --order [--list] [--json]` prints:

- the budget debt: the documents and the characters over the hard budget, by type;
- the documents that `context` serves to each target: their count and characters;
- the coverage: the share of active requirements that a summary pins;
- the requirement lines that `check` does not read;
- from 0.10.1, the change folders that are not folded, and the repeated statements.

It reads files and git, and it uses no model. It has no threshold, and its exit code is no gate: 0 printed, 2 usage, 3 configuration, 4 git. `--list` names each item. `--order` and `--sdlc` do not combine, and `stats` with neither stays a usage error. `--json` gives one key for each line.

A migration is done when all of these are true:

- `check --all` has 0 errors.
- `stats --order` shows 1 or more documents that are always served, and no unread requirement line. From 0.10.1, it also shows no change folder outside its layer.
- The person accepts the debt that `stats --order` lists.

### Rejected

- Option 1: the trial shows that the order of the steps is the hard part. A person must learn it from the docs.
- Option 3: the trial did this in part, with 11 of 19 steps by hand or by script. A model can change a sentence, and no check proves the result ([ADR 0014](0014-import.md), option 2).
- A first tier with no cap: in the probe, the rules took the place of other sections.
- A list of candidates from a model: the binary has no model. The word list and the instruction files give signals, and a person confirms each one.
- SD907 as an error: a new rule is a warning in a minor release.
- Step 1 inside `init`: ADR 0001 says that `init` never edits a document. [ADR 0014](0014-import.md), option 4, and [ADR 0009](0009-upgrade-from-0-5.md) rejected a migration inside `init`. A list of candidates keeps these rules true.

### Consequences

- Good: one command with one proof does the steps in the right order, and a second run shows that nothing is left.
- Good: the binding rules reach each agent, and `stats --order` shows the state of the corpus in numbers.
- Bad: the word list finds a document by its name. A binding document with another name needs a selection by hand. In the trial, the list had about 59 candidates for 2 binding documents. The binary has word lists for a fixed set of languages. For another `language`, only the English list and the instruction files count.
- Bad: the default layer `rules` has `max-docs = 30`, so more than 30 rules give SD902. The layer `foundation` has `max-chars = 30,000`.
- Bad: a rule over 6,000 characters is debt, and the first tier serves only a part of it in full. The other sections are stubs.
- Bad: the cap takes room from the target. A request in a project with many rules gets fewer sections of the target.
- Bad: the adoption takes 2 runs and 2 commits or more: `init`, a commit, and then `adopt` on a clean tree. After `init`, SD907 warns until `adopt` runs, or until a person writes a rule.
- Neutral: `adopt` adds a command, an answers file, a `--json` shape and SD907. It adds no type.

## Amends

This ADR amends no accepted text. ADR 0001, amendment of 2026-11-08 (0.2.0), item "Adoption", stays true: `init` never edits a document.

## Amendments

### 2026-12-15: the interface of `adopt` and a line of `stats --order` (0.10.0)

Status: accepted under the owner's word of 2026-12-16.

The build made these choices of the interface. These rules apply in place of the named text:

- "Without a terminal, the command needs `--answers`, else it stops with exit code 2": `--dry-run` also runs with no terminal. A run with nothing to ask needs neither option. Nothing to ask means: no candidate can get a type, no document in debt can be split, and `spec-dna.toml` holds the budget keys.
- "The answers file is TOML": the file has up to 3 tables. `[types]` gives a type or `keep` for a document. `[split]` gives `split` or `keep` for a document. `[budgets]` has one key, `hold`, with the value `true` or `false`. A key of `[types]` or `[split]` names a document by its id, an alias or its path. A bad answers file is a usage error (exit code 2), as it is for `init`. These cases are bad: an unknown table, an unknown key, a key that names no document, and a type that the list does not offer. Each later step adds a table of its own.
- `--json`: one object on one line. [docs/commands.md](../commands.md#the-object-of---json) gives the keys. These keys carry data that the text gives in words:
  - A candidate has `named_by`: the instruction files that name it, or an empty list. It also has `word`: the word of the list in its file name or title, or `null`. These are the 2 signals of step 1.
  - Each item of `changes` has `type`, the new type, next to `to`, the new path.
  - `config_only` is `true` if the run writes only `spec-dna.toml`. It has the meaning of the same key of `import --json`.
  - `order` holds `before` and `after` as `stats --order --json` gives them.
- `stats --order`, the list of lines: a line `no budget` comes after the budget debt. It counts the documents that no budget debt can reach. These are a document of a type with no hard budget (by default `research` and `plan`) and a document with no valid type. The line gives their characters and names the 3 largest. A stub and a generated index do not count. The line also prints with 0 documents.
  - `--json` gives the key `no_budget`, with `documents`, `characters` and `largest`.
  - An entry of `largest`, and an item of `items`, has `path`, `type` and `characters`, as an item of `budget_debt` has. `type` is `none` for a document with no valid type.
  - `--list` names each such document, the largest first, so `items` has `documents` entries. The list has no threshold and no reference size.

Consequences:

- Good: the budget debt does not look small when the largest documents of a corpus have no budget.
- Good: a script reads the signals, the new type and the configuration run, and it does not parse English text.
- Bad: `stats --order` has 1 more line, and `--list` can name many `research` documents.
- Neutral: no new code and no new key of `spec-dna.toml`.

### 2026-12-16: a limit for the rules and top files

Status: accepted under the owner's word of 2026-12-16.

This replaces "The rules in `context`" from "In 0.10.0" to "stubs by id", and "Bad: a rule over 6,000 characters is debt". [The share](../commands.md#the-share-of-the-rules-and-top-files) gives the detail.

- The share is 1/RULE_SHARE of the budget that the tier `change` leaves. It is a half, and a constant. Only a half serves a rule of 3,000 characters in full at the default budget.
- A first tier inside the share is in full. If a document of it then gets no line, the tier packs first.
- Else each document is a short entry: the id and title, up to 12 headings and the title section, then the full text, while the share has room. Short entries pack first. An id line is never cut, so `used` can pass the budget.
- One function gives the form and the characters to `context`, `stats --order` and `adopt`.

Consequences:

- Good: no rule or top file drops out of the output.
- Bad: a short entry serves no section that matches `--query`.

### 2026-12-17

[ADR 0053](0053-rules-that-match-a-query.md) amends this ADR.
