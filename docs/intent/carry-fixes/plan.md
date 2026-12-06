---
status: approved
---
# The carry-over fixes of 0.8.2: plan

## Files

- `src/evidence.rs` The draft count of rule 1, in a function that `check` and `status` share. The skipped tags of each change for rule 4.
- `src/change.rs` The `ADD` targets of each accepted change with its slug, for rule 4.
- `src/main.rs` In `check`: the notes and the JSON fields of rules 2 and 4. `warn_pin` with the repository (rule 7). In `dispatch_to_pin`: the read of the quoted key (rule 8), and the test of the tree binary before the read of the file (rule 9).
- `src/stage.rs` The line `drafts:` and the field `draft_covered` of `status` (rule 3). The end of the stage `build` (rule 5).
- `src/git.rs` The walk of the first-parent line of `HEAD` for rule 5.
- `src/config.rs` The function of the 2 lines of the warning, with the version of the binary as an input (rule 7). The path rule in `Config::is_excluded` (rule 10). Their unit tests, and 2 asserts of `the_evals_dir_and_the_harness_files_are_never_part_of_a_root`.
- `src/model.rs` The rule of the 3 files in `Corpus::build`, with the exception of a pointer of `[conventions]` (rule 11).
- `src/upgrade_config.rs` The note of rule 6 and the order of rule 12 in `repair_states`, with their unit tests.
- `src/harness.rs` The removal of an empty list of an event in the merge of `.claude/settings.json` (rule 13).
- `tests/lite_outputs.rs` The check of `lite` (rule 14). A new file.
- `tests/golden/lite-outputs.txt` The outputs of the base for rule 14. A new file.
- `tests/evidence_reports.rs` The tests of rule 2.
- `tests/proof_debt.rs` The tests of rule 3.
- `tests/lifecycle_checks.rs` The tests of rule 4.
- `tests/lifecycle_commands.rs` The tests of rule 5.
- `tests/upgrade_config.rs` The tests of rules 6 and 12.
- `tests/pin_dispatch.rs` The tests of rules 7, 8 and 9.
- `tests/root_dot.rs` The tests of rules 10 and 11. A new file.
- `tests/init_profiles.rs` The tests of rule 13.
- `docs/commands.md` The sections `check`, `status`, `next` (the stage `build`) and "The binary of the pin".
- `docs/diagnostics.md` The row of SD105 (rule 4).
- `docs/troubleshooting.md` The warning of rule 7, in the section "The pin and the binary have different versions".
- `docs/config.md` Rules 10 and 11, in the section "Documents".
- `docs/init.md` The note of rule 6, in the section "Upgrade".
- `docs/harness.md` Rule 13, in the section "Return states".
- `CHANGELOG.md` The lines of task t24, under `## 0.9.0 - unreleased`.

## Order

The rules are the rules of [the spec](spec.md). The first task of each fix writes the test that fails on the base. `R:` names the responsible agent of each task. `test-engineer` is C for each test task.

