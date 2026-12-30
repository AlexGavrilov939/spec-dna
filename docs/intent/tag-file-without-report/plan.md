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
- `tests/golden/check-binds.json` The golden file of `check --reports --json`: its fixture has a tag in a file that no report names.
- `docs/diagnostics.md` The row and the rules of SD626.
- `docs/profiles.md` The row of SD626 in the group `reports`.
- `docs/config.md` The list of the codes of the group `reports`.
- `docs/commands.md` The list of the items of `check --reports`.
- `docs/test-report.md` The limit that SD626 narrows.
- `docs/guides/test-reports.md` What to do with SD626.
- `docs/guides/change.md` The row of the codes of the reports.
- `CHANGELOG.md` The line under Unreleased.

## Order

- [x] t1: Write the tests of SD626, and see them fail. Files: `tests/evidence_reports.rs`. Verify: `cargo test --test evidence_reports tag_file` fails for SD626 only.
- [x] t2: Add the code SD626 with its profile row and its group. Files: `src/diag.rs`, `src/config.rs`. Verify: `cargo test config` passes.
- [x] t3: Compute `unreported` in `bind_covers`, and give the diagnostics. Files: `src/evidence.rs`, `src/upgrade.rs`, `src/finish.rs`. Verify: `cargo build` passes.
- [x] t4: Call the diagnostics, and gate SD626 in the diff mode. Files: `src/check.rs`, `src/main.rs`, `tests/git_count.rs`. Verify: `cargo test --test evidence_reports` and `cargo test --test git_count` pass.
- [x] t5: Print the note of SD626 at `finish`, and update the golden file of the binds. Files: `src/finish.rs`, `tests/golden/check-binds.json`. Verify: the test of `finish` and `cargo test --test cli` pass.
- [x] t6: Write the pages of the codes. Files: `docs/diagnostics.md`, `docs/profiles.md`, `docs/config.md`. Verify: `pre-commit run --all-files` passes.
- [x] t7: Write the pages of the commands and of the reports. Files: `docs/commands.md`, `docs/test-report.md`, `docs/guides/test-reports.md`. Verify: `pre-commit run --all-files` passes.
- [x] t8: Write the row of the change guide and the line of the changelog. Files: `docs/guides/change.md`, `CHANGELOG.md`. Verify: `cargo test --test changelog` passes.
- [x] t9: Compare the output with 0.10.3 on random trees, and run the full checks. Files: none. Verify: the outputs differ only in the lines of SD626, and `cargo test` passes.

## Risks

- A false warning for a file that a report names with a locator that spec-dna cannot read (a word, a title, no `classname`). The rule counts the file as named only by a `file` or by a full locator, so such a report can give a false SD626. The tag must also be unbound, which narrows it. The docs name the limit.
- The count of git calls in the gate. SD626 shares the diff paths of SD624, and it reads them only when a finding exists.
- A merge conflict in the profile table and in `GROUPS` with another new code. The change adds one entry to each.

## Proof

- `tests/evidence_reports.rs` runs `check --reports` on a tree with a shell test that holds a tag, and it checks the cases: a file that no report names, a file that a report names, a tag that binds, a requirement with `verified-by`, `lite`, `--all`, the diff mode and `finish`.
- The output of the binary of this tree and of 0.10.3 on at least 300 random trees differs only in the lines of SD626.
