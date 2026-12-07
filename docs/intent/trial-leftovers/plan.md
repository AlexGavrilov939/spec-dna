---
status: approved
---
# The leftovers of trial A on 0.9.0: plan

## Files

- `src/tree.rs` The document path of rule 1 and the reader of the entries of a record (rule 3).
- `src/record.rs` The rule of SD928 for `paths` (rule 5), with the predicate of rule 1 in `Expect`, and its unit tests.
- `src/accept.rs` Steps 3 and 4 of `paths`, the documents that `finish` writes (rule 2), the hash of rule 3 and the refusal of rule 4.
- `src/acceptance.rs` The reader of rule 3 in `stale_reasons` and in the follow-up chain (rule 6), the predicate of rule 1 in `read_record`, and the mark of the SD935 message of rule 8.
- `src/main.rs` In `check`: the count of the archive files of rule 8 and the note.
- `src/report.rs` The 2 messages of rule 9.
- `tests/common/mod.rs` The helper `full_clone`.
- `tests/accept_cmd.rs` The tests of rules 1 to 5 and 7.
- `tests/acceptance_checks.rs` The tests of rule 6, of the flow of `finish`, and of rule 8 with a fresh clone.
- `tests/evidence_reports.rs` The tests of rule 9.
- `docs/adr/0032-acceptance-in-one-pass.md` The amendment of 2026-12-07 (rules 1 to 7).
- `docs/commands.md` The sections `accept` (`paths` and `tree`) and `check` (the note of rule 8).
- `docs/diagnostics.md` SD928 and SD929 for a record of documents, and the limits of an old base.
- `docs/troubleshooting.md` A clone that reports errors in `.spec-dna/accepted/`.
- `docs/guides/change.md` The 2 cases of rule 11, and the message of rule 9.
- `CHANGELOG.md` Rule 10 and the lines of task t13.

## Order

The rules are the rules of [the spec](spec.md). The owner accepts the amendment of ADR 0032 before task t3. The first task of each fix writes the tests that fail on the base `d0b435db`. `R:` names the responsible agent of each task. `test-engineer` is C for each test task.

