---
status: approved
---
# Sections that a request selects in a short entry: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0055](../../adr/0055-sections-that-a-request-selects-in-a-short-entry.md) gives the reasons.

Rule 1 (a section that cites a path): a request with a code path (a target or `--path`) selects each section of a rule or top file that the plan serves as a citing section. These are the sections that cite the path, or an identifier of the file, the requirement sections and the summary sections of the best citing documents, and the sections that cite only a directory of the path, with the limits of the plan. A narrative section of a rule that has requirements is selected too. The plan does not change: it has the same sections, in the same order, as in 0.10.0.

Rule 2 (a named section): a `depends-on` entry with a section, in an entry document, or in a normative and active document that the plan serves as a citing document, among the first 5 that it reads for dependencies, selects that section of a rule or top file. A `depends-on` entry with no section selects no section.

Rule 3 (the entry): the title section of a document that the entry has, and a section that the entry has because it matches `--query`, stay in the short entry only, and no section is served twice. A title section that the share leaves out of the entry is a section of rule 1 when the request selects it. The line of the document, the read line, the line of headings and the sections that match `--query` do not change.

Rule 4 (the room): a section that rule 1 or 2 selects, and whose document is a short entry, packs after all other sections, in the room that they leave. It does not change the rank, the score or the packing of any other section. First each such section gets a stub line, in the order of the steps of the plan. Then each one that can be in full gets its text, in the same order, while the room lasts. A section that has no room is counted in `omitted`. No text is cut. So each section that 0.10.0 serves in full is in full, and a request that selects no section gives the output of 0.10.0.

Rule 5 (the id line): the short entry keeps its id line, its read line and its other parts when a selected section is in the output. If a convention names a section of the document, 0.10.0 drops the id line, and it is dropped now too. The key `short` lists the same entries as in 0.10.0.

Rule 6 (no other change): a first tier in full, a request that selects no section, a search and `stats --order` and `adopt` give the output of 0.10.0. `tests/golden/context-short/fits.txt` does not change.

Rule 7 (the numbers): `used` counts the section. The first line, `--json` `units` and `omitted` show it as for any other section.

Limit, shared with 0.10.0: a section that matches `--query` and does not fit the share is not in the entry. A selected section that has no room is not in the output.

## Interfaces

- None: no interface document describes `context`, and `docs/commands.md` describes it. The contract that changes is the packing of `context`: which sections a short entry leaves to the other tiers, and in which room they pack.
