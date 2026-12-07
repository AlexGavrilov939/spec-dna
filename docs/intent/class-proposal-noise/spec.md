---
status: approved
---
# Less noise from the class proposal: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. It sets these rules. They follow the amendment of 2026-12-07 of [ADR 0040](../../adr/0040-the-class-floor-and-classify.md). "Rule 6" is the rule of the files of the tool of the change `class-floor` ([config.md](../../config.md#the-class-floor)).

### The change of the branch

Rule 1: The changes of the branch are, in this order:

1. Each change with a path of its folder in the diff (the folder of the head tree or of the base tree), and each change that a commit of the branch added and deleted (B5). The rule reads the diff, not the origin that `floors` gives a change: `floors` also gives `Origin::Touched` to a change of `classify <slug>`, `next` and `status` that the diff does not hold.
2. If there is none: each started change of the head tree (an `accepted` intent) whose slug is a whole word in the subject of a commit of `<base>..<tip>`. The tip comes from `Git::branch_tip`. The subject is the first line of the message. A whole word has no letter, digit, `-` or `_` just before it and just after it. Thus `feat: build dose-limit` names `dose-limit`, and `dose-limits` and `dose-limit-2` do not.
3. If there is none: the started change whose plan in the head tree has an open task (`- [ ]`) and whose `Files` match a path of the diff, when it is the only such change. This keeps the case of 0.9.0: a build branch that edits only the code of one change.
4. If there is none: no change.

Rule 2: Only a change of the branch gets the rows `watch` and `size`, in SD917, `classify`, `next` and `status`. Another change that its `Files` bring into the diff, and a change that the diff does not hold, get neither row.

Rule 3: With one change of the branch, each path of the diff belongs to it for the rows `watch` and `size`. With 2 or more, a path belongs to each change of the branch whose folder or `Files` hold the path. The moment of a change reads the same paths. Thus a change that is not a change of the branch has the moment `plan` or `none`.

Rule 4: The rows `layer-delta`, `layer-diff` and `path` keep the rule of 0.9.0: a path belongs to a change when it is the only change of the diff, or when its `Files` match the path. The messages, the targets and the fixes of SD917 for these rows, `check --json`, and the class for the acceptance do not change, byte for byte. SD905, SD910, SD913 and the acceptance read the changes of the diff as before.

Rule 5: The block `diff` of `classify` reads 2 sets of paths. Its rows `watch` and `size` read the paths that no change of the branch holds. Its rows of 0.8.2 read the paths that no change of the diff holds, as in 0.9.0. The row `owner` applies only to a diff with no change, as before. The block is `null` when both sets are empty. SD917 reads no row `watch` or `size` of the block (Q26).

### The row `watch`

Rule 6: At the moment `code`, the row `watch` reads only the paths of the diff that belong to the change (rule 3) and that count by rule 6. At the moment `plan`, it reads the items of `Files` that count by rule 6. The row `path` reads the paths and the items, as in 0.8.2.

### The row `size`

Rule 7: The reason of the row `size` is ``the diff of the change has <n> files and <m> lines without the files of the tool, more than `large-change` (<files> files or <lines> lines)``. The count does not change for a sole change: the paths of the change by rule 3 that count by rule 6, and their added and deleted lines from `git diff --numstat` with no rename detection. The docs say:

- With no key `large-change`, the row does not apply. `init` writes the key only in a new configuration. `--reconfigure` and `upgrade` add no key.
- A move is 2 paths, a deletion and an addition, with the lines of both. A binary file adds 0 lines. An untracked file adds its lines.
- The diff is the working tree against the base, or the commit of `--head` against the base. A merged change that waits for `finish` has no path in the diff of the default branch. `classify --head` reads the size of its pull request.

### `classify --head`

Rule 8: `spec-dna classify [<slug>] [--base <rev>] [--head <rev>] [--json]`. With `--head`, `classify` reads the head tree, the diff, the line counts, the files of rule 6 and the commits of the branch at the commit `<rev>`, in place of the working tree and `HEAD`. An untracked file and an edit that no commit holds do not count. The configuration and the pin come from the working tree. The base is the merge base of `--base` and `<rev>`. No later merge base with `origin/HEAD` replaces it, and no note says so. With `approval = "branch"`, the walk of `implements:` reads `<base>..<rev>`. The JSON has no new field.

Rule 9: The exit codes of `classify` with `--head`:

- 2: `--head` with no `--base`. The message is ``--head needs --base; for a merged pull request, pass the first parent of the commit, such as `--base <rev>^1` ``. `--head` for another command is an unknown option of that command.
- 3: a `--head` that is not a commit, with the message of `--base`.

Rule 10: The docs give the forms for a merged pull request: a merge commit `M` reads with `--base M^1 --head M`; a squash commit `S` with `--base S^ --head S`; a rebase merge with `--base <the commit before the first commit> --head <the last commit>`. A pull request that deleted the folder of its change has no folder at `<rev>`, so `classify` with no slug reads it, with the facts of the base tree.

### The note of the base

Rule 11: When a later merge base with `origin/HEAD` replaces an older `--base` (`lifecycle::newer_merge_base`), `classify`, `next` and `status` print the note of `check`, byte for byte, as the line `note: <text>` and as an item of `notes` in the JSON. One function gives the text for the 4 commands.

### The search of `init`

Rule 12: `detect::watch_paths` also returns:

