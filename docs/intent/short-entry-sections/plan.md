---
status: approved
---
# Sections that a request selects in a short entry: plan

## Files

- `tests/context_short.rs` The cases of rules 1 to 7.
- `src/context.rs` The list of the sections that the request selects, and their packing after the other sections (rules 1 to 5).
- `docs/commands.md` The short entry and the packing of the short entries.
- `docs/adr/0055-sections-that-a-request-selects-in-a-short-entry.md` The decision.
- `CHANGELOG.md` The line of the change.

## Order

The rules are the rules of [the spec](spec.md). `R:` names the responsible agent of each task.

- [x] t1: Write the cases first, and commit them before the code: a top file with a citing section, a rule with a citing section, a section named by `depends-on`, a title section, a tier that fits, a section that does not fit, and a request with no selection. R: `test-engineer`. Files: `tests/context_short.rs`. Verify: `cargo test --test context_short` fails on each new case before t2.
- [x] t2: Write the list of the selected sections and their packing in the room that is left. R: `context-engineer`. Files: `src/context.rs`. Verify: `cargo test --test context_short --test context_layers` passes.
- [x] t3: Write the rules in the reference page and the ADR. R: `docs-editor`. Files: `docs/commands.md`, `docs/adr/0055-sections-that-a-request-selects-in-a-short-entry.md`. Verify: `pre-commit run --all-files` and `cargo test --test docs_links` pass.
- [x] t4: Write the line of the change. R: `release-engineer`. Files: `CHANGELOG.md`. Verify: `cargo test --test changelog` passes.
- [x] t5: Run the independent check of the finished work with `checker`. R: `checker`. Files: none. Verify: the report has no open high item.
- [x] t6: Run the acceptance pass: `spec-dna next short-entry-sections` prints the prompt. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t7: Run `spec-dna finish short-entry-sections --dry-run`, read the diff, then run `spec-dna finish short-entry-sections`. R: the main session. Files: none. Verify: the dry run passes.

## Risks

- A section that a request selects packs last, so it takes no room of another section. It can have no room: then it is in `omitted`. The plan limits the citing documents and summaries (`CITING_DOCS`, `CITING_SUMMARIES`), as before `adopt`.
- A test of the golden file or of the share can change if the set of selected sections is wrong for a tier in full. Rule 6 pins them.

## Proof

- `cargo test --test context_short --test context_layers --test adopt_cli`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
- The synthetic tree of the report: before `adopt`, `context --path src/pump.rs` serves the section that cites the file. After `adopt` it serves the same section, and the short entry.
