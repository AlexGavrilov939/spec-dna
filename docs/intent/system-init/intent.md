---
status: accepted
class: higher-risk
---
# init, adopt and upgrade for the system model

## Intent

A project in `standard` or `strict` can get a LikeC4 model of its architecture with one run. `init` and `init --reconfigure` ask if the project wants it. `adopt --system` does the same for a project that has spec-dna. After the person confirms the candidates that spec-dna finds, it writes a first `.c4` source, the table `[system]`, a line to run `system build`, the `.gitignore` line of the export and the configuration of the LikeC4 MCP server. `upgrade` prints one line for a project that has no table `[system]`.

## Why now

The build, the checks, the gate and the agent text exist since changes 1 to 3 of ADR 0063. Without this change, each project writes its first model by hand.

## Out of scope

- A diagram of relations: the first model has no relation.
- A check, a diagnostic or a new exit code for a tree with no table `[system]`.
- A change of the 400-byte line of `AGENTS.md` and `CLAUDE.md`.
- The page "The system model" and the model of this repository.
