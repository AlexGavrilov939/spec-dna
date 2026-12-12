---
status: approved
---
# Release 0.9.3: plan

## Files

- `README.md` The row on a deletion by hand, the allowed way under the table, the links to the glossary and the source of the pin file.
- `docs/glossary.md` The terms "document in force" and "started change".
- `src/check.rs` The message of SD205 after a change of `spec-dna.toml`.
- `src/lifecycle.rs` The list of open tasks in the message of SD915.
- `tests/in_force.rs` The test of the SD205 message.
- `tests/lifecycle_finished.rs` The tests of the SD915 message.
- `CHANGELOG.md` The line on the 2 messages and the date of the tag.
- `docs/releases/0.9.3.md` The note on 3 changes of the gate with no acceptance record, and the date of the tag.

## Order

- [x] t1: Correct the front page and add the 2 glossary terms. Files: `README.md`, `docs/glossary.md`. Verify: `cargo test --test readme` and `python3 scripts/site.py links`. Hours: 1.
- [x] t2: Change the 2 messages, with a failing test first. Files: `src/check.rs`, `src/lifecycle.rs`, `tests/in_force.rs`, `tests/lifecycle_finished.rs`. Verify: `cargo test --test in_force --test lifecycle_finished`. Hours: 1.
- [x] t3: Write the release page sentence and the CHANGELOG line, and set the date of the tag. Files: `CHANGELOG.md`, `docs/releases/0.9.3.md`. Verify: `cargo test --test changelog` and `scripts/release-notes.sh 0.9.3`. Hours: 1.
- [x] t4: Run `checker` on the commits since `07337bf6`, prove `upgrade` on projects of 0.9.2, and run the paired benchmark against v0.9.2. Files: none. Verify: the commands of the `Proof` section. Hours: 2.

## Risks

- The CHANGELOG date is the date of the tag. If the tag waits for another day, the date is wrong, and the release is not published until it is right.
- The release is immutable after the publication, so each check comes before the tag.

## Proof

- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
- `upgrade` of the final binary on projects that the 0.9.2 binary wrote: a second run changes nothing.
- The paired benchmark against v0.9.2 gives a median ratio of 1.10 at most for `check`, `status`, `next` and `finish --dry-run`.
- `checker` reports no open high item.
