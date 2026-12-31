---
status: approved
---
# The gate, the context and the agent text of the system model: plan

## Files

- `tests/system_context.rs` The tests of all rules, with a fake LikeC4 (a new file).
- `tests/golden/harness/skill-system.md` The golden file of the adapter skill with the table (a new file).
- `src/system_context.rs` The owner, the neighbours, the line and the JSON of `context` (a new file).
- `src/system.rs` The `dead_code` marks of change 2, and `watch_with_model`.
- `src/context.rs` The field `system` of `Assembly` and its output.
- `src/main.rs` The call in `context`, and the model folder in each call of the adapter check.
- `src/adapters.rs` The paragraph in the skill body, and the parameter `system` of the skill and of the check.
- `src/upgrade.rs` The model folder in each call of the adapter check.
- `src/init.rs` The model folder in `adapter_changes`, and the glob in `--reconfigure`.
- `src/harness.rs` The tests that call the adapter check.
- `docs/commands.md` The sections `context`, `init` and `upgrade`.
- `docs/config.md` The note of `watch-paths`.
- `docs/init.md` The files that `init` writes, and the glob.
- `docs/agents.md` The paragraph of the adapter skill.
- `CHANGELOG.md` The line of the change.
- `.claude/agents/ownership.md` The row of `src/system_context.rs`.

## Order

- [x] t1: Write the tests of the rules, and the golden file. Files: `tests/system_context.rs`, `tests/golden/harness/skill-system.md`. Verify: `cargo test --test system_context` fails before t2.
- [x] t2: Add the line and the field of `context`. Files: `src/system_context.rs`, `src/system.rs`, `src/context.rs`. Verify: `cargo build` passes.
- [x] t3: Call it in `context`. Files: `src/main.rs`. Verify: the tests of rules 1 to 4 pass.
- [x] t4: Add the paragraph and the parameter `system` of the skill and of the check. Files: `src/adapters.rs`, `src/upgrade.rs`, `src/harness.rs`. Verify: `cargo test --lib adapters` passes.
- [x] t5: Use the parameter in `init`, `check` and `skill write`, and add the glob. Files: `src/init.rs`, `src/main.rs`, `src/system.rs`. Verify: `cargo test --test system_context` passes.
- [x] t6: Write the pages. Files: `docs/commands.md`, `docs/config.md`, `docs/init.md`. Verify: `cargo test --test reference --test docs_links` passes.
- [x] t7: Write the page of the agents, the line of the changelog and the row of the owner. Files: `docs/agents.md`, `CHANGELOG.md`, `.claude/agents/ownership.md`. Verify: `cargo test --test changelog --test readme` passes.
- [x] t8: Run the acceptance pass: `spec-dna next system-context` prints the prompt of `spec-dna accept system-context`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- A call of the adapter check that has no model folder gives SD502 for each project with the table. The compiler finds each call, because the parameter has no default.
- A tree with no table must give the same bytes as 0.11.0. A differential run over 36 trees checks it.
- The line of `context` reads the export on each run. It reads it only with the table and a code path.

## Proof

- `cargo test --test system_context` passes, with the fake LikeC4.
- 36 trees with no table `[system]` give the same output with 0.11.0 and with this build for `check --all`, `status`, `context --query test`, `context <file>` and `init --dry-run`.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and the tests `cli`, `reference`, `init_*`, `upgrade_*`, `harness*`, `agents_skills*`, `docs_links`, `changelog`, `readme`, `system_build`, `system_checks` and `evidence_scope` pass.
