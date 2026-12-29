---
status: accepted
---

# 0057. An approved artifact does not change in silence

Status: accepted under the owner's word of 2026-12-27.

## Context and Problem Statement

[Issue 305](https://github.com/AlexGavrilov939/spec-dna/issues/305) reports a hole in 0.10.2. After the approval of a spec, a plan or an intent, a later commit can change its body, and `check --base` gives no new diagnostic. SD910 reads the `status` line and the paths in `Files`, and it reads nothing else of an approved artifact. On a synthetic tree, a line added to each of them gave "0 new errors and 0 new warnings" in 0.10.2. So `finish` can apply a delta line that the approver never saw.

## Decision Outcome

Decision: a new diagnostic, SD943 `approved-edited`, finds a body that differs from its approved text. `finish` refuses a delta line that differs from the approved text, in every profile.

### The rule of SD943

An artifact is an `intent.md` with the status `accepted`, or a `spec.md` or a `plan.md` with the status `approved`. SD943 reports an artifact that the diff adds or changes when its body differs from the approved text. The approved text is:

1. The text at the newest approval commit of the branch that the head still holds, when `[change] approval = "branch"` and the walk of the branch runs. A later approval commit therefore covers each edit before it. If the walk stops (a shallow clone, or a merge of another branch), the base tree is the approved text, as with `approval = "base"`.
2. Else the text in the base tree, when the base tree holds the same status.

An artifact with no approved text (a draft, or a status that no approval commit set and the base tree does not hold) gets no SD943. A change that the branch added and finished gets none: SD910 reason 7 reports it.

The way out: set the artifact to `draft` in a commit, then approve it again. The new approval commit is the new approved text.

### What the body is

SD943 compares everything that a command reads from the artifact, wherever it stands in the file. The body is the file without its front matter, but with the `class` of the front matter, because the gate reads it. The other fields (`areas` and the rest) are not part of the body. Two texts are the same when the lines are the same and the items that a command reads are the same. The lines may differ in line ends, in the spaces at the end of a line, in blank lines (but a blank line inside an item of a section that a command reads, but not of a task, splits it in paragraphs, and that is a change), in the spaces and the line breaks inside a task, and in the destination and the title of a link (`](dest "title")` and `[label]: dest`).

A command reads each list item of the sections `Delta`, `Interfaces`, `Decisions`, `Concerns`, `Files`, `Follow-ups`, `Order`, `Open questions` and `Invariants`, and the heading that names such a section, in any form that the parser reads (ATX, setext, with marks such as bold). `Invariants` is a section at level 2 only. A command reads them under a `###` heading, in a quote, and inside the sections `## Deviations` and `## Lessons`. A blank line or a line break can change what the parser reads (it ends an HTML block, or it joins a label to a task) with no change of a line, so SD943 compares the items too. The items of `## Deviations` are free. A list under a free heading is either read as an item, and then SD943 compares it, or not read, and then `finish` does not apply it.

### The free edits

The edits that are part of doing the work stay free. This list is complete.

| Edit | Reason |
| --- | --- |
| The task box of an item of `Order`, ticked or not | The plan is a to-do list, and `finish` needs each box ticked. |
| A `Skip:` label on a task, with its text | A task is closed with `Skip:` instead of a tick. |
| An `Actual:` label on a task, with its text | The builder writes the real hours after the work. |
| The prose and the items of `## Deviations` and of `## Lessons` | The builder writes there the differences from the plan and what the change taught. A list that a command reads stays compared. |
| The destination of a link | `spec-dna mv` rewrites the links to a document that it moves. |

`finish` writes nothing in an artifact. A deviation that changes a delta line is not free: the line is a delta line, and SD943 reports it.

### Severity

SD943 is a warning in `lite`, `standard` and `strict` in 0.10.3, so that a branch in flight does not break on `upgrade`. A key `SD943 = "error"` in `[rules]` makes it an error. It becomes an error in `standard` and `strict` in 0.11.0, under the amendment of 2026-12-27 to [ADR 0003](0003-distribution.md).

### The rule of `finish`

`finish` already refuses a delta that differs from the delta of the base tree. It compares the text of each delta line. If a later commit removes a nested line or a paragraph break of a delta line, only SD943 reports it. If the delta is the same as in the base tree, or the base tree has no such change, `finish` also compares it with the delta that the newest approval commit in `base..HEAD` approved, and it refuses a difference. An approval commit here is the newest commit of `base..HEAD` that sets the status `approved` on `spec.md`, if its change to `spec.md` is the `status` line and nothing else. Else `finish` has no approval commit. The compare ignores the destination and the title of a link. This part is an error in every profile: `finish` writes requirements. With `approval = "base"`, the new approval comes in a later pull request.

### Consequences

- Good: an edit of an approved body shows in `check`, with the first line that changed, and the approver sees the text that is checked.
- Bad: a squash merge puts the approval commit out of the history, and `finish` reads no commit of the base. After the merge, `finish` has the base tree only, as in 0.10.2, and SD943 in the pull request that holds the approval commit is the only guard.
- Bad: a tool that rewrites an approved body gives SD943 in its branch.
- Bad: a box of each section but `Order`, a nested box, and a `Skip:` or `Actual:` label that stands before a later paragraph or code block of its task are text, and they give a warning. A changed title or destination of a link gives no finding (if it holds no task label), and `finish` writes it after the merge, as in 0.10.2. For a change that the base has, `finish` stops at it. A `Skip:` or `Actual:` label on a box item with no task id is text.
- Bad: a paragraph under a `### Files` heading inside a free section is read for hints only (`next`, `status`, SD913, SD915), and SD943 skips it. A `spec-dna mv` of a document that a delta links to can stop `finish`, as in 0.10.2.
- Bad: an approval commit, then `draft`, then `approved` with more changes of `spec.md` leaves `finish` with no approval commit to compare with, as in 0.10.2.
- Bad: the proposed [ADR 0043](0043-the-command-audit.md) names SD943 for `audit-invalid`. ADR 0057 takes the number.

## Amendments

### 2026-12-30: a merge commit of another branch

This amendment replaces the sentence of rule 1 of "The rule of SD943" that says: if the walk stops (a shallow clone, or a merge of another branch), the base tree is the approved text. In 0.10.3 the merge of another branch stopped SD943 as it stops SD910 (reason 6). A branch that approved a spec, took in another branch and then edited the spec got SD910 errors and no SD943.

- A shallow clone (reason 5) still stops the walk of SD943. The base tree is the approved text.
- A merge commit of another branch (reason 6) does not stop SD943. The approved text is the text at the newest approval commit of the first-parent line of the branch: the tip of `base..HEAD`, its first parent, and so on. A merge commit sets no approval. An edit that comes with the merged branch is an edit of the artifact.
- An approval commit that only the merged branch brings does not count, as SD910 does not count it. A status that only the merged branch approved has no approved text, and it gets no SD943. This is a limit.
- An artifact that no approval commit of an approver approved (SD910 reasons 2, 3 and 4), and a change that the branch finished (reason 7), still have no approved text.
- SD910 does not change: it reports the same lines for the same tree.
