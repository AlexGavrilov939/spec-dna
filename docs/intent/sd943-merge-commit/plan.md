---
status: draft
---
# SD943 stays on when a merge commit stops SD910: plan

## Files

- `tests/approved_edit.rs` The cases of the rules 1 to 7.
- `src/approval.rs` The first-parent line and the place of the approved text on it (rules 2 and 3).
- `src/lifecycle.rs` The check SD943 reads the line when reason 6 stops the walk (rule 1).
- `docs/diagnostics.md` The entry of SD943: the merge commit.
- `docs/guides/approve.md` The sentence of the merge commit that stops the rule.
- `docs/adr/0057-an-approved-artifact-does-not-change-in-silence.md` The amendment of the way that SD943 picks the approved text.
- `CHANGELOG.md` The line of the change.

## Order

The rules are the rules of [the spec](spec.md). `R:` names the responsible agent of each task.

- [ ] t1: Write the cases first, and commit them before the code: reason 6 with an edit after a merge commit, an edit before the merge, a new approval after the merge, an approval that only the merged branch brings, an edit that the merged branch brings, a merge of the base only, `approval = "base"`, and the lines of SD910 as in 0.10.3. R: `test-engineer`. Files: `tests/approved_edit.rs`. Verify: `cargo test --test approved_edit` fails on the cases of reason 6 before t2.
- [ ] t2: Write the first-parent line and make SD943 read it when reason 6 stops the walk. R: `diagnostics-engineer`. Files: `src/approval.rs`, `src/lifecycle.rs`. Verify: `cargo test --test approved_edit` and `cargo test --test branch_approval` pass.
- [ ] t3: Write the reference text, the amendment of the ADR and the line of the change. R: `docs-editor`. Files: `docs/diagnostics.md`, `docs/guides/approve.md`, `docs/adr/0057-an-approved-artifact-does-not-change-in-silence.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files` and `cargo test --test docs_links` pass.
- [ ] t4: Compare 0.10.3 with the new build on random trees with merge commits. R: `diagnostics-engineer`. Files: none. Verify: the lines of SD910 and each other line are the same, and SD943 differs only where rule 7 allows.
- [ ] t5: Run the independent check of the finished work with `checker`. R: `checker`. Files: none. Verify: the report has no open high item.
- [ ] t6: Run the acceptance pass: `spec-dna next sd943-merge-commit` prints the prompt. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t7: Run `spec-dna finish sd943-merge-commit --dry-run`, read the diff, then run `spec-dna finish sd943-merge-commit`. R: the main session. Files: none. Verify: the dry run passes.

## Risks

- The line misses an approval commit that only a merged branch brings. Then a spec that only the merged branch approved gets no SD943. The spec names this as rule 3, and SD910 reports reason 6.
- A merge commit that is the tip of the walk and whose first parent is not in the list (the test merge of a code host) must not give an empty line. The case of the code host is neutral and never reaches the line.
- The second read of the texts costs one more batch of `git`, only on a branch with a merge commit of another branch.

## Proof

- `cargo test --test approved_edit` and `cargo test --test branch_approval`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
- The synthetic tree: an approved spec, a merge of another branch, an edit of the spec. 0.10.3 gives 2 errors of SD910 and no SD943. The new build gives the same 2 errors and one SD943.
- A random check against 0.10.3 on trees with merge commits.
