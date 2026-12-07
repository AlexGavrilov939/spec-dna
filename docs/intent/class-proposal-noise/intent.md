---
status: accepted
class: higher-risk
---
# Less noise from the class proposal

## Intent

- The rows `watch` and `size` of the class floor read only the change that the branch works on: the change whose folder the diff touches or that a commit of the branch added, else a started change that the subject of a commit of the branch names, else the only started change with an open task whose `Files` match the diff. Another started change that its `Files` bring into the diff gets neither row. SD917, `classify`, `next` and `status` follow this rule.
- At the moment `code`, the row `watch` reads only the paths of the diff. At the moment `plan`, it reads the items of `Files`.
- The reason of the row `size` says what it counts, and the docs say why a large change can get no row.
- `classify --head <rev>` reads a merged pull request with the configuration of the working tree. `classify`, `next` and `status` print the note of `check` when a later merge base replaces an older `--base`.
- The list of `watch-paths` that `init` writes also holds runner configurations in folders and the rule files and rule folders of agent tools.
- The history test of ADR 0040 runs with the new rules, and a report repeats it on the git history of this repository.

## Why now

A real project (trial A) turned on `watch-paths` with the release candidate of 0.9.0. Most findings of SD917 on its latest merged changes were false, and a merged change of about 120 files got no row `size`. The owner asked for the fixes on 2026-12-07, before the tag of 0.9.0. The amendment of 2026-12-07 of [ADR 0040](../../adr/0040-the-class-floor-and-classify.md) gives the rules.

## Out of scope

- A change of the 3 rows of 0.8.2, of their messages, or of the class for the acceptance.
- A change of the changes of the diff that SD905, SD910, SD913 and the acceptance read.
- A row that reads the content of an edit of a test gate.
- A trailer or another new form of a commit message. The rule reads the subject only.
- An option `--head` for `check`, `next` or `status`.
- A new key, a new diagnostic code, or a new field of a JSON output.
- A key that `--reconfigure` or `upgrade` adds.
- A tag, a version or a release: the owner decides them.
