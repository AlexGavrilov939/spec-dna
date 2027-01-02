# Changelog

This file lists the changes of each version. The format is [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org). Each entry is short. [The release pages](docs/releases/README.md) give the long notes. Diagnostic codes are in [docs/diagnostics.md](docs/diagnostics.md).

## [Unreleased]

- Changed: `spec-dna system build` gives each relation of the export an id that depends only on the model: the letter `r` and 16 hexadecimal digits of a hash of the relation. A build of the same sources in another folder, a worktree or a clone with another name now gives the same export and the same stamp, unless the model has a local icon, a relative link that leaves the folder of the model or a view with no name, or an id of LikeC4 has only digits: LikeC4 writes an absolute path for the icon and the link, an id that depends on the folder for the view, and another order of the relations for the id, as it did before. The command replaces the ids in the keys and the field `id` of the relations, and in the lists `relations` of the edges of the views, for the model and for the deployment. If an id is also in another place, it writes the export of LikeC4 as it is and warns ([ADR 0065](docs/adr/0065-a-stable-export-and-a-cheap-check.md)).
- Changed: an export of 0.12.1 stays fresh for `check` and `system build --check`, which do not read the ids. The next `system build` rewrites its ids.
- Added: the option `spec-dna system build --check --base <rev>`. It compares 5 items with their state at the commit `<rev>`: each file below the folder `[system] model` (any file, also a file that git ignores, as a path and bytes), the bytes of the export, the bytes of the stamp, the table `[system]`, and the bytes and the executable bit (the owner bit, as git records it) of the script of `[system] command` (if the value has a `/`). The first item also differs if a symbolic link or a submodule is below the folder, if a path below the folder has a backslash, or if the folder has a configuration file of LikeC4 that is not safe. A configuration file has a name that starts with `likec4.config` or `.likec4`. It is safe only if its name ends with `.json` or is `.likec4rc`, its text is valid JSON, and the keys of its top level are all in this list: `$schema`, `name`, `title`, `contactPerson`, `exclude` and `implicitViews`. A script, a `.jsonc` file, a file with a comment, and any other key (such as `include` or `extends`) run LikeC4: the command cannot tell what such a file makes LikeC4 read, and a script or a key such as `include` can make it read a file outside the folder. The export also differs if it has the text `file://`. If all 5 are equal, the command does not start LikeC4, writes no file, prints 1 line and exits with 0. If 1 differs, or spec-dna cannot resolve `<rev>` to a commit, it prints a note on the standard error that names the item, and it runs the whole check. A hand edit of the export fails at the first step, and a hand edit with a new stamp runs the whole check and fails. The skip is safe only if `<rev>` passed `system build --check`. It does not compare the program that the script starts, Node, `SPEC_DNA_LIKEC4`, `NODE_OPTIONS` or a `devEngines` key above the model folder. With `--json` the object has the keys `skipped` and `base`. Without `--base` the output is that of 0.12.1, except that the usage error for an option that `--check` does not take names `--base` too. `system build --base <rev>` with no `--check` gives exit code 2 ([ADR 0065](docs/adr/0065-a-stable-export-and-a-cheap-check.md)).
- Changed: `spec-dna adopt --system` reads the merge key of a compose file. A service with `<<: *name`, `<<: [*a, *b]` or a block list of aliases takes the keys `build`, `image` and `depends_on` of the anchors as defaults. A key of the service wins, and the first alias wins over the next ones. An anchor can merge another anchor, to 4 anchors in a chain. A service line that has only an anchor (`web: &web`) is a service, and it is also the mapping of that anchor. An anchor must come before its alias. The reader counts each line of an anchor mapping that it reads for 1 service, and a service that needs more than 10000 lines gives nothing. A name with no anchor, a loop, a chain of 5 anchors or 2 merge keys gives the service nothing, as `extends` does ([ADR 0065](docs/adr/0065-a-stable-export-and-a-cheap-check.md)).
- Changed: `spec-dna adopt --system` makes a service with the root as its build context (`build: .`, `build: ./`, or `context: .` or `context: ./`) a container with no `paths`. The comment `// build context: the root of the repository` is above it, and its `depends_on` stay as comments. Before, such a service gave nothing.
- Changed: `spec-dna adopt --system` names the system after the repository: the last segment of the URL of the remote `origin` with no `.git`, else the name of the folder of the main checkout (in a worktree, not the folder of the worktree), else the name of the root folder as before. It prints no other part of the URL. A tree with no remote `origin`, no worktree, no merge key, no anchor on a service line and no root service, and with its git folder in the folder of the root, gives the same draft as 0.12.1.
- Fixed: SD653 does not report the script that `[system] command` names (a value with a `/`). The path is compared after the parts `.` and the empty parts go and the parts `..` are resolved. An absolute path counts if it is inside the root of the repository. It is resolved, so an absolute path to a symbolic link skips the file that the link names and not the link.
- Added: `spec-dna upgrade` prints 1 line on the standard error when `[system] tracked` is `true` and the committed export has a relation id of the old form. It changes no file. The line stays after a build that warns and keeps the ids of LikeC4.

## [0.12.1] - 2027-01-01

0.12.1 makes the system model of 0.12.0 easier to use in a real project ([ADR 0064](docs/adr/0064-the-system-model-in-a-real-project.md)): git can track the export, LikeC4 can run from a container or another program, `adopt --system` prints a first draft, and SD653 reports fewer false findings. `check` on a tree with no table `[system]` gives the same output as in 0.12.0. [Full notes](docs/releases/0.12.1.md).

