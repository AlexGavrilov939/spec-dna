---
status: approved
---
# The neutral form of the skills: `.agents/skills/` and the key `agents-skills`: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. It sets these rules. The names D107 to D111, D119, D136, F1 to F69 and Q1 to Q25 are the names of [the design of 0.9.0](../../design/0.9.0.md). "The base" is the binary and the code of the base of the change. "The 12 paths" are `.agents/skills/spec-dna/SKILL.md` (the adapter copy) and `.agents/skills/spec-dna-<skill>/SKILL.md` for each of the 11 names of `Skill::ALL` (the workflow copies).

### The key and the copies

Rule 1: `[harness] agents-skills` is a boolean. A value that is not a boolean gives exit code 3 with the message ``` `harness.agents-skills` must be true or false ```. A file with no key has no key: the key has 3 states, as `subagent-card` has. `init` writes the key in `[harness]` after the line `review-md`, only when the configuration has the key.

Rule 2: With `agents-skills = true`, `init` and `upgrade` write these copies, each a real file and no symbolic link:

- `.agents/skills/spec-dna/SKILL.md`, with the bytes of `.claude/skills/spec-dna/SKILL.md` that the configuration generates (`adapters::skill_file_for`). It has the block marker of the adapter. It is written whatever the answer of question 10 for `skill`.
- `.agents/skills/spec-dna-<skill>/SKILL.md` for each skill of `skills`, with the bytes that the configuration generates for `.claude/skills/spec-dna-<skill>/SKILL.md`: the front matter, the body and the harness marker. At the level `lean` or `full`, each skill goes into both folders, and the 2 files are equal byte for byte. At the level `none`, the skills of `skills` go into `.agents/skills/` only, and the harness writes no other file and no line.
- In `lite`, the copies have the text of 0.7.1, as the Claude Code form has.

Rule 3: With `agents-skills = false` or with no key, `init` and `upgrade` write no file in `.agents/`, and each skill file and each file of the harness has the bytes of the base. Only the default of rule 9 changes what a new configuration of `standard` or `strict` writes with no key.

Rule 4: With `agents-skills = true`, `init` keeps a copy with a hand edit and prints ``kept <path>: edited by hand (SD501)``, as for `.claude/skills/`. A file with no marker at the path of a copy stops `init` with exit code 2 and the message of the base for a skill path (``<path> exists, and spec-dna did not generate it; ...``). With `true`, only `init --reconfigure` removes a workflow copy of a skill that `skills` no longer lists, as for `.claude/skills/`. A folder that is empty after a removal goes too.

Rule 5: With `agents-skills = false`, `init` (also with `--reconfigure`) and `upgrade` remove each copy of the 12 paths that has no hand edit, and keep a copy with a hand edit with the line of rule 4. With no key, they do not read `.agents/skills/`.

Rule 6: The copies change no skill text, description, agent text, card, line or marker form. Each `h:` hash stays, so each verdict and each frozen hash of `docs/evals.md` stays valid (D110, Q2). The text of `review` keeps its bytes. The listing bytes that `init` prints for Claude Code count `.claude/skills/` only, so they do not change.

### Question 10 of `init`

Rule 7: In `standard` and `strict`, question 10 has the new value `agents-skills`. The prompt is `Agent adapters (agents-md, claude-md, skill, agents-skills, none)`. An unknown value gives exit code 2 with ``adapter `<w>`: use agents-md, claude-md, skill, agents-skills or none``. The answers key `adapters` takes the value. The value writes `agents-skills = true` and the copies of rule 2. The values `skill` and `agents-skills` are independent.

Rule 8: In `lite`, question 10 has the prompt, the values, the parse and the error message of the base, byte for byte. The value `agents-skills` is unknown there: the answers key `adapters = ["agents-skills"]` gives exit code 2 with ``adapter `agents-skills`: use agents-md, claude-md, skill or none``. `init` writes no key in `lite`. `init` and `init --reconfigure` keep a key that a person set by hand in a `lite` file, with its value, and write the copies that it asks for.

Rule 9: The default of question 10 in a new configuration:

