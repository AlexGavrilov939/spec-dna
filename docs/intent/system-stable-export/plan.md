---
status: approved
---
# A stable export of the system model: plan

## Files

- `src/system.rs` The rewrite of the ids in `build`.
- `src/upgrade.rs` The line of `upgrade`, on the standard error.
- `docs/commands.md` The text of `system build`.
- `docs/guides/system-model.md` The section of a tracked export: the ids are stable.
- `docs/guides/upgrade.md` The line of `upgrade`.
- `CHANGELOG.md` The lines of the change.
- `tests/system_stable_export.rs` The tests of the rules (a new file).
- `tests/system_tracked.rs` The test of rule 8 of the change `system-tracked`: the 2 exports are now equal.
- `tests/system_checks.rs` The test of rule 4 of SD651: it links to a copy of the written export.
- `docs/adr/0065-a-stable-export-and-a-cheap-check.md` The decision, accepted before this change.

## Order

- [x] t1: Write the tests of rules 1 to 7, with a fake LikeC4 that writes folder-dependent ids, and one test with the real LikeC4 1.62.0 in 5 folders. Files: `tests/system_stable_export.rs`. Verify: `cargo test --test system_stable_export` fails before t2.
- [x] t2: Add the rewrite of the ids to `system build`. Files: `src/system.rs`. Verify: `cargo test --test system_stable_export` passes for rules 1 to 5 and 7.
- [x] t3: Add the line of `upgrade`. Files: `src/upgrade.rs`, `src/system.rs`. Verify: `cargo test --test system_stable_export` passes for rule 6.
- [x] t4: Write the text of the pages, the lines of the changelog and the row of the owner. Files: `docs/commands.md`, `docs/guides/system-model.md`, `docs/guides/upgrade.md`, `CHANGELOG.md`. Verify: `cargo test --test reference` passes.
- [ ] t5: Run the acceptance pass: `spec-dna next system-stable-export` prints the prompt of `spec-dna accept system-stable-export`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- A future LikeC4 can put a relation id in another place. Rule 4 makes the build keep the export of LikeC4 and warn.
- A rewrite that is not byte-exact changes an export that was fine. The rewrite replaces only the quoted ids, so all other bytes stay.

## Proof

- `cargo test --test system_stable_export` passes, with the fake LikeC4.
- One test with the real LikeC4 1.62.0 builds the same model in 5 folders and compares the export and the stamp byte by byte.
- 20 trees give the same output of `check`, `status` and `context` with 0.12.1 and with this build. 10 of them have no table `[system]`. The other 10 have the table and an export of 0.12.1.
