---
status: accepted
class: higher-risk
---
# The class floor and `spec-dna classify`

## Intent

- `spec-dna classify` prints a proposal of the class of a change (`small-fix`, `routine` or `higher-risk`) and its reasons. It reads the facts of the change: the items of `Files`, the delta lines, the paths of the diff and the size of the diff. It writes nothing.
- SD917 reads one table of rows. The 3 rows of 0.8.2 (`layer-delta`, `layer-diff` and `path`) keep their facts, their messages and their effect on the class for the acceptance. The new rows `watch` and `size` raise only the proposal, and SD917 reads each of them only when its key is in the configuration. The new row `owner` shows in `classify` only.
- 2 new keys: `[change] large-change` and `[change] watch-paths`. `init` writes both in a new configuration of `standard` and `strict`. `upgrade` adds no key, and it prints one note for `standard` and `strict`.
- A new field `implements:` of an intent names an accepted decision. It lifts SD917 for the rows `watch` and `size` only.
- `next` prints one note for a change below its proposal. `next --json` and `status --json` get the field `proposal`, and `status` gets a token.
- In `lite`, no output of an existing command changes. `classify` is a command that a person runs there.

## Why now

The owner asked for a proposal of the class from the facts of a change on 2026-12-05. A large change of the control project went as `routine`, and no check named its size (finding G). [ADR 0040](../../adr/0040-the-class-floor-and-classify.md) is accepted, and the owner took the recommended options of Q8, Q9, Q10, Q17, Q19, Q25 and Q26 of [the design of 0.9.0](../../design/0.9.0.md). The slice has no dependency on another slice of part A.

## Out of scope

- The 12 paths of `.agents/skills/` in the tool-file rule of the rows `watch` and `size`. The slice `agents-skills` adds them.
- A row that reads the content of an edit of a test gate. The row `watch` reads the path only.
- SD917 for the row `owner` (Q19), and SD917 for the rows `watch` and `size` on a diff with no change (Q26).
- A change of the class for the acceptance, of the need for a spec, or of the need for an acceptance record.
- A write of the class: `classify` proposes, and a person changes the intent.
- A skill text, an agent text or a generated line that names `classify` (D110 of the design).
- An edit of `spec-dna.toml` of this repository.
- The text of the warning of a different pin. The slice `carry-fixes` changes it (D134).
- A tag, a version or a release: the owner decides them.
