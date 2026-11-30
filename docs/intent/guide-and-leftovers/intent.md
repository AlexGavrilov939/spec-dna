---
status: accepted
class: higher-risk
---
# The first summary, the cost of a session, `outline` for shell and YAML, and the notes of `upgrade`

## Intent

Five items of 0.8.2 that need no design:

1. The first summary of a project (#156): the steps for the layer, the area folder and the document are in one guide, and a hint in the message of `new summary` and of SD644 names the guide. A test covers a project with no summary that gets its first one.
2. `transcript --cost` (#154) assigns a session to a change by the branch and by the paths that the session touched, not to the only started change. `--change <slug>` gives the change by hand. A session that it cannot assign is reported as `unassigned`.
3. `outline` (#155) reads shell scripts (functions) and YAML files (top-level keys).
4. `upgrade` lists the files outside its own set that still name the old version or the old tag, and edits none of them. It says which acceptance records stay valid after its commit. `upgrade --json` returns the field `notes`.
5. The rule "the advisor only for a higher-risk change" is text that no check reads. The docs say so, and `transcript --cost` reports the advisor calls by the class of the change, so a person can see whether the rule holds.

## Why now

The owner asked for these 5 items in the order for 0.8.2. Each one comes from a real trial of 0.8.1.

## Out of scope

- A change to the retrieval of `context`.
- A check that enforces the advisor rule.
- An edit of the files that still name the old version: `upgrade` lists them only.
- A tag, a tree or a release: the owner decides them after the report.
