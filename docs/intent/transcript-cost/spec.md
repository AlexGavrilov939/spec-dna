---
status: approved
---
# Four findings of `transcript --cost`: work before the first change, a verifier in the wrong change, an advisor call counted twice, and a follow-up record with no agent: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. It changes the rules of the assignment in `docs/transcript.md` ("The cost of a change"):

Point 1: Rule 3 (the session of a record of an acceptor) applies only to the episodes of the session that start at or after the first episode that has a change by rule 1 or rule 2, or that has a change by rule 4. The first such episode is the first of the whole session, of the main agent or of a subagent. An episode before that point has no change by rule 3: it is `unassigned` if no other rule ties it. Before: rule 3 gave its change to each episode of the session. The start times decide. An episode that starts with the first such episode is not before it. An episode with no start time counts as the last one, and if the first such episode has no start time, each episode with a start time is before it.
Point 2: An episode with no change of its own gets the change of the episode before it, by the rule of the inheritance, before rule 3 applies. This holds for the main agent and for a subagent. A subagent episode with no earlier episode that has a change gets the change of the episode of the main agent that holds its start. Rules 4 and 5 (the branch and the paths) also come before rule 3, so the order of the rules is 1, 2, 4, 5, 6 and then 3. Before: rule 3 won over the inheritance, so a verifier of A in a session of an acceptor of B was in B.
Point 2a: Episodes that start at the same time have no order in time. An episode that has a change of its own comes first among them, and then the order of the names of the changes decides. The order of the lines of the input has no effect on a figure.
Point 3: The calls of the advisor of one session are the larger of the number of `advisor` blocks and the number of `advisor_message` entries. The cost charges the lower limit of a call only for the calls that have no entry. Before: a block and an entry on different message ids were 2 calls, and the lower limit was charged on top of the entry. A request with 1 block and 1 entry on the same id is 1 call, as before. The blocks and the entries pair by number in a session, also across the agents of the session, and a call counts in the change and the class of its entry.
Point 4: A follow-up entry of a record ties its session to the change, as an entry of an acceptor does. Its `agent` stays `unknown`. `docs/commands.md` and `docs/transcript.md` say that the value is the same for each entry, and that the tie is by the session.

## Interfaces

- None: no interface document describes `transcript`. The shape of the `--json` output does not change: no key is added, retired or renamed.

## Decisions

- None. The rules are in `docs/transcript.md` and in no ADR.

## Concerns

- [x] The test `transcript_cost_ties_a_session_by_a_record_an_archive_and_the_history` in `tests/cli.rs` expects that `a1`, before any slug, is in `in-review`. Rule 1 reverses that. Resolved by the plan: the test changes in the same commit as the code, and the commit message names the reason.
- [x] The reader has no real session with the shape of rule 3. Resolved by the plan: a synthetic file with that shape fails before the fix, and the guard of 1 block and 1 entry on one id passes before and after.
- [x] The advisor count of E3 did not reproduce with the shape that the docs describe. Resolved by the plan: only the shape with 2 message ids changes. The figure `for 4 requests` stays: it is 2 requests and 2 entries, as `docs/transcript.md` says.

## Open questions

- [x] None.
