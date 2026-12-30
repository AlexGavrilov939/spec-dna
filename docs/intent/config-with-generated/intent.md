---
status: accepted
class: higher-risk
---
# A configuration change and the files that it generates may go together

## Intent

A pull request can hold `spec-dna.toml` together with the files that `spec-dna init --reconfigure` writes from it, and nothing else. SD503 checks this with a run: `init --reconfigure` on the base tree with the new configuration must give those files, byte for byte. `init --reconfigure` keeps the comments, the blank lines and the order of `spec-dna.toml`, and changes only the keys that differ. A new warning, SD509, tells when a generated file of `.claude/settings.json` disagrees with the configuration and no other code reports it.

The class is `higher-risk`: the change edits the rule of SD503 (a gate), adds a diagnostic code, and changes how `init --reconfigure` writes a file of the project.

## Why now

The owner chose this rule for 0.11.0. A run of 0.10.4 on a synthetic tree shows the state before the change:

- A pull request that changes a role model, the profile and the harness level, and commits the regenerated files, gives no SD503. `is_tool_file` accepts these files by path, and it reads no byte of them. So a hand edit of such a file passes too.
- `init --reconfigure` writes `spec-dna.toml` again from the answers, and it loses each comment (the preview says `replaced; comments of the old file are lost`).
- With `helper = { claude-code = "none" }`, `init --reconfigure` leaves `env.CLAUDE_CODE_SUBAGENT_MODEL` in `.claude/settings.json`, and `check` gives no diagnostic.

## Out of scope

- A change of what `init` writes, or of the text of a generated file.
- A removal of a stale key from `.claude/settings.json` by `init --reconfigure`.
- The check of a file that `init` writes from an answer and not from the configuration (a hook file, a CI file): it keeps the path rule of 0.10.4.
- The release page, the version and the tag.
