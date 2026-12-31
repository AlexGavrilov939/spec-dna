---
status: approved
---
# The table system and the command system build: plan

## Files

- `src/system.rs` The build, the stamp, `read_stamp` and the hash of the sources (a new file).
- `src/config.rs` The table `[system]`.
- `src/main.rs` The command, its help text and its dispatch.
- `src/init.rs` `init --reconfigure` keeps the table `[system]`.
- `schema/spec-dna.schema.json` The table `[system]`.
- `docs/config.md` The table `[system]`.
- `docs/commands.md` The section of `system build`.
- `CHANGELOG.md` The line of the change.
- `.claude/agents/ownership.md` The row of `src/system.rs`.
- `tests/system_build.rs` The tests of the table and of the command (a new file).
- `docs/adr/0063-the-system-model-is-a-likec4-export.md` The decision, accepted before this change.

## Order

- [x] t1: Write the tests of the table and of the command, with a fake LikeC4. Files: `tests/system_build.rs`. Verify: `cargo test --test system_build` fails before t2.
- [x] t2: Add the table `[system]` to the configuration, the schema and the page. Files: `src/config.rs`, `schema/spec-dna.schema.json`, `docs/config.md`. Verify: `cargo test --test system_build` passes for the tests of the table.
- [x] t3: Add `src/system.rs` and the command. Files: `src/system.rs`, `src/main.rs`. Verify: `cargo test --test system_build` passes.
- [x] t4: Write the section of the command, the line of the changelog and the row of the owner. Files: `docs/commands.md`, `CHANGELOG.md`, `.claude/agents/ownership.md`. Verify: `cargo test --test reference` passes.
- [ ] t5: Run the acceptance pass: `spec-dna next system-build` prints the prompt of `spec-dna accept system-build`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- A change of `globs_value` can change a message of `[change]`.
- The real LikeC4 can change the output name or the exit codes in a later version.

## Proof

- `cargo test --test system_build` passes, with the fake LikeC4.
- One test with the real LikeC4 1.62.0 builds a model of 4 elements.
- 20 trees with no table `[system]` give the same output with 0.11.0 and with this build.
