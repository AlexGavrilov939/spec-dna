# Approve a change

This page lets you approve the intent, the spec and the plan of a change so that the gate counts your approval.

An approval is a status in the front matter of a document: `accepted` for an intent, `approved` for a spec or a plan. The gate reads it from git, not from the chat. Each document of a change needs the approval of the document before it (SD910).

## Approve one artifact

Run the command in a terminal of your own, on the branch of the change:

```sh
spec-dna approve sensor-timeout intent
spec-dna approve sensor-timeout spec
spec-dna approve sensor-timeout plan
```

`approve` sets the status and commits that file alone. It refuses when one of these is not true:

- git tracks the file, and it has the text of `HEAD`;
- its status is `draft`;
- an intent has a class;
- a spec has an accepted intent;
- the plan of a higher-risk change has an approved spec, and the plan of a routine change has an accepted intent.

A refusal says why and what to do, and it makes no commit.

## Where an approval counts

The key `[change] approval` of `spec-dna.toml` says where the gate reads an approval.

| Value | An approval counts | `init` sets it |
| --- | --- | --- |
| `base` | when the base branch has it, so the merge of a pull request approves | for `strict`, and when git has no `user.email` |
| `branch` | also as an approval commit in the branch of the work | for `lite` and `standard`, with your `user.email` in `approvers` |

## The approval commit

This section is for a project with `[change] approval = "branch"`. `check` then walks the commits of the branch from the oldest. A commit that edits an artifact or a path of `Files` needs the approval of the artifact before it. The approval is in the base tree, or in an approval commit that comes before this commit.

An approval commit meets all these conditions:

1. It is not a merge commit.
2. The author e-mail is in `[change] approvers` (for example `owner@example.test`). The compare ignores case.
3. It changes one artifact file only, and the `status` line only: `accepted` for an intent, `approved` for a spec or a plan.
4. The file is an artifact of a change that the branch started or continued.

The steps of a higher-risk change in one branch:

1. Commit the intent as a `draft`, with its class.
2. An approver runs `spec-dna approve sensor-timeout intent`. The command sets `status: accepted` and commits it alone.
3. Commit the spec as a `draft`. An approver runs `spec-dna approve sensor-timeout spec`. Do the same for the plan.
4. Commit the code.

A `draft` spec or plan needs no approval of the artifact before it. The approval commit of a plan fixes its `Files`: a path that a later commit adds to `Files` has no approved plan (SD910, reason 8). This applies to a plan that an approval commit of the branch approved. A plan that the base tree already approves keeps the rule of 0.6. Its scope is the `Files` of the head, and SD913 warns on a widened scope. When the branch also has approval commits of the plan, the plan of the base tree clears each path of its own `Files` in the base tree. Thus a branch that merges the approved plan of its base gets no reason 8 for the paths of that plan.

- An approval applies while the artifact keeps its approval status at the head.
  - A later commit can set an approved artifact back (a plan back to `draft` after the code). Then SD910 gives reason 9 to the work that used the approval. It also gives reason 9 to the work between the step back and the next approval commit.
  - To rework an approved plan, set it back to `draft` and change it. Then approve it again with an approval commit before new work. The same applies to a spec.
  - A hook that runs `spec-dna check` rejects the commit of the step back, with `status: draft` (SD910, reason 9). Skip only that hook, for this commit only, and name the skip in the body of the commit. Then the approver makes the approval commit, with all hooks on. The message of reason 9 for the working tree says the same.
  - An approval from the base tree follows the rule of 0.6. SD401 reports the step back of a spec or a plan. Its message and its fix give these steps too.
- The e-mail of an author is not a proof. A person can set any e-mail. The control is the code host: `CODEOWNERS` for `docs/intent/`, a protected default branch and required signed commits.
- An agent writes an approval commit only when the owner says so explicitly in the chat. This is the default rule of each project: `init` writes it into the generated line of `AGENTS.md`, and each skill repeats it. Each skill also tells an agent never to add an entry to `acknowledged-by` of an acceptance record. A person approves with `spec-dna approve <slug> <artifact>` in a terminal of their own ([commands.md](../commands.md#approve)).

  List in `approvers` the e-mails of the persons that approve, and list each e-mail that one person uses. A person that hides the e-mail on the code host has a `noreply` address too. Do not list the address of an agent or a bot: `check` warns about it (SD926).
- The check needs the full history. Use `fetch-depth: 0` in the step of the checkout in your workflow. A shallow clone gives no approval, and `check` reports SD910 as with `approval = "base"`.

  A clone can be so shallow that the merge base is not reachable. Then `check` reports SD910 with reason 5 for each change that needs an approval. It does not skip the check. `init` writes `fetch-depth: 0` in the workflows that it generates.
- A merge commit that merges another branch into the branch stops the rule. Rebase the branch, or merge the base into it. SD943 (a body that differs from its approved text) still reads the approval commits of the first-parent line of the branch.
- A body that differs from its approved text gives SD943, an error in `standard` and `strict` ([diagnostics](../diagnostics.md#an-approved-artifact-that-changed-sd943)). Set the artifact to `draft` in a commit and approve it again, or put the text back. For a task field that the project writes while it works, such as `State:`, list the label in `[change] free-task-fields` ([config](../config.md#the-table-change)), and merge the key before the first edit of the field. A required check must also run on the event `merge_group` of a merge queue.
- A squash merge keeps the net diff only, so a change that starts and ends in one pull request leaves no record. `check` reports SD910 (reason 7) for a branch that adds a change and finishes it. Merge the artifacts and their approvals in a pull request first, and `finish` in a later one.
- `status` shows the source of each approval, `base` or `branch <short sha>`. `check --json` lists the approval commits in `approvals`.

## Change the approval rule

- Stricter: set `[harness] protect-approvals = true` in `spec-dna.toml`. The profile `strict` has it. A hook of the agent then denies each of these:
  - each commit that sets an approval status;
  - each commit that adds an entry to `acknowledged-by` of an acceptance record in a change folder;
  - each call of `spec-dna approve` by the agent, also on the word of the owner.

  The commit of `finish`, which moves the record to `.spec-dna/accepted/`, passes. A person runs `spec-dna approve` ([harness.md](../harness.md#spec-dna-hook-protect-approvals)).
- Less strict: do not edit the generated line, because `check` reports the edit (SD501). Write the rule of the project in `AGENTS.md`, after the generated line, and name the exception. For example: "In this project, an agent approves a routine plan with no word of the owner." spec-dna has no key for this direction. The generated line and the skills keep the default sentence, so the agent reads both texts.

## Who approved

SD503 checks the diff, not the author. spec-dna does not check the identity of the approver ([ADR 0006](../adr/0006-change-lifecycle.md#who-approves)). The code host enforces who can merge. Make the code host require the owner for a pull request that edits `spec-dna.toml`.

Next: [A higher-risk change](change.md).
