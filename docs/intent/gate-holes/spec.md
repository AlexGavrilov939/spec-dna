---
status: approved
---
# Two holes of the gate: a failed bound case, and a finding that a change of `spec-dna.toml` causes: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. It changes 2 rules of the gate:

Rule 1: SD624 `requirement-failed`. An active requirement has a full `covers:` tag and no `verified-by`, and a test case that binds to the tag failed (the reason that SD616 names today as "a failed case", also a failed case of the same name in a second class). The finding is SD624, and it replaces SD616 for that tag. It runs with `--reports` and at step 5 of `finish`, with the code group `reports`. It is off in `lite`, and an error in `standard` and `strict`. It is not a state code. With `--all`, or with no base, it reports for each such requirement. In the diff mode it reports only where the requirement itself is added or changed against the base, or becomes eligible (its document turns active, or it loses its `verified-by`), or where the diff touches the file of a failed case or the file that holds the tag, or where a change of `spec-dna.toml` raises it, turns the reports on, or changes the report or test files that it reads. An edit of the requirement document that leaves the text of the requirement as it is does not touch it. `finish` applies the same rule at step 5. A skipped case, a shared set and each reason of a tag with no bound case stay SD616. `[rules] SD624` and the group `reports` change its severity. A requirement with no bound case stays a warning in `standard`.
Rule 2: The base with its own configuration. When `spec-dna.toml` has a change against the base, and the value of `spec-dna` (the pin) is the same in both, `check --base`, `check --staged` and the hook diagnose the base with the configuration of the base, and the base documents with its layers. A finding that only the head configuration causes has no fingerprint in the base, so it is new. When the pin differs, the head configuration reads the base, as before, so a finding that an upgrade makes is not new ([ADR 0009](../../adr/0009-upgrade-from-0-5.md)). When the base is read with its own configuration, a head error whose fingerprint the base has only as a warning or an info is new, so a change of `[rules]` or `profile` that raises a severity does not pass the hook while `check --all` fails. This holds for SD624, for a state code, which is otherwise never new, and for the checks beside the documents (the adapters, the harness, the approvers, the evals and the skills). A change that turns the reports on, or changes the files of the reports or of the tests, makes each finding of a report code new. If the configuration of the base does not parse, the head configuration reads the base, as before, and `check` prints a note that says so.

## Interfaces

- None: no interface document describes `check`. `docs/diagnostics.md` and `docs/profiles.md` give the codes and the gate.

## Decisions

- [[adr/0001-information-model]]
- [[adr/0034-the-identity-of-a-test-case]]

## Concerns

- [x] ADR 0034 says "No new code, reason or field" for the identity of a case. The owner gave the word for the amendment that item A needs. The amendment is dated, and it names SD624 only. Resolved by the plan: task t5.
- [x] ADR 0001 gives the fingerprint of the gate and does not name the configuration of the base. The owner gave the word for the amendment that item B needs. Resolved by the plan: task t5.
- [x] SD624 is new in each diff run, because the base has no report. Without the filter by the touched files, an unrelated commit would stop on a failed test of another area. Resolved by the plan: a test shows that a commit that touches none of the 3 gives no SD624.
- [x] An upgrade changes `spec-dna.toml` and must pass the gate. Resolved by the plan: the pin test keeps the head configuration, and the upgrade proof of the release runs on a 0.8.1 fixture project.

## Open questions

- [x] None. The prompt of the owner gives the rules of A and B.
