---
status: approved
---
# A tracked export and system build --check: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0064](../../adr/0064-the-system-model-in-a-real-project.md) gives the reasons.

Rule 1 (the key): the table `[system]` can have the key `tracked`, a boolean. The default is `false`. Another type is an error with exit code 3.

Rule 2 (the default): with `tracked` absent or `false`, each command gives the same output and the same exit codes as 0.12.0. This includes the refusal of `system build` if git tracks the export or the stamp, and the warning if git does not ignore them.

Rule 3 (a tracked build): with `tracked = true`, `system build` replaces an export and a stamp that git tracks. It does not refuse and it does not warn that git does not ignore them. If git ignores the export or the stamp, it prints a warning on the standard error that names the file and says that a clone has no such file. The exit code stays 0. `init --reconfigure` keeps the key.

Rule 4 (a clone): with `tracked = true`, a clone of a commit that holds the export, the stamp and the sources gives the same result of `check` as the tree that built the export: no SD651, and the same SD653 to SD655. `check` starts no program, so the result is the same when no `node` and no `npx` is on the search path.

Rule 5 (the option): `system build --check` changes no file of the tree. It does these steps and stops at the first that fails. (1) It stops with exit code 3 if `[system] likec4` is absent. (2) It reads the export and the stamp as `check` does. If SD651 or SD652 would report them, it stops with exit code 1 and prints the cause of that diagnostic. (3) It runs `likec4 validate <model>` and `likec4 export json --skip-layout -o <temporary file> <model>` as `system build` does, with the same runner, the same exit codes and the same output on a failure. The temporary file is in the folder of the export, and the command removes it at each end. (4) It compares the 2 exports by rule 6.

Rule 6 (the comparison): the command compares the parts that spec-dna reads. These are the elements with all their fields, and the relations as the sorted triples of source, target and title. It does not compare the ids of the relations, the views or any other part, because LikeC4 1.62.0 gives other relation ids for the same sources in another folder. The first difference is, in order: an element that only 1 export has (the first id in sorted order), an element with a field that differs (the first id, and the first field in sorted order), a count of relations that differs, the first relation triple that differs.

Rule 7 (the output): if no difference is found, the command prints 1 line on the standard output that names the export, the version of LikeC4, and the counts of elements and relations, and it exits with 0. If a difference is found, it prints 1 line on the standard error that starts with `spec-dna: system build --check:`, and it exits with 1. With `--json` it prints 1 object with the keys `ok`, `export`, `likec4`, `elements`, `relations` and `difference`. `difference` is a string or `null`. The exit codes are as without `--json`. `--check` with another option of `system build` is a usage error, exit code 2.

Rule 8 (a build is not a difference): a run of `system build` and then `system build --check` on the same tree gives exit code 0, also when the stamp was written by an older run on a copy of the tree in another folder.

## Interfaces

- none: no interface document describes these commands, and the reference pages describe them. The contract that changes is the option `--check` of `system build` (exit code 1 for a difference) and the key `[system] tracked`.

## Decisions

- [ADR 0064](../../adr/0064-the-system-model-in-a-real-project.md).

## Concerns

- [x] The ids of the relations differ between folders. Resolution: rule 6 leaves them out, and a test with the real LikeC4 proves that 2 folders compare equal.
- [x] A temporary file in a read-only folder. Resolution: the command stops with exit code 4 and a message, as `system build` does.

## Open questions

- [x] Does `--check` need `tracked = true`? Answer: no. It reads the export that the table names, whether git tracks it or not.
