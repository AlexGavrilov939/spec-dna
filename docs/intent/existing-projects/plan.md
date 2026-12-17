---
status: approved
---
# An existing project that migrates gets ordered: plan

## Files

- `Cargo.toml` The version 0.10.0.
- `Cargo.lock` The version 0.10.0.
- `spec-dna.toml` The pin 0.10.0, in the commit of the version.
- `src/main.rs` The forms of `stats`, `context`, `mv` and the command `adopt`, and the help text of `stats --order`.
- `src/order.rs` `stats --order` (a new file) and its line `each request`.
- `src/model.rs` The requirement lines that `check` does not read.
- `src/renames.rs` The renames of the diff and the match of 2 texts (a new file).
- `src/adopt.rs` `adopt` (a new file) and its note on the share.
- `src/context.rs` The search with no target, the documents that are always served, the share of the rules and top files, and the short entries.
- `src/rank.rs` The weight of the title and the prefix rule.
- `src/adapters.rs` The line, the description and step 1 of each profile.
- `src/init.rs` The candidate list and the text of the profile.
- `src/upgrade.rs` The text of the profile and the notes.
- `src/upgrade_docs.rs` The links of a locked text.
- `src/upgrade_proof.rs` The second comparison of SD405.
- `src/import.rs` The note on a link that stays.
- `src/import_docs.rs` The links of a locked text.
- `src/import_proof.rs` The second comparison of SD405.
- `src/eval_run.rs` The line of the profile.
- `src/eval_ab.rs` The line of the profile.
- `src/floor.rs` The generated forms of each profile.
- `src/check.rs` SD205, SD402, SD405, SD702 to SD704 and SD907.
- `src/diag.rs` SD907 and the texts of SD205, SD402 and SD405.
- `src/config.rs` SD907, `budgets.amendment-growth` and the mark of an explicit entry.
- `src/lifecycle.rs` The chain for the checks of a change, if they read it.
- `src/mv.rs` `mv --type`, `mv --split` and the links of a locked text.
- `src/split.rs` The parts of `mv --split` and the preservation check.
- `src/parse.rs` The link destinations of a locked text.
- `src/registry.rs` `index` and the links of a locked text.
- `schema/spec-dna.schema.json` The key `amendment-growth`.
- `tests/stats_order.rs` `stats --order` (a new file).
- `tests/type_change.rs` The type change, `mv --type` and issue #283 (a new file).
- `tests/adopt_cli.rs` `adopt`, `SD907` and the list of `init` (a new file).
- `tests/context_search.rs` The search, the agent text and the cap (a new file).
- `tests/context_short.rs` The share and the short entries (a new file).
- `tests/context_layers.rs` The cases of the tier `summary` where the rules are over the share.
- `tests/context_change.rs` The tier `change` where the rules are over the share.
- `tests/fixtures/context-short/**` The synthetic tree of the golden test of the share (new files).
- `tests/budget_debt.rs` The budget debt and `mv --split` (a new file).
- `tests/locked_links.rs` SD405 and issue #282 (a new file).
- `tests/in_force.rs` The chain of replacements.
- `tests/upgrade_0100.rs` `upgrade` from 0.9.3 (a new file).
- `tests/cli.rs` The tests of the line and of the help text.
- `tests/golden/**` The golden outputs that change.
- `tests/common/mod.rs` Shared test code, if a new test needs it.
- `bench/results/retrieval-synthetic-medium.json` The retrieval measurement for the weight of the title.
- `docs/commands.md` The commands.
- `docs/diagnostics.md` SD205, SD402, SD405 and SD907.
- `docs/profiles.md` The rows of the codes.
- `docs/config.md` The key `amendment-growth`.
- `docs/types.md` The statuses, the type change and the locked text.
- `docs/init.md` The candidate list and the text for agents.
- `docs/agents.md` The text for agents.
- `docs/quickstart.md` The line of the agent.
- `docs/concepts.md` The limits of the gate and the share of the rules.
- `docs/glossary.md` The new terms.
- `docs/guides/existing-repo.md` The steps with `adopt`.
- `docs/README.md` The map, if a page is new.
- `docs/releases/0.10.0.md` The notes of the version.
- `docs/releases/README.md` The list of the versions.
- `scripts/demo-replay.sh` The demo, if the line of the agent changes its output.
- `README.md` The commands and the version.
- `docs/install.md` The version.
- `CHANGELOG.md` The entry of the version.
- `.claude/agents/ownership.md` The owner of each new module and path.
- `bench/results/retrieval-search-title-weight.json` The retrieval measurement for the weight of the title.
- `bench/retrieval/**` The retrieval benchmark and its page.
- `docs/adr/0005-layout-and-layers.md` The pointer to ADR 0052.
- `docs/adr/0045-the-adopt-flow-and-the-binding-rules.md` The amendments of the flow and of the share of the rules.
- `docs/adr/0046-search-with-no-target.md` The amendments of the search.
- `docs/adr/0047-budget-debt-and-the-split-of-a-document.md` The amendment of the budget debt.
- `docs/adr/0049-the-release-condition-of-0-10-0.md` The amendments of the gate count and of the free check.
- `docs/adr/0052-the-layers-that-init-adds.md` The layers that `init` adds (a new file).
- `docs/dev/0.10.0.md` The design notes of the version.
- `docs/evals.md` The result file of `eval run` and its link check.
- `docs/harness.md` The agent text and its size.
- `docs/troubleshooting.md` The refusal on a link.
- `src/accept.rs` The link check of the acceptance record.
- `src/approve.rs` The link check of an approval.
- `src/eval_pack.rs` The link check of the pack.
- `src/finish.rs` The temporary file of the plan write.
- `src/harness.rs` The text of the agent line, in its test module.
- `src/index.rs` The temporary file of the cache.
- `src/report.rs` The link check of a stamped report.
- `tests/accept_cmd.rs`, `tests/approve_cmd.rs`, `tests/branch_approval.rs` The link checks of the record and of the approval.
- `tests/context_layers.rs`, `tests/init_graph.rs`, `tests/layer_cmd.rs` The layers that `init` adds.
- `tests/eval_ab.rs`, `tests/eval_pack.rs`, `tests/eval_run.rs`, `tests/evidence_reports.rs`, `tests/rollup_refresh.rs` The link checks of the writes.
- `tests/mv_links.rs` The link and temporary-file checks of `mv` (a new file).
- `tests/outside_helper.rs` The test of the helper that proves a write stays inside the repository (a new file).
- `tests/common/outside.rs` The helper that proves a write stays inside the repository (a new file).
- `tests/fixtures/upgrade/**` The synthetic projects of 0.9.3 for the `upgrade` tests (110 files, all synthetic).

