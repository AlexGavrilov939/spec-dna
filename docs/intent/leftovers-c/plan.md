---
status: approved
---
# Leftovers of a real project on 0.8.1: the spell-check note, the wording of `next` and `finish`, `context` for a new file, the note of `Proof`, and the ways out of SD649 and SD646: plan

## Files

- `src/init.rs` The text of the typos note.
- `src/upgrade.rs` The call of the note.
- `src/detect.rs` The guard text and the test of the unguarded config.
- `src/record.rs` The text of the brief stays as it is, because `BRIEF_FORMAT` pins it. The change edits no line of this file.
- `src/harness.rs` The body of the acceptor.
- `src/harness_text.rs` The wording of the finish step, where it needs a change.
- `.claude/agents/acceptor.md` The generated agent file of this repository.
- `_typos.toml` The pattern of this repository.
- `src/stage.rs` The hint of the step Deploy and the note of `Proof`.
- `src/main.rs` The text of `finish` and the positional target of `context`.
- `src/context.rs` The resolution of a code path, where the target needs it.
- `src/rollup.rs` The messages of SD649 and SD646, and the reason for a root source.
- `src/diag.rs` The fix texts of SD649 and SD646.
- `tests/cli.rs` The tests of the note, of the target and of the text.
- `tests/upgrade_cli.rs` The tests of the note of `upgrade`.
- `tests/finish.rs` The test of the hint of `finish`.
- `tests/branch_approval.rs` The tests of the note of `Proof`.
- `tests/context_change.rs` The test of a new file as a positional target.
- `tests/rollup_checks.rs` The tests of the messages.
- `tests/harness_roles.rs` The tests of the golden files of the acceptor.
- `tests/golden/harness/**` The golden files of the acceptor.
- `src/git.rs` The test that a file is in the tree of `HEAD` (the note of `Proof`).
- `tests/harness_skills.rs` The comment that names the hash of the acceptor file.
- `tests/upgrade_v070.rs` The guard line of `_typos.toml` that the test writes.
- `docs/evals.md` The hashes of the acceptor file and the third exception of the freeze.
- `docs/init.md` The pattern and the note.
- `docs/commands.md` The text of `finish`, `context` and the note of `Proof`.
- `docs/harness.md` The line for the acceptor.
- `docs/diagnostics.md` SD646, SD649 and the note of `Proof`.
- `docs/types.md` The 2 ways out.
- `docs/guides/first-summary.md` The row of SD649.
- `docs/guides/change.md` The wording of the step `finish`.
- `CONTRIBUTING.md` The line "Commit the result with the code".
- `CHANGELOG.md` The lines of the section 0.8.2.

## Order

The responsible agent of t1 is `test-engineer`, of t2 `init-engineer`, of t3 and t4 `core-engineer`, of t5 `hygiene-engineer`, and of t6 `docs-editor`.

- [x] t1: Write the tests that fail before the fix: the note and the guard for `tree = "` and `brief = "`, the hint text of `next` and `finish`, a new file as a positional target of `context`, no note of `Proof` for an existing unchanged test, and the 2 new messages. Files: `tests/cli.rs`, `tests/upgrade_cli.rs`, `tests/finish.rs`, `tests/context_change.rs`, `tests/branch_approval.rs`, `tests/rollup_checks.rs`. Verify: each new test fails on the base and each guard passes. Hours: 5.
- [x] t2: Change the pattern, the note and the guard, and say in the acceptor text that a hook is never skipped. Files: `src/init.rs`, `src/upgrade.rs`, `src/detect.rs`, `src/record.rs`, `src/harness.rs`, `.claude/agents/acceptor.md`, `_typos.toml`, `tests/golden/harness/**`, `tests/harness_roles.rs`. Verify: `cargo test` passes for these tests, and `spec-dna check --all` reports no SD501 or SD502. Hours: 4.
- [x] t3: Change the wording of `next` and `finish`, and the positional target of `context`. Files: `src/stage.rs`, `src/main.rs`, `src/context.rs`, `src/harness_text.rs`. Verify: `cargo test --test finish --test context_change` passes. Hours: 3.
- [x] t4: Narrow the note of `Proof`. Files: `src/stage.rs`, `tests/branch_approval.rs`. Verify: `cargo test --test branch_approval` passes. Hours: 2.
- [x] t5: Change the messages of SD649 and SD646, and add the reason for a source at the root of its layer. Files: `src/rollup.rs`, `src/diag.rs`, `tests/rollup_checks.rs`. Verify: `cargo test --test rollup_checks` passes. Hours: 3.
- [x] t6: Write the docs and the CHANGELOG lines. Files: `docs/init.md`, `docs/commands.md`, `docs/harness.md`, `docs/diagnostics.md`, `docs/types.md`, `docs/guides/first-summary.md`, `docs/guides/change.md`, `CONTRIBUTING.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files`. Hours: 3.
- [x] t7: Run the independent check and the acceptance pass, and finish the change. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish leftovers-c --dry-run`. Hours: 2.

## Risks

- The generated `acceptor.md` and the golden files must change in one commit, or `check` gives SD501 or SD502.
- The pin of the harness text of 0.8.1 stays frozen (`V071_FINISH_PARTS`): t3 does not edit it.
- Many tests pin the text of SD646 byte for byte. A missed test shows at once in `cargo test`.
- The plan lists many files. A file that the work needs and that is not in the list gives SD913: the plan then gets one more line before the code.

## Proof

Each test fails before the fix, unless it says "guard".

- The note of `init` and `upgrade` names the pattern with `tree = "` and `brief = "`, and a project with the old pattern gets the note. Before: the note names `h:` and `@` only, and the old pattern counts as guarded.
- `acceptor.md` says that the acceptor never skips a hook. Before: no such line.
- `spec-dna next` at the step Deploy does not say "with the code". Before: it does.
- `spec-dna context docs/new-file.md` for a path that does not exist prints the output of `--path docs/new-file.md`. Before: "names no document, section or tracked file".
- A test of `Proof` that exists and that the branch does not change gives no note, and a new test file still gives the note (guard).
- SD649 and SD646 name the way out. Before: SD649 names one way and SD646 gives wrong advice for a layer that `rolls-up` names.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result accepted.
