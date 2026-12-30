---
status: approved
---
# A requirement with a test in a draft document

## Files

- `src/diag.rs` The code SD625 and its fix text.
- `src/config.rs` The profile table: SD625 is off in `lite`, and a warning in `standard` and `strict`.
- `src/evidence.rs` The tagged requirements of a draft document, and the count of each document.
- `src/check.rs` The warning SD625 for each draft document that holds a tagged requirement.
- `src/finish.rs` The note of `finish` for each draft document that got `ADD` lines.
- `src/stage.rs` The names of the draft documents in `status`, in the text and in the JSON.
- `tests/draft_evidence.rs` The tests of SD625, of the note of `finish` and of `status`.
- `tests/proof_debt.rs` The old line of `status` stays, and a line for each document follows it.
- `docs/diagnostics.md` The row and the rules of SD625.
- `docs/profiles.md` The severity of SD625 in each profile.
- `docs/commands.md` The note of `finish`, and the lines of `status`.
- `docs/guides/change.md` The step after `finish` for a draft document.
- `CHANGELOG.md` The line under Unreleased.

## Order

- [x] t1: Add the code SD625 and its profile row. Files: `src/diag.rs`, `src/config.rs`. Verify: `cargo test --test draft_evidence` passes the test of the severity.
- [x] t2: Add the check of SD625. Files: `src/evidence.rs`, `src/check.rs`. Verify: `cargo test --test draft_evidence` passes the tests of `check`.
- [x] t3: Add the note of `finish`. Files: `src/finish.rs`. Verify: `cargo test --test draft_evidence` passes the tests of `finish`, also with `--dry-run`.
- [x] t4: Name the draft documents in `status`. Files: `src/stage.rs`, `tests/proof_debt.rs`. Verify: `cargo test --test proof_debt --test draft_evidence` passes.
- [x] t5: Write the tests. Files: `tests/draft_evidence.rs`. Verify: each test passes, and a test fails with the code of 0.10.3.
- [x] t6: Write the pages of the codes and the commands. Files: `docs/diagnostics.md`, `docs/profiles.md`, `docs/commands.md`. Verify: `pre-commit run --all-files` passes.
- [x] t7: Write the guide and the line of the changelog. Files: `docs/guides/change.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files` passes.

## Risks

- A test of another file counts the codes or pins an output where a draft document holds a tag. The full `cargo test` shows it, and the plan lists the file that needs a change.
- SD625 changes the output of a project with a draft document that holds a `covers:` tag. It is a warning, so it fails no gate. A rule `SD625 = "off"` hides it.
- A status of a document is never changed by `finish`. The note only says what to do.

## Proof

- A tree with a draft document, a change that adds 2 requirements, and a test with 2 tags. `finish` prints the note. `check` gives one SD625, and `check --all` shows it. `status` names the document.
- A random set of at least 300 trees. The output of `check` and `status` of 0.10.3 and of this build differ only in the lines that the change adds.
