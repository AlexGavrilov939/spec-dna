---
status: approved
---
# 0.9.0 design

## Delta

None. This change adds, changes or removes no requirement. The documents that it adds are the design page and the new ADRs.

## Interfaces

None. This change adds no code. The design proposes interfaces of `spec-dna` for the build. The design page gives each one, and each interface is a change of its own in the build, with its own spec.

Files: the vendor-neutral form of the skills and of the agent instructions, and the plugin files that carry the same skills, agents and hooks.

Commands: `classify`, and, if the pilot passes, `audit`.

Output: the proposed class in `next`, in `status` and in `check`, and the findings of `audit` in `status` and in `stats`.

## Decisions

The new ADRs of this change start at 0038. Each has the status `proposed`. The design page lists them. The owner accepts them.

## Concerns

- [ ] The design rests on the pages of the vendors of the agents. A page can change before the build starts. The design page names each source and its date, and the build checks the sources again.
- [ ] The pilot of the audit has a small sample. The design states its limits and the rule of its verdict before any run.

## Open questions

- [ ] Answer the questions of the design page. The owner answers them before the build of the slice that each question blocks.