- [x] t1: Write the check of `lite` for rule 14, and record its golden file on the base before any fix. The fixture has `profile = "lite"`, a root `docs` and 2 draft requirement documents with 3 full tags. It also has a key `[evidence] reports` with a report, and one started change with an approved plan and an open task. The test masks the temporary path, the version and each commit id. R: `test-engineer`. Files: `tests/lite_outputs.rs`, `tests/golden/lite-outputs.txt`. Verify: `cargo test --test lite_outputs` passes on the base. Hours: 3.
- [x] t2: Write the tests of rules 1 to 3 that fail on the base. 2 draft documents have 3 full tags that name 2 requirements. They give the count 2 in 4 places: the note of `check --reports`, `draft_covered` of `check --reports --json`, the line `drafts:` of `status`, and `draft_covered` of `status --json`. Guards: an active document, a partial tag, `check` with no `--reports`, and `lite` give no line and no field. R: `diagnostics-engineer`. Files: `tests/evidence_reports.rs`, `tests/proof_debt.rs`. Verify: `cargo test --test evidence_reports --test proof_debt` fails in the new tests only. Hours: 2.
- [x] t3: Add the draft count, the note and the field of `check`, and the line and the field of `status`. R: `diagnostics-engineer`, with `core-engineer` as C for `src/stage.rs`. Files: `src/evidence.rs`, `src/main.rs`, `src/stage.rs`. Verify: `cargo test --test evidence_reports --test proof_debt --test cli` passes, and `tests/golden/check-binds.json` does not change. Hours: 3.
- [x] t4: Write the tests of rule 4 that fail on the base. 2 tags of one `ADD` line of an accepted change give one note with the slug and the count 2 in each profile, and one object in `notes` of `check --json`. Guards: a draft intent gives SD105 and no note, and a tree with no such tag has no field `notes`. R: `diagnostics-engineer`. Files: `tests/lifecycle_checks.rs`. Verify: `cargo test --test lifecycle_checks` fails in the new tests only. Hours: 1.5.
- [x] t5: Give the slug of each `ADD` target of an accepted change, count the skipped tags of each change, and print the notes and the field in `check`. R: `diagnostics-engineer`, with `core-engineer` as C for `src/change.rs`. Files: `src/change.rs`, `src/evidence.rs`, `src/main.rs`. Verify: `cargo test --test lifecycle_checks --test cli` passes, and `tests/golden/check-all.json` does not change. Hours: 2.5.
- [x] t6: Write the tests of rule 5 that fail on the base. A `routine` change has ticked tasks, and one squash commit holds its code and its folder. It gets the stage `deploy` and the new line, and its last line names the command `finish` of that change. Then the dry run of `finish` passes for it. A merge commit that holds both gives the same result, and so does a change whose `Files` lists only documents. These guards stay in `build`: ticked tasks and no code, also after another change merged an edit of a path of its `Files`; a merge by rebase with the code and the folder in 2 commits; a shallow clone. R: `core-engineer`. Files: `tests/lifecycle_commands.rs`. Verify: `cargo test --test lifecycle_commands` fails in the new tests only. Hours: 2.
- [x] t7: Add the walk of the first-parent line of `HEAD`, and the end of the stage `build` of rule 5. The walk runs only for a change with an approved plan, closed tasks, a known base and no file of `Files` in the diff. R: `core-engineer`. Files: `src/git.rs`, `src/stage.rs`. Verify: `cargo test --test lifecycle_commands --test branch_approval --test accept_next` passes. Hours: 4.
- [x] t8: Write the tests of rule 6 that fail on the base. A unit test of `repair_states`: no card, no `execute` and `fix-limit = 0` give the new note, each of the 3 keys alone gives the note of 0.8.2, and `lite` with `execute` gives the new note. A CLI test: a project at the pin with no state hook gets an agent file of its own, and `upgrade` prints the new note and changes only `spec-dna.toml`. R: `core-engineer`. Files: `src/upgrade_config.rs`, `tests/upgrade_config.rs`. Verify: `cargo test --test upgrade_config` and `cargo test --bin spec-dna upgrade_config` fail in the new tests only. Hours: 1.5.
- [x] t9: Read the 3 keys in `repair_states`, and write the note of rule 6. R: `core-engineer`. Files: `src/upgrade_config.rs`. Verify: `cargo test --test upgrade_config --test init_profiles` and `cargo test --bin spec-dna upgrade_config` pass. Hours: 1.
- [x] t10: Write the tests of rule 12 that fail on the base. The unit test of `repair_states` expects `card-agents` before `return-states` in the text, and the edit lines in the order of 0.8.2. A CLI test uses a project with `subagent-card = true`. First, `init --reconfigure --non-interactive` gives no diff of `spec-dna.toml` (the control). Then the project gets an agent file of its own, and `upgrade` and `init --reconfigure --non-interactive` run. The second command gives no diff of `spec-dna.toml`. R: `core-engineer`. Files: `src/upgrade_config.rs`, `tests/upgrade_config.rs`. Verify: the 2 tests fail on the base. Hours: 1.
- [ ] t11: Add `card-agents` before `return-states` in `repair_states`. R: `core-engineer`. Files: `src/upgrade_config.rs`. Verify: `cargo test --test upgrade_config --test init_profiles` and `cargo test --bin spec-dna upgrade_config` pass. Hours: 0.5.
- [ ] t12: Write the tests of rule 7 that fail on the base. A unit test of the function of the 2 lines covers the 5 cases with the binary versions `0.9.0` and `0.9.3`. A CLI test: `status` with an older pin of the minor line, no installed binary and `profile = "lite"` prints the 2 lines and exits with 0. R: `core-engineer`. Files: `src/config.rs`, `tests/pin_dispatch.rs`. Verify: `cargo test --test pin_dispatch` and `cargo test --bin spec-dna config::` fail in the new tests only. Hours: 1.5.
- [ ] t13: Add the function of the 2 lines, and give `warn_pin` the repository for the fact of the tree binary. R: `core-engineer`. Files: `src/config.rs`, `src/main.rs`. Verify: `cargo test --test pin_dispatch --test tree_binary --test cli` passes. Hours: 2.
- [ ] t14: Write the test of rule 8 that fails on the base: a tree with `"spec-dna" = "<older pin>"` and a script in the folder of the pin runs the script. Guard: a text that is not TOML, with the key `spec-dna` and no quotes, still runs it. R: `core-engineer`. Files: `tests/pin_dispatch.rs`. Verify: `cargo test --test pin_dispatch` fails in the new test only. Hours: 1.
- [ ] t15: Read the pin of the dispatch with `config::read_pin`. R: `core-engineer`. Files: `src/main.rs`. Verify: `cargo test --test pin_dispatch` passes. Hours: 0.5.
- [ ] t16: Write the test of rule 9 that fails on the base. In a tree binary with an older pin of the minor line, an empty file at the place of the binary of the pin gives exit code 3 for `check`. It gives the warning of rule 7, with the line of the tree binary, and exit code 0 for `status`. Guard: another binary keeps exit code 4. R: `core-engineer`. Files: `tests/pin_dispatch.rs`. Verify: `cargo test --test pin_dispatch` fails in the new test only. Hours: 1.
- [ ] t17: Move the test of the tree binary before the read of the file in `dispatch_to_pin`. R: `core-engineer`. Files: `src/main.rs`. Verify: `cargo test --test pin_dispatch --test tree_binary` passes. Hours: 0.5.
- [ ] t18: Write the tests of rules 10 and 11 that fail on the base. After `init`, 3 projects get no SD303, SD304 or SD305 for a file of `init`. The projects are 6 Markdown files at the top level (a detected root `.`), a root `.` with `default-type = "decision"`, and a new repository with `--root .`. A typed `AGENTS.md` stays a document. A root `.` with `default-type = "rule"`, an untyped `AGENTS.md` and the pointer `rule = ["AGENTS.md#rules"]` keeps the file. It gives no SD106, and `show --conventions rule` serves the section. In a root `.`, the dry run of `finish` passes for a `routine` change. Change the 2 asserts of `the_evals_dir_and_the_harness_files_are_never_part_of_a_root` to rule 10, and add a unit test of the paths. R: `core-engineer`. Files: `tests/root_dot.rs`, `src/config.rs`. Verify: `cargo test --test root_dot` and `cargo test --bin spec-dna config::` fail in the new tests only. Hours: 2.5.
- [ ] t19: Add the path rule to `Config::is_excluded`, and the rule of the 3 files to `Corpus::build`. Read each caller of `Config::is_excluded` that D136 names, and change none. R: `core-engineer`. Files: `src/config.rs`, `src/model.rs`. Verify: `cargo test` passes, with `--test root_dot`, `--test finish`, `--test upgrade_fixtures`, `--test upgrade_v061`, `--test upgrade_v070` and `--test import_cli`. Hours: 5.
- [ ] t20: Write the tests of rule 13 that fail on the base. After the `upgrade` of a project with an agent file of its own and `subagent-card = true`, `.claude/settings.json` has no key `SubagentStop`, and `hooks` stays. A file with the `"SubagentStop": []` of 0.8.2 loses the key at the next `upgrade`. R: `init-engineer`. Files: `tests/init_profiles.rs`. Verify: `cargo test --test init_profiles` fails in the new tests only. Hours: 0.5.
- [ ] t21: Remove the key of an event whose list is empty after the removal of the handlers of a hook that is off. R: `init-engineer`. Files: `src/harness.rs`. Verify: `cargo test --test init_profiles --test harness --test harness_roles` passes, and no file of `tests/golden/harness/` changes. Hours: 1.
- [ ] t22: Write rules 2 to 5 and 7 to 9 in the sections `check`, `status`, `next` and "The binary of the pin" of `docs/commands.md`. Write the note of rule 4 in the row of SD105, and the warning of rule 7 in `docs/troubleshooting.md`. R: `docs-editor`, with the facts of the responsible agents. Files: `docs/commands.md`, `docs/diagnostics.md`, `docs/troubleshooting.md`. Verify: `pre-commit run --all-files` passes. Hours: 2.
- [ ] t23: Write rules 10 and 11 in the section "Documents" of `docs/config.md`, the note of rule 6 in the section "Upgrade" of `docs/init.md`, and rule 13 in the section "Return states" of `docs/harness.md`. R: `docs-editor`. Files: `docs/config.md`, `docs/init.md`, `docs/harness.md`. Verify: `pre-commit run --all-files` passes. Hours: 1.5.
- [ ] t24: Add the lines below to `CHANGELOG.md`, under `## 0.9.0 - unreleased`. Add the heading and its 2 sections if they are absent. R: `docs-editor`. Files: `CHANGELOG.md`. Verify: `pre-commit run --all-files` passes. Hours: 0.5.
  - Under `### Fixed`:
    - `check --reports` prints a note with the number of covered requirements in draft documents, because the reports do not check them. `check --json` gets the field `draft_covered`. `status` prints the line `drafts:`, and `status --json` gets the field `draft_covered`. Each shows only when the number is above 0, and not in `lite`.
    - `check` prints a note for each started change whose `ADD` lines name the requirements of `covers:` tags that SD105 skips. `check --json` gets the field `notes` only when a note exists.
    - `next` and `status` name `finish` for a completed change whose work merged in an earlier pull request. A squash or merge commit must hold a file of `Files` and a file of the folder of the change.
    - The note of `upgrade` for `return-states = []` says that nothing changes where no hook or skill of the project uses the states.
    - The warning of a read command on a tree with another pin names the rules that answered and the next step.
    - A pin key in quotes (`"spec-dna" = "..."`) starts the binary of the pin.
    - A root reads no file that `init` or `upgrade` writes whole. An `AGENTS.md`, `CLAUDE.md` or `REVIEW.md` with no `type` in its front matter is no document, unless a pointer of `[conventions]` names it. So the commit of `init` passes its own `check` in a root `.`.
    - `upgrade` writes `card-agents` before `return-states`, as `init` does, so a later `init --reconfigure` changes no line.
    - `init` and `upgrade` remove the key of a hook event whose list is empty after they remove a handler, such as the `"SubagentStop": []` of 0.8.2.
    - In a tree binary, a file of the versions folder that is no program gives exit code 3, not 4.
    - These fixes apply in each profile, also in `lite`.
  - Under `### Known limits of 0.9.0`:
    - A project that used an untyped `AGENTS.md`, `CLAUDE.md` or `REVIEW.md` as a document, through `default-type` or a root of one type, adds `type` to its front matter.
    - The agent files of the project in `.claude/agents/` stay documents in a root `.`.
    - After a merge by rebase, or in a shallow clone, `next` does not name `finish` for a change whose code merged earlier.
    - The message of a configuration that does not parse, SD503 and `upgrade` read only a pin key with no quotes.
