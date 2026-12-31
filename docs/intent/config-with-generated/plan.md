---
status: approved
---
# A configuration change and the files that it generates may go together: plan

## Files

- `src/config_merge.rs` The edits of `spec-dna.toml` for `init --reconfigure` (a new file).
- `src/generated_run.rs` The run of `init --reconfigure` in a scratch copy of the base (a new file).
- `src/init.rs` The call of the edits, the note of the preview and the paths that `init` writes from an answer.
- `src/main.rs` The module lines, the rule of SD503 and the call of SD509.
- `src/harness.rs` The function that finds the entries of `.claude/settings.json` that the configuration does not write.
- `src/diag.rs` SD509 and the fix text of SD503.
- `src/config.rs` The row of SD509 in the table of profiles.
- `tests/reconfigure_keeps.rs` The edits of `init --reconfigure` (a new file).
- `tests/config_with_generated.rs` SD503 and SD509 (a new file).
- `tests/*.rs` The tests of SD503 that the new rule changes.
- `docs/adr/0061-a-configuration-change-with-its-generated-files.md` The decision.
- `docs/adr/0019-limits-of-0-7-0-part-a.md` The amendment that points to ADR 0061.
- `docs/diagnostics.md` SD503 and SD509.
- `docs/profiles.md` The row of SD509.
- `docs/commands.md` `init --reconfigure` and `check`.
- `docs/config.md` The text on a configuration change.
- `docs/init.md` The edits of `--reconfigure`.
- `CHANGELOG.md` The 3 entries.

## Order

- [x] t1: Write the edits of `spec-dna.toml` from the old text and the new text, with a fallback to the whole text, and call them from `init --reconfigure`. Files: `src/config_merge.rs`, `src/init.rs`, `src/main.rs`. Verify: `cargo test -j 2 config_merge -- --test-threads=4`.
- [x] t2: Test `--reconfigure` with comments, inline tables, keys in an unusual order, CRLF and no final newline. Files: `tests/reconfigure_keeps.rs`. Verify: `cargo test -j 2 --test reconfigure_keeps -- --test-threads=4`.
- [x] t3: Write the run of `init --reconfigure` in a scratch copy of the base, and the sort of the paths of SD503 into 3 classes. Files: `src/generated_run.rs`, `src/init.rs`, `src/main.rs`. Verify: `cargo build -j 2`.
- [x] t4: Test SD503: the files as the run gives them, a file with a hand edit, an extra file, a run that gives no result, a deleted file and a moved file. Files: `tests/config_with_generated.rs`. Verify: `cargo test -j 2 --test config_with_generated -- --test-threads=4`.
- [x] t5: Change the tests of SD503 that the new rule changes. Files: `tests/tree_binary.rs`, `tests/layer_cmd.rs`, `tests/agents_skills_check.rs`. Verify: `cargo test -j 2 --test tree_binary --test layer_cmd --test agents_skills_check -- --test-threads=4`.
- [x] t6: Change the other tests of SD503 that the new rule changes. Files: `tests/harness.rs`, `tests/upgrade_first_pr.rs`, `tests/upgrade_pin.rs`. Verify: `cargo test -j 2 --test harness --test upgrade_first_pr --test upgrade_pin -- --test-threads=4`.
- [x] t7: Add the function that finds the stale entries of `.claude/settings.json`, and call it for the head and for the base. Files: `src/harness.rs`, `src/main.rs`. Verify: `cargo build -j 2`.
- [x] t8: Add the code SD509, its row in the table of profiles and the fix text of SD503. Files: `src/diag.rs`, `src/config.rs`. Verify: `cargo test -j 2 diag -- --test-threads=4`.
- [x] t9: Test SD509 in each profile, and the base comparison. Files: `tests/config_with_generated.rs`. Verify: `cargo test -j 2 --test config_with_generated sd509 -- --test-threads=4`.
- [x] t10: Write SD503, SD509 and the profile row in the reference pages. Files: `docs/diagnostics.md`, `docs/profiles.md`, `docs/commands.md`. Verify: `cargo test -j 2 sd503 -- --test-threads=4`.
- [x] t11: Write the pages on `--reconfigure` and a configuration change, and the changelog. Files: `docs/config.md`, `docs/init.md`, `CHANGELOG.md`. Verify: `spec-dna check --base origin/master`.
- [x] t12: Add the amendment that points to ADR 0061. Files: `docs/adr/0019-limits-of-0-7-0-part-a.md`. Verify: `spec-dna check --base origin/master`.

## Risks

- A hand edit of a generated file in a pull request with `spec-dna.toml` gave no SD503 in 0.10.4, and it gives SD503 now. The owner asked for this rule.
- The run needs a copy of the tracked files of the base. A large repository takes longer for such a pull request. Other pull requests do not start the run.
- The run reads the tracked files of the base only. A file that the working tree has and git does not track is not in the copy.
- The size of the `src` part passes 500 lines. If so, the work stops, and the branch stays as it is.

## Proof

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in the branch. `pre-commit run --all-files` passes. `spec-dna check --base origin/master` gives 0 new errors and 0 new warnings. 300 random trees give the same output with this build and with 0.10.4, except where the spec asks for a difference.
