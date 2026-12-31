# One change from start to finish

This page lets you take one change through its documents, its approvals and `finish`. It uses the policy `three-class` and the gate `block`, which are the defaults of a new project. [Concepts](../concepts.md#the-change-lifecycle) explains the model.

The example change adds a requirement: when a moisture sensor times out, the controller closes the valve of its bed. The slug of the change is `sensor-timeout`.

## Choose the class

| Class | Use it when | Documents | Who approves the plan |
| --- | --- | --- | --- |
| `small-fix` | The change keeps each requirement as it is | None: a pull request only | Not applicable |
| `routine` | The change edits requirements outside the high-risk layers | `intent.md`, `plan.md` | The agent, when the owner says so |
| `higher-risk` | The change edits a rule or an interface, or a path of `[change] high-risk-paths` | `intent.md`, `spec.md`, `plan.md` | The owner |

If the class of an intent is too low for its diff, `check` reports SD917. The high-risk layers are `interfaces` and `rules` by default (`[change] high-risk-layers`).

To see the class that the facts of a change give, run `spec-dna classify <slug>`. It prints the proposal, the moment and the reasons, and it writes nothing. The proposal is the highest floor of these rows ([commands.md](../commands.md#classify)):

- The 3 rows of 0.8.2: a delta line or a requirement of the diff is in a layer of `high-risk-layers`, or a path matches `[change] high-risk-paths`.
- The row `watch`: a path of the diff matches `[change] watch-paths`. At the moment `plan`, an item of `Files` counts too. `init` fills this list in a new configuration with the test gates and the rule files of the project.
- The row `size`: the diff of the change has more files or more lines than `[change] large-change`.

The rows `watch` and `size` read only the change that the branch works on ([The change of the branch](../commands.md#the-change-of-the-branch)). Another change that waits for `finish` gets no such row from the branch. To read a pull request after its merge, run `spec-dna classify --base <merge>^1 --head <merge>` ([A merged pull request](../commands.md#a-merged-pull-request)).

A `routine` change below its proposal gets SD917, and `next` and `status` show it. In `lite`, SD917 is off, so `next` and `status` show nothing, but `classify` runs there. With no key `watch-paths` and no key `large-change`, the rows `watch` and `size` never apply. A project with a configuration sets these keys by hand: `init` writes them only in a new configuration.

Sometimes only the rows `watch` and `size` apply, and an accepted decision already holds the contract of the change. Then name that decision in the front matter of the intent. Approve the intent again ([The approval commit](approve.md#the-approval-commit)):

```yaml
implements: adr/0007-pump-choice
```

The field lifts SD917 for these 2 rows only. It never lifts a row of 0.8.2, and it changes no class and no need of an acceptance record ([types.md](../types.md#fields-of-an-intent)).

## A higher-risk change

Each document needs the approval of the document before it. With `[change] approval = "base"`, the base tree must show the approval. Thus a higher-risk change has 4 pull requests or more. They are the intent, the spec, the plan, and the code with `finish`.

To approve a document, run `spec-dna approve <slug> <artifact>` in that pull request ([commands.md](../commands.md#approve)). The merge records the approval. With `[change] gate = "warn"`, one pull request can hold all the steps, and `check` reports a warning.

With `[change] approval = "branch"`, an approval commit in the branch also counts, so the approvals and the work can be in one pull request. [The approval commit](approve.md#the-approval-commit) gives the rule. The floor stays 2 pull requests, because `finish` follows in a later pull request.

### 1. Write the intent

```sh
spec-dna new intent sensor-timeout
```

This command writes `docs/intent/sensor-timeout/intent.md` with the status `draft`. Write what you want and why, in your own words. Set the class in the front matter first, and commit it before the approval. An approval commit changes the `status` line alone, so it cannot also add the class. An intent with no class stays in the stage `plan`, and `next` asks for the class before the approval:

```md
---
status: draft
class: higher-risk
---
```

Open a pull request. When the owner agrees with the intent, set `status: accepted` in that pull request and merge it.

### 2. Write the spec

```sh
spec-dna new spec sensor-timeout
spec-dna show requirements/valves/closing#flush-time
```

`show` with a requirement id prints that requirement with its hash. Run it for each requirement that the change edits or removes. The `Delta` section of `spec.md` lists the edits of the requirements. `ADD` names a new key. `CHANGE` and `REMOVE` name a key and the hash of the text that you read:

```md
## Delta

- ADD requirements/valves/closing#sensor-timeout: When a moisture sensor times out, the controller SHALL close the valve of its bed.
- CHANGE requirements/valves/closing#flush-time@3f2a9c1b7e0d4a11: The controller SHALL flush a valve line for 30 seconds before it closes the valve.
```

The spec has 4 more sections, and a fifth with the key `invariants`:

- `Interfaces`: each interface that the change edits, as `CHANGE <interface id>: <text>`, and each new interface, as `ADD <interface id>: <text>`. Write `- none` if the change touches no interface.
- `Decisions`: each decision that the change needs, as `[[decisions/<slug>]]`.
- `Concerns`: a task list. Resolve each concern (`- [x]`). Write its resolution before the approval (SD919).
- `Open questions`: a task list. Answer each question (`- [x]`), and write the answer after it, before the approval (SD922).
- `Invariants`: only with `[change] invariants = true` (`new spec` then writes it with `- none`).
  - List each rule that the change must keep true, as `- <doc-id>#<key>@<hash>`. This is the id of a requirement of a `rule` document, with the hash that `spec-dna show` prints.
  - Keep `- none` if no rule applies.
  - Write each item as a list item. A paragraph or an empty section gives SD936.
  - A rule that the delta of the same spec adds or removes is no invariant (SD936).
  - If the delta changes the rule with a `CHANGE` line, the item has the hash of that line (SD937).
  - The acceptor answers each item in the record.

```md
## Invariants

- rules/safety#valve-closed-on-fault@a1b2c3d4e5f60718
```

Open a pull request. The owner runs `spec-dna approve sensor-timeout <artifact>` in it, and merges it.

### 3. Write the plan

```sh
spec-dna new plan sensor-timeout
```

`plan.md` has 4 sections:

- `Files`: each path or glob that the change edits, as a code span or a plain path.
- `Order`: a task list. Write each task on one line with an id, for example `- [ ] t1: Close the valve on a timeout. Files: src/valves.rs. Verify: the test passes. Hours: 1-2.`
  - A line with no id is not a task.
  - `Hours:` is optional: write a number or a range.
  - `next` names the next open task. The stage stays `build` while a task is open, and `finish` stops at step 0 and lists the open tasks.
  - A task is closed when its box is `- [x]`, or when it has a reason in `Skip:`.
- `Risks`: what can fail, and what reduces the risk.
- `Proof`: the tests, with their `covers:` ids, and the commands that show the result.

The items of `Files` and the `Files:` paths of the tasks are the scope of the change (SD913). A plan has no default size budget, because it grows with the number of tasks. `[budgets.plan]` sets one.

#### A spike

For a spike, write one task for each way that you try. When the spike ends, add `Skip: <reason>` to each task that is not needed. Tick each such task (`- [x]`). `next`, `status` and the counts then treat the task as closed, and `finish` excludes its hours.

A commit that adds `Skip:` to an approved plan adds no path to `Files`, so it needs no new approval. A `Skip:` with no reason does not skip the task: SD923 reports it.

Open a pull request. The owner runs `spec-dna approve sensor-timeout <artifact>` in it, and merges it.

### 4. Write the code and the tests

Write the code in the files of the plan. Link each test to the requirement that it proves:

```rust
// covers: requirements/valves/closing#sensor-timeout
```

A `covers:` tag can name an `ADD` requirement before `finish` writes it.

Sometimes the work differs from the plan or the spec. Then add an item to the section `Deviations` of `plan.md` in the same commit as the work. Write an item of the kind plan as `- <id> (plan): <text>`. Write an item of the kind spec as `- <id> (spec): <text>. Delta: <verb> <doc-id>#<key>` (a line of the delta of the spec). In place of the delta line, an item of the kind spec can have `Follow-up: <slug>` (a change folder of the tree).

The acceptor copies each deviation into the record and gives it a verdict. `finish` prints it. With `approval = "base"`, the merge of the pull request acknowledges the deviations. With `"branch"`, an approver acknowledges them (see below).

If the work needs a file that `Files` does not list, the agent stops and asks the person (the skill `execute`). With a yes, add the path to `Files` of `plan.md` in the commit of the edit.

A plan with an approval commit in this branch needs a new approval commit first. This is because a path that a later commit adds to `Files` gives SD910 (reason 8). Set the plan back to `draft`, add the path, and approve it again (see [The approval commit](approve.md#the-approval-commit)).

The same holds for each edit of an approved body. A body that differs from the text of its approval gives [SD943](../diagnostics.md#an-approved-artifact-that-changed-sd943), an error in `standard` and `strict` and a warning in `lite`. The check compares each line that a command reads, wherever it stands in the file, and the `class`. A task box, a `Skip:` label, an `Actual:` label, a task field that `[change] free-task-fields` lists, the prose of the sections `Deviations` and `Lessons`, the destination of a link, and line ends, blank lines and spaces that change nothing that a command reads are free. For another edit, set the artifact back to `draft`, edit it, and approve it again. With `approval = "base"`, approve it again in a later pull request. `finish` stops when the text of a delta line differs from the delta that the base tree or the approval commit approved.

Write the test first, and commit it alone before the code. The `tdd` skill gives the way. The commit of the red test has the subject `test: <what the test checks> (red)`. If a hook of the project runs the tests, that hook rejects the commit, because the test fails. Skip only that hook, for that commit only:

- Use the skip option of the hook runner, so that the lint and format hooks still run.
- If the runner has no option for one hook, use `git commit --no-verify`. Run the lint and format hooks manually before the commit.
- Name the skip in the body of the commit, for example `Skipped hook: the hook that runs the tests. The test is red by design.`
- The commit with the code (the green commit) runs all hooks. Never skip a hook for it.

The evals of `tdd` read the order of the commits, not their subjects. A test commit before the code commit passes them.

The code can come in more than one pull request. Run `finish` in the last pull request of the code, or in a pull request of its own. The pull request of `finish` deletes the folder, so the checks read the spec and the plan from the base tree. Correct `Files` or the delta in an earlier pull request.

Before you open the pull request, run `spec-dna check`. Run `finish` after the last task. A plan can have a review task. In that case, `finish` also comes after the review of the owner (see below).

A change that needs an acceptance record gets it before `finish`, from an agent that did not write the code. [Accept a change](acceptance.md) gives the steps.

### 5. Finish

`finish` checks the approvals, the concerns, the open questions, the decisions and the hashes of the delta. Then it applies the delta to `requirements/valves/closing`. It checks the acceptance record, if the change needs one, and the evidence of each new or changed requirement (SD916). It deletes the folder of the change.

`--dry-run` prints the diff and writes nothing. `finish` does not commit. Commit its result in the pull request of the code.

`finish` does not change a status. A document of requirements that got `ADD` lines can still be `draft`. The evidence gate (SD608) skips a `draft` document, so a test with a `covers:` tag proves nothing yet. `finish` prints one note that names each such document, whatever its evidence is. `check` gives the warning SD625 for such a document only when a full `covers:` tag names one of its requirements ([diagnostics.md](../diagnostics.md#a-tag-in-a-draft-document-sd625)). A `verified-by` marker with no tag gives no SD625. Set `status: active` in its front matter when its requirements need evidence. SD608 then reports each requirement that has no test.

At the end of a change, list its [lessons](../harness.md#lessons). A lesson is one fact that a rule, an instruction file or a skill of the project does not state yet. In `standard` and `strict`, a success of `finish` prints a note that asks the agent for this list.

1. The agent lists each lesson of the change, with the lessons of its subagents: the target file, the text and the evidence.
2. The agent puts the list in the body of the pull request. No lesson enters the repository yet.
3. You accept or reject each lesson in the chat.
4. An accepted lesson enters by the class of its target ([the 3 classes](../harness.md#lessons)). For example, a new rule is a change of its own.

If the project has summaries, `next` prints a note that names the summaries that the delta makes due. Edit the text of each summary whose meaning changes, in a commit of the build. If the text is still correct, name the summary in `finish`. For example, run `spec-dna finish sensor-timeout --holds summaries/valves`. Give one `--holds` for each summary ([finish](../commands.md#finish)).

`finish` writes the new pins of a summary that you edited, also if the edit merged in an earlier pull request. It writes the pins of a summary that you name with `--holds`, and `check` then gives SD645, a warning that shows the claim. It leaves each other due summary as it is, and it prints the summary as stale. `check` then gives SD641 until you do one of these:

- edit the summary and run `spec-dna refresh <id>`;
- run `spec-dna refresh <id> --holds`.

`finish` calculates the sum of each of these:

- the `Hours:` labels (the estimates) of the tasks that are not skipped;
- the `Actual:` labels (the real hours) of each task, also of a skipped one.

It prints the line `Hours: <estimate>, actual <n>`. Without `Actual:` the line is `Hours: <estimate>`. The estimate is a number, or a range `<low>-<high>` if a task has a range. When a task is done, add `Actual: <n>` to it.

Put the line in the commit message of the change, and keep it in the squash message. A squash merge keeps only the message of the last pull request of the change, so the line is the only record of the hours. `log` reads the last such line of the commit that deletes `intent.md`; `stats --sdlc` reads the estimate.

`finish` never waits for a task that only `finish` can do. A task can name `spec-dna finish <slug>` with the slug of its change. Such a task closes with `finish`: `next`, `status` and step 0 of `finish` treat it as closed, and its estimate counts. Write no such task. If a plan has one, for example ``- [ ] t9: Run `spec-dna finish sensor-timeout` and commit the result``, it does not stop `finish`.

A task that names `spec-dna finish` with no slug, or with another slug, is a task of real work. `finish` then stops at step 0 with a hint.

The review by the owner is optional. A project whose owner reviews the pull request at the merge writes no review task. If the owner reviews the code before `finish`, end the plan with a task for it: `- [ ] t9: Review by the owner. Files: none. Verify: the owner reviewed the code of the pull request. By: person. Hours: 1.` The task has `Files: none` and a `Verify:`, so SD923 accepts it.

The label `By: person` makes it a task of a person. `next` and `status` end its line with `[person]`, and the last line of `next` is `wait for a person: ...`. A plan of 0.7.1 has the title `Review by the owner` with no label, and `next` reads it the same way. Only the owner ends this task. An agent never ticks it and never writes `Skip:` for it.

It is a task of a person, so `finish` stops while it is open. The last steps of the change then have this order:

1. Open the pull request with the code. The task `Review by the owner` is open.
2. The owner reviews the pull request.
3. A person ticks the task (`- [x]`), writes its `Actual:` hours, and commits.
4. Run `spec-dna finish sensor-timeout --dry-run`, then `spec-dna finish sensor-timeout`. Commit the result in the same pull request.
5. The owner approves the merge.

The result of `finish` is the last commit of the pull request, so the owner can read it before step 5. Some projects want the owner to review the result of `finish` first. Such a project can run `finish` after the review, in a last commit of the same pull request.

### A delta that depends on a spike

A spike is a short task that tries or measures one option before you decide. Sometimes the text of a delta line depends on its result. `finish` applies the delta of the base tree, and it stops when the pull request of `finish` changes the delta (SD914, step 3). Thus the edit of the delta must merge before the pull request of `finish`.

- Run the spike before the approval of the spec when you can. Before a plan exists, a spike gives no SD913. When the plan comes in the same branch, SD913 reports the file of the spike. Then list it in `Files`, or merge the spike in a pull request of its own.
- An approved spec stays `approved` after a text edit. `check` reports the edit with SD943, an error in `standard` and `strict`, and the way out is a new approval.
- With `approval = "branch"`, run the spike in the first pull request, after the approval commit of the plan. Edit the delta in the same pull request. The count stays 2 pull requests.
- With `approval = "base"`, edit the delta in a pull request before the pull request of `finish`. An example is the pull request of the spike.
- If the approver must read the new delta, set the spec to `draft` in the commit of the edit. Then the approver commits `status: approved` alone. With `approval = "branch"`, that commit is the approval. With `"base"`, only the merge records the review. If the base tree already has the spec `approved`, `check` gives SD401 for the commit with `draft` until the approval commit follows.
- To add a path to `Files` of a plan that an approval commit approved, use the same 2 commits. Else the new path gives SD910 (reason 8).
- Do not edit the delta in the pull request of `finish`. A new approval commit there does not help, because the squash merge keeps no commit of the branch.

### Test reports in CI

With `[evidence] reports`, a tag proves a requirement only when its test passed. [Test reports](test-reports.md#test-reports-in-ci) gives the steps for CI.

### Turn the reports on in 2 pull requests

SD503 counts `spec-dna.toml` with each other file, so the key needs a pull request of its own. [Turn the reports on](test-reports.md#turn-the-reports-on-in-2-pull-requests) gives the 2 pull requests.

## The approval commit

With `[change] approval = "branch"`, an approval commit in the branch counts. [Approve a change](approve.md#the-approval-commit) gives the rule.

### Change the approval rule

[Approve a change](approve.md#change-the-approval-rule) gives a stricter and a less strict rule.

## A routine change

A routine change has no spec and no delta. With `approval = "base"`, it has 3 pull requests:

1. The intent, with `class: routine` and `status: accepted`.
2. The plan. The owner runs `spec-dna approve <slug> plan`, or tells the agent to approve it.
3. The code. Edit the requirements in the same pull request as the code. Then run `spec-dna finish <slug>`.

With `approval = "branch"`, the pull requests have 2 orders ([the approval commit](approve.md#the-approval-commit)):

- The code in the first pull request. It holds the intent, its approval commit, the plan, its approval commit and the code. `finish` follows in a later pull request. That pull request can hold no code when each task of the plan is closed. An open task gives SD915 in each pull request that deletes the folder, with code or without. A task that names `spec-dna finish <slug>` closes with `finish`.
- The code in the pull request of `finish`. The first pull request holds the intent, the plan and their approval commits. The code and the result of `finish` follow in a second pull request.

For a routine change, `finish` checks the evidence of each requirement whose hash is different from the base. Put the edits of requirements in the pull request of `finish`. `finish` and SD916 check the evidence of each requirement whose hash differs from the base. No check reads the evidence of an edit that merged before. With the code in the first pull request, tick each task of the plan there.

### Work with no files

Some work edits no file. An example is a research task: the result is a document in the plan, or a decision of the team. Write this in the `Files` section of the plan. Use one item only, and start it with the word `none`, in any case:

```md
## Files

- None: this change is research.
```

The plan then lists no file, and `next` and `status` do not ask for paths. The stage `build` ends when each task of `Order` is closed, or when `Order` has no task. A diff against the base is not needed. Then the steps of test, verify, review and finish follow. The last line of `next` tells you to run `spec-dna finish <slug>`.

This rule is for a routine change only. A higher-risk change has a delta, so its plan must list the files of the work. If a task of `Order` lists a path with `Files:`, the plan lists files, and the rule does not apply ([Files and paths](../types.md#files-and-paths)).

## A small fix

A small fix has no folder and no stage. It is a pull request only. It must keep each requirement of `rules`, `requirements` and `interfaces` as it is. If the diff changes such a requirement and touches no intent folder, `check` reports SD921. Then write an intent. With the policy `three-class`, trivial work that keeps each requirement needs no intent.

## Drop a change

1. Set `status: closed` in `intent.md` in a pull request. Merge the pull request.
2. In a later pull request, run `spec-dna finish <slug>`. For a closed intent, `finish` checks the status and the links into the folder. Then it deletes the folder.

`check` reports SD915 for a pull request that deletes the folder of a change that is not closed and not finished.

## See the state of the changes

```sh
spec-dna status                 # each change, its class, its stage and its next gate
spec-dna next sensor-timeout    # the checklist to the next gate of one change
# the finished and the closed changes, with their hours, from the git history
spec-dna log
```

The last line of `next` gives the edit or the command that ends the current stage.

## When check reports a code

Some of these codes are warnings in some profiles. [profiles.md](../profiles.md) gives the severity of each code.

| Code | What happened | What to do |
| --- | --- | --- |
| SD910 | A `spec.md` or a `plan.md` that is not a `draft`, or code, changed, and no approval of the document before it counts | With `approval = "base"`, merge the approval first, in its own pull request. With `"branch"`, the message names one of 9 reasons and its fix ([the approval commit](approve.md#the-approval-commit)) |
| SD612 | A document outside the folder of a change links into the folder, and `finish` would stop on it | Name the change as plain text, or link the document that the change moves its text into |
| SD913 | A change of the diff has a plan, and the diff touches a file that no `Files` of the diff lists. Before a plan exists, SD913 gives nothing | List the file in `Files`, also an edit of `clarify` such as the questions. Or move the edit to a pull request of its own |
| SD914 | A delta line is not valid, or its hash is not the hash of the current text | Run `spec-dna show`. Correct the line in its own pull request before `finish` ([a delta that depends on a spike](#a-delta-that-depends-on-a-spike)) |
| SD916 | A new or changed requirement has no full evidence. A `covers: partial` tag alone is not evidence | Add a test with a `covers:` tag that covers all of it, or a `verified-by` path |
| SD927 | A change that needs a record has none: `finish` finds no `acceptance.toml`, or the pull request deletes the folder and adds no archive file | Run the step "accept" ([above](#4-write-the-code-and-the-tests)): start an agent `acceptor` with the prompt line of `spec-dna next` (`cd '<root>' && spec-dna accept <slug> --brief`). For a second acceptor in a new session, use `claude --agent acceptor '<prompt>'`. In a shallow clone, fetch the full history (`fetch-depth: 0`) |
| SD928 | The record breaks a rule, or the `brief` of an entry is not the brief of its adding commit. A broken rule is also an id that 2 `[[invariant]]` or 2 `[[deviation]]` entries share. It is also a `rejected` result with no reason, or a record of format 1. The compare does not run on an archive file that a person or an agent writes by hand, and its history is not read. Only `finish` checks the brief and the history before it archives the record | Fix the record. For a wrong `brief`, remove the entry and accept again from a new brief. For a record of format 1, delete the record, commit, and accept again |
| SD929 | The code or the documents that the record lists changed after the acceptance | Before `finish`: delete the record and accept again. After `finish`: run `git revert --no-commit` on the commit of `finish`, delete `<folder>/acceptance.toml`, commit, merge the base, accept again, and run `finish` again |
| SD930, SD931, SD933 | SD930: the record says `rejected`. SD931: 2 entries have one session and one agent. SD933: the record has too few acceptors, or no entry for a matched role of `[owners]` | Fix each finding and accept again. Use another acceptor, or run `spec-dna accept <slug> --role <name>` for each missing acceptor or role |
| SD932, SD934 | With `approval = "branch"` only. SD932: a commit of the current life of the record also changes another path, or an entry of `acknowledged-by` does not count. SD934: a record that has a deviation has no acknowledgement of an approver | For a commit that changes another path: delete the record in a commit of its own, then accept again. For SD934 and an entry that does not count: an approver runs `spec-dna approve <slug> acceptance` |
| SD941 | With `approval = "branch"` only: the record comes after 2 rejected records of the change. No approval commit of `plan.md` by an approver comes after the second | Commit `status: draft` of `plan.md` alone. Skip the commit hook for that commit only. Name the skip in the body of the commit. The draft commit gives SD401 and SD910 reason 9 until the approval commit. Then the approver runs `spec-dna approve <slug> plan`. In a shallow clone, fetch the full history (`fetch-depth: 0`) |
| SD936, SD937 | With `[change] invariants`, one of these is true. An item of `Invariants` is not valid (it names no rule, or a rule that the delta adds or removes). The section has no list item. The hash of an item is not the hash of the rule now (or of the `CHANGE` line) | Fix the item. Write each item as a list item, or `- none`. Remove an item for a rule that the change adds or removes. Run `spec-dna show <doc-id>#<key>` for the new hash |
| SD938 | The record has no answer for an invariant of the spec, or no entry with the same text for a deviation of the plan | The acceptor adds the entry that the message names, and commits the record alone |
| SD939, SD940 | An item of `Deviations` is not `- <id> (<kind>): <text>`, or a `spec` item names no line of the delta and no change folder | Write the kind `plan` or `spec`. Add `Delta: <verb> <doc-id>#<key>` or `Follow-up: <slug>` to a `spec` item. A code span reads as its text. The message names the form that it found |
| SD942 | A plan that a pin before 0.8.0 added repeats the id of an item of `Deviations`. It is a warning, and `next` and `accept` stop before the acceptor on it | Give each item its own id, for example `t1-2`, and commit. The acceptor does not edit the plan. If a record of the change is not committed, delete it |
| SD935 | The diff changes or deletes a file of `.spec-dna/accepted/` | Revert the edit. The file is the record of a finished change |
| SD613 to SD615, SD617 | With `[evidence] reports`: a test report is missing, stale or unreadable, or a tag has no passed test case | Run the tests, then `spec-dna evidence stamp`. Put the tag above the test, or add `case:<name>` ([test reports in CI](#test-reports-in-ci)) |
| SD626 | With `[evidence] reports`: a test file has a `covers:` tag, and no report names the file. It is a warning | Make the tests of the file write a report, or add a `verified-by` ([a test that writes no report](test-reports.md#a-test-that-writes-no-report)) |
| SD944 | With `check --reports`: the cases that the tree binds differ from the count or the hash in the `[[proof]]` entry of the record. It is a warning | Delete the record, commit, and run `spec-dna accept <slug> --brief` again (a second `accept` keeps the old entries), or ignore it when the change of the cases is meant. The test reports hold the names ([SD944](../diagnostics.md#the-drift-of-the-proof-sd944)) |
| SD917 | The class of the intent is too low for the diff, or below the proposal of the class floor | Set a higher class. Add the documents of that class. If only the rows `watch` and `size` apply, name an accepted decision in `implements:` and approve the intent again |
| SD919 | An approved spec has an open concern | Resolve the concern. Write its resolution |
| SD922 | An approved spec has an open question | Answer the question (`- [x]`). Write the answer after it |
| SD921 | A requirement changed, and no intent folder changed | Write an intent, or keep the requirement as it is |
| SD923 | A task of an approved plan has no `Files:` or no `Verify:`. Or its `Files:` has a glob or a folder, or its `Skip:` has no reason | Write the exact paths and the check of the task, or the reason after `Skip:` |
| SD924 | A task of an approved plan lists more paths than `max-task-files` | Split the task |
| SD925 | An item of `Concerns` or `Open questions` has no task box | Write `- [ ]` or `- [x]` at the start of the item |

[diagnostics.md](../diagnostics.md) gives each code and its fix. [config.md](../config.md#the-table-change) gives the keys of `[change]`.

Next: [Test reports: make a test the proof](test-reports.md).
