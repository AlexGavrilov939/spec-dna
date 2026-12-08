---
status: accepted
---

# 0032. Acceptance in one pass

## Context and Problem Statement

[ADR 0025](0025-independent-acceptance.md) gives each change with a plan one acceptance run after the review. Part A of 0.8.0 used it on 2 of its own slices. One slice had 8 runs of about 20 minutes and 200k tokens each, and each run said `rejected`. Each code edit made the record stale, also the fix of a `nit`, and nothing stopped the loop.

On 2026-11-21 the owner asked for 5 changes:

- a record only for a `higher-risk` change in `standard`
- one pass that is also the review
- a stop after 2 rejected records
- the texts of 0.7.1 in `lite`
- the agent roles of `[owners]` only

How does the gate keep these rules when an agent can write each file of the branch?

Constraints: `check` has no network ([ADR 0006](0006-change-lifecycle.md)). The trust root stays the person who merges or approves. A branch must not lower a rule with its own commits (Q43 of the design). `lite` changes in nothing. No release has the record of part A.

## Considered Options

- For the count: (1) the commits of the branch; (2) a counter in the record; (3) an archive file for each rejected record.
- For the word of the owner: (a) a new approval of the plan; (b) a new command or a trailer.
- For one pass: (i) `accept` merges into the skill `review`; (ii) 2 skills.
- For the fix of a note: (x) a follow-up that binds the new tree after a short check. The other options are (y) no check, and (z) a new full run.

## Decision Outcome

