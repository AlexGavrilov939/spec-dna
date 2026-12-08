---
status: accepted
class: higher-risk
---
# The finish of work that merged long ago

## Intent

A real project finishes changes whose code merged long before. This costs too much, and `next` says wrong things there:

- A base commit to a path that the record lists makes the record stale. A shared build file did this 2 times. Each time cost a full run of the acceptance and a new acknowledgement of the same deviations.
- After the recipe of SD929 (revert the `finish`, merge the base), `next` and `status` show the change at `build` with "change a file that `Files` lists", and they do not name `finish`, which works.
- `next` asks to run the whole proof again, also a command that is old or that acts on a shared environment.
- `next` blames an uncommitted file that has no part in it for a stale record. The cause was commits of the base.
- After a stale record is deleted and staged, `next` says that the record "has an edit".

After this change, a base commit that only adds lines to a listed file does not make the record stale, unless it brings back a line that the work removed ([ADR 0032, amendment of 2026-12-08](../../adr/0032-acceptance-in-one-pass.md#2026-12-08-the-record-of-merged-work)). `next` names the right step and the real cause.

The class is `higher-risk`, because the change sets when a record is stale (SD929).

## Why now

Each open `finish` of a real project pays this cost again with each commit of the base.

## Out of scope

- The carry-over of an acknowledgement to a new record: a record whose files the base changed only by added lines keeps its text and its entries. A record that is stale gets a new acknowledgement.
- A record of work that is not merged: an edit of a listed path makes it stale, as in 0.9.0.
- The `paths` that `accept` composes.
- A tag, a version or a release: the release pull request sets the version and `CHANGELOG.md`.
