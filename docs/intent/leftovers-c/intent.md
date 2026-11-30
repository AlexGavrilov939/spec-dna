---
status: accepted
class: higher-risk
---
# Leftovers of a real project on 0.8.1: the spell-check note, the wording of `next` and `finish`, `context` for a new file, the note of `Proof`, and the ways out of SD649 and SD646

## Intent

- The note that `init` and `upgrade` print, and the documented ignore pattern, cover the `tree = "<hex>"` line and the `brief = "<hex>"` line of an acceptance record. The agent file of the acceptor says that it never skips a hook to commit its record (D).
- `next` and `finish` no longer say "commit the result with the code". They say that `finish` can go in its own pull request (F1).
- `context <new file>` works as a positional target, as `--path` does (F3).
- `next` gives its note about a test in `Proof` only when the branch edits that test file or the file does not exist yet (F4).
- The messages SD649 and SD646 name a documented way out: a summary whose requirements are all drafts, and an interface that lies outside an area folder (G).

## Why now

The owner found each point on a real project on 0.8.1. Each one costs an agent a wrong step or a failed hook, and none changes a contract of the data.

## Out of scope

- A key or a front-matter field that exempts one summary from SD649. It needs an amendment of ADR 0028, and the owner has not given it.
- A change to the pins, the frontier or the codes of the roll-up.
- A tag, a tree or a release: the owner decides them after the report.
