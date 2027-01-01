---
status: accepted
class: higher-risk
---
# A tracked export and system build --check

## Intent

A project can keep the export of its system model and the stamp in git, with the key `[system] tracked = true`. Then a fresh clone, and a CI job that has no Node, run `spec-dna check` on the model and get no SD651. The new option `spec-dna system build --check` builds into a temporary file and exits with 1 and the first difference if the committed export is not what LikeC4 gives for the sources. It changes no file of the tree. This is change 1 of 4 of [ADR 0064](../../adr/0064-the-system-model-in-a-real-project.md).

## Why now

2 private projects use the model of 0.12.0. Git ignores the export there, so a clone has SD651 and CI must start Node to build the export. A committed export can be written by hand, so CI needs a proof that the export is true.

## Out of scope

- The key `command`, the draft of a model and the changes of SD652 and SD653 (changes 2 to 4).
- A tree with no key `tracked`: it behaves as in 0.12.0.
- A change of the `.gitignore` of the project: `system build` only warns.
