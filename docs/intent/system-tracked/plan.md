---
status: approved
---
# A tracked export and system build --check: plan

## Files

- `src/system.rs` The comparison, the run into a temporary file and the rules of the tracked build.
- `src/config.rs` The key `tracked`.
- `src/diag.rs` The fix text of SD651.
- `src/main.rs` The option `--check` of `system build`, its help text and its output.
- `schema/spec-dna.schema.json` The key `tracked`.
- `docs/config.md` The key `tracked`.
- `docs/commands.md` The option `--check`.
- `docs/guides/system-model.md` The section of CI with a tracked export.
- `CHANGELOG.md` The lines of the change.
- `tests/system_tracked.rs` The tests of the key and of the option (a new file).
- `docs/adr/0064-the-system-model-in-a-real-project.md` The decision, accepted before this change.

## Order

- [x] t1: Write the tests of the key and of the option, with a fake LikeC4, and one test with the real LikeC4 1.62.0 in 2 folders. Files: `tests/system_tracked.rs`. Verify: `cargo test --test system_tracked` fails before t2.
- [x] t2: Add the key `tracked` to the configuration, the schema and the page. Files: `src/config.rs`, `schema/spec-dna.schema.json`, `docs/config.md`. Verify: `cargo test --test system_tracked` passes for the tests of the key.
- [x] t3: Add the tracked build and the option `--check`. Files: `src/system.rs`, `src/main.rs`. Verify: `cargo test --test system_tracked` passes.
- [x] t4: Write the section of the option, the section of CI, and the lines of the changelog. Files: `docs/commands.md`, `docs/guides/system-model.md`, `CHANGELOG.md`. Verify: `cargo test --test reference` passes.
- [x] t5: Correct the fix text of SD651 and the row `system.export` of the table: a tracked export is allowed. Files: `src/diag.rs`, `docs/config.md`. Verify: `cargo test --test system_tracked` and `cargo test --test reference` pass.
- [ ] t6: Run the acceptance pass: `spec-dna next system-tracked` prints the prompt of `spec-dna accept system-tracked`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- A change of the run of LikeC4 can change the output of `system build`.
- LikeC4 can give other ids of relations or another order of elements in a later version. The comparison of rule 6 does not depend on the order of the object.

## Proof

- `cargo test --test system_tracked` passes, with the fake LikeC4.
- One test with the real LikeC4 1.62.0 builds the same model in 2 folders, and `--check` gives exit code 0 in both.
- 20 trees with no key `tracked` give the same output with 0.12.0 and with this build.
