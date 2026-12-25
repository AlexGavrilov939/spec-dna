---
status: accepted
---

# 0049. The release condition of 0.10.0

## Context and Problem Statement

The trial of 0.9.3 compared 2 arms on 12 tasks of a private corpus of about 1,900 documents. The cost of arm B against arm A was 0.84, inside the spread of the trial. Arm B missed a governing document in 11 of 36 runs, and arm A in 5 of 36. The trial used this rule: each median is outside the 25 to 75% range of the other arm. That rule needs a large effect, and it does not use the pairs of tasks.

Which test must one paid batch pass before the tag of 0.10.0? The test must show that the release makes the agents of a migrated corpus cheaper, and not worse. The owner answered Q1, Q2 and Q4 of [the design of 0.10.0](../dev/0.10.0.md#answers-of-the-owner). [The release condition of the design](../dev/0.10.0.md#release-condition) gives the detail.

## Considered Options

1. A paired bootstrap of the cost by task, plus 2 count rules with no margin, in one batch after a search gate with no cost.
2. The rule of the trial: medians outside the quartiles of the other arm.
3. A sequential test over more batches.
4. Count rules with a margin.

## Decision Outcome

Option 1, as the owner answered. On 2026-12-13 the owner amended it: 6 runs of each task in place of 3, and a search gate before any paid run.

### The batch

- The 12 tasks and keys of the trial, frozen. Their SHA-256 starts with `6221805c69c5ec10` (the first 16 digits).
- 2 arms with 6 runs of each task: 144 runs. The agent is Sonnet 5.5. The grader is Opus 5.5, and it does not see the arm.
- Arm A is the original tree. Arm B is the migrated tree of the trial, plus `adopt` of 0.10.0 with an answers file and the new agent text. The report lists the manual steps of the trial migration (11 of 19) and each new one.
- The profile of arm B is `standard` or `strict`, because `lite` keeps the agent text of 0.9.3 ([ADR 0046](0046-search-with-no-target.md)).
- The path map is made again from the aliases of the tree of arm B.
- Both arms get the same prompt: find the documents as the instructions of the project say. Thus the run measures the text that `init` writes.
- Both arms run again in the same batch. There is no second batch for a better result, and there is no tag if a rule fails.

### The rules

| Rule | Exact test |
| --- | --- |
| Cheaper | For each task, the ratio of the median cost of the 6 runs of B to the median cost of the 6 runs of A. The median of 6 costs is the mean of the 2 middle costs. R is the geometric mean of the 12 ratios. A bootstrap of 20,000 samples, with a fixed seed, over the tasks and then the runs, gives the 95% interval. Pass: the upper bound is below 1.00, and R is 0.90 or less |
| Governing documents | The runs of B that miss 1 or more governing documents: not more than in A |
| Right | The right answers of B: not fewer than in A. The wrong answers, and the outdated rules given as current: not more than in A |

The test runs as a script of the lab. `eval verdict --compare` keeps its 90% intervals and does not change.

### The free check

Before any paid run, a check with no cost runs the built binary on the tree of arm B.

- The search gate: with the recorded queries of the agents, `context --query` ([ADR 0046](0046-search-with-no-target.md)) names 25 or more of the 36 governing documents of the 12 trial tasks in its output. With fewer, no paid batch runs. The check can run again after a fix of the build.
- The 12 new tasks have no recorded queries. Thus the check also scores each set of tasks with the task question as the query. This part does not gate. The report gives the counts of both sets. A clearly worse result on the new tasks is reported as a sign that the search was tuned to the trial tasks.
- A target: the 10 recorded `context` calls of the 2 tasks. Nobody measured them with the cap of [ADR 0045](0045-the-adopt-flow-and-the-binding-rules.md). The unit is one call that runs. 5 calls or more must name each of the 2 binding documents, as in the probe with no cap (6 calls ran). This target is not a rule of the tag. If the check misses it, the owner decides whether to pay for the batch.

### The limits of the test

- The limit 0.90 comes from the trial data, with 3 runs of each task. There, 2 random samples of the runs of one arm gave a ratio from 0.90 to 1.10 (95%). Nobody computed this spread for 6 runs.
- The owner chose the cost test after the data of the trial. On those data, with 3 runs of each task, R is 0.85, and the interval is 0.74 to 0.96. Thus 0.9.3 passes the cost rule, and it fails the rule for governing documents.
- With 2 equal arms and 3 runs of each task (36 runs in each arm), a count rule with no margin fails in about 42% of the batches. Nobody computed the share for 6 runs.
- The search gate reads the queries that the agents wrote, and the comparison of the 2 sets reads the task questions. The probe found 6 of 36 governing documents with the task questions and 20 with the queries of the agents. Thus a count of the comparison is not comparable with the count of the gate.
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
- Good: the search gate stops a paid batch when the binary finds too few governing documents.
- Bad: the count rules with no margin can stop a release that has no defect.
- Bad: the batch has 144 runs, 2 times the runs of the trial.
- Bad: the misses of the 12 trial tasks shaped the design, and the search gate uses their recorded queries. The 12 new tasks only report.
- Neutral: the test script stays in the lab, so the repository gets no new eval form and no new command.

## Amendments

### 2026-12-15: the count of the search gate

Status: accepted under the owner's word of 2026-12-15.

The [amendment of 2026-12-15 of ADR 0046](0046-search-with-no-target.md#2026-12-15-inactive-documents-close-scores-and-short-searches) changes the output of a search. The list `documents` can take up to 5 more documents with a close score, and up to 3 inactive documents. This rule applies in place of "names 25 or more of the 36 governing documents of the 12 trial tasks in its output" in "The free check":

- The search gate counts each governing document that the whole output names, in each list of `--json`, the inactive documents too.
- The run of 2026-12-13 had at most 10 active documents in the list `documents`. It found 24 of the 36 governing documents.
- The owner counts the gate as met. Thus the free check does not stop the paid batch.

Consequences:

- Bad: the measure of the gate changed after a result under the floor. The rejected option 4 says that a margin set after the data changes the goal. A count of the whole output does not compare with the count of 2026-12-13.
- Bad: the 12 new tasks stay the only sign of a search that fits the trial tasks. The report gives their counts.

### 2026-12-16: the free check and the search gate

Status: accepted under the owner's word of 2026-12-16.

The owner decided this on 2026-12-16. It applies in place of the item "A target" of "The free check", and in place of "The owner counts the gate as met. Thus the free check does not stop the paid batch." in the amendment of 2026-12-15:

- The check with the recorded `context` calls (the target of "The free check") is for the report only and does not block the measurement, because 4 of its 10 calls cannot run (they name summary ids that the migrated tree does not have).
- The search gate stays: at least 25 of the 36 governing documents of the 12 trial tasks on the final binary, whole-output count as in the amendment of 2026-12-15, and the control set not below 11 of 27.
- The gate runs on the arm B tree after `adopt` with the owner's answers.

The control set is the 12 new tasks, with the task question as the query. Their key has 27 governing documents. For the control set, this replaces "This part does not gate". The trial tasks with the task question as the query still do not gate.

Consequences:

- Good: the gate reads the final binary, so a later change of `context` or of the rank cannot pass with an old count.
- Good: the [amendment of 2026-12-16 of ADR 0045](0045-the-adopt-flow-and-the-binding-rules.md#2026-12-16-a-limit-for-the-rules-and-top-files) gives each rule and top file a line in each output, so the recorded calls are no longer the only sign that they reach an agent.
- Bad: no rule of the tag reads the recorded `context` calls. The report gives their counts.
- Bad: the floor of the control set is its count before the build. It shows a search that fits the trial tasks, and it does not show a better search.

### 2026-12-17: the decision set and the right-answer rule

Status: accepted under the owner's word of 2026-12-17.

The first batch of the build (2026-12-17) failed the rule "Right" with 52 right answers of B against 58 of A. The owner decided that one fix and one confirming batch follow. This applies in place of "The batch" and "The rules", where they differ:

- The batch has 24 tasks: the 12 tasks of the trial, and the 12 new tasks that the control set of the search gate uses. The key of the new tasks was checked on 2026-12-15, and no model ran it before this batch. The SHA-256 of the file of the new tasks starts with `dc064959b96e3125`. Each task has 6 runs in each arm, so the batch has 288 runs.
- The decision uses the 12 new tasks only: 72 runs in each arm. The 12 old tasks run in the same batch for the report. The report gives the same table for them next to the first.
- Arm B is the migrated tree of the trial with its 100 placeholder files removed, as the trial removed them. Then `upgrade` and `adopt` with the answers of the owner run. The path map is made again from the renames of git and the aliases of that tree.
- The grader gets no arm label. A path of the tree of a run does not reach it.
- Each rule below must hold on the new set:

| Rule | Exact test |
| --- | --- |
| Cheaper | As before: R is 0.90 or less, and the upper bound of the 95% interval is below 1.00 |
| Governing documents | The runs of B that miss 1 or more governing documents: not more than in A |
| Wrong answers and stale rules | The wrong answers of B: not more than in A. The runs of B that give an outdated rule as current: not more than in A |
| Right | The right answers of B: not fewer than the right answers of A minus 3 (of 72) |

- A run with no grade counts as wrong and as missed. A run that fails for a reason of the system (no result, an API error, a timeout) runs again once, with the same task, arm and run number. A second failure stays as a failed run.
- There is no second batch for a better result. If a rule fails, there is no merge and no tag.

Consequences:

- Good: the decision set did not shape the build, because no model ran it and the search gate reads only its total.
- Bad: the margin of 3 right answers is a rule that we write after a failed batch. The first batch had a difference of 6, so the margin does not make the rule easy.
- Bad: the new tasks are lookup tasks of the same corpus, so the batch still has one corpus, one agent model and one grader.

### 2026-12-17: the result of the batch and a release with no claim of cost

Status: accepted under the owner's word of 2026-12-17.

On the decision set, the rule "Cheaper" failed: R is 0.959, and the 95% interval is 0.863 to 1.110. The other 3 rules held:

| Decision set, 72 runs in each arm | A | B |
| --- | --- | --- |
| Runs that miss a governing document | 10 | 7 |
| Wrong answers | 5 | 4 |
| Runs that give an outdated rule as current | 3 | 1 |
| Right answers | 57 | 55 |
| Partly right answers | 10 | 13 |
| Sum of the cost in USD | 13.56 | 13.30 |

On the old set, for the report only, R is 0.804 with the interval 0.688 to 0.957, and all 4 rules held. Missed: A 22, B 20. Wrong: 1, 0. Outdated as current: 2, 2. Right: 56, 57. One of the 288 grades has no verdict. It is a run of A, so it counts as wrong and as missed, and it changes no rule.

The owner decided this on 2026-12-17. It applies in place of "there is no tag if a rule fails" in "The batch", and of "If a rule fails, there is no merge and no tag" in the amendment of 2026-12-17 above:

- 0.10.0 is released as tools for existing projects and a fix of the write hole. It makes no claim about cost.
- The release gives the measured numbers as they are.

The owner ordered this change of an outcome, so the SD605 warning stays.

Consequences:

- Bad: the owner changed the release rule after the measurement, because the rule "Cheaper" failed. As the rejected option 4 says, a rule set after the data changes the goal.
- Bad: the result has one private corpus, lookup tasks, 24 tasks and one agent model.
- Good: the 3 rules of quality held on the decision set.
