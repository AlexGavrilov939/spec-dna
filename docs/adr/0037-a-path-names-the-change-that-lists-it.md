---
status: accepted
---

# 0037. A path names the change that lists it

## Context and Problem Statement

An agent runs `context --path <file>` before it edits a file. When a started change edits the file, its intent, spec and plan say what the edit must do. [ADR 0005](0005-layout-and-layers.md) says: "An `on-request` layer serves a document only when a target names it". The layer `intent` is `on-request` by default, and a code path names no document. Thus `context` counts these documents in one line and serves none (#157).

ADR 0005 has 266 characters of room under the hard budget of 14,000. As in [ADR 0035](0035-summaries-for-a-source-file.md) and [ADR 0036](0036-limits-of-0-8-1.md), this ADR holds the new rule, and ADR 0005 keeps its text. When does a path name a change, and what share of the budget does the change get?

## Considered Options

1. Serve the intent, the spec and the plan of the change, in a share of the budget.
2. Serve only the delta requirements: the section `Delta` of the spec.
3. Serve nothing, and print a note that names the change.

## Decision Outcome

Option 1. The owner chose it on 2026-11-30 (Q14 of [the design of 0.8.2](../design/0.8.2.md)).

### The request and the change

- The rule applies to a request that has at least 1 code path, no document target and no `--query`. The request keeps this class of ADR 0035. A positional path of a document is a document target, so the delta rule below applies only with `--path`.
- A started change has an `accepted` intent, as for SD912. It names a path of the request when one of these is true:
  - The path is in the scope of the plan by the match of SD913: the items of `Files` and the label `Files:` of each task. `shared-paths` has no effect.
  - A valid line of the section `Delta` of the spec has an id that resolves to a document at the path.
- With `--group`, a change whose intent has areas, none of them in the group, names no path.

### The tier `change`

- For the rule of ADR 0005, such a path is a target that names the intent, the spec and the plan of the change. A research document of the folder stays held. The key `context` of the layer has no effect on the rule.
- These documents go to the new tier `change` and to no other tier. They are no entry: they bring no conventions, dependencies, decisions or `linked` stubs, and the 4 rules of ADR 0035 do not read them. The spec holds the delta requirements in its section `Delta`.
- The order of the tier: the changes by slug, and in each change the spec, the plan and the intent, each in heading order. The delta and the files come first, because they say what the edit must do. In the output, the tier comes after all other sections.
- The cap of the tier is a half of the budget, as for the tier `summary`. The tier packs first. It lists the stub lines in its order while they use at most a half of the cap. Then it serves the listed sections in full, in the same order, while the cap has room. In each step, the first section that does not fit stops the step, as in the tier `summary`. `omitted` counts each section with no line.
- The other sections then pack by the rules before this ADR, with the budget less the room of the tier. ADR 0035 applies to this rest.
- The documents of the tier leave the count of the line `on-request, not served`. The line `no document cites or applies to` reads only the sections outside the tier.

### The output

- The text has the note `<!-- started change: <slugs> -->` after the note of the tier `summary`, if any, and before the line of the omitted sections. The slugs are sorted and joined with a comma and a space. `used` does not count the note.
- Each section of the tier has the tier name `change`, also in `units[].tier` of `--json`.
- `--json` has the new key `changes`, the array of the slugs, before `units` and after `summary_by` or, with no `summary_by`, after `omitted`. When no section of a change fits, the key still names the change.
- A request that no started change names has no note and no key. It keeps its output byte for byte, as each request with a document target or with `--query` does.

In this repository, a change has 15 sections: 1,600 to 1,900 characters of stub lines, and 7,600 to 9,600 in full. At 8,000 with 1 change, the tier lists each section and serves 7 or 8 in full: the spec and the start of the plan. With 3 changes, it lists 17 sections, and the third change has only the note. At 4,000 with 1 change, it lists 6 to 8 sections and serves 4 in full.

### Rejected

- Only the delta: the plan holds `Files` and the tasks, and the agent needs a second call for them.
- A note only: the agent needs a second call, and the owner asked for the documents.
- The documents as targets: the request loses the rules of ADR 0035, and the links of the intent bring decisions. With the 3 documents of one change as targets, `context` used 7,935 of 8,000 characters.
- The requirements that the delta changes, in full: they are in other layers, and the line has the id and the hash for `show`.
- No cap: a plan has no default budget, so one change can fill the budget.
- A cap of a quarter: at 8,000, a half of it does not hold the stub lines of one change.
- The tier after the other sections: it gets only the room that they leave, 1,770 of 8,000 characters for `src/evidence.rs` in this repository, and none when the rules fill the budget.

### Consequences

- Good: one call gives the map of the first change by slug that edits the path, and the start of its spec and plan in full.
- Good: `context` reads the scope of a change as SD913 does.
- Bad: while a change names the path, the other sections get only the rest of the budget. The goal of ADR 0035 for the rules applies to this rest.
- Bad: with several changes, the first slugs take the cap. A folder or a glob in `Files` names each file below it.
- Bad: the note adds 25 characters and the slugs, and the key adds its name and the slugs.

## Amends

ADR 0005 is accepted, so this ADR does not edit it. For the request of "The request and the change", these rules apply in place of the named text:

- "Layer graph", "An `on-request` layer serves a document only when a target names it": a path that a started change names is a target that names the intent, the spec and the plan of that change.
- "Consequences", "an `on-request` layer costs one line in `context`": the tier costs at most a half of the budget and the note.
- "Amends", the item of the amendments of 0.2.0 and of code citations, "`context` counts a document of an `on-request` layer ... and does not list it": it does not apply to the tier. Nor does the sentence of ADR 0001 that this item reads, "A citing change or note is only listed".

ADR 0035 keeps its text. Its rules apply to the rest of the budget, without the documents of the tier.

## Amendments

### 2026-12-05: the figures of the example

Status: accepted by the order of the owner of 2026-11-30 to correct the figures of this ADR to what the code gives.

These figures apply in place of the paragraph that starts "In this repository, a change has 15 sections". The figures of that paragraph did not match what the code gives. The request is `context --path Cargo.toml`, a file that the plan of the change lists, with the 0.8.2 binary on the tree of the merge of this ADR (commit 22908727). The change `release-0-8-2` has 9 sections, of 27 to 1,340 characters in full.

- At 8,000 with 1 change, the tier lists the 9 sections and serves 6 in full.
- With 3 changes (the folder of that change, 2 more times), it lists 22 sections and serves 3 in full, and the third change has 4 stub lines.
- At 4,000 with 1 change, it lists the 9 sections and serves 2 in full.
- With 3 changes at 4,000, it lists 10 sections, and the third change has only the note.
