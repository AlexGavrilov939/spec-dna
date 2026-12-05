---
status: approved
---
# Two holes of the gate: a failed bound case, and a finding that a change of `spec-dna.toml` causes: plan

## Files

- `src/evidence.rs` The kind of a proof (a failed case) that the function `unproven` returns, and the finding SD624.
- `src/check.rs` The call of SD624, the filter of the diff mode, and the base diagnosis with the base configuration.
- `src/main.rs` The load of the base with the configuration of the base, for `check --base`, `check --staged` and the hook.
- `src/lifecycle.rs` The helper that tells whether the diff touches a path of the requirement or of the tag.
- `src/finish.rs` Step 5 of `finish`: the same SD624 rule as the check of the pull request.
- `src/diag.rs` The code SD624 and `Code::REPORT_CODES`.
- `src/config.rs` The profile row and the rule group of SD624.
- `src/upgrade.rs` The upgrade note of SD624.
- `schema/spec-dna.schema.json` The code in the list of the rules, where the schema lists the codes.
- `tests/evidence_reports.rs` The tests of SD624.
- `tests/rollup_checks.rs` The test of the `rolls-up` change.
- `tests/cli.rs` The tests of `check --staged` and `check --base` for a change of the configuration.
- `tests/golden/check-binds.json` The golden file of the codes, where it lists them.
- `tests/upgrade_cli.rs` The test that an upgrade gives no new finding.
- `tests/lifecycle_finished.rs` The test of SD911, a state code that a rule raises.
- `tests/evals_checks.rs` The test of SD506, which the base turns off.
- `tests/branch_approval.rs` The test of SD926, which a rule raises.
- `docs/diagnostics.md` The row of SD624 and the text of the gate.
- `docs/profiles.md` The row of SD624.
- `docs/config.md` The group `reports` and the base configuration.
- `docs/test-report.md` The reason of the failed case.
- `docs/commands.md` The text of `check --base` and `--staged`, and the upgrade note.
- `docs/adr/0001-information-model.md` A dated amendment for the configuration of the base.
- `docs/adr/0034-the-identity-of-a-test-case.md` A dated amendment for SD624.
- `CHANGELOG.md` The lines of the section 0.8.2, with the upgrade note.

## Order

The responsible agent of t1 is `test-engineer`, of t2 to t4 `diagnostics-engineer`, of t5 `architect`, and of t6 `docs-editor`.

- [x] t1: Write the tests that fail before the fix: a failed bound case in `standard` with `check --all --reports`, in a diff that touches the test, in a diff that touches none of the 3 (guard), and the change of `rolls-up` alone in `check --staged` and `check --base`. Files: `tests/evidence_reports.rs`, `tests/rollup_checks.rs`, `tests/cli.rs`. Verify: each new test fails on the base and each guard passes. Hours: 4.
- [x] t2: Add SD624: the kind of a proof, the finding, the filter of the diff mode, the code, the profile row and the rule group. Files: `src/evidence.rs`, `src/check.rs`, `src/lifecycle.rs`, `src/diag.rs`, `src/config.rs`, `schema/spec-dna.schema.json`, `tests/golden/check-binds.json`. Verify: `cargo test --test evidence_reports` passes, and `cargo test config` passes. Hours: 6.
- [x] t3: Diagnose the base with the configuration of the base, when the pin is equal and the configuration changed. Files: `src/main.rs`, `src/check.rs`. Verify: `cargo test --test rollup_checks --test cli` passes. Hours: 5.
- [x] t4: Prove that an upgrade still gives no new finding. Files: `src/upgrade.rs`, `tests/upgrade_cli.rs`. Verify: `cargo test --test upgrade_cli` passes. Hours: 2.
- [x] t5: Write the 2 dated amendments of the ADRs. Files: `docs/adr/0001-information-model.md`, `docs/adr/0034-the-identity-of-a-test-case.md`. Verify: `pre-commit run --all-files`. Hours: 2.
- [x] t6: Write the docs and the CHANGELOG lines, with the upgrade note. Files: `docs/diagnostics.md`, `docs/profiles.md`, `docs/config.md`, `docs/test-report.md`, `docs/commands.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files`. Hours: 3.
- [x] t7: Run the independent check and the acceptance pass, and finish the change. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish gate-holes --dry-run`. Hours: 2.

## Risks

- `src/evidence.rs` has about 16,000 lines. The change adds a kind to the value that `unproven` returns, at the place of the failed case.
- The base corpus is loaded with the layers of the head. The change loads it with the layers of the base only when the pin is equal. A test with a changed layer shows the result.
- A project that has `reports` set and a failed bound case gets a new error after the upgrade. The CHANGELOG and the upgrade note say so, with the rule that sets it down.
- The tables of `src/config.rs` and `docs/diagnostics.md` are the same lines that other changes of 0.8.2 edit. This change starts after the pull request of `bind-fixes` merges, or it merges the new master first.

## Proof

Each test fails before the fix, unless it says "guard".

- A project with `[evidence] reports`, an active requirement and a failed bound case: `check --all --reports` gives the error SD624 and exit code 1. Before: the warning SD616 and exit code 0.
- A diff that touches the test file of that tag gives SD624, and `check --reports` exits with 1. A diff that touches none of the requirement, the test and the tag gives no SD624 (guard). Before: nothing in both.
- A requirement with no bound case gives the warning SD616 in `standard` (guard). A rule for the group `reports` set to `warn` makes SD624 a warning (guard).
- A base that is clean and a head that adds `rolls-up` to `spec-dna.toml` only: `check --staged` and `check --base` report SD642 as new and exit with 1. Before: `0 new errors`.
- A change of the pin together with other lines gives no new finding for what the upgrade makes (guard).

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result accepted.
