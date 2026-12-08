---
status: approved
---
# The finish of work that merged long ago: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. Rules 1 to 5 are the [amendment of 2026-12-08 of ADR 0032](../../adr/0032-acceptance-in-one-pass.md#2026-12-08-the-record-of-merged-work). "The base" is the lifecycle base.

Rule 1: The commit that added the plan (A). When the tree of the base has `plan.md`, A is the newest commit of the first-parent line of the base that adds it (`git log -1 -m --first-parent --diff-filter=A <base>`). Else A is the newest commit of `HEAD` that adds it, as in 0.9.0. A shallow clone gives none. Steps 2 and 4 of the `paths` of `accept`, the roles of `[owners]` since the plan, the walk of `next` for merged work and rule 3 use A.

Rule 2: The merge of the work (E) is the newest commit of the same line, from A, whose diff against its first parent changes a path of `Files` outside the folder and a path in the folder of the change.

Rule 3: When the hash of `paths` is the `tree` of the last link, the record is fresh, and no new git process runs. Else the check finds R: among the first-parent commits of the branch, the oldest commit of the newest unbroken run whose folder record has that last `tree`. The hash of `paths` in R must be that `tree`. M is the merge base of R and the base. Each listed path P that differs from R in the tree that the check reads is stale, unless the 4 conditions c0 to c3 hold.

Condition c0: the tree of the base has the plan, A and E exist, and A and E are ancestors of M or M itself.

Condition c1: a diff of the branch against the base exists, P is not in it, and P has the same entry at R and at M.

Condition c2: P is a text file at R and in the checked tree, with the mode 100644 or 100755, the same on both.

Condition c3: rule 4 holds for P. With no R, each differing path is stale.

Rule 4: Condition c3 reads P as lists of lines, split at `\n` (a last line with a line feed and without one are the same), and runs no diff: at B (the first parent of A; with none, or with no file there, an empty list), at E, at R and in the checked tree. P keeps its record only when both of these hold. First, each line of P at R is in the checked file, in the same order: the base only added lines. Second, no line text that occurs more often at B than at E, or more often at E than at R, occurs more often in the checked file than at R. The files come from one batch read. A path that R or the checked tree does not have is stale, and so is a path whose file at B or at E git has in the tree and cannot read, as in a partial clone.

Rule 5: `accept` keeps its exact compare: a second entry needs the `tree` and the `paths` that the repository gives now. When only rule 3 keeps a record fresh, the refusal of a second `accept` says that the record is fresh for `finish`, and that a new entry needs a new record.

Rule 6: The cause in SD929. When no differing path is in the diff of the branch, and each one has another entry at the base than at M, the message says ``the base changed `<P>` after the acceptance (<commit>, <commit> and <n> more)``, with the reason of the path: the base removed or changed a line of the file, the base brought back a removed line, or why rule 3 gives no relief. The commits come from one `git log --no-merges R..HEAD -- <paths>`, at most 4. With no R, it says that no commit of the branch holds the tree of the record (a rebase, or a record that the base has): merge the base, do not rebase. Else the message and the cause of 0.9.0 stay, also when the branch changed a path and set it back to the text of the base.

Rule 7: For a cause of the base, the record item of `next` says ``the record `<path>` is stale, because the base changed `<P>` after the acceptance (<commits>): delete it, commit, and start <who> with the prompt `<line>` again``. It never offers a follow-up. An uncommitted edit that `accept` refuses is one more clause at the end: ``; first commit <paths>: `accept` refuses an uncommitted edit``. It does not replace the cause.

Rule 8: When a record is read and the local tip of the base is not the base, `next`, `finish`, and `check` where the diff deletes the folder read the listed paths at that tip, with no fetch. When rule 3 makes the record stale there, they print one note: ``the base `<ref>` (local tip <12 characters>, no fetch) changes `<P>` after the merge base, and the test merge makes the record of `<slug>` stale; merge the base, then run `spec-dna next <slug>` ``. `next` puts it in `notes`, and `finish` and `check` print it on stderr. In `check`, where `finish` deleted the folder, the note ends with ``the fix of SD929 applies after the merge of the base`` in place of the 2 steps. It changes no exit code and no JSON field name.

Rule 9: The walk of `next` for merged work (D132) reads the base line from A (rule 1), so a branch that went through the recipe of SD929 finds the merge of the work. The stage and the items after it are those of merged work.

Rule 10: For merged work, the item of the proof of `next` is done, and says ``optional: the commands of `Proof` of <plan>: the code merged earlier (since <commit>), and a command can be old or can act on a shared environment; read each command before you run it``.

Rule 11: When `HEAD` holds the record and the working tree or the index deleted it, the record item of `next` says ``the record `<path>` is deleted: commit the deletion, then start <who> with the prompt `<line>` ``.

## Interfaces

- None: no interface document describes these commands, and reference pages describe them. The contracts that change are the meaning of SD929 for a differing hash (code, name, severity and group stay), the text of its message and of the refusal of `accept`, the items of `next` of rules 7, 10 and 11, and one note (rule 8). The record format, the hashes, the keys, the exit codes and the JSON field names do not change.

## Decisions

- [[adr/0025-independent-acceptance]]
- [[adr/0032-acceptance-in-one-pass]]
- [[adr/0012-approval-in-the-branch]]

## Concerns

- [x] A base commit can undo the work, and a 3-way merge of 2 equal changes is clean. Resolved: rule 4 needs each line of R in the checked file, so no line can be taken away. A removed line cannot come back where the work made its text rarer. Task t2 tests it.
- [x] A removed line can come back where the work only moved it or renamed its file, or where another commit added the same text between the plan and the work. Resolved: a stated limit. For rule 4 it is an added line.
- [x] A rule that compared the places of diff hunks failed 2 times: a diff can place a change at any of several equal lines. Resolved: rule 4 reads no diff.
- [x] The relief is small: a base commit that changes or removes any line of a listed file makes the record stale. Resolved: a stated limit. The report of 0.9.1 asks the owner whether the real base commits only added lines.
- [x] A branch can delete and add `plan.md` again to move the anchor. Resolved by rule 1: the anchor comes from the base.
- [x] An added line can change what the work means: it can sit between the lines of the work, override one or make one dead. Resolved: a stated limit of the amendment.
- [x] A commit of the work after E that does not change the folder is in the file at R. Resolved: rule 4 keeps each line of R, and its second part reads the texts that left between E and R.
- [x] A file that the work did not change gets the same relief. Resolved: the base only added lines to what the acceptor read.
- [x] The new git processes can slow `status` and `next`. Resolved: they run only when a hash differs (rule 3), and for the note only when the tip is not the base. The benchmark of the release measures it.

## Open questions

- [x] Q1: does an acknowledgement carry over to a new record when the deviation texts did not change? Answer: no in 0.9.1. With rule 3 the record whose files the base changed only by added lines stays, with its entries. A carry-over would let an entry outlive the text that it acknowledged.
