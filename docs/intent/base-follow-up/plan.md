---
status: approved
---
# A base follow-up for a record that the base made stale: plan

## Files

- `src/accept.rs` The kind of the follow-up, the conditions B1 to B7, `carried` and the JSON (rules 1 and 8).
- `src/record.rs` The keys `kind` and `carried`, the reader, `validate`, the base brief and the writer of the entry (rules 2 and 3).
- `src/acceptance.rs` The rules C1 to C4 of the chain, the carry facts, the new message of SD932 and the fix text of SD929 (rules 4, 5 and 7).
- `src/approval.rs` The walk of the acknowledgement: the rule W (rule 5).
- `src/change.rs` The tie of a path to a command, from the tasks of the plan (rule 6).
- `src/stage.rs` The record item and the item of the proof (rules 6 and 7).
- `src/main.rs` The line of the carry in step 5.3 of `finish`.
- `src/git.rs` The merge bases and the commits between 2 revisions, for the rule C2.
- `src/diag.rs` The fix text of SD929, SD932 and SD934.
- `tests/acceptance_checks.rs` The 3 asserts that compare the fix text of SD929.
- `docs/guides/change.md` The sentence about a follow-up and `acknowledged-by`.
- `tests/merged_work.rs` The tests of rules 1, 2, 4, 6 and 7.
- `tests/accept_followup.rs` The guard of the note follow-up (rule 3).
- `tests/branch_approval.rs` The tests of rule 5.
- `docs/commands.md` The sections `accept`, `next`, `finish` and `approve`.
- `docs/diagnostics.md` SD928, SD929, SD932, SD934 and the section "The record of merged work".
- `docs/glossary.md` The term "base follow-up".

## Order

The rules are the rules of [the spec](spec.md). `R:` names the responsible agent of each task.

- [x] t1: Write the tests of the rules and commit them before the code. The cases are the tests of D137 to D141 of `docs/design/0.9.2.md`, and a case where a code span of `Verify:` is a name and not a command. R: `test-engineer`. Files: `tests/merged_work.rs`, `tests/accept_followup.rs`, `tests/branch_approval.rs`. Verify: `cargo test --test merged_work --test branch_approval` fails on the new cases before t2.
- [x] t2: Add the keys, the reader, the base brief and the writer of the entry, and the kind and the refusals of `accept`. R: `core-engineer`. Files: `src/record.rs`, `src/accept.rs`. Verify: `cargo test --test accept_followup --test merged_work` passes the cases of rules 1 to 3 and 8.
- [x] t3: Add the rules C1 to C4 of the chain, and the fix text of SD929. R: `diagnostics-engineer`. Files: `src/acceptance.rs`. Verify: `cargo test --test merged_work` passes the cases of rule 4.
- [x] t4: Add the tie of a path to a command, and the record item and the item of the proof. R: `core-engineer`. Files: `src/change.rs`, `src/stage.rs`. Verify: `cargo test --test merged_work` passes the cases of rules 6 and 7.
- [x] t5: Add the rule W of the walk, the carry facts and the new message of SD932. R: `diagnostics-engineer`. Files: `src/approval.rs`, `src/acceptance.rs`. Verify: `cargo test --test branch_approval` passes the cases of rule 5 that read the walk.
- [x] t6: Write `carried` in the command and add the line of the carry to step 5.3 of `finish`. R: `core-engineer`. Files: `src/accept.rs`, `src/main.rs`. Verify: `cargo test --test branch_approval` passes the cases of rule 5.
- [x] t7: Write the rules in the reference pages and in the guide, with what a base follow-up does not prove. R: `docs-editor`. Files: `docs/commands.md`, `docs/diagnostics.md`, `docs/guides/change.md`. Verify: `pre-commit run --all-files` passes.
- [x] t8: Write the term, and name a base follow-up in the fix texts of SD929, SD932 and SD934. The notes in `CHANGELOG.md` go in the commit of the release. R: `docs-editor`. Files: `docs/glossary.md`, `src/diag.rs`, `tests/acceptance_checks.rs`. Verify: `cargo test --test acceptance_checks` passes.
- [x] t9: Run the independent check of the finished work with `checker`. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open high item.
- [x] t10: Run the acceptance pass: `spec-dna next base-follow-up` prints the prompt of `spec-dna accept base-follow-up`. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [x] t11: Run `spec-dna finish base-follow-up --dry-run`, read the diff, then run `spec-dna finish base-follow-up`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish base-follow-up --dry-run` passes.

## Risks

- A base follow-up makes a record that a base edit staled cost less. The design lists what it does not prove, and the documents say it.
- The rule C2 compares entries at 2 merge bases. A history with 2 or more merge bases fails closed and costs a full run.
- The 2 new keys are unknown keys for the binary of 0.9.1. The pin of a tree gives one binary for each command, so this matters only where 2 binaries read one tree.
- The change touches 7 source files at once, so the rebase of another change can conflict. The slices of 0.9.2 run in an order that avoids it.

## Proof

- `cargo test --test merged_work --test accept_followup --test branch_approval`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
