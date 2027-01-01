---
status: approved
---
# The runner of LikeC4: the key command: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0064](../../adr/0064-the-system-model-in-a-real-project.md) gives the reasons.

Rule 1 (the key): the table `[system]` can have the key `command`, a string. The string is not empty and has no line break and no NUL byte. Another type or a bad string is an error with exit code 3. `init --reconfigure` keeps the key.

Rule 2 (the order): `system build` and `system build --check` start LikeC4 with the first of these that exists. (1) The program that the environment variable `SPEC_DNA_LIKEC4` names. (2) The program that `[system] command` names. (3) `npx --yes likec4@<version>`. The key `likec4` stays required, and the stamp holds its value, whichever program runs.

Rule 3 (the program): the value of `command` is 1 program, not a command line: spec-dna does not split it and starts no shell. A value with a `/` is a path from the root of the repository, or an absolute path. A value with no `/` is a name for the search path. The program starts in the root of the repository with no standard input, and it gets the arguments that `likec4` gets (`validate <model>` and `export json --skip-layout -o <file> <model>`, where `<file>` is an absolute path). A program that cannot start gives exit code 4 and a message that names the source, the key `[system] command` or the variable `SPEC_DNA_LIKEC4`.

Rule 4 (EBADDEVENGINES): if the program is `npx` (rule 2, step 3), the run fails, and its output has the text `EBADDEVENGINES`, spec-dna adds 1 message to the standard error after the output of `npx`. The message says that `npx` refused to run LikeC4 because the project pins another Node version (`EBADDEVENGINES`), and it names the key `[system] command`. The exit code stays 1. With a program from `SPEC_DNA_LIKEC4` or from `command`, spec-dna adds no such message.

Rule 5 (no change without the key): with `command` absent, each command gives the same output and the same exit codes as 0.12.0, except the added message of rule 4.

Rule 6 (the page): the page of the system model has a section "LikeC4 in a container". It has a script of at most 12 lines that runs LikeC4 in a container, and it says which flag the container needs. The script runs with a real container runtime, and the page gives only what that run showed. The page says that `system build` starts LikeC4 2 times, and why.

## Interfaces

- none: no interface document describes these commands, and the reference pages describe them. The contract that changes is the key `[system] command` and the message of a failed `npx`.

## Decisions

- [ADR 0064](../../adr/0064-the-system-model-in-a-real-project.md).

## Concerns

- [x] The script of a container must see the file that LikeC4 writes. Resolution: the argument `-o` is an absolute path of the host, so the page says that the container mounts the repository at the same path.

## Open questions

- [x] Does LikeC4 allow 1 start for the validation and the export? Answer: no. `likec4 export json` has no option that fails on a broken model, and it exits with 0 on such a model.
