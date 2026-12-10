---
status: approved
---
# `status` and `next` run fewer git commands for a stale record: plan

## Files

- `tests/git_count.rs` The test that counts the git commands of `status` and `next` in a state with a stale record. New file.
- `src/acceptance.rs` `stale`: a variant that also gives the reasons.
- `src/accept.rs` `FollowCtx`, `follow_up_check` and `prepare_follow_up`: the reasons and the dirty-tree list that the caller has.
- `src/stage.rs` `accept_item_of_record` (the caller) and `Ctx::marker_edit_only` (the test for a marker line).
- `tests/accept_followup.rs` `tests/accept_next.rs` `tests/merged_work.rs` Only a guard test, if the text of an existing test needs one.

## Order

`R:` names the responsible agent of each task.

- [x] t1: Write the test that counts the git commands of `status` and `next` for a stale record whose cause is the code of the branch, with a shim of `git` on `PATH`. Commit it before the code. R: `test-engineer`. Files: `tests/git_count.rs`. Verify: `cargo test --test git_count` fails before t2.
- [x] t2: Give `follow_up_check` the reasons of SD929 and the dirty-tree list that `accept_item_of_record` already has. It reuses the reasons only if the record that it reads equals the record of the caller. `accept <slug> --follow-up` has none of them and computes both, as before. R: `core-engineer`. Files: `src/acceptance.rs`, `src/accept.rs`, `src/stage.rs`. Verify: `cargo test --test git_count --test accept_followup --test accept_next --test merged_work` passes.
- [x] t3: Make `marker_edit_only` return false, with no git command, when a path has no marker line in its text. R: `core-engineer`. Files: `src/stage.rs`. Verify: `cargo test --test merged_work` passes, with the old tests of the marker edit unchanged.
- [x] t4: Run the independent check of the finished work with `checker`. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open high item.
- [ ] t5: Run `spec-dna finish base-check-git --dry-run`, read the diff, then run `spec-dna finish base-check-git`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish base-check-git --dry-run` passes.

## Risks

- A reuse with the wrong inputs would hide a base follow-up that `accept` refuses, or the opposite. The reuse needs the same record, the same diff, the same plan and the same base, and the test compares the text of `next` with the result of `accept --follow-up --brief`.
- The test counts git commands, so a later change that adds one to this state must change the number in the test and say why.
- `CHANGELOG.md` and the numbers of the benchmark go in the release commit, not here.

## Proof

- `cargo test --test git_count --test accept_followup --test accept_next --test merged_work`.
- The paired benchmark of `check`, `status`, `next` and `finish --dry-run` against 0.9.1 on the state with a stale record, after a control run.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
