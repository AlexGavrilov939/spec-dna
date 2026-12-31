---
status: accepted
---

# 0060. A report goes stale only when its sources change

Status: accepted under the owner's word of 2026-12-30.

## Context and Problem Statement

The stamp of a test report holds the hash of the whole code tree ([ADR 0024](0024-test-report-as-evidence.md)). On a synthetic tree of 0.10.4 with 2 reports, one comment added to a file of the second suite made both reports stale (SD614). A project with more than one test suite must run each suite again after each edit of code.

## Decision Outcome

Decision: a new optional table `[[evidence.scope]]` gives a report the paths that it depends on. The stamp of that report holds the hash of those paths only. A report that no table matches keeps the whole tree and its stamp of 0.10.4, byte for byte.

### What this ADR amends

[ADR 0024](0024-test-report-as-evidence.md) is accepted and locked, and it has no room in its budget (SD702), so this ADR holds the amendment text. In place of the named text of ADR 0024:

- "The stamp": the tree hash is the hash of the whole code tree only for a report that no `[[evidence.scope]]` table matches. Another report has the line `scope` and the scoped hash.
- "The code tree": an edit outside the scope of a report does not make that report stale.

### The table

```toml
[evidence]
reports = ["out/*.xml"]

[[evidence.scope]]
reports = ["out/engine.xml"]
paths = ["src/engine/**", "tests/engine/**"]
```

- `reports` and `paths` are lists of globs, and each list has at least 1 entry. A key that is missing, empty or not a list of strings, an unknown key, and a bad glob are a configuration error (exit code 3), as for `[evidence]`. A `reports` glob follows the rules of `[evidence] reports`. A `paths` glob is a path from the root of the repository: it is not absolute, it has no `..` segment, and it has no control character. A glob matches as in `[evidence] reports` (`**`, `*` and `?`). A plain folder name matches that path only, so write `src/engine/**` for a folder.
- A report that `[evidence] reports` matches has the scope of each table whose `reports` glob matches its path. With more than 1 table, the scope is the union of their `paths`. A report with no matching table has no scope.
- A table with no matching report has no effect. A table has no effect while `[evidence] reports` is empty.

### The scope of a report

The scope paths are the entries of the code tree whose path a `paths` glob of the scope matches. The code tree is the same list as for the whole-tree hash: the tracked files, with the rules of `[evidence] tree-exclude`, the folders of the `intent` layer, `.spec-dna/`, the tool files and the reports. So a `paths` glob that matches only a Markdown file matches nothing, and a file that git does not track counts only after `git add`.

The scope globs are the `paths` of the matching tables, each with the leading and the trailing `/` cut, sorted by their bytes, with no duplicate. The scope id is the hash (the first 8 bytes of SHA-256 as 16 hexadecimal digits, as for the tree) of the text `spec-dna-scope 1\n` and then each scope glob and `\n`.

The scoped hash is the hash of this text:

```text
spec-dna-tree-scope 1
scope <scope id>
<mode> <object id><TAB><path>      one line for each scope path, in the order of the bytes of the path
```

The lines of the entries are the lines of the whole-tree hash, with the same mode and object id. So:

- an edit of a scope path, an added path, a removed path, a path moved out of the scope or into it, and a rename change the text;
- an edit outside the scope does not;
- a change of the scope globs changes the scope id, also when it adds no path.

### The stamp

A stamp of a scoped report has one more line, `scope <scope id>`, after the line `report`. Its `tree` is the scoped hash. A stamp of a report with no scope has no such line, and the stamp stays as in 0.10.4. The header stays `spec-dna-stamp 2`. A tree with the table does not run with 0.10.4: the commands that read the configuration stop with exit code 3 and `unknown key evidence.scope`. 0.10.4 reads a scoped stamp alone as an unreadable stamp (SD615).

`check` and `finish` compare the stamp with the current scope of the report. SD614 reports a report in each of these cases:

1. The stamp has the line `scope` and the report has no scope now.
2. The stamp has no line `scope` and the report has a scope now. A stamp of 0.10.4 for such a report is stale.
3. The scope ids differ: the globs changed.
4. The scope ids are equal and the scoped hashes differ.

The message of case 4 says `scoped tree` and names the number of scope paths and the tables. The messages of the other cases name the cause. The code, the name and the severity of SD614 do not change.

### The output

`evidence stamp` and `evidence run` print one line for each stamped report, after the line of the summary:

- `report <path>: scope <n> path(s) matched by [[evidence.scope]] #<i>[, #<j>]`, where `<n>` is the number of scope paths and `#<i>` is the position of the table in the file (the first table is #1);
- `report <path>: whole tree`.

With `--json`, each object of `reports` has a field `scope`: `null`, or an object with `tables` (the positions) and `paths` (the number). The field `tree` of the summary stays the whole-tree hash. The command also prints a warning on stderr for each scope glob that matches no path of the code tree, also next to a glob that matches, because such a glob adds nothing to the stamp until a path begins to match. A glob that starts with `./` never matches. Braces are plain characters, so `{a,b}` does not mean "a or b". The warning does not stop the command: it writes the stamp, and its exit code is the one that it has without the warning.

`evidence stamp` finds evidence of reuse (SD622) for a scoped report with the scoped hash and the newest scope path. R1 applies only when the old stamp has the same scope id.

`evidence run` keeps its guard: the whole tree must be the same before and after the run. The scoped hashes come from the entries that it read before the run.

### The limit of the test files

A tag proves a requirement through a case of a fresh report. The scope is the choice of the project: if it leaves out the test file of a case, an edit of that file leaves the report fresh. spec-dna does not check that the scope holds the test files of the report. The docs say so. `evidence stamp` and `evidence run` warn for a case whose `file` is a path of the code tree outside the scope. A `file` that is absolute or has `..`, and a case with no `file`, give no warning.

### Consequences

- Good: a report goes stale only for the paths of its scope, and a project can run only the suites whose paths changed.
- Good: a tree with no `[[evidence.scope]]` has the same stamps, the same output of `check` and the same exit codes. The only new output is the line of each report in `evidence stamp` and `evidence run`, and the field `scope` of their `--json`.
- Bad: a wrong scope makes a report fresh when it should be stale. This is a choice of the project, as `tree-exclude` is.
- Bad: a symbolic link in a scope counts by its text, not by its target. A file that git marks `assume-unchanged` or `skip-worktree` can change with no SD614, as in 0.10.4. Swapping 2 tables makes SD626 new.
- Bad: 0.10.4 does not run with the table (exit code 3), and it reads a scoped stamp alone as unreadable (SD615).

## Considered options

- The whole tree and a list of exceptions. Rejected: the list grows with the tree.
- A scope in the stamp only. Rejected: nothing in the repository can check it.
