---
status: accepted
---

# 0044. A base follow-up

## Context and Problem Statement

A real project finished a change whose code merged long before. Its record listed a shared build file. Later base commits changed existing lines of that file, far from the work. The rule of merged work ([ADR 0032](0032-acceptance-in-one-pass.md), amendment of 2026-12-08) keeps a record fresh only when the base added lines, so each such commit made the record stale (SD929). Each time, the fix was a full acceptance with the whole proof, and a new acknowledgement of each deviation, though no deviation changed.

A rule that compares the places of diff hunks is unsound: a diff can place a change at any of several equal lines.

How does a record get a short and honest check of the base edits? How does it keep the acknowledgement of a person where nothing that the person read changed?

Constraints: `check` has no network ([ADR 0006](0006-change-lifecycle.md)). The trust root stays the person who merges or acknowledges. A branch must not lower a rule with its own commits. The record keeps `format = 2`, and a record of 0.9.1 stays valid. ADR 0025 and ADR 0032 are at their hard budgets, so this ADR holds the rules. [The design of 0.9.2](../design/0.9.2.md) gives the detail (D137 to D141).

## Considered Options

- For the check: (1) a follow-up that reads only the base diff on the listed paths; (2) a rule that keeps the record fresh after an edit of lines that the record did not check; (3) a full run, as in 0.9.1.
- For the acknowledgement: (a) the walk keeps the counted entries over a commit that only adds a base follow-up; (b) a carry for each deviation to a new record; (c) a new acknowledgement, as in 0.9.1.
- For the proof: (i) the `Verify:` of each task whose `Files:` names a changed path; (ii) the whole `Proof`; (iii) no proof.

## Decision Outcome

Options 1, (a) and (i). Where the plan ties no command to a changed path, the proof is optional, as for merged work in 0.9.1.

- The base follow-up. `accept --follow-up` gives a follow-up of the kind `base` when SD929 has one reason, and the reason is the base. The fix is the diff of the listed paths from the commit of the last link to the tree now. At both links, each path of the fix has the entry of the base that the link holds, so the fix is a diff of the base. The check compares entries and reads no diff to place a change. The brief holds the diff, the delta, the invariants, the deviations and the commands of the tie. The entry binds the new tree.
- The record. `[[follow-up]]` gets the optional keys `kind` (`note` or `base`; no key means `note`) and `carried`. A base entry has `closes = []`.
- The limits. At most 3 base follow-ups in one chain. One budget of 16,384 bytes for the diff of the whole chain, for the notes and the base together. A rejected base follow-up makes the record `rejected`, and the stop rule counts its life.
- The carry. The walk keeps each counted entry of `acknowledged-by` over a commit that changes the record alone, keeps `acknowledged-by`, changes no other part, and only adds or fills one base follow-up whose `carried` lists the counted entries. Any other commit clears them, as before.
- The proof. A task of `Order` whose `Files:` names a path of the fix ties that path to the code span of its `Verify:`. When each path has a tie, the base follow-up runs those commands.

### Rejected

- Option 2: it needs to know which lines the record checked, and a diff cannot place a change among equal lines.
- Option 3 and option (c): the cost of a full review and a new acknowledgement for edits that change nothing of the work.
- Option (b): it needs an acknowledgement for each deviation and a walk over the earlier lives of a record. A new record is a new review, so a person reads it again.
- Option (ii): a command of old work can be old or can act on a shared environment. Option (iii): a base edit can break a command of the work.
- A carry for a note follow-up: a note fix changes the code of the branch after the person read the record.

### Consequences

- Good: a base edit of a listed line costs one short check, the commands of the tie, and no new acknowledgement.
- Good: a record of 0.9.1 needs no edit, and a note follow-up keeps its bytes and its brief.
- Bad: the chain proves less than a full acceptance. No agent reads the listed files whole in the merged tree. No person reads the base diff. A hunk can change the meaning of a line far from it. 2 base edits can break together what each keeps alone.
- Bad: a base follow-up that says `rejected` counts as a rejected record for the stop rule, also when the base, not the branch, broke the work.
- Bad: 0.9.1 reads `kind` and `carried` as unknown keys. Only one binary runs on a tree (design 0.8.2, D104).
- Bad: SD928 gets 3 more rules, and the walk gets one more rule.

## Amends

ADR 0025 and ADR 0032 are accepted. When the owner accepts this ADR, these rules apply in place of the named text:

- ADR 0025, "Who writes, and who acknowledges", item `branch`, "It counts the entry only if no later commit changes the record. The exceptions are ...": a commit that only adds or fills a base follow-up, with the rules of the carry, is one more exception. "An approver never acknowledges a text that changed after the approval": a carry changes no part of the record that the approver read.
- ADR 0032, "Decision Outcome", "The follow-up. An agent that did not write the fix reads its diff with the requirements, and runs `Proof`": an agent of a base follow-up reads the base diff and runs the commands of the tie.
- ADR 0032, amendment of 2026-12-08, "`accept` keeps the exact compare ... The walk of the acknowledgement does not change": a base follow-up binds the new tree, and the walk carries the counted entries.
- ADR 0032, amendment of 2026-12-08, "Bad: a base commit that changes any line of a listed file still costs both": it costs a base follow-up, until the limits.

## Amendments

### 2026-12-11: what the brief holds of the invariants

The section "Decision Outcome" says that the brief holds the invariants. This is true only with `[change] invariants = true` and an item in the section `Invariants` of the spec. The brief then holds the pin of each invariant, not the text of a rule. With the key off, the default, the brief holds no invariant. This is a correction of the text, and 0.9.2 behaves as this amendment says.
