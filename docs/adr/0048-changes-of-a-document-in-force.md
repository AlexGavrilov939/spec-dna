---
status: accepted
---

# 0048. Changes of a document in force

## Context and Problem Statement

0.9.3 made the end of a document in force strict ([ADR 0001](0001-information-model.md), amendment of 2026-12-11, and D150 of [the design of 0.9.3](../dev/0.9.3.md)). Outside `upgrade`, the type of a document in force does not change, and SD205 reports a change.

In the trial of 0.9.3, on a private corpus of about 1,900 documents, 2 documents of binding rules had the type `procedure`. Thus `context` did not serve them to each target, and they caused 5 of the 11 misses of arm B. On a synthetic project, a change from `procedure` to `rule` gives SD205.

SD402 accepts only an `accepted` successor, so a chain of 3 decisions gives an error on the first. A decision that a project stops with no successor has no way to end.

SD405 compares the `frozen` hash, which leaves out the link destinations. Thus `check` does not see text that a change adds in a destination, a link title or an anchor of an accepted decision ([issue #282](https://github.com/AlexGavrilov939/spec-dna/issues/282)).

Which type changes are safe? How does a chain of replacements end? How does a decision end with no successor? How does SD405 see text in a link and still accept a move?

Constraints: a type change ends nothing and removes no protection. The routes that 0.9.3 closed stay closed: `decision` to `requirements`, and `rule` to `requirements`. `mv`, `upgrade` and `import` rewrite links, and a current tree does not fail on the day of the upgrade. [Item 6 of the design of 0.10.0](../dev/0.10.0.md#item-6-smaller-changes) gives the detail.

## Considered Options

- For the type:
  - (1) a table of allowed directions that SD205 reads from the 2 trees;
  - (2) a type change only through a command that records it;
  - (3) no type change: a new document, and the end of the old one in its way.
- For the chain: (a) SD402 follows `supersedes` to an `accepted` decision; (b) the newest decision names each old one in `supersedes`, as today.
- For a decision with no successor: (i) a new status `withdrawn` with a `REMOVE` line; (ii) `superseded` by a decision with no other content.
- For the links of a locked text: (x) SD405 also compares the link destinations, after the renames of the diff; (y) a `frozen` hash with the destinations; (z) no change.

## Decision Outcome

Options 1, (a), (i) and (x). The type change, the chain and the links are in 0.10.0. The status `withdrawn` is in 0.10.1.

### The type change

The allowed directions for a document in force:

| From | To |
| --- | --- |
| `procedure` | `rule`, `requirements`, `interface` |
| `requirements` | `rule`, `interface` |

No other change of a document in force is allowed. A `rule`, an `interface` and a `decision` keep their type. SD205 does not read the type change of a document that is not in force, such as a `research` document. The budget rule below reads it.

SD205 does not read which command made the change. It accepts the change when the 2 trees show all of these:

- the head holds the document by its id, or by the old id as an alias after a move;
- a direction of the table;
- a document in force in both trees, in a layer that keeps documents forever, with the same status;
- each requirement of the base in the head document, with the same key and the same `frozen` hash (the hash without link destinations);
- a body text that matches the base by the renames of the diff ([ADR 0047](0047-budget-debt-and-the-split-of-a-document.md)). The new type can add the headings that it requires (SD305) and that the base did not have.

A hand edit that meets these conditions passes too, because it ends nothing. Each direction goes to a type with more checks, and no direction goes back, so a chain of allowed changes cannot go back. The status stays, because SD401 compares 2 statuses only for the same type. The rule for the body text also covers the link destinations in the requirements.

The budget ([ADR 0047](0047-budget-debt-and-the-split-of-a-document.md)): the size of the base counts only for a type change that SD205 accepts. Each other change of type compares like a new document, so a document over the budget of its new type gives SD702. 0.9.3 passes this route today: a `research` document of 60,000 characters becomes a `rule` with 0 new errors.

The command is `spec-dna mv <doc> --type <type>`, with one document:

- It writes the type and adds the headings that the new type requires.
- The place of a file can give its old type. Then the file moves to the folder of the layer of the new type, and the old id stays as an alias.
- A check runs first, and if it fails, nothing changes. Each id and alias still resolves. Each requirement of the base resolves to a requirement with the same `frozen` hash. Each requirement that the new type adds is a list item of the base text with the same sentence. The locked text of each accepted decision stays, and no error is new. One example of a new error is SD702 for a document that is not in force and is over the budget of its new type. Another example is SD203 for a bold list item that becomes a requirement with a key that is not a slug.
- In the section move, `--type` keeps its meaning of 0.9.3: the type of a new destination.

### The chain

SD402 accepts a `superseded` decision when its successors lead to an `accepted` decision. Each link is a decision with the status `superseded` that names the link before it in `supersedes`, and the last link is `accepted`. SD205 reads the same chain as the way of a decision, and the last link is in a layer that keeps documents forever. SD403 still reports a cycle. The other types keep the rule of today.

### The links of a locked text (SD405)

SD405 keeps its comparison of the `frozen` hash. A second comparison reads the locked text with its links, in the normal form of the hash: a destination, an angle-bracket destination, a link title, an anchor and the rest of the line of a reference definition. The locked text must match the base by the renames of the diff ([ADR 0047](0047-budget-debt-and-the-split-of-a-document.md)): each destination is the base destination or the destination that `mv` writes for a rename. Each other change gives SD405, and the message names the line of the first link that differs.

- In a locked text, a command writes only the destination of a rename. Each other link stays, and the command lists it, such as a link of `import` to a source outside the roots, or a link of `index` to a section of an old index. The proofs of `mv`, `index`, `upgrade`, `import` and `adopt` use the second comparison. After `upgrade` from 0.5, the base of the first pull request is the plan of `upgrade` ([ADR 0009](0009-upgrade-from-0-5.md)).
- A file that is not a document is no rename if the diff edits it, or if its bytes are at 2 or more new paths. The locked text keeps the old destination, SD606 reports it, and an amendment section with the new path clears it (ADR 0001, amendment of 2026-11-08, "Drift of an accepted decision"). A heading that a change renames in another document leaves the warning SD602.
- The exact paths of 0.10.1 do not apply: `mv` leaves a path mention in a locked text ([ADR 0051](0051-old-change-folders-and-path-mentions.md)).
- SD405 compares the base and the head only. `frozen` does not change, so no pin becomes stale ([ADR 0028](0028-roll-up-and-summaries.md)).

Limits: these cases still pass.

- A rename in the same change puts the words of the new path or anchor into a destination.
- A reference definition in an amendment, history or live section gives a destination to a label of the locked text.
- Text in a link destination of a requirement of another document in force, because SD205 compares the hash without destinations.

### The status `withdrawn` (0.10.1)

- A decision can move from `accepted` to `withdrawn`. The status is not in force, and no status follows it.
- Its way is a line `REMOVE <decision-id>` in the `Delta` of a spec that is approved before the change. The rules of a `REMOVE` line of today apply. The line has no hash, because the locked text of an accepted decision cannot change (SD405).
- `finish` applies the line: it sets the status `withdrawn`. SD914 accepts this form only for an accepted decision.
- A decision that supersedes another one cannot become `withdrawn` while that one rests on it. SD402 reports the older decision, as today.
- With `policy = "none"`, a project has no spec and thus no `REMOVE` line. Then `withdrawn` is no way of SD205. SD205 reports the change from `accepted` to `withdrawn`, and the decision needs a successor, as in 0.9.3. No protection goes away. This is a choice of the design.
- `context` lists a withdrawn decision as an inactive document.
- The name `withdrawn` stays (a choice of the design). Old corpora use the word, and `init` of 0.9.3 maps it to `rejected` for a decision. In 0.10.1, `init` no longer maps it for a decision.
- A `status-map` entry for `withdrawn` no longer applies to a decision. A map applies only to a word that the type does not allow. When each type of its root allows the word, the rule "already a status" makes the entry a configuration error. 0.10.1 ignores such an entry with a note in place of the error, so that a current configuration still loads. `upgrade` removes the entry. In a root of other types too, the entry still applies to them. Then `upgrade` keeps it and reports that a decision no longer reads it.

### Rejected

- Option 2: SD205 reads 2 trees. A record of the command adds a file, and a hand edit with the same result fails for no reason.
- Option 3: the text stays in 2 documents for a time, and each link must move.
- Option (b): the author must know the whole chain, and each new decision repeats the list.
- Option (ii): a decision with no content adds a document that says nothing.
- Option (y): a new hash makes each pin of a summary stale on the day of the upgrade, and a move changes it.
- Option (z): text that nobody accepted can enter an accepted decision.
- A direction to a type with fewer checks, such as `rule` or `decision` to `requirements`. It can take a rule out of the first tier of `context`, or a decision out of its lock.

### Consequences

- Good: a project moves its binding rules into `rules` with one command, and the proof shows that nothing ended.
- Good: a chain of replacements needs no edit of old decisions.
- Good: SD405 sees text in a link of an accepted decision, and a move still passes.
- Bad: a type change to `rule` gives the budget of a rule (6,000 characters), so a long procedure becomes debt ([ADR 0047](0047-budget-debt-and-the-split-of-a-document.md)).
- Bad: a procedure has no requirements. As a rule, its bold list items become requirements, so SD917, SD921 and the lint apply.
- Bad: a requirements document that becomes a rule leaves its area, so the summary of the area pins fewer requirements.
- Bad: for a type change that SD205 accepts, the budget check compares the size of the base with the budget of the new type. A document under the budget of its old type and over the budget of the new type thus becomes debt with no SD702. In 1 change, only the directions of the table take this route. In 2 changes, a document that is not in force can first become a `procedure` and then a `rule`.
- Bad: the chain is for decisions only.
- Bad: a hand rewrite of a destination in another form than `mv`, such as `./a.md` for `a.md`, gives SD405, also in a change that is open on the day of the upgrade. ADR 0003 allows this fix of an error rule, and the release notes list it.
- Bad: a decision of an old corpus with the status word `withdrawn` was `rejected` through the map. From 0.10.1 it is `withdrawn`. Both are not in force, but the output shows another word.
- Bad: with `policy = "none"`, a decision with no successor still has no way to end.
- Neutral: one new status and one new form of a delta line in 0.10.1. No new code.

## Amends

ADR 0001 is accepted and locked, so this ADR does not edit it. D150 is a decision of the design of the released 0.9.3. When the owner accepts this ADR, these rules apply in place of the named text:

- ADR 0001, amendment of 2026-12-11:
  - "the type of a document in force does not change": outside `upgrade`, it changes only in a direction of this ADR, with its conditions.
  - "a document in force of the same type": or the same document after an allowed type change.
  - The way of a decision, "names it in `supersedes` (SD402)": or a chain of `superseded` decisions ends at such a decision. From 0.10.1, the status `withdrawn` with its `REMOVE` line in an approved spec is a way too. With `policy = "none"`, it is no way.
- ADR 0001, "Lifecycle", row `decision`, "`proposed` → `accepted` → `superseded`; or `rejected`": from 0.10.1, `accepted` can also move to `withdrawn`.
- ADR 0001, amendment of 2026-11-08 (batch split), "because they are not frozen text" and "The frozen text of every accepted decision must not change". A link destination is locked text too, and only the rewrite of a rename of the diff can change it.
- The same amendment, item "Preservation check", "the same multiset". For `mv <doc> --type`, the `frozen` hashes of the base are a part of the hashes of the result. Each other requirement of the result is a list item of the base text with the same sentence.
- D150, row "Any type", "the type does not change outside `upgrade`", and row `decision`: the same rules as for ADR 0001.

## Amendments

### 2026-12-18: the hash of a pin

Status: accepted by the owner's word of 2026-12-18. These rules apply in place of the named text, also in the locked [ADR 0028](0028-roll-up-and-summaries.md).

- ADR 0028, "No new hash definition": a pin stores the hash of 0.9.3 (`pin_hash`). `frozen_hash` finds more links.
- Here, "`frozen` does not change": it does. A link-like text in a code span is text: SD405 names line 1, a requirement gives SD921.
- After `mv`, a pin can go stale for some link forms. `spec-dna refresh <id> --holds` fixes it.
