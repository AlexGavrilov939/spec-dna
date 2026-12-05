---
status: proposed
---

# 0043. The command `audit`

## Context and Problem Statement

[ADR 0041](0041-a-semantic-audit-through-the-agent.md) holds the pilot of a semantic audit. This ADR holds the command that 0.9.0 builds only after the verdict `two-step` or `one-step`. The owner decides this ADR after that verdict. With `fail` or `inconclusive`, it stays `proposed`, or the owner rejects it.

The owner asked for `spec-dna audit`: the binary prepares the task and checks the answer, and the agent on the machine calls the model. The core makes no network call and starts no agent ([ADR 0011](0011-entry-points.md)). An acceptance record is a gate of `finish` ([ADR 0025](0025-independent-acceptance.md)), and an audit must never be one. What does the command read, what does it write, and how does it check an answer?

[The design of 0.9.0](../design/0.9.0.md) gives the detail (D125 to D127, D135).

## Considered Options

1. A command of its own, with a committed file for each target and a step for each call of the agent.
2. A part of `accept` and of the acceptance record.
3. A file that git ignores.

## Decision Outcome

Option 1, in the form of the verdict of the pilot.

### The command

- `spec-dna audit <target>` writes and then checks `.spec-dna/audit/<name>.toml`. The target is a started change or a document with requirements. `--brief` prints the task of the step of the file: `rules`, then `findings`. With the verdict `one-step`, the file starts at `findings`, and the brief of `findings` holds the text of each requirement.
- The input is the keyed requirements. For a change, these are the targets of the `ADD` and `CHANGE` lines, with the text and the hash of the delta line. For a document, these are its keys. A target with no keyed requirement gets a refusal (exit code 1) with a message that says so.
- `--path` adds a file, and the file keeps it in `extra-paths`. The file keeps `kind` (`change` or `document`) and, for a change, `since`, the commit that added the intent. A new audit of a name whose file belongs to another target writes `<name>-2.toml`, as `accept` names a second record. Another kind is another target. A started change of the slug is the same target, also after a rebase, unless its intent came after a `finish` of the slug after `since`: then it gets `<name>-2.toml`. With no `since` commit in the clone, the last `finish` of the slug counts.
- The brief has the form of `accept --brief`: at most 98,304 bytes, with `brief <hash>` on its last line. The brief of the step `findings` asks for a new session, and no check sees whether the agent does so. It reads the requirements and the code from `HEAD`, and from the audit file only the parts of the earlier steps. The text needs no product feature, so each agent can run it.
- The command refuses while a requirement document or a file of the audit has an edit that `HEAD` does not have. The audit file of the target is the one exception, so the agent can check its answer before it commits it.

### The answer

- The agent writes the rules or the findings into the file, and it copies the hash of the brief that it read into `brief`. The binary builds the brief of the step again and compares the 2 hashes, as SD928 does for an acceptor.
- The binary checks each field: the ids, the requirements and the rules. It also checks that each path is a file of the audit, that each line is in its file, the severities and states, and the sizes. The binary writes the seals again at each valid run. The seals hold the parts that an answer must not change: one for the file, `step` included, and one for each accepted finding, except its `state` and `reason`. So the check has a baseline with no commit between the steps. The seals are hashes with no key: they find an edit by mistake, not an edit on purpose, and the diff shows each edit. A committed finding with no seal, hash or tree gives SD943, and `status` counts it as stale. It prints each problem as `<path>:<line>: <message>` and exits with 1, and the step stays. A valid answer moves the step.
- A finding names a requirement and its hash, its paths and the tree hash of their content, and a line. It has a severity, a text, an optional repro and a state: `open`, `fixed` or `dismissed`.

### The file

- The binary writes the hashes. A finding with the state `open` is stale when the hash of its requirement, its key or the tree of its paths changes. When 2 started changes have a `CHANGE` line for one key, the finding is stale. A deleted path enters the tree hash as `accept` writes it. A new round keeps the `hash` and the `tree` of each old finding.
- Each finding counts once, in the first class that applies: `dismissed`, `fixed`, `stale`, `open`. `status` and `stats` show the counts only when the tree has an audit file. A run on a file at the step `done` starts a new round.
- SD943 `audit-invalid` reports an audit file that the diff adds or changes and that is not valid: a warning in `standard` and `strict`, off in `lite`. A file of a finished change stays as history. No code reports an open finding, so an audit never blocks a merge (Q14 of the design).
- The file is a tool file. The code tree excludes `.spec-dna/`, so the file changes no `tree` of a record, and SD927 to SD942 never read it.
- `audit` shares 3 parts with `accept`: the tree hash, the hash of the brief and the style of the check of an answer. The brief header, the finding and the file are its own.

### Rejected

- Option 2: a stale audit must never satisfy SD927, and an audit can target a document with no change.
- Option 3: no pull request shows the findings, and CI cannot read them.
- The file in the folder of the change: `finish` deletes it, and a document target has no folder.
- A binary that writes `brief` itself: it cannot know which brief the agent answered, so a finding could bind to code that the agent never read.
- A key that makes an open finding block, in 0.9.0: a gate needs a lower false rate than advice, on more data (Q14).

### Consequences

- Good: one form of brief serves the record and the audit, and each agent can run both.
- Good: the diff shows each finding and each change of a state.
- Bad: a user pays for each audit. The plan of the pilot estimates 2 to 9 USD, and a finding can be false.
- Bad: the pilot read prose, and the command reads keyed requirements. A project with no keys gets a refusal.
- Bad: 2 files can count one defect 2 times, and a model is not deterministic.
- Neutral: an audit file is advice. A person can edit it, and the diff shows the edit.

## Amends

ADR 0006 is accepted and locked, so this ADR does not edit it. When the owner accepts this ADR, this rule applies in place of the named text:

- ADR 0006, "Approval and merge", "spec-dna reads no review findings, because the code host holds them": spec-dna also reads the findings of an audit file. They do not approve or block a pull request on their own, as ADR 0006 says for review findings.

ADR 0011 keeps its text: `audit` starts no agent and makes no network call. ADR 0025 keeps its text: an audit file is no acceptance record.

## Amendments
