---
status: accepted
---

# 0053. Rules and top files that match a query

Status: accepted under the owner's word of 2026-12-17.

## Context and Problem Statement

A measurement of the build of 0.10.0 had 144 runs of 12 lookup tasks on a mature product corpus. Arm A had the instructions of the project, and arm B had spec-dna. Arm B cost less, but it gave the right answer less often: 52 against 58. The runs show the cause:

- Each of the 174 calls of `context` in arm B was a search with no target ([ADR 0046](0046-search-with-no-target.md)). The agents often cut the output to its first 40 lines.
- `context` serves 4 documents to each target, with 56,472 characters in all. The budget is 8,000, so no whole document fits. A search lists them, and a request with a target gives them as short entries ([ADR 0045](0045-the-adopt-flow-and-the-binding-rules.md), amendment of 2026-12-16).
- The agent often did not open such a document. In one task, 3 of 6 runs of arm B opened the binding document, against 6 of 6 runs of arm A. Arm B had a median of 10 turns, against 12.
- The adapter skill was loaded in 0 of the 144 runs. The line of `CLAUDE.md` and `AGENTS.md` was in each request.

How does an agent read a binding document that the output lists in short, with no new key, no new option and no model?

## Considered Options

1. A read line in each short entry, the sections of a rule or top file that match the query, and the rule in the line of the agent and in the skill.
2. The agent text only.
3. A larger share for the rules and top files.

## Decision Outcome

Option 1. Each rule of the output applies only to a first tier over its share. The agent text applies in each case.

### The read line

- Each short entry of a first tier over its share has a read line after its id line, with the id of its document:

  ```text
    not the text: read it with `spec-dna show <id>`
  ```

- With its end of line, it has 46 characters and the characters of the id.
- It is a part of the line of the document: it packs with the id line, it is never cut, and `used` counts it. When the id line goes because a section of the document is in the output for another reason, the read line goes with it.
- A short entry of a first tier inside its share has no read line. This is a document with no section, or a document that `[conventions]` names and that gets no other line.
- `--json` has no key for the read line.
- `per_request` has no query. For a first tier over its share, it counts the read lines, so `stats --order` and `adopt` give more characters.

### A request with a target or a `--path`

