---
status: approved
---
# The checks SD651 to SD655 of the system model: plan

## Files

- `src/system_check.rs` The checks SD651 to SD655 (a new file).
- `src/system.rs` The loader of the export, the model, `read_model` and `Model::owner`.
- `src/diag.rs` The 5 codes and their fixes.
- `src/config.rs` The profile rows, the rule group `system`, and the use of `[system] ignore`.
- `src/main.rs` The call of the checks in `check`.
- `schema/spec-dna.schema.json` The group `system` in the pattern of `rules`.
- `docs/diagnostics.md` The rows and the section of the 5 codes.
- `docs/profiles.md` The rows of the group `system`.
- `docs/config.md` The group `system`, and the key `system.ignore`.
- `docs/commands.md` The sentence of `system build` about `check`.
- `CHANGELOG.md` The line of the change.
- `.claude/agents/ownership.md` The row of `src/system_check.rs`.
- `tests/system_checks.rs` The tests of the codes, with a fake LikeC4 (a new file).
- `tests/system_build.rs` The helpers of the fake LikeC4, if the new tests share them.
- `tests/common/mod.rs` A shared helper of the tests, if one is needed.
- `tests/cli.rs` A test of the output of `check`, if a list of the codes or of the groups changes there.

## Order

- [x] t1: Write the tests of the 5 codes and of the group, with a fake LikeC4. Files: `tests/system_checks.rs`. Verify: `cargo test --test system_checks` fails before t3.
- [x] t2: Add the 5 codes, the profile rows and the group `system`. Files: `src/diag.rs`, `src/config.rs`, `schema/spec-dna.schema.json`. Verify: `cargo test --lib config` and `cargo test --test reference` pass for the rows of the codes.
- [x] t3: Add the loader, the model, the checks and the call in `check`. Files: `src/system.rs`, `src/system_check.rs`, `src/main.rs`. Verify: `cargo test --test system_checks` passes.
- [x] t4: Write the pages, the line of the changelog and the row of the owner. Files: `docs/diagnostics.md`, `docs/profiles.md`, `docs/config.md`, `docs/commands.md`, `CHANGELOG.md`, `.claude/agents/ownership.md`. Verify: `cargo test --test reference --test docs_links --test changelog --test readme` passes.
- [ ] t5: Run the acceptance pass: `spec-dna next system-checks` prints the prompt of `spec-dna accept system-checks`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- The check reads the index and the sources on each run. With 20,000 files and 200 elements it must stay below 2 times the time of a tree with no table.
- A new group name changes the message of a bad rule key in `[rules]`.

## Proof

- `cargo test --test system_checks` passes, with the fake LikeC4.
- 36 trees with no table `[system]` give the same output with 0.11.0 and with this build.
- A tree of 20,000 files and 200 elements: the time of `check` with the table is less than 2 times the time without it.
