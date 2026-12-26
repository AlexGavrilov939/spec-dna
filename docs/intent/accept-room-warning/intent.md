---
status: accepted
class: higher-risk
---
# A warning when the skeleton leaves the acceptor no room

## Intent

The skeleton of an acceptance record can take almost the whole limit of `[change] max-record-bytes`. A private project had a skeleton of 16,200 bytes at the default limit of 16,384. The acceptor then has 184 bytes for its answers, its attempts and its findings, and the record is over the limit when it writes them. `accept` refuses a skeleton over the limit and names the key. It says nothing about a skeleton that is under the limit and leaves no room. The acceptor finds this only when its record is refused, after it did the work.

After this change, `spec-dna accept <slug> --brief` writes a warning on stderr when less than a quarter of the limit is left for the answers of the acceptor. The warning names the largest part of the skeleton and the key `[change] max-record-bytes`. The brief on stdout does not change.

The other way, a smaller skeleton, loses what the gate checks. The line `paths` and the text of each `[[deviation]]` entry repeat the brief and the plan. SD929 compares the hash of `paths` with the tree of the repository, and SD938 compares the text of each deviation with the plan. A record that leaves them out is a record that the gate cannot check. The spec gives this reason.

The class is `higher-risk`: the change edits `accept`, which writes the record that the gate reads.

## Why now

0.10.1 is public, and it added the key. A project that does not know that its skeleton is large cannot know that it needs the key before the acceptor fails.

## Out of scope

- A smaller skeleton, and a new format of the record.
- The warning of `accept` with no `--brief`, of `finish` and of `check`.
- The `[[proof]]` entries: they need the test reports, which `--brief` does not read. The warning counts the skeleton without them.
