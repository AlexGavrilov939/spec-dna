---
status: approved
---
# The checks SD651 to SD655 of the system model: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0063](../../adr/0063-the-system-model-is-a-likec4-export.md) gives the reasons.

Rule 1 (when they run): the codes SD651 to SD655 run in `check` only when `spec-dna.toml` has the table `[system]` and at least 1 of the 5 codes is on. They need no option. A tree with no table `[system]` gives the same output, the same exit code and the same timing as 0.11.0, because `check` then does no work for them. They read the working tree and the files on the disk, as SD613 does. `check` never starts LikeC4.

Rule 2 (the codes): SD651 `system-export-stale`, SD652 `system-export-unreadable`, SD653 `system-unowned-code`, SD654 `system-path-shared` and SD655 `system-glob-empty`. Each is a warning in `standard` and `strict`, and off in `lite`. They are the rule group `system`, so a rule for the group or for a code in `[rules]` sets them, also in `lite`. A rule that makes one an error makes `check` exit with 1 when it finds it. Each code of the group `system` is in no other group.

Rule 3 (always new): the export is not in the base, so a base comparison is impossible. As for SD613 to SD615, the gate calls each finding new, with a base and with none. No finding of these codes is a state code.

Rule 4 (the order of the causes of SD651 and SD652): `check` gives at most 1 finding of SD651 or SD652 for a run. The first cause of this list wins. (1) The export file is absent: SD651. (2) The stamp file is absent: SD651. (3) The export or the stamp cannot be read (for example it is a folder), or is above 64 MiB: SD652. A link is read as the file that it names. (4) The stamp is not in the form of `read_stamp`: SD652. (5) The export is not valid JSON, has no object `elements`, or an element has no string `id` or no string `kind`: SD652. (6) The stamp `likec4` differs from `[system] likec4`: SD651. With no `likec4` key, this step is skipped. (7) The stamp `export` differs from the hash of the bytes of the export: SD651. (8) The stamp `sources` differs from `system::sources_hash` now: SD651. The message of SD651 says the cause and `run spec-dna system build`. The message of SD652 says the cause. The path of the finding is the export, or the stamp for cause (4).

Rule 5 (SD653 to SD655 need a fresh export): SD653, SD654 and SD655 run only when rule 4 gives no finding. The export is then fresh and readable.

Rule 6 (the owner of a path): an element owns the paths of its metadata `paths`, a string or an array of strings. An item that is not a string is ignored, and a value of another type is ignored, so the element has no `paths`. A glob is from the root of the repository, and `glob::matches_scope` matches it: the name of a folder owns each file below it. A leading `./` is not special, as in `[[evidence.scope]]`, so `./src/**` matches no path. A glob that is no path from the root (empty, with a leading `/`, with a `\`, or with a `..` segment) matches no path. A relation or an element field of another form is ignored.

Rule 7 (SD653): a tracked file is a code file if its extension is in this list, in any letter case: rs go py js mjs cjs ts tsx jsx java kt kts swift c cc cpp cxx h hpp cs rb php scala ex exs erl hrl clj hs ml mli lua sh bash zsh sql proto vue svelte dart zig nim. SD653 reports each code file that no `[system] ignore` glob matches (by `matches_scope`) and that no element owns. A submodule is no file. There is 1 finding for each top directory: the first segment of the path, or `.` for a file at the root. It gives the count and the first 3 paths in sorted order. Its path is `spec-dna.toml`, its line is 1, and its target is the top directory.

Rule 8 (SD654): the parent of an element is its id without the last dotted segment. An element with no dot has the parent `none`. 2 elements with the same parent that own the same tracked file give 1 finding for the pair, not for each file. It gives the count of the shared files and the first path in sorted order. A parent and its child never conflict, and elements with different parents never conflict. The id of the first element is the document of the finding, and the id of the second element is its target. Its path is `spec-dna.toml` and its line is 1.

Rule 9 (SD655): an element with a `paths` value that has at least 1 item, where no item matches a tracked file, gets 1 finding. An element with no `paths`, or with an empty array, gets none. All tracked files count, not only the code files. Its path is `spec-dna.toml` and its line is 1, and its document is the id of the element.

Rule 10 (the order and the cost): the findings come in the order of the code, then the id of the element, then the path. SD653, SD654 and SD655 share the path and the line, so `check` prints them in the order of the code. The check reads the tracked files once. With 20,000 tracked files and 200 elements, `check` takes less than 2 times the time of the same tree with no table `[system]`.

Rule 11 (the reader of the model): `src/system.rs` gives `read_model(repo, config)`. It returns the model of the export when rule 4 gives no finding, and else the cause as an error. It also returns an error with no table `[system]`. The model has `elements` (a map from the id to its kind, its title and its `paths`) and `relations` (a list of the source, the target and the title). A relation with no string `source.model` or `target.model` is skipped. `Model::owner(path)` returns the id of the owner with the deepest id (the most dotted segments). With 2 owners of the same depth, it returns the first id in the order of the ids. It returns none when no element owns the path.

## Interfaces

- None: no interface document describes these codes, and the reference pages describe them. The contracts that change are the 5 codes, the rule group `system`, and the function `read_model`.

## Decisions

- [ADR 0063](../../adr/0063-the-system-model-is-a-likec4-export.md).

## Concerns

- [x] A hand-edited export can be both not valid JSON and different from its stamp. Resolution: rule 4 gives 1 finding, and the first cause wins.
- [x] SD653 to SD655 could repeat the same fault as SD651. Resolution: rule 5.

## Open questions

- [x] Does a file that git tracks and that is deleted in the working tree count as a tracked file? Answer: yes, `check` reads the index, as the tree hash of the reports does.
