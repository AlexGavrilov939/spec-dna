---
status: accepted
class: higher-risk
---
# The section that the target needs comes first

## Intent

With a top file that has `applies-to: ["**"]`, `context --path <file>` can serve the section that cites the file as a stub line only. The default budget of 8000 characters shows this. A budget of 12000 to 20000 serves the same section in full. Two private projects found this with 0.10.1. The first tier (the rules and top files) takes its share and its short entries first. The section that the request needs packs last, in the room that is left, and that room can be too small.

After this change, a section that the request selects in a short entry (a section that cites a path of the request, or that a `depends-on` entry names) comes first and in full, before the other text of the first tier. The other text (headings, title sections, matching sections and whole documents) gets what is left of its share. The id line and the read line of each document stay, as ADR 0053 says. The section takes no room from the sections of the other tiers: if it needs that room, it stays as 0.10.1 serves it.

The class is `higher-risk`: the change edits the section plan of `context`, which is a contract (the change set "Context plan or rank" of `.claude/agents/ownership.md`).

## Why now

0.10.1 is public. The defect hides the text that an agent needs most when it edits a file: the section that cites the file. The fix is an addition on top of the result of 0.10.1, so the risk is small.

## Out of scope

- The share of the rules and top files, and the form of the short entry (ADR 0045, ADR 0053).
- A section that is too large for the budget even with no other text of the first tier. It stays a stub line.
- A `depends-on` entry with no section, and a `applies-to` entry of a document: they select a document, not a section.
- A search with no target.
