---
status: accepted
class: higher-risk
---
# A stable export of the system model

## Intent

`spec-dna system build` writes the same export and the same stamp for the same sources, in any folder: deeper, with a space in its path, with another name, behind a symbolic link or in a git worktree. It does this by giving each relation an id that depends only on the model. An export of 0.12.1 that is in git stays valid until the next build, and `upgrade` says in 1 line that the next build rewrites it. This is change 1 of 3 of [ADR 0065](../../adr/0065-a-stable-export-and-a-cheap-check.md).

## Why now

2 private projects keep the export in git. A build in a worktree or in a clone with another name changes the ids of the relations, so the export is in each diff by accident, and a reviewer cannot see a real change.

## Out of scope

- The option `--base` of `system build --check` and the changes of `adopt --system` and SD653 (changes 2 and 3).
- A comparison of the views by `--check`.
- A change to the stamp or to what `check` and `--check` read: an export of 0.12.1 stays fresh.
