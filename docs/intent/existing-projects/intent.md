---
status: accepted
class: higher-risk
---
# An existing project that migrates gets ordered

## Intent

A project that migrates serves its binding rules to each agent. An agent finds the governing documents before a text search. A person reads in numbers what is left to do. 0.10.0 does this with `adopt`, `context --query` with no target, budget debt, `mv --type`, the chain of replacements and `stats --order`. It also closes 2 routes of 0.9.3 that the gate does not see ([issue #282](https://github.com/AlexGavrilov939/spec-dna/issues/282), [issue #283](https://github.com/AlexGavrilov939/spec-dna/issues/283)).

The class is `higher-risk`: the change adds a command, a diagnostic code and a configuration key, and it makes SD405, SD205 and the budget check read more. The design is [the design of 0.10.0](../../dev/0.10.0.md). ADR 0045 to 0049 hold the rules.

## Why now

A trial of 0.9.3 on a private corpus gave "not shown". The migration reached 0 errors, but the corpus did not become more ordered. The agents missed a governing document in 11 of 36 runs, against 5 of 36 without the tool.

## Out of scope

- Repeated statements, old change folders, requirement lines in other forms, path mentions and the status `withdrawn` (0.10.1, ADR 0050, ADR 0051 and a part of ADR 0048).
- A change of the agent text of `lite`.
- A translation of a query, a model or a network call in the binary.
- The tag and the release.
