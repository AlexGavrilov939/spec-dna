---
status: approved
---
# The first summary, the cost of a session, `outline` for shell and YAML, and the notes of `upgrade`: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. It adds the option `--change <slug>` of `transcript --cost`, the value `unassigned` and the rows for advisor calls by class in its output (text and `--json`), the field `notes` of `upgrade --json`, the 2 note lines of `upgrade` (the files that name the old version, and the acceptance records that stay valid), and the outline rules for shell and YAML. It adds no code of `check`. Each other output keeps its bytes.

## Interfaces

- None: no interface document describes these commands. `docs/commands.md`, `docs/transcript.md` and `docs/guides/` describe them as reference pages and guides.

## Decisions

- [[adr/0036-limits-of-0-8-1]]

## Concerns

- [x] The rule of the assignment of a session must be exact and testable. Resolved by the plan: it holds when `docs/transcript.md` gives the rule in order (the option, the branch, the paths) and a test covers each step with 2 changes.
- [x] `upgrade` must edit no file outside its set. Resolved by the plan: it holds when a test compares the tree after `upgrade` with the list of its own files.
- [x] An outline of a long file must stay short. Resolved by the plan: it holds when a test asserts the size of the output for a long script and a long YAML file.
- [x] The first summary in one pull request is blocked by SD503 if the layer and the summary change together. Resolved by the plan: it holds when the guide gives the order that the rules of ADR 0013 allow, or the report names the rule that blocks it.

## Open questions

- [x] None.
