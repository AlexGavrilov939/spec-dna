---
status: approved
---
# The skill `verify` asks only for the proof that `next` asks for: plan

## Files

- `src/harness_text.rs` Step 1 of `VERIFY_PARTS` for `standard` and `strict`, and its unit test.
- `tests/golden/harness/skills/spec-dna-verify.md` The golden file of the skill for `standard` and `strict`.
- `docs/harness.md` The description of the skill `verify`.
- `docs/evals.md` The sentence that the verdict of `verify` is of the text of 0.9.1.

## Order

The rules are the rules of [the spec](spec.md). `R:` names the responsible agent of each task.

- [x] t1: Write the unit test of rule 1 and rule 2, and commit it before the code. R: `init-engineer`. Files: `src/harness_text.rs`. Verify: `cargo test harness_text` fails on the new test before t2.
- [x] t2: Change step 1 of `verify` and update the golden files. R: `init-engineer`. Files: `src/harness_text.rs`, `tests/golden/harness/skills/spec-dna-verify.md`. Verify: `cargo test` passes, and the golden files of `lite` do not change.
- [x] t3: Write the rules in the reference pages. R: `docs-editor`. Files: `docs/harness.md`, `docs/evals.md`. Verify: `pre-commit run --all-files` passes.
- [x] t4: Run the independent check of the finished work with `checker`. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open high item.
- [x] t5: Run the acceptance pass: `spec-dna next verify-text` prints the prompt of `spec-dna accept verify-text`. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [x] t6: Run `spec-dna finish verify-text --dry-run`, read the diff, then run `spec-dna finish verify-text`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish verify-text --dry-run` passes.

## Risks

- Each project with the skill gets SD502 until `upgrade` writes the file. The notes of the release name it.
- An agent that read the old step 1 runs the whole proof. The new text names the commands that `next` asks for.

## Proof

- `cargo test`.
- `pre-commit run --all-files`, `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass.
