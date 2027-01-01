---
status: accepted
---

# 0064. The system model in a real project

Status: accepted under the owner's word of 2027-01-01.

## Context and Problem Statement

[ADR 0063](0063-the-system-model-is-a-likec4-export.md) made the LikeC4 model the system model of a project. 2 private projects wrote such a model by hand after 0.12.0. Both met the same 4 problems:

- The export and its stamp are not in git, so a fresh clone and a CI job with no Node have SD651 and cannot check the model.
- `system build` runs `npx`. A project that pins another Node version in `devEngines` gets `EBADDEVENGINES` from `npx`. The only way out is the environment variable `SPEC_DNA_LIKEC4`.
- The first `.c4` source is written by hand.
- SD653 reports code that a tool generates, and 1 fix text and the first example of the docs are not true.

Runs of LikeC4 1.62.0 gave these facts about the export:

- 2 exports of the same sources are byte-equal, also when the command starts in another folder.
- A copy of the sources in another folder gives an export that is equal in `specification`, `project` and `elements`. Only the ids of the relations differ, in the object `relations` and in the edges of each view. The relations of the 2 exports are equal when the id is left out.
- `likec4 export json` has no option that fails on a model with errors. `likec4 validate` is a separate start.

## Decision Outcome

Decision: 4 changes answer the 4 problems, in this order. Each change is merged before the next one starts. A tree with no table `[system]` behaves as in 0.12.0.

### 1. A tracked export and `system build --check`

The table gets the key `tracked`:

```toml
[system]
tracked = true   # the export and its stamp are files of git (default: false)
```

With `tracked = true`:

- `system build` replaces the export and the stamp although git tracks them. It does not warn that git does not ignore them. It warns if git ignores one of them, because a clone then has no export.
- `check` reads the export and the stamp of any clone. It starts no program, so a clone with no Node has no SD651.

`spec-dna system build --check` changes no file of the tree. It does these steps and stops at the first that fails, with exit code 1 and 1 line that names the first difference:

1. It reads the export and the stamp as `check` does. It reports the cause of SD651 or SD652.
2. It runs `likec4 validate` and `likec4 export json` as `system build` does. It writes the export of LikeC4 to a temporary file in the folder of the export, and removes the file at the end.
3. It compares the part of the 2 exports that spec-dna reads: the elements with all their fields, and the relations as the sorted triples of source, target and title. The ids of the relations, the views and the other parts are not compared, because the ids are not stable across folders and spec-dna reads no view.

If no difference is found, it exits with 0. `--check` needs Node, as `system build` does. `check` says if the export is fresh, and `--check` says if the elements and the relations of the export are those of LikeC4. CI runs both.

### 2. The runner

The table gets the key `command`: the program that runs LikeC4. It takes the same arguments as `likec4`. A value with a `/` is a path from the root of the repository. A value with no `/` is a name for the search path. The order is: the environment variable `SPEC_DNA_LIKEC4`, then the key `command`, then `npx --yes likec4@<version>`.

If `npx` is the runner, the run fails, and its output has `EBADDEVENGINES`, the message says that `npx` refused the Node version of the project. It names the key `command`.

`system build` starts LikeC4 2 times, for `validate` and for `export json`, because the export does not fail on a broken model. The page of the system model says this. It gets a section "LikeC4 in a container" with a script of about 10 lines, and it names the flag that a container needs.

### 3. A first draft of the model

`spec-dna adopt --system` finds candidates and prints the draft of a `.c4` source: a directory with a package manifest, a directory with a `Dockerfile`, and a service of a compose file. The draft has a specification, 1 element for each candidate with its `paths`, and 2 views: `index` for the system and `containers` for its containers. The draft has no relation. It lists the `depends_on` of the compose file and the dependencies between the manifests of the repository as comments, for the person to confirm.

The command writes the file only with `--write`, and only if the model folder has no LikeC4 source. It writes the file `<model>/model.c4` and nothing else. It does not edit `spec-dna.toml`: the output says which lines to add. CI validates the draft of a fixture with the real LikeC4 of the pinned version.

`init` and the line of `upgrade` stay in issue #348.

### 4. Fewer false findings

- SD653 skips the files that spec-dna generates. The first such folder is the folder `evals` that `init` writes. The page of the check names the files that count as code.
- The fix text of SD652 no longer says "not a regular file" for a case that it does not cover.
- The first example of the page of the system model gets a view that shows the containers.

### What this ADR amends

[ADR 0063](0063-the-system-model-is-a-likec4-export.md):

- "Git does not track the export or its stamp" is the default. The key `tracked` changes it.
- The LikeC4 command has a third source, the key `command`.
- `system build` takes the option `--check`.

### Not in 0.12.1

- A check of the relations of the model against the code or against a compose file.
- A relation to a nested package.
- An evidence scope for a Markdown file that a test reads.

### Consequences

- Good: a clone and a CI job with no Node can run `check` on the model. CI with Node can prove that the elements and the relations of the committed export are those of LikeC4.
- Good: a project that cannot use `npx` can run LikeC4 in a container.
- Bad: an export in git changes in each pull request that edits a source, and the pull request must carry the new export.
- Bad: the sources are hashed as bytes. A checkout that changes the line ends of the sources (`core.autocrlf`) gives SD651. The project must pin the line ends of the model folder in `.gitattributes`.
- Limit: a relation id is not stable across folders, so `--check` never compares it.
