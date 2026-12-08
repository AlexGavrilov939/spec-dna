---
status: approved
---
# A wrapper that does not break, and notes that name each fact: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules.

Rule 1: With an absent or empty `[evidence] reports`, `evidence run -- <program> [<arg>...]` starts the program with no shell and with its standard streams. It reads no report and writes no stamp. After the program ends, it prints on stderr: ``spec-dna: warning: `evidence run` stamped nothing: `[evidence] reports` in spec-dna.toml is absent or empty; set it to the globs of the report files (docs/guides/change.md#turn-the-reports-on-in-2-pull-requests)``. Its exit code is the exit code of the program, and a code outside 0 to 255 gives 1. A signal that ends the program gives exit code 1, and a program that cannot start gives exit code 4, as with the key. With `--json`, the last line of stdout is the object of 0.9.0 with `stamped` 0, `tree` `null`, `exit` the code of the program, `pass`, `fail` and `skip` 0, and `reports` and `kept` empty. Without `--json`, the command writes nothing on stdout. With a key that is not empty, the command does not change: a program that fails gives exit code 1.

Rule 2: `evidence stamp` with an empty key does not change: exit code 3. Its message names the guard, as in 0.9.0.

Rule 3: `upgrade` prints one note when the configuration that it leaves has an absent or empty `[evidence] reports` and a tracked file calls `evidence run` or `evidence stamp`. A call is a line with the words `evidence` and `run`, or `evidence` and `stamp`, with only spaces or tabs between them, whose first character that is not a space is not `#` and does not start `//`. Markdown files, `spec-dna.toml` and files under `.spec-dna/` do not count. The note names each such file: ``note: `[evidence] reports` is empty, and these files call `evidence run` or `evidence stamp`: <files>; `evidence run` runs its program and stamps nothing, and `evidence stamp` exits with code 3 (docs/guides/change.md#turn-the-reports-on-in-2-pull-requests)``. The note follows the rule of the other notes of the project: with an empty plan of `upgrade`, it does not show.

Rule 4: `finish` and `finish --dry-run` search the tracked and the untracked files that git does not ignore for the path of the folder of the change, `<intent folder>/<slug>`, followed by a character that is no letter, digit, `-` or `_`, or by the end of the line. They skip the documents of the corpus, the folder itself and `.spec-dna/`. For one or more lines, they print on stderr before any write: ``warning: <n> line(s) in files that are no documents name the folder `<folder>`, which `finish` deletes; edit each one:`` and then, for each, one line with 2 spaces and `<path>:<line>`. The warning stops nothing and changes no exit code and no JSON.

Rule 5: In the fourth note of `upgrade` (`docs/commands.md`, section `upgrade`), the note on test gates and rule files, a file that the list takes because of its name (a runner file, a file with the prefix of a gate, or a rule file of an agent) shows as `**/<file name>`, and `.config/nextest.toml` shows as `**/.config/nextest.toml`. A path that the list takes because of its full path, and a rule folder, show as before. Each proposed text shows once. The limit of 8 and `and <n> more` count the proposed texts. The count at the start still counts files.

Rule 6: The text of `classify` prints one line for each row that applies, with no line `and <n> more`. `classify --json`, `next`, `status`, their JSON and the message of SD917 do not change.

Rule 7: `check --reports` with an absent or empty `[evidence] reports` gives the note of the covered requirements in draft documents, with the text of 0.9.0, when a code of the group `proof` or `reports` is on. `check --json --reports` then has the field `draft_covered`. A `check` with no `--reports` does not change. `status` already gives the count with no key, and the reference page says so. `lite` shows no note.

## Interfaces

- None: no interface document describes these commands, and reference pages describe them. The contract that changes is the exit code of `evidence run` with an empty key (rule 1). The new text outputs are rules 3, 4 and 7. With no key, the field `tree` of `evidence run --json` is `null`, where it is a string with the key. No code, key, command, option or JSON field name is new.

## Decisions

- [[adr/0006-change-lifecycle]]
- [[adr/0024-test-report-as-evidence]]
- [[adr/0036-limits-of-0-8-1]]
- [[adr/0040-the-class-floor-and-classify]]

## Concerns

- [x] A wrapper with no key now passes where it failed. A project that expects a stamp learns it later, at `finish` or `check --reports`. Resolved: the warning of rule 1 names the key on each run, and a project with an empty key has no check of the reports.
- [x] The search of rule 3 reads words, not a parsed command, so a string of a program can match. Resolved: the note names files for a person to read, and it stops nothing.
- [x] The search of rule 4 finds only the full path of the folder, not a relative link. Resolved: a stated limit. A relative link from code to a change folder is rare, and a search of the slug alone gives false matches.

- [x] `**/<file name>` also matches a vendored, generated or fixture folder that the detection skips, so an edit of a fixture can give the row `watch`. Resolved: the note only proposes, and the person edits the glob.

## Open questions

- [x] Q1: does `evidence stamp` also exit 0 with an empty key? Answer: no. It runs no program, so a success would claim a stamp that does not exist. The owner asked to decide it for `evidence run`.
