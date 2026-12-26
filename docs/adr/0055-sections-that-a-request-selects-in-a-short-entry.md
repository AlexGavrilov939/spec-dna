---
status: accepted
---

# 0055. Sections that a request selects in a short entry

Status: accepted under the owner's word of 2026-12-25.

## Context and Problem Statement

Two private projects ran 0.10.0 and found a defect. After `adopt` gives `applies-to: ["**"]` to a large top file, `context --path <file>` served the short entry of the file and no section of it. Before `adopt`, the same 0.10.0 build served the section that cites the file.

The cause is the form that [ADR 0045](0045-the-adopt-flow-and-the-binding-rules.md), amendment of 2026-12-16, gives to a document over the share ("Else each document is a short entry: the id and title, up to 12 headings and the title section"), and [ADR 0053](0053-rules-that-match-a-query.md), which adds the sections that match `--query`. `context` kept each other section of such a document out of the output, also a section that a later step of the plan selects for the request.

[ADR 0053](0053-rules-that-match-a-query.md) has no room in its budget for this text, so this ADR amends it.

## Considered Options

1. Put the selected section in the plan a second time, at the place that it had before its document was always served.
2. Pack the selected sections after all other sections, in the room that is left.
3. No change: the short entry stands for the whole document.

## Decision Outcome

Option 2.

- A request selects a section of a rule or top file when the section cites a path of the request (by its path or an identifier of the file, with the requirement and summary sections of a citing document, and the sections that cite only a directory), or when a `depends-on` entry of an entry document, or of a normative and active citing document among the first 5 that the plan reads for dependencies, names the section. A narrative section of a rule that has requirements is selected too.
- If the document is a short entry, the selected section is in the output after all other sections. Each one gets a stub line first, in the order of the steps of the plan. Then each one that can be in full gets its text, in the same order, while the room lasts. A section that has no room is in `omitted`. No text is cut.
- The plan, the rank and the packing of the other sections do not change. Each section that 0.10.0 serves in full is still in full, and a request that selects no section gives the output of 0.10.0.
- A `depends-on` entry with no section selects no section: it names a whole document, and the plan packs that document by its own tier.
- The title section that the entry has, and a section that matches `--query`, stay in the entry. No section is served twice. The id line of the entry stays, unless a convention names a section of its document: then 0.10.0 drops it too.

This amends ADR 0045, amendment of 2026-12-16, "Else each document is a short entry", and the sentence of `docs/commands.md` "A short entry serves no section but the parts above". The share, the read line and the 5 steps of packing do not change.

### Rejected

- Option 1: the checks of the change found that the second item takes room before the target of the request. It also shifts the score of the other sections, and so the rank of a request with `--query`. A target that 0.10.0 serves in full became a stub.
- Option 3: the section that the request needs is missing, as the 2 projects found.

### Consequences

- Good: `context --path <file>` serves the section that cites the file, as it did before `adopt`.
- Good: no other section loses room or rank.
- Bad: when the other sections fill the budget, a selected section has no room and is not in the output. 0.10.0 served no selected section at all. This is a limit.
- Bad: a section that matches `--query` and does not fit the share is still not in the entry, as in ADR 0053. This is a limit too.

## Amendments

### 2026-12-26: the selected section comes before the first tier

Two private projects ran 0.10.1 and found that a selected section can be only a stub line. With a top file that has `applies-to: ["**"]` and the default budget of 8000, `context --path <file>` served the section that cites the file as a stub line. A budget of 12000 to 20000 served it in full.

The cause is the order of the packing. The first tier takes its share first: the id lines, the read lines, the line of headings, the title sections, the sections that match the query and the documents in full. The other sections pack in the room that is left. The selected section packs last, in what remains. A small top file that fits in the share as a whole takes room that the selected section of a large top file needs.

Decision: the selected section comes before the other text of the first tier.

- `context` packs the request as in 0.10.1. If a selected section that can be in full stays a stub line or is in `omitted`, `context` packs the request a second time. The second run takes a part of the share of the first tier away. The other text of the first tier (headings, title sections that cite no path and match no query, documents in full) gets what is left of the share. Each document of the first tier stays in the output, as a short entry with its id line and read line, or in full.
- The second run gives the other sections the room that they had in the first run. The sections of the conventions, the entry, the citing documents, the `applies-to` documents, the dependencies, the decisions and the tier `summary` come out as in 0.10.1. The tier `change` is not part of this rule: it packs before the first tier.
- `context` first takes the whole share. If that result passes the checks below, it looks for a smaller part of the share that gives as many selected sections in full, by halving. The part that it finds is not always the least one, because a smaller part can pass the checks when a larger one fails: this is a limit. If the whole share does not pass the checks, the output is the output of 0.10.1, even when a smaller part would pass: this is a limit too.
- The result of the second run is the output only if at least one selected section that was not in full is now in full, each selected section that was in full is still in full, whichever way the first run served it (the text of a whole document, the title section, a match of `--query`, or the full text of a stub line). The check reads each section of a document of the first tier that cites a path of the request, that matches the query, or that a `depends-on` entry of the first 5 citing documents names, also when the plan limits of the citing documents leave it out of the list of selected sections, each selected section that has a stub line has it or its full text, each document that has a line still has a line, the other sections are as before, and `used` does not pass the budget (or the `used` of 0.10.1). Else the output is the output of 0.10.1. So a request where the large section can be in full only if 2 other selected sections give up their full text gets the output of 0.10.1: this is a limit.
- A selected section that does not fit the budget even with no other text of the first tier stays as 0.10.1 serves it.

`applies-to` selects a document, not a section. A top file that `applies-to` selects is in the first tier in full or as a short entry, and the rules above of ADR 0045 and ADR 0053 pack it. Only a citation or a `depends-on` entry selects a section of it.

#### Consequences

- Good: the section that the request needs is in full when the budget has room for it.
- Good: a request that serves its selected sections in full already, a first tier that fits in the share, a request with no selected section, a search, `stats --order` and `adopt` give the output of 0.10.1.
- Bad: when a selected section needs room, a top file that was in full in 0.10.1 can be a short entry, and a title section or a line of headings can go. The output loses this text for the section that cites the file. This is the decision.
- Bad: the first line and the count `omitted` can change. A section that a short entry serves is not in `omitted`, so a section of a first-tier document that the output no longer serves in full is in no count.
- Bad: the second run costs one more packing of the whole share and then a bisection of it, about 13 more packings at the default budget of 8000. On a synthetic tree of 3 top files, `context --path` took a median of 23.9 ms with 0.10.1 and 22.7 ms with the change (30 runs each).
