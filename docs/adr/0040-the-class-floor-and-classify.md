---
status: proposed
---

# 0040. The class floor and `classify`

## Context and Problem Statement

The intent of a change states its class. SD917 reports a class below a minimum ([ADR 0006](0006-change-lifecycle.md)). The minimum comes from 3 facts:

- a delta line in a layer of `high-risk-layers`;
- a requirement of such a layer in the diff;
- a path that matches `high-risk-paths`.

The class for the acceptance is `higher-risk` when one of these facts says so ([ADR 0032](0032-acceptance-in-one-pass.md)). The need for a spec follows the class of the intent.

The owner asked for a proposal of the class from the facts of a change, with the reasons. A change of a consumer project, of about 120 files and about 10,000 changed lines, went as `routine`. The history of this repository (61 changes) shows:

- Only a floor is safe. Each rule that lowers a proposal lowers 6 to 17 changes of the class `higher-risk`.
- With the contract files as `high-risk-paths`, a floor has 0 under-proposals and 19 over-proposals, at the plan and at the code. But this rule applies to 60 of the 61 changes. 12 of the 19 are build slices of an approved design, and no fact of the diff says so.
- Size does not separate the classes, and no requirement fact exists here.

ADR 0006 has 2 characters of room under the hard budget, so this ADR holds the new rules. [The design of 0.9.0](../design/0.9.0.md) gives the facts (F41 to F49) and the detail (D119 to D123).

## Considered Options

1. One floor: SD917 reads a table of rows, and a read-only command prints the proposal and its reasons.
2. A score fitted to the history.
3. A second check next to SD917.
4. No change.

## Decision Outcome

Option 1. The owner answered Q8, Q9, Q10, Q19 and Q26 of the design on 2026-12-05: the recommended options.

### The table

- The proposal is the highest floor of the rows that apply. With no row, it is `routine` for a change with an intent. For a diff with no change, it is `small-fix` with the policy `three-class`, and `routine` with `two-class`.
- The rows `layer-delta`, `layer-diff` and `path` are the 3 facts of 0.8.2. They keep their facts, their effect on the class for the acceptance, and the message of SD917 when only they apply.
- The row `watch` gives the floor `higher-risk` when a path matches a glob of `[change] watch-paths`. In a new configuration of `standard` or `strict`, `init` writes the test gates and the rule files of D122 that exist, and the configuration files of each test runner that it detects (Q10). The row reads the path, not the content of an edit. With no key, the row does not apply.
- The row `size` gives the floor `higher-risk` when the diff of the change has more files or more lines than `[change] large-change` (`{ files = <n>, lines = <n> }`). With no key, the row does not apply. In a new configuration of `standard` or `strict`, `init` writes `{ files = 100, lines = 10000 }` (Q9).
- The row `owner` gives the floor `routine` when a path matches a glob of `[owners]`. It shows only for a diff with no change, in the proposal only. Q19 asks whether SD917 reads it.
- The new rows raise the proposal only, and SD917 reads only a row that a key turns on. For a diff with no change, SD917 reads only the rows `layer-diff` and `path`, as in 0.8.2, and `classify` shows the other rows (Q26). The new rows do not change the class for the acceptance. A current project with no new key thus gets no new finding.
- The rows `watch` and `size` do not count a file that `init` writes whole. `AGENTS.md`, `CLAUDE.md`, `.claude/settings.json` and a hook file count only when their text outside the part of spec-dna changes. The row `path` reads each path as in 0.8.2, because it is also the rule of the acceptance.

### The moments

- `none`: no plan and no code path in the diff. No fact exists.
- `plan`: the items of `Files`, the delta lines, and the roles and globs that the items match.
- `code`: also the paths of the diff, the changed requirements and the size.
- Each output names its moment.

### The outputs

- `spec-dna classify [<slug>] [--base <rev>] [--json]` prints the class, the proposal, the moment, each reason and the question "does an approved higher-risk design hold the contract of this change?". It writes nothing, uses no model and no network, and never exits with 1. It follows the pin rule of the read commands.
- Where SD917 is on, `next` adds one note for a change below its proposal. The note is no task and blocks no stage. `next --json` and `status --json` get the field `proposal`, and `status` adds a token.
- SD917 keeps its code and its severities: off in `lite`, a warning in `standard`, an error in `strict`. A new row adds its reason and the question to the message.

### A stated reason

- A stated reason (Q8) can lift SD917 for the rows `watch` and `size` only. It never lifts a row of 0.8.2: a `routine` change on a path of `high-risk-paths` would then need no spec. It never lowers the class for the acceptance.
- With Q8 (a), the reason is `implements:` with the id of a decision with the status `accepted`. A page with no status cannot serve. The line counts only when an approved intent holds it.
- The row `size` can apply after the intent is accepted. With `approval = "branch"`, `implements:` then costs 2 commits. The first commit steps the intent back to `draft` and adds the line, and a hook that runs `check` refuses this commit. The second is the approval commit. With `approval = "base"`, the line counts only in the intent of the base tree, so it goes to the base in a pull request of its own. With `approval = "branch"`, a branch cannot raise the class after the approval of the plan, because SD910 checks the first approval of the plan against the class at the head. The raise needs a new branch with a new change, or a split.

### Tests

- A golden file for each row, in text and in JSON.
- A property test: the proposal is never below the minimum of the 3 rows of 0.8.2, and `implements:` never removes a finding of these rows.
- A history test of the 61 rows with 4 configurations. It is a guard against a regression, not a proof that the table is general.

### Rejected

- Option 2: a score fitted to 61 changes of one repository over-fits, and each rule that lowers the class wrongly lowers 6 to 17 changes.
- Option 3: 2 checks of one fact give 2 answers.
- Option 4: the size of the change of the consumer project stays unseen.
- A row that reads the content of an edit of a test gate, such as an added `exclude`, in 0.9.0. The binary cannot read each runner, and the history has no case (Q10).
- Test gates and rule files in `high-risk-paths`: each edit of a workflow file would need a spec and an acceptance record.
- A stated reason that also lifts the 3 rows of 0.8.2: it narrows SD917 below 0.8.2.
- `classify` that writes the class: a person decides the class.

### Consequences

- Good: one floor, with the reason for each part, already at the plan.
- Good: no change needs a record that 0.8.2 did not ask for, and no finding of 0.8.2 goes away.
- Bad: the floor is only as good as `high-risk-paths` and `watch-paths`. With the configuration of this repository, no row applies.
- Bad: with the contract files as `watch-paths`, up to 19 of 61 changes here get a proposal above their class. At most 12 of them can name an accepted decision of their design. The others need a raise or carry the finding.
- Bad: the row `size` gives false proposals: 2 to 4 of 20 `routine` changes here, at 100 files or 10,000 lines.
- Bad: a project that lists a tool file in `high-risk-paths` keeps SD917 for each `upgrade`, as in 0.8.2.
- Neutral: in `lite`, no output of an existing command changes. `classify` exists there as a command that a person runs (Q25 of the design).

## Amends

ADR 0006 and ADR 0032 are accepted and locked, so this ADR does not edit them. When the owner accepts this ADR, these rules apply in place of the named text:

- ADR 0006, "Change classes and policy", the sentence on SD917 ("SD917 reports a `class` below the minimum class from the delta, the diff and the high-risk keys of `[change]`"): SD917 reports a class below the proposal of the table above.
- ADR 0032, "The need", "or when SD917 says so": when one of the 3 rows of 0.8.2 says so.

ADR 0001 keeps its text: its change-risk classes R0 to R2 grade a document change, not the class of a change.

## Amendments
