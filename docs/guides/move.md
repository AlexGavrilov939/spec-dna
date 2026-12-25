# Move and split documents

This page lets you rename a document, move a requirement and split a long document, and keep the ids that point to them.

`spec-dna mv` moves the file with git and keeps each old id as an alias. A reference to the old id continues to resolve. Commit your work first, and read the diff after each command.

## Rename a document

```sh
spec-dna mv requirements/loans requirements/circulation/loans
```

The first argument is a document id. The second is an id or a path. The moved file gets the old id under `aliases`, so `spec-dna show requirements/loans#holds` still works.

## Move a requirement

```sh
spec-dna mv requirements/circulation/loans#loan-period requirements/policy
```

The requirement goes to the document `requirements/policy`. Its text does not change, so its hash stays. The old id stays as an alias.

## Split a long document

Name the requirements or the sections to move, then the new document:

```sh
spec-dna mv requirements/circulation/loans#holds requirements/circulation/loans#fines requirements/circulation/late
```

`mv` runs a preservation check before it changes a file. It prints the line `preservation check:` with the count of the requirement hashes and ids that it checked. If the check fails, nothing changes.

Split a document when it is over a hard size budget (SD702, and in `strict` also SD701, SD703 and SD704). A size warning needs no split. With the entry `SD704 = "error"` of `[rules]`, an edit of a document over its hard budget is a new error, so split that document too.

## One pull request, one kind of move

Do not rename a document and move requirements out of it in the same pull request. `check` then reports SD205 for those requirements, although `mv` moved them. Merge the rename first.

## Other commands

| Command | What it does |
| --- | --- |
| `spec-dna history <doc-id>` | Moves the amendments of a long decision into a research document. A new project needs `spec-dna layer add research --types research` first |
| `spec-dna index <folder>` | Writes a generated index of the documents of a folder |
| `spec-dna mv <from> <to> --stub` | Leaves a stub at the old path, for a tool that reads by path |

[`mv`](../commands.md#mv) and [`history`](../commands.md#history) give each option.

Next: [The gate in CI](ci.md).
