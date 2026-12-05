---
status: accepted
class: higher-risk
---
# The carry-over fixes of 0.8.2

## Intent

Section 5 of [the design of 0.9.0](../../design/0.9.0.md) confirms these defects of 0.8.2. This change fixes them:

- A (D129): `check --reports` and `status` count the covered requirements in draft documents, because the reports do not check them.
- B (D130): `check` names the started change whose `finish` creates the requirement of a `covers:` tag that SD105 skips.
- D (D132): `next` and `status` name `finish` for a completed change whose work is in the base already.
- E (D133): the note of `upgrade` for `return-states = []` tells the truth where no hook or skill uses the states.
- F (D134): the warning of a read command with a different pin names the rules that answered and the next step. The dispatch reads a pin key in quotes as a pin.
- D136: a root reads no file that `init` or `upgrade` writes whole. So the commit of `init` passes its own `check`.
- A small point: `upgrade` adds the 2 keys of `[harness]` in the order of `init`.
- A small point: `init` and `upgrade` leave no empty list of a hook event in `.claude/settings.json`.
- A small point: a tree binary gives exit code 3, not 4, for a file of the versions folder that is no program.

The fixes apply in each profile, also in `lite` (Q20 (a)). In `lite`, no other output of a current command changes.

## Why now

0.8.2 shipped these defects. The owner found A to F on a real project, and the review of the design found the root rule. Each fix is small and has a cheap test. The owner took the recommended options Q16 (a), Q17 (a) and Q20 (a) on 2026-12-05. The slice plan of the design puts these fixes in part A, before `agents-skills`, which needs the root rule.

## Out of scope

- Finding C (the key `reports` and SD503): the slice `config-with-plan` adds the recipe of Q15 (a).
- The 12 paths of `.agents/skills/` in the root rule: the slice `agents-skills` adds them.
- The 4 small points that stay stated limits, the bind limits and the other limits of the table "The other carry-over items".
- An edit of GitHub: the comments on #154, #115 and #69 come after the merge, with the word of the owner.
- A tag, a version or a release: the owner decides them.
