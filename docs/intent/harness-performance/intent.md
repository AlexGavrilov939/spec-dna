---
status: accepted
class: routine
---
# A faster agent team for this repository

## Intent

An agent session of this repository does the same work in less time and with fewer tokens. The change is in the team files and the conventions only. It changes no code of the tool and no generated file of a consumer project.

- The team has no advisor. `.claude/settings.json` has no `advisorModel`, and it sets `CLAUDE_CODE_DISABLE_ADVISOR_TOOL`. The agent `fallback-advisor` goes.
- An agent starts a long command in the background and continues at its notification. It does not wait with `sleep`.
- An agent runs the tests of its change while it works. It runs the full checks one time, before the pull request.
- The main session finds the responsible agent of a path with `grep` in the path table of `ownership.md`. It does not read the full file for this.
- `CONTRIBUTING.md` tells a macOS user to put a real git first in `PATH`.

## Why now

The transcripts of the sessions of 2026-12-10 to 2026-12-27 give these counts (10 main sessions and 158 runs of a subagent).

- The advisor had 351 calls. The 285 calls with a timed result took 144 seconds on average. The advisor was 38% of the list price, and 80% of the calls came from subagents. The amendment of 2026-11-24 of ADR 0004 already records no gain at 1.49 times the cost on all runs, and the result `inconclusive` by the rule of ADR 0033. Claude Code turns the advisor off on 2027-01-05.
- The main sessions ran `sleep` and then looked at a log 171 times, for 15.4 hours in total. A part of that time is the work that they waited for. Each look is a request with the full context.
- `git commit` ran `pre-commit` on the staged files, and the sessions ran `pre-commit run` by hand 281 more times.
- On macOS, `/usr/bin/git` finds the real git again at each call. On a loaded machine, this step added about 35 milliseconds to a call. With the real git first in `PATH`, 16 test binaries ran in 221 seconds in place of 357 seconds, in an interleaved comparison.
- The hooks of the user settings took less than 1% of the time. They stay.

## Out of scope

- The harness that `init` writes for a consumer project. The role `advisor`, the key of `[harness]` and the file `fallback-advisor.md` of a consumer project do not change. The end of the advisor in Claude Code needs a change of its own.
- A change of `checker`, `acceptor` or a gate. The reports of `checker` in the same sessions name real defects, so the review stays.
- A change of the test code, a new tool or a new dependency.
- The settings and the plugins of a user, and the checkout that starts the sessions of a user.
