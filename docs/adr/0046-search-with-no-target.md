---
status: proposed
---

# 0046. Search with no target

## Context and Problem Statement

In the runs of arm B of the trial of 0.9.3, 84 Bash calls ran `spec-dna`, and 451 calls were text searches. `context` needs a target, so a question with no file to edit has no entry. The agent text says to run `context` when a task edits code or docs, and not for a question. Consider 2 of the 11 misses of arm B. In the probe, 1 query of the agent puts each governing document in the first 10 results.

The corpus was a private corpus of about 1,900 documents. 17 of its 36 governing documents were not in English, but the task questions and 60 of the 61 queries of the agents were. The prefix rule of the rank does not match most inflected forms of a language such as Russian or German.

How does an agent find the governing documents before a text search, with no model, no network and no translation?

Constraints: no model and no network ([ADR 0011](0011-entry-points.md)). The rank stays BM25 on sections, deterministic ([ADR 0001](0001-information-model.md), amendments of 2026-11-07 and 2026-11-08). The line of the agent has 400 bytes or fewer with its marker ([ADR 0010](0010-workflow-pack.md)). [Item 2 of the design of 0.10.0](../dev/0.10.0.md#item-2-search-over-the-whole-corpus) gives the detail.

## Considered Options

1. `context --query` with no target. It lists ids, titles and anchors, and it serves no section text.
2. `context --query` with no target that serves section text, as a request with a target does.
3. A new command `search`.
4. No change of the binary: a better agent text only.

## Decision Outcome

Option 1.

### The form

`spec-dna context --query "<words>"` with no target and no `--path` gives 4 parts:

1. Each rule and top file that `context` serves to each target, as SD907 reads it ([ADR 0045](0045-the-adopt-flow-and-the-binding-rules.md)): id, title, size and section headings. No section text.
2. The summaries that match, at most 3.
3. The documents that match, at most 10: id, type, title, the anchor of the best section and the size.
4. The documents of `research` and of the layers with `context = "on-request"` that match, at most 3, in a part of their own.

- The output stays inside `context.budget`, or `--budget`. A document that is not active is out, unless `--include-inactive` is set. `--group` keeps its meaning.
- `--json` keeps the envelope of `context --json`: `version`, `query`, `budget`, `used` and `estimated_tokens`, with empty `entries` and `paths`. In place of `units`, it gives 4 lists: `always`, `summaries`, `documents` and `on_request`. Each item has `id`, `type`, `title` and `chars`. An item of `always` also has `headings`, and the other items also have `anchor`.
- `context --query` with a target keeps its form of 0.9.3.

### The rank

- BM25 on sections, as today, plus a weight for the title of the document. The build sets the weight with the retrieval benchmark.
- In the probe, the weight on all documents gave 18 of 36 governing documents, against 20 with no weight. With research and report documents out of the list, it gave 22, against 21. Part 4 keeps research documents out of part 3.
- A new rule applies when 1 of 2 words has a letter outside ASCII. Then the 2 words also match if their common prefix has 4 characters or more, and each rest has 3 or fewer. 2 ASCII words keep the rule of today.
- The same input gives the same output.

### The agent text

The owner answered Q8 of the design: `lite` does not change. It keeps the line, the skill description and the skill body of 0.9.3. In `standard` and `strict`, 3 texts change: the line, the skill description and step 1 of the skill body.

The line of `standard` and `strict`:

```text
Start each task or question with `spec-dna context --query "<words>"`. Before an edit: `spec-dna context <files>`. Before a commit: `spec-dna check`. Skills: tdd, debug, verify, review, execute (`spec-dna skill show <name>`). An agent writes an approval commit only when the owner says so explicitly in the chat.
```

With its marker, the line has 356 bytes for 0.10.0 and 358 bytes for the version `99.99.99` that the test uses. The line of 0.9.3 has 397 bytes. The new line drops the 5 short rules of the disciplines. The discipline block of the adapter skill and the 5 skills keep them.

The skill description of `standard` and `strict` names a question. The design gives a draft, which the owner did not approve.

Step 1 of the adapter skill of `standard` and `strict` says:

- At the start of each task, also for a question, run `spec-dna context --query` before a text search.
- Write 3 to 8 words: identifiers from the code and terms in the language of the documents.
- Read a section with `spec-dna show <id>#<anchor>`.
- Before an edit, run `spec-dna context <files>` once, as today.

Today only the skill body has a text for each profile. The line and the skill description are one text for all profiles. The build gives each of them a text for each profile. It freezes the texts of 0.9.3 for `lite`, as it froze the skill body of `lite`. Then `init`, `upgrade` and the adapter check (SD502) read the profile of the project for the line too. [Item 2 of the design](../dev/0.10.0.md#item-2-search-over-the-whole-corpus) lists the functions and the tests.

### Rejected

- Option 2: the section text of 10 documents fills the budget, and the agent reads sections that it does not need. A list costs fewer bytes, and `show` reads one section.
- Option 3: a second command for the same plan and rank. `context` has `--query` already, and the agent text names one command.
- Option 4: the probe found 6 of 36 governing documents with the task question, and 20 of 36 with the queries of the agents. A text alone does not give the second number.
- A translation of the query, embeddings, or a stemmer for each language. Each needs a model, a dependency or a word list for each language.

### Consequences

- Good: a question gets an entry, and a list costs fewer bytes than section text.
- Good: in `standard` and `strict`, each request carries 16 bytes fewer with the draft description. The line is 41 bytes shorter, and the description is 25 bytes longer.
- Good: `lite` keeps its texts, so its line and its skill agree, and a `lite` project sees no change.
- Bad: the search does not translate. A query in one language does not find a text in another one, except by identifiers.
- Bad: the probe is a model of the rank in Python, not the binary. With the queries of the agents, it found 18 to 22 of 36 governing documents in the first 10 results (the design gives each row). The search gate of [ADR 0049](0049-the-release-condition-of-0-10-0.md) needs 25 from the built binary before any paid run.
- Bad: the prefix rule can join 2 words with different meanings.
- Bad: the weight for the title helped only with research and report documents out of the list. On all documents it lowered the result from 20 to 18.
- Bad: in `standard` and `strict`, the line names the 5 skills, not the 5 rules. An agent with no skill folder reads a rule only with `skill show`.
- Bad: the row `agents-line` of the release table of `eval verdict --release` has the measure of the line of 0.9.3. It describes the line of `lite`, and not the new line until a new measure.
- Bad: a `lite` project gets no search in its agent text. It must change its profile, or a person must edit the text.
- Bad: a change of the profile changes the line, so SD502 reports the line until `init` writes it again, as for the skill today.
- Neutral: in `standard` and `strict`, the arm `without` of `eval run --ab <skill>` removes the skill from the list `Skills:` of the line. In `lite`, it removes an item of the list `Rules:`, as today.

## Amends

ADR 0010 is accepted and locked, so this ADR does not edit it. When the owner accepts this ADR, this rule applies in place of the named text:

- ADR 0010, "Amends", the sentence that starts "The one line that `init` writes". In `standard` and `strict`, the line names the search, `context` before an edit and `check` before a commit. It also names the 5 skills of the disciplines and `spec-dna skill show`. The discipline block of the adapter skill keeps the 5 rules. In `lite`, the text of ADR 0010 stays true. In each profile, the line has 400 bytes or fewer, it is one line, and it imports no file.

## Amendments
