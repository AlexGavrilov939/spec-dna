---
status: approved
---
# Fewer false findings of the system model: plan

## Files

- `src/system_check.rs` The skip of the folder of the evals in SD653.
- `src/diag.rs` The fix text of SD652.
- `tests/system_checks.rs` The tests of rules 1 and 2.
- `docs/diagnostics.md` The rows of SD652 and SD653, and the list of the files that count as code.
- `docs/guides/system-model.md` The first example.
- `CHANGELOG.md` The lines of the change.

## Order

- [x] t1: Write the tests of the skip of the folder of the evals and of the fix text of SD652. Files: `tests/system_checks.rs`. Verify: `cargo test --test system_checks` fails before t2.
- [x] t2: Skip the folder of the evals in SD653, and write the fix text of SD652. Files: `src/system_check.rs`, `src/diag.rs`. Verify: `cargo test --test system_checks` passes.
- [x] t3: Write the list of the code files, the first example and the lines of the changelog. Files: `docs/diagnostics.md`, `docs/guides/system-model.md`, `CHANGELOG.md`. Verify: `cargo test --test reference` passes, and the real LikeC4 1.62.0 exports the first example with the view of the containers.
- [ ] t4: Run the acceptance pass: `spec-dna next system-unowned` prints the prompt of `spec-dna accept system-unowned`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- A later `init` can write another generated file with a code extension.

## Proof

- `cargo test --test system_checks` passes.
- A tree made by `init` with the starter evals has no SD653 for `evals/check.sh`.
- 20 trees give the same output with 0.12.0 and with this build, except the files of rule 1 and the fix text of SD652.
