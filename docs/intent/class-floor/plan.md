---
status: draft
---
# The class floor and `spec-dna classify`: plan

## Files

- `src/floor.rs` New. The table of rows, the proposal, the moment, the size of a change, the tool-file rule of the rows `watch` and `size`, the rule of an `implements:` that counts, and the reason texts (rules 1 to 8 and 12). Its unit tests hold the exhaustive property test and the history test (rule 25).
- `src/lifecycle.rs` SD917 (`class_too_low`) reads the table: the rows `watch` and `size` with their keys, the message of rule 10 and the causes of rule 12. `MinimumFacts::reason`, `minimum_is_higher_risk` and `minimum_for` keep the 3 rows of 0.8.2.
- `src/diag.rs` The fix of SD917 for a message with a new row, selected by a mark in `Diag::fix`. The fix of the code stays.
- `src/check.rs` SD101 and SD901 read the field `implements` of an intent, as they read `from`.
- `src/approval.rs` The value of `implements` in the intent of the newest approval commit of the branch.
- `src/model.rs` The front matter field `implements` of an intent (`Doc::implements`), and SD302 for a value that is not a string.
- `src/change.rs` The field `implements` of a change.
- `src/config.rs` The keys `[change] large-change` and `[change] watch-paths`, their checks and their messages.
- `schema/spec-dna.schema.json` The 2 keys.
- `src/git.rs` The added and the deleted lines of each path of the diff: `git diff --numstat` with no rename detection, for the working tree and for the index.
- `src/stage.rs` The output of `classify` (text and `--json`), the note of `next`, the field `proposal` of `next --json` and `status --json`, and the token of `status`.
- `src/main.rs` The command `classify`: the arguments, the help text, the dispatch, `command_reads_pin`, the summary of the commands, and the line `mod floor;`.
- `src/harness.rs` The JSON of `.claude/settings.json` without the entries of spec-dna (rule 6).
- `src/init.rs` The text of a hook file without the hook of spec-dna (rule 6). The 2 keys of a new configuration of `standard` and `strict`, the answers keys, the preview, `--reconfigure`, and the note of `lite` (rules 20 and 22).
- `src/detect.rs` The detected list of rule 21, with the scan of the workflow files.
- `src/upgrade.rs` The note of rule 23.
- `tests/class_floor.rs` New. The tests of SD917 and of the rows, the 2 tool-file fixtures of D123, `implements:` and the class for the acceptance.
- `tests/classify_cmd.rs` New. The tests of `classify`, of its golden files, of the note of `next`, of the field `proposal`, of the token of `status`, and the guard of `lite`.
- `tests/change_config.rs` The checks of the 2 keys.
- `tests/init_profiles.rs` The 2 keys of `init` in each profile, the answers keys, `--non-interactive`, `--reconfigure` and the note of `lite`.
- `tests/init_change.rs` The test of the keys of a new table `[change]`: 10 keys in place of 8.
- `tests/upgrade_cli.rs` The note of `upgrade` in `standard` and `strict`, no note in `lite`, and no new key.
- `tests/pin_dispatch.rs` `classify` runs the binary of the pin.
- `tests/fixtures/classify/history.json` New. The 61 rows of the history test (rule 25).
- `tests/golden/classify/layer-delta.txt` New. The text of `classify` where only the row `layer-delta` applies.
- `tests/golden/classify/layer-delta.json` New. The same, with `--json`.
- `tests/golden/classify/layer-diff.txt` New. Only the row `layer-diff`.
- `tests/golden/classify/layer-diff.json` New. The same, with `--json`.
- `tests/golden/classify/path.txt` New. Only the row `path`.
- `tests/golden/classify/path.json` New. The same, with `--json`.
- `tests/golden/classify/watch.txt` New. Only the row `watch`.
- `tests/golden/classify/watch.json` New. The same, with `--json`.
- `tests/golden/classify/size.txt` New. Only the row `size`.
- `tests/golden/classify/size.json` New. The same, with `--json`.
- `tests/golden/classify/owner.txt` New. Only the row `owner`, on a diff with no change.
- `tests/golden/classify/owner.json` New. The same, with `--json`.
- `tests/golden/classify/none.txt` New. No row applies.
- `tests/golden/classify/none.json` New. The same, with `--json`.
- `tests/golden/classify/lite/check.txt` New. The guard of `lite`: `check` on the fixture of `lite`, recorded by the binary of the base.
- `tests/golden/classify/lite/check.json` New. The same, with `--json`.
- `tests/golden/classify/lite/next.txt` New. `next <slug>` on the fixture of `lite`.
- `tests/golden/classify/lite/next.json` New. The same, with `--json`.
- `tests/golden/classify/lite/status.txt` New. `status` on the fixture of `lite`.
- `tests/golden/classify/lite/status.json` New. The same, with `--json`.
- `tests/golden/classify/lite/init-config.toml` New. The `spec-dna.toml` that `init --answers` writes for `profile = "lite"`.
- `docs/adr/0040-the-class-floor-and-classify.md` A dated amendment with the 4 points of the first concern of the spec (rules 6, 7 and 21).
- `.claude/agents/ownership.md` The rows of `src/floor.rs`, `tests/class_floor.rs`, `tests/classify_cmd.rs` and `tests/fixtures/classify/`.
- `.claude/agents/diagnostics-engineer.md` `src/floor.rs` in the list "You own", so that the agent file agrees with the RACI matrix.
- `docs/commands.md` The section `classify`, the summary, the exit codes, the table of the binary of the pin, the note and the field of `next`, the token and the field of `status`, and the note of `upgrade`.
- `docs/diagnostics.md` The row of SD917 and the checks of the change, and the rows of SD101 and SD901.
- `docs/config.md` The 2 keys in the table of keys, in the example of `[change]` and in the text of the table `change`. The minimum class of the acceptance names the 3 rows of 0.8.2.
- `docs/types.md` The field `implements` of an intent.
- `docs/init.md` The 2 keys that `init` writes, the detected list, the answers keys and `--reconfigure`.
- `docs/profiles.md` The 2 keys in the table "What `init` writes for each profile".
- `docs/glossary.md` The new terms "class floor", "proposal", "moment" and `implements`, and the row "class for the acceptance".
- `docs/guides/change.md` The section "Choose the class": `classify` and `implements:`, and the row of SD917.
- `CHANGELOG.md` The lines of the section "Changelog lines" below, under the heading `## 0.9.0 - unreleased`. The change adds the heading if it is absent.

