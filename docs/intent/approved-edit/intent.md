---
status: accepted
class: higher-risk
---
# An approved artifact does not change in silence

## Intent

Make `check --base` report a body of an approved spec, an approved plan or an accepted intent that differs from its approved text, and make `finish` refuse a delta line that differs from it. Edits that are part of doing the work stay free. [ADR 0057](../../adr/0057-an-approved-artifact-does-not-change-in-silence.md) gives the reasons.

## Why now

[Issue 305](https://github.com/AlexGavrilov939/spec-dna/issues/305): in 0.10.2 a line added after the approval gives no new diagnostic, so `finish` can apply a delta that the approver never saw.

## Out of scope

- A check of the front matter of an approved artifact.
- A new format of the approval, or a hash in the approval commit.
- A repair of the loss of approval commits in a squash merge.
