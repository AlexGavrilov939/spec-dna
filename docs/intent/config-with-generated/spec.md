---
status: approved
---
# A configuration change and the files that it generates may go together: spec

## Delta

None. This repository has no layer of requirements. The change sets the rules below. Each rule names the text that holds its detail. If a rule here and that text differ, that text is correct.

### `init --reconfigure` keeps the file (ADR 0061)

Rule 1: `init --reconfigure` changes `spec-dna.toml` by edits of its text. Each byte outside a changed key stays: the comments, the blank lines, the order of the keys and of the tables, the line ends and the end of the file. It changes only the keys whose value differs from the value of the answers.

Rule 2: a key that the answers add goes into the table that holds it. A key that the answers remove goes with its line. A new table goes at the end of the file.

Rule 3: if an edit is not possible (for example, an array of tables with another number of entries), `init` writes the whole file as in 0.10.4, and the preview says `replaced; comments of the old file are lost`. In each case, the written file gives the same configuration as the whole text that `init` renders.

Rule 4: with the answers that the file already holds, a run writes no byte of `spec-dna.toml`, also when the file has comments.

### SD503 reads the generated files (ADR 0061)

Rule 5: the exceptions of 0.10.4 stay and come first: a new `spec-dna.toml`, a base before 0.6.0, the pin line in a tree binary, and the edit of `upgrade`.

Rule 6: for each other path of the diff, SD503 sorts it in one of 3 classes:

- A path that `init` writes from an answer and not from the configuration does not count: the 2 hook files, a file whose name starts with `spec-dna`, and the starter files of the evals. This is the rule of 0.10.4.
- A path that `init` or `upgrade` writes for the adapters and the harness (the list of 0.10.4) is a generated file. It does not count if its state in the head equals its state in the run of rule 7. The state is its bytes, or its absence. If the states differ, it counts.
- Each other path counts, as in 0.10.4.

Rule 7: the run is `init --reconfigure --non-interactive` of the same binary, in a scratch copy of the tracked files of the base commit, with the `spec-dna.toml` of the head. The copy is in a folder of the temporary folder of the system, and it is removed after the run. The run writes nothing in the repository. It runs only when the diff has a path of the second class.

Rule 8: a generated file that the run writes and the diff does not hold gives no SD503. SD502, SD504 or SD509 report it in the head tree.

Rule 9: if the run gives no result, SD503 reads the paths as in 0.10.4, and the message says why the run did not give a result. Examples are a head pin that is not the version of the binary, a `spec-dna.toml` that does not parse, an exit code of `init` that is not 0, and a base commit that git cannot read.

Rule 10: the message names the first path that counts. If generated files differ from the run, it says how many.

### SD509 `generated-disagrees-with-config` (ADR 0061)

Rule 11: SD509 is a warning in `standard` and `strict`, and off in `lite`. It is in no group (ADR 0003). It reads `.claude/settings.json` when the harness level is not `none`, and the file is a JSON object.

Rule 12: SD509 reports a handler `spec-dna hook <name>` in `hooks` when the configuration turns that hook off. It skips `return-state` when the card hook is on, because SD502 reports it. The message names the file, the JSON path and the key that turns the hook off.

Rule 13: SD509 reports `env.CLAUDE_CODE_SUBAGENT_MODEL` when the file has it and the configuration sets no model for the role `helper`. The message names the value of the file.

Rule 14: SD509 reports nothing that SD501, SD502, SD504 or SD505 report. The base comparison of the gate applies as for SD502: a finding that the base has is not new.

### Documents

Rule 15: `docs/diagnostics.md`, `docs/profiles.md`, `docs/commands.md`, `docs/config.md` and `docs/init.md` state the rules above and their limits. `CHANGELOG.md` has 3 entries under `[Unreleased]`.

## Interfaces

- None: no interface document describes these commands, and reference pages describe them.

## Decisions

- [[adr/0061-a-configuration-change-with-its-generated-files]]

## Concerns

- [x] A diff that holds a generated file that a person edited by hand and `spec-dna.toml` gave no SD503 in 0.10.4, and it gives SD503 now. This is the rule that the owner chose.

## Open questions

- [x] None.
