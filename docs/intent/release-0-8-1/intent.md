---
status: accepted
class: routine
---
# Release 0.8.1

## Intent

Publish spec-dna 0.8.1 from the release candidate `9ee8677`, with 5 small changes that a second trial of the candidate asked for. The release notes and `docs/test-report.md` state the 5 known limits. `upgrade` prints one line when it changes the advisor rule of the agent files. The `--help` of `check` and of `evidence` names the line report format. The CHANGELOG has the date of the tag, and the CI job that `init` writes installs the tag of this version. The users of 0.8.0 get the tag, the binaries, `SHA256SUMS` and the attestations.

## Why now

A second real project ran a trial of the candidate: a clean upgrade next to a foreign agent team, work in flight, reports from 3 test layers, and summaries for source files. The verdict is "tag: yes", with no blocking defect. The owner checked the summaries for source files on a first real project.

## Out of scope

- A guard against a stale report that is stamped as fresh. It is the first work of 0.8.2.
- The other open points of 0.8.2: an empty summary with no diagnostic, a `covers:` tag above a group, the subagent card over the rules of a project team, the cost of a session in `transcript --cost`, `outline` for shell and YAML, the first summary of a project, and `context --path` for the files of a change in flight. The release opens one issue for each.
- A new diagnostic code, a new command and a new configuration key.
