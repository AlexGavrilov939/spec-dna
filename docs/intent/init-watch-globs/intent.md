---
status: accepted
class: higher-risk
---
# `init` writes the globs of the note in `watch-paths`

## Intent

`init` writes the detected files of `[change] watch-paths` as literal paths, such as `sub/AGENTS.md`. The note of `upgrade` proposes `**/AGENTS.md` for the same file, so a new folder with such a file also matches. After this change, `init` writes the same text as the note: `**/<file name>` for a runner configuration and a rule file that the list takes by its name. The text of each other item stays as it is.

The change amends ADR 0040 with a dated entry. The design is [the design of 0.9.2](../../design/0.9.2.md), D145, and the 0.9.1 note of `upgrade` proposed it first.

## Why now

A glob matches such a file in a folder that the search of `init` skips (vendored, generated or fixture files). The owner decides this in an amendment of ADR 0040, and the release of 0.9.2 is the next place to write it. 0.9.2 lists the old behaviour as a known limit.

## Out of scope

- A project that has a configuration. `upgrade` and `init --reconfigure` change no list.
- The detection of the files. It keeps the rules of the amendment of 2026-12-07.
- The keys `large-change` and `high-risk-paths`.
