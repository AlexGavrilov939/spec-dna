---
status: approved
---
# The skill `verify` asks only for the proof that `next` asks for: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules.

Rule 1 (text): step 1 of the body of the skill `verify` for `standard` and `strict` is: "Run each command of `Proof` in `plan.md` that `spec-dna next <slug>` asks for. Read the whole output of each command. Where `next` marks a command `optional`, read the command first, and do not run a command that acts on a shared environment." The words of the other steps do not change. Step 3 already names each command that the agent did not run.

Rule 2 (lite): the body of the skill for `lite` keeps the bytes of 0.7.1.

Rule 3 (hash): the `h:` hash of the generated file follows from the text. SD502 reports the file in a project whose `skills` has `verify`, until `upgrade` writes it again. A second run of `upgrade` changes nothing.

Rule 4 (golden): the golden files of the harness hold the new text for `standard` and `strict` and the old text for `lite`.

## Interfaces

- None: no interface document describes the skill text, and `docs/harness.md` describes it. The contract that changes is the text and the hash of a generated file.

## Decisions

- [[adr/0006-change-lifecycle]]

## Concerns

- [x] The evals of `verify` measured the old text. Resolved: `verify` has no verdict `on` and is off by default, so 0.9.2 runs no new eval, and `docs/evals.md` says that the verdict comes from the text of 0.7.x.
- [x] SD502 fires in each project with the skill until `upgrade`. Resolved: the notes of the release say it, and `upgrade` writes the file.

## Open questions

- [x] Q12: does the text of `verify` change? Answer: yes, step 1 of `standard` and `strict`.
