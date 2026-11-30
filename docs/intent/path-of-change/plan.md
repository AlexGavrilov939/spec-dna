---
status: approved
---
# `context --path` serves the change that names the file: plan

## Files

- `src/context.rs` The match of a path to a started change, the tier `change`, its cap and order, the note line and the key `changes`.
- `src/main.rs` The read of the started changes for a path request.
- `tests/context_change.rs` The fixture with 1 and 3 started changes, the tests of the match, of the tier and of the sizes, and the guards.
- `docs/commands.md` The section of `context`: the rule, the note line and the key.
- `docs/glossary.md` The term "tier change".

## Order

The responsible agent of t1 is `test-engineer`, of t2 and t3 `context-engineer`, of t4 `context-engineer` with `docs-editor`, and of t5 `release-engineer`.

- [x] t1: Write the tests that fail before the fix: a path in `Files` of a started change, a path that a delta line names, a folder and a glob in `Files`, the sizes at 4,000, 8,000 and 20,000 with 1 and 3 changes, `--json`, and the guards (a request with a document target, a request with `--query` and a path that no change names keep their bytes). Files: `tests/context_change.rs`. Verify: the new tests fail on the base and the guards pass. Hours: 5.
- [x] t2: Match a path to a started change by the match of SD913, and by a valid line of the delta. Files: `src/context.rs`, `src/main.rs`. Verify: the match tests pass. Hours: 5.
- [x] t3: Build the tier `change` with its cap, its order, the note line and the key `changes`. Files: `src/context.rs`. Verify: `cargo test --test context_change` passes. Hours: 6.
- [x] t4: Write the rule in the section of `context` and the term in the glossary. Files: `docs/commands.md`, `docs/glossary.md`. Verify: `pre-commit run --all-files`. Hours: 2.
- [x] t5: Run the retrieval benchmark on the synthetic corpora `medium` and `large` at 4,000, 8,000 and 12,000 with a release build of the base and a release build of the change: the numbers must be equal, because the tasks have document targets. The numbers go in the pull request and the report. Files: none. Verify: the commands of the `Proof` section. Hours: 2.
- [ ] t6: Run the independent check and the acceptance pass, and finish the change. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish path-of-change --dry-run`. Hours: 2.

## Risks

- `src/context.rs` is large. The change adds code and does not move code.
- The tier lowers the room of the other sections while a change names the path. The ADR states it, and the sizes test covers it.
- Several changes are ordered by slug, so the third of 3 changes can get only the note at 8,000.

## Proof

Each test fails before the fix, unless it says "guard". The new tests are in `tests/context_change.rs`.

- `context --path src/x.rs` where the plan of a started change lists `src/x.rs` under `Files`: the output has the note, the spec with its delta, the plan and the intent in the tier `change`, and `--json` has `changes`. Before: none of them.
- A path that a valid delta line names: the same.
- At 4,000, 8,000 and 20,000 with 1 and with 3 changes, the output stays inside the budget and the tier uses at most a half of it.
- Guards: a request with a document target, a request with `--query`, a path that no started change names, and a change with a draft intent give the bytes of the base.

The retrieval benchmark: the numbers of `medium` and `large` at 4,000, 8,000 and 12,000 are equal with the base build and with the change build.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result accepted.
