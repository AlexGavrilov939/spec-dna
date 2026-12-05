---
status: approved
---
# 0.9.0 design

## Files

- `docs/design/0.9.0.md` The design page.
- `docs/adr/0038-the-neutral-form-of-skills-and-instructions.md` ADR 0038.
- `docs/adr/0039-a-claude-code-plugin-as-a-second-install-path.md` ADR 0039.
- `docs/adr/0040-the-class-floor-and-classify.md` ADR 0040.
- `docs/adr/0041-a-semantic-audit-through-the-agent.md` ADR 0041.
- `docs/adr/0042-a-configuration-change-in-an-approved-plan.md` ADR 0042.
- `docs/adr/0043-the-command-audit.md` ADR 0043.
- `docs/README.md` The line of the design page.
- `docs/intent/0-9-0-design/` This change.

## Order

- [x] t1: Collect the facts: the standards and the plugin format from the current public docs, the history of the classes of this repository, and the defects for the pilot. Files: `docs/design/0.9.0.md`. Verify: the design page names each source with its date.
- [x] t2: Write the design page and the ADRs with `architect`. Files: `docs/design/0.9.0.md`, `docs/adr/0038-the-neutral-form-of-skills-and-instructions.md`, `docs/adr/0039-a-claude-code-plugin-as-a-second-install-path.md`. Verify: each ADR has at most 14,000 characters, and the status `proposed`.
- [x] t3: Add the overview, the open questions with a recommended answer, and the slice plan. Files: `docs/design/0.9.0.md`, `docs/adr/0040-the-class-floor-and-classify.md`, `docs/adr/0041-a-semantic-audit-through-the-agent.md`. Verify: the design page lists each slice with its tests, its estimate in sessions and its eval budget, and the split into parts.
- [x] t4: Review the whole design with the advisor, then run `checker` on each mechanism on paper, apply the fixes, and run a third pass of `checker`. Files: `docs/design/0.9.0.md`, `docs/adr/0042-a-configuration-change-in-an-approved-plan.md`, `docs/adr/0043-the-command-audit.md`. Verify: the report of the third pass has no open blocker.
- [x] t5: Check the language of the new text with `docs-editor`, and add the line of the design page to the docs map. Files: `docs/design/0.9.0.md`, `docs/README.md`. Verify: `pre-commit run --all-files` passes.
- [x] t6: Write the report in Russian on the Desktop, and the archive. Files: none. Verify: `~/Desktop/spec-dna-0.9.0-design.md` has at most 2 pages, and `git archive` wrote the zip.
- [x] t7: The owner reads the design and answers the questions. Files: none. Verify: the owner gave the answers.

## Risks

- The estimate of the build comes from earlier versions. The error of the estimate can be 50%.
- The numbers of cost are estimates. The slices measure them.
- The design has no code, so a case that the design does not cover can appear in the build.

## Proof

`spec-dna check` reports no error, also with `--base v0.8.2`. The owner does the steps after the review. First, the owner accepts the ADRs and sets the statuses of the artifacts. Then a later pull request runs `spec-dna finish 0-9-0-design`. The change is `higher-risk`, so that pull request needs an acceptance record first, and its approvals come from the base (SD910).
