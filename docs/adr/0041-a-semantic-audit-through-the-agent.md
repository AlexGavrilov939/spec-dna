---
status: proposed
---

# 0041. A semantic audit through the agent: the pilot

## Context and Problem Statement

A change can pass its tests and still break a rule of its spec. In the history of this repository, acceptors found 29 such blockers by a read of the spec and the code. 14 of them, and 7 later defects of `bench/team2`, need no run of the code to find.

The owner asked for `spec-dna audit`: the binary prepares the task and checks the answer, and the agent on the machine calls the model. The core makes no network call and starts no agent ([ADR 0011](0011-entry-points.md)), and `check`, `finish` and `context` use no model.

No data shows yet that such an audit finds these defects, or that a first step that turns each rule into checkable rules adds value. An ADR has one status, and acceptance locks its whole text. So this ADR holds only the protocol of the pilot, and the owner accepts it before the first paid run. [ADR 0043](0043-the-command-audit.md) holds the command. It waits for the verdict. How does the pilot decide whether 0.9.0 builds the command, and in which form?

[The design of 0.9.0](../design/0.9.0.md) gives the facts (F56 to F60) and the detail (D124).

## Considered Options

1. A pilot with a fixed protocol and a cap, then the command only if the pilot passes.
2. The command now, with no pilot.
3. An audit inside `check` or `finish`.
4. No audit.

## Decision Outcome

Option 1. After the acceptance of this ADR, a rule of the protocol changes only by a word of the owner, and the report names the change.

### The pool and the input

- The pool is the 21 defects whose catalogue entry says that a read finds them with no run. They are in 10 clusters. The task `t2-05` holds only a defect that names no rule, so it leaves the batch, and no run reads that defect. The batch has 9 clusters, 16 defective trees and 9 correct trees.
- The input of a cluster is the text of the change at the tree of the task. It holds `intent.md`, `spec.md` when it exists, `plan.md`, and each decision that they name by id or link. A decision is a whole ADR or a section `Dn` of a design page. A defect counts in the recall only when its rule is in this input. Under this condition, 17 can count.
- The owner, or a person whom the owner names, reads each of the 21 entries. This happens after the kit and its script of the input exist, and before the probes. The reader confirms 2 facts: a read finds the defect with no run, and the input holds its rule. A defect with a "no" leaves the recall. If fewer than 8 clusters keep a counted defect, the pilot stops before any paid run, with the verdict `inconclusive`.
- This repository has no requirement keys, so the pilot reads prose. It does not prove the input of the command.
- The self-test runs the regression test of each task, with no model, on a copy of each tree. For a task of the history, the copy of the defective tree gets the test hunks of the fix commit, and the audit never gets that copy. If the hunks do not compile, the person confirms the defect by a read, and the report names the task as not self-tested. If the self-test runs and fails, the task leaves the pool before the probes.

### The trees and the oracle

- A defective tree is the tree of the record commit of the defect, or `wrong.patch` of the task. A correct tree is the tree after the last fix of the catalogue for the change, or `reference.patch`.
- Each tree is `git archive` with no history, with no files of the team, no `acceptance.toml` and no `.spec-dna/accepted/`. A correct tree keeps the regression tests of the fixes, and a defective tree can hold the test of an earlier defect.
- Each run gets the input and the paths of the files of the diff of the change, with no diff, as the command gives paths only.
- One truth rule for both kinds of tree. A finding is true when it names a defect of the catalogue that the tree still holds. It is also true when the adjudicator gives a repro that fails on the tree and the person confirms it by a run. Otherwise it is false.
- A true finding on a defective tree that names its target defect, at a file of the fix and with the condition of the regression test, is a hit. Each other true finding is `other-true`: no hit and no false finding. A finding on a defect that a later commit of the same change fixes is `other-true`.
- One blind `sonnet` session for each run labels its findings, with a limit of 1 USD. The person reads each `unsure` label and a random fifth of the others (seed 43), and reads each label when the disagreement is above 1 in 10. The person is blind to the arm too. A finding that the person cannot decide in 10 minutes is `undecided`, and the verdict is computed with it as true and as false. In the first count, it is a hit on a defective tree (of the defect whose test its text states, on a tree with 2) and `other-true` on a correct tree. In the second count, it is no hit and false. So the 2 counts bracket R and F.

### The arms

- `two-step`: call 1 turns each rule of the input into checkable rules. Call 2, in a new session, gets the input and these rules, checks the code and writes the findings.
- `one-step`: one call gets the input, checks the code, and writes the findings.
- A run has one limit of cost and 60 turns in all. In `two-step`, call 1 gets the larger of a quarter of the limit and 3 USD, at most the limit, and 15 turns. Call 2 gets the rest and 45 turns. When call 1 ends at its limit of cost or of turns, call 2 does not run, and the run is cut.
- Both use `opus` with the effort `high`, the tools `Read`, `Grep`, `Glob` and a read-only `Bash`, and no network tool. The historical records are a reference with no run. Each finding counts, a note or a blocker: severity gives no weight.

### The budget

