---
status: accepted
class: higher-risk
---
# The table system and the command system build

## Intent

A project can name the folder of its LikeC4 model in a new table `[system]` of `spec-dna.toml`. The new command `spec-dna system build` validates the model with the pinned LikeC4, writes its JSON export, and writes a stamp next to the export. The stamp holds the hash of the sources, the LikeC4 version and the hash of the export bytes. This is change 1 of 4 of [ADR 0063](../../adr/0063-the-system-model-is-a-likec4-export.md). The later changes read the export.

## Why now

The checks, the context line and `init` of the next changes need an export that is true to the sources. The export and its stamp must exist first.

## Out of scope

- The checks SD651 to SD655, the gate, `context`, the agent text, `init`, `adopt` and `upgrade` (changes 2 to 4).
- A tree with no table `[system]`: it behaves as in 0.11.0.
- A change of the `.gitignore` of the project: `system build` only warns.
