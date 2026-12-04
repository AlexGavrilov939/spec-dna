---
status: approved
---
# Three fixes of the bind of a `covers:` tag: a name on the next line, a wildcard for the cases of a test, an empty report: plan

## Files

- `src/evidence.rs` The scanner joins the next code line for a call head, and the parser and both binders read the wildcard.
- `src/report.rs` The message `empty` for a report of 0 bytes.
- `src/diag.rs` The text of SD615 and SD616 where it names the empty file or the wildcard.
- `tests/evidence_reports.rs` The tests of the 3 rules, and the rows of the runner table.
- `tests/fixtures/runners/**` The layout of the first fix in the sources of the Vitest and Jest projects, and the reports that `generate.sh` writes again.
- `docs/test-report.md` The rule of the call head over 2 lines, the wildcard and the limit that it removes.
- `docs/diagnostics.md` SD615 and the reason `no-case`.
- `docs/commands.md` The text of `evidence stamp` for an empty report.
- `docs/adr/0034-the-identity-of-a-test-case.md` A dated amendment for the wildcard. It amends a rule of ADR 0024, and ADR 0024 stays as it is: it has 9 characters left under the hard budget (SD702).
- `CHANGELOG.md` The 3 lines of the section 0.8.2.

## Order

The responsible agent of t1 is `test-engineer`, of t2 to t4 `diagnostics-engineer`, of t5 `architect`, and of t6 `docs-editor`.

- [x] t1: Write the tests that fail before the fix: a call head over 2 lines for each form, the wildcard in the parser and the binder, and an empty report at `stamp` and SD615. Files: `tests/evidence_reports.rs`, `src/evidence.rs`, `src/report.rs`. Verify: each new test fails on the base and each guard passes. Hours: 4.
- [x] t2: Join the next code line of a call head that ends with `(`, in the scanner and in the reference binder. Files: `src/evidence.rs`. Verify: `cargo test evidence` passes, with the parity test. Hours: 5.
- [x] t3: Read the wildcard in the parser and the binder. Files: `src/evidence.rs`, `src/diag.rs`. Verify: `cargo test evidence` passes. Hours: 4.
- [x] t4: Say `empty` and name the file. Files: `src/report.rs`. Verify: `cargo test report` passes. Hours: 1.
- [x] t5: Write the dated amendment for the wildcard in ADR 0034. It amends a rule of ADR 0024. Files: `docs/adr/0034-the-identity-of-a-test-case.md`. Verify: `pre-commit run --all-files`. Hours: 1.
- [x] t6: Add the layout to the fixture sources, write the reports again, and write the docs and the CHANGELOG lines. Files: `tests/fixtures/runners/**`, `tests/evidence_reports.rs`, `docs/test-report.md`, `docs/diagnostics.md`, `docs/commands.md`, `CHANGELOG.md`. Verify: `cargo test --test evidence_reports` passes, and `pre-commit run --all-files`. Hours: 4.
- [x] t7: Run the independent check and the acceptance pass, and finish the change. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish bind-fixes --dry-run`. Hours: 2.

## Risks

- `src/evidence.rs` has about 16,000 lines, and `definition()` returns one line. The change builds an owned text for the 2-line case, so `Scan.text` and `Def.text` can need `Cow`.
- The runner fixtures need `npm` and a network for `generate.sh`. If the run has no network, the layout goes in the in-memory table `runners()` and in the scanner rows only, and the report says so. No report is edited by hand.
- The pinned counts of `each_tag_of_each_real_report_has_the_bind_of_the_table` change when a fixture gets a new key.

## Proof

Each test fails before the fix, unless it says "guard".

- A `covers:` tag above `it(` with the title on the next line binds the case, for the call forms of the table. Before: "is not a test", reason `no-test`.
- `case:"closes*"` binds the cases `closes[1]` and `closes[2]` of a parameterised test, and a tag with `case:"closes"` still binds the exact name (guard). Before: no case binds.
- A report of 0 bytes: `evidence stamp` names the file and says `empty`, and SD615 says `empty`. Before: `unknown format`.
- Guards: a tag above a group still gives SD623; the existing runner reports bind as before.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result accepted.
