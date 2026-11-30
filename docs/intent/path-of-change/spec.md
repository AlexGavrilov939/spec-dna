---
status: approved
---
# `context --path` serves the change that names the file: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. For a request with at least 1 code path, no document target and no `--query`, in a project with a started change that names the path, the text output has the note `<!-- started change: <slugs> -->`, the sections of the new tier `change`, and the `--json` output has the key `changes` and the tier name `change` in `units[].tier`. Each other request keeps its output byte for byte. The change adds no code of `check`, no key and no option. [ADR 0037](../../adr/0037-a-path-names-the-change-that-lists-it.md) holds the rules and amends [ADR 0005](../../adr/0005-layout-and-layers.md).

## Interfaces

- None: no interface document describes `context`. `docs/commands.md` describes it as a reference page.

## Decisions

- [[adr/0005-layout-and-layers]]
- [[adr/0035-summaries-for-a-source-file]]
- [[adr/0037-a-path-names-the-change-that-lists-it]]

## Concerns

- [x] The tier takes up to a half of the budget, so the other sections get less. Resolved by the plan: it holds when a test asserts that the output stays inside the budget at 4,000, 8,000 and 20,000, with 1 and with 3 started changes.
- [x] The match of the path must be the match of SD913. Resolved by the plan: it holds when a test covers a file, a folder, a glob and a label `Files:` of a task, and a path that no change names.
- [x] A request that no started change names must keep its output. Resolved by the plan: it holds when the guards compare the bytes of a request with a document target, of a request with `--query` and of a path that no change names with the bytes of the base.
- [x] The retrieval benchmark has document targets, so its numbers must not move. Resolved by the plan: it holds when the numbers of `medium` and `large` at 4,000, 8,000 and 12,000 are equal with the base build and with the change build.

## Open questions

- [x] None. The owner answered Q14 on 2026-11-30.
