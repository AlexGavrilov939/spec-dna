---
status: approved
---
# The neutral form of the skills: `.agents/skills/` and the key `agents-skills`: plan

## Files

This slice starts after the slice `class-floor` merges. `src/floor.rs`, `Keyed::read` in `src/lifecycle.rs`, `tests/class_floor.rs` and the list of rule 6 of `class-floor` in `docs/config.md` come from that slice. The plan adds no golden file of the harness: each copy has the bytes of a file of `tests/golden/harness/skills/`, so the tests compare the copies with those files.

- `src/harness.rs` The field `agents_skills` of `Harness`, read by `Harness::parse` and written by `toml_section` (rule 1). A constant for the folder `.agents/skills/` and a predicate for the 12 paths. `generated_files` with the workflow copies, also at the level `none` (rule 2). `wanted`, `is_generated_kind` and `remove_empty_skill_dir` for the workflow copies. `plan` with the `kept` line and the removals of rules 4 and 5, with no line of `CLAUDE.md` and no settings at the level `none`, and with listing bytes that count `.claude/skills/` only (rule 6). The function `check` (`diagnostics-engineer`): the scan of rule 14 at each level.
- `src/adapters.rs` The constant of the adapter copy `.agents/skills/spec-dna/SKILL.md`, and `check_for` with the key (rule 15).
- `src/init.rs` The value `agents-skills` of `Adapter` and `ADAPTERS`, the prompt of question 10, `parse_adapters` and its error by profile (rules 7 and 8), the default of question 10 in `defaults` and `Plan::apply_preset` (rule 9; `import` does not call them), the level `none` (rule 10), `--reconfigure` (rule 11), `adapter_changes` and `adapters_of` for the adapter copy (rules 5 and 12), `plan_harness` at the level `none` with the key, and `is_tool_file` with the key of its configuration (rule 19). Its unit tests: the prompt and the error in `lite` and in `standard`, and `is_tool_file` with and without the key.
- `src/upgrade.rs` The note of rule 13. The filters `level != None` of the plan of the files, of the proof and of the planned check, so that the copies follow the key also at the level `none`. The adapter copy in the planned check of the adapters.
- `src/main.rs` In `check`: `adapter_texts` reads the adapter copy, `harness_texts` reads an untracked copy, and the harness check runs with the key also at the level `none` (rules 14, 15 and 17). `config_not_alone` (SD503) reads the key of the base (rule 19).
- `src/lifecycle.rs` `outside_plan` (SD913) reads the key of the lifecycle base (rule 19). `Keyed::read` gives `floor::Tools` the key of the head or of the base (rule 20).
- `src/floor.rs` A field of `Tools` for the key, and the 12 paths in `Tools::is_written_whole` (rule 20), with its unit tests.
- `src/config.rs` The 12 paths in `Config::is_written_whole` (rule 18), and `agents-skills` in the test of the keys of `[harness]` against the schema.
- `src/tree.rs` A unit test of `is_code_path` with and without the key (rule 19). The code reads the key through `init::is_tool_file`, so the function does not change.
- `schema/spec-dna.schema.json` The key `agents-skills` of `harness`.
- `tests/agents_skills.rs` New. The tests of `init` and `upgrade`: rules 1 to 5, 7, 9 to 13, and the `standard` side of rule 8.
- `tests/agents_skills_check.rs` New. The tests of `check`: rules 14, 15, 17 and 19.
- `tests/agents_skills_lite.rs` New. The guard of `lite` (rules 8 and 21), recorded by the binary of the base.
- `tests/golden/agents-skills/lite/init.txt` New. The output and the written files of `init --answers` with `profile = "lite"`.
- `tests/golden/agents-skills/lite/init-config.toml` New. The `spec-dna.toml` of that run.
- `tests/golden/agents-skills/lite/answers-error.txt` New. The exit code and the error of `adapters = ["agents-skills"]` in `lite`.
- `tests/golden/agents-skills/lite/upgrade.txt` New. The output of `upgrade` of a `lite` project with an earlier pin.
- `tests/golden/agents-skills/lite/check.txt` New. `check --all` after the `init` of the guard.
- `tests/golden/agents-skills/lite/check.json` New. The same, with `--json`.
- `tests/root_dot.rs` The 12 paths in a root `.`, with no key, `true` and `false` (rule 18).
- `tests/class_floor.rs` The rows `watch` and `size` with the copies (rule 20).
- `tests/cli.rs` The test `init_on_an_existing_project_adds_one_line`: in `standard`, a new `AGENTS.md` with the line (rule 9); in `lite`, no `AGENTS.md` (a guard).
- `scripts/demo-replay.sh` The check of the "Start" block: `init` writes `AGENTS.md` with one line next to the `CLAUDE.md` of the seed (rule 9).
- `.claude/agents/ownership.md` The rows of the 3 new test files and of `tests/golden/agents-skills/`.
- `docs/agents.md` The section "What each agent gets" (rule 24), the default of question 10, the copies, the line of Gemini CLI, and the result of rule 22 as a limit.
- `docs/harness.md` The copies are generated files, SD501 reports an edit, and the level `none` with the key. The section "Check" names the scan of rule 14.
- `docs/init.md` The row of question 10, the default by profile (also in "The preset of a profile"), the answers key, `--reconfigure`, the level `none`, the removals of rule 5 (an exception to "init never removes a file on this path") and the note of `upgrade`.
- `docs/diagnostics.md` The rows of SD501, SD502, SD504 and SD913, the section "Files that SD503 counts", and the root rule.
- `docs/config.md` The key in the table of keys and in the example of `[harness]`, and the 12 paths in the list of rule 6 of `class-floor` in the table `change`.
- `docs/profiles.md` The rows of `[harness] agents-skills` and of the adapters of question 10 in "What `init` writes for each profile".
- `docs/commands.md` The adapters of `init`: the line of `AGENTS.md` by profile, and the copies.
- `docs/quickstart.md` The files of `init`, and `AGENTS.md` in the `git add` line of the "Start" block.
- `docs/demo.md` Step 2: `init` writes `AGENTS.md`.
- `docs/glossary.md` The new term "neutral form", and the value `agents-skills` in the row "adapter".
- `docs/README.md` The line of `agents.md` names what each agent gets.
- `CHANGELOG.md` The lines of the section "Changelog lines" below, under the heading `## 0.9.0 - unreleased`.

