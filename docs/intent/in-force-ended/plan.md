---
status: approved
---
# SD205 reports a document in force that ends with no way of its type: plan

## Files

- `tests/in_force.rs` The tests of each route of item 1 and of each way (a new file).
- `tests/sd202.rs` The test of `was-type` on a document that is not `research`.
- `tests/git_count.rs` A guard: a diff with no trigger starts the same git programs.
- `tests/upgrade_cli.rs` The guards of `upgrade`, and the test of its note.
- `tests/import_cli.rs` A guard: `import` gives no new error.
- `tests/layer_cmd.rs` The guard of `layer add`.
- `tests/init_graph.rs` The guard of `init --reconfigure`.
- `src/diag.rs` The code SD205, its name and fix text, and the text of SD202.
- `src/config.rs` The profile row and the group `ids`.
- `src/check.rs` SD205 and the rule of `was-type` in `transitions`.
- `src/lifecycle.rs` The read of the approval commits that give the way of a requirement.
- `src/approval.rs` The readers of the commits that touch an ended document.
- `docs/guides/existing-repo.md` The way to pass the SD205 of `import`.
- `docs/guides/upgrade-0.5.md` The range of the proof of `upgrade`.
- `src/main.rs` The base of rule 8 goes to SD205.
- `src/git.rs` The paths that the index has as symbolic links.
- `src/repo.rs` The load of a symbolic link: it is not cached.
- `src/index.rs` The format of the cache.
- `src/upgrade_proof.rs` The proof counts SD205.
- `src/upgrade.rs` The note of `upgrade`.
- `docs/diagnostics.md` The section "Ids and keys": the rows of SD202 and SD205.
- `docs/profiles.md` The row of the group `ids`, and a paragraph on SD205, as for SD624.
- `docs/types.md` The section "Statuses" names the way of each type.
- `docs/config.md` The text of `keep = "forever"`.
- `docs/commands.md` The note of `upgrade`, and the note of `import`.
- `src/import.rs` The note of `import` for a document that becomes a change (rule 14).
- `tests/import_init.rs` The case of `import` after `init`, and the way to pass.
- `docs/dev/0.9.3.md` The design, as the spec revises it.
- `docs/adr/0001-information-model.md` The amendment of 2026-12-11, as the spec revises it.
- `docs/concepts.md` The limits of item 1 in "What the gate does not catch".
- `README.md` The row of SD205 in "Why a gate".
- `CHANGELOG.md` The line of the change.

## Order

The rules are the rules of [the spec](spec.md), and the rows are the rows of item 1 of [the design of 0.9.3](../../dev/0.9.3.md). `R:` names the responsible agent of each task. The change `folder-without-finish` starts after this change merges. They share `README.md`, `docs/concepts.md`, `docs/diagnostics.md`, `src/diag.rs`, `tests/git_count.rs` and `CHANGELOG.md`.

