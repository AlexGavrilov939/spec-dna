---
status: approved
---
# An approved artifact does not change in silence: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0057](../../adr/0057-an-approved-artifact-does-not-change-in-silence.md) gives the reasons.

Rule 1 (the finding): SD943 `approved-edited` reports an `intent.md` with the status `accepted`, or a `spec.md` or a `plan.md` with the status `approved`, that the diff adds or changes, when its body differs from its approved text. The body is everything that a command reads from the file, wherever it stands: the file without its front matter, with the `class`.

Rule 1a (what a command reads): a command reads each list item of the sections `Delta`, `Interfaces`, `Decisions`, `Concerns`, `Files`, `Follow-ups`, `Order`, `Open questions` and `Invariants`, and the heading that names such a section, in each form that the parser reads. It reads them also under a `###` heading, in a quote, and inside `## Deviations` and `## Lessons`. SD943 compares each of them. A line that no command reads is not applied by `finish`.

Rule 2 (the approved text): with `[change] approval = "branch"` and a walk that runs, the approved text is the text at the newest approval commit of the branch that the head still holds. A later approval commit covers each edit before it. With no such commit, or with `approval = "base"`, or with a walk that stopped, or when a status change that no approval commit made is the newest one, the approved text is the text in the base tree, when the base tree holds the same status. An artifact with no approved text gets no SD943.

Rule 3 (the same text): 2 texts are the same when they differ only in line ends, in the spaces at the end of a line, in blank lines, in the spaces and the line breaks inside a task, or in the destination and the title of a link, when the items that a command reads (rule 1a) stay the same. A blank line inside an item of a section that a command reads, but not of a task, splits it in paragraphs, and that is a change. A blank line or a line break that changes what the parser reads is a change.

Rule 4 (the free edits): these edits give no SD943: the task box of an item of `Order`, a `Skip:` label with its text, an `Actual:` label with its text, the prose and the items of `## Deviations` and `## Lessons`, and the destination of a link. A list that a command reads (rule 1a) is not free, wherever it stands. Each other edit of a line, or of an item that a command reads, gives SD943. A deviation that changes a delta line is not free: the edit of the line in `spec.md` gives SD943.

Rule 5 (the way out): the artifact is set to `draft` in a commit and approved again with an approval commit. The new approval commit gives the approved text.

Rule 6 (the severity): SD943 is a warning in `lite`, `standard` and `strict`. A key `SD943 = "error"` in `[rules]` makes it an error. It becomes an error in `standard` and `strict` in 0.11.0 (the amendment of 2026-12-27 to ADR 0003).

Rule 7 (the message): the finding names the artifact, the place of the approved text (the approval commit or the base tree), the first line of the body that changed, and the way out of rule 5.

Rule 8 (`finish`): `finish` stops, in every profile, when the text of a delta line of the spec differs from the delta at the newest approval commit of the spec in `base..HEAD`. The approval commit is the newest commit there that sets the status `approved` on `spec.md`, if its change to `spec.md` is the `status` line and nothing else. A change to another file does not matter to `finish`. The text of a delta line is the same as in rule 3, so the destination and the title of a link are no text. The stop is a step 3 stop with the code SD914, and its message says that the delta differs from the approved text and gives the way out of rule 5. `finish` compares the text of each delta line. If a later commit removes a nested line or a paragraph break of a delta line, only SD943 reports it. `finish` reads no commit of the base, and a commit that sets `approved` and changes more of `spec.md` is no approval commit. `finish` first compares with the base tree as in 0.10.2. If the delta is the same as in the base tree, or the base tree has no such change, it also compares with the approval commit.

Rule 9 (no other change): a tree with no edit of an approved body gets the same diagnostics as in 0.10.2. The other diagnostics, the exit codes and the JSON of `check` keep their form. SD943 is a new code in the JSON.

## Interfaces

- None: no interface document describes `check`, and `docs/diagnostics.md` and `docs/commands.md` describe it. The contract that changes is the new code SD943 and the stop of `finish`.