## Order

The responsible agent of t1, t3 to t5 and t23 is `test-engineer`, of t2 `architect`, of t6, t7, t11, t13, t14, t17 and t18 `init-engineer`, of t8, t10, t15 and t16 `diagnostics-engineer`, of t9 and t12 `core-engineer`, of t19 to t22 `docs-editor`, of t24 `checker`, of t25 `acceptor`, and of t26 `hygiene-engineer`.

- [x] t1: Run the duplicate test of rule 22 first. Make a scratch git folder outside the repository with `.claude/skills/spec-dna-tdd/SKILL.md` and `.agents/skills/spec-dna-tdd/SKILL.md`, both with the bytes of `tests/golden/harness/skills/spec-dna-tdd.md`, plus `.claude/skills/only-claude/SKILL.md` and `.agents/skills/only-agents/SKILL.md`, each with a valid `name` and `description`. Add the folder to the trusted folders of Gemini CLI, run `gemini skills list` and `gemini skills list --all`, and remove the entry after. Run `codex debug prompt-input 'list the skills'` there. Only if that output has no skill, run one `codex exec` call that asks for the names of the skills that it sees, with a stop at 15 USD. Files: none: the result is `/private/var/www/spec-dna-lab/session-44/dup/result.md`, with the raw output files next to it. Verify: for `codex` and `gemini`, the result names the version, each command, the folders that the agent read, the number of entries of `spec-dna-tdd` and the cost, and `git status --porcelain` of the repository is empty. Hours: 1.
- [x] t2: Add the rows of the 3 new test files and of `tests/golden/agents-skills/` to the RACI matrix. Files: `.claude/agents/ownership.md`. Verify: `pre-commit run --all-files` passes, and each new file of this plan has a row. Hours: 0.25.
- [x] t3: Write the guard of `lite` (rule 21): a fixture repository with `CLAUDE.md` and no `AGENTS.md`, and `init --answers` with `profile = "lite"` and `harness = "lean"`. Record the output, the list of the written files and `spec-dna.toml` with `UPDATE_GOLDEN=1` and the binary of the base, before any code change. The test masks the version and the commit ids. Files: `tests/agents_skills_lite.rs`, `tests/golden/agents-skills/lite/init.txt`, `tests/golden/agents-skills/lite/init-config.toml`. Verify: `cargo test --test agents_skills_lite lite_init` passes on the base. Hours: 0.5.
- [x] t4: Add to the guard the answers file `adapters = ["agents-skills"]` with `profile = "lite"`, and `upgrade` of a `lite` project with a `[harness]` table and an earlier pin. Record both with the binary of the base. Files: `tests/agents_skills_lite.rs`, `tests/golden/agents-skills/lite/answers-error.txt`, `tests/golden/agents-skills/lite/upgrade.txt`. Verify: `cargo test --test agents_skills_lite lite_answers` and `cargo test --test agents_skills_lite lite_upgrade` pass on the base. Hours: 0.5.
- [x] t5: Add to the guard `check --all` and `check --all --json` after the `init` of t3, and record them with the binary of the base. Files: `tests/agents_skills_lite.rs`, `tests/golden/agents-skills/lite/check.txt`, `tests/golden/agents-skills/lite/check.json`. Verify: `cargo test --test agents_skills_lite lite_check` passes on the base. Hours: 0.3.
- [x] t6: Write the tests that fail before the change: a key that is not a boolean (exit code 3); the value `agents-skills` in `standard` writes the key and the adapter copy, and a wrong value gives the error of rule 7; at the levels `lean` and `full`, each copy equals its file of `tests/golden/harness/skills/` and its file in `.claude/skills/`; the level `none` with the value writes `[harness]` with `level`, `agents-skills` and `skills`, and only the files of `.agents/skills/`; a `lite` file with the key by hand gets copies with the text of 0.7.1, and `--reconfigure` keeps the key; the default of rule 9 in `standard` and `strict` (also with only `CLAUDE.md`) and no key by default; `--reconfigure` with no terminal adds no key, and an answer without the value writes `false`; with `false`, `init`, `init --reconfigure` and `upgrade` remove each unedited copy and keep an edited one with the `kept` line; a file with no marker at a copy path gives exit code 2; the note of `upgrade` in `standard` and `strict`, and none in `lite`, with the key or with no table `[harness]`; `init` with a configuration and `upgrade` write the copies and the absent adapter copy with `true`. Guards: with no key, `init` and `upgrade` write no file in `.agents/`, and each `h:` hash of `tests/golden/harness/` stays. Files: `tests/agents_skills.rs`. Verify: each new test fails on the base, and each guard passes. Hours: 4.
- [x] t7: Change the test `init_on_an_existing_project_adds_one_line` for rule 9: in `standard`, `init` writes `AGENTS.md` with the line and the output names its bytes. Add the case of `lite`: no `AGENTS.md` (a guard). Files: `tests/cli.rs`. Verify: the case of `standard` fails on the base, and the guard passes. Hours: 0.5.
- [x] t8: Write the tests that fail before the change: SD501 for an edited workflow copy; SD502 for a copy of another version; SD504 for an absent workflow copy and an absent adapter copy with `true`, also at the level `none`; SD501 and SD502 for the adapter copy with `true`; with `false`, SD502 for each unedited copy and SD501 for an edited one; an untracked copy in the working tree, and a copy with `--staged`; a finding that the base holds is not new. SD503 with the key in the head, with the key only in the base (the commit that sets `false` and removes the copies), and SD913 with the key in the head and only in the lifecycle base. Guards: with no key, a copy with any text gives no SD501, SD502 or SD504, SD503 counts its path, and SD913 reports it. Files: `tests/agents_skills_check.rs`. Verify: each new test fails on the base, and each guard passes. Hours: 3.5.
- [x] t9: Write the tests that fail before the change: in a root `.`, the 12 paths give no SD303, SD304 or SD305 with no key, with `true` and with `false`; the code tree leaves the 12 paths out with `true`, and holds them with no key (a guard). Files: `tests/root_dot.rs`, `src/tree.rs`. Verify: `cargo test --test root_dot` fails for the new cases on the base, and the unit test of `src/tree.rs` fails on the base. Hours: 1.
- [x] t10: Write the tests that fail before the change: with `large-change = { files = 2, lines = 1000 }` and `agents-skills = true` in the head, a change of one code file and 9 copies gets no row `size`; the same with the key only in the base; with `watch-paths = [".agents/**"]` and the key, no row `watch`; with no key, both rows apply (a guard). Files: `tests/class_floor.rs`. Verify: each new test fails on the base, and the guard passes. Hours: 1.
- [x] t11: Add the key, the paths of the copies, the copies of `generated_files`, the read and the removal of the copies, and the plan of rules 4 to 6. Files: `src/harness.rs`. Verify: `cargo test --bin spec-dna harness::`, `cargo test --test harness`, `cargo test --test harness_skills` and `cargo test --test harness_roles` pass. Hours: 4.
- [x] t12: Add the 12 paths to `Config::is_written_whole`, the key to the schema, and the key to the test of the keys of `[harness]`. Files: `src/config.rs`, `schema/spec-dna.schema.json`. Verify: `cargo test --bin spec-dna config::` and `cargo test --test root_dot` pass. Hours: 1.
- [x] t13: Add the adapter copy to `adapters` and to `adapter_changes` and `adapters_of`, and the 12 paths with the key to `is_tool_file`. Files: `src/adapters.rs`, `src/init.rs`. Verify: `cargo test --bin spec-dna adapters::`, `cargo test --bin spec-dna init::` and `cargo test --bin spec-dna tree::` pass. Hours: 2.5.
- [x] t14: Add the value `agents-skills` of question 10, the prompt and the error by profile, the default of rule 9, the answers key, the level `none` with the key, `plan_harness` at the level `none`, and `--reconfigure`. Files: `src/init.rs`. Verify: the cases of `init` of `cargo test --test agents_skills` pass, and `cargo test --test cli`, `cargo test --test init_profiles`, `cargo test --test init_change` and `cargo test --test examples` pass, with no edit of a page of `examples/`. Hours: 3.
- [ ] t15: Make `harness::check` scan the copies with the key at each level, give `check_for` the key in `check`, read the adapter copy and the untracked copies, run the harness check at the level `none` with the key, and make SD503 read the key of the base. Files: `src/harness.rs`, `src/main.rs`. Verify: the cases of SD501, SD502, SD504 and SD503 of `cargo test --test agents_skills_check` pass, and `cargo test --test harness_check_step4`, `cargo test --test tree_binary` and `cargo test --test upgrade_first_pr` pass. Hours: 3.
- [ ] t16: Make SD913 read the key of the lifecycle base, and add the field of `floor::Tools` and the 12 paths to `Tools::is_written_whole`, with their unit tests. Files: `src/lifecycle.rs`, `src/floor.rs`. Verify: the cases of SD913 of `cargo test --test agents_skills_check` pass, and `cargo test --bin spec-dna floor::`, `cargo test --test class_floor`, `cargo test --test lifecycle_base` and `cargo test --test finish_sd913` pass. Hours: 2.
- [ ] t17: Add the note of rule 13, the copies at the level `none` in the plan of `upgrade`, and the adapter copy in its planned check. Files: `src/upgrade.rs`. Verify: the cases of `upgrade` of `cargo test --test agents_skills` pass, and `cargo test --test upgrade_cli`, `cargo test --test upgrade_config` and `cargo test --test upgrade_pin` pass. Hours: 2.
- [ ] t18: Change the demo and the quickstart for rule 9: the demo checks that `init` wrote `AGENTS.md` with one line, and the "Start" block adds `AGENTS.md`. Files: `scripts/demo-replay.sh`, `docs/quickstart.md`, `docs/demo.md`. Verify: `cargo build` and `PATH="$PWD/target/debug:$PATH" scripts/demo-replay.sh "$(mktemp -d)/demo"` pass. Hours: 1.
- [ ] t19: Write the section "What each agent gets" with the tables of D110 and D111 and the words "text only", the copies, the default, the line of Gemini CLI and the limit of t1. Files: `docs/agents.md`, `docs/harness.md`, `docs/init.md`. Verify: `pre-commit run --all-files` passes, and `cargo run --quiet -- check` gives no new error. Hours: 3.
- [ ] t20: Write the rows of the codes, the key and the profiles. Files: `docs/diagnostics.md`, `docs/config.md`, `docs/profiles.md`. Verify: `pre-commit run --all-files` passes, and `cargo run --quiet -- check` gives no new error. Hours: 2.
- [ ] t21: Write the adapters of `init`, the glossary rows and the line of the docs map. Files: `docs/commands.md`, `docs/glossary.md`, `docs/README.md`. Verify: `pre-commit run --all-files` passes, and `cargo run --quiet -- check` gives no new error. Hours: 1.
- [ ] t22: Write the CHANGELOG lines. Files: `CHANGELOG.md`. Verify: `pre-commit run --all-files` passes. Hours: 0.5.
- [ ] t23: Run the whole suite and the guards of `lite`. Files: none. Verify: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass. `git diff <commit of t5> -- tests/golden/agents-skills/lite/` is empty, and `git diff <base of the change> -- tests/golden/lite-outputs.txt tests/golden/harness/ src/harness_text.rs` is empty. Hours: 1.
- [ ] t24: Run the independent check of the finished work. Files: none. Verify: `checker` reports no open blocker. Hours: 1.5.
- [ ] t25: Run the acceptance pass. Files: none: the acceptor commits `acceptance.toml` alone. Verify: `spec-dna next agents-skills` shows the item of the record as done, and the record has the result `accepted`. Hours: 1.
- [ ] t26: Finish the change in a pull request after the merge of the code. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish agents-skills --dry-run`. Hours: 0.5.

## Changelog lines

Under `### Added`:

