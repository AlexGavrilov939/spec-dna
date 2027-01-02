---
status: approved
---
# A cheap check before a merge: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0065](../../adr/0065-a-stable-export-and-a-cheap-check.md) gives the reasons.

Rule 1 (the option): `system build --check` takes the option `--base <rev>`. `system build --base <rev>` with no `--check` is a usage error with exit code 2. The other commands keep their behaviour. Without `--base`, `--check` gives the same output, the same files and the same exit codes as in 0.12.1, except that its usage error for an option that it does not take names `--base` too.

Rule 2 (the first step): with `--base`, the command first does steps 1 and 2 of `--check` (ADR 0064): it stops with exit code 3 if `[system] likec4` is absent, and it reads the export and the stamp as `check` does. If SD651 or SD652 would report them, it stops with exit code 1 and the cause, and it does not skip. It refuses a link in the path of the export, the stamp or the model as before.

Rule 3 (the comparison): with `--base`, the command then compares 5 items of the working tree with their state in the commit `<rev>`. (1) The files of the model: each file below `[system] model`, not only a source that the stamp hashes, as a path and bytes. The commit has its tracked files. The working tree has each file on the disk, also a file that git ignores, because LikeC4 reads it. LikeC4 reads more than the sources (for example `.likec4rc`, `likec4.config.mjs` and a file of another extension), so any file below the folder counts. LikeC4 takes the name of a file after the last `/` or `\`, so a file with a backslash in its path below the folder always makes the item differ. The item also differs if a symbolic link or a submodule is below the folder in the commit or in the working tree, or if the folder has a configuration file of LikeC4 that can make LikeC4 read a file outside the folder. A configuration file is a file whose name starts with `likec4.config` or with `.likec4`. It is safe only if its name ends in `.json` or is `.likec4rc`, and it is valid JSON (so not a script, and not a file with comments) and the keys of its top level are all in this list: `$schema`, `name`, `title`, `contactPerson`, `exclude` and `implicitViews`. A script can import a file outside the folder. Another key, such as `include` or `extends`, can make LikeC4 read a file outside the folder, and a key that is not known may do the same. A key that JSON writes with an escape counts as the name that it decodes to. A file that is not safe makes the item differ, in the commit or in the working tree. (2) The bytes of the export. The item also differs if the export has the text `file://`: LikeC4 writes an absolute path of the folder there, for a local icon or for a link that leaves the folder, so the whole check can fail in another folder. (3) The bytes of the stamp. (4) The table `[system]`: all its keys, read from `spec-dna.toml` of the commit and of the working tree. (5) If `[system] command` has a `/`, the bytes of the script at that path and its executable bit (the bit of the owner, as git reads it). A file that is absent in the commit or in the working tree differs. A path of the script that a commit cannot hold (an absolute path, or a path with `..`) always differs. A value of `command` with no `/` names a program on the search path, and it has no item. The command does not compare the program that the script starts, the version of Node or the variable `SPEC_DNA_LIKEC4`.

Rule 4 (the skip): if the 5 items are equal, the command does not start LikeC4, does not write a file and exits with 0. It prints 1 line on the standard output that says that it skipped LikeC4, names the items (the script only if `[system] command` names one) and `<rev>`, and says that this is safe only if `<rev>` passed `system build --check`. With `--json` it prints the object of 0.12.1 with 2 more keys: `skipped` (true) and `base` (`<rev>`). With `--json` and `--base`, each object has these 2 keys, also for a stop by rule 2.

Rule 5 (a difference): if 1 item differs, or `<rev>` is not a commit that git can read, the command runs the whole check, as without `--base`. It first prints 1 line on the standard error that starts with `spec-dna: note: system build --check:`, names the first item that differs in the order of rule 3, and says that it runs LikeC4. With `--json` the object has `skipped` (false) and `base`. The result, the output and the exit codes are those of the whole check.

Rule 6 (no way past): a hand edit of the export, with or without a new stamp that matches the edited export, makes the export differ from the export of `<rev>`. So the whole check runs and fails with exit code 1. An edit of a source, of `[system]` or of the script does the same. An edit of a file outside the folder of the model, or outside the other 4 items, does not run LikeC4.

Rule 7 (the time): with the fake LikeC4 of the tests, a skip starts no program. The docs give the time of one skip and of one whole check, as measured.

## Interfaces

- none: the reference pages describe the command. The contract that changes is the option `--base` of `system build --check`.

## Decisions

- [ADR 0065](../../adr/0065-a-stable-export-and-a-cheap-check.md).

## Concerns

- [x] A skip that hides a stale export. Resolution: rule 2 reads the export and the stamp first, and rule 6 makes each edit run the whole check.
- [x] A base that never passed the whole check. Resolution: the docs and the output say that the skip assumes it, and ADR 0065 names this as a limit.

## Open questions

- [x] Does the skip need a clean working tree? Answer: no. The items are compared with the working tree, so an edit of any item runs the whole check.
