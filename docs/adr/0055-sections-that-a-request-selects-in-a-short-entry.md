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
