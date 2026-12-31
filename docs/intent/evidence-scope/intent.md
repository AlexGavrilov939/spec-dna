---
status: accepted
class: higher-risk
---
# A report goes stale only when its own sources change

## Intent

Today the stamp of a test report holds the hash of the whole code tree. An edit of any code file, also a comment in a file that no test of the report reads, makes each report stale (SD614). A project with more than one test suite must run all suites again after each edit. After this change, a new optional table `[[evidence.scope]]` gives, for a glob of reports, the globs of the paths that those reports depend on. The stamp of such a report holds the hash of those paths only. A report that no table matches depends on the whole tree, as in 0.10.4, and its stamp stays byte for byte the same.

`evidence run` and `evidence stamp` say which scope each report got. The scope is part of what the stamp binds, so a wider or a narrower scope makes the report stale. A file that git tracks and that moves out of a scope, or into it, changes the set of paths, so the move cannot hide a change.

The class is `higher-risk`: the change decides when a report counts as proof, and it adds a config key, a stamp key and a field of the `--json` output. The design is [ADR 0060](../../adr/0060-a-report-goes-stale-only-when-its-sources-change.md).

## Why now

A probe of 0.10.4 on a synthetic tree with 2 reports shows the problem: one comment edit in a file of the second suite makes the stamp of the first report stale.

## Out of scope

- A check that the scope holds the test files of the report. The docs name it as a limit.
- A new diagnostic code. SD614 keeps its code, its name and its severity.
- A scope for the other readers of the code tree (the `paths` hash of a change record).
