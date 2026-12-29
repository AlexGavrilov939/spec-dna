---
status: accepted
class: higher-risk
---
# SD943 stays on when a merge commit stops SD910

## Intent

`check` reports SD943 for an approved artifact that a later commit edits, also when the branch has a merge commit of another branch. In 0.10.3 such a merge commit stops the walk of SD910 (reason 6), and SD943 then reads the base tree only. An artifact that the branch approved has no approved text there, so SD943 stays silent, and the maintainer sees only SD910 errors, one for each path that the branch changes. This change gives SD943 the approved text of the first-parent line of the branch. SD910 stays as it is.

## Why now

The owner found the hole in 0.10.3: one edit of an approved spec gave 45 SD910 errors and no SD943. The edit that ADR 0057 must show was hidden by the error that hides everything.

## Out of scope

- A change of what SD910 reports, of its reasons, or of its text.
- A shallow clone (reason 5). The history of the branch is not complete there, so no approval commit can be named.
- An artifact that no approval commit of the branch approved (reasons 2, 3 and 4). It has no approved text, and SD910 reports it.
- The rule of `finish`.
