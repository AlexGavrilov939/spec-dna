---
status: approved
---
# A first draft of the system model: adopt --system: plan

## Files

- `src/system_draft.rs` The search of the candidates, the draft and the comments (a new file).
- `src/main.rs` The option `--system` of `adopt`, its help text and its dispatch.
- `.claude/agents/ownership.md` The row of `src/system_draft.rs`.
- `tests/system_draft.rs` The tests of the command, with a gated test of the real LikeC4 (a new file).
- `scripts/system-draft-check.sh` The proof with the real LikeC4 (a new file).
- `.github/workflows/ci.yml` The step that runs the script in the job `Self-check`.
- `docs/commands.md` The section of `adopt --system`.
- `docs/guides/system-model.md` The section "Start with a draft".
- `CHANGELOG.md` The lines of the change.

## Order

- [ ] t1: Write the tests of the candidates, the draft, the names, the comments and the write, and a gated test with the real LikeC4 1.62.0. Files: `tests/system_draft.rs`. Verify: `cargo test --test system_draft` fails before t2.
- [ ] t2: Add the search, the draft and the comments. Files: `src/system_draft.rs`, `.claude/agents/ownership.md`. Verify: `cargo test --test system_draft` passes for the tests of the draft.
- [ ] t3: Add the option `--system`, the write and the output. Files: `src/main.rs`. Verify: `cargo test --test system_draft` passes.
- [ ] t4: Write the script of the proof and its CI step. Files: `scripts/system-draft-check.sh`, `.github/workflows/ci.yml`. Verify: the script passes with the real LikeC4 1.62.0, and `pre-commit run --all-files` passes.
- [ ] t5: Write the section of the command, the section of the guide and the lines of the changelog. Files: `docs/commands.md`, `docs/guides/system-model.md`, `CHANGELOG.md`. Verify: `cargo test --test reference` passes.
- [ ] t6: Run the acceptance pass: `spec-dna next system-draft` prints the prompt of `spec-dna accept system-draft`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- The change can grow past the limit of about 400 lines of `src`. The reading of a compose file is the part to keep small.
- A later LikeC4 can reserve more words. The CI script runs the draft of the pinned version.

## Proof

- `cargo test --test system_draft` passes, and its gated test runs with the real LikeC4 1.62.0.
- The script of the proof passes in CI with the real LikeC4.
- 20 trees give the same output with 0.12.0 and with this build for each command except `adopt --system`.
