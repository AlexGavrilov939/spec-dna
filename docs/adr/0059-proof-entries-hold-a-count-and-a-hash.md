---
status: accepted
---

# 0059. A proof entry of the acceptance record holds a count and a hash

Status: accepted under the owner's word of 2026-12-30.

## Context and Problem Statement

The `[[proof]]` entries of an acceptance record list the names of the passed cases of each requirement ([ADR 0025](0025-independent-acceptance.md)). The names grow with the tests, and a record has at most 65,536 bytes ([ADR 0054](0054-a-record-for-a-large-change.md)). The issue of the owner says that a large change reaches the highest limit.

The measure: a synthetic change of 42 requirements, case names of 43 bytes, release builds.

| Cases | 0.10.4 | This change |
| --- | --- | --- |
| 1,000 | 50,856 bytes, with `max-record-bytes = 65536` | 5,032 bytes |
| 1,600 | `accept` refuses: the record would have 79,056 bytes, and the limit is 65,536 | 5,032 bytes |

With 1,000 cases, `check` takes 0.25 s with both binaries, and `finish --dry-run` takes 0.48 s and 0.50 s (the median of 5 runs).

The word of the owner is that `accept`, `check` and `finish` compare the hash. 0.10.4 has no compare of the names, so a compare of the hash is a new rule: no code compares the table `[[proof]]` with the tree. The diagnostics page says so. A run of 0.10.4 shows it: after the record, a renamed case and a deleted case, with `paths` unchanged, changed no diagnostic of `check` or `finish --dry-run`, and a second `accept` added an entry.

How does the entry stay small, how does a record of 0.10.4 stay valid, and what is the smallest compare that is true to the word of the owner and cannot stop a merge?

## Considered Options

1. `count` and `hash` in place of `cases`. The reader accepts both forms.
2. Only a `hash`.
3. No `[[proof]]` table.
4. A new `format = 3`.
5. Option 1, and a compare of the hash with the cases of the tree that is an error and stops a merge.
6. Option 1, and a compare that is a warning (SD944).

## Decision Outcome

Options 1 and 6. The owner chose the count and the hash, and a compare of the hash, on 2026-12-30. The form of the compare is the smallest that is true to that word and cannot stop a merge: a warning.

### The new form

- `accept` writes each entry as `requirement`, `state`, `count` and `hash`. `count` is the number of the different names of the passed bound cases. `hash` is 16 hexadecimal digits.
- The hashed text is the line `spec-dna-cases 1`, then one line `<n>:<name>` for each different name, sorted by bytes. `<n>` is the length of the name in bytes. The length makes the text one-to-one: a name with a line end, or with digits and a colon, cannot give the text of another set. The set with no name has the hash `6394ce7293274888`.
- The hash is the first 8 bytes of SHA-256 over the text, as `tree` and the hash of the brief use it (`src/hash.rs`). The text is not normalized.
- The record keeps `format = 2`.

### The reader

- An entry with `cases`, or with none of `cases`, `count` and `hash`, is the old form. Its result and its messages are the messages of 0.10.4. The archive file of an old record keeps its bytes.
- An entry with `count` and `hash` is the new form. SD928 reports `count` that is not an integer or is negative, and `hash` that is not 16 hexadecimal digits.
- An entry with `cases` and also `count` or `hash`, or with only one of `count` and `hash`, gives SD928 with a message, and no panic. The 2 forms can stand in 2 entries of one record.

### The compare: SD944

- A new code, SD944 `proof-drifted`, in the group `reports`. It is off in `lite` and a warning in `standard` and `strict` ([ADR 0003](0003-distribution.md)). It is no error in any profile, so it cannot stop a merge, unless a project sets a rule for it.
- `check --reports` reads the record of a change that the diff adds or changes, in the folder of the change (the records that SD928 reads). For a record of the new form and each requirement that the record and the tree both have, it compares the count and the hash with the passed cases that the reports bind now. Another count or hash gives one warning. It names the requirement and both counts, says when only the hash differs, says that the test reports hold the names, and gives the way out: run the acceptor again, or keep the warning if the change of the cases is meant.
- It gives nothing for a record of the old form, an archive file, a record that the diff does not touch, a requirement that only one side has, and a `check` without `--reports`. So the output of a tree with old records is the output of 0.10.4.
- `finish` prints one note for the same drift, and does not stop. A second `accept` on a record that exists prints one note for each such requirement before it writes. A record in the diff is new, so each SD944 is new. A renamed case is normal work, so the finding is a warning.

### The limits

- The fixed text of the brief says: "`[[proof]]`: `requirement`, `state` and `cases`. Do not change it." It keeps its hash, so this change does not edit it. It does not name `count` and `hash`.
- 0.10.4 reads a record of the new form as not valid: SD928 says "`[[proof]]` entry 1 has the unknown key `count`". A tree that pins 0.10.4 cannot read it.
- The names are not in the record. They stay in the test reports. No command lists them.
- The limit `[change] max-record-bytes` and the warning of `accept --brief` ([ADR 0056](0056-a-warning-when-a-record-has-little-room.md)) count bytes and do not change. An entry for `requirements/valves#req-000` has 114 bytes, whatever the number of cases.

### Rejected

- Options 2 and 3: the owner's word names the count and the hash.
- Option 4: a new number gives no gain. The reader must accept the old form, and 0.10.4 rejects a `format` that is not 2 as it rejects `count`.
- Option 5: an error would stop a merge where 0.10.4 does not (ADR 0003).

### Consequences

- Good: the proof entries do not grow with the cases. A change of 1,600 cases fits in 5,032 bytes.
- Good: a record of 0.10.4 or earlier stays valid, is read as before, and its archive file keeps its bytes.
- Bad: a person cannot read the names in the record.
- Bad: a project that pins 0.10.4 cannot read a record of this version (SD928, unknown key `count`). The way out: run the pinned 0.10.4 only on trees that hold records of the old form, or upgrade.
- Good: a project can make SD944 an error with a rule.
- Bad: SD944 says that the cases changed, not which case. A stale or missing report gives it too, because the tree then binds no passed case.
- Bad: the hash of 64 bits is no proof against a forged set.

## Amends

[ADR 0025](0025-independent-acceptance.md) is accepted. Its section "The record" says that the table `[[proof]]` lists the cases. This ADR replaces the names with `count` and `hash`, and the reader keeps the old form. ADR 0025 has no room (SD702, 14,000 characters), so this ADR holds the rule, as ADR 0056 does for ADR 0054. The amendment of [ADR 0056](0056-a-warning-when-a-record-has-little-room.md) says that its warning counts the new form.
