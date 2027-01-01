---
status: approved
---
# A first draft of the system model: adopt --system: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0064](../../adr/0064-the-system-model-in-a-real-project.md) gives the reasons.

Rule 1 (the run): `spec-dna adopt --system` is a run of its own. It takes the options `--write` and `--json` and no other option of `adopt`. `--write` with no `--system`, or another option of `adopt` with `--system`, is a usage error with exit code 2. The command needs no table `[system]`. It reads the files that git tracks or does not ignore, so a folder that git ignores is no candidate. It changes no file unless `--write` is given.

Rule 2 (the candidates): a candidate is a directory of the repository, below the root, that holds 1 of these: a file `package.json`, `Cargo.toml`, `go.mod`, `pyproject.toml`, `pom.xml`, `build.gradle`, `build.gradle.kts`, `composer.json` or `Gemfile`, a file `Dockerfile`, or a file that a service of a compose file names as its build context. A compose file is `compose.yaml`, `compose.yml`, `docker-compose.yaml` or `docker-compose.yml` in the root. A service of a compose file with no build context and with an image is a candidate with no path. The root is no candidate. A directory below another candidate is no candidate: the draft lists it in a comment, and the element of the outer directory owns it.

Rule 3 (the draft): the output is the text of 1 LikeC4 source. It has a comment that says that `spec-dna adopt --system` wrote it and that the person must edit it, the block `specification` with the element kinds `system` and `container`, the block `model` with 1 element of the kind `system` (named after the folder of the repository) that holds 1 element of the kind `container` for each candidate, and the block `views` with 2 views. The view `index` shows the system. The view `containers` is `of` the system and shows its containers. A container with a directory has the metadata `paths` with the glob `<directory>/**`. A container of a service with no directory has no `paths` and has a comment with its image. The draft draws no relation.

Rule 4 (the names): the id of an element is made from the name of its directory, or from the name of its service. It has only lower case ASCII letters, digits and `_`, it starts with a letter, and it is not a word that LikeC4 1.62.0 reserves. Two candidates with the same id get different ids. The title of an element is the name as written. The draft passes `likec4 validate` of LikeC4 1.62.0 for each set of names that the tests use, also names that start with a digit, have a `-`, a `.` or a letter that is not ASCII, and the names that LikeC4 reserves.

Rule 5 (the comments for the relations): after the model, the draft has 1 comment line for each relation that the command finds, for the person to confirm: a `depends_on` entry of a service of the compose file, a dependency of a `package.json` on the `name` of the `package.json` of another candidate, and a dependency of a `Cargo.toml` with a `path` that names another candidate. A line names the file, the 2 element ids and the direction. A source of a relation that is not one of these 3 gives no line. The comment lines are the only place where a relation shows.

Rule 6 (the write): with `--write`, the command writes the draft to the file `<model>/model.c4`, where `<model>` is `[system] model` or `docs/system`. It does not write if the folder `<model>` already holds a file with the extension `.c4` or `.likec4` that git tracks or does not ignore. Then it prints the reason and exits with 1, and it changes no file. It never replaces a file. A link in the path, or a path that leaves the repository, is refused as `system build` refuses it. The write is atomic. The command writes no other file. It prints the lines to add to `spec-dna.toml` (`[system] likec4`) and the command `spec-dna system build`.

Rule 7 (the output): the draft goes to the standard output. The notes go to the standard error. With `--json`, the command prints 1 object with the keys `model`, `draft`, `written` and `candidates`. `candidates` is a list of objects with the keys `id`, `path` and `sources`. The exit codes are 0 (done), 1 (`--write` refused), 2 (usage), 3 (configuration) and 4 (a file or git error).

Rule 8 (the proof with LikeC4): CI runs a script that writes the draft of a synthetic tree of 3 parts with `adopt --system --write`, and validates and exports it with the real LikeC4 of the pinned version, through `spec-dna system build`. The script fails if the LikeC4 run fails or if the export has no element of a candidate.

## Interfaces

- none: no interface document describes these commands, and the reference pages describe them. The contract that changes is the option `--system` of `adopt` and the file that it writes.

## Decisions

- [ADR 0064](../../adr/0064-the-system-model-in-a-real-project.md).

## Concerns

- [x] LikeC4 refuses some ids. Resolution: rule 4, with tests on the real LikeC4.
- [x] A compose file has many forms. Resolution: the command reads the common forms and the docs name them. A form that it does not read gives no candidate and no comment, and it never gives a wrong one.

## Open questions

- [x] Does the command add `[system]` to `spec-dna.toml`? Answer: no. A change of the configuration must be alone in a pull request (SD503), so the command prints the lines.
