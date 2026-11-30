---
status: approved
---
# Leftovers of a real project on 0.8.1: the spell-check note, the wording of `next` and `finish`, `context` for a new file, the note of `Proof`, and the ways out of SD649 and SD646: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. It changes these rules:

Rule 1: Spell check. The documented ignore pattern of `typos` is `(?:h:|@|tree = "|brief = ")[0-9a-f]{16}\b` or a pattern that the unit test of the note proves to cover each line form of the files that spec-dna writes. The guard text of `detect.rs` changes, so a project that has the old pattern gets the note again. The agent file of the acceptor says that the acceptor never skips a hook to commit its record, and that a failed hook is a stop for the owner. The text in `src/harness.rs` is the source: `acceptor.md` is generated again, and `docs/evals.md` gets the third exception of the freeze. The text of the brief that `accept --brief` prints stays as it is: a change of one byte needs a new `BRIEF_FORMAT`, a contract change that the owner has not ordered.
Rule 2: Wording. The hint of `next` at the step Deploy, the text of `finish` and the pages of the docs say that the result of `finish` goes in the pull request of the code or in its own pull request. The step 3 of the harness text keeps its wording.
Rule 3: Target. A positional target of `context` that is no document, no section and no file on the disk is a code path when it has a `/` or a file extension, has no `#`, and no document id matches it. The output equals the output of `--path` for the same text. A word with no `/` and no extension still gives the error "names no document, section or tracked file". A target with no extension whose first folder is the first folder of a document id is a mistyped id, and it gives the same error (exit code 5).
Rule 4: Note of `Proof`. The note of `next` that a test of `Proof` is outside `Files` runs only when the file of the test does not exist in the tree of `HEAD`, or the branch has a change of it. A test file that exists and that the branch does not change gives no note.
Rule 5: Ways out. The message of SD649 names the 2 ways: an active requirement in its area, and `SD649 = "off"` under `[rules]` for the project. The message of SD646 names, for a layer that `rolls-up` already names, the move of the source into a folder of its area (`spec-dna mv`). SD649 for a summary whose area has a source at the root of its layer names that file and the move. `docs/types.md` and `docs/guides/first-summary.md` give each way.

## Interfaces

- None: no interface document describes these commands. `docs/commands.md`, `docs/diagnostics.md`, `docs/init.md`, `docs/harness.md` and `docs/types.md` give the rules.

## Decisions

- [[adr/0028-roll-up-and-summaries]]

## Concerns

- [x] Rule 4 reverses part of D93 of the design of 0.8.1: the note ran for each `Proof` test outside `Files`. The design says that the note is not a code. Resolved by the plan: the test `next_notes_a_proof_test_outside_files` keeps a row for a new test file, and a new row asserts no note for an existing file that the branch does not change.
- [x] A change of the text of the acceptor changes the frozen hash of the file that `check` compares (SD501, SD502). Resolved by the plan: the template and the golden files change together, and `acceptor.md` of this repository is generated again.
- [x] Rule 5 changes the text of 2 codes and no behavior. Resolved by the plan: the tests that pin the messages (`rollup_checks.rs`, including the `ends_with` of SD646) change in the same commit.

## Open questions

- [x] None. A per-summary exemption is out of scope: the owner decides it.