- `[harness] agents-skills = true` writes a copy of each generated skill into `.agents/skills/`, with the bytes of `.claude/skills/`: the adapter skill and each skill of `skills`. Codex and Gemini CLI read this folder. At the level `none`, the skills go into `.agents/skills/` only. With `false` or with no key, `init` writes no file in `.agents/`.
- Question 10 of `init` has the value `agents-skills` in `standard` and `strict`. It writes the key and the copies.
- With the key set, SD501, SD502 and SD504 also check the copies, at each level. With `agents-skills = true`, SD503, SD913, the code tree and the rows `watch` and `size` do not count the copies.
- `docs/agents.md` says what each agent gets. For an agent with no hooks, each control of the Claude Code harness is text only.
- `upgrade` adds no key. For `standard` and `strict` with no key, it prints a note on `agents-skills`.

Under a new `### Changed`, after `### Added`:

- A new configuration of `standard` and `strict` writes the line of `AGENTS.md` by default, also next to a `CLAUDE.md`. Claude Code reads `AGENTS.md` only when no `CLAUDE.md` exists, so its requests do not grow. `lite` keeps the default of 0.8.2.

Under `### Fixed`, after the line of the root rule:

- A root reads no copy in `.agents/skills/`, whatever the key.

Under `### Known limits of 0.9.0`:

