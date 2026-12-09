---
status: accepted
class: routine
---
# `approve` restores the index after a hook, and tests of the record step

## Intent

When a hook takes the commit of `approve` away, the command writes the old text back to the working tree only, and the new text stays in the index. The next `approve` then refuses until the person runs `git restore --staged`. After this change, `approve` restores the index entry too, and the message says so (D147).

The 3 outputs of the record step (`status`, `status --json`, `next --json`) have no test for a rejected record and for a record that is not valid. After this change, 2 guard tests cover them (D148). The design is [the design of 0.9.2](../../design/0.9.2.md).

## Why now

Both are notes of the acceptor of the 0.9.1 work, and the release of 0.9.2 is the next place to close them.

## Out of scope

- The steps of `approve` before the commit.
- A change of the text of the record item.
