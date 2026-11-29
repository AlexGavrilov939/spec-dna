---
status: accepted
---

# 0035. Summaries in `context` for a source file

## Context and Problem Statement

[ADR 0028](0028-roll-up-and-summaries.md) gives `context` the tier `summary`. The main use of `context` is a file that an agent edits. For such a request, `context <file>` serves no section of the tier at the budgets 4,000, 8,000, 12,000 and 20,000 on the fixture of D101, a project with a mature layer graph ([D101 of part B of 0.8.1](../design/0.8.1-b.md#d101-the-best-detail-section-then-the-tier-then-the-rest)). A request with no document target has no entry. Thus the tier comes after the rules and after each citing section in the packing order, and these sections fill the budget.

ADR 0028 has 13 characters of room under its hard budget of 14,000. On 2026-11-27 the owner chose a new ADR for the new rules. Thus ADR 0028 keeps its text, and the budgets do not change.

## Decision Outcome

These rules apply to a request that has a code path and no document target, when the chain of the tier is not empty. A request with a document target, also with `--path`, keeps the rules of ADR 0028 and of its amendment of 2026-11-24. A tree with no roll-up document has no tier, and its output does not change.

- The output order does not change. In the packing order, the tier comes after the best detail section and before all other sections, the first tier included. The best detail section is the first section after the first tier that `context` can serve in full. Usually it is the best section that cites the path.
- The share of the tier is at most a half of the budget, and it never takes the room of the best detail section. In these limits, the share is the room that the first tier and the best detail section leave, but it is never less than the floor.
- The floor is the room of the title sections of the chain: the first title section of the fill order in full, and one stub line for each other title section. It is at most a quarter of the budget. If the first title section is larger than a quarter of the budget, the floor is the stub lines of the title sections only. Thus a project with many rules still gets the summary of an area. Its rules lose at most the room of the best detail section and of the floor.
- The fill order of the amendment of 2026-11-24 of ADR 0028 does not change.

### Rejected

- A tier after the rules: with 40 rule sections, the share at 8,000 is 39 characters, and the tier serves nothing.
- No floor: the same result.
- A floor of a flat quarter of the budget: it takes more room of the rules than the title sections need.
- A tier before the best detail section: the agent can lose the requirement of the file that it edits.

### Consequences

- Good: a project with summaries gets the summary of the area of a file, also with many rules.
- Bad: the tier takes room of the citing sections after the best one. At a small budget, the rules lose the room of the best detail section and of the floor. Each section that is not in full stays listed while the map has room.
- Neutral: the output order, the form of the text and the form of `--json` do not change.

## Amends

ADR 0028 is accepted, so this ADR does not edit it. For the requests of the section "Decision Outcome", its rules apply in place of the section "`context`" of ADR 0028 and of the item "`context`" of its amendment of 2026-11-24, except the fill order.

## Amendments

### 2026-11-28: no new rule under `--query`, and the bound on the rules as a goal

Status: accepted by 3 answers of the owner of 2026-11-28: a request with `--query` keeps the behavior from before this ADR, and the bound on the rules is a goal.

These rules apply in place of the named text of "Decision Outcome".

- The sentence "These rules apply to a request that has a code path and no document target, when the chain of the tier is not empty": the request also has no `--query`. A request with `--query` keeps the rules of ADR 0028 and of its amendment of 2026-11-24, as a request with a document target does. Thus its tier gets only the room that the sections before it in the packing order leave.
- The sentence "Its rules lose at most the room of the best detail section and of the floor": this is a goal, not a guarantee. The loss of the rules is the room that their sections have in the output, against the same tree with no roll-up. A stub line that a rule keeps is no part of its loss. The stub lines of the tier come first in the map, so at a tight budget a rule can get no line and be absent from the output. A section is also in full or not. With no query, the rules lose more than the goal in 7 of 225 cells of the made-up trees of the build, by at most 126 characters, and in 46 of 672 cells of the random trees of `checker`, by at most 347 characters. In some of these cells a rule is absent from the output.

### 2026-11-29: the summary for a source file on a real layout

Status: accepted by the owner in the task of 2026-11-29 (part C of 0.8.1)

On a real project, `context --path <source file>` served no section of the tier `summary` for any source file. On that layout, a requirement document states behavior and cites no source path. A `covers:` tag in a test file of the same package links the code to a requirement. The documents that cite a source file are an interface, the `system` document, the terms and a decision. The area summaries have pins, and the `system` document rests on them. The `applies-to` of a summary has no effect on `context`. The change `path-evidence` builds this amendment.

These rules apply in place of the named text.

- "Decision Outcome", the sentence "These rules apply to a request that has a code path and no document target, when the chain of the tier is not empty", with the amendment of 2026-11-28: these rules apply to a request that has at least 1 code path, no document target and no `--query`, in a tree that has a roll-up document. The sentence "A tree with no roll-up document has no tier, and its output does not change" stays.
- The chain of the tier for such a request: the 4 rules below fill it, not only the documents that cite the path.
- The item "The fill order of the amendment of 2026-11-24 of ADR 0028 does not change", and the words "except the fill order" of "Amends": they stay true for rules 1 to 3. Rule 4 has its own fill order.
- "Consequences", the item "Neutral: the output order, the form of the text and the form of `--json` do not change": such a request gets one note line and one key. Each other request and each other tree keeps its output byte for byte.

The tier `summary` takes the first of these 4 rules that gives a result:

1. Explicit: each active summary with an entry of `applies-to` that matches a path of the request. The match is the match of `applies-to` (`matches_scope` of `src/glob.rs`): a glob matches the whole path, and a plain value matches the path or a directory above it.
2. Evidence: the `covers:` tags, full and partial, of the test files under the nearest directory of the path. Each tag that resolves to a requirement names one. `[evidence] tests` selects the test files, as for `check`. With several paths, the requirements are the union over the paths. The rule chooses each active summary that rests on one of these requirements by a resolved pin, to the requirement or to its document.
3. Citation: the chain as part B built it. It has the summaries of the areas of the source documents that the plan serves and of the areas above them, and each active `system` and `product` document with `rests-on`. The source documents of the plan include those that cite the path.
4. Fallback: the title section of each active `product` and `system` roll-up document, in full if it fits, and one stub line for the title section of each active area summary. The tier never serves that section in full. The fill order is `product`, `system`, then the area lines by id. A section that another tier plans, such as a citing section of a `system` document or of a summary, stays in its own tier, and the fallback adds no second unit for it. A title section that only the tier `more` or `linked` plans moves to the tier `summary`. The tier cuts the lines that do not fit its share from the end of this order, and `omitted` counts them.

A rule of 1 to 3 gives a result when it chooses at least 1 area summary: a document of the type `summary`, not `system` or `product`. Thus a chain of rule 3 with only `system` and `product` documents is no result. Rule 4 is the last: it applies when it has any active roll-up document that is not held, and `none` means that it has none. Rules 1, 2 and 4 take no held or inactive document. A stale summary of rule 1 or 2 keeps the word `stale`.

The nearest directory of a path:

- Take the directories of the path one by one, from its own directory up. Never take the root of the repository.
- Stop after the first directory that holds a package manifest, and take that directory too. The manifests are `package.json`, `Cargo.toml`, `go.mod`, `pyproject.toml`, `setup.py`, `pom.xml`, `build.gradle`, `build.gradle.kts`, `mix.exs`, `composer.json` and `Gemfile`.
- The nearest directory is the first of these directories whose subtree, at any depth, holds a test file with at least 1 tag that resolves to a requirement. The requirements are those of all such tags under it. Skip a directory with no such tag. If no directory has one, rule 2 gives no result.
- A path is a directory if no tracked file has its name and tracked files are below it. Then the first directory is the path itself.

The chain up, for rules 1 and 2 only: add each active roll-up document (`summary`, `system` or `product`, not held and not an entry) that rests by a resolved pin on a document of the set: the chosen summaries and the documents that this step adds. Do this again until no new document comes. Rule 3 keeps its chain. For rules 1 to 3, the share of the tier and the fill order of ADR 0028 do not change. The floor of this ADR applies to the 4 rules: the room of the title sections of the chain. For rule 4, the area lines count as stub lines.

The output of such a request in a tree with a roll-up document names the rule. The text has one note line after the stub lists and before the line of the omitted sections, which exists only when sections are omitted. `used` does not count the note: `<!-- summary: applies-to -->`, `<!-- summary: evidence, tests under <directories> -->`, the nearest directories of the paths that have a tag, sorted and joined with a comma and a space, `<!-- summary: citation -->`, `<!-- summary: fallback -->` or `<!-- summary: none -->`. `none` means that no roll-up document is active. The `--json` output has the new key `summary_by` after `omitted` and before `units`, with the value `applies-to`, `evidence`, `citation`, `fallback` or `none`. A consumer that ignores an unknown key sees no change.

`context` reads the tags (`evidence::load`) only for such a request in a tree with a roll-up document. Thus each other request reads no tag.

SD648 `summary-applies-to-unmatched`: `check` gives a warning for each entry of `applies-to` of a summary that matches no tracked file. An entry that is no repository path also gets SD648: an empty entry, an absolute path, a path with a backslash, or a path with `..`. Rule 1 ignores such an entry. SD648 is in the rule group `rollup`: off in `lite`, a warning in `standard` and `strict`.

This amendment does not edit ADR 0028 or the other text of ADR 0035.

Rejected:

- A climb up to the root of the repository: the root holds each test, so a file with no test near it gets the requirements of each package.
- The area folder in place of the pins for rule 2: the pins are the link that `check` keeps true, and they resolve the aliases of a moved requirement. A folder is a second link that can disagree with the pins.
- All area summaries in full as the fallback: the text of a few summaries fills the share, and no rule chose them for the file. One stub line for each area lets the agent read the summary that it needs with `show`.
- A score of the distance between the tests and the path: it needs weights and a cut, and no evidence gives them. The note cannot name the reason for a score.
- The `applies-to` of `system` and `product` documents in rule 1: these documents already enter the tier `applies` by their `applies-to`.

Consequences:

- Good: on the real layout, a source file with tests near it gets the summary of its area by rule 2. Each other source file gets the map of rule 4.
- Good: the note and the key say which rule filled the tier, so a test or an agent can see why a summary came.
- Good: the `applies-to` of a summary has an effect, and SD648 finds an entry that matches nothing.
- Bad: a package with no test file and no manifest, below a directory with tests of other code, gets the requirements of those tests.
- Bad: a repository with one package at its root has no rule 2 for a source file whose directory has no tests. Rule 3 or rule 4 then applies.
- Bad: the 4 rules are 4 places to read for a reader who asks why a summary came.
- Bad: in a tree with a roll-up document, each such request has a tier, because rule 4 applies when no other rule does. The stub lines of the tier come first in the map pass, so they can take the room of other stub lines. Each such request also reads the tags.
- Bad: the note line adds 22 to 28 characters, or 40 and the directory for rule 2. The key adds its name and value to `--json`.
- Neutral: the counts of the amendment of 2026-11-28 come from the rules before this amendment.

Open points:

- A path with `--query`: the 4 rules do not apply, and the request keeps the rules of ADR 0028.
- The order of several summaries in one depth: it stays by id.
- The requirement sections of the tests near the file, as sections of the tier `cites`: this amendment serves summaries only.
