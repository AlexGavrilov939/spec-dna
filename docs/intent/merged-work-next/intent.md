---
status: accepted
class: routine
---
# `next` reads merged work right after a marker edit, and ends the review item

## Intent

`next` and `status` detect work that merged earlier only when no file of `Files` differs from the base. After `spec-dna upgrade`, a generated file of `Files` can differ from the base only in the version of its marker. Today `next` reads that edit as work of the change (issue #215). After this change, a diff that changes only the version of a marker of a generated file is no work.

For merged work with no record, `next` also keeps the item `review the diff against <plan>` open, though the diff holds no work (issue #216). After this change, the item is done and optional, and it names the commit that merged the work. The design is [the design of 0.9.2](../../design/0.9.2.md), D142 and D143.

## Why now

A real project met both after the candidate of 0.9.1. The commands of `Proof` of work that merged long ago can be old, or can act on a shared environment.

## Out of scope

- A rule that treats each generated file with a matching marker hash as no work (D142 explains why).
- A change that needs a record: it keeps the record item.
