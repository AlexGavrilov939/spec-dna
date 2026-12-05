---
status: approved
---
# A failed row of a parameterised test is an error: SD624: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. It changes one rule of SD624:

Rule 1: A failed case of the set of a tag gives SD624. SD616 stays only where each failed case of the set shares its name, in one report, with a case that did not fail (2 tests with one name, such as 2 classes with the same name in one file, one failed and one passed): the report does not tell which test failed. A name that each case of the set failed is a failure, and a failed case with no such twin gives SD624 also beside a failed case that has one. The cases of a report with no `classname` and no `file` (the line format with no path) are cases of the set too. A wildcard tag (`case:"x*"`) has no twin: each failed case of it gives SD624, as before this change. A case with a `classname` or a `file` that differs from the failed case is no twin: the report tells the tests apart. The 2 cases of one test that the runner repeats (the projects of Playwright) are no twins either, but only for a test that the tag binds with a unique identity. The rows of one parameterised test and the subtests of a Go test have different names, so a failed row or a failed subtest gives SD624. A case that a rule beside the set decided (a second name, or a weak pass beside a failed case) gives SD624 as before. A skipped case and each reason of a tag with no bound case stay SD616.

## Interfaces

- None: no interface document describes `check`. `docs/diagnostics.md` gives the codes and `docs/test-report.md` the bind.

## Decisions

- [[adr/0034-the-identity-of-a-test-case]]

## Concerns

- [x] The spec of `gate-holes` said that a shared set stays SD616, and the code gave the flag `shared` to each set of 2 or more cases, so a failed row stayed SD616. Resolved by the plan: a new flag `clash` decides, and tests show that a failed row and a failed subtest give SD624 and that 2 tests with one name stay SD616.
- [x] The amendment of 2026-11-30 of ADR 0034 says what stays SD616. It needs one sentence for the 2 tests with one name. The word of the owner for the amendments that item A needs covers it. Resolved by the plan: task t3.

## Open questions

- [x] None.
