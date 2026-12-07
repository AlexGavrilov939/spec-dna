---
status: approved
---
# The binary of each older pin from 0.8.0: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. The amendment of 2026-12-07 of [ADR 0036](../../adr/0036-limits-of-0-8-1.md) gives the reasons and the contracts that a later release keeps.

Rule 1: `config::dispatch_pin(pin, binary)` is true when 3 facts are true. The pin and the binary are 3 numbers (`Version::parse`). The pin is 0.8.0 or later: a new constant `DISPATCH_OLDEST = "0.8.0"` of `src/config.rs` gives the floor. The pin is older than the binary. Examples that give true: `0.8.2` with `0.9.0`, `0.8.0` with `0.8.1`, `0.8.1` with `1.8.2`, `0.9.1` with `0.9.3`. Examples that give false: `0.7.9` with `0.9.0`, `0.9.0` with `0.9.0`, `0.9.1` with `0.9.0`, `1.0.0` with `0.9.0`, a pin that is not 3 numbers, and the binary `0.8`. The function has 3 callers: the dispatch, the message of rule 4 and the warning of rule 5. Thus each of them follows the new condition.

Rule 2: The dispatch keeps each other rule of 0.9.0. The commands are those of `command_reads_pin`: each command that reads the pin, except `upgrade`. `init` and `import` run the binary of the pin. A tree binary runs no other binary. A binary that finds its own canonical path in `SPEC_DNA_DISPATCHED` runs no other binary. The file must exist and start as a program, or the command exits with code 4. The command prints the line ``spec-dna: spec-dna.toml pins <pin>, and this binary is <version>; it runs <path>`` on stderr once, sets the variable, and runs the file with the same arguments. On Unix it replaces its process. On Windows it exits with the exit code of the child.

Rule 3: `status` and `next` that run no binary of the pin stop with exit code 3 when the pin of `spec-dna.toml` differs from the binary. They print the message of a different pin on stderr, as `check` and `classify` do, and they print nothing on stdout, also with `--json`. This applies to each class of the pin, to a tree binary and to each profile, also `lite`. The other read commands keep the warning of D134 of [the design of 0.9.0](../../design/0.9.0.md).

Rule 4: When rule 1 is true for the pin and the binary, the message of exit code 3 has this text after its first line. `<root>` is `<versions>/<pin>` with the real folder of the versions, else the literal text `<versions>/<pin>`. `<file>` is `<root>/bin/spec-dna`, or `spec-dna.exe` on Windows, with the separator of the platform. With the default source and the sum of the asset of this binary in `[spec-dna-sha256]`:

```text
  To use <pin>, install it as <file>, and spec-dna runs it for this tree, unless this tree builds the binary of its own version (docs/quickstart.md#keep-2-versions). Download it and compare its SHA-256 with spec-dna.toml:
    <source>/releases/download/v<pin>/<asset>
    SHA-256: <sum>
  Or build it from source:
    cargo install --locked --git <source> --tag v<pin> --root "<root>" spec-dna
```

Else:

```text
  To use <pin>, install it as <file>, and spec-dna runs it for this tree, unless this tree builds the binary of its own version (docs/quickstart.md#keep-2-versions):
    cargo install --locked --git <source> --tag v<pin> --root "<root>" spec-dna
```

The last sentence of 0.9.0 follows, by the class of the pin. The line "Or install it in" of 0.9.0 does not show. The text is the same when the file exists and does not run, for a tree binary or for the guard of the loop. The message names `--force` for no such pin. For a newer pin, a pin before 0.8.0 and a pin that is not 3 numbers, the message keeps the text of 0.9.0. Each producer of the message gets the text: `pin_mismatch_message`, `pin_mismatch_of_text` and the read of `import`.

Rule 5: The warning of D134 keeps its function and its order of cases. The case "an older pin of the minor line" becomes "an older pin from 0.8.0", with the line ``install <pin> for its rules: <versions>/<pin>/bin/spec-dna``. The case "an older pin of another minor line" becomes "an older pin before 0.8.0", with the line ``run spec-dna upgrade to move the pin to <version>``.

Rule 6: The reference pages state rules 1 to 5: the section "The binary of the pin" of `docs/commands.md`, the key `spec-dna` of `docs/config.md`, the term "binary of the pin" of `docs/glossary.md`, the section "Keep 2 versions" of `docs/quickstart.md`, and the section "The pin and the binary have different versions" of `docs/troubleshooting.md`. Each example uses a pin of an earlier minor line, such as `0.8.2` with the binary `0.9.0`.

