# The change process

This page lets you choose the class of a change, know who approves it, and see what stands over each of its stages. [One change from start to finish](guides/change.md) gives the steps.

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="assets/how-it-works-narrow-dark.svg"><source media="(max-width: 600px)" srcset="assets/how-it-works-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img alt="One change in 2 pull requests. Pull request 1 holds the intent, the spec and the plan, and you approve each one. Pull request 2 holds the code and the tests, the acceptance of a higher-risk change by a second agent, and finish. spec-dna check runs on each pull request. finish writes the requirements into docs/ and deletes the folder of the change." src="assets/how-it-works.svg">
</picture>

## A change, its class and its approvals

A change is a folder `docs/intent/<slug>/`. It holds these documents:

- `intent.md`: what the originator wants and why.
- `spec.md`: the delta of the requirements.
- `plan.md`: the files, the order, the risks and the proof.

The folder stays on the default branch while the work continues. When the work is complete, `finish` applies the delta to the requirements and deletes the folder. Git keeps the history, and `spec-dna log` lists the finished and the closed changes.

A change has a class: `small-fix` (a pull request only), `routine` (an intent and a plan) or `higher-risk` (an intent, a spec and a plan). [The change guide](guides/change.md#choose-the-class) gives the documents, the approver and the minimum class of each change.

To approve a document is to set its status (`accepted` or `approved`) in a commit that a pull request merges. spec-dna reads the approval from the base tree or, with `approval = "branch"`, from an approval commit of the branch ([Approve a change](guides/approve.md)). The branch protection of the repository decides who can merge. Each document of a change needs the approval of the document before it (SD910). `[change] gate` makes this rule an error (`block`), a warning (`warn`) or nothing (`off`).

A change has no stage field. spec-dna derives the stage (Plan, Design, Build, Test, Deploy or Closed) from the files, their statuses and git. `spec-dna status` shows each change and its stage. It also lists the open follow-ups of the incidents, which are the Maintain stage of the playbook. `spec-dna next <slug>` prints the checklist to the next gate. `spec-dna stats --sdlc` prints the indicators of each stage that git can give.

`[change] policy` sets the classes that a project uses: `three-class`, `two-class` or `none`. A new project has `three-class`. An upgraded project has `none`: it has the layers and their checks, but no change process.

Reference: [guides/change.md](guides/change.md), [config.md](config.md#the-table-change), [commands.md](commands.md).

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

Next: [The gate, and why it has no model](gate.md).
