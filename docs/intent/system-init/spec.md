---
status: approved
---
# init, adopt and upgrade for the system model: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0063](../../adr/0063-the-system-model-is-a-likec4-export.md) gives the reasons.

Rule 1 (the prompt): in `standard` and `strict`, with a change policy other than `none` and no table `[system]`, `init` asks one more prompt after question 14: `Does the project want a system model (LikeC4)? (yes, no) [no]`. It has no number, so `init` still asks 14 numbered questions at most. `lite` and the policy `none` get no prompt. Without a terminal, `init` asks nothing and the answer is no. The answers file has the key `system` (true or false) and the key `system-candidates` (a list of names, see rule 2). A tree with no table `[system]` and no yes gets the same bytes as 0.11.0 from `init` and `init --dry-run`, with the same exit code. The key `system` with `lite` or the policy `none` is an error of the answers file.

Rule 2 (the candidates): on yes, `init` lists the candidates and asks which to keep (Enter keeps all, `none` keeps none). A candidate is a directory with a package manifest (`package.json`, `Cargo.toml`, `go.mod`, `pyproject.toml`, `pom.xml`, `build.gradle` or a file `*.csproj`) or a `Dockerfile`, and a service of a compose file (`docker-compose.yml`, `docker-compose.yaml`, `compose.yml` or `compose.yaml`, key `services`). A directory has at most 3 levels below the root. The root itself is no candidate. A path with a folder `node_modules`, `target`, `vendor` or `.git`, or a folder that starts with a dot, gives none. `init` reads only the files of the listing that it already uses for the detection, and it changes no file for it. A service with the name of a directory candidate is one candidate. A directory inside another candidate is a child of it.

Rule 3 (the model source): `<model>/model.c4` has the specification with the kinds `system`, `container` and `component`, one `system` element named from the root folder, one `container` for each kept candidate, one `component` for a candidate inside another one, and one `view index { include * }`. A directory candidate has the metadata `paths '<dir>/**'`. A service, and a Dockerfile of the root, have no `paths`. A name has ASCII letters, digits, `-` and `_`, starts with a letter or `_`, is not a word that LikeC4 reserves, and is unique among its siblings. The title is the folder name. The source passes `likec4 validate` of 1.62.0. If `<model>/model.c4` exists, `init` writes no model and says so. The model folder is `[system] model`, or `docs/system`.

Rule 4 (the table): `init` writes the table `[system]` with `likec4 = "1.62.0"` and no other key. The version is the one that this release pins. An existing table stays as it is. With `init`, the glob `<model>/**` goes into `[change] watch-paths` as in rule 5 of the change `system-context`, and the detected globs of a new project stay.

Rule 5 (the build line): `init` adds a target `system` with the line `spec-dna system build` to an existing `Makefile`, and it adds `system` to the first line `.PHONY:` if that line has no comment and no `\`. If the `Makefile` has a target `system`, it changes nothing. If there is no `Makefile`, `init` writes the script `scripts/system-build.sh` (`#!/bin/sh`, `set -eu`, `exec spec-dna system build "$@"`, mode 0755), or changes nothing if the file exists.

Rule 6 (the ignore line): `init` adds the line `/.spec-dna/system.json*` to `.gitignore`. It creates the file if it is absent, it never adds the line twice, and it keeps the final line break.

Rule 7 (the MCP server): `init` writes the server `likec4` in `.mcp.json` under `mcpServers`: `command` is `npx`, `args` are `-y` and `@likec4/mcp@1.62.0`, and `env` has `LIKEC4_WORKSPACE` with `${workspaceFolder}`. A file that is absent is created. A valid JSON object keeps its other servers. A file that is not valid JSON, or has a server `likec4`, stays as it is.

Rule 8 (the report): `init` prints each file that it writes. For each file that it keeps (rules 3 to 7), it prints a note with the reason. `--dry-run` prints the same plan and the diffs, and writes nothing. A second run changes nothing. `init` never edits a document. With `--reconfigure`, `spec-dna.toml` changes together with other files, so a note says that SD503 reports this change: commit the other files first, and `spec-dna.toml` in a change of its own.

Rule 9 (`adopt --system`): for a project with spec-dna and no table `[system]`, `adopt --system` lists the candidates, asks which to keep, and shows the plan of the files of rules 3 to 7. It reads the lines of the standard input, so it needs no terminal: an empty line or the end of the input keeps all candidates, and the end of the input at the question `Write these files? [y/N]` writes nothing. It writes `spec-dna.toml` with the edits of `config_text` (the table `[system]` appended, the glob in `watch-paths`), and each byte of the file outside them stays. It also writes the adapter files that the table changes (the skill), so `check` gives no SD502. It writes in `lite` and with the policy `none` too, with no glob. `--dry-run` writes nothing. The run does nothing else: with `--answers` or `--json` it stops with exit code 2 and a message. With a table `[system]`, it prints that and changes nothing, with exit code 0.

Rule 10 (`upgrade`): the report of `upgrade` has the note `system model: not set (spec-dna adopt --system adds it)` for a project in `standard` or `strict` with a change policy other than `none` and no table `[system]`. It is the last note, in the text and in `--json`. `lite`, the policy `none` and a table `[system]` give no line. `upgrade` writes no file for it and adds no diagnostic, and the exit code stays. A second run prints the same line.

Rule 11 (`check`): a tree that `init` or `adopt --system` wrote gives no new error. Before `system build`, it gives at most the warning SD651. After `system build`, it gives no new diagnostic.

Rule 12 (the test with the real program): the test file `tests/system_init.rs` runs `init`, `likec4 validate`, `system build` and `check` on 3 layouts when `SPEC_DNA_TEST_LIKEC4` names the program. A job of `ci.yml` sets it with Node 22.24.0, and the job is no required check.

## Interfaces

- none: the change adds the option `--system` of `adopt`, the answers keys `system` and `system-candidates` of `init`, and one note of `upgrade`. They have no document of type `interface`. [ADR 0063](../../adr/0063-the-system-model-is-a-likec4-export.md) grants them.

## Decisions

- [ADR 0063](../../adr/0063-the-system-model-is-a-likec4-export.md).
- The prompt has no number, so the limit of 14 numbered questions of `init` stays and the preview of a tree with no yes has the same bytes.
- `adopt --system` reads lines of the standard input, as `adopt` does for its confirmation, so a test can answer.
- A new file of the model, the script and `.mcp.json` go through the list of files that `init` writes, so the preview, the diff and the refusal of a link need no new code.

## Concerns

- [x] A change of `spec-dna.toml` with other files gives SD503 for `init --reconfigure` and `adopt --system`. Resolution: rule 8 gives a note, and the check is not loosened.
- [x] The list of reserved words comes from a run of LikeC4 1.62.0. A later version can reserve more words. Resolution: the test with the real program runs on each pin change.

## Open questions

None.
