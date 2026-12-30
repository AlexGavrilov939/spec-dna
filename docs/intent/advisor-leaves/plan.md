---
status: draft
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

- [ ] t1: Remove the role and its text from the code, and add SD508. Files: `src/**`. Verify: `cargo test --bin spec-dna`.
- [ ] t2: Add the removal of the generated files to `upgrade` and `--reconfigure`. Files: `src/harness.rs`. Verify: `cargo test --bin spec-dna upgrade`.
- [ ] t3: Update the golden files and the test of each command. Files: `tests/**`. Verify: `cargo test`.
- [ ] t4: Update the docs, the ADRs and the changelog. Files: `docs/**`, `CHANGELOG.md`. Verify: `spec-dna check --base origin/master`.

## Risks

- A tree that 0.10.4 made shows SD502 (outdated) until `upgrade` runs. This is the normal behaviour of a release, and `upgrade` removes it.
- `upgrade` reads the value of `advisorModel` and not its history, so a person who set the same value as the old configuration loses the key. [ADR 0062](../../adr/0062-the-advisor-role-leaves-the-product.md) states this limit.

## Proof

- Make a tree with 0.10.4 (default, with an advisor model, and with a hand-edited `fallback-advisor.md`), run `upgrade` with the new build, and compare the files.
- Run 300 random trees against the oracle of `/private/var/www/spec-dna/tmp/scripts/adv5-rand.py`.
