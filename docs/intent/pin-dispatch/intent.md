---
status: accepted
class: higher-risk
---
# A command on a tree with an older pin runs the binary of the pin

## Intent

A work tree whose pin is an older patch version of the minor line of the binary no longer stops every command. The command runs the installed binary of the pin, `<versions>/<pin>/bin/spec-dna`, with the same arguments. Each branch keeps the exact rules of its own pin, so no check is weaker. Without that binary, the command keeps the refusal of 0.8.1 and its message names the folder. A newer pin, a pin of another minor line, a tree binary and `upgrade` keep their behavior. [ADR 0036](../../adr/0036-limits-of-0-8-1.md) and [the design of 0.8.2](../../design/0.8.2.md) (D104) give the rules.

## Why now

A project with several branches in flight must upgrade each branch at once, or the checks of each other branch stop with exit code 3. The order of the owner for 0.8.2 asks for a way that never weakens a gate in silence.

## Out of scope

- The rules of an older version in the new binary, with a table per patch (option (a) of Q7 of the design, rejected).
- The binary of the pin for a newer pin or for a pin of another minor line (Q8 of the design).
- A check of the sum of the installed file. The install steps compare it.
- A tag, a tree or a release: the owner decides them after the report.
