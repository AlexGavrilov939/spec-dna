---
status: approved
---
# A wrapper that does not break, and notes that name each fact: plan

## Files

- `src/report.rs` Rule 1: `run` with an empty key.
- `src/main.rs` The output of rule 1, the help of `evidence`, the print of the warning of rule 4 and the note of rule 7.
- `src/upgrade.rs` The note of rule 3 and the proposed text of rule 5.
- `src/detect.rs` The proposed text of a file of the list (rule 5).
- `docs/adr/0036-limits-of-0-8-1.md` The amendment for rule 1, after the owner allows it.
- `src/finish.rs` The search of rule 4.
- `src/stage.rs` The lines of `classify` (rule 6).
- `tests/evidence_reports.rs` The tests of rules 1, 2 and 7.
- `tests/upgrade_cli.rs` The tests of rules 3 and 5.
- `tests/finish.rs` The tests of rule 4.
- `tests/classify_cmd.rs` The tests of rule 6.
- `docs/commands.md` The sections `evidence`, `upgrade`, `finish`, `classify` and `check`, and the table of the exit codes.
- `docs/test-report.md` Rule 1.
- `docs/guides/change.md` The guard of a wrapper (rules 1 and 2).

## Order

The rules are the rules of [the spec](spec.md). Each test fails on the base `739024b1`, unless it says "guard". Each task with tests commits the tests first, in a commit of their own, and then the code. `R:` names the responsible agent of each task.

- [x] t1: Write the tests of rules 1 and 2 and then the code. With no key, `evidence run -- sh -c 'echo out; exit 7'` prints `out`, gives the warning and exits 7, and no `.stamp` file exists. `evidence stamp` exits 3 (guard). R: `diagnostics-engineer`. Files: `tests/evidence_reports.rs`, `src/report.rs`, `src/main.rs`. Verify: `cargo test --test evidence_reports` passes.
- [x] t2: Write the tests of rules 3 and 5 and then the code. The search uses `Git::grep_lines`. A project with no key has a `Makefile` that calls `evidence run`: `upgrade` names the `Makefile`. A Markdown file and a comment line do not count. A runner file in a folder shows as `**/<file name>`. R: `init-engineer`. Files: `tests/upgrade_cli.rs`, `src/upgrade.rs`, `src/detect.rs`. Verify: `cargo test --test upgrade_cli` passes.
- [x] t3: Write the amendment of ADR 0036 for rule 1, with the permission of the owner. R: `architect`. Files: `docs/adr/0036-limits-of-0-8-1.md`. Verify: `spec-dna check` gives no error for the file.
- [x] t4: Write the tests of rule 4 and then the code. A source file has a comment with the path of the folder: `finish --dry-run` and `finish` print the warning with path and line before any write, and exit 0. A longer slug with the same start does not match. R: `hygiene-engineer`. Files: `tests/finish.rs`, `src/finish.rs`, `src/main.rs`. Verify: `cargo test --test finish` passes.
- [x] t5: Write the test of rule 6 and then the code. R: `core-engineer`. Files: `tests/classify_cmd.rs`, `src/stage.rs`. Verify: `cargo test --test classify_cmd` passes.
- [x] t6: Write the test of rule 7 and then the code. R: `diagnostics-engineer`. Files: `tests/evidence_reports.rs`, `src/main.rs`. Verify: `cargo test --test evidence_reports` passes.
- [x] t7: Write rules 1 to 7 in the reference pages and the guide. R: `docs-editor`. Files: `docs/commands.md`, `docs/test-report.md`, `docs/guides/change.md`. Verify: `pre-commit run --all-files` passes.
- [x] t8: Run the independent check of the finished work with `checker`. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open blocker.
- [ ] t9: Run the acceptance pass: `spec-dna next wrapper-and-notes` prints the prompt of the agent `acceptor`. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t10: Run `spec-dna finish wrapper-and-notes --dry-run`, read the diff, then run `spec-dna finish wrapper-and-notes`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish wrapper-and-notes --dry-run` passes.

## Risks

- Rule 1 changes an exit code. A CI step that relies on code 3 to find an unset key stops to find it. The warning stays in the log.
- Rule 4 adds one `git grep` to `finish`. It adds none to `check`, `status` or `next`.
- Rule 7 adds a note to `check --reports` of a project with no key, and to no other run.

## Proof

- `cargo test --test evidence_reports --test upgrade_cli --test finish --test classify_cmd`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result `accepted`.
