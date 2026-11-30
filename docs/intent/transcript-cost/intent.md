---
status: accepted
class: higher-risk
---
# Four findings of `transcript --cost`: work before the first change, a verifier in the wrong change, an advisor call counted twice, and a follow-up record with no agent

## Intent

`transcript --cost` puts the work of a session that has no change yet in `unassigned`, also when the session later holds the acceptor of a change. A subagent that checks change A, in a session whose acceptor works on change B, stays in A. A call of the advisor is counted once, also when its block and its entry are on different message ids. A follow-up record is tied to its change by its session, as a record of an acceptor is, and the documents say that its `agent` stays `unknown` (E1 to E4).

## Why now

The owner found the 4 points on a real project on 0.8.1. They make the cost of a change wrong, and the cost of a change is the figure that the team uses to judge a change.

## Out of scope

- A new way to give a subagent its agent id: no tool gives it, and `--agent` would hold a made-up value.
- A change to the prices, the roles or the other columns of the table of the cost.
- A tag, a tree or a release: the owner decides them after the report.
