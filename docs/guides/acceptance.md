# Accept a change

This page lets you get the acceptance record that `finish` needs, from an agent that did not write the code.

In `standard`, a higher-risk change needs a record, and in `strict` each change with a plan needs one. `lite` needs none. Without the record, `finish` stops and writes nothing:

```console
$ spec-dna finish sensor-timeout
...
spec-dna: finish `sensor-timeout` stopped at step 5: the change needs an acceptance record, and the folder has none; nothing changed
```

The second agent reads the brief, tries to break the change and writes the record. These are its first 2 commands, from the example [One change](../../examples/one-change/README.md):

```console
$ spec-dna accept sensor-timeout --brief | sed -n 1p
spec-dna-brief 2 sensor-timeout acceptor

$ spec-dna accept sensor-timeout --session s1
wrote docs/intent/sensor-timeout/acceptance.toml
acceptor: 1
next: copy the hash of the last line of your brief into `brief` of your entry, replace each `pending` value, then commit the record alone
```

## The steps

A change that needs an acceptance record needs it before `finish` ([accept](../commands.md#accept)). The key `[change] acceptance-for` decides which changes need one:

- in `standard`, a `higher-risk` change (a `routine` change then follows the review of 0.7.1);
- in `strict`, each change with a new plan ([the rule](../config.md#the-acceptance-record)).

The class that counts is the class for the acceptance: a branch cannot lower the class of the base to skip the record. This is the step "accept". When the tasks are done and the code is committed, an agent that did not write the code tries to break the change. It writes `acceptance.toml` in the folder of the change.

For a change that needs a record, `spec-dna next sensor-timeout` names this step as its one item `review`. The item is ``start one agent `acceptor` with the prompt `cd '<root>' && spec-dna accept sensor-timeout --brief`, and add no word``. It names the item again after a code edit, because the record is then stale. After a fix of a note, it names a follow-up. After 2 rejected records, it waits for the owner.

`init` and `upgrade` write the skill `review` and the agent `acceptor` (`.claude/agents/acceptor.md`) in `standard` and `strict`, and not in `lite`. A person can write the same record by hand, also with the harness level `none`.

1. First, `next` and `accept` stop on an item that the acceptor cannot answer, because the acceptor edits neither the spec nor the plan. The builder fixes the item and commits. If a record of the change is not committed, delete it. These items stop them:
    - An item of `Invariants` or `Deviations` that is not valid or is stale (SD936, SD937, SD939 and SD940).
    - A repeated deviation id in a plan that a pin before 0.8.0 added (SD942). `finish` does not stop on it.

    Then the builder starts one agent `acceptor` with the prompt line of `next`, and adds no word of its own. The acceptor runs the command and reads the brief as its output. For a `higher-risk` change in `strict`, the skill tells the builder to start the second acceptor in a new session. The command is `claude --agent acceptor '<prompt>'`. This is advice only: the gate cannot check a session.
2. The acceptor runs the proof, tries to break the change, and runs `spec-dna accept sensor-timeout --session "$CLAUDE_CODE_SESSION_ID"`. It completes the record, copies the hash of the last line of its brief into `brief`, and commits the record alone. It edits no code.
3. `finish` reads the record in step 5.2. It stops in the cases below. When it succeeds, step 5.5 moves the record to `.spec-dna/accepted/sensor-timeout.toml`. Commit that file with the rest of the result.
    - The record is absent, not valid, stale or `rejected` (SD927 to SD930).
    - 2 acceptors have one session and one agent (SD931).
    - With `approval = "branch"`, a commit of the current life of the record is not valid (SD932).
    - The record has too few acceptors, or no entry for a role of `[owners]` (SD933).
    - With `approval = "branch"`, the record comes after 2 rejected records, and no approval commit of `plan.md` comes after the second (SD941).
    - An item of `Invariants` or `Deviations` is not valid or is stale (SD936, SD937, SD939 and SD940).
    - The record has no answer for an invariant or no entry for a deviation (SD938).
    - With `approval = "branch"`, a deviation of the record has no acknowledgement of an approver (SD934). This stop comes last, in part 5.3.

A finding of the record is a `blocker` or a `note`. A `blocker` is a finding that does one of these:

- it breaks a requirement, a delta line, an invariant, a rule of the project or a command of `Proof`;
- it loses data;
- it opens a security hole.

Each other finding is a `note`. Only a reason gives `rejected`, and a note never does.

A role of [`[owners]`](../config.md#the-table-owners) that matches a path of the change needs a record, also for a `routine` change. Without `--role`, `accept --brief` names each matched role in its first line. One acceptor entry with `roles = ["db-reviewer", "security-reviewer"]` answers all of the roles. SD933 names each role that no entry has. `--role <name>` names a role of the entry, and it can come more than once. An entry `@<login>` or an e-mail in `[owners]` names a person: it gives a warning and has no effect in 0.8.0.

With `approval = "branch"`, a record that has a deviation needs the acknowledgement of an approver, and `finish` stops with SD934 until the approver gives it. After the acceptor commits the record, the approver runs `spec-dna approve sensor-timeout acceptance` in a terminal of their own. The command adds the e-mail of its author to `acknowledged-by` and commits the record alone. With `base`, the merge of the pull request acknowledges the deviations.

SD932 checks that a commit of the current life of the record, which adds or edits the record, changes the record alone. A commit that deletes the record, and moves it nowhere, ends the life. SD932 does not read a commit of an earlier life. To clear a mixed commit, delete the record in a commit of its own, then accept again. No rewrite of the history is needed.

SD932 also checks that each entry of `acknowledged-by` comes from an approval commit of its author. A later commit that changes the record leaves the entry stale. Examples are a second acceptor, a follow-up of a note or an edit of a finding. `accept` writes `acknowledged-by = []` for a new acceptor or a follow-up of a note. A base follow-up keeps the entries that counted before it, and `carried` lists them ([the carry](../diagnostics.md#the-acknowledgement-with-branch)). The approver then runs `approve sensor-timeout acceptance` again, and the command first removes the stale entries in a commit of its own.

A code edit after the acceptance makes the record stale (SD929), so accept again. A Markdown edit does not. `check` runs the same codes in the pull request. The first acceptor of 2 can commit, and a fix after a `rejected` record passes `check --staged`. A plan that an earlier version added, before 0.8.0, needs no record, and `finish` prints a note. In `lite`, no change needs a record.

The compare of the brief covers a record in the folder of a change only. The compare does not cover an archive file that a person or an agent writes by hand. The rule "a rejected record cannot become accepted" does not read the history of such a file. The honest way is `finish`, which moves the record that passed step 5.2 to the archive folder.

## What the record does not prove

No record proves who wrote it. The agent commits with your identity, so look at who ran the acceptance, and let your code host control who can merge.

Next: [Move and split documents](move.md).
