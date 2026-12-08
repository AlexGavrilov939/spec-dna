---
status: approved
---
# `approve` says why it made no commit: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules for `spec-dna approve`. Each rule applies to the 4 artifacts, unless it names one.

Rule 1: A run that makes no commit ends with an exit code that is not 0. Its message says that no approval commit was made, why, and what to do. This holds for each error of the command: also a usage error, an error before the command reads a change, and a form with a global option before `approve`. The message goes to stderr, and `--json` then prints no object. A call with `--help` or `--version` asks for text and does not run the command: it prints that text and ends with 0, as for each command.

Rule 2: An artifact that already has its approval status is a refusal (exit code 1). The message names the path, the status, the branch and the root of the working tree, and the command `spec-dna next <slug>`. With `approval = "branch"`, it also says: if `check` reports SD910 for the file, no approval commit of an approver set the status; commit `status: draft` of the file alone (skip the commit hook for that commit only, and name the skip in its body), then run `spec-dna approve <slug> <artifact>` again.

Rule 3: A record whose entry of the author already counts, with no stale entry, is a refusal (exit code 1). The message names the path, the e-mail, the branch, the root and `spec-dna next <slug>`. When the author counts and another entry is stale, the command makes the commit that clears the stale entries, as in 0.9.0, says that the author already counts, and ends with exit code 0.

Rule 4: `approve <slug> acceptance` takes `--base <rev>`, and reads the base as `finish` does. `--base` with `intent`, `spec` or `plan` is a usage error (exit code 2). With no base, and the e-mail of the author already in `acknowledged-by`, it is a refusal (exit code 1): the command cannot tell whether the entry counts. The message names `--base <rev>`, `git remote set-head origin <branch>` and `[change] base`.

Rule 5: On a detached `HEAD`, the command refuses (exit code 1) after step 1 of `docs/commands.md` and before it looks for the folder of the change. The message says to switch to the branch of the change, or to end a rebase first.

Rule 6: If the folder of the change or its file does not exist, the message also names the branch and the root of the working tree (exit code 5, as before).

Rule 7: The command prints on stderr, before git starts the commit: ``spec-dna: committing `<path>`; if nothing more appears, a commit hook or the signing of git waits for input``. `git commit --only --quiet` gets the standard error of the command for its standard output and its standard error, so a prompt and the output of a hook show as they come. Its standard input is the standard input of the command when that is a terminal, else the null device.

Rule 8: A commit that fails gives exit code 4, as before, and the old text back. A failure of the approval commit keeps a commit that cleared stale entries. The message says that no approval commit was made, gives the exit status of git, says to read the output above, and names the folder of the hooks. With `commit.gpgsign`, it also says that git signs each commit, so a signing key with no terminal fails: run the command in a terminal of your own, or set `GPG_TTY`.

Rule 9: After a commit, the command checks that `HEAD` has one parent, the old `HEAD`, that the commit changes the one file only, and that the file in `HEAD` is the text that the command wrote. CRLF and LF count the same, and so do the bytes that git stores for that text at that path, with a clean filter. When the one commit on the old `HEAD` fails a check, it gives exit code 1: the message names the commit, says that a hook changed it, so it gives no approval, and says to read it, to undo it with `git reset --soft HEAD~1` and then `git restore --staged --worktree --source=HEAD -- <path>`, to fix the hook and to run the command again. When `HEAD` is not one commit on the old `HEAD`, a hook made another commit: exit code 1, and the message starts with `the approval is not confirmed` in place of the words of rule 1, because a commit exists that can count. It names `HEAD`, `git log <old>..HEAD` and `spec-dna check`, which shows whether the approval stands, and says to fix the hook. Each of these 2 ends leaves its commits.

Rule 10: A file whose index is the file of `HEAD`, and whose working tree differs from `HEAD` only as `approve` writes it, is the leftover of a run that a signal ended. For an artifact, the one difference is the `status` value, from `draft` to the approval value. For the record, it is the list `acknowledged-by`, with no entry that is neither in the list of `HEAD` nor the e-mail of the author. 2 texts are the same when git would store them as one file. The command then goes on with its steps from the text of `HEAD`. Only when no step refuses, it says so in a note on stderr and checks the file out again before it writes. Another difference is the refusal of 0.9.0.

Rule 11: A refusal for a walk of the commits that cannot run keeps the reason and its fix, and it no longer adds the advice to fetch the full history to each reason.

Rule 12: The line of success ends with ``on branch `<branch>` ``.

## Interfaces

- None: no interface document describes this command, and a reference page describes it. The contract that changes: exit code 0 now means that the command made an approval commit. A run that found the artifact approved gave 0 in 0.9.0 and gives 1. `--json` has no `null` in `commit`. `approve acceptance` takes `--base`.

## Decisions

- [[adr/0012-approval-in-the-branch]]
- [[adr/0018-approval-by-a-person]]
- [[adr/0025-independent-acceptance]]

## Concerns

- [x] A script that runs `approve` 2 times now fails the second time. Resolved: `approve` is a command of a person ([ADR 0018](../../adr/0018-approval-by-a-person.md)), and the owner asked for an exit code that is not 0 when no commit is made. The CHANGELOG names it.
- [x] Rule 10 commits a `status` line that something else than `approve` can have written. Resolved: the commit changes the same line that the run would change, and the person asks for exactly that approval.
- [x] Rule 7 lets a hook read the terminal. Resolved: it is the same as a `git commit` that the person runs.
- [x] Rule 9 cannot see a hook that makes a second commit after the first and keeps the text. Resolved: rule 9 then reports it, because `HEAD` has another parent.

## Open questions

- [x] Q1: is "already approved" a success? Answer: no. The owner asked in the task of 0.9.1 that each run with no commit ends with an exit code that is not 0.
