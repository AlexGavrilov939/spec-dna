---
status: accepted
class: higher-risk
---
# A cheap check before a merge

## Intent

`spec-dna system build --check --base <rev>` does not start LikeC4 when nothing that the check depends on differs from `<rev>`: the sources of the model, the export, the stamp, the table `[system]` and the script that `[system] command` names. It prints that it skipped and why this is safe, and it exits with 0. It needs no Node then. If one of them differs, it runs the whole check as before. This is change 2 of 3 of [ADR 0065](../../adr/0065-a-stable-export-and-a-cheap-check.md).

## Why now

`system build --check` starts LikeC4 2 times and needs Node. A pull request that changes no source of the model pays this cost, and a CI job of such a pull request has no reason to pay it.

## Out of scope

- A skip with no `--base`, or a skip that assumes more than the base passed the whole check.
- A comparison of the program that the script starts, of the version of Node and of the variable `SPEC_DNA_LIKEC4`.
- The change of the CI step of this repository: a pull request of its own follows the merge.
- The changes of `adopt --system` and SD653 (change 3).
