---
status: accepted
---

# 0059. A proof entry of the acceptance record holds a count and a hash

Status: accepted under the owner's word of 2026-12-30.

## Context and Problem Statement

The `[[proof]]` entries of an acceptance record list the names of the passed cases that prove each requirement ([ADR 0025](0025-independent-acceptance.md), "The record"). The names grow with the tests, and a record has at most 65,536 bytes ([ADR 0054](0054-a-record-for-a-large-change.md)). A private project met the limit in a large change.

The measure, with a synthetic change of 42 requirements. Each case name has 44 bytes. The release builds ran on one machine:

| Cases | 0.10.4 | This change |
| --- | --- | --- |
| 1,000 | 50,856 bytes, with `max-record-bytes = 65536` | 5,032 bytes |
| 1,600 | `accept` refuses: the record would have 79,056 bytes, and the limit is 65,536 | 5,032 bytes |

With 1,000 cases, `check` takes 0.25 s with both binaries, and `finish --dry-run` takes 0.48 s with 0.10.4 and 0.50 s with this build (the median of 5 runs). With 1,600 cases, this build takes 0.24 s and 0.49 s. 0.10.4 cannot write a record there.

The first reading of the order was wrong, and the measure shows it: no code compares the table `[[proof]]` with the tree. The diagnostics page says so: "The table `[[proof]]` of the record is a snapshot. No check compares it with the proof states at `finish`." A run of 0.10.4 shows it. After the record, one case of a requirement was renamed and one was deleted, with `paths` unchanged. `check` and `finish --dry-run` gave the same exit code and the same diagnostics as before the edit (a note counted 5 tags in place of 6), and a second `accept` added an entry. The names in the record are read by a person only.

How does the entry stay small, how does a record of 0.10.4 stay valid, and what does the owner's word "compare the hash" mean when there is nothing to compare?

## Considered Options

1. `count` and `hash` in place of `cases`. The reader accepts both forms.
2. Only a `hash`.
3. No `[[proof]]` table.
4. A new `format = 3`.
5. Option 1, and a new check that compares the hash with the cases of the tree.

## Decision Outcome

Option 1. The owner chose the count and the hash on 2026-12-30.

### The new form

- `accept` writes each entry as `requirement`, `state`, `count` and `hash`. `count` is the number of the different names of the passed bound cases. `hash` is 16 hexadecimal digits.
- The hashed text is the line `spec-dna-cases 1`, then one line `<n>:<name>` for each different name, sorted by bytes. `<n>` is the length of the name in bytes. The length makes the text one-to-one: a name with a line end, or with digits and a colon, cannot give the text of another set. The set with no name has the hash `6394ce7293274888`.
- The hash is the first 8 bytes of SHA-256 over the text, as `tree` and the brief use it (`src/hash.rs`). The text is not normalized, so 2 names that differ in white space give 2 hashes.
- The record keeps `format = 2`.

### The reader

- An entry with `cases`, or with none of `cases`, `count` and `hash`, is the old form. Its result and its messages are the messages of 0.10.4. The archive file of an old record keeps its bytes.
- An entry with `count` and `hash` is the new form. SD928 reports `count` that is not an integer or is negative, and `hash` that is not 16 hexadecimal digits.
- An entry with `cases` and also `count` or `hash`, or with only one of `count` and `hash`, gives SD928 with a message. It is no panic. The 2 forms can stand in 2 entries of one record. No command writes such a record, because a second `accept` keeps each proof entry as it is.

### No compare

The compare is not built. 0.10.4 has none, so `accept`, `check` and `finish` find no stale record that 0.10.4 does not find. The strength of the gate does not drop, and no record that passed becomes stale. A compare is a new rule: it needs a new code, a severity and a decision of the owner on the cases that it finds (a case that is renamed after the record is the normal work of a change). The hash and the count make such a compare cheap to add later.

### The limits

- The brief of format 2 says: "`[[proof]]`: `requirement`, `state` and `cases`. Do not change it." Its fixed text keeps its hash, so this change does not edit it. The acceptor changes no `[[proof]]` entry, so the text is not harmful. It does not name `count` and `hash`.
- 0.10.4 reads a record of the new form as not valid: SD928 says "`[[proof]]` entry 1 has the unknown key `count`". A tree that pins 0.10.4 cannot read it.
- The names are not in the record. They stay in the test reports of the project. `show <id> --reports` gives the case that decides the result of a tag.
- The limit `[change] max-record-bytes` and the warning of `accept --brief` ([ADR 0056](0056-a-warning-when-a-record-has-little-room.md)) do not change. They count bytes, and the proof entries now have about 120 bytes each, whatever the number of cases.

### Rejected

- Option 2: the count shows an added or removed case without a read of the report.
- Option 3: the states are a snapshot that the owner uses.
- Option 4: a new format breaks the reader of 0.10.4 for each record, and a patch of the reader is enough.
- Option 5: it changes the rule of each project in a minor release, with no word of the owner on the finding.

### Consequences

- Good: the proof entries do not grow with the cases. A change of 1,600 cases fits in 5,032 bytes.
- Good: a record of 0.10.4 or earlier stays valid, is read as before, and its archive file keeps its bytes.
- Bad: a person cannot read the names in the record.
- Bad: a project that pins 0.10.4 cannot read a record of this version.
- Bad: the hash of 64 bits is no proof against a forged set. No rule reads it.

## Amends

[ADR 0025](0025-independent-acceptance.md) is accepted, as of 2026-12-30. Its section "The record" says that the table `[[proof]]` lists the cases. This ADR replaces the names with `count` and `hash`, and the reader keeps the old form. ADR 0025 has no room in its budget (SD702, 14,000 characters), so this ADR holds the rule, as ADR 0056 does for ADR 0054. The amendment of 2026-12-30 of [ADR 0056](0056-a-warning-when-a-record-has-little-room.md) says that its warning counts the new form.
