# Troubleshooting

This page lets you find the cause and the fix of the frequent stops of a new user. Each section starts with the message. [Diagnostics](diagnostics.md) gives each diagnostic code, and [Commands](commands.md#exit-codes) gives the exit codes.

## Install

### install: the folder does not exist

```text
install: /Users/you/.local/bin/INS@aoSeXv: No such file or directory
```

The folder `~/.local/bin` does not exist. The message above is the message of macOS. On Linux, the message of `install` is different. Make the folder, then run `install` again:

```sh
mkdir -p ~/.local/bin
```

Make sure that `~/.local/bin` is on your `PATH`.

### macOS does not start the binary

Apple does not notarize the macOS binaries. `curl` does not set the quarantine attribute, but a browser does. For a binary that you downloaded with a browser, remove the attribute:

```sh
xattr -d com.apple.quarantine spec-dna-0.6.1-aarch64-apple-darwin
```

## Start

### No spec-dna.toml

```text
spec-dna: no spec-dna.toml at /path/to/repo; run `spec-dna init`
```

The command runs in a repository with no configuration. Run `spec-dna init` in the root of the repository. The exit code is 3.

### Not inside a git working tree

```text
spec-dna: /path/to/folder is not inside a git working tree; spec-dna reads documents through git
```

spec-dna reads the documents through git. Run it in a git repository, or run `git init` first. The exit code is 3.

### The pin and the binary have different versions

```text
spec-dna: spec-dna.toml pins version 0.8.2, but this binary is 0.10.1.
  To use 0.8.2, install it as <versions>/0.8.2/bin/spec-dna, and spec-dna runs it for this tree, unless this tree builds the binary of its own version (docs/quickstart.md#keep-2-versions):
    cargo install --locked --git https://github.com/AlexGavrilov939/spec-dna --tag v0.8.2 --root "<versions>/0.8.2" spec-dna
  To move the project to 0.10.1, run `spec-dna upgrade`.
```

The message shows the real folder of the versions where spec-dna knows it, else the text `<versions>`. If `spec-dna.toml` has the sum of the asset of this binary, the message also gives the download link and the sum.

Each project pins one version in `spec-dna.toml`, so each person and CI get the same result. The message gives 2 fixes:

- Install the pinned version in the folder of the message ([Keep 2 versions](guides/upgrade.md#keep-2-versions)). Then each command in that work tree runs the binary of the pin, and no upgrade is needed. The `cargo install` line has `--root`, so it does not write the binary on `PATH`.
- Move the project to the version of the binary with `spec-dna upgrade`. Commit the result as a change of its own ([Upgrade](quickstart.md#upgrade)).

The exit code is 3. `check`, `classify`, `status`, `next`, `finish`, `init` and the other commands of [the first row](commands.md#the-binary-of-the-pin) stop in this way, also in the profile `lite`. `status` and `next` print nothing on stdout, also with `--json`. A newer pin, a pin before 0.8.0 and a pin that is not 3 numbers have the message of 0.8.2, with `cargo install --locked --force` and no `--root`.

Use these checks when the command still stops or runs the wrong binary:

- The pin has 3 numbers, is 0.8.0 or later, and is older than the binary. A newer pin and a pin before 0.8.0 keep the exit code 3.
- The file is `<versions>/<pin>/bin/spec-dna`, and it has the execute mode. If it exists and cannot start, the exit code is 4, and the message names the file. The exit code is also 4 for a file that is empty, or that starts with no script line (`#!`) or program header.
- `SPEC_DNA_VERSIONS` is an absolute path, or it is not set. A relative path gives no folder. `XDG_DATA_HOME`, `HOME` and `LOCALAPPDATA` must be absolute paths too.
- The binary of the checkout of spec-dna itself (a tree binary) runs no other binary. It also reads no file of the folder of the versions. A file there that is no program gives the exit code 3 for `check`, `status` and `next`, not 4. A read command such as `context` gives the warning below. The message has the same text as with no file.
- The binary that you started is not the file in the folder. A binary that finds its own canonical path in `SPEC_DNA_DISPATCHED` runs no other binary, and it stops with the message above.

A read command, such as `context`, does not stop on a different pin. [The second row](commands.md#the-binary-of-the-pin) lists the others. It prints a warning of 2 lines on stderr and runs the rules of this binary:

```text
spec-dna: warning: spec-dna.toml pins 0.8.2, this binary is 0.10.1; this output follows the rules of 0.10.1
  install 0.8.2 for its rules: <versions>/0.8.2/bin/spec-dna
```

The first line names the rules that answered. The second line gives the next step:

- A tree binary: `this is a tree binary; it runs no binary of the pin`.
- A pin that is not 3 numbers: run `spec-dna upgrade`.
- A newer pin: install that version on `PATH`.
- A pin of 0.8.0 or later, older than the binary: install the pin in `<versions>/<pin>/bin/`. Then the command runs the binary of the pin.
- A pin before 0.8.0: run `spec-dna upgrade`.

The stdout and the exit code are those of this binary. A pin key in quotes (`"spec-dna" = "0.8.2"`) selects the binary of the pin as a key with no quotes does.

## check

### Each document gives SD303

```text
docs/adr/0001-use-postgres.md:1: error SD303 type-invalid: the document has no type: ...
```

No root or layer folder gives a type to the folder of the document. A mature repository keeps its folder names, so map each folder to a type with a root in `spec-dna.toml`:

```toml
[[roots]]
path = "docs/adr"
type = "decision"
```

[The adoption guide](guides/existing-repo.md#run-init-on-your-folders) gives the steps, and [example 2](../examples/existing-repo/README.md) shows the result.

### SD304: a decision has its status in the text

```text
docs/decisions/0001-use-sqlite.md:1: error SD304 status-invalid: type `decision` needs a `status` (proposed, accepted, superseded, rejected)
```

spec-dna reads the status from the front matter only. Many ADRs keep the status in a `## Status` section, and spec-dna does not read that section. Add the status in front matter at the top of the file:

```md
---
status: accepted
---
```

If the old documents use other status words, map them with `status-map` of the root. If each document of a root has the same status, set `status` of the root ([Configuration](config.md#keys)).

### SD306 after spec-dna new

```text
docs/decisions/storage.md:8: error SD306 placeholder-left: the template placeholder `{{The problem in 2 or 3 sentences.}}` is still in the document
```

`spec-dna new` writes a document from a template. Replace each `{{...}}` placeholder with your text.

### No base for the change checks

```text
note: no base for the change checks; pass --base <rev>, or run git remote set-head origin <branch>, or set [change] base
```

The change checks compare a branch with its base. The default base is `origin/HEAD`, and a repository with no remote, or a new clone, can have no `origin/HEAD`. Do one of these steps:

- Run `git remote set-head origin <main branch>`.
- Give `--base <rev>`.
- For a repository with no remote, set `base` in the `[change]` table of `spec-dna.toml` ([Configuration](config.md)).

Without a change policy (`[change] policy = "none"`), these checks do not run.

### The base is not a commit

```text
spec-dna: base `origin/main` is not a commit here; fetch it first (a depth-1 fetch of the base commit is enough)
```

The clone does not have the base branch. This is frequent in CI, because a checkout fetches one commit by default. Fetch the base branch, or check out with `fetch-depth: 0` ([CI](guides/ci.md#the-job)). The exit code is 3.

### SD503: the configuration is not alone

```text
spec-dna.toml:1: error SD503 config-not-alone: the change edits spec-dna.toml and 4 other files (first: `docs/decisions/storage.md`); a configuration change must be a change of its own
```

A change of `spec-dna.toml` changes the rules of `check`. Thus a change of `spec-dna.toml` must not include documents or code. Commit `spec-dna.toml` in a change of its own.

### SD921: requirements changed with no intent

```text
docs/requirements/valves.md:8: warning SD921 truth-changed-without-change: requirements changed `overflow`, and no file of the intent folder changed
```

The project has a change policy, and the change edits a requirement with no intent folder. Start the change with `spec-dna new intent <slug>` in the same pull request ([the change guide](guides/change.md)). A move that keeps the text of each requirement gives no SD921.

### A clone reports errors in `.spec-dna/accepted/`

```text
.spec-dna/accepted/sensor-timeout.toml:1: error SD935 record-edited: the archive file `.spec-dna/accepted/sensor-timeout.toml` has no `docs/intent/sensor-timeout/acceptance.toml` in the base or in the commits of the branch, so no `finish` moved it; run `spec-dna accept` and `spec-dna finish`
note: 1 archive file(s) that the diff adds have no folder record in the base or in the commits of the branch, as after a squash merge or a merge commit; if their changes merged before, the base 3f2a9c1b7e0d is older than the default branch: pass --base <the tip of the default branch>, or run git remote set-head origin <branch>
```

`check` compares the branch with its base, and the default base comes from `origin/HEAD`. In a clone of a local checkout, `origin/HEAD` is the default branch of that checkout, and that branch can be old. Each squash commit or merge commit that came after it then looks like work of the branch. Its archive files look new, and `check` gives SD935 for each one. `check` also gives SD929 where a later commit edited a path that the record lists.

The note names the base that `check` used. Do one of these steps:

- Pass a base that holds the merged work, such as a branch of the source checkout that is current: `spec-dna check --base origin/<branch>`. The default branch of the clone does not help when it is the old base itself.
- Run `git remote set-head origin <branch>`, then run `check` again.

Do not run `git remote set-head origin --auto`. It reads the default branch of the source checkout, so the base stays old. A plain clone of a current checkout gives no such error. If the changes did not merge before, the errors are right: [SD935](diagnostics.md#the-acceptance-record-sd927-to-sd935) gives the fix.

## Changes

### approve made no commit

```text
spec-dna: no approval commit was made: ...
```

`spec-dna approve` ends with exit code 0 only when it made a commit ([approve](commands.md#approve)). The text after the colon gives the cause. Run the command in a terminal of your own, on the branch of the change.

- `HEAD is detached`: switch to the branch, or end the rebase.
- `already has the status` or `already acknowledged`: nothing is left to approve here. Check the branch in the message: another checkout can have the change that you mean.
- `git commit failed`: read the output of git above the message. A hook or the signing stopped the commit. For `gpg failed to sign the data` with no terminal, run `export GPG_TTY=$(tty)` and try again.
- ``committing `<path>` `` and nothing more: a hook or the signing waits for input, for example in a window of a pinentry. Answer it, or press Ctrl-C and run the command again.
- `git ended with success and made no commit`: a hook took the commit away. Fix the hook. `approve` writes the old text back to the working tree and to the index, and the message says so, so run `approve` again. If the message says that it could not restore the index, run `git restore --staged <path>` for the file of the artifact. Do not commit that text by hand: such a commit is no approval commit.
- `gives no approval: a commit hook changed it`: follow the 2 git commands of the message, then fix the hook.

### No root takes an intent

```text
spec-dna: no root takes a `intent`; add a root to spec-dna.toml or use --root
```

Each root of the project has one type, so no root can hold an intent folder. Add a mixed root for the changes ([the adoption guide](guides/existing-repo.md#turn-on-the-change-process)). The exit code is 2.

### finish stops at a step

```text
spec-dna: finish `sensor-timeout` stopped at step 5: a requirement that the change adds or changes has no evidence (...); nothing changed
```

`finish` stops at the first step that fails, and it changes nothing. The lines before this message give the cause. At step 5, add a `covers: <requirement id>` comment in a test file for each requirement of the delta. `spec-dna next <slug>` lists the open steps ([example 3](../examples/one-change/README.md)).

## Known limits

- The compare of area names changes only the letters A to Z. `Été` and `été` are 2 areas for `areas`, `new` and `mv`.
- On a file system that ignores case, a folder whose name on the disk differs in case from the name in `areas` is the same folder for the system. `new` and `mv` compare the path that you give, not the name on the disk, so they can stop for a path that the disk would accept.
- A rename that changes only the case of an area (`valves` to `Valves`) needs 2 steps. First, write the new name in `areas`, because `mv` stops for a path whose area differs from a name of `areas` only in case. Then run `spec-dna mv` through a temporary name: each document goes to a temporary area, then to the new area. On a file system that ignores case, a one-step move stops with `already exists`.

Next: [Concepts: layout and pyramid](concepts.md).
