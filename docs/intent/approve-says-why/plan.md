---
status: approved
---
# `approve` says why it made no commit: plan

## Files

- `src/approve.rs` Rules 1 to 6, 8 to 12.
- `src/git.rs` The commit of rule 7, the branch of rules 2, 3, 5 and 12, and the facts of rules 8 and 9.
- `src/main.rs` `--base` for `approve` (rule 4) and the help text.
- `tests/approve_cmd.rs` The tests of the artifacts.
- `tests/branch_approval.rs` The tests of the record.
- `tests/cli.rs` The usage line of `approve`.
- `docs/commands.md` The section `approve` and the table of the exit codes.
- `docs/troubleshooting.md` An approval that makes no commit.

## Order

The rules are the rules of [the spec](spec.md). Each test fails on the base `739024b1`, unless it says "guard". The tests are committed first, in a commit of their own, and then the code. `R:` names the responsible agent of each task.

- [x] t1: Write the tests of rules 2, 5, 6, 7, 8, 9, 10 and 12 for an artifact: a second run gives exit code 1; a detached `HEAD` makes no commit; a hook that prompts shows its prompt; a failing hook with no output gives a reason; a hook that rewrites the file gives exit code 1; a leftover edit of an ended run gets a commit; another edit is refused (guard). R: `core-engineer`. Files: `tests/approve_cmd.rs`. Verify: `cargo test --test approve_cmd` fails in the new tests only.
- [x] t2: Write the tests of rules 3, 4, 5, 8, 9, 10 and 11 for the record: a second run gives exit code 1; with no base and a listed e-mail the run gives exit code 1 and names `--base`; `--base` makes the entry count; a detached `HEAD`, a failing hook and a hook that rewrites the record give no message of success. R: `diagnostics-engineer`. Files: `tests/branch_approval.rs`. Verify: `cargo test --test branch_approval` fails in the new tests only.
- [x] t3: Add the commit of rule 7 and the readers of rules 5, 8 and 9. R: `core-engineer`. Files: `src/git.rs`. Verify: `cargo test --bin spec-dna git::` passes.
- [x] t4: Write rules 1 to 6 and 8 to 12. R: `core-engineer`. Files: `src/approve.rs`, `src/main.rs`, `tests/cli.rs`. Verify: `cargo test --test approve_cmd --test branch_approval --test hook_approvals --test cli` passes.
- [x] t5: Write the section `approve` and the entry of the troubleshooting page. R: `docs-editor`. Files: `docs/commands.md`, `docs/troubleshooting.md`. Verify: `pre-commit run --all-files` passes.
- [x] t6: Run the cases of the lab against the new binary, then the independent check with `checker`. R: `checker`. Files: none: the check edits no file. Verify: no case other than the answer of the hook (k01 to k03) and the stand-in binary of an older pin (p02) gives exit code 0 with no commit, and the report of `checker` has no open blocker.
- [ ] t7: Run the acceptance pass: `spec-dna next approve-says-why` prints the prompt of the agent `acceptor`. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.
- [ ] t8: Run `spec-dna finish approve-says-why --dry-run`, read the diff, then run `spec-dna finish approve-says-why`. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish approve-says-why --dry-run` passes.

## Risks

- Rule 7 sends the output of git to stderr in place of the message of the command. A tool that read the text of git from that message must read stderr as a whole.
- Rule 9 can refuse a commit of a project whose hook edits each file on purpose. Such a commit gave no approval before either.
- The tests of rule 7 need a pseudo-terminal for the input of a hook. They use the stderr of a hook that does not read, so they need none.

## Proof

- `cargo test --test approve_cmd --test branch_approval`.
- The script of the lab, with the binary of the base and with the new binary.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result `accepted`.
