---
status: approved
---
# A report goes stale only when its own sources change: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0060](../../adr/0060-a-report-goes-stale-only-when-its-sources-change.md) gives the reasons and the exact hashed text.

Rule 1 (the table): `[[evidence.scope]]` has the keys `reports` and `paths`. Each is a list of globs with at least 1 entry. A missing or empty key, a value that is not a list of strings, an unknown key and a bad glob (also an empty `paths` glob, `""` or `"/"`) are a configuration error (exit code 3). An empty glob in `reports`, and a glob of spaces only, are no error: they match nothing. A `paths` glob is a path from the root, with no `..` segment and no control character.

Rule 2 (the scope of a report): a report has the scope of each table whose `reports` glob matches its path. With more than 1 table, the scope is the union of their `paths`. A report that no table matches has no scope: its stamp, its hash and its messages stay as in 0.10.4.

Rule 3 (the scoped hash): the hash covers the scope globs (sorted, with no duplicate) and the entries of the code tree that a scope glob matches, with the mode, the object id and the path of each. The code tree is the list of the whole-tree hash. So an edit of a scope path, an added path, a removed path, a path moved out of the scope or into it (git tracks each path that counts), a rename and a change of the globs make the report stale, and an edit outside the scope does not.

Rule 4 (the stamp): a stamp of a scoped report has the line `scope <id>`, and its `tree` is the scoped hash. A stamp of a report with no scope has no such line. SD614 reports a stamp of the wrong kind in both directions, a changed scope id, and a changed scoped hash.

Rule 5 (the output): `evidence stamp` and `evidence run` print one line for each stamped report: `scope <n> path(s) matched by [[evidence.scope]] #<i>` or `whole tree`. With `--json`, each report has the field `scope`. A scope glob that matches no path gives a warning on stderr, also next to a glob that matches. The warning does not change the exit code.

Rule 6 (the reuse): for a scoped report, `evidence stamp` finds evidence of reuse (SD622) with the scoped hash and the newest scope path. R1 needs the same scope id in the old stamp.

Rule 7 (the unchanged part): a tree with no `[[evidence.scope]]` gives the same stamps, the same output of `check`, and the same exit codes as 0.10.4. The only new output is the line of each report and the field `scope`.

Rule 8 (the config change): a change of `[[evidence.scope]]` counts as a change of the files that the reports read, as a change of `[evidence] reports` does (ADR 0001, the amendment of 2026-11-30).

## Interfaces

- None: no interface document describes the configuration, the stamp or the output of the commands, and reference pages describe them. The contracts that change are the config key `[[evidence.scope]]` (with its schema), the key `scope` of a stamp, and the field `scope` of the reports in the `--json` of `evidence stamp` and `evidence run`.

## Decisions

- [[adr/0060-a-report-goes-stale-only-when-its-sources-change]]
- [[adr/0024-test-report-as-evidence]]

## Concerns

- [x] A scope that leaves out the test file of a case makes the report fresh after an edit of that test. Resolved: the docs name it as a limit, and the commands warn for a case with a `file`.
- [x] A scope glob that matches no path adds nothing to the stamp. Resolved: a warning on stderr names each such glob. A glob that starts with `./` never matches. Braces are plain characters, so `{a,b}` does not mean "a or b". The docs say so.
- [x] The commands of 0.10.4 that read the configuration do not run on a tree with the table (exit code 3, unknown key), and 0.10.4 reads a scoped stamp alone as unreadable (SD615). Resolved: the docs say so.
- [x] A path that git does not track does not count, so a plain move into a scope shows only after `git add`. Resolved: the same rule holds for the whole tree, and the docs say so.

## Open questions

- [x] does a plain folder name in `paths` match the files below it? Answer: no. A glob matches as in `[evidence] reports`: write `src/engine/**`.
- [x] does a report with more than 1 matching table get the union? Answer: yes.
- [x] does `init --reconfigure` keep the tables? Answer: yes, it writes them again.
