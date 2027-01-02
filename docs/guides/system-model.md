# The system model

This page lets you keep the architecture of your project in a [LikeC4](https://likec4.dev) model, and lets `spec-dna check` and `spec-dna context` read it. The model is optional. A repository with no table `[system]` in `spec-dna.toml` behaves as in 0.11.0. The decision is [ADR 0063](../adr/0063-the-system-model-is-a-likec4-export.md).

## What LikeC4 does and what spec-dna does

The `.c4` files are the truth. LikeC4 reads them. It makes the diagrams, the site, the preview in your editor and an MCP server for agents. spec-dna does not parse LikeC4 and does not draw.

spec-dna reads a JSON file that LikeC4 exports from the sources, the same way it reads a test report. `spec-dna system build` makes the file and a stamp next to it. `check` and `context` never start Node and never use the network.

## A first model

Make a folder `docs/system` and write a source in it. Each element that owns code names its paths in the metadata `paths`. For a repository that has many parts, a command can write the first draft for you: see [Start with a draft](#start-with-a-draft).

```text
specification {
  element system
  element container
}

model {
  shop = system 'Shop' {
    api = container 'API' {
      description 'The HTTP API'
      metadata {
        paths 'src/api/**'
      }
    }
    db = container 'Database' {
      description 'The data layer'
      metadata {
        paths 'src/db/**'
      }
    }
  }
  shop.api -> shop.db 'reads and writes'
}

views {
  view index {
    include *
  }
  view containers of shop {
    include *
  }
}
```

The view `index` shows the system `shop`. The view `containers` shows the containers of `shop` (`api` and `db`) and the relation between them. `spec-dna adopt --system` writes the same 2 views, and [Start with a draft](#start-with-a-draft) shows them.

Add the table to `spec-dna.toml`. The version of `likec4` is required. The other keys have defaults ([the table `[system]`](../config.md#the-table-system)).

```toml
[system]
likec4 = "1.62.0"
```

Add the export to `.gitignore`, and build it.

```text
/.spec-dna/system.json*
```

```sh
spec-dna system build
```

```console
wrote .spec-dna/system.json (3 elements) and .spec-dna/system.json.stamp: likec4 1.62.0, sources 2137f6064d6bd0bf, export ecd6db04a896d6ed
```

By default, `system build` needs Node 22.24.0 or later. It starts `npx --yes likec4@1.62.0` (the pinned version), validates the sources, and exports them. A model that LikeC4 refuses writes no export, and the command exits with 1. `system build` starts LikeC4 2 times: `likec4 validate` fails on a broken model, and `likec4 export json` does not, so the export alone shows no error. To run another program than `npx`, set `[system] command` ([LikeC4 in a container](#likec4-in-a-container)).

Run `check`. If a tracked code file has no owner, it says so.

```console
spec-dna.toml:1: warning SD653 system-unowned-code: no element owns 1 code file in `src`: `src/tool.rs`; write the paths in the metadata `paths` of an element, or the globs in `[system] ignore`
```

Write the file in the `paths` of an element, or put its glob in `[system] ignore`. Run `system build` again after each edit of a source.

## Start with a draft

`spec-dna adopt --system` finds the parts of your repository and prints the draft of a source. It needs no table `[system]`, and it changes no file unless you give `--write`. It reads the files that git tracks or does not ignore. A part is a directory with a package manifest (`package.json`, `Cargo.toml`, `go.mod` and others) or a `Dockerfile`, or a service of a compose file in the root. The compose file can use anchors and the merge key `<<`: a service line with an anchor (`web: &web`) is a service, and another service can merge it. A service with the root as its build context is a container with no paths. The system has the name of the repository: the name in the URL of the remote `origin`, else the folder of the main checkout. A URL gives a name only if its last part has letters, digits, `.`, `_` and `-`. [The command reference](../commands.md#adopt---system) lists the files and the forms of a compose file that it reads.

### Run it

This tree has the directories `api` (with `go.mod`), `web` (with `package.json`) and `worker` (with a `Dockerfile`), and a `compose.yaml` with the services `web`, `api` and `database`. The service `database` has an image and no build.

```sh
spec-dna adopt --system
```

```text
// Draft of the system model. `spec-dna adopt --system` wrote it.
// A person must edit it: check each title, each path and each description.
// The draft draws no relation. Comments in the model list what the command found.

specification {
    element system
    element container
}

model {
    shop = system 'shop' {
        api = container 'api' {
            metadata {
                paths 'api/**'
            }
        }
        web = container 'web' {
            metadata {
                paths 'web/**'
            }
        }
        worker = container 'worker' {
            metadata {
                paths 'worker/**'
            }
        }
        // image: postgres:16
        database = container 'database'
    }

    // Relations that the command found. Remove the `//` of a line that is true:
    // shop.api -> shop.database 'depends_on in compose.yaml'
    // shop.web -> shop.api 'depends_on in compose.yaml'
}

views {
    view index {
        include *
    }
    view containers of shop {
        include *
    }
}
```

### Read it

The command finds the parts and not their meaning. Each container has the name of its directory as its title, and it has no description. A part that the command does not find is missing, and a directory that is not a part can be there. The draft draws no relation. The comment lines in the block `model` show the relations that the command found in a `depends_on` of the compose file, in the dependencies between the `package.json` files, and in the `path` dependencies of the `Cargo.toml` files. Each one is a guess for you to confirm. A relation of another source, such as a `go.mod`, is not there.

### Write it

The option `--write` writes the draft to `docs/system/model.c4`, or to `model.c4` in `[system] model`. It stops with exit code 1 and changes no file if that folder has a `.c4` or `.likec4` source already, or if `model.c4` exists. It never replaces a file. Edit the file. Remove the `//` of each relation that is true: the line is then a relation of the model. Add a description to each element.

```sh
spec-dna adopt --system --write
```

### Add the table

Add the table to `spec-dna.toml`, in a change with no other file (SD503). The command prints these lines and does not write them.

```toml
[system]
likec4 = "1.62.0"
```

### Build

Build the export, as in [A first model](#a-first-model).

```sh
spec-dna system build
```

### What the draft does not have

The draft has 1 system and a flat list of containers. It has no component, no relation and no view besides `index` and `containers`. If a directory is below another part, the element of the outer directory owns it, and a comment lists it.

## The path convention

The metadata key `paths` of an element has a string or an array of strings. Each string is a glob from the root of the repository. The name of a folder owns every file below it. A parent owns what its children own.

| Code | Name | Finding |
| --- | --- | --- |
| SD651 | `system-export-stale` | The export or its stamp is missing, or it does not match the sources, the pinned version or the export bytes |
| SD652 | `system-export-unreadable` | The export or its stamp cannot be read, or it is not in the form that `system build` writes |
| SD653 | `system-unowned-code` | A tracked code file that no element owns (one line for each top directory). It skips the folder `[evals] dir`, the script of `[system] command` and the globs of `[system] ignore` ([the files that count as code](../diagnostics.md#the-system-model-sd651-to-sd655)) |
| SD654 | `system-path-shared` | 2 elements with the same parent own the same file |
| SD655 | `system-glob-empty` | The `paths` of an element match no tracked file |

Each code is a warning in `standard` and `strict`, and off in `lite`. A key of `[rules]` for the code or for the group `system` makes it an error ([diagnostics](../diagnostics.md)). SD653 to SD655 run only when the export is fresh and readable.

With a fresh export, `context` adds 1 note for a file that an element owns:

```console
<!-- system: shop.api (container "API"); parent shop; uses shop.db -->
```

The note names the element with the deepest id that owns the file, its parent, and the elements that it uses and that use it. `--json` has the same data in the key `system` ([context](../commands.md#the-system-model-of-a-source-file)).

## LikeC4 in a container

`npx` cannot run LikeC4 in some projects. A project can pin another Node version in `devEngines`, and then `npx` stops with `EBADDEVENGINES`. Another machine can have no Node. In these cases, set `[system] command` to a script that runs LikeC4 in a container. The variable `SPEC_DNA_LIKEC4` takes a script in the same way, and it has priority over the key.

```toml
[system]
likec4 = "1.62.0"
command = "tools/likec4"
```

The script `tools/likec4` (mode 755):

```sh
#!/bin/sh
set -eu
here=$(pwd -P)
exec docker run --rm \
  --user "$(id -u):$(id -g)" -e HOME=/tmp \
  -v "$here:$here" -w "$here" \
  node:24-alpine npx --yes --force likec4@1.62.0 "$@"
```

The run of this script with Docker Desktop (Docker 29.7.2), the image `node:24-alpine` and LikeC4 1.62.0 showed these points:

- The container must mount the repository at the same path as the host (`-v "$here:$here"`). spec-dna gives LikeC4 an absolute path of the host in the argument `-o`. With the repository mounted at `/work`, LikeC4 exited with 1 and wrote no file.
- Use `pwd -P`, not `$PWD`. spec-dna gives `-o` the real path of the repository. The script with `pwd -P` worked from the root, from a sub-folder and from a path with a symbolic link. The script with `$PWD` worked from the root and from a sub-folder, and it failed from a path with a symbolic link: LikeC4 exited with 1.
- `--user` makes the container run as you, not as root (`id -u` gave 0 without the flag). With `--user`, the container needs `-e HOME=/tmp`: without it, `npx` could not write its folder `/.npm`, and the run exited with 1.
- The container reads the `package.json` of the repository, because the repository is its working folder. With the pin `"devEngines":{"runtime":{"name":"node","version":"^12.0.0","onFail":"error"}}`, the script with no `--force` exited with 1 and `EBADDEVENGINES`. With `npx --force` it wrote the export. The Node of the image runs LikeC4, so the script has `--force`.
- The version in the script must be equal to `[system] likec4`. spec-dna writes the value of `likec4` in the stamp, and it does not read the script.
- The 2 starts of `system build` with this script took about 1 minute in this run.

If the script has a code extension, such as `tools/likec4.sh`, SD653 does not report it when `[system] command` names it. Write the path with a `/`: a value with no `/` names a program on `PATH`.

The export of this script and the export of the LikeC4 of the machine had the same bytes for the same model. `spec-dna system build --check` gave exit 0 in both directions: an export that the container made, checked with the machine, and the reverse.

## In CI

By default the export is not in git, so CI makes it before `check`. To commit it, see [CI with a committed export](#ci-with-a-committed-export). The job needs Node 22.24.0 or later, unless `[system] command` or `SPEC_DNA_LIKEC4` names another program.

```yaml
- uses: actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce # v7.2.0
  with:
    node-version: "22.24.0"
- run: spec-dna system build
- run: spec-dna check --base origin/main
```

Without the build step, SD651 warns. To make it an error, set `SD651 = "error"` in `[rules]`. This repository runs the build in its self-check job: see `.github/workflows/ci.yml` and its model in `docs/system`.

## CI with a committed export

A project can commit the export and its stamp. Set `tracked = true` in `[system]`:

```toml
[system]
likec4 = "1.62.0"
tracked = true
```

Run `spec-dna system build`, and commit `.spec-dna/system.json` and `.spec-dna/system.json.stamp` with the sources. Do not ignore them in `.gitignore`: `system build` warns if git ignores one of them, because a clone then has no such file. Each pull request that edits a source must carry the new export.

Then 2 CI jobs are possible:

- `spec-dna check` reads the export of the clone. It starts no program and needs no Node, so the clone has no SD651.
- `spec-dna system build --check` needs Node, unless `[system] command` or `SPEC_DNA_LIKEC4` names another program. It runs LikeC4 into a temporary file and compares the elements and the relations with the committed export. It exits with 0 if they are equal, and with 1 and the first difference if not. It proves that the elements and the relations (source, target and title) of the export are those of LikeC4, also if a person edited the export and made its stamp again. It compares no relation kind, no technology of a relation and no view. `check` alone cannot prove this.

```yaml
- uses: actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce # v7.2.0
  with:
    node-version: "22.24.0"
- run: spec-dna system build --check
- run: spec-dna check --base origin/main
```

A pull request can skip the run of LikeC4 when the files of the model, the export, the stamp, the table `[system]` and the script are the same as at the target branch. Give the target branch to `--base`:

```yaml
- run: spec-dna system build --check --base origin/main
```

The command compares these with their state at `origin/main`: each file below the model folder (any file, also one that git ignores), the export, the stamp, the table `[system]` and the script of `[system] command` (if it has a `/`). If all are equal, it does not start LikeC4, and it prints that it skipped. If 1 differs, it prints which one and runs the whole check. A hand edit of the export without a new stamp fails at the first step. A hand edit with a new stamp differs from the export of `origin/main`, so the whole check runs and fails. The skip is safe only if `origin/main` itself passed `system build --check`, so keep the whole check on the target branch. The command does not compare the program that the script starts, the version of Node, `SPEC_DNA_LIKEC4`, `NODE_OPTIONS` or a `devEngines` key of a `package.json` above the model folder. It cannot see a file outside the model folder. So it runs LikeC4 when the folder has a link, a submodule, a configuration script (`likec4.config.mjs` and similar) a path with a backslash below the folder, or a configuration file of LikeC4 that is not safe, because each can make LikeC4 read such a file, and a change of that file changes the result. It also runs LikeC4 when the export has the text `file://`, because LikeC4 writes the absolute path of the folder there. A configuration file has a name that starts with `likec4.config` or `.likec4`. It is safe only if it is valid JSON (`.json` or `.likec4rc`, with no comment) and the keys of its top level are all in this list: `$schema`, `name`, `title`, `contactPerson`, `exclude` and `implicitViews`. A script, a `.jsonc` file and any other key (such as `include` or `extends`) run LikeC4. With `core.autocrlf=true`, an unchanged checkout never skips. On the repository of spec-dna, one skip took 40 to 49 ms and one whole check took 939 to 965 ms (5 runs each, one machine, LikeC4 1.62.0). [system build --check --base](../commands.md#system-build---check---base) gives the rules and the limits.

`--check` does not compare the ids of the relations, because an export of 0.12.1 has other ids than the export that `system build` writes now. It does not compare the views.

`system build` gives each relation an id that depends only on the model, so a build of the same sources in any folder gives the same export and the same stamp, unless the model has a local icon, a relative link that leaves the folder of the model or a view with no name, or an id of LikeC4 has only digits. LikeC4 writes an absolute path for the icon and the link, an id that depends on the folder for the view, and another order of the relations for the id, as in 0.12.1 ([The relation ids](../commands.md#the-relation-ids)). A worktree or a clone with another name does not change the export in a diff. An export of 0.12.1 stays fresh for `check` and `--check` until the next `system build`, which rewrites its relation ids. That diff has this one change ([The relation ids](../commands.md#the-relation-ids)). If an id is also in another place of the export, the build writes the export of LikeC4 as it is and warns.

The stamp holds the hash of the bytes of the sources. A checkout that changes the line ends of the sources (`core.autocrlf`) gives SD651. Pin the line ends of the model folder in `.gitattributes`:

```text
docs/system/** text eol=lf
```

## The model and the document type `system`

A document of type `system` ([types](../types.md)) keeps the prose: why the parts are as they are. The model keeps the structure: the parts, their paths and their relations. Do not copy a diagram or a list of parts into the page. Link the page to the model, and let the diagram come from the sources.

## Limits

- By default, `system build` needs Node 22.24.0 or later. It needs the network (for `npx`), unless LikeC4 is installed and `SPEC_DNA_LIKEC4` or `[system] command` names it.
- A relation id of LikeC4 changes when the folder changes. `system build` replaces it with an id that does not depend on the folder, and no check reads it. The absolute path of a local icon or of a link that leaves the folder of the model, the id of a view with no name and the order of the relations when an id of LikeC4 has only digits still change with the folder. A check reads the source, the target and the title.
- After an edit of a source, SD651 warns until `system build` runs. A source is code to a test report with no scope, so an edit of it can make that report stale (SD614).
- spec-dna 0.11.0 and older stop with exit code 3 on a `spec-dna.toml` that has the table `[system]`. Pin the version that you run.
- Not in this release: a higher class for a change that crosses elements, evidence scopes from elements, and a check of relations against the imports of the code. `init` does not write a first model yet ([issue 348](https://github.com/AlexGavrilov939/spec-dna/issues/348)). `adopt --system` writes a draft of the structure ([Start with a draft](#start-with-a-draft)), and not the relations.

Next: [Upgrade spec-dna](upgrade.md).
