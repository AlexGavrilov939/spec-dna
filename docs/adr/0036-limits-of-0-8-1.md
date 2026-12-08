---
status: accepted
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
- The edit of `upgrade` that SD503 does not count may also add the line `return-states = []` or the line `card-agents = ["spec-dna"]`.

### Rejected

- A ledger of report hashes: stamps and reports are ignored files, so a fresh clone has no ledger. A deterministic report has the same bytes after a new run, so a ledger alone gives false findings.
- The times in the report: an edit that is not committed has no commit time, and the line format has no time.
- The rules of each patch in the binary: a patch changes rules, so the binary must keep each earlier rule. A rule that no fixture covers changes in silence. The commands that write must still stop.
- A script that keeps 2 binaries: it needs a POSIX shell for each hook, and it reads TOML in the shell.

### Consequences

- Good: each work tree runs the rules of its pin, also in a hook, after one more install.
- Good: the team of a project keeps its words and its commit rules.
- Bad: a touch of a code file after the run, with no change of its bytes, gives a false SD622 warning.
- Bad: a second version needs a download and a check of its sum.
- Bad: `upgrade` turns the states off in each project with an agent file of its own, also when its team has no words of its own.

## Amends

ADR 0003, 0004, 0019 and 0024 are accepted and locked, so this ADR does not edit them. When the owner accepts this ADR, these rules apply in place of the named text:

- ADR 0024, "The stamp": a stamp has a kind, `evidence run` writes the kind `run`, and SD622 reports a plain stamp with the line `reused`. "Rejected", the wrapper command: a stamp of an old report is a second gain, also in CI, so the rejection no longer holds.
- ADR 0003, the amendment of 2026-11-13, "Dispatch shim": the binary runs the installed binary of the pin, as above.
- ADR 0004, the amendment of 2026-11-25: "one fixed card", "each subagent" and the 4 states read with `return-states` and `card-agents`. "A file with no key has the effect of off, so `upgrade` changes no project" has one exception: `return-states = []` and `card-agents = ["spec-dna"]` for a project with agent files of its own.
- ADR 0019, the amendment of 2026-11-19: the edit of `upgrade` may also add the line `return-states = []` or the line `card-agents = ["spec-dna"]`.

## Amendments

### 2026-12-07: the binary of each older pin from 0.8.0

Status: accepted by the owner on 2026-12-07, in the order of the release of 0.9.0.

A real project (trial A) found that the rule of the minor line stops the mechanism before 1.0. Each release before 1.0 starts a new minor line. Thus the binary of 0.9.0 refuses a tree that pins 0.8.2, also when the binary of 0.8.2 is installed, and a project with several branches in flight must move each branch at once. These rules apply in place of the named text:

- The condition. In the first bullet of "The pin", "of the minor line of the binary, and older" becomes "0.8.0 or later, and older than the binary". The other 3 conditions stay. In the second bullet, "a pin of another minor line" becomes "a pin before 0.8.0", and "exit code 3 or its warning" follows the bullet on `status` and `next` below. Thus the binary of 0.9.0 runs the installed binary of 0.8.0, 0.8.1 or 0.8.2, and a binary of 1.x runs the binary of an older pin of 0.x from 0.8.0. A pin before 0.8.0 runs no other binary. 0.8.0 is the floor that the owner set, and the checks of the list below start at it.
- The commands do not change. `init`, `import` and each read command run the binary of the pin, as before. `upgrade` runs no other binary, because it moves the pin to this binary. `hook`, `outline`, `skill show` and `eval records` read no pin.
- `status` and `next`. When they run no binary of the pin, and the pin differs from the binary, they stop with exit code 3 and the message of a different pin, as `check` and `classify` do. This replaces Q17 (a) of [the design of 0.9.0](../design/0.9.0.md) (D134) for these 2 commands. In ADR 0040, "the pin rule of the read commands" of `classify` is this rule. The other read commands keep the warning of D134.
- The message. For a pin from 0.8.0 that is older than the binary, the message of exit code 3 names the install as `<versions>/<pin>/bin/spec-dna`: the download with its sum, or `cargo install` with `--root "<versions>/<pin>"`. It names no command that writes the binary on `PATH`, such as `cargo install --force`. The text is the same when the file exists and does not run, for a tree binary or for the guard of the loop. This replaces the line "Or install it in" of D104 of [the design of 0.8.2](../design/0.8.2.md), and the bullet "Pin mismatch" of the ADR 0003 amendment of 2026-11-13 for such a pin. A newer pin, a pin before 0.8.0 and a pin that is not 3 numbers keep the message of 0.8.2. The anchor `docs/quickstart.md#keep-2-versions` stays, because the message of 0.8.2 names it.
- The guard of the loop and the tree binary do not change. Each binary that runs the binary of one pin starts the same file, and that file has the version of the pin, so it runs no other binary. A binary of 0.8.0 or 0.8.1 has no dispatch, so it does not read the variable. A binary of 0.8.2 runs no other binary for its own pin. A wrong binary in the folder runs no third binary. It gives the result of a different pin by its own rules: exit code 3 for a gate, and for a read the warning of its version. The install step compares the sum, so the folder holds the binary of its name.

