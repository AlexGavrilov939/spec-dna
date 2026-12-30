---
status: approved
---
# SD943 stays on when a merge commit stops SD910: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0057](../../adr/0057-an-approved-artifact-does-not-change-in-silence.md) gives the rule of SD943, and `docs/diagnostics.md` gives the rule of this change.

Rule 1 (the stop): a merge commit that merges another branch stops the walk of SD910 (reason 6). The stop does not stop SD943.

Rule 2 (the line): with `[change] approval = "branch"` and a stop of reason 6, SD943 reads the first-parent line of the branch. The line starts at the tip of the branch. This is `HEAD`, or the second parent of `HEAD` when `HEAD` is the test merge of a code host (a merge commit with the base as its first parent, as `Git::branch_tip` finds). The line follows the first parent of each commit, down to the last commit that `base..HEAD` lists. A commit that only a merged branch brings is not in the line.

Rule 3 (the approved text): on the line, an approval commit is a commit that an approver makes and that changes the `status` line of one artifact alone, as before. The approved text is the text at the newest approval commit of the line that the head still holds, as in rule 1 of the rule of SD943. The status of an artifact at a merge commit of the line is the status of its file at that commit, so a merge that brings `draft` makes the next approval commit of the line the approved text. A merge commit sets no approval, and an approval commit that only a merged branch brings does not count: if a merged branch approves the spec again, the older approval commit of the line stays the approved text, and SD943 reports the merged text. Else the approved text is the text in the base tree, when the base tree holds the same status.

Rule 4 (the edits): an edit that comes in with a merged branch is an edit of the artifact. If the head text of an approved artifact differs from the approved text, SD943 reports it, wherever the edit came from.

Rule 5 (the other reasons): reasons 1, 2, 3, 4 and 7 of SD910 name an artifact that no approval commit of an approver approved, or a change that the branch finished. Such an artifact has no approved text, and it gets no SD943, as in 0.10.3. Reasons 8 and 9 do not stop SD943, in 0.10.3 or after this change. Reason 5 (a shallow clone) stops SD943 as before: the range of `base..HEAD` is not the branch there, so the approved text is the text in the base tree. A shallow clone with no merge base can hide SD943. This is a limit of 0.10.3 that this change keeps.

Rule 6 (the message): the finding has the form of 0.10.3. It names the approval commit of the line, or the base tree. The way out is the way out of a walk that runs.

Rule 7 (no other change): the lines of SD910, their text, their order and their count stay as in 0.10.3. A tree that has no merge commit of another branch gets the same output as in 0.10.3, and so does a tree with `approval = "base"`. On a tree with such a merge commit, SD943 follows rules 2 and 3, so its lines can differ from 0.10.3: a new line where 0.10.3 had none, and a changed or a removed line where a later approval commit of the line covers an edit that the base tree does not. The summary line and the exit code follow the lines of SD943 and the severity of SD943, and no other rule.

## Interfaces

- None: no interface document describes `check`. `docs/diagnostics.md` describes SD943, and ADR 0057 gets an amendment.
