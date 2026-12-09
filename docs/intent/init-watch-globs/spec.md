---
status: approved
---
# `init` writes the globs of the note in `watch-paths`: spec

## Delta

None. This repository has no layer of requirements. The change sets the rules below, and [the design of 0.9.2](../../design/0.9.2.md), D145, gives the reasons.

Rule 1 (the list): for a new configuration, `init` writes `watch-paths` as the detected list mapped through `detect::proposed_glob`. Each text is written once, in the order of the first file of the detected list. The detected list is sorted, so the written list follows that order.

Rule 2 (the text): a file that the detected list takes by its name gives `**/<file name>`: a runner configuration, and `AGENTS.md`, `CLAUDE.md` and `GEMINI.md`. The file `.config/nextest.toml` gives `**/.config/nextest.toml`. Each other item stays as it is: a hook file, `CONTRIBUTING.md`, `CODEOWNERS`, the `typos` files, a workflow file, `.gitlab-ci.yml` and the glob `<folder>/**` of a rule folder.

Rule 3 (scope): only a new configuration gets the list. `init --reconfigure` keeps the key that the file has. `upgrade` changes no list, and its note keeps proposing the same text. The answers key `change-watch-paths` sets the list as it is written, with no mapping.

Rule 4 (the match): a glob of rule 2 also matches a file of that name in a folder that the detection skips. In `strict`, a change that edits such a file can get an error of SD917 that the literal list does not give. The docs of `init` say it.

Rule 5 (ADR): ADR 0040 has a dated entry of 2026-12-10 that states rules 1 and 4. It replaces the sentence "A path under a folder of vendored, generated or fixture files does not count" for the globs that `init` writes.

## Interfaces

- None: no interface document describes `init`. The value that `init` writes for the key `watch-paths` changes, in `docs/init.md` and `docs/config.md`.

## Decisions

- [[adr/0040-the-class-floor-and-classify]]

## Concerns

- [x] A glob can match a file in a folder that the search skips. Resolved: rule 4 says it in the ADR and in the docs, and the owner chose the globs of the note.

## Open questions

- [x] Q13: does `init` write the globs of the note? Answer: yes, with the amendment of ADR 0040 in this change.