## Order

The responsible agent of t1, t12 and t13 is `test-engineer`, of t2 `architect`, of t3 and t8 `diagnostics-engineer`, of t4, t6 and t9 `core-engineer`, of t5, t7 and t10 `init-engineer`, of t11 `docs-editor`, of t14 `checker`, of t15 `acceptor`, and of t16 `hygiene-engineer`.

- [ ] t1: Write the data file of the history test, from the lab data of the design: the 41 globs of the contract files, and the 61 rows of rule 25 with the slug, the class, the paths, the items of `Files`, the count of files and the count of lines of each row. Copy no other field. Write the guard of `lite` (rule 24): a fixture of `lite` with one `routine` change whose plan names a path of `high-risk-paths`, and the outputs of `check`, `next`, `status` and `init --answers` with `profile = "lite"`. Record its golden files with `UPDATE_GOLDEN=1` and the binary of the base, before any code change. The test masks the version and the commit ids. Files: `tests/fixtures/classify/history.json`, `tests/classify_cmd.rs`, `tests/golden/classify/lite/check.txt`, `tests/golden/classify/lite/check.json`, `tests/golden/classify/lite/next.txt`, `tests/golden/classify/lite/next.json`, `tests/golden/classify/lite/status.txt`, `tests/golden/classify/lite/status.json`, `tests/golden/classify/lite/init-config.toml`. Verify: the data file has 61 rows, 41 `higher-risk` and 20 `routine`. Each path and each item of the file is a path that `git log --all --name-only` of this repository holds, or an item of a plan of this repository (a whitelist, no list of forbidden words). The guard passes on the base. Hours: 2.5.
- [ ] t2: Add the rows of the new files to the RACI matrix and `src/floor.rs` to the agent file of `diagnostics-engineer`, in one commit. Write the dated amendment of ADR 0040 with the 4 points of the first concern of the spec, for the acceptance of the owner. Files: `.claude/agents/ownership.md`, `.claude/agents/diagnostics-engineer.md`, `docs/adr/0040-the-class-floor-and-classify.md`. Verify: `pre-commit run --all-files` passes, and the ADR stays under its hard budget. Hours: 1.
- [ ] t3: Write the tests that fail before the change, in a fixture repository with a base and a branch: SD917 for the rows `watch` and `size` with their keys, and none with no key (guard); the message and the fix of rule 10; the 3 rows of 0.8.2 alone keep the message and the fix of 0.8.2 (guard); a diff with no change gives no SD917 for `watch`, `size` and `owner`; the 2 tool-file fixtures of D123; the rules of `AGENTS.md`, `CLAUDE.md`, `.claude/settings.json`, the hook files and `REVIEW.md` (rule 6); `implements:` with each cause of rule 12, with an approval commit after the line, with `approval = "base"`, and on a row of 0.8.2; SD101 for an id that names no document; a change below the proposal of the row `watch` needs no acceptance record (guard). Files: `tests/class_floor.rs`. Verify: each new test fails on the base, and each guard passes. Hours: 4.
- [ ] t4: Write the tests that fail before the change: `classify` with each form and each exit code, the policy `none`, `lite`, 2 changes in one diff, a change that the diff deletes, and the help text; the golden files of the 7 cases of rule 15 and rule 16; the note of `next` (its place, its 300 bytes, the part on `implements:`); the field `proposal` of `next --json` and `status --json`; the token of `status`; the checks and the messages of the 2 keys; `classify` and the binary of the pin. Files: `tests/classify_cmd.rs`, `tests/change_config.rs`, `tests/pin_dispatch.rs`. Verify: each new test fails on the base. Hours: 3.
- [ ] t5: Write the tests that fail before the change: the 2 keys of a new configuration of `standard` and `strict` with the detected list of rule 21, none in `lite`, the answers keys and their errors, `--non-interactive`, `--reconfigure` with and without the keys, and the note of `lite`; the note of `upgrade` in `standard` and `strict`, none in `lite`, and no new key. Files: `tests/init_profiles.rs`, `tests/init_change.rs`, `tests/upgrade_cli.rs`. Verify: each new test fails on the base. Hours: 2.
- [ ] t6: Add the 2 keys, the field `implements` and the line counts of the diff. Files: `src/config.rs`, `schema/spec-dna.schema.json`, `src/model.rs`, `src/change.rs`, `src/git.rs`. Verify: `cargo test --test change_config` passes, and `cargo test --bin spec-dna config::` and `cargo test --bin spec-dna model::` pass. Hours: 3.
- [ ] t7: Add the texts without the part of spec-dna for `.claude/settings.json` and the hook files, and the detected list of rule 21. Files: `src/harness.rs`, `src/init.rs`, `src/detect.rs`. Verify: `cargo test --bin spec-dna harness::`, `cargo test --bin spec-dna init::` and `cargo test --bin spec-dna detect::` pass. A tree with `tests/fixtures/runners/jest/project/jest.config.js` and no root file of rule 21 gives an empty list. Hours: 2.
- [ ] t8: Add the table in `src/floor.rs`, with the exhaustive property test over each combination of the facts and the history test. SD917 reads the table, `Diag::fix` selects the fix of rule 10, SD101 and SD901 read `implements`, and the walk of the branch gives the value of the newest approval commit. Files: `src/floor.rs`, `src/lifecycle.rs`, `src/diag.rs`, `src/check.rs`, `src/approval.rs`, `src/main.rs`. Verify: `cargo test --test class_floor`, `cargo test --bin spec-dna floor::`, `cargo test --test lifecycle_base`, `cargo test --test acceptance_need` and `cargo test --test branch_approval` pass. Hours: 7.
- [ ] t9: Add the command `classify`, the note of `next`, the field `proposal` and the token of `status`. Record the 14 golden files of the rows with `UPDATE_GOLDEN=1`, and read each one. Files: `src/stage.rs`, `src/main.rs`, `tests/golden/classify/layer-delta.txt`, `tests/golden/classify/layer-delta.json`, `tests/golden/classify/layer-diff.txt`, `tests/golden/classify/layer-diff.json`, `tests/golden/classify/path.txt`, `tests/golden/classify/path.json`, `tests/golden/classify/watch.txt`, `tests/golden/classify/watch.json`, `tests/golden/classify/size.txt`, `tests/golden/classify/size.json`, `tests/golden/classify/owner.txt`, `tests/golden/classify/owner.json`, `tests/golden/classify/none.txt`, `tests/golden/classify/none.json`. Verify: `cargo test --test classify_cmd`, `cargo test --test pin_dispatch`, `cargo test --test lifecycle_commands` and `cargo test --test accept_next` pass. Hours: 5.
- [ ] t10: Write the 2 keys in `init`, the answers keys, the note of `lite`, and the note of `upgrade`. Files: `src/init.rs`, `src/upgrade.rs`. Verify: `cargo test --test init_profiles`, `cargo test --test init_change`, `cargo test --test upgrade_cli` and `cargo test --test examples` pass, with no edit of a page of `examples/`. Hours: 3.
- [ ] t11: Write the docs pages, the glossary rows and the CHANGELOG lines. Files: `docs/commands.md`, `docs/diagnostics.md`, `docs/config.md`, `docs/types.md`, `docs/init.md`, `docs/profiles.md`, `docs/glossary.md`, `docs/guides/change.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files` passes, and `cargo run --quiet -- check` gives no new error. Hours: 4.
- [ ] t12: Run the whole suite and the guard of `lite`. Files: none. Verify: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, and `git diff <commit of t1> -- tests/golden/classify/lite/` is empty. Hours: 1.
- [ ] t13: Run the tree binary of the branch over the history of this repository, and write the report in the lab folder of the session, not in the repository. For a row whose finish commit holds the code, use a temporary worktree at the finish commit and `classify --base <finish commit>^ --json`. For another row, use a worktree at the first parent of the finish commit and `classify <slug> --base <the first parent of the commit that added the folder> --json`. Put each of the 4 configurations of rule 25 in the `spec-dna.toml` of the worktree, with `git update-index --skip-worktree spec-dna.toml`, so the file is no path of the diff. Files: none: the report is `/private/var/www/spec-dna-lab/session-44/classify-history.md`. Verify: for each configuration, the report gives the counts of the binary next to the counts of the design (41; 36 and 4; 0 and 19; 30 and 4; 27 and 5), how often the proposal matched the class, how often an author would give a reason (a `routine` change below its proposal), and how many of these can name an accepted decision in `implements:`. Each row whose proposal differs from the history test has one line with the cause. Hours: 3.
- [ ] t14: Run the independent check of the finished work. Files: none. Verify: `checker` reports no open blocker. Hours: 1.5.
- [ ] t15: Run the acceptance pass. Files: none: the acceptor commits `acceptance.toml` alone. Verify: `spec-dna next class-floor` shows the item of the record as done, and the record has the result `accepted`. Hours: 1.
- [ ] t16: Finish the change in a pull request after the merge of the code. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish class-floor --dry-run`. Hours: 0.5.

## Risks

- The slice `carry-fixes` edits the same files: `src/stage.rs` (D132), `src/main.rs` (the warning of D134), `src/config.rs` (D136), `src/init.rs` and `src/upgrade.rs` (D133 and the 2 small points), the sections `next` and `status` of `docs/commands.md`, and the heading `## 0.9.0 - unreleased` of `CHANGELOG.md`. The functions differ. Merge one slice, then rebase the other. The slice that merges second keeps one heading.
- The slice `agents-skills` adds the 12 paths of `.agents/skills/` to the list of rule 6, so it starts after this slice merges.
- SD917 of 0.8.2 has tests in `tests/lifecycle_base.rs` and `tests/acceptance_need.rs`. They must pass with no edit, because the 3 rows keep their messages byte for byte.
- `status` computes a proposal for each change. The line counts of the diff and the base texts of the 5 merge files run only when a key needs them, and `status` reads the line counts once for all changes.
- `examples/` shows the output of `init`, `next` and `status` in `standard`. Its projects have no file of rule 21 and no large change, so the pages do not change. `tests/examples.rs` guards this.
- The guard of `lite` records its golden files with the binary of the base. Its fixture has none of the cases of the fixes of `carry-fixes` (a completed change, an old pin, a root `.`), so the fixes do not change its golden files.
- The history test fits 61 changes of one repository. It is a guard against a regression, not a proof that the table is general (ADR 0040).
- The upgrade note of rule 23 shows for almost each current project of `standard` and `strict`. The spec names it as a concern for the owner.
- SD912: `max-started` is 3. The intent of `0-9-0-design`, this change and the other slices of part A can be started together. The design asks for the `finish` of `0-9-0-design` before the first slice starts.
- ADR 0040 has about 5,700 characters of room under the hard budget of 14,000. The amendment is short.