- [ ] t25: Run the independent check of the finished work with `checker`. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open blocker. Hours: 2.
- [ ] t26: Run the acceptance pass: `spec-dna next carry-fixes` prints the prompt of the agent `acceptor`, which runs `spec-dna accept carry-fixes --brief` and commits the record. R: `acceptor`. Files: none: the record is in the folder of the change. Verify: the record has the result `accepted`. Hours: 2.
- [ ] t27: Run `spec-dna finish carry-fixes --dry-run`, read the diff, then run `spec-dna finish carry-fixes` in a pull request after the merge of the code. R: the main session. Files: none: `finish` deletes the folder of the change. Verify: `spec-dna finish carry-fixes --dry-run` passes. Hours: 1.

## Risks

- The slice `class-floor` also edits `src/stage.rs`, `src/main.rs`, `src/config.rs` and the sections `next` and `status` of `docs/commands.md`, in other functions. Merge one slice, then rebase the other.
- `Corpus::build` has about 20 callers, so rule 11 changes the documents of each. The proofs of `upgrade` and `import` count documents by path. Task t19 runs the whole test suite. If a caller of `Config::is_excluded` needs an edit, the plan changes first, and the owner approves it.
- `src/model.rs` is a file of the change set "Information model". The spec says why ADR 0001 stays true. The owner decides before t19 whether an amendment of ADR 0001 comes first.
- The walk of rule 5 reads the diff of a merge commit against its first parent. `--diff-merges=first-parent` needs git 2.31, and `-m --first-parent` also works with an older git. The walk runs one `git log` for each such change, and it stops at the commit that adds the plan.
- The tests of an older pin of the minor line skip at a version `x.y.0`. The unit tests of rule 7 take the version of the binary as an input, so they run at each version.
- `warn_pin` has 11 callers. Each has a repository, so the new input changes no command.
- The golden file of rule 14 comes from the base. A later slice that changes an output of `lite` changes this file in its own plan.
- Rule 13 also removes an empty list that a person wrote for the event of a hook that is off. Such a list has no effect.
- Each new test keeps its helpers in its own file, so `tests/common/mod.rs` does not change. No new term appears, so `docs/glossary.md` does not change.
- `src/main.rs` and `src/stage.rs` are large. Each fix adds code in one function, and the tasks of `src/main.rs` run in order.

