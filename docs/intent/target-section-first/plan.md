---
status: approved
---
# The section that the target needs comes first: plan

## Files

- `tests/context_first.rs` The cases of rules 1 to 5, and the random trees against 0.10.1 plus the addition.
- `src/context.rs` The second run of the assembly with a smaller share of the first tier (rules 1 to 5).
- `docs/commands.md` The packing of the selected sections.
- `docs/adr/0055-sections-that-a-request-selects-in-a-short-entry.md` The amendment of 2026-12-26.
- `CHANGELOG.md` The line of the change.

## Order

The rules are the rules of [the spec](spec.md). `R:` names the responsible agent of each task.

- [x] t1: Write the cases first, and commit them before the code: one top file, three top files, a section that does not fit at any share, a section of another tier that must keep its room, a tier that fits, and a request with no selected section. R: `test-engineer`. Files: `tests/context_first.rs`. Verify: `cargo test --test context_first` fails on each new case before t2.
- [x] t2: Write the second run and its check. R: `context-engineer`. Files: `src/context.rs`. Verify: `cargo test --test context_first --test context_short --test context_layers` passes.
- [x] t3: Write the rule in the reference page and the amendment of the ADR. R: `docs-editor`. Files: `docs/commands.md`, `docs/adr/0055-sections-that-a-request-selects-in-a-short-entry.md`. Verify: `pre-commit run --all-files` and `cargo test --test docs_links` pass.
- [x] t4: Write the line of the change. R: `release-engineer`. Files: `CHANGELOG.md`. Verify: `cargo test --test changelog` passes.
- [ ] t5: Run the independent check of the finished work with `checker`. R: `checker`. Files: none. Verify: the report has no open high item.
- [ ] t6: Run the acceptance pass: `spec-dna next target-section-first` prints the prompt. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t7: Run `spec-dna finish target-section-first --dry-run`, read the diff, then run `spec-dna finish target-section-first`. R: the main session. Files: none. Verify: the dry run passes.

## Risks

- The second run takes room from the text of the first tier. A project that reads the title sections of its top files can see fewer of them when a large section is selected. Rule 4 limits the loss to the room that the section needs.
- The check "the other sections are as before" compares two packings. A packing that differs in any section keeps the result of 0.10.1.

## Proof

- `cargo test --test context_first --test context_short --test context_layers --test adopt_cli`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
- A random check against a build of 0.10.1: the output differs only where a selected section was a stub line, and then only by that section and the text of the first tier.
- The synthetic trees of the report: 1 and 3 top files, and `context --path` at 8000, 12000 and 20000.
