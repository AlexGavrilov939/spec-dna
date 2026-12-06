---
status: approved
---
# The carry-over fixes of 0.8.2: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. Section 5 of [the design of 0.9.0](../../design/0.9.0.md) gives the reasons.

Rule 1: The draft count is the number of requirements of the documents with the status `draft` that a full `covers:` tag names. A requirement with 2 or more tags counts once. A partial tag does not count.

Rule 2: When `check` reads the test reports and the draft count is above 0, it prints ``note: <n> covered requirement(s) are in draft documents; the reports do not check them`` on stderr after the summary line, as its other notes. `check --json` then has the number field `draft_covered`, after `binds`. Else the note and the field are absent.

Rule 3: `status` ends with the line `drafts: <n> covered requirement(s) in draft documents` when 3 facts are true. The draft count is above 0. A code of the group `proof` or `reports` is on. The change policy is not `none`. `status --json` then ends with the number field `draft_covered`. Else both are absent, so `lite` prints neither.

Rule 4: SD105 skips a tag that names the requirement of an `ADD` line of an accepted change. Where SD105 is on, `check` prints one note for each such change, in each profile. The note goes to stderr after the summary line: ``note: <n> `covers:` tag(s) name requirements that the change `<slug>` adds; `spec-dna finish <slug>` creates them``. `<n>` counts the skipped tags of the change, full and partial. The notes follow the order of the slugs. `check --json` then has the field `notes` before `documents`: an array of `{"code":"SD105","slug":"<slug>","count":<n>,"text":"<note>"}`, where `text` is the note with no prefix `note:`. With no note, the field is absent. A note changes no exit code.

Rule 5: The stage `build` of `next` and `status` also ends when 5 facts are true. The plan is `approved`. Each task of `Order` is closed. The base is known. No file of `Files` differs from the base. A commit of the first-parent line of `HEAD` holds the work. Such a commit is in the base, and it is the commit of that line that adds `plan.md` of the change, or a later commit of the line. A commit that is not in the base does not count. Its diff against its first parent changes a file of `Files` outside the folder of the change, as the stage reads `Files`. The same diff changes a file of the folder of the change. Then ``[x] the files of `Files` are in the base already (since <short sha>) [skill: execute]`` replaces ``[x] a file of `Files` differs from the base``. `<short sha>` is the first 12 characters of the newest such commit. The next stages follow 0.8.2, so the stage `deploy` ends with the line of `finish`. With no such commit, or in a shallow clone, the lines of 0.8.2 stay.

Rule 6: `upgrade` adds `return-states = []` as in 0.8.2. No state runs when `subagent-card` is not `true`, `fix-limit` is absent or `0`, and `skills` has no `execute` or the profile is `lite`. Then the note is ``note: <n> agent files of the project: upgrade wrote [harness] return-states = []; no hook or skill of this project uses the states, so nothing changes now``, and the line changes no generated file. Else the note of 0.8.2 stays. The edit line of the report and the exception of SD503 stay.

Rule 7: A read command on a tree whose pin differs from the binary, and that runs no binary of the pin, prints 2 lines on stderr. The first is ``spec-dna: warning: spec-dna.toml pins <pin>, this binary is <version>; this output follows the rules of <version>``. The second starts with 2 spaces and names the next step, by the first case that matches. A tree binary: ``this is a tree binary; it runs no binary of the pin``. A pin that is not 3 numbers: ``the pin <pin> is not a version; run spec-dna upgrade``. A newer pin: ``install spec-dna <pin> on PATH``. An older pin of the minor line: ``install <pin> for its rules: <versions>/<pin>/bin/spec-dna``, where `<versions>` is the real folder when spec-dna knows it. An older pin of another minor line: ``run spec-dna upgrade to move the pin to <version>``. One function of `src/config.rs` takes the version of the binary as an input and gives the 2 lines. The stdout and the exit code do not change.

Rule 8: The dispatch to the binary of the pin reads the key `spec-dna` as TOML reads it, so a key in quotes selects the binary of the pin. A text that is not TOML gets the line scan of 0.8.2. The other reads of the pin line keep 0.8.2: `Repo::parse_config`, `is_pin_line`, `pin_upgrade_only_change`, `upgrade` and the acceptance record.

Rule 9: A tree binary reads no file of the folder of the versions. So a file there that is no program gives exit code 3 for a gate and the warning of rule 7 for a read. The message of exit code 3 then has no line "Or install it in", because the file exists. Another binary keeps exit code 4.

Rule 10: No root reads a file that `init` or `upgrade` writes whole, whatever the keys. `Config::is_excluded` gives this rule. The paths are the adapter skill `.claude/skills/spec-dna/SKILL.md`, the files of the 11 workflow skills, and the 3 skill paths of 0.6. They are also the files of the generated agents in `.claude/agents/`, the team page `model-team.md` and the 2 agent paths of 0.5. A `REVIEW.md` that `[harness]` writes stays out, as in 0.8.2. A link to such a file still resolves.