- [x] t0: Write the amendment of 2026-12-07 of ADR 0032 (rules 1 to 7), and get the decision of the owner on it (Q3). The design wrote the text. R: `architect`. Files: `docs/adr/0032-acceptance-in-one-pass.md`. Verify: the owner accepts the amendment, and `spec-dna check` gives no error for the file. Hours: 0.5.
- [x] t1: Add the helper `full_clone(src, dst)` to the shared fixtures: a clone through a plain path, with the whole history, as `git clone <path>` makes it. R: `test-engineer`. Files: `tests/common/mod.rs`. Verify: `cargo test --test acceptance_checks --test common_helpers` passes. Hours: 0.5.
- [x] t2: Write the tests of rules 1 to 5 and 7 that fail on the base. A `higher-risk` change has tasks with `Files: docs/guides/setup.md` only, and a commit edits that file. `accept --brief` lists `docs/guides/setup.md` under `=== paths ===` (before: `none`), and `tree` is the hash of its entry. The skeleton of `accept` has the same `paths` and `tree`. `accept` refuses an uncommitted edit of the file with exit code 1. A unit test of `record::validate`: a record with a code path and a document path gives the message of rule 5. Guards: a change of code keeps `paths`, `tree` and the hash of the brief of 0.9.0. A change with code and documents lists the code only. A delta line that writes a document that a glob of `Files` matches, a roll-up document and a generated index stay out of `paths`. R: `core-engineer`. Files: `tests/accept_cmd.rs`, `src/record.rs`. Verify: `cargo test --test accept_cmd` and `cargo test --bin spec-dna record::` fail in the new tests only. Hours: 2.
- [x] t3: Add the document path of rule 1, the reader of the entries of rule 3, steps 3 and 4 of rule 2 with the documents that `finish` writes, the refusal of rule 4, and the rule of SD928 of rule 5. Leave `tree::is_code_path` and `tree::entries_of` as they are. R: `core-engineer`, with `diagnostics-engineer` as C for the rule of SD928. Files: `src/tree.rs`, `src/record.rs`, `src/accept.rs`. Verify: `cargo test --test accept_cmd --test accept_followup --test accept_stop --test evidence_reports` and `cargo test --bin spec-dna -- record:: tree::` pass. Hours: 4.
- [x] t4: Write the tests of rule 6 and of the flow that fail on the base. A change of documents only: the filled record passes `check` with no SD928, `finish` passes step 5 and writes the archive file, and `check` after the commit of `finish` gives no SD928 and no SD929. A commit that edits the listed document after the record gives SD929, before `finish` on the folder record, and after `finish` on the archive file. A spec has a line `ADD` into a requirements document that the glob `docs/requirements/**` of `Files` matches, and a generated index under the glob lists a new document: `accept`, `finish` and `check` give no SD929. Guards: an edit of a document of `scope` that `paths` does not list gives no SD929. A code path that the diff gets after a record of documents gives SD929. R: `diagnostics-engineer`. Files: `tests/acceptance_checks.rs`. Verify: `cargo test --test acceptance_checks` fails in the new tests only. Hours: 2.
- [x] t5: Read the entries of rule 3 in `stale_reasons` and in the 2 hashes of the follow-up chain, and give the predicate of rule 1 to `read_record`. R: `diagnostics-engineer`. Files: `src/acceptance.rs`. Verify: `cargo test --test acceptance_checks --test accept_followup --test accept_stop --test acceptance_need --test owners` passes. Hours: 2.
- [x] t6: Write the fresh-clone tests of rule 8. The source repository has 4 commits on `main`: (1) the base, with `src/valves.py`; (2) the squash commit of the pull request of the plan; (3) the squash commit of the work, from a side branch where the code changes, the acceptor commits the record alone, and the commit of `finish` adds `.spec-dna/accepted/<slug>.toml` with `paths = ["src/valves.py"]`; (4) a commit that edits `src/valves.py`. The branch `rc` is at (4), `main` is back at (1), and `HEAD` of the source is on `main`. `full_clone` makes the clone, and `git checkout --detach origin/rc` runs in it. Test A: `check` in the clone gives SD929 and SD935 on the archive file, and stderr has the note with `1 archive file(s)` and the first 12 characters of (1) (before: no note). Test B: the same with a merge commit (`--no-ff`) in place of the squash commit gives the note (before: no note). Guards: `check --base origin/rc` gives no SD929, no SD935 and no note, and so does `check` after `git remote set-head origin rc`. A fresh clone of the source with `main` at (4) gives no error on the archive file and no note: a plain clone does not make a record stale. A branch commit that writes an archive file by hand and deletes the folder of its change gets SD935. A branch that finishes its own change and then edits a path of `paths` gets SD929 and no note. R: `diagnostics-engineer`. Files: `tests/acceptance_checks.rs`. Verify: `cargo test --test acceptance_checks` fails in tests A and B only. Hours: 3.
- [x] t7: Put a mark constant into the SD935 message for an archive file with no folder record, count these findings in `check`, and print the note of rule 8 after the other notes. R: `diagnostics-engineer`. Files: `src/acceptance.rs`, `src/main.rs`. Verify: `cargo test --test acceptance_checks --test cli` passes, and `tests/golden/check-all.json` does not change. Hours: 1.5.
- [x] t8: Write the tests of rule 9 that fail on the base. With no key `reports`, `evidence run -- true` and `evidence stamp` exit with code 3, and stderr has `grep -q '^reports` and `docs/guides/change.md#turn-the-reports-on-in-2-pull-requests`. R: `diagnostics-engineer`. Files: `tests/evidence_reports.rs`. Verify: `cargo test --test evidence_reports` fails in the new tests only. Hours: 0.5.
- [x] t9: Write the 2 messages of rule 9. R: `diagnostics-engineer`. Files: `src/report.rs`. Verify: `cargo test --test evidence_reports` passes. Hours: 0.5.
- [x] t10: Run the 2 cases of rule 11 in a repository of the scratch folder, with the binary of this tree, and give the commands and their output to `docs-editor`. Case 1: no tests in CI, a `Makefile` target with the guard, pull request 1, then the key alone. `finish` stops at step 5 with no report, and it passes after `make test`. Case 2: a change with an accepted record, started before the key. After the merge of the base with the key, the record stays fresh, and `finish` stops at step 5 until `evidence run`. R: `test-engineer`. Files: none: the run edits no file of the repository. Verify: the output of each command supports each sentence of rule 11. Hours: 1.5.
- [x] t11: Write rules 2 to 7 in the section `accept` of `docs/commands.md` and in the rows of SD928 and SD929 of `docs/diagnostics.md`. Write the note of rule 8 in the section `check`, and in place of "This is a known limit; no check reports it" for an old `origin/HEAD`. Keep a limit for a merge by rebase and a fast-forward merge. R: `docs-editor`, with the facts of `core-engineer` and `diagnostics-engineer`. Files: `docs/commands.md`, `docs/diagnostics.md`. Verify: `pre-commit run --all-files` passes. Hours: 1.5.
- [x] t12: Add the entry of a clone with errors in `.spec-dna/accepted/` to `docs/troubleshooting.md`, with `--base` and `git remote set-head origin <branch>`. Write rule 11 and the message of rule 9 in `docs/guides/change.md`. R: `docs-editor`, with the facts of t10. Files: `docs/troubleshooting.md`, `docs/guides/change.md`. Verify: `pre-commit run --all-files` passes. Hours: 1.
- [x] t13: Correct the 3 lines of rule 10 in the section 0.9.0 of `CHANGELOG.md`, and add the lines below to the section that Q2 names. R: `release-engineer`, with `docs-editor` as C for the language. Files: `CHANGELOG.md`. Verify: `pre-commit run --all-files` passes, and `grep -c 'adds no key\.' CHANGELOG.md` finds no line in the section 0.9.0. Hours: 0.5.
  - Under `### Fixed`:
    - A change of documents only gets a valid acceptance record. When the diff and the history since the plan have no code path in `scope`, `paths` lists the changed documents, and `tree` binds them. An edit of a listed document after the acceptance makes the record stale (SD929). A record of code paths keeps its bytes and its hash.
    - `check` prints a note when an archive file that the diff adds has no folder record in the base or in the commits of the branch, as after a squash merge. The note names the base and the fix: `--base <the tip of the default branch>`, or `git remote set-head origin <branch>`. A clone of a local checkout whose default branch is old gave errors in `.spec-dna/accepted/` with no hint. The errors stay until the base is right.
    - The exit code 3 of `evidence run` and `evidence stamp` with no key `reports` names the guard of a wrapper, such as a CI step or a `make` target.
    - The change guide gives the recipe of the key `reports` for a project that runs its tests on the machine of a person, and for the changes in flight.
  - Under `### Known limits of 0.9.0`:
    - A document that the diff adds or edits after the acceptance, and that `paths` does not list, does not make the record stale.
    - After a merge by rebase or a fast-forward merge, an old `origin/HEAD` gives the false errors of `.spec-dna/accepted/` with no note.
    - A glob of `[owners]` for documents can name a role in the brief of a change of documents, and the need of a role still reads the code paths.
    - A document that many changes edit, such as a CHANGELOG, makes an open record of documents stale when a base commit edits it. Accept again.
