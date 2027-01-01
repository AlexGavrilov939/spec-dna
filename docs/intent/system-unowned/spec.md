---
status: approved
---
# Fewer false findings of the system model: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0064](../../adr/0064-the-system-model-in-a-real-project.md) gives the reasons.

Rule 1 (the generated files): SD653 does not count a file that is in the folder `[evals] dir` (the default is `evals`) as a code file, when `spec-dna.toml` has the table `[evals]`. It counts each other file as before. With no table `[evals]`, a folder `evals` is a folder like any other. A glob of `[system] ignore` still applies.

Rule 2 (the fix text of SD652): the fix text of SD652 names the causes that a run shows: the export or the stamp cannot be read, or is above 64 MiB. It no longer says that a file is not a regular file. The text of the row of SD652 in `docs/diagnostics.md` says the same. Each sentence of the fix text is true for a run of the binary.

Rule 3 (the files that count as code): `docs/diagnostics.md` lists the extensions that SD653 counts as code, and the folders that it does not count (the folder `[evals] dir`, and the globs of `[system] ignore`). It says that a file at the root and a file with no extension count as no code. The list equals the list of the source.

Rule 4 (the first example): the first example of `docs/guides/system-model.md` has a view that shows the containers of the system, and a view that shows the system. The real LikeC4 1.62.0 exports the model, and the view of the containers has the containers of the example.

Rule 5 (no other change): a tree gives the same output and the same exit codes as in 0.12.0 except the output of SD653 for the files of rule 1 and the fix text of SD652.

## Interfaces

- none: no interface document describes these codes, and the reference pages describe them. The contract that changes is the set of files that SD653 counts and the fix text of SD652.

## Decisions

- [ADR 0064](../../adr/0064-the-system-model-in-a-real-project.md).

## Concerns

- [x] A project can keep its own code in the folder `evals`. Resolution: rule 1 skips the folder only when the table `[evals]` is present and names it as the folder of the evals.

## Open questions

- [x] Does SD653 skip the files that `init` writes in `.claude`? Answer: they have no extension that counts as code, so it needs no rule.
