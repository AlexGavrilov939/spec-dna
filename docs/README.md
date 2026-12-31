# spec-dna documentation

This page lets you find each page of the documentation. It has 4 parts: start, do a task, understand, and look up. The [README](../README.md) gives the short overview.

## Start

- [Install](install.md): install the binary on any platform, verify it, update it and remove it.
- [Quickstart: your first change](quickstart.md): 1 change from the intent to `finish`, with each file typed by you.
- [Adopt in an existing repository](guides/existing-repo.md): `init` on the current folders, the baseline, `adopt` for the binding rules and the gate.
- [Examples](../examples/README.md): scripts that run spec-dna in a scratch repository, with their real output.

## Guides

- [Work with a coding agent](guides/agent.md): what the agent does at each step of a change.
- [Write and find documents](guides/documents.md): write a requirement or a decision, link a test, find what applies to a file.
- [Approve a change](guides/approve.md): `approve`, the approval commit and the approval rule.
- [One change from start to finish](guides/change.md): the classes, the spec, the plan, deviations and `finish`.
- [Test reports: make a test the proof](guides/test-reports.md): turn the reports on in 2 pull requests.
- [Accept a change](guides/acceptance.md): the acceptance record of a second agent.
- [Move and split documents](guides/move.md): rename, move and split with no broken reference.
- [The gate in CI](guides/ci.md): the job, the checks with no change process and the pin.
- [The system model](guides/system-model.md): keep the architecture in a LikeC4 model that `check` and `context` read.
- [Upgrade spec-dna](guides/upgrade.md): move to a new version, and keep 2 versions.
- [The first summary of a project](guides/first-summary.md): the layer, then the area folder and the summary.
- [Troubleshooting](troubleshooting.md): the cause and the fix of the frequent stops.
- [Upgrade from 0.5 to 0.6](guides/upgrade-0.5.md): the renames and the first pull request.
- [Upgrade from 0.6 to 0.7](guides/upgrade-0.6.md): the new skill names and the new checks.

## Concepts

- [Layout and pyramid](concepts.md): where documents live, ids, layers, context and agents.
- [The change process](lifecycle.md): the classes, the approvals, and what stands over each stage.
- [The gate, and why it has no model](gate.md): what `check` finds and what it does not catch.
- [Profiles: how strict the gate is](strictness.md): `lite`, `standard` and `strict`.
- [What the gate stops](../examples/gate/README.md): 6 cases with their real output.
- [Compared with other tools](comparison.md): Spec Kit, OpenSpec and Superpowers, with the sources.
- [Evidence](evidence.md): the experiments and their limits.

## Reference

- [Commands](commands.md): each command, its options and the exit codes.
- [Configuration](config.md): each key of `spec-dna.toml`.
- [Diagnostics](diagnostics.md): each diagnostic code and its fix.
- [Glossary](glossary.md): each term and its meaning.
- [Document types](types.md): the types, their places, statuses and templates.
- [Profiles](profiles.md): the severity of each code in each profile.
- [init](init.md): what `init` detects and asks.
- [Test reports](test-report.md): the bind of a `covers:` tag to a test case, the stamp, the report formats and the proof levels.
- [Agents](agents.md): how spec-dna works with each coding agent.
- [Claude Code harness](harness.md): the roles, skills, hooks and `REVIEW.md`.
- [Evals](evals.md): the eval files, `eval run`, its cost limits and the CI job.
- [Transcripts](transcript.md): the token and read counts of agent sessions.
- [Demo project](demo.md): a replay on a small project, and 4 agent stages.

## Project

- [Decisions](adr/): the ADRs of the project.
- [Internal material](dev/README.md): the design of each version, the measurement pages and the research notes. A user of the tool does not need it.
- [Release notes](releases/README.md): one page for each release, with the long notes.
- [Changelog](../CHANGELOG.md), [Contributing](../CONTRIBUTING.md), [Security](../SECURITY.md).
