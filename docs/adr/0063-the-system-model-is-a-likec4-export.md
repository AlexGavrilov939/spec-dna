---
status: accepted
---

# 0063. The system model is a LikeC4 export

Status: accepted under the owner's word of 2026-12-31.

## Context and Problem Statement

A project needs a model of its architecture that stays true. [LikeC4](https://likec4.dev) (MIT) is a language for such a model, with diagrams, a site, an editor preview and an MCP server. But spec-dna stays 1 binary: `check` must not start Node or parse the LikeC4 language.

Runs of LikeC4 1.62.0 gave these facts:

- `likec4 validate` exits with 1 on a model with errors. `likec4 export json` exits with 0 and writes a file also for such a model.
- 2 exports of the same sources in the same folder are byte-equal. In another folder, the relation ids differ and the rest is equal.
- `elements` is an object with the dotted ids as keys, such as `shop.api`. The parent is the id without its last segment. A relation has `source.model`, `target.model` and `title`.
- A metadata value is a string, a boolean or an array of strings.

## Decision Outcome

Decision: the LikeC4 sources are the source of truth for the architecture. spec-dna reads a JSON export of them with a stamp, as it reads a test report ([ADR 0024](0024-test-report-as-evidence.md)). A tree with no table `[system]` behaves as in 0.11.0.

4 changes build this decision, in this order. Each change is merged before the next one starts.

1. The table `[system]` and `system build`.
2. The checks SD651 to SD655.
3. The gate, `context` and the agent text.
4. `init`, `adopt` and `upgrade`.

### The table

```toml
[system]
model = "docs/system"             # the folder of the sources (default)
likec4 = "1.62.0"                 # the pinned version (no default)
export = ".spec-dna/system.json"  # the JSON export (default)
ignore = []                       # globs of the code that SD653 skips (default)
```

Git does not track the export or its stamp, `<export>.stamp`.

### The build and the stamp

`spec-dna system build` does these steps:

1. It stops with exit code 3 if the table has no `likec4`.
2. It runs `likec4 validate <model>`, and it stops if the exit code is not 0. The export alone does not show a broken model.
3. It runs `likec4 export json --skip-layout -o <temporary file> <model>`.
4. It writes the export atomically, and it writes the stamp.

The stamp holds the hash of the sources, the LikeC4 version and the hash of the export bytes. The sources are the files under `model` with the extension `.c4` or `.likec4`, and `likec4.config.json`, that git tracks or does not ignore. The stamp holds the version of the table, also when `SPEC_DNA_LIKEC4` runs another one.

The LikeC4 command is `npx --yes likec4@<version>`. The environment variable `SPEC_DNA_LIKEC4` replaces it with an executable that takes the same arguments. The exit codes are 0 (done), 1 (a failed run of LikeC4), 3 (configuration) and 4 (a file or git error, or a command that cannot start). The command never writes outside the repository.

### The code paths of an element

An element names the code that it owns in its metadata, under the key `paths`:

```text
metadata { paths ['src/api/**', 'tests/api/**'] }
```

The value is a string or an array of strings. Each string is a glob of spec-dna from the root of the repository. A name of a folder owns each file below it. A parent owns what its children own, so a parent and its child can own the same path.

### The codes

| Code | Name | Finding |
| --- | --- | --- |
| SD651 | `system-export-stale` | The export or its stamp is missing. Or the stamp has another hash of the sources, or another version than `likec4`, or the export has other bytes than its stamp says |
| SD652 | `system-export-unreadable` | The export is not valid JSON or has no `elements`, or the stamp is bad |
| SD653 | `system-unowned-code` | No element owns a code file. One line for each top directory gives the count |
| SD654 | `system-path-shared` | 2 elements with the same parent own the same path (2 top elements have the same parent) |
| SD655 | `system-glob-empty` | The globs of an element match no tracked file |

Each code is a warning in `standard` and `strict`, and off in `lite`. A rule in `[rules]` can make it an error. A code file is a tracked file with a source extension from a fixed list in the code, and `ignore` does not match it. SD653 to SD655 run only when the export is fresh and readable.

### The gate and the context

`init` adds the model folder to `[change] watch-paths`. Thus a change that edits a source gets the proposal `higher-risk`.

`context --path <file>` adds 1 line, and 1 field with `--json`. They give the element with the deepest id that owns the file (the first id in order, when 2 tie), its parent, the elements that it uses and the elements that use it. With no table `[system]` or no fresh export, there is no line.

The generated agent text gets 1 sentence. It says that the architecture is in the LikeC4 model. An agent reads it through `spec-dna context` or the LikeC4 MCP server, and changes it only inside a change.

### `init`, `adopt` and `upgrade`

`init` asks if the project wants the model. It then finds the candidates: a directory with a package manifest, a Dockerfile, or a service of a compose file. After the person confirms them, it writes:

- a first `.c4` source with the kinds `system`, `container` and `component`, the elements with their `paths`, and 1 view;
- the table `[system]` with the pinned version;
- a target `system` in an existing `Makefile`, or else `scripts/system-build.sh`;
- the `.gitignore` line `/.spec-dna/system.json*`, for the export and its stamp;
- the LikeC4 MCP server in `.mcp.json`, with the pinned version.

`adopt --system` does the same for a project that has spec-dna, in a run of its own ([ADR 0045](0045-the-adopt-flow-and-the-binding-rules.md)). The page of the document type `system` keeps the prose, and the model keeps the structure. `upgrade` prints 1 line for a `standard` or `strict` project with no table `[system]`, and it adds no diagnostic. CI validates the generated source with the real LikeC4.

### What this ADR amends

- [ADR 0008](0008-harness-and-evals.md), "Evals", and [ADR 0011](0011-entry-points.md): `system build` also starts a program that can use the network. `check` does not.
- [ADR 0001](0001-information-model.md), "Diagrams": with the table `[system]`, the LikeC4 sources are canonical for the architecture. A fenced block stays canonical for each other diagram.

### Not in 0.12.0

- A higher class for a change only because it crosses elements.
- Evidence scopes from elements.
- A check of the relations against the imports of the code.

### Consequences

- Good: the diagrams, `check` and `context` read the same model.
- Good: `check` needs no Node and no network.
- Bad: `system build` needs Node 22.24.0 or later. It also needs the network for `npx`, unless LikeC4 is installed.
- Bad: after an edit of a source, SD651 warns until `system build` runs. CI must run `spec-dna system build` before `check`.
- Bad: a source is a path of the code tree of ADR 0024. An edit of it makes a report with no scope stale (SD614).
- Limit: a relation id is not stable across folders, so spec-dna never uses it.
