---
status: accepted
class: higher-risk
---
# The skill `verify` asks only for the proof that `next` asks for

## Intent

Step 1 of the skill `verify` (profiles `standard` and `strict`) tells the agent to run each command of `Proof`. For merged work, `next` marks the proof optional, because a command of old work can be old or can act on a shared environment. The skill and `next` then disagree. After this change, step 1 says: run each command of `Proof` that `spec-dna next <slug>` asks for, read the command first where `next` marks it `optional`, and do not run a command that acts on a shared environment. The text of `lite` does not change.

The class is `higher-risk`: the skill is a generated file, so its text and its `h:` hash change for each project that has it. The design is [the design of 0.9.2](../../design/0.9.2.md), decision D146.

## Why now

A note of the work on 0.9.1 named this gap. A base follow-up (0.9.2) also makes the proof optional more often.

## Out of scope

- A new eval of the skill. `verify` has no verdict `on`, and `docs/evals.md` says that its verdict comes from the text of 0.7.x.
- The `watch-paths` globs of `init` (D145 waits for the owner).
