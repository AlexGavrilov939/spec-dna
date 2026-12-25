---
status: accepted
class: higher-risk
---
# A record for a large change

## Intent

`accept` cannot write the record of a large change (issue 194). The skeleton of a change of 166 code paths has 20,779 bytes with 0.9.3 and with 0.10.0, and a record has at most 16,384 bytes. 139 of the 201 entries of its `scope` are the same paths as entries of `paths`, so the record holds them twice. After this change, `scope` holds no entry that `paths` lists, and the key `[change] max-record-bytes` can raise the limit to 65,536 bytes. The default stays 16,384 bytes, so a project that does not set the key keeps the limit of 0.9.3. A record of 0.9.3 or 0.10.0 stays readable, valid and fresh.

The change also fixes 2 defects that a project found with a build of this change on 2026-12-18. First, SD910 gives reason 8 for a path that the approved plan of the base tree has in `Files`, when the branch has approval commits of its own plan. The reference page says that a plan of the base tree covers its `Files`. Second, the brief tells the acceptor "at most 16,384 bytes", whatever `[change] max-record-bytes` says.

The class is `higher-risk`: the change edits the format of the record (the contract of `src/record.rs`), adds a configuration key and edits the approval gate (SD910). [ADR 0053](../../adr/0054-a-record-for-a-large-change.md) gives the design.

## Why now

A project holds the merge of a change of 166 code paths until a version can accept it. Without the duplicate entries, its skeleton has about 14,900 bytes. The text of the acceptor then has about 1,500 bytes, which is not sufficient. The owner ordered this fix first for a patch release 0.9.5 from v0.9.3 on 2026-12-17. That release did not happen, and 0.10.0 has the same limit. On 2026-12-25 the owner ordered the port of the change onto `master` for 0.10.1.

## Out of scope

- The budget of 16,384 bytes for the diff of a chain of follow-ups. The size of the change does not set it (ADR 0053).
- A new value of `format`. The record keeps `format = 2`.
- A new format of the brief. Its number stays, and its fixed text changes only in the number of bytes of a record.
- A split of a large change into smaller changes.
