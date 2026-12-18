---
status: accepted
---

# 0047. Budget debt and the split of a document

## Context and Problem Statement

In the trial of 0.9.3, on a private corpus of about 1,900 documents, 180 documents stayed over the hard budget. 117 of them are decisions, 39 procedures, 13 requirements documents, 7 intents and 4 interface documents.

In `standard`, a document over the hard budget can grow by `budgets.growth` characters (4,000) in each change, and no limit applies to the sum. `check` marks such a document that did not grow as not new, so SD704 as an error never fails the gate, also in `strict`. On a synthetic project with `growth = 0`, a `mv` of another document made a link 20 characters longer in a document in debt. `check` gave SD702.

The budget check compares the size of the base with the budget of the type in the head. SD205 does not read the type change of a document that is not in force. Thus in 0.9.3, a `research` document of 60,000 characters becomes a `rule` with 0 new errors ([issue #283](https://github.com/AlexGavrilov939/spec-dna/issues/283)). The rule of [A change of type](#a-change-of-type) closes this route.

How does a project stop the growth of its debt with no debt file? How does it still amend a long decision and split a long document?

Constraints: the gate compares 2 trees, and there is no committed baseline file ([ADR 0001](0001-information-model.md), "Growth controls"). A new rule starts as a warning in a minor release, and a fix of an error rule can change results ([ADR 0003](0003-distribution.md)). An accepted decision keeps its locked text (SD405). The owner answered Q5 of the design: a long decision can still get an amendment. [Item 3 of the design of 0.10.0](../dev/0.10.0.md#item-3-budget-debt) gives the detail.

## Considered Options

1. The base is the record of the debt. `adopt` sets the allowance to 0, a new key keeps an allowance for amendments, and `mv --split` proposes the parts.
2. A committed debt file with a size for each document.
3. No change: the allowance of 4,000 characters in each change.
4. An error for each document over the hard budget.

## Decision Outcome

Option 1.

### The debt and the allowances

- The debt is the set of documents over the hard budget in the base. The base is the record, and there is no debt file.
- Step 4 of `adopt` ([ADR 0045](0045-the-adopt-flow-and-the-binding-rules.md)) writes `[budgets] growth = 0`. A document in debt then cannot grow, except the amendment allowance of an accepted decision. A project that does not run `adopt` keeps 4,000.
- `growth` stays the allowance of an area (SD706 and SD707). Thus `growth = 0` also freezes an area that is over its hard budget in the base.
- The new key `budgets.amendment-growth` is optional, a choice of the design. It applies only to an accepted decision. With no key, nothing changes: the growth of the amendment sections of a decision counts against `growth`, as today.
- With the key, no budget comparison counts the growth of the amendment sections of an accepted decision, up to the value of the key. That growth gives no SD702 and no SD703, and it does not make SD704 new, in each profile. The growth over the key, and the growth of the other text, count against `growth`. `adopt` writes 4000, so that a long decision can still get an amendment.
- An accepted decision under the hard budget in the base can cross it by such growth alone. Then it gets SD704 that is not new, in place of SD702. SD701 reads the size of the head, as today, because it compares no base.
- The key applies to the budget of a document. In the default graph, an area holds no decision, so the key does not change an area.

### The comparison

- The comparison with the base counts each character. Before it compares, `check` writes the renames of the diff into the links of the base text, as `mv` writes them. The size of the base is the larger of its 2 sizes, before and after this rewrite, so a link that keeps its old destination is no growth. The comparison also leaves out the headings that a type change of [ADR 0048](0048-changes-of-a-document-in-force.md) adds. A link that a person writes in another way than `mv` counts. The build does not use `strip_link_destinations` for this measure.
- The renames of the diff come from the 2 trees, not from the similarity match of git:
  - a document of the base that the head holds at another path, under its id or an alias;
  - a section or a requirement of the base whose id the head resolves in another document, by the alias that the move wrote. The link then names that document and the anchor there;
  - a file that is not a document, if the head does not hold it at its old path and holds the same bytes at exactly 1 new path;
  - a folder whose files all move by these rules to the same places under 1 new folder;
  - the document itself: when it moves, each relative link that resolves in the base names the same file from the new folder.
- A text matches its base when each link destination is the base destination or the destination of a rename, and the rest has the same normal form as for the hash (the white space joined). SD205, SD405 ([ADR 0048](0048-changes-of-a-document-in-force.md)) and the test for an edit use this rule.
- A change that differs from the base only in these parts makes no budget finding new. Without the rewrite, a `mv` of another document, or a `mv --split` of a document that it links, fails the gate. From 0.10.1, the rewrite also covers an exact path of a file that the same diff renames ([ADR 0051](0051-old-change-folders-and-path-mentions.md)). The text comparison of the type change and the test for an edit use the same rule.
- With the key, the comparison also leaves out the amendment sections of an accepted decision if their growth is at most the key. When they grew by more, only the growth over the key counts.
- SD704 keeps the severity of today: a warning in `lite` and `standard`, an error in `strict`, and a `[rules]` key overrides it. The owner answered Q7 of the design: the `strict` profile alone behaves as today. SD704 of a document in debt that did not grow is not new. SD704 is new today only in 2 cases. The first is a part that a split moves out. The second is a root with `enforce-budgets = false`, when the document is new, crossed the budget or grew.
- On an edit, SD704 is new only with an explicit rule. The change must edit the body text of a document in debt, by the measure above. The entry `SD704 = "error"` in `[rules]`, of the root of the file or of the top level, must give the severity. Then a change that touches a document in debt fails until the document fits.
- `check` tells the 2 sources apart with the setting of a code: a rule, or the default of a profile. The order of today stays. The build adds a mark for the entry of the code itself, so that the group entry `budgets = "error"` does not make SD704 new.
- A project that has the entry `SD704 = "error"` today gets new errors at the upgrade. ADR 0003 allows this as a fix of an error rule, and the release notes list it.
- With `growth = 0`, a delta that makes a document in debt longer gives a new error (SD702), so `finish` stops by its rule of today. The author splits the document first.

### A change of type

- The size of the base counts after a change of type only when SD205 accepts the change, by the conditions of ADR 0048. Then a document whose base size is over the budget of its new type gets SD704, not SD702.
- Each other change of type compares like a new document. A document that was `research`, draft, proposed or superseded in the base, and that is over the budget of its new type, gives SD702.
- 0.9.3 passes this route today. ADR 0003 allows this as a fix of an error rule, and the release notes list it. Thus step 1 of `adopt` refuses such a candidate and says to split it first.

### The split

`spec-dna mv <doc> --split` proposes the parts from the level 2 sections, shows them, and moves them with the section move of today (`mv <doc>#<section>... <to>`).

- The preservation check of `mv` runs first. Old ids stay as aliases, and links still resolve.
- A decision keeps its locked text: only its amendment and history sections move, into a research document, as today.
- A part that a split moves out of a document in debt gives SD704, as today (ADR 0001, amendment of 0.3.0). `check` marks this SD704 as new, so in `strict` each part over the hard budget is a new error.
- The form takes one document. `--split` does not combine with a destination.

### Rejected

- Option 2: a committed list of sizes changes with each change, and 2 branches give a merge conflict. ADR 0001 has no committed baseline file.
- Option 3: the trial shows growth with no limit for the sum.
- Option 4: a corpus with 180 documents in debt fails each change on the day of the upgrade.
- An allowance for each document: the base holds each size already, and a key for each document is a list of sizes.
- An exemption of the decisions from `growth = 0`: a decision grows in its amendment sections, and the new key gives that allowance only.
- A comparison with no link destinations at all: text inside a destination then grows with no limit.

### Consequences

- Good: the debt cannot grow, except the amendment allowance of an accepted decision, and the base shows it with no file.
- Good: a document that is not in force cannot change in 1 step into a type whose budget it exceeds with no error.
- Good: with the key, a long decision can still get an amendment in each profile, `strict` too (Q5).
- Good: a project with no new key and no entry for SD704 sees no change.
- Bad: with the key, an accepted decision can grow by the allowance in each change with no new finding. No limit applies to the sum. It can also cross into the debt this way.
- Bad: the `strict` profile alone does not stop a change that edits a document in debt. A project must write the entry for SD704.
- Bad: with the entry, one change must bring a document in debt under the budget. A split, a `REMOVE` line or a `finish` that leaves it over the budget fails.
- Bad: a split cannot fix most of the 117 long decisions of the trial corpus, because their text is locked. A move of their amendment sections fixes 6. The others stay in the debt until a new decision replaces them.
- Bad: of the other 63 over-budget documents, 19 have 1 or more sections over the budget alone. A split by level 2 sections does not fix them.
- Bad: with `growth = 0` and a table `[budgets.area]`, an area over its hard budget in the base cannot grow either. SD706 is an error in `standard` and `strict`.
- Bad: a type change that SD205 accepts can put a document into the debt with no SD702. The check reads the budget of the new type (ADR 0048). This is a limit of the design.
- Bad: 2 changes pass where 1 does not. A document that is not in force becomes a `procedure`, and then a `rule`. Thus up to 28,000 characters can become a rule with no new error.
- Bad: the larger size of the base gives some room. A change can add as many characters as the rewrite of its renames adds or removes.
- Neutral: SD405 uses the same renames for the links of the locked text of a decision ([ADR 0048](0048-changes-of-a-document-in-force.md), [issue #282](https://github.com/AlexGavrilov939/spec-dna/issues/282)).
- Neutral: one new optional key and one new form of `mv`. No new code and no new type.

## Amends

ADR 0001 is accepted and locked, so this ADR does not edit it. When the owner accepts this ADR, these rules apply in place of the named text:

- ADR 0001, amendment of 2026-11-08 (rulings before session 3), item "Hard budget":
  - "Growth is net": `check` first writes the renames of the diff into the links of the base text, as `mv` writes them, and the base has the larger of the 2 sizes. From 0.10.1, it does the same for an exact path. The comparison also leaves out the headings that an allowed type change adds. With `budgets.amendment-growth`, it leaves out the growth of the amendment sections of an accepted decision up to that value.
  - "under the hard budget in the base and is over it now": an accepted decision can cross the budget by that growth alone. Then it gives SD704 that is not new. After a change of type, the size of the base counts only for a change that SD205 accepts. Each other change of type compares like a new document.
  - "did not grow gives a warning (SD704)": SD704 takes the severity of its rule or of the profile. On an edit of the body text, it is new only if the entry `SD704 = "error"` of `[rules]` gives that severity.
- ADR 0001, amendment of 2026-11-11 (0.3.0), item "Growth allowance", "can grow by at most `[budgets] growth` characters". With the key, the growth of the amendment sections of an accepted decision up to that value gives no SD702 and no SD703. The other growth keeps this rule.

## Amendments

### 2026-12-15: the type of a base document (0.10.0)

Status: accepted under the owner's word of 2026-12-16.

A change of `spec-dna.toml` alone can change the type of a file. The budgets read the base with the configuration of the head, so a `research` document became a `rule` with no SD702 ([issue #283](https://github.com/AlexGavrilov939/spec-dna/issues/283)).

- When `check` reads the base with the configuration of the base ([ADR 0001](0001-information-model.md), amendment of 2026-11-30), the budget comparison takes the type of a base document from that configuration. A file that it reads as no document compares like a new document. The budget values stay those of the head.
- This replaces "The budgets ... keep the configuration of the head" of that amendment, for the type only. ADR 0001 stays locked.
- Limit: a change that also moves the pin still passes, because the configuration of the head then reads the base.
