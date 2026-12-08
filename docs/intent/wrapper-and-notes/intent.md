---
status: accepted
class: higher-risk
---
# A wrapper that does not break, and notes that name each fact

## Intent

A real project ran 0.9.0. 5 outputs of the tool cost it time or broke a build. This change fixes them:

- A build target calls `evidence run` while the key `[evidence] reports` is empty. In 0.9.0 the call exits with code 3 and the program does not start. `upgrade` named no such file. After this change, `evidence run` runs the program, stamps nothing, warns and returns the exit code of the program. `upgrade` names each tracked file that calls `evidence run` or `evidence stamp` while the key is empty.
- `finish` stops on a reference to the change folder from a document, but not on a reference from code. After a `finish`, source and test files still link the deleted folder in comments. After this change, `finish` lists these references as a warning before it deletes the folder.
- The note of `upgrade` that proposes `watch-paths` names literal paths. It misses a runner configuration that an open branch adds in a new folder. After this change, the note proposes `**/<file name>`.
- `classify` hides the reasons of a row after the third. After this change, it prints each reason.
- `check` gives no count of covered requirements in draft documents while the key `reports` is empty (issue #202). After this change, it gives the count and says why no report checks them.

The class is `higher-risk`, because the exit code of `evidence run` is a contract of a command.

## Why now

The first item broke the default branch of a real project after `upgrade`.

## Out of scope

- The exit code of `evidence stamp` with no key: it has no program to run, so it keeps code 3.
- The globs that `init` writes into a new configuration.
- The reasons of `classify --json`, `next` and `status`, and the message of SD917.
- A tag, a version or a release: the release pull request sets the version and `CHANGELOG.md`.
