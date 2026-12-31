---
status: approved
---
# A report goes stale only when its own sources change: plan

## Files

- `docs/adr/0060-a-report-goes-stale-only-when-its-sources-change.md` The design of the change.
- `src/config.rs` The table `[[evidence.scope]]` and its validation.
- `src/tree.rs` The scope of a report and the scoped hash.
- `src/report.rs` The key `scope` of a stamp, the check of freshness, `evidence stamp` and `evidence run`.
- `src/main.rs` The line and the JSON field of each report, and the config change rule.
- `src/init.rs` `init --reconfigure` writes the tables again.
- `tests/evidence_reports.rs` The test of rule 8: a change of the scope.
- `schema/spec-dna.schema.json` The schema of the table.
- `tests/evidence_scope.rs` The tests of rules 1 to 8.
- `docs/config.md` The table.
- `docs/commands.md` The output of `evidence stamp` and `evidence run`.
- `docs/test-report.md` The stamp and the scope.
- `docs/guides/test-reports.md` The guide.
- `docs/diagnostics.md` The row of SD614.
- `CHANGELOG.md` The line of the change.

## Order

- [x] t1: Write the table and its validation in the configuration, and the scope and the scoped hash in the code tree. Files: `src/config.rs`, `src/tree.rs`. Verify: `cargo test --bins -- tree:: config::` passes.
- [x] t2: Write the stamp key, the check of freshness, the reuse rule, and the output of `evidence stamp` and `evidence run`. Files: `src/report.rs`, `src/main.rs`. Verify: `cargo test --test evidence_reports --test evidence_scope` passes.
- [x] t3: Write `init --reconfigure` and the schema. Files: `src/init.rs`, `schema/spec-dna.schema.json`. Verify: `cargo test --test init_profiles` passes.
- [x] t4: Write the tests of rules 1 to 8, and the random trees with an oracle that shares no code with the binary. Files: `tests/evidence_scope.rs`, `tests/evidence_reports.rs`. Verify: `cargo test --test evidence_scope --test evidence_reports` passes, and the random trees agree with the oracle.
- [x] t5: Write the reference pages. Files: `docs/config.md`, `docs/commands.md`, `docs/diagnostics.md`. Verify: `cargo test --test docs_links` passes.
- [x] t6: Write the page of the reports, the guide and the line of the change. Files: `docs/test-report.md`, `docs/guides/test-reports.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files` passes.
- [x] t7: Run the acceptance pass: `spec-dna next evidence-scope` prints the prompt. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- A scope that leaves out the test files of a report lets an edit of a test keep the report fresh. The docs name this limit, and the commands warn for a case with a `file`.
- A tree with no scope must keep its stamps byte for byte. The random trees compare the stamps of 0.10.4 and of this build.

## Proof

- `cargo test --test evidence_scope --test evidence_reports`.
- A synthetic tree with 2 reports and 2 scopes: an edit outside, an edit inside, an added file, a file moved out, and a wider scope.
- The random trees agree with an oracle in plain Python, and a tree with no scope agrees with 0.10.4.
