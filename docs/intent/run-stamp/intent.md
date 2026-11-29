---
status: accepted
class: higher-risk
---
# `evidence run` and the kind of a stamp

## Intent

A stamp proves that the tests ran on the code tree. `spec-dna evidence run -- <program> [<arg>...]` runs the tests and writes the stamps of the reports of that run in one process. The stamp records its kind, `run` or `plain`, the exit code and the command. The plain `evidence stamp` stays valid. When it stamps a report that is older than the code tree, the stamp holds the line `reused`, and `check --reports` gives the new warning SD622. [ADR 0036](../../adr/0036-limits-of-0-8-1.md) and [the design of 0.8.2](../../design/0.8.2.md) (D102 and D103) give the rules.

## Why now

Issue #150: a stamp on a report that an old run wrote makes `check --reports` read the report as fresh. 0.8.1 states this limit in its release notes. It is the first work of 0.8.2.

## Out of scope

- A key that requires the kind `run` (Q6 of the design). A project that wants it waits for the measure of false SD622 findings.
- A signature of the stamp. A person can write `kind run` by hand, and the docs say so.
- A change of an untracked file (limit 2 of 0.8.1 stays).
- A tag, a tree or a release: the owner decides them after the report.