## Proof

Each test fails before the change, unless it says "guard". "Before" is the binary of the base.

- Rules 3, 9 and 10: a `routine` change that edits `CONTRIBUTING.md`, with `watch-paths = ["CONTRIBUTING.md"]`: `check` gives the warning SD917 with the message of rule 10 in `standard`, and an error in `strict`. Before: exit code 3, because the key is unknown. With no key: no SD917 (guard).
- Rule 4: a change of 3 files and 12 lines with `large-change = { files = 2, lines = 1000 }`: SD917 names `3 files and 12 lines`. A binary file adds 0 lines.
- Rule 2: a `routine` change on a path of `high-risk-paths`: SD917 has the message and the fix of 0.8.2, and `check --json` gives the same object as before (guard). The change needs an acceptance record, as before (guard).
- Rules 5, 9 and Q26: a diff with no change that edits a watched file, a large diff and a path of `[owners]`: no SD917 (guard). `classify` shows the rows `watch`, `size` and `owner` in `diff`.
- Rule 6: an `upgrade` commit that changes only the generated line of `AGENTS.md` gives no SD917 with `AGENTS.md` in `watch-paths`, for one `routine` change and for a diff with no change. With `AGENTS.md` in `high-risk-paths`, it gives SD917 as before (guard). An edit of the own text of `AGENTS.md` gives SD917.
- Rules 11 and 12: `implements:` that names an ADR with the status `accepted` in the base, with an approval commit of the intent after the line: no SD917 for the row `watch`. With no approval commit after the line, with an ADR that is `proposed`, or on a path of `high-risk-paths`: SD917 stays and names the cause. An id that names no document gives SD101.
- Rules 2 and 3: a change below the proposal of the row `watch` only needs no acceptance record, and `next` shows no item of the record (guard).
- Rules 14 to 16: `classify` prints the 14 golden files. A slug with no folder exits with 5, `--base nothing` with 3, an unknown option with 2. The policy `none` prints the note and exits with 0. Before: exit code 2, unknown command.
- Rules 17 to 19: `next` prints the note as its third line, in at most 300 bytes. `next --json` and `status --json` have `proposal`, and `status` has the token. With a valid `implements:`: no note and no token, and the JSON names the id.
- Rule 13: `large-change = { files = 0, lines = 10 }`, `large-change = 100` and `watch-paths = ["/abs"]` give exit code 3 with the messages of rule 13.
- Rules 20 to 22: `init --answers` with `profile = "standard"` and with `profile = "strict"` writes both keys, and `init --non-interactive` writes them for the default profile. In a repository with `.github/workflows/test.yml` that runs `pytest`, `CONTRIBUTING.md` and `tests/fixtures/x/jest.config.js`, the list is the first 2 paths. `lite` writes neither key. `--reconfigure` adds none. An answers key replaces the list, and in `lite` it gives the note.
- Rule 23: `upgrade` of a project of `standard` with `CONTRIBUTING.md` and no `watch-paths` prints the note and adds no key. A project of `lite` gets no note.
- Rule 24: the guard of `lite` gives its golden files of the base (guard).
- Rule 25: `cargo test --bin spec-dna floor::` holds the counts of rule 25. The property test holds that the proposal is never below the minimum of the 3 rows of 0.8.2, and that `implements:` never removes a finding of these rows.
- The report of t13 gives the counts of the real binary next to the counts of the design.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result `accepted`.

## Changelog lines

Under `## 0.9.0 - unreleased`, in `### Added`:

- `spec-dna classify [<slug>] [--base <rev>] [--json]` prints a proposal of the class of a change, its moment and its reasons. It writes nothing, and it never exits with 1 (ADR 0040).
- `[change] large-change = { files = <n>, lines = <n> }` and `[change] watch-paths` turn on the rows `size` and `watch` of the class floor. `init` writes `{ files = 100, lines = 10000 }` and the detected test gates and rule files in a new configuration of `standard` and `strict`. The answers keys are `change-large-change` and `change-watch-paths`.
- The field `implements:` of an intent names an accepted decision. It lifts SD917 for the rows `watch` and `size` only.
- `next` prints a note for a change below its proposal. `next --json` and `status --json` have the field `proposal`, and `status` has the token `proposal <class>`. `lite` shows none of them.

In `### Changed`:

- SD917 reads one table of rows. With a new key, a `routine` change below the proposal of the row `watch` or `size` gets SD917 with a new message. With no new key, SD917 gives the findings and the messages of 0.8.2.
- `upgrade` adds no key. For `standard` and `strict`, it prints one note that names the test gates and the rule files that no glob of `watch-paths` or `high-risk-paths` matches.
