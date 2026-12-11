# The lifecycle

This page shows what works at each stage of one change: the skills, the commands, the diagnostic codes and the hooks. It is for a person who wants to know what stands over each step. [One change from start to finish](guides/change.md) gives the steps.

## The stages

| Stage | Skills | Commands | `check` and `finish` stop or report | Hooks (Claude Code) |
| --- | --- | --- | --- | --- |
| Plan | `brainstorm` | `new intent`, `next` | a class that is too low (SD917) | `protect-approvals` |
| Design | `specify`, `clarify` | `new spec` | an invalid delta (SD914), an open concern (SD919) | `protect-approvals` |
| Build | `write-plan`, `execute` | `new plan`, `context` | code before the approval of its plan (SD910), a file outside the plan (SD913) | `subagent-card`, `return-state` |
| Test | `tdd` | `evidence run`, `check --reports` | no test (SD608), a failed test (SD624) | `protect-tests`, `fix-limit` |
| Deploy | `review`, `verify`, `finish` | `accept`, `finish` | an open task, no acceptance record (SD927) | none |
| Maintain | `post-mortem` | `status`, `stats` | a change with no commit for a long time (SD911, with `check --all`) | none |

## Skills, hooks and profiles

- `init` turns on the skills for the profile. `execute`, `verify` and `debug` are off by default.
- `debug` is for a failure in any stage.
- The hooks `context-meter` and `fanout-cap` work in each stage.
- The hook `protect-approvals` comes with `strict` only.
- In `lite`, most of these codes are off. [Profiles](profiles.md) gives the severity of each code.

## The thin stages

spec-dna does not deploy: its Deploy stage ends at `finish` and the merge. The binary prints no Maintain stage. That row gives the commands for the work after a release, and nothing watches your service.
