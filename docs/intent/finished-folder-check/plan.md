---
status: approved
---
# SD906 reports a line that names a finished folder: plan

## Files

- `src/diag.rs` The code SD906 and its name, group and fix text.
- `src/config.rs` The row of the profile table, and the group `changes`.
- `src/lifecycle.rs` The place where `check` reads the deleted folder of a change.
- `src/finish.rs` The function that finds the lines (`folder_names`), for both callers.
- `src/main.rs` The warning of `finish` names SD906.
- `docs/diagnostics.md` The row and the page of SD906.
- `docs/profiles.md` The row of the profile table.
- `docs/commands.md` The sections `check` and `finish`.
- `tests/finish.rs` The tests of SD906.

## Order

The rules are the rules of [the spec](spec.md). `R:` names the responsible agent of each task.

- [x] t1: Write the tests of rules 1 to 5 and commit them before the code. The cases are: the commit of `finish` and a file with the full path (SD906 on its line), `lite` (none), a path of another folder with the same start (none), a change that the branch added and deleted, `check --staged`, and a `[rules]` override. R: `test-engineer`. Files: `tests/finish.rs`. Verify: `cargo test --test finish` fails on the new cases before t2.
- [x] t2: Add the code and its profile row. R: `diagnostics-engineer`. Files: `src/diag.rs`, `src/config.rs`. Verify: `cargo test --test finish` finds the code.
- [x] t3: Raise SD906 in `check` and name it in the warning of `finish`, with one shared function. R: `hygiene-engineer`. Files: `src/lifecycle.rs`, `src/finish.rs`, `src/main.rs`. Verify: `cargo test --test finish` passes.
- [x] t4: Write the rules in the reference pages. R: `docs-editor`. Files: `docs/diagnostics.md`, `docs/profiles.md`, `docs/commands.md`. Verify: `pre-commit run --all-files` passes.
- [x] t5: Run the independent check of the finished work with `checker`. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open high item.
- [ ] t6: Run the acceptance pass: `spec-dna next finished-folder-check` prints the prompt of `spec-dna accept finished-folder-check`. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t7: Run `spec-dna finish finished-folder-check --dry-run`, read the diff, then run `spec-dna finish finished-folder-check`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish finished-folder-check --dry-run` passes.

## Risks

- A project that keeps full paths of finished folders in code gets a new warning in `standard` and `strict`. The notes of the release name it.
- The finding is a warning only. A project that wants a failing check sets `[rules] SD906 = "error"`.

## Proof

- `cargo test --test finish`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
