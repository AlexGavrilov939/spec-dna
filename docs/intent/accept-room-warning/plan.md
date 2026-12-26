---
status: approved
---
# A warning when the skeleton leaves the acceptor no room: plan

## Files

- `tests/accept_room.rs` The cases of rules 1 to 5.
- `src/accept.rs` The size of the skeleton in `--brief` and the warning (rules 1 to 4).
- `docs/commands.md` The warning in the section of `accept`.
- `docs/adr/0056-a-warning-when-a-record-has-little-room.md` The new ADR: the way taken and why.
- `docs/adr/0054-a-record-for-a-large-change.md` The status `accepted`, and the text of its amendments, which no longer wait for an acceptance.
- `CHANGELOG.md` The line of the change.

## Order

The rules are the rules of [the spec](spec.md). `R:` names the responsible agent of each task.

- [x] t1: Write the cases first, and commit them before the code: a skeleton with room, a skeleton with less than a quarter left, the exact edge, the limit at its ceiling, `--json`, and the same stdout with and without the warning. R: `test-engineer`. Files: `tests/accept_room.rs`. Verify: `cargo test --test accept_room` fails on each new case before t2.
- [x] t2: Write the size of the skeleton in `--brief` and the warning. R: `diagnostics-engineer`. Files: `src/accept.rs`. Verify: `cargo test --test accept_room --test accept_large` passes.
- [x] t3: Write the rule in the reference page and the new ADR. R: `docs-editor`. Files: `docs/commands.md`, `docs/adr/0056-a-warning-when-a-record-has-little-room.md`. Verify: `pre-commit run --all-files` and `cargo test --test docs_links` pass.
- [x] t4: Write the line of the change. R: `release-engineer`. Files: `CHANGELOG.md`. Verify: `cargo test --test changelog` passes.
- [x] t5: Run the independent check of the finished work with `checker`. R: `checker`. Files: none. Verify: the report has no open high item.
- [x] t6: Run the acceptance pass: `spec-dna next accept-room-warning` prints the prompt. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t7: Run `spec-dna finish accept-room-warning --dry-run`, read the diff, then run `spec-dna finish accept-room-warning`. R: the main session. Files: none. Verify: the dry run passes.

## Risks

- The size of the skeleton in `--brief` must be the size that `accept` writes. The test compares the number of the warning with the record that `accept` writes, minus its proof entries.
- A warning on stderr can reach a script that reads stderr. The brief on stdout does not change.

## Proof

- `cargo test --test accept_room --test accept_large`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
- A random check against a build of 0.10.1: the stdout of `accept --brief` is the same bytes, and the warning agrees with the skeleton that `accept` writes.
- The synthetic tree of the report: a change with 166 code paths and a limit of 16,384 before and after.
