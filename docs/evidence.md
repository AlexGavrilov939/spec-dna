# Evidence

This page lets you see what was measured about spec-dna, and what was not. The raw data of the experiments is not in this repository: one of the corpora is a private product repository. The benchmarks of the tool itself are in [bench/](../bench/README.md).

## Method

- An agent (Claude Code with Claude Opus or Sonnet) did the same task in 2 or more arms. One arm had no spec-dna, and the other arms had spec-dna in different configurations.
- Each arm had 3 to 6 runs of each task, on the same model and harness.
- An oracle for each task listed the critical constraints. A separate agent wrote it before the first run.
- 2 blind graders checked each run. A run was correct only if no grader found a missed critical constraint or a false claim.
- The main measures were the number of correct runs, the input tokens, and the cost of one correct result. This cost is the cost of all runs of an arm, divided by its correct runs.

## Results

| Question | Setup | Result |
| --- | --- | --- |
| Does the gate keep accepted decisions intact? | Synthetic project, 5 tasks, 2 arms, 3 runs each | With spec-dna: 15 of 15 runs correct. Without it: 6 of 15. The agents edited the locked text of accepted decisions 7 times and left 3 stale code citations. |
| Does the gate keep the documents small and consistent as the project grows? | Synthetic project grown by 80 agent tasks in each of 3 arms | All 240 tasks passed. With the gate, the documents were about one third smaller, and drift and broken code citations occurred about half as often. The accuracy of spot questions about the project did not change by more than the noise (118, 114 and 113 of 120). |
| Does it help on a mature real repository? | A private product repository with about 2,300 Markdown documents; real and replayed changes | The light configuration has the gate as a hint, the skill, and the project conventions first. With it, agents gave more correct results in 2 of 3 comparisons and the same number in the third. The cost of one correct result stayed about the same. With the gate, the agents made no more edits of the outcome of accepted decisions. |

## The skill evals

Each skill ran with and without its text, in small fixture projects. Most skills had 5 tasks of 3 runs in each arm, and `debug` had 5 tasks of 4 runs. The table of the release holds these verdicts, and `spec-dna eval verdict --release` prints it. [The verdict](evals.md#the-verdict) gives the rules.

| Skill | Passed with / without | Verdict | The gain |
| --- | --- | --- | --- |
| `specify` | 15 of 15 / 9 of 15 | `on` | more runs passed the checks |
| `tdd` | 11 of 15 / 0 of 15 | `on` | more runs passed the checks |
| `post-mortem` | 7 of 15 / 0 of 15 | `on` | more runs passed the checks |
| `brainstorm` | 13 of 15 / 11 of 15 | `on` | rule 2 of the verdict, with no claim about cost |
| `clarify` | 15 of 15 / 12 of 15 | `on` | rule 2 of the verdict, with no claim about cost |
| `write-plan` | 15 of 15 / 11 of 15 | `on` | rule 2 of the verdict, with no claim about cost |
| `execute` | 15 of 15 / 12 of 15 | `inconclusive` | none that the rules accept |
| `review` | 12 of 15 / 10 of 15 | `inconclusive` | none that the rules accept |
| `verify` | 15 of 15 / 14 of 15 | `inconclusive` | none that the rules accept |
| `finish` | 14 of 15 / 14 of 15 | `inconclusive` | none |
| `debug` | 15 of 20 / 13 of 20 | `inconclusive` | none that the rules accept |

The checks of `tdd` include a test commit before the code, so they measure the procedure too. 3 runs of `specify` without the skill stopped at the turn limit and passed each check. Counted as passes, that arm has 12 of 15.

"A lower cost for each passed run" compares a run with the text of a skill to a run without it, in small fixtures. It does not say that spec-dna makes your agent cheaper.

A verdict describes the text of the skill that its batch measured, and later releases changed some texts. The line that `init` adds to `AGENTS.md` has the verdict `on`, with 15 of 15 against 6 of 15. That batch measured the line of 0.7.0. 0.10.0 writes a new line in `standard` and `strict`, which no batch measured.

## Lookup tasks on a mature corpus

The measurement of 2026-12-17 ran 24 lookup tasks on one private corpus of about 2,300 Markdown documents. It ran 6 runs of each task in each arm, 288 runs in all, on one model. Arm A had the instructions of the project. Arm B had the same documents after `spec-dna adopt`. A blind grader checked each run. The arms and the grader differ from [the method](#method) above. The deciding set has 12 tasks, and the older set has 12 tasks.

| Measure | Deciding set, A / B | Older set, A / B |
| --- | --- | --- |
| Runs that missed a governing document | 10 / 7 | 22 / 20 |
| Wrong answers | 5 / 4 | 1 / 0 |
| An outdated rule given as current | 3 / 1 | 2 / 2 |
| Right answers, of 72 runs | 57 / 55 | 56 / 57 |
| Cost ratio R of B to A, with the 95% interval | 0.959 (0.863 to 1.110) | 0.804 (0.688 to 0.957) |

The rule "cheaper" of [ADR 0049](adr/0049-the-release-condition-of-0-10-0.md) needs R of 0.90 or less and an upper bound below 1.00. The deciding set did not meet it, so a cost gain is not shown. The release makes no claim about cost.

The limits are one private corpus, lookup tasks only, 24 tasks and one model.

## The model team

The measurement asked if the Claude Code team of spec-dna 0.8.0, with a second model as advisor, pays for its cost. It compared that team with the same team with no advisor, and with no team. The result is `inconclusive` by the rule of its protocol: a pattern for leaks marks 34 of the 45 runs, and the runs that are left give no verdict. On all runs, the verdict is `no-gain-at-cost`. The team with the advisor cost 1.5 times as much as the team with none, and 1.9 times as much as no team. It showed no gain on the main measure. [The measurement](dev/team-measurement-2.md) gives the method and the data.

## What is not proven

- spec-dna does not reduce tokens by itself. On the synthetic project, the median input of a run was 42% to 101% higher with the tool. The release makes no claim that spec-dna makes an agent cheaper or faster.
- A split of large documents into smaller ones gave no gain on the real repository. The agents seldom opened the new documents.
- Many differences depend on 1 or 2 tasks. Most confidence intervals of cost include no change.
- 2 private projects used spec-dna through several releases. Nobody measured its effect there. All measurements of this page used snapshots.

## Limits

- One real repository and 2 synthetic projects.
- One model family for the agents and the graders, so the grading is not fully blind.
- 3 to 6 runs for each cell.
- Agents wrote the tasks and the oracles.
- Dollar figures are estimates from token counts and list prices.

Next: [Commands](commands.md).
