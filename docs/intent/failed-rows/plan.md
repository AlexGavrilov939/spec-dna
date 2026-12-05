---
status: approved
---
# A failed row of a parameterised test is an error: SD624: plan

## Files

- `src/evidence.rs` The flag `clash` of a bind, and the choice of the failed tag for SD624.
- `tests/evidence_reports.rs` The tests of a failed row, of a failed subtest and of 2 tests with one name.
- `docs/diagnostics.md` The rows of SD616 and SD624.
- `docs/adr/0034-the-identity-of-a-test-case.md` One sentence of the amendment of 2026-11-30.
- `CHANGELOG.md` The lines of the section 0.8.2.

## Order

The responsible agent of t1 is `test-engineer`, of t2 `diagnostics-engineer`, and of t3 `docs-editor`.

- [x] t1: Write the tests that fail before the fix: a failed row of a parameterised test, a failed Go subtest and a failed row beside a passed row, and the guard of 2 tests with one name. Files: `tests/evidence_reports.rs`. Verify: each new test fails on the base and the guard passes. Hours: 2.
- [x] t2: Add the flag `clash` and use it where SD624 takes the failed tag. Files: `src/evidence.rs`. Verify: `cargo test --test evidence_reports` and `cargo test --bin spec-dna` pass. Hours: 2.
- [x] t3: Write the docs, the sentence of ADR 0034 and the CHANGELOG lines. Files: `docs/diagnostics.md`, `docs/adr/0034-the-identity-of-a-test-case.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files`. Hours: 1.
- [x] t4: Run the independent check and the acceptance pass, and finish the change. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish failed-rows --dry-run`. Hours: 2.

## Risks

- The parity tests compare the binder with the reference binder. The flag is a field of `Places`, which no equality sees, so the reference binder needs no copy.
- ADR 0034 has about 260 characters of room under the hard budget of 14,000. The sentence is short.
- Other `shared` texts stay as they are: the text of SD616 for a set of 2 or more cases that is no SD624 case keeps its words.

## Proof

Each test fails before the fix, unless it says "guard".

- A tag above a parameterised test, a report with a passed row and a failed row: `check --reports --all` gives the error SD624 in `standard`. Before: the warning SD616.
- A Go subtest that failed, with the case of the test itself failed: the error SD624. Before: the warning SD616.
- 2 classes with the same name in one file, each with the test, one case failed and one passed: the warning SD616 and no SD624 (guard).
- A single failed test still gives SD624 (guard).
- A Playwright test that failed in one project and passed or was skipped in another, in one report: the error SD624. Before the second fix: the warning SD616.
- 2 tests with one name in the line format with no path (a summary), one passed and one failed: the warning SD616 and no SD624. Before the third fix: the error SD624.
- A Go test that failed in both runs of `-count=2`, with subtests that each failed once and passed once: the error SD624. Before the third fix: the warning SD616.
- A load of 2,000 tags and 600,000 cases of one test name, with 1 failed case: `check --reports --all` takes about as long as on the base (about 1 s, not 199 s). Before the fourth fix: 199 s (guard of limit 17).

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result accepted.
