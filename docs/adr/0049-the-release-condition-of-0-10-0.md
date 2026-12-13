---
status: proposed
---

# 0049. The release condition of 0.10.0

## Context and Problem Statement

The trial of 0.9.3 compared 2 arms on 12 tasks of a private corpus of about 1,900 documents. The cost of arm B against arm A was 0.84, inside the spread of the trial. Arm B missed a governing document in 11 of 36 runs, and arm A in 5 of 36. The trial used this rule: each median is outside the 25 to 75% range of the other arm. That rule needs a large effect, and it does not use the pairs of tasks.

Which test must one paid batch pass before the tag of 0.10.0? The test must show that the release makes the agents of a migrated corpus cheaper, and not worse. The owner answered Q1, Q2 and Q4 of [the design of 0.10.0](../dev/0.10.0.md#answers-of-the-owner). [The release condition of the design](../dev/0.10.0.md#release-condition) gives the detail.

## Considered Options

1. A paired bootstrap of the cost by task, plus 2 count rules with no margin, in one batch.
2. The rule of the trial: medians outside the quartiles of the other arm.
3. A sequential test over more batches.
4. Count rules with a margin.

## Decision Outcome

Option 1, as the owner answered.

### The batch

- The 12 tasks and keys of the trial, frozen. Their SHA-256 starts with `6221805c69c5ec10` (the first 16 digits).
- 2 arms with 3 runs of each task: 72 runs. The agent is Sonnet 5.5. The grader is Opus 5.5, and it does not see the arm.
- Arm A is the original tree. Arm B is the migrated tree of the trial, plus `adopt` of 0.10.0 with an answers file and the new agent text. The report lists the manual steps of the trial migration (11 of 19) and each new one.
- The profile of arm B is `standard` or `strict`, because `lite` keeps the agent text of 0.9.3 ([ADR 0046](0046-search-with-no-target.md)).
- The path map is made again from the aliases of the tree of arm B.
- Both arms get the same prompt: find the documents as the instructions of the project say. Thus the run measures the text that `init` writes.
- Both arms run again in the same batch. There is no second batch for a better result, and there is no tag if a rule fails.

### The rules

| Rule | Exact test |
| --- | --- |
| Cheaper | For each task, the ratio of the median cost of the 3 runs of B to the median cost of the 3 runs of A. R is the geometric mean of the 12 ratios. A bootstrap of 20,000 samples, with a fixed seed, over the tasks and then the runs, gives the 95% interval. Pass: the upper bound is below 1.00, and R is 0.90 or less |
| Governing documents | The runs of B that miss 1 or more governing documents: not more than in A |
| Right | The right answers of B: not fewer than in A. The wrong answers, and the outdated rules given as current: not more than in A |

The test runs as a script of the lab. `eval verdict --compare` keeps its 90% intervals and does not change.

### The free check

Before the paid batch, a check with no cost runs the search of [ADR 0046](0046-search-with-no-target.md) on the tree of arm B with the recorded queries. Its target is 25 or more of the 36 governing documents in the search output. The check also runs the 10 recorded `context` calls of the 2 tasks on the tree of arm B. Nobody measured them with the cap of [ADR 0045](0045-the-adopt-flow-and-the-binding-rules.md). The unit is one call that runs. 5 calls or more must name each of the 2 binding documents, as in the probe with no cap (6 calls ran). The targets are not rules of the tag. If the check misses a target, the owner decides whether to pay for the batch.

### The limits of the test

- The limit 0.90 comes from the trial data. 2 random samples of the runs of one arm give a ratio from 0.90 to 1.10 (95%).
- The owner chose the cost test after the data of the trial. On those data, R is 0.85, and the interval is 0.74 to 0.96. Thus 0.9.3 passes the cost rule, and it fails the rule for governing documents.
- With 2 equal arms, a count rule with no margin fails in about 42% of the batches.
- The design uses the causes of the misses of these 12 tasks. A second set of 12 tasks, written from the original tree before the build, is in the report, and it does not gate.
- The batch does not prove that the tool migrates a corpus alone. Arm B starts from a migration with 11 of 19 steps by hand or by script.
- 4 of the 11 misses of arm B have no item in this release, and arm A had 5 misses. The margin of the rule for governing documents is small.
- The search probe is a model of the rank in Python, not the binary, and it had no list of rules. With the queries of the agents, it found 18 to 22 of the 36 governing documents in the first 10 results. It found 20 with the rank of today and 21 without research and report documents. With a weight for the title, it found 18 on all documents and 22 without research and report documents.
- The batch has one corpus, one agent model and one grader.

### Rejected

- Option 2: 0.9.3 fails it on the trial data, also where the difference can be noise. It does not use the pairs of tasks.
- Option 3: more batches cost more, and a person can stop at a good result.
- Option 4: a margin that we choose now moves the goal (Q4).
- A second batch after a failure: it selects the better result.

### Consequences

- Good: one batch, one fixed test and one fixed seed give a yes or a no.
- Bad: the count rules with no margin can stop a release that has no defect.
- Bad: the misses of the 12 trial tasks shaped the design. The 12 new tasks only report.
- Neutral: the test script stays in the lab, so the repository gets no new eval form and no new command.

## Amendments
