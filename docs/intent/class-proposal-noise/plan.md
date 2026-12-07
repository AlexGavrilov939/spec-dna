---
status: approved
---
# Less noise from the class proposal: plan

## Files

- `docs/adr/0040-the-class-floor-and-classify.md` The amendment of 2026-12-07. The architect wrote it with this plan, and the owner accepts it.
- `src/lifecycle.rs` The changes of the branch (rules 1 to 5), the row `watch` by moment (rule 6), and one function for the note of a replaced base (rule 11).
- `src/floor.rs` The reason of the row `size` (rule 7), and the history test with the new rules (rule 14).
- `src/git.rs` The subjects of the commits of the branch (rule 1), and a `Git` that reads a commit in place of the working tree and `HEAD` (rule 8).
- `src/approval.rs` The walk of the branch to the head of the `Git`, for `implements:` with `--head` (rule 8).
- `src/main.rs` The option `--head` of `classify`, its help text and its usage error; `check` takes the note from the function of rule 11.
- `src/stage.rs` The note of rule 11 in `classify`, `next` and `status`, and the trees and the diff of `--head`.
- `src/detect.rs` The search of rule 12.
- `src/upgrade.rs` The note of `upgrade` with a glob of the list (rule 12).
- `tests/class_floor.rs` The tests of rules 1 to 7, and the guard of rule 4.
- `tests/classify_cmd.rs` The tests of `--head`, of the note, and of the reason of the row `size`.
- `tests/golden/classify/size.txt` The new reason of the row `size`.
- `tests/golden/classify/size.json` The same, with `--json`.
- `tests/init_profiles.rs` The list of rule 12 in a new configuration.
- `tests/upgrade_cli.rs` The note of `upgrade` with the list of rule 12.
- `docs/commands.md` The section `classify` and the note of `upgrade`.
- `docs/config.md` The keys `watch-paths` and `large-change`, and the section "The class floor".
- `docs/diagnostics.md` The rows `watch` and `size` of SD917.
- `docs/init.md` The detected list, and the key by hand (rule 13).
- `docs/glossary.md` The term "change of the branch".
- `docs/guides/change.md` The row `watch` in "Choose the class".
- `CHANGELOG.md` The lines of the section "Changelog lines" below.

## Order

The responsible agent of t1, t20 and t21 is `test-engineer`, of t2, t3, t5, t6, t11, t15 and t16 `diagnostics-engineer`, of t4, t7, t8, t9, t10, t12 and t19 `core-engineer`, of t13, t14 and t17 `init-engineer`, of t18 `docs-editor`, of t22 `checker`, of t23 `acceptor`, and of t24 `hygiene-engineer`. Each task that is not a guard starts with its tests, and each of these tests fails on the base ("before" is the binary of the base). The tests of 0.9.0 in `tests/class_floor.rs` and `tests/classify_cmd.rs` are a guard: they pass after each task with no edit, except the texts of the row `size` that t6 and t7 change.

