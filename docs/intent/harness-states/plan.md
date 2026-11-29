---
status: approved
---
# The return states and the card of the subagent as keys of the harness: plan

## Files

- `src/harness.rs` The keys, their read and write, the rule of the agent files of a project, the commands of the hooks and the team page.
- `src/harness_text.rs` Step 3 of the skill `execute`, and the card.
- `src/hook.rs` The flags `--state`, `--agent` and `--blocked`.
- `src/init.rs` The keys of a new configuration.
- `src/upgrade.rs` The rule on the tree of `HEAD` and the 2 notes.
- `src/upgrade_config.rs` The lines `return-states = []` and `card-agents = ["spec-dna"]`.
- `src/config.rs` The keys, their values and SD503 (`pin_upgrade_only_change`).
- `schema/spec-dna.schema.json` The 2 keys.
- `tests/golden/harness/` The golden files of the generated text.
- `tests/init_profiles.rs` The tests of `init` and `upgrade` on the fixtures.
- `docs/config.md` The example of `[harness]` and the 2 rows.
- `docs/harness.md` The example, the table of keys, the hooks and "Return states".
- `docs/init.md` The harness of a project with agent files of its own.
- `docs/diagnostics.md` The text of SD503 on the edit of `upgrade`.
- `src/main.rs` The text of `skill show` for the return states, and the usage text of the hooks.
- `docs/commands.md` The flags of the hooks `subagent-card`, `return-state` and `fix-limit`.
- `docs/profiles.md` The rows `card-agents` and `return-states`.
- `tests/cli.rs` The version in the note on the hooks of `init`.
- `tests/harness.rs` The version in the note on the hooks of `init`.

## Order

The responsible agent of t1 is `test-engineer`, of t2 and t3 `init-engineer`, of t4 `core-engineer`, of t5 `diagnostics-engineer`, and of t6 `docs-editor`.

- [ ] t1: Write the tests of D105 that fail before the fix, with the guards. Files: `tests/init_profiles.rs`, `tests/golden/harness/`. Verify: `cargo test --test init_profiles` fails in the new tests and passes in the guards. Hours: 4.
- [ ] t2: Add the 2 keys with their values, the text of step 3 of `execute` and of the card for the lines and for `[]`, and the flags of the commands of the hooks. Files: `src/harness.rs`, `src/harness_text.rs`, `src/hook.rs`, `src/config.rs`, `schema/spec-dna.schema.json`. Verify: `cargo test hook` and `cargo test harness` pass. Hours: 8.
- [ ] t3: Add the rule of the agent files of a project, the keys that `init` writes, and the 2 notes of `upgrade`. Files: `src/harness.rs`, `src/init.rs`, `src/upgrade.rs`. Verify: the test of #153 passes. Hours: 5.
- [ ] t4: Write the lines of `upgrade` and extend the exception of SD503 to them. Files: `src/upgrade_config.rs`, `src/config.rs`. Verify: the test of SD503 passes. Hours: 3.
- [ ] t5: Make `check` of the harness expect the commands with the flags, and give no SD502 for a project with no key. Files: `src/harness.rs`. Verify: the guard of the bytes of 0.8.1 passes. Hours: 2.
- [ ] t6: Write the reference pages. The entry of the CHANGELOG is left to the release change. Files: `docs/config.md`, `docs/harness.md`, `docs/init.md`, `docs/diagnostics.md`. Verify: `pre-commit run --all-files`. Hours: 3.
- [ ] t7: Run the independent check and the acceptance pass, and finish the change. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish harness-states --dry-run`. Hours: 2.

## Risks

- `src/harness.rs` is large. The change adds code and does not move code.
- The hooks of a binary of 0.8.1 on `PATH` ignore the new flags, so they use the words of 0.8.1. The docs state this.
- `upgrade` turns the states off in each project with an agent file of its own, also when its team has no words of its own. The note says how to turn them on.

## Proof

Each test fails before the fix, unless it says "guard".

- A project with `.claude/agents/builder.md` (the front matter `name: builder`, no marker) and the skill `execute`: `upgrade` writes `return-states = []`, step 3 of `execute` holds no line `State:`, and the note names the agent files. Before: step 3 holds the 4 lines of spec-dna.
- With `subagent-card = true` and no `card-agents`, `upgrade` writes `card-agents = ["spec-dna"]` and prints the note.
- `return-states` with 4 other words: line 6 of the card and the command of `return-state` hold them, and a report that ends with the new first word gives no block.
- `card-agents = ["spec-dna"]`: `subagent-card` gives no output for the `agent_type` `builder` and gives the card for `general-purpose`.
- Guards: a project with no agent file of its own gets no new line; a project of 0.8.1 with no new key keeps the bytes and gets no SD502; a `README.md` with no front matter and an edited generated file are no agent files of the project; a quote, 3 lines or 81 bytes give exit code 3; the edit of `upgrade` with the pin and the 2 lines gives no SD503; the card of `acceptor` with the longest lines has 800 bytes or fewer.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result accepted.
