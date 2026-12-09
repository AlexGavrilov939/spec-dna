---
status: accepted
class: higher-risk
---
# A base follow-up for a record that the base made stale

## Intent

A record of merged work becomes stale (SD929) when base commits change a line of a listed file. Today the change then needs a full acceptance: the whole proof, a new acceptance, and a new acknowledgement of each deviation, also when no deviation changed. After this change, `accept --follow-up` gives a base follow-up when the base is the only cause of the staleness. The base follow-up checks the diff of the base on the listed paths, and it binds the new tree. An acknowledgement stays when the follow-up changes no deviation and no other part of the record. `next` asks only for the proof commands that the plan ties to a changed path, or marks the proof optional.

The class is `higher-risk`: the change adds keys to the record, new rules to SD928 and SD932, and a new refusal list to `accept`. The design is [the design of 0.9.2](../../design/0.9.2.md), decisions D137 to D141, and [ADR 0044](../../adr/0044-a-base-follow-up.md).

## Why now

A real project met this case 3 times for one change. Each time it paid a full proof run, a full acceptance and a new acknowledgement of the same deviations. Issue #214.

## Out of scope

- A rule that keeps the record fresh. A rule that compares the places of diff hunks is unsound (issue #214).
- A carry of an acknowledgement into a new record (Q6 of the design).
- The other items of the design (2a to 2g): they are other changes.
