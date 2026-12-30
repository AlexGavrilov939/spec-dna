---
status: accepted
class: higher-risk
---
# SD943 is an error, and its message is exact

## Intent

An edit of an approved artifact stops the gate in `standard` and `strict`, as the release page of 0.10.3 said. The message of SD943 names the line that changed and shows the part of it that differs. A project can list task fields that are free to edit.

- SD943 is an error in `standard` and `strict`, and a warning in `lite`. A key of `[rules]` still sets it. `finish` does not change.
- The message names the first line of the head that differs, as an editor shows it, also for a change in a later line of a task.
- The message shows the part of the line that differs, with about 40 characters before and after it, not the first 200 characters.
- A key `[change] free-task-fields` lists task fields, such as `State:`, that are free to edit under SD943, as `Actual:` and `Skip:` are. The default is the empty list.

## Why now

0.10.3 made SD943 a warning, and its release page promised an error in 0.11.0. A private project saw line 58 in the message for a change on line 59. The same project writes a `State:` field in its tasks, and each edit of it gives SD943. Two private projects found these gaps in 0.10.3 and 0.10.4.

## Out of scope

- A change of the rule of SD943: the set of artifacts and edits that it reports stays as in 0.10.4, except for the fields that the new key frees.
- A change of the rule of `finish`.
- A task field that is free in every project, other than `Actual:` and `Skip:`.
