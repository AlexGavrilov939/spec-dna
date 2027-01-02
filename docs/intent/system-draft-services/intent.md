---
status: accepted
class: higher-risk
---
# A better draft of the system model

## Intent

`spec-dna adopt --system` reads a compose service that uses the YAML merge key `<<` and anchors, and it keeps the `depends_on` of a service whose build context is the root of the repository. It names the system after the repository: the name of the remote `origin`, or else the folder of the main checkout, not the folder of a worktree. SD653 does not report the script that `[system] command` names as code with no owner. This is change 3 of 3 of [ADR 0065](../../adr/0065-a-stable-export-and-a-cheap-check.md).

## Why now

2 private projects ran the draft after 0.12.1. A compose file with anchors gave no service. A service that builds from the root lost its relations. The system had the name of a worktree folder. SD653 reported the runner script that the projects had to add for LikeC4.

## Out of scope

- A compose `extends`, an alias of a scalar, and a compose file in another folder.
- A relation that the draft writes as a relation and not as a comment.
- A change to the output of a tree that uses none of these forms and has no remote: it stays as in 0.12.1.
