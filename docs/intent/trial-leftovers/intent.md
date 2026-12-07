---
status: accepted
class: higher-risk
---
# The leftovers of trial A on 0.9.0

## Intent

A real project (trial A) ran the release candidate of 0.9.0 and found 3 defects. This change fixes them:

- Item 3: a change of documents only gets no valid acceptance record. `accept --brief` gives `paths: none`, and the filled record fails SD928, because a task has `Files:` with a path. After this change, `paths` lists the documents, `tree` binds them, and the record is valid with no `Files: none` in the tasks.
- Item 4: a clone of a local checkout whose default branch is old reads the archive files of `.spec-dna/accepted/` as new. `check` then gives 64 errors (SD928, SD929, SD932, SD934 and SD935), and the working tree of the same commit gives 0. After this change, `check` prints a note that names the old base and the fix. A plain clone of a current project gives 0 errors, and a test with a fresh clone proves it.
- Item 5: the CHANGELOG of 0.9.0 says that `upgrade` adds no key, but it adds `return-states` and `card-agents` in a project with agent files of its own. The guide gives the recipe of 2 pull requests for the key `[evidence] reports` only for a project that runs its tests in CI. The exit code 3 of `evidence run` and `evidence stamp` with no key `reports` does not name the guard of the recipe. After this change, the CHANGELOG is true, the guide gives the 2 other cases, and the message names the guard.

The class is `higher-risk`, because item 3 changes the rules of a valid record and the tree of the record ([ADR 0025](../../adr/0025-independent-acceptance.md), "The tree of the record", through [ADR 0032](../../adr/0032-acceptance-in-one-pass.md)).

## Why now

The defects are in the release candidate of 0.9.0, and no tag exists. Item 3 blocks each `higher-risk` change of documents only, such as a design, a policy or an ADR. Item 4 makes a clone show false errors, and the owner asked for a fix with a test. Item 5 gives false text to each project that upgrades.

## Out of scope

- A check that decides from the files alone that a commit merged on the default branch: no fact of the history proves it without the network, and a branch can write each such fact (spec, concern 4).
- A record that binds the documents of a change that also has code: `paths` of such a change keeps the code paths only.
- The roles of `[owners]` for a document path: the need of a role reads the code paths, as in 0.9.0.
- A tag, a version or a release: the owner decides them.
