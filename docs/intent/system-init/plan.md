---
status: approved
---
# init, adopt and upgrade for the system model: plan

## Files

- `tests/system_init.rs` The tests of all rules, with a fake LikeC4 and one gated test with the real program (a new file).
- `tests/golden/system/model.c4` The golden source of the layout with one root folder and two candidates (a new file).
- `tests/golden/system/mcp.json` The golden `.mcp.json` that `init` creates (a new file).
- `tests/upgrade_0100.rs` The count of notes, with the new note.
- `tests/upgrade_config.rs` The count of notes, with the new note.
- `tests/adopt_cli.rs` The test of the usage text of `adopt`.
- `tests/cli.rs` The test of the usage text of `adopt`, if it reads it.
- `src/system_init.rs` The candidates, the source, the files, the prompt, `adopt --system` and the note of `upgrade` (a new file).
- `src/init.rs` The prompt, the answers keys, the table and the glob, and the files in the plan.
- `src/main.rs` The option `--system` of `adopt`, the module, and the usage text.
- `src/upgrade.rs` The note in the report.
- `.github/workflows/ci.yml` One job with the real LikeC4.
- `docs/init.md` The prompt, the candidates, the files and the answers keys.
- `docs/commands.md` The sections `init`, `adopt` and `upgrade`.
- `docs/types.md` One sentence on the document type `system` and the model.
- `docs/config.md` A note on the table `[system]`, if the text needs one.
- `CHANGELOG.md` The line of the change.
- `.claude/agents/ownership.md` The row of `src/system_init.rs`.

## Order

- [x] t1: Write the tests of the rules, and the golden files. Files: `tests/system_init.rs`, `tests/golden/system/model.c4`, `tests/golden/system/mcp.json`. Verify: `cargo test --test system_init` fails before t3.
- [x] t2: Update the tests that count notes and read the usage text. Files: `tests/upgrade_0100.rs`, `tests/upgrade_config.rs`, `tests/adopt_cli.rs`. Verify: `cargo test --test upgrade_config` fails before t5.
- [ ] t3: Write the candidates, the source, the files and the prompt. Files: `src/system_init.rs`. Verify: `cargo test --bin spec-dna system_init` passes.
- [ ] t4: Use them in `init`. Files: `src/init.rs`. Verify: the tests of rules 1 to 8 pass.
- [ ] t5: Add `adopt --system` and the note of `upgrade`. Files: `src/main.rs`, `src/upgrade.rs`. Verify: `cargo test --test system_init --test upgrade_config --test upgrade_0100` passes.
- [ ] t6: Add the job with the real LikeC4. Files: `.github/workflows/ci.yml`. Verify: the test with the real program passes on this machine.
- [ ] t7: Write the pages. Files: `docs/init.md`, `docs/commands.md`, `docs/types.md`. Verify: `cargo test --test reference --test docs_links` passes.
- [ ] t8: Write the line of the changelog and the row of the owner. Files: `CHANGELOG.md`, `.claude/agents/ownership.md`, `docs/config.md`. Verify: `cargo test --test changelog --test readme` passes.
- [ ] t9: Run the acceptance pass: `spec-dna next system-init` prints the prompt of `spec-dna accept system-init`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- A tree with no table `[system]` and no yes must give the same bytes as 0.11.0. A differential run over 36 trees checks `check --all`, `status`, `context`, `init --dry-run`, `upgrade` and `adopt --dry-run`.
- A source with a name that LikeC4 reserves fails `likec4 validate`. The test with the real program covers 3 layouts, with odd names.
- `init --reconfigure` and `adopt --system` change `spec-dna.toml` with other files, and SD503 reports it. Rule 8 gives a note.
- The size: the source of this change is about 500 lines. A feature that does not fit stops, and the order of cuts is the compose detection, the `.PHONY` edit, and the merge of `.mcp.json`.

## Proof

- `cargo test --test system_init` passes, with the fake LikeC4. With `SPEC_DNA_TEST_LIKEC4`, the layouts pass `likec4 validate`, `system build` and `check`.
- 36 trees with no table `[system]` give the same output with 0.11.0 and with this build for `check --all`, `status`, `context --query test`, `init --dry-run`, `upgrade` (less the new note) and `adopt --dry-run`.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and the tests `cli`, `reference`, `init_*`, `upgrade_*`, `adopt*`, `docs_links`, `changelog`, `readme`, `system_build`, `system_checks`, `system_context` and `evidence_scope` pass.
