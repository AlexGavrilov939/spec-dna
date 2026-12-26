---
status: proposed
---

# 0054. A record for a large change

## Context and Problem Statement

`accept` cannot write the record of a large change (issue 194). A `higher-risk` change of 166 code paths gives a skeleton of 20,779 bytes with 0.9.3 and with 0.10.0, and a record has at most 16,384 bytes ([ADR 0025](0025-independent-acceptance.md), "The record"). The project cannot accept the change, and it holds the merge.

The measure of the skeleton, with 0.9.3 (0.10.0 writes the same record):

| Part | Entries | Bytes |
| --- | --- | --- |
| `scope` | 201 | 7,358 |
| `paths` | 166 | 6,832 |
| All other lines (the proof entries, the acceptor entry, the deviations) | - | 6,589 |

139 entries of `scope` are the same paths as entries of `paths`. The task `Files:` of a plan lists exact paths, because SD923 asks for them, and `scope` takes each path of `Files`. So the record holds most paths twice. Without the duplicate entries, `scope` has 1,485 bytes, and the skeleton has about 14,900 bytes. The acceptor then has about 1,500 bytes for its attempts, findings and answers. That is not sufficient for a change of this size.

The limit has no configuration key. Its value is a judgment of design 0.8.0, not a measurement.

How does a record of a large change fit, and how does a record of 0.9.3 stay readable, valid and fresh?

A project that tried a build of this change on 2026-12-18 found 2 more defects. The owner ordered their fixes with it:

- The brief tells the acceptor "at most 16,384 bytes", whatever `[change] max-record-bytes` says. An acceptor that obeys it cuts its record for no reason.
- SD910 gives reason 8 for a path that the approved plan of the base tree has in `Files`, when the branch has approval commits of its own plan. [diagnostics.md](../diagnostics.md) says: "A plan that the base tree approves keeps the rule of 0.6. Its scope is the `Files` of the head". The project merged the plan into its base first, and the branch of the code still got reason 8 for 11 paths.

Constraints: 0.10.1 is a patch release ([ADR 0003](0003-distribution.md)). The change was first built for a patch release 0.9.5 on v0.9.3 that was not released. The record keeps `format = 2`. The brief keeps its number, and with the default its fixed text, so the compare of the brief (SD928) gives the same result for each record of 0.9.3 and of 0.10.0. A project that does not edit `spec-dna.toml` keeps the rules of 0.10.0. ADR 0025 is accepted, so this ADR holds the new rules.

## Considered Options

For the duplicate entries:

1. The record stores in `scope` only the patterns that `paths` does not list. The compare of SD929 reads each entry of `paths` as a pattern of the scope of the record.
2. The record drops an entry of `scope` only when no other pattern of `scope` matches it. The reader can then make the full `scope` again with no loss.
3. `scope` holds a hash in place of the patterns.
4. The limit does not count the lines `scope` and `paths`.
5. A new `format = 3`.

For the limit:

- (a) A key `[change] max-record-bytes`, from 16,384 to 65,536 bytes, with the default 16,384. The reader of a record has a fixed ceiling of 65,536 bytes.
- (b) A limit of 65,536 bytes for each project, with no key.
- (c) No limit of the record. The read limit of 262,144 bytes stays.

For the source of the key: (i) the head; (ii) the stricter value of the head and the base, as `higher-risk-acceptors`.

For the brief: (A) the brief names the value of the key; (B) a new `BRIEF_FORMAT` with a sentence that names no number; (C) no change, and a note in the docs.

For reason 8: (P) a path is clear when the approved plan of the base tree has it in its `Files` of the base tree, or the approval commits of the branch clear it as before; (Q) the same with the `Files` of the head; (R) as (P), also where the branch gives reason 2 or 9; (S) no change, and the project squashes the branch.

## Decision Outcome

Options 1, (a), (i), (A) and (P). The owner chose (i) and the maximum 65,536 on 2026-12-18, and ordered the fixes of the brief and of reason 8 on the same day. On 2026-12-25 the owner ordered the port of the change onto `master` for 0.10.1.

### The scope of the record

- `accept` writes in `scope` each pattern of the scope of the change, except each pattern that is equal to an entry of `paths`. The brief shows the same list, because the compare of the brief (SD928) makes the brief again from `scope` of the record.
- The reader does not change `scope`. A record of 0.9.3 or 0.10.0 that holds an entry of `paths` in `scope` stays valid. Its brief is the same text as before, so the compare of its brief gives the same result.
- SD928 no longer checks that `scope` matches each entry of `paths`: an entry of `paths` is a pattern of the scope. The rule "`scope` is empty, and the plan has a path in `Files`" applies only when `paths` is empty too.
- SD929 removes each entry of `paths` from the 2 sides of the compare of the scope: the patterns of the plan and `scope` of the record. A pattern of the plan that the record does not have in `scope` or in `paths` makes the record stale, as in 0.9.3. A pattern of `scope` that the plan has not makes the record stale, as in 0.9.3. An entry of `paths` that no pattern of the plan and no glob of `[change] shared-paths` covers also makes the record stale, with the same message: the plan dropped it.
- The checks of SD929 that match a changed path read `scope`, `paths` and `[change] shared-paths` together.
- `accept` adds an acceptor only to a record whose `scope` is the list that it writes now. A record of 0.9.3 with entries of `paths` in `scope` gets the refusal "the code that the record lists changed since the record: its `scope`, `paths` or `tree` differ from the repository now; delete the record and accept again". Without this refusal, the brief of the new acceptor would not be the brief that SD928 makes from the record.

