---
status: approved
---
# The gate, the context and the agent text of the system model: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0063](../../adr/0063-the-system-model-is-a-likec4-export.md) gives the reasons.

Rule 1 (the line of `context`): `context` with at least 1 code path (a `--path`, or a positional target that is a file) adds 1 line for each path that an element owns. The line is a comment, as the other notes of the output are, and it comes before the line of the started change: `<!-- system: shop.api.handler (component "Handler"); parent shop.api; uses shop.db; used by shop.web -->`. The element is `Model::owner` of the path: the deepest id, and the first id in order when 2 tie. The part in brackets is the kind and the title. The part `parent <id>` is the id without its last dotted segment, and it is absent for a top element. The part `uses` lists the targets of the relations whose source is the element, and `used by` lists the sources of the relations whose target is the element. Each list has no duplicate and no relation of the element to itself. Each list is sorted by id and has 10 ids at most, then `... and N more`. A part with no item is absent. The title of a relation is not shown. A newline in a title is a space, and `-->` in a title is `->`.

Rule 2 (several paths): with 2 or more different paths, each line starts with its path: `<!-- system: src/a.rs: shop.api ... -->`. A path that no element owns has no line. A path that is twice in the request has 1 line. With 1 path, the line has no path.

Rule 3 (when there is no line): there is no line, and no other output changes, when the configuration has no table `[system]`, when the request has no code path, when the export is stale or unreadable, when `read_model` gives an error (also a failure of git), and when no element owns the path. There is no new error and no change of the exit code. `context` reads the model only when the table and a code path exist. It starts no program and writes no file.

Rule 4 (`--json`): the object has the key `system` only when at least 1 path has an owner. Its value is an array with 1 object for each line, in the same order: `path`, `id`, `kind`, `title`, `parent` (a string or `null`), `uses` and `used_by` (arrays of at most 10 ids), and `uses_more` and `used_by_more` (a number, only when it is not 0). The key comes after `changes` and before `short`. Other requests have no key `system`. `estimated_tokens` counts the key.

Rule 5 (the glob of the gate): `init --reconfigure` makes `[change] watch-paths` hold a glob that covers the model folder when the configuration has the table `[system]`. A glob covers it when the matcher of the class floor (`floor::first_glob`) matches the path `<model>/x/y.c4`. If no glob covers it, `init` appends `<model>/**` at the end of the list. If the key is absent, the list is `["<model>/**"]`. It never removes a glob and never changes their order. A second run changes nothing. `lite` and the policy `none` get no glob, because the class floor has no effect there. A configuration with no table `[system]` gets the same text as 0.11.0.

Rule 6 (`init` and `upgrade` write no key): `init` with no `--reconfigure` and `upgrade` never edit `spec-dna.toml`, so they add no glob. A new `init` has no table `[system]`. Change 4 writes the table and the glob in one flow, with `system::watch_with_model`.

Rule 7 (the agent text): with the table `[system]`, the body of the generated adapter skill `.claude/skills/spec-dna/SKILL.md`, and of its copy `.agents/skills/spec-dna/SKILL.md`, ends with this paragraph, after a blank line. `<model>` is `[system] model`.

```text
The architecture is in the LikeC4 model in `<model>`: read it through `spec-dna context` or the LikeC4 MCP server, and change it only inside a change.
```

Here "agent text" means the adapter skill, not the line of `AGENTS.md` and `CLAUDE.md`: the line has 400 bytes or fewer in each profile (ADR 0053), and the sentence does not fit. The hash `h:` of the skill block covers the paragraph, in each profile. With no table `[system]`, each generated file has the same bytes as 0.11.0.

Rule 8 (`init`, `upgrade` and `check` agree): `init`, `upgrade` and `check` build the skill from the same model folder. A project with the table whose skill has no paragraph gets SD502 (outdated) from `check` until `init` or `upgrade` writes the skill. `upgrade` writes the paragraph, and a second `upgrade` changes nothing. `check` gives no SD501 and no SD502 for a skill that `init` or `upgrade` wrote. A hand edit still gives SD501.

## Interfaces

- none: the interface is the `--json` of `context`, and it has no document of type `interface`. The change adds the key `system` of rule 4. [ADR 0063](../../adr/0063-the-system-model-is-a-likec4-export.md) grants 1 field. No other key changes.

## Decisions

- [ADR 0063](../../adr/0063-the-system-model-is-a-likec4-export.md).
- A path with no owner gives no line, so the output has no noise. A reader sees the same as for a tree with no model; `check` reports the files that no element owns (SD653).

## Concerns

- [x] A sentence in the line would pass 400 bytes. Resolution: the sentence is in the adapter skill (rule 7).
- [x] A skill with no paragraph in a project with the table gives SD502. Resolution: rule 8, and the note in the changelog.

## Open questions

None.