- each tracked path in a folder whose file name is a name of rule 21 of a runner configuration: `pytest.ini`, `tox.ini`, `.config/nextest.toml` under a folder, and the names that start with `jest.config.`, `vitest.config.`, `playwright.config.`, `phpunit.xml`, `karma.conf.` or `.mocharc.`;
- each tracked `AGENTS.md`, `CLAUDE.md` and `GEMINI.md`, at the root or in a folder;
- the tracked files `.cursorrules`, `.windsurfrules`, `.clinerules` and `.github/copilot-instructions.md`;
- one glob `<folder>/**` for each folder `.claude/rules`, `.cursor/rules`, `.windsurf/rules`, `.github/instructions` and `.clinerules` that holds a tracked file.

A path with a folder that `detect::skipped` skips (vendored, generated or fixture files) does not count. The hook files (`.pre-commit-config.yaml`, `.husky/pre-commit`, `lefthook.yml`), `CONTRIBUTING.md`, `CODEOWNERS`, the `typos` files and the CI files keep the rule of the root. The list stays sorted. The note of `upgrade` reads the same list, and it reads a glob of the list as a path.

Rule 13: The docs of `init` say that `init` writes the list only in a new configuration, and that a project with a configuration sets `watch-paths` by hand. They name the kinds of files: runner configurations, a task file that runs the tests (such as a `Makefile`), CI files, rule files and rule folders.

### The history

Rule 14: The history test reads each row as the change of the branch of its diff. It reads 2 rows with the same paths as 2 changes of one branch: each has the paths of its folder and of its `Files`, and the count of lines is unknown. The row `watch` reads the paths of the diff only, because each row of the data is at the moment `code`. The test holds the new counts. A replica of the test in Python predicts (under-proposal, over-proposal, match): no key 41, 0, 20; `large-change` 37, 3, 21; the contract files as `high-risk-paths` 0, 19, 42 and 0, 20, 41 (no change); the defaults of `init` 31, 3, 27. The test, not the replica, gives the final counts.

Rule 15: A report repeats the table on the git history of this repository with `classify --head` and the tree binary. It gives the counts of the 4 configurations of the history test next to the counts of rule 14, a line with the cause for each row that differs, and, for the 5 latest merged changes with the defaults of `init`, the count of SD917 and of the false ones.

## Interfaces

- None: no interface document describes these commands. The docs pages below hold the contracts of the change.

### The contracts

- `docs/commands.md` (`classify`: the form, `--head`, the rows, the moment, the block `diff`, the note, the exit codes; the note of `upgrade`), `docs/config.md` (`watch-paths`, `large-change`, the class floor), `docs/diagnostics.md` (SD917), `docs/init.md` (the detected list), `docs/glossary.md` (the term "change of the branch") and `docs/guides/change.md` (the row `watch`).
- One new option (`classify --head`). The reason of the row `size` changes in SD917 and in the field `text` of `classify --json`. No new key, code or JSON field. No hash, id, cache format or parser version changes. No new dependency.

## Decisions

- [[adr/0040-the-class-floor-and-classify]]

## Concerns

- [x] The tests of 0.9.0 (`tests/class_floor.rs`, `tests/classify_cmd.rs`) model a build branch that edits only the code of the change `dose`, with an open task. Step 3 of rule 1 keeps this case, so these tests are a guard: they pass with no edit, except the texts of the row `size` (rule 7).
- [x] With rule 2, `classify <slug>`, `next` and `status` show no row `watch` or `size` for a change that the branch does not work on, also at the moment `plan`. Before, they showed the rows of its items on each branch.
- [x] `Git` reads `HEAD` and the working tree in many functions. Rule 8 needs each function that the floor reaches to read `<rev>`. Task t10 of the plan gives the list, and the tests of t12 guard it.
- [x] Rule 12 can change the list of a fixture project that `init` or `upgrade` reads (for example a nested `CLAUDE.md`). Task t14 of the plan lists these fixtures.

## Open questions

- [x] Q1: Rule 1 has 4 steps. The owner named steps 1 and 2. Step 3 (the only started change with an open task whose `Files` match) keeps the build branch of 0.9.0 that does not touch its folder. Without step 3, that branch gets no row `watch` or `size` until it ticks a task or names the slug, and up to about 60 of the 123 tests of `tests/class_floor.rs` and `tests/classify_cmd.rs` need a new fixture. Keep step 3? Answer: keep step 3.
- [x] Q2: Step 2 reads the subject of a commit, a new convention. Keep it, or drop it? Answer: keep it. The owner named the one that the commits name.
- [x] Q3: The owner wrote that the row `watch` "must read the diff only". Rule 6 keeps the items of `Files` at the moment `plan`, because with `approval = "branch"` a raise after the approval of the plan needs a new change (SD910). Keep the items at the moment `plan`? Answer: keep the items at the moment plan. The text of the owner on the diff applies to the moment code.
- [x] Q4: Rule 8 adds the option `classify --head`. The other way is a recipe with no option: a worktree at the merge commit, the `spec-dna.toml` of today copied into it, and no later merge base when `HEAD` is already in `origin/HEAD`. Take `--head`? Answer: take the option, because the owner asked for a documented way to classify a merged pull request.
- [x] Q5: Rule 11 puts the note in `next` and `status` too, not only in `classify`. Take it? Answer: take it.
- [x] Q6: Does this change go into 0.9.0 before the tag, or into 0.9.1? Before the tag, the contracts of 0.9.0 change before a release. Answer: before the tag, in the order of the release of 0.9.0.
