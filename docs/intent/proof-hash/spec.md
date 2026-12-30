---
status: approved
---
# A proof entry of the acceptance record holds a count and a hash: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0059](../../adr/0059-proof-entries-hold-a-count-and-a-hash.md) gives the reasons and the measure.

Rule 1 (the new form): `accept` writes each `[[proof]]` entry as `requirement`, `state`, `count` and `hash`. `count` is the number of the different names of the bound cases that passed. `hash` is 16 hexadecimal digits.

Rule 2 (the hash): the text is the line `spec-dna-cases 1`, then, for each different name in the order of its bytes, one line `<n>:<name>`, where `<n>` is the length of the name in bytes. The hash is the first 8 bytes of SHA-256 over the text, as for `tree`. The length prefix makes the text one-to-one: a name with a line end cannot give the text of another set.

Rule 3 (the reader): the reader accepts both forms. An entry with `cases`, or with none of `cases`, `count` and `hash`, is the old form, with the same result and the same messages as in 0.10.4. An entry with `count` and `hash` is the new form. An entry with `cases` and also `count` or `hash`, or with only one of `count` and `hash`, is a problem of SD928 with a message. `count` must be an integer that is not negative, and `hash` must be 16 hexadecimal digits. The reader does not panic on any of these.

Rule 4 (no compare): no check compares `[[proof]]` with the tree, as in 0.10.4. `accept`, `check` and `finish` read the new form and the old form with the same rules, and they find no stale record that 0.10.4 does not find.

Rule 5 (the size): the proof entries of a record have a size that does not depend on the number of cases. The limit `[change] max-record-bytes` and its messages stay as they are.

Rule 6 (older binaries): 0.10.4 reads a record of the new form as not valid. SD928 names the unknown key `count`. A project that pins 0.10.4 cannot read such a record.

## Interfaces

- None: no interface document describes these commands, and the reference pages describe them. The contract that changes is the form of the record, `format = 2`.

## Decisions

- [ADR 0059](../../adr/0059-proof-entries-hold-a-count-and-a-hash.md).

## Concerns

- [x] The names of the cases are no longer in the record. Resolution: they stay in the test reports, and nothing read the names in the record.
- [x] A new check would be stricter than 0.10.4. Resolution: rule 4 adds none, and the ADR states that the compare is not built.
- [x] The brief names the keys `requirement`, `state` and `cases`. Resolution: its text keeps its hash, and the acceptor changes no `[[proof]]` entry. The ADR states the limit.

## Open questions

- [x] Does a record of the old form need a rewrite? Answer: no, the reader accepts it.
