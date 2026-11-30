---
status: accepted
class: higher-risk
---
# Three fixes of the bind of a `covers:` tag: a name on the next line, a wildcard for the cases of a test, an empty report

## Intent

`check --reports` binds a `covers:` tag above a test call whose name stands on the next line (`it(` then `"does a",` on the line below), for each form that the scanner reads. A tag can bind all cases of a parameterised test: `case:"closes*"` binds each case whose name starts with the text before the `*`. A report file of 0 bytes gives the message "empty" with the name of the file, not "unknown format". The layout of the first fix is in the runner fixtures. [ADR 0024](../../adr/0024-test-report-as-evidence.md) gets a dated amendment for the wildcard.

## Why now

A real project on 0.8.1 had tags that bound nothing because its formatter put the name on the next line, and it needed one tag for each case of a parameterised test. An empty report file blocks the stamp of every report and reads as a format error.

## Out of scope

- A head rule for `case:` with no `*`: `case:<name>` stays exact, so no existing tag binds another case.
- A tag above a group (`describe`, `class`): it still binds no case (SD623).
- A change to the report formats that spec-dna reads.
- A tag, a tree or a release: the owner decides them after the report.