- `standard` and `strict`: `agents-md`, `claude-md` and `skill`. So a new configuration of these profiles writes the line of `AGENTS.md` also when `CLAUDE.md` exists and `AGENTS.md` does not. Claude Code reads `AGENTS.md` only with no `CLAUDE.md` (F18), so a request of Claude Code gets no byte more.
- `lite`: the default of the base: `claude-md` and `skill`, and `agents-md` when `AGENTS.md` exists or `CLAUDE.md` does not exist.
- No profile has `agents-skills` in the default (rule 23).
- The preset of the profile sets this default, as it sets the defaults of the questions 4, 5, 12, 13 and 14. `import` does not use the defaults of question 10, so it does not change.

Rule 10: With the value `agents-skills` and the level `none` (question 12), `init` writes `[harness]` with `level = "none"`, `agents-skills = true` and `skills`. The list is the list of the skills that are on by default in the release (ADR 0023), because the parts prompt of question 12 does not run at the level `none`.

Rule 11: `init --reconfigure` asks question 10 with the default of the base, and adds `agents-skills` to the default only when the file has `agents-skills = true`. So a reconfigure with no terminal adds no key and never turns `false` into `true`. In `standard` and `strict`, an answer without the value, for a file with `agents-skills = true`, writes `agents-skills = false` and keeps the key. An answer with the value writes `true`.

Rule 12: `init` with a configuration and `upgrade` keep the limit of the base: they read no answer of question 10, and they write `claude-md`, `skill`, and `agents-md` when `AGENTS.md` exists or `CLAUDE.md` does not (`adapters_of`). They also write the adapter copy with `agents-skills = true`, and remove it by rule 5 with `false`.

### `upgrade`

Rule 13: `upgrade` adds no key (Q1). For a project of `standard` or `strict` whose `spec-dna.toml` has a table `[harness]` and no key `agents-skills`, and when the plan of `upgrade` is not empty, it prints one line: `note: set [harness] agents-skills = true to write the skills also into .agents/skills/, which Codex and Gemini CLI read`. A project of `lite`, a project with the key, and a file with no table `[harness]` get no line. With `agents-skills = true`, `upgrade` writes each copy at the text of the new version, and keeps and names a copy with a hand edit.

### The check

Rule 14: With the key set, `true` or `false`, SD501, SD502 and SD504 scan the workflow copies of `.agents/skills/` as they scan `.claude/skills/`, at each level, also `none`. `check` compares each copy with the text that the configuration generates, so a difference between the 2 folders is SD501 or SD502 of one copy, and no new code exists. In detail:

- With `true`, an absent workflow copy of a skill of `skills` gives SD504 with the message of an absent skill file of the base, at the path of the copy.
- A workflow copy with the harness marker that the configuration does not generate gives SD502, or SD501 with an edit, with the messages of the base. With `false`, this is each workflow copy.
- A file with no marker at the path of a workflow copy gives SD504 with `true` for a skill of `skills`, as for `.claude/skills/`. Else it is a file of the project.
- With no key, `check` does not read `.agents/skills/`, as in the base.

Rule 15: With the key set, the adapter check reads `.agents/skills/spec-dna/SKILL.md`:

- With `true`, a copy gives SD501 for an edited block and SD502 for a block that differs from the text of the configuration, with the messages of `.claude/skills/spec-dna/SKILL.md`. An absent copy gives SD504 with the message `the generated file is absent (the copy of the adapter skill)`.
- With `false`, a copy with the block marker gives SD502 with the message ``the configuration does not generate this file; run `spec-dna init --reconfigure` to remove it``, or SD501 with the message of the base for an edited file that the configuration does not generate.
- With no key, the adapter check does not read the path.

Rule 16: The fix texts and the severities of SD501, SD502 and SD504 in `src/diag.rs` do not change, so no output of `lite` changes. The rows of `docs/diagnostics.md` name the copies.

Rule 17: The checks of the base read the copies with the configuration of the base, as the harness checks do, so a copy that the base already reports gives no new finding. The working tree, `--staged` and `--base` read the copies as they read `.claude/skills/`, and an untracked copy counts in the working tree.