## Order

The rules are the rules of [the spec](spec.md). `R:` names the responsible agent of each task. The slices land in the order of the owner. Each slice passes its tests alone.

- [x] t1: Set the version 0.10.0 and the pin in one commit. R: `release-engineer`. Files: `Cargo.toml`, `Cargo.lock`, `spec-dna.toml`. Verify: `cargo run --quiet -- --version` prints `spec-dna 0.10.0`.
- [x] t2: Write one function for the documents that `context` serves to each target, and `stats --order` (rules 1 to 3). R: `core-engineer`. Files: `src/order.rs`, `src/context.rs`, `src/main.rs`. Verify: `cargo build` passes.
- [x] t3: Test `stats --order` and write its page. R: `core-engineer`. Files: `tests/stats_order.rs`, `docs/commands.md`. Verify: `cargo test --test stats_order` passes.
- [x] t4: Write the renames of the diff and the match of 2 texts (rule 6). R: `diagnostics-engineer`. Files: `src/renames.rs`, `src/main.rs`. Verify: the unit tests of `renames` pass.
- [x] t5: Accept the type change in SD205 and close issue #283 in the budget check (rules 4 and 5). R: `diagnostics-engineer`. Files: `src/check.rs`, `src/diag.rs`, `tests/type_change.rs`. Verify: `cargo test --test type_change --test in_force` passes.
- [x] t6: Write `mv --type` (rule 7). R: `hygiene-engineer`. Files: `src/mv.rs`, `src/split.rs`, `src/main.rs`. Verify: `cargo test --test type_change` passes.
- [x] t7: Write the pages of the type change. R: `docs-editor`. Files: `docs/diagnostics.md`, `docs/types.md`, `docs/commands.md`. Verify: `pre-commit run --all-files` passes.
- [x] t8: Write `adopt` with the step of the binding rules and top files (rule 8). R: `init-engineer`. Files: `src/adopt.rs`, `src/main.rs`, `tests/adopt_cli.rs`. Verify: `cargo test --test adopt_cli` passes.
- [x] t9: Add `SD907` (rule 9). R: `diagnostics-engineer`. Files: `src/check.rs`, `src/diag.rs`, `src/config.rs`. Verify: `cargo test --test adopt_cli` passes.
- [x] t10: Print the candidate list in `init` (rule 10). R: `init-engineer`. Files: `src/init.rs`, `tests/adopt_cli.rs`. Verify: `cargo test --test adopt_cli --test init_profiles` passes.
- [x] t11: Write the pages of `adopt` and `SD907`. R: `docs-editor`. Files: `docs/commands.md`, `docs/diagnostics.md`, `docs/profiles.md`. Verify: `pre-commit run --all-files` passes.
- [x] t12: Write the pages of the adoption. R: `docs-editor`. Files: `docs/init.md`, `docs/guides/existing-repo.md`. Verify: `pre-commit run --all-files` passes.
- [x] t13: Write the search with no target (rule 11). R: `context-engineer`. Files: `src/context.rs`, `src/main.rs`, `tests/context_search.rs`. Verify: `cargo test --test context_search` passes.
- [x] t14: Add the weight of the title and the prefix rule, and set the weight with the retrieval benchmark (rule 12). R: `context-engineer`. Files: `src/rank.rs`, `bench/results/retrieval-synthetic-medium.json`, `docs/commands.md`. Verify: `cargo test rank` passes.
- [x] t15: Change the agent text of `standard` and `strict` and keep the text of `lite` (rule 13). R: `init-engineer`. Files: `src/adapters.rs`, `src/init.rs`, `src/upgrade.rs`. Verify: `cargo test --test cli --test context_search` passes.
- [x] t16: Give the other readers of the line the line of their profile (rule 13). R: `init-engineer`. Files: `src/eval_run.rs`, `src/eval_ab.rs`, `src/floor.rs`. Verify: `cargo test --test eval_run --test eval_ab --test class_floor` passes.
- [x] t17: Write the pages of the agent text. R: `docs-editor`. Files: `docs/agents.md`, `docs/init.md`, `docs/quickstart.md`. Verify: `pre-commit run --all-files` passes.
- [x] t18: Cap the rules in `context` (rule 14). R: `context-engineer`. Files: `src/context.rs`, `tests/context_search.rs`, `docs/commands.md`. Verify: `cargo test --test context_search` passes.
- [x] t19: Add the key `budgets.amendment-growth` (rule 16). R: `core-engineer`. Files: `src/config.rs`, `schema/spec-dna.schema.json`, `docs/config.md`. Verify: `cargo test config` passes.
- [x] t20: Compare the budget by ADR 0047 and make SD704 new by an explicit entry (rules 16 and 17). R: `diagnostics-engineer`. Files: `src/check.rs`, `tests/budget_debt.rs`, `docs/diagnostics.md`. Verify: `cargo test --test budget_debt` passes.
- [x] t21: Write `mv --split` (rule 18). R: `hygiene-engineer`. Files: `src/mv.rs`, `src/split.rs`, `src/main.rs`. Verify: `cargo test --test budget_debt` passes.
- [x] t22: Add the step of the budget debt to `adopt` (rule 15). R: `init-engineer`. Files: `src/adopt.rs`, `tests/adopt_cli.rs`, `docs/commands.md`. Verify: `cargo test --test adopt_cli --test budget_debt` passes.
- [x] t23: Accept a chain of replacements in SD402 and SD205 (rule 19). R: `diagnostics-engineer`. Files: `src/check.rs`, `src/diag.rs`, `tests/in_force.rs`. Verify: `cargo test --test in_force` passes.
- [x] t24: Compare the link destinations of a locked text (rule 20). R: `diagnostics-engineer`. Files: `src/check.rs`, `src/parse.rs`, `tests/locked_links.rs`. Verify: `cargo test --test locked_links` passes.
- [x] t25: Keep the locked text in `mv` and `index` (rule 21). R: `hygiene-engineer`. Files: `src/mv.rs`, `src/split.rs`, `src/registry.rs`. Verify: `cargo test --test locked_links --test cli` passes.
- [x] t26: Keep the locked text in `upgrade` (rule 21). R: `init-engineer`. Files: `src/upgrade_docs.rs`, `src/upgrade_proof.rs`, `src/upgrade.rs`. Verify: `cargo test --test locked_links --test upgrade_cli` passes.
- [x] t27: Keep the locked text in `import` (rule 21). R: `hygiene-engineer`. Files: `src/import.rs`, `src/import_docs.rs`, `src/import_proof.rs`. Verify: `cargo test --test locked_links --test import_cli` passes.
- [x] t28: Write the pages of the chain and the locked links. R: `docs-editor`. Files: `docs/diagnostics.md`, `docs/types.md`, `docs/commands.md`. Verify: `pre-commit run --all-files` passes.
- [x] t29: Prove `upgrade` from 0.9.3 on fixtures (rule 22). In the lab, the binary 0.10.0 on a tree pinned to 0.9.3 runs the binary 0.9.3. R: `test-engineer`. Files: `tests/upgrade_0100.rs`. Verify: `cargo test --test upgrade_0100` passes, and a second run writes nothing.
- [x] t30: Write the limits, the terms and the map. R: `docs-editor`. Files: `docs/concepts.md`, `docs/glossary.md`, `docs/README.md`. Verify: `cargo test --test docs_links` passes.
- [x] t31: Write the page of the version and the entry of the changelog. R: `release-engineer`. Files: `docs/releases/0.10.0.md`, `docs/releases/README.md`, `CHANGELOG.md`. Verify: `cargo test --test changelog` passes.
- [x] t32: Write the version and the new commands in the front pages. R: `docs-editor`. Files: `README.md`, `docs/install.md`, `docs/quickstart.md`. Verify: `cargo test --test readme` passes.
- [ ] t38: Record the outputs of the binary of 70fa9f70 for a first tier far inside the share (under 1/4 of the budget): `context` with a target, with a target and `--query`, and with `--path`, and a search, each in text and with `--json`. Do it before the code of t39. R: `test-engineer`. Files: `tests/context_short.rs`, `tests/golden/context-short/fits.txt`. Verify: the file holds the 8 outputs of 70fa9f70 for the fixture of the test.
- [ ] t39: Write the share, the short entries, the one function for the form and the characters of the first tier, and the module text of `context` (rules 3 and 14). R: `context-engineer`. Files: `src/context.rs`, `tests/context_short.rs`, `tests/context_search.rs`. Verify: `cargo test --test context_short --test context_search` passes.
- [ ] t40: Never cut the lines of the first list of a search (rule 11). R: `context-engineer`. Files: `src/context.rs`, `tests/context_search.rs`. Verify: `cargo test --test context_search` passes.
- [ ] t41: Add the line `each request` and the key `per_request` to `stats --order`, and to its help text (rule 1). R: `core-engineer`. Files: `src/order.rs`, `src/main.rs`, `tests/stats_order.rs`. Verify: `cargo test --test stats_order` passes.
- [ ] t42: Add the note of the share to `adopt` (rule 8). R: `init-engineer`. Files: `src/adopt.rs`, `tests/adopt_cli.rs`. Verify: `cargo test --test adopt_cli` passes, and a dry run writes nothing.
- [x] t43: Choose the share from 1/4, 1/3 and 1/2 in the lab by the rule of the lab ledger, with free tools only: the search gate, `stats --order` and the recorded `context` calls, with one binary for each value. Then set `RULE_SHARE` and replace each "VALUE: to set". R: the main session, and `context-engineer` for the constant. Files: `src/context.rs`, `docs/adr/0045-the-adopt-flow-and-the-binding-rules.md`, `docs/commands.md`. Verify: the lab report gives the numbers of each value, and `cargo test` passes.
- [ ] t44: Check the pages against the build. R: `docs-editor`. Files: `docs/commands.md`, `docs/concepts.md`, `docs/glossary.md`. Verify: `cargo test --test docs_links` passes, and `pre-commit run --all-files` passes.
- [ ] t45: Write the share and the short entries in the page of the version and in the changelog. R: `release-engineer`. Files: `docs/releases/0.10.0.md`, `CHANGELOG.md`. Verify: `cargo test --test changelog` passes.
- [ ] t33: Run the search gate of ADR 0049, amendment of 2026-12-16, with the final binary on the tree of arm B after `adopt` with the answers of the owner. R: the main session. Files: none: the data stays in the lab. Verify: the report gives 25 or more of 36 for the trial tasks, 11 or more of 27 for the control set, and the counts of the recorded `context` calls for the report only.
- [ ] t34: Run the paired benchmark against v0.9.3. R: `test-engineer`. Files: none: the result goes into the text of the pull request. Verify: the median ratio of `check`, `status`, `next` and `finish --dry-run` is 1.10 or less.
- [ ] t35: Run the independent check of the finished work with `checker`. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open high item.
- [ ] t36: Run the acceptance pass with the line that `spec-dna next existing-projects` prints. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t37: Run `spec-dna finish existing-projects --dry-run`, read the diff, then run `spec-dna finish existing-projects`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: the second command ends with exit code 0.

## Risks

- The release is large. The cut order of the design applies: `mv --split`, then the weight of the title and the prefix rule, then `SD907`.
- SD405 reads more text. A false finding stops a current project. Each command that writes links has a test that proves its result with SD405.
- `context` changes for a project with long rules. Over the share, a query serves no rule section in full: the agent reads it with `show`.
- The search gate does not read the share, so it gives the same count for each of the 3 values.

## Proof

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `pre-commit run --all-files` pass.
- `cargo test --test stats_order --test type_change --test adopt_cli --test context_search --test context_short --test budget_debt --test locked_links --test in_force --test upgrade_0100` passes.