Upgrade from 0.12.0: install 0.12.1, run `spec-dna upgrade` on a clean tree, and commit the paths that it prints. A second run changes nothing. A branch can keep the pin 0.12.0 when that binary is installed beside the new one ([keep 2 versions](docs/guides/upgrade.md#keep-2-versions)). A tree that uses the new keys `tracked` or `command` does not run with 0.12.0: it stops with exit code 3.

- Added: the key `[system] tracked` (default `false`). With `true`, `system build` replaces an export and a stamp that git tracks, and warns if git ignores one of them. A clone then has no SD651.
- Added: the option `spec-dna system build --check`. It runs LikeC4 into a temporary file, compares the elements and the relations with the export on disk, and exits with 1 and the first difference if they differ. It changes no file.
- Added: the key `[system] command`: the program that runs LikeC4. It is 1 program, not a command line: spec-dna does not split it and starts no shell. A value with a `/` is a path from the root of the repository, and a value with no `/` is a name on `PATH`. `system build` and `system build --check` start the program of `SPEC_DNA_LIKEC4`, else the program of `command`, else `npx --yes likec4@<version>`. A program that cannot start gives exit code 4 and a message that names the key or the variable. `init --reconfigure` keeps the key.
- Added: the note of `system build` when `npx` fails with `EBADDEVENGINES` (the project pins another Node version in `devEngines`). It follows the output of `npx`, names the key `[system] command`, and leaves the exit code at 1.
- Added: the section "LikeC4 in a container" in the guide of the system model, with a script of 7 lines that runs LikeC4 in Docker.
- Added: the option `spec-dna adopt --system [--write] [--json]`: a run of its own that prints the draft of a LikeC4 source for the system model. A candidate is a directory below the root with a package manifest or a `Dockerfile`, a build context of a service of a compose file, or a service that has an image and no build. The draft has 1 element of the kind `system`, 1 element of the kind `container` for each candidate that is not inside another one, with `paths` when it has a directory, and the views `index` and `containers of <system>`. It draws no relation: comment lines list the `depends_on` entries of the compose file, the dependencies of a `package.json` on another candidate, and the `path` dependencies of a `Cargo.toml`. `--write` writes `<model>/model.c4` only if the folder has no `.c4` or `.likec4` source that git sees and the file does not exist. It prints the lines to add to `spec-dna.toml` and does not write them. The tree that does not run it behaves as in 0.12.0.
- Added: the script `scripts/system-draft-check.sh` and its step in the job Self-check: it writes the draft of a tree of 3 parts and builds it with the real LikeC4.
- Added: the section "Start with a draft" in the guide of the system model. The example "A first model" points to it, and the limits of the page say that `adopt --system` writes a draft and that `init` does not.
- Changed: the fix text of SD651 says to keep the export out of git only when `tracked` is not `true`. With `[system] tracked = true`, it says to commit the export and its stamp, and that CI can run `spec-dna system build --check`.
- Changed: the fix text of SD652 names the causes that a run shows: the export or the stamp is not UTF-8 text or not valid JSON, has a bad form, cannot be read (for example it is a folder, a loop of symbolic links or a file with no permission to read; the text says to remove it first), or is above 64 MiB. It no longer says that a file is not a regular file.
- Changed: the page of the diagnostics lists the extensions that SD653 counts as code and the files that it does not count. The first example of the guide of the system model has the views `index` and `containers of shop`, as `adopt --system` writes them.
- Fixed: SD653 does not report the files of the folder `[evals] dir` (for example `evals/check.sh` of the starter evals) when `spec-dna.toml` has the table `[evals]`. With no table `[evals]`, the folder `evals` counts as each other folder.

## [0.12.0] - 2026-12-31

0.12.0 lets a project keep its architecture as a LikeC4 model. `spec-dna system build` exports the model, `check` reads the export (SD651 to SD655), `context` names the element of a code file, `init --reconfigure` adds the model folder to `watch-paths`, and the agent skill gets one paragraph. It adds 1 table, 1 command and 5 diagnostics, and corrects 3 sentences of 0.11.0. [Full notes](docs/releases/0.12.0.md).

Upgrade from 0.11.0: install 0.12.0, run `spec-dna upgrade` on a clean tree, and commit the paths that it prints. A second run changes nothing. A branch can keep the pin 0.11.0 when that binary is installed beside the new one. What can break: a `spec-dna.toml` with the table `[system]` does not run with 0.11.0 (exit code 3).

- Added: the table `[system]` and the command `spec-dna system build` ([ADR 0063](docs/adr/0063-the-system-model-is-a-likec4-export.md)). `[system]` has the keys `model` (default `docs/system`), `likec4` (the pinned version of LikeC4, no default), `export` (default `.spec-dna/system.json`) and `ignore` (globs of the code that SD653 skips). `system build` runs `likec4 validate` and `likec4 export json --skip-layout` of the pinned version (`npx --yes likec4@<version>`, or the program in `SPEC_DNA_LIKEC4`), and writes the export and a stamp `<export>.stamp` with the hash of the sources, the version and the hash of the export. It stops with exit code 3 with no `likec4`, with 1 if LikeC4 fails, and with 4 if LikeC4 cannot start, and a failed run keeps the old export. A tree with no table `[system]` behaves as in 0.11.0. A tree with the table does not run with 0.11.0 or older: the commands that read the configuration stop with exit code 3 (for a tree that pins 0.11.0, the message is ``unknown key `system` ``).
- Added: the codes SD651 `system-export-stale`, SD652 `system-export-unreadable`, SD653 `system-unowned-code`, SD654 `system-path-shared` and SD655 `system-glob-empty`, in the rule group `system` ([ADR 0063](docs/adr/0063-the-system-model-is-a-likec4-export.md)). They run only with the table `[system]`, and need no option. SD651 and SD652 compare the export with its stamp and with the sources (SD651), or say that it cannot be read (SD652). With a fresh export, SD653 gives 1 finding for each top directory with code files that no element owns (a code file is a tracked file with a source extension, not matched by `[system] ignore`), SD654 gives 1 finding for each pair of sibling elements that own the same file, and SD655 names an element whose `paths` globs match no tracked file. An element names its code in its metadata `paths` (a string or an array of strings, globs from the root). Each code is a warning in `standard` and `strict`, off in `lite`, and always new, as SD614 is. A rule in `[rules]` for a code or for the group `system` makes it an error. A tree with no table `[system]` gives the same output as 0.11.0.
- Added: the gate, the context and the agent text of the system model ([ADR 0063](docs/adr/0063-the-system-model-is-a-likec4-export.md)), with the table `[system]` only. `context` with a code path (a target or `--path`) adds 1 note for each path that an element owns: the element (the deepest id that owns the file), its kind and title, its parent, and the elements that it uses and that use it, 10 ids at most for each list. `--json` has the same data in the key `system`. There is no note and no key for a path that no element owns, and with a stale or unreadable export. `init --reconfigure` adds the glob `<model>/**` to `[change] watch-paths` (in `standard` and `strict`, with a policy other than `none`), unless a glob already matches a nested source of the model (`<model>/x/y.c4`), so a change that edits a `.c4` source gets the proposal `higher-risk`. It keeps the globs that exist, in their order. `init` with no `--reconfigure` and `upgrade` never add this glob. The adapter skill (`.claude/skills/spec-dna/SKILL.md` and its copy) ends with 1 sentence that names the model folder, and the line of `AGENTS.md` and `CLAUDE.md` stays at 400 bytes or fewer. Run `spec-dna init` or `spec-dna upgrade` to write it: until then `check` gives SD502 for the skill of a project with the table. A tree with no table `[system]` gives the same output and the same files as 0.11.0.
- Added: the page `docs/guides/system-model.md`, the model of this repository in `docs/system` and its step in the CI job that runs `spec-dna system build` before `check`.
- Fixed: 3 sentences of 0.11.0 (2 in the docs, 1 in a code comment), found by the passes of the release. The report of `upgrade` counts no SD508 that the tree already had, also when a rule makes SD508 an error. SD508 fires only in `standard` and `strict`, and at a level other than `none`. The comment of the entry `advisor` names `transcript --cost` as its third reader. No behavior changed.

## [0.11.0] - 2026-12-31

0.11.0 has 4 changes that live projects asked for: SD943 is an error in `standard` and `strict`, a test report can name the paths that it depends on, a proof entry of an acceptance record holds a count and a hash, and the advisor role is gone because Claude Code turns the advisor feature off on 2027-01-05. It adds 2 diagnostics, SD944 and SD508, 1 key and 1 table, and removes the role `advisor`. [Full notes](docs/releases/0.11.0.md).

Upgrade from 0.10.4: install 0.11.0, run `spec-dna upgrade` on a clean tree, and commit the paths that it prints. A second run changes nothing. A branch can keep the pin 0.10.4 when that binary is installed beside the new one. What can break: a branch that edited an approved text now gets an SD943 error (put the text back, or set the artifact to `draft` and approve it again, or list the task label in `[change] free-task-fields` and merge that key into the base first); a tree with `[[evidence.scope]]` or with a record of the new form does not run with 0.10.4; and `upgrade` removes the advisor files that 0.10.4 wrote, and keeps an edited one. The 2 new warnings, SD944 and SD508, can show on a tree that was clean.

- Changed: SD943 is an error in `standard` and `strict`, and it stays a warning in `lite`, as the release page of 0.10.3 said. In 0.10.3 and 0.10.4 it was a warning in every profile. This can break a branch on upgrade: a branch that edited an approved body now gets the error. Set the artifact to `draft` and approve it again, or put the text back. A rule `SD943 = "warning"` or `"off"` in `[rules]` sets the severity for the project. `finish` does not change.
- Added: the key `[change] free-task-fields`, a list of task labels such as `State:`. SD943 does not compare an edit of such a field, as for `Actual:` and `Skip:`. The default is the empty list. A label counts only if the base tree lists it too, so merge the key into the base first, then merge the base into the branch; `Files:`, `Verify:`, `Hours:` and `By:` are an error. The gate does not know the labels of the key: a label right after `Files:`, with no other label of a task between, counts as part of the `Files:` field for the gate, so write such a field after another label, such as `Verify:`.
- Fixed: the message of SD943 names the line that changed, also when it is a later line of a task (a change in the 2nd line of a task named the 1st line), and it shows the part of the line that differs with 40 characters before and after it, not the first 200 characters. A line that the head lost shows the approved line, if the rest of the text is the same and the line is not in a task. For a task, the text is a window of the one-line form of the whole task, so it can hold earlier lines of the task. Limits: a head file with a link definition whose destination or title goes over more than 1 line, outside a task and outside the sections `Deviations` and `Lessons`, gives line 1 for each finding but one where only what a command reads differs; a lost line with a later change shows the line that took its place with no mark (both as in 0.10.4); a line lost inside a task has no mark; an `Actual:`, `Skip:` or listed label added so that its field runs over a later line of the task names the last line of the task (and gives nothing if the next line starts with a label); and an edit that removes or renames the label that ends such a field can name the line after the edited one.
- Added: the table `[[evidence.scope]]`. It gives the test reports of some globs the paths that they depend on, and their stamp holds the hash of those paths only, so an edit outside them no longer makes the report stale (SD614). A report that no table matches keeps the hash of the whole code tree and its stamp of 0.10.4. The stamp of a scoped report has the line `scope`. With the table, the commands of 0.10.4 that read the configuration stop with exit code 3 (`unknown key evidence.scope`), and 0.10.4 reads a scoped stamp alone as unreadable (SD615). `evidence stamp` and `evidence run` print the scope of each report and warn for each scope glob that matches no path, when a stamped report matches the table, and their `--json` has the field `scope` in each report. [ADR 0060](docs/adr/0060-a-report-goes-stale-only-when-its-sources-change.md).
- Changed: each `[[proof]]` entry of an acceptance record holds the `count` of its bound cases that passed and one `hash` of their names, not the names. It counts each different name of a bound case that passed in at least one report, for each full tag of the requirement: a parametrized test with 3 cases gives 3, and a rerun or a second report of the same cases changes nothing. A record of a change with 42 requirements and 1,600 cases had 79,056 bytes with 0.10.4, and `accept` refused it, also with `[change] max-record-bytes = 65536`. It has 5,032 bytes now. A record of the older form stays valid and is read as before. `accept` writes the new form. 0.10.4 reads such a record as not valid (SD928, unknown key `count`), so run the pinned 0.10.4 only on trees that hold records of the old form, or upgrade. Known limit: many tags that each bind the same many cases outside a shared list use more memory (500 tags with `case:"W*"` over 100,000 cases: 525 to 729 MB with this version in 3 series of runs, 61 to 68 MB with 0.10.4, the same CPU time). [ADR 0059](docs/adr/0059-proof-entries-hold-a-count-and-a-hash.md).
- Added: SD944 `proof-drifted`, a warning in `standard` and `strict`, off in `lite`, in the group `reports`. With `check --reports`, it names a requirement whose count or hash in a record of the new form differs from the cases that the tree binds now. It reads a record that the diff adds or changes, never an old-form record or an archive file. `finish` and a second `accept` print one note for each such requirement, unless SD944 is off for the project and for each root. The reads need `[evidence] reports` and a code that reads the reports on: a code of the group `reports` other than SD944, or SD620. To clear it, delete the record, commit, and run `spec-dna accept <slug> --brief` again: a second `accept` keeps the old entries.
- Removed: the role `advisor`. Claude Code turns the advisor feature off on 2027-01-05 ([changelog of Claude Code](https://claude.com/changelog/claude-code-advisor-turns-off-by-default)), so `init` writes no `advisorModel`, no `.claude/agents/fallback-advisor.md` and no advisor text in a generated file. Question 13 has no word `advisor`: `advisor=none` of an old answers file has no effect, and another `advisor` word is a usage error. At a level other than `none`, `spec-dna upgrade` removes `fallback-advisor.md` when its marker shows no hand edit, and `advisorModel` when its value is the one that 0.10.4 wrote. It keeps an edited file, a file with no marker and another value, and it prints a `kept` line for each in a run that writes files. It leaves `spec-dna.toml` as it is. The key `advisor` of the entry `acceptor` has no effect. `transcript --cost` still prices the advisor calls of past sessions, with `fable` when the table has no entry. See [ADR 0062](docs/adr/0062-the-advisor-role-leaves-the-product.md).
- Added: SD508 `advisor-configured` (warning in `standard` and `strict`, off in `lite`). It fires when `[harness.roles]` has an entry `advisor` that names a model. The message says that Claude Code turns the feature off on 2027-01-05, gives the link, and asks you to run `spec-dna upgrade` first and then remove the entry. The level `none` gives no SD508, because it writes no harness file.

## [0.10.4] - 2026-12-30

0.10.4 closes 4 gaps that 2 private projects found in 0.10.3: 2 new warnings for evidence that no gate checks, an SD943 that a merge commit hid, and a longer SD943 message. It adds 2 diagnostics, SD625 and SD626, and no command and no key. [Full notes](docs/releases/0.10.4.md).

Upgrade from 0.10.3: install 0.10.4, run `spec-dna upgrade` on a clean tree, and commit the paths that it prints. A second run changes nothing. A branch can keep the pin 0.10.3 when that binary is installed beside the new one. The 2 new warnings can show on a tree that was clean: set `SD625 = "off"` or `SD626 = "off"` in `[rules]`, or give the evidence they ask for.

- Added: SD625 `draft-evidence-unchecked`. The evidence gate skips a document of requirements with the status `draft`, so after `finish` a test with a `covers:` tag in such a document proved nothing. In 0.10.3, `check --reports` printed a note with the count and `status` printed the line `drafts:`, but plain `check` and `finish` said nothing and no message named the document. `check` now gives one warning for each `draft` document that holds a requirement with a full `covers:` tag, with the count and the first requirement. It is new against the base where the tag arrives, and `check --all` shows it for the whole tree. It is in no rule group, off in `lite`, and a warning in `standard` and `strict`. A `verified-by` marker with no tag gives no SD625. `finish` prints one note that names each `draft` document that got `ADD` lines, with the count, whatever the evidence is, and changes no status. `status` names the documents of its line `drafts:` in the text and in the JSON (the array `draft_documents`). The old line and the old keys stay.
- Added: SD626 `tag-file-without-report`. With `[evidence] reports`, `check --reports` names a test file that has a full `covers:` tag when no case of a fresh report names the file and no tag of the file binds a case, for example a shell test that writes no report. In 0.10.3, the tag of such a file gave no finding where another tag proved the requirement. The message lists the file and its requirement ids, and the way out is a report that names the file or a `verified-by`. SD626 is a warning in `standard` and `strict` (ADR 0003), and off in `lite`. In the diff mode it is new where the diff touches the test file, or where a change of `spec-dna.toml` raises SD626 to an error or changes the reports. `finish` prints it as a note, and it stops only where a rule makes SD626 an error. The rule `reports = "error"`, which 0.10.3 accepts, now covers SD626 too, so a tree that was clean with it can get a new error in `check --reports` and in `finish`.
- Fixed: SD943 is reported when a merge commit of another branch stops SD910 (reason 6). In 0.10.3 that stop hid SD943: the branch gave SD910 errors and no line of SD943, so the edit of the approved body was not named. Now SD943 reads the approval commits of the first-parent line of the branch. On the test merge of a code host, the line starts at the second parent. The lines of SD910 stay as they are. An approval commit that only the merged branch brings does not count, and a shallow clone (reason 5) can still hide SD943.
- Changed: the message of SD943 shows the first changed line up to 200 characters, not 60, and it gives the count of the lines that differ.
- Known limits: SD625 reads full `covers:` tags only, so a `verified-by` marker with no tag gives the `finish` note and no SD625. `evidence.tree-exclude` does not remove tags from SD625. SD626 reads the reports, so `check` without `--reports` gives nothing, and a tag above a `describe` with default jest-junit titles gives SD623 and SD626 on the same line. SD943 stays silent in a shallow clone whose merge base is missing (SD910 reason 5, [#325](https://github.com/AlexGavrilov939/spec-dna/issues/325)), where no approval commit can be named, and an approval commit that only a merged branch brings does not count.

## [0.10.3] - 2026-12-27

0.10.3 closes the hole of issue 305: SD943 reports a body of an approved spec, plan or accepted intent that changed after its approval. SD943 is a warning in every profile now, and it becomes an error in `standard` and `strict` in 0.11.0. It also fixes the warning of `accept --brief`. [Full notes](docs/releases/0.10.3.md).

Upgrade from 0.10.2: install 0.10.3, run `spec-dna upgrade` on a clean tree, and commit the paths that it prints. A second run changes nothing. A branch can keep the pin 0.10.2 when that binary is installed beside the new one. A branch that edited an approved artifact after its approval gets SD943 as a warning: set the artifact to `draft` and approve it again, or put the text back.

- Added: SD943 `approved-edited` (issue 305). In 0.10.2, a line that a later commit added to the body of an approved spec, of an approved plan or of an accepted intent gave no diagnostic, so `finish` could apply a delta that the approver never saw. SD943 compares everything that a command reads from the artifact, wherever it stands in the file (each delta line, `Files` list, task, invariant and heading of a section of items, also under a `###` heading, in a quote or inside `## Deviations`; and the `class`), with the text that its approval approved: the text at the newest approval commit of the branch, or the text of the base tree. A task box, a `Skip:` label, an `Actual:` label, the prose of the sections `Deviations` and `Lessons`, the destination of a link, and line ends, blank lines and spaces that change nothing that a command reads are free edits. The way out is `draft`, then a new approval commit. SD943 is a warning in each profile in 0.10.3, and a rule `SD943 = "error"` makes it an error. It becomes an error in `standard` and `strict` in 0.11.0, under an amendment of 2026-12-27 to [ADR 0003](docs/adr/0003-distribution.md) that lets a minor release before 1.0 do so for a rule that closes a way past the gate and was a warning for one release. [ADR 0057](docs/adr/0057-an-approved-artifact-does-not-change-in-silence.md) gives the reasons.
- Changed: `finish` stops at step 3, in every profile, when the text of a delta line of the spec differs from the delta at the newest approval commit in `base..HEAD` (the newest commit there that sets the status `approved` on `spec.md`, if its change to `spec.md` is the `status` line and nothing else). `finish` makes this compare when the delta is the same as in the base tree, or when the base tree has no such change; 0.10.2 compared with the base tree only. `finish` reads no commit of the base, so after a squash merge it compares with the base tree as before. The message of the base-tree stop now gives the way out: correct the delta in a pull request of its own, set the spec to `draft`, approve it again there, and merge it (with `approval = "base"`, approve in a later pull request).
- Fixed: the warning of `accept --brief` counts the `[[proof]]` entries. In 0.10.2 it counted the skeleton with no proof entry, so a project saw 3,901 bytes free where 184 were left. `--brief` now reads the test reports as `accept` does, and a report that cannot be read gives no proof entry in the count. The stdout of `--brief` and its hash do not change. [ADR 0056](docs/adr/0056-a-warning-when-a-record-has-little-room.md), amendment of 2026-12-27.
- Known limits: a box of each section but `Order`, a nested box and a `Skip:` or `Actual:` label that stands before a later paragraph or code block of its task are text; the title and the destination of a link are cut (a change of them gives no finding if it holds no task label, and `finish` writes it after the merge, as in 0.10.2); a `Skip:` or `Actual:` label on a box item with no task id is text; a paragraph under a `### Files` heading inside a free section is read for hints only (`next`, `status`, and the messages of SD913 and SD915); `finish` compares the text of each delta line, and if a later commit removes a nested line or a paragraph break of a delta line, only SD943 reports it; an approval commit, then `draft`, then `approved` with more changes of `spec.md` leaves `finish` with no approval commit to compare with. The fields of the front matter but the `class` are not compared. A squash merge puts the approval commits out of the history, so SD943 in the pull request that holds them is the only guard, and `finish` has the base tree only. `check` reads the approved text with 1 more git program when the diff changes an approved artifact.

## [0.10.2] - 2026-12-27

0.10.2 fixes 2 defects that 2 private projects found in 0.10.1, and `install.sh` keeps the version that it replaces. [Full notes](docs/releases/0.10.2.md).

Upgrade from 0.10.1: install 0.10.2, run `spec-dna upgrade` on a clean tree, and commit the paths that it prints. A second run changes nothing. A branch can keep the pin 0.10.1 when that binary is installed beside the new one.

- Fixed: `context --path <file>` serves a section that cites the file in full when its room is only taken by other text of the always-served documents. With 0.10.1 and the default budget of 8000, a large top file with `applies-to: ["**"]` and 2 small top files gave the cited section as a stub line, and a budget of 12000 gave it in full. The section now comes before the other text of the first tier, which gets what is left of its share. The other sections do not change, and each document of the first tier stays in the output, as a short entry or in full. A request that serves its sections in full already gives the output of 0.10.1. A selected section never loses its full text for another one: then the output is that of 0.10.1.
- Added: `spec-dna accept <slug> --brief` writes a warning on stderr when the skeleton of the record leaves under a quarter of `[change] max-record-bytes` (4,095 bytes or fewer at the default of 16,384). The warning names the largest part and the key. A project had a skeleton of 16,200 bytes, so the acceptor had 184 bytes for its answers. The brief on stdout and its hash do not change, and `--json` has the key `warning` only with a warning. The skeleton is not smaller, because SD929 and SD938 read `paths` and the text of each deviation.
- Changed: `install.sh` keeps the version that it replaces. It copies the old binary to `<versions>/<version>/bin/spec-dna` before it writes the new one, so a branch that pins the old version keeps working after the upgrade. It does not overwrite a copy that exists, and a failed copy does not stop the install.
- Known limits: when the second packing of `context` fails a check, the output is the output of 0.10.1, even if a smaller part would pass. A section that a `depends-on` entry names past the first 5 citing documents can still lose its full text. The warning of `accept --brief` counts the first entry of a record and is an estimate. `accept` still stops when a plan lists a bare file name such as `Makefile` in `Files`: write `./Makefile` ([#301](https://github.com/AlexGavrilov939/spec-dna/issues/301)).

## [0.10.1] - 2026-12-26

0.10.1 fixes 3 defects that 2 private projects found in 0.10.0. [Full notes](docs/releases/0.10.1.md).

Upgrade from 0.10.0: install 0.10.1, run `spec-dna upgrade` on a clean tree, and commit the paths that it prints. A second run changes nothing. A branch can keep the pin 0.10.0 when that binary is installed beside the new one.

- Added: the key `[change] max-record-bytes`, an integer from 16384 to 65536 with the default 16384. It sets the most bytes of an acceptance record, so `accept` can write the record of a large change (a change of 166 code paths had a skeleton of 20,779 bytes). `accept` now writes in `scope` no entry that `paths` lists, so a record holds each path once. A record of 0.9.3 or 0.10.0 stays valid and fresh, but `accept` adds no second acceptor to a record whose `scope` holds an entry of `paths`: delete it and accept again. A rebase of a branch over a commit that raises the key also makes SD928 report its record: merge the base instead, or accept again ([ADR 0054](docs/adr/0054-a-record-for-a-large-change.md)).
- Fixed: the brief of `accept` told the acceptor "at most 16,384 bytes" whatever the key said. It now names the value of the key. With the default key, the sentence of the size does not change. The brief lists the shorter `scope`, so the hash of a new brief differs from the hash of 0.10.0 for a change with an exact path in `Files`. The brief of a record that exists stays valid.
- Fixed: SD910 gave reason 8 for a path that the approved plan of the base tree has in `Files`, when the branch had approval commits of its own plan. It now gives no reason 8 for such a path. Reasons 2 and 9 do not change.
- Fixed: `context --path <file>` serves a section that cites the file, and a section that a `depends-on` entry names, from a rule or top file that is a short entry. After `adopt` made a large top file always served, 0.10.0 served only its short entry, and the section that the file needs was missing. Such a section packs after all other sections, in the room that is left, so no other section loses room ([commands](docs/commands.md#the-sections-that-the-request-selects)).
- Fixed: `context --query` finds a requirement by its key and a document by its id. In a search, a piece of the query that is exactly a key or an id puts its document first in its list, also when no word matches. The lists of 0.10.0 keep their documents, and an exact document that a list lacks is added (at most 5 for each list), so a list can be longer than its limit. A request with a target ranks as before. 0.10.0 split a key such as `no-public-release` into words, and a tree with many documents about a public release did not list the requirement ([commands](docs/commands.md#the-exact-pieces-of-a-query)).
- Known limits: the line of a document that an exact piece adds takes room, so with a tight budget the last lines of a search or a section of a rule can lose room. A request with a target still splits a key into words. A section that a short entry gets because the request selects it has no room when the budget is full. SD910 gives no reason 8 for a path that an approval commit removes from `Files` and a later commit adds back with no approval (0.10.0 gave it).

## [0.10.0] - 2026-12-25

Cost gain not shown. The measurement of 2026-12-17 (commit `1173d8bd`): 24 lookup tasks, 1 private corpus of about 2,300 Markdown documents, 1 model, 6 runs for each task and arm (288 runs), a blind grader. A is the own instructions of the project, B is the same documents after `adopt`. On the 12 deciding tasks, the cost ratio is R = 0.959 (95% interval 0.863 to 1.110). [ADR 0049](docs/adr/0049-the-release-condition-of-0-10-0.md#2026-12-17-the-result-of-the-batch-and-a-release-with-no-claim-of-cost) needed R of 0.90 or less with an upper bound below 1.00, so that rule was not met. The owner changed the release rule after the measurement, and 0.10.0 is released with no claim about cost. The 3 rules of quality held. Deciding set, A and B: runs that missed a governing document 10 and 7, wrong answers 5 and 4, an outdated rule given as current 3 and 1, right answers 57 and 55 of 72. Older set of 12 tasks: R = 0.804 (0.688 to 0.957), missed 22 and 20, wrong 1 and 0, outdated 2 and 2, right 56 and 57. Limits: 1 private corpus, lookup tasks only, 24 tasks, 1 model. The commit that ships also has later fixes that the measurement did not cover.

Closed hole of 0.9.3: `mv`, `history`, `new`, `init` and `eval pack` wrote files outside the repository when a folder on the path was a symbolic link to a folder outside (`init` replaced files in a linked `.claude`, `eval pack` wrote 932 files through a linked `evals`). 0.10.0 refuses with exit code 1 and writes nothing. You are at risk if a document folder, a layer folder, `.claude`, `.claude/skills` or `evals` is a link. List the links with `git ls-files -s | grep '^120000'` and `find . -type l -not -path './.git/*'`. Replace a link that points outside with a real folder in the repository, or keep it out of the paths that spec-dna writes ([details](docs/releases/0.10.0.md#the-closed-hole-of-093)).

0.10.0 helps an existing project to put its documents in order, and closes 2 holes of the gate (#282, #283). [Full notes](docs/releases/0.10.0.md).

Upgrade from 0.9.3: install 0.10.0, run `spec-dna upgrade --pin-file <spec-dna-pin.toml>` on a clean tree, and commit the paths that it prints. The first run of each command builds the cache again once.

- Added: `adopt`, `stats --order`, `mv <doc> --type`, `mv <doc> --split`, `budgets.amendment-growth`, the warning SD907, and the candidates of `adopt` in the output of `init`. `init` now adds the layer for the type of a root that the graph has no layer for, so `check` gives no SD303 for it.
- Check your scripts: `context --query` with no target is now a search, not exit code 2. `mv --dry-run` with a form other than `--split` exits with code 2. `mv --split` asks no question. Without a terminal, `adopt` needs `--answers` or `--dry-run`. `context <target>` gives the rules and top files at most a half of the budget, as short entries over it, and `--query` uses at most 40 terms.
- An edit of a requirement inside a code span that looks like a link is now an edit of the text (SD921, SD917, SD914), not a change of a link.
- SD405 reports a changed link of an accepted decision (#282), and SD702 a type change that puts a document over its new budget (#283). With `SD704 = "error"`, an edit of a document over its hard budget is a new error. SD205 and SD402 accept more changes, and a `mv` of another document is no growth (#252).
- `upgrade` writes new agent text in `standard` and `strict`, which starts each task with a search. `lite` keeps its text.
- Fixes after the measurement: a file that is not UTF-8 stops `adopt`, `mv`, `index` and `history`; `mv`, `adopt`, `import` and `upgrade` follow links in angle brackets or with percent-encoding; `init` refuses a linked `CLAUDE.md` before its questions; the read line quotes an id with a space or backtick; a search with no term prints a note; `adopt` notes a rule with lines that `check` does not read. `index` with no `--replace` no longer overwrites a file that git ignores; `adopt`, `upgrade` and `import` stop on an edit in a file with the git flag `assume-unchanged` or `skip-worktree`, and keep the file.
- Known limits: with thousands of rules, `context <target>` prints a short entry for each rule (about 302,000 characters for 3,000 rules, with the same time as 0.9.3). The guard against writes through a link was not tested on Windows. A pin of a document that has a link in a quote, in a list item, or in another form that 0.9.3 did not read can go stale after `mv` moves the file that the link names: `mv` names the summary, and `check` gives SD641.
- Release decision: the acceptance pass rejected 0.10.0 several times, each time for a new defect at the edge of the change. One pass in between accepted a tree that a later change altered. On 2026-12-18 the owner decided to release at a severity bar, and on 2026-12-25 the owner narrowed it in 2 steps: a release is held only by a regression. A blocker is a behaviour of class 1 to 3 that is worse than in 0.9.3, a loss of data, a write outside the repository or a way past the gate in ordinary use of a command that 0.10.0 adds, or an untrue statement in the release page or in this file. Each other finding, and each finding that 0.9.3 shows in the same way, is a known limit, and the release page lists them.
- The documentation is new. The README is shorter, the site has 4 parts (Start, Guides, Concepts, Reference), and the quickstart takes one change from the intent to `finish`. [Docs](https://alexgavrilov939.github.io/spec-dna/).
- Not in 0.10.0, planned for 0.10.1: repeated statements, old change folders, other requirement line forms, paths in `mv` and `withdrawn`.

## [0.9.3] - 2026-12-13

0.9.3 closes 2 holes of the gate (#257, #263), and the front page fits a phone. [Full notes](docs/releases/0.9.3.md).

Upgrade from 0.9.2: install 0.9.3, run `spec-dna upgrade --pin-file <spec-dna-pin.toml>` on a clean tree, and commit the paths that it prints. Some pull requests that passed in 0.9.2 now fail: the notes list them.

- SD915 reports an open task of a started change whose folder the diff deletes, also with code or a delta, and `finish` counts a task that the branch deleted from the approved plan, which each message names ([diagnostics](docs/diagnostics.md#checks-of-the-change-lifecycle)).
- SD205 reports a document in force that ends with no way of its type, and `was-type` lifts SD202 only for a `research` document. Where a change of `spec-dna.toml` is the cause, SD205 names that file ([diagnostics](docs/diagnostics.md#ids-and-keys-sd201-to-sd205)).
- The front page fits a phone: the comparison table has 4 columns, the diagram has a vertical file for a narrow screen, and the recording shows a command and its output from its first frame.
- The front page is shorter. [The lifecycle](docs/lifecycle.md) holds the table of the stages, and [Concepts](docs/concepts.md#what-the-gate-does-not-catch) lists what the gate does not catch. The metadata of the crate has keywords and categories.
- The front page presents spec-dna as spec-driven development for coding agents, with a gate. It compares the tool with Spec Kit, OpenSpec and Superpowers ([docs/comparison.md](docs/comparison.md)).
- The release notes start with the commands to install and to update.
- Install in one line with `install.sh`, and with `cargo binstall --git`. [docs/install.md](docs/install.md) gives the steps.
- The note of the local tip of the base names a full acceptance for a record that merged with the work.
- With 2 or more merge bases, no message says that the base and the branch both changed a file.
- The documentation has a site with search: <https://alexgavrilov939.github.io/spec-dna/>. The designs and the measurement pages moved to `docs/dev/`.

## [0.9.2] - 2026-12-10

0.9.2 makes the second acceptance of merged work cheap. It also closes 3 issues of 0.9.1 (#215, #216, #217). [Full notes](docs/releases/0.9.2.md).

Upgrade from 0.9.1: install 0.9.2, run `spec-dna upgrade --pin-file <spec-dna-pin.toml>` on a clean tree, and commit the paths that it prints.

### Added

- A base follow-up: when only base commits made a record stale, `accept --follow-up` checks the diff of the base on the listed paths. The acknowledgement of an approver stays.
- A warning SD906 `finished-folder-named` in `standard` and `strict` (off in `lite`).

### Changed

- Check your scripts: some texts of `next`, `status` and SD929 changed, and `accept --follow-up --json` has new fields.
- A base follow-up entry has keys that 0.9.1 does not know, so one tree needs one binary.

### Fixed

- `next` no longer keeps the review item open for merged work that needs no record, and `approve` no longer leaves the new text in the index after a hook took its commit away.

## [0.9.1] - 2026-12-09

0.9.1 fixes the friction that a real project found on 0.9.0. [Full notes](docs/releases/0.9.1.md).

Upgrade from 0.9.0: install 0.9.1, run `spec-dna upgrade --pin-file <spec-dna-pin.toml>` on a clean tree, and commit the paths that it prints.

### Changed

- `approve` ends with exit code 0 only when it made a commit (and for `--help` and `--version`). An artifact that had the approval already now gives 1.
- With an empty `[evidence] reports`, `evidence run` runs the program, stamps nothing, warns and ends with the exit code of the program. In 0.9.0 it ended with 3.
- A record of merged work can now stay fresh when the base only added lines to its files.
- `approve` refuses on a detached `HEAD`.
- The field `next` of `status --json` and `next --json` gives the record item while it is open in the stage `deploy`.

### Fixed

- `approve` no longer ends with success when it made no commit.
- `status` no longer names `finish` while the acceptance record is open.
- `next` no longer blames an uncommitted file for a record that base commits made stale.

## [0.9.0] - 2026-12-07

0.9.0 adds a proposal of the class of a change and a neutral form of the skills for agents other than Claude Code. [Full notes](docs/releases/0.9.0.md).

Upgrade from 0.8.2: install 0.9.0, run `spec-dna upgrade --pin-file <spec-dna-pin.toml>` on a clean tree, and commit the paths that it prints.

### Added

- `spec-dna classify` prints a proposal of the class of a change. It writes nothing.
- The keys `[change] large-change` and `watch-paths`, and the field `implements:` of an intent.
- `[harness] agents-skills = true` writes a copy of each generated skill into `.agents/skills/`.

### Changed

- A root no longer reads an untyped `AGENTS.md`, `CLAUDE.md` or `REVIEW.md` as a document, unless `[conventions]` names it. If your project used one as a document, add `type` to its front matter.
- A new project of `standard` or `strict` gets `AGENTS.md` by default.
- `status` and `next` on a tree with another pin and no binary of the pin now stop with exit code 3.

## [0.8.2] - 2026-12-05

0.8.2 guards the test stamp and lets one binary serve a branch on an older pin. [Full notes](docs/releases/0.8.2.md).

Upgrade from 0.8.1: install 0.8.2, run `spec-dna upgrade --pin-file <spec-dna-pin.toml>` on a clean tree, and commit the paths that it prints.

### Added

- `spec-dna evidence run` runs the tests and stamps the reports of that run.
- The keys `[harness] return-states` and `card-agents`, and the codes SD622, SD623, SD624 and SD649.

### Changed

- In a project with `[evidence] reports`, a failed bound test case is now the error SD624 in `standard` and `strict`. To set it down, add `SD624 = "warning"` to `[rules]`.
- A change of `spec-dna.toml` that keeps the pin now makes its findings new.
- `transcript --cost --json` gives the string `unassigned` where 0.8.1 had `null`.
- 0.8.1 reads the new stamp of `evidence stamp` as SD615, so one tree needs one binary.
- `context <target>` reads a missing file as a code path, where 0.8.1 gave exit code 5.
- With agent files of your own, those agents lose the card. To keep it, set `card-agents = ["*"]`.

### Fixed

- A `covers:` tag above a call whose title stands on the next code line now binds its case.

## [0.8.1] - 2026-11-29

0.8.1 makes a `covers:` tag bind the test directly under it, and so removes a false proof of 0.8.0. [Full notes](docs/releases/0.8.1.md).

Upgrade from 0.8.0: install 0.8.1, run `spec-dna upgrade --pin-file <spec-dna-pin.toml>` on a clean tree, and commit the paths that it prints.

### Added

- `transcript --cost`, `outline`, 3 harness hooks and the key `layers.<name>.rolls-up`.
- The codes SD621, SD646, SD647, SD648 and SD942.

### Changed

- With `[evidence] reports`, a `check` or `finish` that passed can fail. Run `spec-dna check --reports --all` to find the tags.
- A change of 0.7.1 that has an acceptance record now gets the check of that record at `finish`.
- `eval run` needs 2,048 MiB of free space (`[evals] min-free-mib`), and a new `lite` or `standard` project gets no advisor.

### Fixed

- `layer add --dry-run` writes nothing now.

## [0.8.0] - 2026-11-23

0.8.0 adds an independent acceptance of a change, test reports as evidence, a roll-up of requirements and agent roles in `[owners]`. [Full notes](docs/releases/0.8.0.md).

Upgrade from 0.7.1: install 0.8.0, run `spec-dna upgrade --pin-file <spec-dna-pin.toml>` on a clean tree, and commit the paths that it prints.

### Added

- `spec-dna accept` and the agent `acceptor`, and `evidence stamp` with `check --reports`.
- The type `summary`, `new summary`, `refresh` and the area budget `[budgets.area]`.
- 31 diagnostic codes in 5 new rule groups. In `lite`, each new mechanism is off.

### Changed

- A plan that a branch adds after the upgrade can need an acceptance record, for example for a `higher-risk` change in `standard`. `[change] acceptance-for = "none"` turns it off, except for a matched role of `[owners]`.

### Fixed

- The release check no longer reads the silence of `gh attestation verify` as success.

## [0.7.1] - 2026-11-19

0.7.1 fixes faults that the first projects found in 0.7.0. [Full notes](docs/releases/0.7.1.md).

Upgrade from 0.7.0: install 0.7.1, run `spec-dna upgrade --pin-file <spec-dna-pin.toml>` on a clean tree, and commit the paths that it prints. Each teammate needs 0.7.1.

### Added

- The task label `Actual:` for the real hours of a task, and the key `[change] shared-paths`.

### Changed

- The text line of `log` has a new pair `actual <n>`. A script that splits this line on spaces must read it.

### Fixed

- An open task now gates each change, and a task that only `finish` can do no longer stops `finish`.
- `check --base` with a revision older than the merge base with `origin/HEAD` uses that merge base for the change checks.

## [0.7.0] - 2026-11-18

0.7.0 adds 11 workflow skills with evals, the approval of a person in the branch, plan checks and the import from Spec Kit and OpenSpec. [Full notes](docs/releases/0.7.0.md).

Upgrade from 0.6: install 0.7.0, run `spec-dna upgrade --pin-file <spec-dna-pin.toml>` on a clean tree, and commit the files that it prints in one pull request. Each teammate installs 0.7.0.

### Added

- `spec-dna approve`, `spec-dna import speckit|openspec`, `skill list` and `skill show`.
- The checks SD923, SD924 and SD925 of tasks and open items.

### Changed

- The skill names `intent`, `spec` and `plan` end with no alias. `upgrade` renames them.
- `class` in the `--json` of `next` and `status` can be `null`.
- SD910 no longer reports a `spec.md` or a `plan.md` with the status `draft`.
- Check your scripts: the text of `log`, the rows of `stats --json` and the message of SD910 changed.

## [0.6.1] - 2026-11-16

0.6.1 has fixes and small additions from the first upgrade of a consumer repository. It keeps compatibility with 0.6.0. [Full notes](docs/releases/0.6.1.md).

Upgrade from 0.6.0: install 0.6.1, move the pin in `spec-dna.toml` in a pull request of its own, and run `spec-dna init`.

### Added

- `check --all` lists each dead link in the locked text of an accepted decision.
- The key `[change] base`, and `upgrade --layout --areas <file>`.

### Changed

- `mv` of a whole document into a mixed root fits its `type` and `status` lines to the new place.

### Fixed

- `upgrade` of a 0.4 or 0.5 project writes the 3 types of the intent layer, and `upgrade` no longer changes an empty `types` list.

## [0.6.0] - 2026-11-16

0.6.0 breaks compatibility with 0.5 and keeps no old name as input. [Full notes](docs/releases/0.6.0.md).

Upgrade from 0.4.0 or later: run `spec-dna upgrade --pin-file <spec-dna-pin.toml>` (try `--dry-run` first). A project on an older version moves to 0.4.2 first.

### Added

- `spec-dna upgrade`, the layer graph, the change lifecycle (`next`, `status`, `finish`), evals and stage skills.

### Changed

- Breaking: document types are renamed, for example `spec` is `requirements` and `change` is `intent`.
- Breaking: a change is a folder `intent/<slug>/`, and the statuses of an `intent` are `draft`, `accepted` and `closed`.
- Breaking: the role `reviewer` is `verifier`, the role `spec-writer` ended, and the SD405 and SD611 names changed.
- Breaking: the place of a file gives its type, `new` writes at that place, and SD202 follows the layer graph.
- Breaking: `context` orders the layers by level, and it serves no document of an on-request layer unless a target names it.
- Breaking: `init` no longer moves a pin (exit code 3), and the answers key `types` is now `graph`.
- A change of the `Status` section of an accepted decision gives no SD405. `upgrade` keeps the 0.5 behavior in your roots.

## [0.5.0] - 2026-11-14

0.5.0 adds an optional agent harness for Claude Code. [Full notes](docs/releases/0.5.0.md).

Upgrade: run `spec-dna init --reconfigure` to add the harness. The hooks need spec-dna 0.5.0 or later on the `PATH` of each teammate.

### Added

- `[harness]` in `spec-dna.toml`, generated agent files, hooks, and the codes SD504 and SD505.

### Changed

- Each new `init` writes the `lean` harness. For no harness, answer `none` to question 9.

## [0.4.2] - 2026-11-14

0.4.2 fixes problems from the use of 0.4.1 in a second real project. [Full notes](docs/releases/0.4.2.md).

Upgrade from 0.4.1: change the pin and `[spec-dna-sha256]`, install 0.4.2 and run `spec-dna init`.

### Added

- `check --staged` checks the tree that the next commit records, and the hook of `init` runs it.
- A warning SD611 `decision-links-change`.

### Changed

- `check --lint` runs the prose lint in every profile.

## [0.4.1] - 2026-11-14

0.4.1 uses one example domain, greenhouse irrigation, in the tests, the documentation and the texts for agents. [Full notes](docs/releases/0.4.1.md).

Upgrade: run `spec-dna init` to update the adapters.

### Changed

- `init` no longer gives the type `reference` to the directory names `validation`, `validations` and `briefs`.
- `init` no longer excludes sibling directories with the prefix `ext-`.

## [0.4.0] - 2026-11-13

0.4.0 is the first public release, with release binaries for 7 targets. [Full notes](docs/releases/0.4.0.md).

Upgrade: a binary before 0.4.0 does not know the table `[spec-dna-sha256]`, so install the pinned version.

### Added

- Release binaries with `SHA256SUMS`, `spec-dna-pin.toml` and build-provenance attestations.
- The table `[spec-dna-sha256]` in `spec-dna.toml`, and `init` can write a CI job that downloads and verifies the pinned binary.

### Changed

- Releases are immutable.

## [0.3.3] - 2026-11-13

0.3.3 adds convention files outside the documents. [Full notes](docs/releases/0.3.3.md).

### Added

- A pointer of `[conventions]` can name a Markdown file that is not a document.

### Changed

- `check` prints a warning code with more than 10 diagnostics as one count.

### Fixed

- `init --reconfigure` now keeps `[conventions]` and 3 root keys. If you ran it with 0.3.0 to 0.3.2, compare `spec-dna.toml` with its last commit.

## [0.3.2] - 2026-11-13

0.3.2 adds live sections and project conventions. [Full notes](docs/releases/0.3.2.md).

### Added

- `live-sections`: sections of an accepted decision that can change in place.
- `[conventions]`, which `context` serves first, and the error SD106 `convention-unresolved`.

### Changed

- The skill tells agents to run `spec-dna show --conventions <type>` before they edit a document of that type.

## [0.3.1] - 2026-11-11

[Full notes](docs/releases/0.3.1.md).

### Changed

- `mv` of a section leaves the heading with a one-line pointer to its new place, for every destination type.
- Before, only a move into a `reference` document left a pointer.

## [0.3.0] - 2026-11-11

0.3.0 adds hygiene functions and lowers the cost of code tasks. [Full notes](docs/releases/0.3.0.md).

### Added

- `mv` of sections, `history`, `index` and `mv --stub`.
- The error SD503: a change of `spec-dna.toml` must be a change of its own.

### Changed

- A document that is over its hard budget in the base can grow by at most `[budgets] growth` characters with the warning SD703, not the error SD702.

## [0.2.1] - 2026-11-08

0.2.1 needs fewer agent requests and detects common layouts better. [Full notes](docs/releases/0.2.1.md).

### Added

- Help for one command only, and `init` detects more layouts.

### Changed

- A directory of numbered files takes its type from its own files.
- The skill asks to split a document only for a size error.

## [0.2.0] - 2026-11-08

0.2.0 adds profiles, 4 document types, requirement evidence and an interactive `init`. [Full notes](docs/releases/0.2.0.md).

### Added

- The profiles `lite`, `standard` and `strict`, the command `new`, and the `covers:` and `verified-by` links to tests.

### Changed

- A configuration with no `profile` uses `standard`, where the requirement lint is off and SD608 is a warning.
- To keep the behavior of 0.1, set `[rules] lint = "warning"` and `evidence = "off"`.
- The default `context` budget is 8,000 characters (was 12,000).

## [0.1.2] - 2026-11-08

0.1.2 fixes defects that a playground product found in 0.1.1. [Full notes](docs/releases/0.1.2.md).

### Changed

- The text output of `check` lists the errors first.

### Fixed

- `mv` of requirements no longer stops a valid move when a list item ends after a blank line.
- An amendment section that cites the new path or identifier now clears SD606 and SD607 on the frozen text of an accepted decision.

## [0.1.1] - 2026-11-08

0.1.1 is the first version for a consumer. [Full notes](docs/releases/0.1.1.md).

### Added

- `mv` of several requirements or whole sections, with a preservation check.
- The warning SD807, and the keys `install-source` and `drift-severity`.

### Changed

- SD405 ignores link destinations.

## [0.1.0] - 2026-11-08

A local tag for the first demo. It was not published. [Full notes](docs/releases/0.1.0.md).

### Added

- `context <code path>` serves the sections that cite the file.
- The warnings SD606 and SD607, and `init`.
- `transcript` counts the spec-dna commands of an agent.

[Unreleased]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.12.1...HEAD
[0.12.1]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.12.0...v0.12.1
[0.12.0]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.10.4...v0.11.0
[0.10.4]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.10.3...v0.10.4
[0.10.3]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.10.2...v0.10.3
[0.10.2]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.10.1...v0.10.2
[0.10.1]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.10.0...v0.10.1
[0.10.0]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.9.3...v0.10.0
[0.9.3]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.9.2...v0.9.3
[0.9.2]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.9.1...v0.9.2
[0.9.1]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.8.2...v0.9.0
[0.8.2]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.8.1...v0.8.2
[0.8.1]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.6.1...v0.7.0
[0.6.1]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.4.2...v0.5.0
[0.4.2]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.3.3...v0.4.0
[0.3.3]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/AlexGavrilov939/spec-dna/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/AlexGavrilov939/spec-dna/releases/tag/v0.1.0
