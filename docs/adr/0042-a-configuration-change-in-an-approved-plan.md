---
status: proposed
---

# 0042. A configuration change in an approved plan

## Context and Problem Statement

This ADR applies only if the owner answers Q15 of [the design of 0.9.0](../design/0.9.0.md) with (b). The design recommends (a): the reports guide gives a recipe of 2 pull requests, and the owner rejects this ADR.

[ADR 0001](0001-information-model.md), "Configuration changes": "A change that edits `spec-dna.toml` together with documents or code is an error (SD503). A configuration change is a change of its own, by the owner." SD503 has 2 exceptions: the pin line in a tree binary, and the edit of `upgrade`.

A project that turns on `[evidence] reports` needs the key, the `covers:` tags and the seam that writes the reports. With SD503, the key goes in a pull request of its own. The tags and the seam, which make the check of the reports pass, go in another one (finding C of the owner). The change that needs the key has a plan, and the plan can name `spec-dna.toml`.

The agent approves a `routine` plan, and the owner approves a `higher-risk` plan ([ADR 0006](0006-change-lifecycle.md), "Who approves"). SD910 needs an approved plan for each path of `Files`. But a plan names the path `spec-dna.toml`, not its keys. The same edit can change the keys that the gate reads:

- `check --base` reads the base with its own configuration when `spec-dna.toml` changes and the pin does not.
- `finish` step 5 reads only the configuration of the head. Limit 7 of `docs/test-report.md` is safe only because a change of `spec-dna.toml` is in a pull request of its own.
- SD910 reads `approval`, `approvers`, `gate` and `[rules]` from the head. So the same edit can weaken SD910, SD917 or SD624, or add an approver, for the rest of the diff. spec-dna does not check who approves.

Can `spec-dna.toml` change in the same pull request as the change that needs it, and stay a change by the owner? If yes, which rules keep the gate of that pull request safe?

ADR 0001 is over the hard budget of 14,000 characters, so this ADR holds the rule. The design gives the detail in D131.

## Considered Options

1. No exception: a recipe of 2 pull requests in the docs.
2. An exception for a plan that names `spec-dna.toml`, in each class.
3. An exception for an approved plan of a `higher-risk` change that names `spec-dna.toml`, with the keys of the gate read as the stricter of the head and the base.

## Decision Outcome

Option 3, only with the answer (b) to Q15.

- The exception. SD503 does not count `spec-dna.toml` when a change of the diff has these 3 facts:
  - its class is `higher-risk`;
  - its plan is `approved`;
  - an item of its `Files` is exactly `spec-dna.toml`.
- SD910 needs the approval of the plan before the edit of `spec-dna.toml`, as for each path of `Files`.
- The exception needs 4 more rules:
  - Rule 1, the stricter keys. For such a diff, `check` and `finish` read each key of the gate as the stricter of the head and the base, as SD941 reads `approval`. These keys are `[change] policy`, `approval`, `approvers` (the list of the base only), `gate`, `[rules]`, `acceptance-for`, `high-risk-paths`, `high-risk-layers`, `watch-paths`, `large-change` and `profile`. A head with `policy = "none"` would turn off each code of the group `changes`. When a later version adds a key that the gate reads, that key joins this list.
  - Rule 2, the class. The class is `higher-risk` in the head, in the base and in each commit of the branch that has the intent. For a change that the branch adds, the base has no intent, so the head and the commits of the branch decide. A branch thus cannot raise the class for this rule and lower it later.
  - Rule 3, `finish` step 5. It compares the configuration of the base and of the head, as `check --base` does.
  - Rule 4, limit 7. Limit 7 of `docs/test-report.md` gets a new text.
- Each other case keeps SD503: a `routine` change, a draft plan, a glob or folder item of `Files`, or a diff with no change.
- The 2 exceptions of ADR 0013 and ADR 0019 stay.

### Rejected

- Option 1, for (b): the key and the work that needs it stay apart. One pull request turns the reports on with no tags, or the tags come first with no reports to read them. With (a), the owner takes this option and rejects this ADR.
- Option 2: the agent approves a `routine` plan, so the configuration change would not be by the owner.
- Option 3 without the stricter keys: the edit could weaken the gate that checks the same diff.

### Consequences

- Good: a project turns on the reports in the change that adds the tags and the seam.
- Good: the owner approves each such configuration change in the plan, and the edit cannot weaken the gate of its own diff.
- Bad: SD503 gets a third exception, and its rule reads the class and the plan, not the paths only.
- Bad: the gate reads a list of keys as the stricter of 2 configurations. When a later version adds a key that the gate reads, that key must join the list.
- Bad: a pull request can now hold a configuration change and code, so its review must read both.
- Neutral: the adapter skill keeps the sentence "Do not edit `spec-dna.toml`", so a person makes the edit, and no skill text changes.

## Amends

ADR 0001 is accepted and locked, so this ADR does not edit it. When the owner accepts this ADR, this rule applies in place of the named text:

- ADR 0001, the amendment of 2026-11-11 "hygiene functions (0.3.0)", item "Configuration changes". A change that edits `spec-dna.toml` together with documents or code is no error in one case. The approved plan of a `higher-risk` change of the diff names `spec-dna.toml` in `Files`. The keys of the gate then read as the stricter of the head and the base.

## Amendments
