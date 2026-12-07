---
status: accepted
class: higher-risk
---
# The binary of each older pin from 0.8.0

## Intent

A person with one global binary keeps the rules of the pin of each branch, across minor lines. The binary runs the installed binary of each older pin from 0.8.0, not only of an older pin of its own minor line. The amendment of 2026-12-07 of [ADR 0036](../../adr/0036-limits-of-0-8-1.md) gives the rules:

- The dispatch condition: the pin is 3 numbers, 0.8.0 or later, and older than the binary. The other 3 conditions stay.
- With no binary of the pin, the message of exit code 3 names the install as `<versions>/<pin>/bin/spec-dna`. It names no command that writes the binary on `PATH`.
- `status` and `next` behave as `check` does: the binary of the pin, or exit code 3.
- The ADR states the contracts that each later release keeps with each release from 0.8.0.

## Why now

A real project (trial A) found it on the release candidate of 0.9.0. Each release before 1.0 starts a new minor line, so the rule of the minor line makes the dispatch useless: the binary of 0.9.0 refuses a tree that pins 0.8.2, also with the binary of 0.8.2 installed. Thus a project with several branches in flight must move each branch at once. The message also names `cargo install --force`, which writes over the binary of 0.9.0. The finding of 0.8.2 (F) asked for one behaviour of `check`, `status` and `next`. 0.9.0 has no tag yet.

## Out of scope

- A dispatch to a newer pin, or to a pin before 0.8.0.
- The other read commands (`context`, `show`, `new` and the others): they keep the warning of D134. Open question 1 of the spec asks the owner.
- The message for a newer pin, a pin before 0.8.0 or a pin that is not 3 numbers. Open question 2 of the spec asks the owner.
- A check of the sum of the binary of the pin: the install step compares it, as before.
- A tag, a version or a release: the owner decides them.
