---
status: accepted
class: higher-risk
---
# SD915 reports a change folder that leaves the tree with an open task

## Intent

An agent can delete the folder of an `accepted` change by hand and never run `finish` (issue 263). When the same diff edits a file of the plan, or applies the delta by hand, `check` reports nothing in `lite` and `standard`, also with open tasks. After this change, SD915 reports each open task of the plan of an `accepted` change whose folder the diff deletes, as step 0 of `finish` does. A task that the branch deleted from the approved plan counts as open, in `check` and in `finish`. SD915 keeps its code and its severities: a warning in `lite`, an error in `standard` and `strict`.

The class is `higher-risk`: the change makes an existing error rule wider and changes a stop of `finish`. The design is [the design of 0.9.3](../../dev/0.9.3.md), decisions D155 and D156.

## Why now

A probe of 0.9.2 showed the hole: a `routine` change with an approved plan and an open task, and one commit with the code and the deletion of the folder, pass `check` in `lite` and `standard`.

## Out of scope

- A deleted `draft` change. It keeps the rule of 0.9.2 (rule 5 of D155 of the design).
- A change that one branch adds and deletes. SD910 reports it (ADR 0012).
- A configuration change of an earlier pull request that turns SD915 off or sets `policy = "none"`.
- A marker of `finish`. `check` reads the effects of `finish`, not the program (D156 of the design).
