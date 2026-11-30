---
status: accepted
class: routine
---
# Release candidate 0.8.2

## Intent

Make the release candidate of spec-dna 0.8.2 on `master`, with no tag. The version is 0.8.2 in `Cargo.toml`, `Cargo.lock` and the pin of `spec-dna.toml`. The CHANGELOG has a section 0.8.2 with the upgrade notes from 0.8.1, and `README.md` names the new version in its install line. The candidate holds the 11 items of the order for 0.8.2. `upgrade` of the candidate is proven on a fixture project of 0.8.1 and on this repository. The paired benchmark against v0.8.1 stays within 1.10. A last `checker` review reads the whole diff since v0.8.1. The owner decides the tag after the report.

## Why now

The items of 0.8.2 are merged. The owner asked for a candidate, a report and a stop before the tag.

## Out of scope

- A tag, a release, a new binary on a public page and a paid eval: the owner decides them.
- A code change. A defect that the proofs find goes back as its own change, and this release waits.
- A change of the date of the CHANGELOG section. The section has the date of the candidate, 2026-11-30. If the tag waits for another day, the owner changes the date with the tag.
