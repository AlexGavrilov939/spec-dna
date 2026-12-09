---
status: approved
---
# `approve` restores the index after a hook, and tests of the record step: plan

## Files

- `src/approve.rs` `commit_one`: the index entry after a commit that a hook took away (D147).
- `src/git.rs` Only if a function for the index entry is new.
- `tests/approve_cmd.rs` The test of D147.
- `tests/accept_next.rs` The 2 tests of D148.
- `docs/commands.md` The section `approve`, step 11.
- `docs/troubleshooting.md` The line `git ended with success and made no commit`.
- `CHANGELOG.md` The fix, in the section of 0.9.2.

## Order

The rules are D147 and D148 of `docs/design/0.9.2.md`. `R:` names the responsible agent of each task.

- [x] t1: Run the 2 cases of D148 by hand on the tree at v0.9.1 before they become tests. If one case gives a wrong output, write it as a failing test, and report it as a defect. R: `test-engineer`. Files: `tests/accept_next.rs`. Verify: `cargo test --test accept_next` runs the 2 new tests.
- [x] t2: Change the test `approve_names_the_checkout_when_git_made_no_commit`: drop `git restore --staged`, and check that `git diff --cached --quiet` exits with 0. Commit it before the code. R: `test-engineer`. Files: `tests/approve_cmd.rs`. Verify: `cargo test --test approve_cmd` fails on this test before t3.
- [x] t3: Set the index entry of the file to the entry of `HEAD` when `HEAD` did not move, and add the sentence to the message. R: `core-engineer`. Files: `src/approve.rs`, `src/git.rs`. Verify: `cargo test --test approve_cmd` passes.
- [x] t4: Write the rule in the reference pages. The notes in `CHANGELOG.md` go in the commit of the release. R: `docs-editor`. Files: `docs/commands.md`, `docs/troubleshooting.md`. Verify: `pre-commit run --all-files` passes.
- [x] t5: Run the independent check of the finished work with `checker`. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open high item.
- [x] t6: Run `spec-dna finish approve-and-tests --dry-run`, read the diff, then run `spec-dna finish approve-and-tests`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish approve-and-tests --dry-run` passes.

## Risks

- Step 3 of `approve` proves that the index had the text of `HEAD` before the run, so the restore loses no staged edit.

## Proof

- `cargo test --test approve_cmd --test accept_next`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
