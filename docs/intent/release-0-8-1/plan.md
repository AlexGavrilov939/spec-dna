---
status: approved
---
# Release 0.8.1: plan

## Files

- `CHANGELOG.md` The date of the section 0.8.1, the entry of the `upgrade` note and of the `--help`, and the section "Known limits of 0.8.1".
- `docs/test-report.md` The section "Known limits of 0.8.1".
- `docs/commands.md` The sentence on the stamp in `evidence`, and the note of `upgrade`.
- `src/main.rs` The `--help` of `check` and of `evidence`.
- `src/upgrade.rs` The note for a changed advisor rule, and its unit tests.
- `src/harness.rs` The test that the generated text holds the text that `upgrade` looks for.
- `tests/init_profiles.rs` The test of the note in `upgrade`, and the test of the tag in the CI job of `init`.

## Order

The responsible agent of t1 is `release-engineer`, of t2 `init-engineer`, of t3 `core-engineer` and of t4 and t5 `release-engineer`.

- [x] t1: Write the 5 limits in `docs/test-report.md`, in `CHANGELOG.md` and in the section `evidence` of `docs/commands.md`. Set the date of the section 0.8.1. Files: `CHANGELOG.md`, `docs/test-report.md`, `docs/commands.md`. Verify: `pre-commit run --all-files`. Hours: 1.
- [x] t2: Name `spec-dna-report 1` and the page of the format in the `--help` of `check` and of `evidence`. Files: `src/main.rs`. Verify: `spec-dna check --help` and `spec-dna evidence --help` hold the line and the link. Hours: 1.
- [x] t3: Print one `note:` line when `upgrade` writes a file that holds an older advisor rule, with unit tests and a test on the fixtures of 0.6.1 to 0.7.1. Files: `src/upgrade.rs`, `src/harness.rs`, `tests/init_profiles.rs`, `docs/commands.md`. Verify: `cargo test upgrade` and `cargo test --test init_profiles` pass. Hours: 2.
- [x] t4: Prove that the CI job of `init` installs the tag of this version, with a test. Files: `tests/init_profiles.rs`. Verify: `cargo test --test init_profiles the_ci_jobs` passes. Hours: 1.
- [x] t5: Run `checker` on the commits since `9ee8677`, prove `upgrade` on the fixture projects of 0.8.0 (a second run changes nothing), and run all required checks. Files: none. Verify: the commands of the `Proof` section. Hours: 2.

## Risks

- The note of `upgrade` finds an older rule by the absence of the text of the new rule. A project with the new rule already gets no note, and a project with no advisor gets none. The unit tests cover both.
- The CHANGELOG date is the date of the tag. If the tag waits for another day, the date is wrong, and the release is not published until it is right.
- The release is immutable after the publication, so each check comes before the tag.

## Proof

- `cargo test` passes, with the new tests: the note for a changed advisor rule (silent for a new file, for a file with the new rule and for a text with no rule), the test on the fixtures of 0.6.1 to 0.7.1 with a second run that is silent, and the tag of the CI job.
- `spec-dna check --help` and `spec-dna evidence --help` name `spec-dna-report 1` and `docs/test-report.md#the-report-formats`.
- `upgrade` of the final binary on the 12 fixture projects that the 0.8.0 binary wrote: one commit, a second run that changes nothing, and no new error of `check --all`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, and `checker` reports no open blocker.
