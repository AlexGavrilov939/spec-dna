# The gate, and why it has no model

This page lets you say what `spec-dna check` stops, what it lets through, and why no model takes part.

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="assets/gate-narrow-dark.svg"><source media="(max-width: 600px)" srcset="assets/gate-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="assets/gate-dark.svg">
  <img alt="What spec-dna check looks at on a pull request: the merge base, the head of the branch, the approval commits in git and, with --reports, the test reports. It is a program with no model. It reports locked decisions, broken links, requirements that lose force, work before approval, unfinished changes, size budgets, failed tests and stale summaries. Only a new error fails the job." src="assets/gate.svg">
</picture>

## Why no model

Instructions ask an agent to behave, and an agent can argue with a reviewer that is a model. `check` reads files and git and applies fixed rules, so there is nothing to persuade. It needs no network and no language model. The price is that it cannot judge meaning.

## What check does

`spec-dna check` compares the head with a base and reports only the problems that the change adds. Without `--base`, the base is `HEAD`, so `check` reads the edits that are not committed. In CI, `--base origin/<main branch>` makes the base the merge base with the target branch. The checks of the change lifecycle need the base of the pull request. Without `--base`, they use the merge base of `origin/HEAD` and `HEAD`. A repository with no remote has no `origin/HEAD`: the key `[change] base` names a local branch for it. If git has no base, `check` prints a note and runs only the change checks that need one tree.

Thus a mature repository can adopt spec-dna before it fixes the old problems. `check --all` shows each problem once. The gate fails only on a new error.

`check` finds, for example, these problems:

- A link, an id or an anchor that does not resolve, and an id that a change removed with no alias.
- An edit of the locked text of an accepted decision (SD405).
- A document over its budget, or with no required section.
- A code citation that a change made stale.
- A link from a stable layer to a less stable layer (SD901).
- A change of a requirement, a rule or an interface with no intent folder (SD921).
- An artifact of a change with no approval of the stage before it (SD910).

A profile (`lite`, `standard` or `strict`) gives the default severity of each code, and `[rules]` changes the severity of one code. `spec-dna.toml` pins the version of spec-dna, so each person and each CI job uses the same rules.

Reference: [commands.md](commands.md#check), [diagnostics.md](diagnostics.md), [profiles.md](profiles.md), [config.md](config.md#the-pin-comes-first).

## What the gate does not catch

The gate checks fixed rules on files and git. It does not read the meaning of a change. It also works only where something runs it.

- An agent can reverse a decision in an amendment. `check` allows an amendment, because it is the place for a change after acceptance. A review must read each amendment.
- SD202 and SD205 report a document in force that ends with no way of its type ([a document in force](types.md#a-document-in-force)). They have these limits:
  - In `lite`, both are warnings, so they do not fail `check`.
  - A pull request that changes only `spec-dna.toml` can turn a code off or set `profile = "lite"`. A later pull request can then pass. The review of `spec-dna.toml` is the control.
  - A pull request that moves the pin reads the base with the configuration of the head. Thus SD205 does not see what a new `spec-dna.toml` takes out of force there, and takes its severity from that configuration only.
  - A document that is a symbolic link in the base is not gated: a change that replaces the link, or that changes its target, can end it with no diagnostic. A new link gives SD205, so such a link is from before 0.9.3. With a warm parse cache, `check --staged` can read the target of a new link and give no SD205, as in 0.9.2; `check --base` on a new checkout reports it.
  - A successor decision can be `accepted` in the pull request that supersedes the old one. The merge accepts it.
  - A pull request can move a document in force, still in force, into a root where SD205 is weaker. A later pull request that ends it there gets the severity of that root.
  - With `[change] approval = "branch"`, an approval commit of an approver clears the `REMOVE` lines of its spec. A commit of an agent with the identity of an approver counts too.
  - With `[change] gate` other than `block`, SD910 is no error for a spec that a pull request approves by itself: `warn` gives a warning, and `off` gives nothing. A later pull request can then use its `REMOVE` line. With `approval = "base"` and `block`, SD910 is an error in that first pull request, and the merge of the spec is the approval.
  - `import` of an unfinished feature gives SD205 for the documents that it turns into a change. The way to pass sets `SD205 = "warning"` in a change of its own.
  - A pull request that sets only `[change] policy = "none"` lets a later pull request drop requirements. A project with no delta has no `REMOVE` line, and the end status is the way.
- SD915 reports a change folder that leaves the tree and is not finished. It has these limits:
  - The merge of a pull request approves the plan and the spec that it holds. A pull request that takes a task or a delta line out of them, and keeps the file, leaves nothing for a later deletion to find.
  - A task box with no id is no task, so it never counts as open.
  - A deletion by hand that ticks each task, applies the delta and, where the change needs one, adds a valid acceptance record passes as a `finish`: `check` reads the effects of `finish`, and a tick is the word of the agent.
  - The status `closed` and then a deletion is the way to drop a change. It also drops the delta and the record of code that merged before.
  - A merge queue that squashes gives SD915 for a pull request that ticked its tasks and ran `finish`. Tick the tasks in an earlier pull request.
  - A pull request that changes only `spec-dna.toml` can turn SD915 off or set `policy = "none"`. A later pull request can then pass. In the pull request that deletes the folder, the configuration of the base still counts.
  - In `lite`, SD915 is a warning.
- Work with no intent and no plan passes the checks of the change process.
- A file outside a plan is at most a warning (SD913).
- An edit of a requirement with no intent gives SD921: nothing in `lite`, a warning in `standard`, an error in `strict`.
- SD405 reports a changed link of an accepted decision ([the links of a locked text](diagnostics.md#the-links-of-a-locked-text)). It has these limits:
  - A rename in the same change puts the words of the new path or anchor into a destination.
  - A reference definition in an amendment, history or live section gives a destination to a label of the locked text.
  - A decision moves, and a link of its locked text stays as it was. The link can then name another file.
  - A link destination of a requirement of another document in force can change, because SD205 compares the text without destinations.
- A document that is not in force can become a `procedure`, and a later change can make it a `rule` ([a type change](diagnostics.md#a-type-change-that-sd205-accepts)). Thus a document of up to 28,000 characters, the budget of a procedure, can become a rule with SD704 and no new error.
- A type change that SD205 accepts can put a document over the budget of its new type with no SD702. The size that it had in the base still counts.
- A requirement can name its proof with a `verified-by` marker, which runs no test.
- The CI job that `init` writes runs `check` and no tests. For SD624, a job must run your tests and then `spec-dna check --reports --all` ([turn reports on](guides/test-reports.md)).
- The profile `lite` turns most codes of the change process into warnings or turns them off. No change in `lite` needs an acceptance record.
- No record proves who wrote it. The agent commits with your identity, so the code host is the control for approvals.
- "Test first" and "cause first" are words in a skill. No diagnostic checks the order.

With Claude Code, hooks cover a part of this list. [Agents](agents.md#the-controls-of-the-claude-code-adapter) lists each one.

Next: [Profiles: how strict the gate is](strictness.md).
