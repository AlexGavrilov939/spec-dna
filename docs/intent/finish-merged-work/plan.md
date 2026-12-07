---
status: approved
---
# The finish of work that merged long ago: plan

## Files

- `src/git.rs` The anchor of rule 1, the walk of rule 2, and the hunks of rule 4.
- `src/acceptance.rs` Rules 3, 4, 6 and 8.
- `src/accept.rs` Rules 1 and 5.
- `src/stage.rs` Rules 2, 7, 8, 9, 10 and 11.
- `src/lifecycle.rs` The tip of the base (rule 8), the anchor for the archive reader, and the note of `check`.
- `src/finish.rs` The note of `finish`.
- `src/main.rs` The print of the notes.
- `tests/merged_work.rs` The tests of rules 1 to 8.
- `tests/accept_next.rs` The tests of rules 9 to 11.
- `docs/adr/0032-acceptance-in-one-pass.md` The amendment of 2026-12-08.
- `docs/diagnostics.md` SD929.
- `docs/commands.md` The sections `accept`, `next`, `finish` and `check`.

## Order

The rules are the rules of [the spec](spec.md). Each test fails on the base `739024b1`, unless it says "guard". The tests are committed first, in a commit of their own, and then the code. `R:` names the responsible agent of each task.

- [ ] t1: Write the fixture and the tests of rules 9, 10 and 11: a branch after the recipe of SD929 shows `finish`, the proof item is optional for merged work, and a deleted record is named as deleted. R: `test-engineer`. Files: `tests/accept_next.rs`. Verify: `cargo test --test accept_next` fails in the new tests only.
- [ ] t2: Write the tests of rules 1 to 8. A base edit outside the work lines leaves the record fresh after `finish` on a test merge, and the acknowledgement counts. A base edit of a work line, a revert of the work, a re-insert of deleted lines, a branch edit, open work, a rebase and a moved anchor give SD929. `next` names the base and its commits when an unrelated file is uncommitted. R: `diagnostics-engineer`. Files: `tests/merged_work.rs`. Verify: `cargo test --test merged_work` fails in the new tests, and its guards pass.
- [ ] t3: Add the anchor of rule 1, the walk of rule 2 and the hunks of rule 4, with unit tests of the header reader. R: `core-engineer`. Files: `src/git.rs`. Verify: `cargo test --bin spec-dna git::` passes.
- [ ] t4: Write the work lines and the check of rules 3, 4 and 6, with unit tests of the moved spans and of the conflicts. R: `diagnostics-engineer`. Files: `src/acceptance.rs`, `src/lifecycle.rs`. Verify: `cargo test --bin spec-dna acceptance::` passes.
- [ ] t5: Write rules 1 and 5 in `accept`. R: `core-engineer`. Files: `src/accept.rs`. Verify: `cargo test --test accept_cmd --test accept_followup --test accept_stop` passes.
- [ ] t6: Write rules 7, 9, 10 and 11 in `next`. R: `core-engineer`. Files: `src/stage.rs`. Verify: `cargo test --test accept_next --test merged_work` passes in these tests.
- [ ] t7: Write the notes of rule 8. R: `diagnostics-engineer`. Files: `src/finish.rs`, `src/main.rs`, `src/lifecycle.rs`. Verify: `cargo test --test merged_work --test acceptance_checks --test finish` passes.
- [ ] t8: Write SD929 and the 4 sections of the commands. R: `docs-editor`. Files: `docs/diagnostics.md`, `docs/commands.md`. Verify: `pre-commit run --all-files` passes.
- [ ] t9: Measure `check`, `status` and `next` against 0.9.0 on a repository with a stale record and one with fresh records. R: `test-engineer`. Files: none: the run edits no file. Verify: each ratio is at most 1.10 for fresh records.
- [ ] t10: Run the independent check of the finished work with `checker`, with the attacks of the design. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open blocker.
- [ ] t11: Run the acceptance pass: `spec-dna next finish-merged-work` prints the prompt of the agent `acceptor`. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t12: Run `spec-dna finish finish-merged-work --dry-run`, read the diff, then run `spec-dna finish finish-merged-work`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish finish-merged-work --dry-run` passes.

## Risks

- Rule 3 lets a record pass that 0.9.0 refused. The negative tests of t2 and the attacks of t10 are the guard.
- The walk of rule 2 needs one commit that holds both the work and the folder. A project that never ticks a task in the pull request of the code gets no relief and the behaviour of 0.9.0.
- Rule 1 changes the `paths` that a second `accept` computes on a record written after the recipe: it refuses, and the record is deleted and written again.

## Proof

- `cargo test --test merged_work --test accept_next --test acceptance_checks`.
- The benchmark of t9.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result `accepted`.
