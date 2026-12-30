---
status: approved
---
# A proof entry of the acceptance record holds a count and a hash: plan

## Files

- `src/record.rs` The type `ProofCases`, the hash, the reader, the rules of a valid record and the skeleton.
- `src/accept.rs` `accept` writes the count and the hash.
- `tests/accept_cmd.rs` The skeleton and the proof entry of a passed case.
- `tests/acceptance_checks.rs` The new form, the old form and a mix of both in `check` and `finish`.
- `docs/adr/0059-proof-entries-hold-a-count-and-a-hash.md` The decision.
- `docs/adr/0056-a-warning-when-a-record-has-little-room.md` The amendment of the warning.
- `docs/commands.md` The example record and the text of `[[proof]]`.
- `docs/diagnostics.md` The text of the table `[[proof]]`.
- `CHANGELOG.md` The line of the change.

## Order

- [ ] t1: Write the tests of the hash, the reader and the skeleton, and the tests of `check` and `finish` for the 2 forms and a mix. R: `core-engineer`. Files: `src/record.rs`, `tests/accept_cmd.rs`, `tests/acceptance_checks.rs`. Verify: `cargo test record::` and `cargo test --test acceptance_checks` pass.
- [ ] t2: Add `ProofCases`, the hash, the reader and the rules, and write the new form in `accept`. R: `core-engineer`. Files: `src/record.rs`, `src/accept.rs`. Verify: `cargo test --test accept_cmd` passes.
- [ ] t3: Write the ADR and the amendment of ADR 0056. R: `architect`. Files: `docs/adr/0059-proof-entries-hold-a-count-and-a-hash.md`, `docs/adr/0056-a-warning-when-a-record-has-little-room.md`. Verify: `spec-dna check --base origin/master` has no new diagnostic.
- [ ] t4: Write the reference pages and the line of the changelog. R: `docs-editor`. Files: `docs/commands.md`, `docs/diagnostics.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files` passes.
- [ ] t5: Run the acceptance pass: `spec-dna next proof-hash` prints the prompt of `spec-dna accept proof-hash`. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- A record of the new form is not valid for 0.10.4.

## Proof

- `cargo test` passes.
- 300 random trees: the old form gives the same diagnostics with 0.10.4 and with this build, and the new form is fresh and stale where the old form is.
- The size of a record of 42 requirements and 1,600 cases: [ADR 0059](../../adr/0059-proof-entries-hold-a-count-and-a-hash.md).
