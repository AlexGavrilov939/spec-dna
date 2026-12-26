---
status: approved
---
# A query term that is a key or an id finds it first: plan

## Files

- `tests/context_search.rs` The cases of rules 1 to 6.
- `src/context.rs` The exact pieces, the first place in a search and the rank of a target (rules 2 to 5).
- `src/main.rs` The exact pieces of the query (rule 1).
- `docs/commands.md` The rule in the `context` section.
- `CHANGELOG.md` The line of the change.

## Order

The rules are the rules of [the spec](spec.md). `R:` names the responsible agent of each task.

- [x] t1: Write the cases first, and commit them before the code: a key in a search, an id in a search, a key and an id with a target, a piece with punctuation, a case of a letter, a key that 2 documents give, more than 5 exact pieces, a document of the first list, a query with no exact piece (controls), `--json`. R: `test-engineer`. Files: `tests/context_search.rs`. Verify: `cargo test --test context_search` fails on each new case before t2.
- [x] t2: Write the exact pieces, the place in a search and the rank of a target. R: `context-engineer`. Files: `src/context.rs`, `src/main.rs`. Verify: `cargo test --test context_search --test context_short --test context_layers` passes.
- [x] t3: Write the rule in the reference page. R: `docs-editor`. Files: `docs/commands.md`. Verify: `pre-commit run --all-files` and `cargo test --test docs_links` pass.
- [x] t4: Write the line of the change. R: `release-engineer`. Files: `CHANGELOG.md`. Verify: `cargo test --test changelog` passes.
- [x] t5: Run the independent check of the finished work with `checker`. R: `checker`. Files: none. Verify: the report has no open high item.
- [ ] t6: Run the acceptance pass: `spec-dna next exact-query-key` prints the prompt. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t7: Run `spec-dna finish exact-query-key --dry-run`, read the diff, then run `spec-dna finish exact-query-key`. R: the main session. Files: none. Verify: the dry run passes.

## Risks

- A piece of a normal sentence can be the id of a document, such as a short id `terms`. The query then lists that document first. This is the intent of the change.
- The first place of an exact document can push a document that the words rank first. The list `documents` can have fewer of the other documents than before: an exact document takes a place, and a list that exact documents fill adds no document by the rule of 90%.
- A change of the first line or of the notes can change a golden file. Rule 6 pins them.

## Proof

- `cargo test --test context_search --test context_short --test context_layers`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
- The synthetic tree of the report: before the change, `context --query no-public-release` lists 14 documents about a public release and not the requirement. After the change, it lists the requirement first.
