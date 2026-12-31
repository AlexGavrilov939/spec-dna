---
status: approved
---
# SD943 is an error, and its message is exact: spec

## Delta

None. This repository has no layer of requirements. The change sets the rules below. [ADR 0058](../../adr/0058-sd943-is-an-error-and-its-message-is-exact.md) holds the detail and the limits of these rules. If a rule here and the ADR differ, the ADR is correct.

### Severity

Rule 1: SD943 is an error in `standard` and `strict`, and a warning in `lite`. A key `SD943 = "warning"` or `"off"` in `[rules]` still sets it. `finish` refuses a delta line that differs in every profile, as before.

### The line

Rule 2: the message names the line of the head file, counted from 1 as an editor shows it, with the front matter counted. A change in a line of a task, also in a line after its first, names that line. An added line names the new line. A removed line names the line that now stands in its place, or the last line of the body if the head lost lines at its end. A removed line just before a section that is free names the next line of the body after that section. A change of only blank lines gives no finding, except a blank line that splits or joins an item that a command reads, or that moves a line into or out of a task: the ADR gives the line. A line that the head loses names the next line of the body, not a blank line. If only the items that a command reads differ, it names the first line of the item.

### The shown text

Rule 3: for a changed line, the message shows the part of the head line that differs from the approved line, with 40 characters before and 40 characters after it, cut at a character boundary, and `...` where the line is cut. The differing part has at most 200 characters. A line that is shorter than the window is shown whole. An added line shows its first 200 characters. A removed line shows the approved line after `(a line of the approved text is gone)` when the rest of the body is the same and the line is not in a task; a line lost inside a task has no mark. When the body has a later edit too, the message shows the head line that stands in its place, with no mark (0.10.4 does the same). The count of the lines that differ stays.

### The free task fields

Rule 4: `[change] free-task-fields` is an array of strings, empty by default. Each is a label with no white space that ends with `:`, such as `State:`. A label that follows white space or the start of a task, outside a code span, starts a free field. It ends at the next label of a task, of the list or not, or at the end of the task. An edit of a free field gives no SD943, as for `Actual:` and `Skip:`. The match is exact and case-sensitive. A wrong type, an empty string, a string with white space or with no final `:`, and the labels `Files:`, `Verify:`, `Hours:` and `By:` are a configuration error (exit code 3).

Rule 5: a label counts only if the base tree lists it too, so a branch cannot free its own edit by a change of `spec-dna.toml`. `init --reconfigure` keeps the key.
