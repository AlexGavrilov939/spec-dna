---
status: approved
---
# SD915 reports a change folder that leaves the tree with an open task: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [The design of 0.9.3](../../dev/0.9.3.md) gives the reasons (D155 and D156).

Rule 1 (trigger): the rules apply to a change whose folder the base tree has and the head tree has not, and whose intent has the status `accepted` in the base. A base intent `closed` gives nothing. A base intent `draft` keeps the rule of 0.9.2. Rule 1 also applies when the diff removes the `intent.md` of a change whose intent is `accepted` in the base, or a `spec.md` or `plan.md` that is `approved` in the base, while another artifact of the change stays. Only `finish` removes an artifact of a started change, and a `draft` spec or plan can go. An intent that is `accepted` in the base and neither `accepted` nor `closed` in the head counts too, and so does a `spec.md` or `plan.md` that is `approved` in the base and not in the head. No severity of SD401 changes this: a pull request can set SD401 down, and the next one deletes the folder. These 2 cases give one SD915 for each artifact, on the artifact of the base: ``the diff removes `<path>` `` or ``the diff takes `<path>` out of the status `<status>` ``.

Rule 2 (open task): each open task of the newest plan gives SD915, also when the diff changes a `Files` path or a requirement hash, and also for a change with a delta. A task is open by the filter of step 0 of `finish`: it is not done, it is not skipped with a reason, it is not a duplicate, and it does not name `spec-dna finish <slug>` (or `spec-dna accept <slug>`, where the record is on).

Rule 3 (the newest plan): the newest plan is the last committed text of `plan.md` in the commits of the branch before the deletion, else the plan of the base tree. This is the rule of D87 of 0.8.1.

Rule 4 (a deleted task): a task that is open in the approved plan, by the filter of rule 2, and that the newest plan does not have, by its id, counts as open. The approved plan is the plan of the base tree. With `approval = "branch"`, a plan text that an approval commit of the branch approves (ADR 0012) is the approved plan. `finish` applies the same rule at step 0, with the plan of its lifecycle base. One function gives the filter to `finish` and to SD915.

Rule 5 (the rules that stay): each delta line that the head does not apply gives SD915, as in 0.9.2. A plan with no task, and a change with no plan, keep the rule of 0.6: SD915 when the diff changes no `Files` path and no requirement hash.

Rule 6 (message): one diagnostic on the intent of the base names all open tasks: ``the diff deletes the change `<slug>`, its base status is `accepted`, and its plan has <n> open task(s) (<ids>); `finish` stops on an open task: do each task, or close it with `Skip: <reason>`, then run `spec-dna finish <slug>`; to drop the change, set the intent to `closed` in an earlier pull request``. A task of rule 4 shows as `<id> (not in the plan of the branch)`. The fix text of SD915 starts with "Do each open task, or close it with `Skip: <reason>`."

Rule 7 (severity): SD915 keeps its code, its name, its group and its severities. 0.9.3 is a patch release, so the amendment of 2026-12-11 of [ADR 0001](../../adr/0001-information-model.md) names the wider rule as an exception to ADR 0003, and the release notes list it. For a folder of rule 1, each SD915 takes the stricter severity of the configuration of the lifecycle base and of the head, and it runs when either has a policy other than `none`. With `approval = "branch"` in both, rule 4 counts only an approval commit of an approver of the lifecycle base. That run reads the base tree with the configuration of the lifecycle base, so a moved `intent` layer hides no change. A pull request that moves the pin gets no such run, as for SD205. With the policy `none` in the head, it happens only where the gate base has another `spec-dna.toml`.

Rule 8 (cost): the newest plan is read only for a folder of rule 1: 3 `git log` and 1 read. With `approval = "branch"`, rule 4 reads the text of the plan at its approval commit: at most one more read, when the branch has such a commit. A diff with no deleted folder and no change of `spec-dna.toml` starts no new git program. With a change of `spec-dna.toml`, the base is read a second time only where the diff deletes a file named `intent.md`, `spec.md` or `plan.md`, changes its status, or changes such a file that the base tree or the head tree, as `check` loads them, does not hold. `check --base` takes for it the base that SD205 reads. With the policy `none` in the head, `check` first reads the diff of the lifecycle base where the gate base has another `spec-dna.toml`.

Rule 9 (a `finish` of 0.9.2): the result of a `finish` of 0.9.2, with each task closed in a commit before the deletion, passes.

## Interfaces

- None: no interface document describes these commands, and reference pages describe them. The contracts that change are the rule of SD915, step 0 of `finish` and the fix text of SD915.

## Decisions

- [[adr/0006-change-lifecycle]]
- [[adr/0003-distribution]]
- [[adr/0012-approval-in-the-branch]]

## Concerns

- [x] A current project whose pull request edits code, has an open task and deletes the folder by hand gets a new error in `standard` and `strict`. Resolved: `finish` already refused such a folder, and the upgrade notes give the clear.
- [x] A pull request of `finish` now reads the newest plan of the branch. Resolved: the paired benchmark measures `check` and `finish --dry-run`.
- [x] A local squash of the tick commit into the deletion gives SD915. Resolved: this fails closed (row L of the design), and the design lists it.

## Open questions

- [x] does a task that the branch deleted count as open, also in `finish`? Answer: yes.
- [x] does a deleted `draft` change keep the rule of 0.9.2? Answer: yes: it is not started.
- [x] does one commit that holds the ticks and the deletion (a local squash, or a merge queue that squashes) fail closed? Answer: yes, as a named limit.
- [x] does `closed` stay the way to drop a change? Answer: yes, as a named limit: it also drops the delta of code that merged before.
