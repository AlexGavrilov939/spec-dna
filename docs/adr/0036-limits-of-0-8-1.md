---
status: proposed
---

# 0036. Limits of 0.8.1

## Context and Problem Statement

0.8.1 has 3 limits:

- A stamp binds the bytes of a report to the code tree at the time of the stamp, not to a run. A stamp of an old report makes it read as fresh (#150).
- A binary refuses a tree whose pin differs. With one global binary, a project with several branches in flight must upgrade each branch at once.
- The card and the return states of the harness give 4 fixed state words and one commit rule to each subagent (#153). An agent of the team of a project gets them too.

ADR 0024 has 9 characters of room under the hard budget of 14,000, ADR 0004 has 42, and ADR 0003 is over it. As in ADR 0019 and [ADR 0035](0035-summaries-for-a-source-file.md), this ADR holds the new rules, and these ADRs keep their text. What does a stamp prove, which rules does a tree run, and whose words does a team keep?

## Considered Options

- The stamp: (1) `evidence run`; (2) a ledger of report hashes; (3) the times in the report against the time of the commit.
- The pin: (1) the rules of each patch in the binary; (2) a script that keeps 2 binaries; (3) the binary runs the installed binary of the pin.
- The card: (1) keys for the words and for the agents; (2) a card with no state words; (3) no change.

## Decision Outcome

Option 1 for the stamp, option 3 for the pin, and option 1 for the card. [The design of 0.8.2](../design/0.8.2.md) gives the detail in D102 to D105.

### The stamp

- `spec-dna evidence run -- <program> [<arg>...]` runs the program with no shell. It computes the code tree before and after the run, and it stamps each report that the run wrote. A report of the run is a new file, or a file whose bytes or modification time changed.
- A change of the tree during the run gives no stamp and exit code 1. A program that exits with another code than 0 gives a stamp for each report of the run, and exit code 1. A run that wrote no report gives no stamp and exit code 1.
- A stamp has version 2 and a kind, `run` or `plain`. A stamp of the kind `run` holds the exit code and the command. 0.8.2 reads a stamp of version 1 as `plain`.
- `evidence stamp` stays valid and writes `plain`. It adds the line `reused` on evidence of reuse. One kind of evidence is an earlier stamp of the report that names another tree and holds the same bytes. The report must also be no newer than that stamp. The other is a file of the code tree that is newer than the report. Such a stamp gives SD622, a warning in `standard` and `strict` and off in `lite`. The report still counts.
- A stamp of the kind `run` proves 3 facts. spec-dna started the program on one tree. The tree was the same at the end. A process wrote the report during the run. It does not prove that the program ran the tests, and a stamp has no signature.

### The pin

- A command that reads the pin, except `upgrade`, runs `<versions>/<pin>/bin/spec-dna` when 4 conditions are true. The pin is 3 numbers, of the minor line of the binary, and older. The binary is no tree binary. The variable `SPEC_DNA_DISPATCHED` does not name the binary itself. The file exists.
- `<versions>` is the value of `SPEC_DNA_VERSIONS`, else the data folder of the user. With no such file, and for a newer pin or a pin of another minor line, the command keeps exit code 3 or its warning.
- This binary never runs its own rules on a tree whose pin differs, so no check is weaker. A tree binary keeps the exact pin, so the gap between the commit of the version and the commit of the pin still stops `check`.
- spec-dna does not compute the sum of that file. The install step compares it, as for the binary on `PATH`.

### The card and the return states

- `[harness] return-states` holds the 4 lines of the states in a fixed order of meanings. With no key, the lines are those of 0.8.1. `[]` turns the states off in the skill `execute`, the card, `return-state` and `fix-limit`.
- `[harness] card-agents` lists the agents that get the card and the check of `return-state`. `*` is each agent, and `spec-dna` is each agent whose file the harness writes, and `general-purpose`. With no key, the list is `*`. A new configuration of `init` writes `["spec-dna"]`.
- The commands of the hooks carry the lines and the names as flags, because a hook reads no `spec-dna.toml`. With no key, a command has the bytes of 0.8.1.
- A project has agent files of its own when `.claude/agents/` has a `<name>.md` with a front matter `name` and no harness marker. For such a project, `init` writes `subagent-card = false` and `return-states = []`. `upgrade` adds `return-states = []` when the file has no such key, and `card-agents = ["spec-dna"]` when the file sets `subagent-card = true` and has no such key. It changes no key that the file sets.
- The edit of `upgrade` that SD503 does not count may also add the line `return-states = []`.

### Rejected

- A ledger of report hashes: stamps and reports are ignored files, so a fresh clone has no ledger. A deterministic report has the same bytes after a new run, so a ledger alone gives false findings.
- The times in the report: an edit that is not committed has no commit time, and the line format has no time.
- The rules of each patch in the binary: a patch changes rules, so the binary must keep each earlier rule. A rule that no fixture covers changes in silence. The commands that write must still stop.
- A script that keeps 2 binaries: it needs a POSIX shell for each hook, and it reads TOML in the shell.
- A card with no state words: a project with no team of its own loses the states.

### Consequences

- Good: a job stamps only the reports of its run.
- Good: each work tree runs the rules of its pin, also in a hook, after one more install.
- Good: the team of a project keeps its words and its commit rules.
- Bad: a touch of a code file after the run, with no change of its bytes, gives a false SD622 warning.
- Bad: a second version needs a download and a check of its sum.
- Bad: `upgrade` turns the states off in each project with an agent file of its own, also when its team has no words of its own.
- Neutral: 0.8.1 reads a stamp of version 2 as SD615.

## Amends

ADR 0003, 0004, 0019 and 0024 are accepted and locked, so this ADR does not edit them. When the owner accepts this ADR, these rules apply in place of the named text:

- ADR 0024, "The stamp": a stamp has a kind, `evidence run` writes the kind `run`, and SD622 reports a plain stamp with the line `reused`. "Rejected", the wrapper command: a stamp of an old report is a second gain, also in CI, so the rejection no longer holds.
- ADR 0003, the amendment of 2026-11-13, "Dispatch shim": the binary runs the installed binary of the pin, as above.
- ADR 0004, the amendment of 2026-11-25: "one fixed card", "each subagent" and the 4 states read with `return-states` and `card-agents`. "A file with no key has the effect of off, so `upgrade` changes no project" has one exception: `return-states = []` for a project with agent files of its own.
- ADR 0019, the amendment of 2026-11-19: the edit of `upgrade` may also add the line `return-states = []`.
