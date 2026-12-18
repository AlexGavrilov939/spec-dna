# spec-dna documentation

This page lists each page of the documentation. The [README](../README.md) gives the short overview. Each page has one kind: it teaches, it explains, it gives the steps of a task, or it gives the reference.

## Start

- [Install](install.md): the install script, `cargo binstall`, the steps by hand and the check of a release.
- [Quickstart](quickstart.md): install, the first run of `init`, daily use, the CI job, upgrade and uninstall.
- [Demo](demo.md): the steps of the quickstart on a small example project.
- [Examples](../examples/README.md): 3 scripts that run spec-dna in a scratch repository, with their real output.
- [Troubleshooting](troubleshooting.md): the cause and the fix of the frequent stops of a new user.

## Concepts

- [Concepts](concepts.md): how spec-dna works. Types, ids, layers, the gate and its limits, the change lifecycle, context and the harness.
- [The lifecycle](lifecycle.md): the skills, commands, codes and hooks of each stage of a change.
- [Glossary](glossary.md): each term and its meaning.

## Guides

- [One change from start to finish](guides/change.md): the intent, the spec, the plan, the code and `finish`.
- [Adopt spec-dna in an existing repository](guides/existing-repo.md): `init` on the current folders, the baseline, `adopt` for the binding rules and the gate.
- [Turn test reports on](guides/test-reports.md): the order of the steps, from the tags to the key.
- [The first summary of a project](guides/first-summary.md): the layer in one pull request, then the area folder and the summary in the next.
- [Upgrade from 0.5 to 0.6](guides/upgrade-0.5.md): the renames, `spec-dna upgrade` and the first pull request.
- [Upgrade from 0.6 to 0.7](guides/upgrade-0.6.md): the new skill names, the pull request of the pin, the parts of 0.7.0 and the new checks.

## Reference

- [Commands](commands.md): each command, its options and the exit codes.
- [Configuration](config.md): each key of `spec-dna.toml`.
- [Document types](types.md): the types, their places, statuses and templates.
- [Diagnostics](diagnostics.md): each diagnostic code and its fix.
- [Profiles](profiles.md): the severity of each code in each profile.
- [Test reports](test-report.md): the bind of a `covers:` tag to a test case, the code tree and the stamp, the setup of a hook, the report formats and the proof levels.
- [init](init.md): what `init` detects and asks.
- [Agents](agents.md): how spec-dna works with each coding agent, what each adapter adds, and what each agent gets.
- [Claude Code harness](harness.md): the roles, skills, hooks and `REVIEW.md` of the Claude Code adapter.
- [Evals](evals.md): the eval files, `eval run`, its cost limits and the CI job.
- [Transcripts](transcript.md): the token and read counts of agent sessions.

## Project

- [Evidence](evidence.md): the experiments and their limits.
- [Comparison](comparison.md): spec-dna, Spec Kit, OpenSpec and Superpowers, with the sources.
- [Decisions](adr/): the ADRs of the project.
- [Internal material](dev/README.md): the design of each version, the measurement pages and the research notes. A user of the tool does not need it.
- [Release notes](releases/README.md): one page for each release, with the long notes.
- [Changelog](../CHANGELOG.md), [Contributing](../CONTRIBUTING.md), [Security](../SECURITY.md).
