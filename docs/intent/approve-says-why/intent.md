---
status: accepted
class: higher-risk
---
# `approve` says why it made no commit

## Intent

A person ran `spec-dna approve <slug> acceptance` 2 times on a real project, and no commit appeared. The cause is unknown. A reproduction of 0.9.0 with fake signing programs and hooks found these ways to end with no approval that a person does not see:

- "already acknowledged" or "already accepted" with exit code 0 and no commit, also while `finish` or `check` still ask for the approval.
- A prompt of a commit hook or of the signing that does not show, because the command captures the output of git. After Ctrl-C the edit of the command stays, and the next run refuses it.
- A commit on a detached `HEAD`, which is on no branch.
- A commit that a hook changed, which gives no approval, with a message of success.
- A failed commit with no reason, when git prints nothing.

After this change, each run that gives no approval says why and what to do, and ends with an exit code that is not 0.

The class is `higher-risk`, because the exit codes of `approve` are a contract of a command.

## Why now

The approval is the one act of a person in the flow. A silent failure there blocks `finish` with no way to find the cause.

## Out of scope

- A check that the caller is a person: the command makes none ([ADR 0018](../../adr/0018-approval-by-a-person.md)).
- The hook `protect-approvals`: it denies an agent, and it says why.
- A signal that ends `spec-dna` alone while git goes on to make the commit.
- A project whose pin is an older release: its binary runs, with its rules ([ADR 0036](../../adr/0036-limits-of-0-8-1.md)).
- A tag, a version or a release: the release pull request sets the version and `CHANGELOG.md`.
