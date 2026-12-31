---
status: accepted
class: higher-risk
---
# A proof entry of the acceptance record holds a count and a hash

## Intent

The `[[proof]]` entries of an acceptance record hold, for each requirement, the count of its bound cases and one hash of their names, not the names. A record of a large change then fits in the limit of its size. The reader still accepts an entry with the names (`cases`), and it gives the result and the messages of 0.10.4 for such an entry. 0.10.4 does not read a record of the new form (SD928). `check --reports` warns (SD944) when the cases that the tree binds differ from the count and the hash of a record of the new form in the folder of a change that the diff adds or changes. `finish` and a second `accept` print a note for the same difference when the reports exist and SD944 is not off.

## Why now

A record of a change with 42 requirements and 1,600 bound cases has 79,056 bytes with 0.10.4, and `accept` refuses it, also with `[change] max-record-bytes = 65536`. The names of the cases are most of the bytes. The issue of the owner says that the proof entries of a large change reach the highest limit of the record size. The names are also in the test reports of the project.

## Out of scope

- A compare that stops a merge. 0.10.4 has no compare of the table `[[proof]]` with the tree, and `docs/diagnostics.md` says so. SD944 is the new compare, and it is a warning. A project can make it an error with a rule.
- A new brief format. The fixed text of the brief keeps its hash.
- A change of the limit `[change] max-record-bytes`.
