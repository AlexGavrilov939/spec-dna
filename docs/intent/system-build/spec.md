---
status: approved
---
# The table system and the command system build: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0063](../../adr/0063-the-system-model-is-a-likec4-export.md) gives the reasons.

Rule 1 (the table): `spec-dna.toml` can have the table `[system]` with the keys `model` (a folder, default `docs/system`), `likec4` (a version, no default), `export` (a file, default `.spec-dna/system.json`) and `ignore` (a list of globs, default empty). `model` and `export` follow the rules of a path of `[templates] dir`, so a path outside the repository is an error. `likec4` starts with a digit and has only letters, digits, `.`, `+` and `-`. A glob of `ignore` follows the rules of a glob of `[change] watch-paths`. An unknown key, a value of the wrong type and a bad value are errors with exit code 3. `ignore` is only read: no command uses it yet.

Rule 2 (no table, no change): a tree with no table `[system]` gives the same output and the same exit codes as 0.11.0 for each command, except `system build`.

Rule 3 (the order of `system build`): the command does these steps and stops at the first that fails. (1) It stops with exit code 3 if `[system] likec4` is absent. (2) It stops with exit code 1 if the export path or the stamp path is a link or leaves the repository. (3) It hashes the sources. (4) It runs `likec4 validate <model>`, and it stops with exit code 1 if the exit code is not 0. (5) It runs `likec4 export json --skip-layout -o <temporary file> <model>`, and it stops with exit code 1 if the exit code is not 0. The temporary file is in the folder of the export and its name ends with `.json`, because LikeC4 adds that suffix to another name. (6) It reads the temporary file as JSON. It stops with exit code 1 if the file is not JSON or has no `elements` object. (7) It renames the file to the export, and it writes the stamp. A step that fails leaves the old export and the old stamp as they were, and the command removes its temporary file.

Rule 4 (the LikeC4 command): the command is `npx --yes likec4@<version>` followed by the arguments. The environment variable `SPEC_DNA_LIKEC4` replaces it with one executable that takes the same arguments. A command that cannot start gives exit code 4 and a message. The output of LikeC4 never goes to the standard output of spec-dna: spec-dna prints it to the standard error if LikeC4 fails.

Rule 5 (the sources and the stamp): the sources are the files under `model` with the extension `.c4` or `.likec4`, and each file named `likec4.config.json`, that git tracks or does not ignore. The hash of the sources is the hash of the text `spec-dna-system 1`, then one line `<path> <hash of the bytes>` for each source, sorted by path. The stamp is the file `<export>.stamp`: the line `spec-dna-system-stamp 1`, then the lines `sources`, `likec4` and `export`. `sources` is the hash of the sources, `likec4` is the version of the table, also when `SPEC_DNA_LIKEC4` runs another one, and `export` is the hash of the bytes of the export. `read_stamp` in `src/system.rs` reads the text of a stamp and refuses a text that is not in this form.

Rule 6 (the output): the command prints one line. With `--json` it prints one object with the keys `export`, `stamp`, `likec4`, `sources`, `export_hash` and `elements`. `elements` is the number of keys of the object `elements` of the export. If git does not ignore the export or the stamp, the command prints a warning on the standard error. It never edits `.gitignore`.

## Interfaces

- None: no interface document describes these commands, and the reference pages describe them. The contract that changes is the command `system build` (exit codes 0 done, 1 a failed run of LikeC4 or a refusal, 2 usage, 3 configuration, 4 a file or git error or a command that cannot start) and the table `[system]`.

## Decisions

- [ADR 0063](../../adr/0063-the-system-model-is-a-likec4-export.md).

## Concerns

- [x] The real LikeC4 adds `.json` to an output name that has another suffix. Resolution: the temporary file ends with `.json` (rule 3).
- [x] A source can change during the run. Resolution: the command hashes the sources before it runs LikeC4, so the stamp is stale and not false.

## Open questions

- [x] Does a model folder with no source file stop the command? Answer: no, LikeC4 decides.