### The limit

- The key `[change] max-record-bytes` is an integer from 16,384 to 65,536. The default is 16,384. Another value is an error of the configuration (exit code 3).
- `accept` refuses a skeleton, a new acceptor entry or a follow-up entry that brings the record over the value. The message names the key when the value is less than 65,536.
- SD928 reports a record in the folder of a change that has more bytes than the value. The message names the key.
- The reader of each record refuses a text over 65,536 bytes. An archive file needs only this ceiling: a later change of the key does not make an old archive file invalid.
- The read limit of a record file stays 262,144 bytes.

### The source of the key

The head decides, as for most keys. `accept`, `next`, `status`, `finish` and `check` read the key from `spec-dna.toml` of the working tree. In `check`, the second run with the configuration of the base (SD915 only) also reads the records, but its SD928 does not count. SD503 reports a change that edits `spec-dna.toml` and other files, so a raise is a change of its own. The head also sets the severity of SD503, as in 0.10.0: when the head has SD503 off in `[rules]`, a raise with code passes `check` ("Consequences"). A higher limit lets no record pass that breaks another rule: each other rule of a valid record still applies.

### The brief

- The brief of format 2 names the value of the key in its sentence of the size: "at most `<n>` bytes", with a comma between each group of 3 digits.
- With the default, the fixed text is the text of 0.10.0, and `BRIEF_FORMAT` stays 2. The part `scope` of a new brief has no entry of `paths` (rule 1). So the hash of a new brief of a change with an exact path in `Files` differs from the hash that 0.10.0 gives for the same change. The hash of the brief of an entry that exists stays valid, because SD928 makes that brief again from the `scope` of the record.
- SD928 makes the brief of an entry again with the configuration of the commit that added the entry, as it does for `[owners]`. A later commit that changes the key does not change the brief of an earlier entry. A rebase of the branch over a commit that raises the key puts the entry on top of the raise, so SD928 reports the brief: accept again.
- The brief of format 1 keeps its text: `accept` adds no entry to a record of format 1.
- No rule limits the size of the brief.

### The plan of the base tree (SD910)

With `[change] approval = "branch"`, when an approval commit of the branch approved the plan before the commit, and the head keeps that approval, its `Files` at that commit give the scope of a later commit. If they do not have the path, SD910 now reads the plan of the base tree. The path is clear when the base tree approves the plan and its `Files` in the base tree have the path. Else SD910 gives reason 8, as in 0.10.0.

- The rule reads the `Files` of the base tree, not of the head. An edit of the plan in the branch adds no path to it.
- The other reasons do not change. Work on a `draft` plan of the branch gives reason 2, and a step back of the plan at the head gives reason 9, also when the plan of the base tree has the path. The owner asked to keep each other refusal.
- A branch with no approval commit of its plan keeps the rule of 0.6: the scope is the `Files` of the head.

The abuse case: a branch cannot approve its own code through the base. The base is the target of the pull request, for example `master`, and a branch cannot change it. The plan of the base tree came through a pull request of its own, with its review and the approval commits of an approver. A `--base` that names a commit of the branch makes that commit the base, as in 0.10.0 for each rule of the base tree.

### The budget of a chain

The budget of 16,384 bytes for the diff of a chain of follow-ups stays ([ADR 0044](0044-a-base-follow-up.md)). The size of the change does not set it: the size of the fix of a note or of the base edit sets it.

### Rejected

- Option 2: the lossless form keeps each exact path that a glob of the plan also matches. On the measured change, it saves 313 bytes of 7,358. Most paths of the plan are also under a glob of the plan.
- Option 3: the record and the messages of SD929 lose the names of the patterns, and the brief must still show them.
- Option 4: the file keeps the duplicates, and the limit no longer bounds it.
- Option 5: a patch release keeps the format.
- Option (b): it changes the rule of each project in a patch release, on the measure of 1 change.
- Option (c): a person reads and acknowledges the record.
- Option (ii): when SD503 is on, a raise is a change of its own with (i) and with (ii).
- Option (B): it changes the hash of each new brief, also with no exact path in `Files`, and the acceptor does not learn the number.
- Option (C): the acceptor reads only the brief, so a note in the docs does not reach it.
- Option (Q): the branch could add a path to `Files` of the head with no approval commit, and SD910 would clear it.
- Option (R): it removes reasons 2 and 9 for each path of the plan of the base tree.
- Option (S): the project loses the approval commits of the branch.

