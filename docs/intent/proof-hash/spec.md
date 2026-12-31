---
status: approved
---
# A proof entry of the acceptance record holds a count and a hash: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0059](../../adr/0059-proof-entries-hold-a-count-and-a-hash.md) gives the reasons and the measure.

Rule 1 (the new form): `accept` writes each `[[proof]]` entry as `requirement`, `state`, `count` and `hash`. `count` is the number of the different names of the bound cases that passed in at least one report, over each full tag of the requirement. A parametrized test with 3 cases gives 3. A rerun that repeats some cases, a second report of the same cases and the order of the reports do not change the set. 2 bound cases with one name count once. `hash` is 16 hexadecimal digits.

Rule 2 (the hash): the text is the line `spec-dna-cases 1`, then, for each different name in the order of its bytes, one line `<n>:<name>`, where `<n>` is the length of the name in bytes. The hash is the first 8 bytes of SHA-256 over the text, as for `tree`. The length prefix makes the text one-to-one: a name with a line end cannot give the text of another set.

Rule 3 (the reader): the reader accepts both forms. An entry with `cases`, or with none of `cases`, `count` and `hash`, is the old form, with the same result and the same messages as in 0.10.4. An entry with `count` and `hash` is the new form. An entry with `cases` and also `count` or `hash`, or with only one of `count` and `hash`, is a problem of SD928 with a message. `count` must be an integer that is not negative, and `hash` must be 16 hexadecimal digits. The reader does not panic on these entries.

Rule 4 (the compare, SD944): a new code `proof-drifted`, in the group `reports`. It is off in `lite` and a warning in `standard` and `strict`. With `check --reports`, for a record of the new form in the folder of a change that the diff adds or changes, and for each requirement that the record and the tree both have, SD944 compares the count and the hash with the passed cases that the reports bind now (the set that `accept` writes). When they differ, it gives one warning. The text names the requirement, the count of the record and the count now. When the counts are equal, it says that the hash differs. It says that the test reports hold the names, and the way out: delete the record, commit, and run `spec-dna accept <slug> --brief` again, or let the warning stay if the change of the cases is meant. A second `accept` keeps the old entries, so it does not clear the warning. SD944 gives nothing for a record of the old form, for an archive file, for a record that the diff does not touch, without `--reports`, and where no code that reads the reports is on: a code of the group `reports` other than SD944, or SD620. 0.10.4 has no such code, so the output for a tree with old records does not change.

Rule 4a (the notes): `finish` prints one `note:` line for the same drift of each requirement, and does not stop for it. A second `accept` on a record that exists prints one note for each such requirement before it writes. Both need the reports. They stop only where SD944 is off for the project and for each root: a rule or a profile of one root silences `check` for a record in that root, and the notes stay.

Rule 5 (the size): the proof entries of a record have a size that does not depend on the number of cases, except for the digits of `count`. The limit `[change] max-record-bytes` and its messages stay as they are.

Rule 6 (older binaries): 0.10.4 reads a record of the new form as not valid. SD928 names the unknown key `count`. A project that pins 0.10.4 cannot read such a record: it runs 0.10.4 only on trees that hold records of the old form, or it upgrades.

## Interfaces

- None: no interface document describes these commands, and the reference pages describe them. The contract that changes is the form of the record, `format = 2`.

## Decisions

- [ADR 0059](../../adr/0059-proof-entries-hold-a-count-and-a-hash.md).

## Concerns

- [x] The names of the cases are no longer in the record. Resolution: they stay in the test reports.
- [x] A compare can stop a merge where 0.10.4 does not. Resolution: SD944 is a warning in `standard` and `strict` and off in `lite`, and no profile makes it an error.
- [x] The brief names the keys `requirement`, `state` and `cases`. Resolution: its text keeps its hash, and the acceptor changes no `[[proof]]` entry. The ADR states the limit.

## Open questions

- [x] Does a record of the old form need a rewrite? Answer: no, the reader accepts it.
