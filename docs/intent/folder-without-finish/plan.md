---
status: approved
---
# SD915 reports a change folder that leaves the tree with an open task: plan

## Files

- `tests/lifecycle_finished.rs` The tests of rules 1 to 6 and 9. The guard test `an_open_task_with_an_edit_of_files_passes_as_in_0_8_0` becomes a test of SD915.
- `tests/finish.rs` The test of rule 4 at step 0 of `finish`.
- `tests/git_count.rs` A guard: `check` of a diff with no deleted folder starts the same git programs.
- `src/lifecycle.rs` The rule in `finish_incomplete`.
- `src/change.rs` The filter of open tasks takes the approved tasks.
- `src/diag.rs` The fix text of SD915.
- `src/finish.rs` Step 0 reads the approved plan of the lifecycle base.
- `src/main.rs` The approved plan of step 0, and SD915 with the configuration of the base.
- `docs/diagnostics.md` The SD915 part of "Checks of the change lifecycle", and its row.
- `docs/commands.md` Step 0 of `finish`.
- `docs/guides/change.md` The paragraph on a pull request of `finish` with no code.
- `docs/concepts.md` The limits of item 2 in "What the gate does not catch".
- `README.md` The row of `finish` in "Why a gate".
- `CHANGELOG.md` The line of the change.

## Order

The rules are the rules of [the spec](spec.md), and the rows are the rows of item 2 of the route table of [the design of 0.9.3](../../dev/0.9.3.md). `R:` names the responsible agent of each task. This change starts after the change `in-force-ended` merges. They share `README.md`, `docs/concepts.md`, `docs/diagnostics.md`, `src/diag.rs`, `tests/git_count.rs` and `CHANGELOG.md`: rebase on it first.

- [x] t1: Write a test for each route that the design closes, and commit the tests before the code: rows A, D, H, J and L of item 2, each in `lite` (a warning), `standard` and `strict` (an error), with `approval = "base"` and, for rows A and H, `approval = "branch"`. Change the guard test `an_open_task_with_an_edit_of_files_passes_as_in_0_8_0`: an open task with an edit of `Files` gives SD915. Add guards that pass before and after: rows C, I, O and P; row E for a `routine` change (SD915) and for a `higher-risk` change with no record (SD915 and SD927); and the result of a `finish` of 0.9.2 (rule 9). R: `test-engineer`. Files: `tests/lifecycle_finished.rs`. Verify: `cargo test --test lifecycle_finished` fails on each new case before t3.
- [x] t2: Write the test of rule 4 for `finish`: a branch that deletes an open task from the approved plan, then `finish --dry-run` stops at step 0. Add a case to `tests/git_count.rs`: `check` of a diff with no deleted folder starts the same git programs. R: `test-engineer`. Files: `tests/finish.rs`, `tests/git_count.rs`, `tests/lifecycle_base.rs`. Verify: `cargo test --test finish` fails on the new case before t4, and `cargo test --test git_count` passes.
- [x] t3: Write the rule in `finish_incomplete` and the shared filter (rules 1 to 6 and 8), and the fix text of SD915. R: `diagnostics-engineer`. Files: `src/lifecycle.rs`, `src/change.rs`, `src/diag.rs`. Verify: `cargo test --test lifecycle_finished --test git_count` passes.
- [x] t4: Give step 0 of `finish` the approved plan of its lifecycle base (rule 4). R: `hygiene-engineer`. Files: `src/finish.rs`, `src/git.rs`. Verify: `cargo test --test finish --test finish_sd913` passes.
- [x] t5: Write the rules in the reference pages and the guide. The guide no longer says that a `Files` edit alone lets a pull request of `finish` pass. R: `docs-editor`. Files: `docs/diagnostics.md`, `docs/commands.md`, `docs/guides/change.md`. Verify: `pre-commit run --all-files` and `cargo test --test docs_links` pass.
- [x] t6: Write the limits, the row and the line of the change. In `docs/concepts.md`, the item of the folder becomes the limits of item 2 of the design, with this sentence: "A deletion by hand that ticks each task, applies the delta and, where the change needs one, adds a valid acceptance record passes as a `finish`: `check` reads the effects of `finish`, and a tick is the word of the agent." In `README.md`, the row of `finish` becomes ``| run `finish` with open tasks, or delete the folder of the change by hand | `finish` stops; SD915 | `finish`: each one; SD915: `standard`, `strict`, a warning in `lite` |``, and the clause of the folder under the table goes. In `CHANGELOG.md`, write a short line. The release page takes the long upgrade note of SD915 from the design, section "Existing projects". Also the limit of `check --staged` that the acceptance of `in-force-ended` found. R: `docs-editor`; `architect` for the text of `README.md`; `diagnostics-engineer` for the line of `CHANGELOG.md`. Files: `docs/concepts.md`, `README.md`, `CHANGELOG.md`. Verify: `cargo test --test readme --test changelog` passes, and `README.md` has 129 lines.
- [x] t11: Write the artifact rule, the severity of 2 configurations and the limits of item 2 in the ADR amendment and in the design. R: `architect`. Files: `docs/adr/0001-information-model.md`, `docs/dev/0.9.3.md`. Verify: `pre-commit run --all-files` passes.
- [x] t7: Run the paired benchmark against v0.9.2. R: `test-engineer`. Files: none: the result goes into the text of the pull request. Verify: the median ratio of `check`, `status`, `next` and `finish --dry-run` is 1.10 or less.
- [x] t8: Run the independent check of the finished work with `checker`. It also looks for a route that the table does not have, and each route that it finds gets a test. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open high item.
- [ ] t9: Run the acceptance pass: `spec-dna next folder-without-finish` prints the prompt of `spec-dna accept folder-without-finish`. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t10: Run `spec-dna finish folder-without-finish --dry-run`, read the diff, then run `spec-dna finish folder-without-finish`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish folder-without-finish --dry-run` passes.

## Risks

- A pull request of `finish` now reads the newest plan of the branch. This costs time in `check` and `finish --dry-run`. t7 measures it.
- A merge queue that squashes makes one commit with the ticks and the deletion, and SD915 fails closed on it (row L of the design). The docs tell such a project to tick the tasks in an earlier pull request.
- With `approval = "base"`, a plan that a branch changes to fewer tasks needs a new approval in the base. Rule 4 reports each deleted task until then.
- The guard test `an_open_task_with_an_edit_of_files_passes_as_in_0_8_0` changes from a pass to a failure. A reviewer must read it as the intent of the change, not as a regression.

## Proof

- `cargo test --test lifecycle_finished --test finish --test finish_sd913 --test git_count`.
- The rows of item 2 that the design closes, run with the tree binary in each profile, give SD915 as the last column of the route table says.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
