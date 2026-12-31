---
status: accepted
class: higher-risk
---
# The checks SD651 to SD655 of the system model

## Intent

A project with the table `[system]` gets 5 new diagnostic codes. `check` reads the JSON export of the LikeC4 model and its stamp. It says if the export is stale (SD651) or unreadable (SD652). If the export is fresh and readable, it says which code files no element owns (SD653), which sibling elements own the same file (SD654) and which elements own no file (SD655). An element names the code that it owns in its metadata `paths`. This is change 2 of 4 of [ADR 0063](../../adr/0063-the-system-model-is-a-likec4-export.md). The change also gives `src/system.rs` the reader of the model that change 3 uses.

## Why now

The export and the stamp exist since change 1. The model stays true only if `check` compares it with the sources and with the code tree. The gate of change 3 and `context` need the same reader.

## Out of scope

- The gate, `context`, the agent text, `init`, `adopt` and `upgrade` (changes 3 and 4).
- A check of the relations against the imports of the code.
- A tree with no table `[system]`: it behaves as in 0.11.0.
