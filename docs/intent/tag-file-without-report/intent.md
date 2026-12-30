---
status: accepted
class: routine
---
# A warning for a tag file that no report names

## Intent

Add the warning SD626 `tag-file-without-report`. With `[evidence] reports` set, `check --reports` names a test file that holds a full `covers:` tag when no case of a fresh report names that file. An example is a shell test that writes no report. The warning gives the file and its requirement ids, and it names 2 ways out: write a report for the file, or use `verified-by`.

Today the same file is silent when another tag proves the requirement. `check --reports --all` shows SD616 only for a requirement that has no other proof, and the diff mode never shows SD616 (a state code). The tag of the file looks like proof, and no code says that no report holds its test.

SD626 is in the group `reports`: off in `lite`, a warning in `standard` and `strict` (ADR 0003). It is no state code. In the diff mode it is new where the diff touches the tag file, or where the configuration makes it. `check --all` shows it for the whole tree. `finish` prints it as a note. It stops only where a rule makes SD626 an error.

## Why now

A project that runs its shell tests outside the runner has tags that no report can prove. The check gives no sign of it, so the proof of the requirement is only a claim of the author.

## Out of scope

- A file that a report names, where no case binds to the tag. SD616 and SD617 report it, so SD626 does not double them.
- A change of the bind, of the reports or of the stamp.
- A change of SD616, SD617 or SD623.
- A read of the reports with no `--reports`. `check` without `--reports` reads no report, so it cannot know the cases.