- `init` writes no `agents-skills` by default. Copilot, Amp, opencode and Cursor read both `.claude/skills/` and `.agents/skills/`, and the build could not test whether they list one skill once. In the worst case, each request has 1,059 to 1,431 bytes more. A team of these agents and Claude Code keeps the key off.
- For an agent with no hooks, the controls of the hooks are text only. No eval measures a skill in an agent other than Claude Code.
- A project that deletes the key, in place of setting `false`, keeps its copies, and no check reads them.
- `init` with a configuration and `upgrade` read no answer of question 10. Only the key `agents-skills` lasts.

## Risks

- The slice `class-floor` is not merged at the time of this plan. `src/floor.rs`, `Keyed::read`, `tests/class_floor.rs` and the list of rule 6 in `docs/config.md` come from it. If its names change before the merge, t10 and t16 use the merged names, with the same rule.
- The level `none` stops the harness in more than one place: `harness::check`, `generated_files`, `plan_harness`, the filter of the harness check in `check` of `src/main.rs`, and 3 filters and the planned check of `src/upgrade.rs`. A place that t11, t14, t15 or t17 does not change gives no copy or no scan at the level `none`. The tests of the level `none` in t6 and t8 cover each place.
- `plan` of `src/harness.rs` counts the listing bytes over `generated_files`. With the copies in that list, the count would double. Rule 6 forbids it, and a test of t6 holds the bytes that `init` prints.
- `refuse_ignored` of `src/init.rs` refuses a generated path that git ignores. A project that ignores `.agents/` gets this error with the key, as for `.claude/`.
- The default of rule 9 changes the output of `init` in `standard` and `strict` for a repository with only `CLAUDE.md`. The demo of CI and the quickstart change in t18. The projects of `examples/` have no such case, and `tests/examples.rs` guards them. The `git add` line of the quickstart names `AGENTS.md`, which `init` always writes in `standard` and `strict` after this change.
- The removal of rule 5 is new for `init` with a configuration and for `upgrade`. It acts only with `agents-skills = false`, and only on a copy with no hand edit.
- A project that had hand files at the 12 paths before it set the key changes its code tree once. The `tree` of the record of a started change then differs, and `accept` runs again (D109).
- The upgrade note shows for most projects of `standard` and `strict` with a `[harness]` table. This follows D108 and Q1.
- The result of t1 holds for the versions that it names. Codex and Gemini CLI change often, and the docs give the date and the versions.
- t1 adds a scratch folder to the trusted folders of Gemini CLI on the machine of the build, and removes it after. The result records both steps.
- `max-started` is 3. The `finish` of `agents-skills` comes in its own pull request after the merge of the code, before a fourth slice starts.

