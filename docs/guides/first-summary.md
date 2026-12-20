# The first summary of a project

This page lets you add the first summary to a project that has none. It takes 2 pull requests: the layer, then the area folder and the summary. [Types](../types.md#summary) describes the summary. [ADR 0028](../adr/0028-roll-up-and-summaries.md) holds the rules of the roll-up.

## Before you start

- Use the profile `standard` or `strict`. In `lite`, the roll-up codes SD641 to SD649 are off, and `init` writes no layer `summaries`.
- The project has the layer `requirements`, and at least one active requirement.
- Start each pull request from a clean working tree on a new branch.

## Why 2 pull requests

The layer `summaries` is an edit of `spec-dna.toml`. SD503 reports a pull request that edits `spec-dna.toml` and any other file. SD503 compares the whole pull request with its base, not each commit. Thus 2 commits in one pull request do not help:

- `check --staged`, and a hook that runs it, passes on each of the 2 commits.
- `check --base <main branch>`, which CI runs, reports SD503 as an error on the pull request.

No option of `spec-dna.toml` changes this, and the guide asks for none. Put the layer in a pull request of its own.

## Pull request 1: the layer

```sh
git switch -c add-summaries-layer
spec-dna layer add summaries
spec-dna check
git add spec-dna.toml
git commit -m "chore: add the layer summaries"
```

`layer add summaries` writes the table `[layers.summaries]` with `types = ["summary"]`. Open the pull request and merge it.

## Pull request 2: the area folder and the summary

An area is a folder under the folder of the layer `requirements`, for example `docs/requirements/valves/`. The summary of that area is the file `docs/summaries/valves.md`. Start from the merged base:

```sh
git switch main
git pull
git switch -c first-summary
```

First, make sure that the area folder exists and holds active requirements. If your requirement documents are in one flat folder, move one document into an area folder. `mv` keeps the old id as an alias:

```sh
spec-dna mv requirements/closing docs/requirements/valves/closing.md
```

Do not add a new requirement only to make an area. With `[change] policy` other than `none`, a new requirement needs the folder of a change in the same pull request (SD921). A move that keeps the text of each requirement gives no SD921.

Second, write the summary:

```sh
spec-dna new summary valves
```

The command writes `docs/summaries/valves.md`. Its front matter has the field `rests-on`, with one pin for each active requirement of the area. The pins use the tree as it is now, so run the command after the move.

Third, replace the placeholder of the body with 1 to 3 short paragraphs. They state what the requirements of the area say, as one text. Do not edit the front matter by hand.

Fourth, run the check against the base:

```sh
spec-dna check --base origin/main
```

The summary must give no new finding. A placeholder that is left gives SD306.

Last, commit the move and the summary in one commit, or in 2 commits, and open the pull request.

Each later edit of a requirement of the area makes the summary stale (SD641). Edit the text of the summary if its meaning changes, then run `spec-dna refresh summaries/valves`. If the text still holds, run `spec-dna refresh summaries/valves --holds`. [commands.md](../commands.md#refresh) gives the options.

## Errors of the first summary

| Message | Cause | Fix |
| --- | --- | --- |
| `no layer of spec-dna.toml has type summary` | The layer is not in `spec-dna.toml` yet | Pull request 1 |
| `the layer requirements has no folder ...` | The area is not a folder of the layer `requirements` | The first step of pull request 2 |
| SD503 on a pull request | The pull request edits `spec-dna.toml` and a document | Move the layer to a pull request of its own |
| SD644 on an existing summary | The path of the summary names no area | Move the summary to the path of an existing area, or delete it |
| SD642 after a new requirement | The new requirement has no pin | Edit the summary, then `spec-dna refresh <id>` |
| SD649 on a new summary | The area has no active requirement, or its source is at the root of its layer, in no area | Make a requirement of the area active, then `spec-dna refresh <id>`. Or move the source into a folder of the area with `spec-dna mv`. Or write `SD649 = "off"` under `[rules]` for the project ([types.md](../types.md#a-summary-with-no-pin)) |

A summary can also cover the decisions or the research documents of an area. For this, set `rolls-up` on the layer `summaries` ([config.md](../config.md)).

Next: [Troubleshooting](../troubleshooting.md).
