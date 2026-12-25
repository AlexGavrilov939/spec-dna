# Work with a coding agent

This page lets you take a change from your first sentence to `finish` with a coding agent that writes each file.

## The steps of an agent

The instruction line that `init` wrote tells an agent what to do. The agent can be any coding agent. The steps are the same:

1. At the start of each task, also for a question, the agent runs 2 or 3 searches of 2 to 4 words each with `spec-dna context --query "<words>"`. Each command lists the documents that match. It gives text only for a rule or top file that matches, and the line `not the text` marks a rule that it lists in short. The text of the profile `lite` has no such step.
2. Before the agent edits a file, it runs `spec-dna context <path>`. The command gives the sections that cite the file, with their dependencies and decisions.
3. The agent edits the code and the documents of the change.
4. Before the work is complete, the agent runs `spec-dna check`. It fixes each new error that `check` reports.

A person can run the same commands. [Write and find documents](documents.md) lists them. The skill, the hooks and the evals are for Claude Code. [Agents](../agents.md) gives the details.

## One change, step by step

This section shows one higher-risk change, from your first sentence to `finish`. The commands and the outputs are real: they come from the example [One change](../../examples/one-change/README.md). A script stands in for the agent and for you, so your agent writes other text.

First, run `spec-dna init` and commit what it wrote ([Start](../quickstart.md#start)). `init` prints the `git add` command. By default it also writes the CI job, when the repository has GitHub Actions.

**1. You say what you want.** For example: "Close the valve of a bed when its sensor times out. Use the spec-dna change process." The agent runs `spec-dna new intent sensor-timeout` and writes what you want and why. You read it. To approve it, you set `status: accepted` and merge.

**2. The agent asks what is next.** `next` names the open step and the skill for it:

```console
$ spec-dna next sensor-timeout
change sensor-timeout (higher-risk), stage design
base 2da207d0d59e
[x] the intent is accepted [skill: brainstorm]
[ ] write `docs/intent/sensor-timeout/spec.md` with `spec-dna new spec sensor-timeout` [skill: specify]
```

**3. The spec and the plan.** The spec lists the requirements that the change adds. The plan lists the files and the tasks. You approve each one. Until then, code of the plan gives the error SD910.

**4. The build.** The agent writes the test and the code. `next` shows what still has no proof:

```console
$ spec-dna next sensor-timeout
change sensor-timeout (higher-risk), stage test
base 05012c9f21fd
[x] the intent is accepted [skill: brainstorm]
[x] the spec is approved [skill: specify]
[x] the plan is approved [skill: write-plan]
[x] a file of `Files` differs from the base [skill: execute]
[ ] 1 of 1 requirement(s) that the change adds or changes have no evidence [skill: tdd]
[ ] add `covers: requirements/valves#sensor-timeout` in a test file [skill: tdd]
```

**5. `finish` stops with no acceptance record.** The change is higher-risk, so it needs one:

```console
$ spec-dna finish sensor-timeout
...
spec-dna: finish `sensor-timeout` stopped at step 5: the change needs an acceptance record, and the folder has none; nothing changed
```

**6. A second agent accepts it.** It did not write the code. It reads the brief of `spec-dna accept sensor-timeout --brief`, tries to break the change and writes the record. The record cannot prove who wrote it, so look at who did.

**7. `finish` closes the change.** It writes the requirement into `docs/` and deletes the working folder:

```console
$ spec-dna finish sensor-timeout
wrote .spec-dna/accepted/sensor-timeout.toml
wrote docs/requirements/valves.md
removed docs/intent/sensor-timeout/acceptance.toml
removed docs/intent/sensor-timeout/intent.md
removed docs/intent/sensor-timeout/plan.md
removed docs/intent/sensor-timeout/spec.md
...
```

Your requirements in `docs/` now describe the new behavior, and git keeps the history. A smaller change has fewer steps: [the change guide](change.md#choose-the-class).

Next: [Write and find documents](documents.md).
