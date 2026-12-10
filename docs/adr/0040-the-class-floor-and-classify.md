---
status: accepted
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
- The row `watch` gives the floor `higher-risk` when a path matches a glob of `[change] watch-paths`. In a new configuration of `standard` or `strict`, `init` writes the test gates and the rule files of D122 that exist (Q10). The row reads the path, not the content of an edit. With no key, the row does not apply.
- The row `size` gives the floor `higher-risk` when the diff of the change has more files or more lines than `[change] large-change` (`{ files = <n>, lines = <n> }`). With no key, the row does not apply. In a new configuration of `standard` or `strict`, `init` writes `{ files = 100, lines = 10000 }` (Q9).
- The row `owner` gives the floor `routine` when a path matches a glob of `[owners]`. It shows only for a diff with no change, in the proposal only. SD917 does not read it (Q19).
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

### 2026-12-07: the change of the branch, and `classify --head`

A real project (trial A) set `watch-paths` to about 10 globs: runner configurations, rule files, a task file and CI files. On its latest merged changes, most findings of SD917 were false. The owner found these causes:

- The rows `watch` and `size` read each change whose `Files` match a path of the diff, also a change whose code merged before and that only waits for `finish`.
- The row `watch` read an item of `Files` that the diff did not touch.
- A merged change of about 120 files got no row `size`: the configuration had no key `large-change`, and `classify` replaced an older `--base` with the merge base of `origin/HEAD` with no note, so the diff was empty.
- `init` found the test gates and the rule files at the root only.

A run on this repository found one more cause: with the key, another change of the diff cut the count of a change to the paths of its `Files`.

These rules apply in place of the named text:

- The change of the branch. The rows `watch` and `size` apply only to a change of the branch. These are, in this order: each change with a path of its folder in the diff, or that a commit of the branch added; else each started change whose slug is a whole word in the subject of a commit of the branch; else the only started change with an open task whose `Files` match a path of the diff; else no change. Another change gets neither row, in SD917, `classify`, `next` and `status`. With one change of the branch, each path of the diff belongs to it. With more, a path belongs to each one whose folder or `Files` hold it. The moment reads the same paths. With no key `watch-paths` and no key `large-change`, no command reads the subjects of the commits, and the moment reads the paths of the changes of the diff. The block `diff` of `classify` holds the paths that no change of the branch holds, and SD917 does not read its rows `watch` and `size` (Q26). For these 2 rows, this rule replaces "a path belongs to a change when it is the only change of the diff, or when its `Files` match the path". The 3 rows of 0.8.2 and the class for the acceptance keep that rule.
- The row `watch`. At the moment `code`, it reads only the paths of the diff of the change. At the moment `plan`, it reads the items of `Files`, so a person can raise the class before the approval of the plan: with `approval = "branch"`, a later raise needs a new change (SD910). This replaces the items of `Files` in "The moments" for this row at the moment `code`. The row `path` reads both, as in 0.8.2.
- The row `size`. Its reason says what it counts: ``the diff of the change has <n> files and <m> lines without the files of the tool, more than `large-change` (<files> files or <lines> lines)``. The files are the paths of the change by the first rule. A move is 2 paths. With no key, the row does not apply, and `init` writes the key only in a new configuration.
- `classify --head <rev>`. This replaces the form in "The outputs": `spec-dna classify [<slug>] [--base <rev>] [--head <rev>] [--json]`. With `--head`, `classify` reads the tree, the diff and the commits of the branch at the commit `<rev>`, not the working tree and `HEAD`, with the configuration of the working tree. It needs `--base`. The base is the merge base of `--base` and `<rev>`, and no later merge base replaces it. Thus `--base <merge>^1 --head <merge>` reads a merged pull request with the keys of today, and `--base <commit>^` serves for a squash commit. Other commands get no such option.
- The note of the base. When a later merge base with `origin/HEAD` replaces an older `--base`, `classify`, `next` and `status` print the note of `check`.
- The search of `init` (Q10). The list also holds a runner configuration of the list in a folder; `AGENTS.md`, `CLAUDE.md` and `GEMINI.md` in a folder; the files `.cursorrules`, `.windsurfrules`, `.clinerules` and `.github/copilot-instructions.md`; and one glob `<folder>/**` for each rule folder `.claude/rules`, `.cursor/rules`, `.windsurf/rules`, `.github/instructions` and `.clinerules` with a tracked file. A path under a folder of vendored, generated or fixture files does not count. A hook file counts at the root only. `init` writes the list only in a new configuration, so a current project sets the key by hand.

Consequences:

- Good: a change that waits for `finish` gets no row `watch` or `size` from another branch, unless it is the only matching change with an open task.
- Good: a person can read the proposal of a merged pull request with the keys of today.
- Bad: a branch that matches 2 started changes with open tasks, and names neither, gets no row `watch` or `size` from SD917. `classify` shows them in the block `diff`.
- Bad: a slug that is a common word can match a subject by chance.
- Bad: `classify` has one more option.
- Neutral: the counts of the history test change. The change `class-proposal-noise` records them.

### 2026-12-10: `init` writes the globs of the note

- The list of `init` is the globs that the note of `upgrade` proposes: `**/<file name>` for a file that the search takes by its name, and the text of each other item as it is. Each text is written once, in the order of the first file.
- A glob also matches such a file in a folder that the search skips. So the sentence "A path under a folder of vendored, generated or fixture files does not count" holds for the search, not for the globs that `init` writes. In `strict`, a routine change that edits such a file can get an error of SD917 that the literal list did not give.
- `init` writes the list only in a new configuration. `upgrade` and `init --reconfigure` change no list.
