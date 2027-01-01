---
status: accepted
class: higher-risk
---
# Fewer false findings of the system model

## Intent

SD653 no longer reports the files that spec-dna generates, and its page says which files count as code. The fix text of SD652 names the true causes. The first example of the page of the system model has a view that shows the containers. This is change 4 of 4 of [ADR 0064](../../adr/0064-the-system-model-in-a-real-project.md).

## Why now

`init` writes the file `evals/check.sh` for the starter evals, and SD653 reports it as code that no element owns. The fix text of SD652 says "a file is not a regular file", which is not the cause of any finding. The view `index` of the first example shows only the system.

## Out of scope

- A check of the relations against the code, or against a compose file.
- The files that a later version of `init` can write.
- A tree with no table `[system]`: it behaves as in 0.12.0.