- [x] t1: Write a test for each route that the design closes, and commit the tests before the code. The routes are rows 4 to 13 and 16 to 20, for each type that the row names (decision, `requirements`, `rule`, `interface`, `procedure`). Row 17 has a `draft` intent of the class `routine` and one of the class `higher-risk`, in `strict` too. Add a change of `roots`, of `status-map` and of the `status` of a root that takes a document out of force, and, with `policy = "none"`, a type change (SD205). Each test checks `lite` (a warning), `standard` and `strict` (an error). A test of `tests/sd202.rs` deletes a decision with `was-type: note`, and its module text states rule 7. R: `test-engineer`. Files: `tests/in_force.rs`, `tests/sd202.rs`. Verify: `cargo test --test in_force --test sd202` fails on each new case before t5.
- [x] t2: Write the guard tests of the ways. They pass before and after the code: rows 2, 23 and 24, a procedure that gets `retired`, `spec-dna mv <id>#<key>` to a document in force, and, with `policy = "none"`, a `requirements` document that gets `retired` and a requirement that leaves. Add a case to `tests/git_count.rs`: `check` of a diff with no deleted, moved or retyped document starts the same git programs. R: `test-engineer`. Files: `tests/in_force.rs`, `tests/git_count.rs`. Verify: `cargo test --test in_force --test git_count` passes the guard cases.
- [x] t3: Write the guards of `upgrade` and `import`: `upgrade` of a project of 0.5 with a `note`, a `done` change and a `spec`, then `check`, gives no SD202 and no SD205. The same for `import speckit` and `import openspec`. Write the test of rule 12: `upgrade` of a project of 0.9.2 with a decision that has `was-type: note` prints the note, and a project with no such document gets none. R: `test-engineer`. Files: `tests/upgrade_cli.rs`, `tests/import_cli.rs`. Verify: `cargo test --test upgrade_cli --test import_cli` passes the guards and fails on the note before t9.
- [x] t4: Write the guards of `layer add summaries` and `init --reconfigure`: in a project with no document in force in the new place, each gives no SD205. R: `test-engineer`. Files: `tests/layer_cmd.rs`, `tests/init_graph.rs`. Verify: `cargo test --test layer_cmd --test init_graph` passes.
- [x] t5: Add the code SD205 and its row (rule 1), and the text of SD202 (rule 7). R: `diagnostics-engineer`; `core-engineer` for `src/config.rs`. Files: `src/diag.rs`, `src/config.rs`. Verify: `cargo test --lib` passes, and `cargo test --test in_force` names SD205 in its failures.
- [x] t6: Report SD205 in `transitions` (rules 2 to 7, 9 and 10). R: `diagnostics-engineer`. Files: `src/check.rs`. Verify: `cargo test --test in_force --test sd202` passes, except row 19 and the rows of `roots`, `status-map` and the `status` of a root.
- [x] t7: Give SD205 the base that the configuration of the base reads (rule 8). Add a function beside `transitions`, so that the call in `src/upgrade_proof.rs` does not change. R: `diagnostics-engineer`; `core-engineer` for `src/main.rs`. Files: `src/main.rs`, `src/check.rs`. Verify: `cargo test --test in_force --test git_count` passes.
- [x] t8: Count SD205 in the proof of `upgrade` (rule 11). R: `hygiene-engineer`. Files: `src/upgrade_proof.rs`. Verify: `cargo test --test upgrade_cli` passes the guards.
- [x] t9: Print the note of `upgrade` (rule 12), in the form of the note of SD624. R: `init-engineer`. Files: `src/upgrade.rs`. Verify: `cargo test --test upgrade_cli` passes.
- [x] t10: Write the rules in the reference pages. `docs/profiles.md` gets a paragraph on SD205, as for SD624: the group, the severities, the exception to ADR 0003 and the rule that sets it down. Keep the anchor of the section "Ids and keys", or change each link to it. R: `docs-editor`. Files: `docs/diagnostics.md`, `docs/profiles.md`, `docs/types.md`. Verify: `pre-commit run --all-files` and `cargo test --test docs_links` pass.
- [x] t11: Write the note of rule 12 in the page of the commands. R: `docs-editor`. Files: `docs/commands.md`. Verify: `pre-commit run --all-files` passes.
- [x] t12: Write the limits and the row. In `docs/config.md`, the text of `keep = "forever"` names the way of each type. In `docs/concepts.md`, the item of issue 257 becomes the limits of item 1 of the design. In `README.md`, add the row ``| remove or retype an accepted decision, a requirement or a rule, or retire a requirement or a rule | SD202, SD205 | `standard`, `strict`; a warning in `lite` |`` after the row of SD405, join the 2 paragraphs under the table into one, and remove the clause of issue 257. R: `docs-editor`; `architect` for the text of `README.md`. Files: `docs/config.md`, `docs/concepts.md`, `README.md`. Verify: `cargo test --test readme` passes, and `README.md` has 129 lines.
- [x] t13: Write the short line of the change under `## [Unreleased]`: the new code SD205 and the narrower exemption of SD202. The release page takes the long upgrade notes from the design. R: `diagnostics-engineer`. Files: `CHANGELOG.md`. Verify: `cargo test --test changelog` passes.
- [x] t14: Run the paired benchmark against v0.9.2. R: `test-engineer`. Files: none: the result goes into the text of the pull request. Verify: the median ratio of `check`, `status`, `next` and `finish --dry-run` is 1.10 or less.
- [x] t15: Run the independent check of the finished work with `checker`. It also looks for a route that the table does not have, and each route that it finds gets a test. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open high item.
- [ ] t16: Run the acceptance pass: `spec-dna next in-force-ended` prints the prompt of `spec-dna accept in-force-ended`. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t17: Run `spec-dna finish in-force-ended --dry-run`, read the diff, then run `spec-dna finish in-force-ended`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish in-force-ended --dry-run` passes.

## Risks

- A current project gets a new error in `standard` and `strict` for a type change, a retirement or a removed requirement with no way. The upgrade notes give the clear under each policy.
- Rule 8 reads the base with its own configuration in one more place. A defect there gives a false SD205 in each pull request that changes `spec-dna.toml`. Row 19, the rows of `roots` and `status-map`, and the guards of t4 cover it.
- The message of SD205 prints a hash of the base. A wrong hash makes SD914 fail on the line that an agent copies. A test compares it with `spec-dna show`.

## Proof

- `cargo test --test in_force --test sd202 --test git_count --test upgrade_cli --test import_cli --test layer_cmd --test init_graph`.
- The rows of item 1 that the design closes, run with the tree binary in each profile, give SD202 or SD205 as the last column says.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
