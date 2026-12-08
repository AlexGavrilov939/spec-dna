---
status: approved
---
# `status` names the record step, not `finish`: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules.

Rule 1: A change is in the stage `deploy`, it has a record item, and the item is open. Then 3 outputs give the text of the record item in place of the line of `finish`: the line `next:` of `status`, the field `next` of `status --json`, and the field `next` of `next --json`. This holds for each open record item: for example no record, a stale record, a `rejected` record, a record that is not valid, and the item that waits for the owner.

Rule 2: In the case of rule 1, the line `next:` of `status` ends with `[person]` when the record item is an item of a person, and it does not end so in each other case.

Rule 3: In each other case, the 3 outputs give the text of the last item, as in 0.9.0: a record item that is done, a change with no record item (it needs no record, or the profile is `lite`), and each other stage.

Rule 4: The checklist of `next`, its field `items`, and the names and the order of the JSON fields do not change. No command reads a file or runs a git command that it did not read or run before.

## Interfaces

- None: no interface document describes these commands, and reference pages describe them. The contract that changes is the meaning of the field `next` of `status --json` and `next --json` (rule 1).

## Decisions

- [[adr/0006-change-lifecycle]]
- [[adr/0032-acceptance-in-one-pass]]

## Concerns

- [x] A script that reads the field `next` and expects the line of `finish` in each change of the stage `deploy` now gets the record item. Resolved: the field `stage` stays `deploy`, and the notes of the release name the change.
- [x] The text of a record item can be long, because it holds the prompt of the acceptor. Resolved: it is the text that `next` prints, so a person can act on `status` alone.

## Open questions

- [x] Q1: does the rule hold only for a stale record? Answer: no. Each open record item stops `finish`, so `finish` is the wrong step in each case.
