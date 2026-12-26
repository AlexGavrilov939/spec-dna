---
status: approved
---
# The section that the target needs comes first: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0055](../../adr/0055-sections-that-a-request-selects-in-a-short-entry.md), "Amendment 2026-12-26", gives the reasons.

Rule 1 (the section first): a section of a rule or top file that the request selects (rules 1 and 2 of ADR 0055) is served in full when its full text fits in the budget that is left after these parts: the id line and the read line of each short entry, and the sections of the other tiers. The other text of the first tier gets what is left of its share: the sections that match `--query`, the line of headings, the title section and the documents in full, in the order of ADR 0053.

Rule 2 (the other tiers): the sections of the other tiers (the conventions, the entry, the citing documents, the `applies-to` documents, the dependencies, the decisions, the tier `summary` and the tier `change`) are in the output as 0.10.1 serves them: the same sections in full, the same stub lines, the same count in `omitted`.

Rule 3 (only a gain): a selected section that 0.10.1 serves in full is in full. The result has more selected sections in full than the result of 0.10.1, or it is the result of 0.10.1.

Rule 4 (the least change): the first tier gives up only the room that the selected sections need. A request that serves each selected section in full already, a tier that fits in the share, a request with no selected section, a search, `stats --order` and `adopt` give the output of 0.10.1.

Rule 5 (the numbers): `used` counts each section once. It does not pass the budget, unless it passed it in 0.10.1.

## Interfaces

- None: no interface document describes `context`, and `docs/commands.md` describes it. The contract that changes is the section plan of `context`: which text of the first tier gives room to a selected section.
