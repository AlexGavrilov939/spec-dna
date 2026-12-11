---
status: accepted
class: higher-risk
---
# SD205 reports a document in force that ends with no way of its type

## Intent

An accepted decision, an active requirement document or a rule can leave force in 2 pull requests: `was-type`, a new `type`, a move to a layer that does not keep it, the status `retired`, or a deleted requirement. `check` reports nothing for a decision, and at most a warning for a requirement (issue 257). After this change, a new code SD205 reports each document in force, and each of its requirements, that ends with no way of its type, and `was-type` lifts SD202 only for a `research` document. A change of type is always SD205. SD205 is an error in `standard` and `strict`, and a warning in `lite`. A pull request that changes only `spec-dna.toml` gets SD205 for each document that it takes out.

The class is `higher-risk`: the change adds a diagnostic code and makes the exemption of SD202 narrower. The design is [the design of 0.9.3](../../dev/0.9.3.md), decisions D149 to D154. The amendments of ADR 0001 and ADR 0009 of 2026-12-11 hold the rules.

## Why now

The probes of 0.9.3 found 13 routes that 0.9.2 does not stop in `standard`. In one of them, a decision gets a new outcome in 2 pull requests, with no diagnostic in any profile.

## Out of scope

- A pull request that changes only `spec-dna.toml` and turns a code off or sets `profile = "lite"` (the limits of item 1 of the design).
- A change folder that leaves the tree without `finish`. The change `folder-without-finish` does it.
