---
status: approved
---
# A cheap check before a merge: plan

## Files

- `src/system.rs` The comparison with `<rev>` and the skip in `check`.
- `src/git.rs` The modes of the entries of a commit, for the links and the executable bit.
- `src/main.rs` The option `--base` of `system build --check`, the help text and the output.
- `docs/commands.md` The option `--base`.
- `docs/guides/system-model.md` The section of CI: the cheap check, what it assumes, its time.
- `CHANGELOG.md` The lines of the change.
- `tests/system_check_base.rs` The tests of the rules (a new file).
- `tests/system_tracked.rs` The tests of the options of `--check`, if the list of options changes their text.
- `docs/adr/0065-a-stable-export-and-a-cheap-check.md` The decision, accepted before this change.

## Order

- [x] t1: Write the tests of rules 1 to 6, with a fake LikeC4 that logs each start. Files: `tests/system_check_base.rs`. Verify: `cargo test --test system_check_base` fails before t2.
- [x] t2: Add the comparison and the skip, and the option. Files: `src/system.rs`, `src/git.rs`, `src/main.rs`, `tests/system_tracked.rs`. Verify: `cargo test --test system_check_base` and `cargo test --test system_tracked` pass.
- [x] t3: Measure the time of a skip and of a whole check with the real LikeC4 1.62.0 on this repository, and write the pages, the lines of the changelog and the row of the owner. Files: `docs/commands.md`, `docs/guides/system-model.md`, `CHANGELOG.md`. Verify: `cargo test --test reference` passes.
- [ ] t4: Run the acceptance pass: `spec-dna next system-check-base` prints the prompt of `spec-dna accept system-check-base`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`.

## Risks

- A skip that passes an export that LikeC4 would reject. The skip needs all 5 items equal, and it assumes that the base passed the whole check.
- A compare that reads the working tree as the stamp does, so an ignored source counts as in the stamp.

## Proof

- `cargo test --test system_check_base` passes, with the fake LikeC4: a skip starts no program, and each edit of an item starts it.
- One test with the real LikeC4 1.62.0: a skip and a whole check on the same tree give exit code 0, and a hand edit of the export with a new stamp gives exit code 1.
- 20 trees give the same output of `check`, `status` and `context` with 0.12.1 and with this build.
