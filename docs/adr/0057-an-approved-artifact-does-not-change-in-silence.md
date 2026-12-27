---
status: accepted
---

# 0057. An approved artifact does not change in silence

Status: accepted under the owner's word of 2026-12-27.

## Context and Problem Statement

[Issue 305](https://github.com/AlexGavrilov939/spec-dna/issues/305) reports a hole in 0.10.2. After the approval of a spec, a plan or an intent, a later commit can change its body, and `check --base` gives no new diagnostic. SD910 reads the `status` line and the paths in `Files`, and it reads nothing else of an approved artifact. The hole was seen on a synthetic tree with 0.10.2: a line added to the body of an approved spec, of an approved plan and of an accepted intent each gave "0 new errors and 0 new warnings". So `finish` can apply a delta line that the approver never saw. The first promise of the tool is that the approver sees what is built.

## Decision Outcome

Decision: a new diagnostic, SD943 `approved-edited`, finds a body that differs from its approved text. `finish` refuses a delta line that differs from the approved text, in every profile.

### The rule of SD943

An artifact is an `intent.md` with the status `accepted`, or a `spec.md` or a `plan.md` with the status `approved`. SD943 reports an artifact that the diff adds or changes when its body differs from the approved text. The approved text is:

1. The text at the newest approval commit of the branch that the head still holds, when `[change] approval = "branch"` and the walk of the branch runs. A later approval commit therefore covers each edit before it. If the walk stops (a shallow clone, or a merge of another branch), the base tree is the approved text, as with `approval = "base"`. A status that no approval commit set (for example, an agent sets `accepted` again after `draft`) leaves the base tree as the approved text.
2. Else the text in the base tree, when the base tree holds the same status.

An artifact with no approved text (a draft, or a status that no approval commit set and the base tree does not hold) gets no SD943. A change that the branch added and finished gets none either: SD910 reason 7 reports it.

The way out is the one that the tool has: set the artifact to `draft` in a commit, then approve it again with an approval commit. The new approval commit is the new approved text.

### What the body is

The body is the file without its front matter, so a change of `class`, `areas` or any other field is not an edit of the body. A field is not the text that the approver reads. Two texts are the same when they differ only in line ends, in the spaces at the end of a line, in blank lines, in the spaces and the line breaks inside a task, or in the destination of a link (`](dest)` and `[label]: dest`).

### The free edits

The edits that are part of doing the work stay free. This list is complete.

| Edit | Reason |
| --- | --- |
| The task box of an item of `Order`, ticked or not | The plan is a to-do list, and `finish` needs each box ticked. |
| A `Skip:` label on a task, with its text | A task is closed with `Skip:` instead of a tick. |
| An `Actual:` label on a task, with its text | The builder writes the real hours after the work. |
| The section `## Deviations` | The builder writes there the differences between the plan and the work. |
| The section `## Lessons` | The builder writes there what the change taught. |
| The destination of a link | `spec-dna mv` rewrites the links to a document that it moves. |

`finish` writes nothing in an artifact: it deletes the folder of the change, and an artifact that the head does not have gets no SD943.

A deviation is free as text. A deviation that changes a delta line is not free: the edit of the delta line in `spec.md` is a change of the body of the spec, and SD943 reports it. The `Files` of a plan and the lines of a delta are not on the list.

### Severity

SD943 is a warning in `lite`, `standard` and `strict` in 0.10.3, so that a branch in flight does not break on `upgrade` ([ADR 0003](0003-distribution.md): a new rule is a warning). A key `SD943 = "error"` in `[rules]` makes it an error. The plan is that it becomes an error in `standard` and `strict` in the next minor version, and the release page of 0.10.3 says so.

### The rule of `finish`

`finish` already refuses a delta that differs from the delta of the base tree. It now also refuses when the delta differs from the delta that the newest approval commit in `base..HEAD` approved. This part works for a change that the branch adds, because for a change that the base tree has, the base tree is the reference. An approval commit here is the newest commit of `base..HEAD` that sets the status `approved` on `spec.md`, if its change to `spec.md` is the `status` line and nothing else (a change to another file does not matter to `finish`, and SD910 reason 4 counts it). If that commit changes more of `spec.md`, `finish` has no approval commit to compare with. The compare ignores the destination of a link, as SD943 does. This part is an error in every profile, because `finish` is the step that writes requirements. The message says that the delta differs from the approved text, and it gives the way out of SD943: set the spec to `draft`, approve it again, and run `finish` again. With `approval = "base"`, the way out has a later pull request for the new approval.

### Consequences

- Good: an edit of an approved body shows in `check`, with the first line that changed.
- Good: the reference is the approval commit, so the approver sees the text that is checked.
- Bad: a squash merge puts the approval commit out of the history, and `finish` reads no commit of the base. After the merge, `finish` has the base tree only, and it behaves as in 0.10.2. SD943 in the pull request that holds the approval commit is then the only guard, and in 0.10.3 it is a warning.
- Bad: `check` reads the approved text with 1 more git program when the diff changes an approved artifact.
- Bad: the front matter is not compared. A change of `class` or `areas` after the approval gives no SD943.
- Bad: a tool that rewrites an approved body (for example `upgrade` on an old tree) gives SD943 in its branch. The way out is the one above.
- Bad: `finish` does not read the author of the approval commit that it compares with. SD910 reason 3 reports an approval commit by a person who is not an approver, in the pull request.
- Bad: the list of free edits is narrow. A free section is an ATX heading of level 2. A box of `Concerns`, a nested box, and the second paragraph of a task that gets an `Actual:` label are text, and they give a warning. A list under a `Delta` heading is compared also inside a free section, and a line `- ADD ...` under `## Deviations` with no `Delta` heading is no delta line, so it is free. The title of a link, as in `[a](b "title")`, is cut with the destination, so a changed title gives no finding, and `finish` writes the new title; 0.10.2 does the same.
- Bad: an approval commit, then `draft`, then `approved` with more changes leaves `finish` with no approval commit to compare with. `check` reports the last commit with SD910, and 0.10.2 behaves the same.
- Bad: the next minor version makes SD943 an error in `standard` and `strict`, and [ADR 0003](0003-distribution.md) allows a new error only in a major release. The owner chose this for SD943 on 2026-12-27. ADR 0003 stays as it is, and the release page of 0.10.3 says that SD943 becomes an error in the next minor version.
- Bad: the proposed [ADR 0043](0043-the-command-audit.md) and `docs/dev/0.9.0.md` name the code SD943 for `audit-invalid`. The tool has no such code and no command `audit`. ADR 0057 takes the number, and the command `audit` takes another when it is built.