### Consequences

- Good: the measured change fits with a skeleton of about 14,900 bytes, and the key gives room for the text of the acceptor.
- Good: a record of 0.9.3 or 0.10.0 reads, stays valid, and stays fresh. Its brief does not change.
- Good: a project that does not set the key keeps the limit of 0.10.0.
- Bad: SD928 loses one rule: a path in `paths` that `scope` does not match. SD929 at `finish` catches such a path when the plan does not cover it, and `tree` changes with `paths`.
- Bad: the compare of SD929 is less strict in 2 cases, for each record. The plan adds an exact path that `paths` already lists. The plan drops an exact path that `paths` lists, and another pattern of the plan still covers it. In both cases, the record covers the same code as before.
- Bad: a record of 0.9.3 or 0.10.0 whose `scope` holds an entry of `paths` cannot get a second acceptor from 0.10.1. The owner deletes it and accepts again.
- Bad: when the head has SD503 off, also by the same edit of `spec-dna.toml`, a branch with code raises its own limit, and `check` reports nothing. The raise stops at 65,536 bytes, and the diff of `spec-dna.toml` shows the edit. In 0.10.0, each key that the head alone decides has this property too.
- Bad: 0.10.0 reads a record of 0.10.1 with a short `scope` as not valid, and a record over 16,384 bytes as too long. Only one binary runs on a tree (design 0.8.2, D104).
- Good: the brief names the limit that `accept` and SD928 use.
- Good: SD910 accepts the paths of the approved plan of the base tree in a branch with approval commits of its own. The measured branch went from 11 errors to 0.
- Bad: SD910 is less strict for a path that the approved plan of the base tree has. That plan had a review of its own.

## Amendment 2026-12-26

A private project ran 0.10.1 and had a skeleton of 16,200 bytes at the limit of 16,384. The acceptor had 184 bytes for its answers, and `accept` said nothing, because the skeleton was under the limit. The acceptor found the problem when its record was refused.

Decision: `accept <slug> --brief` writes a warning on stderr when the skeleton leaves under a quarter of `[change] max-record-bytes`. It does not make the skeleton smaller.

Why not a smaller skeleton. The skeleton has 5 parts that grow with the change: the line `paths`, the line `scope`, the `[[invariant]]` entries, the `[[deviation]]` entries and the `[[proof]]` entries. `paths` repeats the code paths of the brief, and the text of a deviation repeats the plan. SD929 compares the hash of `paths` with the tree of the repository, and SD938 compares the text of each deviation with the plan. A record with no `paths` or no text cannot be checked by these rules, and a record with a hash in place of the text needs a new format of the record. 0.10.1 already took the entries of `paths` out of `scope`. A new format is not a fix of 0.10.2.

Rules:

- The warning counts the skeleton with the session `unknown` and with no `[[proof]]` entry. `--brief` reads no test report, and the proof entries need the reports. The proof entries and a longer session id add bytes, so the warning can come late. A session id that is shorter than `unknown` (7 bytes) makes the record up to 6 bytes smaller than the count, so at the edge the warning can come a few bytes early.
- The edge is exact: a warning when the bytes left times 4 are under the limit.
- The stdout of `--brief` and its hash do not change. With `--json`, the key `warning` is in the object only when there is a warning.

Consequences:

- Good: the acceptor, or the builder who runs `accept --brief`, learns before the work that the limit is tight, and the message names the key.
- Bad: the warning is on stderr. A script that discards stderr does not see it.
- Bad: the number of the warning is an estimate of the skeleton, with an error of a few bytes and the size of the proof entries.
- Bad: `--brief` counts a first entry. For a second acceptor, a record that exists is bigger, so the warning gives a larger number of bytes left than the record has, or no warning. `accept` refuses a record over the limit, as in 0.10.1.

## Amends

ADR 0025 is accepted. When the owner accepts this ADR, these rules apply in place of the named text:

- ADR 0025, "The record", "The rules: no unknown key, at most 16,384 bytes": at most the value of `[change] max-record-bytes` in the folder of a change, and at most 65,536 bytes in each record.
- ADR 0025, "The tree of the record", "`scope` holds the paths and globs of the scope of the plan and of `[change] shared-paths`": except each path that `paths` lists.
- ADR 0025, "The tree of the record", "It is also stale when the diff of the change has a code path that `scope` matches and `paths` does not list": the compare of the scope reads each entry of `paths` as a pattern of `scope`.

ADR 0012 is accepted. When the owner accepts this ADR, this rule applies in place of the named text:

- ADR 0012, "The scope of a plan is its `Files` at the approval commit. A path that a later commit adds has no approved plan, and `check` gives SD910": except a path that the `Files` of the plan of the base tree have, when the base tree approves that plan.
