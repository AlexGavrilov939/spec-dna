---
status: approved
---
# A record for a large change: plan

## Files

- `tests/accept_large.rs` A new test file: the change of 166 code paths (rule 12), the record of 0.9.3 (rules 2 and 6), the compare of SD929 (rule 4), the limit in `accept` and in SD928 (rules 8 and 9) and the limit in the brief (rule 14).
- `tests/branch_approval.rs` The plan of the base tree and reason 8 of SD910 (rule 13).
- `tests/accept_cmd.rs` The scope of the skeleton has no entry of `paths` (rule 1).
- `tests/init_profiles.rs` `init --reconfigure` keeps the key.
- `src/record.rs` The stored scope, the rules of SD928 (rule 3), the ceiling (rule 10), the limit in the brief (rule 14) and their unit tests.
- `src/approval.rs` The plan of the base tree in reason 8 of SD910 (rule 13).
- `src/acceptance.rs` The compare of SD929 (rules 4 and 5) and the limit of SD928 (rule 9).
- `src/accept.rs` The stored scope in the brief and the skeleton, the refusal of rule 6, the limit of rule 8 and the value of the key in the brief (rule 14).
- `src/config.rs` The key `[change] max-record-bytes` (rule 7) and its unit tests.
- `src/init.rs` `init --reconfigure` keeps the key.
- `schema/spec-dna.schema.json` The key.
- `docs/config.md` The key.
- `docs/commands.md` The record and the brief of `accept`.
- `docs/diagnostics.md` The SD928 and SD929 rows, and the plan of the base tree in SD910.
- `docs/guides/approve.md` The plan of the base tree in SD910 (rule 13).
- `docs/init.md` The keys that `init --reconfigure` keeps.
- `docs/adr/0054-a-record-for-a-large-change.md` The decision.
- `.claude/agents/ownership.md` The row of `tests/accept_large.rs`.
- `CHANGELOG.md` The lines of the change under `[Unreleased]`.

## Order

The rules are the rules of [the spec](spec.md). `R:` names the responsible agent of each task.

- [x] t1: Write the tests first, and commit them before the code: rules 1 to 4, 6, 8, 9, 12, 13 and 14 in a new test file and in `tests/branch_approval.rs`, the changed scope of the skeleton, and the key kept by `init --reconfigure`. R: `test-engineer`; `diagnostics-engineer` for SD910. Files: `tests/accept_large.rs`, `tests/branch_approval.rs`, `tests/accept_cmd.rs`, `tests/init_profiles.rs`. Verify: `cargo test --test accept_large --test accept_cmd --test init_profiles --test branch_approval` fails on each new case before t2, except the controls that keep a result of 0.10.0.
- [x] t2: Write the stored scope, the rules of SD928, the ceiling, the key and the value of the key in the brief, with their unit tests. R: `core-engineer`. Files: `src/record.rs`, `src/config.rs`, `schema/spec-dna.schema.json`. Verify: `cargo test --bin spec-dna -- record:: config::` passes.
- [x] t3: Write the compare of SD929, the limit of SD928, the 3 places of `accept`, the key of `init --reconfigure` and the plan of the base tree in reason 8 of SD910. R: `core-engineer`; `diagnostics-engineer` for SD910, SD928 and SD929. Files: `src/acceptance.rs`, `src/accept.rs`, `src/init.rs`, `src/approval.rs`. Verify: `cargo test --test accept_large --test accept_cmd --test acceptance_checks --test accept_followup --test branch_approval --test init_profiles` passes.
- [x] t4: Write the key, the record, the brief, the SD910, SD928 and SD929 rows and the line of the change in the reference pages, the guide and `CHANGELOG.md`. R: `docs-editor`. Files: `docs/config.md`, `docs/commands.md`, `docs/diagnostics.md`, `docs/guides/approve.md`, `docs/init.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files` and `cargo test --test docs_links --test changelog` pass.
- [x] t5: Run the independent check of the finished work. R: `checker`. Files: none: the check edits no file. Verify: the report has no open high item.
- [ ] t6: Run the acceptance pass: `spec-dna next record-limit` prints the prompt of `spec-dna accept record-limit`. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t7: Run `spec-dna finish record-limit --dry-run`, read the diff, then run `spec-dna finish record-limit`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish record-limit --dry-run` passes.

## Risks

- The tests that pin the scope of a skeleton or of a brief change. A reviewer must read each change as rule 1, not as a regression.
- A project in the middle of a change that moves from 0.10.0 to 0.10.1 cannot add a second acceptor to its record (rule 6). The release page names the fix: delete the record and accept again.
- Rule 13 makes SD910 less strict for a path that the approved plan of the base tree has. A branch with approval commits of its own gets reason 8 for fewer paths. The 5 controls of `tests/branch_approval.rs` keep reasons 2, 8 and 9 for each other case.

## Proof

- `cargo test --test accept_large --test accept_cmd --test acceptance_checks --test accept_followup --test branch_approval --test init_profiles`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
- `cargo run --quiet -- check` of this repository passes.
- `cargo test --test branch_approval -- a_plan_that_the_base_approves_covers_a_path_that_an_older_approval_of_the_branch_lacks` passes, and fails with the build before t3.
