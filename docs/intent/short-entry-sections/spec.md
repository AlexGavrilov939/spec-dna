---
status: approved
---
# Sections that a request selects in a short entry: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0053](../../adr/0053-rules-that-match-a-query.md), "Amendment 2026-12-25", gives the reasons.

Rule 1 (a section that cites a path): a request with a code path (a target or `--path`) selects each section of a rule or top file of the first tier that the plan serves as a citing section. These are the sections that cite the path, or an identifier of the file, the requirement sections of the best citing documents, and the sections that cite only a directory of the path, with the limits of the plan. A rule or top file in a short entry keeps each such section out of the entry. The section packs with the other sections, in the tier `cites` and at the place that the tier has, as it did when the document was no rule and no top file. The target of the request thus keeps its room before it.

Rule 2 (a named section): a `depends-on` entry with a section, in an entry document or in a document that the plan serves as a citing document, selects that section of a rule or top file of the first tier. Rule 1 applies to it, with the tier `depends` and its place. A `depends-on` entry with no section selects no section.

Rule 3 (the entry): the title section of a document that the entry has, and a section that the entry has because it matches `--query`, stay in the short entry only, and no section is served twice. A title section that the share leaves out of the entry is a section of rule 1 when the request selects it. The line of the document, the read line, the line of headings and the sections that match `--query` do not change.

Rule 4 (the room): a section of rule 1 or 2 packs in the budget that the tier `change` and the first tier leave. It is in full, or a stub line, or counted in `omitted`, as any other section is. No text is cut.

Rule 5 (the id line): a short entry that has only its id line, and has a section of rule 1 or 2 in the output, goes, as the rule "a document has its line or a section in the output, not both" says today.

Rule 6 (no other change): a first tier in full, a request that selects no section, a search, `stats --order` and `adopt` give the output of 0.10.0. `tests/golden/context-short/fits.txt` does not change.

Rule 7 (the numbers): `used` counts the section. The first line, `--json` `units` and `omitted` show it as for any other section. The key `short` lists the short entries that the output has, so an entry that rule 5 drops is not in it.

## Interfaces

- None: no interface document describes `context`, and `docs/commands.md` describes it. The contract that changes is the section plan of `context`: which sections a short entry leaves to the other tiers.