### The files of the tool

Rule 18: A root reads none of the 12 paths, whatever the key (D136). `Config::is_written_whole` gives this rule, next to the paths of the base.

Rule 19: With `agents-skills = true`, the 12 paths are files of the tool. `init::is_tool_file` reads the key of the configuration that it gets:

- SD503 does not count a path of the 12 when the configuration of the head or of the base sets `agents-skills = true`. Thus the commit of `init` or `upgrade` that writes the copies, and the commit that sets `false` and removes them, give no SD503.
- SD913 does not report a path of the 12 when the configuration of the head or of the lifecycle base sets `agents-skills = true`.
- The code tree (`tree::is_code_path`) leaves the 12 paths out when the configuration that the command reads sets `agents-skills = true`.
- With no key and with `false` in both, each rule of the base holds: SD503 counts such a path, SD913 reports it, and the code tree holds it.

Rule 20: The rows `watch` and `size` of the class floor do not count a path of the 12 when the configuration of the head or of the base sets `agents-skills = true` (`floor::Tools::is_written_whole`). An item of `Files` that names a path of the 12 does not count then either. With no key, the paths count, as each other path does. The row `path` reads each path as in the base.

### `lite`, the default and the docs

Rule 21: In `lite` with no key, no output of an existing command changes: the prompt and the errors of question 10, the file and the files that `init` writes, the output of `upgrade`, and the output of `check`. 2 outputs can change in `lite`: the root rule of rule 18, a fix that applies in each profile (Q20), and the output for a key that a person set by hand.

Rule 22: The duplicate test of Q7 test 1 runs first in this slice, on the agents of the machine of the build: `codex` and `gemini`. Its fixture has one skill name in both `.claude/skills/` and `.agents/skills/`, and one name in each folder alone. For each agent, the result names the folders that it reads and the number of entries of the shared name. The result goes to the lab folder of the session, `/private/var/www/spec-dna-lab/session-44/dup/`, and not to the repository. The free checks run first: `gemini skills list` in a scratch folder that Gemini CLI trusts, and `codex debug prompt-input`. Only when `codex debug prompt-input` shows no skill does one `codex exec` call run, with a cap of 15 USD.

Rule 23: The key is a key of a project, and the test is a test of the agents. One project can have each agent. Thus `init` writes `agents-skills = true` in a new configuration only when the test shows one entry for each name in each agent that reads both folders. Copilot, Amp, opencode and Cursor read both folders (F22, F23, F24), and the machine of the build cannot run them. So the default stays off in 0.9.0, whatever the result of rule 22. The docs name the 4 agents, the worst case of 1,059 to 1,431 bytes more in each request, and the advice to set `agents-skills = false` for a team of these agents and Claude Code.

Rule 24: `docs/agents.md` gets the section "What each agent gets", with the table of D110 (the 4 places of Claude Code words in the skill texts) and the table of D111 (each control of the Claude Code adapter and what another agent has). Each row of a control that rests on text says "text only". The page also says that Gemini CLI reads `GEMINI.md` and reads `AGENTS.md` only when `context.fileName` names it (F65), and it states the result of rule 22 as a limit. `docs/harness.md` says that the copies are generated files and that SD501 reports an edit.

## Interfaces

- None: no interface document describes these commands. The docs pages below hold the contracts of the change.

### The contracts

- The key `[harness] agents-skills`: `docs/config.md`, `schema/spec-dna.schema.json`, `docs/profiles.md` (what `init` writes for each profile).
- The value `agents-skills` of question 10 and of the answers key `adapters`, the prompt and the error message of rule 7, the default of rule 9, `--reconfigure` and the level `none`: `docs/init.md`, `docs/commands.md` (the adapters of `init`).
- The generated files of rule 2, the `kept` line of rule 4 and the removals of rule 5: `docs/init.md`, `docs/harness.md`.
- The `note:` line of `upgrade` (rule 13): `docs/init.md`, section "Upgrade".
- SD501, SD502 and SD504 with a wider scan, the message of rule 15, SD503 and SD913 with 12 more files of the tool, and the root rule of rule 18: `docs/diagnostics.md`.
- The tool-file rule of the rows `watch` and `size`: `docs/config.md`, the table `change`.
- `init --json` lists the copies in `files`. No new field.
- No new code, no new JSON field, no change of a hash, an id, the cache format or `PARSER_VERSION`. No new dependency.

