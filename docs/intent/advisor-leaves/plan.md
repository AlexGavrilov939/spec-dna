---
status: approved
---
# The advisor role leaves the product

## Files

- `src/harness.rs` remove the role, the agent definition and the advisor text. Add the removal of `advisorModel` and of `fallback-advisor.md` to the plan of `upgrade` and `--reconfigure`.
- `src/harness_text.rs` remove the advisor text of the acceptor file and of `REVIEW.md`.
- `src/init.rs` remove the advisor from the questions, the presets and the answers. Refuse the word `advisor=<model>`.
- `src/upgrade.rs` and `src/upgrade_config.rs` remove the advisor rule note and the advisor edit.
- `src/diag.rs`, `src/config.rs`, `src/check.rs` and `src/main.rs` add the warning SD508.
- `src/floor.rs` keep the legacy path of the agent file out of the class floor.
- `src/eval_run.rs` keep the arm `lean-no-advisor` valid.
- `schema/spec-dna.schema.json` describe the ended entry.
- `tests/**` and `tests/golden/**` follow the new text and add the proof of the removal.
- `docs/**` and `CHANGELOG.md` state the new behaviour.

## Order

- [x] t1: Remove the role, the agent definition and the advisor text from the harness, and add the removal of `advisorModel` and of `fallback-advisor.md` to the plan of `upgrade` and `--reconfigure`. Files: `src/harness.rs`, `src/harness_text.rs`. Verify: `cargo test --bin spec-dna harness`.
- [x] t2: Remove the advisor from the questions, the presets and the answers of `init`, and refuse the word `advisor=<model>`. Files: `src/init.rs`, `src/eval_run.rs`. Verify: `cargo test --bin spec-dna init`.
- [x] t3: Remove the advisor rule note and the advisor edit of `upgrade`. Files: `src/upgrade.rs`, `src/upgrade_config.rs`, `src/floor.rs`. Verify: `cargo test --bin spec-dna upgrade`.
- [x] t4: Add the warning SD508 to the diagnostics, the configuration and `check`. Files: `src/diag.rs`, `src/config.rs`, `src/check.rs`. Verify: `cargo test --bin spec-dna check`.
- [x] t5: Print the warning SD508 in `check` and describe the ended entry in the schema. Files: `src/main.rs`, `schema/spec-dna.schema.json`. Verify: `cargo build`.
- [x] t6: Update the tests of the harness and its golden files. Files: `tests/harness.rs`, `tests/harness_roles.rs`, `tests/harness_skills.rs`. Verify: `cargo test --test harness --test harness_roles --test harness_skills`.
- [x] t7: Update the tests of `init` and of the generated text. Files: `tests/init_profiles.rs`, `tests/cli.rs`, `tests/generated_lint.rs`. Verify: `cargo test --test init_profiles --test cli --test generated_lint`.
- [x] t8: Update the tests of the eval runner. Files: `tests/eval_ab.rs`, `tests/eval_run.rs`. Verify: `cargo test --test eval_ab --test eval_run`.
- [x] t9: Update the tests of `upgrade` for the older versions. Files: `tests/upgrade_0100.rs`, `tests/upgrade_cli.rs`, `tests/upgrade_v061.rs`. Verify: `cargo test --test upgrade_0100 --test upgrade_cli --test upgrade_v061`.
- [x] t10: Add the proof of the removal with the trees that 0.10.4 made. Files: `tests/upgrade_v070.rs`, `tests/upgrade_0110.rs`, `tests/fixtures/upgrade/make.sh`. Verify: `cargo test --test upgrade_v070 --test upgrade_0110`.
- [x] t11: Update the docs of the commands, the configuration and the profiles. Files: `docs/commands.md`, `docs/config.md`, `docs/profiles.md`. Verify: `cargo test --test docs_links`.
- [x] t12: Update the docs of `init`, the harness and the diagnostics. Files: `docs/init.md`, `docs/harness.md`, `docs/diagnostics.md`. Verify: `cargo test --test docs_links`.
- [x] t13: Update the docs of the evals, the transcript and the glossary. Files: `docs/evals.md`, `docs/transcript.md`, `docs/glossary.md`. Verify: `cargo test --test docs_links`.
- [x] t14: Add the line of the change to the changelog. Files: `CHANGELOG.md`. Verify: `spec-dna check --base origin/master`.

## Risks

- A tree that 0.10.4 made with a level other than `none` shows SD502 (outdated) until `upgrade` runs. This is the normal behaviour of a release, and `upgrade` removes it.
- `upgrade` reads the value of `advisorModel` and not its history, so a person who set the same value as the old configuration loses the key. [ADR 0062](../../adr/0062-the-advisor-role-leaves-the-product.md) states this limit.

## Proof

- Make a tree with 0.10.4 (default, with an advisor model, and with a hand-edited `fallback-advisor.md`), run `upgrade` with the new build, and compare the files.
- Run 300 random trees against the oracle of `/private/var/www/spec-dna/tmp/scripts/adv5-rand.py`.
