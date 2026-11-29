---
status: approved
---
# Two findings of `check`: a summary with no pin, and a tag above a group: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. It adds the codes SD649 (`summary-no-pin`, rule group `rollup`) and SD623 (`tag-above-group`, rule group `reports`, in `Code::REPORT_CODES`). Each code is off in `lite` and a warning in `standard` and `strict`. SD649 compares with the base by its fingerprint, as SD646 does. SD623 reads the reports only, so it is always new. SD616 and SD617 keep the reason `group`. [The design of 0.8.2](../../design/0.8.2.md) gives the messages.

## Interfaces

- None: no interface document describes `check`. `docs/diagnostics.md` and `docs/profiles.md` list the codes.

## Decisions

- [[adr/0024-test-report-as-evidence]]
- [[adr/0028-roll-up-and-summaries]]

## Concerns

- [x] SD649 must not repeat SD642 or SD646. Resolved by the plan: it holds when a test shows that each case of a summary with no pin gives exactly one of the 3 codes.
- [x] A requirement whose only tag is a group tag gives SD616 and SD623. Resolved by the plan: it holds when a test asserts both.
- [x] The code that the retrieval benchmark and the docs list changes. Resolved by the plan: it holds when `docs/diagnostics.md` and `docs/profiles.md` have the 2 rows and a test of the profile table passes.

## Open questions

- [x] None. The design settles Q13.