## Proof

Each test fails before the change, unless it says "guard". "Before" is the binary of the base.

- Rules 1, 2 and 7: `init --answers` with `profile = "standard"`, `adapters = ["agents-md", "claude-md", "skill", "agents-skills"]` and `harness = "lean"` writes `agents-skills = true`, `.agents/skills/spec-dna/SKILL.md` and a copy of each skill of `skills`. `cmp` of each copy with its file in `.claude/skills/` and in `tests/golden/harness/skills/` is equal. Before: exit code 2, ``adapter `agents-skills`: use agents-md, claude-md, skill or none``.
- Rule 2, the level `none`: with `harness = "none"` and the value, `init` writes `[harness]` with `level = "none"`, `agents-skills = true` and `skills`, and only the files of `.agents/skills/`. `check` gives SD504 after a copy is deleted. Before: exit code 2.
- Rules 3 and 6 (guard): with no key, `init` and `upgrade` write no file in `.agents/`, and `git diff <base> -- src/harness_text.rs tests/golden/harness/` is empty.
- Rule 4: with `true`, `init` keeps an edited copy and prints `kept <path>: edited by hand (SD501)`, and a file with no marker at the path of a copy gives exit code 2 with the message of a skill path. Before: exit code 3, because the key is unknown.
- Rule 12: `init` with a configuration that sets `agents-skills = true`, and `upgrade` of such a project, write `.agents/skills/spec-dna/SKILL.md` when it is absent. Before: exit code 3.
- Rule 5: with `false`, `init` removes each unedited copy and prints `kept <path>: edited by hand (SD501)` for an edited one. Before: exit code 3, because the key is unknown.
- Rule 8 and rule 21 (guard): the golden files of `tests/golden/agents-skills/lite/` and `tests/golden/lite-outputs.txt` do not change, and the prompt of question 10 in `lite` is `Agent adapters (agents-md, claude-md, skill, none)`.
- Rule 9: `init --non-interactive` in `standard` in a repository with only `CLAUDE.md` writes `AGENTS.md` with the line. Before: no `AGENTS.md`. In `lite`: no `AGENTS.md` (guard).
- Rule 11: `init --reconfigure --non-interactive` on a file with no key adds no key (guard). An answer without the value on a file with `true` writes `agents-skills = false`. Before: exit code 3.
- Rule 13: `upgrade` of a `standard` project with `[harness]` and no key prints `note: set [harness] agents-skills = true to write the skills also into .agents/skills/, which Codex and Gemini CLI read`. Before: no line. A `lite` project: no line (guard).
- Rules 14 to 16: with `true`, an edited copy gives SD501, an old copy SD502, and an absent copy SD504, also at the level `none`. With `false`, each left copy gives SD502. With no key, a copy with any text gives no finding (guard). The fix texts of `src/diag.rs` do not change (guard: `git diff <base> -- src/diag.rs` is empty).
- Rule 17: a copy that the base already reports gives a finding that is not new, so `check` with no option exits with 0 for it. An edited copy that is not staged gives no SD501 with `--staged`, and an untracked edited copy gives SD501 in the working tree. Before: no finding in each case.
- Rule 18: in a root `.`, the 12 paths give no SD303, SD304 or SD305, with and without the key. Before: SD303 for each copy.
- Rule 19: a commit that sets `agents-skills = true` and adds the copies gives no SD503, and the commit that sets `false` and removes them gives no SD503. Before: exit code 3. With no key, SD503 counts a copy (guard). SD913 does not report a copy with the key, and reports it with no key (guard).
- Rule 20: with `large-change = { files = 2, lines = 1000 }` and the key, a change of 1 code file and 9 copies gets no row `size` from `classify --json`. With no key, the row applies (guard).
- Rules 22 and 23: `/private/var/www/spec-dna-lab/session-44/dup/result.md` gives the entries of the shared name for `codex` and `gemini`, and `init --non-interactive` in `standard` writes no key `agents-skills`.
- Rule 24: `grep -n '^## What each agent gets' docs/agents.md` finds the section, and `grep -c 'text only' docs/agents.md` counts one row or more for each control of the table of D111 that rests on text. Before: no section.
- The demo: `scripts/demo-replay.sh` passes with the tree binary.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result `accepted`.
