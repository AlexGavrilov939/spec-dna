---
status: accepted
---

# 0056. A warning when the skeleton of a record leaves the acceptor little room

Status: accepted under the owner's word of 2026-12-26.

## Context and Problem Statement

A private project ran 0.10.1 and had a skeleton of 16,200 bytes at the limit of 16,384. The acceptor had 184 bytes for its answers, and `accept` said nothing, because the skeleton was under the limit. The acceptor found the problem when its record was refused.

## Decision Outcome

Decision: `accept <slug> --brief` writes a warning on stderr when the skeleton leaves under a quarter of `[change] max-record-bytes`. It does not make the skeleton smaller.

### Why not a smaller skeleton

The skeleton has 5 parts that grow with the change: the line `paths`, the line `scope`, the `[[invariant]]` entries, the `[[deviation]]` entries and the `[[proof]]` entries. `paths` repeats the code paths of the brief, and the text of a deviation repeats the plan. SD929 compares the hash of `paths` with the tree of the repository, and SD938 compares the text of each deviation with the plan. A record with no `paths` or no text cannot be checked by these rules, and a record with a hash in place of the text needs a new format of the record. 0.10.1 already took the entries of `paths` out of `scope`. A new format is not a fix of 0.10.2.

### Rules

- The warning counts the skeleton with the session `unknown` and with no `[[proof]]` entry. `--brief` reads no test report, and the proof entries need the reports. The proof entries and a longer session id add bytes, so the warning can come late. A session id that is shorter than `unknown` (7 bytes) makes the record up to 6 bytes smaller than the count, so at the edge the warning can come a few bytes early.
- The edge is exact: a warning when the bytes left times 4 are under the limit.
- The stdout of `--brief` and its hash do not change. With `--json`, the key `warning` is in the object only when there is a warning.

### Consequences

- Good: the acceptor, or the builder who runs `accept --brief`, learns before the work that the limit is tight, and the message names the key.
- Bad: the warning is on stderr. A script that discards stderr does not see it.
- Bad: the number of the warning is an estimate of the skeleton, with an error of a few bytes and the size of the proof entries.
- Bad: `--brief` counts a first entry. For a second acceptor, a record that exists is bigger, so the warning gives a larger number of bytes left than the record has, or no warning. `accept` refuses a record over the limit, as in 0.10.1.

## Amends

[ADR 0054](0054-a-record-for-a-large-change.md) is accepted, as of 2026-12-26. It sets the limit `[change] max-record-bytes` and the refusal of `accept` for a record over the limit. This ADR amends no text of it. It adds the warning of `accept --brief`, which comes before the refusal. ADR 0054 has no room in its budget for this text.
