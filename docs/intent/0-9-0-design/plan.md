---
status: approved
---
# 0.9.0 design

## Files

- `docs/design/0.9.0.md` The design page.
- `docs/adr/` The new ADRs, with the status `proposed`.
- `docs/intent/0-9-0-design/` This change.

## Order

- [ ] t1: Collect the facts: the standards and the plugin format from the current public docs, the history of the classes of this repository, and the defects for the pilot. Files: `docs/design/0.9.0.md`. Verify: the design page names each source with its date.
- [ ] t2: Write the design page and the ADRs with `architect`. Files: `docs/design/0.9.0.md`, `docs/adr/`. Verify: each ADR has at most 14,000 characters, and the status `proposed`.
- [ ] t3: Add the overview, the open questions with a recommended answer, and the slice plan. Files: `docs/design/0.9.0.md`. Verify: the design page lists each slice with its tests, its estimate in sessions and its eval budget, and the split into parts.
- [ ] t4: Review the whole design with the advisor, then run `checker` on each mechanism on paper, apply the fixes, and run a third pass of `checker`. Files: `docs/design/0.9.0.md`, `docs/adr/`. Verify: the report of the third pass has no open blocker.
- [ ] t5: Check the language of the new text with `docs-editor`. Files: `docs/design/0.9.0.md`, `docs/adr/`. Verify: `pre-commit run --all-files` passes.
- [ ] t6: Write the report in Russian on the Desktop, and the archive. Files: none. Verify: `~/Desktop/spec-dna-0.9.0-design.md` has at most 2 pages, and `git archive` wrote the zip.
- [ ] t7: The owner reads the design and answers the questions. Files: none. Verify: the owner gave the answers.

## Risks

- The estimate of the build comes from earlier versions. The error of the estimate can be 50%.
- The numbers of cost are estimates. The slices measure them.
- The design has no code, so a case that the design does not cover can appear in the build.

## Proof

`spec-dna check` reports no error. The owner does the steps after the review: the owner accepts the ADRs, and a later pull request runs `spec-dna finish 0-9-0-design`.
