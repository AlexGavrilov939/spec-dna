---
status: accepted
class: routine
---
# `status` and `next` run fewer git commands for a stale record

## Intent

With a stale record, `status` and `next` of 0.9.2 run 11 more git commands than 0.9.1 (103 against 92 for `status`, in the state of the paired benchmark). The paired median of the time against 0.9.1 was 1.13 for `status` and 1.16 for `next`, and the limit is 1.10.

8 of the commands come from the check for a base follow-up. It reads the reasons of SD929 again, though the record item has just read them. 3 more come from the test for a marker edit (issue #215): it reads git for a path that has no marker line.

After this change, the check reuses the reasons and the dirty-tree list that the record item has, when its inputs are the same. The test for a marker edit reads no git for a path that has no marker line. The text and the `--json` fields of `status`, `next` and `accept --follow-up` do not change. A test counts the git commands of this state.

## Why now

The candidate of 0.9.2 does not meet the limit of the benchmark for this state. The owner asked for one honest attempt to remove the commands before the release.

## Out of scope

- A cache on disk. It changes `src/index.rs` and its format.
- A memo of `git rev-parse --is-shallow-repository`. A command runs it 11 to 12 times in 0.9.1 and in 0.9.2. It touches `src/git.rs`, and the owner did not ask for it.
- A change of the limits or of the rules of the base follow-up (ADR 0044).
