---
status: approved
---
# Four findings of `transcript --cost`: work before the first change, a verifier in the wrong change, an advisor call counted twice, and a follow-up record with no agent: plan

## Files

- `src/transcript.rs` The assignment of the episodes (rules 1 to 3) and the count of the calls of the advisor.
- `src/main.rs` The ties of the sessions of the records, with the follow-up entries.
- `src/record.rs` The text that names the value of `agent` of a follow-up, where it needs a change.
- `tests/cli.rs` The tests of the cost of a change.
- `tests/fixtures/transcripts-cost/**` The synthetic sessions of the 3 new shapes.
- `docs/transcript.md` The rules of the assignment and of the count of the advisor.
- `docs/commands.md` The sentence about `agent` of a follow-up.
- `CHANGELOG.md` The lines of the section 0.8.2.

## Order

The responsible agent of t1 is `test-engineer`, of t2 and t3 `transcript-engineer`, and of t4 `docs-editor`.

- [x] t1: Write the tests that fail before the fix: work before the first change in a session of an acceptor, a verifier of A in a session of an acceptor of B, a block and an entry on 2 message ids, and a follow-up entry that ties its session. Files: `tests/cli.rs`, `tests/fixtures/transcripts-cost/**`. Verify: each new test fails on the base and each guard passes. Hours: 4.
- [x] t2: Change the assignment: rule 3 starts at the first episode that has a change, and the inheritance wins over rule 3. Files: `src/transcript.rs`, `tests/cli.rs`. Verify: `cargo test --test cli transcript` passes. Hours: 4.
- [x] t3: Count the calls of the advisor per session, and tie the follow-up entries. Files: `src/transcript.rs`, `src/main.rs`. Verify: `cargo test --test cli transcript` passes. Hours: 3.
- [x] t4: Write the rules and the CHANGELOG lines. Files: `docs/transcript.md`, `docs/commands.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files`. Hours: 2.
- [x] t5: Run the independent check and the acceptance pass, and finish the change. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish transcript-cost --dry-run`. Hours: 2.

## Risks

- The change moves cost between changes, so a report that a team has now can show other figures. The CHANGELOG says so.
- The guard test for 1 block and 1 entry on one id must keep `for 4 requests`.

## Proof

Each test fails before the fix, unless it says "guard".

- A session with research, then `new intent feature-a`, and an acceptor of `feature-a` by a record: the research is `unassigned`. Before: it is in `feature-a`.
- A checker subagent of A in a session whose acceptor record names B: its cost is in A. Before: it is in B.
- A session with 2 advisor blocks and 2 entries on other message ids gives `advisor: 2 calls` and no charge of the lower limit on top of the entries. Before: `4 calls`.
- A session with 2 requests, each with 1 block and 1 entry on the same id, gives `for 4 requests` and `advisor: 2 calls` (guard).
- A follow-up entry with a session ties that session to its change.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result accepted.
