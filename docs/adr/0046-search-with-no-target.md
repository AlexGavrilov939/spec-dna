---
status: accepted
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

### 2026-12-15: inactive documents, close scores and short searches

Status: accepted under the owner's word of 2026-12-15.

The owner decided these 3 changes on 2026-12-15. Option 1 stays: a search lists documents and serves no section text. These rules apply in place of the named text.

Inactive documents. This replaces "A document that is not active is out, unless `--include-inactive` is set". An inactive document has the status `superseded`, `retired`, `rejected` or `closed`. From 0.10.1, the status `withdrawn` also makes a document inactive ([ADR 0048](0048-changes-of-a-document-in-force.md)). A rejected or superseded decision says what not to do. [ADR 0001](0001-information-model.md), amendment of 2026-11-08, also lists such a document in `context`.

- A search ranks the inactive and the active documents in one BM25 pool, with or without `--include-inactive`. A stub of `mv` and a generated index stay out.
- With no `--include-inactive`, a fifth part `<!-- inactive documents -->` comes after the part `documents`. It lists at most 3 inactive documents that match, best first. Each line ends with the status and the successors, as a stub line of `context` does.
- The part lists the best 3 inactive documents that match, of each type: also a summary, a `research` document and a document of an `on-request` layer.
- `--json` keeps its 4 keys. The items of the part are in `documents`, after the active items. Thus `documents` holds up to 18 items: up to 15 active ones and up to 3 inactive ones.
- In both modes, the item of an inactive document has 2 more fields after `chars`: `status` and `successors`. `successors` lists the ids of the documents that name it in `supersedes`. The list is empty if there is none. A unit of `context --json` with a target has the same `successors`. An item of an active document has neither field.
- With `--include-inactive`, the lists stay as before.
- The line of `--group` also counts the inactive documents of another area that match.

Close scores. This replaces "at most 10" in item 3 of "The form". After its 10th item, the part `documents` adds each next document with a score of 90% or more of the score of the 10th. It lists 15 at most, also with `--include-inactive`. 90% and 15 are fixed rules of the build, with no key and no option.

On a large corpus, many documents get almost the same score for one query, so a fixed limit of 10 drops documents that the rank cannot tell from the 10th. No measurement gave the 2 numbers. The other parts keep at most 3 documents each.

The agent text of `standard` and `strict`. This replaces the line, its byte counts and the first 2 items of step 1 in "The agent text". The first step of an agent is 2 or 3 searches of 2 to 4 words each, not the whole question. The line:

```text
Start each task or question with 2 or 3 searches of 2 to 4 words each: `spec-dna context --query "<words>"`. Before an edit: `spec-dna context <files>`. Before a commit: `spec-dna check`. Skills: tdd, debug, verify, review, execute (`spec-dna skill show <name>`). An agent writes an approval commit only when the owner says so explicitly in the chat.
```

With its marker, the line has 394 bytes for 0.10.0 and 396 bytes for `99.99.99`. "Not the whole question" does not fit in 400 bytes, so only step 1 says it. The first 2 items of step 1 become 3:

- At the start of each task, also for a question, run 2 or 3 searches before a text search.
- Write 2 to 4 words in each search, not the whole question.
- Use identifiers from the code and terms in the language of the documents.

The skill description and the 3 texts of `lite` do not change.

Consequences:

- Good: a question of the form "is this allowed" gets the rejected and superseded decisions that match, with their successors.
- Good: a document with a score close to the 10th is in the list.
- Bad: the inactive documents change the idf and the mean length of the sections, so the order of the active documents can change.
- Bad: `documents` can have 5 more lines. The inactive part costs at most 3 lines and its comment line. The budget still limits the output.
- Bad: an inactive `research` or `on-request` document can take 1 of the 3 places of a rejected or superseded decision.
- Neutral: a consumer of `--json` tells an inactive item from an active one by the field `status`, in both modes. Each inactive item has about 50 bytes more.
- Bad: the search still does not translate. A query in one language does not find a text in another one, except by identifiers.
- Bad: this replaces "Good: in `standard` and `strict`, each request carries 16 bytes fewer". The line is 38 bytes longer than before this amendment. With the description, each request carries 22 bytes more than in 0.9.3.
- Bad: the search gate of [ADR 0049](0049-the-release-condition-of-0-10-0.md) counts the documents that the output names, with queries from before the new agent text. The output can name 8 more documents, so a count after this amendment does not compare with a count before it.

### 2026-12-16: the first list is never cut

Status: accepted under the owner's word of 2026-12-16.

The [amendment of 2026-12-16 of ADR 0045](0045-the-adopt-flow-and-the-binding-rules.md#2026-12-16-a-limit-for-the-rules-and-top-files) says that no rule or top file drops out of `context`. In a search, this rule applies in place of "The output stays inside `context.budget`": the lines of the first list are never cut, also over the budget, as the first line and the notes. The search keeps its lists, its lines and its rank. It has no share and no short entry, because it serves no section text.

Consequences:

- Good: each rule and top file for each target is in each search.
- Bad: with many such documents, a search can be over its budget.

### 2026-12-17: the rules that match a search

[ADR 0053](0053-rules-that-match-a-query.md) amends "The form", "The agent text", "Consequences" and the amendments of 2026-12-15 and 2026-12-16 of this ADR. A search serves the sections of a rule or top file that matches, and the line tells the agent to read a rule marked `not the text`.
