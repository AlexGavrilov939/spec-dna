---
status: approved
---
# `context` for a source file serves the summaries on a real layout: plan

## Files

- `docs/adr/0035-summaries-for-a-source-file.md` The amendment of 2026-11-29 with the 4 rules and the code SD648.
- `src/context.rs` The 4 rules for a code path, the chain upward, the fallback, the note line and the key `summary_by`, and the comments that state the old rule.
- `src/main.rs` The read of the `covers:` tags for a request with a code path in a roll-up tree.
- `src/glob.rs` The test of an `applies-to` entry that is no repository path, which `context` and `check` share.
- `src/diag.rs` The code SD648.
- `src/check.rs` The check of the `applies-to` of a summary.
- `src/config.rs` The profile row and the rule group of SD648.
- `tests/context_evidence.rs` The fixture with the layout of a real project, and the tests of the 4 rules and of the sizes.
- `tests/rollup_checks.rs` The tests of SD648 and of its profile rows.
- `tests/context_layers.rs` The tests of part B that assert the old output of a path request in a roll-up tree.
- `docs/commands.md` The section of `context`: the 4 rules, the note line and the key.
- `docs/diagnostics.md` The row of SD648 in the roll-up table, and the new name of the section.
- `docs/profiles.md` The row of SD648.
- `docs/types.md` The field `applies-to` of a summary, and the link to the renamed section of the roll-up codes.
- `docs/config.md` The link to the renamed section of the roll-up codes.
- `CHANGELOG.md` The entry under "Changed" and "Added" of the unreleased version.

## Order

The responsible agent of t1 is `architect`, of t2, t3 and t6 `context-engineer`, of t4 `diagnostics-engineer`, and of t5 `docs-editor`.

- [x] t1: Write the amendment of 2026-11-29 of ADR 0035: the 4 rules, the exact meaning of "nearest", "gives a result", the chain upward, the fallback and its fill order, the note line, the key `summary_by`, the code SD648 with its profiles, the replaced sentences, the rejected options and the open points. Files: `docs/adr/0035-summaries-for-a-source-file.md`. Verify: `pre-commit run --all-files`; the owner accepts the text in the chat. Hours: 2.
- [x] t2: Add the fixture with the layout of a real project, with made-up names: requirement documents in 3 areas that cite no code; source files and tests with `covers:` tags beside them in 2 packages (one with `package.json`) and `[evidence] tests`; an interface and a decision that cite one source file; area summaries with pins, a `system` and a `product` document that rest on them. Add the tests that fail before the fix: the summary tier of a source file under each of the 4 rules, the note line and the key, the sizes of the tier at 4,000, 8,000 and 20,000, and the guards (a document target, `--query` and a tree with no roll-up document keep their output; the tags are read only for a path request in a roll-up tree). Files: `tests/context_evidence.rs`. Verify: `cargo test --test context_evidence` fails in the tests of the rules and passes in the guards. Hours: 4.
- [x] t3: Build the 4 rules in the assembly: the `applies-to` of a summary, the nearest directory and the requirements of its tags, the summaries that rest on them through the resolved pins, the closure upward, the fallback with stub-only lines, the note line and the key. Read the tags in `context` for a path request in a roll-up tree only. Keep the code of the other requests. Update the comments of the module. Files: `src/context.rs`, `src/main.rs`, `src/glob.rs`. Verify: `cargo test --test context_evidence`, `cargo test --test context_layers` and `cargo test --test rollup_checks` pass. Hours: 6.
- [x] t4: Add SD648: a warning for each entry of `applies-to` of a summary that matches no tracked file, or is no repository path. The profile rows are off, warning and warning, and the rule group is `rollup`. Files: `src/diag.rs`, `src/check.rs`, `src/config.rs`, `tests/rollup_checks.rs`. Verify: `cargo test --test rollup_checks` and the unit test of the profile rows pass. Hours: 2.
- [x] t5: Write the rules in the section of `context`, the row of SD648 in the tables, and the entry of the change. Files: `docs/commands.md`, `docs/diagnostics.md`, `docs/profiles.md`, `docs/types.md`, `docs/config.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files`. Hours: 2.
- [x] t6: Run the retrieval benchmark on the synthetic corpora `medium` and `large` at 4,000, 8,000 and 12,000 with a release build of the base and a release build of the change: the 3 numbers must be equal, because the tasks have document targets. Measure recall and size of the path requests of the new fixture with the base and with the change. This change writes no result file: the numbers go in the pull request and the report. Files: none. Verify: the commands of the `Proof` section. Hours: 2.
- [ ] t7: Run the independent check and the acceptance pass, and finish the change. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish path-evidence --dry-run`. Hours: 2.

## Risks

- The tags of a package give many requirements and so many summaries. The share of the tier bounds the output. The test of the sizes covers it.
- A test of part B that asserts the old output of a path request in a roll-up tree fails. Each such test is listed in the pull request, with the reason that its output changed.
- A tree with `[evidence] tests = []` has no tag, so rule 2 gives no result there and rule 3 or rule 4 serves the file. The docs state this.
- `src/context.rs` is large. The change adds code to it and does not move code.

## Proof

Each test fails before the fix, unless it says "guard". The new tests are in `tests/context_evidence.rs`.

- A source file with a test beside it that covers requirements of 2 areas: the tier has the summaries of these 2 areas and the summaries above them, the note says `evidence`, and no other area summary is in full. Before the fix: no summary of the tier.
- A source file under a summary whose `applies-to` matches it: the tier has this summary, and the note says `applies-to`, also when a nearer test exists.
- A source file with no test under its package, that a decision and an interface cite: the tier has the summaries of the areas of these documents (rule 3), and the note says `citation`.
- A source file that no test, no summary and no document reaches: the tier has the heads of `product` and `system` and one stub line for each area summary, and the note says `fallback`.
- The sizes of the tier at 4,000, 8,000 and 20,000 for each rule: the characters of the tier are at most the share, and the tier is not empty.
- A package with a manifest and no test: the climb stops at the manifest, so the tags of a sibling package are not taken.
- `check`: a summary with an `applies-to` entry that matches no file gives SD648; an entry that matches gives nothing; `lite` gives nothing.
- Guards: a request with a document target, a request with `--query` and a tree with no roll-up document keep their output byte for byte; the synthetic fixture of part B stays green.

The retrieval benchmark: the numbers of `medium` and `large` at 4,000, 8,000 and 12,000 are equal with the base build and with the change build. The report gives them, and the recall and size of the path requests of the new fixture before and after.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result accepted.