- A document of the first tier matches when the request has `--query` with 1 or more terms, and 1 or more of its sections has a score above 0 in the rank of the request. A section that `[conventions]` names is not a match.
- With no `--query`, no document matches.
- [The packing of the short entries](../commands.md#the-packing-of-the-short-entries) has 5 steps in place of 4:
  1. The id line and the read line of each document. They are never cut.
  2. The documents that match, the best first: by the score of their best section, then in the order of the layers. A document whose full text fits in the room of the share is in full. Else each of its sections that match is in full in its short entry while the share has room, by score and then in the order of the document. A section that does not fit is not there, and a later one can fit.
  3. The line of headings of each document.
  4. The title section of each document, except a title section that step 2 took.
  5. The full text of each document that is still a short entry, in the order of the layers. It costs its full text less all the parts of its short entry.
- A short entry has its id line, its read line, its line of headings, its title section, then its sections that match. Each such section has its header line, its text and an empty line, as the title section has.
- The short entries with sections that match come first, in the order of step 2. The other short entries follow in the order of the layers. A document in full by step 2 serves its sections in their place, as a document in full by step 5 does.
- `used` counts each section of step 2 with its header line. The counts `sections in full` and `listed` of the first line do not count them.
- `--json`: the items of `short` are in the order of the output. An item gets the key `matched` after `title_section`: the sections of step 2 in their order, each with `id`, `hash`, `chars` and `text`. An item with no such section has no key `matched`.

### A search

- The first list is in short when the full text of its documents is over the share of the budget of the search (`--budget` or `context.budget`). `per_request` gives the full text and the share, here with the budget of the search.
- In short, each item of the first list has the read line after its id line and before its line of headings.
- A document of the first list matches when the list `documents` of the same request would hold it. Rank it with the items of that list by the score of its best section, with a tie by id. It matches when it is one of the first 10, or one of the first 15 with 90% or more of the score of the 10th document. It takes no place, so the list does not change. Each document of the first list is ranked alone.
- In a search, "in full" means the full text of one section of each document that matches: the section of its anchor, or its title section when only the title section matches.
- These sections are in a new part after the first list and before `summaries`, below the line `<!-- rules and top files that match the query -->`. The best document comes first: by score, then by id. Each section has its header line, its text and an empty line, as `context` serves a section. The tier in the header is `rule` for a rule and `applies` for a top file.
- The budget has 3 steps:
  1. The lines of the documents, as before. The lines of the first list and their read lines are never cut.
  2. The sections of the new part, in its order, each while it fits in the room that is left. A section that does not fit is not there, and a later one can fit. The comment line of the part is paid with its first section.
  3. The lines of headings, with the room that is left, as before.
- The lists keep their lines. The line `N more lines did not fit` does not count a section that does not fit.
- The note `no document matches the query` is not there when a document of the first list matches.
- `--json` has the key `matched` after `always`: the sections of the new part in its order, each with `id`, `hash`, `chars` and `text`. A search with no such section has no key `matched`.

### The agent text

The skill was not loaded, so the line of `CLAUDE.md` and `AGENTS.md` carries the rule. In `standard` and `strict`, the line becomes:

```text
Start each task or question with 2-3 searches: `spec-dna context --query "<2-4 words>"`. Before you answer on the subject of a rule marked `not the text`, run `spec-dna show <id>`. Before an edit: `spec-dna context <files>`. Before a commit: `spec-dna check`. Skills: `spec-dna skill show <name>`. Approval commits only on the owner's word in the chat.
```

- With its marker, the line has 396 bytes for 0.10.0 and 398 bytes for `99.99.99`, as the line before this ADR had 394 and 396.
- The line drops the 5 names of the disciplines (`tdd`, `debug`, `verify`, `review` and `execute`). With them and `spec-dna skill show`, the shortest line had 413 bytes. `spec-dna skill list` names them, and the discipline block of the adapter skill keeps their rules.
- The approval rule of the line drops "An agent writes" and "explicitly". Each skill keeps the whole sentence of [ADR 0018](0018-approval-by-a-person.md).
- "2 or 3 searches of 2 to 4 words each" becomes "2-3 searches" and the placeholder `<2-4 words>`.
- Step 1 of the adapter skill ends with these 2 sentences, which add 148 bytes to the skill body:

  ```text
  A rule or top file with the line `not the text` is only a short entry. Before you answer or edit on its subject, read it with `spec-dna show <id>`.
  ```

- The skill description does not change. `init` and `upgrade` write the line into `AGENTS.md` and `CLAUDE.md`, the skill `.claude/skills/spec-dna/SKILL.md`, and its copy `.agents/skills/spec-dna/SKILL.md` when `[harness] agents-skills = true`. SD502 compares each one with the text of the profile.
- `lite` keeps its 3 texts of 0.9.3. Its line names no search and no short entry, so an agent of `lite` sees only the read line of the output.
- In `standard` and `strict`, the arm `without` of `eval run --ab <skill>` no longer changes the line. It changes the discipline block of the adapter skill and the skill folder. In `lite`, it removes an item of the list `Rules:`, as before.

### The output that stays

- A first tier inside its share, and a search with its first list inside the share, give the output of before this ADR, in text and in `--json`.
- A first tier or a first list over its share with no match gives the output of before with one read line for each short entry. The read lines also change `used` and the estimate of tokens. They take room, so a line of headings, a title section or a line of a list can drop. `--json` changes only by `used` and the estimate of tokens.

### Rejected

- Option 2: a text alone serves no text of a rule that matches.
- The rule in the skill only: the skill was loaded in 0 of the 144 runs.
- The 5 names in the line: with the rule on a short entry and `spec-dna skill show`, the line has more than 400 bytes.
- Option 3: the share is a half of the budget already. A larger share takes the room of the target, as the probe of ADR 0045 showed.
- A match by a score above 0 in a search: a long rule has a section with each frequent word, so many queries would match. Nobody measured how many.
- A read line only on a match: then the output does not say that the other short entries are not the text.

### Consequences

- Good: each short entry says that it is not the text, and gives the command that reads it. The line gives the same rule to each request of `standard` and `strict`.
- Good: with `--query`, the sections of a rule or top file that match are in the output, inside the budget, before the other parts.
- Neutral: the new part adds no item of another document to the lists of `--json`, so the count of the search gate of [ADR 0049](0049-the-release-condition-of-0-10-0.md) does not change. A count that also reads the text of the sections does not compare with a count before this ADR.
- Bad: the read lines are never cut. 4 short entries with ids of 20 characters cost 264 characters, and 30 cost about 2,000.
- Bad: a frequent word of the query can match many sections, and they take the room before the lines of headings and the title sections. In the example, the id lines and read lines take about 560 characters of a share of 4,000.
- Bad: in a search, the new part comes before `documents`. A section of about 1,500 characters can have about 20 lines, so the first 40 lines can hold fewer items of `documents`. Nobody measured it. A free check in the lab counts it before the release, and [the dev page](../dev/0.10.0.md) keeps the position open.
- Bad: a rule that the list `documents` would not hold gets no section, also when it binds the task.
- Bad: a request with a target and no `--query` gets no section that matches.
- Bad: the order of the short entries depends on the query, and a change of `--budget` can change the form of the first list of a search.
- Bad: the skill was not loaded, so the line is often the only approval rule that an agent sees, and it does not say "explicitly". `[harness] protect-approvals` still denies the commit.
- Bad: the line does not name the 5 disciplines, and the arm `without` of `eval run --ab` does not change it in `standard` and `strict`. A verdict of such an arm from before this ADR does not compare with one after it.
- Bad: the line of `standard` and `strict` has 2 bytes of room for the version `99.99.99`.
- Neutral: no new key of `spec-dna.toml`, no new option and no new diagnostic code. The key `matched` of `--json` is new in both forms.

## Amends

These rules apply in place of the named text:

- ADR 0045, amendment of 2026-12-16, "Else each document is a short entry" up to "An id line is never cut": a short entry also has the read line and the sections that match. The 5 steps of this ADR pack it, and a read line is never cut either.
- ADR 0045, amendment of 2026-12-16, "Bad: a short entry serves no section that matches `--query`": with `--query`, a short entry serves its sections that match.
- ADR 0046, "The form", item 1, "No section text"; the amendment of 2026-12-15, "Option 1 stays: a search lists documents and serves no section text" and "`--json` keeps its 4 keys"; the amendment of 2026-12-16, "It has no share and no short entry": a search reads the share for its first list, serves the sections of this ADR, and has the key `matched` when it serves one.
- ADR 0046, "The agent text", step 1 of the adapter skill of `standard` and `strict`: step 1 ends with the 2 sentences of this ADR.
- ADR 0046, "The agent text" and the amendment of 2026-12-15, the line of `standard` and `strict` and its byte counts; "Consequences", the items on the 5 skills in the line and on the arm `without`: the line and the rules of this ADR.
- ADR 0010, "Amends", the sentence that starts "The one line that `init` writes", as ADR 0046 amends it: in `standard` and `strict`, the line names the search, the read of a rule marked `not the text`, `context` before an edit, `check` before a commit, `spec-dna skill show <name>` and the approval rule. It does not name the 5 disciplines of D3. In each profile, the line has 400 bytes or fewer, it is one line, and it imports no file.
- ADR 0018, "The line of `AGENTS.md` and each skill hold it": in `standard` and `strict`, the line holds the short form of this ADR. Each skill, and the line of `lite`, hold the whole sentence.

## Amendment 2026-12-17

- Step 2 takes a document in full when its full text less its id line and read line fits in the room left in the share.
- A title section that step 2 takes is in `matched`, its `title_section` is null, and step 4 skips it.
- With a target or a `--path`, only a short entry with no section has an empty line after its lines. An empty line ends each section.
- The read line quotes an id that needs it, as `docs/commands.md` says, so the 46 characters are for an id with no quotes.

## Amendment 2026-12-25

Two private projects ran 0.10.0 and found a defect of the short entry. After `adopt` gives `applies-to: ["**"]` to a large top file, `context --path <file>` served the short entry and no section of the file. 0.10.0 before `adopt` served the section that cites the file. The cause is the form that [ADR 0045](0045-the-adopt-flow-and-the-binding-rules.md), amendment of 2026-12-16, gives to a document over the share ("Else each document is a short entry: the id and title, up to 12 headings and the title section"). `context` kept each other section of the document out of the output, also a section that a later step of the plan selects.

- A section of a rule or top file that the request selects stays out of the short entry. The request selects a section when the section cites a path of the request (by its path or an identifier of the file, with the summary sections of a citing document, and the sections that cite only a directory), or when a `depends-on` entry of an entry document or of a citing document names the section.
- Such a section packs with the other sections, in the tier and at the place that the plan gives it when its document is no rule and no top file, as it packed before the document was always served. So the target of the request keeps its room before it. The share does not hold it. Thus the first tier keeps its bound, and a section that the request selects costs the sections of the later tiers the room that it takes in the whole budget.
- A `depends-on` entry with no section selects no section: the share of the first tier would have no bound otherwise.
- A section that matches `--query` keeps the rule of this ADR. A section that matches and does not fit the share is not there, as before, unless the request also selects it. This is a limit.
- The title section that the entry has stays in the entry. No section is served twice. A title section that the share leaves out of the entry is a section like the others.

This amends ADR 0045, amendment of 2026-12-16, "Else each document is a short entry", and the sentence of `docs/commands.md` "A short entry serves no section but the parts above": a request that selects a section serves it. The share, the read line and the 5 steps of packing do not change.
