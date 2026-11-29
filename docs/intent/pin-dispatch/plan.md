---
status: approved
---
# A command on a tree with an older pin runs the binary of the pin: plan

## Files

- `src/main.rs` The dispatch before the command, and the exit of the child process.
- `src/config.rs` The folder of the versions, and the new line of the message of exit code 3.
- `src/repo.rs` The tree binary, and the pin of the index for `--staged`.
- `tests/pin_dispatch.rs` The tests of the dispatch.
- `tests/common/mod.rs` The shared helper sets `SPEC_DNA_VERSIONS` to a folder that does not exist, so no test reads the folder of the person.
- `docs/quickstart.md` The new section "Keep 2 versions", and a link from "Upgrade".
- `docs/commands.md` The rows of exit code 3.
- `docs/config.md` The row of the key `spec-dna`.
- `docs/troubleshooting.md` The section "The pin and the binary have different versions".
- `docs/glossary.md` The term "binary of the pin".
- `docs/design/0.8.2.md` The install steps of D104 (the sum check comes before the install).

## Order

The responsible agent of t1, t2 and t3 is `core-engineer`, of t4 `docs-editor`, and of t1 the tests are by `test-engineer`.

- [x] t1: Write the unit test of the conditions and the tests of the dispatch that fail before the fix, with the guards. Each test sets `SPEC_DNA_VERSIONS` to an empty temporary folder. Files: `src/config.rs`, `tests/pin_dispatch.rs`. Verify: `cargo test --test pin_dispatch` fails in the new tests and passes in the guards. Hours: 4.
- [x] t2: Add the dispatch: the conditions of D104, the folder of the versions, the line on stderr, `exec` on Unix and the wait on Windows, and `SPEC_DNA_DISPATCHED`. Files: `src/main.rs`, `src/config.rs`, `src/repo.rs`. Verify: `cargo test --test pin_dispatch` passes. Hours: 6.
- [x] t3: Add the line to the message of exit code 3 for an older pin of the minor line. Files: `src/config.rs`. Verify: the unit tests of the message pass. Hours: 1.
- [x] t4: Write the section "Keep 2 versions" with the install steps, and the other reference pages. Files: `docs/quickstart.md`, `docs/commands.md`, `docs/config.md`, `docs/troubleshooting.md`, `docs/glossary.md`. Verify: `pre-commit run --all-files`. Hours: 3.
- [x] t5: Prove the dispatch with the real binary of 0.8.1 under a `SPEC_DNA_VERSIONS` of the lab. Install nothing in the data folder of the person. Files: none. Verify: the commands of the `Proof` section. Hours: 2.
- [ ] t6: Run the independent check and the acceptance pass, and finish the change. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish pin-dispatch --dry-run`. Hours: 2.

## Risks

- `src/main.rs` is large. The dispatch runs before the commands and adds code only at the start of `main`.
- `exec` replaces the process on Unix, so no destructor runs. The dispatch holds no open resource at that point.
- An installed file that is not the release of its pin runs with the rights of the person. The docs state that the install step compares the sum.

## Proof

Each test fails before the fix, unless it says "guard". The new tests are in `tests/pin_dispatch.rs`.

- A script in the folder of the older pin prints its arguments and `$SPEC_DNA_DISPATCHED` and exits with 7. In a repository that pins the older pin, `spec-dna check --json` exits with 7, its stdout has the arguments, and its stderr has the line. Before: exit code 3.
- `check --staged` where the index pins the older pin and the working tree pins the binary: the script runs.
- Guards: `upgrade` runs no script; a newer pin, a pin of another minor line, a tree binary, a pin that is not 3 numbers, and a binary whose canonical path is in `SPEC_DNA_DISPATCHED` run no script; a path in the variable that is not the binary lets the script run; no file gives exit code 3 with the new line.
- The proof of the lab: the real binary of 0.8.1 in a `SPEC_DNA_VERSIONS` of the lab, a repository that pins 0.8.1, and the binary of this tree. `check` prints the line and gives the output and the exit code of 0.8.1.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result accepted.
