---
status: approved
---
# SD906 reports a line that names a finished folder: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules.

Rule 1 (code): SD906, `finished-folder-named`, group `changes`. The severity is `off` in `lite` and `warning` in `standard` and `strict`. A `[rules]` entry overrides it, as for each code.

Rule 2 (where): `check` raises SD906 where the diff deletes the folder of a change: the commit of `finish`, and a change that the branch added and deleted. `check --staged` reads the index. It raises nothing where no folder is deleted.

Rule 3 (what): SD906 reports each line of a tracked file that is no document, in the tree of the head, that holds the full path `<intent folder>/<slug>` of a deleted folder, followed by the end of the line or by a character that is no letter, digit, `-` or `_`. The path also starts at the start of the line or after a character that is no letter, digit, `-`, `_`, `.` or `/`. A line that names `docs/intent/dose-2`, `xdocs/intent/dose` or `other/docs/intent/dose` gives no finding for the folder `docs/intent/dose`. The search skips the documents of the corpus, the folder itself and `.spec-dna/`. The finding is always new, because the base has the folder.

Rule 4 (message): ``the line names the folder `<folder>`, which the diff deletes (the change `<slug>` finished); name the change as plain text, or link the document that took its delta``.

Rule 5 (finish): `finish` and `finish --dry-run` keep their list and their warning, and the warning names SD906. `finish` and `check` use one function to find the lines.

Rule 6 (limit): the full path is enough for 0.9.2. A relative link in a file outside each root is not found, and the page of the diagnostic says so.

## Interfaces

- None: no interface document describes these commands, and reference pages describe them. The contracts that change are the code SD906, its row in `docs/profiles.md`, and the text of the warning of `finish`.

## Decisions

- [[adr/0006-change-lifecycle]]

## Concerns

- [x] A new warning appears in a project that has such a line. Resolved: it is a warning, never an error, and it is off in `lite`. The notes of the release name it.
- [x] The search costs one `git grep` for each deleted folder. Resolved: it runs only where the diff deletes a folder of a change.

## Open questions

- [x] Q10: a stop of `finish`, or a code? Answer: a code, a warning in `standard` and `strict` (the owner chose this form).
