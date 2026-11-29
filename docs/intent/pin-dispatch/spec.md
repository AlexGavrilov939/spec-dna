---
status: approved
---
# A command on a tree with an older pin runs the binary of the pin: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. It adds one behavior of each command that reads the pin, except `upgrade`: on a tree whose pin has the first 2 numbers of the binary and a lower third number, the command runs the file `<versions>/<pin>/bin/spec-dna` when it exists. It adds the variable `SPEC_DNA_VERSIONS`, which the person sets, and the variable `SPEC_DNA_DISPATCHED`, which spec-dna sets. It adds one line on stderr and one line to the message of exit code 3. It adds no code, no key and no exit code. [ADR 0036](../../adr/0036-limits-of-0-8-1.md) holds the rules.

## Interfaces

- None: no interface document describes the pin. `docs/quickstart.md` (the section "Keep 2 versions"), `docs/commands.md`, `docs/config.md` and `docs/troubleshooting.md` describe it as reference pages.

## Decisions

- [[adr/0003-distribution]]
- [[adr/0036-limits-of-0-8-1]]

## Concerns

- [x] A repository must not choose the file that runs. Resolved by the plan: it holds when the folder comes from `SPEC_DNA_VERSIONS` or the data folder of the person only, and the pin must be 3 numbers.
- [x] A loop of binaries. Resolved by the plan: it holds when a binary that sees its own canonical path in `SPEC_DNA_DISPATCHED` runs no other binary, and a test covers a child process.
- [x] The gap between the commit of the version and the commit of the pin must still stop `check`. Resolved by the plan: it holds when a tree binary runs no other binary, and a test covers it.
- [x] A test must not read the folder of the person. Resolved by the plan: it holds when each test sets `SPEC_DNA_VERSIONS` to an empty temporary folder.

## Open questions

- [x] None. The design settles Q7 and Q8.
