---
status: approved
---
# `context` for a source file serves the summaries on a real layout: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. It changes how `context` fills the tier `summary` for a request with a code path, no document target and no `--query`, and it adds one diagnostic, SD648. For such a request in a tree with a roll-up document, the text output has one note line `<!-- summary: ... -->` and the `--json` output has the key `summary_by`. Each other request keeps its output byte for byte. SD648 is a warning in `standard` and `strict`, and off in `lite`. [ADR 0035](../../adr/0035-summaries-for-a-source-file.md) holds the rules in its amendment of 2026-11-29. ADR 0035 amends [ADR 0028](../../adr/0028-roll-up-and-summaries.md).

## Interfaces

- None: no interface document describes `context` or `check`. The Delta names the output of `context` and the code SD648.

## Decisions

- [[adr/0028-roll-up-and-summaries]]
- [[adr/0035-summaries-for-a-source-file]]

## Concerns

- [ ] The tests of part B that assert no summary for a path request in a roll-up tree, or assert the exact output of such a request, can change. Resolved when each such test is listed in the pull request with its reason, and none is edited without a reason.
- [ ] The rule "nearest" takes the tags of all tests of a package for a file in it. A package with many requirements gives many summaries. Resolved when the tier stays within its share at 4,000, 8,000 and 20,000, and a test asserts it.
- [ ] A repository with one package at its root has no rule 2 for a file whose directory has no tests. Resolved when the ADR states this limit, and rule 3 or rule 4 serves the file.
- [ ] The tags are read for a request in a roll-up tree only. Resolved when a request with a document target, or a tree with no roll-up document, reads no tag and keeps its output.
- [ ] The retrieval benchmark has document targets, so its numbers do not move. Resolved when the report states this as the regression check and adds the numbers of path requests on the new fixture.

## Open questions

- [ ] A path with `--query`: it keeps the rules of ADR 0035. Does the owner want the 4 rules there? This change leaves it open.