- [x] t1: Write the guard of rule 4 in a fixture repository with a base and a branch: a `routine` change A whose folder the branch touches, and a started `routine` change B of the base whose `Files` match a path of the diff and a glob of `high-risk-paths`. With `watch-paths` and `large-change` set, SD917 for B has the message of 0.8.2, and `check --json`, SD913, SD905 and the class for the acceptance of A and B are the same as before. Files: `tests/class_floor.rs`. Verify: `cargo test --test class_floor guard_0_8_2` passes on the base. Hours: 1.
- [x] t2: Write the tests of rule 1 (steps 1, 3 and 4), rule 2, rule 3 and rule 5, then make them pass. B with an item `Makefile` in `Files`, an open task, and a diff path that matches a glob of `watch-paths` gets no SD917 and no row when A is a change of the branch. A with B as a neighbour and `large-change = { files = 3, lines = 1000 }` counts each path of the diff, also a path outside its `Files`. With no change of steps 1 and 2, the only matching change with an open task gets the rows, a matching change with no open task does not, and 2 matching changes with open tasks give no change of the branch. 2 changes of the branch each count their folder and their `Files`. A diff with no change of the branch gives no SD917 for `watch` or `size`, and `classify` shows them in the block `diff`. `classify <slug>`, `next` and `status` give no row `watch` or `size` to a change that the diff does not hold. Files: `tests/class_floor.rs`, `src/lifecycle.rs`. Verify: the new tests fail on the base and pass, t1 and the guard of 0.9.0 pass, and `cargo test --test lifecycle_base --test acceptance_need --test branch_approval --test lifecycle_commands` passes. Hours: 3.
- [x] t3: Write the tests of rule 6, then make them pass. A change of the branch at the moment `code` whose plan lists a watched file that the diff does not touch gets no row. The same change at the moment `plan` gets the row. Files: `tests/class_floor.rs`, `src/lifecycle.rs`, `src/floor.rs`. Verify: the new tests fail on the base and pass, and the guard of 0.9.0 passes. Hours: 1.
- [x] t4: Write a unit test, then add the subjects of the commits of `<base>..<tip>` in one git call, with the tip of `Git::branch_tip`. Files: `src/git.rs`. Verify: the new test of `cargo test --bin spec-dna git::` fails on the base and passes. Hours: 0.5.
- [x] t5: Write the tests of rule 1, step 2, then make them pass: a branch that does not touch the folder of the started change `dose-limit` and has the commit `feat: build dose-limit` gives SD917 for a watched path, also when 2 changes with open tasks match; the subjects `dose-limits` and `dose-limit-2` name no change; 2 named changes each hold their `Files`; a `draft` intent is never named; a change of step 1 turns step 2 off. Files: `tests/class_floor.rs`, `src/lifecycle.rs`. Verify: the new tests fail on the base and pass, and the guard of 0.9.0 passes. Hours: 1.5.
- [x] t6: Write the unit test of the reason of rule 7, then change the text, and update the 3 texts of the row `size` in the tests of SD917. Files: `src/floor.rs`, `tests/class_floor.rs`. Verify: the unit test fails on the base and passes, and `cargo test --bin spec-dna floor::` and `cargo test --test class_floor` pass. Hours: 0.5.
- [x] t7: Update the texts of the row `size` in the tests of `classify`, and record the 2 golden files of the row with `UPDATE_GOLDEN=1`. Files: `tests/classify_cmd.rs`, `tests/golden/classify/size.txt`, `tests/golden/classify/size.json`. Verify: `cargo test --test classify_cmd` passes, and the golden files hold the reason of rule 7. Hours: 0.3.
- [x] t8: Move the text of the note of a replaced base into one function of `src/lifecycle.rs`, and make `check` use it. This is a guard: no output changes. Files: `src/lifecycle.rs`, `src/main.rs`. Verify: `cargo test --test lifecycle_base` and each test of the note of `check` pass with no edit. Hours: 0.75.
- [x] t9: Write the tests of rule 11, then make them pass: `classify`, `next` and `status` with an older `--base` print the note of `check`, in the text and in `notes` of the JSON. Files: `tests/classify_cmd.rs`, `src/stage.rs`. Verify: the new tests fail on the base and pass, and `cargo test --test lifecycle_commands` passes. Hours: 1.
- [x] t10: Write the unit tests, then add a `Git` that reads the commit `<rev>` as its head: the paths and the lines of the diff against a base, the text of a file, the renames and the tip of the branch read `<rev>`, and no untracked file counts. List each function that `lifecycle::floors` reaches and that reads `HEAD` or the working tree in a comment of the new constructor. Files: `src/git.rs`. Verify: the new tests of `cargo test --bin spec-dna git::` fail on the base and pass. Hours: 2.
- [x] t11: Write a unit test, then make the walk of the branch read `<base>..<head of the Git>` and read no edit that no commit holds when the head is a commit. Files: `src/approval.rs`. Verify: the new test of `cargo test --bin spec-dna approval::` fails on the base and passes, and `cargo test --test branch_approval` passes. Hours: 1.
- [x] t12: Write the tests of rules 8 to 10, then add `classify --head`. A merge commit with `--base M^1 --head M` and a squash commit with `--base S^ --head S` give the row `size` and the row `watch` of the change of the branch and no row of a neighbour; a working tree that differs from `<rev>` (an edit, an untracked file) changes nothing; the keys of the working tree apply; a pull request that deleted the folder reads with no slug; `--head` with no `--base` exits with 2 and the message of rule 9; `--head nothing` exits with 3; `next --head` exits with 2. Files: `tests/classify_cmd.rs`, `src/main.rs`, `src/stage.rs`. Verify: the new tests fail on the base and pass, and `cargo test --test classify_cmd` passes. Hours: 3.
- [x] t13: Change the unit tests of `detect::watch_paths` to rule 12, then change the search. A runner configuration in `packages/web/`, a nested `AGENTS.md` and a rule folder are in the list; the same names under `tests/fixtures/`, `vendor/` and `dist/` are not; a hook file in a folder is not. Files: `src/detect.rs`. Verify: the changed tests fail on the base and pass with `cargo test --bin spec-dna detect::`. Hours: 1.5.
- [x] t14: Write the tests of rule 12 for `init` and `upgrade`, then make them pass: `init --non-interactive` in a repository with `packages/web/jest.config.ts`, `tests/fixtures/x/jest.config.js`, `.cursor/rules/a.mdc` and `sub/AGENTS.md` writes `[".cursor/rules/**", "packages/web/jest.config.ts", "sub/AGENTS.md"]`, and the note of `upgrade` names the glob. List each fixture project that `init` or `upgrade` reads and whose list changes, such as a nested `CLAUDE.md`. If a golden file changes, stop and add a task for it. Files: `tests/init_profiles.rs`, `tests/upgrade_cli.rs`, `src/upgrade.rs`. Verify: the new tests fail on the base and pass, and `cargo test --test examples` and each `tests/upgrade_*.rs` pass with no edit of `examples/` or of `tests/golden/upgrade/`. Hours: 1.5.
- [x] t15: Write the new counts of rule 14 in the history test first, so that it fails, then read the rows with the same paths as one branch and the row `watch` from the paths only. Files: `src/floor.rs`. Verify: `cargo test --bin spec-dna floor::` fails with the old helper and passes, and the test names each count. Hours: 1.
- [x] t16: Write the rows `watch` and `size` of SD917 in the docs of the codes. Files: `docs/diagnostics.md`. Verify: `pre-commit run --all-files` passes, and `cargo run --quiet -- check` gives no new error. Hours: 0.5.
- [x] t17: Write the detected list of rule 12 and the key by hand of rule 13 in the docs of `init`. Files: `docs/init.md`. Verify: `pre-commit run --all-files` passes, and `cargo run --quiet -- check` gives no new error. Hours: 0.5.
- [x] t18: Write the term "change of the branch" and the row `watch` of the guide, then read each page of t16, t17 and t19 for ASD-STE100. Files: `docs/glossary.md`, `docs/guides/change.md`. Verify: `pre-commit run --all-files` passes, and `cargo run --quiet -- check` gives no new error. Hours: 1.
- [x] t19: Write the section `classify` (rules 1 to 11, with the forms of rule 10) and the note of `upgrade` in the docs of the commands, and the keys and the class floor in the docs of the configuration. Then write the changelog lines in the section that the owner names. Files: `docs/commands.md`, `docs/config.md`, `CHANGELOG.md`. Verify: `pre-commit run --all-files` passes, and `cargo run --quiet -- check` gives no new error. Hours: 2.
- [x] t20: Run the whole suite. Files: none. Verify: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass. Hours: 0.5.
- [x] t21: Repeat the table on the git history of this repository (rule 15), and write the report in the lab folder of the session, not in the repository. In a temporary worktree of the head of this branch, put each of the 4 configurations of the history test in `spec-dna.toml`. For each row of `tests/fixtures/classify/history.json`, run the tree binary `classify --base <C>^1 --head <C> --json`, where `<C>` is the first-parent commit of `master` whose changed paths are the paths of the row. A row with no such commit gets one line with the cause. Run it also on the 5 latest first-parent commits of `master` with the defaults of `init`. Files: none: the report is `/private/var/www/spec-dna-lab/session-45/classify-history.md`. Verify: the report gives, for each configuration, the counts of the binary next to the counts of t15, one line with the cause for each row that differs, and for the 5 latest commits the count of SD917 and of the false ones (a `routine` change below its proposal). Hours: 2.
- [ ] t22: Run the independent check of the finished work. Files: none. Verify: `checker` reports no open blocker. Hours: 1.5.
- [ ] t23: Run the acceptance pass. Files: none: the acceptor commits `acceptance.toml` alone. Verify: `spec-dna next class-proposal-noise` shows the item of the record as done, and the record has the result `accepted`. Hours: 1.
- [ ] t24: Finish the change after the merge of the code. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish class-proposal-noise --dry-run`. Hours: 0.5.

## Risks

- t10 changes the reads of `HEAD` in `Git`. A function that the floor reaches and that t10 misses reads the working tree with `--head`. The tests of t12 use a working tree that differs from `<rev>`, so such a read shows.
- Rule 1, step 2, can name a change by chance when a slug is a common word. The rule reads started changes only, and the subject only.
- Rule 4 keeps 2 rules of the paths of a change in one function: the rule of 0.8.2 for 3 rows, and the change of the branch for 2 rows. t1 guards the first one.
- Step 3 of rule 1 keeps one false case: a change that waits for `finish` with an open task, when it is the only started change whose `Files` match the diff of another branch. Q1 of the spec asks the owner.
- `status` with step 2 reads the subjects of the branch once for each call, and only when a key of the rows `watch` and `size` is set.
- The upgrade note names more files with rule 12. A project with many packages gets a long list. The note names at most 8 paths.
- The counts of rule 14 come from a replica. t15 gives the real counts, and the ADR does not state them.
- SD912: `max-started` is 3. A fourth started change gives a warning only.

## Proof

Each test fails before the change, unless it says "guard".

- Rules 1 to 3: a started change that its `Files` bring into the diff next to a change of the branch gets no row `watch` or `size` in SD917, `classify`, `next` and `status`. A change of the branch with a neighbour counts each path of the diff. A subject that names the slug makes a change of the branch. The only matching change with an open task is the change of the branch, and 2 such changes give none.
- The tests of 0.9.0 (guard): they pass with no edit, except the texts of the row `size`.
- Rule 4 (guard): the findings of 0.8.2, `check --json` and the class for the acceptance do not change.
- Rule 6: at the moment `code`, an item of `Files` that the diff does not touch gives no row `watch`. At the moment `plan`, it gives the row.
- Rule 7: the reason of the row `size` says "of the change" and "without the files of the tool".
- Rules 8 to 10: `classify --base M^1 --head M` on a merge commit and `--base S^ --head S` on a squash commit give the rows of the merged pull request with the keys of the working tree.
- Rule 11: `classify`, `next` and `status` print the note of `check` for an older `--base`.
- Rule 12: `init` lists a runner configuration in a folder and a rule folder of an agent tool, and no fixture.
- Rules 14 and 15: the history test holds the new counts, and the report of t21 gives the counts of the binary next to them.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result `accepted`.

## Changelog lines

In `### Added`:

- `spec-dna classify --head <rev>` reads a merged pull request with the configuration of the working tree: `--base <merge>^1 --head <merge>`, or `--base <commit>^ --head <commit>` for a squash commit (ADR 0040, amendment of 2026-12-07).

In `### Changed`:

- The rows `watch` and `size` of the class floor read only the change that the branch works on: a change whose folder the diff touches or that a commit of the branch added, else a started change that a commit subject names, else the only started change with an open task whose `Files` match the diff. Another started change that its `Files` bring into the diff gets no such row in SD917, `classify`, `next` and `status`. The rows of 0.8.2 do not change.
- At the moment `code`, the row `watch` reads only the paths of the diff.
- The reason of the row `size` says that it counts the files of the change without the files of the tool.
- `classify`, `next` and `status` print the note of `check` when a later merge base replaces an older `--base`.
- `init` also lists runner configurations in folders, `AGENTS.md`, `CLAUDE.md` and `GEMINI.md` in folders, and the rule files and rule folders of agent tools in `watch-paths`. The note of `upgrade` names them too.