- [x] t14: Run the independent check of the finished work with `checker`. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open blocker. Hours: 2.
- [ ] t15: Run the acceptance pass: `spec-dna next trial-leftovers` prints the prompt of the agent `acceptor`, which runs `spec-dna accept trial-leftovers --brief` and commits the record. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`. Hours: 2.
- [ ] t16: Run `spec-dna finish trial-leftovers --dry-run`, read the diff, then run `spec-dna finish trial-leftovers` in a pull request after the merge of the code. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish trial-leftovers --dry-run` passes. Hours: 1.

## Risks

- Rules 2 and 3 change the bytes of the brief of a change of documents. A code record must keep its bytes and its hash: the guards of t2 and t4 run the tests of the brief and of the chain of 0.9.0 with no edit.
- The reader of rule 3 must give the same entry for a code path as `tree::entries_of`. Else each record of code becomes stale. The guards of t2 compare the hash of a code record with its value on the base.
- The documents that `finish` writes come from the delta lines, the roll-up documents and the generated indexes of the head tree. A delta line that names a document that does not exist yet has no path, so it adds no exclusion. Such a document is not in the diff before `finish`. A new kind of write in `finish` needs the same exclusion: a comment at each `Write` of `src/finish.rs` is out of scope, so the guard is the test of t4.
- Rule 8 adds one read of the SD935 messages in `check`. The note costs no git call, and it shows only with the finding.
- The tests of t6 make 2 clones of a small repository each. They add about 1 second to `cargo test --test acceptance_checks`.
- `src/main.rs` and `src/acceptance.rs` are large, and other open slices edit the dispatch of `src/main.rs`. Each task here adds code in one function. Merge one slice, then rebase the other.
- Q1 can change rule 8. If the owner takes the other option, the plan changes before t6, and ADR 0032 gets a second amendment.

## Proof

Each test fails on the base `d0b435db`, unless it says "guard".

- Rules 1 to 5 and 7: `cargo test --test accept_cmd` and `cargo test --bin spec-dna record::`. The brief of a change of documents lists the document under `=== paths ===`. Before: `none` (reproduced on 2026-12-07 in a scratch repository).
- Rule 6 and the flow: `cargo test --test acceptance_checks`. The filled record passes `check` and `finish`. Before: SD928 ``"`paths` is empty, and a task of the plan has `Files:` with a path"`` (reproduced on 2026-12-07).
- Rule 8: `cargo test --test acceptance_checks`. The clone of tests A and B prints the note. Before: SD929 and SD935 with no note. Lab: a clone of a local checkout of this repository whose `master` is 82 commits behind gave 64 errors in `.spec-dna/accepted/` (26 SD929, 27 SD935, 5 SD932, 5 SD934, 1 SD928). After: the same 64 errors and the note. With `--base HEAD` or after `git remote set-head origin <branch>`: 0 errors. A plain clone of a current checkout: 0 errors.
- Rule 9: `cargo test --test evidence_reports`. Before: the message names no guard.
- Rules 10 and 11: the text of `CHANGELOG.md` and `docs/guides/change.md`, and the output of t10.
- Guards of the JSON of 0.9.0: `cargo test --test cli` passes with `tests/golden/check-all.json` byte for byte.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result `accepted`.
