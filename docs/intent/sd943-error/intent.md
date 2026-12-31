---
status: accepted
class: higher-risk
---
# SD943 is an error, and its message is exact

## Intent

An edit of an approved artifact stops the gate in `standard` and `strict`, as the release page of 0.10.3 said. The message of SD943 names the line that changed and shows the part of it that differs. A project can list task fields that are free to edit.

- SD943 is an error in `standard` and `strict`, and a warning in `lite`. A key of `[rules]` still sets it. `finish` does not change.
- The message names the line of the head file where the approved text first differs from the head, counted from 1 with the front matter, as an editor shows it. A task is compared as one line, so the message names the line inside the task that changed. [ADR 0058](../../adr/0058-sd943-is-an-error-and-its-message-is-exact.md) lists the limits.
- The message shows the part of the line that differs, with about 40 characters before and after it, not the first 200 characters.
- A key `[change] free-task-fields` lists task fields, such as `State:`, that are free to edit under SD943, as `Actual:` and `Skip:` are. The default is the empty list.

## Why now

0.10.3 made SD943 a warning, and its release page promised an error in 0.11.0. Two private projects that ran 0.10.3 and 0.10.4 reported two gaps: the message names line 58 for a change on line 59, and each edit of a task field that a project writes while it works gives SD943.

## Out of scope

- A change of the rule of SD943: the set of artifacts and edits that it reports stays as in 0.10.4, except for the fields that the new key frees.
- A change of the rule of `finish`.
- A task field that is free in every project, other than `Actual:` and `Skip:`.
