---
status: accepted
class: higher-risk
---
# A proof entry of the acceptance record holds a count and a hash

## Intent

The `[[proof]]` entries of an acceptance record hold, for each requirement, the count of its bound cases and one hash of their names, not the names. A record of a large change then fits in the limit of its size. A record of 0.10.4 or earlier stays valid and is read as before.

## Why now

A record of a change with 42 requirements and 1,600 bound cases has 79,056 bytes with 0.10.4, and `accept` refuses it, also with `[change] max-record-bytes = 65536`. The names of the cases are most of the bytes. A private project met this limit in a large change. The names are also in the test reports of the project.

## Out of scope

- A check that compares the cases of a record with the cases of the tree. 0.10.4 has no such check: no code compares the table `[[proof]]` with the tree, and `docs/diagnostics.md` says so. A new check is a new rule, and the owner has not ordered it.
- A new brief format. The fixed text of the brief keeps its hash.
- A change of the limit `[change] max-record-bytes`.
