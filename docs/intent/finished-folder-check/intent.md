---
status: accepted
class: higher-risk
---
# SD906 reports a line that names a finished folder

## Intent

`finish` lists each line of a file that is no document and that names the folder of the change, and then it deletes the folder. The listed references stay broken, and no later check reports them (issue #217). After this change, a new code SD906 reports each such line in `check`, where the diff deletes the folder of a change: the commit of `finish`, and a change that the branch added and deleted. SD906 is off in `lite` and a warning in `standard` and `strict`. The warning of `finish` names the code.

The class is `higher-risk`: the change adds a diagnostic code and a row to the profile table. The design is [the design of 0.9.2](../../design/0.9.2.md), decision D144.

## Why now

A real project ran the candidate of 0.9.1. Its `finish` listed the lines, deleted the folder, and the references stayed broken.

## Out of scope

- A stop of `finish` for such a line, and an error in `strict`. The owner chose a warning.
- A relative link in a file outside each root. The full path is the only form that SD906 finds.
