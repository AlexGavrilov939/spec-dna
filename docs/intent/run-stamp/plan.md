---
status: approved
---
# `evidence run` and the kind of a stamp: plan

## Files

- `src/report.rs` The stamp of version 2, its reader and writer, the run, and the evidence of reuse (R1 and R2).
- `src/tree.rs` A function that gives the newest file of the code tree and its time.
- `src/main.rs` The `--` of the argument parser, `evidence run`, the warning and the `--json` of `evidence stamp`, the help text and the exit codes.
- `src/diag.rs` The code SD622 and `Code::REPORT_CODES`.
- `src/config.rs` The profile row and the rule group of SD622, and the fix text of SD613 and SD614.
- `src/detect.rs` The note for a test hook, which names `evidence run`.
- `src/init.rs` The text of that note.
- `tests/evidence_reports.rs` The tests of `evidence run`, of the stamp and of SD622.
- `docs/commands.md` The section `evidence` and the exit codes.
- `docs/test-report.md` The sections "Turn the reports on", "The code tree and the stamp", "A hook that runs the tests", "What the reports do not prove" and "Known limits".
- `docs/diagnostics.md` The row of SD622 and the range of the test report codes.
- `docs/profiles.md` The row of SD622.
- `docs/init.md` The note of the hook.
- `docs/guides/change.md` The section "Test reports in CI".
- `docs/glossary.md` The terms "run stamp" and "plain stamp".
- `src/finish.rs` The note of SD622 as a warning at step 5.1, the stop where a rule makes SD622 an error, and the text of the stop.
- `tests/init_change.rs` The text of the note of a test hook.
- `tests/upgrade_cli.rs` The text of the note of a test hook.
- `docs/config.md` The codes of the group `reports`.

## Order

The responsible agent of t1 is `test-engineer`, of t2 `core-engineer`, of t3 `diagnostics-engineer`, of t4 `init-engineer`, and of t5 `docs-editor`.

- [x] t1: Write the tests of D102 and D103 that fail before the fix, with the guards. Each test sets the modification times with `File::set_modified`. Files: `tests/evidence_reports.rs`. Verify: `cargo test --test evidence_reports` fails in the new tests and passes in the guards. Hours: 4.
- [x] t2: Add the `--` of the argument parser, `evidence run`, and the stamp of version 2 with the reader for version 1. Files: `src/main.rs`, `src/report.rs`. Verify: the tests of `evidence run` pass. Hours: 6.
- [x] t3: Add R1 and R2, the `reused` line, SD622 with its profile rows, and the `reused` field of `evidence stamp --json`. Files: `src/report.rs`, `src/tree.rs`, `src/diag.rs`, `src/config.rs`, `src/main.rs`. Verify: the tests of SD622 and the unit test of the profile rows pass. Hours: 6.
- [x] t4: Name `evidence run` in the note for a test hook. A hook entry that holds `evidence run` or `evidence stamp` gets no note. Files: `src/detect.rs`, `src/init.rs`. Verify: `cargo test --test init_profiles` passes. Hours: 2.
- [x] t5: Write the reference pages. The entry of the CHANGELOG is left to the release change. Files: `docs/commands.md`, `docs/test-report.md`, `docs/diagnostics.md`, `docs/profiles.md`, `docs/init.md`, `docs/guides/change.md`, `docs/glossary.md`. Verify: `pre-commit run --all-files`. Hours: 3.
- [ ] t6: Run the independent check and the acceptance pass, and finish the change. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish run-stamp --dry-run`. Hours: 2.

## Risks

- Another slice (`check-findings`) edits the same tables of `src/config.rs` and `docs/diagnostics.md`. It starts after this change merges.
- R2 reads the modification time of each file of the code tree. A cache that restores files with old times gives SD622, which is correct, and a formatter that writes the same bytes gives a false one. SD622 stays a warning.
- `src/report.rs` and `src/main.rs` are large. The change adds code and does not move code.

## Proof

Each test fails before the fix, unless it says "guard". The new tests are in `tests/evidence_reports.rs`.

- `evidence run -- sh -c '<write a line report>'` writes a stamp of the kind `run` with `exit 0`, and `check --reports` reads the report as fresh. Before: exit code 2.
- A program that writes the report and exits with 1: the stamp holds `exit 1`, and `evidence run` exits with 1.
- A program that edits a tracked code file: exit code 1, and no stamp changes. A program that writes no report: exit code 1, and the old stamp stays.
- A plain stamp of an old report after an edit of a tracked file gives SD622 with `reused stamp <tree>`. An old report with no earlier stamp gives SD622 with `reused file <path>`.
- Guards: the documented hook gives no SD622; a deterministic report gives none; a stamp of version 1 gives none; `lite` gives none and the rule `SD622 = "error"` makes it an error.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result accepted.
