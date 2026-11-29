---
status: approved
---
# `evidence run` and the kind of a stamp: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. It adds the command `spec-dna evidence run -- <program> [<arg>...]`, the stamp of version 2 with the keys `kind`, `exit`, `command` and `reused`, the field `reused` of `evidence stamp --json`, the fields `exit` and `kept` of `evidence run --json`, and the code SD622. SD622 is off in `lite` and a warning in `standard` and `strict`. A stamp of version 1 is read as the kind `plain` with no `reused` line. [ADR 0036](../../adr/0036-limits-of-0-8-1.md) holds the rules. The design gives the exit codes of `evidence run` in D102.

## Interfaces

- None: no interface document describes `evidence`. The Delta names the command, the stamp and the code. `docs/commands.md` and `docs/test-report.md` describe them as reference pages.

## Decisions

- [[adr/0024-test-report-as-evidence]]
- [[adr/0036-limits-of-0-8-1]]

## Concerns

- [x] A touch of a code file after the run gives a false SD622. Resolved by the plan: it holds when the docs state this limit and SD622 stays a warning in each profile.
- [x] The documented hook `sh -c '<tests> && spec-dna evidence stamp'` must give no SD622 when the tests write a new report. Resolved by the plan: it holds when a test runs this hook after an edit of code.
- [x] A deterministic report has the same bytes after a new run. Resolved by the plan: it holds when a test asserts no SD622 for it, with modification times that the test sets.
- [x] 0.8.1 reads a stamp of version 2 as SD615. Resolved by the plan: it holds when the docs state that one tree runs one binary, and the design D104 runs the binary of the pin.

## Open questions

- [x] None. The design settles Q1 to Q6.
