---
status: draft
---
# SD943 stays on when a merge commit stops SD910: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0057](../../adr/0057-an-approved-artifact-does-not-change-in-silence.md) gives the rule of SD943, and its amendment gives the reasons of this change.

Rule 1 (the stop): a merge commit that merges another branch stops the walk of SD910 (reason 6). The stop does not stop SD943.

Rule 2 (the line): with `[change] approval = "branch"` and a stop of reason 6, SD943 reads the first-parent line of the branch. The line starts at the tip of `base..HEAD`. It follows the first parent of each commit, down to the last commit that `base..HEAD` lists. A commit that only a merged branch brings is not in the line.

Rule 3 (the approved text): on the line, an approval commit is a commit that an approver makes and that changes the `status` line of one artifact alone, as before. The approved text is the text at the newest approval commit of the line that the head still holds, as in rule 1 of the rule of SD943. A merge commit sets no approval. An approval commit that only a merged branch brings does not count. Else the approved text is the text in the base tree, when the base tree holds the same status.

Rule 4 (the edits): an edit that comes in with a merged branch is an edit of the artifact. If the head text of an approved artifact differs from the approved text, SD943 reports it, wherever the edit came from.

Rule 5 (the other stops): the stop of reason 5 (a shallow clone with an incomplete range) and each other stop keep the base tree as the approved text. The reasons 2, 3, 4, 7 and 9 give an artifact no approval commit, so they give no approved text, and the rule of SD943 leaves such an artifact without a finding.

Rule 6 (the message): the finding has the form of 0.10.3. It names the approval commit of the line.

Rule 7 (no other change): the lines of SD910, their text, their order and the exit code stay as in 0.10.3. A tree with no merge commit of another branch gets the same output as in 0.10.3. With `approval = "base"` the output is the same as in 0.10.3. The only new lines are lines of SD943 on a tree with a merge commit of another branch.

## Interfaces

- None: no interface document describes `check`. `docs/diagnostics.md` describes SD943, and ADR 0057 gets an amendment.
