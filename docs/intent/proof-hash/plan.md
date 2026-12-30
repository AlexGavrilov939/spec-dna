---
status: approved
---
# A proof entry of the acceptance record holds a count and a hash: plan

## Files

- `src/record.rs` The type `ProofCases`, the hash, the reader, the rules of a valid record and the skeleton.
- `src/evidence.rs` The names of the bound cases that passed, in the bind of a tag.
- `src/accept.rs` `accept` writes the count and the hash, and the compare of SD944 with its notes.
- `src/diag.rs` The code SD944 and its fix text.
- `src/config.rs` The profile row and the group `reports`.
- `src/main.rs` `check --reports` reports SD944, and `finish` prints its note.
- `tests/proof_drift.rs` The tests of SD944 and of its notes (a new file).
- `tests/accept_cmd.rs` The skeleton and the proof entry of a passed case.
- `tests/acceptance_checks.rs` The new form, the old form and a mix of both in `check` and `finish`.
- `docs/adr/0059-proof-entries-hold-a-count-and-a-hash.md` The decision.
- `docs/adr/0056-a-warning-when-a-record-has-little-room.md` The amendment of the warning.
- `docs/commands.md` The example record, the text of `[[proof]]` and the notes.
- `docs/diagnostics.md` The text of the table `[[proof]]` and the section of SD944.
- `docs/profiles.md` The row of SD944.
- `docs/config.md` The group `reports`.
- `docs/guides/change.md` The row of SD944.
- `CHANGELOG.md` The line of the change.

## Order

- [x] t1: Write the tests of the hash, the reader and the skeleton, and the tests of `check` and `finish` for the 2 forms and a mix. R: `core-engineer`. Files: `src/record.rs`, `tests/accept_cmd.rs`, `tests/acceptance_checks.rs`. Verify: `cargo test record::` and `cargo test --test acceptance_checks` pass.
- [x] t2: Add `ProofCases`, the hash, the reader and the rules, and write the new form in `accept`. R: `core-engineer`. Files: `src/record.rs`, `src/accept.rs`. Verify: `cargo test --test accept_cmd` passes.
- [x] t3: Write the ADR and the amendment of ADR 0056. R: `architect`. Files: `docs/adr/0059-proof-entries-hold-a-count-and-a-hash.md`, `docs/adr/0056-a-warning-when-a-record-has-little-room.md`. Verify: `spec-dna check --base origin/master` has no new diagnostic.
- [x] t4: Write the reference pages and the line of the changelog. R: `docs-editor`. Files: `docs/commands.md`, `docs/diagnostics.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files` passes.
- [x] t5: Write the tests of SD944 and of its notes. R: `test-engineer`. Files: `tests/proof_drift.rs`. Verify: `cargo test --test proof_drift` fails before t6.
- [x] t6: Add the code SD944 and its profile row. R: `diagnostics-engineer`; `core-engineer` for `src/config.rs`. Files: `src/diag.rs`, `src/config.rs`. Verify: `cargo test --bin spec-dna` passes.
- [x] t7: Add the compare in `accept`, the report of `check --reports` and the notes of `finish` and `accept`. R: `diagnostics-engineer`. Files: `src/accept.rs`, `src/main.rs`. Verify: `cargo test --test proof_drift` passes.
- [x] t8: Write the section of SD944 and the notes. R: `docs-editor`. Files: `docs/diagnostics.md`, `docs/commands.md`. Verify: `pre-commit run --all-files` passes.
- [x] t9: Write the profile row, the group and the guide row. R: `docs-editor`. Files: `docs/profiles.md`, `docs/config.md`, `docs/guides/change.md`. Verify: `cargo test --test reference` passes.
- [x] t10: Count each passed bound case, over all the reports, and test it. R: `diagnostics-engineer`. Files: `src/evidence.rs`, `src/accept.rs`, `tests/proof_drift.rs`. Verify: `cargo test --test proof_drift` passes.
- [x] t11: Give SD944 a way out that works, and honour the rule state in the notes and in the reads. R: `diagnostics-engineer`. Files: `src/main.rs`, `src/diag.rs`, `src/accept.rs`. Verify: `cargo test --test proof_drift` passes.
- [ ] t12: Run the acceptance pass: `spec-dna next proof-hash` prints the prompt of `spec-dna accept proof-hash`. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- A record of the new form is not valid for 0.10.4.
- SD944 gives a warning where 0.10.4 gives nothing, for a record of the new form only.

## Proof

- `cargo test` passes.
- 300 random trees: the old form gives the same output with 0.10.4 and with this build, the new form is fresh and stale where the old form is, and an oracle says where SD944 fires.
- The size of a record of 42 requirements and 1,600 cases: [ADR 0059](../../adr/0059-proof-entries-hold-a-count-and-a-hash.md).
