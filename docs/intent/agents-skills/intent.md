---
status: accepted
class: higher-risk
---
# The neutral form of the skills: `.agents/skills/` and the key `agents-skills`

## Intent

- A new key `[harness] agents-skills`. With `true`, `init` and `upgrade` write a copy of each generated skill into `.agents/skills/`, with the same bytes as the Claude Code form: the adapter skill `.agents/skills/spec-dna/SKILL.md` and each workflow skill of `skills`. At the level `none`, the workflow skills go into `.agents/skills/` only. With `false` or with no key, `init` and `upgrade` write no file in `.agents/`, and each skill file has the bytes of the base. Codex and Gemini CLI read `.agents/skills/`, so a session of these agents finds the skills of the project.
- Question 10 of `init` gets the value `agents-skills` in `standard` and `strict`. In a new configuration of `standard` and `strict`, the default of question 10 is `agents-md`, `claude-md` and `skill`. The default has no `agents-skills`, because 4 agents that read both folders cannot run on the machine of the build (Q24). `upgrade` adds no key, and it prints one `note:` line (Q1).
- With the key set, SD501, SD502 and SD504 also scan `.agents/skills/`, at each level. With `agents-skills = true`, the 12 paths of the copies are files of the tool for SD503, SD913, the code tree and the rows `watch` and `size`. A root never reads them as documents, whatever the key.
- No skill text, description, agent text, card or line changes, so each `h:` hash and each verdict stays (Q2).
- `docs/agents.md` gets the section "What each agent gets". It says "text only" for each control that rests on text.
- In `lite`, no output of an existing command changes. The key works in `lite` only when a person sets it by hand (Q25).

## Why now

The owner decided on 2026-12-05 that the skills and the agent instructions ship in the vendor-neutral form next to the Claude Code form. [ADR 0038](../../adr/0038-the-neutral-form-of-skills-and-instructions.md) is accepted. The owner took the recommended options of Q1, Q2, Q24 and Q25 of [the design of 0.9.0](../../design/0.9.0.md). Today a Codex or Gemini CLI session in a project of spec-dna sees no skill. The slices `carry-fixes` and `config-with-plan` are merged. This slice starts after the slice `class-floor` merges, because it adds the 12 paths to the tool-file rule of the rows `watch` and `size`.

## Out of scope

- A neutral text of a skill, a change of an `h:` hash, or a paid rerun of an eval (Q2).
- An agent file, a hook, a settings file or an adapter for an agent other than Claude Code (section 6 of the design).
- A symbolic link between the 2 folders.
- `agents-skills = true` as the default of a new configuration. It waits for a duplicate test of each agent that reads both folders.
- A key that `upgrade` adds to a current project (Q1).
- A store of the answer of question 10. `init` with a configuration and `upgrade` still write the Claude Code adapters (the limit of the base).
- An amendment of ADR 0038. The spec names each gap as a concern.
- An edit of `spec-dna.toml` of this repository.
- A tag, a version or a release: the owner decides them.