Rule 11: After the parse, `Corpus::build` reads `AGENTS.md`, `CLAUDE.md` and `REVIEW.md` of the top folder. It keeps such a file as a document in 2 cases: the front matter has the key `type`, or a pointer of `[conventions]` names the file. Else it leaves the file out, with no finding. Each corpus comes from `Corpus::build`, so `check`, `status`, `finish` and the proofs of `upgrade` and `import` agree. The callers that see only a path keep the view of 0.8.2 for these 3 files.

Rule 12: When `upgrade` adds both `card-agents` and `return-states`, it writes `card-agents` first in `spec-dna.toml`, as `init` does. Thus `init --reconfigure` after `upgrade` writes the same `spec-dna.toml`. The edit lines and the notes of the report keep the order of 0.8.2.

Rule 13: When `init` or `upgrade` removes the handlers of a hook that is off from `.claude/settings.json`, it removes the key of the event if its list is then empty. This also removes the `"SubagentStop": []` that 0.8.2 left. The object `hooks` stays.

Rule 14: In `lite`, a project with draft documents and their tags, and with no case of rules 4 to 13, gets the output of 0.8.2 from `check --all`, `check --all --json`, `check --reports --all`, `status`, `status --json`, `next` and `next --json`. Rules 4 to 13 apply in `lite` (Q20 (a)).

## Interfaces

- None: no interface document describes these commands, and reference pages describe them. The contracts that change are the notes of `check` and the fields `draft_covered` and `notes` of `check --json` (rules 2 and 4), the line `drafts:` and the field `draft_covered` of `status` (rule 3), the stage line of `next` and `status` (rule 5), the note and the order of `upgrade` (rules 6 and 12), the warning of a read command (rule 7), the dispatch and an exit code of a tree binary (rules 8 and 9), the documents of a root (rules 10 and 11), and `.claude/settings.json` (rule 13). No code, key, command, option or exit code is new.

## Decisions

- [[adr/0001-information-model]]
- [[adr/0003-distribution]]
- [[adr/0006-change-lifecycle]]
- [[adr/0013-self-hosting]]
- [[adr/0024-test-report-as-evidence]]
- [[adr/0036-limits-of-0-8-1]]

## Concerns

- [x] D129 puts the note before the summary, and each note of `check` prints on stderr after it. Resolved by rule 2.
- [x] `notes` of `check --json` holds objects, and `notes` of `status --json` holds strings. Resolved: 2 commands, and `docs/commands.md` describes each.
- [x] D132 names no base, and `added_at` reads each parent. On a branch with no known base, the line could be false. Resolved by rule 5: a known base, an empty diff and the first-parent line only.
- [x] D132 reads a code path of `Files`, so a change with only documents in `Files` stays in `build`, as `0-9-0-design` does at this base. Resolved by rule 5: it reads `Files` as the stage of 0.8.2 does.
- [x] In `lite`, `execute` has the frozen text of 0.7.1, and the team page reads the states only through the card and `fix-limit`. Resolved by rule 6, and a test asserts that only `spec-dna.toml` changes.
- [x] The design gives the order of 2 keys to `init`. The cause is `repair_states` of `upgrade`, which writes `return-states` first. Resolved by rule 12, with `core-engineer`. A project that got both lines from the `upgrade` of 0.8.2 sees them swap once.
- [x] The tests of an older pin of the minor line skip at a version `x.y.0`. Resolved by rule 7: the unit tests give the version as an input.
- [x] A pin before 0.4.0 gets the last case of rule 7. Resolved: `upgrade` then names the first step.
- [x] Rule 8 reads the quoted key only in the dispatch, as D134 says. Resolved: the CHANGELOG states the other reads as a limit.
- [x] ADR 0001 lets the configuration set the excluded paths. D44 of the design of 0.6.0 kept tool files out of each root with no amendment. Rules 10 and 11 keep each sentence of ADR 0001 true. Resolved: no amendment, unless the owner asks for one before the code.
- [x] D136 names `.agents/skills/` and the copy of the adapter skill, which this base does not have. Resolved: the slice `agents-skills` adds them to rule 10.
- [x] A unit test of `src/config.rs` asserts that an unused skill path stays in a root. Resolved by the plan: the test task of rule 10 changes 2 asserts.
- [x] A corpus that used an untyped `AGENTS.md`, `CLAUDE.md` or `REVIEW.md` as a document adds `type`. Agent files of the project stay documents. Resolved: Q20 (a), and the CHANGELOG names both.
- [x] #154, #115 and #69 need no code. Resolved by the proof of the plan.

## Open questions

- [x] None. The owner answered Q16, Q17 and Q20 on 2026-12-05.
