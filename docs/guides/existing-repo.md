# Adopt spec-dna in an existing repository

This page lets you add spec-dna to a repository that already has documents. `init` does not move or edit them. `adopt` moves and edits documents, only as your answers file says. The gate reports only the problems that a change adds, so the old problems do not block your work. [Quickstart](../quickstart.md) gives the install.

## Before you start

- Install the spec-dna binary and git ([quickstart.md](../quickstart.md#install)).
- Start from a clean working tree on a new branch.
- If `CLAUDE.md` is a symbolic link to `AGENTS.md`, replace it with a file that holds the line `@AGENTS.md`, and commit it. `init` writes through no link.
- Find the folders that hold your documents: specs, decisions, guides, runbooks, post-mortems and research.

## Run init on your folders

```sh
spec-dna init
```

`init` detects the document folders, their types, the tests, the agent files, CI and the hooks. Then it asks its questions with the detected answers as defaults. These answers have the largest effect on an existing repository:

- **Profile.** In `lite`, only the structural errors fail `check`, such as an invalid front matter or an edit of an accepted decision. Most other codes are warnings, and some are off. [profiles.md](../profiles.md) gives each code. Use `lite` for the first weeks. Move to `standard` later.
- **Layer graph.** `init` proposes `small` for fewer than 30 documents and `default` for 30 documents or more. The small graph has no layer for `interface`, `procedure` and `research`. For each of these types that a detected root has, `init` adds the layer and prints a note. The graph `default` has these layers from the start.
- **Change policy.** Answer `none` to start with no change process. The layers and their checks still work.
- **Roots.** `init` shows each detected folder and its type. Accept it, drop it or edit it, for example `type=requirements status=active`. A root of one type gives that type to each document in it, so no document needs a `type:` field. Examine the proposal: `init` can propose one root for all of `docs/`, with one default type. Give each folder its own root, as in [example 2](../../examples/existing-repo/README.md).
- **Budgets.** The question shows the number of documents over the hard budget at each level. `relaxed` doubles the budgets.

`init` shows a preview of each file. With a terminal, it writes nothing before you confirm. Without a terminal, it writes at once, so use `--dry-run` to see the preview only. [init.md](../init.md) gives each question.

Your folders keep their names. A root maps a folder to a type, for example `adr/` to `decision` and `runbooks/` to `procedure`. Old numbers such as `ADR-12` continue to resolve, if you set `legacy-ids` for the root. Old status words map to the statuses of spec-dna with `status-map`. [config.md](../config.md) gives these keys.

## Take the baseline

```sh
spec-dna check --all
```

`check --all` shows each problem in the documents once, and it exits with code 1 when one of them is an error. That is expected here: you do not have to fix them. Without `--all`, `check` reports only the problems that are new against the base. Fix the old problems when you edit a document for another reason.

Commit `spec-dna.toml` and the files that `init` wrote. `init` prints the `git add` command.

## Put the binding rules where each agent gets them

`context` serves a rule or a top file to each target. It does not serve a procedure in that way. So a document of binding rules that has the type `procedure` can be missed. In a project of 30 documents or more, `init` names the candidates, and `check` gives the warning SD907 in `standard` and `strict` while no document is always served. In `lite`, SD907 is off.

Do these steps on a branch after the commit of `init`:

1. Run `spec-dna adopt --dry-run`. It lists each candidate with its signals and the types that it can get.
2. Write an answers file outside the repository, with one line for each document that must change:

    ```toml
    [types]
    "procedures/coding-rules" = "rule"
    "docs/notes/glossary.md" = "terms"
    ```

3. Run `spec-dna adopt --dry-run --answers ../adopt.toml`, and read the plan. If a change cannot be made, `adopt` names the document with the reason and writes nothing. It exits with code 1, or with code 2 for a type that is not offered for the document. Set that document to `keep`, or correct it in a commit of its own.
4. Run `spec-dna adopt --answers ../adopt.toml`. It moves the files with git, edits the links and stages the result.
5. Read the `note:` lines. Correct each old path that `AGENTS.md` or `CLAUDE.md` still names.
6. Commit the result. Then run `spec-dna check --all` and `spec-dna stats --order`.
7. To hold the budget debt, merge the documents first. Then add `[budgets]` with `hold = true` to the answers file, and run `adopt` again. This run changes only `spec-dna.toml`, so commit it in a pull request of its own ([budget debt](../commands.md#budget-debt)).

A candidate list comes from names, so it can miss a binding document. Name such a document in the answers file too. [commands.md](../commands.md#adopt) gives the word list, the offered types and the limits.

## Add the gate to CI

Add `spec-dna check --base origin/<main branch>` to CI, or let `init` write the job. [The gate in CI](ci.md#the-job) gives the job.

## Write new requirements

Write each new requirement as a list item with a bold key, and cite the code that implements it:

```md
- **sensor-timeout**: When a moisture sensor times out, the controller SHALL close the valve of its bed. The check is in `src/valves.rs`.
```

Link a test to the requirement with a `covers:` tag in a comment. `spec-dna show <document id>` lists the tests of each requirement.

You do not have to convert the old documents. spec-dna reads old text as sections, and it checks their links, ids and citations. A requirement needs the list item form, or a `legacy-keys` pattern of its root, such as `R-{n}`.

## Move documents one by one

To move a document into a layer folder, use `spec-dna mv`. It moves the file with git and writes the old id into `aliases`, so each old reference continues to resolve. The first argument is a document id. The second is a document id or a path:

```sh
spec-dna mv valves docs/requirements/valves/closing.md
```

`spec-dna mv <document id>#<key> <document id>` moves one requirement. `spec-dna history` moves the amendments of a long decision into a research document. The small graph has no `research` layer. Run `spec-dna layer add research --types research` first, then `spec-dna init`. [commands.md](../commands.md#mv) gives the options.

## Spec Kit and OpenSpec

spec-dna can check the files of either tool where they are. Add 1 root to `spec-dna.toml`.

For Spec Kit:

```toml
[[roots]]
path = "specs"
default-type = "requirements"
status = "active"
legacy-keys = ["FR-{n}"]
```

For OpenSpec:

```toml
[[roots]]
path = "openspec/specs"
default-type = "requirements"
status = "active"
```

| | Spec Kit | OpenSpec |
| --- | --- | --- |
| Works | `covers: 001-photos/spec#FR-001` links a test to the FR-001 of 1 feature, a renamed cited file gives SD606, `context` | a broken link gives SD102, a renamed cited file gives SD606, `context` |
| Does not work | A tag with no document id, such as `covers: FR-001`, links nothing, and `check` gives no message about it | A `covers:` tag cannot name a requirement, because it is a heading |

Without `status`, `check` reports SD304 for each file of the root. Do not map `openspec/changes`: the archive step of OpenSpec moves files, and `check` reports each old id (SD202).

To move the project into the layout of spec-dna, run `spec-dna import speckit` or `spec-dna import openspec` after `init`. `import` proves that each requirement sentence and each id stay, and it deletes no file ([import](../commands.md#import)). If `init` made an unfinished feature a document in force, `import` turns it into a change, and `check` reports SD205 for it. `import` prints a note for each such document. The steps to pass are in [import](../commands.md#import). On 2026-12-11, both mappings and both imports ran on a small project of Spec Kit 1.5.0 and of OpenSpec 2.3.0.

## Turn on the change process

When the team is ready, run `spec-dna init --reconfigure`. Choose the policy `three-class` or `two-class`. From then on, a change of a requirement needs an intent folder. In the profiles `standard` and `strict`, `check` reports SD921 for a change with no intent folder. [The change guide](change.md) gives the steps.

The intent folder must be in a root of the type `mixed`. If each root of your repository has one type, `spec-dna new intent` stops with exit code 2. Add a mixed root for the changes to `spec-dna.toml`:

```toml
[[roots]]
path = "docs/work"
type = "mixed"
```

Then `spec-dna new intent <slug>` writes `docs/work/intent/<slug>/intent.md`.

Next: [Examples](../../examples/README.md).
