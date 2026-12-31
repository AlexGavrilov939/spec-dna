---
status: accepted
---

# 0058. SD943 is an error, and its message is exact

Status: accepted under the owner's word of 2026-12-30.

## Context and Problem Statement

[ADR 0057](0057-an-approved-artifact-does-not-change-in-silence.md) made SD943 a warning in 0.10.3, and [ADR 0003](0003-distribution.md), amendment of 2026-12-27, makes it an error in `standard` and `strict` in 0.11.0. Two private projects that ran 0.10.3 and 0.10.4 found 3 more gaps:

- A message named line 58 for a change on line 59. A task is one unit of the comparison and the message named its first line, so a change in a later line of the task named the first one.
- The message showed the first 200 characters of the line. On a long line, the part that changed was often after them.
- A project writes a field of its own in each task, and each edit of it gives SD943. Only `Actual:` and `Skip:` are free.

## Decision Outcome

Decision: SD943 is an error in `standard` and `strict` and a warning in `lite`. The message names the line that changed, with limits, and shows the part that differs. A key `[change] free-task-fields` frees more task fields.

### Severity

`standard` and `strict` give an error, `lite` a warning. A key `SD943 = "warning"` or `"off"` in `[rules]` sets it as for each code. `finish` keeps its rule: it refuses a delta line that differs in every profile. A branch that edited an approved body before the upgrade gets the error. The way out is a new approval, or putting the text back. The key below helps the next branch, not this one.

### The line

The message names the line of the head file, from 1, with the front matter counted, as an editor shows it. The body compares a task as one form, so the name of the line comes from a second step: the first line of the task whose text up to it is not the start of the approved task, or is a start that ends inside a line of the approved task (a line that lost its last words). The first change of each other kind of line is its own line.

| Case | The line |
| --- | --- |
| A line changed | The first line of the head that differs. For a task, the line inside the task. |
| A line was added | The first new line. |
| A line was removed | The line that stands in its place, or the last line of the body if the head lost lines at its end. For a task that lost its last lines, the last line of the task. |
| Only the items that a command reads differ | The first line of the first item that differs. |

A blank line is no part of the body: a lost line names the next line of the body, not a blank line, and a change of only blank lines gives no finding, except a blank line that splits or joins an item that a command reads, or that moves a line into or out of a task. `docs/diagnostics.md` gives the line of each. A free section (`Deviations`, `Lessons`) is no part of the body from its heading, so a lost line just before it names the next line of the body after that section, which can be some lines below the edit.

### The shown text

For a changed line, the message shows the part of the head line from 40 characters before the first character that differs to 40 characters after the last one. The cut is at a character boundary, and `...` marks each cut. A line that is shorter than the window is shown whole. A differing part of more than 200 characters is cut after 200, and the text after it is not shown. A block of added lines shows the first added line, up to 200 characters. A block of removed lines, with the rest of the body the same, shows the first removed approved line after `(a line of the approved text is gone)`. A line lost inside a task, or at its end, has no mark: the message shows the part of the form of the task that differs. The count `1 line differs` or `N lines differ` does not change.

### The key `free-task-fields`

`[change] free-task-fields` is an array of strings, empty by default. Each is a label with no white space that ends with `:`, such as `State:`. The match is exact and case-sensitive. It is the match of `Actual:`: the label follows white space or the start of the task, and it is not in a code span. The field ends at the next label of a task (`Files:`, `Verify:`, `Hours:`, `Actual:`, `Skip:`, `By:`), at the next label of the list, or at the end of the task.

- The labels `Files:`, `Verify:`, `Hours:` and `By:` are a configuration error. The gate reads them, so a free edit of one is a way past it. `Actual:` and `Skip:` are free already.
- A label is free only if the configuration of the base tree lists it too. Else a branch could free its own edit with a change of `spec-dna.toml`. A base with no key, or with no configuration, frees none. The check reads the base file only when the key of the head is not empty.
- `init --reconfigure` keeps the key.

### Consequences

- Good: the error stops an edit of an approved body in `standard` and `strict`, as the release page of 0.10.3 said.
- Good: for a changed line, the line and the text are those that the author edited, with the limits below.
- Bad: the error breaks a branch in flight that edited an approved body. The release notes say so, with the way out.
- Bad: a project that adds the key must merge it before the first free edit. In the same branch, the edit still gives SD943.
- Bad: the line and the text have limits. A run shows each one, and `docs/diagnostics.md` lists them:
  - A link definition over more than 1 line in the head file, outside `Deviations` and `Lessons`, gives line 1 for each finding, but one where only what a command reads differs. 0.10.4 has the same limit.
  - A lost line just before a free section names the next body line after it. A lost line with a later edit shows the head line that took its place, with no mark (as in 0.10.4).
  - A label `Actual:`, `Skip:` or of the key that is added so that its field runs over a later line of the task (before the next label) is text, so the message names the last line of the task. If the next line starts with a label, SD943 gives nothing. If an edit removes or renames the label that ends such a field, the message can name the line after the edited one. 0.10.4 names the first line of the task.
  - The shown text of a task is its one-line form, so the window can hold earlier lines of the task.
- Bad: the gate does not know the labels of the key. A label right after `Files:`, with no other label of a task between, is part of that field for the gate, so a path in its text counts as a path of the task, SD943 does not report its edit, and SD913 does not report that file. A label after another label of a task (`Verify:`, `Hours:`, `Actual:`, `Skip:` or `By:`) has no such effect.

## Amends

[ADR 0057](0057-an-approved-artifact-does-not-change-in-silence.md) is accepted. This ADR amends its section "Severity": SD943 is an error in `standard` and `strict` from 0.11.0, as that section said. It also adds the line, the shown text and the key. ADR 0057 has no room in its soft budget (6,994 of 7,000 characters), so this ADR holds the pointer.

## Amendments

### 2026-12-31: three sentences, as the runs show them

- The key `free-task-fields` frees a field only when the base lists it too. A branch in flight takes the key in when it merges a base that has the key, and then its free edits give no SD943. The sentences "helps the next branch, not this one" and "must merge it before the first free edit" mean this.
- A link definition gives line 1 only when its destination or title goes over more than 1 line, outside a task and outside `Deviations` and `Lessons`. A definition inside a task, or one where only the label breaks, gives the right line.
- A branch can need no key at all: putting the text back also clears the error.
