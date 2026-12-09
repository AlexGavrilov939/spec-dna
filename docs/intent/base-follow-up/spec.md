---
status: approved
---
# A base follow-up for a record that the base made stale: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. The page `docs/design/0.9.2.md` gives the reasons and an example.

Rule 1 (kind): `accept <slug> --follow-up` gives a base follow-up when the conditions B1 to B7 of D137 are true. Else it keeps the rules of 0.9.1 for a note follow-up, and a refusal names a full run. The command has no new option.

Rule 2 (brief): the brief of a base follow-up starts with `spec-dna-base-follow-up 1 <slug>`. It has the parts `delta`, `invariants`, `deviations`, `proof`, `trees`, `fix`, `diff` and `base`, in that order. Its hash covers each byte before `=== diff ===`. The brief of a note follow-up does not change.

Rule 3 (record): the table `[[follow-up]]` has 2 optional keys: `kind` (`note` or `base`) and `carried` (a list of e-mails, in a base entry only). A base entry has `closes = []`. A record of 0.9.1 stays valid byte for byte. The format stays 2.

Rule 4 (chain, SD928): for a base entry, the fix of each path is a diff of the base: the entry of the path at the commit of each link is the entry at the merge base of that commit with the lifecycle base, and the 2 entries differ (C2). A chain has at most 3 base entries (C3). The 16384-byte budget of the chain is one budget for notes and base entries together. A case that C2 cannot decide fails closed.

Rule 5 (carry, SD932): a commit that changes the record alone, and only adds or fills a base follow-up, keeps the counted entries of `acknowledged-by` when the conditions W1 to W6 of D139 are true. Else it clears them, as in 0.9.1. `carried` lists exactly the entries that counted before the commit. A `carried` that lists another entry gives a new message of SD932. A note follow-up clears the entries, as in 0.9.1.

Rule 6 (proof): the part `proof` of a base brief lists the code span of the `Verify:` of each task that ties a changed path, when each changed path has such a tie and the code span is a command (D140). Else it says `optional` and names the first path with no tie. `next` names the same commands in the item of the proof, or the old optional text with the first path with no tie.

Rule 7 (next, status, finish): the record item of `next`, and so the line `next:` of `status` and the fields `next` and `items[].text`, name the base follow-up prompt when `accept` would give one. Else they name the cause of the refusal at the end. The fix text of SD929 names `spec-dna next <slug>` first, for a cause of the base, while the folder exists. Step 5.3 of `finish` prints one more line for a carry, with `approval = "branch"`. No field of `--json` of `next`, `status` and `finish` is new.

Rule 8 (json): `accept --follow-up --brief --json` has the field `kind`. `accept --follow-up --json` has `kind`, and `carried` for a base follow-up.

## Interfaces

- None: no interface document describes these commands, and reference pages describe them. The contracts that change are the keys `kind` and `carried` of `[[follow-up]]`, the `--json` fields of `accept`, the rules of SD928 and SD932, and the text of the record item (`docs/commands.md`, `docs/diagnostics.md`).

## Decisions

- [[adr/0044-a-base-follow-up]]
- [[adr/0032-acceptance-in-one-pass]]
- [[adr/0025-independent-acceptance]]

## Concerns

- [x] A base follow-up checks less than a full acceptance: it reads only the diff of the base and runs only the commands of the tie. Resolved: the design lists what it does not prove (D141), and the docs and the notes of the release say it.
- [x] A carried acknowledgement can hide a change. Resolved: the walk keeps it only when the record has no other change (W4), and it computes `carried` again (W6).

## Open questions

- [x] Q4: how many base follow-ups? Answer: 3 in one chain, with one budget of 16384 bytes for the diff. The design proposes the numbers as a judgment, not a measurement, and the report names them for the owner.
- [x] Q6: a carry into a new record? Answer: no, in 0.9.2 (the owner chose the carry in one life only).
