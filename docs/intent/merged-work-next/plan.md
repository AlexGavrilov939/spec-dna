---
status: approved
---
# `next` reads merged work right after a marker edit, and ends the review item: plan

## Files

- `src/stage.rs` `Ctx::files_changed` (rule M of D142) and the item `review` of merged work (D143).
- `src/floor.rs` Only if `without_version` needs a visible name for the use in `src/stage.rs`.
- `tests/merged_work.rs` The tests of D142 and D143.
- `docs/commands.md` The section `next`.
- `CHANGELOG.md` The 2 fixes, in the section of 0.9.2.

## Order

The rules are D142 and D143 of `docs/design/0.9.2.md`. `R:` names the responsible agent of each task.

- [x] t1: Write the tests of D142 and D143 and commit them before the code. The cases are: a marker edit only, a marker edit and one more changed line (a guard), a routine change of merged work, and a change whose work is in the branch (a guard). R: `test-engineer`. Files: `tests/merged_work.rs`. Verify: `cargo test --test merged_work` fails on the 2 new cases before t2.
- [x] t2: Leave a path that differs only in the version of a marker out of `files_changed`, and make the review item of merged work done, optional and named by the commit. R: `core-engineer`. Files: `src/stage.rs`, `src/floor.rs`. Verify: `cargo test --test merged_work` passes.
- [x] t3: Write the rules in the reference page. The notes in `CHANGELOG.md` go in the commit of the release. R: `docs-editor`. Files: `docs/commands.md`. Verify: `pre-commit run --all-files` passes.
- [x] t4: Run the independent check of the finished work with `checker`. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open high item.
- [x] t5: Run `spec-dna finish merged-work-next --dry-run`, read the diff, then run `spec-dna finish merged-work-next`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish merged-work-next --dry-run` passes.

## Risks

- A script can read the item `review` of `next` as open. The notes of the release name the change.
- Rule M covers the 2 marker forms only. An `upgrade` that also writes a new text counts as work.

## Proof

- `cargo test --test merged_work`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
