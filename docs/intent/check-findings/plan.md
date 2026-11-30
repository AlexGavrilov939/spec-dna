---
status: approved
---
# Two findings of `check`: a summary with no pin, and a tag above a group: plan

## Files

- `src/rollup.rs` The test of a summary with no pin and an empty frontier, with the reason.
- `src/check.rs` The call of the new check for SD649.
- `src/evidence.rs` The finding SD623 for each full `covers:` tag whose bind has the reason `group`.
- `src/diag.rs` The codes SD649 and SD623, and `Code::REPORT_CODES`.
- `src/config.rs` The profile rows and the rule groups of the 2 codes.
- `tests/rollup_checks.rs` The tests of SD649, with a summary over draft requirements only.
- `tests/evidence_reports.rs` The tests of SD623.
- `docs/diagnostics.md` The rows of the 2 codes.
- `docs/profiles.md` The rows of the 2 codes.
- `docs/test-report.md` Limit 3 of "Known limits" and the section "The test under the tag".
- `docs/types.md` The summary with no pin.
- `docs/commands.md` The links to the 2 headings of `docs/diagnostics.md` that now name SD623 and SD649, and the line of `check --reports`.
- `src/finish.rs` The note of SD623 as a warning at step 5.
- `docs/config.md` The codes of the groups `reports` and `rollup`.
- `src/main.rs` The text of `check --help` names SD623.

## Order

The responsible agent of t1 is `test-engineer`, of t2 `hygiene-engineer`, of t3 and t4 `diagnostics-engineer`, and of t5 and t6 `docs-editor`.

- [x] t1: Write the tests of SD649 and SD623 that fail before the fix. Files: `tests/rollup_checks.rs`, `tests/evidence_reports.rs`. Verify: both new test groups fail on the base and the guards pass. Hours: 3.
- [x] t2: Add SD649: a summary with no pin, an empty frontier and no roll-up document that pins it gives a warning that names the reason, for example that each requirement under it is a draft. Files: `src/rollup.rs`, `src/check.rs`. Verify: `cargo test --test rollup_checks` passes. Hours: 4.
- [x] t3: Add SD623 with the message of D106. Files: `src/evidence.rs`. Verify: `cargo test --test evidence_reports` passes. Hours: 4.
- [x] t4: Add the codes, the profile rows and the rule groups, and check that the unit test of the profile table lists the 2 codes. Files: `src/diag.rs`, `src/config.rs`. Verify: `cargo test config` passes. Hours: 2.
- [x] t5: Write the rows in the tables of codes and profiles. Files: `docs/diagnostics.md`, `docs/profiles.md`. Verify: `pre-commit run --all-files`. Hours: 1.
- [x] t6: Write the limits and the summary with no pin. Files: `docs/test-report.md`, `docs/types.md`. Verify: `pre-commit run --all-files`. Hours: 1.
- [ ] t7: Run the independent check and the acceptance pass, and finish the change. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish check-findings --dry-run`. Hours: 2.

## Risks

- `src/evidence.rs` has about 16,000 lines. The change adds one finding at the place that gives the reason `group`.
- The tables of `src/config.rs` and `docs/diagnostics.md` are the same lines that the change `run-stamp` edits. This change starts after `run-stamp` merges.

## Proof

Each test fails before the fix, unless it says "guard".

- A summary over draft requirements only gives SD649 and the reason. Before: no finding.
- A tag above a `describe` with 2 tests, a report with 2 passed cases and `check --reports` give SD623 on the line of the tag. Before: no finding.
- A requirement whose only tag is the group tag gives SD616 with the reason `group` and SD623 (guard).
- Guards: a summary with a pin gives no SD649; `lite` gives neither code; the rule `SD623 = "error"` makes it an error; a tag above a test gives no SD623.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result accepted.
