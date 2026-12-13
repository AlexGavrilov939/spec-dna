---
status: proposed
---

# 0051. Old change folders and path mentions

## Context and Problem Statement

`import` knows 2 layouts, Spec Kit and OpenSpec. For another layout, it stops with exit code 3 ([ADR 0014](0014-import.md)). A mature project often keeps old change folders in a layout of its own. Such a folder holds a spec, a plan, a task list or a proposal. `check` reads a requirement only in the form `- **<key>**: <sentence>`. It does not read a key in a code span, in a table row, or with no bold. `mv` rewrites links, but not a path in a code span, in prose, in front matter or in `llms.txt`.

The trial of 0.9.3 used a private corpus of about 1,900 documents. 11 of the 19 steps of its migration were by hand or by script. Steps of these 3 kinds were among them.

How does the tool fold old change folders, rewrite requirement lines and rewrite path mentions, and keep each sentence and each id? [Item 5](../dev/0.10.0.md#item-5-old-change-folders-0101) and [item 6](../dev/0.10.0.md#item-6-smaller-changes) of the design of 0.10.0 give the detail. This ADR is for 0.10.1.

## Considered Options

1. `import` proposes a map, and `import folders --map` applies it. Step 3 of `adopt` rewrites requirement lines. `mv` rewrites more path mentions.
2. A reader for each layout that a project uses.
3. A migration by an agent with a skill.

## Decision Outcome

Option 1, in 0.10.1.

### Old change folders

- `import` does not stop on a layout that it does not know. This applies to `import speckit` or `import openspec` on a tree with no source folder of the tool, and to `import folders` with no `--map`. The command writes nothing, exits with code 0 and prints:
  - the folders that look like a change: 2 or more of a spec, a plan, a task list and a proposal;
  - the status words that it found;
  - a proposed map in TOML.
- The 2 other cases of ADR 0014 keep exit code 3: a source folder with no requirement, and a layout of another major version.
- `spec-dna import folders --map <file>` applies the map. The rules of `import` apply. The tree is clean, and the plan and the proof come before the write. It uses `git mv`, deletes nothing and commits nothing. A change of `spec-dna.toml` is a run of its own.
- A shipped folder gives a `requirements` document in its area, and its other files go to `research`. An open folder gives a draft intent, spec and plan, as `import speckit` does today.
- The command writes a research document that lists each file, its destination and each line that it could not fold. A shipped folder is then empty. An open folder keeps its files, and the command prints the `git rm` command, as `import speckit` does. The command does not merge the text into another requirements document.
- Step 2 of `adopt` ([ADR 0045](0045-the-adopt-flow-and-the-binding-rules.md)) runs the same plan.

### Requirement lines

Step 3 of `adopt` rewrites a key in a code span, in a table row, with no bold or with a mark to `- **<key>**: <sentence>`. The sentence stays, so its hash stays. A key that is not a slug needs a pattern of `legacy-keys`. Then the first run writes only `spec-dna.toml`.

### Path mentions in `mv`

- `mv` also rewrites an exact repository path of the moved file in code spans, prose, front matter and `llms.txt`.
- It leaves these mentions, and it lists each one:
  - a file name alone;
  - the locked text of an accepted decision;
  - a path in a requirement sentence. The hash of a requirement covers its sentence, so a rewrite there fails the preservation check of `mv` and SD205.
- The comparison of [ADR 0047](0047-budget-debt-and-the-split-of-a-document.md) also reads an exact path of a file that the diff renames as its new path. Without this rule, a longer path in a document in debt gives SD702 with `growth = 0`, and the preservation check stops the move.

### Rejected

- Option 2: each project has its own layout, and a reader for each one is code for one user. A proposal that writes nothing lets a person check the guess, which is the risk that ADR 0014 names.
- Option 3: a model can change a sentence, and no check proves the result (ADR 0014, option 2).
- A rewrite of a file name alone: the same name can name another file.
- A rewrite in a requirement sentence: the hash changes, so each pin of the requirement becomes stale (SD641).

### Consequences

- Good: an old change folder leaves the corpus with a proof and a record of each file.
- Good: a requirement line in another form becomes a line that `check` reads, with the same sentence.
- Bad: `import` changes an exit code. A tree with no source folder gives 0 and a proposal, not 3. A script that reads the code 3 must read the output.
- Bad: the map and the status words say which folder is shipped. A wrong map moves a folder to the wrong place, and the proof cannot see it.
- Bad: step 3 adds requirements that `check` did not read before. SD921 and the lint then report them, and in `strict` the person writes an intent first.
- Bad: a path in a requirement sentence stays old, and the person rewrites it with a `CHANGE` line.
- Neutral: one new form of `import` with the option `--map`, and a wider rewrite of `mv`. No new code and no new key.

## Amends

ADR 0014 is accepted and locked, so this ADR does not edit it. When the owner accepts this ADR, these rules apply in place of the named text:

- ADR 0014, "Unknown layout", "`import` stops with exit code 3 and writes nothing in 3 cases. The source folder is absent": when the source folder is absent, `import` writes nothing, exits with code 0 and prints the proposed map. The other 2 cases keep exit code 3.
- ADR 0014, "Consequences", "Neutral: the import adds a command and a `--json` shape. It adds no type, no diagnostic code and no key": 0.10.1 adds the source `folders` and the option `--map`.

## Amendments
