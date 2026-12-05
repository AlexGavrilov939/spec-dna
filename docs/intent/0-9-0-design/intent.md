---
status: accepted
class: higher-risk
---
# 0.9.0 design

## Intent

Design spec-dna 0.9.0, "reach and meaning". The design covers the 6 items of the owner brief of 2026-12-05:

- The skills and the agent instructions in a vendor-neutral form, next to the Claude Code form, by the common standard only.
- A Claude Code plugin as a second way to install.
- `spec-dna classify`: a proposal of the class of a change from facts of the diff.
- A semantic audit through the agent on the machine: a pilot first, then the command if the pilot passes.
- The carry-over of 0.8.2: the open issues and the known limits.
- The scope that is not in 0.9.0.

The core stays deterministic: no model and no network in `check`, `finish` and `context`. A feature that needs a model is a separate command and never a gate by default. The work is design only: [the design page](../../design/0.9.0.md), the ADRs with the status `proposed`, and the slice plan. No product code changes, the version does not change, and no eval runs.

## Why now

0.8.2 is released (v0.8.2). The owner closed the scope of 0.9.0 on 2026-12-05. The owner reviews the design before the build starts.

## Out of scope

- Product code, tests and the release of 0.9.0.
- The paid runs of the pilot of the audit. The design gives the protocol and the cap.
- The review mode and the persons of `[owners]` (#112), the adapters of one product, and an MCP server.
- A change to the locked text of an accepted ADR. The new ADRs amend them.