## Proof

Each test fails on the base, unless it says "guard". The base is `548e216d`.

- Rules 1 to 3: `cargo test --test evidence_reports --test proof_debt`. 2 draft documents and 3 tags give the count 2 in the note of `check --reports`, in `draft_covered` of `check --reports --json`, in the line `drafts:` of `status` and in `draft_covered` of `status --json`. Before: no line and no field. An active document, a partial tag and `lite` give none (guards).
- Rule 4: `cargo test --test lifecycle_checks`. 2 tags of one `ADD` line give the note ``note: 2 `covers:` tag(s) name requirements that the change `dose` adds; `spec-dna finish dose` creates them`` in each profile. Before: no note.
- Rule 5: `cargo test --test lifecycle_commands`. A change with ticked tasks, and with code merged in a squash commit that holds its folder, gets the stage `deploy` and the line of `finish`. Before: the stage `build` and the line ``change a file that `Files` of <dir>/plan.md lists: none differs from the base``. The rebase, the shallow clone and another change stay in `build` (guards).
- Rule 6: `cargo test --test upgrade_config` and `cargo test --bin spec-dna upgrade_config`. The new note shows, and only `spec-dna.toml` changes. Before: the note ``upgrade turned the return states of spec-dna off``.
- Rule 7: `cargo test --bin spec-dna config::` and `cargo test --test pin_dispatch`. Lab: `cargo run --quiet -- status` in a scratch repository that pins 0.8.1, with `SPEC_DNA_VERSIONS` set to an empty folder, prints the 2 lines and exits with 0. Before: the first line of 0.8.2 only.
- Rule 8: `cargo test --test pin_dispatch`. The quoted key runs the script of the pin. Before: exit code 3.
- Rule 9: `cargo test --test pin_dispatch`. A tree binary gives exit code 3 for `check` with an empty file of the pin. Before: exit code 4.
- Rules 10 and 11: `cargo test --test root_dot`. Lab: a scratch repository with 6 Markdown files at the top level, then `spec-dna init --non-interactive`, `git add -A` and `spec-dna check --all`. Before: the binary of 0.8.2 gives 6 SD303 errors for `AGENTS.md`, `CLAUDE.md` and 4 files of `.claude/agents/`, and 7 with the adapter skill for `--root .` (this plan ran both on 2026-12-05). After: the binary of this tree gives no SD303 for a file of `init`.
- Rule 12: `cargo test --test upgrade_config`. `init --reconfigure` after `upgrade` gives no diff. Before: the 2 lines swap.
- Rule 13: `cargo test --test init_profiles`. `.claude/settings.json` has no key `SubagentStop` after the removal. Before: `"SubagentStop": []`.
- Rule 14: `cargo test --test lite_outputs` passes on the base and after each task (guard).
- Guards of the JSON of 0.8.2: `cargo test --test cli` passes with `tests/golden/check-all.json` and `tests/golden/check-binds.json` byte for byte.
- Guards of a root `.`: `cargo test --test upgrade_cli --test config_step4 --test templates_new --test new_place --test import_init` passes with no edit. A typed `AGENTS.md` of a root `.` of 0.5 still stops `upgrade` (D231 of the design of 0.6.0).
- The issues: after the merge of the code, the owner approves the comments, and then #154 and #69 close with a comment. #115 stays open until the owner files the request to the vendor. No task of this plan edits GitHub.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result `accepted`.