## Interfaces

- None: no interface document describes these commands, and reference pages describe them. The contracts that change are the dispatch condition (rule 1), the exit code of `status` and `next` on a tree with another pin (0 before, 3 after, rule 3), the stdout of `status --json` and `next --json` there (a JSON text before, nothing after), the message of exit code 3 for an older pin from 0.8.0 (rule 4), and the case names of the warning (rule 5). No code, key, command or option is new. The stderr line of the dispatch, the variable, the folder and the exit codes of the dispatch do not change.

## Decisions

- [[adr/0003-distribution]]
- [[adr/0013-self-hosting]]
- [[adr/0036-limits-of-0-8-1]]
- [[adr/0040-the-class-floor-and-classify]]

## Concerns

- [x] The brief says that `status`, `next` and `classify` do not dispatch. They do: `command_reads_pin` lists them (`src/main.rs:1244`). They differ from `check` only when no binary of the pin runs: `status` and `next` warn and answer, and `classify` stops. Resolved by rule 3: "behave like `check`" means exit code 3 there.
- [x] Each test of the dispatch in `tests/pin_dispatch.rs` returns early at a version `x.y.0`, because it derives the older pin from the third number. So no test of the dispatch ran at 0.9.0. Resolved by rule 1: the fixed pins `0.8.0` and `0.8.2` are older than each binary after 0.8.2, so the tests run at each version.
- [x] Only `--root` keeps the binary on `PATH`. With no `--root`, `cargo install` writes in the folder of the binary on `PATH` (`~/.cargo/bin`) when it installs. Resolved by rule 4: each line of `cargo install` for such a pin has `--root`, and a test asserts that no line has `--force`.
- [x] The binary reads the arguments by its own rules before the dispatch. A later release that removes an option of 0.8.0 stops that option for each older pin. Resolved by contract 5 of the amendment. On 2026-12-07, the parser of 0.9.0 has each option of the parser of 0.8.0, and the help of 0.9.0 lists each command and option of the binaries of 0.8.1 and 0.8.2.
- [x] A binary of 0.8.2 dispatches only in its minor line, and a binary of 0.8.0 or 0.8.1 has no dispatch. So the binary of the pin runs no third binary. Resolved: the guard of the loop does not change (rule 2).
- [x] `classify` on a pin before 0.9.0 runs a binary that has no `classify`, which exits with code 2. Resolved: the stderr line names the binary that ran, and the CHANGELOG states the limit.
- [x] In a tree binary, `status` and `next` now stop in the gap between the commit of the version and the commit of the pin. Resolved: `CONTRIBUTING.md` asks for one commit for both, and `check` stops there already.
- [x] The tests of rule 9 of the change `carry-fixes` assert that the message has no line "Or install it in" when the file exists. Resolved by rule 4: the line is gone, and the tests assert the new text.
- [x] The owner accepted the amendment of 2026-12-07 of ADR 0036 in the order of the release of 0.9.0.

## Open questions

- [x] Q1. Do the other read commands (`context`, `show`, `new`, `mv`, `log` and the others) also stop with exit code 3? (a) No, they keep the warning of D134. (b) Yes, each command that reads the pin behaves as `check`. Answer: (a) (the recommendation). The owner named `status` and `next`. `context` and `show` are the reads of an agent, and their answer depends little on the version, so a stop blocks each agent on a branch with an older pin until an install.
- [x] Q2. For a newer pin and a pin before 0.8.0, the message still names `cargo install --locked --force` with no `--root`. (a) Keep it. (b) For a pin before 0.8.0, name only `spec-dna upgrade`. Answer: (a) (the recommendation). For a newer pin, the newer binary is the correct binary on `PATH`, and it runs the older pins. For a pin before 0.8.0, the last sentence already names `upgrade`.
- [x] Q3. Does the change go into 0.9.0 before the tag, or into 0.9.1? (a) 0.9.0: the tag waits for this change. (b) 0.9.1: the tag of 0.9.0 comes first. Answer: (a): the order of the release of 0.9.0 puts the change before the tag. The CHANGELOG of 0.9.0 states the rule of the minor line, and trial A found the defect on the release candidate of 0.9.0.
