---
status: approved
---
# SD943 is an error, and its message is exact: plan

## Files

- `src/config.rs` The severity of SD943 in the profile table, and the key `free-task-fields`.
- `src/init.rs` `init --reconfigure` keeps the key.
- `schema/spec-dna.schema.json` The entry of the key.
- `src/change.rs` The cut of the free fields of a task.
- `src/approved.rs` The body with the free fields, the line and the shown text.
- `src/lifecycle.rs` The message, and the free fields that the base tree lists too.
- `src/diag.rs` The text of the fix of SD943.
- `tests/approved_edit.rs` The tests of SD943.
- `tests/change_config.rs` The tests of the key.
- `tests/init_change.rs` The test of `init --reconfigure`.
- `docs/config.md` The key.
- `docs/diagnostics.md` The row and the section of SD943.
- `docs/profiles.md` The row of SD943.
- `docs/guides/approve.md` The way out of an SD943 error.
- `docs/guides/change.md` The severity.
- `docs/adr/0058-sd943-is-an-error-and-its-message-is-exact.md` The decisions.
- `docs/init.md` The list of the keys that `init --reconfigure` keeps.
- `tests/acceptance_checks.rs` Tests that edit an approved plan and expect no error.
- `tests/branch_approval.rs` The same.
- `tests/classify_cmd.rs` The same.
- `tests/in_force.rs` The same.
- `tests/lifecycle_base.rs` The same.
- `CHANGELOG.md` The entry of the change.

## Order

- [x] t1: Add the key `free-task-fields`, with its validation, its schema entry and the keep of `init --reconfigure`. Files: `src/config.rs`, `src/init.rs`, `schema/spec-dna.schema.json`. Verify: `cargo test --test change_config` and `cargo test --test init_change`.
- [x] t2: Make the body of SD943 cut the free fields, and read only the fields that the base tree lists too. Files: `src/change.rs`, `src/approved.rs`, `src/lifecycle.rs`. Verify: `cargo test --test approved_edit`.
- [x] t3: Name the right line and show the part that differs. Files: `src/approved.rs`, `src/lifecycle.rs`. Verify: `cargo test --test approved_edit`.
- [x] t4: Make SD943 an error in `standard` and `strict`. Files: `src/config.rs`, `src/diag.rs`, `tests/approved_edit.rs`. Verify: `cargo test --test approved_edit`.
- [x] t5: Write the tests of the rules of the spec. Files: `tests/approved_edit.rs`, `tests/change_config.rs`, `tests/init_change.rs`. Verify: `cargo test`.
- [x] t6: Write the reference pages. Files: `docs/config.md`, `docs/diagnostics.md`, `docs/profiles.md`. Verify: `pre-commit run --all-files`.
- [x] t7: Write ADR 0058 and the changelog entry. Files: `docs/adr/0058-sd943-is-an-error-and-its-message-is-exact.md`, `CHANGELOG.md`. Verify: `spec-dna check --base origin/master` gives 0 new errors and 0 new warnings, except SD912 while the base has 3 or more other changes that are not finished.
- [x] t8: Update the guides and the pages that name the severity or the kept keys. Files: `docs/guides/approve.md`, `docs/guides/change.md`, `docs/init.md`. Verify: `pre-commit run --all-files`.
- [x] t9: Update the tests that edit an approved artifact and expect exit code 0. Files: `tests/acceptance_checks.rs`, `tests/branch_approval.rs`, `tests/classify_cmd.rs`. Verify: `cargo test --test acceptance_checks`, `cargo test --test branch_approval` and `cargo test --test classify_cmd`.
- [x] t10: Update the tests of the gate of SD205 and of SD913 that edit an approved artifact and expect exit code 0. Files: `tests/in_force.rs`, `tests/lifecycle_base.rs`. Verify: `cargo test --test in_force` and `cargo test --test lifecycle_base`.

## Risks

- A branch in flight with an edit of an approved body gets an error on upgrade. The way out is a new approval, or putting the text back. The key helps only the next branch.
- A free field hides an edit. The base tree must list the field too, and the labels that the gate reads are not allowed. A field right after `Files:` is read by the gate as part of that field.
- The line of a finding can be wrong in a file with a link definition over more than 1 line, and next to a free field. The docs state it.

## Proof

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass. `pre-commit run --all-files` passes. 300 random trees give SD943 for the same artifacts in 0.10.4 and in this build, and the severity, the exit code, the line and the text agree with a separate oracle, except for the limits of the docs. `spec-dna check --base origin/master` gives 0 new errors. It gives 0 new warnings, except SD912 (started-limit), which appears while the base has 3 or more other changes that are not finished (`max-started = 3`).
