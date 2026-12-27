---
status: approved
---
# An approved artifact does not change in silence: plan

## Files

- `tests/approved_edit.rs` The cases of rules 1 to 9.
- `tests/git_count.rs` The number of git programs of 2 cases that now read the approved text of an artifact that the diff changes (rule 2).
- `src/approved.rs` The form of a body and the first difference (rules 3 and 4), and the text of the approval in the history (rule 8).
- `src/change.rs` The cut of the labels `Skip:` and `Actual:` of a task (rule 4).
- `src/approval.rs` The place of the approved text of an artifact (rule 2).
- `src/lifecycle.rs` The check SD943 (rules 1, 2 and 7).
- `src/diag.rs` The code SD943.
- `src/config.rs` The severity of SD943 (rule 6).
- `src/finish.rs` The stop of `finish` (rule 8).
- `src/main.rs` The text of the approval for `finish`, and the module.
- `docs/adr/0057-an-approved-artifact-does-not-change-in-silence.md` The new ADR: the way taken and why.
- `docs/adr/0003-distribution.md` The amendment: a minor release before 1.0 may make a rule an error.
- `docs/diagnostics.md` The entry of SD943.
- `docs/profiles.md` SD943 in the table of the profiles.
- `docs/commands.md` The stop of `finish`.
- `docs/guides/change.md` The way out of SD943 in the guide of a change.
- `CHANGELOG.md` The line of the change.

## Order

The rules are the rules of [the spec](spec.md). `R:` names the responsible agent of each task.

- [x] t1: Write the cases first, and commit them before the code: each edit of the body of an intent, a spec and a plan, each free edit, the re-approval, the base tree as the approved text, `[rules]` as an error, and the stop of `finish`. R: `test-engineer`. Files: `tests/approved_edit.rs`. Verify: `cargo test --test approved_edit` fails on each new case before t2.
- [x] t2: Write the form of a body, the first difference and the text of the approval in the history. R: `core-engineer`. Files: `src/approved.rs`, `src/change.rs`, `src/main.rs`. Verify: the unit tests of `approved` pass.
- [x] t3: Write the code SD943 and its severity. R: `diagnostics-engineer`. Files: `src/diag.rs`, `src/config.rs`. Verify: `cargo test --lib config` passes.
- [x] t4: Write the place of the approved text and the check SD943. R: `diagnostics-engineer`. Files: `src/approval.rs`, `src/lifecycle.rs`. Verify: `cargo test --test approved_edit` passes.
- [x] t5: Write the stop of `finish`. R: `diagnostics-engineer`. Files: `src/finish.rs`, `src/main.rs`. Verify: `cargo test --test approved_edit` and `cargo test --test finish` pass.
- [x] t6: Write the reference pages. R: `docs-editor`. Files: `docs/diagnostics.md`, `docs/profiles.md`, `docs/commands.md`. Verify: `pre-commit run --all-files` and `cargo test --test docs_links` pass.
- [x] t7: Write the guide and the line of the change. R: `docs-editor`. Files: `docs/guides/change.md`, `CHANGELOG.md`. Verify: `cargo test --test changelog` passes.
- [x] t8: Run the independent check of the finished work with `checker`. R: `checker`. Files: none. Verify: the report has no open high item.
- [ ] t9: Run the acceptance pass: `spec-dna next approved-edit` prints the prompt. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t10: Run `spec-dna finish approved-edit --dry-run`, read the diff, then run `spec-dna finish approved-edit`. R: the main session. Files: none. Verify: the dry run passes.

## Risks

- A free edit that the form does not cut gives a false SD943 in a normal flow. The cases of t1 hold each free edit, and a random check compares 0.10.2 with the new build on many trees.
- The label cut must use the reader of `parse_task`. A second reader would disagree on a label inside a code span.
- The read of the history by `finish` costs 1 `git log` for one path. A repository with a long history of `spec.md` is not a case: the file is one per change.

## Proof

- `cargo test --test approved_edit`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
- The synthetic tree of issue 305: the 3 edits pass in 0.10.2 and give SD943 in the new build. Each free edit gives none, and a new approval clears it.
- A random check against a build of 0.10.2: the diagnostics of a tree with no edit after the approval are the same.
