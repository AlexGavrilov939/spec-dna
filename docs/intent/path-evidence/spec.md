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

- [x] The tests of part B that assert no summary for a path request in a roll-up tree, or assert the exact output of such a request, can change. Resolved: 1 test changed, `a_planned_document_that_is_not_active_reaches_no_area` of `tests/context_layers.rs`. Its tree has a retired citing document, so no area is reached, and the request now gets the fallback: the test asserts the note `fallback` and no summary of an area in full. The other 62 tests of the file pass with no edit.
- [x] The rule "nearest" takes the tags of all tests of a package for a file in it. A package with many requirements gives many summaries. Resolved: the share of the tier bounds the output. A test asserts that the tier has at most a half of the budget at 4,000, 8,000 and 20,000, for each rule.
- [x] A repository with one package at its root has no rule 2 for a file whose directory has no tests. Resolved: the ADR and `docs/commands.md` state the limit, and rule 3 or rule 4 serves the file. A test covers a package with a manifest and no test.
- [x] The tags are read for a request in a roll-up tree only. Resolved: `context` loads the tags only for a request with a code path, no document target and no `--query` in a tree with a roll-up document. The tests of a document target, of `--query` and of a tree with no roll-up document assert the same output as before, with no note and no key.
- [x] The retrieval benchmark has document targets, so its numbers do not move. Resolved: the synthetic corpora `medium` and `large` give the same `chars_median`, `recall_full_mean` and `precision_mean` with the base build and the change build at 4,000, 8,000 and 12,000. The pull request gives the numbers of the path requests of the new fixture before and after.

## Open questions

- [x] A path with `--query` keeps the rules of ADR 0035. Answer: the task of 2026-11-29 does not ask for the 4 rules there, so this change leaves it. ADR 0035 lists it as an open point.
