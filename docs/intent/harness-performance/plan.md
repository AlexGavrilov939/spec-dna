---
status: approved
---
# A faster agent team for this repository

## Files

- `.claude/settings.json` The switch of the advisor and the effort of the main model.
- `.claude/agents/fallback-advisor.md` The agent goes.
- `.claude/agents/README.md` The description of the team.
- `.claude/agents/ownership.md` The rows that name the advisor.
- `CLAUDE.md` The rule of the team.
- `AGENTS.md` The checks of a change.
- `CONTRIBUTING.md` The same checks, and the note about git on macOS.

## Order

- [x] t1: Remove the advisor from the settings and from the roster, and give `claude-sonnet-5-6` the effort `high`. Files: `.claude/settings.json`, `.claude/agents/fallback-advisor.md`. Verify: `python3 -m json.tool .claude/settings.json`, and a new session in the branch started with `--advisor fable` has no advisor.
- [x] t2: Write the rule of the team: no advisor, the lookup of a path with `grep`, and the rule for waiting. Files: `CLAUDE.md`, `.claude/agents/README.md`, `.claude/agents/ownership.md`. Verify: `pre-commit run --files CLAUDE.md .claude/agents/README.md .claude/agents/ownership.md`, and `ls .claude/agents` shows the 14 agents of the roster.
- [x] t3: Ask for the tests of the change during the work and for the full checks one time before a pull request, and add the note about git on macOS. Files: `AGENTS.md`, `CONTRIBUTING.md`. Verify: `spec-dna check --base origin/master`.

## Risks

- A session reads the team files from the checkout that starts it. The change has no effect until that checkout is at the merge commit.
- The team loses the second opinion at a decision point. ADR 0004 records no gain from the advisor, and Claude Code turns the advisor off on 2027-01-05.
- A local commit can exist while the full suite fails. The git hook, the run before the pull request and CI stay.
- `init` still writes an advisor role for a consumer project. That is a change of the product, and this change does not make it.

## Proof

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in the branch. `pre-commit run --all-files` passes. `spec-dna check --base origin/master` gives 0 new errors and 0 new warnings. A new session in the checkout of the merge commit reports no advisor and the effort `high`.