A later release must keep these contracts with each release from 0.8.0, because the binary of the pin is an older release:

1. The folder: `<versions>/<version>/bin/spec-dna`, or `spec-dna.exe` on Windows, and the order `SPEC_DNA_VERSIONS`, `XDG_DATA_HOME`, `HOME`, or `LOCALAPPDATA` on Windows. A relative value gives no folder.
2. The variable `SPEC_DNA_DISPATCHED`: the canonical path of the file that runs.
3. The line on stderr before the run: `spec-dna: spec-dna.toml pins <pin>, and this binary is <version>; it runs <path>`.
4. The exit code: the command returns the exit code of the binary of the pin. The codes 0 to 5 keep the meaning that they have in 0.8.0. The dispatch itself gives only 3 and 4.
5. The arguments: this binary reads the arguments by its own rules before the dispatch. Thus a later release accepts each command and option of 0.8.0 and later. A command or option that the binary of the pin does not know gives its usage error, exit code 2, for example `classify` on a pin before 0.9.0.
6. The output and the `--json` text are those of the binary of the pin.
7. The hooks: `spec-dna hook` reads no pin, so it runs the binary on `PATH` for each tree. A later release keeps each hook name and flag that `init` from 0.8.0 writes. A hook name that it does not know does nothing and exits with 0.

The evidence of 2026-12-07: the parser of 0.9.0 has each option of the parser of 0.8.0, by a compare of the source at the 2 tags. The help of 0.9.0 lists each command and option of the binaries of 0.8.1 and 0.8.2, and it adds `classify`. No binary of 0.8.0 ran.

Consequences:

- Good: each branch keeps the rules of its pin across minor lines, after one install for each version.
- Good: on a tree with another pin, `check`, `classify`, `status` and `next` give one behaviour: the rules of the pin, or exit code 3.
- Bad: with no binary of the pin, `status` and `next` give no answer until an install or an upgrade, also in `lite`. A person with an older binary on a branch with a newer pin also loses them.
- Bad: each later release keeps the 7 contracts above. A break needs a new floor in an amendment.

### 2026-12-08: `evidence run` with no key `reports`

Status: accepted by the owner on 2026-12-08, in chat, for 0.9.1.

A real project had a build target that called `evidence run` while `[evidence] reports` was empty. The command ended with code 3 before the program started, so the build failed.

- With an absent or empty `[evidence] reports`, steps 2 to 7 of D102 of [the design of 0.8.2](../design/0.8.2.md) do not apply, and neither does the sentence of "The stamp" about a run that wrote no report. `evidence run` runs the program, stamps nothing, warns, and ends with the exit code of the program. A signal that ends the program gives 1, and a program that cannot start gives 4.
- `evidence stamp` does not change: with no key it ends with code 3.
- Contract 4 of the amendment of 2026-12-07: in this one case, the codes 0 to 5 are the codes of the program.

Consequences: a wrapper keeps the result of its tests before the key is set. A project that never sets the key gets no stamp, and only the warning tells it.
