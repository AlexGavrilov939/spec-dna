---
status: accepted
class: higher-risk
---
# Sections that a request selects in a short entry

## Intent

After `adopt` gives `applies-to: ["**"]` to a large top file, `context --path <file>` serves only the short entry of that file. The section that cites the file, which `context` served before `adopt`, is gone. Two private projects found this with 0.10.0. A project moves the binding documents into the layers that are always served, and an agent that edits a file then reads less about that file than it read before.

After this change, a section of a rule or top file in a short entry stays in the output when the request selects it. The request selects a section when the section cites a path of the request, or when a `depends-on` entry of an entry document names the section. Such a section packs after all other sections, in the room that they leave, so no other section loses room. The short entry stands only for the other sections. A section that matches `--query` keeps the rule of [ADR 0053](../../adr/0053-rules-that-match-a-query.md).

The class is `higher-risk`: the change edits the packing of the sections of `context`, which is a contract (the change set "Context plan or rank" of `.claude/agents/ownership.md`).

## Why now

0.10.0 is public. The defect makes `adopt` a step back for the most common request of an agent: a code path with no query. A fix in 0.10.1 comes before more projects run `adopt`.

## Out of scope

- The share of the rules and top files, and the form of the short entry. Both stay as [ADR 0045](../../adr/0045-the-adopt-flow-and-the-binding-rules.md) and ADR 0053 set them.
- A `depends-on` entry that names a whole document. Its sections stay in the short entry, as a share keeps the first tier small.
- A section that matches `--query` and does not fit the share (ADR 0053).
- A search with no target.
