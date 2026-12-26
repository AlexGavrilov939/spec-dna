---
status: approved
---
# A warning when the skeleton leaves the acceptor no room: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0054](../../adr/0054-a-record-for-a-large-change.md), "Amendment 2026-12-26", gives the reasons.

Rule 1 (the warning): `spec-dna accept <slug> --brief` writes one warning on stderr when the bytes that the skeleton leaves under `[change] max-record-bytes` are fewer than a quarter of the limit. The skeleton is the text that `accept` writes for the first entry, without its `[[proof]]` entries. A quarter of 16,384 is 4,096 bytes.

Rule 2 (the text): the warning starts with `warning:`. It gives the bytes of the skeleton, the limit, the bytes that are left, and the largest part of the skeleton: the line `paths`, the invariants, the deviations or the other lines, with its size. It names the key `[change] max-record-bytes`. While the limit is under 65,536 bytes it says that the key can raise the limit to 65,536 bytes, in a change of its own. At 65,536 bytes it says that the limit is at its ceiling.

Rule 3 (the brief): the stdout of `--brief` is the same bytes as in 0.10.1, with and without the warning. The brief, its hash and the exit code 0 do not change. With `--json`, the object has the key `warning` with the text, only when there is a warning.

Rule 4 (no warning): a skeleton that leaves a quarter of the limit or more gives no warning and no key. `accept` with no `--brief` and `--follow-up` do not change. `accept` writes no file in `--brief`.

Rule 5 (no smaller skeleton): the skeleton keeps all its parts. SD929 compares the hash of `paths` with the tree of the repository, and SD938 compares the `text` of each deviation with the plan. A shorter skeleton would leave out what these rules read.

## Interfaces

- None: no interface document describes `accept`, and `docs/commands.md` describes it. The contract that changes is the stderr and the `--json` object of `accept --brief`.
