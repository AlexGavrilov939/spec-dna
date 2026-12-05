---
status: approved
---
# 0.9.0 design

## Delta

None. This change adds, changes or removes no requirement. The documents that it adds are the design page and the new ADRs.

## Interfaces

None. This change adds no code. The design proposes interfaces of `spec-dna` for the build. The design page gives each one, and each interface is a change of its own in the build, with its own spec.

Files: the vendor-neutral form of the skills and of the agent instructions, and the files of a Claude Code plugin that carries the skills of the project and its hooks. The design page says which agents and hooks the plugin does not carry.

Commands: `classify`, and, if the pilot passes, `audit`.

Output: the proposed class in `next`, in `status` and in `check`, and the findings of `audit` in `status` and in `stats`.

## Decisions

The new ADRs of this change start at 0038. Each has the status `proposed`. The design page lists them. The owner accepts them.

## Concerns

None. The design rests on the pages of the vendors of the agents, and a page can change before the build starts. The design page names each source and its date, and the section "Evidence" says which facts a live test must still confirm (Q7). The pilot of the audit has a small sample: decision D124 states its limits and the rule of its verdict.

## Open questions

None. The questions for the owner are in the section "Open questions" of the design page. Task t7 of the plan tracks the answers.
