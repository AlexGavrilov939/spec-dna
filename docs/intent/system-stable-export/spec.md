---
status: approved
---
# A stable export of the system model: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0065](../../adr/0065-a-stable-export-and-a-cheap-check.md) gives the reasons.

Rule 1 (the ids): `system build` gives each relation of the export an id that depends only on the model. The id is the letter `r` and the first 16 hexadecimal digits of the SHA-256 of the text of the relation without its field `id`. If 2 relations have the same text, the hash also takes the number of the relation among the relations with this text, counted from 0 in the order of the object.

Rule 2 (the places): the build replaces the id in 4 places and nowhere else: the key of each relation in the object `relations` and in the object `relations` of `deployments`, the field `id` of each of these relations, and each entry of the list `relations` of each edge of each view. The order of all keys and all lists, and all other bytes, stay as LikeC4 wrote them. The stamp is the stamp of the bytes that the build writes.

Rule 3 (the same bytes): for a model with no local icon, no relative link that leaves the folder of the model and no view with no name, and no id of LikeC4 that has only digits (LikeC4 writes an absolute path, an id that depends on the folder, or another order for these), a build of the same sources gives the same export and the same stamp in each of these places: a folder that is deeper, a folder with a space in its name, a folder with another name, a symbolic link to the tree, and a git worktree of the repository. This holds for the model of the tests, which has relations with the same text, a dynamic view and a view that is in a folder.

Rule 4 (no other place): if the id of a relation is also a key or a value in another place of the export, or if the field `id` of a relation differs from its key, or if a relation is not an object, the build writes the export of LikeC4 as it is, prints 1 warning on the standard error that starts with `spec-dna: warning:` and names the id, and exits with 0. The export is then as in 0.12.1.

Rule 5 (an old export): an export with other ids stays fresh for `check` and for `system build --check`. They do not read the ids. `system build` on the same sources rewrites it, and a second build writes the same bytes.

Rule 6 (upgrade): `spec-dna upgrade` prints 1 line on the standard error that names the export and says that the next `system build` rewrites its relation ids, if these 3 are true: the table `[system]` has `tracked = true`, the export is a file in the tree, and 1 relation of it has an id that is not the letter `r` and 16 hexadecimal digits. The line changes no file, and a second run of `upgrade` gives the same line until a build that writes new ids. A build that warns by rule 4 keeps the old ids, so the line stays. A tree with no table `[system]` gets no line.

Rule 7 (no other change): a tree with no table `[system]` gives the same output and the same exit codes as in 0.12.1. `system build --json` and `--check` give the same output as in 0.12.1 for the same export.

## Interfaces

- none: the reference pages describe the command. The contract that changes is the text of the export that `system build` writes.

## Decisions

- [ADR 0065](../../adr/0065-a-stable-export-and-a-cheap-check.md).

## Concerns

- [x] A relation id in another place of the export. Resolution: rule 4 keeps the export of LikeC4 and warns.
- [x] The order of the relations of LikeC4 depends on the folder. Resolution: a test with the real LikeC4 in 5 folders proves the same bytes, and the hash of rule 1 does not take the position except among relations with the same text.

## Open questions

- [x] Does `--check` compare the ids now? Answer: no, because an export of 0.12.1 has other ids.
