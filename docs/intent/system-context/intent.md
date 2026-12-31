---
status: accepted
class: higher-risk
---
# The gate, the context and the agent text of the system model

## Intent

A project with the table `[system]` gets 3 things from the model. `init --reconfigure` makes `[change] watch-paths` hold a glob of the model folder, so a change that edits a `.c4` source gets the proposal `higher-risk`. `context` adds one line for each code file that an element owns: the element, its parent, and the elements that it uses and that use it. The generated adapter skill gets one sentence that says where the architecture is. This is change 3 of 4 of [ADR 0063](../../adr/0063-the-system-model-is-a-likec4-export.md).

## Why now

The export, its stamp, the checks and the reader `read_model` exist since changes 1 and 2. An agent that edits a file needs the element of the file before the edit, and a source of the model is a rule file that needs the gate.

## Out of scope

- `init` that asks for the model, `adopt` and the line of `upgrade` (change 4).
- A change of the 400-byte line of `AGENTS.md` and `CLAUDE.md`.
- The plan and the rank of `context`: the new line is no section and has no part in the budget.
- A tree with no table `[system]`: it behaves as in 0.11.0, byte for byte.
