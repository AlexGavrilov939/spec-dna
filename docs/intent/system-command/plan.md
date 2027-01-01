---
status: approved
---
# The runner of LikeC4: the key command: plan

## Files

- `src/system.rs` The choice of the program and the message of a failed `npx`.
- `src/config.rs` The key `command`.
- `src/main.rs` The help text of `system build`.
- `schema/spec-dna.schema.json` The key `command`.
- `docs/config.md` The key `command`.
- `docs/commands.md` The runner in the section of `system build`.
- `docs/guides/system-model.md` The section "LikeC4 in a container".
- `CHANGELOG.md` The lines of the change.
- `tests/system_command.rs` The tests of the key, of the order and of the message (a new file).

## Order

- [x] t1: Write the tests of the key, of the order of the runners and of the message, with a fake program and a fake `npx`. Add 1 test with the real `npx` and a `devEngines` that the Node version of the machine fails. Files: `tests/system_command.rs`. Verify: `cargo test --test system_command` fails before t3.
- [x] t2: Add the key `command` to the configuration, the schema and the page. Files: `src/config.rs`, `schema/spec-dna.schema.json`, `docs/config.md`. Verify: `cargo test --test system_command` passes for the tests of the key.
- [ ] t3: Choose the program by rule 2 of the spec and add the message of rule 4. Files: `src/system.rs`, `src/main.rs`. Verify: `cargo test --test system_command` and `cargo test --test system_build` pass.
- [ ] t4: Write the runner in the section of the command, the section "LikeC4 in a container" (run its script with Docker) and the lines of the changelog. Files: `docs/commands.md`, `docs/guides/system-model.md`, `CHANGELOG.md`. Verify: `cargo test --test reference` passes, and the script of the page builds the model of this repository in a container.
- [ ] t5: Run the acceptance pass: `spec-dna next system-command` prints the prompt of `spec-dna accept system-command`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- The message of `npm` can change in a later version of `npm`. The test with the real `npx` names the text `EBADDEVENGINES` only.
- A container runtime is not on each machine, so the test of the script is a step of the builder and not a test of the suite.

## Proof

- `cargo test --test system_command` passes.
- The script of the page builds a model in a real container, and the result is equal to the result of the same model with the LikeC4 of the machine in the elements and the relations.
- 20 trees with no key `command` give the same output with 0.12.0 and with this build.