## Decisions

- [[adr/0038-the-neutral-form-of-skills-and-instructions]]

## Concerns

- [x] Q24 says "only after test 1 of Q7 passes" and names Copilot and Cursor. The owner clarified on 2026-12-06 that the key is a project key and the test is about the agents. Resolved by rule 23: each agent that reads both folders must pass, and an agent that the build cannot run keeps the default off. Amp and opencode state one entry for each name (F24), but no test here shows it, so they count as not tested.
- [x] The design gives line numbers of v0.8.2. At this base, after `carry-fixes`: `harness::check` is at `src/harness.rs:2978`, and its return at the level `none` at `:2981` (the design says `:2973`). `is_excluded` is at `src/config.rs:2288`, and `Config::is_written_whole` at `:2281` (the design says `:2238` and `:2242`). The default of question 10 is at `src/init.rs:990-996` (the design says `:989-995`), and `adapters_of` at `:4796-4811` (the design says `:4797-4810`). The other references of section 1 hold. Resolved: the plan names functions, not lines.
- [x] D109 says that `writes_doc` and `detect` cover neither `.agents/skills/` nor "the other files that `init` writes". The second part is stale: `carry-fixes` added `Config::is_written_whole`. The 12 paths are the only gap of D136. Resolved by rule 18.
- [x] The task names `src/config.rs` for the key. `Harness::parse` and `toml_section` in `src/harness.rs` read and write each key of `[harness]`. `src/config.rs` holds the schema test of the keys and the root rule. Resolved by the plan.
- [x] D109 calls SD504 "changed text". A new fix text in `src/diag.rs` would change each SD504 in `lite` too. Resolved by rule 16: only the rows of `docs/diagnostics.md` change, and rule 15 gives a new message only for the adapter copy, which needs the key.
- [x] D109 says that the adapter check compares the adapter copy "when the tree has it", and also that with no key nothing scans `.agents/skills/`. Resolved by rule 15: the adapter check reads the copy only with the key set, so a current corpus gets no new finding.
- [x] ADR 0038 and D109 say that `init` removes an unedited copy with `false`. In the base, only `init --reconfigure` removes a file, and `docs/init.md` says so. Resolved by rule 5: `init` in each mode and `upgrade` remove such a copy. This is a new exception to the rule of the base, and `docs/init.md` names it.
- [x] D119 says that a copy never counts for the rows `watch` and `size`, and ADR 0038 says that the 12 paths are files of the tool only with `agents-skills = true`. Resolved by rule 20, which follows the ADR: the key of the head or of the base, as for SD503.
- [x] The default `agents-md` of rule 9 (ADR 0038) costs more than the design says. A repository with only `CLAUDE.md` gets a new `AGENTS.md` in `standard` and `strict`. The demo of CI (`scripts/demo-replay.sh`, run by `.github/workflows/build.yml`) fails on such a file, the "Start" block of `docs/quickstart.md` does not add it to its commit, and `tests/cli.rs` holds the rule of the base. Resolved by the plan: these files change, and the owner can refuse the default at the approval of this spec.
- [x] ADR 0038 has gaps that this change does not amend. It says "A live test before the build measures it", and the machine of the build cannot run the 4 agents that read both folders. It gives no rule for a key that a person set by hand in `lite` at `--reconfigure`: its rule "an answer without the value writes `false`" would turn that key off, because `lite` hides the value. It gives no rule for the value `agents-skills` in an answers file of `lite`. It does not say which key the rows `watch` and `size` read. Rules 8, 20 and 23 decide these points. The owner decides if ADR 0038 gets an amendment.
- [x] D108 gives the note of `upgrade` for each project of `standard` or `strict` with no key. A file with no table `[harness]` cannot take the key alone, because `level` is necessary. Resolved by rule 13: the note needs a table `[harness]`.

## Open questions

- [x] None.
