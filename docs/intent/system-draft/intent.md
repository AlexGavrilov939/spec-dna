---
status: accepted
class: higher-risk
---
# A first draft of the system model: adopt --system

## Intent

`spec-dna adopt --system` finds the candidates for a model in a repository and prints the draft of a LikeC4 source. A candidate is a directory with a package manifest, a directory with a `Dockerfile`, or a service of a compose file. The draft has a specification, 1 element for each candidate with its `paths`, and 2 views: 1 of the system and 1 that shows its containers. With `--write`, the command writes the file only if the model has no source yet. It draws no relation: it lists the `depends_on` of the compose file and the dependencies between the manifests of the repository as comments, for the person to confirm. CI validates the draft with the real LikeC4. This is change 3 of 4 of [ADR 0064](../../adr/0064-the-system-model-in-a-real-project.md), and the part of issue #348 that fits the size limit.

## Why now

A project writes its first `.c4` source by hand in 0.12.0, and 2 private projects did so. A draft shows the structure of the repository and the form of a source.

## Out of scope

- `init` and the line of `upgrade` for the model (issue #348).
- A relation in the draft, a view beyond the 2 views, and a check of the relations against the code.
- A change of `spec-dna.toml`: the command writes 1 file and tells the person which lines to add.
- A tree that does not run `adopt --system`: it behaves as in 0.12.0.
