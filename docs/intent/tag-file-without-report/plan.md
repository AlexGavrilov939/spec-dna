---
status: approved
---
# SD626: a test file with a tag that no report names

## Files

- `src/evidence.rs` The field `unreported` of a tag, its value in `bind_covers`, and the diagnostics of SD626.
- `src/upgrade.rs` The other place that builds a tag.
- `src/finish.rs` The note of SD626 at step 5, and a tag that a test builds.
- `src/diag.rs` The code SD626 and the list of the codes of the reports.
- `src/config.rs` The profile row of SD626, the group `reports`, and the tests of the table.
- `src/check.rs` The call of the diagnostics of SD626.
- `src/main.rs` The gate of SD626 in the diff mode, and the help text of `check`.
- `tests/evidence_reports.rs` The tests of SD626.
- `tests/git_count.rs` The count of git calls, if the gate adds one.
- `docs/diagnostics.md` The row and the rules of SD626.
- `docs/profiles.md` The row of SD626 in the group `reports`.
- `docs/config.md` The list of the codes of the group `reports`.
- `docs/commands.md` The list of the items of `check --reports`.
- `docs/test-report.md` The limit that SD626 narrows.
- `docs/guides/test-reports.md` What to do with SD626.
- `docs/guides/change.md` The row of the codes of the reports.
- `CHANGELOG.md` The line under Unreleased.

## Order

- [ ] t1: Write the tests of SD626, and see them fail. Files: `tests/evidence_reports.rs`. Verify: `cargo test --test evidence_reports tag_file` fails for SD626 only.
- [ ] t2: Add the code SD626 with its profile row and its group. Files: `src/diag.rs`, `src/config.rs`. Verify: `cargo test config` passes.
- [ ] t3: Compute `unreported` in `bind_covers`, and give the diagnostics. Files: `src/evidence.rs`, `src/upgrade.rs`, `src/finish.rs`, `src/check.rs`. Verify: the tests of the check mode pass.
- [ ] t4: Gate SD626 in the diff mode, and print the note at `finish`. Files: `src/main.rs`, `src/finish.rs`, `tests/git_count.rs`. Verify: `cargo test --test evidence_reports` and `cargo test --test git_count` pass.
- [ ] t5: Write the docs and the line of the changelog. Files: `docs/diagnostics.md`, `docs/profiles.md`, `docs/config.md`, `docs/commands.md`, `docs/test-report.md`, `docs/guides/test-reports.md`, `docs/guides/change.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files` passes.
- [ ] t6: Compare the output with 0.10.3 on random trees, and run the full checks. Files: none. Verify: the outputs differ only in the lines of SD626, and `cargo test` passes.

## Risks

- A false warning for a file that a report names with a locator that spec-dna cannot read (a word, a title, no `classname`). The rule counts the file as named only by a `file` or by a full locator, so such a report can give a false SD626. The tag must also be unbound, which narrows it. The docs name the limit.
- The count of git calls in the gate. SD626 shares the diff paths of SD624, and it reads them only when a finding exists.
- A merge conflict in the profile table and in `GROUPS` with another new code. The change adds one entry to each.

## Proof

- `tests/evidence_reports.rs` runs `check --reports` on a tree with a shell test that holds a tag, and it checks the cases: a file that no report names, a file that a report names, a tag that binds, a requirement with `verified-by`, `lite`, `--all`, the diff mode and `finish`.
- The output of the binary of this tree and of 0.10.3 on at least 300 random trees differs only in the lines of SD626.