Options 1, (a), (i) and (x). [Section 15 of design 0.8.0](../design/0.8.0.md#15-acceptance-in-one-pass) (D70 to D79) gives the detail.

- The need. `[change] acceptance-for` (`none`, `higher-risk`, `all`; the default is `all` in `strict`, else `higher-risk`) or a matched role of `[owners]` asks for a record. Each value is the stricter of the head and the base configuration. The class is `higher-risk` when the head, the base or a commit of the branch says so. It is also `higher-risk` when no class is set, or when SD917 says so.
- One pass. The skill `review` holds the steps of the record, and the agent `acceptor` reviews and writes it. `next` has one item.
- Format 2: `roles`, the severities `blocker` and `note`, and `[[follow-up]]`. Only a reason gives `rejected`, and in one life of a record `rejected` never becomes `accepted`.
- The follow-up. An agent that did not write the fix reads its diff with the requirements, and runs `Proof`. The whole chain has a diff of at most 16,384 bytes. The brief hashes the object ids, not the diff text.
- The stop rule. The commits of the branch count the rejected records. After 2, `next` names the owner. With `branch`, SD941 needs an approval commit of the plan after the second. With `base`, the merge decides.
- The friction. `next` prints a quoted prompt that the acceptor runs. With the hook `protect-approvals`, rule D reads the command text and denies a commit of the acceptor with another path.
- `lite`. The text above the marker line of each generated file has the bytes of 0.7.1.
- `[owners]`. A person entry gives a warning, not exit code 3. One entry answers each matched role.

### Rejected

- Option 2: an agent can edit the counter. Option 3: an agent can delete a file that the branch added.
- Option (b): a trailer is text of an agent, and a command adds surface.
- Option (ii): one more description in each request, and 2 steps to learn.
- Option (y): no agent reads the fix. Option (z): the cost of part A.
- A `SubagentStart` hook for the brief, and `isolation: worktree` for the acceptor (design, D75).

### Consequences

- Good: in `standard`, a `routine` change has the flow of 0.7.1. A fix of a note costs a short check. A change has at most 2 full runs before the owner decides.
- Bad: with `base`, or with no hook, the gate cannot stop a third run or prove that a record commit is alone.
- Bad: a rewrite of the history of the branch hides rejected records from the count.
- Bad: nothing in spec-dna stops a shell call of the acceptor that writes outside its worktree.
- Bad: the profile selects 2 more things at run time.

## Amends

ADR 0017, ADR 0025 and ADR 0027 are accepted and locked, so this ADR does not edit them. When the owner accepts this ADR, these rules apply in place of the named text:

- ADR 0017, "Decision Outcome", "At run time, the profile sets the severity of each code". The profile also selects the text of each generated file and the default of `acceptance-for`.
- ADR 0025, "Context and Problem Statement", "each change that has a plan needs an independent acceptance": only a change of the need above.
- ADR 0025, "When a record is needed", item 2: the need above. The sentence "A plan is also new when `base..HEAD` added it or when no commit added it" changes. The new text is: when the tree of the lifecycle base does not have it, or when no ancestor of the base added it. The code reads the base tree, not `base..HEAD`.
- ADR 0025, "When a record is needed", item 4: one entry with `roles` answers each role that matches a role path, with no `--role`. A matched role needs a record, also for a `routine` change.
- ADR 0027, "Owners by path", items 3 to 5: one entry with `roles` answers each role that matches a role path, with no `--role`. A matched role needs a record, also for a `routine` change.
- ADR 0025, "The record", items 2, 3 and 5: format 2 and the brief of format 2. "no `important` finding" becomes "no `blocker` and no rejected follow-up". The acceptor runs the prompt of `next`.
- ADR 0025, "The tree of the record", item 2: the hash compares with the `tree` of the last follow-up.
- ADR 0025, "`finish`", item 2: `finish` also stops on SD941.
- ADR 0025, "Not the author", item 2, and "Who writes", item 1: the skill `review` gives the prompt. Rule D guards the commit where the hook exists.
- ADR 0025, "Consequences", "each change costs one more agent run": one pass, only for a change of the need above.
- ADR 0027, "Consequences", "each matched role costs one more acceptance run": one pass, only for a change of the need above.
- ADR 0025, "Amends", the item on ADR 0023: the set of D2 has no skill `accept`.
- ADR 0027, "Owners by path", item 1: a login or an e-mail gives a warning, not exit code 3.
- ADR 0027, "Deviations", item 4: `finish` prints the entries of the record.

## Amendments

### 2026-11-23: the advisor of the acceptor

The answer to Q54 adds the key `advisor` to the entry `acceptor` of `[harness.roles]`. Its default is `false` in `standard` and `true` in `strict`, and `init` writes it. With `false`, `acceptor.md` has one more line: do not consult the advisor. A subagent gets the advisor of its session, and no setting of an agent file removes it, so the line is a soft rule. The profile thus selects a third thing, also for ADR 0017. [D81](../design/0.8.0.md#d81-the-advisor-of-the-acceptor-q54) gives the detail.

### 2026-11-25: a team with no advisor

Status: accepted under the owner's word of 2026-11-25 for "ADR amendments that the fixes below need".

Since the amendment of 2026-11-24 of [ADR 0004](0004-harness.md), a new project of `lite` or `standard` has no advisor. 2 rules follow. ADR 0004 is 42 characters under its hard budget, so this ADR holds the second rule. The change `part-a-leftovers` makes the fix.

- "`lite`": in the team page of a `lite` team with no advisor, the section "Check after a restart" has no step on the advisor, as in `standard`. 0.7.1 wrote the steps `/advisor` and `Advising` for each team. The other text of each generated file of `lite` keeps the bytes of 0.7.1, and a `lite` team with the advisor keeps the team page of 0.7.1.
- ADR 0004, "`.claude/settings.json` is a merge": when `init --reconfigure` turns the role `advisor` off (the model `none`, or the level `none`), it removes `advisorModel` if the value is the advisor model of the old configuration. The preview shows the removal. Another value stays, with its `kept` line. With the key, Claude Code keeps an advisor that the configuration and the model-team line no longer name.

### 2026-12-07: the record of a change of documents only

Status: accepted by the owner on 2026-12-07, before the build of the change trial-leftovers.

A real project (trial A) found that a change that edits only documents cannot get a valid record. The code tree leaves out each path of `[evidence] tree-exclude` (`**/*.md` by default), so `accept` gives `paths = []`. SD928 then reports "`paths` is empty, and a task of the plan has `Files:` with a path". The only way out was `Files: none` in each task, which hides the files of the plan. When the owner accepts this amendment, these rules apply in place of the named text. The `accept` section of `docs/commands.md` and the rows of SD928 and SD929 of `docs/diagnostics.md` give the detail.

- ADR 0025, "The tree of the record", item 1, "`paths` holds the code paths": when the diff and the paths since the commit that added the plan give no code path in `scope`, `accept` runs the same 2 steps with document paths. A document path is a path that the code tree leaves out only by `tree-exclude`. The 2 steps leave out each kind of document that `finish` writes: the document of a delta line, a roll-up document and a generated index. `paths` holds code paths only, or document paths only. `tree` is the hash of `paths` in the form of 0.8.0, and a document gets its entry from the reader of the code tree with no filter. A record of code paths keeps its bytes and its hash, and the format stays 2.
- ADR 0025, "The tree of the record", item 2, and item 3, "a Markdown edit changes nothing": an edit of a document that `paths` lists makes the record stale (SD929), also a base commit in the test merge. A document that `paths` does not list makes no record stale.
- Design 0.8.0, D3, the rules of a valid record (SD928), "`paths` ... holds code paths that `scope` matches": `paths` holds code paths only, or document paths only, that `scope` matches.

The code tree of [ADR 0024](0024-test-report-as-evidence.md) does not change, so a test report keeps its hash.

### 2026-12-08: the record of merged work

The owner allowed it in the task of 0.9.1. ADR 0025 is full, so this ADR holds it.

A real project finished a change whose code merged long before. 2 base commits to a shared build file that the record lists each cost a full acceptance and a new acknowledgement of the same deviations. These rules apply in place of the named text.

- The commit that added the plan: when the tree of the lifecycle base has the plan, the newest commit of the first-parent line of the lifecycle base that adds it. Else the newest commit of `HEAD` that adds it, as before. A branch cannot change the first case. `accept`, `next` (D132 of design 0.9.0) and the rule below use this definition.
- The merge of the work: the newest commit of the same line, from the commit that added the plan, that changes a path of `Files` and a path of the folder of the change.
- ADR 0025, "The tree of the record", item 2, as ADR 0032 amends it. When the hash differs, the check reads the record against R: the commit of the branch that added the last link. The hash of `paths` in the tree of R must be the `tree` of that link. A commit of the lifecycle base is no R. A listed path P that differs from R makes the record stale, unless each condition is true:
  1. The commit that added the plan and the merge of the work are in the history of the merge base of R and the lifecycle base.
  2. P has the same entry at R and at that merge base. P has the same entry in the tree that the check reads and in the lifecycle base.
  3. P is a text file with the same mode at R and in the tree that the check reads. No diff of condition 4 adds or deletes P.
  4. The work lines are the lines of P that the diff from the first parent of the commit that added the plan to the merge of the work changes, and that no commit changed after the merge of the work and before R. P has a work line. A work line takes the lines next to it that have a text which the work added or removed there: a diff can place a change at any of them. No change from R to the tree that the check reads changes a work line or adds a line between 2 work lines. Where the work deleted or replaced lines, no such change touches the line before or after them.
- ADR 0025, "The tree of the record", item 3, "a real conflict of meaning": only for a path that the branch changes, and for a base change that condition 4 finds.
- ADR 0032, amendment of 2026-12-07, "also a base commit in the test merge": the same rule applies to a document path.
- ADR 0025, "Consequences", "an edit of the code after the acceptance stops `finish`": an edit of the branch, or a base edit of a work line.
- SD929 names the cause: the branch, or the base and its commits since R.
- `accept` keeps the exact compare: a new entry binds the tree that it reads. The walk of the acknowledgement does not change.
- `next`, `finish`, and `check` where the diff deletes the folder, print one note when the local tip of the base, with no fetch, would make the record stale in the test merge.

The rule no longer proves that the acceptor read each line of a listed file in the merged tree. It proves that the work lines have no change, and that the base made each other change of the file. A base edit of other lines can change the meaning of the work, or bring back a deleted line elsewhere. The base already had this trust for each path that `paths` does not list. A commit of the work after the merge of the work that does not change the folder of the change counts as a base commit. The result now depends on the lifecycle base and on a line diff with fixed options. A rebase, or a record that the base already has, gets no relaxation: merge the base.

Good: a base commit outside the work lines costs no new acceptance and no new acknowledgement. Bad: a record whose hash differs costs a fixed number of more git processes. A follow-up after a merge of the base holds the base edits in its diff.
