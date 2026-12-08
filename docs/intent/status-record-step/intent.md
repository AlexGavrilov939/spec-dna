---
status: accepted
class: higher-risk
---
# `status` names the record step, not `finish`

## Intent

In the stage `deploy`, the acceptance record of a change can be open: for example, the base changed a listed file, and the record is stale. `next` shows the open record item, and `finish` stops. `status` prints `next: run spec-dna finish <slug> ...` for the same change. After this change, `status` names the step of the record that `next` shows. The field `next` of `status --json` and of `next --json` names the same step.

The class is `higher-risk`, because the meaning of the field `next` of 2 JSON outputs changes.

## Why now

A real project ran the candidate of 0.9.1. A person who read `status` alone ran a command that stopped.

## Out of scope

- The checklist of `next` and its field `items`.
- A change that needs no record: its lines do not change.
- The other stops of `finish`, such as an open task or an uncommitted file.
- A rule that keeps more records fresh after an edit of the base (issue #214).
