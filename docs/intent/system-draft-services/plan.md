---
status: approved
---
# A better draft of the system model: plan

## Files

- `src/system_draft.rs` The merge key, the root service and the name of the system.
- `src/git.rs` The URL of a remote and the common git folder.
- `src/system_check.rs` SD653 and the runner script.
- `src/diag.rs` The text of SD653.
- `docs/commands.md` The text of `adopt --system`.
- `docs/guides/system-model.md` The draft and the runner script.
- `docs/diagnostics.md` The text of SD653, if the reference tests need it.
- `CHANGELOG.md` The lines of the change.
- `tests/system_draft.rs` The tests of rules 1 to 3 and 5.
- `tests/system_checks.rs` The test of rule 4.
- `docs/adr/0065-a-stable-export-and-a-cheap-check.md` The decision, accepted before this change.

## Order

- [x] t1: Write the tests of rules 1 to 5, with compose files that use anchors, a root service, a remote, a worktree and a runner script. Files: `tests/system_draft.rs`, `tests/system_checks.rs`. Verify: `cargo test --test system_draft --test system_checks` fails before t2.
- [x] t2: Add the reader of the merge key and the root service. Files: `src/system_draft.rs`. Verify: `cargo test --test system_draft` passes for rules 1, 2 and 5.
- [x] t3: Add the name of the repository. Files: `src/git.rs`, `src/system_draft.rs`. Verify: `cargo test --test system_draft` passes for rule 3.
- [x] t4: Skip the runner script in SD653. Files: `src/system_check.rs`, `src/diag.rs`. Verify: `cargo test --test system_checks` passes for rule 4.
- [x] t5: Write the pages, the lines of the changelog and the row of the owner. Files: `docs/commands.md`, `docs/guides/system-model.md`, `docs/diagnostics.md`, `CHANGELOG.md`. Verify: `cargo test --test reference` passes.
- [ ] t6: Run the acceptance pass: `spec-dna next system-draft-services` prints the prompt of `spec-dna accept system-draft-services`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- A remote URL can hold a user name or a token. The name is the last segment only.
- The reader of the compose file is a line reader, not a YAML parser. An anchor form that it does not know gives nothing, as in 0.12.1.

## Proof

- `cargo test --test system_draft --test system_checks` passes.
- The draft of a fixture with anchors, a merge key and a root service is valid for the real LikeC4 1.62.0 (`likec4 validate`).
- 20 trees give the same output of `check`, `status` and `context` with 0.12.1 and with this build.
