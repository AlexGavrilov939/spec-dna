---
status: approved
---
# `status` names the record step, not `finish`: plan

## Files

- `src/stage.rs` The record item of the report of a change, and the 3 outputs (rules 1 to 4).
- `tests/accept_next.rs` The tests of rules 1 to 3.
- `docs/commands.md` The sections `next` and `status`.
- `CHANGELOG.md` The contract change and the fix, in the section of 0.9.1.

## Order

The rules are the rules of [the spec](spec.md). `R:` names the responsible agent of each task.

- [ ] t1: Write the tests of rules 1 to 3 and commit them before the code. The cases are: a record that a base commit made stale, no record, 2 rejected records, a done record, and a change that needs no record. R: the main session. Files: `tests/accept_next.rs`. Verify: `cargo test --test accept_next` fails on the 3 cases of rule 1 before t2.
- [ ] t2: Keep the record item in the report of a change and give it to the 3 outputs. R: the main session. Files: `src/stage.rs`. Verify: `cargo test --test accept_next` passes, and the golden files of `lite` do not change.
- [ ] t3: Write rules 1 to 3 in the reference page and in `CHANGELOG.md`. R: the main session. Files: `docs/commands.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files` passes.
- [ ] t4: Run the independent check of the finished work with `checker`. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open high item.
- [ ] t5: Run the acceptance pass: `spec-dna next status-record-step` prints the prompt of `spec-dna accept status-record-step`. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t6: Run `spec-dna finish status-record-step --dry-run`, read the diff, then run `spec-dna finish status-record-step`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish status-record-step --dry-run` passes.

## Risks

- A script can depend on the old value of the field `next`. The notes of the release name it.
- A report that finds the record item by its place in the list can lose it, because the list keeps at most 10 items. The report keeps the item on its own.

## Proof

- `cargo test --test accept_next`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
