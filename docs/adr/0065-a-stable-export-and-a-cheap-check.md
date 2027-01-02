---
status: accepted
---

# 0065. A stable export and a cheap check

Status: accepted under the owner's word of 2027-01-02.

## Context and Problem Statement

[ADR 0064](0064-the-system-model-in-a-real-project.md) let a project keep the export of its system model in git. 2 private projects did this after 0.12.1. They found 3 problems:

- A build of the same sources in another folder gives other bytes. The ids of the relations differ, and the views name the relations by these ids. A build in a git worktree, or in a clone with another name, rewrites the committed export and the stamp. The export is then in each diff by accident.
- `system build --check` starts LikeC4 2 times. It needs Node and takes a few seconds, also when the pull request changes no source of the model.
- `adopt --system` reads a compose file that uses the merge key `<<` and anchors as if it had no such service. It drops the `depends_on` of a service whose build context is the root of the repository. It names the system after the folder of the checkout, which is a worktree name in a worktree. SD653 reports the script that `[system] command` names as code with no owner.

Runs of LikeC4 1.62.0 gave these facts about the export:

- The same sources in 3 folders give 3 exports that differ only in the ids of the relations: the keys of the objects `relations` and `deployments.relations`, the field `id` of each relation and the lists `relations` of the edges of each view. The ids of the edges, the nodes and the views are the same, for a model in which each view has a name (see "Consequences").
- The order of the relations in the object is the order of the sources, except that a key of only digits comes first. So the order can differ between folders.

## Decision Outcome

Decision: 3 changes answer the 3 problems, in this order. Each change is merged before the next one starts. A tree with no table `[system]` behaves as in 0.12.1.

### 1. A stable export

`system build` replaces the id of each relation of the export with an id that depends only on the model. It does this before it writes the export and computes the stamp. The new id is the letter `r` and the first 16 hexadecimal digits of the SHA-256 of the text of the relation without its id. If 2 relations have the same text, the hash also takes the position of the relation among these. It replaces the id in the 4 places above, and nowhere else. The rest of the export stays as LikeC4 wrote it.

If an id of a relation is also in another place of the export, the build cannot know what that place means. It then writes the export of LikeC4 as it is and prints 1 warning on the standard error. This is the behaviour of 0.12.1.

A build in any folder of the same sources gives the same export and the same stamp, unless the model has a local icon, a relative link that leaves the folder of the model or a view with no name, or an id of LikeC4 has only digits: LikeC4 writes an absolute path for the icon and the link, an id that depends on the folder for the view, and another order of the relations for the id. An export of 0.12.1 that is in git stays valid: `check` and `system build --check` do not read the ids. The next `system build` rewrites it. `upgrade` says this in 1 line when the committed export has an id of another form.

### 2. A cheap check before a merge

`spec-dna system build --check --base <rev>` reads the export and the stamp as `--check` does. Then it compares these with their state at `<rev>`: the sources of the model, the export, the stamp, the table `[system]` and the script that `[system] command` names, if the value has a `/`. If all are equal, it does not start LikeC4. It prints that it skipped and why, and it exits with 0. If one is different, or `<rev>` cannot be read, it runs the whole check and prints which item differed.

The skip assumes that `<rev>` itself passed the whole check. The docs say so. A hand edit of the export, also with a new stamp, differs from `<rev>`, so the whole check runs and fails. The skip does not compare the program that the script starts, the version of Node or the variable `SPEC_DNA_LIKEC4`.

### 3. The draft

- `adopt --system` reads a compose service that has the merge key `<<` with an alias or a list of aliases, and the anchors of mappings. The keys of the service win over the keys of the anchor.
- A service whose build context is the root of the repository becomes a container with no `paths`, and its `depends_on` stay in the draft.
- The name of the system is the name of the repository: the last segment of the URL of the remote `origin`, without `.git`. With no such remote, it is the name of the folder of the main checkout, not of a worktree.
- SD653 does not count the script that `[system] command` names as code with no owner.

### What this ADR amends

[ADR 0064](0064-the-system-model-in-a-real-project.md):

- "A relation id is not stable across folders": the export that `system build` writes has stable ids. `--check` still does not compare them, because an export of 0.12.1 has other ids.
- `system build --check` takes the option `--base`.

[ADR 0063](0063-the-system-model-is-a-likec4-export.md): "In another folder, the relation ids differ" is true of the export of LikeC4. It is not true of the export of `system build`.

### Not in 0.12.2

- A comparison of the views by `--check`.
- A check of the relations of the model against the code or against a compose file.
- A run of LikeC4 once, not twice, in `system build`.

### Consequences

- Good: a build in any folder gives the same bytes, for a model with no such absolute path, so a worktree or a clone does not change the export in a diff.
- Good: a pull request that changes no source of the model gets the check in a few milliseconds, with no Node.
- Bad: the first build after the upgrade rewrites the ids of an export of 0.12.1. The diff has that one change.
- Limit: the skip is as safe as the check of the base. A base that never passed the check makes the skip false.
- Limit: LikeC4 1.62.0 writes an absolute path into the export for a local icon and for a link that leaves the folder of the model. It gives a view with no name an id that depends on the folder. It puts a key of only digits first in an object. Such an export still depends on the folder, as in 0.12.1, and so does the id of a relation that has such a link.
- Limit: the ids are stable for 1 version of LikeC4. Another version can put a relation id in another place of the export. The build warns then, and it writes the export of LikeC4.

## Amendments

### 2027-01-02: the files of the model

Status: accepted under the owner's word of 2027-01-02.

The check of section 2 found that LikeC4 reads more than the sources that the stamp hashes. It also reads the files of its configuration (such as `.likec4rc` and `likec4.config.mjs`), any other file below the folder of the model, and the files that a configuration names with `include` or `extends`. An edit of one of them gave a skip that the whole check would fail. This rule applies in place of "the sources of the model" in section 2:

- The item "the files of the model" is each file below the folder of the model, not only a source. The files of the commit and the files on the disk, also a file that git ignores, must be equal.
- A symbolic link or a submodule below the folder makes the item differ.
- A configuration file of LikeC4 (a file whose name starts with `likec4.config` or `.likec4`) makes the item differ if it is a script, because a script can import a file outside the folder. It also makes the item differ unless its name ends in `.json` or is `.likec4rc`, and it is valid JSON with only these keys at the top level: `$schema`, `name`, `title`, `contactPerson`, `exclude` and `implicitViews`. Another key, such as `include` or `extends`, lets LikeC4 read a file outside the folder, and a key that is not known can do the same. A file with a backslash in its path below the folder makes the item differ, because LikeC4 takes the name of a file after the last `/` or `\`.
- The item of the export also differs if the export has the text `file://`. LikeC4 writes an absolute path of the folder there, for a local icon or for a link that leaves the folder, so the whole check can fail in another folder.
- The executable bit of the script (the bit of the owner, as git reads it) is part of the item of the script.

The stamp and SD651 still hash only the sources, as in 0.12.1. A file outside the folder that LikeC4 reads in another way is not compared. This is a limit.
