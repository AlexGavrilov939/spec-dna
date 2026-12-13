---
status: accepted
---

# 0050. Repeated requirements

## Context and Problem Statement

In the trial of 0.9.3, a model judged 108 statements as repeats of a statement in another document. The corpus was a private corpus of about 1,900 documents. The overlap of 2 statements is the share of the words of the shorter one that the other one holds. The longer one has at most 2 times the words. An overlap of 0.9 or more found 7 of the 108, 0.8 found 10, and 0.7 found 16. The probe compared the overlap only with text near the judged place. Thus these figures are a recall with the place known, and nobody measured the false findings. For 59 of the 108, a judged place was in the first 3 candidates by rare words. The binary has no model, so it cannot judge a repeat in other words.

How does the tool help a person or an agent find the repeats and give each one home, with no automatic merge of 2 texts? The owner answered Q6 of [the design of 0.10.0](../dev/0.10.0.md#answers-of-the-owner): a report of near-equal statements plus candidates, and a person or an agent judges. [Item 4 of the design](../dev/0.10.0.md#item-4-repeated-statements-0101) gives the detail. This ADR is for 0.10.1.

## Considered Options

1. A report of near-equal statements and candidates, and a move to one home with `mv`.
2. A diagnostic for each repeat.
3. An automatic merge of the 2 texts.
4. A judgment by a model through the agent, in the form of `audit` ([ADR 0043](0043-the-command-audit.md)).

## Decision Outcome

Option 1, in 0.10.1.

### The report

`spec-dna stats --order --list` reads the requirement lines and the sentences of the documents in force. It shows 3 kinds of item:

- A repeat: 2 statements in 2 documents with an overlap of 0.9 or more, by the measure of the context above.
- A repeat that differs: a repeat whose numbers or identifiers are not the same.
- A candidate: for each requirement, at most 3 places with the most rare words in common. A person or an agent judges it.

`stats --order` counts them ([ADR 0045](0045-the-adopt-flow-and-the-binding-rules.md)). No diagnostic reports them. Step 5 of `adopt` shows the same list.

The build writes the measure of the overlap and the definition of a rare word in `docs/commands.md`. It tests them on a public fixture. The same input gives the same output.

### One home

`spec-dna mv <doc>#<key> <home-doc>#<key>` names the home of a requirement:

- The source line becomes a reference to the home requirement, and the old id becomes an alias of the home requirement.
- If the 2 texts differ, the command prints both. The removal of the source text then needs a `REMOVE` line in an approved spec, as SD205 reads it.
- SD205 keeps a moved requirement only in a document in force of the same type. A home of another type also needs the `REMOVE` line.
- Text in an accepted decision stays.
- The preservation check of `mv` runs first, with the change that "Amends" names.

### Rejected

- Option 2: the overlap of 0.9 found 7 of 108 judged repeats. A gate on such a measure misses most repeats, and with a lower limit it can give false findings, which nobody measured. The owner chose a report (Q6).
- Option 3: an automatic merge of 2 texts is a non-goal of 0.10.0. The tool cannot prove that a merged text keeps the meaning of both.
- Option 4: each judgment costs a paid model call, and the pilot of [ADR 0041](0041-a-semantic-audit-through-the-agent.md) did not cover repeats. A later release can add it in the form of ADR 0043.

### Consequences

- Good: a near-equal repeat, and a repeat that differs, get one home with a proof and an alias.
- Good: the candidates give a person or an agent a short list to judge.
- Bad: the report finds only a small part of the repeats that a reader finds. The trial figure of 79% is a judgment of a model, and the binary cannot make it.
- Bad: the source keeps a reference line, so a reader of the source follows one more link.
- Bad: a home of another type needs an approved `REMOVE` line, also for 2 equal texts.
- Neutral: one new form of `mv` and one part of `stats --order`. No new key and no new code.

## Amends

ADR 0001 is accepted and locked, so this ADR does not edit it. When the owner accepts this ADR, this rule applies in place of the named text:

- ADR 0001, amendment of 2026-11-08 (batch split), item "Preservation check", "the same multiset" and "the same hash". For `mv <doc>#<key> <home-doc>#<key>`, the result has one requirement less, the source. The id of the source resolves to the home requirement. If the 2 hashes differ, an approved `REMOVE` line for the source requirement is necessary, as SD205 reads it.
- The destination of a move of `mv` can be `<home-doc>#<key>`. In 0.9.3, a destination with `#` is a usage error.

## Amendments