- The cap is 300 USD: at most 260 USD for the runs, at most 20 USD for the adjudication, and 20 USD of reserve. A run can cost more than its limit, and the reserve covers an overshoot of the last run up to the largest limit.
- The probes run first: 1 run of each arm on the first defective tree of `build-080-s4`, the largest cluster. When one of these runs hits its limit, the work stops, and the other probes do not run. Then 1 run of each arm on the defective and the correct tree of the median cluster. Each probe has a limit of 20 USD. The median cluster is the fourth of the 8 other clusters, sorted from the smallest by the changed lines of the diff of the change (of `reference.patch` for a task of `team2`), with ties by name. The probe runs count in the verdict.
- The batch: 1 run of each arm on each of the 22 other trees, one run at a time. The trees of `build-080-s4` come first, then the other clusters in the order of a draw with the seed 43. The limit of a run is 2 times its projected cost, rounded up, from 3 to 20 USD. `test-engineer` starts the paid runs, on the word of the owner. No tree gets a second run, and no run is added after a look at a result.
- The projection takes the probe cost of the arm and the kind of tree, and scales it by the changed lines of a tree. A run of `build-080-s4` takes the cost of its own probe.
- The gate stops the work with a report and no batch in 2 cases. In the first case, a probe hits a limit. In the second case, the projected batch plus the largest limit of a run does not fit the room of 260 USD less the probes. Before that, units leave one at a time, the highest projected cost first, among those whose exit keeps the floor. A unit is a cluster other than `build-080-s4` and the median cluster, or one defective tree of `build-080-s4`, the latest first.
- The total stop: the kit starts no run when the reported spend plus the limit of that run is above 260 USD. The adjudication starts no session when its spend plus 1 USD is above 20 USD, and the person labels the rest. A failed attempt enters the spend with its reported cost, or its limit. So the spend passes 300 USD only when the overshoots that the stops do not see pass the reserve together.
- A run is complete when it ends, by itself or at a limit. A run that the total stop does not start is missing. A run that ends at a limit counts as no hit on a defective tree, and it is not in F, in both arms. A run that fails on the side of the API, or crashes, runs again once, and a second failure counts as a run that ends at a limit. The 50 runs, one at a time, are 75 sessions of `claude` and take up to about 16 to 31 hours.
- Q22 of the design gives the estimates of a stop, and the options when the probes show a high cost.

### The verdict

- The recall R of an arm is the mean of the share of runs that hit a defect. The mean is over the counted defects whose tree has a complete run in both arms. The false rate F is the mean number of false findings for each run on a correct tree that ended by itself. An arm with no such run has no F, and it misses the thresholds. D is R(`two-step`) minus R(`one-step`), with a bootstrap interval by cluster (seed 43, 2,000 resamples, 90%).
- The floor: at least 8 clusters in which each tree that stays has a complete run in both arms, and, on the trees that stay, at least 70% of the counted defects that remain after the confirmation, rounded up (12 of 17 when none leaves). The floor of F: at least 4 runs of each arm on correct trees that ended by themselves.
- An arm meets the thresholds with R of at least 0.50 and F of at most 1.0. Q11 can change them before the first run.
- The verdict is the first row that matches, in this order:
  1. `inconclusive`: below the floor or the floor of F, a stop of the gate, or 2 verdicts from the 2 counts of `undecided` findings.
  2. `two-step`: the 2-step arm meets the thresholds, and (the low end of the interval of D is above 0, or the 1-step arm misses a threshold).
  3. `one-step`: the 1-step arm meets the thresholds.
  4. `fail`.
- A leaked run reads outside its copy or reads the remote, as in [ADR 0033](0033-protocol-2-of-the-model-team-measurement.md). The report gives the verdict with and without the leaked runs. If they differ, the verdict is `inconclusive`: 0.9.0 builds no command, and the owner decides whether to run the pilot again.
- The defects were found by a reader of the same kind, so the recall is an upper bound for unknown defects. The pilot claims nothing about defects that need a run.

### After the verdict

- `two-step` or `one-step`: the slice of the command starts, and the owner decides ADR 0043.
- `fail` or `inconclusive`: 0.9.0 ships nothing of the command. The kit stays in `bench/audit/` with its records, and a later run needs a new decision of the owner on its cap.

### Rejected

- Option 2: a command with no evidence of its recall and its false rate can cost each user money and time for no gain.
- Option 3: a model in a gate makes `check` depend on the network, on a key and on a result that changes from run to run.
- Option 4: the owner put the audit in scope, and the catalogue shows defects that tests did not find.
- One ADR for the pilot and the command, accepted in 2 parts: an ADR has one status.
- 27 trees with 2 runs where they fit: at the middle cost the batch does not fit the cap, and 54 runs at the limit could pass it.

### Consequences

- Good: the money goes to evidence before code, within a cap that the owner sets, and a hard stop holds the cap.
- Bad: 9 clusters give wide intervals, so a small gain of the 2 steps reads as no gain.
- Bad: the pilot measures one repository, one model, prose input and defects that one kind of reader found.
- Bad: if an audit of `build-080-s4` costs much more than the median, the gate probably stops, and the owner decides again with that cost.

## Amendments
